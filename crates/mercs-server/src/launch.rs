//! **How a server starts** (ADR 0159): the options a host gives, read from
//! the command line and a config file; the log file; the match assembled
//! from them, the certificate and the bans, and the host started; and what
//! the server says when it ends. The headless `mercs-server` and the
//! client's server window (`mercs-client --server-window`) both start a
//! server through here, so a config file means the same to either.
//!
//! Moved whole from `bin/mercs-server.rs` (round seven); the lines said, in
//! their order, and every error are as they were.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};

use mercs_net::discovery::{DISCOVERY_PORT, GAME_PORT, ResponderOptions};
use mercs_net::identity::{ServerCert, hex};
use mercs_net::msg::{HandshakeTerms, MAX_PLAYERS};
use mercs_net::transport::TransportOptions;

use crate::cli::{self, Args};
use crate::host::{self, HostConfig, HostHandle, HostReport};

/// **The dedicated server's usage line**: every option it takes
/// ([`known_options`] reads them from it).
pub const USAGE: &str = "mercs-server [--prj <MW2.PRJ>] [--scene bet1scn1 | --map FRE2] [--mech cat00std[,tbr00std...]] [--pilots 1|max] [--ai-bots 0 (AI bots seated after the pilots on a free-for-all map, each named Bot 1, Bot 2...; --pilots max then leaves them their starts)] [--relief-warm 2500 (metres, 0: off)] [--warm-threads 2] [--rules enhanced|classic|custom] [--rules-from <career save or ruleset>] [--bot-react pilot|off (RULE 136: off keeps a bot on its target when a pilot hits it, as before; a Custom match)] [--packages <folder>[;<folder>...] (remade terrain sheets the match collides with; else MERCS_SERVER_PACKAGES; none named: the archive's)] [--name OpenMercs] [--bind 0.0.0.0 (every IPv4 address of this machine; 127.0.0.1: this machine alone; :: for IPv6)] [--port 47100] [--discovery-port 47199 (0: off)] [--link <conditioner>] [--seconds 0 (until stopped)] [--snapshot-hz 30] [--watchers 7] [--cert <file> | --fresh-cert] [--rejoin-grace 60] [--rewind-ms 200 (0: off)] [--regeneration] [--team] [--custom-designs] [--no-clan] [--end-after <seconds>] [--password <text>] [--bans <file> | --no-bans] [--config <file>] [--log <file>] [--plain] [--master on|<url> (list it on the master server; on: MERCS_MASTER_URL, else https://master.openmercs.com)] [--stun <host:port>[,...]|off (the router's checks: with --master before it lists, or alone once; stun.cloudflare.com:3478,stun.l.google.com:19302)] [--portmap on|off|never|<router address> (ask the router to forward the game's UDP port by PCP, NAT-PMP or UPnP-IGD, removed at the stop; by default with --master, never for a loopback bind)] [--motion-in-full] [--kill <id>@<seconds>[:head],...] [--weaken <id>@<seconds>,...] [--fell <squad>@<seconds>,...] [--strike <id>@<seconds>:<section 0-7>[:<past the armour>],...] (console: end, quit, status, kick <name|slot|key>, ban <name|slot|key>, unban <name|key>, bans)";

/// Every option [`USAGE`] names: all the command line and a config file
/// may give (an argument it does not name stops the server, ADR 0143).
#[must_use]
pub fn known_options() -> Vec<cli::Opt> {
    cli::options_from_usage(USAGE)
}

/// **The server's options**: `argv` (the words after the program's name),
/// each one of [`known_options`], over `--config`'s file.
pub fn options(argv: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let known = known_options();
    Args::parse_known(argv, &known).and_then(|args| args.with_config(&known))
}

/// **The server's certificate's file by default**: `server.cert` in the
/// settings directory the client keeps its identity in (`%APPDATA%\Mercs`,
/// else `$XDG_DATA_HOME/Mercs`, else `~/.local/share/Mercs`); none when
/// the environment names no such directory.
#[must_use]
pub fn default_cert_file() -> Option<std::path::PathBuf> {
    settings_file("server.cert")
}

/// `name` in the settings directory ([`default_cert_file`]'s).
#[must_use]
pub fn settings_file(name: &str) -> Option<std::path::PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
    };
    let dir = var("APPDATA")
        .or_else(|| var("XDG_DATA_HOME"))
        .or_else(|| var("HOME").map(|home| home.join(".local").join("share")))?;
    Some(dir.join("Mercs").join(name))
}

/// **Before the start**: `--log`'s file opened (an error names it), and,
/// with `--config`, the line saying which options it gave.
pub fn begin(args: &Args) -> Result<(), String> {
    if let Some(file) = args.get("log") {
        crate::log::open(std::path::Path::new(file)).map_err(|e| format!("--log {file}: {e}"))?;
    }
    if let Some(file) = args.get("config") {
        crate::say!(
            "mercs-server: options from {file} under the command line: {}",
            args.names().join(", ")
        );
    }
    Ok(())
}

