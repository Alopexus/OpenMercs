//! **The chain trigger and the one weapon cursor in an Atlas** (`RULE` 133,
//! ADR 0260): a session (the controller mirrored as the HUD reads it) under
//! Classic (one cursor) and under Classic with `group_keys` at `RULE` 129's
//! sweep (two cursors, a Custom ruleset), and under Enhanced: the start (the
//! cursor and the HUD's row before any input, then the client's first input
//! and a trigger press at the first second with no key, ADR 0260
//! 2026-12-08); a number key, a trigger tap on a ready weapon, the release,
//! a press held on the same weapon while it recycles, the release; what
//! opens, what the cursor and the controller say, and the busy sound.
//! `MERCS_TRIGGER_START=none` leaves the client's first input out, as
//! `MERCS_START_WEAPON=none` does in the client. Also `RULE` 134's toggle,
//! 135's mode a group and 137's held group keys, each firing its own group.
//!
//! Archive instrument: `MERCS_PRJ` names the archive; `MERCS_TRIGGER_SCENE`
//! picks the scene (`bet1scn1` by default).
//!
//! ```text
//! cargo test --release -p mercs-session --features instruments --test trigger_cursor -- --ignored --nocapture
//! ```
#![cfg(feature = "instruments")]

use mercs_app::controller::PlayerController;
use mercs_app::input::ActionState;
use mercs_campaign::ruleset::{GroupKeys, Rules, Ruleset};
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::flight_record::SimInput;
use mercs_session::rules::FlightRules;
use mercs_sim::mission_runtime::MissionRuntime;

/// Ticks a second.
const SECOND: i32 = 181;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `scene` as a flight under `ruleset` starts it, the player in an Atlas.
fn mission(bytes: &[u8], scene: &str, ruleset: Ruleset) -> MissionRuntime {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec![scene.to_owned(), "--mech".to_owned(), "atl01std".to_owned()];
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &None,
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    // Nothing shoots the player in the window.
    for actor in &mut runtime.ai {
        actor.mech.slots.clear();
    }
    runtime
}

fn name(runtime: &MissionRuntime, slot: usize) -> String {
    let mount = &runtime.pilots[0].mech.slots[slot].mount;
    mount
        .catalog_index
        .and_then(mercs_sim::weapon_catalog::entry_at)
        .map_or_else(|| "?".to_owned(), |e| e.name.trim().to_owned())
}

/// One phase: `ticks` steps with the trigger `down`; prints the cycles
/// opened by slot, the busy sounds, the cursor and the controller.
fn phase(session: &mut Session, label: &str, down: bool, ticks: i32) -> (Vec<usize>, usize) {
    let actions = ActionState {
        fire: down,
        ..ActionState::default()
    };
    let mut opened = Vec::new();
    let mut busy = 0;
    for _ in 0..ticks {
        session.step(&actions);
        for shot in &session.runtime.pilots[0].mech.last_shots {
            if shot.first_of_cycle {
                opened.push(shot.slot);
            }
        }
        busy += session
            .runtime
            .sounds
            .iter()
            .filter(|r| r.resource == mercs_sim::audio::WEAPON_BUSY_SOUND)
            .count();
    }
    let mech = &session.runtime.pilots[0].mech;
    println!(
        "  {label:>24}: opened {:?}; busy sounds {busy}; cursor {:?}; controller (the HUD's row) {:?}; slot 0 {:?}",
        opened
            .iter()
            .map(|s| format!("{s}:{}", name(&session.runtime, *s)))
            .collect::<Vec<_>>(),
        mech.group_cursor,
        session.controller.selected_weapon(),
        mech.slots.first().map(|s| s.phase)
    );
    (opened, busy)
}

