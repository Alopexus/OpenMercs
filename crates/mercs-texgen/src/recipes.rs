//! The committed recipes: `recipes/<family>/<NAME>.json`, one per original,
//! named by the original's first name.
//!
//! They are compiled in, so the client can make a texture with nothing but
//! the player's archive. A test holds this list equal to the directory, and
//! holds each family's recipes equal to the families table's rows: one recipe
//! per key, with the table's names, kind, alpha and broad colour.

use crate::recipe::{Recipe, RecipeError};

macro_rules! committed {
    ($($family:literal / $name:literal),* $(,)?) => {
        &[$((
            concat!($family, "/", $name, ".json"),
            include_str!(concat!("../recipes/", $family, "/", $name, ".json")),
        )),*]
    };
}

/// Every committed recipe file: its path under `recipes/` and its text.
pub const COMMITTED: &[(&str, &str)] = committed![
    "facade" / "DOOR1",
    "facade" / "DOOR2",
    "facade" / "DOOR3",
    "facade" / "DOOR4",
    "facade" / "DOOR5",
    "facade" / "DOOR6",
    "facade" / "FLOOR1",
    "facade" / "FLOOR2",
    "facade" / "FLOOR3",
    "facade" / "FLOOR4",
    "facade" / "FLOOR5",
    "facade" / "FLOOR6",
    "facade" / "FORTPOLE",
    "facade" / "FORTWALL",
    "facade" / "ITRWLD01",
    "facade" / "ITRWLD02",
    "facade" / "ITRWLD03",
    "facade" / "ITRWLD10",
    "facade" / "ITRWLD12",
    "facade" / "ITRWLD16",
    "facade" / "ITRWLD18",
    "facade" / "ITRWLD19",
    "facade" / "ITRWLD20",
    "facade" / "ITRWLD22",
    "facade" / "ITRWLD23",
    "facade" / "ITRWLD25",
    "facade" / "ITRWLD27",
    "facade" / "ITRWLD36",
    "facade" / "ITRWLD37",
    "facade" / "ITRWLD38",
    "facade" / "ITRWLD39",
    "facade" / "ITRWLD40",
    "facade" / "ITRWLD41",
    "facade" / "M1CODOOR",
    "facade" / "M1COROOF",
    "facade" / "M1COWALL",
    "facade" / "M1HADOOR",
    "facade" / "M1HAROOF",
    "facade" / "M1HAWALL",
    "facade" / "M1TWROOF",
    "facade" / "M1TWWALL",
    "facade" / "UTRWLD01",
    "facade" / "UTRWLD02",
    "facade" / "UTRWLD03",
    "facade" / "UTRWLD10",
    "facade" / "UTRWLD12",
    "facade" / "UTRWLD16",
    "facade" / "UTRWLD18",
    "facade" / "UTRWLD19",
    "facade" / "UTRWLD20",
    "facade" / "UTRWLD22",
    "facade" / "UTRWLD23",
    "facade" / "UTRWLD27",
    "facade" / "UTRWLD36",
    "facade" / "UTRWLD37",
    "facade" / "UTRWLD38",
    "facade" / "UTRWLD39",
    "facade" / "UTRWLD40",
    "facade" / "UTRWLD41",
    "facade" / "WINDOW1",
    "facade" / "WINDOW2",
    "facade" / "WINDOW3",
    "facade" / "WINDOW4",
    "facade" / "WINDOW5",
    "facade" / "WINDOW6",
    "facade" / "WINDOW9",
    "ground" / "BIG1GRO1",
    "ground" / "BIG1GRO3",
    "ground" / "BUZ1GRO1",
    "ground" / "BUZ1GRO2",
    "ground" / "BUZ1GRO3",
    "ground" / "DOM1GRO1",
    "ground" / "DOM1GRO3",
    "ground" / "DOW1GRO1",
    "ground" / "DOW1GRO2",
    "ground" / "GRA1GRO1",
    "ground" / "GRA1GRO2",
    "ground" / "GRA1GRO3",
    "ground" / "GRASS00",
    "ground" / "IVA1CLIF",
    "ground" / "IVA1GROU",
    "ground" / "LUT1GRO1",
    "ground" / "LUT3GRO1",
    "ground" / "LUT3GRO3",
    "ground" / "MCC1GROU",
    "ground" / "MCC1ROCK",
    "ground" / "MCC2GROU",
    "ground" / "MED1GRO1",
    "ground" / "MOU1GRO1",
    "ground" / "MOU1GRO3",
    "ground" / "MYB1GRO1",
    "ground" / "MYB1GRO2",
    "ground" / "OUT1GROU",
    "ground" / "REC1GRO1",
    "ground" / "REV1GRO1",
    "ground" / "ROG1GRO1",
    "ground" / "ROG1GRO3",
    "ground" / "RUBBLE",
    "ground" / "SIG1CLIF",
    "ground" / "SIG1GROU",
    "ground" / "SPAICE1",
    "ground" / "SUR1GRO1",
    "ground" / "SUR1GRO3",
    "ground" / "TRA1GROU",
    "ground" / "WOL1GROU",
    "ground" / "WOU1GRO1",
    "ground" / "WOU1GRO3",
    "metal-panel" / "ITRWLD05",
    "metal-panel" / "ITRWLD06",
    "metal-panel" / "ITRWLD08",
    "metal-panel" / "ITRWLD14",
    "metal-panel" / "ITRWLD15",
    "metal-panel" / "ITRWLD30",
    "metal-panel" / "ITRWLD32",
    "metal-panel" / "ITRWLD34",
    "metal-panel" / "M1TWLEGS",
    "metal-panel" / "PLATEA1",
    "metal-panel" / "PLATEA2",
    "metal-panel" / "PLATEA3",
    "metal-panel" / "PLATEA4",
    "metal-panel" / "PLATEA5",
    "metal-panel" / "PLATEA6",
    "metal-panel" / "PLATEB1",
    "metal-panel" / "PLATEB2",
    "metal-panel" / "PLATEB3",
    "metal-panel" / "PLATEB4",
    "metal-panel" / "PLATEB5",
    "metal-panel" / "PLATEB6",
    "metal-panel" / "PLATEC1",
    "metal-panel" / "PLATEC2",
    "metal-panel" / "PLATEC3",
    "metal-panel" / "PLATEC4",
    "metal-panel" / "PLATEC5",
    "metal-panel" / "PLATEC6",
    "metal-panel" / "PLATED1",
    "metal-panel" / "PLATED2",
    "metal-panel" / "PLATED3",
    "metal-panel" / "PLATED4",
    "metal-panel" / "PLATED5",
    "metal-panel" / "PLATED6",
    "metal-panel" / "PLATEE1",
    "metal-panel" / "PLATEE2",
    "metal-panel" / "PLATEE3",
    "metal-panel" / "PLATEE4",
    "metal-panel" / "PLATEE5",
    "metal-panel" / "PLATEE6",
    "metal-panel" / "PLATEF1",
    "metal-panel" / "PLATEF2",
    "metal-panel" / "PLATEF3",
    "metal-panel" / "PLATEF4",
    "metal-panel" / "PLATEF5",
    "metal-panel" / "PLATEF6",
    "metal-panel" / "PLATEG1",
    "metal-panel" / "PLATEG2",
    "metal-panel" / "PLATEG3",
    "metal-panel" / "PLATEG4",
    "metal-panel" / "PLATEG5",
    "metal-panel" / "PLATEG6",
    "metal-panel" / "PLATEH1",
    "metal-panel" / "PLATEH2",
    "metal-panel" / "PLATEH3",
    "metal-panel" / "PLATEH4",
    "metal-panel" / "PLATEH5",
    "metal-panel" / "PLATEH6",
    "metal-panel" / "SLHORIC",
    "metal-panel" / "SLMESH",
    "metal-panel" / "SLMETSPC",
    "metal-panel" / "SLPLAINC",
    "metal-panel" / "SLVENTC",
    "metal-panel" / "SRVERTC",
    "metal-panel" / "SSMESH",
    "metal-panel" / "SSMETSUC",
    "metal-panel" / "SSMETSUR",
    "metal-panel" / "SSVENTC",
    "metal-panel" / "SSVERTC",
    "metal-panel" / "SWEPGH1",
    "metal-panel" / "SWEPGH2",
    "metal-panel" / "SWEPGH3",
    "metal-panel" / "SWEPGH4",
    "metal-panel" / "SWEPGH5",
    "metal-panel" / "SWEPMP1C",
    "metal-panel" / "SWEPMP2C",
    "metal-panel" / "SWEPMP3C",
    "metal-panel" / "SWEPMP4C",
    "metal-panel" / "SWEPMP5C",
    "metal-panel" / "SWEPMP6C",
    "metal-panel" / "SWEPMP7C",
    "metal-panel" / "SWEPMP8C",
    "metal-panel" / "SWEPMP9C",
    "metal-panel" / "UTRWLD05",
    "metal-panel" / "UTRWLD06",
    "metal-panel" / "UTRWLD08",
    "metal-panel" / "UTRWLD13",
    "metal-panel" / "UTRWLD14",
    "metal-panel" / "UTRWLD15",
    "metal-panel" / "UTRWLD25",
    "metal-panel" / "UTRWLD30",
    "metal-panel" / "UTRWLD34",
    "paved" / "ASPHALT0",
    "paved" / "ASPHALT1",
    "paved" / "ASPHALTI",
    "paved" / "ASPHALTS",
    "paved" / "ROOFTOP0",
    "paved" / "SIDEWAL0",
    "paved" / "STREET00",
    "paved" / "STREET01",
    "signage" / "THCLBEAR",
    "signage" / "THCLSJAG",
    "signage" / "THCLWOLF",
    "signage" / "THDRACON",
    "signage" / "THFEDCOM",
    "signage" / "THHANSON",
    "signage" / "THPIRAT1",
    "vehicle-prop" / "SLIGHT",
];

