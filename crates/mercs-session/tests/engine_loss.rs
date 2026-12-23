//! **A fighter or a helicopter whose engines are shot out comes down**
//! (`RULE` 153, ADR 0325, `mercs_sim::engine_loss`; a player's report: a
//! "Pirate Aerotech" without its engines "just hovers in place").
//!
//! Each craft of a scene loses an engine (its left leg's section emptied,
//! as the shot that takes the last of it leaves it), with nothing drawn.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test engine_loss -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::assembly::{self, Assembled};
use mercs_session::rules::FlightRules;
use mercs_sim::damage::BodyLocation;

/// Ticks a second.
const SECOND: i32 = 181;
/// The engine shot out, seconds into the flight: every fighter is off its
/// field by then.
const HIT: i32 = 40;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn start(bytes: &[u8], scene: &str, ruleset: Ruleset) -> Assembled {
    let rules = FlightRules::of(ruleset);
    let mut flight = assembly::assemble(
        bytes,
        &[scene.to_owned()],
        None,
        None,
        &rules,
        mercs_session::world_repair::options(&rules),
    )
    .expect("the scene");
    flight.session.runtime.open_damage_gate();
    flight
}

/// What became of one craft after its engine went.
#[derive(Debug, Clone, PartialEq)]
struct Fall {
    chassis: String,
    /// Metres over what was under it when it was hit, and at the end.
    over: (f32, f32),
    /// Seconds from the hit to its death.
    down: Option<f32>,
    /// Metres it flew on in plan.
    along: f32,
    /// Metres over what was under it on the update before it died.
    at_death: f32,
    /// Degrees it turned on the way down.
    turned: f32,
    /// Whether it came apart, and whether the player has the kill.
    scattered: bool,
    credited: bool,
}

/// `scene` under `ruleset`: every craft `wanted` picks loses an engine to
/// the player at [`HIT`], and is watched for 60 s; with `hired` the first of
/// them flies as the player's hired aerotech (`RULE` 149).
fn fly(
    bytes: &[u8],
    scene: &str,
    ruleset: Ruleset,
    wanted: impl Fn(&mercs_sim::mech::MechState) -> bool,
    hired: bool,
) -> Vec<Fall> {
    let mut flight = start(bytes, scene, ruleset);
    let over = |flight: &Assembled, index: usize| {
        let runtime = &flight.session.runtime;
        let mech = &runtime.ai[index].mech;
        // From its lowest drawn point: a helicopter's frame is on the ground.
        let (at, low) = (mech.position, mech.position.y + mech.spec.model_floor);
        (low - runtime.support.height_below(at.x, at.z, low + 1.0)) / 100.0
    };
    let step = |flight: &mut Assembled| {
        flight.session.step(&ActionState::default());
        let player = &mut flight.session.runtime.pilots[0].mech;
        player.sections = player.undamaged;
    };
    if hired {
        let ai = &flight.session.runtime.ai;
        let slot = ai.iter().position(|a| wanted(&a.mech)).expect("a fighter");
        flight.session.runtime.hired_fighter = Some(mercs_sim::hired_fighter::Fighter::new(slot));
    }
    for _ in 0..HIT * SECOND {
        step(&mut flight);
    }
    let player = flight.session.runtime.shot_source(0);
    let mut watched = Vec::new();
    for index in 0..flight.session.runtime.ai.len() {
        let actor = &flight.session.runtime.ai[index];
        if actor.mech.destroyed || !wanted(&actor.mech) {
            continue;
        }
        let fall = Fall {
            chassis: flight.report.actor_chassis[actor.actor_index].clone(),
            over: (over(&flight, index), 0.0),
            down: None,
            along: 0.0,
            at_death: 0.0,
            turned: 0.0,
            scattered: false,
            credited: false,
        };
        watched.push((index, actor.mech.position, fall));
        let mech = &mut flight.session.runtime.ai[index].mech;
        let engine = &mut mech.sections[BodyLocation::LeftLeg.section_index()];
        (engine.internal, engine.front_armor) = (0.0, 0.0);
        mech.last_damaged_by = Some(player);
    }
    for tick in 0..60 * SECOND {
        let before: Vec<f32> = watched
            .iter()
            .map(|(index, ..)| over(&flight, *index))
            .collect();
        step(&mut flight);
        for ((index, from, fall), before) in watched.iter_mut().zip(before) {
            let runtime = &flight.session.runtime;
            let actor = &runtime.ai[*index];
            if fall.down.is_none() {
                let at = actor.mech.position;
                fall.along = (at.x - from.x).hypot(at.z - from.z) / 100.0;
                let step = actor.mech.heading_degrees - actor.mech.previous_heading_degrees;
                fall.turned += (step + 180.0).rem_euclid(360.0) - 180.0;
                if actor.mech.destroyed {
                    fall.down = Some(tick as f32 / SECOND as f32);
                    fall.at_death = before;
                }
            }
            fall.scattered = actor.mech.scattered;
            fall.credited = runtime.actor_handles[actor.actor_index]
                .is_some_and(|h| runtime.killed_by.get(&h.0) == Some(&Some(player)));
        }
    }
    for (index, _, fall) in &mut watched {
        fall.over.1 = over(&flight, *index);
        println!("{scene} {fall:?}");
    }
    watched.into_iter().map(|(_, _, fall)| fall).collect()
}

fn is_fighter(mech: &mercs_sim::mech::MechState) -> bool {
    mercs_sim::craft_patrol::is_fighter(mech.spec.actor_class, mech.spec.collision_radius)
}

