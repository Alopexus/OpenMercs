//! **The training maps' dressing** (lane wr3-dress, 2026-12-06): `tra1scn1`
//! to `tra4scn1` dressed with scattered rocks, dead trees and rare small
//! tufts of dry foliage, a bit more present than the rock biome's set left
//! them, as two takes of a set at three levels, for the owner's pick.
//!
//! His words, on `tra2scn1`'s checklist line: "scattered rocks, dead trees
//! and rare small tufts of dry foliage upon the remade world geometry. It's
//! quite sparse on the training maps at the moment and could probably be a
//! bit more present to give these maps a bit more character."
//!
//! **One lever, [`LEVER`] (`MERCS_DRESSING_TRAINING`), `R4` by default**
//! ([`DEFAULT`]; the owner's pick after flying build `wr3-1-e3056296`,
//! 2026-12-06: "R4."): unset (or empty) the four maps take R at level 4;
//! `off` scatters them as the rock biome always has, to the placement
//! digest; `R1`, `R2`, `R4`, `D1`, `D2`, `D4` choose a take and a level; any
//! other word is said in the log and scatters as `off` does. No other map
//! reads it ([`for_scene`]). The Graphics page's dressing density thins a
//! take as it thins every map's scatter (each placement's rank against it,
//! after the level's multipliers): a lower density is a subset of a higher.
//!
//! - **Take R** ([`Take::R`]): the rock biome's own boulders, scree and
//!   outcrops, with the desert's dead snag (`snag_dry`), dry tuft
//!   (`grass_dry`) and dry brush (`brush_desert`) in place of the
//!   windswept conifer, the green scrub and the sparse grass, all grown on
//!   the rock biome's maps (its bark and stone; the tufts in its dry
//!   grass's colours). Its own package beside the biomes'
//!   ([`crate::cache::TRAINING`]). Within the rock layer it leans to what
//!   reads at a distance: two clusters in three of boulders against one of
//!   scree ([`ROCK_PICKS`]), and an outcrop in a quarter of the clusters
//!   (the rock biome's one in seven) with a shorter scree fan below its
//!   scarp, three to six stones (six to twelve)
//!   ([`crate::scatter::TRAINING_R_PIECES`]).
//! - **Take D** ([`Take::D`]): the desert's set as the desert maps use it
//!   (sandstone, slabs, the snag, dry grass and scrub, brush, now and then a
//!   ribcage, and the tumbleweeds the client rolls): the desert's package,
//!   the nearest look he has accepted (`sig2`, `mcc`, `gra`).
//! - **The levels** ([`Choice::multipliers`]): each layer's clusters a
//!   hectare times a multiplier, where the floor class's densities are read
//!   (`dirt` for the four maps): level 1 today's counts with the new kinds;
//!   level 2 rocks 2, dead trees 1.5, brush 1.5, tufts 1; level 4 rocks 4,
//!   dead trees 3, brush 2, tufts 1. A level's clusters are a superset of
//!   the level below's: a cell that took a cluster keeps it, with the same
//!   members in the same places.
//!
//! **And the road's sphere**: under a take the client's dressing masks
//! each body lying level on the floor by its own triangles, as a road, in
//! place of its sphere (`mercs_app::relief_masks::MaskCensus::level_bodies_as_roads`):
//! `tra1scn1`'s and `tra2scn1`'s road, `TL1ROADI`, a strip 3.7 km long
//! whose 1.86 km sphere held their play space bare. The relief keeps the
//! sphere; with the lever off nothing changes.

use crate::scatter::Layer;

/// `MERCS_DRESSING_TRAINING=off|R1|R2|R4|D1|D2|D4`: the training maps' set
/// and level; unset [`DEFAULT`]; `off` scatters them as the rock biome does.
pub const LEVER: &str = "MERCS_DRESSING_TRAINING";

/// **The take where the lever is unset**: R at level 4, the owner's pick
/// (2026-12-06, the world uplift's second checklist: "R4.").
pub const DEFAULT: Choice = Choice {
    take: Take::R,
    level: 4,
};

/// The maps the lever reaches.
pub const SCENES: [&str; 4] = ["tra1scn1", "tra2scn1", "tra3scn1", "tra4scn1"];

/// Which set of kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Take {
    /// The rock biome's rocks, the desert's dead snag, dry tufts and brush.
    R,
    /// The desert's set whole.
    D,
}

/// A take at a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub take: Take,
    /// 1, 2 or 4.
    pub level: u8,
}

/// The levels the lever takes.
pub const LEVELS: [u8; 3] = [1, 2, 4];

/// **Take R's rock layer's picks**: a cluster's (and a mixed member's)
/// recipe drawn from these, so boulders take two in three.
pub const ROCK_PICKS: [&str; 3] = ["rock_boulder", "rock_boulder", "rock_scree"];

impl Choice {
    /// The lever's text: `off` or empty is `None`; `R1` to `D4` (either
    /// case) a choice; anything else an error naming the lever.
    ///
    /// # Errors
    ///
    /// The text, when it is none of the lever's words.
    pub fn parse(text: &str) -> Result<Option<Choice>, String> {
        let t = text.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("off") {
            return Ok(None);
        }
        let bad = || format!("{LEVER}={t}: off, R1, R2, R4, D1, D2 or D4");
        let mut chars = t.chars();
        let take = match chars.next().map(|c| c.to_ascii_uppercase()) {
            Some('R') => Take::R,
            Some('D') => Take::D,
            _ => return Err(bad()),
        };
        let level: u8 = chars.as_str().parse().map_err(|_| bad())?;
        if !LEVELS.contains(&level) {
            return Err(bad());
        }
        Ok(Some(Choice { take, level }))
    }

