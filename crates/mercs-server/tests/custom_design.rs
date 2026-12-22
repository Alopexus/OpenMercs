//! **A join that carries its own design** (protocol 30, the owner's decision
//! of 17 December: "It's important that players can modify their mech in
//! multiplayer and the mechlab is the way to do that"). The hello carries a
//! Mechlab design file; a server started with `--custom-designs` judges it
//! under the lab's rules on its own archive, seats the Mech it derived, and
//! tells every client the Mech record, so each builds the same Mech into its
//! copy; a server without the option refuses it as stock only.
//!
//! Loopback only; the archive is `MERCS_PRJ`.
//!
//! ```text
//! cargo test --release -p mercs-server --test custom_design -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use mercs_app::input::ActionState;
use mercs_campaign::coop::LabEdit;
use mercs_campaign::lab::ArmourSide;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::{HandshakeTerms, RefuseReason};
use mercs_server::bot::{self, BotConfig, BotReport};
use mercs_server::design::{self, Draft};
use mercs_server::host::{self, CustomDesigns, HostConfig, HostReport};
use mercs_session::flight_record::Flight;

const SCENE: &str = "bet1scn1";
const MECH: &str = "tbr00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn lab(bytes: &[u8]) -> mercs_shell::Archive {
    mercs_shell::Archive::open(bytes.to_vec()).expect("the archive opens")
}

/// The first weapon's place in the configuration: its section and slot.
fn first_weapon(draft: &Draft) -> (usize, usize) {
    let config = &draft.preview().mech.config;
    let gun = &config.weapons[0];
    config
        .pieces
        .iter()
        .enumerate()
        .find_map(|(section, piece)| {
            piece
                .active_critical_slots()
                .iter()
                .position(|&v| u32::from(v) == gun.equipment_code)
                .map(|slot| (section, slot))
        })
        .expect("the first weapon's place")
}

/// **The edited Timber Wolf**: its first weapon taken out, its walk slowed
/// from 5 to 3 (a smaller engine), five points off its centre torso's front
/// armour, and group 2 in group fire. Everything the lab allows.
fn edited(archive: &mercs_shell::Archive) -> Draft {
    let mut draft = Draft::new(archive, MECH).expect("the stock Timber Wolf");
    let (section, slot) = first_weapon(&draft);
    draft.edit(LabEdit::Remove { section, slot }).expect("out");
    draft
        .edit(LabEdit::Movement { movement: 3 })
        .expect("slower");
    draft
        .edit(LabEdit::Armour {
            section: 1,
            side: ArmourSide::Front,
            delta: -5,
        })
        .expect("less armour");
    draft
        .edit(LabEdit::GroupFire {
            group: 1,
            group_fire: true,
        })
        .expect("a mode");
    draft.modes = draft.preview().mech.group_fire;
    draft.validate().expect("the lab's design");
    draft
}

