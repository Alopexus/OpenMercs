//! **A pilot's MASC on the archive's own Mechs** (`RULE` 147 and 148, ADRs
//! 0319 and 0320; `docs/behavior/masc-timing.md`).
//!
//! - Which of the archive's configurations carry it, by the original's own
//!   test, and under Classic what the stride's keys push on each of their
//!   chassis.
//! - A MASC Mech on `bet1scn1` under Classic's rule and Enhanced's, with it
//!   on against off: the ground covered, the time to nine tenths of full
//!   speed, how far the readout moves, the heat and the jets' charge.
//! - Every way a pilot is seated knows a Clan chassis, and a MASC that is
//!   fitted, absent or destroyed.
//! - The controls: a Mech without it, and a recording's ruleset from before
//!   147, step a pressed key bit for bit as none; a recording's at 147 has
//!   the rule of then.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test masc -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::controller::PlayerController;
use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_formats::{mek, prj_directory};
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::flight_record::state_hash;
use mercs_session::rules::FlightRules;

/// Ticks a second.
const SECOND: i32 = 181;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `bet1scn1` under `ruleset` in `mech`, nothing shooting it, stepped until
/// the reactor runs.
fn seated(bytes: &[u8], ruleset: Ruleset, mech: &str) -> Session {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = ["bet1scn1", "--mech", mech].map(str::to_owned).to_vec();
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
        &Some(mech.to_owned()),
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    for actor in &mut runtime.ai {
        actor.mech.slots.clear();
    }
    let pan = runtime.pilots[0].mech.spec.torso_pan_limit_degrees;
    let mut session = Session::new(runtime, PlayerController::new(pan));
    for _ in 0..60 * SECOND {
        if session.runtime.pilots[0].mech.power.running() {
            break;
        }
        session.step(&ActionState::default());
    }
    let flown = &session.runtime.pilots[0].mech;
    assert!(flown.power.running(), "{mech}");
    println!(
        "seated {mech}: {} t, movement {}, jump {}",
        flown.spec.tonnage, flown.spec.movement, flown.spec.jump
    );
    session
}

fn drive(throttle: f32, toggle_masc: bool) -> ActionState {
    ActionState {
        throttle,
        toggle_masc,
        ..ActionState::default()
    }
}

/// Every configuration of the archive whose construction would set the MASC
/// flag, by its resource name.
fn carriers(bytes: &[u8]) -> (usize, Vec<(String, mek::MekConfig)>) {
    let group = prj_directory::parse_group(bytes, "MEK").expect("the MEK group");
    let mut read = 0;
    let mut found = Vec::new();
    for entry in &group.resources {
        let Some(name) = group
            .symbols
            .iter()
            .find(|symbol| symbol.resource_id == entry.id)
            .map(|symbol| symbol.name.to_ascii_lowercase())
        else {
            continue;
        };
        let Ok(config) = prj_directory::resource_content(bytes, entry)
            .map_err(|_| ())
            .and_then(|content| mek::parse(content).map_err(|_| ()))
        else {
            continue;
        };
        read += 1;
        let active: Vec<Vec<u16>> = config
            .pieces
            .iter()
            .map(|piece| piece.active_critical_slots().to_vec())
            .collect();
        // Construction walks all twelve words of a section; this project
        // holds the counted ones.
        let whole: Vec<Vec<u16>> = config
            .pieces
            .iter()
            .map(|piece| piece.critical_slots.to_vec())
            .collect();
        assert_eq!(
            mercs_sim::masc::fitted(&active),
            mercs_sim::masc::fitted(&whole),
            "{name}: a MASC past its section's count"
        );
        if mercs_sim::masc::fitted(&active) {
            found.push((name, config));
        }
    }
    (read, found)
}

/// Whether `bet1scn1` seats `name`: the pilot's Mech is that
/// configuration's, MASC and all, and not the scene's own.
fn seats(session: &Session) -> bool {
    mercs_sim::masc::fitted(&session.runtime.pilots[0].mech.spec.critical_slots)
}

