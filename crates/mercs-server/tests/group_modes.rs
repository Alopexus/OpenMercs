//! **Each weapon group's own fire mode in a net game** (tester feedback
//! item 32, protocol 30): under Enhanced's rules the server's simulation
//! keeps each pilot's five modes, as single player does, and each client's
//! prediction applies the same rule from the same inputs.
//!
//! In one process, no network: the match as the server steps it with two
//! pilots on bet1scn1, and a [`Predictor`] for each, every input crossing
//! the wire's codec (`convert::input_of`, then `actions_of`) before either
//! steps it. Each pilot puts his first two weapons in group 1; pilot 0 sets
//! group 1 to group fire with `\`, pilot 1 puts a third weapon in group 3 and
//! sets that group to group fire. Both then press group key 1: pilot 0's
//! group fires together, pilot 1's one weapon a press. Every server state
//! compared agrees with the prediction, the modes among it, and the shots
//! the prediction fired are the server's.
//!
//! Then **through the loopback**, clear and lossy: a host and two bots
//! flying the same scripts, each predicting its own Mech.
//!
//! **And a weapon in several groups** (tester feedback item 29, `RULE` 142,
//! on protocol 30): the same two ways, each pilot setting his weapons'
//! groups from the grid cursor (its steps and toggle ride the input), the
//! sets and the cursor told in his own status and compared by his
//! prediction as the modes are.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test group_modes -- --ignored --test-threads=1 --nocapture
//! ```

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::{Event, HandshakeTerms};
use mercs_netclient::predict::{Predictor, Reconciled, Smoothing, damage_of, groups_of, motion_of};
use mercs_server::bot::{self, BotConfig, BotReport};
use mercs_server::convert;
use mercs_server::host::{self, HostConfig};
use mercs_session::flight_record::{Flight, RecordedInput, SimInput};
use mercs_sim::mission_runtime::Pilot;

/// What the server tells the predictor of pilot `pilot` beside his
/// movement and damage: his weapon groups (protocol 30); with `wrong`,
/// group 2's mode the other way round (the control).
/// With `wrong_set` (item 29, `RULE` 142) weapon 1's set instead, group 3
/// in or out.
fn tell(predictor: &mut Predictor, tick: u32, pilot: &Pilot, wrong: bool, wrong_set: bool) {
    let mut groups = groups_of(pilot);
    if wrong {
        match groups.shared.as_mut().filter(|_| wrong_set) {
            Some(shared) => shared.sets[1] ^= 0b100,
            None => groups.group_fire ^= 0b10,
        }
    }
    predictor.tell_groups(tick, groups);
}

/// A script: pilot `p`'s actions and orders at `ft` ticks from its start.
type Script = fn(usize, i64) -> (ActionState, Vec<SimInput>);

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// Ticks from the script's start at which group key 1 is pressed (held
/// three ticks).
const PRESS: i64 = 330;

/// **Ticks between an order and the input that reads it** (330 ms): a
/// selection is an order, on the reliable stream, and `Shift+1` and `\`
/// ride the input datagrams, so on a lossy link a press given a tick after
/// its selection may reach the server first and act on the selection the
/// server still holds. With a one-tick gap, one of four runs at 75 ms and
/// 2 % loss (2026-12-17) left pilot 0's `\` untaken on the server (his
/// prediction corrected to it, "groups"); with this gap a late order (one
/// of bot 1's in its run) changes nothing. A pilot selects, then presses;
/// the script leaves more than a round trip and a resend between them.
const GAP: i64 = 60;

/// Ticks from the match's start to the scripts' (both reactors run from
/// about 1,204 on bet1scn1).
const FROM: u32 = 1_300;

/// How far ahead of the match each prediction steps, ticks.
const LEAD: u32 = 30;

