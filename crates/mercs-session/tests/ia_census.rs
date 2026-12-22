// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]
#![cfg(feature = "instruments")]
// An instrument (lane wr11-ia-read, a read): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **What Instant Action builds today, and whether the recovered generator
//! holds up**, counted headless. Nothing here changes behaviour.
//!
//! - `ia_first_scene`: the scene the title's INSTANT ACTION button flies
//!   today: `assembly::start` with no argument and no launch, as
//!   `net_play::start` calls it when no net match is pending.
//! - `ia_generator_census`: `random_contract::generate` over seeds
//!   `1..=IA_SEEDS` (default 600) with year -1 (the original's Instant Action
//!   passes -1) and definition `RAN0CAM1` (scene `ran0scn1`): each refusal
//!   named with its seed; each offer generated twice and its resources hashed;
//!   its mission type, template, size, year, planet environment and enemy
//!   count tabulated; its scene assembled (`mission_runtime::assemble`), and
//!   every `IA_FULL_EVERY`-th seed (default 10) through the session's whole
//!   start and world install, to say whether the ground relief goes under it.
//!   `IA_SEED_STRIDE` (default 1) multiplies each seed, wrapping, so the
//!   seeds reach the stream's whole range: a small seed always draws the year
//!   3044. The "every `IA_FULL_EVERY`-th" counts the seed's place in the run, not
//!   its value.
//! - `ia_templates`: which of the thirty scenario templates
//!   (`mis<family>scn<size>`, sizes 1 to 3, and a fourth size) and their start
//!   resources the archive holds.
//!
//! ```text
//! MERCS_PRJ=<MW2.PRJ, MW2SHELL.DLL beside it> cargo test --release -p mercs-session \
//!   --features instruments --test ia_census -- --ignored --nocapture --test-threads 1
//! ```

use std::collections::{BTreeMap, BTreeSet};

use mercs_campaign::progression::{AuthoredPerson, ResourceSource};
use mercs_campaign::random_contract::{Catalog, generate};
use mercs_campaign::ruleset::Ruleset;
use mercs_formats::campaign::Definition;
use mercs_formats::mek::{self, MekConfig};
use mercs_formats::prj_directory::{self, PrjResourceEntry};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;

struct Source {
    bytes: Vec<u8>,
    bwd: BTreeMap<String, PrjResourceEntry>,
    mek: BTreeMap<String, PrjResourceEntry>,
    catalog: Catalog,
}

impl Source {
    fn open() -> Self {
        let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
        let bytes = std::fs::read(&path).expect("the archive");
        let shell = std::fs::read(path.with_file_name("MW2SHELL.DLL")).expect("MW2SHELL.DLL");
        let catalog = Catalog::from_shell(&shell).expect("the shell's catalog");
        let index = |tag: &str| {
            let group = prj_directory::parse_group(&bytes, tag).expect("group");
            let names: BTreeMap<u16, String> = group
                .symbols
                .iter()
                .map(|s| (s.resource_id, s.name.to_ascii_lowercase()))
                .collect();
            group
                .resources
                .iter()
                .filter_map(|entry| names.get(&entry.id).map(|n| (n.clone(), entry.clone())))
                .collect::<BTreeMap<_, _>>()
        };
        let bwd = index("BWD");
        let mek = index("MEK");
        Self {
            bytes,
            bwd,
            mek,
            catalog,
        }
    }

    fn bwd_content(&self, name: &str) -> Option<&[u8]> {
        let entry = self.bwd.get(&name.to_ascii_lowercase())?;
        prj_directory::resource_content(&self.bytes, entry).ok()
    }
}

impl ResourceSource for Source {
    fn random_catalog(&self) -> Option<&Catalog> {
        Some(&self.catalog)
    }
    fn random_bwd(&self, name: &str) -> Option<Vec<u8>> {
        if !name.is_ascii() {
            return None;
        }
        self.bwd_content(&name[..name.len().min(8)])
            .map(<[u8]>::to_vec)
    }
    fn definition(&self, _: &str) -> Option<Definition> {
        None
    }
    fn mek(&self, name: &str) -> Option<MekConfig> {
        let entry = self.mek.get(&name.to_ascii_lowercase())?;
        let content = prj_directory::resource_content(&self.bytes, entry).ok()?;
        mek::parse(content).ok()
    }
    fn person(&self, _: &str) -> Option<AuthoredPerson> {
        None
    }
}

