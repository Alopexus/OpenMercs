//! **A pilot's MASC in a net game** (`RULE` 147 and 148, protocols 32 and
//! 33, ADRs 0319 and 0320): the press crosses the wire's codec, and the
//! client's prediction steps the same boost as the server: under Enhanced's
//! rule its gauge, tick for tick, with the damage it costs the legs told by
//! the server and no correction for it; under Classic's the push on the same
//! keys of the stride, with the malfunction, which the server alone rolls,
//! one correction.
//!
//! In one process, no network: the match as the server steps it with two
//! pilots on bet1scn1, and a [`Predictor`] for each: pilot 0 in an Executioner
//! with MASC, pressing the key at full throttle, and pilot 1 in the scene's own
//! seat, a Mech without it.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test masc -- --ignored --test-threads=1 --nocapture
//! ```

use std::time::Instant;

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_netclient::predict::{Predictor, Reconciled, Smoothing, damage_of, groups_of, motion_of};
use mercs_server::convert;
use mercs_sim::mech::MechState;

/// Pilot 0's Mech, the Executioner Prime.
const MECH: &str = "exe00std";
/// The equipment's codes.
const MASC: std::ops::Range<u16> = 7_000..7_050;
/// Ticks from the match's start to the press (both reactors run by then).
const FROM: u32 = 1_300;
/// Ticks from the press to what the server does to the MASC (Classic's
/// malfunction, Enhanced's slot shot away), and to the end.
const FAILS: u32 = 12 * 182;
const END: u32 = 20 * 182;
/// How far ahead of the match each prediction steps, ticks.
const LEAD: u32 = 30;

/// One pilot's comparisons: the snapshots agreed, and each correction's tick
/// (from the press) and fields.
#[derive(Default)]
struct Seen {
    agreed: u32,
    corrections: Vec<(i64, Vec<&'static str>)>,
    /// Ticks the prediction's drive was pushed on.
    pushed: u32,
}

/// The match flown, pilot 0 pressing the key at `presses` (ticks from
/// [`FROM`]), and `done` to his Mech on the server at [`FAILS`]; `lost` leaves
/// his presses out of what the server steps, as if their packets never came.
fn fly(
    bytes: &[u8],
    ruleset: Ruleset,
    presses: &[u32],
    done: fn(&mut MechState),
    lost: bool,
) -> (Vec<Seen>, [Option<bool>; 2]) {
    let settings =
        mercs_server::match_settings(bytes, "bet1scn1", MECH, ruleset).expect("the configuration");
    let assemble = || {
        mercs_session::net_game::assemble_pilots(bytes, &settings, 2)
            .expect("bet1scn1 seats two")
            .session
    };
    let mut server = assemble();
    // Classic's malfunction comes when `done` says, not by a roll.
    server.runtime.masc_rolls = ruleset == Ruleset::ENHANCED;
    let mut predictors: Vec<Predictor> = (0..2)
        .map(|p| Predictor::new(assemble(), p, Smoothing::default()))
        .collect();
    let start = server.runtime.tick.max(0) as u32;
    for (p, predictor) in predictors.iter_mut().enumerate() {
        predictor.start(start, &motion_of(&server.runtime.pilots[p].mech));
    }
    let from = start + FROM;
    let given = |p: usize, t: u32| {
        let a = ActionState {
            throttle: if t >= from { 1.0 } else { 0.0 },
            toggle_masc: p == 0 && presses.iter().any(|press| t == from + press),
            ..ActionState::default()
        };
        convert::actions_of(&convert::input_of(&a))
    };
    let mut seen = [Seen::default(), Seen::default()];
    for t in start..from + END {
        for (p, predictor) in predictors.iter_mut().enumerate() {
            while predictor.next_tick().expect("started") <= t + LEAD {
                let at = predictor.next_tick().expect("started");
                predictor.step(at, &given(p, at), &[]);
                seen[p].pushed += u32::from(predictor.mech().masc.is_some_and(|m| m.pushing));
            }
        }
        let mut actions = [given(0, t), given(1, t)];
        actions[0].toggle_masc &= !lost;
        server.step_pilots(&actions);
        if t == from + FAILS && !lost {
            done(&mut server.runtime.pilots[0].mech);
        }
        let now = t + 1;
        if (now - start) % 6 != 0 {
            continue;
        }
        for (p, predictor) in predictors.iter_mut().enumerate() {
            let pilot = &server.runtime.pilots[p];
            predictor.tell_groups(now, groups_of(pilot));
            let answer = predictor.reconcile(
                now,
                &motion_of(&pilot.mech),
                Some(&damage_of(&pilot.mech)),
                Instant::now(),
            );
            if now < from {
                continue;
            }
            match answer {
                Reconciled::Agreed => seen[p].agreed += 1,
                Reconciled::Corrected(c) => {
                    let at = i64::from(c.tick) - i64::from(from);
                    println!(
                        "pilot {p}: corrected {at} ticks after the press: {:?}",
                        c.fields
                    );
                    seen[p].corrections.push((at, c.fields));
                }
                other => panic!("pilot {p}: {other:?} at {now}"),
            }
        }
    }
    let engaged = |p: usize| server.runtime.pilots[p].mech.masc.map(|masc| masc.engaged);
    for (p, predictor) in predictors.iter().enumerate() {
        assert_eq!(
            predictor.mech().masc.map(|masc| masc.engaged),
            engaged(p),
            "pilot {p}: the switch, predicted and true"
        );
        let legs = |mech: &MechState| [6, 7].map(|leg| mech.sections[leg].internal);
        assert_eq!(
            legs(predictor.mech()),
            legs(&server.runtime.pilots[p].mech),
            "pilot {p}: the legs, told and true"
        );
        println!(
            "pilot {p}: {} snapshots agreed, {} corrected, pushed {} ticks",
            seen[p].agreed,
            seen[p].corrections.len(),
            seen[p].pushed
        );
    }
    (seen.into(), [engaged(0), engaged(1)])
}

/// **The prediction steps the gauge as the server does** (`RULE` 148): ten
/// seconds on and then off, past the threshold for two and a half of them, and
/// no snapshot differs until a slot of the MASC is shot away on the server,
/// which is one correction. The pilot beside him, whose Mech has none, is
/// never corrected.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_masc_run_is_predicted_gauge_and_all() {
    let shot_away = |mech: &mut MechState| {
        let slots = mech
            .critical_slots
            .iter_mut()
            .find(|slots| slots.iter().any(|code| MASC.contains(code)))
            .expect("a MASC slot");
        let at = slots.iter().position(|code| MASC.contains(code)).unwrap();
        slots.remove(at);
        let legs = [6, 7].map(|leg| mech.sections[leg].internal / mech.undamaged[leg].internal);
        println!("the legs by then: {legs:?} of whole");
        assert!(legs.iter().all(|leg| (0.3..0.7).contains(leg)));
    };
    let (seen, engaged) = fly(
        &archive(),
        Ruleset::ENHANCED,
        &[0, 10 * 182],
        shot_away,
        false,
    );
    assert_eq!(engaged, [None, None]);
    assert!(seen[0].pushed > 9 * 182, "{}", seen[0].pushed);
    assert_eq!(seen[1].pushed, 0);
    assert_eq!(seen[0].corrections.len(), 1, "{:?}", seen[0].corrections);
    let (at, fields) = &seen[0].corrections[0];
    assert!((i64::from(FAILS)..i64::from(FAILS) + 12).contains(at));
    assert!(fields.contains(&"masc"), "{fields:?}");
    assert!(seen[1].corrections.is_empty(), "{:?}", seen[1].corrections);
    assert!(seen[0].agreed > 550);
}

