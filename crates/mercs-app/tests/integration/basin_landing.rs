#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **A Mech coming down over a relief basin lands on the relief, not on the
//! original's floor plane above it** (the owner's checklist 25 note on
//! `out4scn1`: "skating with the jump jets on some terrain and then going
//! airborne can result in the player's mech entering a strange vertical
//! offset state").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration basin_landing:: -- --ignored --nocapture
//! ```
//!
//! The support query answers the floor plane wherever no candidate lies
//! within its band of the height asked at (`mercs_sim::support::SUPPORT_BAND`,
//! 10 m), which is the original's own fallback: its ground is one plane and
//! nothing lies under it. Enhanced's relief does lie under it, as deep as
//! 14 m on `out4scn1`. A Mech in the air over a basin deeper than the band
//! less the follow band's metre is asked at a height the relief is out of
//! band of, is answered the plane, and is caught standing on it: 9 to 14 m
//! over the drawn ground. No terrain package is loaded here.

use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::actor_ground::ActorGround;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::movement::Vector3;
use mercs_terrain::{Features, Recipe};

use crate::common::{archive, stand_ins};

/// `scene` assembled as a flight is on Enhanced's relief at strength 20,
/// the current recipe, under `rule`; the player's Mech powered.
fn assemble(bytes: &[u8], scene: &str, rule: ActorGround) -> MissionRuntime {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let ins = StandIns {
        ground_relief: true,
        ..stand_ins()
    };
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, ins).expect("the scene assembles");
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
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
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    runtime.actor_ground = rule;
    runtime
}

/// The relief's own height over `(x, z)`: zero where its cell is flat.
fn relief_at(runtime: &MissionRuntime, x: f32, z: f32) -> f32 {
    runtime
        .support
        .relief()
        .and_then(|field| field.height_at(x, z))
        .unwrap_or(0.0)
}

/// What a census of the relief round `centre` found, on a 10 m grid over
/// the square of half side `half`.
#[derive(Debug, Clone, Copy)]
struct Census {
    samples: usize,
    /// Under the plane by more than the band less the follow band's metre:
    /// a fall from over the plane is caught on the plane here.
    catches: usize,
    /// Under the plane by more than the band: a Mech caught on the plane
    /// stays on it here.
    holds: usize,
    lowest: (f32, f32, f32),
}

fn census(runtime: &MissionRuntime, centre: (f32, f32), half: f32) -> Census {
    let band = mercs_sim::support::SUPPORT_BAND;
    let follow = mercs_sim::movement::GROUND_FOLLOW_BAND;
    let mut out = Census {
        samples: 0,
        catches: 0,
        holds: 0,
        lowest: (0.0, 0.0, f32::INFINITY),
    };
    let steps = (half / 1_000.0) as i32;
    for i in -steps..=steps {
        for j in -steps..=steps {
            #[allow(clippy::cast_precision_loss)]
            let (x, z) = (centre.0 + i as f32 * 1_000.0, centre.1 + j as f32 * 1_000.0);
            let height = relief_at(runtime, x, z);
            out.samples += 1;
            out.catches += usize::from(height < follow - band);
            out.holds += usize::from(height < -band);
            if height < out.lowest.2 {
                out.lowest = (x, z, height);
            }
        }
    }
    out
}

/// The nearest sample to `centre` whose relief lies in `depths`, on the
/// census's grid, with `round` units round it in the same range.
fn a_spot(
    runtime: &MissionRuntime,
    centre: (f32, f32),
    half: f32,
    depths: std::ops::Range<f32>,
    round: f32,
) -> Option<(f32, f32)> {
    let steps = (half / 1_000.0) as i32;
    let mut best: Option<(f32, (f32, f32))> = None;
    for i in -steps..=steps {
        for j in -steps..=steps {
            #[allow(clippy::cast_precision_loss)]
            let (x, z) = (centre.0 + i as f32 * 1_000.0, centre.1 + j as f32 * 1_000.0);
            let all = [
                (0.0, 0.0),
                (round, 0.0),
                (-round, 0.0),
                (0.0, round),
                (0.0, -round),
            ]
            .iter()
            .all(|(dx, dz)| depths.contains(&relief_at(runtime, x + dx, z + dz)));
            let far = (x - centre.0).hypot(z - centre.1);
            if all && best.is_none_or(|(d, _)| far < d) {
                best = Some((far, (x, z)));
            }
        }
    }
    best.map(|(_, at)| at)
}

/// One landing of a fall.
#[derive(Debug, Clone, Copy)]
struct Landing {
    tick: usize,
    /// The feet's height as it stood.
    feet: f32,
    /// The relief under it there.
    relief: f32,
}

/// **The player's Mech let fall from `height` over the floor plane at
/// `(x, z)`**, as a jump's descent is (its fuel spent, no thrust, from
/// rest), the throttle closed: every tick it goes from the air to standing,
/// until it has stood two seconds.
fn fall(runtime: &mut MissionRuntime, (x, z): (f32, f32), height: f32) -> Vec<Landing> {
    runtime.spawn_drop = mercs_sim::spawn_drop::SpawnDrop::Fall;
    let rest = runtime.pilots[0].mech.resting_height();
    let place = Vector3 {
        x,
        y: height + rest,
        z,
    };
    let mech = &mut runtime.pilots[0].mech;
    mech.position = place;
    mech.motion_y.position = place.y;
    mech.motion_y.velocity = 0.0;
    mech.supported = false;
    mech.jump_fuel = 0;
    runtime.pilots[0].previous_position = place;
    let input = MechInput::default();
    let (mut landings, mut standing, mut airborne) = (Vec::new(), 0, true);
    for tick in 0..(30 * 181) {
        runtime.step(&input);
        let mech = &runtime.pilots[0].mech;
        if mech.supported {
            if airborne {
                landings.push(Landing {
                    tick,
                    feet: mech.position.y - rest,
                    relief: relief_at(runtime, mech.position.x, mech.position.z),
                });
            }
            standing += 1;
            if standing > 2 * 181 {
                break;
            }
        } else {
            standing = 0;
        }
        airborne = !mech.supported;
    }
    landings
}

