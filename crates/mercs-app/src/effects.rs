//! The models a mission's bound effect slots draw.
//!
//! [`mercs_assets::effects`] says which `POLY` resource each pool slot names.
//! This decodes those resources and hands back faces a renderer can submit, one
//! model per distinct geometry identifier and a slot table pointing into it. The
//! shipped library binds 226 slots across 183 distinct models, so decoding per
//! slot would decode most of them twice.
//!
//! **Effects are placed, not posed.** A world placement carries a rotation and a
//! chassis carries a whole node tree; an effect carries neither. The spawner
//! writes the node's position and gives it an identity rotation, so a model here
//! is built once in world axes and translated per instance. See
//! [the spawn placement](../../../docs/formats/bwd-effect-bindings.md#where-the-node-goes).
//! Under Enhanced the death explosion's card is the exception, turned each
//! frame to face the eye; see [`BoundEffects::facing_eye`].
//!
//! **An explosion is a sprite tag, not a card.** 140 of the 183 models are made
//! entirely of class-3 faces, and a class-3 face is never drawn as geometry: the
//! original's dispatcher hands it to a builder that keeps two of its corners and
//! draws a screen-aligned square between their projections. That is why the
//! identity rotation never mattered and why an explosion reads the same from
//! every side. Each such face is reduced here to a [`SpriteTag`]; the other 43
//! models are real geometry and draw through [`EffectModel::geometry`] like
//! anything else. **Not all of them are still**: the death explosion's card
//! and the ballistic muzzle flash name multi-frame identifiers, and play them
//! as a tag does; see [`AnimatedFace`]. See
//! [the sprite arm](../../../docs/formats/poly-surface-word.md#class-0x3000-the-index-is-unbiased-and-the-selector-only-admits--closed).

use std::collections::HashMap;

use mercs_assets::chassis_model::ChassisFace;
use mercs_assets::effects::EffectLibrary;
use mercs_assets::face_images::ImageBindings;
use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_assets::{mesh, mesh::MeshVertex};
use mercs_formats::image_registry::{RegistryAuthoring, RegistryClock};
use mercs_formats::{poly, prj_directory};
use mercs_render::math::Vec3;
use mercs_render::raster::{Face, Sprite};
use mercs_sim::effects::{EffectPool, Orientation, record_at};

use crate::world::bind_face;

/// One class-3 face reduced to what the original's sprite builder reads from it.
///
/// **The face's shape is not kept, because the builder does not read it.** Of
/// the first three corners it takes the one tagged with texel `(0, 0)` and the
/// one tagged with texel `(0, v)`, and draws a screen-aligned square between
/// their projections; the third corner and the face's plane never reach the
/// device. See `mercs_render::raster::Sprite` for the square and
/// `docs/formats/poly-surface-word.md` for the arm.
///
/// Every shipped tag's anchor-to-marker edge is vertical in model space and
/// 100 to 200 units long, which is why an explosion reads the same from every
/// side: a vertical edge projects to the same length from any bearing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteTag {
    /// The `(0, 0)` corner, in world axes relative to the effect's origin.
    pub anchor: Vec3,
    /// The `(0, v)` corner, on the same terms.
    pub marker: Vec3,
    /// The registry identifier the face names, unbiased: `(word & 0xFF0) >> 4`.
    pub registry_id: u16,
}

/// One effect's geometry, in world axes and centred on its own origin.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectModel {
    /// The `POLY` resource this was decoded from.
    pub geometry_id: u16,
    /// Faces, un-fanned, with their surface words intact so they can bind to the
    /// mission's image registry the way world and chassis faces do.
    ///
    /// **`ChassisFace` is reused rather than copied under a new name.** It is
    /// "a face whose corners are already in world axes, with its surface word
    /// kept", which is what this needs; a parallel type would force a parallel
    /// [`crate::world::bind_face`] beside it for no gain.
    ///
    /// **Every face is here, including the class-3 ones.** A renderer must not
    /// draw those as polygons — the original does not — so it draws
    /// [`EffectModel::geometry`] as faces and [`EffectModel::sprites`] as
    /// sprites. The full list is kept because the corpus measurements are taken
    /// over it.
    pub faces: Vec<ChassisFace>,
    pub triangles: Vec<[MeshVertex; 3]>,
    /// The class-3 faces, reduced to their two live corners. Empty for a debris
    /// model, which is real geometry with a still texture.
    pub sprites: Vec<SpriteTag>,
    /// The placement's per-axis build scale, already applied to everything
    /// above. **An effect placement is scaled like any other placement**: the
    /// loader multiplies the model's vertices by `OBJ\0 +0x0E` when it builds
    /// the object, before the pool ever sees the node, and a tag's square takes
    /// its size from the scaled edge. Kept for reporting.
    pub build_scale: [f32; 3],
    /// **The stored bounding sphere's radius**, as both builds' loader builds
    /// it once per model (16-bit `0x10003EFA`, 8-bit `0x100027A0`): the box
    /// round every vertex of every block, after the build scale, and the
    /// farthest any vertex lies from its middle. What a splash reaches by;
    /// see [`mercs_sim::splash_sphere`]. Effect 3's `XPL0_*` at scale 4 give
    /// 564.3, where the farthest corner from the origin is 892.6.
    pub sphere: f32,
}

impl EffectModel {
    /// The faces to draw as polygons: everything that is not a sprite tag.
    ///
    /// A class-3 face whose selector the builder rejects draws nothing in the
    /// original and is likewise skipped here; no shipped face is in that state.
    pub fn geometry(&self) -> impl Iterator<Item = &ChassisFace> {
        self.faces
            .iter()
            .filter(|face| face.class != poly::SurfaceClass::Class3)
    }

    /// The farthest any face's corner lies from the model's origin, after
    /// the placement's scale: the debris mover's radius, and the splash's
    /// before `RULE` version 40 ([`BoundEffects::radii`]).
    #[must_use]
    pub fn origin_radius(&self) -> f32 {
        mercs_sim::splash_sphere::origin_radius(
            self.faces
                .iter()
                .flat_map(|face| face.corners[..face.corner_count].iter())
                .map(|corner| [corner.x, corner.y, corner.z]),
        )
    }
}

/// A sprite tag with every frame of its set resolved against one mission's
/// registry.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundSprite {
    pub tag: SpriteTag,
    /// Per frame of the tag's set, in order, the index into the mission's
    /// images — or `None` where that frame's image did not decode. Empty
    /// where the identifier bound to nothing; the sprite then draws flat, as
    /// an unbound face does.
    pub frames: Vec<Option<usize>>,
}

impl BoundSprite {
    /// The image to draw on `frame`, which a running
    /// [`RegistryClock`] supplies; with no clock, or a disabled identifier,
    /// the first frame, which is what the authoring leaves every shipped
    /// identifier on.
    #[must_use]
    pub fn image(&self, frame: Option<usize>) -> Option<usize> {
        self.frames.get(frame.unwrap_or(0)).copied().flatten()
    }
}