#[test]
#[ignore = "archive instrument"]
fn the_chain_trigger_under_one_cursor_and_under_the_sweep() {
    let bytes = archive();
    let scene = std::env::var("MERCS_TRIGGER_SCENE").unwrap_or_else(|_| "bet1scn1".to_owned());
    let sweep = Ruleset {
        rules: Rules {
            group_keys: GroupKeys::Sweep,
            ..Rules::CLASSIC
        },
        ..Ruleset::CLASSIC
    };
    // 133's own row pinned by the field: Classic's column is `RULE` 134's
    // toggle since 2026-12-09 (ADR 0266), whose trigger and cursor are
    // 133's; the toggle's row beside it.
    let cursor = Ruleset {
        rules: Rules {
            group_keys: GroupKeys::Cursor,
            ..Rules::CLASSIC
        },
        ..Ruleset::CLASSIC
    };
    // The client's first input of a mission started for play (its
    // `select_start_weapon`, ADR 0260 2026-12-08): weapon 1, under every
    // preset; `MERCS_START_WEAPON=none` (here `MERCS_TRIGGER_START=none`)
    // for none, as before.
    let client_start = !std::env::var("MERCS_TRIGGER_START").is_ok_and(|v| v == "none");
    for (label, ruleset) in [
        ("Classic, cursor (133)", cursor),
        ("Classic (toggle, 134)", Ruleset::CLASSIC),
        ("Classic, sweep (129, before)", sweep),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        let runtime = mission(&bytes, &scene, ruleset);
        println!(
            "== {scene}, {label}: runtime.group_keys {:?}",
            runtime.group_keys
        );
        for slot in 0..runtime.pilots[0].mech.slots.len() {
            let s = &runtime.pilots[0].mech.slots[slot];
            println!(
                "  slot {slot}: {} group {} repeats {} recycle {}",
                name(&runtime, slot),
                s.mount.group,
                s.mount.class.repeats_on_hold,
                s.mount.class.recycle_ticks
            );
        }
        let pan = runtime.pilots[0].mech.spec.torso_pan_limit_degrees;
        let mut session = Session::new(runtime, PlayerController::new(pan));
        println!(
            "  {:>24}: cursor {:?}; controller (the HUD's row) {:?}",
            "the start, no input",
            session.runtime.pilots[0].mech.group_cursor,
            session.controller.selected_weapon()
        );
        if client_start {
            session.sim_input(SimInput::SelectWeapon(Some(0)));
        }
        // A tap of the trigger each second, no key, until it acts (the
        // reactor starts first: a mission opens powered down).
        let mut acted_at = None;
        for second in 1..=30 {
            for _ in 0..SECOND - 2 {
                session.step(&ActionState::default());
            }
            let live = session.runtime.pilots[0].mech.power.state;
            let (opened, busy) = phase(&mut session, &format!("tap at {second} s"), true, 1);
            let firing = opened.contains(&0)
                || session.runtime.pilots[0]
                    .mech
                    .slots
                    .first()
                    .is_some_and(|s| s.phase != mercs_sim::weapons::SlotPhase::Ready);
            phase(&mut session, "release", false, 1);
            if firing || busy > 0 {
                println!(
                    "  {label}: the first tap that acted, at {second} s (power before it {live:?}): slot 0 firing {firing}, busy sounds {busy}"
                );
                acted_at = Some(second);
                break;
            }
        }
        println!("  {label}: the first tap acted at {acted_at:?} s");
        phase(&mut session, "settle 30 s", false, 30 * SECOND);
        session.sim_input(SimInput::SelectWeapon(Some(0)));
        phase(&mut session, "key 1", false, 1);
        let (tap, _) = phase(&mut session, "tap", true, 1);
        phase(&mut session, "release", false, 1);
        session.sim_input(SimInput::SelectWeapon(Some(0)));
        phase(&mut session, "key 1 again", false, 1);
        let (held, busy) = phase(&mut session, "press held 3 s, recycling", true, 3 * SECOND);
        phase(&mut session, "release", false, 1);
        session.sim_input(SimInput::SelectWeapon(None));
        phase(&mut session, "key 0", false, 1);
        println!(
            "  {label}: the tap opened slot 0 {}; the held press on it opened it {} times; busy sounds {busy}",
            tap.contains(&0),
            held.iter().filter(|s| **s == 0).count()
        );
    }
}

