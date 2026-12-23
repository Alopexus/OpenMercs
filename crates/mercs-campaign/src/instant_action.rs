//! **Instant Action's engine half** (ADR 0274; lane wr12-ia1): from a setup
//! record (the two lances, the mission type, the difficulty, the planet and
//! a seed) to a [`Launch`] the session starts like a career's, with no pay,
//! no save and no career. The page that fills the record is not here.
//!
//! What the original's shell does (`MW2SHELL.DLL`, the 16-bit Titanium
//! image; the read `ia-read.md` of lane wr11-ia-read, and the decompiled
//! functions beside it). **Seen** unless marked:
//!
//! - INSTANT ACTION forces scenario `ran0scn1` (`0x1006CBB4`); the screen's
//!   init calls the career's generator `0x1004F490` directly, year `-1`
//!   (drawn 3044..=3054), both pays 0, and the Mission Parameters record's
//!   type, difficulty and planet ([`random_contract::Inputs`]).
//! - Then `0x10053192` and `0x10052829` write the two lances over the
//!   generator's stars: `userstar` with the player's (points 0 to 2) and
//!   every `en0Nstar` with the **same** enemy lance (points 3 to 5), so each
//!   generated group becomes a copy of it (that a two-group template flies two
//!   copies is *inferred*; not flown).
//! - A **random** enemy point `k` takes the chassis of the generator's first
//!   group's member `k`; when that group has fewer members, the point is
//!   empty (`0x10053192` reads record `+0x28 + 16k`). Its variant is the
//!   chassis's standard one, `xxx00std`, which is what the generator wrote
//!   (*inferred*: the shell passes no variant). The generator's pools hold the
//!   aerospace fighters, so a random point can be one ([`chassis_drawn`]).
//! - Every picked enemy's attribute row comes from the **game's** difficulty
//!   (`mw2dif.cfg` byte `+5`): EASY row 7, MEDIUM row 6, HARD row 5
//!   (`0x10052829`, base `0x100B78C0` = 8). The Mission Parameters
//!   difficulty sets only the generator's own rows, which this overwrite
//!   discards, so in the original **it changes nothing that flies**
//!   (*inferred* from the code). Built as [`EnemySkill::Game`], the lever's.
//!
//! **The departure, both presets** (the owner, checklist 10 E3, "Enhanced
//! and Classic, lets get it working properly"): by default the enemy lance
//! takes the row the generator would have given its own Mechs for the
//! page's difficulty ([`EnemySkill::Page`]): EASY row 7 (the generator's 6
//! one lower, [`PAGE_EASY_ROW`]), MEDIUM row 5, HARD row 1, each later
//! group one row on. The row's five fields reach the
//! simulation's AI as its firing cadence, its three ranges and its skill byte
//! (`mercs_sim::ai::AiConfiguration`), and row 1 is the strongest on every
//! one. The game's difficulty still scales every actor's armour, as in a
//! career.
//! - The player's lance is group 0, attribute row 0 (`0x10052540` zeroes the
//!   row for group 0), slot 7 the point, labelled `MechWarrior`, `Friend 1`,
//!   `Friend 2` (the `.data` star tables at `0x100BB5B0`). The enemy lance's
//!   labels are `Enemy 1` to `Enemy 3` (`0x100BB6C8`; the install tree's
//!   residue `en01star` agrees). Whether the shell copies a roster pilot's
//!   attributes over a matching Mech here (`0x10052540`'s `param_7`) is
//!   **not established**; this builds without it.
//! - No pay and no save: the career save is skipped in mode 2, and the shell
//!   returns straight to the Instant Action screen (`0x10043178`).
//!
//! **The departure, Instant Action's alone**: the original seeds the stream
//! with the clock and shows no seed. This shows one and mixes it before use
//! ([`mix_seed`]), so a typed seed gives the same mission on every machine
//! and small seeds spread over the years. A career's seeds are not mixed.

use crate::career::{ATTRIBUTE_SLOTS, LanceSlot, Launch, Mech};
use crate::catalog::{CHASSIS, Chassis};
use crate::personnel::{DEFAULT_ATTRIBUTES, DIFFICULTY_SEED};
use crate::progression::ResourceSource;
use crate::random_contract::{self, Generated, Inputs};
use crate::ruleset::Ruleset;

