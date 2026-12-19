//! **The two drawn-face corrections of N02** (`mercs_app::world_repairs`),
//! held at the stage both faults lived in: the world's assembly.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration world_repairs:: -- --ignored
//! ```
//!
//! - `sig2scn1`'s two smoke cards over its cooling towers name image
//!   identifiers nothing binds; both original builds submit nothing for such
//!   a face, and this project drew them as flat tan sheets 58 and 39 metres
//!   across. The census over every mission scene is pinned beside it.
//! - `V_BFLEEF`, the hull of the two vehicles beside the player, is authored
//!   7.23 m off the frame its roof parts and its own wreck are authored in;
//!   realigned, it stands on its wheels exactly where its wreck lies, and
//!   (wave 5, A5, the owner's Q1) what a shot stops on, what holds a Mech up
//!   and the body the target pane frames stand there with it.
//!
//! The unbound faces' rule moves nothing the simulation reads.
use crate::common::archive;
use mercs_app::world::{self, MissionWorld};
use mercs_app::world_repairs::AssembleOptions;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::movement::Vector3;

fn sig2(bytes: &[u8], options: AssembleOptions) -> MissionWorld {
    scene(bytes, "sig2scn1", options)
}

fn scene(bytes: &[u8], name: &str, options: AssembleOptions) -> MissionWorld {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    world::assemble_with(bytes, &closure, options)
}

/// Wave 4's realignment: drawn, its volumes where the archive puts them, as
/// a recording made before `RULE` version 16 replays.
const DRAWING_ONLY: AssembleOptions = AssembleOptions {
    omit_unbound_images: true,
    realign: true,
    realign_volumes: false,
    effect_cards: false,
    scenery_images: false,
    ground_road: false,
    gather_wreck_parts: false,
    tower_crowns: mercs_app::tower_crowns::Crowns::Clear,
    settle_structures: mercs_app::world_repairs::Footings::Authored,
    buz1_mesa: mercs_app::buz1_mesa::Mesa::Authored,
    buz1_overlaps: mercs_app::buz1_mesa::Overlaps::Authored,
    coincident: mercs_app::coincident_faces::Coincident::Authored,
    turned_boxes: mercs_app::turned_boxes::TurnedBoxes::World,
    sheet_floats: mercs_app::sheet_floats::SheetFloats::Authored,
    slender_boxes: mercs_app::slender_boxes::SlenderBoxes::Boxed,
    sealed_boxes: mercs_app::sealed_boxes::SealedBoxes::Boxed,
    sealed_floor: mercs_app::sealed_boxes::SealedFloor::Wide,
    open_boxes: mercs_app::open_boxes::OpenBoxes::Boxed,
    open_floor: mercs_app::open_boxes::OpenFloor::Wide,
};

/// The world-space box of a placement's drawn faces.
fn drawn_box(world: &MissionWorld, resource: &str, key: i16) -> ([f32; 3], [f32; 3]) {
    let range = world
        .placement_faces
        .get(&(resource.to_owned(), key))
        .unwrap_or_else(|| panic!("{resource}#{key} draws faces"))
        .clone();
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for face in &world.faces[range] {
        for corner in &face.positions[..face.corners] {
            for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                lo[axis] = lo[axis].min(value);
                hi[axis] = hi[axis].max(value);
            }
        }
    }
    (lo, hi)
}

/// What the simulation is built from, as a comparable string: the support,
/// the colliders and their keys, the solid triangles, the bodies.
fn simulated(world: &MissionWorld) -> String {
    let mut bodies: Vec<_> = world
        .bodies
        .iter()
        .map(|(key, body)| format!("{key:?}{body:?}"))
        .collect();
    bodies.sort();
    format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}|{bodies:?}",
        world.support,
        world.scenery,
        world.scenery_polygons,
        world.scenery_keys,
        world
            .triangles
            .iter()
            .map(|t| t.positions.map(|p| [p.x, p.y, p.z]))
            .collect::<Vec<_>>()
    )
}

