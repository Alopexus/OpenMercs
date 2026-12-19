//! **A server collides with the remade sheets of the folder named at its
//! start, and with the archive's when none is named** (ADR 0251; the
//! owner's answer to checklist 4's D15, option (b): "Agree with
//! recommendation", BAS1 to BAS3 first).
//!
//! BAS1 to BAS3 place sig2scn1's own canyon walls (`TL1SIGCB` to `CF` and
//! `CH`) at sig2's own places, so sig2's accepted packages pair with them
//! by `POLY` and geometry key.
//!
//! Archive tests: `MERCS_PRJ` names the archive, the MercNet maps beside
//! it, `MERCS_TEST_SHEETS` the folder of sig2's accepted packages (the ones
//! the launcher flies sig2scn1 with) and `MERCS_TEST_SHEETS_EARLIER` the
//! folder of sig2's earlier take.
//! `MERCS_SERVER_PACKAGES` must be unset.
//!
//! ```text
//! cargo test --release -p mercs-server --test mercnet_sheets -- --ignored --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_server::launch;
use mercs_server::world_view::WorldView;
use mercs_session::assembly::Assembled;
use mercs_session::net_game::MatchSettings;

/// sig2's accepted packages, as the launcher flies sig2scn1.
fn sig2_packages() -> String {
    std::env::var("MERCS_TEST_SHEETS").expect("MERCS_TEST_SHEETS names sig2's accepted packages")
}

/// **sig2's earlier take** (October's): the same sheets by `POLY` and
/// geometry key, made with other triangles and no seat.
fn sig2_earlier() -> String {
    std::env::var("MERCS_TEST_SHEETS_EARLIER")
        .expect("MERCS_TEST_SHEETS_EARLIER names sig2's earlier packages")
}

fn archive() -> (String, Vec<u8>) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive");
    (path, bytes)
}

/// The match on MercNet map `id` for four pilots under `ruleset`, as
/// `mercs-server --map <id> --rules <...>` assembles it, before its
/// packages.
fn assemble(path: &str, bytes: &[u8], id: &str, ruleset: Ruleset) -> (MatchSettings, Assembled) {
    let (map, _) = mercs_server::find_map(std::path::Path::new(path), id).expect("the map");
    let settings = mercs_server::match_settings(bytes, &map.scene(), "cat00std", ruleset)
        .expect("the configuration");
    let seats =
        mercs_server::map_seats(bytes, &map, 4, &["cat00std".to_owned()]).expect("the seats");
    let built = mercs_session::net_game::assemble_map(bytes, &settings, &map, &seats)
        .expect("the match assembles");
    (settings, built)
}

/// The scenery's triangles and targets, bit for bit.
fn collision(built: &Assembled) -> (usize, Vec<[u32; 9]>) {
    let runtime = &built.session.runtime;
    let triangles = runtime
        .scenery_polygons
        .iter()
        .map(|t| {
            let c = [t[0], t[1], t[2]].map(|v| [v.x, v.y, v.z]);
            let mut out = [0u32; 9];
            for (o, v) in out.iter_mut().zip(c.iter().flatten()) {
                *o = v.to_bits();
            }
            out
        })
        .collect();
    (runtime.scenery.len(), triangles)
}

/// Pilot 0 powered up, then put at `at`, standing.
fn stand(built: &mut Assembled, at: mercs_sim::movement::Vector3) -> WorldView {
    let mut world = WorldView::default();
    let pilots = built.session.runtime.pilots.len();
    let idle = vec![ActionState::default(); pilots];
    for _ in 0..2_000 {
        if built.session.runtime.pilots[0].mech.power.state == mercs_sim::movement::power::RUNNING {
            break;
        }
        let _ = world.step(&mut built.session, &idle);
    }
    let runtime = &mut built.session.runtime;
    {
        let m = &mut runtime.pilots[0].mech;
        m.position = at;
        m.integrated_position = at;
        runtime.pilots[0].previous_position = at;
    }
    let index = runtime.pilots[0].actor_index.expect("a placed pilot");
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = at.x;
        placement.y = at.y;
        placement.z = at.z;
    }
    if let Some(handle) = runtime.actor_handles[index] {
        runtime.world.set_position(handle, at);
    }
    world
}