fn fnv(resources: &BTreeMap<String, Vec<u8>>) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (name, bytes) in resources {
        for byte in name.bytes().chain([0]).chain(bytes.iter().copied()) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// `IA_PRESET=classic` builds and starts under Classic's ruleset; else
/// Enhanced's.
fn preset() -> Ruleset {
    match std::env::var("IA_PRESET").as_deref() {
        Ok("classic") => Ruleset::CLASSIC,
        _ => Ruleset::ENHANCED,
    }
}

/// `IA_SKILL=game` the original's enemy skill (the game's MEDIUM, as the
/// lever `MERCS_INSTANT_ACTION_DIFFICULTY=original`); else the page's.
fn skill() -> mercs_campaign::instant_action::EnemySkill {
    use mercs_campaign::instant_action::EnemySkill;
    match std::env::var("IA_SKILL").as_deref() {
        Ok("game") => EnemySkill::Game(1),
        _ => EnemySkill::Page,
    }
}

/// Ticks a second.
const SECOND: f32 = 181.0;

fn env_number(name: &str, default: u32) -> u32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "needs MERCS_PRJ"]
fn ia_first_scene() {
    let source = Source::open();
    let resources = mercs_assets::mission_runtime::bwd_resources(&source.bytes);
    let scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
    println!(
        "ia: {} scenes carry a STAR chunk; the first five in order: {:?}",
        scenes.len(),
        &scenes[..scenes.len().min(5)]
    );
    let rules = FlightRules::of(Ruleset::ENHANCED);
    let repairs = mercs_session::world_repair::options(&rules);
    let started =
        assembly::start(&source.bytes, &[], None, &rules, repairs, &mut ()).expect("a scene");
    println!(
        "ia: INSTANT ACTION today flies {} (player {} from {}, {} actors placed)",
        started.scene,
        started.report.player_chassis,
        started.report.player_configuration,
        started.report.actors_live
    );
    assert_eq!(Some(&started.scene), scenes.first());
}

#[test]
#[ignore = "needs MERCS_PRJ and MW2SHELL.DLL beside it"]
fn ia_templates() {
    let source = Source::open();
    for family in 0..10 {
        let mut row = Vec::new();
        for size in 1..=4 {
            let template = format!("mis{family}scn{size}");
            let start = format!("mis{family}stp{size}");
            row.push(format!(
                "scn{size} {} stp{size} {}",
                if source.random_bwd(&template).is_some() {
                    "yes"
                } else {
                    "no"
                },
                if source.random_bwd(&start).is_some() {
                    "yes"
                } else {
                    "no"
                }
            ));
        }
        println!("ia template family {family}: {}", row.join(", "));
    }
    let missing: Vec<&str> = mercs_campaign::random_contract::AREAS
        .iter()
        .copied()
        .filter(|area| source.random_bwd(area).is_none())
        .collect();
    println!("ia areas: 49, missing from the archive: {missing:?}");
    let planets: Vec<String> = source
        .catalog
        .environments
        .iter()
        .filter(|prefix| source.random_bwd(&format!("{prefix}plt1")).is_none())
        .cloned()
        .collect();
    println!(
        "ia environments: {}, planet resource missing: {planets:?}; display planets: {:?}",
        source.catalog.environments.len(),
        source.catalog.planets
    );
}

/// **A career's random contracts, hashed** (lane wr12-ia1): the read's
/// 3,000 spread seeds (`i x 1,431,655`, wrapping) through the career's own
/// call, `generate(name, year, seed)`, once with the board's year
/// (`3044 + i % 11`, definition `RAN1CAM1`) and once with the RAN header's
/// `-1` (definition `RAN0CAM1`). Each offer's resources and fields fold into
/// one digest per arm; the digests at `fe56f47c6`, before the generator took
/// Instant Action's inputs, are the pins: a career builds what it built.
#[test]
#[ignore = "needs MERCS_PRJ and MW2SHELL.DLL beside it"]
fn ia_career_hashes() {
    let source = Source::open();
    let seeds = env_number("IA_SEEDS", 3000);
    let stride = env_number("IA_SEED_STRIDE", 1_431_655).max(1);
    let fold = |digest: u64, generated: &mercs_campaign::random_contract::Generated| {
        let mut all = generated.resources.clone();
        all.insert(
            "~fields".into(),
            format!(
                "{} {} {} {}",
                generated.seed, generated.year, generated.faction, generated.briefing
            )
            .into_bytes(),
        );
        (digest ^ fnv(&all)).wrapping_mul(0x0100_0000_01b3)
    };
    let (mut board, mut header, mut refused) =
        (0xcbf2_9ce4_8422_2325_u64, 0xcbf2_9ce4_8422_2325_u64, 0);
    for i in 1..=seeds {
        let seed = i.wrapping_mul(stride);
        let year = 3044 + (i % 11) as i32;
        match generate("RAN1CAM1", year, seed, &source) {
            Ok(g) => board = fold(board, &g),
            Err(why) => {
                refused += 1;
                board = (board ^ fnv(&BTreeMap::from([(why, Vec::new())]))).wrapping_mul(3);
            }
        }
        match generate("RAN0CAM1", -1, seed, &source) {
            Ok(g) => header = fold(header, &g),
            Err(why) => {
                refused += 1;
                header = (header ^ fnv(&BTreeMap::from([(why, Vec::new())]))).wrapping_mul(3);
            }
        }
    }
    println!(
        "ia career hashes: {seeds} seeds, stride {stride}: board year {board:016x}, header year {header:016x}, {refused} refusals"
    );
}