/// **Pilot `p`'s script** at `ft` ticks from its start: his actions and
/// the orders given on the tick. Both put weapons 0 and 1 in group 1
/// (`Shift+1`); pilot 0 selects weapon 0 and presses `\` (group 1 to group
/// fire); pilot 1 puts weapon 2 in group 3, selects it and presses `\`
/// (group 3 to group fire). At [`PRESS`] both press group key 1.
fn script(p: usize, ft: i64) -> (ActionState, Vec<SimInput>) {
    let mut actions = ActionState::default();
    let mut orders = Vec::new();
    let select = |slot| vec![SimInput::SelectWeapon(Some(slot))];
    match (p, ft) {
        (_, 0) => orders = select(0),
        (_, GAP) => actions.assign_weapon_group = Some(0),
        (_, 70) => orders = select(1),
        (_, 130) => actions.assign_weapon_group = Some(0),
        (1, 140) => orders = select(2),
        (1, 200) => actions.assign_weapon_group = Some(2),
        (0, 210) => orders = select(0),
        (1, 210) => orders = select(2),
        (_, 270) => actions.toggle_group_fire = true,
        (_, t) if (PRESS..PRESS + 3).contains(&t) => {
            actions.fire_group = Some(0);
            actions.fire_groups = 1;
        }
        _ => {}
    }
    (actions, orders)
}

/// **Pilot `p`'s script with shared groups** (item 29, `RULE` 142): every
/// weapon starts in group 1 (the stock configuration). Both select weapon
/// 0 and step the grid cursor right twice (group 3), toggle: weapon 0 in
/// groups 1 and 3. Pilot 0 then selects weapon 1 (the column follows it to
/// group 1) and toggles: weapon 1 in no group; and with weapon 0 selected
/// presses `\` with the cursor on group 1 (group 1 to group fire). Pilot 1
/// selects weapon 2, steps right twice and toggles: weapon 2 in groups 1 and
/// 3; every group stays in chain fire. At [`PRESS`] both hold group keys 1
/// and 3 together.
fn script_shared(p: usize, ft: i64) -> (ActionState, Vec<SimInput>) {
    use mercs_sim::group_keys::{GRID_RIGHT, GRID_TOGGLE};
    let mut actions = ActionState::default();
    let mut orders = Vec::new();
    let select = |slot| vec![SimInput::SelectWeapon(Some(slot))];
    match (p, ft) {
        (_, 0) => orders = select(0),
        (_, GAP) | (_, 62) => actions.group_grid = GRID_RIGHT,
        (_, 64) => actions.group_grid = GRID_TOGGLE,
        (0, 70) => orders = select(1),
        (1, 70) => orders = select(2),
        (1, 130) | (1, 132) => actions.group_grid = GRID_RIGHT,
        (_, 134) => actions.group_grid = GRID_TOGGLE,
        (0, 210) => orders = select(0),
        (0, 270) => actions.toggle_group_fire = true,
        (_, t) if (PRESS..PRESS + 3).contains(&t) => {
            actions.fire_group = Some(0);
            actions.fire_groups = 0b101;
        }
        _ => {}
    }
    (actions, orders)
}

/// The sets pilot `p`'s first three weapons hold after [`script_shared`].
fn sets_after(p: usize) -> [u8; 3] {
    if p == 0 {
        [0b101, 0, 0b001]
    } else {
        [0b101, 0b001, 0b101]
    }
}

/// The modes pilot `p` should hold after his script's toggle.
fn modes_after(p: usize) -> [bool; 5] {
    if p == 0 {
        [true, false, false, false, false]
    } else {
        [false, false, true, false, false]
    }
}

/// What one pilot's run showed: the slots fired from the press on, the
/// server's and the prediction's, by tick; the server states compared and
/// agreed; the modes at the end, the server's and the prediction's.
#[derive(Debug, Default)]
struct Seen {
    server_shots: BTreeMap<u32, Vec<usize>>,
    predicted_shots: BTreeMap<u32, Vec<usize>>,
    compared: u64,
    agreed: u64,
    corrections: Vec<Vec<&'static str>>,
    server_modes: [bool; 5],
    server_chain_fire: bool,
    predicted_modes: [bool; 5],
    groups: Vec<u8>,
    /// Each weapon's groups under `RULE` 142 (item 29), the server's and the
    /// prediction's.
    server_sets: Vec<u8>,
    predicted_sets: Vec<u8>,
}

