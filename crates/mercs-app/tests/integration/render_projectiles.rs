//! The shipped projectile library, and a laser and a missile drawn in flight
//! with the light and the glow they throw.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --test integration render_projectiles:: -- --ignored --nocapture
//! ```
//!
//! A projectile was a yellow cube in this project. These pin the joints the
//! original's drawing rests on: the `BTHG` library binds 207 slots over
//! nineteen models to the thirteen weapon types in the counts the census
//! records, the pool allocates a shot the slot of its own type, the slot's
//! model rasterises where the shot is and along its velocity, and the light
//! and the glow reach the frame. The picture is for refutation only.

use crate::common::archive;
use mercs_app::effects as effect_models;
use mercs_app::projectiles;
use mercs_assets::effects as effect_library;
use mercs_assets::mission_runtime as assembly;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer, Lighting};
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{ProjectilePool, Spawn, SpawnOutcome};

/// The one effect library any shipped scene includes.
const LIBRARY: &str = "mw2_sht1";

fn library(bytes: &[u8]) -> effect_library::EffectLibrary {
    let resources = assembly::bwd_resources(bytes);
    effect_library::projectile_library(&assembly::closure_of(&resources, LIBRARY))
}

fn spawn(weapon_type: i32, position: Vector3, velocity: Vector3) -> Spawn {
    Spawn {
        target: None,
        position,
        velocity,
        acceleration: Vector3::default(),
        damage: 1.0,
        heat_payload: 0.0,
        source: 1,
        impact_effect: -1,
        lifetime_ticks: 1_000,
        cadence_remainder: 0,
        weapon_type,
        streak: false,
        carries_light: true,
    }
}

/// The library's census: 207 slots, nineteen models, the per-type counts,
/// and what each type's model is.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_projectile_library_binds_the_thirteen_types_as_the_census_records() {
    let bytes = archive();
    let library = library(&bytes);
    assert!(library.issues.is_empty(), "{:?}", library.issues);
    assert_eq!(library.slots.len(), 207);
    let per_type: Vec<usize> = (0..=12).map(|t| library.slots_for(t)).collect();
    assert_eq!(per_type, vec![11, 11, 11, 32, 48, 32, 8, 6, 32, 8, 5, 0, 3]);
    assert!(
        library
            .slots
            .iter()
            .all(|slot| slot.image_registry_id.is_none()),
        "no projectile binding names a frame set"
    );

    let models = effect_models::assemble(&bytes, &library);
    assert_eq!(models.models.len(), 19);
    assert_eq!(models.unresolved_slots(), 0);

    // What each type draws: geometry or sprite tags, and a flat first face
    // or not, which is what decides its light's colour.
    let first_slot = |weapon_type: usize| {
        (0..library.slots.len())
            .find(|slot| library.slots[*slot].effect_index == weapon_type)
            .expect("a bound slot")
    };
    let describe = |weapon_type: usize| {
        let model = models.slot(first_slot(weapon_type)).expect("a model");
        let first = model.faces.first().expect("a face");
        (
            model.geometry().count(),
            model.sprites.len(),
            mercs_formats::poly::SurfaceWord::new(first.surface_word).class(),
        )
    };
    use mercs_formats::poly::SurfaceClass::{Class0, Class3, Class4};
    assert_eq!(
        describe(0),
        (6, 0, Class4),
        "large laser: a flat-coloured box"
    );
    assert_eq!(describe(1), (6, 0, Class4), "medium laser");
    assert_eq!(describe(2), (6, 0, Class4), "small laser");
    assert_eq!(describe(3).2, Class4, "SRM: a body with a flat first face");
    assert_eq!(describe(4), describe(3), "the LRM shares the SRM's model");
    assert_eq!(describe(5), (15, 0, Class0), "ballistic: a line");
    assert_eq!(describe(6), (0, 2, Class3), "PPC: a sprite tag");
    assert_eq!(describe(7), (0, 2, Class3), "gauss: a sprite tag");
    assert_eq!(describe(8), (0, 2, Class3), "flamer: a sprite tag");
    assert_eq!(describe(9).2, Class4, "torpedo");
    assert_eq!(describe(10).2, Class4, "ArrowIV");
    assert_eq!(describe(12).2, Class4, "NARC");

    // The lasers are long along Z and thin across, before the node turns
    // them onto the shot.
    let laser = models.slot(first_slot(0)).expect("the large laser");
    let extent = laser
        .faces
        .iter()
        .flat_map(|face| face.corners[..face.corner_count].iter())
        .fold([0.0f32; 3], |acc, c| {
            [
                acc[0].max(c.x.abs()),
                acc[1].max(c.y.abs()),
                acc[2].max(c.z.abs()),
            ]
        });
    assert!(
        extent[2] > 1_000.0 && extent[0] < 20.0 && extent[1] < 20.0,
        "{extent:?}"
    );
}

