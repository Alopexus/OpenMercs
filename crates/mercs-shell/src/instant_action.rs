//! **Instant Action's setup page** (ADR 0274; lane wr12-iapage): the record
//! the page fills, the presses that fill it, and LAUNCH, which hands
//! [`mercs_campaign::instant_action::build`]'s launch to the mission. The
//! client draws it beside the title: **the title's INSTANT ACTION opens it by
//! default, in both presets** (the owner, 2026-12-11: "Yes, the default"),
//! and the lever [`LEVER`]`=bet1scn1` puts back what the button flew before
//! (`bet1scn1`).
//!
//! The original's two screens (the read `ia-read.md`, part 1): six points
//! cycling a chassis and its variant, your lance's point 0 always a Mech,
//! the enemy's each random or a Mech; and Mission Parameters, the mission
//! type, the difficulty and the planet. Here they are one page, and a seed
//! the original never showed (ADR 0274's departure).
//!
//! The record is kept while the shell lives: BACK hides the page, and a flown
//! mission returns to it as it was, its seed included, so it can be flown
//! again. Opening the page from the main menu draws a new seed, as ROLL does
//! (the original rolls a new mission on every return).

use mercs_campaign::career::Launch;
use mercs_campaign::catalog::CHASSIS;
use mercs_campaign::instant_action::{self as engine, EnemyPick, EnemySkill, LANCE_POINTS, Setup};
use mercs_campaign::progression::ResourceSource;
use mercs_campaign::ruleset::{Difficulty, Ruleset};

/// The lever: `MERCS_INSTANT_ACTION=bet1scn1` makes the title's INSTANT
/// ACTION fly `bet1scn1` as before; unset, `setup` (last night's word for
/// the page) or anything else, the button opens the page.
pub const LEVER: &str = "MERCS_INSTANT_ACTION";

/// Whether the title's INSTANT ACTION opens the page (the default), for
/// the lever's value.
#[must_use]
pub fn opens_page_for(value: Option<&str>) -> bool {
    !value.is_some_and(|value| value.trim().eq_ignore_ascii_case("bet1scn1"))
}

/// [`opens_page_for`] of the process's [`LEVER`].
#[must_use]
pub fn opens_page() -> bool {
    opens_page_for(std::env::var(LEVER).ok().as_deref())
}

/// The difficulty's lever: `MERCS_INSTANT_ACTION_DIFFICULTY=original` puts
/// back the original's (and the flown build's) enemy skill, the game's
/// difficulty, with the page's changing nothing that flies
/// ([`EnemySkill::Game`]). Unset or anything else, the page's difficulty
/// sets it ([`EnemySkill::Page`]).
pub const DIFFICULTY_LEVER: &str = "MERCS_INSTANT_ACTION_DIFFICULTY";

/// Whether [`DIFFICULTY_LEVER`]'s value asks for the original's.
#[must_use]
pub fn original_difficulty_for(value: Option<&str>) -> bool {
    value.is_some_and(|value| value.trim().eq_ignore_ascii_case("original"))
}

fn original_difficulty() -> bool {
    original_difficulty_for(std::env::var(DIFFICULTY_LEVER).ok().as_deref())
}

/// **The default Mech**: the Timber Wolf's standard configuration, not the
/// original's Battle Suit (chassis row 0, which no player picks to fly a
/// lance): the Mech of the game's box and the series, a heavy that can
/// carry a random lance alone (ADR 0274, amended).
pub const DEFAULT_MECH: &str = "tbr00std";

/// The mission types, the record's [`Setup::mission`] values.
pub const MISSIONS: [(u8, &str); 4] = [
    (0, "RANDOM"),
    (1, "SEARCH AND DESTROY"),
    (2, "DEFEND"),
    (3, "RECON"),
];

/// The original's three difficulties ([`Setup::difficulty`]); its default,
/// 0, is built as MEDIUM, so the page starts there.
pub const DIFFICULTIES: [(u8, &str); 3] = [(1, "EASY"), (2, "MEDIUM"), (3, "HARD")];