/// The basins a fall is tried over: what, the relief's depth there, and how
/// far round the spot it holds.
const SPOTS: [(&str, std::ops::Range<f32>, f32); 3] = [
    ("deeper than the band", -100_000.0..-1_050.0, 3_000.0),
    ("within the follow band of it", -990.0..-910.0, 500.0),
    ("shallow (the control)", -600.0..-300.0, 3_000.0),
];

/// **An instrument**: `out4scn1`'s relief under the floor plane (the play
/// area round the player's start, 10 m grid), and three falls from 20 m
/// over the plane: over a basin deeper than the band, over one within the
/// follow band's metre of it, and over a shallow one (the control), each
/// under both rules.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; an instrument"]
fn explain_a_landing_over_a_basin() {
    let bytes = archive();
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "out4scn1".to_owned());
    let runtime = assemble(&bytes, &scene, ActorGround::Plane);
    let start = runtime.pilots[0].mech.position;
    let centre = (start.x, start.z);
    let found = census(&runtime, centre, 60_000.0);
    #[allow(clippy::cast_precision_loss)]
    let share = |n: usize| 100.0 * n as f32 / found.samples as f32;
    println!(
        "{scene}: the player starts at ({:.0}, {:.0}, {:.0}); within 600 m, {} samples: {:.1}% lie where a fall is caught on the plane (under {:.0}), {:.1}% where a Mech caught there stays (under {:.0}); the lowest {:.0} at ({:.0}, {:.0})",
        start.x,
        start.y,
        start.z,
        found.samples,
        share(found.catches),
        mercs_sim::movement::GROUND_FOLLOW_BAND - mercs_sim::support::SUPPORT_BAND,
        share(found.holds),
        -mercs_sim::support::SUPPORT_BAND,
        found.lowest.2,
        found.lowest.0,
        found.lowest.1,
    );
    for (what, depths, round) in SPOTS {
        let Some(at) = a_spot(&runtime, centre, 60_000.0, depths.clone(), round) else {
            println!("{what}: no such basin within 600 m");
            continue;
        };
        println!(
            "{what}: let fall from 2000 over the plane at ({:.0}, {:.0}), the relief there {:.0}",
            at.0,
            at.1,
            relief_at(&runtime, at.0, at.1)
        );
        for rule in [ActorGround::Plane, ActorGround::Relief] {
            let mut runtime = assemble(&bytes, &scene, rule);
            for l in &fall(&mut runtime, at, 2_000.0) {
                println!(
                    "    {rule:?}: tick {:>5}: stands with its feet at {:.0}, the relief under it {:.0}: {:.0} over the ground",
                    l.tick,
                    l.feet,
                    l.relief,
                    l.feet - l.relief
                );
            }
        }
    }
}

/// **A fall over a basin lands on the relief** under Enhanced's rule
/// (`RULE` 105, `mercs_sim::actor_ground`). On `out4scn1`, the player's
/// Mech let fall from 20 m over the floor plane, over a basin deeper than
/// the support band and over one within the follow band's metre of it: it
/// lands once, on the relief under it, within a unit. **The control**:
/// under both builds' rule it first stands on the plane, more than 9 m over
/// the ground (the fault this pins; without it the assertion above could
/// pass on a map with no such basin).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_fall_over_a_basin_lands_on_the_relief() {
    let bytes = archive();
    let scene = "out4scn1";
    let found = assemble(&bytes, scene, ActorGround::Plane);
    let start = found.pilots[0].mech.position;
    let centre = (start.x, start.z);
    for (what, depths, round) in &SPOTS[..2] {
        let at = a_spot(&found, centre, 60_000.0, depths.clone(), *round)
            .unwrap_or_else(|| panic!("{scene} holds a basin {what}"));
        let mut relief = assemble(&bytes, scene, ActorGround::Relief);
        let landings = fall(&mut relief, at, 2_000.0);
        let first = landings.first().expect("it lands");
        assert!(
            (first.feet - first.relief).abs() <= 1.0,
            "{what}, over {at:?}, it first stands at {:.0}, {:.0} over the relief ({:.0}); every landing: {landings:?}",
            first.feet,
            first.feet - first.relief,
            first.relief
        );
        assert_eq!(landings.len(), 1, "{what}: one landing, {landings:?}");

        let mut plane = assemble(&bytes, scene, ActorGround::Plane);
        let landings = fall(&mut plane, at, 2_000.0);
        let first = landings.first().expect("it lands");
        assert!(
            first.feet.abs() <= 1.0 && first.feet - first.relief > 900.0,
            "the control: {what}, over {at:?}, under the plane rule it first stands at {:.0}, {:.0} over the relief; {landings:?}",
            first.feet,
            first.feet - first.relief
        );
    }
}