/// A host on `bet1scn1` with two pilot slots, slot 0 the Timber Wolf, with
/// or without `--custom-designs`.
fn host_for(bytes: &[u8], custom: bool, record: bool) -> host::HostHandle {
    let settings = mercs_server::match_settings(bytes, SCENE, MECH, Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let assembled = mercs_session::net_game::assemble_pilots(bytes, &settings, 2)
        .expect("the match assembles with two pilots");
    let terms = HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let mut config = HostConfig::new(SocketAddr::from(([127, 0, 0, 1], 0)), terms);
    config.map = SCENE.to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.slot_mechs = mercs_server::world_view::slot_mechs(&assembled.session, &assembled.report);
    config.watchers = 0;
    config.log = true;
    config.record = record;
    if custom {
        config.custom_designs =
            Some(CustomDesigns::new(bytes.to_vec(), &settings.ruleset()).expect("the judge"));
    }
    host::start(config, assembled.session).expect("the host starts")
}

fn bot_for(h: &host::HostHandle, bytes: &[u8], name: &str) -> BotConfig {
    let mut c = BotConfig::new(h.local_addr(), name, mercs_server::archive_hash(bytes));
    c.fingerprint = Some(h.fingerprint());
    c.seconds = 1.0;
    c
}

/// Ticks from a bot's first input to its walk.
const WALK_FROM: i32 = 10 * 182;
/// The walk: four seconds ahead at full throttle, two turning, two at rest.
fn walk(t: i32) -> ActionState {
    match t - WALK_FROM {
        ..0 => ActionState::default(),
        0..728 => ActionState {
            throttle: 1.0,
            ..ActionState::default()
        },
        728..1092 => ActionState {
            throttle: 1.0,
            turn: 0.5,
            ..ActionState::default()
        },
        _ => ActionState::default(),
    }
}

fn walk_flight() -> Flight {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/perf/standard-run/bet1scn1-enhanced.flight.json");
    let mut flight = Flight::load(&path).expect("a standard run's header");
    flight.actions.clear();
    flight.inputs.clear();
    flight.checkpoints.clear();
    let mut last = None;
    for t in 0..WALK_FROM + 1_500 {
        let a: mercs_session::flight_record::Actions = walk(t).into();
        if last != Some(a) {
            flight.actions.push((t, a));
            last = Some(a);
        }
    }
    flight.end_tick = 1_000_000;
    flight
}

/// **Two pilots over the loopback**: the first joins with the edited
/// Timber Wolf and walks; the second joins a second later with no design.
fn fly_two(bytes: &[u8], design: Vec<u8>) -> (HostReport, BotReport, BotReport) {
    let h = host_for(bytes, true, true);
    let archive = Arc::new(bytes.to_vec());
    let mut first = bot_for(&h, bytes, "Kell");
    first.mech = MECH.to_owned();
    first.design = Some(design);
    first.flight = Some(walk_flight());
    first.seconds = f64::from(WALK_FROM + 1_500) / 182.0 + 1.0;
    first.predict = Some(archive.clone());
    first.log = true;
    let first = std::thread::spawn(move || bot::run(&first).expect("the first pilot flies"));
    std::thread::sleep(Duration::from_millis(1_500));
    let mut second = bot_for(&h, bytes, "Hanson");
    second.seconds = 6.0;
    second.predict = Some(archive);
    second.log = true;
    let second = std::thread::spawn(move || bot::run(&second).expect("the second pilot flies"));
    let (a, b) = (
        first.join().expect("the first's thread"),
        second.join().expect("the second's thread"),
    );
    std::thread::sleep(Duration::from_millis(200));
    h.stop();
    (h.join(), a, b)
}

/// **Seated in his design, and every copy flies it.** Over the loopback the
/// server seats the edited Timber Wolf in slot 0, the Mech it derived and not
/// one read from the bytes; the joiner's copy and the second pilot's copy of
/// the match both hold that loadout (one weapon fewer, five points less
/// armour), not the stock one; and the joiner's prediction of his slower
/// walk agrees with every state of the server's it compares.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_joiner_is_seated_in_his_design_and_every_copy_flies_it() {
    let bytes = archive();
    let lab = lab(&bytes);
    let draft = edited(&lab);
    let stock = Draft::new(&lab, MECH).expect("stock");
    let ours = draft.mech();
    let (h, a, b) = fly_two(&bytes, draft.to_bytes("Ridge Runner").expect("the file"));
    println!(
        "seated designs: {:?}",
        h.seated_designs
            .iter()
            .map(|d| (d.0, &d.1, &d.2, d.3.len()))
            .collect::<Vec<_>>()
    );
    assert_eq!(h.refused_designs, Vec::<String>::new());
    assert_eq!(h.seated_designs.len(), 1, "one design seated");
    let (pilot, title, base, record) = &h.seated_designs[0];
    assert_eq!(
        (*pilot, title.as_str(), base.as_str()),
        (0, "Ridge Runner", MECH)
    );
    let derived = mercs_campaign::save::decode_coop_mech_alone(record).expect("the record");
    assert_eq!(
        derived.config, ours.config,
        "the server derived the lab's Mech"
    );
    assert_eq!(derived.group_fire, ours.group_fire);
    assert_ne!(derived.config, stock.mech().config);

    let wa = a.welcome.as_ref().expect("the first is welcomed");
    let wb = b.welcome.as_ref().expect("the second is welcomed");
    assert_eq!((wa.slot, wb.slot), (0, 1));
    assert!(wa.custom_designs && wb.custom_designs);
    assert_eq!(wa.designs.len(), 1, "his own design in his welcome");
    assert_eq!(wb.designs, wa.designs, "and in the second pilot's");
    // Each copy's pilot 0, as built from the welcome.
    let stock_weapons = stock.preview().mech.config.weapons.len();
    let a_copy = &a.copy_mechs.first().expect("the first's copy")[0];
    let b_copy = &b.copy_mechs.first().expect("the second's copy")[0];
    println!(
        "pilot 0 in the first's copy: {} weapons, armour {}; in the second's: {} weapons, armour {}; stock {stock_weapons} weapons",
        a_copy.0.len(),
        a_copy.1,
        b_copy.0.len(),
        b_copy.1
    );
    assert_eq!(a_copy, b_copy, "both copies fly the same Mech");
    assert_eq!(a_copy.0.len() + 1, stock_weapons, "one weapon fewer");
    // The second pilot's own Mech is his slot's stock one.
    assert_eq!(b.copy_mechs[0].len(), 2);

    let p = a.prediction.as_ref().expect("the first predicted");
    let first = a.first_input_tick.expect("it gave input");
    let walk_from = first + WALK_FROM as u32;
    let late: Vec<_> = p
        .corrections
        .iter()
        .filter(|c| c.correction.tick >= walk_from)
        .map(|c| (c.correction.tick - walk_from, c.correction.fields.clone()))
        .collect();
    println!(
        "the first's prediction: compared {} agreed {}; corrections {} in all, from the walk's start {late:?}",
        p.stats.compared,
        p.stats.agreed,
        p.corrections.len()
    );
    assert!(p.stats.compared > 500, "compared {}", p.stats.compared);
    assert!(
        late.is_empty(),
        "the prediction walked the design's walk: {late:?}"
    );
    // The server walked it slower than the stock Timber Wolf's 5.
    let truth = h.truth.as_ref().expect("recorded");
    let id = truth.pilot_mechs[0];
    let at = |t: u32| truth.positions.get(&t).and_then(|p| p.get(&id)).copied();
    let (Some(from), Some(to)) = (at(walk_from + 400), at(walk_from + 700)) else {
        panic!("the server's positions over the walk");
    };
    let metres_a_second = ((to[0] - from[0]).hypot(to[2] - from[2]) / 100.0) * 182.0 / 300.0;
    println!("the server walked slot 0 at {metres_a_second:.1} m/s");
    assert!(metres_a_second > 1.0, "it walked");
}

