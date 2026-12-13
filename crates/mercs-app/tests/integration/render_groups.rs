//! Draws one original mission's groups where the placement chain puts them.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --test integration render_groups:: -- --ignored --nocapture
//! ```
//!
//! A render **refutes and never confirms**, and that is why this exists. The
//! placement arithmetic has a Y-rotation sign convention that was read from the
//! rotation builder rather than chosen, and a wrong one mirrors every formation in
//! the game while still looking entirely plausible in a count. A picture of five
//! Mechs in a wedge behind a nav point either reads as a lance or it does not.
//!
//! Each member is drawn as an arrow on the ground pointing along its heading,
//! with a mast so it reads against the terrain, and each group takes a colour.
//! The nav point a group was placed at is drawn as a ring, so a group that missed
//! its marker is visible rather than merely counted.
//!
//! See `docs/behavior/group-placement-and-formations.md`.

use std::collections::{BTreeMap, HashMap};

use mercs_assets::groups::{self, GroupAssembly};
use mercs_assets::mesh::{self, Basis};
use mercs_assets::mission;
use mercs_assets::scene;
use mercs_formats::bwd_scene;
use mercs_formats::{bwd, bwd_graph, mtbl, poly, prj_directory};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer, Lighting, Triangle};
use mercs_sim::formation::GroupPlacement;
use mercs_sim::targets::Family;

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    std::fs::read(&path).ok()
}

/// Every `BWD` resource of the archive, by case-folded name.
fn bwd_resources(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let by_id: HashMap<u16, &prj_directory::PrjResourceEntry> = group
        .resources
        .iter()
        .map(|entry| (entry.id, entry))
        .collect();
    let mut resources = BTreeMap::new();
    for symbol in &group.symbols {
        let Some(entry) = by_id.get(&symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        resources.insert(bwd_graph::fold_name(&symbol.name), content.to_vec());
    }
    resources
}

fn closure(root: &str, resources: &BTreeMap<String, Vec<u8>>) -> Closure {
    bwd_graph::build(root, |name| resources.get(name).cloned())
        .visits
        .iter()
        .filter_map(|visit| {
            resources
                .get(&visit.folded_name)
                .map(|bytes| (visit.authored_name.clone(), bytes.clone()))
        })
        .collect()
}

/// One closure's resources, as `(authored name, bytes)` in ingest order.
type Closure = Vec<(String, Vec<u8>)>;

/// Navigation markers a closure registers, keyed by the key they bind with.
type MarkersByKey = BTreeMap<String, Vec<bwd::NavigationMarkerRecord>>;

/// Every navigation marker a closure registers, in registration order, under the
/// key it binds with.
///
/// Registration order is slot order, so the **first** entry under a key is the
/// handle the placement path reads. The join between a registration and its
/// record is the chunk offset, which both carry.
fn markers_by_key(closure: &[(String, Vec<u8>)]) -> MarkersByKey {
    let mut by_key: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for (name, bytes) in closure {
        let Ok(file) = bwd::parse(bytes) else {
            continue;
        };
        let Ok(records) = bwd::navigation_markers(bytes, &file) else {
            continue;
        };
        let by_offset: HashMap<u64, _> = records
            .iter()
            .map(|record| (record.chunk_offset, record.clone()))
            .collect();
        for (key, registration) in mission::registrations_from_bwd(bytes, name) {
            if registration.family != Family::NavigationMarker {
                continue;
            }
            if let Some(record) = by_offset.get(&registration.chunk_offset) {
                by_key
                    .entry(key.to_ascii_uppercase())
                    .or_default()
                    .push(record.clone());
            }
        }
    }
    by_key
}

/// Objective 0's authored key, per group index, from the closure's mission tables.
fn first_objective_keys(closure: &[(String, Vec<u8>)]) -> BTreeMap<u8, String> {
    let mut keys = BTreeMap::new();
    for (_, bytes) in closure {
        let Ok(file) = bwd::parse(bytes) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != "MTBL" {
                continue;
            }
            let Ok(chunk_bytes) = bwd::chunk_bytes(bytes, chunk) else {
                continue;
            };
            let Ok(table) = mtbl::parse(chunk_bytes) else {
                continue;
            };
            let Ok(index) = u8::try_from(table.group_index) else {
                continue;
            };
            if let Some(first) = mission::keys_from_mtbl(&table).keys.first() {
                if mission::key_binds(first) {
                    keys.insert(index, first.clone());
                }
            }
        }
    }
    keys
}