/// **Left on, it switches itself off in one correction** (`RULE` 148): the
/// server's damage makes a leg give way, which his prediction cannot know
/// until it is told; then the limp, the switch and the second in which the
/// key is not taken are the server's, and no snapshot after it differs. His
/// press a moment after, meant to switch it off, switches nothing on.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_masc_left_on_switches_off_in_one_correction() {
    // 13.0 s for the Executioner; the late press half a second after.
    let late = 13 * 182 + 100;
    let (seen, engaged) = fly(&archive(), Ruleset::ENHANCED, &[0, late], |_| {}, false);
    assert_eq!(engaged, [Some(false), None]);
    println!("corrections: {:?}", seen[0].corrections);
    assert_eq!(seen[0].corrections.len(), 1, "{:?}", seen[0].corrections);
    let fields = &seen[0].corrections[0].1;
    assert!(fields.contains(&"masc") && fields.contains(&"impairment"));
    assert!(seen[0].agreed > 550);
}

/// **Classic's too**, the original's rule: the push follows the stride on
/// both sides, and the malfunction is one correction.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn classics_masc_is_predicted_and_its_malfunction_is_one_correction() {
    let (seen, engaged) = fly(
        &archive(),
        Ruleset::CLASSIC,
        &[0],
        MechState::masc_malfunctions,
        false,
    );
    assert_eq!(engaged, [Some(false), None]);
    assert!(seen[0].pushed > FAILS / 4, "{}", seen[0].pushed);
    assert_eq!(seen[0].corrections.len(), 1, "{:?}", seen[0].corrections);
    let (at, fields) = &seen[0].corrections[0];
    assert!((i64::from(FAILS)..i64::from(FAILS) + 12).contains(at));
    assert!(fields.contains(&"masc"), "{fields:?}");
    assert!(seen[1].corrections.is_empty(), "{:?}", seen[1].corrections);
}

/// **A press the server never had is put right** (the control: the compare
/// sees the switch and the gauge), under either rule.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_lost_masc_press_is_corrected() {
    let bytes = archive();
    for ruleset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
        let (seen, engaged) = fly(&bytes, ruleset, &[0], |_| {}, true);
        assert_eq!(engaged, [Some(false), None]);
        assert_eq!(seen[0].corrections.len(), 1, "{:?}", seen[0].corrections);
        assert!(seen[0].corrections[0].1.contains(&"masc"));
    }
}

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}