/// **The address the game listens at**: `--bind`'s, else every IPv4
/// address of this machine ([`crate::addresses::DEFAULT_BIND`], ADR 0291).
/// Read only: nothing is bound here.
pub fn bind_ip(args: &Args) -> Result<IpAddr, String> {
    args.get("bind")
        .map_or(Ok(crate::addresses::DEFAULT_BIND), |words| {
            words
                .parse()
                .map_err(|_| "--bind: an IP address".to_owned())
        })
}

/// **A started server**: its host, and with `--master` its listing on the
/// master's list (ADR 0157), which removes it from the list when dropped,
/// so it is kept as long as the host runs.
pub struct Started {
    pub handle: HostHandle,
    pub listing: Option<crate::listing::ListingThread>,
}

/// **Start the server `args` describe**: the archive read, the match
/// assembled, the ground's relief warmed, the certificate and the bans
/// read, the host started and listening, and with `--master` listed on the
/// master; each step said as it is done. The host runs on its own thread
/// until it is stopped or its match ends.
pub fn start(args: &Args) -> Result<Started, String> {
    let (path, bytes) = cli::archive(args)?;
    let scene = args.get("scene").unwrap_or("bet1scn1");
    let mech = args.get("mech").unwrap_or("cat00std");
    let rules_name = args.get("rules").unwrap_or("enhanced");
    let mut ruleset = match (rules_name, args.get("rules-from")) {
        ("custom", Some(file)) => {
            let bytes = std::fs::read(file).map_err(|e| format!("--rules-from {file}: {e}"))?;
            let ruleset = crate::ruleset_from_bytes(&bytes)
                .map_err(|e| format!("--rules-from {file}: {e}"))?;
            crate::say!(
                "mercs-server: Custom rules from {file} (its rules {:?}, its look {:?})",
                ruleset.rules.preset(),
                ruleset.presentation.preset()
            );
            ruleset
        }
        ("custom", None) => return Err("--rules custom: name its file with --rules-from".into()),
        (_, Some(_)) => return Err("--rules-from: with --rules custom".into()),
        (name, None) => crate::ruleset_named(name)
            .ok_or_else(|| format!("--rules {name}: classic, enhanced or custom"))?,
    };
    if let Some(scale) = mercs_addons::active()?.durability_scale() {
        if !rules_name.eq_ignore_ascii_case("enhanced") {
            return Err("The durability ADDON needs Enhanced as its starting preset. Disable it in ADDONS for Classic or saved rules.".into());
        }
        ruleset.rules.durability_scale = scale;
    }
    // **`RULE` 136's lever** (ADR 0268): whether a bot struck by a pilot turns
    // on him. The launcher strips every `MERCS_` variable from the server's
    // environment, so a match takes it as an argument; against the column it
    // makes the match Custom, as a client's lever makes a flight.
    if let Some(word) = args.get("bot-react") {
        use mercs_campaign::ruleset::BotReact;
        ruleset.rules.bot_react = match word.to_ascii_lowercase().as_str() {
            "off" | "kept" | "keep" | "before" => BotReact::Kept,
            "pilot" | "pilots" | "turn" | "on" => BotReact::Pilot,
            _ => return Err(format!("--bot-react {word}: pilot or off")),
        };
        crate::say!(
            "mercs-server: bot react {:?} (its rules {:?})",
            ruleset.rules.bot_react,
            ruleset.rules.preset()
        );
    }
    let bind_ip = bind_ip(args)?;
    let port: u16 = args.num("port", GAME_PORT)?;
    let discovery_port: u16 = args.num("discovery-port", DISCOVERY_PORT)?;
    let seconds: f64 = args.num("seconds", 0.0)?;
    let link = args
        .get("link")
        .unwrap_or("")
        .parse()
        .map_err(|e| format!("--link: {e:?}"))?;

    let started = Instant::now();
    let mechs: Vec<String> = mech.split(',').map(str::to_owned).collect();
    let map = match args.get("map") {
        Some(id) => Some(crate::find_map_in(std::path::Path::new(&path), id, &bytes)?),
        None => None,
    };
    let scene = map
        .as_ref()
        .map_or_else(|| scene.to_owned(), |(m, _)| m.scene());
    // **The mode** (ADR 0142): a MercNet map's, its limits' first word
    // (`TEAM` on BAS1 to BAS4, `FREE` on the rest), as the shell lists a
    // map under one mode alone; `--team` on a scene of the archive.
    let team_game = match &map {
        Some((m, _)) if m.free_for_all() && args.has("team") => {
            return Err(format!("--team: {} is a free-for-all map", m.id));
        }
        Some((m, _)) => !m.free_for_all(),
        None => args.has("team"),
    };
    // **Mechs alone** (ADR 0298): `--mech` (or the config file's `mech`
    // line) names only Mechs a player may fly. On a MercNet map each seat
    // is judged first, so a bot's seat is named as a bot's; a scene's own
    // seats are not judged: they fly what the scene casts.
    let spawnable = mercs_assets::mission_runtime::spawnable_mechs(&bytes);
    let refuse_listed = || -> Result<(), String> {
        for code in &mechs {
            if let Some(why) = crate::not_a_players_mech(&spawnable, code) {
                return Err(format!(
                    "--mech {}: {why} Offer Mechs alone (--mech).",
                    code.trim()
                ));
            }
        }
        Ok(())
    };
    if map.is_none() {
        refuse_listed()?;
    }
    let settings = crate::match_settings(&bytes, &scene, &mechs[0], ruleset)
        .ok_or_else(|| format!("--mech {}: no such configuration in {path}", mechs[0]))?
        .with_options(mercs_sim::match_options::MatchOptions {
            regeneration: args.has("regeneration"),
            team_game,
            ..Default::default()
        });
    // **AI bots in a match's seats** (ADR 0269; ADR 0113's D11): none by
    // default, so a server started without the option seats as before.
    let ai_bots: usize = args.num("ai-bots", 0)?;
    let mut welcome_seats = Vec::new();
    let (mut assembled, pilots) = match &map {
        Some((map, _)) => {
            let seated = map_seats(&bytes, map, args.get("pilots"), ai_bots, &mechs, team_game)?;
            for (s, seat) in seated.seats.iter().enumerate() {
                let Some(why) = crate::not_a_players_mech(&spawnable, &seat.configuration) else {
                    continue;
                };
                return Err(if s < seated.pilots {
                    format!(
                        "--mech {}: {why} Offer Mechs alone (--mech).",
                        seat.configuration
                    )
                } else {
                    format!(
                        "--ai-bots: {} (seat {s}) would fly {}. {why} Offer Mechs alone (--mech).",
                        seat.label,
                        seat.configuration.to_ascii_uppercase()
                    )
                });
            }
            refuse_listed()?;
            welcome_seats = crate::welcome_seats(&seated.seats);
            let assembled = mercs_session::net_game::assemble_match(
                &bytes,
                &settings,
                map,
                &seated.seats,
                &seated.bots,
            )
            .ok_or_else(|| format!("--map {}: the map did not assemble", map.id))?;
            (assembled, seated.pilots)
        }
        None if ai_bots > 0 => {
            return Err("--ai-bots: on a MercNet map (--map) alone".into());
        }
        None => {
            let pilots = match args.get("pilots").unwrap_or("1") {
                "max" => crate::seats(&bytes, &settings)
                    .ok_or_else(|| format!("--scene {scene}: the mission did not assemble"))?
                    .min(MAX_PLAYERS),
                n => n
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n >= 1)
                    .ok_or_else(|| "--pilots: a count from 1, or max".to_owned())?,
            };
            let assembled = mercs_session::net_game::assemble_pilots(&bytes, &settings, pilots)
                .ok_or_else(|| {
                    format!("--scene {scene}: the mission did not assemble with {pilots} pilot(s)")
                })?;
            (assembled, pilots)
        }
    };
    // **The remade terrain sheets** (ADR 0251): only with a folder named;
    // with none, nothing is read or said and the match is as before.
    let packages = install_packages(args, &bytes, &settings, &mut assembled)?;
    let title = map
        .as_ref()
        .map(|(m, _)| format!("{} ({})", m.display_name().unwrap_or_default(), m.id));
    crate::say!(
        "mercs-server: {}{} assembled in {:.1} s ({mech}, {rules_name}, {pilots} pilot slot(s), regeneration {})",
        assembled.scene,
        title
            .as_ref()
            .map_or_else(String::new, |t| format!(", map {t}")),
        started.elapsed().as_secs_f64(),
        if settings.options.regeneration {
            "on"
        } else {
            "off"
        }
    );
    crate::say!(
        "mercs-server: pilot slots fly {}",
        assembled.report.pilot_chassis.join(", ")
    );
    if ai_bots > 0 {
        let bots: Vec<String> = welcome_seats[pilots..]
            .iter()
            .enumerate()
            .map(|(b, seat)| {
                format!(
                    "{} (seat {}, {})",
                    seat.label,
                    pilots + b,
                    seat.configuration
                )
            })
            .collect();
        crate::say!(
            "mercs-server: {} AI bot(s) seated: {}",
            assembled.session.runtime.bots.len(),
            bots.join(", ")
        );
    }
    crate::say!(
        "mercs-server: {}; the pilots' groups {:?}",
        if team_game {
            "a team game"
        } else {
            "free for all"
        },
        assembled.session.runtime.player_groups()
    );
    // **What each slot flies**, for the Mech a joiner asks for (ADR 0141).
    let slot_mechs = crate::world_view::slot_mechs(&assembled.session, &assembled.report);
    crate::say!(
        "mercs-server: a joiner may ask for {}",
        slot_mechs.join(", ")
    );
    let warm_metres: f32 = args.num("relief-warm", 2_500.0)?;
    if warm_metres > 0.0 {
        let threads: usize = args.num(
            "warm-threads",
            std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).max(1)),
        )?;
        let warm = crate::world_view::warm_relief(&assembled.session, warm_metres * 100.0, threads);
        crate::say!(
            "mercs-server: relief warmed {warm_metres:.0} m round every start: {} tiles, {} built, {:.1} s on {} thread(s)",
            warm.tiles,
            warm.built,
            warm.seconds,
            warm.threads
        );
    }
    let terms = HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: crate::archive_hash(&bytes),
        // A MercNet map's .MWM; a scene of the archive has none (its map is
        // the archive, which the hello's hash already covers).
        mwm_hash: map.as_ref().map_or([0; 32], |(_, hash)| *hash),
        packages,
    };
    // The certificate kept, so a pinned fingerprint stays true across
    // starts (the gaps brief's section 3).
    let cert_file = match (args.get("cert"), args.has("fresh-cert")) {
        (Some(_), true) => return Err("--cert and --fresh-cert: one or the other".into()),
        (Some(file), false) => Some(std::path::PathBuf::from(file)),
        (None, false) => default_cert_file(),
        (None, true) => None,
    };
    let cert = match &cert_file {
        Some(file) => {
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let cert = ServerCert::load_or_create(file)
                .map_err(|e| format!("the certificate {}: {e}", file.display()))?;
            crate::say!("mercs-server: certificate {}", file.display());
            Some(cert)
        }
        None => {
            crate::say!("mercs-server: a fresh certificate for this run");
            None
        }
    };
    let mut config = HostConfig::new(SocketAddr::new(bind_ip, port), terms);
    config.transport = TransportOptions {
        link,
        ..TransportOptions::default()
    };
    config.cert = cert;
    config.snapshot_hz = args.num("snapshot-hz", 30.0)?;
    config.rejoin_grace = Duration::from_secs_f64(
        args.num("rejoin-grace", host::DEFAULT_REJOIN_GRACE.as_secs_f64())?
            .max(0.0),
    );
    config.rewind_cap = Duration::from_secs_f64(
        args.num(
            "rewind-ms",
            crate::rewind::DEFAULT_REWIND_CAP.as_secs_f64() * 1000.0,
        )?
        .max(0.0)
            / 1000.0,
    );
    config.watchers = args.num("watchers", 7)?;
    config.password = args
        .get("password")
        .map(str::to_owned)
        .filter(|p| !p.is_empty());
    let bans_file = match (args.get("bans"), args.has("no-bans")) {
        (Some(_), true) => return Err("--bans and --no-bans: one or the other".into()),
        (Some(file), false) => Some(std::path::PathBuf::from(file)),
        (None, false) => settings_file("bans.txt"),
        (None, true) => None,
    };
    if let Some(file) = &bans_file {
        config.bans = crate::bans::BanList::load(file)?;
        crate::say!(
            "mercs-server: bans {} ({} banned)",
            file.display(),
            config.bans.bans().len()
        );
    }
    if config.password.is_some() {
        crate::say!("mercs-server: a password is asked of every client");
    }
    config.map = map
        .as_ref()
        .map_or_else(|| scene.clone(), |(m, _)| m.id.clone());
    config.map_title = map
        .as_ref()
        .and_then(|(m, _)| m.display_name())
        .unwrap_or_default();
    config.launch = settings.encode();
    config.seats = welcome_seats;
    config.slot_mechs = slot_mechs;
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.name = args.get("name").unwrap_or("OpenMercs").to_owned();
    let profile = mercs_addons::active()?;
    config.rules_name = if (profile.beam().is_some() || profile.durability_scale().is_some())
        && rules_name.eq_ignore_ascii_case("enhanced")
    {
        "custom".to_owned()
    } else {
        rules_name.to_owned()
    };
    config.discovery = (discovery_port != 0).then(|| {
        let loopback = bind_ip.is_loopback();
        ResponderOptions {
            port: discovery_port,
            ipv4: if loopback {
                Ipv4Addr::LOCALHOST
            } else {
                Ipv4Addr::UNSPECIFIED
            },
            ipv6: true,
            ipv6_addr: if loopback {
                Ipv6Addr::LOCALHOST
            } else {
                Ipv6Addr::UNSPECIFIED
            },
            answer_anyone: false,
        }
    });
    // **A joiner's own Mechlab design** (protocol 30): only with
    // `--custom-designs`; without it the server seats stock configurations
    // only, as before, and says so to a join that brings one.
    if args.has("custom-designs") {
        config.custom_designs = Some(host::CustomDesigns::new(
            bytes.clone(),
            &settings.ruleset(),
        )?);
        crate::say!(
            "mercs-server: a joiner may fly his own Mechlab design, judged under the lab's rules"
        );
    }
    // **Clan Mechs and technology barred** (ADR 0296): only with
    // `--no-clan`; without it every Mech is seated as before.
    if args.has("no-clan") {
        let archive = match &config.custom_designs {
            Some(custom) => custom.archive.clone(),
            None => std::sync::Arc::new(
                mercs_shell::Archive::open(bytes.clone()).map_err(|e| format!("{e:?}"))?,
            ),
        };
        // Its own Mechs obey it too: no pilot slot and no AI bot's seat
        // flies a Mech a joiner would be refused.
        let pilot_slots = config
            .slot_mechs
            .iter()
            .enumerate()
            .map(|(p, code)| (format!("pilot slot {p}"), code.clone()));
        let bot_seats = config
            .seats
            .iter()
            .enumerate()
            .skip(pilots)
            .map(|(s, seat)| {
                (
                    format!("{} (seat {s})", seat.label),
                    seat.configuration.clone(),
                )
            });
        for (seat, code) in pilot_slots.chain(bot_seats) {
            if let Some(why) = crate::design::stock_clan_refusal(&*archive, &code) {
                return Err(format!(
                    "--no-clan: {seat} flies {}. {why} Offer Inner Sphere Mechs alone (--mech).",
                    code.trim().to_uppercase()
                ));
            }
        }
        config.no_clan = Some(archive);
        crate::say!(
            "mercs-server: Clan Mechs and technology are barred: a Clan chassis, weapon or ammunition is refused at the join"
        );
    }
    config.run_for = (seconds > 0.0).then(|| Duration::from_secs_f64(seconds));
    let end_after: f64 = args.num("end-after", 0.0)?;
    config.end_after = (end_after > 0.0).then(|| Duration::from_secs_f64(end_after));
    config.log = true;
    // Then keep it built ahead of the Mechs as they walk.
    config.relief_ahead = (warm_metres > 0.0).then_some(warm_metres * 100.0);
    // A measurement's control: the movement state in full, as protocol 3.
    config.motion_in_full = args.has("motion-in-full");
    // A self-test's lever: actors killed on the server at given times
    // (`HostConfig::kills`), so a run shows a death where it can be seen.
    if let Some(list) = args.get("kill") {
        for item in list.split(',') {
            let (what, head) = match item.strip_suffix(":head") {
                Some(what) => (what, true),
                None => (item, false),
            };
            let bad = || format!("--kill {item}: <id>@<seconds>[:head]");
            let (id, at) = what.split_once('@').ok_or_else(bad)?;
            let id = id.parse().map_err(|_| bad())?;
            let at: f64 = at.parse().map_err(|_| bad())?;
            config
                .kills
                .push((id, Duration::from_secs_f64(at.max(0.0)), head));
        }
    }
    // A self-test's lever: actors weakened so the next shot kills and
    // scores (`HostConfig::weakens`).
    if let Some(list) = args.get("weaken") {
        for item in list.split(',') {
            let bad = || format!("--weaken {item}: <id>@<seconds>");
            let (id, at) = item.split_once('@').ok_or_else(bad)?;
            let id = id.parse().map_err(|_| bad())?;
            let at: f64 = at.parse().map_err(|_| bad())?;
            config
                .weakens
                .push((id, Duration::from_secs_f64(at.max(0.0))));
        }
    }
    // A self-test's lever: a squad's goal felled for it, the other squad's
    // base destroyed (`HostConfig::fells`, ADR 0142).
    if let Some(list) = args.get("fell") {
        for item in list.split(',') {
            let bad = || format!("--fell {item}: <squad 0 or 1>@<seconds>");
            let (squad, at) = item.split_once('@').ok_or_else(bad)?;
            let squad = squad.parse().map_err(|_| bad())?;
            let at: f64 = at.parse().map_err(|_| bad())?;
            config
                .fells
                .push((squad, Duration::from_secs_f64(at.max(0.0))));
        }
    }
    // A self-test's lever: a pilot's Mech struck on a section, enough to
    // empty it, or its armour and the amount given past it
    // (`HostConfig::strikes`).
    if let Some(list) = args.get("strike") {
        for item in list.split(',') {
            let bad =
                || format!("--strike {item}: <id>@<seconds>:<section 0-7>[:<past the armour>]");
            let (id, rest) = item.split_once('@').ok_or_else(bad)?;
            let mut parts = rest.split(':');
            let at: f64 = parts.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
            let section: usize = parts.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
            let amount = match parts.next() {
                Some(a) => Some(a.parse::<f32>().map_err(|_| bad())?),
                None => None,
            };
            config.strikes.push((
                id.parse().map_err(|_| bad())?,
                Duration::from_secs_f64(at.max(0.0)),
                section,
                amount,
            ));
        }
    }
    let handle = host::start(config, assembled.session).map_err(|e| format!("listen: {e}"))?;
    crate::say!(
        "mercs-server: {} listening on {} (UDP), discovery {}, fingerprint {}",
        args.get("name").unwrap_or("OpenMercs"),
        handle.local_addr(),
        if discovery_port == 0 {
            "off".to_owned()
        } else {
            format!("on UDP {discovery_port}")
        },
        hex(&handle.fingerprint())
    );
    // Where friends join (ADR 0291): this machine's addresses, found once
    // by the host.
    crate::say!(
        "mercs-server: {}",
        crate::addresses::join_line(handle.local_addr(), handle.join_at())
    );
    crate::say!("mercs-server: build {}", host::BUILD);
    // On the master's list with `--master` (ADR 0157), until `listing`
    // is dropped.
    let listing = crate::listing::start(args, &handle)?;
    Ok(Started { handle, listing })
}