/// The smoke cards are left out, and only they; drawn flat they come back.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2s_smoke_cards_draw_nothing_as_the_original_does() {
    let bytes = archive();
    let repaired = sig2(&bytes, AssembleOptions::AUTHORED);
    let omitted: Vec<(String, i16, u16)> = repaired
        .omitted_images
        .iter()
        .map(|o| (o.resource.clone(), o.key, o.channel))
        .collect();
    assert_eq!(
        omitted,
        vec![
            ("SIG2ARE2".to_owned(), 9, 0x1AD),
            ("SIG2ARE2".to_owned(), 10, 0x1AE),
        ],
        "SMO1_3 and SMO1_4, the cards over the two towers"
    );
    // **The control**: drawn flat, as before, the two faces are back and
    // stand 34 and 35 m up, over the towers' tops.
    let flat = sig2(
        &bytes,
        AssembleOptions {
            omit_unbound_images: false,
            ..AssembleOptions::AUTHORED
        },
    );
    assert!(flat.omitted_images.is_empty());
    assert_eq!(flat.faces.len(), repaired.faces.len() + 2);
    for key in [9, 10] {
        let (lo, hi) = drawn_box(&flat, "SIG2ARE2", key);
        assert!(
            lo[1] > 3_300.0 && hi[0] - lo[0] > 3_800.0,
            "card {key}: {lo:?}..{hi:?}"
        );
        assert!(
            !repaired
                .placement_faces
                .contains_key(&("SIG2ARE2".to_owned(), key))
        );
    }
    // The reasons are still counted, so the load log reads as before.
    assert_eq!(flat.unbound_faces, repaired.unbound_faces);
    assert_eq!(simulated(&flat), simulated(&repaired));
}

/// **The whole corpus**, under the rule: which world faces Titanium's build
/// submits nothing for. Smoke and fire cards, road lines and one billboard.
/// Titanium's world alone: wave 5 (E5) binds them as the 8-bit build's
/// libraries do, and `restored_images::the_census_of_restored_faces` counts
/// what that leaves.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_corpus_leaves_out_nineteen_faces() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut scenes = 0;
    let mut faces = 0;
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        let world = world::assemble_with(&bytes, &closure, AssembleOptions::AUTHORED);
        if !world.omitted_images.is_empty() {
            scenes += 1;
            faces += world.omitted_images.len();
        }
    }
    assert_eq!((faces, scenes), (19, 14));
}

/// The realigned hull stands on its wheels where its wreck lies; as authored
/// it stands 7.23 m off, with its wheels 0.44 m under the floor.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2s_vehicle_hull_stands_in_its_own_frame() {
    let bytes = archive();
    let authored = sig2(&bytes, AssembleOptions::AUTHORED);
    let realigned = sig2(&bytes, DRAWING_ONLY);
    assert!(authored.realigned.is_empty());
    let moved: Vec<(String, i16, String)> = realigned
        .realigned
        .iter()
        .map(|r| (r.resource.clone(), r.key, r.poly.clone()))
        .collect();
    assert_eq!(
        moved,
        vec![
            ("SIG2ARE1".to_owned(), 50, "V_BFLEEF".to_owned()),
            ("SIG2ARE1".to_owned(), 62, "V_BFLEEF".to_owned()),
        ]
    );
    // Hull and wreck (`VCHFLEEF`, under the stub) of both vehicles.
    for (hull, wreck) in [(50, 57), (62, 69)] {
        let (wlo, whi) = drawn_box(&authored, "SIG2ARE1", wreck);
        let (alo, ahi) = drawn_box(&authored, "SIG2ARE1", hull);
        let (rlo, rhi) = drawn_box(&realigned, "SIG2ARE1", hull);
        assert!(
            (alo[0] - wlo[0] - 724.0).abs() < 3.0 && (ahi[0] - whi[0] - 723.0).abs() < 3.0,
            "authored, the hull stands 7.23 m behind its wreck: {alo:?} against {wlo:?}"
        );
        assert!((alo[1] + 44.0).abs() < 0.5, "and its wheels sink 0.44 m");
        for axis in [0, 2] {
            assert!(
                (rlo[axis] - wlo[axis]).abs() < 3.0 && (rhi[axis] - whi[axis]).abs() < 3.0,
                "realigned, axis {axis}: {rlo:?}..{rhi:?} against the wreck {wlo:?}..{whi:?}"
            );
        }
        assert!(rlo[1].abs() < 0.5, "its wheels on the floor: {rlo:?}");
        // The roof parts it carries rest on its roof (373 authored, +44).
        let (glo, _) = drawn_box(&authored, "SIG2ARE1", hull + 2);
        assert!(
            (glo[1] - (373.0 + 44.0)).abs() < 0.5,
            "a roof part at {glo:?}"
        );
        // Nothing else moved.
        assert_eq!(
            drawn_box(&authored, "SIG2ARE1", hull + 2),
            drawn_box(&realigned, "SIG2ARE1", hull + 2)
        );
    }
    assert_eq!(authored.faces.len(), realigned.faces.len());
    assert_eq!(simulated(&authored), simulated(&realigned));
}