/// The first configuration of each chassis among the archive's MASC Mechs
/// that the scene seats, with a session on it.
fn mechs(bytes: &[u8], ruleset: Ruleset) -> Vec<(String, Session)> {
    let (read, found) = carriers(bytes);
    println!("{} of {read} configurations carry MASC:", found.len());
    for (name, config) in &found {
        println!(
            "  {name}: movement {}, jump {}",
            config.movement, config.jump
        );
    }
    let mut chassis = std::collections::BTreeSet::new();
    found
        .into_iter()
        .filter(|(name, _)| name.len() == 8 && chassis.insert(name[..3].to_owned()))
        // The Elemental's battle armour does not walk from this seat, with
        // its MASC or without.
        .filter(|(name, _)| !name.starts_with("ele"))
        .map(|(name, _)| {
            let session = seated(bytes, ruleset, &name);
            (name, session)
        })
        .filter(|(name, session)| {
            let seated = seats(session);
            if !seated {
                println!("  {name}: no Mech of the scene's, not flown");
            }
            seated
        })
        .collect()
}

/// The archive's MASC Mechs, and the original's push on each chassis
/// (Classic's rule from 148): the share of a full-throttle run its drive is
/// pushed for, read off the flight.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_archives_masc_mechs_are_pushed_a_third_of_the_time() {
    let bytes = archive();
    let mechs = mechs(&bytes, Ruleset::CLASSIC);
    assert!(!mechs.is_empty());
    for (name, mut session) in mechs {
        session.runtime.masc_rolls = false;
        assert!(session.runtime.pilots[0].mech.masc.is_some(), "{name}");
        session.step(&drive(1.0, true));
        for _ in 0..8 * SECOND {
            session.step(&drive(1.0, false));
        }
        let cycle = |session: &Session| {
            let phase = session.runtime.pilots[0].mech.gait_cycle.as_ref();
            phase.expect("a Mech's walk cycle").phase()
        };
        // Ten whole strides at the run's tempo.
        let key_ticks = cycle(&session).key_ticks;
        let ticks = key_ticks * 60;
        let pushed = (0..ticks)
            .filter(|_| {
                session.step(&drive(1.0, false));
                session.runtime.pilots[0].mech.masc.unwrap().pushing
            })
            .count();
        let share = pushed as f32 / ticks as f32;
        println!(
            "{name}: pushed {:.1} % of {ticks} ticks, a key {key_ticks}",
            share * 100.0
        );
        assert!((share - 1.0 / 3.0).abs() < 0.01, "{name}: {share}");
    }
}

/// What a run of `ticks` at full throttle from a standstill did.
struct Run {
    metres: f32,
    /// The mean speed over the last ten seconds, and the fastest of them,
    /// kph as the HUD has it.
    mean_kph: f32,
    top_kph: f32,
    /// The tick nine tenths of the unpushed command was reached.
    up_to_speed: i32,
    /// The most the HUD's readout moved within any one second of the last
    /// ten, km/h: what the owner called jumping about.
    jumps: i32,
    heat: f32,
    jump_fuel: i32,
}

