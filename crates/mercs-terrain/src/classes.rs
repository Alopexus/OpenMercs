//! The ground classes and how much relief each takes.
//!
//! **G1 owns the classification** (`crates/mercs-terrain/data/ground-classes.csv`,
//! one class per map floor image and per kind-5 sheet image). This module
//! owns only the class names and the amplitude each class gets, which is the
//! input [`crate::Relief`] reads. G1's table names a class per image; this
//! names a height per class.

/// What kind of ground an image shows, for the relief's purposes.
///
/// The seven classes of the plan's G1, in its order, and dirt, which the
/// owner made a class of its own (his answer 5 to wave 1, 2026-10-03): bare
/// soil, gravel and scree, which G1 had folded into grass and rock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GroundClass {
    /// Paved, built-up or otherwise flat by design. No relief.
    Flat,
    Grass,
    /// Bare ground: soil, clay, mud, gravel, scree and rubble (T2's
    /// `ground/dirt`).
    Dirt,
    Rock,
    /// Sand and dunes.
    Sand,
    /// Snow and ice.
    Snow,
    Lava,
    /// Open water. No relief: water lies level.
    Water,
}

impl GroundClass {
    /// Every class, in table order.
    pub const ALL: [GroundClass; 8] = [
        GroundClass::Flat,
        GroundClass::Grass,
        GroundClass::Dirt,
        GroundClass::Rock,
        GroundClass::Sand,
        GroundClass::Snow,
        GroundClass::Lava,
        GroundClass::Water,
    ];

    /// The class's name as a table or a command line writes it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            GroundClass::Flat => "flat",
            GroundClass::Grass => "grass",
            GroundClass::Dirt => "dirt",
            GroundClass::Rock => "rock",
            GroundClass::Sand => "sand",
            GroundClass::Snow => "snow",
            GroundClass::Lava => "lava",
            GroundClass::Water => "water",
        }
    }

    /// The class a name denotes, ignoring ASCII case.
    #[must_use]
    pub fn from_name(name: &str) -> Option<GroundClass> {
        GroundClass::ALL
            .into_iter()
            .find(|class| class.name().eq_ignore_ascii_case(name.trim()))
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The relief's amplitude for each class, in world units (centimetres): the
/// height the noise's full swing reaches before the mask and the strength
/// lever.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassTable {
    amplitudes: [f64; 8],
}

impl ClassTable {
    /// **The starting values: gentle, as the owner asked** (2026-10-02, "start
    /// gentle, try stronger settings in flight, tune by feel").
    ///
    /// | class | amplitude | slope bound at strength 1 | lever at the cap |
    /// | --- | --- | --- | --- |
    /// | flat | 0 | 0° | — |
    /// | grass | 4 m | 6.8° | 4.8 |
    /// | dirt | 4 m | 6.8° | 4.8 |
    /// | rock | 6 m | 10.2° | 3.2 |
    /// | sand | 5 m | 8.5° | 3.9 |
    /// | snow | 4 m | 6.8° | 4.8 |
    /// | lava | 3 m | 5.1° | 6.4 |
    /// | water | 0 | 0° | — |
    ///
    /// The amplitude is the height the noise's full swing reaches; most of
    /// the ground stays within half of it. The slope column is the proven
    /// bound under version 1's octaves and mask falloff, not a measurement:
    /// the measured steepest slope is well below it. Every value keeps the
    /// bound under 20°, which is what the plan's "slopes under 20°" start
    /// means here, and a test holds them to it. The last column is the
    /// `MERCS_RELIEF` strength at which the 30° cap takes over (19.3 m).
    /// Past it, recipe 2 gives the amplitude asked with the forms broadened
    /// to keep the bound (N09, [`crate::relief::Recipe`]); recipe 1 holds it.
    ///
    /// **Dirt starts at grass's 4 m** (G3, 2026-10-03). The owner made it a
    /// class so that it can be tuned apart from grass and rock; until he has,
    /// it takes the gentler of the two it was split from, so 21 of the 27
    /// floors re-classed to dirt keep the ground they had under G1's table.
    pub const STARTING: ClassTable = ClassTable {
        amplitudes: [0.0, 400.0, 400.0, 600.0, 500.0, 400.0, 300.0, 0.0],
    };

    /// A table with every class at zero.
    pub const FLAT: ClassTable = ClassTable {
        amplitudes: [0.0; 8],
    };

    /// The amplitude of one class.
    #[must_use]
    pub fn amplitude(&self, class: GroundClass) -> f64 {
        self.amplitudes[class.index()]
    }