/// **Every client is told what a seated design wears** (protocol 31, ADR
/// 0287). Over the loopback, a pilot already in the match (slot 1, no
/// design) is told the second joiner's painted Timber Wolf in the match:
/// the scheme, the number and the coating the joiner's design file holds,
/// as the server's judge read them. The joiner's own welcome says the same,
/// as every later joiner's does (the welcome's designs).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_client_is_told_what_a_seated_design_wears() {
    use mercs_campaign::livery::Livery;
    use mercs_net::msg::SlotLivery;
    let bytes = archive();
    let lab = lab(&bytes);
    let mut draft = edited(&lab);
    draft
        .set_livery(Livery {
            scheme: Some("tiger desert".into()),
            number: Some(42),
            visor: Some("gold".into()),
        })
        .expect("a livery the game offers");
    let design = draft.to_bytes("Painted Wolf").expect("the file");
    let worn = Some(SlotLivery {
        scheme: Some("tiger desert".into()),
        number: Some(42),
        visor: Some("gold".into()),
    });
    // Slot 1's own Mech, which the first pilot asks for.
    let settings = mercs_server::match_settings(&bytes, SCENE, MECH, Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let assembled = mercs_session::net_game::assemble_pilots(&bytes, &settings, 2)
        .expect("the match assembles with two pilots");
    let slot_mechs = mercs_server::world_view::slot_mechs(&assembled.session, &assembled.report);
    println!("slot Mechs: {slot_mechs:?}");
    let h = host_for(&bytes, true, false);
    let mut there = bot_for(&h, &bytes, "Hanson");
    there.mech = slot_mechs[1].clone();
    there.seconds = 7.0;
    there.log = true;
    let there = std::thread::spawn(move || bot::run(&there).expect("the first pilot flies"));
    std::thread::sleep(Duration::from_millis(1_500));
    let mut painted = bot_for(&h, &bytes, "Kell");
    painted.mech = MECH.to_owned();
    painted.design = Some(design);
    painted.seconds = 4.0;
    painted.log = true;
    let painted = std::thread::spawn(move || bot::run(&painted).expect("the joiner flies"));
    let (there, painted) = (
        there.join().expect("the first's thread"),
        painted.join().expect("the joiner's thread"),
    );
    h.stop();
    let report = h.join();
    assert_eq!(report.refused_designs, Vec::<String>::new());
    let wp = painted.welcome.as_ref().expect("the joiner is welcomed");
    let wt = there.welcome.as_ref().expect("the first is welcomed");
    println!(
        "slots: first {}, joiner {}; the first was told {:?}",
        wt.slot,
        wp.slot,
        there
            .designs
            .iter()
            .map(|d| (d.slot, &d.livery))
            .collect::<Vec<_>>()
    );
    assert_eq!((wt.slot, wp.slot), (1, 0));
    assert!(wt.designs.is_empty(), "nothing seated when the first came");
    let told = there
        .designs
        .iter()
        .find(|d| d.slot == wp.slot)
        .expect("the first is told the joiner's design in the match");
    assert_eq!(told.livery, worn, "and what it wears");
    let own = wp.designs.iter().find(|d| d.slot == 0).expect("his own");
    assert_eq!(own.livery, worn);
}

