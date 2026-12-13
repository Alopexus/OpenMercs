//! **Enhanced's remade images** (wave 5, P10; the owner's Q9 of stage 7:
//! "lets make the runway a paved texture please and I'd also like to remake
//! the '07' decal on the start of the runway at higher resolution (and the
//! same goes for any other decals/billboards in the game, preferably)", and
//! of Classic: "Agreed, enhanced only.").
//!
//! The committed recipes ([`crate::recipes`]) remake each bound original by
//! its pixel key, one recipe a key, as the families table classes it. These
//! are departures beside them, `remade/<family>/<NAME>.json`, each naming by
//! its `key` the image it stands in for under Enhanced:
//!
//! - **a decal redrawn**: a palette image the 8-bit build's libraries bind
//!   and the world restores (`mercs_app::restored_images`), which has no
//!   pixel key of its own (its colours are the scene's palette's), is found
//!   by its name ([`restored_key`]). Its lettering is laid out as shapes
//!   measured from the original's pixels, and its keyed areas by a
//!   [`crate::recipe::Cutout`], so nothing of the original is read when the
//!   maps are made and they ship like any free recipe's. The '07' (P10) and
//!   sol1's billboard, `LRANIM01`-`32` (P11: "Death or Glory" in red script,
//!   its strokes laid along the original lettering's outline, each frame's
//!   cutout the strokes that frame paints and its colour by column as the
//!   frame's own; written by `tools/remake/remade_lranim.py`).
//! - **buz1's runway paved**: the strips' own copy of `BUZ1GRO3` (W13's
//!   marking alias, whose key is the image's key with every byte turned)
//!   drawn in a paved material in its place. Two are committed, a concrete
//!   and an asphalt; the client picks one.
//!
//! The client adds them to the recipes it draws with, under its own levers
//! (`mercs-client`'s `resident_world::remade_images`); Classic never draws a
//! remade texture. The families table and [`crate::recipes::committed`] are
//! unchanged.

use sha2::{Digest, Sha256};

use crate::key::TextureKey;
use crate::recipe::{Recipe, RecipeError};

macro_rules! remade {
    ($($family:literal / $name:literal),* $(,)?) => {
        &[$((
            concat!($family, "/", $name, ".json"),
            include_str!(concat!("../remade/", $family, "/", $name, ".json")),
        )),*]
    };
}

/// Every remade recipe file: its path under `remade/` and its text.
pub const REMADE: &[(&str, &str)] = remade![
    "paved" / "BUZ1GRO3-ASPHALT",
    "paved" / "BUZ1GRO3-CONCRETE",
    "signage" / "NUM07",
    // sol1's billboard, its 32 frames (P11; `tools/remake/remade_lranim.py`).
    "signage" / "LRANIM01",
    "signage" / "LRANIM02",
    "signage" / "LRANIM03",
    "signage" / "LRANIM04",
    "signage" / "LRANIM05",
    "signage" / "LRANIM06",
    "signage" / "LRANIM07",
    "signage" / "LRANIM08",
    "signage" / "LRANIM09",
    "signage" / "LRANIM10",
    "signage" / "LRANIM11",
    "signage" / "LRANIM12",
    "signage" / "LRANIM13",
    "signage" / "LRANIM14",
    "signage" / "LRANIM15",
    "signage" / "LRANIM16",
    "signage" / "LRANIM17",
    "signage" / "LRANIM18",
    "signage" / "LRANIM19",
    "signage" / "LRANIM20",
    "signage" / "LRANIM21",
    "signage" / "LRANIM22",
    "signage" / "LRANIM23",
    "signage" / "LRANIM24",
    "signage" / "LRANIM25",
    "signage" / "LRANIM26",
    "signage" / "LRANIM27",
    "signage" / "LRANIM28",
    "signage" / "LRANIM29",
    "signage" / "LRANIM30",
    "signage" / "LRANIM31",
    "signage" / "LRANIM32",
];

/// What a restored image's key is made from, before its name.
pub const RESTORED_KEY_DOMAIN: &[u8] = b"OpenMercs restored image key v1\0";

