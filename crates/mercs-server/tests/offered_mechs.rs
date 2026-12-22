//! **The configurations the archive's own spawns fly as a Mech whose
//! chassis the chassis table does not know**: the Elementals' battle
//! armour, a hovercraft, a scripted stand-in on an Atlas, three ground
//! vehicles and a DropShip's turret. The multiplayer page and the server
//! window offered every configuration the spawns fly (`spawnable_mechs`),
//! these too, and the Mech selector could not read them; since ADR 0298
//! they offer Mechs alone (`players_mechs.rs`). The census pins how many
//! there are, so a new one is noticed. The two probes (`--features
//! instruments`) say what a server does with one (since ADR 0298 it will
//! not start). Loopback only; the archive is `MERCS_PRJ`.
//!
//! ```text
//! cargo test --release -p mercs-server --test offered_mechs -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_campaign::ruleset::Ruleset;

fn archive_path() -> String {
    std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive")
}

fn archive() -> Vec<u8> {
    std::fs::read(archive_path()).expect("the archive")
}

/// The chassis table's row for a configuration, by its three-letter key.
fn row(configuration: &str) -> Option<&'static mercs_campaign::catalog::Chassis> {
    configuration
        .get(..3)
        .and_then(mercs_campaign::catalog::chassis_by_key)
}

/// **The census** (step one): every pair the spawns fly as a Mech, its
/// chassis as spawned, the chassis table's row, its tonnage and spawns; for
/// each with no row, the scenes that spawn it with their labels; and for
/// each such scene, the configurations its pilot slots fly with the most
/// pilots a server seats there.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn census_of_the_configurations_the_spawns_fly() {
    let bytes = archive();
    let roster = mercs_assets::mission_runtime::spawnable_mechs(&bytes);
    println!(
        "census: {} pairs; configuration chassis row tonnage spawns name",
        roster.len()
    );
    let mut unknown = std::collections::BTreeSet::new();
    for m in &roster {
        let row = row(&m.configuration);
        println!(
            "census: {:<9} {:<9} {:<12} {:>4}t {:>3} {}",
            m.configuration,
            m.chassis,
            row.map_or_else(|| "NONE".to_owned(), |r| format!("{}:{}", r.key, r.stem)),
            m.tonnage,
            m.spawns,
            m.display_name.trim()
        );
        if row.is_none() {
            unknown.insert(m.configuration.clone());
        }
    }
    let configurations: std::collections::BTreeSet<_> =
        roster.iter().map(|m| m.configuration.clone()).collect();
    println!(
        "census: {} configurations, {} with no chassis row: {unknown:?}",
        configurations.len(),
        unknown.len()
    );
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let mut scenes = std::collections::BTreeSet::new();
    for scene in mercs_assets::mission_runtime::mission_scenes(&resources) {
        let closure = mercs_assets::mission_runtime::closure_of(&resources, &scene);
        for member in &mercs_assets::groups::assemble(&closure, |_| None).members {
            if unknown.contains(&member.configuration.to_ascii_lowercase()) {
                println!(
                    "census: {scene} spawns {} on {} in group {} (role {}): {:?} / {:?}",
                    member.configuration,
                    member.chassis_resource,
                    member.group_index,
                    member.role,
                    member.label_a,
                    member.label_b
                );
                scenes.insert(scene.clone());
            }
        }
    }
    for scene in &scenes {
        let Some(settings) =
            mercs_server::match_settings(&bytes, scene, "cat00std", Ruleset::ENHANCED)
        else {
            println!("census: {scene}: no settings");
            continue;
        };
        let Some(seats) = mercs_server::seats(&bytes, &settings) else {
            println!("census: {scene}: did not assemble");
            continue;
        };
        let pilots = seats.min(16);
        let Some(assembled) = mercs_session::net_game::assemble_pilots(&bytes, &settings, pilots)
        else {
            println!("census: {scene}: did not assemble with {pilots} pilots");
            continue;
        };
        let slots = mercs_server::world_view::slot_mechs(&assembled.session, &assembled.report);
        let flown: Vec<_> = slots
            .iter()
            .enumerate()
            .filter(|(_, c)| unknown.contains(&c.to_ascii_lowercase()))
            .collect();
        println!(
            "census: {scene} with {pilots} pilot slot(s) of {seats}: {slots:?}; no row: {flown:?}"
        );
    }
    // Pinned (20 December): a new one changes what the page offers.
    assert_eq!(configurations.len(), 55, "{configurations:?}");
    assert_eq!(
        unknown.into_iter().collect::<Vec<_>>(),
        [
            "com00std", "elm00std", "lbt00std", "mbt00std", "peg00std", "sva00std", "tur00drp"
        ],
        "the configurations with no chassis row"
    );
}

