//! **Two of the world's placements corrected, and the census behind each**
//! (wave 5, A6; `mercs_app::world_repairs::RESCALES` and `PART_MOVES`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_CENSUS_OUT=<absolute path to a .md> \
//!   cargo test -p mercs-app --release --test integration wreck_parts_and_roads:: -- --ignored --nocapture
//! ```
//!
//! - **The road** (the owner's Q12 of stage 2, "it should be on the
//!   ground"): `TL1ROADI`, placed by `TRA1ARE1#0` and `TRA2ARE1#0`, is drawn
//!   242 m up because its block scales it `(1, 5, 1)` while its translation
//!   cancels its height at a scale of 1. Corrected, it lies 1.15 m up, and
//!   nothing the simulation reads moves.
//! - **The wreck parts** (his Q23 of stage 1, "correct it."): every part of
//!   every standing model's wreck against the model's footprint, in the
//!   frame the reveal lays the wreck in. `V_BAPRTA`'s `vc6aprta_0` is the one
//!   vehicle part outside; corrected, every part of it is inside.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::common::{archive, stand_ins};
use mercs_app::world::{self, MissionWorld};
use mercs_app::world_repairs::{self, AssembleOptions};
use mercs_assets::mission_runtime as assembly;
use mercs_formats::prj_directory;
use mercs_sim::path_motion::Rigid;

fn scene(bytes: &[u8], name: &str, options: AssembleOptions) -> MissionWorld {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    world::assemble_with(bytes, &closure, options)
}

/// Only the one correction under test differs from Titanium's world.
fn only(options: impl Fn(&mut AssembleOptions)) -> AssembleOptions {
    let mut out = AssembleOptions::AUTHORED;
    options(&mut out);
    out
}

/// The lowest and highest `y` of a placement's faces.
fn heights(world: &MissionWorld, resource: &str, key: i16) -> (f32, f32) {
    let range = world
        .placement_faces
        .get(&(resource.to_owned(), key))
        .unwrap_or_else(|| panic!("{resource}#{key} draws"))
        .clone();
    world.faces[range]
        .iter()
        .flat_map(|face| face.positions[..face.corners].iter())
        .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p.y), hi.max(p.y))
        })
}

/// What the simulation is built from, with every body but `except`'s.
fn simulated(world: &MissionWorld, except: &[(String, i16)]) -> String {
    let mut bodies: Vec<_> = world
        .bodies
        .iter()
        .filter(|(key, _)| !except.contains(key))
        .map(|(key, body)| format!("{key:?}{body:?}"))
        .collect();
    bodies.sort();
    format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}|{bodies:?}",
        world.support,
        world.scenery,
        world.scenery_polygons,
        world.scenery_keys,
        world.scenery_categories
    )
}

/// **The road lies on the ground, and nothing the simulation reads
/// moves.** As authored it is a flat strip 24,227 units up in both scenes;
/// corrected, 115. Its node kind (4) gives it no support and no collider,
/// and its body's sphere reaches the floor's band either way, so the
/// relief's masks are the same shapes.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn tra1s_and_tra2s_road_lie_on_the_ground() {
    let bytes = archive();
    // The road's image is restored (E5) in both, so it draws.
    let restored = only(|o| o.scenery_images = true);
    for (name, resource) in [("tra1scn1", "TRA1ARE1"), ("tra2scn1", "TRA2ARE1")] {
        let authored = scene(&bytes, name, restored);
        let grounded = scene(
            &bytes,
            name,
            AssembleOptions {
                ground_road: true,
                ..restored
            },
        );
        let (lo, hi) = heights(&authored, resource, 0);
        assert!(
            (lo - 24_227.0).abs() < 1.0 && (hi - lo).abs() < 1.0,
            "{name}: as authored, flat at 24,227: {lo}..{hi}"
        );
        let (lo, hi) = heights(&grounded, resource, 0);
        assert!(
            (lo - 115.0).abs() < 1.0 && (hi - lo).abs() < 1.0,
            "{name}: corrected, flat at 115: {lo}..{hi}"
        );
        assert_eq!(
            grounded
                .repaired
                .iter()
                .map(|r| (r.resource.as_str(), r.key, r.poly.as_str()))
                .collect::<Vec<_>>(),
            vec![(resource, 0, "TL1ROADI")],
            "{name}"
        );
        assert!(authored.repaired.is_empty());
        // The faces move, and only the road's.
        assert_eq!(authored.faces.len(), grounded.faces.len());
        let road = authored.placement_faces[&(resource.to_owned(), 0)].clone();
        for (index, (a, b)) in authored.faces.iter().zip(&grounded.faces).enumerate() {
            if !road.contains(&index) {
                assert_eq!(a, b, "{name}: face {index} is not the road's");
            }
        }
        // Nothing the simulation reads.
        let pair = (resource.to_owned(), 0);
        assert_eq!(
            simulated(&authored, std::slice::from_ref(&pair)),
            simulated(&grounded, std::slice::from_ref(&pair)),
            "{name}"
        );
        assert_eq!(
            mercs_app::relief_masks::from_world(&authored).inputs,
            mercs_app::relief_masks::from_world(&grounded).inputs,
            "{name}: the relief's masks"
        );
    }
}