/// The placement each populated group receives: its objective 0's first bound
/// marker, or the origin when there is none.
fn placements(
    assembly: &GroupAssembly,
    closure: &[(String, Vec<u8>)],
) -> BTreeMap<u8, (GroupPlacement, bool)> {
    let keys = first_objective_keys(closure);
    let markers = markers_by_key(closure);
    let mut placements = BTreeMap::new();
    for group in assembly.groups.iter().filter(|g| !g.members.is_empty()) {
        let found = keys
            .get(&group.index)
            .and_then(|key| markers.get(&key.to_ascii_uppercase()))
            .and_then(|records| records.first());
        let placement = match found {
            Some(record) => GroupPlacement {
                x: record.position_x as f32,
                y: record.position_y as f32,
                z: record.position_z as f32,
                heading_degrees: record.scalar_16_16 as f32 / 65_536.0,
            },
            None => GroupPlacement::ORIGIN,
        };
        placements.insert(group.index, (placement, found.is_some()));
    }
    placements
}

/// An arrow on the ground pointing along `heading`, plus a mast, in one colour.
///
/// The arrow is what makes a mirrored rotation visible: a lance placed by a
/// mirrored convention still stands in a wedge, but it faces the wrong way
/// relative to the point it was placed at.
fn glyph(
    x: f32,
    y: f32,
    z: f32,
    heading_degrees: f32,
    size: f32,
    albedo: [u8; 3],
) -> Vec<Triangle> {
    let theta = heading_degrees.to_radians();
    // Local +Z through the same Y rotation the placement uses.
    let forward = Vec3::new(theta.sin(), 0.0, theta.cos());
    let right = Vec3::new(theta.cos(), 0.0, -theta.sin());
    let base = Vec3::new(x, y + size * 0.05, z);
    let tip = Vec3::new(
        base.x + forward.x * size * 1.6,
        base.y,
        base.z + forward.z * size * 1.6,
    );
    let wing = |sign: f32| {
        Vec3::new(
            base.x + right.x * size * sign - forward.x * size * 0.4,
            base.y,
            base.z + right.z * size * sign - forward.z * size * 0.4,
        )
    };
    let mast = Vec3::new(base.x, base.y + size * 3.0, base.z);
    vec![
        Triangle {
            positions: [tip, wing(1.0), wing(-1.0)],
            albedo,
        },
        Triangle {
            positions: [wing(1.0), mast, wing(-1.0)],
            albedo,
        },
        Triangle {
            positions: [wing(-1.0), mast, wing(1.0)],
            albedo,
        },
    ]
}

/// A ring of triangles marking the nav point a group was placed at.
fn ring(x: f32, y: f32, z: f32, radius: f32, albedo: [u8; 3]) -> Vec<Triangle> {
    let mut triangles = Vec::new();
    let steps = 16;
    for step in 0..steps {
        let a = (step as f32 / steps as f32) * std::f32::consts::TAU;
        let b = ((step + 1) as f32 / steps as f32) * std::f32::consts::TAU;
        let inner = radius * 0.75;
        let point = |angle: f32, r: f32| Vec3::new(x + angle.cos() * r, y, z + angle.sin() * r);
        triangles.push(Triangle {
            positions: [point(a, inner), point(a, radius), point(b, radius)],
            albedo,
        });
        triangles.push(Triangle {
            positions: [point(a, inner), point(b, radius), point(b, inner)],
            albedo,
        });
    }
    triangles
}

const GROUP_COLOURS: [[u8; 3]; 8] = [
    [232, 196, 76],
    [96, 200, 240],
    [236, 108, 96],
    [128, 220, 140],
    [212, 140, 236],
    [244, 168, 88],
    [140, 160, 248],
    [232, 232, 232],
];