/// **BAS1 to BAS3: no folder, the archive's sheets; sig2's folder, its six
/// walls, and a Mech stands on the package's triangles.** With no
/// `--packages` the welcome names nothing and the match's collision is the
/// assembly's to the bit. With sig2's folder each map installs `TL1SIGCB`
/// to `CF` and `CH`, the welcome names those six, and the collision differs;
/// at a probe point on the walls' tableland where the package's surface
/// lies more than a metre from the archive's, pilot 0 stood on the
/// package's surface is still on it after two seconds. Under Classic's
/// rules the same folder installs nothing.
#[test]
#[ignore = "needs an original MW2.PRJ, its MercNet maps and sig2's packages; set MERCS_PRJ and MERCS_TEST_SHEETS"]
fn bas1_to_bas3_collide_with_sig2s_packages_and_with_the_archives_without_a_folder() {
    let (path, bytes) = archive();
    // The server suite's runner sets only `MERCS_PRJ`, so the share's
    // folder by default.
    let folder = sig2_packages();
    assert!(
        std::env::var(launch::PACKAGES_ENV).is_err(),
        "{} must be unset for the no-folder half",
        launch::PACKAGES_ENV
    );
    let none = launch::options(Vec::<String>::new()).unwrap();
    let named = launch::options(["--packages".to_owned(), folder.clone()]).unwrap();
    let (sheets, _) =
        mercs_session::sheet_package::read_sheets(&[std::path::PathBuf::from(&folder)]);
    for id in ["BAS1", "BAS2", "BAS3"] {
        let (settings, mut plain) = assemble(&path, &bytes, id, Ruleset::ENHANCED);
        let before = collision(&plain);
        let welcome = launch::install_packages(&none, &bytes, &settings, &mut plain).unwrap();
        assert!(welcome.is_empty(), "{id}: {welcome:?}");
        assert!(
            collision(&plain) == before,
            "{id}: no folder moved the collision"
        );

        let (settings, mut remade) = assemble(&path, &bytes, id, Ruleset::ENHANCED);
        let welcome = launch::install_packages(&named, &bytes, &settings, &mut remade).unwrap();
        let mut polys: Vec<&str> = welcome.iter().map(|p| &p.name[..8]).collect();
        polys.sort_unstable();
        assert_eq!(
            polys,
            [
                "TL1SIGCB", "TL1SIGCC", "TL1SIGCD", "TL1SIGCE", "TL1SIGCF", "TL1SIGCH"
            ],
            "{id}"
        );
        assert!(
            collision(&remade) != before,
            "{id}: the packages moved nothing"
        );

        // A probe on the walls: a remade triangle's middle, flat round
        // about, more than a metre off the archive's surface there.
        let placement =
            mercs_app::sheet_collision::place(&bytes, &plain.closure, &plain.world, &sheets);
        let support = |built: &Assembled, x: f32, z: f32, y: f32| {
            built.session.runtime.support.height_at(x, z, y)
        };
        let probe = placement
            .placed
            .iter()
            .flat_map(|p| p.triangles.iter().step_by(97))
            .find_map(|t| {
                let (x, y, z) = (
                    (t[0].x + t[1].x + t[2].x) / 3.0,
                    (t[0].y + t[1].y + t[2].y) / 3.0,
                    (t[0].z + t[1].z + t[2].z) / 3.0,
                );
                let r = support(&remade, x, z, y + 50.0);
                let a = support(&plain, x, z, y + 50.0);
                let flat = [(200.0, 0.0), (-200.0, 0.0), (0.0, 200.0), (0.0, -200.0)]
                    .iter()
                    .all(|(dx, dz)| (support(&remade, x + dx, z + dz, r + 50.0) - r).abs() < 30.0);
                ((r - y).abs() < 5.0 && (r - a).abs() > 100.0 && flat).then_some((x, z, r, a))
            })
            .unwrap_or_else(|| panic!("{id}: no probe point"));
        let (x, z, r, a) = probe;
        let mut world = stand(&mut remade, mercs_sim::movement::Vector3 { x, y: r, z });
        let idle = vec![ActionState::default(); remade.session.runtime.pilots.len()];
        for _ in 0..364 {
            let _ = world.step(&mut remade.session, &idle);
        }
        let y = remade.session.runtime.pilots[0].mech.position.y;
        println!(
            "{id}: {} sheets named; probe ({:.1}, {:.1}) m: package {:.2} m, archive {:.2} m, pilot after 2 s {:.2} m",
            welcome.len(),
            x / 100.0,
            z / 100.0,
            r / 100.0,
            a / 100.0,
            y / 100.0
        );
        assert!(
            (y - r).abs() < 50.0,
            "{id}: the pilot left the package's surface"
        );

        let (settings, mut classic) = assemble(&path, &bytes, id, Ruleset::CLASSIC);
        let welcome = launch::install_packages(&named, &bytes, &settings, &mut classic).unwrap();
        assert!(
            welcome.is_empty(),
            "{id} under Classic's rules: {welcome:?}"
        );
    }
}