/// **The road is the one placement its scale lifts off the floor**, over
/// every resource every mission scene loads: of the placements whose `y`
/// build scale is not 1 and turned about `y` alone, those whose drawn floor
/// is more than 10 m from where a scale of 1 would put it, and within 2 m
/// of the floor at that scale. And the correction reaches no other scene.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_road_is_the_one_placement_its_scale_lifts() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let group = prj_directory::parse_group(&bytes, "POLY").expect("the POLY group");
    let names: BTreeMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    let mut lifted: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut seen = std::collections::HashSet::new();
    let mut scaled = 0usize;
    for name in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &name);
        for resource in mercs_assets::scene::resolve_closure(&closure) {
            let Some(resolved) = resource.resolution.as_ref() else {
                continue;
            };
            let origins =
                mercs_assets::scene::placement_origins(resolved, mercs_assets::scene::SCENE_BASIS);
            for placement in &resolved.placements {
                let record = placement.record;
                if record.build_scale[1] == 1 || record.geometry_id <= 0 {
                    continue;
                }
                if record.rotation[0] != 0 || record.rotation[2] != 0 {
                    continue;
                }
                let key = (
                    resource.name.to_ascii_uppercase(),
                    record.authored_instance_key,
                );
                if !seen.insert(key.clone()) {
                    continue;
                }
                scaled += 1;
                let Some(entry) = u16::try_from(record.geometry_id)
                    .ok()
                    .and_then(|id| group.resources.iter().find(|e| e.id == id))
                else {
                    continue;
                };
                let content = prj_directory::resource_content(&bytes, entry).expect("bytes");
                let Ok(poly) = mercs_formats::poly::parse(content) else {
                    continue;
                };
                let mesh = mercs_assets::mesh::build(&poly, mercs_assets::scene::SCENE_BASIS);
                let low = mesh
                    .drawn_blocks(0.0)
                    .flat_map(|b| b.vertices.iter())
                    .map(|v| v.y)
                    .fold(f32::MAX, f32::min);
                let Some(Some(origin)) = origins.get(placement.index) else {
                    continue;
                };
                let sy = record.build_scale[1] as f32;
                let drawn = origin[1] + low * sy;
                let unit = origin[1] + low;
                if drawn - unit > 1_000.0 && unit.abs() < 200.0 {
                    let poly = u16::try_from(record.geometry_id)
                        .ok()
                        .and_then(|id| names.get(&id))
                        .copied()
                        .unwrap_or("?");
                    lifted
                        .entry(format!("{}#{} {poly}", key.0, key.1))
                        .or_default()
                        .push(format!(
                            "{name}: drawn at {drawn:.0}, at a scale of 1 {unit:.0}"
                        ));
                }
            }
        }
    }
    println!("{scaled} placements with a y scale other than 1: {lifted:#?}");
    assert!(scaled > 100, "the census reached {scaled}");
    assert_eq!(
        lifted.keys().cloned().collect::<Vec<_>>(),
        vec![
            "TRA1ARE1#0 TL1ROADI".to_owned(),
            "TRA2ARE1#0 TL1ROADI".to_owned()
        ]
    );
}