#[test]
#[ignore = "requires MERCS_PRJ"]
fn one_original_missions_groups_are_placed_and_render() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let resources = bwd_resources(&bytes);

    // The scene whose closure has the most members standing in multi-member
    // groups, so the picture shows a formation rather than a lone Mech.
    let mut best: Option<(String, GroupAssembly, Closure, usize)> = None;
    for (name, resource) in &resources {
        let Ok(file) = bwd::parse(resource) else {
            continue;
        };
        if !file.chunks.iter().any(|chunk| chunk.tag == "STAR") {
            continue;
        }
        let closure = closure(name, &resources);
        let mut assembly = groups::assemble(&closure, |_| None);
        // This test draws the archive's own frame (its markers raw, above),
        // so the slots are turned as the archive reads them, as both builds
        // turn them (R14: the scene's frame takes them with its markers).
        assembly.formation_frame = mercs_sim::formation::FormationFrame::Unconverted;
        let score: usize = assembly
            .groups
            .iter()
            .filter(|group| group.members.len() > 1 && group.formation.is_some())
            .map(|group| group.members.len())
            .sum();
        if score > best.as_ref().map_or(0, |(_, _, _, s)| *s) {
            best = Some((name.clone(), assembly, closure, score));
        }
    }
    let (scene_name, assembly, closure_resources, score) =
        best.expect("the archive should hold a scene with a populated group");
    println!("scene {scene_name}, {score} members in multi-member groups");

    let placements = placements(&assembly, &closure_resources);
    let populated: Vec<_> = assembly
        .groups
        .iter()
        .filter(|group| !group.members.is_empty())
        .collect();
    println!("{} populated groups", populated.len());
    for group in &populated {
        let (placement, found) = placements[&group.index];
        println!(
            "  group {} team {:?} formation {:?} members {} marker {} at ({:.0}, {:.0}, {:.0}) facing {:.0}",
            group.index,
            group.team_identity,
            group.formation_name,
            group.members.len(),
            if found { "bound" } else { "MISSING" },
            placement.x,
            placement.y,
            placement.z,
            placement.heading_degrees
        );
    }

    // The end-to-end claim: every populated group of a shipped mission finds the
    // marker its objective zero binds. A group falling back to the origin would
    // stand in the corner of the map, which is exactly the failure the render
    // would show and this asserts before drawing.
    let missing: Vec<u8> = placements
        .iter()
        .filter(|(_, (_, found))| !found)
        .map(|(index, _)| *index)
        .collect();
    assert!(
        missing.is_empty(),
        "groups {missing:?} found no bound marker"
    );

    // Members of one group are a rigid body: the placement rotates and translates
    // the formation, and both preserve distance. So the pairwise distances between
    // placed members must equal those between their slot offsets. This catches a
    // scale error or an axis transposition mechanically; it cannot catch a mirror,
    // and the picture is what covers that.
    let mut checked_pairs = 0;
    for group in populated.iter().filter(|g| g.formation.is_some()) {
        let (placement, _) = placements[&group.index];
        let placed = assembly.place(group.index, placement);
        let formation = group.formation.as_ref().expect("filtered");
        for (i, (actor_a, member_a)) in placed.iter().enumerate() {
            for (actor_b, member_b) in placed.iter().skip(i + 1) {
                let slot_a = assembly.members[*actor_a].slot.expect("slot");
                let slot_b = assembly.members[*actor_b].slot.expect("slot");
                let authored = (formation.slots[slot_a].offset_x
                    - formation.slots[slot_b].offset_x)
                    .hypot(formation.slots[slot_a].offset_z - formation.slots[slot_b].offset_z);
                let placed_distance = (member_a.x - member_b.x).hypot(member_a.z - member_b.z);
                assert!(
                    (authored - placed_distance).abs() <= authored.abs() * 1e-3 + 0.5,
                    "group {} slots {slot_a}/{slot_b}: authored {authored} placed {placed_distance}",
                    group.index
                );
                checked_pairs += 1;
            }
        }
    }
    println!("{checked_pairs} member pairs keep their authored separation");
    assert!(checked_pairs > 0, "no multi-member group was checked");

    // The world the mission loads, for context under the glyphs. The closure's
    // resource using the *block* placement language is the world; a resource with
    // placements and no blocks is the model-state selector.
    let poly_group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group should parse");
    let poly_by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        poly_group.resources.iter().map(|r| (r.id, r)).collect();
    let mut triangles: Vec<Triangle> = Vec::new();
    let mut world_instances = 0;
    for (_, resource) in &closure_resources {
        let Ok(file) = bwd::parse(resource) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(resource, &file) else {
            continue;
        };
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        if resolved.blocks.is_empty() {
            continue;
        }
        let assembled = scene::assemble(&resolved, Basis::RightHandedNegatedZ, |id| {
            let entry = poly_by_id.get(&u16::try_from(id).ok()?)?;
            let content = prj_directory::resource_content(&bytes, entry).ok()?;
            let resource = poly::parse(content).ok()?;
            Some(mesh::build(&resource, Basis::RightHandedNegatedZ))
        });
        world_instances += assembled.instances.len();
        for instance in &assembled.instances {
            for triangle in &instance.triangles {
                let fetch = |i: u32| {
                    instance
                        .vertices
                        .get(i as usize)
                        .map(|v| Vec3::new(v.x, v.y, v.z))
                };
                if let (Some(a), Some(b), Some(c)) = (
                    fetch(triangle.indices[0]),
                    fetch(triangle.indices[1]),
                    fetch(triangle.indices[2]),
                ) {
                    triangles.push(Triangle {
                        positions: [a, b, c],
                        albedo: [82, 88, 98],
                    });
                }
            }
        }
    }
    println!("{world_instances} world instances under the groups");

    // Frame on **one** group, not all of them.
    //
    // The groups of a mission stand at different nav points and this one spans
    // 182,000 units end to end, so a frame containing all of them renders each
    // lance at under a pixel. The first attempt did exactly that and produced a
    // single triangle covering the whole image — a picture that refutes nothing,
    // which is the failure mode this instrument exists to avoid. The subject is a
    // formation, so the frame is a formation.
    let subject = populated
        .iter()
        .max_by_key(|group| group.members.len())
        .expect("a populated group");
    let (subject_placement, _) = placements[&subject.index];
    let placed = assembly.place(subject.index, subject_placement);
    println!(
        "framing group {} with {} members at ({:.0}, {:.0}, {:.0}) facing {:.0}",
        subject.index,
        placed.len(),
        subject_placement.x,
        subject_placement.y,
        subject_placement.z,
        subject_placement.heading_degrees
    );
    for (actor, member) in &placed {
        println!(
            "  actor {actor} slot {:?} at ({:.0}, {:.0}, {:.0}) facing {:.0}",
            assembly.members[*actor].slot, member.x, member.y, member.z, member.heading_degrees
        );
    }

    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for (_, member) in &placed {
        for (index, value) in [member.x, member.y, member.z].into_iter().enumerate() {
            lo[index] = lo[index].min(value);
            hi[index] = hi[index].max(value);
        }
    }
    // Include the nav point, so a lance standing away from the point it was placed
    // at cannot be cropped out of the picture that would show it.
    lo[0] = lo[0].min(subject_placement.x);
    hi[0] = hi[0].max(subject_placement.x);
    lo[2] = lo[2].min(subject_placement.z);
    hi[2] = hi[2].max(subject_placement.z);
    println!("subject bounds {lo:?} .. {hi:?}");

    let span = (hi[0] - lo[0]).max(hi[2] - lo[2]).max(500.0);
    let glyph_size = span * 0.06;
    let glyph_triangles = 3;
    for (_, member) in &placed {
        triangles.extend(glyph(
            member.x,
            member.y,
            member.z,
            member.heading_degrees,
            glyph_size,
            GROUP_COLOURS[usize::from(subject.index) % GROUP_COLOURS.len()],
        ));
    }
    triangles.extend(ring(
        subject_placement.x,
        subject_placement.y + glyph_size * 0.02,
        subject_placement.z,
        glyph_size * 0.8,
        [255, 255, 255],
    ));

    let centre = Vec3::new((lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5);
    let ground = scene::ground_quad(centre.x, centre.z, span * 6.0);
    let corner = |v: &mesh::MeshVertex| Vec3::new(v.x, v.y, v.z);
    for indices in [[0usize, 1, 2], [0, 2, 3]] {
        triangles.push(Triangle {
            positions: [
                corner(&ground[indices[0]]),
                corner(&ground[indices[1]]),
                corner(&ground[indices[2]]),
            ],
            albedo: [46, 50, 58],
        });
    }

    let distance = span * 1.8;
    let eye = Vec3::new(
        centre.x + distance * 0.55,
        centre.y + distance * 0.5,
        centre.z + distance * 0.55,
    );
    let (width, height) = (1280u32, 720u32);
    let view = Mat4::look_at(eye, centre, Vec3::new(0.0, 1.0, 0.0));
    let projection = Mat4::perspective(
        50f32.to_radians(),
        width as f32 / height as f32,
        span * 0.01,
        span * 200.0,
    );

    let mut frame = Framebuffer::new(width, height);
    frame.clear([16, 18, 24, 255]);
    let stats = raster::draw(
        &mut frame,
        projection.multiply(view),
        &triangles,
        Lighting::default(),
    );
    println!("{stats:?}");
    println!("coverage {:.4}", frame.covered_fraction());

    // Coverage is the wrong instrument here and the first version of this test
    // learned it the hard way twice. A ground plane under an oblique camera fills
    // every pixel, so full coverage is expected and says nothing; and a frame that
    // is one flat colour passes any "did anything draw" check while showing
    // nothing at all.
    //
    // What says the picture is informative is how many primitives reached pixels
    // and how many distinct colours survived. A single triangle filling the view
    // gives one shade; a lit scene with three coloured glyphs on it gives many.
    let distinct_colours: std::collections::HashSet<[u8; 3]> = frame
        .colour
        .iter()
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    println!("{} distinct colours in the frame", distinct_colours.len());

    assert!(
        stats.rasterised >= placed.len() * glyph_triangles,
        "only {} primitives rasterised, fewer than the {} the subject's glyphs need",
        stats.rasterised,
        placed.len() * glyph_triangles
    );
    assert!(
        distinct_colours.len() > 8,
        "{} distinct colours suggests a flat frame rather than a scene",
        distinct_colours.len()
    );
    assert_eq!(
        stats.degenerate, 0,
        "a glyph collapsed to a line, so the frame is missing part of the subject"
    );

    if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
        std::fs::create_dir_all(&directory).expect("output directory should be creatable");
        let png = mercs_render::png::encode_rgba(width, height, &frame.colour);
        let path = std::path::Path::new(&directory).join(format!("groups-{scene_name}.png"));
        std::fs::write(&path, png).expect("PNG should be writable");
        println!("wrote {}", path.display());
    }
}