/// One tap of `keys` (a group key `group`, or the trigger with `group`
/// `None`) and its release, then `rest` ticks up: the cycles opened by
/// slot, the busy sounds, the heat at the top.
fn tap(session: &mut Session, group: Option<u8>, rest: i32) -> (Vec<usize>, usize, f32) {
    let down = ActionState {
        fire_group: group,
        fire: group.is_none(),
        ..ActionState::default()
    };
    let mut opened = Vec::new();
    let mut busy = 0;
    let mut top = session.runtime.pilots[0].mech.heat.current;
    for tick in 0..rest + 2 {
        let actions = if tick == 0 {
            down
        } else {
            ActionState::default()
        };
        session.step(&actions);
        for shot in &session.runtime.pilots[0].mech.last_shots {
            if shot.first_of_cycle {
                opened.push(shot.slot);
            }
        }
        busy += session
            .runtime
            .sounds
            .iter()
            .filter(|r| r.resource == mercs_sim::audio::WEAPON_BUSY_SOUND)
            .count();
        top = top.max(session.runtime.pilots[0].mech.heat.current);
    }
    (opened, busy, top)
}

/// **`RULE` 134, a group key under the toggle, in an Atlas** (ADR 0266; the
/// owner on checklist 8, block 1): Classic's column, bet1scn1 by default.
/// All ten weapons are in group 1 (`fire_group` 0). Under chain fire ten
/// taps of the group key, 0.5 s apart, open one weapon each, slots 0 to 9 in
/// order, the release stepping the cursor and the HUD's row; the heat after
/// one tap and after ten. Under group fire one tap opens all ten; its heat.
/// Then, under chain fire, the trigger as `RULE` 133's: a tap fires the
/// cursor's weapon and the release steps it. Asserts each, prints the
/// figures. Under `MERCS_GROUP_KEYS=cursor` (133) a tap opened all ten.
#[test]
#[ignore = "archive instrument"]
fn the_group_key_follows_the_toggle() {
    let bytes = archive();
    let scene = std::env::var("MERCS_TRIGGER_SCENE").unwrap_or_else(|_| "bet1scn1".to_owned());
    let start = |label: &str| {
        let runtime = mission(&bytes, &scene, Ruleset::CLASSIC);
        assert_eq!(
            runtime.group_keys,
            mercs_sim::group_keys::GroupKeys::Toggle,
            "Classic's column"
        );
        let pan = runtime.pilots[0].mech.spec.torso_pan_limit_degrees;
        let mut session = Session::new(runtime, PlayerController::new(pan));
        // The reactor's start and every weapon ready, the heat down.
        phase(
            &mut session,
            &format!("{label}: settle 30 s"),
            false,
            30 * SECOND,
        );
        session
    };
    let slots = {
        let session = start("count");
        let mech = &session.runtime.pilots[0].mech;
        assert!(
            mech.slots.iter().all(|s| s.mount.group == 0),
            "the Atlas's weapons all in group 1"
        );
        mech.slots.len()
    };
    println!("== {scene}, Classic (toggle, 134), atl01std: {slots} weapons in group 1");

    // Chain fire (the shipped state): one weapon a tap, marched.
    let mut session = start("chain fire");
    assert!(session.runtime.pilots[0].chain_fire, "chain fire ships");
    let heat0 = session.runtime.pilots[0].mech.heat.current;
    let mut marched = Vec::new();
    let mut heat_one = 0.0;
    for n in 0..slots {
        let cursor = session.runtime.pilots[0].mech.group_cursor;
        let (opened, busy, top) = tap(&mut session, Some(0), SECOND / 2);
        let after = session.runtime.pilots[0].mech.group_cursor;
        println!(
            "  tap {}: cursor {cursor:?} -> {after:?} (HUD row {:?}); opened {:?}; busy {busy}; heat top {top:.1}",
            n + 1,
            session.controller.selected_weapon(),
            opened
                .iter()
                .map(|s| format!("{s}:{}", name(&session.runtime, *s)))
                .collect::<Vec<_>>()
        );
        assert_eq!(opened, vec![n], "tap {}: one weapon, the cursor's", n + 1);
        assert_eq!(busy, 0);
        assert_eq!(after, session.controller.selected_weapon(), "one cursor");
        if n == 0 {
            heat_one = top;
        }
        marched.extend(opened);
    }
    let heat_ten = session.runtime.pilots[0].mech.heat.current;
    let mut top_ten = heat_ten;
    for _ in 0..2 * SECOND {
        session.step(&ActionState::default());
        top_ten = top_ten.max(session.runtime.pilots[0].mech.heat.current);
    }
    println!(
        "  chain fire: heat {heat0:.1} at the start, top {heat_one:.1} after one tap, {heat_ten:.1} after ten (top {top_ten:.1} in the 2 s after)"
    );
    assert_eq!(marched, (0..slots).collect::<Vec<_>>(), "marched through");

    // Group fire: the whole group at one tap.
    let mut session = start("group fire");
    session.step(&ActionState {
        toggle_group_fire: true,
        ..ActionState::default()
    });
    session.step(&ActionState::default());
    assert!(!session.runtime.pilots[0].chain_fire, "group fire engaged");
    let (mut opened, busy, top) = tap(&mut session, Some(0), 2 * SECOND);
    opened.sort_unstable();
    println!("  group fire: one tap opened {opened:?}; busy {busy}; heat top {top:.1}");
    assert_eq!(opened, (0..slots).collect::<Vec<_>>(), "the whole group");

    // The trigger under chain fire, as 133's: the cursor's weapon, and the
    // release steps it.
    let mut session = start("trigger");
    let cursor = session.runtime.pilots[0].mech.group_cursor;
    let (opened, busy, _) = tap(&mut session, None, SECOND / 2);
    let after = session.runtime.pilots[0].mech.group_cursor;
    println!("  trigger: cursor {cursor:?} -> {after:?}; opened {opened:?}; busy {busy}");
    assert_eq!(opened, vec![0], "the trigger fires the cursor's weapon");
    assert_eq!(after, Some(1), "the release steps it");
}