/// What the page says under the difficulty: the enemy pilots' skill
/// (ADR 0274, amended).
pub const DIFFICULTY_NOTE: &str = "Sets enemy skill. Adjust armour in Options.";

/// What it said before, and says under [`DIFFICULTY_LEVER`]`=original`.
pub const DIFFICULTY_NOTE_ORIGINAL: &str =
    "Enemy skill follows Options. This setting has no effect.";

/// The note the page shows under the difficulty, for the lever.
#[must_use]
pub fn difficulty_note() -> &'static str {
    if original_difficulty() {
        DIFFICULTY_NOTE_ORIGINAL
    } else {
        DIFFICULTY_NOTE
    }
}

/// **Whose difficulty sets the enemy's pilots at LAUNCH**: the page's, or
/// under [`DIFFICULTY_LEVER`]`=original` the game's (Options: EASY 0, MEDIUM
/// 1, HARD 2).
#[must_use]
pub fn enemy_skill(game_difficulty: Difficulty) -> EnemySkill {
    if original_difficulty() {
        EnemySkill::Game(match game_difficulty {
            Difficulty::Easy => 0,
            Difficulty::Hard => 2,
            _ => 1,
        })
    } else {
        EnemySkill::Page
    }
}

/// What the page says under the seed.
pub const SEED_NOTE: &str = "Reuse the seed and settings to replay. Roll for a new mission.";

/// **Whether Instant Action's lists offer a configuration** (ADR 0274,
/// amended 2026-12-21): what the original's own list offered, by the name
/// after the chassis's three letters: `NNstd` with `NN` from `00` to `49`
/// (its `%s%02dstd`), and an add-on's variant (`z` and the add-on's
/// four-character code, as `tbrzkeel`). The same rule for every chassis.
/// The census of 2026-12-21 found every other configuration the 62 chassis
/// hold to be one the archive keeps for its own missions or never finished,
/// and the lists leave all of them out (92 of 219): the training ones
/// (`NNtrn`, such as `tbr00trn`, "TRAINING CONFIG 1", no weapons), `fastd`
/// and `fbstd` to `fdstd` (the standard Mech again, or one heat sink or slot
/// apart), `50std` to `53std` (campaign opponents' lighter loads;
/// `jen51std` has no armour or weapons), `01afu` (movement 0) and `00spc`
/// (the Elemental's two-weapon load). No chassis is left without one: each
/// holds its `00std`.
#[must_use]
pub fn offered(configuration: &str) -> bool {
    let Some(tail) = configuration.get(3..) else {
        return false;
    };
    let bytes = tail.as_bytes();
    let standard = tail.len() == 5
        && bytes[..2].iter().all(u8::is_ascii_digit)
        && bytes[0] <= b'4'
        && tail[2..].eq_ignore_ascii_case("std");
    let add_on = tail.len() == 5 && bytes[0].eq_ignore_ascii_case(&b'z');
    standard || add_on
}

/// A chassis the page offers, with the configurations the source holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChassisChoice {
    /// The shell's three-letter key.
    pub key: String,
    /// The chassis's stem (`timbrwlf`); the client names it from its own
    /// table (a configuration's own name is its variant's, "Primary Config").
    pub name: String,
    pub tonnage: i32,
    /// The configurations the lists offer ([`offered`]), the standard one
    /// first: what the cycles and the selector step through.
    pub variants: Vec<String>,
    /// The configurations the source holds that the lists leave out. No
    /// cycle or list reaches one; a point holds one only as the base of a
    /// player's saved design ([`SetupPage::point_of`]), and its index in a
    /// [`Point::Mech`] follows [`Self::variants`].
    pub unlisted: Vec<String>,
}

impl ChassisChoice {
    /// The configuration at a [`Point::Mech`]'s index: an offered one, then
    /// an unlisted one.
    #[must_use]
    pub fn configuration(&self, variant: usize) -> Option<&str> {
        self.variants
            .iter()
            .chain(&self.unlisted)
            .nth(variant)
            .map(String::as_str)
    }
}