/// A polygon face whose texture is an **animated** identifier: its frames,
/// resolved, so a draw can show the one the clock is on.
///
/// The original's textured arms do not bind an image once: the class-`0x7000`
/// arm (`0x100536B5`) submits through `0x10001081`, which asks `0x1000219E`
/// for the identifier's current frame on every draw. So a face on a
/// multi-frame identifier plays it, as a sprite tag does. The death
/// explosion's card is the one that shows it most: 32 frames on identifier
/// 332, which this client drew on its first frame for the card's whole life.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimatedFace {
    /// The biased identifier the face's surface word names.
    pub registry_id: u16,
    /// Per frame of its set, in order, the index into the mission's images.
    pub frames: Vec<Option<usize>>,
}

/// Every effect model's appearance, bound to one mission and ready to submit.
///
/// **Bound once at load, not per frame**, on the same reasoning the client
/// binds a chassis's faces once: the registry is the mission's and cannot
/// change while it is loaded. `faces` and `sprites` are parallel to
/// [`EffectModels::models`], and `slots` is the same slot table, so a live
/// effect's slot reaches its appearance through one index.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoundEffects {
    /// Per model, its polygon faces bound to the mission's images. Empty for a
    /// model that is all sprite tags.
    pub faces: Vec<Vec<Face>>,
    /// Per model, parallel to [`Self::faces`]: the face's animation where its
    /// identifier has more than one frame, `None` for a still texture.
    pub face_frames: Vec<Vec<Option<AnimatedFace>>>,
    /// Per model, its sprite tags with their frames resolved.
    pub sprites: Vec<Vec<BoundSprite>>,
    /// One entry per pool slot, indexing the two lists above. See
    /// [`EffectModels::slots`].
    pub slots: Vec<Option<usize>>,
    /// One entry per pool slot: the frame set the slot's `XPLO` names. See
    /// [`EffectModels::frame_sets`].
    pub frame_sets: Vec<Option<u16>>,
    /// Per model, the farthest any corner lies from the model's origin,
    /// after the placement's scale. The pool's debris mover takes a card's
    /// underside as half this below its origin; see
    /// [`mercs_sim::effects::EffectPool::set_slot_radius`]. The original's
    /// figure is the node's stored bounding-sphere radius, whose centre is
    /// not necessarily the origin; this is the sphere about the origin, and
    /// the difference is at most the model's own asymmetry. It was the
    /// splash's reach too, before `RULE` version 40 (wave 5's D7).
    pub radii: Vec<f32>,
    /// Per model, **the node's stored bounding-sphere radius** as both
    /// builds' loader builds it, [`EffectModel::sphere`]: the farthest vertex
    /// from the middle of the box round them, after the placement's scale.
    /// What a splash reaches by (`[[node]+0x6C]+0x40`); see
    /// [`mercs_sim::splash_sphere`] and
    /// [`mercs_sim::effects::EffectPool::set_slot_sphere`].
    pub spheres: Vec<f32>,
    /// One entry per pool slot: where the slot draws an **explosion card**,
    /// the unit normal of the card's drawn side, which
    /// [`Self::facing_eye`] turns onto the eye; `None` for every other slot.
    ///
    /// An explosion card is a model of one polygon face and no sprite tags,
    /// whose texture is the slot's own frame set: the card *is* the
    /// explosion, rather than a flicker riding along beside one. In the
    /// shipped library that is the death explosion's two slots and nothing
    /// else. The muzzle flash's seven single-card models are the near miss,
    /// and they fail on the frame set: each plays a two-frame identifier of
    /// its own while its slot's `XPLO` names another. See
    /// [ADR 0039](../../../docs/decisions/0039-the-death-explosion-faces-the-camera.md).
    pub explosion_cards: Vec<Option<Vec3>>,
}

impl BoundEffects {
    /// Hand every slot's model radius and stored sphere to the pool, once, at
    /// load.
    pub fn give_radii_to(&self, pool: &mut EffectPool) {
        for (slot, model) in self.slots.iter().enumerate() {
            let Some(model) = model else {
                continue;
            };
            if let Some(radius) = self.radii.get(*model) {
                pool.set_slot_radius(slot, *radius);
            }
            if let Some(sphere) = self.spheres.get(*model) {
                pool.set_slot_sphere(slot, *sphere);
            }
        }
    }

    /// The model one pool slot draws, as an index into `faces` and `sprites`.
    #[must_use]
    pub fn slot(&self, slot: usize) -> Option<usize> {
        *self.slots.get(slot)?
    }

    /// The rotation one live instance is drawn under: its own, or, where the
    /// slot draws an explosion card and `eye` is given, the rotation that turns
    /// the card to face it. `None` for the eye is the original's fixed card,
    /// which is what `MERCS_DEATH_CARD=classic` asks for.
    #[must_use]
    pub fn instance_orientation(
        &self,
        slot: usize,
        position: Vec3,
        own: Orientation,
        eye: Option<Vec3>,
    ) -> Orientation {
        eye.and_then(|eye| self.facing_eye(slot, position, eye))
            .unwrap_or(own)
    }

    /// The rotation that turns one slot's explosion card to face `eye` from
    /// `position`, or `None` where the slot draws no such card or the eye
    /// stands on the effect's origin.
    ///
    /// **A departure, and presentation only.** The original leaves the card
    /// as its spawner placed it: `0x10011EA8` sets the node's rotation from
    /// its caller's angles, and the three wrappers that reach it pass zeros,
    /// so the card is seen edge-on from the side (the 8-bit build too, read
    /// in round nine). The owner remembered it facing the camera and chose
    /// that, for Enhanced and, since round nine, for Classic as well; see
    /// [ADR 0039](../../../docs/decisions/0039-the-death-explosion-faces-the-camera.md).
    ///
    /// **A full billboard about the effect's origin.** The drawn side turns to
    /// face the eye, tilting when seen from above as well as turning about
    /// the vertical, and the card keeps its authored offset from the origin,
    /// so the fireball stays standing where the wreck is. The rotation is
    /// proper, one right-handed frame onto another, so the animation is never
    /// drawn mirrored, and it replaces the instance's own orientation, which
    /// for this card is always the spawner's identity.
    #[must_use]
    pub fn facing_eye(&self, slot: usize, position: Vec3, eye: Vec3) -> Option<Orientation> {
        let normal = (*self.explosion_cards.get(slot)?)?;
        let toward = eye.minus(position).normalised();
        if toward.length() == 0.0 {
            return None;
        }
        let [model_right, model_up, model_front] = frame_facing(normal);
        let [right, up, front] = frame_facing(toward);
        let mut turned = [[0.0f32; 3]; 3];
        for (row, cells) in turned.iter_mut().enumerate() {
            for (column, cell) in cells.iter_mut().enumerate() {
                *cell = axis(right, row) * axis(model_right, column)
                    + axis(up, row) * axis(model_up, column)
                    + axis(front, row) * axis(model_front, column);
            }
        }
        Some(Orientation(turned))
    }