/// **`RULE` 135, a fire mode a weapon group, in an Atlas** (ADR 0267; the
/// owner, 2026-12-09): Enhanced's column, bet1scn1 by default, weapon 1
/// selected as the client's first input does. The Atlas's ten weapons are
/// all in group 1; slots 6 on are put in group 2 here. Under chain fire (the
/// start) six taps of group key 1 open one weapon each and march the group
/// as Enhanced's walk does (the first tap the group's second weapon), and a
/// tap of group key 2 opens one. The toggle with weapon 1 selected puts
/// group 1 alone in group fire and says so on the bar: one tap of group key
/// 1 opens all six, one of group key 2 still one. The toggle again puts it
/// back. Under the lever back (`Walk`, the whole Mech's toggle) the same
/// toggle puts group 2 in group fire too. Asserts each, prints the figures.
#[test]
#[ignore = "archive instrument"]
fn each_group_has_its_own_fire_mode() {
    let bytes = archive();
    let scene = std::env::var("MERCS_TRIGGER_SCENE").unwrap_or_else(|_| "bet1scn1".to_owned());
    let start = |label: &str, ruleset: Ruleset| {
        let runtime = mission(&bytes, &scene, ruleset);
        let pan = runtime.pilots[0].mech.spec.torso_pan_limit_degrees;
        let mut session = Session::new(runtime, PlayerController::new(pan));
        session.sim_input(SimInput::SelectWeapon(Some(0)));
        for slot in session.runtime.pilots[0].mech.slots.iter_mut().skip(6) {
            slot.mount.group = 1;
            // And its set, which `RULE` 142 (Enhanced's column) reads.
            slot.groups = mercs_sim::group_keys::set_of(1);
        }
        phase(
            &mut session,
            &format!("{label}: settle 30 s"),
            false,
            30 * SECOND,
        );
        session
    };
    let toggle = |session: &mut Session| {
        session.step(&ActionState {
            toggle_group_fire: true,
            ..ActionState::default()
        });
        session.step(&ActionState::default());
        session
            .runtime
            .message_bar
            .lines()
            .iter()
            .flatten()
            .map(|line| (*line).to_owned())
            .collect::<Vec<_>>()
    };
    let named = |session: &Session, opened: &[usize]| {
        opened
            .iter()
            .map(|s| format!("{s}:{}", name(&session.runtime, *s)))
            .collect::<Vec<_>>()
    };

    // Chain fire, every group (the start): the walk, one weapon a tap.
    let mut session = start("chain fire", Ruleset::ENHANCED);
    // Enhanced's column is 142's shared groups since `RULE` 142 (ADR
    // 0282), which keep 137's keys and 135's modes: one key at a time is
    // 135's, and a weapon in one group flies as it did.
    assert_eq!(
        session.runtime.group_keys,
        mercs_sim::group_keys::GroupKeys::Shared,
        "Enhanced's column"
    );
    let slots = session.runtime.pilots[0].mech.slots.len();
    assert_eq!(slots, 10, "the Atlas's ten weapons");
    assert_eq!(session.runtime.pilots[0].group_fire_by_group, [false; 5]);
    println!("== {scene}, Enhanced (mode a group, 135), atl01std: slots 0-5 group 1, 6-9 group 2");
    let mut marched = Vec::new();
    for n in 0..6 {
        let (opened, _, top) = tap(&mut session, Some(0), SECOND / 2);
        println!(
            "  chain fire, group 1 tap {}: opened {:?}; heat top {top:.1}",
            n + 1,
            named(&session, &opened)
        );
        assert_eq!(opened.len(), 1, "tap {}: one weapon", n + 1);
        marched.extend(opened);
    }
    assert_eq!(
        marched,
        vec![1, 2, 3, 4, 5, 0],
        "group 1 marched as the walk"
    );
    let (opened, _, _) = tap(&mut session, Some(1), SECOND / 2);
    println!(
        "  chain fire, group 2 tap: opened {:?}",
        named(&session, &opened)
    );
    assert_eq!(opened, vec![7], "group 2: one weapon, as the walk");

    // Group 1 toggled with weapon 1 selected: group 1 together, group 2 not.
    let mut session = start("group 1 in group fire", Ruleset::ENHANCED);
    let line = toggle(&mut session);
    let modes = session.runtime.pilots[0].group_fire_by_group;
    println!("  toggle with weapon 1 selected: modes {modes:?}; the bar {line:?}");
    assert_eq!(modes, [true, false, false, false, false], "group 1 alone");
    assert_eq!(
        line,
        vec!["Group 1: group fire".to_owned()],
        "the bar names it"
    );
    let (mut opened, _, top) = tap(&mut session, Some(0), 2 * SECOND);
    opened.sort_unstable();
    println!(
        "  group fire, group 1 tap: opened {:?}; heat top {top:.1}",
        named(&session, &opened)
    );
    assert_eq!(opened, (0..6).collect::<Vec<_>>(), "group 1 together");
    let (opened, _, _) = tap(&mut session, Some(1), SECOND / 2);
    println!(
        "  chain fire still, group 2 tap: opened {:?}",
        named(&session, &opened)
    );
    assert_eq!(opened, vec![7], "group 2 untouched: one weapon");
    let line = toggle(&mut session);
    println!(
        "  toggle again: modes {:?}; the bar {line:?}",
        session.runtime.pilots[0].group_fire_by_group
    );
    assert_eq!(session.runtime.pilots[0].group_fire_by_group, [false; 5]);
    assert_eq!(
        line,
        vec!["Group 1: chain fire".to_owned()],
        "the new line replaces the old"
    );

    // The lever back (`MERCS_GROUP_KEYS=walk`): the whole Mech's toggle.
    let walk = Ruleset {
        rules: Rules {
            group_keys: GroupKeys::Walk,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    };
    let mut session = start("walk, the whole Mech", walk);
    let line = toggle(&mut session);
    assert!(!session.runtime.pilots[0].chain_fire, "the whole Mech");
    let (mut opened, _, _) = tap(&mut session, Some(1), 2 * SECOND);
    opened.sort_unstable();
    println!(
        "  walk (the lever back): toggle, the bar {line:?}; group 2 tap opened {:?}",
        named(&session, &opened)
    );
    assert_eq!(opened, (6..10).collect::<Vec<_>>(), "group 2 together too");
}

/// What two group keys held as the client holds them did: the cycles opened
/// by slot, the heat's top, the rounds the bins gave, the HUD's row and the
/// cursor at the end.
struct Held {
    opened: Vec<usize>,
    top: f32,
    rounds: i32,
    row: Option<usize>,
    cursor: Option<usize>,
}

/// **`keys` held for `ticks`, as the client sends them** (`RULE` 137, ADR
/// 0272): every held key in `fire_groups`, and `fire_group` naming one held
/// key a frame in turn (`next_group`, a frame three ticks), the trigger
/// `fire` beside them.
fn hold(session: &mut Session, keys: u8, fire: bool, ticks: i32) -> Held {
    let rounds = |session: &Session| -> i32 {
        session.runtime.pilots[0]
            .mech
            .ammunition
            .iter()
            .map(|bin| bin.rounds)
            .sum()
    };
    let before = rounds(session);
    let mut opened = Vec::new();
    let mut top = session.runtime.pilots[0].mech.heat.current;
    let mut turn: Option<u8> = None;
    for tick in 0..ticks {
        if tick % 3 == 0 {
            let from = turn.map_or(0, |group| group + 1);
            turn = (0..5u8)
                .map(|k| (from + k) % 5)
                .find(|group| keys & (1 << group) != 0);
        }
        session.step(&ActionState {
            fire,
            fire_group: turn,
            fire_groups: keys,
            ..ActionState::default()
        });
        for shot in &session.runtime.pilots[0].mech.last_shots {
            if shot.first_of_cycle {
                opened.push(shot.slot);
            }
        }
        top = top.max(session.runtime.pilots[0].mech.heat.current);
    }
    Held {
        opened,
        top,
        rounds: before - rounds(session),
        row: session
            .controller
            .selected_weapon()
            .or(session.runtime.pilots[0].mech.group_cursor),
        cursor: session.runtime.pilots[0].mech.group_cursor,
    }
}

/// **`RULE` 137, every held group key fires its own group, in an Atlas**
/// (ADR 0272; the owner on checklist 9, block 8): Enhanced's column,
/// bet1scn1 by default, weapon 1 selected as the client's first input does,
/// slots 6 on in group 2 (an ER large laser, a machine gun, two LRM 20s: the
/// rounds say group 2 fired), slots 0 to 5 in group 1 (lasers: the heat
/// says it). Group 1 in group fire held 2 s alone, then held on with group
/// key 2 held beside it 4 s, as the client sends two held buttons (each
/// frame's `fire_group` one of them in turn, `fire_groups` both):
///
/// - group 2 in chain fire: group 2 opens its press's weapon (the group's
///   second, slot 7, the walk's) and re-fires it while held, and group 1
///   keeps opening; the HUD's row stays on weapon 1;
/// - group 2 in group fire: every weapon of group 2 opens, group 1 keeps
///   opening;
/// - the trigger beside a held group key (weapon 7 selected, group 2 in chain
///   fire): it fires the selected weapon as it does alone;
/// - the lever back (`Groups`, 135 as flown) with group 2 in chain fire: group
///   2 opens nothing, the fault he reported.
///
/// Asserts each, prints the figures.
#[test]
#[ignore = "archive instrument"]
fn held_group_keys_each_fire_their_own_group() {
    let bytes = archive();
    let scene = std::env::var("MERCS_TRIGGER_SCENE").unwrap_or_else(|_| "bet1scn1".to_owned());
    let toggle = |session: &mut Session, slot: usize| {
        session.sim_input(SimInput::SelectWeapon(Some(slot)));
        session.step(&ActionState {
            toggle_group_fire: true,
            ..ActionState::default()
        });
        session.step(&ActionState::default());
        session.sim_input(SimInput::SelectWeapon(Some(0)));
    };
    let start = |label: &str, ruleset: Ruleset, group_2_fire: bool| {
        let runtime = mission(&bytes, &scene, ruleset);
        let pan = runtime.pilots[0].mech.spec.torso_pan_limit_degrees;
        let mut session = Session::new(runtime, PlayerController::new(pan));
        session.sim_input(SimInput::SelectWeapon(Some(0)));
        for slot in session.runtime.pilots[0].mech.slots.iter_mut().skip(6) {
            slot.mount.group = 1;
            // And its set, which `RULE` 142 (Enhanced's column) reads.
            slot.groups = mercs_sim::group_keys::set_of(1);
        }
        phase(
            &mut session,
            &format!("{label}: settle 30 s"),
            false,
            30 * SECOND,
        );
        toggle(&mut session, 0);
        if group_2_fire {
            toggle(&mut session, 6);
        }
        let modes = session.runtime.pilots[0].group_fire_by_group;
        assert_eq!(&modes[..2], &[true, group_2_fire], "{label}: the modes");
        session
    };
    let groups_of = |session: &Session, opened: &[usize]| -> [usize; 2] {
        let mut count = [0; 2];
        for slot in opened {
            let group = usize::from(session.runtime.pilots[0].mech.slots[*slot].mount.group);
            count[group.min(1)] += 1;
        }
        count
    };
    let report = |session: &Session, label: &str, held: &Held| {
        println!(
            "  {label:>34}: opened {:?} (by group {:?}); heat top {:.1}; rounds {}; the HUD's row {:?}, cursor {:?}",
            held.opened,
            groups_of(session, &held.opened),
            held.top,
            held.rounds,
            held.row,
            held.cursor
        );
    };
    println!("== {scene}, Enhanced, atl01std: slots 0-5 group 1 (group fire), 6-9 group 2");

    // Group 2 in chain fire.
    let mut session = start("2 chain", Ruleset::ENHANCED, false);
    // `RULE` 142's shared groups since 142, 137's keys with one group a
    // weapon here.
    assert_eq!(
        session.runtime.group_keys,
        mercs_sim::group_keys::GroupKeys::Shared,
        "Enhanced's column"
    );
    let alone = hold(&mut session, 0b01, false, 2 * SECOND);
    report(&session, "chain: group 1 alone 2 s", &alone);
    assert_eq!(groups_of(&session, &alone.opened)[1], 0, "group 2 not held");
    assert!(
        (0..6).all(|slot| alone.opened.contains(&slot)),
        "group 1 together"
    );
    let both = hold(&mut session, 0b11, false, 4 * SECOND);
    report(&session, "chain: + group 2 held 4 s", &both);
    let [one, two] = groups_of(&session, &both.opened);
    assert!(one > 0, "group 1 keeps firing");
    assert!(two > 0, "group 2 fires beside it");
    assert_eq!(
        both.opened.iter().find(|s| **s >= 6),
        Some(&7),
        "group 2's press fires its second weapon, the walk's"
    );
    assert!(
        both.opened.iter().all(|s| *s < 6 || *s == 7),
        "chain fire: group 2 re-fires its press's weapon alone"
    );
    assert!(both.rounds > 0, "group 2's machine gun takes rounds");
    assert!(
        both.top >= alone.top,
        "the heat goes on rising with group 1"
    );
    assert_eq!(both.row, Some(0), "the HUD's row stays on weapon 1");

    // Group 2 in group fire.
    let mut session = start("2 group", Ruleset::ENHANCED, true);
    let _ = hold(&mut session, 0b01, false, 2 * SECOND);
    let both = hold(&mut session, 0b11, false, 4 * SECOND);
    report(&session, "group: + group 2 held 4 s", &both);
    let [one, _] = groups_of(&session, &both.opened);
    assert!(one > 0, "group 1 keeps firing");
    assert!(
        (6..10).all(|slot| both.opened.contains(&slot)),
        "group 2 together beside it"
    );
    assert!(both.rounds > 0, "group 2's rounds");
    assert_eq!(both.row, Some(0), "the HUD's row stays on weapon 1");

    // The trigger beside a held group key: weapon 8 (slot 7) selected,
    // group 2 in chain fire.
    let mut session = start("trigger", Ruleset::ENHANCED, false);
    session.sim_input(SimInput::SelectWeapon(Some(7)));
    let both = hold(&mut session, 0b01, true, 2 * SECOND);
    report(&session, "trigger on slot 7 + group 1 held", &both);
    assert!(
        both.opened.contains(&7),
        "the trigger fires the selected weapon"
    );
    assert!(
        (0..6).all(|slot| both.opened.contains(&slot)),
        "and group 1 fires together beside it"
    );

    // The lever back: 135 as flown.
    let groups = Ruleset {
        rules: Rules {
            group_keys: GroupKeys::Groups,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    };
    let mut session = start("135", groups, false);
    let _ = hold(&mut session, 0b01, false, 2 * SECOND);
    let both = hold(&mut session, 0b11, false, 4 * SECOND);
    report(&session, "135 (the lever back): + group 2", &both);
    assert_eq!(
        groups_of(&session, &both.opened)[1],
        0,
        "135: group 2 in chain fire never fires beside a held key"
    );
}
