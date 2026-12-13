//! **A flyer killed in the air falls whole and comes apart where it lands**
//! (wave 5, V10; ADR 0057, a placeholder; the owner's Q14 of stage 5, his
//! option (a); `mercs_sim::flyer_wrecks`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration flyer_wrecks:: -- --ignored --nocapture
//! ```
//!
//! Both original builds leave a flyer killed by anything but its centre
//! torso supported where it died. Under the correction it falls by the map's
//! gravity until its drawn wreck meets the ground and comes apart there.
//! Three craft: `bet1scn1`'s `AIRCRFTA` (class 5, its frame on the ground
//! and its model 100 m up), on the flat floor and on Enhanced's relief at
//! 20; `buz1scn1`'s class 2 craft, held at an absolute 2 km; and
//! `out2scn1`'s class 8 craft on its throttle controller. Each is killed by
//! its head where it flies, as a head draw kills it.

use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::damage::BodyLocation;
use mercs_sim::flyer_wrecks::FlyerWrecks;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_terrain::{Features, Recipe};

use crate::common::{archive, stand_ins};

/// `scene` assembled as a flight is, its actors measured and its world
/// installed; on Enhanced's relief at strength 20 when `relief` is set.
fn assemble(bytes: &[u8], scene: &str, relief: bool) -> (MissionRuntime, Vec<String>) {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let ins = StandIns {
        ground_relief: relief,
        ..stand_ins()
    };
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, ins).expect("the scene assembles");
    let models = measure_actors(bytes, &mut runtime, &report);
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let (Some(slot), Some(model)) = (runtime.section_throws.get_mut(index), models.get(name))
        {
            *slot = crate::hitbox_diagnostic::section_throws_of(model);
        }
    }
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    if relief {
        let names = closure.iter().map(|(name, _)| name.as_str());
        mercs_app::relief_install::install_sharing_shaped(
            &scene_world,
            &mut runtime,
            scene,
            names,
            20.0,
            Recipe::CURRENT,
            Features::DEFAULT,
        )
        .expect("the relief");
    }
    (runtime, report.actor_chassis.clone())
}

/// What became of a flyer killed in the air.
#[derive(Debug, Default)]
struct Fall {
    chassis: String,
    class: i32,
    /// The map's gravity, units a tick squared.
    gravity: f32,
    /// Ticks the head took to kill it.
    kill_ticks: u32,
    /// Its drawn wreck's lowest point when it died, and the ground under it.
    died_low: f32,
    ground_then: f32,
    /// Ticks from the death to its first supported tick, and to its scatter.
    landed: Option<u32>,
    scattered: Option<u32>,
    /// Its vertical speed on the tick before it landed.
    impact: f32,
    /// Its drawn wreck's lowest point at the end, and the ground under it.
    rest_low: f32,
    ground_after: f32,
    /// How far its burn came down.
    burn_drop: f32,
}

/// **Kill the flyer at AI `slot` by its head** where it flies, as the
/// head arm's draw does: its head taken to zero each tick until the arm's
/// own draw has killed it with the head's mark set. Returns the ticks.
fn kill_by_the_head(runtime: &mut MissionRuntime, slot: usize) -> u32 {
    let head = BodyLocation::Head as usize;
    runtime.open_damage_gate();
    let mut ticks = 0;
    while !(runtime.ai[slot].mech.destroyed && runtime.ai[slot].mech.destroyed_marks[head]) {
        ticks += 1;
        assert!(
            ticks < 4_000,
            "no head kill in {ticks} ticks: {:?}",
            runtime.ai[slot].mech.sections[head]
        );
        if !runtime.ai[slot].mech.destroyed_marks[head] {
            runtime.ai[slot].mech.sections[head].internal = 0.0;
            runtime.ai[slot].mech.sections[head].front_armor = 0.0;
            runtime.ai[slot].mech.sections[head].rear_armor = 0.0;
        }
        // The player kept whole and out of it.
        runtime.pilots[0].mech.sections = runtime.pilots[0].mech.undamaged;
        runtime.step(&MechInput::default());
    }
    assert!(
        runtime.ai[slot].mech.sections[BodyLocation::CenterTorso as usize].internal > 0.0,
        "a head kill leaves the centre torso"
    );
    ticks
}

