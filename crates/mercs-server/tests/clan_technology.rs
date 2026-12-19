//! **A server that bars Clan Mechs and technology** (ADR 0296, the owner's
//! word of 19 December: "An additional toggle setting for multiplayer
//! servers might be one for enabling/disabling clan mechs and tech to keep
//! games fair as well"). A server started with `--no-clan` refuses, at the
//! join and in one plain sentence, a stock Mech whose chassis is the
//! Clan's and a design that mounts a Clan weapon or ammunition, and seats
//! an Inner Sphere Mech as before; it will not start with a Clan Mech in a
//! slot or an AI bot's seat. Without the option every Mech is seated as
//! before.
//!
//! Loopback only; the archive is `MERCS_PRJ`.
//!
//! ```text
//! cargo test --release -p mercs-server --test clan_technology -- --ignored --test-threads=1 --nocapture
//! ```

use std::net::SocketAddr;

use mercs_campaign::career::ItemClass;
use mercs_campaign::coop::LabEdit;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::{HandshakeTerms, RefuseReason};
use mercs_server::bot::{self, BotConfig};
use mercs_server::design::{self, Draft};
use mercs_server::host::{self, CustomDesigns, HostConfig};
use mercs_server::launch;

const SCENE: &str = "bet1scn1";
/// The Inner Sphere Mech slot 0 flies: a Catapult.
const MECH: &str = "cat00std";
const CLAN: &str = "tbr00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn lab(bytes: &[u8]) -> mercs_shell::Archive {
    mercs_shell::Archive::open(bytes.to_vec()).expect("the archive opens")
}

/// **A Catapult carrying a Clan ER large laser**: its weapons taken out one
/// by one until the lab fits the Clan laser somewhere, as the lab allows.
fn catapult_with_a_clan_laser(archive: &mercs_shell::Archive) -> Draft {
    let mut draft = Draft::new(archive, MECH).expect("the stock Catapult");
    let row = mercs_campaign::catalog::SHELL_WEAPONS
        .iter()
        .position(|w| w.name == "acllas")
        .expect("the Clan ER large laser's row") as i32;
    let at = draft
        .parts()
        .iter()
        .position(|p| p.class == ItemClass::Weapon && p.catalog_index == row)
        .expect("the laser in the lab's catalogue");
    for _ in 0..8 {
        for section in 0..8 {
            let place = LabEdit::Place {
                inventory_index: at,
                section,
            };
            let mut tried = draft.clone();
            if tried.edit(place).is_ok() && tried.validate().is_ok() {
                return tried;
            }
        }
        // No room yet: take the first weapon out.
        let config = &draft.preview().mech.config;
        let gun = config.weapons.first().expect("a weapon to take out");
        let (section, slot) = config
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
            .expect("the weapon's place");
        draft
            .edit(LabEdit::Remove { section, slot })
            .expect("a weapon out");
    }
    panic!("the Clan laser fits nowhere");
}

/// A host on `bet1scn1` with two pilot slots, slot 0 the Catapult, that
/// seats designs, with Clan technology barred or not.
fn host_for(bytes: &[u8], no_clan: bool) -> host::HostHandle {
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
    config.watchers = 2;
    config.log = true;
    let custom = CustomDesigns::new(bytes.to_vec(), &settings.ruleset()).expect("the judge");
    if no_clan {
        config.no_clan = Some(custom.archive.clone());
    }
    config.custom_designs = Some(custom);
    host::start(config, assembled.session).expect("the host starts")
}

fn bot_for(h: &host::HostHandle, bytes: &[u8], name: &str, mech: &str) -> BotConfig {
    let mut c = BotConfig::new(h.local_addr(), name, mercs_server::archive_hash(bytes));
    c.fingerprint = Some(h.fingerprint());
    c.seconds = 1.0;
    c.mech = mech.to_owned();
    c
}