/// One point of a lance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Point {
    /// No Mech (your lance's points 1 and 2, the enemy's 2 and 3).
    Empty,
    /// The generator's draw (the enemy's).
    Random,
    /// An index into [`SetupPage::roster`] and its variants.
    Mech { chassis: usize, variant: usize },
}

/// What the last LAUNCH built, for the page to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    pub seed: u32,
    pub year: i32,
    pub briefing: String,
    /// The enemy lance as written, by point.
    pub enemy: Vec<Option<String>>,
}

/// **The page's record and what it shows.**
#[derive(Debug, Clone, PartialEq)]
pub struct SetupPage {
    /// Shown beside the title. BACK clears it and keeps the record.
    pub open: bool,
    pub roster: Vec<ChassisChoice>,
    /// The catalog's fifteen, in its order (the record's planet index).
    pub planets: Vec<String>,
    pub player: [Point; LANCE_POINTS],
    pub enemy: [Point; LANCE_POINTS],
    pub mission: u8,
    pub difficulty: u8,
    pub planet: Option<usize>,
    /// The typed seed, as shown (never the mixed one).
    pub seed: u32,
    /// The seed field's text.
    pub seed_text: String,
    /// The point the preview shows: 0 to 2 yours, 3 to 5 the enemy's.
    pub selected: usize,
    /// Why the last LAUNCH or the seed field was refused, until the next
    /// change.
    pub refusal: Option<String>,
    pub built: Option<Built>,
}