fn run(session: &mut Session, engage: bool, seconds: i32) -> Run {
    let full = {
        let mech = &session.runtime.pilots[0].mech;
        mercs_sim::movement::classic_commanded_speed(
            1.0,
            mercs_sim::movement::classic_movement_capacity(mech.spec.movement, mech.pace_gravity()),
        )
    };
    let kph = |units: f32| units * SECOND as f32 / 100.0 * 3.6;
    let mut out = Run {
        metres: 0.0,
        mean_kph: 0.0,
        top_kph: 0.0,
        up_to_speed: 0,
        jumps: 0,
        heat: 0.0,
        jump_fuel: 0,
    };
    let last = 10 * SECOND;
    let mut shown = Vec::new();
    for tick in 0..seconds * SECOND {
        session.step(&drive(1.0, engage && tick == 0));
        let mech = &session.runtime.pilots[0].mech;
        let speed = mech.motion_x.velocity.hypot(mech.motion_z.velocity);
        out.metres += speed / 100.0;
        if out.up_to_speed == 0 && speed >= 0.9 * full {
            out.up_to_speed = tick + 1;
        }
        if tick >= seconds * SECOND - last {
            out.mean_kph += kph(speed) / last as f32;
            out.top_kph = out.top_kph.max(kph(speed));
            shown.push(mercs_sim::movement::classic_displayed_speed(
                mercs_sim::movement::Vector3 {
                    x: mech.motion_x.velocity,
                    y: mech.motion_y.velocity,
                    z: mech.motion_z.velocity,
                },
            ));
        }
    }
    out.jumps = shown
        .windows(SECOND as usize)
        .map(|second| second.iter().max().unwrap() - second.iter().min().unwrap())
        .max()
        .unwrap_or(0);
    let mech = &session.runtime.pilots[0].mech;
    out.heat = mech.heat.current;
    out.jump_fuel = mech.jump_fuel;
    out
}

/// **MASC on against off, on the ground of `bet1scn1`**, under each preset's
/// rule, for the first MASC Mech of the archive with jump jets and the first
/// without.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_masc_mech_covers_more_of_bet1scn1_and_keeps_its_jets() {
    let bytes = archive();
    for (preset, ruleset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        let found = mechs(&bytes, ruleset);
        let jump = |session: &Session| session.runtime.pilots[0].mech.spec.jump;
        let jets = found.iter().find(|(_, session)| jump(session) > 0);
        let none = found.iter().find(|(_, session)| jump(session) <= 0);
        for (name, session) in [jets, none].into_iter().flatten() {
            let has_jets = jump(session) > 0;
            let mut off = seated(&bytes, ruleset, name);
            let mut on = seated(&bytes, ruleset, name);
            on.runtime.masc_rolls = false;
            let fuel = off.runtime.pilots[0].mech.jump_fuel;
            let (a, b) = (run(&mut off, false, 25), run(&mut on, true, 25));
            println!("{preset}, {name}, 25 s at full throttle from a standstill, off then on:");
            for r in [&a, &b] {
                println!(
                    "  {:.0} m, last 10 s mean {:.1} kph, fastest {:.1}, the readout moves {} in a second; 0.9 of full after {} ticks; heat {:.2}; charge {}",
                    r.metres, r.mean_kph, r.top_kph, r.jumps, r.up_to_speed, r.heat, r.jump_fuel
                );
            }
            let ratio = b.mean_kph / a.mean_kph;
            let masc = on.runtime.pilots[0].mech.masc.unwrap();
            let factor = masc.tier.map_or(7.0 / 6.0, |tier| tier.speed);
            println!("  on against off: {ratio:.3}, the rule's {factor:.3}");
            assert!((ratio - factor).abs() < 0.05, "{name}: {ratio}");
            assert!(b.up_to_speed < a.up_to_speed, "{name}: quicker away");
            assert!((b.heat - a.heat).abs() < 0.5, "{name}: no heat of its own");
            // Past the 9.94 s the jets' charge would have lasted.
            assert_eq!(b.jump_fuel, fuel, "{name}: the jets' charge is theirs");
            assert_eq!(has_jets, fuel > 0);
            assert!(masc.engaged);
            if masc.tier.is_some() {
                assert!(
                    b.jumps <= a.jumps + 2,
                    "{name}: the readout is as still with it on ({} against {})",
                    b.jumps,
                    a.jumps
                );
            }
        }
    }
}