/// A server on BAS1 on the loopback, with `--packages <folder>` where one
/// is given.
fn serve(folder: Option<&str>) -> launch::Started {
    let mut argv: Vec<String> = [
        "--map",
        "BAS1",
        "--pilots",
        "4",
        "--bind",
        "127.0.0.1",
        "--port",
        "0",
        "--discovery-port",
        "0",
        "--fresh-cert",
        "--no-bans",
        "--relief-warm",
        "0",
    ]
    .map(str::to_owned)
    .to_vec();
    if let Some(folder) = folder {
        argv.extend(["--packages".to_owned(), folder.to_owned()]);
    }
    launch::start(&launch::options(argv).unwrap()).expect("the server starts")
}

/// A `mercs-bot --predict` joining `server` with `--packages <folder>`
/// where one is given, for two seconds.
fn join(
    server: &launch::Started,
    path: &str,
    bytes: &[u8],
    folder: Option<&str>,
) -> mercs_server::bot::BotReport {
    let mut c = mercs_server::bot::BotConfig::new(
        server.handle.local_addr(),
        "Sheets",
        mercs_server::archive_hash(bytes),
    );
    c.fingerprint = Some(server.handle.fingerprint());
    c.predict = Some(std::sync::Arc::new(bytes.to_vec()));
    c.archive_path = Some(std::path::PathBuf::from(path));
    c.packages = folder.map(std::path::PathBuf::from).into_iter().collect();
    c.seconds = 2.0;
    c.log = true;
    mercs_server::bot::run(&c).expect("the bot runs")
}

/// The match a joining client builds from `welcome` and installs its own
/// `folder`'s sheets in (`launch::join_sheets`, as `mercs-bot --predict`
/// and the windowed client's prediction do), with what it installed.
fn copy_of(
    path: &str,
    bytes: &[u8],
    welcome: &mercs_net::msg::ServerWelcome,
    folder: Option<&str>,
) -> (Assembled, launch::JoinSheets) {
    let settings = MatchSettings::decode(&welcome.launch).expect("the welcome's match");
    let (map, hash) = mercs_server::find_map(std::path::Path::new(path), &welcome.map).unwrap();
    assert_eq!(hash, welcome.mwm_hash);
    let seats = mercs_server::seats_of_welcome(&welcome.seats);
    let mut built = mercs_session::net_game::assemble_map(bytes, &settings, &map, &seats)
        .expect("the copy assembles");
    let roots: Vec<std::path::PathBuf> = folder.map(std::path::PathBuf::from).into_iter().collect();
    let sheets = launch::join_sheets(bytes, &settings, &mut built, &roots, &welcome.packages);
    (built, sheets)
}

