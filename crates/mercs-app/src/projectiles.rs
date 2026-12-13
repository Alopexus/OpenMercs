//! What a projectile draws, and the light and the glow it throws.
//!
//! A projectile in the original is a scene node like an effect's: the world's
//! `BTHG` records bind one placement each to the projectile pool, the creator
//! takes a bound slot of the firing class's weapon type, and the node draws
//! the placement's `POLY` model through the ordinary model path, turned onto
//! the launch direction. So the appearance is [`crate::effects`]'s machinery
//! over [`mercs_assets::effects::projectile_library`]: the same models, the
//! same sprite tags for the types whose model is a card, the same binding to
//! the mission's images. The shipped library binds 207 slots over nineteen
//! models: a long flat-coloured box for each laser type, a missile body for
//! the SRM and LRM types, a thin line for the ballistic type, an animated
//! sprite for the PPC, the gauss and the flamer, and bodies for the torpedo,
//! the `ArrowIV` and the `NARC`. See
//! `docs/behavior/weapons-and-projectiles.md`, *What a projectile draws*.
//!
//! **The light and the glow are the original's, read on 2026-09-05** from
//! the creator (`0x1006CABC`–`0x1006CC2A`) and the lighting pass; see
//! `docs/reverse-engineering/dynamic-lighting.md`. A shot's first projectile
//! registers a point light of ten thousand units that follows it, grey at a
//! fifth unless its model's first face is flat-coloured, when it takes that
//! face's palette colour over [`LIGHT_COLOUR_DIVISOR`]; and every projectile
//! carries a glow of two thousand units on the ground under it, in the same
//! face's colour or a dim cyan, which the mark pool's update keeps under the
//! shot until it dies.

use mercs_assets::chassis_model::MODEL_TO_WORLD_YAW_DEGREES;
use mercs_assets::effects::{EffectLibrary, projectile_library};
use mercs_assets::mission_runtime::Closure;
use mercs_formats::poly;
use mercs_render::math::Vec3;
use mercs_render::palette::DisplayPalette;
use mercs_render::raster::Face;
use mercs_sim::effects::Orientation;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{LIGHT_GREY, aim_degrees};

use crate::effects::{BoundEffects, EffectModels, assemble, bind};
use crate::world::MissionWorld;

/// The palette float table the creator reads a flat face's colour from is
/// the six-bit palette widened by four (`0x10004CC0`), and the light takes
/// it over this: `[0x100883F4]` at `0x1006CBC8`. A full channel is just
/// under two.
pub const LIGHT_COLOUR_DIVISOR: f32 = 128.0;
/// The glow's colour word when the model gives none: `0x404000` at
/// `0x1005C555`, which the eight-bit pack `b << 16 | g << 8 | r` reads as
/// no red, a quarter green and a quarter blue.
pub const DEFAULT_GLOW_COLOUR: [u8; 3] = [0x00, 0x40, 0x40];

/// A mission's projectile models, bound to its images, with what each
/// model says about its light.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectileAppearance {
    /// The models, one entry per pool slot, exactly as an effect's.
    pub models: BoundEffects,
    /// Per pool slot, the weapon type its binding names — what the pool was
    /// bound with, so slot `n` here is entry `n` there.
    pub types: Vec<i32>,
    /// Per **model**, the palette index of its first face when that face is
    /// flat-coloured (class `4`), which is what the creator's test at
    /// `0x1006CB66` admits; `None` for a model whose first face is anything
    /// else, which takes the defaults.
    ///
    /// **The index is the model's first vertex's U texel slot**, read at
    /// `0x1006CB7E`–`0x1006CBAD`: the mesh record's vertex array (`+0x18`),
    /// its first vertex's `+0x18` — the runtime vertex's U — through `ftol`
    /// and `& 0xFF`. A class-4 face has no image to index, and the archive
    /// authors palette indices in its vertices' texel slots instead: on
    /// `lut4scn1` the three laser bolts carry 33/37, 13/15 and 45/47, which
    /// the mission palette holds as blue, green and red ramps, the missiles
    /// 71–77 and the rounds 195–201. An earlier reading placed the index at
    /// a model-header `+0x30` with no producer, and stood in the face word's
    /// low byte — `0xF0` on every bolt, which is the grey ramp's black. The
    /// first face's first corner stands for vertex 0 here.
    pub flat_colour: Vec<Option<u8>>,
    /// Per model, per polygon face in the order [`BoundEffects::faces`]
    /// holds them: the palette index a flat-coloured face draws in, or
    /// `None` for a textured one.
    ///
    /// **A flat face is drawn in a palette entry, not in a stand-in.** The
    /// dispatcher's arm for classes `0` and `1` (`0x10053153`) takes the
    /// word's low byte, remapped by range, as an index into the float
    /// palette; the arm for class `4` (`0x10053392`, both branches on
    /// `[0x100B0090]`) takes **each vertex's V texel slot** (`0x100533CC`,
    /// `0x100534DA`: `ftol` of the projected vertex's `+0x1C`) and writes
    /// that entry into the vertex's colour, so a bolt is Gouraud-shaded
    /// between its corners' entries. Here a class-4 face takes its first
    /// corner's entry for the whole face — the shipped bolts' corners lie
    /// two steps apart in one ramp, so the gradient is a shade — and a
    /// class-0 or -1 face the word's low byte. The effects module draws
    /// such faces in a fallback albedo because no debris face had been
    /// looked at.
    pub flat_indices: Vec<Vec<Option<u8>>>,
    /// How many slots the library bound and how many distinct models.
    pub slot_count: usize,
    pub model_count: usize,
}