/// **Does a match play with one of them in a pilot slot?** A MercNet
/// free-for-all map with each in pilot slot 0, stepped ten seconds at full
/// throttle and the trigger held: what was built, how far it went, what it
/// fired.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn probe_a_pilot_in_each() {
    use mercs_app::input::ActionState;
    let bytes = archive();
    let (map, _) = mercs_server::find_map_in(std::path::Path::new(&archive_path()), "FRE2", &bytes)
        .expect("FRE2");
    for code in ["elm00std", "sva00std", "com00std", "cat00std"] {
        let seats = match mercs_server::map_seats(&bytes, &map, 2, &[code.to_owned()]) {
            Ok(s) => s,
            Err(e) => {
                println!("probe: {code}: map_seats {e}");
                continue;
            }
        };
        let Some(settings) =
            mercs_server::match_settings(&bytes, &map.scene(), code, Ruleset::ENHANCED)
        else {
            println!("probe: {code}: no settings");
            continue;
        };
        let Some(mut built) =
            mercs_session::net_game::assemble_map(&bytes, &settings, &map, &seats)
        else {
            println!("probe: {code}: the map did not assemble");
            continue;
        };
        let session = &mut built.session;
        let mech = &session.runtime.pilots[0].mech;
        println!(
            "probe: {code}: chassis {:?}, {} t, {} weapons, pilots {}",
            built.report.pilot_chassis,
            mech.spec.tonnage,
            mech.spec.weapons.len(),
            session.runtime.pilots.len()
        );
        let start = session.runtime.pilots[0].mech.position;
        let idle = vec![ActionState::default(); session.runtime.pilots.len()];
        let mut warm = 0;
        while !session.runtime.pilots[0].mech.power.running() && warm < 181 * 30 {
            session.step_pilots(&idle);
            warm += 1;
        }
        let go: Vec<ActionState> = (0..session.runtime.pilots.len())
            .map(|p| ActionState {
                throttle: if p == 0 { 1.0 } else { 0.0 },
                fire: p == 0,
                ..ActionState::default()
            })
            .collect();
        let mut most_projectiles = 0;
        for _ in 0..181 * 10 {
            session.step_pilots(&go);
            most_projectiles = most_projectiles.max(session.runtime.projectiles.live());
        }
        let now = session.runtime.pilots[0].mech.position;
        println!(
            "probe: {code}: warmed {warm} ticks (running {}); moved {:.0} in ten seconds; most projectiles in flight {most_projectiles}",
            session.runtime.pilots[0].mech.power.running(),
            (now.x - start.x).hypot(now.z - start.z),
        );
    }
}

/// **A server seats a joiner in one over the loopback**: FRE2 with one
/// pilot slot flying each, a bot asking for it, three seconds.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn probe_a_joiner_seated_in_each() {
    use mercs_server::bot::{self, BotConfig};
    use mercs_server::launch;
    for code in ["elm00std", "sva00std", "com00std", "tur00drp"] {
        let words = [
            "--map",
            "FRE2",
            "--pilots",
            "1",
            "--mech",
            code,
            "--bind",
            "127.0.0.1",
            "--port",
            "0",
            "--discovery-port",
            "0",
            "--relief-warm",
            "0",
            "--fresh-cert",
            "--no-bans",
            "--seconds",
            "8",
        ];
        let args = launch::options(words.into_iter().map(str::to_owned)).expect("the options");
        let started = match launch::start(&args) {
            Ok(s) => s,
            Err(why) => {
                println!("probe-join: {code}: the server did not start: {why}");
                continue;
            }
        };
        let h = &started.handle;
        let mut c = BotConfig::new(
            h.local_addr(),
            "Probe",
            mercs_server::archive_hash(&archive()),
        );
        c.fingerprint = Some(h.fingerprint());
        c.mech = code.to_owned();
        c.seconds = 3.0;
        let r = bot::run(&c).expect("the bot connects");
        let seat = r.welcome.as_ref().map(|w| {
            let slot = usize::from(w.slot);
            (
                slot,
                w.seats
                    .get(slot)
                    .map(|s| (s.chassis.clone(), s.configuration.clone())),
            )
        });
        println!(
            "probe-join: {code}: refusal {:?}; seat {seat:?}; snapshots {} missed {} decode errors {}; ended {:?}",
            r.refusal.as_ref().map(|x| (x.reason, x.detail.clone())),
            r.snapshots,
            r.snapshots_missed,
            r.decode_errors,
            r.ended
        );
        started.handle.stop();
        let report = started.handle.join();
        println!("probe-join: {code}: seated {:?}", report.seated_mechs);
    }
}