/// **A stock-only server refuses a design, and its base is seated.** A
/// server started without `--custom-designs` (every server before) refuses
/// the hello with the design's own reason and says it flies stock only; the
/// same pilot asking again for the design's base with no design (FLY ITS
/// BASE) is seated in the stock Timber Wolf, and the welcome says the server
/// seats no designs.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_stock_only_server_refuses_a_design_and_seats_its_base() {
    let bytes = archive();
    let lab = lab(&bytes);
    let design = edited(&lab).to_bytes("Ridge Runner").expect("the file");
    let h = host_for(&bytes, false, false);
    let mut asks = bot_for(&h, &bytes, "Kell");
    asks.mech = MECH.to_owned();
    asks.design = Some(design);
    let refused = bot::run(&asks).expect("the bot connects");
    let refusal = refused.refusal.expect("refused");
    println!("refused: {:?} {:?}", refusal.reason, refusal.detail);
    assert_eq!(refusal.reason, RefuseReason::Design);
    assert_eq!(
        refusal.detail,
        "This server flies stock configurations only."
    );
    assert!(refused.welcome.is_none());
    asks.design = None;
    let base = bot::run(&asks).expect("the base flies");
    let welcome = base.welcome.expect("seated");
    assert_eq!(welcome.slot, 0, "the Timber Wolf's slot");
    assert!(!welcome.custom_designs && welcome.designs.is_empty());
    h.stop();
    let r = h.join();
    assert!(r.seated_designs.is_empty());
    assert_eq!(
        r.refused_designs,
        ["This server flies stock configurations only."]
    );
}