impl ProjectileAppearance {
    /// The palette index behind one pool slot's light and glow.
    #[must_use]
    pub fn slot_flat_colour(&self, slot: usize) -> Option<u8> {
        let model = self.models.slot(slot)?;
        self.flat_colour.get(model).copied().flatten()
    }

    /// Colour the flat faces of one model, just pushed in order into
    /// `faces`, through `palette` — the mission's display palette, which
    /// is what the original's float table holds.
    pub fn recolour(&self, model: usize, faces: &mut [Face], palette: Option<&DisplayPalette>) {
        let (Some(indices), Some(palette)) = (self.flat_indices.get(model), palette) else {
            return;
        };
        let start = faces.len().saturating_sub(indices.len());
        for (face, index) in faces[start..].iter_mut().zip(indices) {
            if let Some(index) = index
                && face.image.is_none()
            {
                face.albedo = palette[usize::from(*index)];
            }
        }
    }
}

/// Read, decode and bind the projectile library of a mission's closure.
#[must_use]
pub fn appearance(archive: &[u8], closure: &Closure, world: &MissionWorld) -> ProjectileAppearance {
    let library: EffectLibrary = projectile_library(closure);
    let models: EffectModels = assemble(archive, &library);
    let flat_colour = models
        .models
        .iter()
        .map(|model| {
            let first = model.faces.first()?;
            let word = poly::SurfaceWord::new(first.surface_word);
            (word.class() == poly::SurfaceClass::Class4)
                .then_some((first.corners[0].texel_u & 0xFF) as u8)
        })
        .collect();
    let flat_indices = models
        .models
        .iter()
        .map(|model| {
            model
                .geometry()
                .map(|face| match face.class {
                    poly::SurfaceClass::Class0 | poly::SurfaceClass::Class1 => {
                        Some((face.surface_word & 0xFF) as u8)
                    }
                    poly::SurfaceClass::Class4 => Some((face.corners[0].texel_v & 0xFF) as u8),
                    _ => None,
                })
                .collect()
        })
        .collect();
    ProjectileAppearance {
        models: bind(&models, &world.bindings, &world.image_index),
        types: library
            .slots
            .iter()
            .map(|slot| i32::try_from(slot.effect_index).unwrap_or(-1))
            .collect(),
        flat_colour,
        flat_indices,
        slot_count: library.slots.len(),
        model_count: models.models.len(),
    }
}

/// The light a projectile carries: [`LIGHT_GREY`] on every channel, or the
/// flat face's palette colour over [`LIGHT_COLOUR_DIVISOR`] when the model
/// gives one and the mission has a palette to look it up in.
#[must_use]
pub fn light_colour(flat: Option<u8>, palette: Option<&DisplayPalette>) -> [f32; 3] {
    match (flat, palette) {
        (Some(index), Some(table)) => {
            let rgb = table[usize::from(index)];
            rgb.map(|channel| f32::from(channel) / LIGHT_COLOUR_DIVISOR)
        }
        _ => [LIGHT_GREY; 3],
    }
}