/// **Move the craft at AI `slot` over rising ground**: the nearest point on
/// a 20 m grid within a kilometre where the relief stands at least 5 m, the
/// craft kept at its rest over it. The relief is zero inside the clearings
/// a craft is placed in; this is the case where the original's frame for a
/// falling wreck's sweep, its origin with `MGEO` field 0 under it, would
/// meet the ground a hundred metres up.
fn over_rising_ground(runtime: &mut MissionRuntime, slot: usize) {
    let at = runtime.ai[slot].mech.position;
    let mut best: Option<(f32, f32, f32)> = None;
    for i in -50..=50 {
        for j in -50..=50 {
            let (x, z) = (at.x + i as f32 * 2_000.0, at.z + j as f32 * 2_000.0);
            let ground = runtime.support.height_below(x, z, 1.0e7);
            let d = (i * i + j * j) as f32;
            if ground >= 500.0 && best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, x, z));
            }
        }
    }
    let (_, x, z) = best.expect("rising ground within a kilometre");
    let ground = runtime.support.height_below(x, z, 1.0e7);
    // Its height kept: a craft asks its support at its origin, a hundred
    // metres over its frame for `AIRCRFTA`, and the relief under it is out
    // of that query's band, so it rests over the floor plane there as it
    // does everywhere.
    let mech = &mut runtime.ai[slot].mech;
    mech.position.x = x;
    mech.position.z = z;
    mech.integrated_position = mech.position;
    runtime.ai[slot].previous_position = runtime.ai[slot].mech.position;
    println!("  moved over rising ground at ({x:.0}, {z:.0}), {ground:.0} up");
}

/// **Kill the first flyer `pick` chooses in `scene` by its head under
/// `rule`**, then step `ticks` more ticks and say what became of it.
fn drop_one(
    bytes: &[u8],
    scene: &str,
    relief: bool,
    rule: FlyerWrecks,
    ticks: u32,
    pick: impl Fn(&MissionRuntime, &[String], usize) -> bool,
) -> Fall {
    let (mut runtime, chassis) = assemble(bytes, scene, relief);
    runtime.flyer_wrecks = rule;
    let slot = (0..runtime.ai.len())
        .find(|slot| runtime.ai[*slot].mech.flies() && pick(&runtime, &chassis, *slot))
        .unwrap_or_else(|| panic!("{scene}: no such flyer"));
    let actor = runtime.ai[slot].actor_index;
    let mut fall = Fall {
        chassis: chassis.get(actor).cloned().unwrap_or_default(),
        class: runtime.ai[slot].mech.spec.actor_class,
        gravity: runtime.ai[slot].mech.gravity.magnitude(),
        ..Fall::default()
    };
    if relief {
        over_rising_ground(&mut runtime, slot);
    }
    fall.kill_ticks = kill_by_the_head(&mut runtime, slot);
    // **What it falls under, read once the runtime has stepped**: an AI
    // actor takes the map's gravity from its first step (G9's
    // `ActorGravity::Map`; buz1's 0.8), where it was built on 1.0.
    fall.gravity = runtime.ai[slot].mech.gravity.magnitude();
    let low = |runtime: &MissionRuntime| {
        let mech = &runtime.ai[slot].mech;
        mech.position.y + mech.spec.wreck_floor
    };
    let ground = |runtime: &MissionRuntime, from: f32| {
        let at = runtime.ai[slot].mech.position;
        runtime.support.height_below(at.x, at.z, from + 1.0)
    };
    fall.died_low = low(&runtime);
    fall.ground_then = ground(&runtime, fall.died_low);
    let burn = |runtime: &MissionRuntime| {
        runtime
            .effects
            .wrecks()
            .iter()
            .map(|w| w.position.y)
            .reduce(f32::min)
    };
    let burn_then = burn(&runtime);
    let mut lowest_burn = burn_then;
    let mut last_vy = 0.0;
    for tick in 1..=ticks {
        runtime.pilots[0].mech.sections = runtime.pilots[0].mech.undamaged;
        runtime.step(&MechInput::default());
        let mech = &runtime.ai[slot].mech;
        if fall.landed.is_none() && mech.supported {
            fall.landed = Some(tick);
            fall.impact = last_vy;
        }
        if fall.scattered.is_none() && mech.scattered {
            fall.scattered = Some(tick);
        }
        last_vy = mech.motion_y.velocity;
        if let (Some(now), Some(low)) = (burn(&runtime), lowest_burn) {
            lowest_burn = Some(now.min(low));
        }
    }
    fall.rest_low = low(&runtime);
    fall.ground_after = ground(&runtime, fall.rest_low);
    fall.burn_drop = burn_then.zip(lowest_burn).map_or(0.0, |(a, b)| a - b);
    println!("{scene} (relief {relief}) {rule:?}: {fall:?}");
    fall
}