    /// Submit one live instance: its faces into `faces` and its sprite tags
    /// into `sprites`, both translated to `position`, each tag on the frame
    /// `clock` says its identifier is showing.
    ///
    /// Translation is the whole placement, because that is all the spawner
    /// applies — see the module documentation. A muzzle flash is the one
    /// exception, taking the firing object's orientation onto its node; its
    /// tags are translated like the rest here, and a barrel pitched off level
    /// would tilt the edge the original projects where this does not. That is
    /// a known divergence rather than a guess: the sprite's square has no
    /// orientation of its own either way.
    pub fn push_instance(
        &self,
        model: usize,
        position: Vec3,
        clock: Option<&RegistryClock>,
        faces: &mut Vec<Face>,
        sprites: &mut Vec<Sprite>,
    ) {
        self.push_placed(
            model,
            position,
            &Orientation::IDENTITY,
            clock,
            faces,
            sprites,
        );
    }

    /// [`Self::push_instance`] with the instance's local rotation applied
    /// about the model's origin before the translation — what a burst's
    /// tumbling card carries, and the identity for everything else. A tag's
    /// anchor and marker are rotated too, because the original rotates the
    /// node and the builder projects whatever corners it finds.
    pub fn push_placed(
        &self,
        model: usize,
        position: Vec3,
        orientation: &Orientation,
        clock: Option<&RegistryClock>,
        faces: &mut Vec<Face>,
        sprites: &mut Vec<Sprite>,
    ) {
        let (Some(model_faces), Some(model_sprites)) =
            (self.faces.get(model), self.sprites.get(model))
        else {
            return;
        };
        let animations = self.face_frames.get(model);
        let translate = |v: Vec3| {
            let turned = orientation.apply(mercs_sim::movement::Vector3 {
                x: v.x,
                y: v.y,
                z: v.z,
            });
            Vec3::new(
                turned.x + position.x,
                turned.y + position.y,
                turned.z + position.z,
            )
        };
        for (index, face) in model_faces.iter().enumerate() {
            let mut placed = *face;
            for corner in placed.positions.iter_mut().take(placed.corners) {
                *corner = translate(*corner);
            }
            // An animated face shows the clock's frame, and nothing once its
            // set has stopped. Hidden by its corner count rather than left
            // out, so the faces pushed stay parallel to the model's, which
            // the projectile recolour counts on.
            if let (Some(clock), Some(Some(animated))) =
                (clock, animations.and_then(|model| model.get(index)))
            {
                match clock.shown_frame(animated.registry_id) {
                    Some(frame) => placed.image = animated.frames.get(frame).copied().flatten(),
                    None => placed.corners = 0,
                }
            }
            faces.push(placed);
        }
        for bound in model_sprites {
            // A stopped set draws nothing (`0x10001433`).
            let frame = match clock {
                Some(clock) => match clock.shown_frame(bound.tag.registry_id) {
                    Some(frame) => Some(frame),
                    None => continue,
                },
                None => None,
            };
            sprites.push(Sprite {
                anchor: translate(bound.tag.anchor),
                marker: translate(bound.tag.marker),
                image: bound.image(frame),
                albedo: EFFECT_FALLBACK_ALBEDO,
            });
        }
    }
}

/// A right-handed frame whose third axis is `front`, a unit vector: right,
/// up, front, with up as near the world's `+Y` as `front` allows.
///
/// Built the same way for the card's own frame and for the eye's, so the
/// rotation between them has determinant one. Straight up or down there is
/// no nearest up, and the world's `+X` is taken as right instead, which is
/// arbitrary but fixed, so a card seen from overhead does not spin.
fn frame_facing(front: Vec3) -> [Vec3; 3] {
    let right = Vec3::new(0.0, 1.0, 0.0).cross(front);
    let right = if right.length() < 1.0e-4 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        right.normalised()
    };
    let up = front.cross(right).normalised();
    let right = up.cross(front);
    [right, up, front]
}

fn axis(v: Vec3, index: usize) -> f32 {
    [v.x, v.y, v.z][index]
}

/// The registry clock, driven the way the original drives it for effects.
///
/// Three writes reach the identifier array on an effect's account, and this
/// makes all three. **At world load** the loader precharges every effect
/// placement's identifier with mode 2 at `0x100729AF`. **At a spawn** the
/// spawner rewinds the slot's identifier to frame 0 at `0x10012538` and sets
/// its mode from effect record `+0x1C` at `0x10012550` — play-once for
/// thirty-five records, looping for the flamer's fire. And **once per update**
/// the pass at `0x10001C74` advances every identifier by the mission tick.
///
/// A spawn is seen through [`mercs_sim::effects::Effect::generation`]: a
/// renderer polls the pool between frames, and a slot that died and was taken
/// again between two polls carries a new generation where a slot that is still
/// the same instance does not. Rewinding on every poll instead would hold every
/// explosion on its first frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectAnimation {
    clock: RegistryClock,
    /// Per pool slot, the generation last rewound, or zero for never.
    rewound: Vec<u32>,
}

impl EffectAnimation {
    /// Start the clock over a mission's registry, with every slot's frame set
    /// precharged as the loader precharges it.
    #[must_use]
    pub fn new(registry: &RegistryAuthoring, bound: &BoundEffects) -> Self {
        let mut clock = RegistryClock::new(registry);
        for frame_set in bound.frame_sets.iter().flatten() {
            clock.set_mode(*frame_set, mercs_formats::image_registry::PLAY_ONCE_MODE);
        }
        Self {
            clock,
            rewound: vec![0; bound.frame_sets.len()],
        }
    }

    /// The clock, for a draw.
    #[must_use]
    pub fn clock(&self) -> &RegistryClock {
        &self.clock
    }

    /// Rewind and re-mode the identifier of every slot spawned since the last
    /// call, then advance every identifier to `now`.
    ///
    /// The order is the original's: a spawn happens inside a tick and the pass
    /// runs after the ticks, so a spawn's rewind is always seen by the pass
    /// that follows it. A rewound identifier starts counting at that pass and
    /// shows its first frame for one full period before stepping.
    pub fn update(&mut self, pool: &EffectPool, bound: &BoundEffects, now: i32) {
        for (slot, effect) in pool.live_slots() {
            let Some(&Some(frame_set)) = bound.frame_sets.get(slot) else {
                continue;
            };
            if self.rewound.get(slot).copied() == Some(effect.generation) {
                continue;
            }
            if let Some(seen) = self.rewound.get_mut(slot) {
                *seen = effect.generation;
            }
            self.clock.rewind(frame_set, 0);
            if let Some(record) = record_at(effect.index as i32) {
                self.clock.set_mode(frame_set, record.image_playback_mode);
            }
        }
        self.clock.advance(now);
    }
}

/// What an effect draws where its image did not bind: an orange that reads as
/// "something exploded here" and matches nothing in the archive, on the same
/// terms as every other fallback colour in this crate.
pub const EFFECT_FALLBACK_ALBEDO: [u8; 3] = [232, 168, 96];