/// **A MercNet map's seats as the server seats them** ([`map_seats`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSeats {
    /// Every seat, in group order: the pilots', then the AI bots'.
    pub seats: Vec<mercs_assets::mwm::Seat>,
    /// The pilot slots: the first seats.
    pub pilots: usize,
    /// The AI bots' seats (ADR 0269): the last `--ai-bots` of them.
    pub bots: Vec<usize>,
}

/// **The seats of a match on `map`**: `--pilots`'s word (`None` or `max`:
/// one a start, less the bots, at least one) pilot slots, then `ai_bots`
/// AI bots (ADR 0269), each seat flying `mechs` in turn
/// ([`crate::map_seats`]). The bots are the last seats, named
/// ([`crate::ai_bot_seats`]); a team map refuses them (a team game's last
/// seats are one squad's, and a bot shared between squads would need a
/// seat order a client does not take). With no bot, the seats as before.
pub fn map_seats(
    bytes: &[u8],
    map: &mercs_assets::mwm::MercNetMap,
    pilots: Option<&str>,
    ai_bots: usize,
    mechs: &[String],
    team_game: bool,
) -> Result<MapSeats, String> {
    if ai_bots > 0 && team_game {
        return Err(format!(
            "--ai-bots: {} is a team map; bots are seated in a free-for-all match alone",
            map.id
        ));
    }
    let starts = map.starts().len();
    let pilots = match pilots {
        None | Some("max") => starts.saturating_sub(ai_bots).max(1),
        Some(n) => n
            .parse::<usize>()
            .ok()
            .filter(|&n| (1..=MAX_PLAYERS).contains(&n))
            .ok_or_else(|| format!("--pilots: a count from 1 to {MAX_PLAYERS}, or max"))?,
    };
    if pilots + ai_bots > MAX_PLAYERS {
        return Err(format!(
            "--ai-bots {ai_bots}: with {pilots} pilot slot(s), at most {} bot(s) (a match seats {MAX_PLAYERS})",
            MAX_PLAYERS - pilots
        ));
    }
    let seats = crate::ai_bot_seats(
        crate::map_seats(bytes, map, pilots + ai_bots, mechs)?,
        ai_bots,
    );
    Ok(MapSeats {
        seats,
        pilots,
        bots: (pilots..pilots + ai_bots).collect(),
    })
}

