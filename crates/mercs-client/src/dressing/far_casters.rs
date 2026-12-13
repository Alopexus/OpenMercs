//! **The props' cheap casters for the far shadow cascades** (G7; ADR 0045
//! section 12, *Props cast further out*).
//!
//! The owner, 2026-10-13: "Shadows for detail props only show when they're
//! close to the player, we have have less detailed shadows for those
//! objects out to much further distances I think". N19 drew the props into
//! the first cascade alone (48 m), each at the level the view draws it. Here
//! every cascade's box past that takes a cheaper caster a copy:
//!
//! - **Its coarsest form**: a tree's card (its impostor, its cut-out kept),
//!   any other prop's last mesh level; never the morph, never the wind, so
//!   a far shadow holds still.
//! - **A card turned to face the light**, not the eye, about the vertical:
//!   its shadow is the tree's side silhouette, the most of it the light can
//!   throw, and it never turns as the eye moves round it.
//! - **Only a copy its cascade's texels can resolve**: its drawn height at
//!   least [`MIN_TEXELS`] of them (the far cascades' texels are 15 and 80
//!   cm), and never the grass, whose tufts are a few texels at best and
//!   number hundreds of thousands.
//! - **Not twice**: a copy the full-detail props already draw into the
//!   cascade (within its reach of the eye) is left to them. A copy nearer
//!   than the previous cascade's reach still casts here: the receivers that
//!   read this cascade include the ground below a drop that stands past the
//!   previous box's far side along the light.
//!
//! **Nothing here depends on where a view looks**: a copy is chosen by where
//! it stands against the cascade's box and the frame's eye, and turned by
//! the light, so a turned head draws the same casters (N19's rule;
//! `modern_shadows`' `a_turned_view_records_the_same_casters`).
use super::{Built, CELL, IMPOSTOR_LEVEL, LAYERS, Layer, URBAN, breakage, layer_index, urban};
use crate::hardware::instanced::about_eye;
use mercs_render::device::{Device, InstanceBatch, ResidentInstance, ResidentWorldFrame, Wind};
use std::collections::BTreeMap;

/// **`MERCS_SHADOW_FAR=on|off`** (G7): the props' cheap casters in the
/// cascades past the full-detail ones (`on`, the default), or none (`off`,
/// N19's props in the first cascade alone, the control).
pub const LEVER: &str = "MERCS_SHADOW_FAR";

/// Whether [`LEVER`] asks for the far casters.
#[must_use]
pub fn wanted() -> bool {
    wanted_from(std::env::var(LEVER).ok().as_deref())
}

/// [`wanted`] for a lever's word: anything but `off` (`0`, `no`, `false`).
#[must_use]
pub fn wanted_from(word: Option<&str>) -> bool {
    !word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "no" | "false"
        )
    })
}

/// **The fewest of its cascade's texels a copy's height must span** to cast
/// there: under four, its shadow is a smudge of the tent filter's width.
pub const MIN_TEXELS: f64 = 4.0;

/// **The coarsest cascade texel a street prop casts far into**, world units:
/// the second cascade's 15 cm, which meets the first's edge where a prop's
/// shadow used to appear; not the third's 80 cm, where bet1's ~1,400 street
/// props came to 219k triangles for shadows a few texels wide (+0.07 ms in
/// the shadow pass on the 3090; the Mac's far cascade is already its cost).
pub const STREET_TEXEL_MOST: f64 = 30.0;

/// The layers that cast far: trees, shrubs, rocks and the street props
/// (since 2026-10-28: a street prop cast in the first cascade alone, so its
/// shadow appeared only as the player came within it); never the grass.
#[must_use]
pub fn casts_far(layer: usize) -> bool {
    layer != layer_index(Layer::Grass)
}