/// Bind every model's appearance to a mission's registry.
///
/// Polygon faces go through [`crate::world::bind_face`] exactly as chassis
/// faces do. Sprite tags resolve their unbiased identifier directly, the way
/// the ground quad resolves its compiled one, because a tag's identifier is
/// not a channel and takes no bias.
#[must_use]
pub fn bind(
    models: &EffectModels,
    bindings: &ImageBindings,
    image_index: &[Option<usize>],
) -> BoundEffects {
    let mut bound = BoundEffects {
        slots: models.slots.clone(),
        frame_sets: models.frame_sets.clone(),
        ..BoundEffects::default()
    };
    for model in &models.models {
        bound.radii.push(model.origin_radius());
        bound.spheres.push(model.sphere);
        bound.faces.push(
            model
                .geometry()
                .map(|face| bind_face(face, bindings, image_index, EFFECT_FALLBACK_ALBEDO))
                .collect(),
        );
        bound.face_frames.push(
            model
                .geometry()
                .map(|face| {
                    let registry_id =
                        mercs_assets::face_images::textured_registry_id(face.surface_word).ok()?;
                    let count = bindings.frame_count(registry_id);
                    (count > 1).then(|| AnimatedFace {
                        registry_id,
                        frames: (0..count)
                            .map(|frame| {
                                bindings
                                    .resolve_frame(registry_id, frame)
                                    .ok()
                                    .and_then(|slot| image_index.get(slot).copied().flatten())
                            })
                            .collect(),
                    })
                })
                .collect(),
        );
        bound.sprites.push(
            model
                .sprites
                .iter()
                .map(|tag| BoundSprite {
                    tag: *tag,
                    frames: (0..bindings.frame_count(tag.registry_id))
                        .map(|frame| {
                            bindings
                                .resolve_frame(tag.registry_id, frame)
                                .ok()
                                .and_then(|slot| image_index.get(slot).copied().flatten())
                        })
                        .collect(),
                })
                .collect(),
        );
    }
    // Per slot, because the frame set that makes a card the explosion is the
    // slot's, not the model's.
    bound.explosion_cards = models
        .slots
        .iter()
        .zip(&models.frame_sets)
        .map(|(model, frame_set)| {
            let model = (*model)?;
            let [face] = bound.faces[model].as_slice() else {
                return None;
            };
            let animated = bound.face_frames[model].first()?.as_ref()?;
            (bound.sprites[model].is_empty() && Some(animated.registry_id) == *frame_set)
                .then(|| face.normal())
                .flatten()
                .map(Vec3::normalised)
        })
        .collect();
    bound
}

/// Reduce a class-3 face to its sprite tag, or `None` where the builder would
/// draw nothing: a rejected selector, or no anchor or no marker among the first
/// three corners (`0x1004ED9F`–`0x1004EE84` read three and no more).
fn sprite_tag(face: &ChassisFace) -> Option<SpriteTag> {
    let word = poly::SurfaceWord::new(face.surface_word);
    if word.class() != poly::SurfaceClass::Class3 || !word.class3_selector_accepted() {
        return None;
    }
    let first_three = &face.corners[..face.corner_count.min(3)];
    let anchor = first_three
        .iter()
        .find(|corner| corner.texel_u == 0 && corner.texel_v == 0)?;
    let marker = first_three
        .iter()
        .find(|corner| corner.texel_u == 0 && corner.texel_v != 0)?;
    Some(SpriteTag {
        anchor: Vec3::new(anchor.x, anchor.y, anchor.z),
        marker: Vec3::new(marker.x, marker.y, marker.z),
        registry_id: word.class3_index(),
    })
}

/// The models a mission's effect pool can draw, and which slot draws which.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectModels {
    /// Distinct models, deduplicated by geometry identifier.
    pub models: Vec<EffectModel>,
    /// One entry per pool slot, in the same order [`EffectLibrary::slots`] and
    /// `EffectPool::bind` use, indexing [`EffectModels::models`].
    ///
    /// `None` where the slot's `POLY` resource is missing or would not decode.
    /// That is a hole rather than an error: the slot still spawns and still
    /// damages, it just draws nothing, and counting the holes is how a caller
    /// sees the difference.
    pub slots: Vec<Option<usize>>,
    /// One entry per pool slot: the frame set the slot's `XPLO` names, which
    /// the spawner rewinds and re-modes at the spawn. `None` for the 32 debris
    /// slots that animate nothing.
    pub frame_sets: Vec<Option<u16>>,
}

impl EffectModels {
    /// The model one pool slot draws.
    #[must_use]
    pub fn slot(&self, slot: usize) -> Option<&EffectModel> {
        self.models.get((*self.slots.get(slot)?)?)
    }

    /// Slots whose geometry did not resolve, which draw nothing.
    #[must_use]
    pub fn unresolved_slots(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_none()).count()
    }

    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.models.iter().map(|model| model.triangles.len()).sum()
    }
}

/// Decode every model a library's slots name.
///
/// Each `POLY` resource is decoded once however many slots name it, on the same
/// reasoning [`crate::world::assemble`] decodes a placed rock once.
#[must_use]
pub fn assemble(archive: &[u8], library: &EffectLibrary) -> EffectModels {
    let Ok(group) = prj_directory::parse_group(archive, "POLY") else {
        return EffectModels::default();
    };
    let by_id: HashMap<u16, &prj_directory::PrjResourceEntry> = group
        .resources
        .iter()
        .map(|entry| (entry.id, entry))
        .collect();

    let mut models = EffectModels::default();
    // Memoised on the geometry **and** the scale, because the same `POLY`
    // placed at two scales is two different models on screen.
    let mut seen: HashMap<(u16, [i32; 3]), Option<usize>> = HashMap::new();
    for slot in &library.slots {
        let resolved = slot.geometry_id.and_then(|geometry_id| {
            *seen
                .entry((geometry_id, slot.build_scale))
                .or_insert_with(|| {
                    let model = decode(archive, &by_id, geometry_id, slot.build_scale)?;
                    models.models.push(model);
                    Some(models.models.len() - 1)
                })
        });
        models.slots.push(resolved);
        models.frame_sets.push(slot.image_registry_id);
    }
    models
}