/// The environment's form of `--packages` ([`package_folders`]).
pub const PACKAGES_ENV: &str = "MERCS_SERVER_PACKAGES";

/// **The folders of remade packages the server was started with**
/// (ADR 0251): `--packages`, else [`PACKAGES_ENV`], each a list split on
/// `;`; empty when neither names one. Not the client's
/// `MERCS_WORLD_ASSETS_DIR`: a net game's ground is the server's choice,
/// named for it, and the client's server window starts through here too.
#[must_use]
pub fn package_folders(args: &Args) -> Vec<std::path::PathBuf> {
    args.get("packages")
        .map(str::to_owned)
        .or_else(|| std::env::var(PACKAGES_ENV).ok())
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(std::path::PathBuf::from)
        .collect()
}

/// **The remade terrain sheets the match collides with** (ADR 0251):
/// with no folder named ([`package_folders`]) nothing is read, said or
/// installed and the welcome names none, as before; with one, the terrain
/// sheet packages under it are read for their collision
/// (`mercs_session::sheet_package::read_sheets`) and installed in the
/// map's sheets they pair with (`mercs_session::net_sheets::install_sheets`),
/// each said sheet by sheet, and the welcome names each one installed
/// ([`mercs_net::msg::PackageHash::of_sheet`]).
///
/// # Errors
///
/// When more sheets are installed than a welcome can name.
pub fn install_packages(
    args: &Args,
    bytes: &[u8],
    settings: &mercs_session::net_game::MatchSettings,
    assembled: &mut mercs_session::assembly::Assembled,
) -> Result<Vec<mercs_net::msg::PackageHash>, String> {
    let folders = package_folders(args);
    if folders.is_empty() {
        return Ok(Vec::new());
    }
    let started = Instant::now();
    crate::say!(
        "mercs-server: packages from {}",
        folders
            .iter()
            .map(|f| f.display().to_string())
            .collect::<Vec<_>>()
            .join(";")
    );
    let (sheets, report) = mercs_session::sheet_package::read_sheets(&folders);
    for line in report {
        crate::say!("mercs-server: packages: {line}");
    }
    let done = mercs_session::net_sheets::install_sheets(bytes, settings, assembled, &sheets);
    for line in &done.report {
        crate::say!("mercs-server: sheets: {line}");
    }
    let packages = sheet_hashes(&done);
    crate::say!(
        "mercs-server: {} terrain sheet package(s) read, {} installed and named in the welcome, in {:.1} s",
        sheets.len(),
        packages.len(),
        started.elapsed().as_secs_f64()
    );
    if packages.len() > mercs_net::msg::MAX_PACKAGES {
        return Err(format!(
            "--packages: {} sheets installed, more than a welcome names ({})",
            packages.len(),
            mercs_net::msg::MAX_PACKAGES
        ));
    }
    Ok(packages)
}