/// A box in a frame's own axes.
#[derive(Debug, Clone, Copy)]
struct LocalBox {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl LocalBox {
    /// How far `other` reaches outside this box horizontally, 0 inside.
    fn outside(&self, other: &Self) -> f64 {
        let dx = (self.lo[0] - other.lo[0])
            .max(other.hi[0] - self.hi[0])
            .max(0.0);
        let dz = (self.lo[2] - other.lo[2])
            .max(other.hi[2] - self.hi[2])
            .max(0.0);
        dx.hypot(dz)
    }
}

fn box_of(world: &MissionWorld, faces: std::ops::Range<usize>, frame: &Rigid) -> Option<LocalBox> {
    let inverse = frame.orthogonal_inverse();
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for face in &world.faces[faces] {
        for corner in &face.positions[..face.corners] {
            let p = inverse.apply([
                f64::from(corner.x),
                f64::from(corner.y),
                f64::from(corner.z),
            ]);
            for axis in 0..3 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
    }
    (lo[0] <= hi[0]).then_some(LocalBox { lo, hi })
}

/// One wreck part outside its standing model: the scene, the standing
/// placement, its `POLY`, the wreck's, the part's index, and how far out.
type Stray = (String, String, String, String, usize, f64);

/// Every part of every standing model's wreck in `scene`, measured against
/// the standing model's box in the wreck's frame; those reaching more than
/// `margin` outside it horizontally.
fn strays(bytes: &[u8], name: &str, options: AssembleOptions, margin: f64) -> (usize, Vec<Stray>) {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let Some((_, report)) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
    else {
        return (0, Vec::new());
    };
    let built = world::assemble_with(bytes, &closure, options);
    let polys = poly_names(bytes, &closure);
    let mut counted = 0;
    let mut out = Vec::new();
    for placed in &report.statics {
        if placed.destroyed_placement_key < 0 {
            continue;
        }
        let pair = (placed.resource.clone(), placed.placement_key);
        let stub = (placed.resource.clone(), placed.destroyed_placement_key);
        let (Some(frame), Some(range)) = (
            built.placement_frames.get(&pair),
            built.placement_faces.get(&pair),
        ) else {
            continue;
        };
        let Some(standing) = box_of(&built, range.clone(), frame) else {
            continue;
        };
        let stub_frame = built.placement_frames.get(&stub).unwrap_or(frame);
        for (child, parent) in &built.placement_parents {
            if child.0 != stub.0 || *parent != stub.1 {
                continue;
            }
            let Some(parts) = built.wreck_parts.get(child) else {
                continue;
            };
            for (index, part) in built.wreck_part_list[parts.clone()].iter().enumerate() {
                let Some(found) = box_of(&built, part.faces.clone(), stub_frame) else {
                    continue;
                };
                counted += 1;
                let out_by = standing.outside(&found);
                if out_by > margin {
                    out.push((
                        name.to_owned(),
                        format!("{}#{}", pair.0, pair.1),
                        polys.get(&pair).cloned().unwrap_or_default(),
                        polys.get(child).cloned().unwrap_or_default(),
                        index,
                        out_by,
                    ));
                }
            }
        }
    }
    (counted, out)
}

/// Each placement's `POLY` name, by the resource (upper-cased) and its
/// authored key.
fn poly_names(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
) -> std::collections::HashMap<(String, i16), String> {
    let mut out = std::collections::HashMap::new();
    let Ok(group) = prj_directory::parse_group(bytes, "POLY") else {
        return out;
    };
    let names: std::collections::HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    for resource in mercs_assets::scene::resolve_closure(closure) {
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        for placement in &resolved.placements {
            if let Some(name) = u16::try_from(placement.record.geometry_id)
                .ok()
                .and_then(|id| names.get(&id))
            {
                out.entry((
                    resource.name.to_ascii_uppercase(),
                    placement.record.authored_instance_key,
                ))
                .or_insert_with(|| (*name).to_owned());
            }
        }
    }
    out
}

/// How far a part may reach past its standing model before it is counted:
/// 1.5 m, the vehicle census's flag.
const MARGIN: f64 = 150.0;

/// The parts reaching outside, by (standing `POLY`, wreck `POLY`, part):
/// where, and how far.
type Found = BTreeMap<(String, String, usize), Vec<(String, String, f64)>>;

fn census(bytes: &[u8], scenes: &[String], options: AssembleOptions) -> (usize, Found) {
    let mut counted = 0usize;
    let mut found: Found = BTreeMap::new();
    for name in scenes {
        let (n, out) = strays(bytes, name, options, MARGIN);
        counted += n;
        for (scene, standing, poly, wreck, index, by) in out {
            found
                .entry((poly, wreck, index))
                .or_default()
                .push((scene, standing, by));
        }
    }
    (counted, found)
}

fn rows(table: &mut String, found: &Found) {
    let _ = writeln!(
        table,
        "| standing | wreck | part | placements | worst (m) | first |\n| --- | --- | ---: | ---: | ---: | --- |"
    );
    for ((poly, wreck, index), at) in found {
        let worst = at.iter().map(|(_, _, by)| *by).fold(0.0, f64::max);
        let _ = writeln!(
            table,
            "| {poly} | {wreck} | {index} | {} | {:.1} | {} {} |",
            at.len(),
            worst / 100.0,
            at[0].0,
            at[0].1
        );
    }
}

/// The vehicles' rows: (standing, part, placements).
fn vehicles(found: &Found) -> Vec<(String, usize, usize)> {
    found
        .iter()
        .filter(|((poly, ..), _)| poly.starts_with("V_"))
        .map(|((poly, _, index), at)| (poly.clone(), *index, at.len()))
        .collect()
}

/// **The census.** Every wreck part in every mission scene against its
/// standing model, as authored and corrected: the parts reaching more than
/// 1.5 m outside, by standing model. Among vehicles, as authored:
/// `V_BAPRTA`'s sixth part alone of its wreck, `V_BFLEEF`'s wreck under its
/// mis-authored hull (A5's correction), and the DropShips' hull sections
/// laid about their footprints. Corrected, the DropShips' alone.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_wreck_part_against_its_standing_model() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let (counted, authored) = census(&bytes, &scenes, AssembleOptions::AUTHORED);
    let (_, corrected) = census(&bytes, &scenes, AssembleOptions::default());
    let mut table = String::new();
    let _ = writeln!(
        table,
        "# Wreck parts against their standing models (wave 5, A6)\n\n\
         Generated by `mercs-app`'s `wreck_parts_and_roads::every_wreck_part_against_its_standing_model` \
         (`MERCS_CENSUS_OUT`). The owner's Q23 of stage 1 (\"correct it.\") asked for \
         `V_BAPRTA`'s stray part to be corrected, and the brief for the other vehicles' wreck parts \
         to be checked for the same fault.\n\n\
         {} mission scenes, {counted} wreck parts measured. Each part's drawn box is measured in the \
         frame the reveal lays the wreck in (the destroyed form's stub) against the standing \
         model's drawn box in its own; a part is listed when it reaches more than {:.1} m outside \
         the standing model horizontally. Buildings' rubble spreading past the building is how a \
         collapse is authored and is listed for completeness; the fault asked about is a \
         vehicle's (`V_`): **one part hanging far from a wreck whose other parts lie inside its \
         vehicle**. `V_BAPRTA`'s part 5 (`vc6aprta_0`) is the one. `V_BFLEEF`'s parts are out \
         only as authored, where its hull stands 7.23 m off its own wreck (A5's correction, \
         `REALIGNMENTS`). The DropShips' wrecks (`V_BDROPA`, `V_BDROPC`, `V_BDROPE`) are hull \
         sections 50-80 m long laid about the footprint, most of them out: a debris field as \
         authored, not one stray part (A5's verdict on `V_BDROPC` and `V_BDROPE`).\n\n\
         ## As authored (Titanium's world)\n",
        scenes.len(),
        MARGIN / 100.0
    );
    rows(&mut table, &authored);
    let _ = writeln!(table, "\n## Corrected (the defaults, both presets)\n");
    rows(&mut table, &corrected);
    println!("{table}");
    if let Ok(path) = std::env::var("MERCS_CENSUS_OUT") {
        std::fs::write(&path, &table).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    assert!(counted > 1_000, "the census measured {counted} parts");
    let as_authored = vehicles(&authored);
    assert!(
        as_authored.contains(&("V_BAPRTA".to_owned(), 5, 6)),
        "V_BAPRTA's sixth part, at its six placements: {as_authored:?}"
    );
    assert!(
        as_authored.iter().all(|(poly, index, _)| {
            (poly == "V_BAPRTA" && *index == 5) || poly == "V_BFLEEF" || poly.starts_with("V_BDROP")
        }),
        "{as_authored:?}"
    );
    // **Corrected, the DropShips' sections alone**: no stray part, and the
    // realigned hull over its wreck.
    let after = vehicles(&corrected);
    assert!(
        after.iter().all(|(poly, ..)| poly.starts_with("V_BDROP")),
        "{after:?}"
    );
    // And the correction reaches V_BAPRTA's six placements and nothing else.
    let mut moved = 0;
    for name in &scenes {
        let gathered = scene(&bytes, name, only(|o| o.gather_wreck_parts = true));
        moved += gathered.repaired.len();
    }
    assert_eq!(moved, 6, "V_BAPRTA's six placements");
}

/// **The part moves to the footprint's free corner, and nothing the
/// simulation reads moves but the wreck's own**: its part's pivot, faces and
/// reach, and the wreck's body sphere. On dom1scn1, whose first placement
/// the census names.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_gathered_part_moves_nothing_else() {
    let bytes = archive();
    let authored = scene(&bytes, "dom1scn1", AssembleOptions::AUTHORED);
    let gathered = scene(&bytes, "dom1scn1", only(|o| o.gather_wreck_parts = true));
    let wreck = ("DOM1ARE2".to_owned(), 7);
    assert_eq!(
        gathered
            .repaired
            .iter()
            .map(|r| (r.resource.clone(), r.key, r.poly.clone()))
            .collect::<Vec<_>>(),
        vec![(wreck.0.clone(), wreck.1, "VCEAPRTA".to_owned())],
        "the key guards the table: {}",
        key_of(&bytes, "VCEAPRTA")
    );
    assert_eq!(
        simulated(&authored, std::slice::from_ref(&wreck)),
        simulated(&gathered, std::slice::from_ref(&wreck))
    );
    let range = authored.wreck_parts[&wreck].clone();
    assert_eq!(range, gathered.wreck_parts[&wreck]);
    let frame = authored.placement_frames[&wreck].orthogonal_inverse();
    for index in range {
        let (a, b) = (
            &authored.wreck_part_list[index],
            &gathered.wreck_part_list[index],
        );
        if index - authored.wreck_parts[&wreck].start == 5 {
            let local = |p: [f32; 3]| frame.apply(p.map(f64::from)).map(|v| v.round());
            assert_eq!(
                local(a.pivot),
                [2416.0, 261.0, 3739.0],
                "as authored, z negated"
            );
            assert_eq!(local(b.pivot), [1451.0, 261.0, 621.0], "gathered");
            assert_eq!(a.radius, b.radius);
        } else {
            assert_eq!(a, b, "part {index} stays");
        }
    }
    for (index, (a, b)) in authored.faces.iter().zip(&gathered.faces).enumerate() {
        let part = &gathered.wreck_part_list[gathered.wreck_parts[&wreck].start + 5];
        if !part.faces.contains(&index) {
            assert_eq!(a, b, "face {index}");
        }
    }
}

fn key_of(bytes: &[u8], name: &str) -> String {
    let group = prj_directory::parse_group(bytes, "POLY").expect("the POLY group");
    let Some(symbol) = group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))
    else {
        return "no such POLY".to_owned();
    };
    let entry = group
        .resources
        .iter()
        .find(|e| e.id == symbol.resource_id)
        .expect("its entry");
    let content = prj_directory::resource_content(bytes, entry).expect("its bytes");
    let poly = mercs_formats::poly::parse(content).expect("it parses");
    let mesh = mercs_assets::mesh::build(&poly, mercs_assets::scene::SCENE_BASIS);
    format!(
        "{name}'s geometry key {}; the table's {}",
        mercs_assets::geometry_key::geometry_key(&mesh),
        world_repairs::PART_MOVES[0].geometry_key
    )
}
