//! **Multiplayer offers Mechs alone** (ADR 0298): the configurations the
//! archive's spawns fly through a Mech's records that are no Mech (no row
//! in the chassis table) leave the lists, a server's `--mech` and its AI
//! bots refuse them, and a joiner's ask for one is no ask (ADR 0141). A
//! scene's own seats are left alone: sig2scn1's first pilot still flies
//! its Pegasus. Loopback only; the archive is `MERCS_PRJ`.
//!
//! ```text
//! cargo test --release -p mercs-server --test players_mechs -- --ignored --test-threads=1 --nocapture
//! ```

use std::collections::BTreeSet;

use mercs_server::bot::{self, BotConfig};
use mercs_server::host::SeatedMech;
use mercs_server::launch;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// Every configuration the spawns fly, and those the roster leaves out:
/// found from the archive, not listed.
fn configurations(bytes: &[u8]) -> (BTreeSet<String>, BTreeSet<String>) {
    let spawned: BTreeSet<String> = mercs_assets::mission_runtime::spawnable_mechs(bytes)
        .into_iter()
        .map(|m| m.configuration.to_ascii_lowercase())
        .collect();
    let offered: BTreeSet<String> = mercs_server::offered_mechs(bytes)
        .into_iter()
        .map(|m| m.configuration.to_ascii_lowercase())
        .collect();
    let left_out = spawned.difference(&offered).cloned().collect();
    (spawned, left_out)
}

/// A server's options on the loopback, nothing kept: `words` before them.
fn start(words: &[&str]) -> Result<launch::Started, String> {
    let mut all: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    all.extend(
        [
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
            "20",
        ]
        .map(str::to_owned),
    );
    launch::start(&launch::options(all)?)
}

/// **The lists**: of the 55 configurations the spawns fly, the roster the
/// page's selector and the server window list offers the 48 a player may
/// fly, one row each and lightest first; the seven left out are the
/// census's, each with its sentence.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_lists_offer_mechs_alone() {
    let bytes = archive();
    let roster = mercs_server::offered_mechs(&bytes);
    let (spawned, left_out) = configurations(&bytes);
    println!(
        "roster: {} configurations spawned, {} offered, {} left out: {left_out:?}",
        spawned.len(),
        roster.len(),
        left_out.len()
    );
    let spawnable = mercs_assets::mission_runtime::spawnable_mechs(&bytes);
    for code in &left_out {
        println!(
            "roster: {code}: {:?}",
            mercs_server::not_a_players_mech(&spawnable, code)
        );
    }
    assert_eq!(spawned.len(), 55, "the census's count");
    assert_eq!(roster.len(), 48, "one row a Mech a player may fly");
    assert_eq!(left_out.len(), 7);
    // The census (`offered_mechs.rs`) finds the same seven by the table.
    let no_row: BTreeSet<String> = spawned
        .iter()
        .filter(|c| {
            c.get(..3)
                .and_then(mercs_campaign::catalog::chassis_by_key)
                .is_none()
        })
        .cloned()
        .collect();
    assert_eq!(left_out, no_row);
    for m in &roster {
        assert!(mercs_server::a_player_may_fly(&m.configuration), "{m:?}");
        assert_eq!(
            mercs_server::not_a_players_mech(&spawnable, &m.configuration),
            None
        );
    }
    let codes: Vec<&str> = roster.iter().map(|m| m.configuration.as_str()).collect();
    let unique: BTreeSet<&str> = codes.iter().copied().collect();
    assert_eq!(unique.len(), codes.len(), "one row a configuration");
    assert!(
        roster.windows(2).all(|w| w[0].tonnage <= w[1].tonnage),
        "lightest first"
    );
    for code in &left_out {
        let why = mercs_server::not_a_players_mech(&spawnable, code).expect("a sentence");
        assert_eq!(
            why,
            format!(
                "{} is not a Mech a player may fly.",
                code.to_ascii_uppercase()
            )
        );
    }
}

