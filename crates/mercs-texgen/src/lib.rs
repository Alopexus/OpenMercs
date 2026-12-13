//! The remade textures' generator: one committed recipe per original image,
//! producing albedo, normal and ORM maps at a chosen resolution.
//!
//! Stream T of [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md),
//! and [ADR 0047](../../../docs/decisions/0047-remade-textures.md).
//! Deterministic: the same recipe at the same resolution gives the same bytes
//! on any machine. Recipes are committed; the images they produce go to a
//! local cache and never into the repository.
//!
//! A recipe names the original it remakes by [`key::TextureKey`], the hash of
//! the original's decoded pixels; see [`key`] for the exact definition the
//! loader and the generator share. [`families`] is the table that classifies
//! every bound original into a material family, the generator's starting
//! point. [`recipe`] is the recipe format, [`generate`] makes one into maps,
//! [`recipes`] holds the committed recipes, and [`noise`] and [`alpha`] are
//! the generator's parts. [`cache`] keeps the maps made on the player's disk
//! (T4). [`sky`] makes the remade sky's layers (T5). [`spires`] builds the
//! modern sky's distant mountains from a dome's skyline, and [`weather`]
//! holds each mission's weather as its records decide it (N17).
//! [`variants`] derives a ground recipe's family variant (M8).

pub mod alpha;
pub mod cache;
pub mod celestial;
pub mod families;
pub mod generate;
pub mod key;
pub mod noise;
pub mod recipe;
pub mod recipes;
pub mod remade;
pub mod shapes;
pub mod sky;
pub mod spires;
pub mod structure;
pub mod variants;
pub mod weather;

pub use families::{Family, FamilyRow};
pub use generate::{
    DEFAULT_SIZE, GenerateError, LOWER_SIZE, Maps, Original, Seam, generate, generate_on, seams,
};
pub use key::{KEY_DOMAIN, KeyError, TextureKey, pixel_key};
pub use recipe::{Recipe, RecipeError};

/// The generator's version. A change to the generator that moves any byte of
/// any recipe's maps raises it, and with it every [`Recipe::digest`], so a
/// cache keyed by the digest regenerates. The pinned-bytes test
/// (`generate::tests::the_bytes_are_pinned`) fails until it is raised.
pub const GENERATOR_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    /// **No platform transcendental in the generator.** `sin`, `exp`,
    /// `powf` and their kin round differently by library and by GPU, so a
    /// map built on one would differ from machine to machine. The generator's
    /// sources are read and refused if one appears outside a comment.
    #[test]
    fn the_generator_calls_no_transcendental_function() {
        let sources = [
            ("noise.rs", include_str!("noise.rs")),
            ("generate.rs", include_str!("generate.rs")),
            ("alpha.rs", include_str!("alpha.rs")),
            ("recipe.rs", include_str!("recipe.rs")),
            ("shapes.rs", include_str!("shapes.rs")),
            ("structure.rs", include_str!("structure.rs")),
            ("sky.rs", include_str!("sky.rs")),
            ("celestial.rs", include_str!("celestial.rs")),
            ("spires.rs", include_str!("spires.rs")),
            ("weather.rs", include_str!("weather.rs")),
            ("variants.rs", include_str!("variants.rs")),
        ];
        let forbidden = [
            ".sin(",
            ".cos(",
            ".tan(",
            ".asin(",
            ".acos(",
            ".atan(",
            ".atan2(",
            ".sin_cos(",
            ".exp(",
            ".exp2(",
            ".exp_m1(",
            ".ln(",
            ".log(",
            ".log2(",
            ".log10(",
            ".ln_1p(",
            ".powf(",
            ".powi(",
            ".cbrt(",
            ".hypot(",
            ".sinh(",
            ".cosh(",
            ".tanh(",
            ".mul_add(",
        ];
        for (file, text) in sources {
            for (number, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                for call in forbidden {
                    assert!(
                        !code.contains(call),
                        "{file}:{} calls {call}: {line}",
                        number + 1
                    );
                }
            }
        }
    }
}