/// **The welcome's names of the sheets a match installed**
/// ([`mercs_net::msg::PackageHash::of_sheet`]), in the order installed.
#[must_use]
pub fn sheet_hashes(
    done: &mercs_session::net_sheets::MatchSheets,
) -> Vec<mercs_net::msg::PackageHash> {
    done.records
        .iter()
        .map(|r| {
            mercs_net::msg::PackageHash::of_sheet(
                &r.poly,
                &r.key,
                &r.digest,
                r.seat,
                done.chunk_triangles,
            )
        })
        .collect()
}

/// **A joining client's remade sheets** (ADR 0251, the client's half):
/// what it installed in its own copy of the match and names in its ready.
#[derive(Debug, Clone, Default)]
pub struct JoinSheets {
    /// What installing did; empty records where nothing was.
    pub done: mercs_session::net_sheets::MatchSheets,
    /// The ready's list: each sheet installed, named as the server names it.
    pub ready: Vec<mercs_net::msg::PackageHash>,
    /// The folders read, none when the welcome named nothing.
    pub roots: Vec<std::path::PathBuf>,
    /// The reader's lines (a package refused, a second of one key).
    pub read_report: Vec<String>,
}

impl JoinSheets {
    /// **The welcome's sheets this client does not hold as the server
    /// does**: each with whether a package of its `POLY` and key was
    /// installed with other collision (`true`) or none was (`false`).
    #[must_use]
    pub fn unmatched<'a>(
        &self,
        welcome: &'a [mercs_net::msg::PackageHash],
    ) -> Vec<(&'a mercs_net::msg::PackageHash, bool)> {
        welcome
            .iter()
            .filter(|p| !self.ready.contains(p))
            .map(|p| (p, self.ready.iter().any(|r| r.name == p.name)))
            .collect()
    }
}