/// **A server will not start with one** in `--mech`, on a MercNet map or a
/// scene, from the command line or its config file, or in an AI bot's
/// seat; each refusal names it. A Mech in the same places starts.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_server_refuses_to_start_with_one_in_its_mech_or_a_bots_seat() {
    let bytes = archive();
    let (_, left_out) = configurations(&bytes);
    assert_eq!(left_out.len(), 7);
    let refused = |words: &[&str]| match start(words) {
        Ok(started) => {
            started.handle.stop();
            let _ = started.handle.join();
            panic!("{words:?}: the server started");
        }
        Err(why) => {
            println!("refused {words:?}: {why}");
            why
        }
    };
    for code in &left_out {
        let sentence = format!(
            "--mech {code}: {} is not a Mech a player may fly. Offer Mechs alone (--mech).",
            code.to_ascii_uppercase()
        );
        let why = refused(&["--map", "FRE2", "--pilots", "2", "--mech", code]);
        assert_eq!(why, sentence);
        let why = refused(&["--scene", "bet1scn1", "--mech", code]);
        assert_eq!(why, sentence);
        // Second in the list, flown by no seat: still refused.
        let list = format!("cat00std,{code}");
        let why = refused(&["--map", "FRE2", "--pilots", "1", "--mech", &list]);
        assert_eq!(why, sentence);
    }
    // An AI bot's seat: the second seat flies the list's second.
    let why = refused(&[
        "--map",
        "FRE2",
        "--pilots",
        "1",
        "--ai-bots",
        "1",
        "--mech",
        "cat00std,elm00std",
    ]);
    assert_eq!(
        why,
        "--ai-bots: Bot 1 (seat 1) would fly ELM00STD. ELM00STD is not a Mech a player may fly. Offer Mechs alone (--mech)."
    );
    // The config file's line.
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("players-mechs.cfg");
    std::fs::write(&file, "map FRE2\npilots 1\nmech sva00std\n").expect("the config file");
    let why = refused(&["--config", file.to_str().expect("a path")]);
    assert_eq!(
        why,
        "--mech sva00std: SVA00STD is not a Mech a player may fly. Offer Mechs alone (--mech)."
    );
    // The control: Mechs in the same places start.
    for words in [
        &[
            "--map",
            "FRE2",
            "--pilots",
            "1",
            "--ai-bots",
            "1",
            "--mech",
            "cat00std,tbr00std",
        ][..],
        &["--scene", "bet1scn1", "--mech", "tbr00std"][..],
    ] {
        let started = start(words).unwrap_or_else(|why| panic!("{words:?}: {why}"));
        started.handle.stop();
        let _ = started.handle.join();
    }
}

/// **A scene's own seats are left alone**: sig2scn1 with as many pilots as
/// it seats starts, its first slot flies the scene's Pegasus whatever
/// `--mech` says, and a joiner is seated in it. A joiner asking for the
/// Pegasus is not refused: his ask is no ask, and he takes the next free
/// slot (ADR 0141).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2scn1_keeps_its_pegasus_in_the_first_seat() {
    let bytes = archive();
    let settings = mercs_server::match_settings(
        &bytes,
        "sig2scn1",
        "cat00std",
        mercs_campaign::ruleset::Ruleset::ENHANCED,
    )
    .expect("the settings");
    let seats = mercs_server::seats(&bytes, &settings).expect("sig2scn1 assembles");
    let assembled = mercs_session::net_game::assemble_pilots(&bytes, &settings, seats.min(16))
        .expect("with its pilots");
    let slots = mercs_server::world_view::slot_mechs(&assembled.session, &assembled.report);
    println!("sig2scn1: {seats} seats; the slots fly {slots:?}");
    assert!(slots[0].eq_ignore_ascii_case("peg00std"), "{slots:?}");
    assert!(!mercs_server::a_player_may_fly(&slots[0]));
    let started = start(&[
        "--scene", "sig2scn1", "--pilots", "max", "--mech", "cat00std",
    ])
    .expect("sig2scn1 is hostable");
    let h = &started.handle;
    for (name, mech) in [("First", ""), ("Pegasus", "peg00std")] {
        let mut c = BotConfig::new(h.local_addr(), name, mercs_server::archive_hash(&bytes));
        c.fingerprint = Some(h.fingerprint());
        c.mech = mech.to_owned();
        c.seconds = 1.0;
        let r = bot::run(&c).expect("the bot connects");
        println!(
            "sig2scn1: {name} asked for {mech:?}: refusal {:?}, slot {:?}",
            r.refusal.as_ref().map(|x| (x.reason, x.detail.clone())),
            r.welcome.as_ref().map(|w| w.slot)
        );
        assert!(r.refusal.is_none(), "{name} is seated");
    }
    started.handle.stop();
    let report = started.handle.join();
    println!("sig2scn1: seated {:?}", report.seated_mechs);
    assert_eq!(
        report.seated_mechs,
        vec![
            SeatedMech {
                pilot: 0,
                asked: String::new(),
                flies: Some(slots[0].clone()),
            },
            SeatedMech {
                pilot: 1,
                asked: "peg00std".to_owned(),
                flies: Some(slots[1].clone()),
            },
        ]
    );
}