/// **The match and a predictor of each pilot**, in one process: the
/// predictors [`LEAD`] ticks ahead with the pilot's input as it crosses the
/// wire, the match stepping both pilots, each prediction reconciled with
/// the match's state every six ticks (its movement, its damage and, from
/// protocol 30, its weapon groups). `wrong`: ticks from the scripts' start
/// at which pilot 0 is told group 2's mode the other way round (the
/// control).
fn fly_in_process(bytes: &[u8], ruleset: Ruleset, wrong: Option<u32>) -> (Vec<Seen>, u32) {
    fly_in_process_with(bytes, ruleset, wrong, script, false)
}

/// [`fly_in_process`] with `script`.
fn fly_in_process_with(
    bytes: &[u8],
    ruleset: Ruleset,
    wrong: Option<u32>,
    script: Script,
    wrong_set: bool,
) -> (Vec<Seen>, u32) {
    let settings = mercs_server::match_settings(bytes, "bet1scn1", "tbr00std", ruleset)
        .expect("the configuration");
    let pilots = 2;
    let mut server = mercs_session::net_game::assemble_pilots(bytes, &settings, pilots)
        .expect("bet1scn1 seats two")
        .session;
    let mut predictors: Vec<Predictor> = (0..pilots)
        .map(|p| {
            let client = mercs_session::net_game::assemble_pilots(bytes, &settings, pilots)
                .expect("bet1scn1 seats two")
                .session;
            Predictor::new(client, p, Smoothing::default())
        })
        .collect();
    let start = server.runtime.tick.max(0) as u32;
    for (p, predictor) in predictors.iter_mut().enumerate() {
        predictor.start(start, &motion_of(&server.runtime.pilots[p].mech));
    }
    let from = start + FROM;
    // Pilot `p`'s input and orders for tick `t`, as they cross the wire.
    let given = |p: usize, t: u32| {
        let (a, orders) = if t >= from {
            script(p, i64::from(t - from))
        } else {
            (ActionState::default(), Vec::new())
        };
        let a = convert::actions_of(&convert::input_of(&a));
        let orders: Vec<SimInput> = orders
            .into_iter()
            .filter_map(convert::order_of)
            .filter_map(convert::sim_input_of)
            .collect();
        (a, orders)
    };
    let mut seen: Vec<Seen> = (0..pilots).map(|_| Seen::default()).collect();
    let end = from + 6 * 182;
    for t in start..end {
        for (p, predictor) in predictors.iter_mut().enumerate() {
            while predictor.next_tick().expect("started") <= t + LEAD {
                let at = predictor.next_tick().expect("started");
                let (a, orders) = given(p, at);
                predictor.step(at, &a, &orders);
                let shots: Vec<usize> =
                    predictor.mech().last_shots.iter().map(|s| s.slot).collect();
                if !shots.is_empty() {
                    seen[p].predicted_shots.insert(at, shots);
                }
            }
        }
        let mut actions = Vec::with_capacity(pilots);
        for p in 0..pilots {
            let (a, orders) = given(p, t);
            for order in orders {
                server.apply_input_for(p, order);
            }
            actions.push(a);
        }
        if t == from {
            assert!(
                server
                    .runtime
                    .pilots
                    .iter()
                    .all(|pilot| pilot.mech.power.running()),
                "both reactors run when the scripts start"
            );
        }
        server.step_pilots(&actions);
        for (p, s) in seen.iter_mut().enumerate() {
            let shots: Vec<usize> = server.runtime.pilots[p]
                .mech
                .last_shots
                .iter()
                .map(|s| s.slot)
                .collect();
            if !shots.is_empty() {
                s.server_shots.insert(t, shots);
            }
        }
        let now_tick = t + 1;
        if (now_tick - start) % 6 == 0 {
            for (p, predictor) in predictors.iter_mut().enumerate() {
                let pilot = &server.runtime.pilots[p];
                tell(
                    predictor,
                    now_tick,
                    pilot,
                    p == 0 && wrong.is_some_and(|w| now_tick == from + w),
                    wrong_set,
                );
                // Counted from the scripts' start: the start-up's first
                // second may correct the prediction (the spawn's power
                // timer, as `predict.rs` allows), before any input.
                let counted = now_tick >= from;
                match predictor.reconcile(
                    now_tick,
                    &motion_of(&pilot.mech),
                    Some(&damage_of(&pilot.mech)),
                    Instant::now(),
                ) {
                    Reconciled::Agreed => {
                        seen[p].compared += u64::from(counted);
                        seen[p].agreed += u64::from(counted);
                    }
                    Reconciled::Corrected(c) => {
                        seen[p].compared += u64::from(counted);
                        println!("pilot {p}: correction at {}: {:?}", c.tick, c.fields);
                        seen[p].corrections.push(c.fields);
                    }
                    other => println!("pilot {p}: {other:?} at {now_tick}"),
                }
            }
        }
    }
    for (p, s) in seen.iter_mut().enumerate() {
        s.server_modes = server.runtime.pilots[p].group_fire_by_group;
        s.predicted_modes = predictors[p].session().runtime.pilots[p].group_fire_by_group;
        s.server_chain_fire = server.runtime.pilots[p].chain_fire;
        s.groups = server.runtime.pilots[p]
            .mech
            .slots
            .iter()
            .map(|slot| slot.mount.group)
            .collect();
        let sets = |pilot: &Pilot| pilot.mech.slots.iter().map(|slot| slot.groups).collect();
        s.server_sets = sets(&server.runtime.pilots[p]);
        s.predicted_sets = sets(&predictors[p].session().runtime.pilots[p]);
        // Their shots up to the server's last stepped tick.
        s.predicted_shots.retain(|t, _| *t < end);
        println!(
            "{} pilot {p}: groups {:?}; modes server {:?} (whole Mech chain fire {}) predicted {:?}; compared {} agreed {}; shots from the press, server {:?} predicted {:?}",
            if ruleset == Ruleset::CLASSIC {
                "Classic"
            } else {
                "Enhanced"
            },
            s.groups,
            s.server_modes,
            s.server_chain_fire,
            s.predicted_modes,
            s.compared,
            s.agreed,
            s.server_shots
                .range(from + PRESS as u32..)
                .collect::<Vec<_>>(),
            s.predicted_shots
                .range(from + PRESS as u32..)
                .collect::<Vec<_>>(),
        );
    }
    for (p, s) in seen.iter().enumerate() {
        println!(
            "pilot {p}: server shots before the press {:?}; the inputs pilot {p} gave at the press {:?}",
            s.server_shots
                .range(..from + PRESS as u32)
                .collect::<Vec<_>>(),
            (0..4)
                .map(|k| given(p, from + PRESS as u32 + k).0)
                .map(|a| (a.fire_group, a.fire_groups))
                .collect::<Vec<_>>()
        );
    }
    (seen, from)
}

