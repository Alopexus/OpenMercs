//! The five biomes and which map is which.
//!
//! ## How the table was decided
//!
//! **Nothing in the archive labels a world's climate**, so this is the
//! project's judgement, made from two things the archive does carry and
//! recorded so it can be checked:
//!
//! 1. **The floor image.** Every map's ground quad draws registry identifier
//!    `0x14A` (`mercs_assets::face_images::GROUND_REGISTRY_ID`), bound per map.
//!    The 68 maps bind 26 distinct images. The census test
//!    (`tests/biome_census.rs`) prints each map's image and its mean colour
//!    and writes them as a contact sheet; snow (`IVA1GROU`, `SPAICE1`), sand
//!    and red canyon dirt (`MCC1GROU`, `MCC2GROU`, `SIG1GROU`, `BUZ1GRO1`,
//!    `DOM1GRO1`), grass (`GRASS00`, `OUT1GROU`, `REV1GRO1`, `SUR1GRO1`,
//!    `WOU1GRO1`, `ROG1GRO1`, `WOL1GROU`), gravel and bare earth (`LUT1GRO1`,
//!    `MED1GRO1`, `MOU1GRO1`, `MYB1GRO1`, `REC1GRO1`, `TRA1GROU`,
//!    `BIG1GRO1`, `DOW1GRO1`) read plainly; `GRA1GRO1` read as lava crust.
//! 2. **The world as the game draws it**: a `--selftest` chase frame of
//!    every one of the 68 maps (on the share, `remake/world/d1/`), for the
//!    floors a texture alone leaves open: `LUT3GRO1` is brown earth, but
//!    `lut3`, `lut4` and `lut6` stand in a burnt forest of bare black trunks;
//!    `WOL1GROU` is olive moss under a yellow haze, taken as grassland.
//!
//! **Then the worlds' lore, and the owner's decision** (his answer 9 to wave
//! 2, from [the lore read](../../../docs/design/world-lore.md)): `gra1`-`gra5`
//! are Gravenhague's boiled-away seabed, so **desert** (a dry seabed), not
//! lava; `lut3`, `lut4` and `lut6` are Luthien's Kado-Guchi Valley, a war's
//! **burnt forest** with no volcanic rock: the charred snags, burnt shrubs
//! and ash grass D1 made for "volcanic", with the rock set's boulders and
//! scree in a darker stone. `wol` stays grassland until a wetland set is
//! made. D1's volcanic set went with them.
//!
//! The census asserts that **every campaign map sharing a floor image
//! shares a biome**, so the table cannot drift from the rule it was built
//! by.
//!
//! **The Solaris arenas (`sol1`–`sol6`) take no dressing**: four of them
//! floor in asphalt (two suppress the floor quad entirely, being indoor) and
//! all six are walled arenas. That is a question for the owner, not a rule
//! the game carries.
//!
//! **The 13 MercNet maps are the owner's, map by map** (item 6 of the next
//! ten; his answers to checklists 19 and 20, 2026-11-13, from a still of
//! each map in a net game and the planet `docs/behavior/netmech.md` names):
//! Rock for the canyons `bas1`, `bas2` and `freb`; Desert for `bas3`, `bas4`
//! and `fre2`; Grassland for `fre1` and `fre3`; Ice for `fre5`; none for the
//! arenas `fal1`, `fre7` and `fre8` and the maze `frea`. They floor in
//! campaign images, and not by the floor rule: `bas1` to `bas4`, `frea` and
//! `freb` all in `SIG1GROU`, the `sig` maps' desert dirt, and `fal1` in
//! `MCC1GROU`. So the census holds them to his table ([`MERCNET`]), not to
//! the floor rule.

/// A world's dressing family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Biome {
    Desert,
    Ice,
    Grassland,
    Rock,
    BurntForest,
}

impl Biome {
    pub const ALL: [Biome; 5] = [
        Biome::Desert,
        Biome::Ice,
        Biome::Grassland,
        Biome::Rock,
        Biome::BurntForest,
    ];

    /// Its name in packages, folders and the cache: `burnt_forest` for the
    /// burnt forest.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Biome::Desert => "desert",
            Biome::Ice => "ice",
            Biome::Grassland => "grassland",
            Biome::Rock => "rock",
            Biome::BurntForest => "burnt_forest",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Biome> {
        Biome::ALL.into_iter().find(|b| b.name() == name)
    }
}

use Biome::{BurntForest, Desert, Grassland, Ice, Rock};

/// The MercNet maps' scenes, `<id>scn1`: the rows of [`SCENES`] the owner
/// chose map by map rather than by the floor rule.
pub const MERCNET: [&str; 13] = [
    "bas1scn1", "bas2scn1", "bas3scn1", "bas4scn1", "fal1scn1", "fre1scn1", "fre2scn1", "fre3scn1",
    "fre5scn1", "fre7scn1", "fre8scn1", "freascn1", "frebscn1",
];