/// The definition Instant Action generates under: digit 0, so the scene is
/// `ran0scn1` (`0x1006CBB4`; record `+0x00`).
pub const DEFINITION: &str = "RAN0CAM1";
/// The scene the generated mission flies.
pub const SCENE: &str = "ran0scn1";
/// Points a lance: the player's 0 to 2, the enemy's 3 to 5.
pub const LANCE_POINTS: usize = 3;
/// The chassis the screen cycles: rows 0 to 61 of the shell's table, Battle
/// Suit to Kodiak (the lab's count fixed at 62 in mode 2).
pub const CHASSIS_COUNT: usize = 62;

/// One enemy point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnemyPick {
    /// The original's `-2`: the generator's own draw for this point.
    Random,
    /// A configuration, `xxxNNstd` or a lab design the source holds.
    Mech(String),
    /// No Mech at this point (the original's none, offered for the enemy's
    /// points two and three): the point stays empty, and a later random
    /// point still takes its own member of the generator's first group.
    Empty,
}

/// **The setup record**: what the Instant Action page fills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    /// The player's lance, 1 to 3 configurations; the first is his own.
    pub player: Vec<String>,
    /// The enemy lance, 1 to 3 points.
    pub enemy: Vec<EnemyPick>,
    /// [`Inputs::mission`]: 0 drawn, 1 search and destroy, 2 defend, 3 recon.
    pub mission: u8,
    /// [`Inputs::difficulty`]: 0 (as 2), 1 easy, 2 medium, 3 hard.
    pub difficulty: u8,
    /// [`Inputs::planet`]: `None` drawn, else 0..15 of the catalog's planets.
    pub planet: Option<usize>,
    /// The seed the player sees and types; mixed before use ([`mix_seed`]).
    pub seed: u32,
}

/// **A setup turned into a mission**: the launch to fly and what the page
/// shows of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mission {
    /// The launch: the generated mission, the player's lance, scene
    /// [`SCENE`]. Fly it outside any career: nothing settles or saves.
    pub launch: Launch,
    /// The seed the generator ran from ([`mix_seed`] of the typed one).
    pub stream_seed: u32,
    /// The enemy lance as written, by point: `None` for a random point the
    /// generator's first group left empty.
    pub enemy: Vec<Option<String>>,
}

/// **The typed seed, mixed** (ADR 0274, a departure for the owner's word):
/// the finaliser of MurmurHash3 (`fmix32`) over the seed plus the golden
/// ratio's 32 bits, all in wrapping `u32` arithmetic. Fixed: never change
/// it, or every seed a player wrote down flies another mission.
#[must_use]
pub const fn mix_seed(typed: u32) -> u32 {
    let mut h = typed.wrapping_add(0x9e37_79b9);
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

/// The enemy's attribute row for the game's difficulty (`mw2dif.cfg` `+5`:
/// 0 EASY, 1 MEDIUM, 2 HARD): `8 - 1`, `8 - 2`, `8 - 3`, anything else
/// `8 - 2` (`0x10052829`).
#[must_use]
pub const fn enemy_row(game_difficulty: u8) -> usize {
    match game_difficulty {
        0 => 7,
        2 => 5,
        _ => 6,
    }
}

/// **The page's EASY starts at row 7** (lane wr13-ia3, ADR 0274 amended),
/// the original's own EASY row ([`enemy_row`]`(0)`), one below the
/// generator's 6: in the staged fight (`ia_census.rs`, 36 seeds) it is the
/// lowest first row whose enemy still closes and fires as often as at
/// MEDIUM; row 8 for every group walked off without a shot in 11 of 36.
pub const PAGE_EASY_ROW: usize = 7;

/// **Whose difficulty sets the enemy lance's pilots** (ADR 0274, amended).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemySkill {
    /// The default, a departure in both presets: the page's difficulty (the
    /// record's [`Setup::difficulty`]) through the generator's own rows,
    /// [`random_contract::first_skill_row`], but EASY from
    /// [`PAGE_EASY_ROW`], each later group one row on, bounded to 1..=8.
    Page,
    /// The original's, and what flew before the owner's word: the game's
    /// difficulty (0 EASY, 1 MEDIUM, 2 HARD) gives every group the row
    /// [`enemy_row`]; the page's difficulty changes nothing that flies.
    Game(u8),
    /// Group 1 on row `first`, each later group `step` rows on, bounded to
    /// 1..=8, whatever the difficulty: the fight instrument's candidates
    /// (`ia_census.rs`, `IA_FIGHT_ROWS`).
    Rows { first: usize, step: usize },
}