fn decode(
    archive: &[u8],
    by_id: &HashMap<u16, &prj_directory::PrjResourceEntry>,
    geometry_id: u16,
    build_scale: [i32; 3],
) -> Option<EffectModel> {
    // A zero on any axis collapses the model, and the scene assembler skips
    // such a placement rather than build a plane; no shipped effect placement
    // authors one.
    if build_scale.contains(&0) {
        return None;
    }
    let scale = build_scale.map(|axis| axis as f32);
    let entry = by_id.get(&geometry_id)?;
    let content = prj_directory::resource_content(archive, entry).ok()?;
    let resource = poly::parse(content).ok()?;
    let built = mesh::build(&resource, SCENE_BASIS);

    let mut model = EffectModel {
        geometry_id,
        build_scale: scale,
        ..EffectModel::default()
    };
    let mut every_vertex: Vec<[f32; 3]> = Vec::new();
    for block in &built.blocks {
        // The build scale, in vertex space and position-only, exactly as the
        // scene assembler applies it to a placed rock; see
        // `mercs_assets::scene::scaled_vertex`.
        let vertices: Vec<MeshVertex> = block
            .vertices
            .iter()
            .map(|vertex| scene::scaled_vertex(*vertex, scale, [0.0; 3]))
            .collect();
        every_vertex.extend(vertices.iter().map(|v| [v.x, v.y, v.z]));
        for triangle in &block.triangles {
            let fetch = |index: u32| vertices.get(index as usize).copied();
            if let (Some(a), Some(b), Some(c)) = (
                fetch(triangle.indices[0]),
                fetch(triangle.indices[1]),
                fetch(triangle.indices[2]),
            ) {
                model.triangles.push([a, b, c]);
            }
        }
        for face in &block.faces {
            let mut out = ChassisFace {
                corners: [MeshVertex::at(0.0, 0.0, 0.0); mesh::MAX_FACE_INDICES],
                corner_count: face.corners.min(mesh::MAX_FACE_INDICES),
                surface_word: face.surface_word,
                class: face.class,
                normal_corners: face.normal_corners,
            };
            let mut kept = 0;
            for index in face.live_indices() {
                let Some(vertex) = vertices.get(*index as usize) else {
                    continue;
                };
                out.corners[kept] = *vertex;
                kept += 1;
            }
            // A face that lost a corner to a bad index is not the face the
            // archive authored, so it is dropped rather than drawn short.
            if kept == out.corner_count && kept >= 3 {
                if let Some(tag) = sprite_tag(&out) {
                    model.sprites.push(tag);
                }
                model.faces.push(out);
            }
        }
    }
    // The loader's sphere, over every vertex the model carries (D7).
    model.sphere = mercs_sim::splash_sphere::box_centred_radius(every_vertex);
    Some(model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_assets::effects::EffectSlot;

    fn library(slots: &[(usize, Option<u16>)]) -> EffectLibrary {
        EffectLibrary {
            slots: slots
                .iter()
                .map(|(effect_index, geometry_id)| EffectSlot {
                    effect_index: *effect_index,
                    geometry_id: *geometry_id,
                    image_registry_id: None,
                    build_scale: [1, 1, 1],
                })
                .collect(),
            issues: Vec::new(),
        }
    }

    #[test]
    fn an_archive_that_will_not_parse_yields_no_models() {
        let models = assemble(b"not an archive", &library(&[(3, Some(1))]));
        assert!(models.models.is_empty());
        assert!(models.slots.is_empty());
        assert_eq!(models.triangle_count(), 0);
    }

    #[test]
    fn a_slot_that_names_no_geometry_draws_nothing_without_failing() {
        // No POLY group, so nothing resolves; the slot table still lines up with
        // the library, which is the property a renderer indexes through.
        let models = EffectModels {
            models: vec![EffectModel {
                geometry_id: 8958,
                ..EffectModel::default()
            }],
            slots: vec![Some(0), None, Some(0)],
            frame_sets: vec![None; 3],
        };
        assert_eq!(models.slot(0).map(|m| m.geometry_id), Some(8958));
        assert_eq!(models.slot(1), None);
        assert_eq!(models.slot(2).map(|m| m.geometry_id), Some(8958));
        assert_eq!(models.slot(9), None, "a slot past the end is not a panic");
        assert_eq!(models.unresolved_slots(), 1);
    }

    fn corner(x: f32, y: f32, z: f32, u: i16, v: i16) -> MeshVertex {
        MeshVertex {
            x,
            y,
            z,
            texel_u: u,
            texel_v: v,
        }
    }

    fn face(surface_word: u16, corners: &[MeshVertex]) -> ChassisFace {
        let mut out = ChassisFace {
            corners: [MeshVertex::at(0.0, 0.0, 0.0); mesh::MAX_FACE_INDICES],
            corner_count: corners.len(),
            surface_word,
            class: poly::SurfaceWord::new(surface_word).class(),
            normal_corners: [0, 1, 2],
        };
        out.corners[..corners.len()].copy_from_slice(corners);
        out
    }

    /// The shipped tags come in two corner orders — `(0,v)(0,0)(u,0)` and
    /// `(0,v)(u,0)(0,0)` — and the builder finds the roles by texel, not by
    /// position, so both reduce to the same anchor and marker.
    #[test]
    fn a_class_3_face_reduces_to_the_two_corners_the_builder_reads() {
        // Word 0x35A0: class 3, index 0x5A, selector 0.
        let marker = corner(0.0, -100.0, 0.0, 0, 64);
        let anchor = corner(0.0, 100.0, 0.0, 0, 0);
        let third = corner(64.0, 100.0, 0.0, 64, 0);
        for corners in [[marker, anchor, third], [marker, third, anchor]] {
            let tag = sprite_tag(&face(0x35A0, &corners)).expect("a tag");
            assert_eq!(tag.anchor, Vec3::new(0.0, 100.0, 0.0));
            assert_eq!(tag.marker, Vec3::new(0.0, -100.0, 0.0));
            assert_eq!(tag.registry_id, 0x5A, "unbiased");
        }
        // Selector 3 is admitted too; anything else draws nothing.
        assert!(sprite_tag(&face(0x35A3, &[marker, anchor, third])).is_some());
        assert!(sprite_tag(&face(0x35A1, &[marker, anchor, third])).is_none());
        // A textured face is not a tag however its corners are tagged.
        assert!(sprite_tag(&face(0x55A0, &[marker, anchor, third])).is_none());
    }

    /// The builder reads three corners and stops, and needs both roles among
    /// them. A tag hidden in a fourth corner is not found; a missing marker
    /// draws nothing.
    #[test]
    fn a_tag_without_both_roles_in_its_first_three_corners_draws_nothing() {
        let marker = corner(0.0, -100.0, 0.0, 0, 64);
        let anchor = corner(0.0, 100.0, 0.0, 0, 0);
        let u_only = corner(64.0, 100.0, 0.0, 64, 0);
        let both = corner(64.0, -100.0, 0.0, 64, 64);
        assert!(sprite_tag(&face(0x35A0, &[marker, u_only, both, anchor])).is_none());
        assert!(sprite_tag(&face(0x35A0, &[anchor, u_only, both])).is_none());
        assert!(sprite_tag(&face(0x35A0, &[marker, u_only, both])).is_none());
    }

    /// Binding without a registry leaves every image unresolved and nothing
    /// else changed, and an instance is the model translated and no more.
    #[test]
    fn an_instance_is_the_bound_model_translated() {
        let marker = corner(0.0, -100.0, 0.0, 0, 64);
        let anchor = corner(0.0, 100.0, 0.0, 0, 0);
        let third = corner(64.0, 100.0, 0.0, 64, 0);
        let tag_face = face(0x35A0, &[marker, anchor, third]);
        let debris = face(
            0x7010,
            &[
                corner(-5.0, 0.0, 0.0, 0, 0),
                corner(5.0, 0.0, 0.0, 8, 0),
                corner(0.0, 5.0, 0.0, 8, 8),
            ],
        );
        let model = EffectModel {
            geometry_id: 1,
            sprites: vec![sprite_tag(&tag_face).unwrap()],
            faces: vec![tag_face, debris],
            triangles: Vec::new(),
            build_scale: [1.0; 3],
            sphere: 4.0,
        };
        assert_eq!(model.geometry().count(), 1, "the tag is not geometry");
        let models = EffectModels {
            models: vec![model],
            slots: vec![Some(0), None],
            frame_sets: vec![Some(0x5A), None],
        };
        let bound = bind(&models, &ImageBindings::default(), &[]);
        assert_eq!(bound.slot(0), Some(0));
        assert_eq!(bound.slot(1), None);
        assert_eq!(bound.slot(7), None);
        // The stored sphere goes to the pool beside the corner from the
        // origin (D7).
        assert_eq!(bound.spheres, vec![4.0]);
        let mut pool = EffectPool::bind([3usize]);
        bound.give_radii_to(&mut pool);
        assert_eq!(pool.reach_of(3), 4.0, "the stored sphere");
        pool.splash_sphere = mercs_sim::splash_sphere::SplashSphere::Origin;
        assert_eq!(
            pool.reach_of(3),
            bound.radii[0],
            "the corner from the origin"
        );
        assert_eq!(bound.faces[0].len(), 1);
        assert_eq!(bound.sprites[0].len(), 1);
        assert!(bound.sprites[0][0].frames.is_empty(), "nothing bound");
        assert_eq!(bound.sprites[0][0].image(None), None);
        assert_eq!(bound.sprites[0][0].image(Some(3)), None);

        let (mut faces, mut sprites) = (Vec::new(), Vec::new());
        bound.push_instance(
            0,
            Vec3::new(10.0, 20.0, 30.0),
            None,
            &mut faces,
            &mut sprites,
        );
        assert_eq!(sprites.len(), 1);
        assert_eq!(sprites[0].anchor, Vec3::new(10.0, 120.0, 30.0));
        assert_eq!(sprites[0].marker, Vec3::new(10.0, -80.0, 30.0));
        assert_eq!(sprites[0].image, None);
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].positions[0], Vec3::new(5.0, 20.0, 30.0));
        assert_eq!(faces[0].corners, 3);
        // A slot with no model draws nothing and does not panic.
        bound.push_instance(9, Vec3::new(0.0, 0.0, 0.0), None, &mut faces, &mut sprites);
        assert_eq!((faces.len(), sprites.len()), (1, 1));
    }

    /// A tag shows the frame its identifier's clock is on, and the first frame
    /// when nothing is driving it.
    #[test]
    fn a_tag_draws_the_frame_its_clock_shows() {
        use mercs_formats::image_registry::{
            FrameSet, ImageAppendRecord, ImageReferenceForm, RegistryIdState,
        };
        let sprite = BoundSprite {
            tag: SpriteTag {
                anchor: Vec3::new(0.0, 0.0, 0.0),
                marker: Vec3::new(0.0, -1.0, 0.0),
                registry_id: 7,
            },
            frames: vec![Some(10), Some(11), Some(12)],
        };
        assert_eq!(sprite.image(None), Some(10));
        assert_eq!(sprite.image(Some(2)), Some(12));
        assert_eq!(sprite.image(Some(3)), None, "past the set");

        // A three-frame set on identifier 7, ticking once every 10 ticks.
        let frame = |image_id: i16| ImageAppendRecord {
            chunk_offset: 0,
            image_id,
            form: ImageReferenceForm::Direct,
            name: String::new(),
            name_unterminated: false,
        };
        let registry = RegistryAuthoring {
            frame_sets: vec![FrameSet {
                index: 0,
                frames: vec![frame(10), frame(11), frame(12)],
            }],
            ids: vec![RegistryIdState {
                registry_id: 7,
                frame_set: Some(0),
                frame: 0,
                period: 10,
                mode: 1,
                state: 0,
            }],
            issues: Vec::new(),
        };
        let mut clock = RegistryClock::new(&registry);
        let bound = BoundEffects {
            faces: vec![Vec::new()],
            face_frames: vec![Vec::new()],
            sprites: vec![vec![sprite]],
            slots: vec![Some(0)],
            frame_sets: vec![Some(7)],
            radii: vec![0.0],
            spheres: vec![0.0],
            explosion_cards: vec![None],
        };
        let draw = |clock: &RegistryClock| {
            let (mut faces, mut sprites) = (Vec::new(), Vec::new());
            bound.push_instance(
                0,
                Vec3::new(0.0, 0.0, 0.0),
                Some(clock),
                &mut faces,
                &mut sprites,
            );
            sprites[0].image
        };
        assert_eq!(draw(&clock), Some(10));
        clock.advance(100); // starts counting
        clock.advance(115); // one step
        assert_eq!(draw(&clock), Some(11));
        clock.advance(135); // two more, wrapping to the first
        assert_eq!(draw(&clock), Some(10));
    }

    /// **A face on an animated identifier plays it, and a play-once set that
    /// has finished draws nothing** — the death explosion's card, which drew
    /// its first frame for its whole life. The tag beside it goes the same way
    /// (`0x1000219E`, `0x100022CA`: mode 0 answers `-1`).
    #[test]
    fn an_animated_face_plays_its_set_once_and_then_draws_nothing() {
        use mercs_formats::image_registry::{
            FrameSet, ImageAppendRecord, ImageReferenceForm, RegistryIdState,
        };
        let frame = |image_id: i16| ImageAppendRecord {
            chunk_offset: 0,
            image_id,
            form: ImageReferenceForm::Direct,
            name: String::new(),
            name_unterminated: false,
        };
        let registry = RegistryAuthoring {
            frame_sets: vec![FrameSet {
                index: 0,
                frames: vec![frame(10), frame(11), frame(12)],
            }],
            ids: vec![RegistryIdState {
                registry_id: 332,
                frame_set: Some(0),
                frame: 0,
                period: 10,
                mode: 2,
                state: 0,
            }],
            issues: Vec::new(),
        };
        let mut clock = RegistryClock::new(&registry);
        let card = Face::triangle(
            [
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            EFFECT_FALLBACK_ALBEDO,
        );
        let bound = BoundEffects {
            faces: vec![vec![card]],
            face_frames: vec![vec![Some(AnimatedFace {
                registry_id: 332,
                frames: vec![Some(20), Some(21), Some(22)],
            })]],
            sprites: vec![vec![BoundSprite {
                tag: SpriteTag {
                    anchor: Vec3::new(0.0, 0.0, 0.0),
                    marker: Vec3::new(0.0, -1.0, 0.0),
                    registry_id: 332,
                },
                frames: vec![Some(20), Some(21), Some(22)],
            }]],
            slots: vec![Some(0)],
            frame_sets: vec![Some(332)],
            radii: vec![0.0],
            spheres: vec![0.0],
            explosion_cards: vec![None],
        };
        let draw = |clock: &RegistryClock| {
            let (mut faces, mut sprites) = (Vec::new(), Vec::new());
            bound.push_instance(
                0,
                Vec3::new(0.0, 0.0, 0.0),
                Some(clock),
                &mut faces,
                &mut sprites,
            );
            assert_eq!(
                faces.len(),
                1,
                "parallel to the model's faces, hidden or not"
            );
            let face = (faces[0].corners >= 3).then_some(faces[0].image);
            (face, sprites.first().map(|sprite| sprite.image))
        };
        assert_eq!(draw(&clock), (Some(Some(20)), Some(Some(20))));
        clock.advance(100);
        clock.advance(110);
        assert_eq!(draw(&clock), (Some(Some(21)), Some(Some(21))));
        clock.advance(120);
        assert_eq!(draw(&clock), (Some(Some(22)), Some(Some(22))));
        clock.advance(130);
        assert_eq!(draw(&clock), (None, None), "played once, and gone");

        // With no clock, the first frame, as before.
        let (mut faces, mut sprites) = (Vec::new(), Vec::new());
        bound.push_instance(0, Vec3::new(0.0, 0.0, 0.0), None, &mut faces, &mut sprites);
        assert_eq!(faces[0].image, card.image);
    }

    /// **The death explosion's card turns its drawn side to the eye** from any
    /// side and from straight above, about the effect's origin, and without
    /// the Enhanced lever it stays exactly as authored (ADR 0039).
    ///
    /// The card is effect 13's own: its four corners as the archive places
    /// them, a vertical card in the XY plane standing off its origin, and its
    /// winding's normal down `-Z`.
    #[test]
    fn an_explosion_card_turns_its_face_to_the_eye_and_classic_keeps_it_fixed() {
        let mut card = Face::triangle(
            [
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 0.0),
            ],
            EFFECT_FALLBACK_ALBEDO,
        );
        let authored = [
            Vec3::new(-1532.0, 1455.0, 0.0),
            Vec3::new(1430.0, 1455.0, 0.0),
            Vec3::new(1430.0, -945.0, 0.0),
            Vec3::new(-1532.0, -945.0, 0.0),
        ];
        card.positions[..4].copy_from_slice(&authored);
        card.corners = 4;
        card.normal_corners = [2, 3, 1];
        let front = card.normal().expect("a card").normalised();
        assert_eq!(front, Vec3::new(0.0, 0.0, -1.0), "as the archive winds it");
        let bound = BoundEffects {
            faces: vec![vec![card]],
            face_frames: vec![vec![None]],
            sprites: vec![Vec::new()],
            slots: vec![Some(0), Some(0)],
            frame_sets: vec![Some(332), Some(332)],
            radii: vec![0.0],
            spheres: vec![0.0],
            // The second slot draws the same model but is not a card.
            explosion_cards: vec![Some(front), None],
        };
        let position = Vec3::new(5_000.0, 0.0, -3_000.0);
        let placed = |orientation: &Orientation| {
            let (mut faces, mut sprites) = (Vec::new(), Vec::new());
            bound.push_placed(0, position, orientation, None, &mut faces, &mut sprites);
            faces[0]
        };
        let near = |a: f32, b: f32| (a - b).abs() <= 1.0e-3 * b.abs().max(1.0);

        for offset in [
            Vec3::new(0.0, 0.0, 9_000.0),  // in front of the drawn side
            Vec3::new(0.0, 0.0, -9_000.0), // behind it
            Vec3::new(9_000.0, 0.0, 0.0),  // edge-on as authored
            Vec3::new(-6_000.0, 2_000.0, 5_000.0),
            Vec3::new(0.0, 9_000.0, 0.0),    // straight overhead
            Vec3::new(0.0, -9_000.0, 0.0),   // straight below
            Vec3::new(10.0, 9_000.0, -10.0), // nearly overhead
        ] {
            let eye = Vec3::new(
                position.x + offset.x,
                position.y + offset.y,
                position.z + offset.z,
            );
            let orientation =
                bound.instance_orientation(0, position, Orientation::IDENTITY, Some(eye));
            let m = orientation.0;
            let determinant = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
                - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
                + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
            assert!(near(determinant, 1.0), "a rotation, never a mirror");
            let face = placed(&orientation);
            let normal = face.normal().expect("still a card").normalised();
            let toward = offset.normalised();
            assert!(
                normal.dot(toward) > 0.9999,
                "from {offset:?} the card faces {normal:?}"
            );
            // Drawn, not culled: `Reach::eye`'s test, as the renderer runs it.
            assert!(normal.dot(face.positions[0].minus(eye)) < 0.0);
            for (corner, authored) in face.positions[..4].iter().zip(authored) {
                assert!(
                    near(corner.minus(position).length(), authored.length()),
                    "a corner moved off its distance from the origin"
                );
            }
            // Seen level, it turns about the vertical and nothing else, so the
            // fireball keeps its height above the wreck.
            if offset.y == 0.0 {
                for (corner, authored) in face.positions[..4].iter().zip(authored) {
                    assert!(near(corner.y - position.y, authored.y));
                }
            }
        }

        // Classic: no eye, and the instance keeps its own rotation, which for
        // this card is the spawner's identity, so the corners are as authored.
        let fixed = bound.instance_orientation(0, position, Orientation::IDENTITY, None);
        assert_eq!(fixed, Orientation::IDENTITY);
        let face = placed(&fixed);
        for (corner, authored) in face.positions[..4].iter().zip(authored) {
            assert_eq!(corner.minus(position), authored);
        }
        // A slot that is not a card keeps its own, and so does an eye on the
        // origin, which has no direction to face.
        let own = {
            let mut own = Orientation::IDENTITY;
            own.rotate_by_degrees(10.0, 20.0, 30.0);
            own
        };
        assert_eq!(
            bound.instance_orientation(1, position, own, Some(Vec3::new(0.0, 0.0, 0.0))),
            own
        );
        assert_eq!(bound.facing_eye(0, position, position), None);
        assert_eq!(
            bound.facing_eye(7, position, Vec3::new(0.0, 0.0, 0.0)),
            None
        );
    }

    /// A spawn rewinds its slot's identifier once, and a slot that is still
    /// the same instance is left to play.
    #[test]
    fn a_spawn_rewinds_its_identifier_once() {
        use mercs_formats::image_registry::{
            FrameSet, ImageAppendRecord, ImageReferenceForm, RegistryIdState,
        };
        use mercs_sim::movement::Vector3;
        let frame = |image_id: i16| ImageAppendRecord {
            chunk_offset: 0,
            image_id,
            form: ImageReferenceForm::Direct,
            name: String::new(),
            name_unterminated: false,
        };
        let registry = RegistryAuthoring {
            frame_sets: vec![FrameSet {
                index: 0,
                frames: vec![frame(10), frame(11), frame(12), frame(13)],
            }],
            ids: vec![RegistryIdState {
                registry_id: 7,
                frame_set: Some(0),
                frame: 0,
                period: 0,
                mode: 0,
                state: 0,
            }],
            issues: Vec::new(),
        };
        // One slot bound to the laser impact, whose record plays once.
        let bound = BoundEffects {
            faces: vec![Vec::new()],
            face_frames: vec![Vec::new()],
            sprites: vec![Vec::new()],
            slots: vec![Some(0)],
            frame_sets: vec![Some(7)],
            radii: vec![0.0],
            spheres: vec![0.0],
            explosion_cards: vec![None],
        };
        let mut animation = EffectAnimation::new(&registry, &bound);
        // The precharge gives the identifier the default period and mode 2.
        assert_eq!(
            animation.clock().state(7).map(|s| (s.period, s.mode)),
            Some((45, 2))
        );

        let mut pool = EffectPool::bind([0]);
        let at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        assert!(matches!(
            pool.spawn(0, at, None),
            mercs_sim::effects::SpawnOutcome::Created(0)
        ));
        animation.update(&pool, &bound, 1000);
        assert_eq!(
            animation.clock().frame(7),
            Some(0),
            "rewound, counting from now"
        );
        animation.update(&pool, &bound, 1046);
        assert_eq!(
            animation.clock().frame(7),
            Some(1),
            "one period on, one frame on"
        );
        // The same instance is not rewound again by a later poll.
        animation.update(&pool, &bound, 1092);
        assert_eq!(animation.clock().frame(7), Some(2));
        // It plays once: three steps from frame 2 wrap to frame 1, below where
        // they started, so the set clears to 0 and stops. (Four steps would
        // have landed back on 2 and not cleared — the compare is against the
        // start, and that quirk is the original's.)
        animation.update(&pool, &bound, 1250);
        assert_eq!(animation.clock().frame(7), Some(0));
        assert_eq!(animation.clock().state(7).map(|s| s.mode), Some(0));
        animation.update(&pool, &bound, 2000);
        assert_eq!(animation.clock().frame(7), Some(0), "stopped");

        // A recycled slot is a new generation and is rewound again.
        pool.advance(
            10_000,
            &|_| 0.0,
            &mut mercs_sim::random::ClassicRandom::new(),
        );
        assert_eq!(pool.live_count(), 0);
        assert!(matches!(
            pool.spawn(0, at, None),
            mercs_sim::effects::SpawnOutcome::Created(0)
        ));
        animation.update(&pool, &bound, 3000);
        assert_eq!(
            animation.clock().state(7).map(|s| s.mode),
            Some(2),
            "re-moded"
        );
        animation.update(&pool, &bound, 3046);
        assert_eq!(animation.clock().frame(7), Some(1));
    }

    /// **A tag whose identifier is not its slot's plays on its authored
    /// state.** The spawner rewinds and re-modes the slot's `XPLO` identifier
    /// and nothing else (`0x10012538`, `0x10012550`); a tag naming a frame
    /// set of its own — 24 of the archive's 303 slot-and-tag pairs, three
    /// multi-tag models — keeps the mode and period the registry authored,
    /// advances on the per-update pass like every identifier, and is drawn
    /// with its own set's frame.
    #[test]
    fn a_tag_naming_its_own_frame_set_plays_it_on_its_authored_state() {
        use mercs_formats::image_registry::{
            FrameSet, ImageAppendRecord, ImageReferenceForm, RegistryIdState,
        };
        use mercs_sim::movement::Vector3;
        let frame = |image_id: i16| ImageAppendRecord {
            chunk_offset: 0,
            image_id,
            form: ImageReferenceForm::Direct,
            name: String::new(),
            name_unterminated: false,
        };
        let registry = RegistryAuthoring {
            frame_sets: vec![
                FrameSet {
                    index: 0,
                    frames: vec![frame(10), frame(11), frame(12), frame(13)],
                },
                FrameSet {
                    index: 1,
                    frames: vec![frame(20), frame(21), frame(22)],
                },
            ],
            ids: vec![
                RegistryIdState {
                    registry_id: 7,
                    frame_set: Some(0),
                    frame: 0,
                    period: 0,
                    mode: 0,
                    state: 0,
                },
                // The tag's own set: authored looping at its own period.
                RegistryIdState {
                    registry_id: 9,
                    frame_set: Some(1),
                    frame: 0,
                    period: 20,
                    mode: 1,
                    state: 0,
                },
            ],
            issues: Vec::new(),
        };
        let tag = SpriteTag {
            anchor: Vec3::new(0.0, 0.0, 0.0),
            marker: Vec3::new(0.0, -1.0, 0.0),
            registry_id: 9,
        };
        let bound = BoundEffects {
            faces: vec![Vec::new()],
            face_frames: vec![Vec::new()],
            sprites: vec![vec![BoundSprite {
                tag,
                frames: vec![Some(20), Some(21), Some(22)],
            }]],
            slots: vec![Some(0)],
            frame_sets: vec![Some(7)],
            radii: vec![0.0],
            spheres: vec![0.0],
            explosion_cards: vec![None],
        };
        let mut animation = EffectAnimation::new(&registry, &bound);
        // The precharge reaches the slot's identifier and not the tag's.
        assert_eq!(animation.clock().state(7).map(|s| s.mode), Some(2));
        assert_eq!(
            animation.clock().state(9).map(|s| (s.period, s.mode)),
            Some((20, 1)),
            "the tag's own set keeps its authored period and mode"
        );

        let mut pool = EffectPool::bind([0]);
        let at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        assert!(matches!(
            pool.spawn(0, at, None),
            mercs_sim::effects::SpawnOutcome::Created(0)
        ));
        animation.update(&pool, &bound, 1000);
        assert_eq!(animation.clock().frame(7), Some(0), "the slot's is rewound");
        assert_eq!(
            animation.clock().state(9).map(|s| s.mode),
            Some(1),
            "the tag's is not re-moded"
        );
        animation.update(&pool, &bound, 1046);
        assert_eq!(
            animation.clock().frame(7),
            Some(1),
            "the slot's, one period of 45"
        );
        assert_eq!(
            animation.clock().frame(9),
            Some(2),
            "the tag's, two of its own 20"
        );

        // And the sprite is drawn with the tag's set, not the slot's.
        let drawn = |animation: &EffectAnimation| {
            let (mut faces, mut sprites) = (Vec::new(), Vec::new());
            bound.push_instance(
                0,
                Vec3::new(0.0, 0.0, 0.0),
                Some(animation.clock()),
                &mut faces,
                &mut sprites,
            );
            sprites[0].image
        };
        assert_eq!(drawn(&animation), Some(22));
        animation.update(&pool, &bound, 1092);
        assert_eq!(
            animation.clock().frame(9),
            Some(1),
            "looping, four steps into three frames"
        );
        assert_eq!(drawn(&animation), Some(21));
        assert_eq!(animation.clock().frame(7), Some(2));
    }
}