/// **Instant Action's setup record, every way** (lane wr12-ia1): every
/// mission type (0 drawn, 1 to 3) at every difficulty (0 to 3) on every
/// planet (drawn, and each of the 15) for `IA_SEEDS` typed seeds (default
/// 100, `1..=`), mixed (`instant_action::mix_seed`). Each record is built
/// twice (the same mission, or it is named); its scene assembled with the
/// lances written; every `IA_FULL_EVERY`-th (default 64) through the
/// session's whole start with the launch, which must seat the player's Mech
/// and his lance. The lances alternate: the player's Timber Wolf alone or
/// with a Crab and a Mad Dog; the enemy's three random points or a picked
/// LineBacker and a random one. Each refusal is named with its record.
#[test]
#[ignore = "needs MERCS_PRJ and MW2SHELL.DLL beside it"]
#[allow(clippy::too_many_lines)]
fn ia_setup_census() {
    use mercs_campaign::instant_action::{self, EnemyPick, Setup};
    let source = Source::open();
    let seeds = env_number("IA_SEEDS", 100);
    let full_every = env_number("IA_FULL_EVERY", 64).max(1) as usize;
    let base = mercs_assets::mission_runtime::bwd_resources(&source.bytes);
    let ruleset = preset();
    let skill = skill();
    println!(
        "ia setup census under {:?}, enemy skill {skill:?}",
        ruleset.rules.preset()
    );
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let started_at = std::time::Instant::now();
    let (mut built, mut assembled, mut full, mut place) = (0_u32, 0_u32, 0_u32, 0_usize);
    let mut refusals = Vec::new();
    let mut unrepeatable = Vec::new();
    let mut unassembled = Vec::new();
    let mut unseated = Vec::new();
    let mut years: BTreeMap<i32, u32> = BTreeMap::new();
    let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
    let mut planets_seen: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut enemy_rows: BTreeMap<(u8, usize), u32> = BTreeMap::new();
    for mission in 0..=3_u8 {
        for difficulty in 0..=3_u8 {
            for planet in std::iter::once(None).chain((0..15).map(Some)) {
                for typed in 1..=seeds {
                    place += 1;
                    let wide = place % 2 == 0;
                    let setup = Setup {
                        player: if wide {
                            vec!["tbr00std".into(), "crb00std".into(), "mdg00std".into()]
                        } else {
                            vec!["tbr00std".into()]
                        },
                        enemy: if place % 3 == 0 {
                            vec![EnemyPick::Mech("lbk00std".into()), EnemyPick::Random]
                        } else {
                            vec![EnemyPick::Random; 3]
                        },
                        mission,
                        difficulty,
                        planet,
                        seed: typed,
                    };
                    let record = format!(
                        "type {mission} difficulty {difficulty} planet {planet:?} seed {typed}"
                    );
                    let mission_built = match instant_action::build(&setup, skill, &source, ruleset)
                    {
                        Ok(m) => m,
                        Err(why) => {
                            println!("ia setup refusal: {record}: {why}");
                            refusals.push((record, why));
                            continue;
                        }
                    };
                    built += 1;
                    let again = instant_action::build(&setup, skill, &source, ruleset)
                        .expect("the same record again");
                    if again != mission_built {
                        unrepeatable.push(record.clone());
                    }
                    let generated = mission_built.launch.generated.as_ref().expect("generated");
                    if typed <= 100 && mission == 0 && difficulty == 0 && planet.is_none() {
                        *years.entry(generated.year).or_default() += 1;
                    }
                    let kind = generated.briefing.split(" \u{2014} ").next().unwrap_or("?");
                    *kinds.entry(format!("{mission}:{kind}")).or_default() += 1;
                    let world = &generated.resources["randwld1"];
                    let environment = world
                        .windows(4)
                        .position(|w| w == b"plt1")
                        .and_then(|at| at.checked_sub(4).map(|s| &world[s..at]))
                        .map_or("?".to_owned(), |p| String::from_utf8_lossy(p).into_owned());
                    let shown = generated
                        .briefing
                        .split(" \u{2014} ")
                        .nth(1)
                        .and_then(|rest| rest.lines().next())
                        .unwrap_or("?")
                        .to_owned();
                    if let Some(p) = planet {
                        planets_seen
                            .entry(format!("{p:02} {shown}"))
                            .or_default()
                            .insert(environment.clone());
                    }
                    for (name, bytes) in &generated.resources {
                        if name.starts_with("en") && name.ends_with("star") {
                            let file = mercs_formats::bwd::parse(bytes).expect("a star");
                            for r in mercs_formats::bwd::actor_spawn_records(bytes, &file)
                                .expect("records")
                            {
                                *enemy_rows
                                    .entry((difficulty, r.serialized_state[0] as usize))
                                    .or_default() += 1;
                            }
                        }
                    }
                    let mut resources = base.clone();
                    resources.extend(generated.resources.clone());
                    let closure = mercs_assets::mission_runtime::closure_of(
                        &resources,
                        instant_action::SCENE,
                    );
                    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
                    groups.formation_frame = rules.formation_frame;
                    let ok = mercs_assets::mission_runtime::assemble(
                        &source.bytes,
                        &closure,
                        &groups,
                        &assembly::catalog,
                        assembly::stand_ins(&rules),
                    );
                    if ok.is_none() {
                        println!("ia setup unassembled: {record}");
                        unassembled.push(record);
                        continue;
                    }
                    assembled += 1;
                    if place % full_every == 0 {
                        let started = assembly::start(
                            &source.bytes,
                            &[],
                            Some(&mission_built.launch),
                            &rules,
                            repairs,
                            &mut (),
                        );
                        match started {
                            Some(started) => {
                                full += 1;
                                let lance = started.lance_actors.len();
                                println!(
                                    "ia setup full: {record}: scene {}, player {} / {}, lance actors {lance}, {} actors, env {environment}, year {}",
                                    started.scene,
                                    started.report.player_chassis,
                                    started.report.player_configuration,
                                    started.report.actors_live,
                                    generated.year
                                );
                                if started.report.player_configuration != "tbr00std"
                                    || lance != setup.player.len() - 1
                                {
                                    unseated.push(record);
                                }
                            }
                            None => unseated.push(record),
                        }
                    }
                }
            }
        }
    }
    println!(
        "ia setup census: {place} records, {built} built, {assembled} assembled, {full} full starts, in {:.1} s",
        started_at.elapsed().as_secs_f64()
    );
    println!(
        "ia setup years (type 0, difficulty 0, planet drawn, typed 1..=100, mixed): {years:?}"
    );
    println!("ia setup mission types (asked:drawn): {kinds:?}");
    println!("ia setup named planets (shown name: environments drawn): {planets_seen:?}");
    println!(
        "ia setup enemy attribute slot 0 by (page difficulty, slot 0): {enemy_rows:?} (rows 1/5/6/7 give 1/4/5/6)"
    );
    println!("ia setup refusals {refusals:?}");
    println!("ia setup unrepeatable {unrepeatable:?}");
    println!("ia setup unassembled {unassembled:?}");
    println!("ia setup unseated {unseated:?}");
    assert!(
        unrepeatable.is_empty(),
        "a record twice gave another mission"
    );
    assert!(unseated.is_empty(), "a full start did not seat the lance");
}