/// The distinct slots fired within a second of the press of group key 1.
/// Distinct, because the weapons a press opens go on cycling for seconds
/// after the three ticks it is held (pilot 1's one weapon every 60 ticks,
/// measured 2026-12-17), the same under Classic's walk and before protocol
/// 30, on the server and in the prediction alike: not this item's.
fn fired_on_the_press(shots: &BTreeMap<u32, Vec<usize>>, press: u32) -> Vec<usize> {
    let mut fired: Vec<usize> = shots
        .range(press..press + 182)
        .flat_map(|(_, slots)| slots.iter().copied())
        .collect();
    fired.sort_unstable();
    fired.dedup();
    fired
}

#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn each_pilot_s_groups_fire_by_their_own_modes_and_the_prediction_agrees() {
    let bytes = archive();
    let (seen, from) = fly_in_process(&bytes, Ruleset::ENHANCED, None);
    let press = from + PRESS as u32;
    for (p, s) in seen.iter().enumerate() {
        assert_eq!(
            s.server_modes,
            modes_after(p),
            "pilot {p}'s modes, the server's"
        );
        assert_eq!(
            s.predicted_modes, s.server_modes,
            "pilot {p}: the prediction's modes"
        );
        assert!(s.groups.len() >= 3, "pilot {p} carries three weapons");
        assert_eq!(
            &s.groups[..2],
            &[0, 0],
            "pilot {p}: weapons 1 and 2 in group 1"
        );
        assert!(
            s.server_shots.range(..press).next().is_none(),
            "pilot {p}: nothing fired before the press"
        );
        let fired = fired_on_the_press(&s.server_shots, press);
        assert!(
            fired.iter().all(|&slot| s.groups[slot] == 0),
            "pilot {p}: only group 1 fired on its key: {fired:?}"
        );
        if p == 0 {
            assert!(
                fired.len() >= 2,
                "pilot 0's group 1 fired together: {fired:?}"
            );
        } else {
            assert_eq!(
                fired.len(),
                1,
                "pilot 1's group 1 fired one weapon: {fired:?}"
            );
        }
        assert_eq!(
            s.predicted_shots, s.server_shots,
            "pilot {p}: the prediction fired the server's shots"
        );
        assert!(s.compared >= 150, "pilot {p}: compared {}", s.compared);
        assert_eq!(
            s.agreed, s.compared,
            "pilot {p}: every compared state agrees"
        );
    }
}

