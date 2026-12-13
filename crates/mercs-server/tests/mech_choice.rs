//! **The Mech a joiner asks for** (ADR 0141, the multiplayer gaps' item
//! 10's stopgap): the hello's `mech` seats him in a free slot that flies
//! it; with none, or no choice, the next free slot, as before. Loopback
//! only; the archive is `MERCS_PRJ`.

use std::net::SocketAddr;

use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::HandshakeTerms;
use mercs_server::bot::{self, BotConfig};
use mercs_server::host::{self, HostConfig, SeatedMech};

const SCENE: &str = "bet1scn1";
const MECH: &str = "cat00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// Three bots one after another on bet1scn1 with three pilot slots (slot 0
/// flies `--mech`'s Catapult, the others the scene's own Mechs): the first
/// asks for slot 2's Mech and is seated there; the second asks for a Mech
/// no slot flies and takes the first free slot (0); the third asks for
/// nothing and takes the next (1). A leaver's slot is kept for his
/// identity, so no bot takes another's.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_joiner_is_seated_in_a_free_slot_that_flies_his_mech() {
    let bytes = archive();
    let settings = mercs_server::match_settings(&bytes, SCENE, MECH, Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let assembled = mercs_session::net_game::assemble_pilots(&bytes, &settings, 3)
        .expect("the match assembles with its pilots");
    let slot_mechs = mercs_server::world_view::slot_mechs(&assembled.session, &assembled.report);
    println!("the slots fly {slot_mechs:?}");
    assert_eq!(slot_mechs.len(), 3);
    assert_eq!(slot_mechs[0], MECH);
    let wanted = slot_mechs[2].clone();
    assert!(
        !wanted.is_empty() && !host::same_mech(&slot_mechs[0], &wanted),
        "slot 2 flies a Mech of its own, not slot 0's: {slot_mechs:?}"
    );
    let terms = HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(&bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let mut config = HostConfig::new(SocketAddr::from(([127, 0, 0, 1], 0)), terms);
    config.map = SCENE.to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.slot_mechs = slot_mechs.clone();
    config.watchers = 0;
    config.log = true;
    let host = host::start(config, assembled.session).expect("the host starts");
    for (name, mech) in [
        ("Asks", wanted.as_str()),
        ("Wrong", "zzz00std"),
        ("None", ""),
    ] {
        let mut c = BotConfig::new(host.local_addr(), name, mercs_server::archive_hash(&bytes));
        c.fingerprint = Some(host.fingerprint());
        c.mech = mech.to_owned();
        c.seconds = 1.0;
        bot::run(&c).expect("the bot flies");
    }
    host.stop();
    let h = host.join();
    println!("seated: {:?}", h.seated_mechs);
    let seat = |pilot: usize, asked: &str| SeatedMech {
        pilot,
        asked: asked.to_owned(),
        flies: Some(slot_mechs[pilot].clone()),
    };
    assert_eq!(
        h.seated_mechs,
        vec![seat(2, &wanted), seat(0, "zzz00std"), seat(1, "")]
    );
}