/// **What the page's difficulty changes in what flies** (lane wr13-ia2;
/// ADR 0274, amended): one record (`IA_SEED`, default 717212; the page's
/// defaults: the Timber Wolf against three random points, a drawn mission
/// and planet) built at EASY, MEDIUM and HARD under the page's skill and
/// under the original's (the game's MEDIUM), each enemy Mech's eight slots
/// through the spawn path's reading (`AiConfiguration::from_serialized_state`)
/// and what the AI derives from them: the firing draw's modulus, the three
/// ranges in metres, the skill byte, its flags, and the share of aim error a
/// tick keeps. And which resources differ between the difficulties.
#[test]
#[ignore = "needs MERCS_PRJ and MW2SHELL.DLL beside it"]
fn ia_difficulty_table() {
    use mercs_campaign::instant_action::{self, EnemyPick, EnemySkill, Setup};
    let source = Source::open();
    let setup = |difficulty: u8| Setup {
        player: vec!["tbr00std".into()],
        enemy: vec![EnemyPick::Random; 3],
        mission: 0,
        difficulty,
        planet: None,
        seed: env_number("IA_SEED", 717_212),
    };
    let mut stars_of = Vec::new();
    for (label, skill, difficulty) in [
        ("page EASY", EnemySkill::Page, 1),
        ("page MEDIUM", EnemySkill::Page, 2),
        ("page HARD", EnemySkill::Page, 3),
        (
            "original, any page difficulty (game MEDIUM)",
            EnemySkill::Game(1),
            3,
        ),
    ] {
        let mission =
            instant_action::build(&setup(difficulty), skill, &source, preset()).expect("a mission");
        let generated = mission.launch.generated.as_ref().expect("generated");
        println!(
            "ia difficulty: {label}: seed {} year {} {} enemy {:?}",
            generated.seed,
            generated.year,
            generated.briefing.lines().next().unwrap_or_default(),
            mission.enemy
        );
        let mut stars = BTreeMap::new();
        for (name, bytes) in &generated.resources {
            if !(name.starts_with("en") && name.ends_with("star")) {
                continue;
            }
            let file = mercs_formats::bwd::parse(bytes).expect("a star");
            for r in mercs_formats::bwd::actor_spawn_records(bytes, &file).expect("records") {
                let config =
                    mercs_sim::ai::AiConfiguration::from_serialized_state(r.serialized_state);
                let flags = mercs_sim::manoeuvre::SkillFlags::derive(1, config.skill);
                println!(
                    "ia difficulty:   {name} {} slots {:?}: fires on 1 draw in {}, ranges far {} m / -1 {} m / -2 {} m, skill {} (precise {}, torso {}, elite {}), aim error kept a tick {:.4}",
                    r.configuration_name,
                    r.serialized_state,
                    config.fire_decision_modulus,
                    config.far_range / 100,
                    config.configured_range_minus_one / 100,
                    config.configured_range_minus_two / 100,
                    config.skill,
                    flags.bit1_precise,
                    flags.bit3_torso,
                    flags.bit5_elite,
                    mercs_sim::convergence::retained_per_tick(config.skill.max(0) as u8),
                );
            }
            stars.insert(name.clone(), bytes.clone());
        }
        let mut rest = generated.resources.clone();
        rest.retain(|name, _| !(name.starts_with("en") && name.ends_with("star")));
        stars_of.push((label, fnv(&rest), stars));
    }
    let digests: BTreeSet<u64> = stars_of.iter().map(|(_, d, _)| *d).collect();
    println!(
        "ia difficulty: every other resource the same across the four: {}",
        digests.len() == 1
    );
    assert_eq!(digests.len(), 1, "only the enemy stars may differ");
}