/// **Barred: a Timber Wolf and a Catapult with a Clan laser are refused,
/// and a stock Catapult is seated.** Each refusal is the design's reason
/// with one plain sentence that says why; nothing is seated for either,
/// and the server goes on.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_server_barring_clan_technology_refuses_a_clan_mech_and_a_clan_part() {
    let bytes = archive();
    let lab = lab(&bytes);
    let laser = catapult_with_a_clan_laser(&lab)
        .to_bytes("Clan Laser")
        .expect("the file");
    let h = host_for(&bytes, true);
    let wolf = bot::run(&bot_for(&h, &bytes, "Kell", CLAN)).expect("the bot connects");
    let refusal = wolf.refusal.expect("the Timber Wolf is refused");
    println!("Timber Wolf: {:?} {:?}", refusal.reason, refusal.detail);
    assert_eq!(refusal.reason, RefuseReason::Design);
    assert_eq!(
        refusal.detail,
        "This server bars Clan Mechs and technology, and TBR00STD is a Clan Mech."
    );
    assert!(wolf.welcome.is_none());
    let mut asks = bot_for(&h, &bytes, "Hanson", MECH);
    asks.design = Some(laser);
    let laser = bot::run(&asks).expect("the bot connects");
    let refusal = laser.refusal.expect("the Clan laser is refused");
    println!("Clan laser: {:?} {:?}", refusal.reason, refusal.detail);
    assert_eq!(refusal.reason, RefuseReason::Design);
    assert_eq!(
        refusal.detail,
        "This server bars Clan Mechs and technology, and CAT00STD mounts Clan ER large laser."
    );
    assert!(laser.welcome.is_none());
    // An Inner Sphere Mech, all its own parts, joins its slot.
    let stock = bot::run(&bot_for(&h, &bytes, "Lori", MECH)).expect("the bot connects");
    assert!(stock.refusal.is_none(), "{:?}", stock.refusal);
    assert_eq!(
        stock.welcome.expect("seated").slot,
        0,
        "the Catapult's slot"
    );
    h.stop();
    let r = h.join();
    assert!(r.seated_designs.is_empty(), "nothing seated");
    assert_eq!(r.refused_designs.len(), 2, "{:?}", r.refused_designs);
    assert!(
        r.refused_designs
            .iter()
            .all(|why| why.starts_with(design::NO_CLAN))
    );
}

/// **Allowed, the default: everything joins as today.** The same Timber
/// Wolf is welcomed, and the same Catapult with a Clan laser is seated in
/// the Catapult's slot as the design it is.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_server_allowing_clan_technology_seats_them_as_before() {
    let bytes = archive();
    let lab = lab(&bytes);
    let laser = catapult_with_a_clan_laser(&lab)
        .to_bytes("Clan Laser")
        .expect("the file");
    let h = host_for(&bytes, false);
    let mut asks = bot_for(&h, &bytes, "Hanson", MECH);
    asks.design = Some(laser);
    let seated = bot::run(&asks).expect("the bot connects");
    assert!(seated.refusal.is_none(), "{:?}", seated.refusal);
    assert_eq!(seated.welcome.expect("seated").slot, 0);
    let wolf = bot::run(&bot_for(&h, &bytes, "Kell", CLAN)).expect("the bot connects");
    assert!(wolf.refusal.is_none(), "{:?}", wolf.refusal);
    assert!(wolf.welcome.is_some(), "the Timber Wolf is welcomed");
    h.stop();
    let r = h.join();
    assert!(r.refused_designs.is_empty(), "{:?}", r.refused_designs);
    assert_eq!(r.seated_designs.len(), 1, "the Clan laser's Catapult");
}

/// The options of a server on FRE2 with one pilot slot and one AI bot,
/// flying `mechs` in turn, on the loopback, for a second.
fn fre2(mechs: &str, no_clan: bool) -> mercs_server::cli::Args {
    let mut words = vec![
        "--map",
        "FRE2",
        "--pilots",
        "1",
        "--ai-bots",
        "1",
        "--mech",
        mechs,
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
        "1",
    ];
    if no_clan {
        words.push("--no-clan");
    }
    launch::options(words.into_iter().map(str::to_owned)).expect("the options")
}

/// **Bots obey it too**: a server barring Clan technology will not start
/// with a Timber Wolf in its AI bot's seat, nor in its pilot's slot, and
/// says which and why; with Inner Sphere Mechs alone it starts and lists the
/// rule. Without the option the Timber Wolf bot is seated as before.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_server_barring_clan_technology_will_not_seat_a_clan_mech_of_its_own() {
    let stop = |started: launch::Started| {
        started.handle.stop();
        started.handle.join()
    };
    for (mechs, seat) in [
        ("cat00std,tbr00std", "AI bot"),
        ("tbr00std,cat00std", "pilot"),
    ] {
        match launch::start(&fre2(mechs, true)) {
            Ok(started) => {
                stop(started);
                panic!("{mechs}: started with a Clan Mech in its {seat}'s seat");
            }
            Err(why) => {
                println!("{mechs}: {why}");
                assert!(why.starts_with("--no-clan: "), "{why}");
                assert!(
                    why.contains("TBR00STD is a Clan Mech"),
                    "{mechs}: the {seat}'s seat named: {why}"
                );
            }
        }
    }
    let started = launch::start(&fre2("cat00std,jen00std", true)).expect("Inner Sphere alone");
    assert!(started.listing.is_none());
    stop(started);
    let control = launch::start(&fre2("cat00std,tbr00std", false)).expect("allowed, as before");
    stop(control);
}