/// Every map (every scene with a planet record, the archive's 68 and the
/// 13 MercNet maps beside it), by scene name: its biome, or `None` for a
/// map that takes no dressing.
pub const SCENES: &[(&str, Option<Biome>)] = &[
    ("bas1scn1", Some(Rock)),
    ("bas2scn1", Some(Rock)),
    ("bas3scn1", Some(Desert)),
    ("bas4scn1", Some(Desert)),
    ("bet1scn1", Some(Grassland)),
    ("bet2scn1", Some(Grassland)),
    ("bet3scn1", Some(Grassland)),
    ("bet4scn1", Some(Grassland)),
    ("bet5scn1", Some(Grassland)),
    ("big1scn1", Some(Rock)),
    ("buz1scn1", Some(Desert)),
    ("dom1scn1", Some(Desert)),
    ("dou1scn1", Some(Grassland)),
    ("dow2scn1", Some(Rock)),
    ("fal1scn1", None),
    ("fre1scn1", Some(Grassland)),
    ("fre2scn1", Some(Desert)),
    ("fre3scn1", Some(Grassland)),
    ("fre5scn1", Some(Ice)),
    ("fre7scn1", None),
    ("fre8scn1", None),
    ("freascn1", None),
    ("frebscn1", Some(Rock)),
    ("gra1scn1", Some(Desert)),
    ("gra2scn1", Some(Desert)),
    ("gra3scn1", Some(Desert)),
    ("gra4scn1", Some(Desert)),
    ("gra5scn1", Some(Desert)),
    ("iva1scn1", Some(Ice)),
    ("iva2scn1", Some(Ice)),
    ("iva3scn1", Some(Ice)),
    ("iva4scn1", Some(Ice)),
    ("iva5scn1", Some(Ice)),
    ("lut1scn1", Some(Rock)),
    ("lut2scn1", Some(Rock)),
    ("lut3scn1", Some(BurntForest)),
    ("lut4scn1", Some(BurntForest)),
    ("lut5scn1", Some(Rock)),
    ("lut6scn1", Some(BurntForest)),
    ("mcc1scn1", Some(Desert)),
    ("mcc2scn1", Some(Desert)),
    ("mcc3scn1", Some(Desert)),
    ("mcc4scn1", Some(Desert)),
    ("mcc5scn1", Some(Desert)),
    ("mcc6scn1", Some(Desert)),
    ("mcc7scn1", Some(Desert)),
    ("med1scn1", Some(Rock)),
    ("mou1scn1", Some(Rock)),
    ("myb1scn1", Some(Rock)),
    ("out1scn1", Some(Grassland)),
    ("out2scn1", Some(Grassland)),
    ("out3scn1", Some(Grassland)),
    ("out4scn1", Some(Grassland)),
    ("rec1scn1", Some(Rock)),
    ("rec2scn1", Some(Rock)),
    ("rev1scn1", Some(Grassland)),
    ("rog1scn1", Some(Grassland)),
    ("sig1scn1", Some(Desert)),
    ("sig2scn1", Some(Desert)),
    ("sig3scn1", Some(Desert)),
    ("sig4scn1", Some(Desert)),
    ("sol1scn1", None),
    ("sol2scn1", None),
    ("sol3scn1", None),
    ("sol4scn1", None),
    ("sol5scn1", None),
    ("sol6scn1", None),
    ("spa1scn1", Some(Ice)),
    ("spa2scn1", Some(Ice)),
    ("spa3scn1", Some(Ice)),
    ("sur1scn1", Some(Grassland)),
    ("tra1scn1", Some(Rock)),
    ("tra2scn1", Some(Rock)),
    ("tra3scn1", Some(Rock)),
    ("tra4scn1", Some(Rock)),
    ("wol1scn1", Some(Grassland)),
    ("wol2scn1", Some(Grassland)),
    ("wol3scn1", Some(Grassland)),
    ("wol4scn1", Some(Grassland)),
    ("wol5scn1", Some(Grassland)),
    ("wou1scn1", Some(Grassland)),
];

/// Whether `scene` is one of the maps in [`SCENES`].
#[must_use]
pub fn is_map(scene: &str) -> bool {
    SCENES.iter().any(|(s, _)| *s == scene)
}

/// The biome of a scene, or `None` for a scene with no map or a map that
/// takes no dressing.
#[must_use]
pub fn for_scene(scene: &str) -> Option<Biome> {
    SCENES
        .iter()
        .find(|(s, _)| *s == scene)
        .and_then(|&(_, b)| b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_names_each_map_once_and_every_biome() {
        let mut names: Vec<&str> = SCENES.iter().map(|(s, _)| *s).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SCENES.len());
        assert_eq!(SCENES.len(), 68 + 13);
        let sorted = {
            let mut s: Vec<&str> = SCENES.iter().map(|(s, _)| *s).collect();
            s.sort_unstable();
            s
        };
        assert_eq!(
            SCENES.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
            sorted,
            "in name order"
        );
        // The MercNet maps, as the owner chose them (checklists 19 and 20).
        for (scene, chosen) in [
            ("bas1scn1", Some(Rock)),
            ("bas2scn1", Some(Rock)),
            ("bas3scn1", Some(Desert)),
            ("bas4scn1", Some(Desert)),
            ("fal1scn1", None),
            ("fre1scn1", Some(Grassland)),
            ("fre2scn1", Some(Desert)),
            ("fre3scn1", Some(Grassland)),
            ("fre5scn1", Some(Ice)),
            ("fre7scn1", None),
            ("fre8scn1", None),
            ("freascn1", None),
            ("frebscn1", Some(Rock)),
        ] {
            assert!(is_map(scene), "{scene}");
            assert!(MERCNET.contains(&scene), "{scene}");
            assert_eq!(for_scene(scene), chosen, "{scene}");
        }
        for b in Biome::ALL {
            assert!(
                SCENES.iter().filter(|(_, x)| *x == Some(b)).count() >= 2,
                "{} has fewer than two maps",
                b.name()
            );
            assert_eq!(Biome::from_name(b.name()), Some(b));
        }
        assert_eq!(for_scene("sig2scn1"), Some(Desert));
        assert_eq!(for_scene("sol1scn1"), None);
        assert!(is_map("sol1scn1"));
        assert!(!is_map("mis0scn1"));
    }
}