/// **The difficulty in a fight** (lane wr13-ia2): the record of
/// [`ia_difficulty_table`] flown headless at EASY, MEDIUM and HARD (and the
/// original's, the game's MEDIUM), the player standing still. Every enemy
/// Mech is put `IA_FIGHT_RANGE` metres (default 300) from the player,
/// facing him, at the start (the generator places them in the mission's
/// areas, kilometres off); `IA_FIGHT_RANGE=0` leaves them where they are.
/// Over `IA_FIGHT_SECONDS` (default 90): the shots the enemy fired (a weapon
/// slot entering its firing phase), the player's armour and structure lost,
/// and the second he died, if he did.
#[test]
#[ignore = "needs MERCS_PRJ and MW2SHELL.DLL beside it"]
#[allow(clippy::too_many_lines)]
fn ia_difficulty_fight() {
    use mercs_campaign::instant_action::{self, EnemyPick, EnemySkill, Setup};
    use mercs_sim::weapons::SlotPhase;
    let source = Source::open();
    let ruleset = preset();
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let range = env_number("IA_FIGHT_RANGE", 300) as f32 * 100.0;
    let seconds = env_number("IA_FIGHT_SECONDS", 90);
    let idle = mercs_sim::mech::MechInput::default();
    let mut cases = vec![
        ("page EASY".to_owned(), EnemySkill::Page, 1),
        ("page MEDIUM".to_owned(), EnemySkill::Page, 2),
        ("page HARD".to_owned(), EnemySkill::Page, 3),
        ("original (game MEDIUM)".to_owned(), EnemySkill::Game(1), 3),
    ];
    // `IA_FIGHT_ROWS=7:1,8:0` (lane wr13-ia3): page MEDIUM and, at the
    // page's EASY, the rows from `first`, `step` on a group, for EASY's row.
    if let Ok(rows) = std::env::var("IA_FIGHT_ROWS") {
        cases.truncate(2);
        cases.remove(0);
        for pair in rows.split(',') {
            let (first, step) = pair.split_once(':').expect("first:step");
            let (first, step) = (first.parse().unwrap(), step.parse().unwrap());
            cases.push((
                format!("EASY rows {first} step {step}"),
                EnemySkill::Rows { first, step },
                1,
            ));
        }
    }
    for (label, skill, difficulty) in cases {
        let setup = Setup {
            player: vec!["tbr00std".into()],
            enemy: vec![EnemyPick::Random; 3],
            mission: 0,
            difficulty,
            planet: None,
            seed: env_number("IA_SEED", 717_212),
        };
        let mission = instant_action::build(&setup, skill, &source, ruleset).expect("a mission");
        let assembly::Started {
            mut runtime,
            mut report,
            world,
            scene,
            closure,
            ..
        } = assembly::start(
            &source.bytes,
            &[],
            Some(&mission.launch),
            &rules,
            repairs,
            &mut (),
        )
        .expect("a start");
        let effects = assembly::bind_effects(&source.bytes, &closure, &world);
        let _ = assembly::configure(
            &source.bytes,
            &mut runtime,
            &mut report,
            &closure,
            &scene,
            &None,
            &rules,
            &effects,
        );
        let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
        let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
        assembly::review_levers(&mut runtime);
        let at = runtime.pilots[0].mech.position;
        let enemies: Vec<usize> = (0..runtime.ai.len())
            .filter(|&i| {
                let index = runtime.ai[i].actor_index;
                report.actor_configurations.get(index).is_some_and(|c| {
                    mission
                        .enemy
                        .iter()
                        .flatten()
                        .any(|e| e.eq_ignore_ascii_case(c))
                })
            })
            .collect();
        let count = enemies.len().max(1) as f32;
        for (k, &i) in enemies.iter().enumerate() {
            if range > 0.0 {
                let angle = (k as f32 / count) * std::f32::consts::TAU;
                let mech = &mut runtime.ai[i].mech;
                mech.position.x = at.x + range * angle.sin();
                mech.position.z = at.z + range * angle.cos();
                mech.position.y = at.y;
                let facing = (at.x - mech.position.x)
                    .atan2(at.z - mech.position.z)
                    .to_degrees();
                mech.heading_degrees = facing;
                mech.previous_heading_degrees = facing;
            }
        }
        let skills: Vec<String> = enemies
            .iter()
            .map(|&i| {
                let c = runtime.ai[i].config;
                format!(
                    "modulus {} far {} m skill {}",
                    c.fire_decision_modulus,
                    c.far_range / 100,
                    c.skill
                )
            })
            .collect();
        let whole = |m: &mercs_sim::mech::MechState| -> f32 {
            m.sections
                .iter()
                .map(|s| s.front_armor + s.rear_armor + s.internal)
                .sum()
        };
        let before = whole(&runtime.pilots[0].mech);
        let mut firing: Vec<Vec<bool>> = enemies
            .iter()
            .map(|&i| {
                runtime.ai[i]
                    .mech
                    .slots
                    .iter()
                    .map(|s| s.phase == SlotPhase::Firing)
                    .collect()
            })
            .collect();
        let mut shots = 0_u32;
        let mut died = None;
        let end = (seconds as f32 * SECOND) as i32;
        while runtime.tick < end {
            let _ = runtime.step(&idle);
            for (k, &i) in enemies.iter().enumerate() {
                for (j, slot) in runtime.ai[i].mech.slots.iter().enumerate() {
                    let now = slot.phase == SlotPhase::Firing;
                    if now && !firing[k].get(j).copied().unwrap_or(false) {
                        shots += 1;
                    }
                    if let Some(was) = firing[k].get_mut(j) {
                        *was = now;
                    }
                }
            }
            if died.is_none() && runtime.pilots[0].mech.destroyed {
                died = Some(runtime.tick as f32 / SECOND);
                break;
            }
        }
        let lost = before - whole(&runtime.pilots[0].mech);
        let nearest = enemies
            .iter()
            .map(|&i| {
                let p = runtime.ai[i].mech.position;
                (p.x - at.x).hypot(p.z - at.z) / 100.0
            })
            .fold(f32::INFINITY, f32::min);
        println!(
            "ia fight: {label}: {} enemy Mechs [{}], {seconds} s (player standing): shots {shots}, player lost {lost:.0} of {before:.0} armour+structure, died at {died:?} s, nearest enemy at the end {nearest:.0} m",
            enemies.len(),
            skills.join("; ")
        );
    }
}

