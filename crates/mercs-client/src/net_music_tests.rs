//! **The mission's music in a net game**, on the loopback with no window
//! and no sound device: a co-op guest, the commander in his own match, a
//! guest who comes back, and a pilot on a server's net game, each through
//! the client's own join, build and frame. Needs the archive.

use super::*;
use crate::audio::SoundHost;
use crate::music::mission::{MissionMusic, Source, State};
use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::ruleset::{MusicLoop, Ruleset, Soundtrack};
use mercs_net::identity::Identity;
use mercs_net::msg::HandshakeTerms;
use mercs_server::bot::{self, BotConfig};
use mercs_server::host::{self, CoopMatch, HostConfig, HostHandle};
use mercs_session::net_game::MatchSettings;
use std::path::PathBuf;
use std::sync::Arc;

const SCENE: &str = "bet1scn1";
const HIS_OWN: OwnMusic = (Soundtrack::Remade, MusicLoop::Seamless);

fn archive() -> (Vec<u8>, String) {
    assert!(
        std::env::var_os("MERCS_NET_IDENTITY").is_some(),
        "MERCS_NET_IDENTITY names the run's own identity file"
    );
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    (std::fs::read(&path).expect("the archive"), path)
}

fn seat(bytes: &[u8], identity: i32, configuration: &str, name: &str) -> LanceSlot {
    let config = mercs_assets::mission_runtime::authored_config(bytes, configuration)
        .expect("the configuration is in the archive");
    LanceSlot {
        mech: Mech {
            damaged_parts: Default::default(),
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            identity: Some(identity),
            chassis_key: configuration[..3].to_owned(),
            designation: configuration.to_owned(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: Some(identity),
            pending_change: false,
            lab_committed: false,
            config,
        },
        person: Some(identity),
        person_name: name.to_owned(),
        attributes: [1, 500, 300, 400, 1, 0, 0, 0],
        livery: None,
    }
}

fn terms(bytes: &[u8]) -> HandshakeTerms {
    HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    }
}

/// A co-op match on the loopback, the commander's and one guest's: the
/// commander's career plays the disc's originals with their gap.
fn coop(bytes: &[u8], keys: Vec<[u8; 32]>) -> HostHandle {
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.presentation.soundtrack = Soundtrack::Originals;
    ruleset.presentation.music_loop = MusicLoop::Disc;
    let settings = MatchSettings::new(Launch {
        generated: None,
        crest: None,
        scene: SCENE.to_owned(),
        player: seat(bytes, 0, "tbr00std", "Commander"),
        lance: vec![seat(bytes, 1, "cat00std", "Natasha")],
        aerotech: None,
        star_index: 0,
        ruleset,
    })
    .with_coop_people(vec![0]);
    let (assembled, seating) =
        mercs_session::coop::assemble_coop(bytes, &settings, &settings.coop_people)
            .expect("the co-op mission assembles");
    let mut config = HostConfig::new(([127, 0, 0, 1], 0).into(), terms(bytes));
    config.map = SCENE.to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.watchers = 0;
    config.coop = Some(CoopMatch {
        keys,
        order_slots: seating.slots.iter().map(|&(p, slot)| (slot, p)).collect(),
    });
    host::start(config, assembled.session).expect("the host starts")
}

/// How long a server's match lasts here: past a client's build and its
/// first seconds.
const MATCH: Duration = Duration::from_secs(30);