/// **The control: a told mode the prediction lacks corrects it** (item 32):
/// pilot 0 told, once, that group 2 is in group fire when the server's is in
/// chain fire. The prediction is corrected from it ("groups" alone), then
/// corrected back by the next state told, the server's, and agrees from
/// there; pilot 1, told truly, is never corrected. So the comparison bites.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_told_mode_the_prediction_lacks_corrects_it() {
    let bytes = archive();
    // A compared tick: the reconciles fall every six from the start, and the
    // scripts start 1,300 ticks in, so 278 from them is one, after `\`.
    let wrong = 278;
    let (seen, _) = fly_in_process(&bytes, Ruleset::ENHANCED, Some(wrong));
    let groups_only: Vec<&'static str> = vec!["groups"];
    assert_eq!(
        seen[0].corrections,
        [groups_only.clone(), groups_only],
        "pilot 0: corrected from the wrong mode, then back"
    );
    assert_eq!(seen[0].compared - seen[0].agreed, 2);
    assert_eq!(
        seen[0].predicted_modes, seen[0].server_modes,
        "back to the server's"
    );
    assert_eq!(seen[0].predicted_modes, modes_after(0));
    assert_eq!(
        seen[1].agreed, seen[1].compared,
        "pilot 1 is never corrected"
    );
}

/// **Classic's net game keeps its one toggle** (item 32): the same scripts
/// under Classic's rules leave every group's mode as it started, and each
/// `\` flips the whole Mech's toggle instead; the prediction agrees.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn classic_s_net_game_keeps_its_one_toggle() {
    let bytes = archive();
    let (seen, _) = fly_in_process(&bytes, Ruleset::CLASSIC, None);
    for (p, s) in seen.iter().enumerate() {
        assert_eq!(s.server_modes, [false; 5], "pilot {p}: no mode a group");
        assert!(
            !s.server_chain_fire,
            "pilot {p}: the whole Mech's toggle flipped"
        );
        assert_eq!(
            s.predicted_shots, s.server_shots,
            "pilot {p}: the prediction fired the server's shots"
        );
        assert_eq!(
            s.agreed, s.compared,
            "pilot {p}: every compared state agrees"
        );
    }
}

// ---------------------------------------------------------------- loopback

/// The link the lossy case flies: 75 ms each way, 10 ms of jitter and 2 %
/// loss (`predict.rs`'s).
const CONDITIONED: &str = "latency=75ms,jitter=10ms,loss=2%";

/// Ticks from a bot's first input to its script's start: both reactors
/// run long before (about 1,204 ticks from the match's start).
const BOT_FROM: i32 = 12 * 182;

