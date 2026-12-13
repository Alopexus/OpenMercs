//! **A sheet laid over the ground as a marking keeps its own image under
//! Enhanced** (wave 5, W13, the owner's flight note of 2026-10-19: "The
//! runway on buz1scn1 is current wearing the regular enhanced ground
//! texture, not the runway texture, lets fix that.").
//!
//! **The cause.** Enhanced's slope materials (D13, [`crate::slope_materials`])
//! are chosen by the image: the remade texture of an image a pair names is
//! made as the pair's shallow material, world-mapped, with its steep one
//! blended in by slope ([`super::textures`]: `job.recipe = base`). `buz1scn1`'s
//! runway strips `TL1STRPR`, `TL1STRPS` and `TL1STRPQ` (buz1are1 #2-#4, flat
//! sheets 92 units over the mesa's top) bind `BUZ1GRO3` (registry `0x1E3`,
//! word `0x5DE3`), the pale pitted stone both original builds draw them in,
//! against the top's `BUZ1GRO1`; the BUZ pair turns `BUZ1GRO3` into its
//! shallow `BUZ1GRO2`, so under Enhanced with the remade textures the strips
//! drew the same cracked dirt as the top round them. The same image dresses
//! the mesa's pits' slopes, which are ground and keep the pair. The lines
//! `TL1LINEC` (`ASPHALT0`, a paved recipe no pair names) and `TL1LINEB`
//! (unbound in Titanium's archive, so drawn by neither build) were never
//! touched.
//!
//! **The rule.** A placement whose faces are all flat, each in an image whose
//! pair would draw a flat face in another material, and each lying over
//! another placement's face within [`OVER`] above it, is a marking: its faces
//! draw a copy of their image (an alias, [`MissionWorld::image_aliases`]),
//! whose texture key is the image's own key turned ([`own_key`]), so the
//! remade textures make it from the image's own recipe, mapped by the face's
//! own texels, with no pair. Over the 108 mission scenes the rule selects
//! buz1's three strips and nothing else (`marking_census`); iva's
//! `ASPHALTI`, bet's streets, mcc4's strips (`STREET00`) and sig4's road
//! (`ASPHALTS`) are paved images no pair names, which draw their own recipe
//! already.
//!
//! **Where it applies.** Only where the slope materials can reach: a look
//! that is not Classic's, the remade textures chosen and the slope materials
//! on ([`applies`]). Elsewhere nothing is aliased, and an alias draws its
//! source's texels anywhere the materials are not drawn, so the original
//! images, the stage and Classic draw as before. `MERCS_SHEET_MARKINGS=ground`
//! leaves the markings in the pair's material (the control). Drawing only:
//! no face, support or collider moves.

use mercs_app::world::MissionWorld;
use mercs_render::math::Vec3;
use mercs_render::raster::Face;
use mercs_texgen::TextureKey;
use mercs_texgen::recipe::Recipe;
use std::collections::HashMap;

/// `MERCS_SHEET_MARKINGS=ground` draws the markings in the pair's shallow
/// material, as before (the control); anything else or none keeps their own
/// image.
pub const LEVER: &str = "MERCS_SHEET_MARKINGS";

/// How far over another placement's face a marking's face may lie, world
/// units (2 m): buz1's strips lie 92 over the mesa's top.
pub const OVER: f32 = 200.0;

/// How flat a marking's face is: its normal's vertical share.
const FLAT: f32 = 0.999;

/// Whether the lever leaves the markings their own image: unless it says
/// `ground` (or `off`, `pair`).
#[must_use]
pub fn requested_of(word: Option<&str>) -> bool {
    !word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "ground" | "off" | "pair"
        )
    })
}

/// Whether a flight's world takes the markings' aliases: a look other than
/// Classic's (`classic_look`), the remade textures chosen and the slope
/// materials on, and the lever not saying `ground`.
#[must_use]
pub fn applies(classic_look: bool) -> bool {
    !classic_look
        && super::textures::chosen()
        && crate::slope_materials::requested()
        && requested_of(std::env::var(LEVER).ok().as_deref())
}