/// A laser and a missile in flight draw their own models where the pool put
/// them, turned along their velocity, and the light and the glow reach the
/// frame.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_laser_and_a_missile_in_flight_draw_their_models_with_their_light() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, LIBRARY);
    let world = mercs_app::world::assemble(&bytes, &closure);
    let appearance = projectiles::appearance(&bytes, &closure, &world);
    assert_eq!(appearance.slot_count, 207);
    assert_eq!(appearance.types.len(), 207);

    let mut pool = ProjectilePool::new();
    pool.bind(appearance.types.iter().copied());
    let laser = spawn(
        0,
        Vector3 {
            x: -800.0,
            y: 600.0,
            z: 0.0,
        },
        Vector3 {
            x: 280.0,
            y: 0.0,
            z: 0.0,
        },
    );
    let missile = spawn(
        4,
        Vector3 {
            x: 800.0,
            y: 600.0,
            z: 0.0,
        },
        Vector3 {
            x: 0.0,
            y: 0.0,
            z: 100.0,
        },
    );
    let SpawnOutcome::Created(laser_slot) = pool.spawn(laser) else {
        panic!("the laser has a slot");
    };
    let SpawnOutcome::Created(missile_slot) = pool.spawn(missile) else {
        panic!("the missile has a slot");
    };
    assert_eq!(pool.entry_type(laser_slot), Some(0));
    assert_eq!(pool.entry_type(missile_slot), Some(4));
    println!("laser in slot {laser_slot}, missile in slot {missile_slot}");

    // The faces, as the client pushes them: the model at the position,
    // turned onto the velocity.
    // The bolt draws in the palette entry its first corner's V slot names
    // (33 on this map), not in its face word's low byte, which is 0xF0 on
    // every bolt and the grey ramp's black.
    let laser_model = appearance.models.slot(laser_slot).expect("a model");
    let laser_entry = appearance.flat_indices[laser_model][0].expect("a flat first face");
    assert_ne!(
        laser_entry, 0xF0,
        "the bolt's colour is not the word's byte"
    );
    let mut palette = [[0u8; 3]; 256];
    palette[usize::from(laser_entry)] = [252, 40, 40];
    let (mut faces, mut sprites) = (Vec::new(), Vec::new());
    for (slot, projectile) in pool.live_entries() {
        let model = appearance.models.slot(slot).expect("a model");
        appearance.models.push_placed(
            model,
            projectiles::to_vec3(projectile.position),
            &projectiles::orientation(projectile.velocity),
            None,
            &mut faces,
            &mut sprites,
        );
        appearance.recolour(model, &mut faces, Some(&palette));
    }
    assert!(!faces.is_empty(), "both models are geometry");
    assert_eq!(
        faces[0].albedo,
        [252, 40, 40],
        "the laser draws in the entry its vertex names, {laser_entry}"
    );
    // The laser's faces lie along X now, not Z: turned onto the shot.
    let laser_faces: Vec<_> = faces.iter().take(6).collect();
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for face in &laser_faces {
        for corner in &face.positions[..face.corners] {
            for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                lo[axis] = lo[axis].min(value);
                hi[axis] = hi[axis].max(value);
            }
        }
    }
    println!("laser box {lo:?}..{hi:?}");
    assert!(hi[0] - lo[0] > 1_000.0, "long along its flight");
    assert!(hi[2] - lo[2] < 40.0, "thin across it");

    let lights: Vec<raster::PointLight> = pool
        .live_entries()
        .map(|(slot, projectile)| raster::PointLight {
            position: projectiles::to_vec3(projectile.position),
            radius: mercs_sim::projectiles::LIGHT_RADIUS,
            colour: projectiles::light_colour(appearance.slot_flat_colour(slot), None),
            falloff: false,
        })
        .collect();
    assert_eq!(lights.len(), 2);
    let glows: Vec<raster::GroundGlow> = pool
        .live_entries()
        .map(|(slot, projectile)| raster::GroundGlow {
            rim_heights: None,
            centre: Vec3::new(projectile.position.x, 0.0, projectile.position.z),
            size: mercs_sim::projectiles::MARK_SIZE,
            colour: projectiles::glow_colour(appearance.slot_flat_colour(slot), None),
        })
        .collect();

    // A floor to catch the light and the glow, seen from above and behind.
    let floor = raster::Face::triangle(
        [
            Vec3::new(-4_000.0, 0.0, 4_000.0),
            Vec3::new(4_000.0, 0.0, 4_000.0),
            Vec3::new(0.0, 0.0, -4_000.0),
        ],
        [120, 120, 120],
    );
    let (width, height) = (640u32, 480u32);
    let eye = Vec3::new(0.0, 2_500.0, 4_000.0);
    let view = Mat4::look_at(eye, Vec3::new(0.0, 300.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
    let projection = Mat4::perspective(
        60f32.to_radians(),
        width as f32 / height as f32,
        50.0,
        50_000.0,
    );
    let mvp = projection.multiply(view);

    let draw = |lights: &[raster::PointLight], glows: &[raster::GroundGlow]| {
        let mut frame = Framebuffer::new(width, height);
        frame.clear([16, 16, 24, 255]);
        let mut all = vec![floor];
        all.extend(faces.iter().copied());
        let sun = Lighting {
            direction: Vec3::new(0.0, -1.0, 0.0),
            ambient: 0.1,
            dynamic: lights,
            ..Lighting::default()
        };
        let stats = raster::draw_faces(&mut frame, mvp, &all, sun, &world.images);
        raster::draw_sprites(&mut frame, mvp, &sprites, &world.images);
        raster::draw_glows(&mut frame, mvp, glows);
        (frame, stats)
    };
    let (dark, stats) = draw(&[], &[]);
    let (lit, _) = draw(&lights, &glows);
    println!("{stats:?}");
    assert!(stats.rasterised > 6, "the floor and the laser at least");
    let brighter = dark
        .colour
        .iter()
        .zip(&lit.colour)
        .filter(|(before, after)| after[1] > before[1])
        .count();
    println!("{brighter} pixels brightened by the lights and the glows");
    assert!(brighter > 1_000, "the light and the glows reach the floor");

    if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
        std::fs::create_dir_all(&directory).expect("output directory");
        let path = std::path::Path::new(&directory).join("projectiles.png");
        std::fs::write(
            &path,
            mercs_render::png::encode_rgba(lit.width, lit.height, &lit.colour),
        )
        .expect("write the frame");
        println!("wrote {}", path.display());
    }
}