/// **Pilot `p`'s script as a recorded flight** a bot flies from its first
/// input: idle for [`BOT_FROM`] ticks, then [`script`]; the flight never
/// loops back.
fn flight_of(p: usize, script: Script) -> Flight {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/perf/standard-run/bet1scn1-enhanced.flight.json");
    let mut flight = Flight::load(&path).expect("a standard run's header");
    flight.actions.clear();
    flight.inputs.clear();
    flight.checkpoints.clear();
    let mut last = None;
    for t in 0..BOT_FROM + PRESS as i32 + 10 {
        let (a, orders) = if t >= BOT_FROM {
            script(p, i64::from(t - BOT_FROM))
        } else {
            (ActionState::default(), Vec::new())
        };
        let a: mercs_session::flight_record::Actions = a.into();
        if last != Some(a) {
            flight.actions.push((t, a));
            last = Some(a);
        }
        for input in orders {
            flight.inputs.push(RecordedInput {
                tick: t,
                input,
                pilot: 0,
            });
        }
    }
    flight.end_tick = 1_000_000;
    flight
}

/// **Two bots on a loopback host**, each predicting its own Mech and
/// flying its pilot's script, on `link`: the host's report and each bot's,
/// in slot order.
fn fly_loopback(bytes: &[u8], link: &str, script: Script) -> (host::HostReport, Vec<BotReport>) {
    let settings = mercs_server::match_settings(bytes, "bet1scn1", "tbr00std", Ruleset::ENHANCED)
        .expect("the configuration");
    let session = mercs_session::net_game::assemble_pilots(bytes, &settings, 2)
        .expect("bet1scn1 seats two")
        .session;
    let terms = HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let mut config = HostConfig::new(SocketAddr::from(([127, 0, 0, 1], 0)), terms);
    config.map = "bet1scn1".to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.watchers = 0;
    config.record = true;
    let h = host::start(config, session).expect("the host starts");
    let archive = Arc::new(bytes.to_vec());
    let mut bots = Vec::new();
    for n in 0..2 {
        let mut c = BotConfig::new(
            h.local_addr(),
            &format!("Pilot{n}"),
            mercs_server::archive_hash(bytes),
        );
        c.fingerprint = Some(h.fingerprint());
        c.link = link.parse().expect("a link");
        c.flight = Some(flight_of(n, script));
        c.seconds = f64::from(BOT_FROM) / 182.0 + 6.0;
        c.predict = Some(archive.clone());
        c.record = true;
        bots.push(std::thread::spawn(move || {
            bot::run(&c).expect("the pilot flies")
        }));
        // The first to connect takes slot 0, and flies pilot 0's script.
        std::thread::sleep(Duration::from_millis(500));
    }
    let reports: Vec<BotReport> = bots
        .into_iter()
        .map(|b| b.join().expect("a pilot's thread"))
        .collect();
    std::thread::sleep(Duration::from_millis(200));
    h.stop();
    (h.join(), reports)
}

