//! **Enhanced's remade images in flight** (wave 5, P10; the owner's Q9 of
//! stage 7: "lets make the runway a paved texture please and I'd also like
//! to remake the '07' decal on the start of the runway at higher resolution
//! (and the same goes for any other decals/billboards in the game,
//! preferably)"; of Classic: "Agreed, enhanced only.").
//!
//! `mercs_texgen::remade` holds the recipes; this adds them to the recipes a
//! flight's remade textures are made from ([`extend`]), so they reach only
//! what the remade textures reach: a look that is not Classic's, the remade
//! textures chosen, the GPU world, the linear filter. Classic, the original
//! textures and the software renderer draw the archive's images as before.
//!
//! - **buz1's runway paved** ([`RUNWAY_LEVER`], `MERCS_RUNWAY`): the strips
//!   are W13's markings (`super::markings`), whose copy of `BUZ1GRO3` is
//!   found by the image's key turned; a paved recipe under that key draws
//!   them in its place. `asphalt` (the default since P11, the owner's Q18 of
//!   stage 8: "Make the runway asphalt in enhanced. It reads better and the
//!   new '07' looks good on it."), `concrete` (P10's default), or `own` for
//!   W13's: the strips in their own image's stone (the control). Where W13's
//!   markings do not apply (the slope materials off) there is no copy and
//!   the strips draw `BUZ1GRO3`'s recipe as before.
//! - **The decals redrawn** ([`DECALS_LEVER`], `MERCS_REMADE_DECALS`): the
//!   road line's `NUM07`, the runway number the 8-bit build's libraries bind
//!   and the world restores (`mercs_app::restored_images`), found by its
//!   name ([`restored_keys`]) since a palette image has no pixel key of its
//!   own; and sol1's billboard, the 32 frames `LRANIM01`-`32` (P11), found
//!   by their names the same way and drawn by the stage
//!   (`super::stage_world`). `off` draws the archive's (the control).
//!
//! Drawing only: no face, support or collider moves, and nothing simulated
//! reads an image.

use std::collections::HashMap;

use mercs_app::world::MissionWorld;
use mercs_texgen::TextureKey;
use mercs_texgen::recipe::Recipe;

/// `MERCS_RUNWAY=concrete|asphalt|own`: buz1's runway strips' material
/// under Enhanced's remade textures.
pub const RUNWAY_LEVER: &str = "MERCS_RUNWAY";

/// `MERCS_REMADE_DECALS=off` draws the archive's decals (the control).
pub const DECALS_LEVER: &str = "MERCS_REMADE_DECALS";

/// The runway's material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runway {
    /// Jointed concrete slabs, worn and tyre-marked (P10's default).
    Concrete,
    /// Asphalt with a sealed joint down each strip's middle: the default
    /// (P11, the owner's Q18 of stage 8).
    Asphalt,
    /// The strips' own image, `BUZ1GRO3`'s pale pitted stone (W13's).
    Own,
}

impl Runway {
    /// The remade recipe it draws, if any.
    #[must_use]
    pub fn recipe_name(self) -> Option<&'static str> {
        match self {
            Runway::Concrete => Some("BUZ1GRO3-CONCRETE"),
            Runway::Asphalt => Some("BUZ1GRO3-ASPHALT"),
            Runway::Own => None,
        }
    }
}

/// The runway the lever's word asks for: `concrete`, `own` (or `stone`,
/// `off`), else asphalt (the owner's Q18 of stage 8).
#[must_use]
pub fn runway_of(word: Option<&str>) -> Runway {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("concrete") => Runway::Concrete,
        Some("own" | "stone" | "off") => Runway::Own,
        _ => Runway::Asphalt,
    }
}

/// Whether the decals are redrawn: unless the lever says `off`.
#[must_use]
pub fn decals_of(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "no" | "original")
    )
}

/// **The remade recipes a flight draws**: the decals when asked, and the
/// runway's one material.
#[must_use]
pub fn chosen(remade: Vec<Recipe>, decals: bool, runway: Runway) -> Vec<Recipe> {
    remade
        .into_iter()
        .filter(|recipe| {
            if recipe.family == "paved" {
                runway.recipe_name() == Some(recipe.name())
            } else {
                decals
            }
        })
        .collect()
}

/// **Add the remade recipes the levers choose** to `recipes`, by the key of
/// the image each stands in for; the load log's line.
pub fn extend(recipes: &mut HashMap<TextureKey, Recipe>) -> String {
    let remade = match mercs_texgen::remade::remade() {
        Ok(remade) => remade,
        Err(error) => return format!("remade images: none (they do not parse: {error})"),
    };
    let decals = decals_of(std::env::var(DECALS_LEVER).ok().as_deref());
    let runway = runway_of(std::env::var(RUNWAY_LEVER).ok().as_deref());
    let chosen = chosen(remade, decals, runway);
    let frames = chosen
        .iter()
        .filter(|r| r.name().starts_with("LRANIM"))
        .count();
    let mut names: Vec<String> = chosen
        .iter()
        .map(|r| r.name().to_owned())
        .filter(|name| !name.starts_with("LRANIM"))
        .collect();
    if frames > 0 {
        names.push(format!("LRANIM01-{frames:02} (sol1's billboard, P11)"));
    }
    for recipe in chosen {
        recipes.insert(recipe.texture_key(), recipe);
    }
    format!(
        "remade images (P10, Enhanced): {} ({RUNWAY_LEVER}={}, {DECALS_LEVER}={})",
        if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        },
        match runway {
            Runway::Concrete => "concrete",
            Runway::Asphalt => "asphalt",
            Runway::Own => "own",
        },
        if decals { "on" } else { "off" }
    )
}