/// The colliders a placement contributes, by its pair.
fn colliders(
    world: &MissionWorld,
    resource: &str,
    key: i16,
) -> Vec<mercs_sim::projectiles::Target> {
    world
        .scenery
        .iter()
        .zip(&world.scenery_keys)
        .filter(|(_, pair)| pair.0 == resource && pair.1 == key)
        .map(|(target, _)| *target)
        .collect()
}

/// `v` moved by `shift`.
fn moved(v: Vector3, shift: [f32; 3]) -> Vector3 {
    Vector3 {
        x: v.x + shift[0],
        y: v.y + shift[1],
        z: v.z + shift[2],
    }
}

fn near(a: Vector3, b: Vector3) -> bool {
    (a.x - b.x).abs() < 0.05 && (a.y - b.y).abs() < 0.05 && (a.z - b.z).abs() < 0.05
}

/// **The volumes follow the drawn hull** (wave 5, A5; the owner's Q1, "they
/// should follow the drawn hull"), the default in both presets: the hull's
/// collider and body sphere move by exactly the shift its faces move by, its
/// faces are where wave 4 drew them, and nothing else in the world moves. A
/// shot along the hull's drawn front, 1 m in from its nose, stops on it; as
/// authored, and as wave 4 left it, the same shot passes through the
/// drawing, because the box stood 7.23 m back.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2s_vehicle_hull_is_shot_and_stood_on_where_it_is_drawn() {
    let bytes = archive();
    let authored = sig2(&bytes, AssembleOptions::AUTHORED);
    let drawing_only = sig2(&bytes, DRAWING_ONLY);
    // The hull's correction alone: sig2's power plant, settled by default
    // since W10, is held as authored so the two worlds differ only by the
    // hull (the plant has its own test, `structure_footing`).
    let corrected = sig2(
        &bytes,
        AssembleOptions {
            settle_structures: mercs_app::world_repairs::Footings::Authored,
            ..AssembleOptions::default()
        },
    );
    // The drawing is wave 4's, face for face.
    assert_eq!(corrected.realigned, drawing_only.realigned);
    assert_eq!(corrected.faces.len(), drawing_only.faces.len());
    for (a, b) in corrected.faces.iter().zip(&drawing_only.faces) {
        assert_eq!(a.positions, b.positions);
    }
    // Wave 4's volumes were the archive's, and the correction's are not.
    assert_eq!(simulated(&drawing_only), simulated(&authored));
    assert_ne!(simulated(&corrected), simulated(&authored));
    let mut hulls = 0;
    for realigned in &corrected.realigned {
        let (resource, key, shift) = (&realigned.resource, realigned.key, realigned.shift);
        assert!(
            shift[0].abs() > 700.0,
            "{resource}#{key} moved by {shift:?}"
        );
        let before = colliders(&authored, resource, key);
        let after = colliders(&corrected, resource, key);
        assert!(!before.is_empty(), "{resource}#{key} stops shots");
        assert_eq!(before.len(), after.len());
        for (b, a) in before.iter().zip(&after) {
            assert!(near(moved(b.min, shift), a.min), "{b:?} -> {a:?}");
            assert!(near(moved(b.max, shift), a.max));
            assert!(near(moved(b.sphere_centre, shift), a.sphere_centre));
            assert!((b.sphere_radius - a.sphere_radius).abs() < 0.05);
        }
        let pair = (resource.clone(), key);
        let (b, a) = (&authored.bodies[&pair], &corrected.bodies[&pair]);
        assert!(near(moved(b.centre, shift), a.centre), "the body sphere");
        // The frame and origin are already the wreck's: they stay.
        assert_eq!(
            authored.placement_origins.get(&pair),
            corrected.placement_origins.get(&pair)
        );
        assert_eq!(
            authored.placement_frames.get(&pair),
            corrected.placement_frames.get(&pair)
        );
        // **The shot.** Across the hull, 1 m in from the drawn nose, at
        // half its height.
        let (lo, hi) = drawn_box(&corrected, resource, key);
        let x = if shift[0] < 0.0 {
            lo[0] + 100.0
        } else {
            hi[0] - 100.0
        };
        let y = (lo[1] + hi[1]) / 2.0;
        let from = Vector3 {
            x,
            y,
            z: lo[2] - 2_000.0,
        };
        let to = Vector3 {
            x,
            y,
            z: hi[2] + 2_000.0,
        };
        let hits = |world: &MissionWorld| {
            colliders(world, resource, key).iter().any(|target| {
                mercs_sim::projectiles::segment_hit(from, to, target, &world.scenery_polygons)
                    .is_some()
            })
        };
        assert!(
            hits(&corrected),
            "{resource}#{key}: the shot stops on the drawn hull"
        );
        assert!(
            !hits(&authored),
            "{resource}#{key}: authored, it passes through the drawing"
        );
        assert!(
            !hits(&drawing_only),
            "{resource}#{key}: and as wave 4 left it"
        );
        hulls += 1;
    }
    assert_eq!(hulls, 2, "both of sig2scn1's vehicles");
    // Nothing but the two hulls' colliders and bodies moved.
    let others = |world: &MissionWorld| -> Vec<String> {
        world
            .scenery
            .iter()
            .zip(&world.scenery_keys)
            .filter(|(_, pair)| {
                !corrected
                    .realigned
                    .iter()
                    .any(|r| r.resource == pair.0 && r.key == pair.1)
            })
            .map(|(target, pair)| format!("{pair:?}{target:?}"))
            .collect()
    };
    assert_eq!(others(&corrected), others(&authored));
}

