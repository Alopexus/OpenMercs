//! **`sol1scn1`'s three champions start in their caves** (`RULE` 154, ADR
//! 0328, `mercs_sim::arena_starts`; a player's report: "the enemy mechs are
//! not currently spawning in their respective 'cave' starting locations").
//!
//! Flown headless as a launch builds it, the player at his own start.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test arena_starts -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::assembly::{self, Assembled};
use mercs_session::rules::FlightRules;
use mercs_sim::arena_starts::ArenaStarts;
use mercs_sim::mech::MechState;

/// Ticks a second.
const SECOND: u32 = 181;
const PRESETS: [(&str, Ruleset); 2] = [
    ("Classic", Ruleset::CLASSIC),
    ("Enhanced", Ruleset::ENHANCED),
];

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn start(bytes: &[u8], rules: &FlightRules) -> Assembled {
    assembly::assemble(
        bytes,
        &["sol1scn1".to_owned()],
        None,
        None,
        rules,
        mercs_session::world_repair::options(rules),
    )
    .expect("sol1scn1 assembles")
}

fn metres(mech: &MechState) -> [f32; 3] {
    let p = mech.position;
    [p.x / 100.0, p.y / 100.0, p.z / 100.0]
}

fn points(mech: &MechState) -> f32 {
    mech.sections
        .iter()
        .map(|s| s.front_armor.max(0.0) + s.rear_armor.max(0.0) + s.internal.max(0.0))
        .sum()
}

/// Where the four Mechs stand once they are on their ground, in metres and
/// degrees, the player first and then groups 1 to 3.
fn placed(bytes: &[u8], rules: &FlightRules) -> Vec<(u8, [f32; 3], f32)> {
    let mut flight = start(bytes, rules);
    for _ in 0..SECOND {
        flight.session.step(&ActionState::default());
    }
    let runtime = &flight.session.runtime;
    let mut all = vec![(
        runtime.pilots[0].group,
        metres(&runtime.pilots[0].mech),
        runtime.pilots[0].mech.heading_degrees,
    )];
    for actor in &runtime.ai {
        all.push((actor.group, metres(&actor.mech), actor.mech.heading_degrees));
    }
    all
}

/// **Each champion starts 270 m out on its own side of the arena**, as far
/// as the player on his, and none in the middle.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn the_champions_start_in_their_caves_in_both_presets() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let placed = placed(&bytes, &FlightRules::of(preset));
        println!("{name}: {placed:?}");
        assert_eq!(placed.len(), 4, "{name}");
        for (group, at, _) in placed {
            let out = at[0].hypot(at[2]);
            assert!(
                (out - 270.0).abs() < 15.0,
                "{name}: group {group} starts {out:.0} m from the middle, at {at:?}"
            );
        }
    }
}

/// **The rule before** (`MERCS_ARENA_STARTS=titanium`, and every recording
/// made before 154): the three together in the middle, at the 16-bit
/// archive's own markers.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn under_the_rule_before_the_champions_start_in_the_middle() {
    let bytes = archive();
    let mut rules = FlightRules::of(Ruleset::ENHANCED);
    rules.arena_starts = ArenaStarts::Titanium;
    for (group, at, _) in &placed(&bytes, &rules)[1..] {
        let out = at[0].hypot(at[2]);
        assert!(out < 1.0, "group {group} starts {out:.1} m from the middle");
    }
}

/// **Each champion stands on its cave's floor, turns and walks out**, in
/// both presets: on the floor a second in, at the height the player has in
/// his cave, never under it, and out on the arena's slope inside two
/// minutes, the player standing in his own cave. Enhanced's third is out of
/// his cave in under a minute and fights along the rim (90 s to the slope);
/// while the way out (`RULE` 157) backed him against his back wall it was
/// over two.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn each_champion_walks_out_of_its_cave() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let mut flight = start(&bytes, &FlightRules::of(preset));
        let mut out: [Option<u32>; 3] = [None; 3];
        for tick in 0..120 * SECOND {
            flight.session.step(&ActionState::default());
            let runtime = &mut flight.session.runtime;
            runtime.pilots[0].mech.sections = runtime.pilots[0].mech.undamaged;
            let floor = runtime.pilots[0].mech.position.y;
            for (champion, out) in runtime.ai.iter().zip(&mut out) {
                let at = champion.mech.position;
                if tick == SECOND {
                    assert!(
                        (at.y - floor).abs() < 1.0,
                        "{name}: group {} at {:.1} m, the player at {:.1} m",
                        champion.group,
                        at.y / 100.0,
                        floor / 100.0
                    );
                }
                assert!(at.y > -1.0, "{name}: group {} fell", champion.group);
                if out.is_none() && at.x.hypot(at.z) < 20_000.0 {
                    *out = Some(tick / SECOND);
                }
            }
        }
        println!("{name}: out of their caves at {out:?} s");
        assert!(out.iter().all(Option::is_some), "{name}: {out:?}");
    }
}

/// The mission's first minutes, the player whole and standing: every Mech's
/// place, heading and points every ten seconds.
#[test]
#[ignore = "needs MERCS_PRJ; a diagnostic"]
fn diagnostic_the_champions_every_ten_seconds() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let rules = FlightRules::of(preset);
        let mut flight = start(&bytes, &rules);
        println!("== {name}");
        for tick in 0..=300 * SECOND {
            if tick % (10 * SECOND) == 0 || tick == 1 {
                let runtime = &flight.session.runtime;
                let mut row = format!("{:4} s", tick / SECOND);
                let player = &runtime.pilots[0].mech;
                let at = metres(player);
                row += &format!(" | player {:.0},{:.0},{:.0}", at[0], at[1], at[2]);
                for actor in &runtime.ai {
                    let at = metres(&actor.mech);
                    row += &format!(
                        " | g{} {:.0},{:.1},{:.0} h{:.0} {:.0}{}",
                        actor.group,
                        at[0],
                        at[1],
                        at[2],
                        actor.mech.heading_degrees,
                        points(&actor.mech),
                        if actor.mech.destroyed { " dead" } else { "" }
                    );
                }
                println!("{row}");
            }
            flight.session.step(&ActionState::default());
            let player = &mut flight.session.runtime.pilots[0].mech;
            player.sections = player.undamaged;
        }
    }
}