/// **Every map's fighters in an atmosphere come down and are destroyed on
/// the ground**, the player's kill: class 8 (`big1`, `dow2`, `out2`,
/// `wol2`) and class 2 (`buz1`, `mcc5`), sent and still waiting.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_fighter_without_its_engines_crashes() {
    let bytes = archive();
    let mut fighters = 0;
    for scene in [
        "big1scn1", "buz1scn1", "dow2scn1", "mcc5scn1", "out2scn1", "wol2scn1",
    ] {
        for fall in fly(&bytes, scene, Ruleset::ENHANCED, is_fighter, false) {
            fighters += 1;
            let down = fall
                .down
                .unwrap_or_else(|| panic!("{scene}: it hangs: {fall:?}"));
            assert!(down < 25.0, "{scene}: {fall:?}");
            assert!(
                (-3.0..20.0).contains(&fall.at_death),
                "{scene}: on what is under it, not over it nor inside it: {fall:?}"
            );
            assert!(fall.scattered && fall.credited, "{scene}: {fall:?}");
        }
    }
    assert_eq!(fighters, 15, "every placed fighter of the six maps");
}

/// A helicopter: a raw class 5 craft drawn clear of the ground.
fn is_helicopter(mech: &mercs_sim::mech::MechState) -> bool {
    mech.spec.actor_class == 5 && mech.flies()
}

/// **Every helicopter the scenes place comes down and is destroyed on the
/// ground**, the player's kill: more steeply than a fighter, and turning.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_helicopter_without_its_engines_crashes() {
    let bytes = archive();
    let mut helicopters = 0;
    for scene in [
        "bet1scn1", "bet2scn1", "bet5scn1", "iva2scn1", "iva4scn1", "sur1scn1",
    ] {
        for fall in fly(&bytes, scene, Ruleset::ENHANCED, is_helicopter, false) {
            helicopters += 1;
            let down = fall
                .down
                .unwrap_or_else(|| panic!("{scene}: it hangs: {fall:?}"));
            assert!(down < 8.0, "{scene}: {fall:?}");
            assert!(
                (-3.0..20.0).contains(&fall.at_death),
                "{scene}: on what is under it, not over it nor inside it: {fall:?}"
            );
            assert!(fall.along < 0.7 * fall.over.0, "{scene}: steeply: {fall:?}");
            assert!(fall.turned.abs() > 90.0, "{scene}: turning: {fall:?}");
            assert!(fall.scattered && fall.credited, "{scene}: {fall:?}");
        }
    }
    assert_eq!(helicopters, 11, "every placed helicopter of the archive");
}

/// **The player's hired fighter comes down too**: `mcc5scn1`'s Stuka, his
/// craft, flown under his rule.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_hired_fighter_crashes_as_any_other() {
    let falls = fly(&archive(), "mcc5scn1", Ruleset::ENHANCED, is_fighter, true);
    assert_eq!(falls.len(), 1);
    assert!(falls[0].down.is_some_and(|s| s < 25.0) && falls[0].scattered);
}

/// **`sig1scn1`'s "Pirate Aerotech" is scenery on a scripted path**, with
/// 25 hit points and no engines: destroyed in the air it goes to pieces, the
/// pieces fall, and none hangs.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn sig1s_scripted_fighter_falls_in_pieces() {
    let mut flight = start(&archive(), "sig1scn1", Ruleset::ENHANCED);
    let fighter = flight
        .report
        .statics
        .iter()
        .find(|s| s.name == "Pirate Aerotech")
        .expect("the fighter")
        .handle;
    for _ in 0..15 * SECOND {
        flight.session.step(&ActionState::default());
    }
    let runtime = &mut flight.session.runtime;
    let piece = (0..runtime.scenery.len())
        .find(|&i| runtime.scenery_statics[i].is_some_and(|link| link.handle == fighter))
        .expect("its collider");
    let height = runtime.scenery[piece].min.y;
    assert!(height > 7_000.0, "it is in the air: {height}");
    assert!(runtime.destroy_static_for_review(piece));
    // How low each piece comes, and that none is left when its ten seconds
    // are over.
    let pieces = |flight: &Assembled| -> Vec<(i32, f32)> {
        let wreck = mercs_sim::mission_runtime::WRECK_PIECE_OWNER;
        let parts = flight.session.runtime.effects.parts().iter();
        parts
            .filter(|part| part.owner == wreck)
            .map(|part| (part.node, part.position.y))
            .collect()
    };
    let mut lowest: std::collections::BTreeMap<_, _> = pieces(&flight).into_iter().collect();
    assert_eq!(lowest.len(), 7, "the whole of it");
    for _ in 0..12 * SECOND {
        flight.session.step(&ActionState::default());
        for (node, y) in pieces(&flight) {
            let low = lowest.get_mut(&node).expect("one of the seven");
            *low = low.min(y);
        }
    }
    println!("sig1scn1's pieces, from {height}: {lowest:?}");
    assert!(lowest.values().all(|low| *low < height - 3_000.0));
    assert!(pieces(&flight).is_empty(), "none is left in the air");
}

/// **Classic's hangs where it lost them**, as both builds' do, and its
/// helicopter; and so do a fighter in space and a DropShip under Enhanced.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_others_hang_as_before() {
    let bytes = archive();
    let hangs = |scene: &str, ruleset, wanted: &dyn Fn(&mercs_sim::mech::MechState) -> bool| {
        let falls = fly(&bytes, scene, ruleset, wanted, false);
        assert!(!falls.is_empty(), "{scene}");
        for fall in falls {
            assert!(fall.down.is_none(), "{scene}: {fall:?}");
        }
    };
    hangs("mcc5scn1", Ruleset::CLASSIC, &is_fighter);
    hangs("spa1scn1", Ruleset::ENHANCED, &is_fighter);
    hangs("sig1scn1", Ruleset::ENHANCED, &|m| m.flies());
    hangs("bet1scn1", Ruleset::CLASSIC, &is_helicopter);
}