/// **Through the loopback, clear and lossy** (item 32's acceptance): each
/// bot sets its own modes with `\`, and its last snapshot tells it them;
/// its prediction's modes are the server's; on the server each pilot's
/// press of group key 1 fires by his own group's mode (pilot 0's group
/// together, pilot 1's one weapon); on a clear link no compared state
/// differs in its groups.
#[test]
#[ignore = "needs the archive (MERCS_PRJ); run in release"]
fn through_the_loopback_each_client_flies_its_own_modes() {
    let bytes = archive();
    for (case, link) in [("clear", ""), ("75 ms, 2 %", CONDITIONED)] {
        let (h, bots) = fly_loopback(&bytes, link, script);
        let truth = h.truth.as_ref().expect("recorded");
        for (n, b) in bots.iter().enumerate() {
            let slot = usize::from(b.welcome.as_ref().expect("welcomed").slot);
            assert_eq!(slot, n, "{case}: bot {n}'s slot");
            let told = b
                .decoded
                .iter()
                .rev()
                .find_map(|s| s.own.as_ref())
                .expect("its own status")
                .groups
                .clone();
            let p = b.prediction.as_ref().expect("it predicted");
            let first = b.first_input_tick.expect("it gave input");
            let press = first + BOT_FROM as u32 + PRESS as u32;
            // What the server stepped of the script's presses, and how
            // late its orders came (a select the toggle reads is an order,
            // on the reliable stream; the toggle rides the input).
            let script_from = first + BOT_FROM as u32;
            let stepped: Vec<String> = truth
                .stepped
                .get(&slot)
                .into_iter()
                .flatten()
                .filter(|(t, _, _)| (script_from..script_from + PRESS as u32).contains(t))
                .filter(|(_, i, r)| *r || i.toggle_group_fire || i.assign_weapon_group.is_some())
                .map(|(t, i, r)| {
                    format!(
                        "{}{}{}{}",
                        t - script_from,
                        if i.toggle_group_fire { " toggle" } else { "" },
                        i.assign_weapon_group
                            .map_or(String::new(), |g| format!(" assign {g}")),
                        if *r { " repeated" } else { "" }
                    )
                })
                .collect();
            let record = h
                .clients
                .iter()
                .find(|c| c.pilot == Some(slot))
                .map(|c| (c.orders, c.orders_late));
            println!(
                "{case}: bot {n}: the server stepped, from the script's start, {stepped:?}; orders (all, late) {record:?}"
            );
            let mech = truth.pilot_mechs[slot];
            let mut fired: Vec<u8> = truth
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::Fire(f)
                        if f.shooter == mech && (press..press + 182).contains(&f.tick) =>
                    {
                        Some(f.weapon)
                    }
                    _ => None,
                })
                .collect();
            fired.sort_unstable();
            fired.dedup();
            println!(
                "{case}: bot {n} told groups {told:?}; compared {} agreed {}, {} corrections ({} of the groups); fired on the press {fired:?}",
                p.stats.compared,
                p.stats.agreed,
                p.corrections.len(),
                p.stats.groups_corrections
            );
            let modes = modes_after(n);
            let bits = (0u8..)
                .zip(modes)
                .filter(|(_, on)| *on)
                .fold(0, |b, (g, _)| b | 1 << g);
            assert_eq!(told.group_fire, bits, "{case}: bot {n}'s told modes");
            assert!(told.chain_fire, "{case}: the whole Mech's toggle untouched");
            assert!(
                p.stats.compared > 500,
                "{case}: compared {}",
                p.stats.compared
            );
            if link.is_empty() {
                assert_eq!(
                    p.stats.groups_corrections, 0,
                    "{case}: bot {n}'s groups agree"
                );
            }
            if n == 0 {
                assert!(
                    fired.len() >= 2,
                    "{case}: pilot 0's group 1 together: {fired:?}"
                );
            } else {
                assert_eq!(
                    fired.len(),
                    1,
                    "{case}: pilot 1's group 1, one weapon: {fired:?}"
                );
            }
            assert!(
                fired.iter().all(|&w| w < 2 || n == 0),
                "{case}: group 1's only"
            );
        }
    }
}

// ---------------------------------------------------------------- item 29

/// **Shared groups in one process** (item 29's acceptance, `RULE` 142):
/// each pilot sets his weapons' groups from the grid cursor, the server
/// holds the sets the scripts make, the prediction's are the server's,
/// every compared state agrees and the prediction fires the server's shots.
/// Holding keys 1 and 3, pilot 0 (group 1 in group fire) fires every weapon
/// of group 1 and never weapon 1, which is in no group.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn shared_groups_set_from_the_grid_fly_and_the_prediction_agrees() {
    let bytes = archive();
    let (seen, from) = fly_in_process_with(&bytes, Ruleset::ENHANCED, None, script_shared, false);
    let press = from + PRESS as u32;
    for (p, s) in seen.iter().enumerate() {
        assert_eq!(
            &s.server_sets[..3],
            &sets_after(p),
            "pilot {p}'s sets, the server's"
        );
        assert!(
            s.server_sets[3..].iter().all(|set| *set == 0b001),
            "pilot {p}: the rest in group 1: {:?}",
            s.server_sets
        );
        assert_eq!(
            s.predicted_sets, s.server_sets,
            "pilot {p}: the prediction's sets"
        );
        assert_eq!(s.predicted_modes, s.server_modes, "pilot {p}: the modes");
        assert!(
            s.server_shots.range(..press).next().is_none(),
            "pilot {p}: nothing fired before the press"
        );
        assert_eq!(
            s.predicted_shots, s.server_shots,
            "pilot {p}: the prediction fired the server's shots"
        );
        assert!(s.compared >= 150, "pilot {p}: compared {}", s.compared);
        assert_eq!(
            s.agreed, s.compared,
            "pilot {p}: every compared state agrees"
        );
    }
    assert_eq!(seen[0].server_modes, [true, false, false, false, false]);
    let fired = fired_on_the_press(&seen[0].server_shots, press);
    assert!(!fired.contains(&1), "weapon 1 is in no group: {fired:?}");
    assert!(
        fired.contains(&0) && fired.contains(&2),
        "group 1 together: {fired:?}"
    );
    assert_eq!(seen[1].server_modes, [false; 5], "pilot 1: chain fire");
}