/// **The remade sheets a generated world would draw** (lane wr12-ia1, item
/// 5): the 28 terrain-sheet keys the generator's 49 areas place (the read's
/// census, `per_key.csv`, with the areas that place each), matched as the
/// client matches a package (`world_assets.rs`, the `POLY` group's loop): a
/// package of that `POLY` whose `geometry_key` equals the key of the
/// archive's `POLY` of that name built in the scene basis. A package with
/// `only_scenes` is another scene's own and is left out for `ran0scn1`
/// (`world_assets::for_scene`). `IA_ROOTS` names the package roots, `;`
/// between them (the launcher's dry run's `MERCS_WORLD_ASSETS_DIR`).
#[test]
#[ignore = "needs MERCS_PRJ and IA_ROOTS"]
fn ia_remade_sheets() {
    const SHEETS: [(&str, &str); 28] = [
        ("TL1LINEB", "airport"),
        ("TL1LINEC", "airport"),
        ("TL1STRPQ", "airport"),
        ("TL1STRPR", "airport"),
        ("TL1STRPS", "airport"),
        ("TLAMTNBA", "black6 black7"),
        ("TLAMTNCA", "black5 black7"),
        ("TLAMTNDA", "black7"),
        ("TLAMTNHA", "black1"),
        ("TLAMTNHB", "black1"),
        ("TLAMTNHC", "black1"),
        ("TLAMTNHD", "black1"),
        ("TLAMTNKA", "black4 black5 black6"),
        ("TLAMTNLA", "black3"),
        ("TLAMTNLB", "black3"),
        ("TLAMTNLC", "black3"),
        ("TLAMTNMA", "black2"),
        ("TLAMTNMB", "black2"),
        ("TLBMESAA", "mesa3 mesa4 mesa7"),
        ("TLBMESAP", "mesa1"),
        ("TMBMESAE", "mesa5"),
        ("TMBMESAF", "mesa3 mesa9"),
        ("TMBMESAG", "mesa2 mesa6 mesa8"),
        ("T_1ABTRA", "abterra"),
        ("T_1ABTRB", "aaterra"),
        ("T_ASDUNA", "dunes"),
        ("T_ASDUNB", "dunes"),
        ("T_ASDUNC", "dunes"),
    ];
    let source = Source::open();
    let roots: Vec<std::path::PathBuf> = std::env::var("IA_ROOTS")
        .expect("IA_ROOTS")
        .split(';')
        .filter(|r| !r.trim().is_empty())
        .map(std::path::PathBuf::from)
        .collect();
    let dirs = mercs_session::sheet_package::found_dirs(&roots);
    // (POLY upper case) -> [(geometry key, only_scenes?, folder)]
    let mut packages: BTreeMap<String, Vec<(String, bool, String)>> = BTreeMap::new();
    for dir in &dirs {
        let Some(remake) = mercs_session::sheet_package::remake_of(dir) else {
            continue;
        };
        let (Some(poly), Some(key)) = (remake["poly"].as_str(), remake["geometry_key"].as_str())
        else {
            continue;
        };
        packages
            .entry(poly.to_ascii_uppercase())
            .or_default()
            .push((
                key.to_owned(),
                remake.get("only_scenes").is_some(),
                dir.display().to_string(),
            ));
    }
    println!(
        "ia remade: {} roots, {} package folders, {} POLY names",
        roots.len(),
        dirs.len(),
        packages.len()
    );
    let group = prj_directory::parse_group(&source.bytes, "POLY").expect("POLY");
    let (mut by_name, mut by_key) = (0, 0);
    for (name, areas) in SHEETS {
        let ids: Vec<u16> = group
            .symbols
            .iter()
            .filter(|s| s.name.eq_ignore_ascii_case(name))
            .map(|s| s.resource_id)
            .collect();
        let keys: Vec<String> = ids
            .iter()
            .filter_map(|id| group.resources.iter().find(|e| e.id == *id))
            .filter_map(|entry| prj_directory::resource_content(&source.bytes, entry).ok())
            .filter_map(|content| mercs_formats::poly::parse(content).ok())
            .map(|resource| {
                let mesh = mercs_assets::mesh::build(&resource, mercs_assets::scene::SCENE_BASIS);
                mercs_assets::geometry_key::geometry_key(&mesh)
            })
            .collect();
        let candidates = packages.get(name).cloned().unwrap_or_default();
        let shared: Vec<&(String, bool, String)> =
            candidates.iter().filter(|(_, only, _)| !only).collect();
        let matched: Vec<&&(String, bool, String)> =
            shared.iter().filter(|(k, _, _)| keys.contains(k)).collect();
        if !shared.is_empty() {
            by_name += 1;
        }
        if !matched.is_empty() {
            by_key += 1;
        }
        println!(
            "ia remade sheet {name} ({areas}): archive POLY {} (keys {}), packages by name {} ({} another scene's own), by name and key {}{}",
            ids.len(),
            keys.iter().map(|k| &k[..16]).collect::<Vec<_>>().join(" "),
            shared.len(),
            candidates.len() - shared.len(),
            matched.len(),
            matched
                .first()
                .map_or_else(String::new, |(_, _, dir)| format!(": {dir}"))
        );
    }
    println!(
        "ia remade sheets: of 28 keys, {by_name} have a package by name, {by_key} by name and geometry key"
    );
}

