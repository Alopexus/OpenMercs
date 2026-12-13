//! Seeded campaign missions. See docs/behavior/campaign-random-contracts.md.
//! Generated original resources stay in the player's process and save.
mod catalog;
mod resources;
use crate::progression::ResourceSource;
pub use catalog::Catalog;
use std::collections::BTreeMap;

/// Build the world member for an authored arena using the same translated
/// area includes as generated missions. Coordinates are in world units.
pub fn arena_world<'a>(areas: impl IntoIterator<Item = (&'a str, i32, i32)>) -> Vec<u8> {
    let mut world = resources::Bwd::new();
    for (area, x, z) in areas {
        world.begin(x, z);
        world.include(area, -1);
        world.end();
    }
    world.finish()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    pub seed: u32,
    pub year: i32,
    pub faction: String,
    pub briefing: String,
    pub resources: BTreeMap<String, Vec<u8>>,
}

/// MSVCRT's stream, independent of combat RNG and host platform.
pub(crate) struct Rng(pub u32);
impl Rng {
    pub(crate) fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(214013).wrapping_add(2531011);
        (self.0 >> 16) & 32767
    }
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        // The original divides by RAND_MAX, allowing the upper endpoint + 1.
        // Bound that one defective endpoint before it can address a table.
        (lo + self.next() as usize * (hi + 1 - lo) / 32767).min(hi)
    }
}

/// The area resources the generator places a random mission's objectives and
/// scenery from, by index. Public so the world census can count what a
/// random contract draws (`mercs-remake world-census`).
pub const AREAS: [&str; 49] = [
    "airport", "base1", "basea", "chemplnt", "drpshp1", "drpshp2", "drpshp3", "drpshp4", "drpshp5",
    "fieldhq", "firebase", "grdtower", "greek1", "hpg1", "indplnt2", "minerig", "nukeplnt",
    "office", "office1", "process1", "pumpstn3", "rdrarea1", "resextr", "smstk", "trainctr",
    "urbnspcl", "aaterra", "abterra", "black1", "black2", "black3", "black4", "black5", "black6",
    "black7", "dunes", "city1", "city2", "mesa1", "mesa2", "mesa3", "mesa4", "mesa5", "mesa6",
    "mesa7", "mesa8", "mesa9", "trancity", "urbnruin",
];
const SKILLS: [[i16; 7]; 9] = [
    [0; 7],
    [1, 850, 1, 850, 1, 0, 0],
    [2, 700, 1, 700, 2, 0, 0],
    [3, 650, 1, 650, 2, 0, 0],
    [3, 550, 1, 550, 3, 0, 0],
    [4, 450, 1, 450, 3, 0, 0],
    [5, 350, 1, 350, 4, 0, 0],
    [6, 300, 1, 300, 6, 0, 0],
    [5, 250, 1, 250, 6, 0, 0],
];

/// **The generator's inputs** (`mw2rmg.cfg`'s record as `0x1004F490` reads
/// it; ADR 0274). The career's offer builder leaves the last three at their
/// zeros ([`Inputs::career`]); Instant Action's Mission Parameters screen
/// sets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inputs {
    /// The year, or `-1` for a draw of 3044..=3054 (record `+0x0A`).
    pub year: i32,
    /// `0` drawn (1..=3), `1` search and destroy, `2` defend, `3`
    /// reconnaissance (record `+0x1E`). A drawn type takes one draw from the
    /// stream; a chosen one takes none (seen, `0x1004F490`).
    pub mission: u8,
    /// `0` as `2`; `1` easy, `2` medium, `3` hard (record `+0xE1`). It sets
    /// the first generated group's skill row, `6`, `5` or `1`, each later
    /// group one row on, bounded to 1..=8 (`0x100509FF`). It takes no draw.
    pub difficulty: u8,
    /// `None` drawn, else one of the catalog's 15 planets by index (record
    /// `+0x0E`, a name the generator looks up): the planet's own word gives
    /// the environment and the owner faction, and those three draws are not
    /// taken (seen, `0x10050F32`).
    pub planet: Option<usize>,
}