    /// This table with one class's amplitude replaced. Negative and
    /// non-finite values become zero.
    #[must_use]
    pub fn with(mut self, class: GroundClass, amplitude: f64) -> ClassTable {
        self.amplitudes[class.index()] = if amplitude.is_finite() && amplitude > 0.0 {
            amplitude
        } else {
            0.0
        };
        self
    }
}

impl Default for ClassTable {
    fn default() -> Self {
        ClassTable::STARTING
    }
}

/// G1's table (`docs/design/ground-classes.md`): one row per scene, role and
/// image, `scene,role,key,name,class,family,basis,note`. `mercs-tool
/// ground-classes` checks it against the archive; this crate reads only the
/// floors' classes from it.
pub const TABLE: &str = include_str!("../data/ground-classes.csv");

/// **A scene's relief class: its floor's class**, from [`TABLE`].
///
/// `None` for a scene with no floor row, which draws no floor (the four maps
/// that suppress it, the campaign's mission slots, a scene the table does not
/// know), and so has nothing for the relief to raise. The scene's name is
/// matched ignoring ASCII case.
#[must_use]
pub fn floor_class(scene: &str) -> Option<GroundClass> {
    floor_classes()
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(scene.trim()))
        .map(|(_, class)| *class)
}

/// **The floor row a mission's relief takes**: the scene's own, or, where the
/// scene has none, its random contract's planet's (G1b), as
/// `(row's scene, class)`.
///
/// A random contract's scene (`ran<n>scn1`) is a copy of a scenario template
/// and says nothing about its planet; the planet is the one `<env>plt1` its
/// world includes, filed in the table under `random:<env>plt1`.
/// `closure` names the mission's resources (its load order does not
/// matter). The planet is taken only when exactly one resource in it has a
/// planet row; a scene with no row and no such planet, or more than one,
/// gets `None`, as [`floor_class`] does. Names match ignoring ASCII case.
#[must_use]
pub fn world_floor<'a>(
    scene: &str,
    closure: impl IntoIterator<Item = &'a str>,
) -> Option<(String, GroundClass)> {
    if let Some(class) = floor_class(scene) {
        return Some((scene.trim().to_ascii_lowercase(), class));
    }
    let mut planets: Vec<(String, GroundClass)> = closure
        .into_iter()
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| name.ends_with("plt1"))
        .filter_map(|name| {
            let row = format!("random:{name}");
            floor_class(&row).map(|class| (row, class))
        })
        .collect();
    planets.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    planets.dedup_by(|a, b| a.0 == b.0);
    match <[_; 1]>::try_from(planets) {
        Ok([planet]) => Some(planet),
        Err(_) => None,
    }
}

/// Every floor row of [`TABLE`], `(scene, class)`, in table order.
///
/// # Panics
///
/// When the committed table has a floor row whose class is not a
/// [`GroundClass`] name; a test reads every row, so a build that ships one
/// has failed its tests.
#[must_use]
pub fn floor_classes() -> &'static [(String, GroundClass)] {
    static FLOORS: std::sync::OnceLock<Vec<(String, GroundClass)>> = std::sync::OnceLock::new();
    FLOORS.get_or_init(|| {
        TABLE
            .lines()
            .skip(1)
            .map(|line| line.trim_end_matches('\r'))
            .filter(|line| !line.is_empty())
            .filter_map(|line| {
                let fields: Vec<&str> = line.split(',').collect();
                (fields.get(1) == Some(&"floor")).then(|| {
                    let class = fields
                        .get(4)
                        .and_then(|name| GroundClass::from_name(name))
                        .unwrap_or_else(|| panic!("ground-classes.csv: {line:?}"));
                    (fields[0].to_owned(), class)
                })
            })
            .collect()
    })
}

/// **The seam for a strength per scene** (the owner's answer 7 to wave 1,
/// 2026-10-03: campaign missions will probably get a strength each, tuned to
/// taste in flight).
///
/// `crates/mercs-terrain/data/scene-strengths.csv`, `scene,strength,note`,
/// holds one row per scene that has been tuned, and **holds none yet**: no
/// strength has been flown, so none is invented. A scene with no row takes
/// `1.0`, and the strength in force is the mission's `Rules` strength times
/// this. A row changes that scene's ground, so tuning one is a change to the
/// rule and a replay recorded before it no longer matches on that scene.
pub const SCENE_STRENGTHS: &str = include_str!("../data/scene-strengths.csv");

/// The scene's own strength factor from [`SCENE_STRENGTHS`], `1.0` where the
/// table has no row for it.
///
/// # Panics
///
/// When a row's strength is not a finite number at or above zero; a test
/// reads every row.
#[must_use]
pub fn scene_strength(scene: &str) -> f64 {
    SCENE_STRENGTHS
        .lines()
        .skip(1)
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.is_empty())
        .find_map(|line| {
            let mut fields = line.split(',');
            let name = fields.next()?;
            name.eq_ignore_ascii_case(scene.trim()).then(|| {
                fields
                    .next()
                    .and_then(crate::relief::parse_scale)
                    .unwrap_or_else(|| panic!("scene-strengths.csv: {line:?}"))
            })
        })
        .unwrap_or(1.0)
}