/// **The control: a told set the prediction lacks corrects it** (item 29):
/// pilot 0 told once that weapon 1 is in group 3 when the server's is in
/// none. The prediction is corrected from it ("groups"), then back, and
/// agrees from there.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_told_set_the_prediction_lacks_corrects_it() {
    let bytes = archive();
    let (seen, _) = fly_in_process_with(&bytes, Ruleset::ENHANCED, Some(278), script_shared, true);
    let groups_only: Vec<&'static str> = vec!["groups"];
    assert_eq!(
        seen[0].corrections,
        [groups_only.clone(), groups_only],
        "pilot 0: corrected from the wrong set, then back"
    );
    assert_eq!(
        seen[0].predicted_sets, seen[0].server_sets,
        "back to the server's"
    );
    assert_eq!(
        seen[1].agreed, seen[1].compared,
        "pilot 1 is never corrected"
    );
}

/// **Shared groups through the loopback, clear and lossy** (item 29's
/// acceptance: "two clients over the loopback agree on a shared group's
/// shots"): each bot's last status tells it the sets its grid presses made;
/// on a clear link no compared state differs in its groups; on the server
/// pilot 0's keys 1 and 3 fire group 1 together and never weapon 1.
#[test]
#[ignore = "needs the archive (MERCS_PRJ); run in release"]
fn through_the_loopback_shared_groups_agree() {
    let bytes = archive();
    for (case, link) in [("clear", ""), ("75 ms, 2 %", CONDITIONED)] {
        let (h, bots) = fly_loopback(&bytes, link, script_shared);
        let truth = h.truth.as_ref().expect("recorded");
        for (n, b) in bots.iter().enumerate() {
            let slot = usize::from(b.welcome.as_ref().expect("welcomed").slot);
            assert_eq!(slot, n, "{case}: bot {n}'s slot");
            let told = b
                .decoded
                .iter()
                .rev()
                .find_map(|s| s.own.as_ref())
                .expect("its own status")
                .groups
                .clone();
            let p = b.prediction.as_ref().expect("it predicted");
            let first = b.first_input_tick.expect("it gave input");
            let press = first + BOT_FROM as u32 + PRESS as u32;
            let mech = truth.pilot_mechs[slot];
            let mut fired: Vec<u8> = truth
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::Fire(f)
                        if f.shooter == mech && (press..press + 182).contains(&f.tick) =>
                    {
                        Some(f.weapon)
                    }
                    _ => None,
                })
                .collect();
            fired.sort_unstable();
            fired.dedup();
            let shared = told.shared.as_ref().expect("RULE 142 tells the sets");
            println!(
                "{case}: bot {n} told sets {:?} cursor ({:?}, {}); compared {} agreed {}, {} corrections ({} of the groups); fired on the press {fired:?}",
                shared.sets,
                shared.row,
                shared.column,
                p.stats.compared,
                p.stats.agreed,
                p.corrections.len(),
                p.stats.groups_corrections
            );
            assert_eq!(
                &shared.sets[..3],
                &sets_after(n),
                "{case}: bot {n}'s told sets"
            );
            assert!(
                p.stats.compared > 500,
                "{case}: compared {}",
                p.stats.compared
            );
            if link.is_empty() {
                assert_eq!(
                    p.stats.groups_corrections, 0,
                    "{case}: bot {n}'s groups agree"
                );
            }
            if n == 0 {
                assert!(
                    !fired.contains(&1),
                    "{case}: weapon 1 in no group: {fired:?}"
                );
                assert!(fired.len() >= 2, "{case}: group 1 together: {fired:?}");
            }
        }
    }
}