/// Every committed recipe, parsed, in [`COMMITTED`]'s order.
///
/// # Errors
///
/// A committed recipe does not parse; the tests catch that first.
pub fn committed() -> Result<Vec<Recipe>, RecipeError> {
    COMMITTED
        .iter()
        .map(|(path, text)| {
            Recipe::parse(text).map_err(|error| RecipeError(format!("{path}: {error}")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::families::{self, Family};
    use crate::generate::{generate_on, seams};
    use crate::key::TextureKey;

    #[test]
    fn every_committed_recipe_parses_and_is_filed_by_its_family_and_name() {
        for (path, text) in COMMITTED {
            let recipe = Recipe::parse(text).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(
                *path,
                format!("{}/{}.json", recipe.family, recipe.name()),
                "{path} is filed under the wrong name"
            );
        }
    }

    /// The list is the directory: a recipe file nobody lists is a recipe
    /// nobody makes.
    #[test]
    fn the_list_is_the_directory() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("recipes");
        let mut on_disk = BTreeSet::new();
        for family in std::fs::read_dir(&root).unwrap() {
            let family = family.unwrap();
            for file in std::fs::read_dir(family.path()).unwrap() {
                let name = file.unwrap().file_name().into_string().unwrap();
                on_disk.insert(format!(
                    "{}/{name}",
                    family.file_name().into_string().unwrap()
                ));
            }
        }
        let listed: BTreeSet<String> = COMMITTED.iter().map(|(p, _)| (*p).to_owned()).collect();
        assert_eq!(on_disk, listed);
        assert_eq!(listed.len(), COMMITTED.len(), "a recipe is listed twice");
    }

    /// **Every ground texture has a recipe**: one per key of the families
    /// table's ground rows, carrying the row's names, kind, alpha and broad
    /// colour; and no recipe for a key the table does not have.
    #[test]
    fn every_ground_texture_has_one_recipe_that_agrees_with_the_table() {
        let rows = families::table().unwrap();
        let recipes = committed().unwrap();
        let mut by_key: BTreeMap<TextureKey, &Recipe> = BTreeMap::new();
        for recipe in &recipes {
            assert!(
                by_key.insert(recipe.texture_key(), recipe).is_none(),
                "two recipes for {}",
                recipe.key
            );
        }
        let rows_by_key: BTreeMap<TextureKey, _> = rows.iter().map(|r| (r.key, r)).collect();
        for recipe in &recipes {
            assert!(
                rows_by_key.contains_key(&recipe.texture_key()),
                "{} names a key the table lacks",
                recipe.name()
            );
        }
        let ground: Vec<_> = rows.iter().filter(|r| r.family == Family::Ground).collect();
        assert_eq!(ground.len(), 41);
        for row in ground {
            let recipe = by_key
                .get(&row.key)
                .unwrap_or_else(|| panic!("no recipe for {} ({})", row.name(), row.key));
            assert_eq!(recipe.names, row.names, "{}", row.name());
            assert_eq!(recipe.family, row.family.slug(), "{}", row.name());
            assert_eq!(recipe.kind, row.kind, "{}", row.name());
            assert_eq!(recipe.alpha.slug(), row.alpha, "{}", row.name());
            assert_eq!(recipe.colour.0, row.broad_colour, "{}", row.name());
        }
    }

    /// **Every metal-panel, vehicle-prop and paved texture has a recipe**
    /// (T3m): one per key of those families' rows, carrying the row's names,
    /// kind, alpha and broad colour.
    #[test]
    fn every_metal_vehicle_and_paved_texture_has_one_recipe_that_agrees_with_the_table() {
        let rows = families::table().unwrap();
        let recipes = committed().unwrap();
        let by_key: BTreeMap<TextureKey, &Recipe> =
            recipes.iter().map(|r| (r.texture_key(), r)).collect();
        let mut counts = BTreeMap::new();
        for row in rows.iter().filter(|r| {
            matches!(
                r.family,
                Family::MetalPanel | Family::VehicleProp | Family::Paved
            )
        }) {
            let recipe = by_key
                .get(&row.key)
                .unwrap_or_else(|| panic!("no recipe for {} ({})", row.name(), row.key));
            assert_eq!(recipe.names, row.names, "{}", row.name());
            assert_eq!(recipe.family, row.family.slug(), "{}", row.name());
            assert_eq!(recipe.kind, row.kind, "{}", row.name());
            assert_eq!(recipe.alpha.slug(), row.alpha, "{}", row.name());
            assert_eq!(recipe.colour.0, row.broad_colour, "{}", row.name());
            *counts.entry(row.family.slug()).or_insert(0) += 1;
        }
        assert_eq!(
            counts,
            BTreeMap::from([("metal-panel", 91), ("paved", 8), ("vehicle-prop", 1)])
        );
    }

    /// The facade rows the recipes leave out: `ROOF1` to `ROOF6`, which draw
    /// near-wholly clear on the device, until how the original presents
    /// them is read from the binary (T2's open edge).
    const ROOFS: [&str; 6] = ["ROOF1", "ROOF2", "ROOF3", "ROOF4", "ROOF5", "ROOF6"];

    /// **Every facade and signage texture has a recipe**, but the roofs
    /// above: one per key, carrying the row's names, kind, alpha and broad
    /// colour, each with a structure map traced from its original.
    #[test]
    fn every_facade_and_signage_texture_has_one_recipe_that_agrees_with_the_table() {
        let rows = families::table().unwrap();
        let recipes = committed().unwrap();
        let by_key: BTreeMap<TextureKey, &Recipe> =
            recipes.iter().map(|r| (r.texture_key(), r)).collect();
        assert_eq!(by_key.len(), recipes.len(), "two recipes share a key");
        for (family, expected) in [(Family::Facade, 66), (Family::Signage, 7)] {
            let wanted: Vec<_> = rows
                .iter()
                .filter(|r| r.family == family && !ROOFS.contains(&r.name()))
                .collect();
            assert_eq!(wanted.len(), expected, "{family:?}");
            for row in wanted {
                let recipe = by_key
                    .get(&row.key)
                    .unwrap_or_else(|| panic!("no recipe for {} ({})", row.name(), row.key));
                assert_eq!(recipe.names, row.names, "{}", row.name());
                assert_eq!(recipe.family, row.family.slug(), "{}", row.name());
                assert_eq!(recipe.kind, row.kind, "{}", row.name());
                assert_eq!(recipe.alpha.slug(), row.alpha, "{}", row.name());
                assert_eq!(recipe.colour.0, row.broad_colour, "{}", row.name());
                assert!(
                    recipe.structure.is_some(),
                    "{} keeps its layout",
                    row.name()
                );
            }
            let made = recipes.iter().filter(|r| r.family == family.slug()).count();
            assert_eq!(made, expected, "{family:?}: a recipe for a row left out");
        }
        for roof in ROOFS {
            assert!(
                recipes.iter().all(|r| !r.names.iter().any(|n| n == roof)),
                "{roof} has a recipe"
            );
        }
    }

    /// A stand-in for a structured recipe's original, which the tests do not
    /// have: the regions' key colours in stripes, so every region is
    /// present, solid in a disc where the alpha is drawn.
    fn stand_in(recipe: &Recipe) -> Vec<u8> {
        let structure = recipe.structure.as_ref().unwrap();
        let keys: Vec<[u8; 3]> = structure
            .regions
            .iter()
            .flat_map(|r| r.keys.iter().map(|k| k.0))
            .collect();
        // There and back (0, 1, 2, 1), shifted half a stripe, so the wrap
        // falls inside a stripe and every step is inside the image.
        let order: Vec<usize> = (0..keys.len())
            .chain((1..keys.len().saturating_sub(1)).rev())
            .collect();
        let half = 32 / order.len();
        let mut rgba = Vec::new();
        for y in 0..64usize {
            for x in 0..64usize {
                let c = keys[order[(x + half) % 64 * order.len() / 64]];
                let (dx, dy) = (x as f32 - 31.5, y as f32 - 31.5);
                let a = if recipe.alpha == crate::recipe::Alpha::Opaque
                    || dx * dx + dy * dy < 26.0 * 26.0
                {
                    255
                } else {
                    0
                };
                rgba.extend([c[0], c[1], c[2], a]);
            }
        }
        rgba
    }

    /// Every structured recipe's materials keep its colour and tile, made
    /// from a stand-in original (the archive test makes them from the real
    /// ones), and give the same bytes on 1 and 3 threads.
    #[test]
    fn every_structured_recipe_makes_seamless_maps_in_its_colour_from_a_stand_in() {
        for mut recipe in committed()
            .unwrap()
            .into_iter()
            .filter(|r| r.structure.is_some())
        {
            // The traced rectangles go: a door that meets the ground at the
            // tile's edge is the original's layout, not a seam (the archive
            // test holds the remake seamless wherever its original is).
            for region in &mut recipe.structure.as_mut().unwrap().regions {
                region.areas.clear();
            }
            // At the original's own size, so every edge of the layout falls
            // between two lines, inside as across the wrap.
            let n = 64usize;
            let rgba = stand_in(&recipe);
            let original = crate::generate::Original {
                width: 64,
                height: 64,
                rgba: &rgba,
            };
            let maps = crate::generate::make(&recipe, n as u32, Some(original), 3);
            assert_eq!(
                maps,
                crate::generate::make(&recipe, n as u32, Some(original), 1),
                "{}",
                recipe.name()
            );
            let weight: f64 = maps.albedo.chunks_exact(4).map(|t| f64::from(t[3])).sum();
            for k in 0..3 {
                let mean = maps
                    .albedo
                    .chunks_exact(4)
                    .map(|t| f64::from(t[k]) * f64::from(t[3]))
                    .sum::<f64>()
                    / weight;
                let target = f64::from(recipe.colour.0[k]);
                assert!(
                    (mean - target).abs() < 4.0,
                    "{}: channel {k} mean {mean:.1} against {target}",
                    recipe.name()
                );
            }
            for (name, map) in [
                ("albedo", &maps.albedo),
                ("normal", &maps.normal),
                ("orm", &maps.orm),
            ] {
                for seam in seams(map, n) {
                    assert!(seam.is_seamless(), "{} {name}: {seam:?}", recipe.name());
                }
            }
        }
    }

    /// Every committed recipe makes maps that keep its colour and tile; at a
    /// small size, so the test stays quick. A made thing's shapes (a seam half
    /// an original texel wide) alias below about 96 texels, so the families
    /// past the ground are checked there. A recipe that needs its original
    /// is not made here: a structured one is made from a stand-in above, and
    /// one that keeps its original's alpha in the archive test.
    #[test]
    fn every_committed_recipe_makes_seamless_maps_in_its_colour() {
        for recipe in committed()
            .unwrap()
            .into_iter()
            .filter(|r| r.structure.is_none() && r.alpha == crate::recipe::Alpha::Opaque)
        {
            let n = if recipe.family == "ground" { 48 } else { 96 };
            let maps = generate_on(&recipe, n as u32, None, 4).unwrap();
            for k in 0..3 {
                let mean = maps
                    .albedo
                    .chunks_exact(4)
                    .map(|t| f64::from(t[k]))
                    .sum::<f64>()
                    / (n * n) as f64;
                let target = f64::from(recipe.colour.0[k]);
                assert!(
                    (mean - target).abs() < 4.0,
                    "{}: channel {k} mean {mean:.1} against {target}",
                    recipe.name()
                );
            }
            for (name, map) in [
                ("albedo", &maps.albedo),
                ("normal", &maps.normal),
                ("orm", &maps.orm),
            ] {
                for seam in seams(map, n) {
                    assert!(seam.is_seamless(), "{} {name}: {seam:?}", recipe.name());
                }
            }
        }
    }
}