/// **MASC left on switches itself off, and pressed again and again takes one
/// leg and never the Mech** (`RULE` 148), under Enhanced's own leg rule on the
/// archive's Mech.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_masc_left_on_switches_off_and_never_destroys_the_mech() {
    let bytes = archive();
    let mut session = seated(&bytes, Ruleset::ENHANCED, "exe00std");
    let mut presses = Vec::new();
    let mut said = String::new();
    // Pressed again five seconds after each time it is found off; a press on
    // a leg nearly gone may switch it off within its own tick.
    let mut off_since = 0;
    let mut press = true;
    for tick in 0..120 * SECOND {
        session.step(&drive(0.0, press));
        let mech = &session.runtime.pilots[0].mech;
        let seconds = tick as f32 * 5_494.0e-6;
        if press {
            presses.push(seconds);
        }
        assert!(!mech.destroyed, "at {seconds}");
        let now = format!(
            "MASC {}, structure {:.0} % and {:.0} %",
            mech.masc
                .map_or("gone", |masc| if masc.engaged { "on" } else { "off" }),
            mech.sections[6].internal / mech.undamaged[6].internal * 100.0,
            mech.sections[7].internal / mech.undamaged[7].internal * 100.0,
        );
        if now != said {
            println!("  {seconds:5.1} s: {now}");
            said = now;
        }
        if mech.masc.is_some_and(|masc| masc.engaged) {
            off_since = tick;
        }
        press = mech.masc.is_some() && tick - off_since == 5 * SECOND;
        if press {
            off_since = tick;
        }
    }
    let mech = &session.runtime.pilots[0].mech;
    println!("exe00std: pressed at {presses:.1?} s");
    assert!(mech.masc.is_none(), "gone with the leg");
    assert_eq!(mech.destroyed_marks.iter().filter(|lost| **lost).count(), 1);
    assert!(session.runtime.killed_by.is_empty(), "nobody's kill");
}

/// **A Clan chassis is one by name** (the archive's own; the campaign's
/// catalogue marks them), and a Mech seated knows it, which its mark asks.
#[test]
fn the_clan_chassis_are_the_catalogues() {
    use mercs_assets::chassis::{CLAN_CHASSIS, is_clan};
    let mut clan: Vec<String> = mercs_campaign::catalog::CHASSIS
        .iter()
        .filter(|row| row.technology_base == 0)
        .map(|row| row.stem.chars().take(8).collect::<String>().to_lowercase())
        .collect();
    clan.sort();
    clan.dedup();
    let mut named = CLAN_CHASSIS.to_vec();
    named.sort_unstable();
    assert_eq!(named, clan);
    for row in mercs_campaign::catalog::CHASSIS.iter() {
        let resource: String = row.stem.chars().take(8).collect();
        assert_eq!(is_clan(&resource), row.technology_base == 0, "{}", row.key);
    }
}

