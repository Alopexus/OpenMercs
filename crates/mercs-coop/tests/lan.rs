//! **A co-op lobby on the LAN list** (ADR 0299): a lobby hosted on the
//! loopback answers the LAN search with its own reply (the client's host
//! starts the same responder over [`CoopLobby::lan_info`]); a browser finds
//! it, told from a game, its pilots of four and its lock; the co-op join at
//! the address the row names, with the row's certificate pinned, reaches the
//! lobby's gates (a wrong password refused, the right one past it: the shell
//! holds no career, so the lobby then answers `NotAdmitted`); and a lobby
//! that stops answering leaves the list. Everything on the loopback.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_coop::lobby::{CoopLobby, LobbyConfig};
use mercs_coop::remote::{CoopRemote, RemoteConfig, Standing};
use mercs_net::coop::CoopRefusal;
use mercs_net::discovery::{BrowserOptions, LanBrowser, LanResponder, ResponderOptions};
use mercs_net::msg::HandshakeTerms;
use mercs_net::transport::TransportOptions;
use mercs_shell::Shell;
use mercs_shell::saves::SaveStore;

const SCRATCH: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/coop-lan");

fn join(
    lobby: &mut CoopLobby,
    shell: &mut Shell,
    at: SocketAddr,
    fingerprint: [u8; 32],
    password: &str,
    dir: &std::path::Path,
) -> Standing {
    let config = RemoteConfig {
        lobby: at,
        fingerprint: Some(fingerprint),
        name: "Guest".into(),
        identity: dir.join(format!("guest-{password}.key")),
        prj_hash: [7; 32],
        build: "test build".into(),
        password: Some(password.to_owned()),
    };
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
fn a_lobby_answers_the_lan_search_and_is_joined_at_the_address_its_row_names() {
    let dir = std::path::Path::new(SCRATCH).join(format!("coop-lan-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut shell = Shell::new(SaveStore::new(dir.join("saves")));
    let mut lobby = CoopLobby::start(LobbyConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        match_bind: "127.0.0.1:0".parse().unwrap(),
        terms: HandshakeTerms {
            build: "test build".into(),
            prj_hash: [7; 32],
            mwm_hash: [0; 32],
            packages: Vec::new(),
        },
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
    let info = lobby.lan_info(&shell);
    let said = info.lobby.clone().expect("a lobby's reply");
    assert!(said.locked && !said.in_flight, "{said:?}");
    assert_eq!((info.players, info.slots), (1, 4));
    assert_eq!(info.rules, "Enhanced");
    assert_eq!(info.build, "test build");
    assert_eq!(info.game_port, lobby.local_addr().port());
    assert_eq!(info.fingerprint, lobby.fingerprint());

    let responder = LanResponder::start(
        ResponderOptions {
            port: 0,
            ipv4: Ipv4Addr::LOCALHOST,
            ipv6: false,
            ipv6_addr: Ipv6Addr::LOCALHOST,
            answer_anyone: false,
        },
        info,
    )
    .unwrap();
    let mut browser = LanBrowser::new(BrowserOptions {
        targets: vec![SocketAddr::new(
            Ipv4Addr::LOCALHOST.into(),
            responder.port(),
        )],
        refresh: Duration::from_millis(100),
        expire: Duration::from_millis(500),
    })
    .unwrap();
    let look = |browser: &mut LanBrowser, ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            browser.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(5));
        }
        browser.servers()
    };
    let found = look(&mut browser, 400);
    assert_eq!(found.len(), 1, "{:?}", browser.stats());
    let row = &found[0];
    assert!(row.is_lobby());
    assert_eq!(row.lobby_address(), lobby.local_addr());

    // The co-op join at the row's address, its certificate pinned.
    for (password, refusal) in [
        ("wrong", CoopRefusal::Password),
        ("let me in", CoopRefusal::NotAdmitted),
    ] {
        let standing = join(
            &mut lobby,
            &mut shell,
            row.lobby_address(),
            row.info.fingerprint,
            password,
            &dir,
        );
        let reached = match &standing {
            Standing::Refused(r) => *r == refusal,
            Standing::Lost(why) => why.contains(refusal.message()),
            _ => false,
        };
        assert!(reached, "{password}: {standing:?}");
    }

    // The lobby closes: no answer, and it leaves the list.
    drop(responder);
    drop(lobby);
    assert!(look(&mut browser, 800).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