/// **A design the lab would not make is refused by the server**, though the
/// client sent it: one over its chassis's tonnage, one that fits a part the
/// catalogue does not hold, one whose edit does not replay (a slot with
/// nothing in it taken out), and a damaged file. Each is refused with the
/// design's reason and the lab's words, nothing is seated, and the server
/// goes on: a stock join after them is seated.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_design_that_breaks_the_labs_rules_is_refused_by_the_server() {
    let bytes = archive();
    let lab = lab(&bytes);
    let to_wire = |edits: &[LabEdit]| -> Vec<_> {
        edits
            .iter()
            .copied()
            .map(mercs_server::lab_edits::to_wire)
            .collect()
    };
    // Over the tonnage: the catalogue's heaviest weapons placed until the
    // lab's working copy is over, every placement the lab allows on its own.
    let mut heavy = Draft::new(&lab, MECH).expect("stock");
    let parts = heavy.parts();
    let mut placed = Vec::new();
    'fill: for _ in 0..40 {
        for (index, part) in parts.iter().enumerate().rev() {
            if part.class != mercs_campaign::career::ItemClass::Weapon {
                continue;
            }
            for section in 0..8 {
                let edit = LabEdit::Place {
                    inventory_index: index,
                    section,
                };
                if heavy.edit(edit).is_ok() {
                    placed.push(edit);
                    let m = &heavy.preview().mech;
                    if mercs_campaign::lab::remaining_tonnage(&m.config, m.technology_base) < 0 {
                        break 'fill;
                    }
                }
            }
        }
    }
    assert!(
        heavy.validate().is_err(),
        "over the tonnage after {} parts",
        placed.len()
    );
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "over the tonnage",
            design::forge(&lab, MECH, &to_wire(&placed)).expect("forged"),
        ),
        (
            "a part not in the catalogue",
            design::forge(
                &lab,
                MECH,
                &to_wire(&[LabEdit::Place {
                    inventory_index: 9_999,
                    section: 1,
                }]),
            )
            .expect("forged"),
        ),
        (
            "an edit that does not replay",
            design::forge(
                &lab,
                MECH,
                &to_wire(&[LabEdit::Remove {
                    section: 0,
                    slot: 11,
                }]),
            )
            .expect("forged"),
        ),
        ("a damaged file", {
            let mut b = edited(&lab).to_bytes("Damaged").expect("the file");
            b[20] ^= 0x40;
            b
        }),
        ("not a design at all", vec![0x55; 300]),
    ];
    let h = host_for(&bytes, true, false);
    for (case, bytes_sent) in &cases {
        let mut c = bot_for(&h, &bytes, "Forger");
        c.mech = MECH.to_owned();
        c.design = Some(bytes_sent.clone());
        let r = bot::run(&c).expect("the bot connects");
        let refusal = r.refusal.unwrap_or_else(|| panic!("{case}: refused"));
        println!("{case}: {:?} {:?}", refusal.reason, refusal.detail);
        assert_eq!(refusal.reason, RefuseReason::Design, "{case}");
        assert!(!refusal.detail.is_empty(), "{case}: in the lab's words");
        assert!(r.welcome.is_none(), "{case}: not seated");
    }
    // The server goes on: a join without a design is seated as before.
    let mut c = bot_for(&h, &bytes, "Kell");
    c.mech = MECH.to_owned();
    let r = bot::run(&c).expect("a stock join");
    assert_eq!(r.welcome.expect("seated").slot, 0);
    h.stop();
    let report = h.join();
    assert!(report.seated_designs.is_empty(), "nothing seated");
    assert_eq!(report.refused_designs.len(), cases.len());
    assert_eq!(
        report.refused_designs[0],
        "Design exceeds the chassis tonnage."
    );
}

/// **A design seated after the assembly is the Mech the launch builds.**
/// The edited Timber Wolf seated in a stock match's pilot 0
/// (`launch::seat_design`, the server's and every client's way) is the same
/// Mech, field for field, as a match assembled with it as the launch's own
/// Mech (single player's way, `launch::apply_launch`).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_design_seated_after_the_assembly_is_the_launch_built_mech() {
    let bytes = archive();
    let lab = lab(&bytes);
    let mech = edited(&lab).mech();
    let settings = mercs_server::match_settings(&bytes, SCENE, MECH, Ruleset::ENHANCED)
        .expect("the configuration");
    let mut seated = mercs_session::net_game::assemble_pilots(&bytes, &settings, 1)
        .expect("assembles")
        .session;
    let durability = settings.rules().durability;
    let chassis = mercs_session::launch::chassis_of(&bytes, &mech.chassis_key, &mech.designation);
    assert!(mercs_session::launch::seat_design(
        &mut seated.runtime,
        &bytes,
        &chassis,
        0,
        &mech,
        durability
    ));
    let mut launched_settings = settings.clone();
    launched_settings.launch.player.mech = mech.clone();
    let launched = mercs_session::net_game::assemble_pilots(&bytes, &launched_settings, 1)
        .expect("assembles")
        .session;
    let (s, l) = (&seated.runtime.pilots[0], &launched.runtime.pilots[0]);
    assert_eq!(s.group_fire_by_group, l.group_fire_by_group);
    let (s, l) = (format!("{:?}", s.mech), format!("{:?}", l.mech));
    if s != l {
        let at = s
            .bytes()
            .zip(l.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        panic!(
            "the seated Mech differs from the launched at byte {at}:\n seated   {}\n launched {}",
            &s[at.saturating_sub(200)..(at + 200).min(s.len())],
            &l[at.saturating_sub(200)..(at + 200).min(l.len())]
        );
    }
    let stock = Draft::new(&lab, MECH).expect("stock").mech();
    assert_ne!(
        stock.config, mech.config,
        "and the design is not the stock Mech"
    );
}
