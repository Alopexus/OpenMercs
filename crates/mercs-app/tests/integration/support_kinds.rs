#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **Which node kinds are things a Mech could stand on.**
//!
//! A Mech that jumps onto a building is held up by the collider and cannot
//! walk, because the support surface is built from node kinds `0` and `5` only
//! and a roof of any other kind is therefore not a surface. The tempting fix is
//! to widen that list, and the reason not to do it from the symptom is that the
//! set is small on purpose — building it from every drawn triangle would put a
//! roof under every interior in the archive.
//!
//! So this measures, rather than guesses: for every scene in the archive, every
//! placement's node kind, how tall the thing is, and whether it has an
//! upward-facing face at the top. A kind that is consistently tall and
//! flat-topped is a building. A kind that is neither is not, and adding it would
//! be the mistake.
//!
//! **The counts are instances across scene closures, not archive placements.**
//! A sub-scene included by several parents is walked once per parent, so the
//! totals over-count and must not be compared with the authored-placement counts
//! in `docs/reverse-engineering/scene-graph.md` — that document counts `OBJ\0`
//! records and finds 266 of kind 1 where this finds four times as many. What is
//! comparable is the **shape within a kind** — what fraction of a kind's tall
//! instances are flat-topped — and the **per-scene** rows, where a closure is
//! walked once.
//!
//! Reported, not asserted. It is a survey.

use std::collections::BTreeMap;

use crate::common::archive;
use mercs_assets::mesh::{self, MeshVertex};
use mercs_assets::mission_runtime as assembly;
use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_formats::{bwd, bwd_scene, poly, prj_directory};

/// Ten metres, the ground-contact ceiling. A top higher than this above its own
/// base is one the support query would have to answer for, because the
/// step-up tolerance cannot reach it.
const TALL: f32 = 1_000.0;

/// `cos(45°)`-ish, the same shape of test the ground-contact rule uses.
const UPWARD: f32 = 0.7;

#[derive(Default, Clone, Copy)]
struct Census {
    placements: u32,
    tall: u32,
    tall_flat_topped: u32,
    tallest: f32,
}

fn upward_area_at_top(vertices: &[MeshVertex], triangles: &[mesh::MeshTriangle], top: f32) -> bool {
    triangles.iter().any(|triangle| {
        let at = |index: u32| vertices.get(index as usize);
        let (Some(a), Some(b), Some(c)) = (
            at(triangle.indices[0]),
            at(triangle.indices[1]),
            at(triangle.indices[2]),
        ) else {
            return false;
        };
        let (ux, uy, uz) = (b.x - a.x, b.y - a.y, b.z - a.z);
        let (vx, vy, vz) = (c.x - a.x, c.y - a.y, c.z - a.z);
        let (nx, ny, nz) = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
        let length = (nx * nx + ny * ny + nz * nz).sqrt();
        if length <= f32::EPSILON {
            return false;
        }
        // Either winding: the census asks whether the face is horizontal at the
        // top, not which way the archive happened to wind it.
        if (ny / length).abs() < UPWARD {
            return false;
        }
        let centre = (a.y + b.y + c.y) / 3.0;
        centre > top - TALL / 10.0
    })
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn which_node_kinds_are_things_a_mech_could_stand_on() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let Ok(poly_group) = prj_directory::parse_group(&bytes, "POLY") else {
        panic!("the archive should carry a POLY group");
    };
    let poly_by_id: BTreeMap<u16, &prj_directory::PrjResourceEntry> =
        poly_group.resources.iter().map(|e| (e.id, e)).collect();
    let mut meshes: BTreeMap<u16, Option<mesh::Mesh>> = BTreeMap::new();

    let mut totals: BTreeMap<i16, Census> = BTreeMap::new();
    let mut scenes = 0u32;
    let mut per_scene: Vec<(String, BTreeMap<i16, Census>)> = Vec::new();

    for name in resources.keys() {
        let closure = assembly::closure_of(&resources, name);
        if closure.is_empty() {
            continue;
        }
        let mut here: BTreeMap<i16, Census> = BTreeMap::new();
        let mut is_world = false;
        for (_, content) in &closure {
            let Ok(file) = bwd::parse(content) else {
                continue;
            };
            let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
                continue;
            };
            let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
            if resolved.blocks.is_empty() {
                continue;
            }
            let assembled = scene::assemble(&resolved, SCENE_BASIS, |id| {
                let key = u16::try_from(id).ok()?;
                meshes
                    .entry(key)
                    .or_insert_with(|| {
                        let entry = poly_by_id.get(&key)?;
                        let content = prj_directory::resource_content(&bytes, entry).ok()?;
                        let resource = poly::parse(content).ok()?;
                        Some(mesh::build(&resource, SCENE_BASIS))
                    })
                    .clone()
            });
            for instance in &assembled.instances {
                let Some(placement) = resolved.placements.get(instance.placement) else {
                    continue;
                };
                let Some(first) = instance.vertices.first() else {
                    continue;
                };
                is_world = true;
                let (mut low, mut high) = (first.y, first.y);
                for vertex in &instance.vertices {
                    low = low.min(vertex.y);
                    high = high.max(vertex.y);
                }
                let entry = here.entry(placement.node_kind).or_default();
                entry.placements += 1;
                entry.tallest = entry.tallest.max(high - low);
                if high - low > TALL {
                    entry.tall += 1;
                    if upward_area_at_top(&instance.vertices, &instance.triangles, high) {
                        entry.tall_flat_topped += 1;
                    }
                }
            }
        }
        if !is_world {
            continue;
        }
        scenes += 1;
        for (kind, census) in &here {
            let total = totals.entry(*kind).or_default();
            total.placements += census.placements;
            total.tall += census.tall;
            total.tall_flat_topped += census.tall_flat_topped;
            total.tallest = total.tallest.max(census.tallest);
        }
        per_scene.push((name.clone(), here));
    }

    println!("{scenes} scenes surveyed\n");
    println!(
        "{:>4}  {:>10}  {:>10}  {:>14}  {:>10}  role today",
        "kind", "placed", "over 10m", "flat-topped", "tallest"
    );
    for (kind, census) in &totals {
        let role = match kind {
            0 => "support box + shot",
            1 => "shot only",
            2 | 7 => "face set, shot only",
            5 => "support polygons + shot",
            _ => "not collidable here",
        };
        println!(
            "{kind:>4}  {:>10}  {:>10}  {:>14}  {:>9.0}m  {role}",
            census.placements,
            census.tall,
            census.tall_flat_topped,
            census.tallest / 100.0,
        );
    }

    println!("\nthe three flown scenes, by kind:");
    for (name, here) in &per_scene {
        if !matches!(name.as_str(), "bet3scn1" | "lut4scn1" | "dou1scn1") {
            continue;
        }
        let rows: Vec<String> = here
            .iter()
            .map(|(kind, c)| {
                format!(
                    "k{kind}:{}p/{}tall/{}flat",
                    c.placements, c.tall, c.tall_flat_topped
                )
            })
            .collect();
        println!("  {name:<10} {}", rows.join("  "));
    }
}