/// **The sheets a client joining a match installs in its copy of it**
/// (ADR 0251, the client's half; the client's prediction and
/// `mercs-bot --predict` alike): with no sheet in the welcome, nothing is
/// read or installed, whatever the client holds or its levers say (a server
/// started without `--packages`). Otherwise the terrain sheet packages
/// under the client's own `roots` are read as the server reads its folder
/// (`mercs_session::sheet_package::read_sheets`: each seated by its own
/// seat, the first of a `POLY` and key), those the welcome names by
/// `<POLY>-<key>` kept, and installed in `assembled` (the match as the
/// server assembled it, no tick run) by the server's own
/// `mercs_session::net_sheets::install_sheets`. The ready names what was
/// installed, not what the welcome said: a sheet missing or of other
/// collision is refused by the server (`RefuseReason::Packages`).
#[must_use]
pub fn join_sheets(
    bytes: &[u8],
    settings: &mercs_session::net_game::MatchSettings,
    assembled: &mut mercs_session::assembly::Assembled,
    roots: &[std::path::PathBuf],
    welcome: &[mercs_net::msg::PackageHash],
) -> JoinSheets {
    if welcome.is_empty() {
        return JoinSheets::default();
    }
    let (mut sheets, read_report) = mercs_session::sheet_package::read_sheets(roots);
    sheets.retain(|s| {
        let name = format!("{}-{}", s.poly, s.key);
        welcome.iter().any(|p| p.name == name)
    });
    let done = mercs_session::net_sheets::install_sheets(bytes, settings, assembled, &sheets);
    JoinSheets {
        ready: sheet_hashes(&done),
        done,
        roots: roots.to_vec(),
        read_report,
    }
}

