//! **A Mech chosen by code flies the chassis the chassis table gives for
//! its key**, on a MercNet map as in a campaign. The archive's spawns fly
//! some configurations on more than one chassis (a scripted "Crippled
//! Atlas" carries a Centurion's or an UrbanMech's loadout), and the seats a
//! server builds for `--mech`, a joiner's slot and an AI bot's took the
//! first of those pairs by chassis name, so a server started with a
//! Centurion seated its pilots in an Atlas. The single-player launch reads
//! the chassis table first (`mercs_session::launch::chassis_of`); the
//! census holds the server's seats to the same answer over every
//! configuration the spawns fly, and the loopback match shows what a pilot
//! and a joiner are seated in. Loopback only; the archive is `MERCS_PRJ`.
//!
//! ```text
//! cargo test --release -p mercs-server --test chosen_chassis -- --ignored --test-threads=1 --nocapture
//! ```

use std::collections::BTreeMap;

use mercs_campaign::ruleset::Ruleset;

fn archive_path() -> String {
    std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive")
}

fn archive() -> Vec<u8> {
    std::fs::read(archive_path()).expect("the archive")
}

/// The chassis the chassis table gives for a configuration's three-letter
/// key, as the archive names it (eight characters, lower case); `None`
/// where the table has no row for the key.
fn table_chassis(configuration: &str) -> Option<String> {
    configuration
        .get(..3)
        .and_then(mercs_campaign::catalog::chassis_by_key)
        .map(|row| {
            row.stem
                .chars()
                .take(8)
                .collect::<String>()
                .to_ascii_lowercase()
        })
}

/// **The census**: for every configuration the spawns fly, the chassis a
/// server seats it on (`map_seats` on FRE2), against the chassis table's for
/// its key and the single-player launch's (`chassis_of`). Each configuration
/// the spawns fly on more than one chassis, or whose table chassis no spawn
/// pairs it with, is printed with its pairs and its seat assembled on the
/// map, to read the chassis the match builds. Where the table has a row, the
/// seat flies the table's chassis, the single-player launch's; where it has
/// none, the spawn pairing the server took before (the first by chassis
/// name), which this leaves as it was.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_chosen_configuration_flies_the_chassis_tables_chassis() {
    let bytes = archive();
    let (map, _) = mercs_server::find_map_in(std::path::Path::new(&archive_path()), "FRE2", &bytes)
        .expect("FRE2");
    let roster = mercs_assets::mission_runtime::spawnable_mechs(&bytes);
    let mut pairs: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    for m in &roster {
        pairs
            .entry(m.configuration.clone())
            .or_default()
            .push((m.chassis.clone(), m.spawns));
    }
    println!(
        "chosen: {} configurations; configuration | spawn pairs (chassis x spawns) | seated on | table | single-player | built",
        pairs.len()
    );
    let mut wrong = Vec::new();
    let mut multi = Vec::new();
    let mut unpaired = Vec::new();
    for (configuration, flown) in &pairs {
        let seated = mercs_server::map_seats(&bytes, &map, 1, std::slice::from_ref(configuration))
            .map(|seats| seats[0].chassis.clone())
            .unwrap_or_else(|e| format!("ERR {e}"));
        let table = table_chassis(configuration);
        let single = mercs_session::launch::chassis_of(&bytes, &configuration[..3], configuration)
            .to_ascii_lowercase();
        let first_by_name = flown
            .iter()
            .map(|(chassis, _)| chassis.clone())
            .min()
            .expect("a pair");
        let wanted = table.clone().unwrap_or(first_by_name);
        let shown: Vec<String> = flown.iter().map(|(c, n)| format!("{c} x{n}")).collect();
        let paired = flown.iter().any(|(chassis, _)| chassis == &wanted);
        if flown.len() > 1 {
            multi.push(configuration.clone());
        }
        if !paired {
            unpaired.push(configuration.clone());
        }
        let built = (flown.len() > 1 || !paired).then(|| {
            mercs_server::match_settings(&bytes, &map.scene(), configuration, Ruleset::ENHANCED)
                .zip(
                    mercs_server::map_seats(&bytes, &map, 2, std::slice::from_ref(configuration))
                        .ok(),
                )
                .and_then(|(settings, seats)| {
                    mercs_session::net_game::assemble_map(&bytes, &settings, &map, &seats)
                })
                .map_or_else(
                    || "did not assemble".to_owned(),
                    |built| built.report.pilot_chassis.join(","),
                )
        });
        println!(
            "chosen: {} {configuration:<9} | {} | {seated} | {} | {single} | {}",
            if flown.len() > 1 { "MULTI" } else { "     " },
            shown.join(", "),
            table.as_deref().unwrap_or("NONE"),
            built.as_deref().unwrap_or("-"),
        );
        if let Some(built) = &built
            && !built
                .split(',')
                .all(|chassis| chassis.eq_ignore_ascii_case(&wanted))
        {
            wrong.push(format!("{configuration}: built {built}, wanted {wanted}"));
        }
        if seated != wanted {
            wrong.push(format!(
                "{configuration}: seated on {seated}, wanted {wanted}"
            ));
        }
        // The single-player launch's own fallback (the pair the spawns fly
        // most) is not this rule's: it is only held equal where the table
        // has a row. Without one it is printed above.
        if table.is_some() && single != wanted {
            wrong.push(format!(
                "{configuration}: the single-player launch flies {single}, the server {wanted}"
            ));
        }
    }
    println!(
        "chosen: {} configurations flown on more than one chassis {multi:?}; {} on a table chassis no spawn pairs them with {unpaired:?}; {} wrong",
        multi.len(),
        unpaired.len(),
        wrong.len()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    // Pinned (20 December): a new one is read before it is trusted.
    assert_eq!(
        multi,
        ["asa00std", "cen00std", "mbt00std", "peg00std", "urb00std"],
        "the configurations the spawns fly on more than one chassis"
    );
    assert_eq!(
        unpaired,
        ["jnr00std"],
        "the configurations whose table chassis no spawn flies them on"
    );
}