impl EnemySkill {
    /// The attribute row of the enemy lance's copy in group `group` (1 for
    /// `en01star`) under the record's `difficulty`.
    #[must_use]
    pub const fn row(self, difficulty: u8, group: usize) -> usize {
        match self {
            Self::Page => {
                let first = if difficulty == 1 {
                    PAGE_EASY_ROW
                } else {
                    random_contract::first_skill_row(difficulty)
                };
                let row = first + group.saturating_sub(1);
                if row > 8 { 8 } else { row }
            }
            Self::Game(level) => enemy_row(level),
            Self::Rows { first, step } => {
                let row = first + step * group.saturating_sub(1);
                if row > 8 {
                    8
                } else if row < 1 {
                    1
                } else {
                    row
                }
            }
        }
    }
}

/// The deploy chain's block with no person over it (`0x10052540`): the row's
/// five, zero, zero, the point; a negative slot from the default table.
fn attributes(row: usize, point: usize) -> [i16; ATTRIBUTE_SLOTS] {
    let mut block = [0_i16; ATTRIBUTE_SLOTS];
    block[..5].copy_from_slice(&DIFFICULTY_SEED[row.min(8)]);
    block[7] = point as i16;
    for (slot, fallback) in block.iter_mut().zip(DEFAULT_ATTRIBUTES) {
        if *slot < 0 {
            *slot = fallback;
        }
    }
    block
}

/// The chassis row of a configuration among the 62 the screen offers.
fn chassis_of(configuration: &str) -> Result<&'static Chassis, String> {
    let key = configuration.get(..3).unwrap_or_default();
    CHASSIS[..CHASSIS_COUNT]
        .iter()
        .find(|row| row.key.eq_ignore_ascii_case(key))
        .ok_or_else(|| format!("{configuration} is not one of Instant Action's 62 chassis."))
}

/// The chassis row a random point's prefix finds: the first of the whole
/// 71-row table whose key matches, as `0x10052540` scans it. The generator's
/// pools hold the aerospace fighters (`aro`, rows 62 to 69), so a random point
/// can be one, and it takes row 62's stem, the Stuka's, whichever fighter
/// the generator drew (*inferred* from the scan; not flown).
fn chassis_drawn(configuration: &str) -> Result<&'static Chassis, String> {
    let key = configuration.get(..3).unwrap_or_default();
    CHASSIS
        .iter()
        .find(|row| row.key.eq_ignore_ascii_case(key))
        .ok_or_else(|| format!("{configuration} is not in the shell's chassis table."))
}

/// The configurations of the generator's first group, in member order
/// (record `+0x28`, `+0x38`, `+0x48`).
fn first_group(generated: &Generated) -> Vec<String> {
    let Some(bytes) = generated.resources.get("en01star") else {
        return Vec::new();
    };
    let Ok(file) = mercs_formats::bwd::parse(bytes) else {
        return Vec::new();
    };
    mercs_formats::bwd::actor_spawn_records(bytes, &file)
        .map(|records| records.into_iter().map(|r| r.configuration_name).collect())
        .unwrap_or_default()
}