#[test]
#[ignore = "needs MERCS_PRJ and MW2SHELL.DLL beside it"]
#[allow(clippy::too_many_lines)]
fn ia_generator_census() {
    let source = Source::open();
    let seeds = env_number("IA_SEEDS", 600);
    let full_every = env_number("IA_FULL_EVERY", 10).max(1);
    let base = mercs_assets::mission_runtime::bwd_resources(&source.bytes);
    let rules = FlightRules::of(Ruleset::ENHANCED);
    let repairs = mercs_session::world_repair::options(&rules);
    let templates: Vec<(usize, usize, Vec<u8>)> = (0..10)
        .flat_map(|f| (1..=3).map(move |s| (f, s)))
        .filter_map(|(f, s)| {
            source
                .random_bwd(&format!("mis{f}scn{s}"))
                .map(|b| (f, s, b))
        })
        .collect();
    let mut refusals = Vec::new();
    let mut unrepeatable = Vec::new();
    let mut unassembled = Vec::new();
    let mut by_kind: BTreeMap<String, (u32, u32, u32)> = BTreeMap::new();
    let mut by_template: BTreeMap<String, u32> = BTreeMap::new();
    let mut environments: BTreeMap<String, u32> = BTreeMap::new();
    let mut years: BTreeMap<i32, u32> = BTreeMap::new();
    let mut enemies: BTreeMap<usize, u32> = BTreeMap::new();
    let mut collisions = BTreeSet::new();
    let mut hashes = BTreeSet::new();
    let (mut full, mut relief_rows) = (0, BTreeMap::<String, u32>::new());
    let started_at = std::time::Instant::now();
    // `IA_SEED_STRIDE` spreads the seeds over the stream (seed `i * stride`,
    // wrapping): a small seed's first draw is small, so seeds 1 to 600 all
    // draw the year 3044.
    let stride = env_number("IA_SEED_STRIDE", 1).max(1);
    for (place, seed) in (1..=seeds).map(|i| (i, i.wrapping_mul(stride))) {
        let first = generate("RAN0CAM1", -1, seed, &source);
        let generated = match first {
            Ok(generated) => generated,
            Err(why) => {
                println!("ia refusal: seed {seed}: {why}");
                refusals.push((seed, why));
                continue;
            }
        };
        let again = generate("RAN0CAM1", -1, seed, &source).expect("the same seed again");
        let hash = fnv(&generated.resources);
        if hash != fnv(&again.resources) || generated != again {
            unrepeatable.push(seed);
        }
        hashes.insert(hash);
        let kind = generated
            .briefing
            .split(" \u{2014} ")
            .next()
            .unwrap_or("?")
            .to_owned();
        let scene_bytes = &generated.resources["ran0scn1"];
        let template = templates
            .iter()
            .find(|(_, _, b)| b == scene_bytes)
            .map_or("?".to_owned(), |(f, s, _)| format!("mis{f}scn{s}"));
        *by_template.entry(template.clone()).or_default() += 1;
        *years.entry(generated.year).or_default() += 1;
        let world = &generated.resources["randwld1"];
        let environment = world
            .windows(4)
            .position(|w| w == b"plt1")
            .and_then(|at| at.checked_sub(4).map(|s| &world[s..at]))
            .map_or("?".to_owned(), |p| String::from_utf8_lossy(p).into_owned());
        *environments.entry(environment.clone()).or_default() += 1;
        for name in generated.resources.keys() {
            if base.contains_key(name) {
                collisions.insert(name.clone());
            }
        }
        let mut resources = base.clone();
        resources.extend(generated.resources.clone());
        let closure = mercs_assets::mission_runtime::closure_of(&resources, "ran0scn1");
        let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
        groups.formation_frame = rules.formation_frame;
        let assembled = mercs_assets::mission_runtime::assemble(
            &source.bytes,
            &closure,
            &groups,
            &assembly::catalog,
            assembly::stand_ins(&rules),
        );
        let entry = by_kind.entry(kind.clone()).or_default();
        entry.0 += 1;
        match &assembled {
            Some((_, report)) => {
                entry.1 += 1;
                let ai = report.actors_live.saturating_sub(1);
                *enemies.entry(ai).or_default() += 1;
                println!(
                    "ia seed {seed}: {kind}, {template}, year {}, env {environment}, {} actors, player {} / {}, hash {hash:016x}",
                    generated.year,
                    report.actors_live,
                    report.player_chassis,
                    report.player_configuration
                );
            }
            None => {
                println!("ia unassembled: seed {seed}: {kind} {template}");
                unassembled.push(seed);
            }
        }
        // `start_on` lays its overlay under the archive, so a generated name
        // the archive also holds would fly the archive's: skipped and said.
        let collides = generated
            .resources
            .keys()
            .any(|name| base.contains_key(name));
        if collides && place % full_every == 0 {
            println!("ia full skipped: seed {seed}: a generated name is the archive's too");
        }
        if assembled.is_some() && !collides && place % full_every == 0 {
            let started = assembly::start_on(
                &source.bytes,
                &generated.resources,
                &["ran0scn1".to_owned()],
                None,
                &rules,
                repairs,
                &[mercs_assets::mission_runtime::Occupant::Pilot],
                &mut (),
            );
            if let Some(mut started) = started {
                entry.2 += 1;
                full += 1;
                let relief = assembly::install_world(
                    &started.world,
                    &mut started.runtime,
                    &started.report,
                    &started.closure,
                    &started.scene,
                    &rules,
                );
                let row = relief.relief_row.unwrap_or_else(|| "none".to_owned());
                println!(
                    "ia full seed {seed}: scene {} world faces {}, relief row {row}",
                    started.scene,
                    started.world.faces.len()
                );
                *relief_rows.entry(row).or_default() += 1;
            } else {
                println!("ia full unassembled: seed {seed}");
            }
        }
    }
    println!(
        "ia census: {seeds} seeds in {:.1} s",
        started_at.elapsed().as_secs_f64()
    );
    for (kind, (generated, assembled, full)) in &by_kind {
        println!("ia kind {kind}: generated {generated}, assembled {assembled}, full start {full}");
    }
    println!("ia templates drawn: {by_template:?}");
    println!("ia years drawn: {years:?}");
    println!(
        "ia environments drawn: {} distinct: {environments:?}",
        environments.len()
    );
    println!("ia AI actors per mission: {enemies:?}");
    println!("ia relief rows over {full} full starts: {relief_rows:?}");
    println!("ia names the archive also holds (the overlay wins): {collisions:?}");
    println!(
        "ia distinct hashes {} of {} generated",
        hashes.len(),
        seeds as usize - refusals.len()
    );
    println!("ia refusals {refusals:?}");
    println!("ia unrepeatable {unrepeatable:?}");
    println!("ia unassembled {unassembled:?}");
    assert!(
        unrepeatable.is_empty(),
        "the same seed twice gave another mission"
    );
}