/// Each weapon type's model placed as the client places a shot at the
/// origin flying along `+Z`: its faces' corners and its sprite tags'
/// anchors and markers, in world space.
fn placed_along_z(
    appearance: &projectiles::ProjectileAppearance,
    weapon_type: i32,
    orientation: &mercs_sim::effects::Orientation,
) -> (Vec<Vec<Vec3>>, Vec<(Vec3, Vec3)>) {
    let slot = appearance
        .types
        .iter()
        .position(|t| *t == weapon_type)
        .expect("a slot of the type");
    let model = appearance.models.slot(slot).expect("a model");
    let (mut faces, mut sprites) = (Vec::new(), Vec::new());
    appearance.models.push_placed(
        model,
        Vec3::new(0.0, 0.0, 0.0),
        orientation,
        None,
        &mut faces,
        &mut sprites,
    );
    (
        faces
            .iter()
            .map(|face| face.positions[..face.corners].to_vec())
            .collect(),
        sprites
            .iter()
            .map(|sprite| (sprite.anchor, sprite.marker))
            .collect(),
    )
}

/// **Every projectile model flies nose first**, as the original draws it.
///
/// The original turns a projectile's node so the model's authored `+Z` lies
/// along the flight (16-bit `0x1006DFBE` at the creator, `0x10011D34` at the
/// seeker's tail, both through `0x1005AACC`), and every projectile model is
/// authored nose (or bolt head) at `+Z`: `ARROW4`'s cone apex at authored
/// z = 464 with its fins about z = -51..60, the missile's tip at z = 0 with
/// its exhaust behind, the bolts and the tracer from z = 0 back. The models
/// are built with the scene basis, which negates Z, so the client must give
/// them the half-turn the chassis get (`chassis_model::to_world_axes`).
///
/// A shot at the origin flies along `+Z`: the Arrow IV's apex (the corner on
/// the axis farthest from the origin) must lie ahead of every fin corner
/// (those more than a metre off the axis), and the missile's, the bolts' and
/// the tracer's corners at or behind the shot's point. The sprite tags of
/// the PPC, the gauss and the flamer stay the same squares where the plain
/// aim puts them (the flamer's within its authored 2-unit offset).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_projectile_model_flies_nose_first() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, LIBRARY);
    let world = mercs_app::world::assemble(&bytes, &closure);
    let appearance = projectiles::appearance(&bytes, &closure, &world);
    let velocity = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 100.0,
    };
    let orientation = projectiles::orientation(velocity);
    let (pitch, yaw) = mercs_sim::projectiles::aim_degrees(velocity);
    let plain = mercs_sim::effects::Orientation::aimed(pitch, yaw);

    let radial = |c: &Vec3| c.x.hypot(c.y);
    for weapon_type in [0, 1, 2, 3, 4, 5, 9, 10, 12] {
        let (faces, _) = placed_along_z(&appearance, weapon_type, &orientation);
        let corners: Vec<Vec3> = faces.iter().flatten().copied().collect();
        let (lo, hi) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| {
            (lo.min(c.z), hi.max(c.z))
        });
        let on_axis = corners
            .iter()
            .filter(|c| radial(c) < 1.0)
            .map(|c| c.z)
            .fold(None, |far: Option<f32>, z| match far {
                Some(f) if f.abs() >= z.abs() => Some(f),
                _ => Some(z),
            });
        let widest = corners.iter().map(radial).fold(0.0f32, f32::max);
        println!(
            "type {weapon_type:2}: {} faces, z {lo:8.1} .. {hi:8.1}, farthest on the axis {on_axis:?}, widest {widest:.1}",
            faces.len()
        );
    }

    // The Arrow IV: the apex ahead of every fin.
    let (arrow, _) = placed_along_z(&appearance, 10, &orientation);
    let corners: Vec<Vec3> = arrow.iter().flatten().copied().collect();
    let apex = corners
        .iter()
        .filter(|c| radial(c) < 1.0)
        .copied()
        .max_by(|a, b| a.z.abs().total_cmp(&b.z.abs()))
        .expect("the apex lies on the axis");
    let fins = corners
        .iter()
        .filter(|c| radial(c) > 100.0)
        .map(|c| c.z)
        .fold(f32::MIN, f32::max);
    println!("Arrow IV: apex at z {:.1}, fins up to z {fins:.1}", apex.z);
    assert!(fins > f32::MIN, "the Arrow IV has fins");
    assert!(
        apex.z > fins,
        "the Arrow IV's nose (z {:.1}) leads its fins (up to z {fins:.1})",
        apex.z
    );

    // The missile (SRM and LRM share it), the three bolts and the tracer
    // trail the shot's point.
    for weapon_type in [0, 1, 2, 3, 4, 5] {
        let (faces, _) = placed_along_z(&appearance, weapon_type, &orientation);
        let ahead = faces.iter().flatten().map(|c| c.z).fold(f32::MIN, f32::max);
        assert!(
            ahead <= 1.0,
            "type {weapon_type}'s model trails the shot's point, its foremost corner at z {ahead:.1}"
        );
    }

    // The sprite tags of the PPC, the gauss and the flamer: each tag's
    // anchor-to-marker edge stays vertical and the same length, so the card
    // is the same square, and it stands within 4 units (4 cm) of where the
    // plain aim stood it. The PPC's and the gauss's tags lie on the vertical
    // axis and do not move at all; the flamer's is authored 2 units off it,
    // and the half-turn takes that offset to the authored side, as the
    // chassis' conversion takes every authored X.
    for weapon_type in [6, 7, 8] {
        let (_, turned) = placed_along_z(&appearance, weapon_type, &orientation);
        let (_, aimed) = placed_along_z(&appearance, weapon_type, &plain);
        assert!(!turned.is_empty(), "type {weapon_type} is a sprite tag");
        println!("type {weapon_type}: tags {turned:?}, under the plain aim {aimed:?}");
        for ((a, m), (pa, pm)) in turned.iter().zip(&aimed) {
            let edge = m.minus(*a);
            let plain_edge = pm.minus(*pa);
            assert!(
                edge.x.abs() < 1e-3 && edge.z.abs() < 1e-3,
                "type {weapon_type}'s tag edge stays vertical: {edge:?}"
            );
            assert!(
                (edge.length() - plain_edge.length()).abs() < 1e-3,
                "type {weapon_type}'s card keeps its side"
            );
            let moved = a.minus(*pa).length();
            assert!(
                moved <= 4.0 + 1e-3,
                "type {weapon_type}'s tag moves {moved:.2} units"
            );
            if weapon_type != 8 {
                assert!(moved < 1e-3, "type {weapon_type}'s tag stays put");
            }
        }
    }
}