/// **A match on the loopback**: FRE2 started with `--mech` a Centurion's
/// and then an UrbanMech's configuration, two pilot slots, and a joiner
/// asking for the same: the chassis every seat of the welcome flies, the
/// server's pilot slot's and the joiner's.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_server_seats_its_chosen_mech_on_the_chassis_tables_chassis() {
    use mercs_server::bot::{self, BotConfig};
    use mercs_server::launch;
    let hash = mercs_server::archive_hash(&archive());
    let mut wrong = Vec::new();
    for code in ["cen00std", "urb00std"] {
        let wanted = table_chassis(code).expect("a chassis row");
        let words = [
            "--map",
            "FRE2",
            "--pilots",
            "2",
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
        let started = launch::start(&args).expect("the server starts");
        let h = &started.handle;
        let mut c = BotConfig::new(h.local_addr(), "Joiner", hash);
        c.fingerprint = Some(h.fingerprint());
        c.mech = code.to_owned();
        c.seconds = 2.0;
        let r = bot::run(&c).expect("the joiner connects");
        started.handle.stop();
        let report = started.handle.join();
        let welcome = r.welcome.as_ref().expect("a welcome");
        let slot = usize::from(welcome.slot);
        let seats: Vec<(String, String)> = welcome
            .seats
            .iter()
            .map(|s| (s.chassis.clone(), s.configuration.clone()))
            .collect();
        println!(
            "loopback: {code}: welcome seats {seats:?}; the joiner in slot {slot}; seated {:?}; snapshots {}",
            report.seated_mechs, r.snapshots
        );
        assert!(r.refusal.is_none(), "{code}: refused {:?}", r.refusal);
        for (s, (chassis, configuration)) in seats.iter().enumerate() {
            let who = if s == slot { "the joiner's" } else { "a pilot" };
            if chassis != &wanted || configuration != code {
                wrong.push(format!(
                    "{code}: slot {s} ({who}) flies {configuration} on {chassis}, wanted {code} on {wanted}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