/// **Fitted, absent and destroyed** (`RULE` 148; what the touch controls'
/// button and the HUD's gauge ask): a stock Mech with it, one without, a
/// Mech seated from a design of the lab's with it and without, and the same
/// once a slot of it is gone.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_mech_has_masc_only_while_it_is_fitted_and_whole() {
    let bytes = archive();
    let has = |session: &Session| session.runtime.pilots[0].mech.masc.is_some();
    let idle = ActionState::default();
    let mut stock = seated(&bytes, Ruleset::ENHANCED, "exe00std");
    assert!(has(&stock), "the Executioner's own");
    let tier = stock.runtime.pilots[0].mech.masc.unwrap().tier.unwrap();
    assert_eq!((tier.mark, tier.speed), (4, 1.185), "95 t, Clan");
    let mut plain = seated(&bytes, Ruleset::ENHANCED, "catapult");
    assert!(!has(&plain), "a Catapult has none");

    // The Executioner's record with its MASC taken out, and the Catapult's
    // with one put in, seated as a slot's own design is.
    let design = |session: &mut Session, name: &str, chassis: &str, fit: bool| {
        let config = mercs_assets::mission_runtime::authored_config(&bytes, name).unwrap();
        let mut mech = mercs_campaign::career::Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(1),
            chassis_key: name[..3].to_owned(),
            designation: name.to_owned(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config,
        };
        for piece in &mut mech.config.pieces {
            for slot in 0..usize::try_from(piece.critical_slot_count).unwrap() {
                if (7_000..7_050).contains(&piece.critical_slots[slot]) {
                    piece.critical_slots[slot] = 0;
                }
            }
        }
        if fit {
            let torso = &mut mech.config.pieces[3];
            for slot in 0..3 {
                torso.critical_slots[slot] = 7_000;
            }
            torso.critical_slot_count = torso.critical_slot_count.max(3);
        }
        assert!(mercs_session::launch::seat_design(
            &mut session.runtime,
            &bytes,
            chassis,
            0,
            &mech,
            1.0
        ));
        session.step(&idle);
    };
    design(&mut stock, "exe00std", "executnr", false);
    assert!(
        !has(&stock),
        "a design without it, on a chassis that has it"
    );
    design(&mut plain, "cat00std", "catapult", true);
    assert!(has(&plain), "and one with it, on a chassis that has none");
    let tier = plain.runtime.pilots[0].mech.masc.unwrap().tier.unwrap();
    assert_eq!((tier.mark, tier.speed), (3, 1.12), "65 t, Inner Sphere");

    // A slot shot away.
    let torso = &mut plain.runtime.pilots[0].mech.critical_slots[3];
    let at = torso.iter().position(|code| *code == 7_000).unwrap();
    torso.remove(at);
    plain.step(&idle);
    assert!(!has(&plain), "destroyed");
}

/// **The controls**: a Mech without MASC, in either preset, and a MASC Mech
/// under a recording's ruleset from before 147, step a pressed key bit for
/// bit as none. A recording's ruleset at 147 has the rule its column had.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_masc_key_changes_nothing_without_the_rule_or_the_equipment() {
    use mercs_campaign::ruleset::Masc;
    let bytes = archive();
    let masc = "exe00std";
    let recorded = |version: u16, stored: Masc| {
        let mut ruleset = Ruleset::ENHANCED;
        ruleset.rules.masc = stored;
        let mut cut = mercs_campaign::save::encode_ruleset(&ruleset);
        if version < 147 {
            cut.pop();
        }
        cut[..2].copy_from_slice(&version.to_le_bytes());
        mercs_campaign::save::decode_ruleset(&cut).expect("a recording")
    };
    assert_eq!(recorded(147, Masc::Original).rules.masc, Masc::Original);
    assert_eq!(recorded(147, Masc::Absent).rules.masc, Masc::Absent);
    let then = seated(&bytes, recorded(147, Masc::Original), masc);
    assert!(then.runtime.pilots[0].mech.masc.unwrap().tier.is_none());
    for (label, ruleset, mech) in [
        ("no MASC, Enhanced", Ruleset::ENHANCED, "catapult"),
        ("no MASC, Classic", Ruleset::CLASSIC, "catapult"),
        ("a 146 recording", recorded(146, Masc::Original), masc),
        (
            "a 147 recording of Classic's",
            recorded(147, Masc::Absent),
            masc,
        ),
    ] {
        let mut pressed = seated(&bytes, ruleset, mech);
        let mut plain = seated(&bytes, ruleset, mech);
        assert_eq!(seats(&pressed), mech != "catapult", "{label}: {mech}");
        for tick in 0..8 * SECOND {
            pressed.step(&drive(1.0, tick % 60 == 0));
            plain.step(&drive(1.0, false));
            assert!(pressed.runtime.pilots[0].mech.masc.is_none(), "{label}");
            assert_eq!(
                state_hash(&pressed.runtime),
                state_hash(&plain.runtime),
                "{label} at {tick}"
            );
        }
        println!("{label} ({mech}): the key steps as none for 8 s");
    }
}