/// **The key a restored palette image is found by**: the SHA-256 of
/// [`RESTORED_KEY_DOMAIN`] and its `CEL` name upper-cased. A palette image's
/// pixels are its scene's palette's, so a pixel key would differ by map; the
/// name is the same everywhere.
#[must_use]
pub fn restored_key(name: &str) -> TextureKey {
    let mut hasher = Sha256::new();
    hasher.update(RESTORED_KEY_DOMAIN);
    hasher.update(name.to_ascii_uppercase().as_bytes());
    TextureKey(hasher.finalize().into())
}

/// **A key with every byte turned**: the key of W13's marking alias of an
/// image (`mercs-client`'s `markings::own_key`).
#[must_use]
pub fn turned(key: TextureKey) -> TextureKey {
    TextureKey(key.0.map(|b| !b))
}

/// Every remade recipe, parsed, in [`REMADE`]'s order.
///
/// # Errors
///
/// A remade recipe does not parse; the tests catch that first.
pub fn remade() -> Result<Vec<Recipe>, RecipeError> {
    REMADE
        .iter()
        .map(|(path, text)| {
            Recipe::parse(text).map_err(|error| RecipeError(format!("remade/{path}: {error}")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::generate::{generate_on, seams};
    use crate::recipe::Alpha;

    fn named(name: &str) -> Recipe {
        remade()
            .unwrap()
            .into_iter()
            .find(|r| r.name() == name)
            .unwrap_or_else(|| panic!("{name} is remade"))
    }

    /// Every remade recipe parses and is filed by its family and first name;
    /// the list is the directory.
    #[test]
    fn the_list_is_the_directory_and_every_file_parses() {
        for (path, text) in REMADE {
            let recipe = Recipe::parse(text).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(*path, format!("{}/{}.json", recipe.family, recipe.name()));
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("remade");
        let mut on_disk = BTreeSet::new();
        for family in std::fs::read_dir(&root).unwrap() {
            let family = family.unwrap();
            for file in std::fs::read_dir(family.path()).unwrap() {
                on_disk.insert(format!(
                    "{}/{}",
                    family.file_name().to_string_lossy(),
                    file.unwrap().file_name().to_string_lossy()
                ));
            }
        }
        let listed: BTreeSet<String> = REMADE.iter().map(|(p, _)| (*p).to_owned()).collect();
        assert_eq!(listed, on_disk);
    }

    /// **None of them reads the original**: no structure to trace, and a
    /// keyed one draws its own cutout, so their maps ship (ADR 0047
    /// decision 7) and the client never needs a restored image's pixels.
    #[test]
    fn no_remade_recipe_reads_its_original() {
        for recipe in remade().unwrap() {
            assert!(!recipe.needs_original(), "{}", recipe.name());
            assert!(recipe.emission.is_empty() && recipe.windows.is_none());
        }
    }

    /// The '07' is found by its name; the runway's two by the strips'
    /// alias of `BUZ1GRO3` (the committed recipe's key, turned).
    #[test]
    fn each_names_the_image_it_stands_in_for() {
        assert_eq!(named("NUM07").texture_key(), restored_key("num07"));
        assert_ne!(restored_key("NUM07"), restored_key("NUM05"));
        let stone = crate::recipes::committed()
            .unwrap()
            .into_iter()
            .find(|r| r.name() == "BUZ1GRO3")
            .unwrap();
        for name in ["BUZ1GRO3-CONCRETE", "BUZ1GRO3-ASPHALT"] {
            let runway = named(name);
            assert_eq!(runway.texture_key(), turned(stone.texture_key()), "{name}");
            assert_eq!(runway.alpha, Alpha::Opaque);
        }
        assert_eq!(turned(turned(stone.texture_key())), stone.texture_key());
    }

    /// **The maps written out for review**: each remade recipe's albedo,
    /// normal and ORM at `MERCS_REMADE_SIZE` (2048 by default) as raw RGBA,
    /// `<name>-<size>-<map>.rgba`, into `MERCS_REMADE_DUMP`.
    ///
    /// ```text
    /// MERCS_REMADE_DUMP=<dir> cargo test --release -p mercs-texgen remade -- --ignored
    /// ```
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes review maps; set MERCS_REMADE_DUMP"]
    fn write_the_maps_for_review() {
        // The archive run passes `--ignored` with no folder named: nothing to write.
        let Ok(dir) = std::env::var("MERCS_REMADE_DUMP") else {
            eprintln!("MERCS_REMADE_DUMP is not set: no review maps written");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let size: u32 = std::env::var("MERCS_REMADE_SIZE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(2048);
        std::fs::create_dir_all(&dir).unwrap();
        for recipe in remade().unwrap() {
            let maps = crate::generate::generate(&recipe, size, None).unwrap();
            for (map, bytes) in [
                ("albedo", &maps.albedo),
                ("normal", &maps.normal),
                ("orm", &maps.orm),
            ] {
                let file = dir.join(format!("{}-{size}-{map}.rgba", recipe.name()));
                std::fs::write(file, bytes).unwrap();
            }
        }
    }

    /// **Each makes its maps with no original**, in its colour; the runway's
    /// tile without a seam, and the '07' keeps clear where the original is
    /// clear (its corners and between its numerals) and drawn on its
    /// strokes.
    #[test]
    fn each_makes_its_maps_with_no_original() {
        for recipe in remade().unwrap() {
            let maps = generate_on(&recipe, 128, None, 3).expect("made with no original");
            assert_eq!(maps, generate_on(&recipe, 128, None, 1).unwrap());
            if recipe.tiles {
                for (name, map) in [
                    ("albedo", &maps.albedo),
                    ("normal", &maps.normal),
                    ("orm", &maps.orm),
                ] {
                    for seam in seams(map, 128) {
                        assert!(seam.is_seamless(), "{} {name}: {seam:?}", recipe.name());
                    }
                }
            }
        }
        let maps = generate_on(&named("NUM07"), 256, None, 2).unwrap();
        let alpha = |x: f32, y: f32| {
            let (x, y) = ((x / 64.0 * 256.0) as usize, (y / 64.0 * 256.0) as usize);
            maps.albedo[4 * (y * 256 + x) + 3]
        };
        // Clear: the corners, above the numerals, the 0's hole, between them.
        for (x, y) in [
            (1.0, 1.0),
            (62.0, 62.0),
            (20.0, 5.0),
            (48.0, 30.0),
            (33.0, 40.0),
        ] {
            assert_eq!(alpha(x, y), 0, "clear at ({x}, {y})");
        }
        // Drawn: the 7's bar and stem, the 0's sides.
        for (x, y) in [
            (8.0, 18.0),
            (12.0, 26.0),
            (19.0, 47.0),
            (38.0, 24.0),
            (56.0, 24.0),
        ] {
            assert_eq!(alpha(x, y), 255, "drawn at ({x}, {y})");
        }
    }

    /// **sol1's billboard, frame by frame** (P11): each of the 32 frames is
    /// found by its name, keyed, and drawn at the middle of every stroke its
    /// cutout lays; the first frame (the 'D' alone) is clear right of the
    /// 'D', and the last (the original's empty frame) is clear everywhere.
    #[test]
    fn the_billboards_frames_draw_their_strokes() {
        use crate::recipe::Pattern;
        const SIZE: usize = 256;
        for n in 1..=32 {
            let name = format!("LRANIM{n:02}");
            let recipe = named(&name);
            assert_eq!(recipe.texture_key(), restored_key(&name));
            assert_eq!(recipe.alpha, Alpha::Keyed);
            let maps = generate_on(&recipe, SIZE as u32, None, 2).unwrap();
            let alpha = |u: f32, v: f32| {
                let (x, y) = ((u * SIZE as f32) as usize, (v * SIZE as f32) as usize);
                maps.albedo[4 * (y.min(SIZE - 1) * SIZE + x.min(SIZE - 1)) + 3]
            };
            let cutout = recipe.cutout.as_ref().expect("a cutout");
            match &cutout.paint {
                Pattern::Shapes(shapes) => {
                    for shape in &shapes.shapes {
                        let [x0, y0, x1, y1] = shape.line.expect("strokes");
                        let (u, v) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
                        assert!(alpha(u, v) >= 128, "{name}: clear at ({u}, {v})");
                    }
                }
                _ => {
                    assert_eq!(n, 32, "{name}: only the empty frame paints nothing");
                    assert!(maps.albedo.chunks(4).all(|t| t[3] == 0), "{name}");
                }
            }
            if n == 1 {
                for y in 0..SIZE {
                    for x in SIZE / 5..SIZE {
                        assert_eq!(maps.albedo[4 * (y * SIZE + x) + 3], 0, "{name} at {x}, {y}");
                    }
                }
            }
        }
    }
}