impl Inputs {
    /// What a career's offer passes: the board's year, every other field
    /// zero (`0x1006ADAB`).
    #[must_use]
    pub const fn career(year: i32) -> Self {
        Self {
            year,
            mission: 0,
            difficulty: 0,
            planet: None,
        }
    }
}

/// **The first enemy group's skill row for a difficulty** (`0x100509FF`):
/// `1` easy starts at row 6, `2` medium (and `0`, made 2) at row 5, `3` hard
/// at row 1; every later group one row on, bounded to 1..=8. A lower row is
/// the stronger pilot on every field the simulation reads (row 1 fires the
/// most often, engages the farthest and aims and manoeuvres the best; ADR
/// 0274, amended).
#[must_use]
pub const fn first_skill_row(difficulty: u8) -> usize {
    match difficulty {
        1 => 6,
        3 => 1,
        _ => 5,
    }
}

/// Generate a campaign offer, with default mission type and difficulty, from
/// the board's year (not the RAN header's -1 placeholder).
pub fn generate(
    name: &str,
    year: i32,
    seed: u32,
    source: &impl ResourceSource,
) -> Result<Generated, String> {
    generate_with(name, &Inputs::career(year), seed, source)
}

/// [`generate`] with the original's three further inputs: the mission type,
/// the difficulty and the planet. With [`Inputs::career`] it is
/// [`generate`] to the byte: a field at its zero takes the draw it always
/// took and nothing else.
#[allow(clippy::too_many_lines)]
pub fn generate_with(
    name: &str,
    inputs: &Inputs,
    seed: u32,
    source: &impl ResourceSource,
) -> Result<Generated, String> {
    let catalog = source.random_catalog().ok_or(
        "Random mission catalog is unavailable. Supply the original MW2SHELL.DLL beside MW2.PRJ.",
    )?;
    let mut rng = Rng(seed);
    let year = if inputs.year == -1 {
        rng.range(3044, 3054) as i32
    } else {
        inputs.year
    };
    if year < 3044 {
        return Err("Random missions require a year of 3044 or later.".into());
    }
    // The original's own refusals, in its order (`0x1004F490`).
    if inputs.mission > 3 {
        return Err("The mission type is not between 0 and 3.".into());
    }
    if inputs.difficulty > 3 {
        return Err("The difficulty level is not between 0 and 3.".into());
    }
    let home = match inputs.planet {
        None => None,
        Some(index) => Some(
            *catalog
                .planet_homes
                .get(index)
                .ok_or("The planet is not one of the catalog's planets.")?,
        ),
    };
    let kind = if inputs.mission == 0 {
        rng.range(1, 3)
    } else {
        usize::from(inputs.mission)
    };
    let first_row = first_skill_row(inputs.difficulty);
    let mut selected = None;
    for _ in 0..4096 {
        let choice = rng.range(0, 29);
        let family = choice / 3;
        let size = choice % 3 + 1;
        let mission = (family + if family < 7 { 2 } else { 1 }) % 3;
        if size < 3 && mission == kind - 1 {
            selected = Some((family, size));
            break;
        }
    }
    let (family, size) = selected.ok_or("Could not select a random scenario")?;
    let mut areas = Vec::new();
    let mut used = [false; 49];
    for (lo, hi, count) in [(0, 25, size), (26, 48, 24 - size)] {
        let target = areas.len() + count;
        for _ in 0..4096 {
            if areas.len() == target {
                break;
            }
            let index = rng.range(lo, hi);
            if !used[index] {
                used[index] = true;
                areas.push(index);
            }
        }
        if areas.len() != target {
            return Err("Could not select random scenery".into());
        }
    }
    let mut placed = None;
    for _ in 0..4096 {
        for i in 0..size {
            let j = rng.range(0, areas.len() - 1);
            areas.swap(i, j);
        }
        let positions = pack(&areas);
        if positions.iter().filter(|(i, _, _)| *i < 26).count() == size {
            placed = Some(positions);
            break;
        }
    }
    let placed = placed.ok_or("Could not place the random mission's objectives")?;
    let (environment, owner, planet) = match (home, inputs.planet) {
        (Some((owner, environment)), Some(planet)) => (environment, owner, planet),
        _ => {
            let environment = rng.range(0, 54);
            let owner = rng.range(0, 2);
            (environment, owner, rng.range(0, 14))
        }
    };
    let mut other = owner;
    for _ in 0..4096 {
        other = rng.range(0, 2);
        if other != owner {
            break;
        }
    }
    if other == owner {
        return Err("Could not select opposing factions".into());
    }
    let (employer, mut enemy) = if kind == 2 {
        (owner, other)
    } else {
        (other, owner)
    };
    if year > 3049 {
        enemy = rng.range(3, 6);
    }
    let mut output = BTreeMap::new();
    let scene = crate::progression::random_scene(name);
    let template = format!("mis{family}scn{size}");
    let fetch = |key: &str| -> Result<Vec<u8>, String> {
        let bytes = source
            .random_bwd(key)
            .ok_or_else(|| format!("Random mission resource {key} is missing."))?;
        mercs_formats::bwd::parse(&bytes)
            .map_err(|e| format!("Random mission resource {key}: {e}"))?;
        Ok(bytes)
    };
    output.insert(scene.clone(), fetch(&template)?);
    let mut world = resources::Bwd::new();
    let planet_resource = format!("{}plt1", catalog.environments[environment]);
    fetch(&planet_resource)?;
    world.include(&planet_resource, -1);
    for group in 1..=size {
        world.include(&format!("en{group:02}star"), -2);
    }
    let mut objective = 0;
    for (index, x, z) in placed {
        world.begin(x, z);
        if index < 26 {
            objective += 1;
            let alias = format!("mis{family}are{objective}");
            output.insert(alias.clone(), fetch(AREAS[index])?);
            let start = format!("mis{family}stp{objective}");
            fetch(&start)?;
            world.include(&start, -1);
            world.include(&alias, -2);
            let nav = format!("randnav{objective}");
            world.include(&nav, -2);
            output.insert(nav, resources::nav(objective));
        } else {
            fetch(AREAS[index])?;
            world.include(AREAS[index], -1);
        }
        world.end();
    }
    // Authored scenario templates refer to this shared alias. The overlay is
    // scoped to one launch, so another offer cannot overwrite it.
    output.insert("randwld1".into(), world.finish());
    let mut enemies = 0;
    for group in 1..=size {
        let count = rng.range(0, if kind == 2 { 19 } else { 29 }) / 10 + 1;
        enemies += count;
        let mut pilots = Vec::new();
        let mut spawns = resources::Bwd::new();
        for member in 0..count {
            let pool = if year < 3050 {
                let current = ((year - 3044) / 2) as usize;
                if rng.range(0, 1000) < 750 {
                    current
                } else {
                    rng.range(0, current)
                }
            } else {
                3
            };
            let choices = &catalog.chassis[pool];
            let chassis = &choices[rng.range(0, choices.len() * 10 - 1) / 10];
            let mut pilot = None;
            for _ in 0..4096 {
                let p = rng.range(0, 129) / 10;
                if !pilots.contains(&p) {
                    pilot = Some(p);
                    break;
                }
            }
            let pilot = pilot.ok_or("Could not select a random pilot")?;
            pilots.push(pilot);
            let configuration = format!("{}00std", chassis.0);
            if source.mek(&configuration).is_none() {
                return Err(format!(
                    "Random mission configuration {configuration} is missing."
                ));
            }
            fetch(&chassis.1)?;
            spawns.spawn(
                group,
                member,
                &chassis.1,
                &configuration,
                &catalog.factions[enemy].1,
                &catalog.pilots[pilot],
                SKILLS[(first_row + group - 1).clamp(1, 8)],
            );
        }
        output.insert(format!("en{group:02}star"), spawns.finish());
    }
    let graph = mercs_formats::bwd_graph::build(&scene, |key| {
        output.get(key).cloned().or_else(|| source.random_bwd(key))
    });
    if let Some(missing) = graph.unresolved.first() {
        return Err(format!(
            "Random mission dependency {} is unavailable: {:?}",
            missing.authored_name, missing.reason
        ));
    }
    if graph.limit_reached || !graph.cycles.is_empty() {
        return Err(
            "Random mission dependencies contain a cycle or exceed the loader limit.".into(),
        );
    }
    let task = ["Search and destroy", "Defend", "Reconnaissance"][kind - 1];
    let briefing = format!(
        "{task} — {}\n\nEmployer: {}\n\nOpposition: {}\n\nExpected opposing Mechs: {enemies}\n\nFollow the mission objectives and navigation points. Return after completing the assignment.",
        catalog.planets[planet], catalog.factions[employer].0, catalog.factions[enemy].0
    );
    Ok(Generated {
        seed,
        year,
        faction: catalog.factions[employer].2.clone(),
        briefing,
        resources: output,
    })
}