/// **A client joins over the loopback with the server's sheets, is refused
/// with another take of them, and installs nothing where the server has no
/// folder** (ADR 0251, the client's half). BAS1, a server and a predicting
/// bot on 127.0.0.1:
///
/// 1. sig2's folder on both: welcomed; the ready names the welcome's six
///    sheets, hash for hash; the client's copy stands at the probe on the
///    walls' tableland (2271.2, -1136.8) m at 188.57 m, the server's own
///    support's height to the bit, where the archive's has no surface.
/// 2. sig2's folder on the server, the earlier take on the client:
///    refused, `RefuseReason::Packages`, naming a sheet of the six.
/// 3. No folder on the server, sig2's on the client: welcomed with an
///    empty list, nothing read or installed, the copy's collision the
///    archive's to the bit.
#[test]
#[ignore = "needs an original MW2.PRJ, its MercNet maps and sig2's two takes; set MERCS_PRJ, MERCS_TEST_SHEETS and MERCS_TEST_SHEETS_EARLIER"]
fn a_client_joins_with_the_servers_sheets_and_is_refused_with_another_take() {
    let (path, bytes) = archive();
    let sig2 = sig2_packages();
    assert!(
        std::env::var(launch::PACKAGES_ENV).is_err(),
        "{} must be unset",
        launch::PACKAGES_ENV
    );
    let (x, z) = (227_120.0_f32, -113_680.0_f32);
    let support = |built: &Assembled| built.session.runtime.support.height_at(x, z, 18_907.0);
    let sorted = |list: &[mercs_net::msg::PackageHash]| {
        let mut v: Vec<(String, [u8; 32])> =
            list.iter().map(|p| (p.name.clone(), p.hash)).collect();
        v.sort();
        v
    };

    // 1. The same sheets on both sides.
    let server = serve(Some(&sig2));
    let bot = join(&server, &path, &bytes, Some(&sig2));
    server.handle.stop();
    let _ = server.handle.join();
    assert!(bot.refusal.is_none(), "refused: {:?}", bot.refusal);
    let welcome = bot.welcome.clone().expect("welcomed");
    assert_eq!(welcome.packages.len(), 6, "{:?}", welcome.packages);
    assert_eq!(sorted(&bot.ready_packages), sorted(&welcome.packages));
    assert!(bot.prediction.is_some(), "the bot predicted");
    let (copy, sheets) = copy_of(&path, &bytes, &welcome, Some(&sig2));
    assert_eq!(sorted(&sheets.ready), sorted(&welcome.packages));
    assert!(sheets.unmatched(&welcome.packages).is_empty());
    let (settings, mut truth) = assemble(&path, &bytes, "BAS1", Ruleset::ENHANCED);
    let plain = support(&truth);
    let named = launch::options(["--packages".to_owned(), sig2.clone()]).unwrap();
    let served = launch::install_packages(&named, &bytes, &settings, &mut truth).unwrap();
    assert_eq!(sorted(&served), sorted(&welcome.packages));
    let (client_y, server_y) = (support(&copy), support(&truth));
    println!(
        "BAS1 probe ({:.1}, {:.1}) m: client's copy {:.2} m, server's {:.2} m, the archive's {:.2} m; {} sheets named",
        x / 100.0,
        z / 100.0,
        client_y / 100.0,
        server_y / 100.0,
        plain / 100.0,
        welcome.packages.len()
    );
    assert_eq!(client_y.to_bits(), server_y.to_bits());
    assert!((client_y - 18_857.0).abs() < 50.0, "{client_y}");
    assert!((client_y - plain).abs() > 10_000.0, "{plain}");

    // 2. Another take of the same sheets on the client.
    let server = serve(Some(&sig2));
    let earlier = sig2_earlier();
    let bot = join(&server, &path, &bytes, Some(earlier.as_str()));
    server.handle.stop();
    let _ = server.handle.join();
    let refusal = bot.refusal.as_ref().expect("refused");
    assert_eq!(refusal.reason, mercs_net::msg::RefuseReason::Packages);
    assert!(refusal.detail.starts_with("TL1SIGC"), "{refusal:?}");
    let welcome = bot.welcome.clone().expect("welcomed before the ready");
    println!(
        "another take: refused ({:?}, {}); the ready named {} sheets, none the server's",
        refusal.reason,
        refusal.detail,
        bot.ready_packages.len()
    );
    assert!(
        bot.ready_packages
            .iter()
            .all(|p| !welcome.packages.contains(p))
    );

    // 3. No folder on the server.
    let server = serve(None);
    let bot = join(&server, &path, &bytes, Some(&sig2));
    server.handle.stop();
    let _ = server.handle.join();
    assert!(bot.refusal.is_none(), "refused: {:?}", bot.refusal);
    let welcome = bot.welcome.clone().expect("welcomed");
    assert!(welcome.packages.is_empty(), "{:?}", welcome.packages);
    assert!(bot.ready_packages.is_empty());
    let (copy, sheets) = copy_of(&path, &bytes, &welcome, Some(&sig2));
    assert!(sheets.done.records.is_empty() && sheets.roots.is_empty());
    let (_, archive_only) = assemble(&path, &bytes, "BAS1", Ruleset::ENHANCED);
    assert!(
        collision(&copy) == collision(&archive_only),
        "no folder on the server moved the client's collision"
    );
}