/// The fall's judgement under each rule: under `Fall` it reached the ground
/// in about the time the map's gravity takes from rest, came apart there if
/// it landed harder than the landing scatter's threshold (and stayed whole
/// if not, as the original's own rule has it), its drawn wreck on the
/// ground, its burn come down with it for as long as it burned; under
/// `Hover` it stayed where it died, whole.
fn judge(fall: &Fall, rule: FlyerWrecks) {
    let height = fall.died_low - fall.ground_then;
    match rule {
        FlyerWrecks::Fall => {
            assert!(height > 100.0, "{} died {height} up", fall.chassis);
            let landed = fall.landed.expect("it reached the ground");
            let from_rest = (2.0 * height / fall.gravity).sqrt();
            assert!(
                (landed as f32) < from_rest * 1.1 + 5.0,
                "landed at {landed}, from rest {from_rest:.0}"
            );
            if fall.impact < mercs_sim::audio::LANDING_SOUND_SPEED {
                assert!(
                    fall.scattered.is_some_and(|s| s <= landed + 1),
                    "it came apart where it landed: {:?} against {landed}",
                    fall.scattered
                );
            } else {
                assert!(fall.scattered.is_none(), "a soft landing leaves it whole");
            }
            assert!(
                (fall.rest_low - fall.ground_after).abs() < fall.impact.abs() + 2.0,
                "its drawn wreck on the ground: {} against {}",
                fall.rest_low,
                fall.ground_after
            );
            // The burn lasts its ten seconds (`0x712` ticks) and a 2 km
            // fall takes twenty: it follows the wreck while it lasts.
            let burning = mercs_sim::effects::WRECK_BURN_TICKS as f32;
            let drop_while_burning = height.min(0.5 * fall.gravity * burning * burning);
            assert!(
                fall.burn_drop > drop_while_burning * 0.95,
                "its burn came down {} of {drop_while_burning}",
                fall.burn_drop
            );
        }
        FlyerWrecks::Hover => {
            assert!(fall.scattered.is_none(), "whole");
            assert_eq!(fall.rest_low, fall.died_low, "where it died");
            assert_eq!(fall.burn_drop, 0.0, "its burn where it died");
        }
    }
}

/// **A flyer killed by its head falls and comes apart, one craft class per
/// scene** (the tests' audit, C91: three tests over the same `drop_one` then
/// `judge`, now one test with a block each; each block prints its test's name
/// first, so a failure's captured output names it).
///
/// `bet1_s_helicopter_killed_by_its_head_falls_and_comes_apart`:
/// **`bet1scn1`'s `AIRCRFTA`, killed by its head**, on the flat floor and on
/// Enhanced's relief at 20 (moved over rising ground, the relief being zero
/// in its clearing): under the correction it falls the hundred metres from
/// its drawn model to the ground and comes apart there (on the relief too,
/// which a fall swept in the original's frame, 10,000 units under its model,
/// would have met at once); under both builds' rule it hovers.
///
/// `buz1_s_class_2_craft_falls_two_kilometres_and_comes_apart`:
/// **`buz1scn1`'s class 2 craft, held at an absolute height**: killed by its
/// head it falls the 2 km to the platform and comes apart there, neither held
/// by class 2's height nor through the ground; under both builds' rule it
/// hovers.
///
/// `out2_s_class_8_craft_falls_and_comes_apart`: **`out2scn1`'s class 8 craft,
/// on its throttle controller**: killed by its head it falls to the ground, the
/// controller no longer holding it. It flies 3 m up when it dies, so it lands
/// softer than the landing scatter's threshold and stays whole on the ground,
/// burning (the original's own rule for a wreck's landing); under both builds'
/// rule it hovers.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_flyer_killed_by_its_head_falls_and_comes_apart_in_each_scene() {
    let bytes = archive();
    println!("flyer wrecks: bet1_s_helicopter_killed_by_its_head_falls_and_comes_apart");
    for relief in [false, true] {
        for rule in [FlyerWrecks::Fall, FlyerWrecks::Hover] {
            let fall = drop_one(
                &bytes,
                "bet1scn1",
                relief,
                rule,
                3_000,
                |r, chassis, slot| {
                    chassis
                        .get(r.ai[slot].actor_index)
                        .is_some_and(|name| name.eq_ignore_ascii_case("AIRCRFTA"))
                },
            );
            judge(&fall, rule);
        }
    }
    println!("flyer wrecks: buz1_s_class_2_craft_falls_two_kilometres_and_comes_apart");
    for rule in [FlyerWrecks::Fall, FlyerWrecks::Hover] {
        let fall = drop_one(&bytes, "buz1scn1", false, rule, 6_000, |r, _, slot| {
            r.ai[slot].mech.spec.actor_class == 2
        });
        assert_eq!(
            fall.class, 2,
            "buz1_s_class_2_craft_falls_two_kilometres_and_comes_apart"
        );
        judge(&fall, rule);
    }
    println!("flyer wrecks: out2_s_class_8_craft_falls_and_comes_apart");
    for rule in [FlyerWrecks::Fall, FlyerWrecks::Hover] {
        let fall = drop_one(&bytes, "out2scn1", false, rule, 6_000, |r, _, slot| {
            r.ai[slot].mech.spec.actor_class == 8
        });
        assert_eq!(fall.class, 8, "out2_s_class_8_craft_falls_and_comes_apart");
        judge(&fall, rule);
    }
}