/// **A roof is a surface you can stand on**, which is what the kind-1 addition
/// buys and what the flight report asked for.
///
/// `bet3scn1` is a kind-1 city. This finds its tallest kind-1 building, asks the
/// support surface what is under a point on that roof, and requires the answer
/// to be the roof rather than the terrain far below. Before kind 1 was added to
/// [`world`]'s support set the answer was the ground, which is why a Mech that
/// landed up there could not walk: the contact was classified as a wall, the
/// supported flag was never set, and the ground drive is gated on that flag.
///
/// The assertion is deliberately about the **support query** rather than about a
/// Mech. What a Mech then does with a correct support height is the physical
/// update's business and is covered by its own tests; what was broken was the
/// answer to "what is under me".
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_roof_on_bet3scn1_is_a_surface_a_mech_can_stand_on() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet3scn1");
    assert!(!closure.is_empty(), "bet3scn1 resolved to nothing");
    let world = mercs_app::world::assemble(&bytes, &closure);

    let Ok(poly_group) = prj_directory::parse_group(&bytes, "POLY") else {
        panic!("the archive should carry a POLY group");
    };
    let poly_by_id: BTreeMap<u16, &prj_directory::PrjResourceEntry> =
        poly_group.resources.iter().map(|e| (e.id, e)).collect();
    let mut meshes: BTreeMap<u16, Option<mesh::Mesh>> = BTreeMap::new();

    // The tallest kind-1 instance on the scene, and the middle of its footprint.
    let mut tallest: Option<(f32, f32, f32, f32)> = None; // (height, x, z, top)
    for (_, content) in &closure {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        if resolved.blocks.is_empty() {
            continue;
        }
        let assembled = scene::assemble(&resolved, SCENE_BASIS, |id| {
            let key = u16::try_from(id).ok()?;
            meshes
                .entry(key)
                .or_insert_with(|| {
                    let entry = poly_by_id.get(&key)?;
                    let content = prj_directory::resource_content(&bytes, entry).ok()?;
                    let resource = poly::parse(content).ok()?;
                    Some(mesh::build(&resource, SCENE_BASIS))
                })
                .clone()
        });
        for instance in &assembled.instances {
            let Some(placement) = resolved.placements.get(instance.placement) else {
                continue;
            };
            if placement.node_kind != 1 {
                continue;
            }
            let Some(first) = instance.vertices.first() else {
                continue;
            };
            let (mut low, mut high) = (first.y, first.y);
            let (mut x0, mut x1, mut z0, mut z1) = (first.x, first.x, first.z, first.z);
            for v in &instance.vertices {
                low = low.min(v.y);
                high = high.max(v.y);
                x0 = x0.min(v.x);
                x1 = x1.max(v.x);
                z0 = z0.min(v.z);
                z1 = z1.max(v.z);
            }
            let height = high - low;
            if tallest.is_none_or(|(best, ..)| height > best) {
                tallest = Some((height, (x0 + x1) / 2.0, (z0 + z1) / 2.0, high));
            }
        }
    }

    let (height, x, z, top) = tallest.expect("bet3scn1 should place kind-1 buildings");
    assert!(
        height > TALL,
        "the tallest kind-1 building is only {height} units, which the step-up \
         tolerance would have covered anyway"
    );

    // Asked from roof level, which is where a Mech that has just landed is.
    let under_the_roof = world.support.height_at(x, z, top);
    assert!(
        (under_the_roof - top).abs() < TALL,
        "standing on a {:.0}m roof, the support under it is {:.0}m — the roof is \
         not a surface, so a Mech up there cannot walk",
        top / 100.0,
        under_the_roof / 100.0,
    );

    // And the ground beside it is still the ground: a roof must not become a
    // surface for someone standing underneath it.
    let on_the_ground = world.support.height_at(x, z, 0.0);
    assert!(
        on_the_ground < top - TALL,
        "the roof at {:.0}m answered for a query at ground level, which would put \
         a floor over everyone's head; got {:.0}m",
        top / 100.0,
        on_the_ground / 100.0,
    );
}