/// **The lines a server says when its host has stopped**: how the match
/// ended, the ticks stepped, and a line per client.
#[must_use]
pub fn report_lines(report: &HostReport) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some((reason, tick)) = report.ended {
        lines.push(format!(
            "mercs-server: the match ended ({reason:?}) at tick {tick}"
        ));
    }
    lines.push(format!(
        "mercs-server: ended after {} ticks, {} overruns",
        report.ticks, report.overruns
    ));
    for c in &report.clients {
        lines.push(format!(
            "mercs-server: client {} {:?} slot {:?} pilot {:?} refused {:?}: {} snapshots, {} bytes sent, inputs {:?}, {} orders ({} late)",
            c.conn,
            c.name,
            c.slot,
            c.pilot,
            c.refused,
            c.snapshots,
            c.bytes_sent,
            c.inputs,
            c.orders,
            c.orders_late
        ));
    }
    lines
}

/// Say [`report_lines`].
pub fn say_report(report: &HostReport) {
    for line in report_lines(report) {
        crate::say!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_config_file_may_give_every_option_the_usage_names() {
        let known = known_options();
        let takes = |name: &str| known.iter().find(|o| o.name == name).map(|o| o.takes_value);
        for o in [
            "prj",
            "scene",
            "map",
            "mech",
            "pilots",
            "relief-warm",
            "warm-threads",
            "rules",
            "rules-from",
            "bot-react",
            "ai-bots",
            "packages",
            "name",
            "bind",
            "port",
            "discovery-port",
            "link",
            "seconds",
            "snapshot-hz",
            "watchers",
            "cert",
            "rejoin-grace",
            "rewind-ms",
            "end-after",
            "password",
            "bans",
            "config",
            "log",
            "kill",
            "weaken",
            "fell",
            "strike",
            "master",
            "stun",
            "portmap",
        ] {
            assert_eq!(takes(o), Some(true), "--{o} takes a value: {known:?}");
        }
        for o in [
            "fresh-cert",
            "regeneration",
            "team",
            "custom-designs",
            "no-clan",
            "no-bans",
            "motion-in-full",
            "plain",
            "help",
        ] {
            assert_eq!(takes(o), Some(false), "--{o} is a flag: {known:?}");
        }
        assert_eq!(known.len(), 44, "{known:?}");
        // ADR 0251: `--packages` names folders split on `;`.
        let args = options(["--packages".to_owned(), "first; second;".to_owned()]).unwrap();
        assert_eq!(
            package_folders(&args),
            ["first", "second"].map(std::path::PathBuf::from)
        );
        assert!(
            !known
                .iter()
                .any(|o| o.name.contains(' ') || o.name.starts_with('-'))
        );
    }

    /// **A server given no `--bind` listens on every IPv4 address**
    /// (ADR 0291): testers started servers that nobody could join. Only
    /// the address it would bind is read; nothing is bound.
    #[test]
    fn a_server_given_no_bind_would_listen_on_every_interface() {
        let bind = |words: &[&str]| bind_ip(&options(words.iter().map(|&w| w.to_owned())).unwrap());
        assert_eq!(bind(&[]), Ok(IpAddr::V4(Ipv4Addr::UNSPECIFIED)));
        assert_eq!(
            bind(&["--scene", "bet1scn1", "--port", "0"]),
            Ok(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        );
        // `--bind` still chooses: the loopback for a host who asks for it.
        assert_eq!(
            bind(&["--bind", "127.0.0.1"]),
            Ok(IpAddr::V4(Ipv4Addr::LOCALHOST))
        );
        assert_eq!(
            bind(&["--bind", "::"]),
            Ok(IpAddr::V6(Ipv6Addr::UNSPECIFIED))
        );
        assert_eq!(
            bind(&["--bind", "my-pc"]),
            Err("--bind: an IP address".to_owned())
        );
        // The usage says the default.
        assert!(USAGE.contains(" [--bind 0.0.0.0 ("), "{USAGE}");
    }

    /// **The owner's line** (round three's flight, on the R2): the
    /// launcher's switches on the server's command line stop it, naming
    /// them; the same options as the server's own start it.
    #[test]
    fn the_owners_line_stops_the_server_and_its_meaning_starts_it() {
        let line =
            |text: &[&str]| Args::parse_known(text.iter().map(|&a| a.to_owned()), &known_options());
        let prj = r"C:\OpenMercs\game\MW2.PRJ";
        let e = line(&[
            "--prj",
            prj,
            "--map",
            "FRE2",
            "--bind",
            "0.0.0.0",
            "--mech",
            "cat00std,tbr00std",
            "--pilots",
            "4",
            "-ServerExtra",
            "'--password','mercs'",
            "-ClientExtra",
            "'--net-password','mercs'",
        ])
        .unwrap_err();
        assert!(e.contains("-ServerExtra: not an option"), "{e}");
        assert!(e.contains("-ClientExtra: not an option"), "{e}");
        let a = line(&[
            "--prj",
            prj,
            "--map",
            "FRE2",
            "--bind",
            "0.0.0.0",
            "--pilots",
            "4",
            "--password",
            "mercs",
        ])
        .unwrap();
        assert_eq!(a.get("password"), Some("mercs"));
        assert!(line(&["--map", "FRE2", "--password"]).is_err());
    }
}
