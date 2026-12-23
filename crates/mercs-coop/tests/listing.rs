//! **A co-op lobby on the master's list** (ADR 0222, go-live plan section 9):
//! a lobby hosted on the loopback lists itself with a stand-in master (the
//! `coop` mode, its pilots, its preset, its lock), a second client reads the
//! list and finds it, a join with the wrong password and with none is
//! refused by the lobby, a join with the right one gets past the gate, and
//! closing the lobby takes it off the list. No archive is needed (the shell
//! holds no career, so the lobby answers a join that got past the password
//! with `NotAdmitted`: the password gate is what this proves).

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mercs_coop::lobby::{CoopLobby, LobbyConfig};
use mercs_coop::remote::{CoopRemote, RemoteConfig, Standing};
use mercs_master::stand_in::{Answer, Seen, StandIn};
use mercs_master::{ListQuery, Master};
use mercs_net::coop::CoopRefusal;
use mercs_net::msg::HandshakeTerms;
use mercs_net::transport::TransportOptions;
use mercs_server::listing::{self, Hooks, ListingConfig, ListingNow};
use mercs_server::nat::NatConfig;
use mercs_shell::Shell;
use mercs_shell::saves::SaveStore;

const SCRATCH: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/coop-listing");

/// A master that keeps the one registration it is given and lists it, as
/// the Worker does for the fields this test reads.
fn master() -> (StandIn, Arc<Mutex<Option<serde_json::Value>>>) {
    let kept: Arc<Mutex<Option<serde_json::Value>>> = Arc::default();
    let state = kept.clone();
    let stand_in = StandIn::start(move |req: &Seen| {
        let mut kept = state.lock().unwrap();
        match (req.method.as_str(), req.path.as_str()) {
            ("POST", "/v1/servers") => {
                *kept = Some(req.json());
                Answer::json(
                    201,
                    format!(
                        r#"{{"id":"{}","secret":"{}","address":"127.0.0.1","heartbeat_s":1,"expires_in_s":90}}"#,
                        "0123456789abcdef".repeat(2),
                        "11".repeat(32)
                    ),
                )
            }
            ("PUT", _) => Answer::json(200, r#"{"next_heartbeat_s":1,"expires_in_s":90}"#.into()),
            ("DELETE", _) => {
                *kept = None;
                Answer::json(200, r#"{"removed":true}"#.into())
            }
            ("GET", "/v1/servers") => {
                let rows: Vec<serde_json::Value> = kept
                    .iter()
                    .filter(|_| !req.query.contains("mode=") || req.query.contains("mode=coop"))
                    .map(|r| {
                        let mut row = r.clone();
                        let port = r["port"].as_u64().unwrap();
                        row["id"] = "0123456789abcdef".repeat(2).into();
                        row["address"] = "127.0.0.1".into();
                        row["endpoint"] = format!("127.0.0.1:{port}").into();
                        row["locked"] = r.get("locked").cloned().unwrap_or(false.into());
                        row["players"] = r.get("players").cloned().unwrap_or(0.into());
                        row["state"] = r.get("state").cloned().unwrap_or("lobby".into());
                        row["region"] = serde_json::Value::Null;
                        row["listed_s"] = 1.into();
                        row["last_reached_s"] = serde_json::Value::Null;
                        row["unreached"] = false.into();
                        row
                    })
                    .collect();
                Answer::json(
                    200,
                    serde_json::json!({ "generated_at": 1, "servers": rows }).to_string(),
                )
            }
            _ => Answer::error(405, "method_not_allowed"),
        }
    })
    .unwrap();
    (stand_in, kept)
}

fn join(
    lobby: &mut CoopLobby,
    shell: &mut Shell,
    at: SocketAddr,
    fingerprint: [u8; 32],
    password: Option<&str>,
    dir: &std::path::Path,
) -> Standing {
    let config = RemoteConfig {
        lobby: at,
        fingerprint: Some(fingerprint),
        name: "Guest".into(),
        identity: dir.join(format!("guest-{}.key", password.unwrap_or("none"))),
        prj_hash: [7; 32],
        build: "test build".into(),
        password: password.map(str::to_owned),
    };
    // The connect blocks until the handshake completes: the lobby's pump
    // runs beside it.
    let connected = std::thread::spawn(move || CoopRemote::connect(&config));
    let until = Instant::now() + Duration::from_secs(10);
    while !connected.is_finished() && Instant::now() < until {
        lobby.pump(shell);
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut remote = connected.join().unwrap().expect("the lobby answers");
    while Instant::now() < until {
        lobby.pump(shell);
        remote.pump();
        if !matches!(remote.standing(), Standing::Hello) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    remote.standing().clone()
}

#[test]
fn a_locked_lobby_is_listed_found_by_a_second_client_and_joined_only_with_its_password() {
    let dir = std::path::Path::new(SCRATCH).join(format!("coop-listing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut shell = Shell::new(SaveStore::new(dir.join("saves")));
    let terms = HandshakeTerms {
        build: "test build".into(),
        prj_hash: [7; 32],
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let mut lobby = CoopLobby::start(LobbyConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        match_bind: "127.0.0.1:0".parse().unwrap(),
        terms,
        password: Some("let me in".into()),
        commander: [1; 32],
        auto_admit: false,
        archive: Arc::new(Vec::new()),
        transport: TransportOptions::default(),
        log: false,
        strikes: Vec::new(),
        end_after: None,
        enemies_fall: None,
    })
    .unwrap();
    let facts = lobby.listing_facts(&shell);
    assert_eq!(
        (facts.mode, facts.slots, facts.players, facts.locked),
        ("coop", 4, 1, true)
    );

    // The lobby lists itself, as the client's host does.
    let (stand_in, kept) = master();
    let live = Arc::new(Mutex::new(facts));
    let mut config = ListingConfig::new(&stand_in.url(), lobby.fingerprint());
    config.nat = NatConfig::from_option(Some("off"));
    let hooks = Hooks {
        facts: {
            let live = live.clone();
            Box::new(move || Some(live.lock().unwrap().clone()))
        },
        state: Arc::new(Mutex::new(ListingNow::default())),
        side: None,
    };
    let thread = listing::spawn(config, hooks).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while kept.lock().unwrap().is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let registered = kept.lock().unwrap().clone().expect("the lobby registered");
    assert_eq!(registered["mode"], "coop");
    assert_eq!(registered["locked"], true);
    assert_eq!(registered["slots"], 4);
    assert_eq!(registered["players"], 1);
    assert_eq!(registered["rules"], "enhanced");
    assert_eq!(registered["map"], "lobby");
    assert_eq!(
        registered["port"].as_u64(),
        Some(u64::from(lobby.local_addr().port()))
    );

    // A second client reads the list: filtered by kind, the row carries
    // its lock and the certificate to pin.
    let reader = Master::new(&stand_in.url()).unwrap();
    let coop = reader
        .list(&ListQuery {
            mode: Some("coop".into()),
            ..ListQuery::default()
        })
        .unwrap();
    assert_eq!(coop.servers.len(), 1);
    let row = &coop.servers[0];
    assert!(row.locked && row.joinable(), "{row:?}");
    assert_eq!(
        reader
            .list(&ListQuery {
                mode: Some("melee".into()),
                ..ListQuery::default()
            })
            .unwrap()
            .servers
            .len(),
        0,
        "a free-for-all filter does not list a co-op lobby"
    );
    let at = row.socket_addr().expect("an endpoint");
    let fingerprint = row.fingerprint_bytes().expect("a certificate");
    assert_eq!(fingerprint, lobby.fingerprint());

    // The join asks for the password: none and a wrong one are refused by
    // the lobby, the right one gets past the gate.
    for (password, refusal) in [
        (None, CoopRefusal::Password),
        (Some("wrong"), CoopRefusal::Password),
        (Some("let me in"), CoopRefusal::NotAdmitted),
    ] {
        let standing = join(&mut lobby, &mut shell, at, fingerprint, password, &dir);
        // The refusal reaches the player as the lobby's notice or, when the
        // close wins the race, as the close's reason: both say it in words.
        let said = match &standing {
            Standing::Refused(r) => *r == refusal,
            Standing::Lost(why) => why.contains(refusal.message()),
            _ => false,
        };
        assert!(said, "{password:?}: {standing:?}");
    }

    // Closing the lobby takes it off the list.
    thread.finish();
    assert!(kept.lock().unwrap().is_none());
    assert!(
        reader
            .list(&ListQuery::default())
            .unwrap()
            .servers
            .is_empty()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
