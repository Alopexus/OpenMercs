//! **`iva1scn1`'s Savannah Masters get off its hills** (`RULE` 157, ADR
//! 0331, `mercs_sim::way_out`; the report: they "still sometimes get stuck
//! on the relief hills").
//!
//! The scene is flown with nothing drawn: the two patrols are destroyed 5 s
//! in, which sends the four Savannah Masters across the map at the player,
//! who stands at one of the starts and is kept whole.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test way_out -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::assembly::{self, Assembled};
use mercs_session::rules::FlightRules;
use mercs_sim::damage::BodyLocation;
use mercs_sim::movement::Vector3;
use mercs_sim::way_out::{MADE, WayOut};

/// Ticks a second.
const SECOND: i32 = 181;
/// How long each flight is, seconds.
const FLOWN: i32 = 600;
/// The patrols whose destruction sends the Savannah Masters, and theirs.
const PATROLS: [u8; 2] = [2, 3];
const HOVERCRAFT: u8 = 4;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn start(bytes: &[u8], ruleset: Ruleset) -> Assembled {
    let rules = FlightRules::of(ruleset);
    let mut flight = assembly::assemble(
        bytes,
        &["iva1scn1".to_owned()],
        None,
        None,
        &rules,
        mercs_session::world_repair::options(&rules),
    )
    .expect("the scene");
    flight.session.runtime.open_damage_gate();
    flight
}

/// What the four were seen to do: seconds told to drive, seconds of them
/// that made less than [`MADE`] of the way, and the longest run of those.
#[derive(Debug, Clone, Copy, Default)]
struct Seen {
    driven: i32,
    pressed: i32,
    longest: i32,
}

fn fly(bytes: &[u8], rule: WayOut, (draws, x, z): (u32, f32, f32)) -> Seen {
    let mut flight = start(bytes, Ruleset::ENHANCED);
    let runtime = &mut flight.session.runtime;
    assert_eq!(runtime.way_out, WayOut::BacksOff, "Enhanced's");
    runtime.way_out = rule;
    for _ in 0..draws {
        runtime.random.modulo(100);
    }
    let craft: Vec<usize> = (0..runtime.ai.len())
        .filter(|&i| runtime.ai[i].group == HOVERCRAFT)
        .collect();
    assert_eq!(craft.len(), 4);
    let mut seen = Seen::default();
    let mut runs = [0; 4];
    let mut last: Vec<Vector3> = craft.iter().map(|&i| runtime.ai[i].mech.position).collect();
    let mut second = [(0.0f32, 0.0f32); 4];
    for tick in 0..FLOWN * SECOND {
        if tick == 5 * SECOND {
            for actor in &mut flight.session.runtime.ai {
                if PATROLS.contains(&actor.group) {
                    let torso = BodyLocation::CenterTorso.section_index();
                    let torso = &mut actor.mech.sections[torso];
                    (torso.internal, torso.front_armor) = (0.0, 0.0);
                }
            }
            let runtime = &mut flight.session.runtime;
            let y = runtime.support.height_below(x, z, 1.0e6);
            let at = Vector3 { x, y, z };
            let pilot = &mut runtime.pilots[0];
            pilot.mech.position = at;
            pilot.mech.integrated_position = at;
            pilot.previous_position = at;
            pilot.mech.motion_x.position = x;
            pilot.mech.motion_y.position = y;
            pilot.mech.motion_z.position = z;
            pilot.mech.motion_x.velocity = 0.0;
            pilot.mech.motion_y.velocity = 0.0;
            pilot.mech.motion_z.velocity = 0.0;
        }
        flight.session.step(&ActionState::default());
        let runtime = &mut flight.session.runtime;
        let player = &mut runtime.pilots[0].mech;
        player.sections = player.undamaged;
        player.heat.current = 0.0;
        for (n, &i) in craft.iter().enumerate() {
            let actor = &runtime.ai[i];
            let at = actor.mech.position;
            second[n].0 += (at.x - last[n].x).hypot(at.z - last[n].z);
            last[n] = at;
            if actor.input.throttle > 0.0 && actor.mech.power.running() {
                second[n].1 += actor.mech.commanded_speed().abs();
            }
            if (tick + 1) % SECOND != 0 {
                continue;
            }
            let (made, told) = std::mem::take(&mut second[n]);
            let drives = told > SECOND as f32;
            seen.driven += i32::from(drives);
            if drives && made < MADE * told {
                seen.pressed += 1;
                runs[n] += 1;
                seen.longest = seen.longest.max(runs[n]);
            } else {
                runs[n] = 0;
            }
        }
    }
    println!("iva1scn1, the player at ({x}, {z}), {rule:?}: {seen:?}");
    seen
}

/// Where the player stands, world units, and how far the mission's random
/// numbers have run when it starts: four of the ten starts ADR 0331 lists.
const STARTS: [(u32, f32, f32); 4] = [
    (33, 0.0, 0.0),
    (55, 30_000.0, -60_000.0),
    (77, 0.0, 60_000.0),
    (88, 60_000.0, 60_000.0),
];

/// **They get off**, from the starts that held them longest; pressing on,
/// the rule before, they spend more than a quarter of their driving against
/// a hill, a minute and more at a time.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn iva1s_savannah_masters_get_off_the_hills() {
    let bytes = archive();
    let all = |rule| {
        let flights = STARTS.map(|start| fly(&bytes, rule, start));
        let sum = |part: fn(&Seen) -> i32| flights.iter().map(part).sum::<i32>() as f32;
        let longest = flights.iter().map(|seen| seen.longest).max();
        (
            sum(|seen| seen.pressed) / sum(|seen| seen.driven),
            longest.expect("four flights"),
        )
    };
    let (before, after) = (all(WayOut::Presses), all(WayOut::BacksOff));
    println!("the share pressed and the longest: {before:?} before, {after:?} after");
    assert!(before.0 > 0.25 && before.1 >= 60, "the control: {before:?}");
    assert!(after.0 < 0.08 && after.1 <= 15, "{after:?}");
}

/// **Classic's press on**, as both original builds' do.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn classics_press_on() {
    let flight = start(&archive(), Ruleset::CLASSIC);
    assert_eq!(flight.session.runtime.way_out, WayOut::Presses);
}

/// **What stops a hovercraft at a hill a Mech walks up**: the sweep runs at
/// the body's origin, `MGEO` field 0 up, and reaches its radius ahead, so
/// from the level it meets a face steeper than one over the other before it
/// can rise onto it; the avoidance goes round only one past
/// [`mercs_sim::steering::WALKABLE_NORMAL_Y`], 40 degrees.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_savannah_master_is_stopped_by_a_slope_its_avoidance_accepts() {
    let flight = start(&archive(), Ruleset::ENHANCED);
    let accepted = mercs_sim::steering::WALKABLE_NORMAL_Y.acos().to_degrees();
    let mut climbs = std::collections::BTreeMap::new();
    for actor in &flight.session.runtime.ai {
        let spec = &actor.mech.spec;
        if spec.actor_class == 1 {
            let slope = spec.vertical_extent.atan2(spec.collision_radius);
            let name = flight.report.actor_chassis[actor.actor_index].clone();
            climbs.insert(name, slope.to_degrees());
        }
    }
    println!("accepted {accepted:.1}, climbed {climbs:?}");
    assert!(climbs.remove("savanna").expect("placed") < accepted);
    assert!(climbs.values().all(|slope| *slope > accepted));
}