impl SetupPage {
    /// The page as it first opens: the roster of what `source` holds among
    /// `configurations`, the default Mech alone in your lance, three random
    /// enemies, every parameter at the original's default, and `seed`.
    pub fn new<'a>(
        source: &impl ResourceSource,
        configurations: impl IntoIterator<Item = &'a str>,
        seed: u32,
    ) -> Self {
        let configurations: Vec<String> = configurations
            .into_iter()
            .map(str::to_ascii_lowercase)
            .collect();
        let roster: Vec<ChassisChoice> = CHASSIS[..engine::CHASSIS_COUNT]
            .iter()
            .filter_map(|row| {
                let mut held: Vec<String> = configurations
                    .iter()
                    .filter(|c| c.len() == 8 && c.starts_with(row.key) && source.mek(c).is_some())
                    .cloned()
                    .collect();
                held.sort_by_key(|c| (!c.ends_with("00std"), c.clone()));
                let (variants, unlisted): (Vec<String>, Vec<String>) =
                    held.into_iter().partition(|c| offered(c));
                if variants.is_empty() {
                    return None;
                }
                Some(ChassisChoice {
                    key: row.key.to_owned(),
                    name: row.stem.to_owned(),
                    tonnage: row.tonnage,
                    variants,
                    unlisted,
                })
            })
            .collect();
        let default = roster
            .iter()
            .position(|c| c.variants.iter().any(|v| v == DEFAULT_MECH))
            .map_or(Point::Empty, |chassis| Point::Mech {
                chassis,
                variant: roster[chassis]
                    .variants
                    .iter()
                    .position(|v| v == DEFAULT_MECH)
                    .unwrap_or(0),
            });
        let default = match default {
            Point::Empty if !roster.is_empty() => Point::Mech {
                chassis: 0,
                variant: 0,
            },
            other => other,
        };
        Self {
            open: true,
            roster,
            planets: source
                .random_catalog()
                .map(|catalog| catalog.planets.clone())
                .unwrap_or_default(),
            player: [default, Point::Empty, Point::Empty],
            enemy: [Point::Random; LANCE_POINTS],
            mission: 0,
            difficulty: 2,
            planet: None,
            seed,
            seed_text: seed.to_string(),
            selected: 0,
            refusal: None,
            built: None,
        }
    }

    /// A point by its page index: 0 to 2 yours, 3 to 5 the enemy's.
    #[must_use]
    pub fn point(&self, index: usize) -> Point {
        if index < LANCE_POINTS {
            self.player[index]
        } else {
            self.enemy[index - LANCE_POINTS]
        }
    }

    /// The configuration a point flies, when it is a Mech.
    #[must_use]
    pub fn configuration(&self, point: Point) -> Option<&str> {
        match point {
            Point::Mech { chassis, variant } => self.roster.get(chassis)?.configuration(variant),
            _ => None,
        }
    }

    /// **The point that flies a configuration**, offered or unlisted (the
    /// base of a player's saved design); `None` for one the roster does
    /// not hold.
    #[must_use]
    pub fn point_of(&self, configuration: &str) -> Option<Point> {
        self.roster.iter().enumerate().find_map(|(chassis, c)| {
            c.variants
                .iter()
                .chain(&c.unlisted)
                .position(|v| v.eq_ignore_ascii_case(configuration))
                .map(|variant| Point::Mech { chassis, variant })
        })
    }

    /// What a point's row says: the Mech's name (by `name`, given the
    /// configuration, else the stem) and tons, or its state.
    #[must_use]
    pub fn label(&self, point: Point, name: impl Fn(&str) -> Option<String>) -> String {
        match point {
            Point::Empty => "NONE".into(),
            Point::Random => "RANDOM".into(),
            Point::Mech { chassis, .. } => {
                match (self.roster.get(chassis), self.configuration(point)) {
                    (Some(c), Some(configuration)) => format!(
                        "{} ({} T)",
                        name(configuration)
                            .unwrap_or_else(|| c.name.clone())
                            .to_uppercase(),
                        c.tonnage
                    ),
                    _ => "?".into(),
                }
            }
        }
    }

    fn changed(&mut self, index: usize) {
        self.selected = index;
        self.refusal = None;
    }

    /// **The chassis cycle** of a point, as the original's prev and next:
    /// your point 0 through the Mechs; your points 1 and 2 through NONE and
    /// the Mechs; the enemy's point 1 through RANDOM and the Mechs, its
    /// points 2 and 3 through RANDOM, NONE and the Mechs. A new chassis
    /// starts on its standard configuration.
    pub fn cycle_chassis(&mut self, index: usize, step: i32) {
        let head: &[Point] = match index {
            0 => &[],
            1 | 2 => &[Point::Empty],
            3 => &[Point::Random],
            _ => &[Point::Random, Point::Empty],
        };
        let count = head.len() + self.roster.len();
        if count == 0 || index >= 2 * LANCE_POINTS {
            return;
        }
        let current = match self.point(index) {
            Point::Mech { chassis, .. } => head.len() + chassis,
            other => head.iter().position(|p| *p == other).unwrap_or(0),
        };
        let next = (current as i64 + i64::from(step)).rem_euclid(count as i64) as usize;
        let point = head.get(next).copied().unwrap_or_else(|| Point::Mech {
            chassis: next - head.len(),
            variant: 0,
        });
        self.set_point(index, point);
    }

    /// The variant cycle of a Mech point, through its chassis's offered
    /// configurations. From an unlisted one (a saved design's base) the
    /// next is the first and the previous the last.
    pub fn cycle_variant(&mut self, index: usize, step: i32) {
        if let Point::Mech { chassis, variant } = self.point(index) {
            let count = self.roster[chassis].variants.len() as i64;
            let at = match variant as i64 {
                at if at < count => at,
                _ if step > 0 => count - 1,
                _ => 0,
            };
            let variant = (at + i64::from(step)).rem_euclid(count) as usize;
            self.set_point(index, Point::Mech { chassis, variant });
        }
    }

    /// Set a point outright (a list's pick, or a saved design's base);
    /// refused where neither would reach it.
    pub fn set_point(&mut self, index: usize, point: Point) {
        let allowed = match (index, point) {
            (_, Point::Mech { chassis, variant }) => self
                .roster
                .get(chassis)
                .is_some_and(|c| c.configuration(variant).is_some()),
            (1 | 2 | 4 | 5, Point::Empty) => true,
            (3..=5, Point::Random) => true,
            _ => false,
        };
        if !allowed || index >= 2 * LANCE_POINTS {
            return;
        }
        if index < LANCE_POINTS {
            self.player[index] = point;
        } else {
            self.enemy[index - LANCE_POINTS] = point;
        }
        self.changed(index);
    }

    /// Show a point in the preview without changing it.
    pub fn select(&mut self, index: usize) {
        if index < 2 * LANCE_POINTS {
            self.selected = index;
        }
    }

    pub fn set_mission(&mut self, mission: u8) {
        if MISSIONS.iter().any(|(m, _)| *m == mission) {
            self.mission = mission;
            self.refusal = None;
        }
    }

    pub fn set_difficulty(&mut self, difficulty: u8) {
        if DIFFICULTIES.iter().any(|(d, _)| *d == difficulty) {
            self.difficulty = difficulty;
            self.refusal = None;
        }
    }

    /// The planet cycle: RANDOM, then the fifteen.
    pub fn cycle_planet(&mut self, step: i32) {
        let count = self.planets.len() as i64 + 1;
        let current = self.planet.map_or(0, |p| p as i64 + 1);
        let next = (current + i64::from(step)).rem_euclid(count);
        self.planet = (next > 0).then(|| next as usize - 1);
        self.refusal = None;
    }

    /// What the planet row says.
    #[must_use]
    pub fn planet_label(&self) -> String {
        self.planet
            .and_then(|p| self.planets.get(p))
            .map_or_else(|| "RANDOM".into(), |name| name.to_uppercase())
    }

    /// **A seed typed**: the field keeps the text; a whole number from 0 to
    /// 4294967295 becomes the seed, anything else is refused on the page and
    /// the seed stays.
    pub fn type_seed(&mut self, text: &str) {
        self.seed_text = text.to_owned();
        match text.trim().parse::<u32>() {
            Ok(seed) => {
                self.seed = seed;
                self.refusal = None;
            }
            Err(_) => {
                self.refusal = Some(format!(
                    "A seed is a whole number from 0 to {}; the seed is still {}.",
                    u32::MAX,
                    self.seed
                ));
            }
        }
    }

    /// **Opened from the main menu**: on `fresh` where the page was hidden,
    /// and as it is where it is already showing.
    pub fn show(&mut self, fresh: u32) {
        if !self.open {
            self.open = true;
            self.roll(fresh);
        }
    }

    /// ROLL: a new seed, from the caller (the clock in the client).
    pub fn roll(&mut self, fresh: u32) {
        self.seed = fresh;
        self.seed_text = fresh.to_string();
        self.refusal = None;
    }

    /// **The record the page holds**: your lance's Mechs in point order
    /// (NONE left out), the enemy's points, the parameters, the typed seed.
    #[must_use]
    pub fn setup(&self) -> Setup {
        Setup {
            player: self
                .player
                .iter()
                .filter_map(|p| self.configuration(*p).map(str::to_owned))
                .collect(),
            enemy: self
                .enemy
                .iter()
                .map(|p| match (self.configuration(*p), p) {
                    (Some(configuration), _) => EnemyPick::Mech(configuration.to_owned()),
                    (None, Point::Empty) => EnemyPick::Empty,
                    (None, _) => EnemyPick::Random,
                })
                .collect(),
            mission: self.mission,
            difficulty: self.difficulty,
            planet: self.planet,
            seed: self.seed,
        }
    }

    /// **LAUNCH**: the record built into a mission, its launch handed back;
    /// a refusal is kept on the page, with nothing launched.
    pub fn launch(
        &mut self,
        source: &impl ResourceSource,
        game_difficulty: Difficulty,
        ruleset: Ruleset,
    ) -> Option<Launch> {
        if self.refusal.is_some() && self.seed_text.trim().parse::<u32>().is_err() {
            return None;
        }
        match engine::build(&self.setup(), enemy_skill(game_difficulty), source, ruleset) {
            Ok(mission) => {
                self.refusal = None;
                let generated = mission.launch.generated.as_ref();
                self.built = Some(Built {
                    seed: self.seed,
                    year: generated.map_or(0, |g| g.year),
                    briefing: generated.map_or_else(String::new, |g| {
                        g.briefing.lines().next().unwrap_or_default().to_owned()
                    }),
                    enemy: mission.enemy.clone(),
                });
                Some(mission.launch)
            }
            Err(reason) => {
                self.refusal = Some(reason);
                None
            }
        }
    }
}
