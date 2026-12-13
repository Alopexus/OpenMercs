//! Drives a Mech built from original data through an original world and draws
//! what it sees, with the HUD over it.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --test integration render_cockpit:: -- --ignored --nocapture
//! ```
//!
//! This is the M3 gate assembled end to end: an original `MEK` and its chassis
//! `BWD` become a `ChassisSpec`, the Mech drives and fires inside an original
//! world, its projectiles land, and the frame is drawn from where the Mech
//! actually is.
//!
//! The image is for **refutation only**; a frame that looks right confirms
//! nothing. What it is good for is the class of fault that leaves every count
//! correct, and it earned its place twice here: the first frame had no ground
//! at all, and its HUD drew every bar's label on top of the bar above it.
//! Neither showed in a count.
//!
//! One artefact in the image is expected and is **not** a fault in anything
//! this test exercises. Objects placed at world `Y = 0` have base faces
//! coplanar with the ground quad, so they stipple where the two fight for the
//! depth buffer. That is a property of drawing a flat ground plane through the
//! same depth buffer as the objects standing on it, and it belongs to whatever
//! replaces the prototype rasteriser.

use std::collections::HashMap;

use crate::common::archive_if_set;
use mercs_assets::chassis;
use mercs_assets::mesh::{self, Basis};
use mercs_assets::scene;
use mercs_formats::bwd_scene;
use mercs_formats::{bwd, mek, poly, prj_directory};
use mercs_render::camera::{self, ViewMode, ViewSubject};
use mercs_render::hud;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer, Lighting, Triangle};
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::movement::ClassicGravity;
use mercs_sim::projectiles::{ProjectilePool, Spawn, Target};
use mercs_sim::weapons::WeaponClass;

/// Every `(chassis, configuration)` pair the archive's spawn records author, in
/// first-seen order, upper-cased.
///
/// This is the authored binding between the two namespaces. It replaces the
/// three-letter-prefix heuristic this test used to pair them with, which agrees
/// with the authored pairs on only 23 of 91.
fn authored_pairs(bytes: &[u8]) -> Vec<(String, String)> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let mut seen = std::collections::BTreeSet::new();
    let mut pairs = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(records) = bwd::actor_spawn_records(content, &file) else {
            continue;
        };
        for record in records {
            let pair = (
                record.resource_name.to_ascii_uppercase(),
                record.configuration_name.to_ascii_uppercase(),
            );
            if seen.insert(pair.clone()) {
                pairs.push(pair);
            }
        }
    }
    pairs
}

/// The catalog is compiled into the simulation module rather than stored in the
/// archive, and binding a chassis's weapon codes to it is separate work. One
/// representative energy weapon stands in, carrying `cerLLAS`'s own recovered
/// figures throughout — 108 recycle, 60 cadence, 280 units a tick — so every
/// quantity this drives is a recovered one even though the binding is not built.
fn stand_in_catalog(_class: u32) -> Option<WeaponClass> {
    Some(WeaponClass {
        recycle_ticks: 108,
        cadence_ticks: 60,
        projectiles_per_cycle: 1,
        heat_per_shot: 6.0,
        target_heat_payload: 0.0,
        damage_per_projectile: 8.0,
        lifetime_ticks: 1_705,
        projectile_speed: 280.0,
        minimum_range_units: 0.0,
        maximum_range_units: f32::MAX,
        falls_under_gravity: false,
        guided: false,
        ammunition_per_ton: -1,
        player_selectable: true,
        repeats_on_hold: true,
        // A fixture weapon is silent: the recovered rule is that a
        // non-positive resource means the firing path plays nothing.
        sound_resource: 0,
        sound_once_per_cycle: true,
        // A fixture spawns no effect; -1 is what NARC authors.
        impact_effect: -1,
        muzzle_effects: [-1, -1],
        weapon_type: 0,
    })
}