    /// Its name, as the lever writes it: `R2`.
    #[must_use]
    pub fn name(self) -> String {
        let take = match self.take {
            Take::R => 'R',
            Take::D => 'D',
        };
        format!("{take}{}", self.level)
    }

    /// Each layer's multiplier on its clusters a hectare, in
    /// [`Layer::ALL`]'s order (trees, shrubs, grass, rocks).
    #[must_use]
    pub fn multipliers(self) -> [f64; 4] {
        let [trees, brush, tufts, rocks] = match self.level {
            2 => [1.5, 1.5, 1.0, 2.0],
            4 => [3.0, 2.0, 1.0, 4.0],
            _ => [1.0; 4],
        };
        let mut out = [1.0; 4];
        out[Layer::Tree as usize] = trees;
        out[Layer::Shrub as usize] = brush;
        out[Layer::Grass as usize] = tufts;
        out[Layer::Rock as usize] = rocks;
        out
    }
}

/// The lever as set: [`DEFAULT`] where it is unset or empty, `None` for
/// `off` or an unreadable word (the reason printed once by the caller
/// through [`chosen_or_reason`]).
#[must_use]
pub fn chosen() -> Option<Choice> {
    chosen_or_reason().ok().flatten()
}

/// **What the lever's word asks** (`None` for the lever unset): unset or
/// blank [`DEFAULT`], else [`Choice::parse`] it (so `off` is none).
///
/// # Errors
///
/// The word, when it is none of the lever's.
pub fn choice_under(word: Option<&str>) -> Result<Option<Choice>, String> {
    match word.map(str::trim) {
        None | Some("") => Ok(Some(DEFAULT)),
        Some(text) => Choice::parse(text),
    }
}

/// The lever as set ([`choice_under`] the environment's word), or why its
/// text is not read.
///
/// # Errors
///
/// The lever's text, when it is none of its words.
pub fn chosen_or_reason() -> Result<Option<Choice>, String> {
    choice_under(std::env::var(LEVER).ok().as_deref())
}

/// Whether the lever is unset or blank, so a take is [`DEFAULT`]'s.
#[must_use]
pub fn defaulted() -> bool {
    !std::env::var(LEVER).is_ok_and(|word| !word.trim().is_empty())
}

/// The choice for `scene`: the lever's, on the four training maps alone.
#[must_use]
pub fn for_scene(scene: &str, choice: Option<Choice>) -> Option<Choice> {
    choice.filter(|_| SCENES.contains(&scene))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_reads_its_words_and_nothing_else() {
        assert_eq!(Choice::parse(""), Ok(None));
        assert_eq!(Choice::parse("off"), Ok(None));
        assert_eq!(Choice::parse("OFF"), Ok(None));
        assert_eq!(
            Choice::parse("r2"),
            Ok(Some(Choice {
                take: Take::R,
                level: 2
            }))
        );
        assert_eq!(
            Choice::parse("D4"),
            Ok(Some(Choice {
                take: Take::D,
                level: 4
            }))
        );
        for bad in ["R3", "X1", "R", "on", "D0", "R2x"] {
            assert!(Choice::parse(bad).is_err(), "{bad}");
        }
        for take in ["R", "D"] {
            for level in LEVELS {
                let text = format!("{take}{level}");
                assert_eq!(Choice::parse(&text).unwrap().unwrap().name(), text);
            }
        }
    }

    #[test]
    fn only_the_training_maps_hear_it() {
        let c = Choice::parse("R2").unwrap();
        for scene in SCENES {
            assert_eq!(for_scene(scene, c), c);
        }
        for scene in ["sig2scn1", "lut3scn1", "mou1scn1", "gra4scn1", "tra5scn1"] {
            assert_eq!(for_scene(scene, c), None);
        }
        assert_eq!(for_scene("tra1scn1", None), None);
    }

    /// **Unset, R4 on the four maps; `off`, none** (the owner's "R4.",
    /// 2026-12-06): no word and a blank word are [`DEFAULT`], `off` none,
    /// any other word as before; and the default reaches no other map.
    #[test]
    fn unset_the_training_maps_take_r4() {
        assert_eq!(
            DEFAULT,
            Choice {
                take: Take::R,
                level: 4
            }
        );
        assert_eq!(DEFAULT.name(), "R4");
        for word in [None, Some(""), Some("  ")] {
            assert_eq!(choice_under(word), Ok(Some(DEFAULT)), "{word:?}");
        }
        for word in ["off", "OFF", " off "] {
            assert_eq!(choice_under(Some(word)), Ok(None), "{word}");
        }
        assert_eq!(choice_under(Some("D2")), Choice::parse("D2"));
        assert_eq!(choice_under(Some("R1")), Choice::parse("R1"));
        assert!(choice_under(Some("R3")).is_err());
        let unset = choice_under(None).unwrap();
        for scene in SCENES {
            assert_eq!(for_scene(scene, unset), Some(DEFAULT));
        }
        for scene in ["sig2scn1", "lut3scn1", "mou1scn1", "gra4scn1", "tra5scn1"] {
            assert_eq!(for_scene(scene, unset), None);
        }
    }

    #[test]
    fn the_levels_scale_as_the_brief_says() {
        let at = |level| {
            Choice {
                take: Take::R,
                level,
            }
            .multipliers()
        };
        assert_eq!(at(1), [1.0; 4]);
        // Trees, shrubs (brush), grass (tufts), rocks.
        assert_eq!(at(2), [1.5, 1.5, 1.0, 2.0]);
        assert_eq!(at(4), [3.0, 2.0, 1.0, 4.0]);
    }
}