/// A server's net game, one pilot's seat.
fn server(bytes: &[u8]) -> HostHandle {
    let settings = mercs_server::match_settings(bytes, SCENE, "cat00std", Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let session = mercs_session::net_game::assemble_pilots(bytes, &settings, 1)
        .expect("the match assembles")
        .session;
    let mut config = HostConfig::new(([127, 0, 0, 1], 0).into(), terms(bytes));
    config.map = SCENE.to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.watchers = 0;
    config.end_after = Some(MATCH);
    host::start(config, session).expect("the host starts")
}

/// The other person of the match, a headless pilot with his own key.
fn other(host: &HostHandle, bytes: &Arc<Vec<u8>>, name: &str, key: &Path) {
    let mut c = BotConfig::new(host.local_addr(), name, mercs_server::archive_hash(bytes));
    c.fingerprint = Some(host.fingerprint());
    c.identity = Some(key.to_path_buf());
    c.predict = Some(bytes.clone());
    c.seconds = 600.0;
    let _ = std::thread::spawn(move || bot::run(&c));
}

/// This client joined to `host` and in its cockpit, by the net game's own
/// path less its window.
fn seated(host: &HostHandle, bytes: &[u8], path: &str, music: OwnMusic) -> crate::App {
    let hex: String = host
        .fingerprint()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let arguments = [
        "--connect".to_owned(),
        host.local_addr().to_string(),
        "--fingerprint".to_owned(),
        hex,
        "--name".to_owned(),
        "Tester".to_owned(),
    ];
    let offer = match net_args(&arguments)
        .map_err(Notice::from)
        .and_then(|mut args| {
            args.music = Some(music);
            seat_or_offer(bytes, args, false)
        }) {
        Ok(Some(offer)) => offer,
        Ok(None) => panic!("no seat"),
        Err(notice) => panic!("{}", notice.console()),
    };
    let client = build_match(bytes, path, offer, SoundHost::null(bytes))
        .unwrap_or_else(|notice| panic!("{}", notice.console()));
    let mut app = crate::App::new(client, None, None);
    app.music = MissionMusic::deviceless(app.client.music_plan.clone());
    app
}

/// Frames as the window's loop turns them, for `seconds`, the music and the
/// sound tasks after each as the frame has them.
fn turn(app: &mut crate::App, seconds: f64) {
    let until = Instant::now() + Duration::from_secs_f64(seconds);
    while Instant::now() < until {
        let _ = frame(app, ActionState::default());
        let (live, held) = app.music_cue(false);
        app.music.update(live, held, 0.016);
        app.client.hear_sound_tasks(app.view, false);
        std::thread::sleep(Duration::from_millis(16));
    }
}

/// **The mission's sound tasks run on the copy too**: heard from beside the
/// helicopter that carries bet1scn1's one.
fn helicopter(who: &str, app: &mut crate::App) {
    let client = &mut app.client;
    // The archive's own sound, whose passes the tasks count.
    client.sound.set_library(None);
    let at = client.sim.runtime.ai.iter().find(|a| a.actor_index == 1);
    let at = at.expect("the helicopter on the copy").mech.position;
    let listener = crate::sound_tasks::Listener {
        position: at,
        heading_degrees: 0.0,
    };
    for _ in 0..3 {
        client
            .sound_tasks
            .update(&mut client.sound, &client.sim.runtime, listener, false);
    }
    println!(
        "music test: {who}: beside the helicopter at {at:?}: {}",
        client.sound_tasks.census()
    );
    assert!(client.sound_tasks.census().contains("helicptr 3"), "{who}");
}

fn heard(who: &str, app: &crate::App) {
    println!(
        "music test: {who}: {:?}, {} frames queued; {}",
        app.music.state(),
        app.music.queued(),
        app.client.sound_tasks.census()
    );
}

/// A pilot hears his mission's track once his ticks run, whoever hosts it,
/// by his own choice of recording and loop.
fn plays(who: &str, app: &mut crate::App) {
    assert_eq!(
        app.music.state(),
        State::Waiting,
        "{who}: not before go-live"
    );
    turn(app, 6.0);
    heard(who, app);
    helicopter(who, app);
    let net = app.client.net.as_ref().expect("a net game");
    assert!(net.first_stamped_at.is_some(), "{who}: his ticks run");
    assert_eq!(app.music.state(), State::Playing, "{who}: no mission music");
    assert!(app.music.queued() > 0, "{who}: nothing decoded");
    let plan = &app.client.music_plan;
    assert!(
        matches!(plan.source, Source::Remade { .. }),
        "{who}: {plan:?}"
    );
    assert_eq!(
        (plan.soundtrack, plan.music_loop),
        HIS_OWN,
        "{who}: by his own settings"
    );
    // The original never holds the disc in a network game (`0x10047A1D`):
    // the mission goes on under the menu, and the track with it.
    assert_eq!(app.music_cue(true), (true, false), "{who}");
}

fn key_file(name: &str) -> (PathBuf, [u8; 32]) {
    let folder = std::env::temp_dir().join(format!("mercs-net-music-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the keys' folder");
    let path = folder.join(format!("{name}.key"));
    let key = Identity::load_or_create(&path).expect("an identity");
    (path, key.public_key())
}

#[test]
#[ignore = "archive-backed, on the loopback: MERCS_PRJ, a disposable settings directory (APPDATA) and MERCS_NET_IDENTITY; one test at a time"]
fn a_co_op_guest_hears_the_missions_music_and_again_when_he_comes_back() {
    let (bytes, path) = archive();
    let shared = Arc::new(bytes.clone());
    let (file, commander) = key_file("commander");
    let host = coop(&bytes, vec![commander, identity().public_key()]);
    other(&host, &shared, "Commander", &file);
    let mut app = seated(&host, &bytes, &path, HIS_OWN);
    plays("the guest", &mut app);
    app.client.net.as_mut().expect("a net game").leave();
    drop(app);
    let mut app = seated(&host, &bytes, &path, HIS_OWN);
    plays("the guest, back", &mut app);
    app.client.net.as_mut().expect("a net game").leave();
    host.stop();
    let _ = host.join();
}

#[test]
#[ignore = "archive-backed, on the loopback: MERCS_PRJ, a disposable settings directory (APPDATA) and MERCS_NET_IDENTITY; one test at a time"]
fn the_commander_hears_the_missions_music_in_his_own_co_op_match() {
    let (bytes, path) = archive();
    let shared = Arc::new(bytes.clone());
    let (file, guest) = key_file("guest");
    let host = coop(&bytes, vec![identity().public_key(), guest]);
    other(&host, &shared, "Natasha", &file);
    let mut app = seated(&host, &bytes, &path, HIS_OWN);
    plays("the commander", &mut app);
    app.client.net.as_mut().expect("a net game").leave();
    host.stop();
    let _ = host.join();
}

#[test]
#[ignore = "archive-backed, on the loopback: MERCS_PRJ, a disposable settings directory (APPDATA) and MERCS_NET_IDENTITY; one test at a time"]
fn a_pilot_on_a_servers_net_game_hears_the_missions_music() {
    let (bytes, path) = archive();
    let host = server(&bytes);
    let mut app = seated(&host, &bytes, &path, HIS_OWN);
    plays("a server's pilot", &mut app);
    // The match ends: the track goes on under its last lines.
    let until = Instant::now() + MATCH + Duration::from_secs(10);
    let over = |app: &crate::App| app.client.net.as_ref().is_some_and(|n| n.ended.is_some());
    while !over(&app) && Instant::now() < until {
        turn(&mut app, 0.1);
    }
    assert!(over(&app), "the match's end is told");
    turn(&mut app, 0.5);
    assert_eq!(app.music.state(), State::Playing, "through the ending");
    app.client.net.as_mut().expect("a net game").leave();
    host.stop();
    let _ = host.join();
}