/// **The entry point**: a setup record to a mission. `skill` says whose
/// difficulty sets the enemy lance's attribute rows: the page's
/// ([`EnemySkill::Page`], the default) or the game's own level as the
/// original's does ([`EnemySkill::Game`]). Refuses, with a reason a
/// page can show, a lance of no Mech or more than three, a configuration the
/// source cannot build or that is not one of the 62 chassis, and every input
/// the generator refuses.
pub fn build(
    setup: &Setup,
    skill: EnemySkill,
    source: &impl ResourceSource,
    ruleset: Ruleset,
) -> Result<Mission, String> {
    if !(1..=LANCE_POINTS).contains(&setup.player.len()) {
        return Err("Your lance needs one to three Mechs.".into());
    }
    if !(1..=LANCE_POINTS).contains(&setup.enemy.len()) {
        return Err("The enemy lance needs one to three Mechs.".into());
    }
    let checked = |configuration: &str| -> Result<(&'static Chassis, _), String> {
        let chassis = chassis_of(configuration)?;
        let config = source
            .mek(configuration)
            .ok_or_else(|| format!("{configuration} is not a configuration this archive holds."))?;
        Ok((chassis, config))
    };
    let mut player = Vec::new();
    for configuration in &setup.player {
        player.push((configuration.to_ascii_lowercase(), checked(configuration)?));
    }
    for pick in &setup.enemy {
        if let EnemyPick::Mech(configuration) = pick {
            checked(configuration)?;
        }
    }
    let stream_seed = mix_seed(setup.seed);
    let inputs = Inputs {
        year: -1,
        mission: setup.mission,
        difficulty: setup.difficulty,
        planet: setup.planet,
    };
    let mut generated = random_contract::generate_with(DEFINITION, &inputs, stream_seed, source)?;
    let drawn = first_group(&generated);
    let enemy: Vec<Option<String>> = setup
        .enemy
        .iter()
        .enumerate()
        .map(|(point, pick)| match pick {
            EnemyPick::Mech(configuration) => Some(configuration.to_ascii_lowercase()),
            EnemyPick::Random => drawn.get(point).map(|c| c.to_ascii_lowercase()),
            EnemyPick::Empty => None,
        })
        .collect();
    let labels = ["Enemy 1", "Enemy 2", "Enemy 3"];
    let mut picked = Vec::new();
    for (point, (configuration, pick)) in enemy.iter().zip(&setup.enemy).enumerate() {
        if let Some(configuration) = configuration {
            let chassis = match pick {
                EnemyPick::Mech(_) => chassis_of(configuration)?,
                EnemyPick::Random | EnemyPick::Empty => chassis_drawn(configuration)?,
            };
            picked.push((point, chassis.stem, configuration.as_str(), labels[point]));
        }
    }
    if picked.is_empty() {
        return Err("The enemy lance has no Mech.".into());
    }
    // Every star the generated world includes becomes a copy of the lance,
    // its pilots on the row `skill` gives that group.
    let stars: Vec<String> = generated
        .resources
        .keys()
        .filter(|name| name.len() == 8 && name.starts_with("en") && name.ends_with("star"))
        .cloned()
        .collect();
    for name in stars {
        let group: usize = name[2..4].parse().map_err(|_| format!("{name}?"))?;
        let row = skill.row(setup.difficulty, group);
        let members: Vec<_> = picked
            .iter()
            .map(|&(point, stem, configuration, label)| {
                (point, stem, configuration, label, attributes(row, point))
            })
            .collect();
        generated
            .resources
            .insert(name, random_contract::lance_star(group, &members));
    }
    let names = ["MechWarrior", "Friend 1", "Friend 2"];
    let year = generated.year;
    let slots: Vec<LanceSlot> = player
        .into_iter()
        .enumerate()
        .map(|(point, (designation, (chassis, config)))| LanceSlot {
            mech: Mech {
                identity: None,
                chassis_key: chassis.key.to_owned(),
                designation,
                era_year: year,
                technology_base: chassis.technology_base,
                assigned_crew: None,
                pending_change: false,
                lab_committed: false,
                config,
                repair_levels: None,
                repair_config: None,
                group_fire: Default::default(),
                weapon_sets: Default::default(),
                damaged_parts: Default::default(),
            },
            person: None,
            person_name: names[point].to_owned(),
            attributes: attributes(0, point),
            livery: None,
        })
        .collect();
    let mut slots = slots.into_iter();
    let first = slots.next().ok_or("Your lance needs one to three Mechs.")?;
    Ok(Mission {
        launch: Launch {
            generated: Some(generated),
            crest: None,
            scene: SCENE.to_owned(),
            player: first,
            lance: slots.collect(),
            aerotech: None,
            star_index: 0,
            ruleset,
        },
        stream_seed,
        enemy,
    })
}