/// **The key an alias's texture is found by**: the image's own key, every
/// byte turned, so the remade textures make the alias a material of its own
/// (a recipe's key is a SHA-256 of the image's pixels; a turned one names no
/// committed recipe).
#[must_use]
pub fn own_key(key: TextureKey) -> TextureKey {
    TextureKey(key.0.map(|b| !b))
}

/// A face's vertical share of its normal, 0 for a degenerate face.
fn upright(face: &Face) -> f32 {
    face.normal().map_or(0.0, |n| {
        let length = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
        if length > 0.0 {
            (n.y / length).abs()
        } else {
            0.0
        }
    })
}

/// The centre of a face's live corners.
fn centre(face: &Face) -> Vec3 {
    let live = face.live_positions();
    let n = live.len().max(1) as f32;
    let sum = live.iter().fold(Vec3::new(0.0, 0.0, 0.0), |a, p| {
        Vec3::new(a.x + p.x, a.y + p.y, a.z + p.z)
    });
    Vec3::new(sum.x / n, sum.y / n, sum.z / n)
}

/// The height of `face`'s plane at `(x, z)` if the point lies inside its
/// footprint (fanned from its first corner).
fn height_at(face: &Face, x: f32, z: f32) -> Option<f32> {
    let live = face.live_positions();
    for i in 1..live.len().saturating_sub(1) {
        let (a, b, c) = (live[0], live[i], live[i + 1]);
        let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
        if d.abs() < 1e-6 {
            continue;
        }
        let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
        let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
        let w = 1.0 - u - v;
        if u >= -1e-4 && v >= -1e-4 && w >= -1e-4 {
            return Some(u * a.y + v * b.y + w * c.y);
        }
    }
    None
}

/// Whether the slope pair turns a flat face of `recipe` into another
/// material: a pair names it, and its shallow material is not its own.
fn pair_replaces(recipe: &Recipe) -> bool {
    crate::slope_materials::choice(recipe)
        .is_some_and(|c| !recipe.names.iter().any(|n| n == c.base))
}

/// **The placements the rule finds**, `(resource, key)` sorted, with their
/// faces: all flat, each in an image whose key `recipes` holds and whose
/// pair turns a flat face into another material, each lying within
/// [`OVER`] over a face of another placement.
#[must_use]
pub fn markings(
    world: &MissionWorld,
    keys: &[Option<TextureKey>],
    recipes: &HashMap<TextureKey, Recipe>,
) -> Vec<((String, i16), std::ops::Range<usize>)> {
    let mut found: Vec<((String, i16), std::ops::Range<usize>)> = Vec::new();
    let mut placements: Vec<_> = world.placement_faces.iter().collect();
    placements.sort_by(|a, b| a.0.cmp(b.0));
    for (pair, range) in placements {
        let faces = &world.faces[range.clone()];
        if faces.is_empty() {
            continue;
        }
        let candidate = faces.iter().all(|face| {
            upright(face) >= FLAT
                && face
                    .image
                    .and_then(|i| keys.get(i).copied().flatten())
                    .and_then(|k| recipes.get(&k))
                    .is_some_and(pair_replaces)
        });
        if !candidate {
            continue;
        }
        let over = faces.iter().all(|face| {
            let p = centre(face);
            world.faces.iter().enumerate().any(|(index, other)| {
                !range.contains(&index)
                    && height_at(other, p.x, p.z).is_some_and(|h| p.y - h > 0.0 && p.y - h <= OVER)
            })
        });
        if over {
            found.push((pair.clone(), range.clone()));
        }
    }
    found
}