/// **What one cascade asks of the far casters.**
pub struct Cascade<'a> {
    /// The world units one of its texels spans.
    pub texel: f64,
    /// The light's way across the ground, a unit `[x, z]`: a card faces
    /// against it.
    pub travel: [f64; 2],
    /// Whether a world box (low and high corners) reaches the cascade's box.
    pub reaches: &'a dyn Fn([f64; 3], [f64; 3]) -> bool,
    /// The distance from the frame's eye within which the full-detail props
    /// already cast into this cascade (`MERCS_SHADOW_PROPS`); 0 for none.
    pub drawn_within: f64,
}

/// **What a cascade's far casters drew**: copies and triangles by layer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Drawn {
    pub copies: [u64; LAYERS],
    pub triangles: [u64; LAYERS],
}

/// The level a copy casts its far shadow with: a tree's card where it has
/// one, else its last level with a mesh.
fn coarsest(levels: &[Vec<u32>; 4]) -> Option<usize> {
    if !levels[IMPOSTOR_LEVEL].is_empty() {
        return Some(IMPOSTOR_LEVEL);
    }
    (0..IMPOSTOR_LEVEL).rev().find(|&l| !levels[l].is_empty())
}

/// **Choose a cascade's far casters**, about `eye`: per layer, per mesh,
/// the copies, and what they come to.
pub(super) fn choose(
    built: &Built,
    eye: [f64; 3],
    cascade: &Cascade<'_>,
    broken: &breakage::Breakage,
) -> (Vec<BTreeMap<u32, Vec<ResidentInstance>>>, Drawn) {
    let mut layers: Vec<BTreeMap<u32, Vec<ResidentInstance>>> = vec![BTreeMap::new(); LAYERS];
    let mut drawn = Drawn::default();
    let least = MIN_TEXELS * cascade.texel;
    // A card faces against the light's way across the ground, so its right
    // is that way turned a quarter about the vertical (as `select` turns a
    // card to the eye).
    let toward = [-cascade.travel[0], -cascade.travel[1]];
    let lod_right = if toward[0].hypot(toward[1]) > 1e-6 {
        [toward[1] as f32, -toward[0] as f32]
    } else {
        [1.0, 0.0]
    };
    let half = CELL * 0.5;
    for cell in &built.cells {
        if !casts_far(cell.layer) || (cell.layer == URBAN && cascade.texel > STREET_TEXEL_MOST) {
            continue;
        }
        let low = [
            cell.centre[0] - half - cell.padding,
            cell.low,
            cell.centre[1] - half - cell.padding,
        ];
        let high = [
            cell.centre[0] + half + cell.padding,
            cell.high,
            cell.centre[1] + half + cell.padding,
        ];
        if !(cascade.reaches)(low, high) {
            continue;
        }
        for index in cell.copies.clone() {
            // **A broken copy casts no far shadow**: a toppled tree's card
            // stood upright, a wreck or a shattered street prop as it was.
            if broken.broken.contains_key(&index) {
                continue;
            }
            let copy = &built.copies[index as usize];
            let prop = &built.props[copy.prop as usize];
            let s = f64::from(copy.turn[2]);
            let height = prop.height * s;
            if height < least {
                continue;
            }
            // Drawn at full detail into this cascade already.
            if cascade.drawn_within > 0.0 {
                let d = (0..3)
                    .map(|k| (copy.at[k] - eye[k]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                if d <= cascade.drawn_within {
                    continue;
                }
            }
            let reach = copy.reach.max(height * 0.5);
            let copy_low = [copy.at[0] - reach, copy.at[1], copy.at[2] - reach];
            let copy_high = [copy.at[0] + reach, copy.at[1] + height, copy.at[2] + reach];
            if !(cascade.reaches)(copy_low, copy_high) {
                continue;
            }
            let Some(level) = coarsest(&prop.levels) else {
                continue;
            };
            // As `select` places a copy: its yaw and scale, standing up.
            let (c, sn) = (f64::from(copy.turn[0]) / s, f64::from(copy.turn[1]) / s);
            let up = copy.up;
            let mut right = [c, -(up[0] * c - up[2] * sn) / up[1], -sn];
            let length = right.iter().map(|v| v * v).sum::<f64>().sqrt();
            for v in &mut right {
                *v /= length;
            }
            let forward = [
                right[1] * up[2] - right[2] * up[1],
                right[2] * up[0] - right[0] * up[2],
                right[0] * up[1] - right[1] * up[0],
            ];
            let rows = std::array::from_fn(|axis| {
                [
                    right[axis] * s,
                    up[axis] * s,
                    forward[axis] * s,
                    copy.at[axis],
                ]
            });
            // A city tree's planter: below its rim, as the view draws it.
            #[allow(clippy::cast_possible_truncation)]
            let keep = if cell.layer == URBAN
                && built
                    .street
                    .props
                    .get(&copy.prop)
                    .is_some_and(|s| s.style == urban::Style::Planter)
            {
                [mercs_render::device::KEEP_ALL[0], urban::PLANTER_CUT as f32]
            } else {
                mercs_render::device::KEEP_ALL
            };
            let instance = ResidentInstance {
                keep,
                glow: 0.0,
                rows: about_eye(rows, eye),
                colour: [copy.tint, copy.tint, copy.tint, 1.0],
                sway: [0.0, copy.phase],
                lod_right,
                morph: 0.0,
            };
            for &mesh in &prop.levels[level] {
                layers[cell.layer].entry(mesh).or_default().push(instance);
            }
            drawn.copies[cell.layer] += 1;
            drawn.triangles[cell.layer] += prop.triangles[level];
        }
    }
    (layers, drawn)
}

impl super::Dressing {
    /// **Draw a cascade's far casters** into the map's cascade being
    /// recorded (`frame` its light's camera about `eye`, the frame's eye):
    /// [`choose`]'s copies, one instanced call a layer's mesh, with no wind.
    /// Nothing until the props are made, or on a device that holds none.
    pub fn draw_far_casters(
        &self,
        device: &mut dyn Device,
        frame: &ResidentWorldFrame<'_>,
        eye: [f64; 3],
        cascade: &Cascade<'_>,
    ) -> Drawn {
        let Some(built) = self.drawn() else {
            return Drawn::default();
        };
        if !device.holds_instances() {
            return Drawn::default();
        }
        let (layers, drawn) = choose(&built, eye, cascade, &self.breakage.borrow());
        let still = Wind::default();
        for batches in &layers {
            let calls: Vec<InstanceBatch<'_>> = batches
                .iter()
                .filter(|(_, copies)| !copies.is_empty())
                .map(|(mesh, copies)| InstanceBatch {
                    mesh: *mesh,
                    instances: copies,
                })
                .collect();
            if !calls.is_empty() {
                device.draw_instances(frame, still, &calls);
            }
        }
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_is_on_unless_it_says_off() {
        assert!(wanted_from(None));
        assert!(wanted_from(Some("on")));
        assert!(!wanted_from(Some(" Off")));
        assert!(!wanted_from(Some("0")));
    }

    /// **The grass never casts far**, the rest do, the street props too.
    #[test]
    fn the_grass_never_casts_far() {
        for layer in Layer::ALL {
            assert_eq!(casts_far(layer_index(layer)), layer != Layer::Grass);
        }
        assert!(casts_far(URBAN));
    }

    /// **A tree casts its card, anything else its last mesh.**
    #[test]
    fn the_coarsest_form_is_the_card_or_the_last_mesh() {
        let mut levels: [Vec<u32>; 4] = Default::default();
        assert_eq!(coarsest(&levels), None);
        levels[0] = vec![1];
        levels[2] = vec![3];
        assert_eq!(coarsest(&levels), Some(2));
        levels[IMPOSTOR_LEVEL] = vec![4];
        assert_eq!(coarsest(&levels), Some(IMPOSTOR_LEVEL));
    }
}