/// **The images [`TABLE`] files under one row's scene** (G4, for the
/// ground's materials): each image's pixel key (`mercs_texgen::pixel_key`,
/// hexadecimal), its name and its class, floor first, then the sheets in
/// table order. `row` is a scene's name or a random contract's planet row
/// (`random:<env>plt1`, [`world_floor`]'s first field), matched ignoring
/// ASCII case.
#[must_use]
pub fn row_images(row: &str) -> Vec<(String, String, GroundClass)> {
    let mut floor = Vec::new();
    let mut sheets = Vec::new();
    for line in TABLE.lines().skip(1) {
        let fields: Vec<&str> = line.trim_end_matches('\r').split(',').collect();
        let (Some(scene), Some(role), Some(key), Some(name), Some(class)) = (
            fields.first(),
            fields.get(1),
            fields.get(2),
            fields.get(3),
            fields.get(4).and_then(|name| GroundClass::from_name(name)),
        ) else {
            continue;
        };
        if !scene.eq_ignore_ascii_case(row.trim()) {
            continue;
        }
        let image = ((*key).to_owned(), (*name).to_owned(), class);
        if *role == "floor" {
            floor.push(image);
        } else {
            sheets.push(image);
        }
    }
    floor.extend(sheets);
    floor
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `sig2scn1`'s floor is its dirt, and its sheets name its cliffs as
    /// rock; a random contract's planet row reads the same way.
    #[test]
    fn a_rows_images_put_the_floor_first() {
        let images = row_images("SIG2SCN1");
        assert_eq!(images[0].1, "SIG1GROU");
        assert_eq!(images[0].2, GroundClass::Dirt);
        assert!(
            images
                .iter()
                .any(|(_, name, class)| name == "SIG1CLIF" && *class == GroundClass::Rock)
        );
        let planet = row_images("random:sig2plt1");
        assert_eq!(planet[0].1, "SIG1GROU");
        assert!(row_images("no-such-scene").is_empty());
    }

    #[test]
    fn names_round_trip() {
        for class in GroundClass::ALL {
            assert_eq!(GroundClass::from_name(class.name()), Some(class));
        }
        assert_eq!(GroundClass::from_name(" Rock "), Some(GroundClass::Rock));
        assert_eq!(GroundClass::from_name("mud"), None);
    }

    #[test]
    fn flat_and_water_take_no_relief() {
        assert_eq!(ClassTable::STARTING.amplitude(GroundClass::Flat), 0.0);
        assert_eq!(ClassTable::STARTING.amplitude(GroundClass::Water), 0.0);
    }

    /// Every floor row reads, one per scene, and the classes G1's table and
    /// the owner's answers settle are where they should be: `sig2scn1`'s
    /// soil is dirt now (it was grass), `lut1scn1`'s pebbles too (they were
    /// rock), the `gra` maps stay rock until the owner has decided, and a
    /// scene with no floor has no class. G1b's planets have a floor row each,
    /// filed under `random:<planet>`. Twelve of the 13 MercNet maps have one
    /// under their scene (item 6 of the next ten); `fre7scn1` suppresses its
    /// floor.
    #[test]
    fn every_scene_has_at_most_one_floor_class() {
        let floors = floor_classes();
        assert_eq!(
            floors.len(),
            64 + 12 + 55,
            "G1's 64 floors, the 12 MercNet maps' and G1b's 55 planets"
        );
        let planets = floors
            .iter()
            .filter(|(scene, _)| scene.starts_with("random:"))
            .count();
        assert_eq!(planets, 55, "G1b counts 55 planets");
        let mut scenes: Vec<&str> = floors.iter().map(|(scene, _)| scene.as_str()).collect();
        scenes.sort_unstable();
        scenes.dedup();
        assert_eq!(scenes.len(), floors.len(), "a scene with two floor rows");
        assert_eq!(floor_class("sig2scn1"), Some(GroundClass::Dirt));
        assert_eq!(floor_class("SIG2SCN1"), Some(GroundClass::Dirt));
        assert_eq!(floor_class("lut1scn1"), Some(GroundClass::Dirt));
        assert_eq!(floor_class("bet1scn1"), Some(GroundClass::Grass));
        assert_eq!(floor_class("iva1scn1"), Some(GroundClass::Snow));
        assert_eq!(floor_class("random:sig1plt1"), Some(GroundClass::Dirt));
        assert_eq!(floor_class("random:mcc4plt1"), Some(GroundClass::Grass));
        for gra in 1..=5 {
            assert_eq!(
                floor_class(&format!("gra{gra}scn1")),
                Some(GroundClass::Rock)
            );
        }
        assert_eq!(floor_class("sol1scn1"), None, "suppresses its floor");
        assert_eq!(floor_class("nowhere"), None);
        // The MercNet maps floor in campaign images: `SIG1GROU` (BAS1 to
        // BAS4, FREA, FREB), `MCC1GROU` (FAL1, FRE2), `GRASS00`, `REV1GRO1`,
        // `IVA1GROU` and the arenas' `ASPHALT0`.
        assert_eq!(floor_class("bas1scn1"), Some(GroundClass::Dirt));
        assert_eq!(floor_class("frebscn1"), Some(GroundClass::Dirt));
        assert_eq!(floor_class("fre2scn1"), Some(GroundClass::Sand));
        assert_eq!(floor_class("fre1scn1"), Some(GroundClass::Grass));
        assert_eq!(floor_class("fre3scn1"), Some(GroundClass::Grass));
        assert_eq!(floor_class("fre5scn1"), Some(GroundClass::Snow));
        assert_eq!(floor_class("fre8scn1"), Some(GroundClass::Flat));
        assert_eq!(floor_class("fre7scn1"), None, "suppresses its floor");
    }

    /// **A random contract takes its planet's floor**: its scene has no row,
    /// so the one planet its world includes decides; a mission scene keeps
    /// its own row whatever it includes.
    #[test]
    fn a_random_contract_takes_its_planet_s_floor() {
        let contract = ["ran1scn1", "randwld1", "SIG1PLT1", "sig1map1", "mw2_xpl1"];
        assert_eq!(
            world_floor("ran1scn1", contract),
            Some(("random:sig1plt1".to_owned(), GroundClass::Dirt))
        );
        // mcc4plt1 includes bet3map1: grass, where the mcc4 scenes are sand.
        assert_eq!(
            world_floor("ran2scn1", ["mis3scn1", "randwld1", "mcc4plt1"]),
            Some(("random:mcc4plt1".to_owned(), GroundClass::Grass))
        );
        assert_eq!(
            world_floor("gra3scn1", ["gra3scn1", "gra3plt1", "gra3map1"]),
            Some(("gra3scn1".to_owned(), GroundClass::Rock))
        );
        // No planet, two planets, or a planet with no row: no floor.
        assert_eq!(world_floor("ran1scn1", ["ran1scn1", "randwld1"]), None);
        assert_eq!(
            world_floor("ran1scn1", ["sig1plt1", "iva1plt1", "sig1plt1"]),
            None
        );
        assert_eq!(world_floor("sol1scn1", ["sol1scn1", "sol1plt1"]), None);
        // The same planet twice is one planet.
        assert_eq!(
            world_floor("ran1scn1", ["iva1plt1", "IVA1PLT1"]),
            Some(("random:iva1plt1".to_owned(), GroundClass::Snow))
        );
    }

    /// **No dirt left in grass or rock**: every row whose T2 kind is dirt is
    /// the dirt class, and decided by the family, not by looking.
    #[test]
    fn every_dirt_row_is_dirt() {
        let mut dirt = 0;
        for line in TABLE.lines().skip(1).filter(|line| !line.is_empty()) {
            let fields: Vec<&str> = line.split(',').collect();
            assert_eq!(fields.len(), 8, "{line}");
            let class = GroundClass::from_name(fields[4]).expect(line);
            if fields[5] == "ground/dirt" {
                dirt += 1;
                assert_eq!(class, GroundClass::Dirt, "{line}");
                assert_eq!(fields[6], "family", "{line}");
            } else {
                assert_ne!(class, GroundClass::Dirt, "{line}");
            }
        }
        assert!(dirt > 0);
    }

    /// The per-scene strength table is a seam with no rows yet, so every
    /// scene takes `1.0`.
    #[test]
    fn no_scene_has_a_tuned_strength_yet() {
        assert_eq!(SCENE_STRENGTHS.lines().next(), Some("scene,strength,note"));
        for line in SCENE_STRENGTHS.lines().skip(1) {
            assert!(line.is_empty(), "a tuned row, without its flight: {line}");
        }
        assert_eq!(scene_strength("sig2scn1"), 1.0);
    }

    #[test]
    fn with_refuses_negative_amplitudes() {
        let table = ClassTable::STARTING.with(GroundClass::Rock, -5.0);
        assert_eq!(table.amplitude(GroundClass::Rock), 0.0);
        let table = ClassTable::STARTING.with(GroundClass::Rock, f64::NAN);
        assert_eq!(table.amplitude(GroundClass::Rock), 0.0);
    }
}