/// **Give the markings their own images**: each marking's faces draw an
/// alias of their image, appended to the world's images and recorded in
/// [`MissionWorld::image_aliases`]; the load log's line.
pub fn alias(world: &mut MissionWorld) -> String {
    let recipes = match mercs_texgen::cache::recipes_by_key() {
        Ok(recipes) => recipes,
        Err(error) => {
            return format!("sheet markings: none (the committed recipes do not parse: {error})");
        }
    };
    let keys = super::image_keys(world);
    let found = markings(world, &keys, &recipes);
    let mut aliases: HashMap<usize, usize> = HashMap::new();
    let mut named = Vec::new();
    for (pair, range) in &found {
        for index in range.clone() {
            let Some(source) = world.faces[index].image else {
                continue;
            };
            let alias = *aliases.entry(source).or_insert_with(|| {
                world.images.push(world.images[source].clone());
                world.image_aliases.push((world.images.len() - 1, source));
                world.images.len() - 1
            });
            world.faces[index].image = Some(alias);
        }
        named.push(format!("{}#{}", pair.0, pair.1));
    }
    if found.is_empty() {
        return format!(
            "sheet markings: none here (W13: a flat sheet over the ground in an image the slope pair replaces keeps its own; {LEVER}=ground for the pair's)"
        );
    }
    let images: Vec<String> = world
        .image_aliases
        .iter()
        .filter_map(|&(_, source)| keys.get(source).copied().flatten())
        .map(|k| {
            recipes
                .get(&k)
                .map_or_else(|| k.short(), |r| r.name().to_owned())
        })
        .collect();
    format!(
        "sheet markings: {} drawn in their own image ({}), not the slope pair's (W13; {LEVER}=ground for the pair's): {}",
        found.len(),
        images.join(", "),
        named.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lever keeps the markings' own image unless it says `ground`.
    #[test]
    fn the_lever_leaves_the_pair_only_when_asked() {
        assert!(requested_of(None));
        assert!(requested_of(Some("own")));
        for word in ["ground", "OFF", " pair "] {
            assert!(!requested_of(Some(word)), "{word}");
        }
    }

    /// An alias's key is its image's turned: never the image's own, the same
    /// every time, and turned back by turning again.
    #[test]
    fn an_alias_key_is_the_image_key_turned() {
        let key = TextureKey([0x5a; 32]);
        assert_ne!(own_key(key), key);
        assert_eq!(own_key(key), TextureKey([0xa5; 32]));
        assert_eq!(own_key(own_key(key)), key);
    }

    /// A face's height at a point inside its footprint, none outside.
    #[test]
    fn a_face_answers_its_height_under_itself() {
        let face = Face::triangle(
            [
                Vec3::new(0.0, 100.0, 0.0),
                Vec3::new(1000.0, 100.0, 0.0),
                Vec3::new(0.0, 100.0, 1000.0),
            ],
            [200, 200, 200],
        );
        assert_eq!(height_at(&face, 100.0, 100.0), Some(100.0));
        assert_eq!(height_at(&face, 900.0, 900.0), None);
        assert!(upright(&face) >= FLAT);
    }

    /// **The rule over every mission scene** (archive-backed): buz1's three
    /// strips and nothing else, each face's image `BUZ1GRO3`; the world's
    /// other placements, and every other scene's, keep their images.
    ///
    /// ```text
    /// MERCS_PRJ=<MW2.PRJ> cargo test --release --locked -p mercs-client markings -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_markings_are_buz1s_strips_alone() {
        use mercs_assets::mission_runtime as assembly;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(path).expect("read the archive");
        let recipes = mercs_texgen::cache::recipes_by_key().expect("recipes");
        let resources = assembly::bwd_resources(&bytes);
        let scenes = assembly::mission_scenes(&resources);
        assert_eq!(scenes.len(), 108);
        let mut found = Vec::new();
        for scene in &scenes {
            let closure = assembly::closure_of(&resources, scene);
            let world = mercs_app::world::assemble_with(
                &bytes,
                &closure,
                mercs_app::world_repairs::AssembleOptions::default(),
            );
            let keys = super::super::image_keys(&world);
            for ((resource, key), range) in markings(&world, &keys, &recipes) {
                let names: Vec<&str> = world.faces[range.clone()]
                    .iter()
                    .filter_map(|f| f.image.and_then(|i| keys[i]))
                    .filter_map(|k| recipes.get(&k).map(Recipe::name))
                    .collect();
                println!(
                    "markings: {scene}: {resource}#{key}, {} faces in {names:?}",
                    range.len()
                );
                assert!(names.iter().all(|n| *n == "BUZ1GRO3"), "{scene}: {names:?}");
                found.push((scene.to_ascii_lowercase(), resource, key));
            }
        }
        assert_eq!(
            found,
            [2, 3, 4].map(|k| ("buz1scn1".to_owned(), "BUZ1ARE1".to_owned(), k))
        );
    }
}