/// **`mcc4are1`'s `V_BFLEEF`** takes the same correction: the census's other
/// placement of the model. Its collider moves by its own shift.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn mcc4s_vehicle_hull_follows_too() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes: Vec<String> = assembly::mission_scenes(&resources)
        .into_iter()
        .filter(|name| {
            assembly::closure_of(&resources, name)
                .iter()
                .any(|(resource, _)| resource.eq_ignore_ascii_case("mcc4are1"))
        })
        .collect();
    assert!(!scenes.is_empty(), "a mission places mcc4are1");
    for name in &scenes {
        let authored = scene(&bytes, name, AssembleOptions::AUTHORED);
        let corrected = scene(&bytes, name, AssembleOptions::default());
        let hull: Vec<_> = corrected
            .realigned
            .iter()
            .filter(|r| r.resource == "MCC4ARE1")
            .collect();
        assert!(!hull.is_empty(), "{name}: mcc4are1's V_BFLEEF is realigned");
        for realigned in hull {
            let pair = (realigned.resource.clone(), realigned.key);
            println!(
                "{name} {}#{}: origin {:?}, shift {:?}",
                realigned.resource,
                realigned.key,
                corrected.placement_origins.get(&pair),
                realigned.shift
            );
            let before = colliders(&authored, &realigned.resource, realigned.key);
            let after = colliders(&corrected, &realigned.resource, realigned.key);
            assert_eq!(before.len(), after.len());
            for (b, a) in before.iter().zip(&after) {
                assert!(near(moved(b.min, realigned.shift), a.min), "{name}");
            }
        }
    }
}