fn albedo_for(class_nibble: u8) -> [u8; 3] {
    const PALETTE: [[u8; 3]; 8] = [
        [188, 190, 196],
        [196, 132, 78],
        [104, 158, 196],
        [150, 186, 116],
        [200, 182, 104],
        [172, 112, 164],
        [116, 188, 180],
        [204, 106, 106],
    ];
    PALETTE[usize::from(class_nibble) % PALETTE.len()]
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_mech_built_from_original_data_drives_fires_and_is_drawn() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };

    // --- The chassis, from original data ------------------------------------

    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");
    let mgeo_group = prj_directory::parse_group(&bytes, "MGEO").expect("MGEO group should parse");
    let mek_group = prj_directory::parse_group(&bytes, "MEK").expect("MEK group should parse");

    let mut definitions = HashMap::new();
    for symbol in &mgeo_group.symbols {
        let Some(entry) = mgeo_group
            .resources
            .iter()
            .find(|e| e.id == symbol.resource_id)
        else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        if let Some(record) = chassis::model_definition(content) {
            definitions.insert(symbol.name.to_ascii_uppercase(), record);
        }
    }
    let lookup = |name: &str| definitions.get(&name.to_ascii_uppercase()).copied();

    // **How a `MEK` configuration binds to its chassis `BWD` is authored**, in the
    // `GPS\0` actor-spawn record: `+0x24` names the chassis and `+0x2D` names the
    // configuration, and all 91 shipped pairs resolve in their respective groups.
    // See `docs/formats/bwd-actor-spawn.md`.
    //
    // This test used to pair them on a three-letter prefix with exactly one match,
    // which was explicitly not a claim about the engine. It no longer needs to
    // guess: the prefix agrees on only 23 of the 91 authored pairs, so the
    // heuristic was wrong about most of them.
    let bwd_names: Vec<(String, u16)> = bwd_group
        .symbols
        .iter()
        .map(|s| (s.name.to_ascii_uppercase(), s.resource_id))
        .collect();
    let mek_ids: std::collections::BTreeMap<String, u16> = mek_group
        .symbols
        .iter()
        .map(|s| (s.name.to_ascii_uppercase(), s.resource_id))
        .collect();
    let authored = authored_pairs(&bytes);
    println!("{} authored (chassis, configuration) pairs", authored.len());
    let mut built = None;
    for (chassis_name, name) in &authored {
        let (Some(bwd_id), Some(mek_id)) = (
            bwd_names
                .iter()
                .find(|(n, _)| n == chassis_name)
                .map(|(_, id)| *id),
            mek_ids.get(name).copied(),
        ) else {
            continue;
        };
        let chassis_name = chassis_name.clone();
        let name = name.clone();
        let Some(mek_entry) = mek_group.resources.iter().find(|e| e.id == mek_id) else {
            continue;
        };
        let Some(bwd_entry) = bwd_group.resources.iter().find(|e| e.id == bwd_id) else {
            continue;
        };
        let (Ok(mek_content), Ok(bwd_content)) = (
            prj_directory::resource_content(&bytes, mek_entry),
            prj_directory::resource_content(&bytes, bwd_entry),
        ) else {
            continue;
        };
        let Ok(config) = mek::parse(mek_content) else {
            continue;
        };
        let Ok(actor) = chassis::actor_data_from_bwd(bwd_content, &lookup) else {
            continue;
        };
        // A Mech, not a turret or an aircraft: raw class 1, and jets to show.
        if actor.actor_class != 1 || config.jump <= 0 || config.weapons.is_empty() {
            continue;
        }
        if let Ok((spec, report)) = chassis::from_mek(&config, &stand_in_catalog, actor) {
            built = Some((chassis_name, name, spec, report, actor));
            break;
        }
    }
    let (name, variant, spec, report, actor) =
        built.expect("the archive should hold a jump-capable Mech");
    println!(
        "chassis {name} from configuration {variant}: {} tons, movement {}, jump {}, cooling {}",
        spec.tonnage, spec.movement, spec.jump, spec.base_cooling
    );
    println!(
        "  actor class {}, torso pan limit {} degrees, {} weapons",
        actor.actor_class,
        actor.torso_pan_limit_degrees,
        spec.weapons.len()
    );
    assert!(
        report.unresolved_weapon_classes.is_empty(),
        "the stand-in catalog resolves everything"
    );
    assert_eq!(actor.actor_class, 1);
    assert!(
        actor.torso_pan_limit_degrees > 0.0,
        "a Mech should be able to turn its torso"
    );

    // --- The world ----------------------------------------------------------

    let poly_group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group should parse");
    let poly_by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        poly_group.resources.iter().map(|r| (r.id, r)).collect();

    let mut best: Option<bwd_scene::SceneResolution> = None;
    for entry in &bwd_group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        // A world uses the *block* placement language; a resource with
        // placements but no blocks is the model-state selector.
        if resolved.blocks.is_empty() {
            continue;
        }
        let placed = |r: &bwd_scene::SceneResolution| {
            r.placements
                .iter()
                .filter(|p| p.record.geometry_id > 0)
                .count()
        };
        if placed(&resolved) > best.as_ref().map_or(0, placed) {
            best = Some(resolved);
        }
    }
    let resolution = best.expect("the archive should hold a placed world");
    let assembled = scene::assemble(&resolution, Basis::RightHandedNegatedZ, |id| {
        let entry = poly_by_id.get(&u16::try_from(id).ok()?)?;
        let content = prj_directory::resource_content(&bytes, entry).ok()?;
        let resource = poly::parse(content).ok()?;
        Some(mesh::build(&resource, Basis::RightHandedNegatedZ))
    });
    assert_eq!(assembled.unresolved_geometry(), 0);

    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut triangles = Vec::with_capacity(assembled.triangle_count());
    for instance in &assembled.instances {
        for v in &instance.vertices {
            for (i, c) in [v.x, v.y, v.z].into_iter().enumerate() {
                lo[i] = lo[i].min(c);
                hi[i] = hi[i].max(c);
            }
        }
        for t in &instance.triangles {
            let fetch = |i: u32| {
                instance
                    .vertices
                    .get(i as usize)
                    .map(|v| Vec3::new(v.x, v.y, v.z))
            };
            if let (Some(a), Some(b), Some(c)) = (
                fetch(t.indices[0]),
                fetch(t.indices[1]),
                fetch(t.indices[2]),
            ) {
                triangles.push(Triangle {
                    positions: [a, b, c],
                    albedo: albedo_for(t.class.nibble()),
                });
            }
        }
    }

    // The ground: one flat quad at world Y = 0, which is the whole of it. The
    // first render of this view had none, and a cockpit looking at objects
    // floating over a void is exactly the kind of thing counts do not catch.
    let ground_extent = (hi[0] - lo[0]).max(hi[2] - lo[2]);

    // --- Drive it -----------------------------------------------------------

    let mut mech = MechState::new(spec.clone(), ClassicGravity::MULTIPLIER_ONE);
    let mut pool = ProjectilePool::new();
    // Start over the middle of the world, where there is something to look at.
    let start_z = (lo[2] + hi[2]) * 0.5;
    mech.position.x = (lo[0] + hi[0]) * 0.5;
    mech.position.z = start_z;

    // Held for the whole run, so the torso settles once and the aim then stays
    // put while the Mech shoots along it.
    let aiming = MechInput {
        torso_pan: 12.0,
        torso_tilt: -6.0,
        selected_weapon: Some(0),
        ..MechInput::default()
    };

    // Drive. At this chassis's capacity that covers a good part of the world,
    // which is the point: a camera that did not follow would give itself away.
    let mut fired = 0usize;
    let mut landed = 0usize;
    for _ in 0..300 {
        mech.step(
            &MechInput {
                throttle: 0.85,
                ..aiming
            },
            1,
        );
    }
    // Coast to a stop before anything is placed. The drive response is a
    // 50-tick time constant, so a Mech that merely stopped commanding throttle
    // is still travelling hundreds of units a tick, and a launch point moving
    // under the shots would be testing the coast rather than the aim.
    for _ in 0..300 {
        mech.step(&aiming, 1);
    }
    let driven = mech.position.z - start_z;

    // Something downrange, placed along the **torso** aim rather than the drive
    // heading, because that is where a shot goes. Anything else would be
    // testing that the two happen to agree.
    let aim = mech.torso_articulation();
    let range = 40_000.0f32;
    let direction = camera::direction(mech.torso_heading_degrees(), aim.pitch);
    // Generous, because the Mech coasts to a stop while it shoots and the launch
    // point drifts. This is a phantom to shoot at rather than a Mech, so it takes
    // the caller-supplied cube rather than a measured chassis box.
    let dummy = Target::cube(
        2,
        mercs_sim::movement::Vector3 {
            x: mech.position.x + direction.x * range,
            y: mech.position.y + direction.y * range,
            z: mech.position.z + direction.z * range,
        },
        3_000.0,
    );

    // Stand and fire, then jump, so the HUD has a spent charge to show.
    for tick in 0..1_400 {
        mech.step(
            &MechInput {
                fire: tick < 1_100,
                jump: tick >= 1_100,
                // Under way again at the end, so the throttle gauge has a value
                // to show in the frame that gets drawn.
                throttle: if tick >= 1_100 { 0.6 } else { 0.0 },
                ..aiming
            },
            1,
        );
        for shot in &mech.last_shots {
            fired += 1;
            pool.spawn(Spawn {
                target: None,
                position: shot.origin,
                // **Speed is recovered** — weapon record `+0x3C` — so the shot
                // carries its own velocity and this no longer picks one.
                velocity: shot.velocity,
                acceleration: shot.acceleration,
                damage: shot.damage,
                heat_payload: shot.heat_payload,
                source: 1,
                impact_effect: shot.impact_effect,
                lifetime_ticks: shot.lifetime_ticks,
                cadence_remainder: shot.cadence_remainder,
                weapon_type: 0,
                streak: false,
                carries_light: false,
            });
        }
        landed += pool.update(1, &[dummy]).impacts.len();
    }

    println!(
        "drove {driven:.0} units; now at {:?}, heading {:.1}, heat {:.1}, charge {}",
        (mech.position.x, mech.position.y, mech.position.z),
        mech.heading_degrees,
        mech.heat.current,
        mech.jump_fuel
    );
    println!(
        "fired {fired}, landed {landed}, pool refused {}",
        pool.refused_spawns
    );

    assert!(
        driven > 1_000.0,
        "the Mech should have driven, not {driven}"
    );
    assert!(fired > 0, "it should have fired");
    assert!(landed > 0, "and something should have arrived");
    assert!(mech.heat.current > 0.0, "firing produces heat");
    assert!(
        mech.jump_fuel < mercs_sim::movement::JUMP_FUEL_CAPACITY,
        "the jets should have drawn on the charge"
    );
    assert!(mech.jump_capable(), "and this chassis has them");

    // --- Draw it ------------------------------------------------------------

    // The ground is recentred on the viewer, which is what makes one quad
    // enough: it has no heightfield to follow and no edge the viewer can reach.
    let ground = scene::ground_quad(mech.position.x, mech.position.z, ground_extent);
    let corner = |v: &mercs_assets::mesh::MeshVertex| Vec3::new(v.x, v.y, v.z);
    for indices in [[0usize, 1, 2], [0, 2, 3]] {
        triangles.push(Triangle {
            positions: [
                corner(&ground[indices[0]]),
                corner(&ground[indices[1]]),
                corner(&ground[indices[2]]),
            ],
            albedo: [58, 62, 70],
        });
    }

    let (width, height) = (1280u32, 720u32);
    let articulation = mech.torso_articulation();
    let subject = ViewSubject {
        view_pitch_share: camera::CLASSIC_VIEW_PITCH_SHARE,
        position: Vec3::new(mech.position.x, mech.position.y, mech.position.z),
        heading_degrees: mech.heading_degrees,
        torso_heading_degrees: mech.torso_heading_degrees(),
        torso_pitch_degrees: articulation.pitch,
        body_pitch_degrees: mech.pitch_degrees,
        // The cockpit ignores it; a chase view would ease it behind the Mech.
        chase_heading_degrees: mech.heading_degrees,
        // A stand-in: this test assembles no chassis model to read the aim
        // node off. The client composes the authored `EYEO` node instead.
        eye_offset: Vec3::new(0.0, 900.0, 0.0),
        glance_degrees: 0.0,
        look_pitch_degrees: 0.0,
    };
    let placement = camera::place(subject, ViewMode::Cockpit, 0.0, 0.0);
    let projection = Mat4::perspective(
        70f32.to_radians(),
        width as f32 / height as f32,
        10.0,
        400_000.0,
    );

    let mut frame = Framebuffer::new(width, height);
    frame.clear([18, 20, 26, 255]);
    let stats = raster::draw(
        &mut frame,
        projection.multiply(placement.view()),
        &triangles,
        Lighting::default(),
    );
    println!("{stats:?}");
    println!("coverage {:.4}", frame.covered_fraction());

    // The camera is *inside* the world here, which is the case that made
    // near-plane rejection untenable. Note what the counts do and do not say.
    //
    // A large `rejected_near_plane` is **correct** in this view and not a
    // regression: the Mech looks one way and most of a world that surrounds it
    // is wholly behind the plane, which is exactly the geometry that should be
    // dropped. The count that matters is the other one — geometry *straddling*
    // the plane, which the old rasteriser would have dropped whole and this one
    // splits. Something must be in that state, or the view is not the one the
    // change was made for.
    assert!(
        stats.clipped_near_plane > 0,
        "nothing straddled the near plane, so this is not a view from inside"
    );
    assert!(
        stats.rejected_near_plane + stats.rasterised + stats.clipped_near_plane <= stats.submitted,
        "the counts should partition the submitted triangles, not exceed them"
    );
    let geometry_coverage = frame.covered_fraction();
    assert!(
        geometry_coverage > 0.01,
        "coverage {geometry_coverage} suggests the world did not draw"
    );

    // The shipped mapping, not a second copy of it. This test used to build its
    // own `HudState` and the client built another; the client's left the damage
    // silhouette permanently full and this one did not, and neither could see the
    // other. See `mercs_app::hud`.
    // The original's HUD goes over its own copy of the finished picture.
    let mut original = frame.clone();
    let state = mercs_app::hud::state_from_mech(&mech, Some(0));
    hud::draw(&mut frame, &state);

    // The HUD writes colour and never depth, so the geometry measurement above
    // must be untouched by it.
    assert_eq!(
        frame.covered_fraction(),
        geometry_coverage,
        "the HUD contributed to the geometry coverage"
    );

    // **The original's HUD, over a copy of the same frame.** Its art comes
    // from the archive this test already has, and its state is the same
    // mapping with a target and contacts added by hand, so the frame shows
    // every element; see `docs/behavior/hud.md`.
    {
        let art = mercs_assets::hud_art::HudArt::load(&bytes, width, height)
            .expect("the HUD's art should load from the archive");
        let palette_group = mercs_formats::prj_directory::parse_group(&bytes, "PAL")
            .expect("PAL group should parse");
        let palette_entry = palette_group.resources.first().expect("a palette");
        let palette_bytes = mercs_formats::prj_directory::resource_content(&bytes, palette_entry)
            .expect("palette content");
        let palette = mercs_formats::palette::Palette::from_6bit_bytes(
            palette_bytes.try_into().expect("768 bytes"),
        );
        let colours = mercs_assets::hud_art::hud_colours(&palette);
        let mut state = mercs_app::hud::state_from_mech(&mech, Some(0));
        state.reticle = Some((width as i32 / 2, height as i32 / 2));
        state.heading_degrees = mech.heading_degrees;
        state.speed_kph = 42;
        state.altitude_m = 1.5;
        state.target = Some(mercs_render::hud_original::target_state_for_test(
            hud::Relation::Enemy,
            hud::TargetScreen::OnScreen {
                x: width as i32 / 2 + 60,
                y: height as i32 / 2 - 20,
                half: 24,
            },
        ));
        state.contacts[0] = Some(hud::Contact {
            east: 30_000.0,
            north: 50_000.0,
            relation: hud::Relation::Enemy,
            is_target: true,
            kind: hud::TargetKind::Actor,
            facing_degrees: None,
            id: 0,
        });
        let mut objectives = hud::ObjectiveText::default();
        objectives.push("Primary: In progress");
        objectives.push("Elapsed Time: 00:12");
        state.objectives = Some(objectives);
        mercs_render::hud_original::draw(
            &mut original,
            &state,
            &mercs_render::hud_original::HudArtRef {
                art: &art,
                colours: &colours,
                scale: None,
            },
        );
        assert_eq!(
            original.covered_fraction(),
            geometry_coverage,
            "the original's HUD contributed to the geometry coverage"
        );
        let changed = frame
            .colour
            .iter()
            .zip(&original.colour)
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "original HUD: resolution index {}, {} shapes, {changed} pixels over the host overlay's frame",
            art.resolution,
            art.shapes.len()
        );
        assert!(
            changed > 500,
            "the original's HUD drew almost nothing: {changed}"
        );
    }

    if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
        std::fs::create_dir_all(&directory).expect("output directory should be creatable");
        let png = mercs_render::png::encode_rgba(width, height, &original.colour);
        let path = std::path::Path::new(&directory).join(format!("cockpit-{name}-original.png"));
        std::fs::write(&path, png).expect("PNG should be writable");
        println!("wrote {}", path.display());
        let png = mercs_render::png::encode_rgba(width, height, &frame.colour);
        let path = std::path::Path::new(&directory).join(format!("cockpit-{name}.png"));
        std::fs::write(&path, png).expect("PNG should be writable");
        println!("wrote {}", path.display());
    }
}