pub const FX: &str = "6DF836E267FFA5E48B59226754330D4B6134302DDA4983444DE1A41BE9704007";
pub const ORIGINAL: &str = "75D905D0544E0031517A70003EA69D8798D46BB5F68106F25BA0CDAF51500A55";

/// Both retail data tracks omit the mutable USERSTAR entry. Supply
/// a single stock anchor for graph resolution only on these exact discs.
/// The normal launch path substitutes the selected player and seats the
/// lance. A scene without the include never sees this record.
pub fn disc_anchor(sha256: &str) -> Option<Vec<u8>> {
    (sha256.eq_ignore_ascii_case(FX) || sha256.eq_ignore_ascii_case(ORIGINAL))
        .then(|| lance_star(0, &[(0, "commando", "cmd00std", "Pilot", [0; 8])]))
}

#[test]
fn missing_player_file_is_synthesised_only_on_verified_discs() {
    assert!(disc_anchor("unrecognised").is_none());
    for id in [FX, ORIGINAL] {
        let bytes = disc_anchor(&id.to_ascii_lowercase()).unwrap();
        assert!(mercs_formats::bwd::parse(&bytes).is_ok());
        assert_eq!(&bytes[24..27], &[0, 1, 0]);
    }
}

/// **One star of a lance as the Instant Action shell writes it**
/// (`0x10052829` through `0x10052540`; ADR 0274): a `BWD` of one `GPS\0`
/// record a member, in point order. Each member is its point (0..=2), the
/// chassis stem, the configuration, the label and the attribute block.
pub(crate) fn lance_star(group: usize, members: &[(usize, &str, &str, &str, [i16; 8])]) -> Vec<u8> {
    let mut star = resources::Bwd::new();
    for (point, stem, config, label, attributes) in members {
        star.lance_spawn(group, *point, stem, config, label, "", *attributes);
    }
    star.finish()
}

/// Equal-size source areas make the recovered rectangle packer a grid. It
/// skips the origin before testing the north bound, exactly as 0x1005061A.
fn pack(areas: &[usize]) -> Vec<(usize, i32, i32)> {
    let mut out = Vec::new();
    let (mut x, mut z) = (-125000, -125000);
    for &index in areas {
        loop {
            if x + 71000 > 125000 {
                x = -125000;
                z += 96000;
            }
            let (left, bottom) = (x, z);
            x += 96000;
            if left < 0 && left + 71000 > 0 && bottom < 0 && bottom + 71000 > 0 {
                continue;
            }
            if bottom >= 125000 {
                return out;
            }
            out.push((index, left + 35500, bottom + 35500));
            break;
        }
    }
    out
}

/// Host-seeded stream used to allocate independent, saved offers.
pub struct RngSeed(Rng);
impl RngSeed {
    pub fn new(seed: u32) -> Self {
        Self(Rng(seed))
    }
    pub fn next_seed(&mut self) -> u32 {
        self.0.next()
    }
}

#[cfg(test)]
mod tests;