/// **A restored palette image's key**: its name's
/// (`mercs_texgen::remade::restored_key`), set on every frame of every
/// identifier the world restored that has no key of its own.
pub fn restored_keys(world: &MissionWorld, keys: &mut [Option<TextureKey>]) {
    for id in &world.restored.ids {
        for (&index, name) in id.frames.iter().zip(id.frame_names()) {
            if let Some(key @ None) = keys.get_mut(index) {
                *key = Some(mercs_texgen::remade::restored_key(name));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levers_read_their_words() {
        assert_eq!(runway_of(None), Runway::Asphalt);
        assert_eq!(runway_of(Some("")), Runway::Asphalt);
        assert_eq!(runway_of(Some(" Asphalt ")), Runway::Asphalt);
        assert_eq!(runway_of(Some(" Concrete ")), Runway::Concrete);
        for word in ["own", "stone", "OFF"] {
            assert_eq!(runway_of(Some(word)), Runway::Own, "{word}");
        }
        assert!(decals_of(None));
        assert!(decals_of(Some("on")));
        assert!(!decals_of(Some("off")));
        assert!(!decals_of(Some("original")));
    }

    /// The levers pick: one runway material or none, the decals or none.
    #[test]
    fn the_levers_choose_the_recipes() {
        let all = mercs_texgen::remade::remade().unwrap();
        // sol1's billboard's 32 frames (P11) are decals, chosen with them.
        let names = |decals, runway| -> Vec<String> {
            let chosen = chosen(all.clone(), decals, runway);
            let frames = chosen
                .iter()
                .filter(|r| r.name().starts_with("LRANIM"))
                .count();
            assert_eq!(frames, if decals { 32 } else { 0 });
            chosen
                .iter()
                .map(|r| r.name().to_owned())
                .filter(|name| !name.starts_with("LRANIM"))
                .collect()
        };
        assert_eq!(
            names(true, Runway::Concrete),
            ["BUZ1GRO3-CONCRETE", "NUM07"]
        );
        assert_eq!(names(true, Runway::Asphalt), ["BUZ1GRO3-ASPHALT", "NUM07"]);
        assert_eq!(names(false, Runway::Own), Vec::<String>::new());
        assert_eq!(names(false, Runway::Concrete), ["BUZ1GRO3-CONCRETE"]);
    }

    /// The runway's recipes stand under the key of W13's copy of the strips'
    /// image: `BUZ1GRO3`'s key turned, as `markings::own_key` turns it.
    #[test]
    fn the_runway_stands_in_for_the_markings_copy() {
        let stone = mercs_texgen::cache::recipes_by_key()
            .unwrap()
            .into_values()
            .find(|r| r.name() == "BUZ1GRO3")
            .unwrap();
        for recipe in mercs_texgen::remade::remade()
            .unwrap()
            .into_iter()
            .filter(|r| r.family == "paved")
        {
            assert_eq!(
                recipe.texture_key(),
                super::super::markings::own_key(stone.texture_key()),
                "{}",
                recipe.name()
            );
        }
    }

    /// **The runway's strips and the road line, measured** (archive-backed):
    /// each strip's and the line's size, in metres, and how many repeats of
    /// its image its texels span, which the runway's recipes are fitted to.
    ///
    /// ```text
    /// MERCS_PRJ=<MW2.PRJ> cargo test --release --locked -p mercs-client remade_images -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_runway_strips_measured() {
        use mercs_assets::mission_runtime as assembly;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(path).expect("read the archive");
        let resources = assembly::bwd_resources(&bytes);
        let scenes = assembly::mission_scenes(&resources);
        let scene = scenes
            .iter()
            .find(|s| s.eq_ignore_ascii_case("buz1scn1"))
            .unwrap();
        let closure = assembly::closure_of(&resources, scene);
        let world = mercs_app::world::assemble_with(
            &bytes,
            &closure,
            mercs_app::world_repairs::AssembleOptions::default(),
        );
        let mut keys = super::super::image_keys(&world);
        restored_keys(&world, &mut keys);
        let mut placements: Vec<_> = world.placement_faces.iter().collect();
        placements.sort_by(|a, b| a.0.cmp(b.0));
        let mut found = 0;
        for ((resource, index), range) in placements {
            if resource != "BUZ1ARE1" || !(2..=7).contains(index) {
                continue;
            }
            for face in &world.faces[range.clone()] {
                let live = face.live_positions();
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for p in live {
                    for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                        lo[axis] = lo[axis].min(v);
                        hi[axis] = hi[axis].max(v);
                    }
                }
                let texels: Vec<[f32; 2]> = face.texels[..face.corners].to_vec();
                let image = face.image.map(|i| &world.images[i]);
                println!(
                    "runway: {resource}#{index}: {} corners, x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0} ({:.1} by {:.1} m), image {:?} {}x{}, key {:?}, texels {texels:?}",
                    live.len(),
                    lo[0],
                    hi[0],
                    lo[1],
                    hi[1],
                    lo[2],
                    hi[2],
                    (hi[0] - lo[0]) / 100.0,
                    (hi[2] - lo[2]) / 100.0,
                    face.image,
                    image.map_or(0, |i| i.width),
                    image.map_or(0, |i| i.height),
                    face.image.and_then(|i| keys[i]).map(|k| k.short()),
                );
                found += 1;
            }
        }
        assert!(found >= 5, "the three strips and the two lines");
        // The road line's image is found by its name.
        let line = world
            .restored
            .ids
            .iter()
            .find(|id| id.registry_id == 0x1E5)
            .expect("the road line is restored");
        assert_eq!(
            keys[line.frames[0]],
            Some(mercs_texgen::remade::restored_key("NUM07"))
        );
    }
}
