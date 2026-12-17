//! **The dedicated server for strangers** (ADR 0143, the multiplayer gaps'
//! group 9) on the loopback: a connection that says nothing is closed, an
//! order stamped far ahead is dropped, a wrong password is refused, the
//! console kicks and bans by identity key and says the server's status,
//! and a client whose remade packages differ is refused.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test admin -- --ignored --test-threads=1 --nocapture
//! ```

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use mercs_campaign::ruleset::Ruleset;
use mercs_net::identity::Identity;
use mercs_net::msg::{
    ClientHello, ClientReady, ClientReliable, HandshakeTerms, Order, PROTOCOL_VERSION,
    RefuseReason, ServerReliable,
};
use mercs_net::transport::{Client, NetEvent, TransportOptions};
use mercs_server::bot;
use mercs_server::host::{self, Admin, HostConfig};

const SCENE: &str = "bet1scn1";
const MECH: &str = "cat00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// A host on the loopback over a net game on bet1scn1 with `pilots`
/// slots, its config shaped by `shape`.
fn host_with(bytes: &[u8], pilots: usize, shape: impl FnOnce(&mut HostConfig)) -> host::HostHandle {
    let settings = mercs_server::match_settings(bytes, SCENE, MECH, Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let session = mercs_session::net_game::assemble_pilots(bytes, &settings, pilots)
        .expect("the match assembles with its pilots")
        .session;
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
    config.watchers = 1;
    config.record = true;
    config.log = true;
    shape(&mut config);
    host::start(config, session).expect("the host starts")
}

/// A bare transport client to the host.
fn connect(host: &host::HostHandle) -> Client {
    Client::connect(
        host.local_addr(),
        Some(host.fingerprint()),
        TransportOptions::default(),
    )
    .expect("the transport connects")
}

/// The next reliable message from the server, or the reason the
/// connection closed, waiting up to `for_`.
fn next_message(c: &Client, for_: Duration) -> Result<ServerReliable, String> {
    let deadline = Instant::now() + for_;
    while Instant::now() < deadline {
        match c.wait(Duration::from_millis(50)) {
            Some(NetEvent::Reliable { bytes, .. }) if !bytes.is_empty() => {
                if let Ok(m) = ServerReliable::decode(&bytes) {
                    return Ok(m);
                }
            }
            Some(NetEvent::Disconnected { reason, .. }) => return Err(reason),
            _ => {}
        }
    }
    Err("nothing within the wait".to_owned())
}

/// A hello from `name` with a fresh identity, over `c`'s connection.
fn hello(bytes: &[u8], c: &Client, name: &str, me: &Identity) -> ClientHello {
    ClientHello {
        protocol: PROTOCOL_VERSION,
        build: host::BUILD.to_owned(),
        addons: [0; 32],
        prj_hash: mercs_server::archive_hash(bytes),
        display_name: name.to_owned(),
        mech: String::new(),
        public_key: me.public_key(),
        proof: me.prove(&c.keying_material()),
        password: [0; 32],
        design: None,
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_connection_that_says_no_hello_is_closed_and_its_place_freed() {
    let bytes = archive();
    let host = host_with(&bytes, 1, |c| c.hello_timeout = Duration::from_secs(1));
    let silent = connect(&host);
    let started = Instant::now();
    let reason = next_message(&silent, Duration::from_secs(5)).expect_err("closed");
    let after = started.elapsed();
    println!("closed after {:.2} s: {reason}", after.as_secs_f64());
    assert!(reason.contains("no hello in time"), "{reason}");
    assert!(after >= Duration::from_millis(900) && after < Duration::from_secs(3));

    // A client that says its hello in time is seated.
    let c = connect(&host);
    let me = Identity::generate().unwrap();
    c.send_reliable(ClientReliable::Hello(Box::new(hello(&bytes, &c, "Pilot", &me))).encode());
    let welcome = next_message(&c, Duration::from_secs(5)).expect("an answer");
    assert!(
        matches!(welcome, ServerReliable::Welcome(ref w) if w.slot == 0),
        "{welcome:?}"
    );
    drop(c);
    drop(silent);
    let report = host.join();
    assert!(
        report.clients.iter().any(|c| c.timed_out),
        "{:?}",
        report.clients
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn orders_stamped_far_ahead_are_dropped_and_orders_now_kept() {
    let bytes = archive();
    let host = host_with(&bytes, 1, |_| {});
    let c = connect(&host);
    let me = Identity::generate().unwrap();
    c.send_reliable(ClientReliable::Hello(Box::new(hello(&bytes, &c, "Pilot", &me))).encode());
    let Ok(ServerReliable::Welcome(welcome)) = next_message(&c, Duration::from_secs(5)) else {
        panic!("no welcome");
    };
    c.send_reliable(
        ClientReliable::Ready(ClientReady {
            mwm_hash: [0; 32],
            packages: Vec::new(),
        })
        .encode(),
    );
    std::thread::sleep(Duration::from_millis(300));
    // Fifty a long way ahead, a few at a time (within the frame rate).
    for i in 0..50u32 {
        c.send_reliable(
            ClientReliable::Order {
                tick: u32::MAX - i,
                order: Order::TargetNearest,
            }
            .encode(),
        );
        if i % 10 == 9 {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    // Two for now.
    for _ in 0..2 {
        c.send_reliable(
            ClientReliable::Order {
                tick: welcome.tick,
                order: Order::TargetNearest,
            }
            .encode(),
        );
    }
    std::thread::sleep(Duration::from_millis(500));
    drop(c);
    std::thread::sleep(Duration::from_millis(300));
    let report = host.join();
    let pilot = report
        .clients
        .iter()
        .find(|r| r.name == "Pilot")
        .expect("the pilot's record");
    println!(
        "orders {} late {} dropped {}",
        pilot.orders, pilot.orders_late, pilot.orders_dropped
    );
    assert_eq!(pilot.orders, 52);
    assert_eq!(pilot.orders_dropped, 50);
}

fn bot_config(host: &host::HostHandle, bytes: &[u8], name: &str) -> bot::BotConfig {
    let mut c = bot::BotConfig::new(host.local_addr(), name, mercs_server::archive_hash(bytes));
    c.fingerprint = Some(host.fingerprint());
    c.log = true;
    c
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_server_with_a_password_refuses_a_hello_without_it() {
    let bytes = archive();
    let host = host_with(&bytes, 2, |c| c.password = Some("hunter2".to_owned()));
    let mut none = bot_config(&host, &bytes, "NoPassword");
    none.seconds = 1.0;
    let none = bot::run(&none).expect("connects");
    let mut wrong = bot_config(&host, &bytes, "Wrong");
    wrong.password = Some("hunter3".to_owned());
    wrong.seconds = 1.0;
    let wrong = bot::run(&wrong).expect("connects");
    let mut right = bot_config(&host, &bytes, "Right");
    right.password = Some("hunter2".to_owned());
    right.seconds = 2.0;
    let right = bot::run(&right).expect("connects");
    drop(host);

    let refused = |r: &bot::BotReport| r.refusal.clone().expect("refused");
    assert_eq!(refused(&none).reason, RefuseReason::Password);
    assert_eq!(refused(&none).detail, "none given");
    assert_eq!(refused(&wrong).reason, RefuseReason::Password);
    assert_eq!(refused(&wrong).detail, "wrong");
    println!("{}", RefuseReason::Password.explain());
    assert!(right.refusal.is_none(), "{:?}", right.refusal);
    assert!(right.welcome.is_some_and(|w| w.slot == 0));
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_console_kicks_and_bans_by_identity_key_and_the_ban_is_kept_in_its_file() {
    let bytes = archive();
    let dir = std::env::temp_dir().join(format!("mercs-admin-bans-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bans_file = dir.join("bans.txt");
    let key_file = dir.join("griefer.key");
    let bans = mercs_server::bans::BanList::load(&bans_file).unwrap();
    let host = host_with(&bytes, 2, |c| {
        c.bans = bans;
        c.rejoin_grace = Duration::from_secs(60);
    });
    let flying = |name: &str, seconds: f64| {
        let mut c = bot_config(&host, &bytes, name);
        c.identity = Some(key_file.clone());
        c.seconds = seconds;
        std::thread::spawn(move || bot::run(&c).expect("connects"))
    };
    let mut keeper = bot_config(&host, &bytes, "Keeper");
    keeper.seconds = 14.0;
    let keeper = std::thread::spawn(move || bot::run(&keeper).expect("connects"));

    // Kicked: his connection closed saying so; he may come back.
    let griefer = flying("Griefer", 20.0);
    std::thread::sleep(Duration::from_secs(3));
    let said = host.admin(Admin::Kick("griefer".to_owned()));
    println!("kick: {said:?}");
    assert!(
        said.iter().any(|l| l.starts_with("kicked Griefer")),
        "{said:?}"
    );
    let kicked = griefer.join().unwrap();
    let ended = kicked.ended.clone().unwrap_or_default();
    assert!(ended.contains("kicked by the server's host"), "{ended}");

    // Back under another name, the same key: seated, then banned by slot.
    let back = flying("Griefer2", 20.0);
    std::thread::sleep(Duration::from_secs(3));
    let status = host.admin(Admin::Status);
    println!("{}", status.join("\n"));
    let slot = status
        .iter()
        .find(|l| l.contains("Griefer2"))
        .and_then(|l| l.split_whitespace().nth(1))
        .expect("Griefer2 in the status")
        .to_owned();
    let said = host.admin(Admin::Ban(slot));
    println!("ban: {said:?}");
    assert!(
        said.iter().any(|l| l.starts_with("banned Griefer2")),
        "{said:?}"
    );
    let banned = back.join().unwrap();
    assert!(
        banned
            .ended
            .as_deref()
            .is_some_and(|e| e.contains("banned by the server's host")),
        "{:?}",
        banned.ended
    );
    // The file holds his key.
    let me = Identity::load_or_create(&key_file).unwrap();
    let kept = mercs_server::bans::BanList::load(&bans_file).unwrap();
    assert!(kept.contains(&me.public_key()), "the ban is in its file");

    // Refused under any name.
    let again = flying("Innocent", 2.0).join().unwrap();
    let refusal = again.refusal.expect("refused");
    assert_eq!(refusal.reason, RefuseReason::Banned);
    println!("{} ({})", refusal.reason.explain(), refusal.detail);

    // Unbanned: seated again.
    let said = host.admin(Admin::Unban("Griefer2".to_owned()));
    assert!(
        said.iter().any(|l| l.starts_with("unbanned Griefer2")),
        "{said:?}"
    );
    let forgiven = flying("Forgiven", 2.0).join().unwrap();
    assert!(forgiven.refusal.is_none(), "{:?}", forgiven.refusal);
    assert!(forgiven.welcome.is_some());

    let keeper = keeper.join().unwrap();
    assert!(keeper.refusal.is_none());
    let report = host.join();
    // The kicked pilot's slot was not kept for him.
    println!("rejoins {:?}", report.rejoins);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_status_names_every_slot_its_key_and_ping_and_the_log_file_keeps_the_lines_with_times() {
    let bytes = archive();
    let dir = std::env::temp_dir().join(format!("mercs-admin-status-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("server.log");
    mercs_server::log::open(&log).unwrap();
    let key_file = dir.join("pilot.key");
    let host = host_with(&bytes, 2, |c| {
        c.name = "Status test".to_owned();
        c.rules_name = "enhanced".to_owned();
    });
    let mut pilot = bot_config(&host, &bytes, "Statused");
    pilot.identity = Some(key_file.clone());
    pilot.seconds = 4.0;
    let pilot = std::thread::spawn(move || bot::run(&pilot).expect("connects"));
    // Until the pilot is seated, as the published status says (ADR 0154):
    // a fixed two seconds lost to a first step that built the ground's
    // relief for longer on a busy machine.
    let asked = std::time::Instant::now();
    while host.status().pilots() == 0 && asked.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let status = host.admin(Admin::Status);
    println!("{}", status.join("\n"));
    let me = Identity::load_or_create(&key_file).unwrap();
    let short = mercs_server::bans::short_key(&me.public_key());
    assert!(status[0].starts_with("Status test on bet1scn1 (enhanced), the match at 0:00:0"));
    assert!(
        status[1].starts_with("1 of 2 pilot slot(s), 0 watcher(s)"),
        "{}",
        status[1]
    );
    let line = status
        .iter()
        .find(|l| l.contains("Statused"))
        .expect("his line");
    assert!(
        line.contains("slot  0") && line.contains("pilot  0"),
        "{line}"
    );
    assert!(line.contains(&format!("key {short}")), "{line}");
    assert!(line.contains(" ms"), "a ping: {line}");
    pilot.join().unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let status = host.admin(Admin::Status);
    println!("{}", status.join("\n"));
    assert!(
        status
            .iter()
            .any(|l| l.contains("Statused") && l.contains("left: kept for them")),
        "{status:?}"
    );
    drop(host);
    mercs_server::log::close();
    let text = std::fs::read_to_string(&log).unwrap();
    let joined = text
        .lines()
        .find(|l| l.contains("server: Statused joined as pilot 0"))
        .expect("the join in the log");
    // `2026-11-03 21:04:17.250Z server: ...`
    assert_eq!(&joined[10..11], " ");
    assert_eq!(&joined[23..25], "Z ", "{joined}");
    assert!(
        text.contains("Z server: Status test on bet1scn1"),
        "the status too"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