/// The glow's colour under a projectile's muzzle: the flat face's palette
/// colour, or [`DEFAULT_GLOW_COLOUR`].
#[must_use]
pub fn glow_colour(flat: Option<u8>, palette: Option<&DisplayPalette>) -> [u8; 3] {
    match (flat, palette) {
        (Some(index), Some(table)) => table[usize::from(index)],
        _ => DEFAULT_GLOW_COLOUR,
    }
}

/// The orientation the node takes: the model's **authored** `+Z`, its nose,
/// along the velocity.
///
/// Both builds turn the node so (16-bit `0x1005AACC(node, -pitch, yaw, 0,
/// 0)` at the creator `0x1006DFBE` and at the seeker's tail `0x10011D34`;
/// 8-bit `0x100438A0` at `0x10061D86` and in the seeker `0x1000C370`), and
/// every projectile model is authored nose or bolt head at `+Z`: the
/// `ARROW4`'s cone apex at z = 464 ahead of its fins, the missile's tip at
/// z = 0 ahead of its exhaust, the bolts and the tracer from z = 0 back.
/// The models are built with the scene basis, which negates Z, so the built
/// model's `+Z` is its tail. [`Orientation::aimed`] turns the built `+Z`
/// onto the flight; the half-turn about the vertical before it
/// ([`MODEL_TO_WORLD_YAW_DEGREES`], the chassis' own conversion,
/// `chassis_model::to_world_axes`) puts the authored `+Z` there instead.
/// Every projectile drew tail first before this, in both presets. A sprite
/// tag's anchor and marker lie on the model's vertical axis, which the
/// half-turn leaves where it was.
#[must_use]
pub fn orientation(velocity: Vector3) -> Orientation {
    let (pitch, yaw) = aim_degrees(velocity);
    let mut aimed = Orientation::aimed(pitch, yaw);
    aimed.rotate_by_degrees(0.0, MODEL_TO_WORLD_YAW_DEGREES, 0.0);
    aimed
}

/// A vector for the renderer.
#[must_use]
pub fn to_vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_is_grey_without_a_flat_face_and_the_palette_colour_with_one() {
        assert_eq!(light_colour(None, None), [0.2, 0.2, 0.2]);
        let mut palette = [[0u8; 3]; 256];
        palette[0xF0] = [252, 128, 0];
        assert_eq!(
            light_colour(Some(0xF0), Some(&palette)),
            [252.0 / 128.0, 1.0, 0.0]
        );
        assert_eq!(light_colour(Some(0xF0), None), [0.2, 0.2, 0.2]);
    }

    #[test]
    fn the_glow_is_the_flat_colour_or_the_dim_cyan() {
        let mut palette = [[0u8; 3]; 256];
        palette[7] = [1, 2, 3];
        assert_eq!(glow_colour(Some(7), Some(&palette)), [1, 2, 3]);
        assert_eq!(glow_colour(None, Some(&palette)), [0x00, 0x40, 0x40]);
    }

    /// The built model's `-Z`, which is the authored `+Z` (the scene basis
    /// negates Z), lands on the velocity; the built `+Z`, the tail, behind.
    #[test]
    fn the_orientation_turns_the_authored_nose_onto_the_velocity() {
        let velocity = Vector3 {
            x: 30.0,
            y: 40.0,
            z: 120.0,
        };
        let nose = orientation(velocity).apply(Vector3 {
            x: 0.0,
            y: 0.0,
            z: -130.0,
        });
        assert!((nose.x - 30.0).abs() < 1e-3, "{nose:?}");
        assert!((nose.y - 40.0).abs() < 1e-3, "{nose:?}");
        assert!((nose.z - 120.0).abs() < 1e-3, "{nose:?}");
        let tail = orientation(velocity).apply(Vector3 {
            x: 0.0,
            y: 0.0,
            z: 130.0,
        });
        assert!((tail.x + 30.0).abs() < 1e-3, "{tail:?}");
        assert!((tail.z + 120.0).abs() < 1e-3, "{tail:?}");
        // The vertical axis, where a sprite tag's anchor and marker lie,
        // stays put.
        let up = orientation(Vector3 {
            x: 0.0,
            y: 0.0,
            z: 100.0,
        })
        .apply(Vector3 {
            x: 0.0,
            y: 50.0,
            z: 0.0,
        });
        assert!(up.x.abs() < 1e-3 && (up.y - 50.0).abs() < 1e-3 && up.z.abs() < 1e-3);
    }
}
