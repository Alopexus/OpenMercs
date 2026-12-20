//! The mission's own world, assembled from its closure.
//!
//! **Both halves of this existed and had never met.** `mercs_assets::scene`
//! assembles a resolved scene into instances whose vertices already carry the
//! placement matrix, and `crates/mercs-app/tests/integration/render_scene.rs` has rendered a
//! whole original world since Stage 4. The client, meanwhile, drew a checkerboard
//! reference plane and said so: "the terrain itself is not loaded here."
//!
//! This is the join. It lives beside [`crate::geometry`] and for the same reason —
//! `mercs-sim` may not decode an archive and `mercs-assets` may not know what a
//! renderer wants, so a conversion between them has exactly one legal home.
//!
//! # Which resources in a closure are the world
//!
//! **The block placement language decides, not a naming convention.** A BWD
//! resource speaks one of two chunk languages and they are provably disjoint: a
//! *world* uses `BLK\0`/`OBJ\0` block placement, and a *chassis* uses `REPR` model
//! states. So the rule is "every resource in the closure that opens a block and
//! places geometry", and a Mech cannot satisfy it.
//!
//! The archive's own structure agrees, which is the check. A scene includes a
//! `…wld…` resource that is a bare include list, and its children are the world:
//!
//! ```text
//! gra3scn1
//!   gra3plt1  ── tb0npal1, gra3map1, skydome
//!   gra3wld1  ── gra3are1, gra3are2
//!   gra3ens1  ── centurio, crab, flashman        (chassis, model-state language)
//! ```
//!
//! Selecting by language finds exactly the areas plus the skydome, and no chassis.
//! Nothing here reads the `wld` name, because a name is a convention and the
//! language is a format fact.
//!
//! # The frame, which is measured rather than argued, and is not fully settled
//!
//! **This is the part that can be silently wrong, and the argument for it was.**
//! A chassis part needs one more step after assembly —
//! [`chassis_model::to_world_axes`], a half-turn — so the obvious reading is that a
//! world does too. The measurement says otherwise, and the measurement wins.
//!
//! The simulation's frame is the **authored** one: `instantiate::marker_from_record`
//! reads `position_x` straight out of the record with no conversion, and every
//! spawn is derived from a marker. So the question is which transform takes an
//! assembled scene into that frame. Four candidates were measured against the one
//! thing that has an authored answer — how far each mission's own spawns sit above
//! the assembled ground:
//!
//! ```text
//!               bet3scn1        dou1scn1     gra3scn1      dom1scn1     lut4scn1
//! identity      5/5 @    600    1/5 @ 4734   4/6 @ 14387   1/8 @ 4734   12/12 @ 4077
//! negate X      5/5 @  5,640    3/5 @ 3615   4/6 @ 10601   1/8 @ 4734   12/12 @ 4077
//! negate Z      3/5 @  1,000    1/5 @ 4734   4/6 @ 17453   4/8 @ 3790   12/12 @ 4140
//! negate X,Z    3/5 @  3,000    1/5 @ 4734   4/6 @ 13685   1/8 @ 3956   12/12 @ 3956
//! ```
//!
//! **Only `bet3scn1` discriminates, and it is unambiguous there**: every spawn over
//! ground at a mean of 600 units — six metres, against a Mech eleven metres tall.
//! Nothing else in the table comes close to that fit. The other maps do not
//! disagree; they cannot answer, and the reason is the next section.
//!
//! So this applies **no transform**, and that choice is one line. The alternatives
//! are recorded above rather than described, because a later reading that wants to
//! change it should have to beat 600.
//!
//! **And one did, 2026-09-12, from the other side.** The table measures the
//! spawns against the ground, and only `bet3scn1` could answer because only it
//! has ground under its spawns either way. The training mission `tra1scn1`
//! answers a different question decisively: its sixteen markers stand a mean of
//! 176,000 units from the nearest placed body as authored and 11,000 with `Z`
//! mirrored, while `bet3scn1`, `bet1scn1`, `lut4scn1` and `dou1scn1` cannot
//! tell the two apart. The same measure over all 66 mission scenes: the
//! mirror wins 35, ties 21 and loses 10, its wins by two to fifteen times
//! and its losses narrow. The world was right and the **markers were raw**: the
//! scene converter negates `Z` in every vertex and conjugates every placement
//! transform to match, and a marker read straight from its record stood on the
//! mirror side. The markers, and every spawn and navigation point derived from
//! them, are now taken into the scene's frame at instantiation
//! (`mercs_assets::instantiate::marker_position`); this module still applies no
//! transform, and the owner's report that the training lance spawned on the
//! empty side of its map is the evidence that found it.
//!
//! # Why the other maps cannot answer, and what that means for standing on the world
//!
//! **Terrain coverage is not uniform and may not be terrain.** `gra3are1` is *two*
//! placements spanning 166 km, and `dou1are1` is 145 placements over a region whose
//! spawns have nothing beneath them at all. A map is a set of placed models, not a
//! lattice — `mercs_formats::bwd` says so directly: "no BWD chunk family carries a
//! lattice, an elevation array, or a cell record."
//!
//! **So [`ground_height_at`] is an instrument here, not yet a rule.** What holds a
//! Mech up is Stage 8's own open item and this does not answer it. What this does
//! answer is what a mission's world *is* and where its triangles go.

use std::collections::HashMap;

use mercs_assets::face_images::{self, Unbound};
use mercs_assets::mesh::{self, MeshVertex};
use mercs_assets::mission_runtime::{Closure, PlacedStatic};
use mercs_assets::scene;
use mercs_formats::image_registry::RegistryAuthoring;
use mercs_formats::{poly, prj_directory};
use mercs_render::math::Vec3;
use mercs_render::raster::{Face, MAX_FACE_CORNERS, Triangle};
use mercs_render::texture::Texture;
use mercs_sim::mission_runtime::{
    FormFrames, MissionRuntime, SceneryStatic, StaticSubtree, WreckPiece, WreckThrow,
};
use mercs_sim::movement::Vector3;
use mercs_sim::path_motion::{
    self, MovingCollider, MovingPlacement, MovingStatic, PathMotion, Rigid,
};
use mercs_sim::projectiles::{PolygonRange, Target};
use mercs_sim::sensors::ContactFlags;
use mercs_sim::support::{SupportBox, SupportSurface};

use crate::world_repairs::AssembleOptions;

/// The basis the mesh builder converts a `POLY` resource into.
///
/// The same one `chassis_model` asks for, so a world and the Mechs standing in it
/// are converted once and identically. What differs is what happens *after*: a
/// chassis part takes a further half-turn and a world does not. See the module
/// note for the measurement behind that.
///
/// **Re-exported rather than restated.** The mission assembler places static
/// contacts in this same frame, so the value has to be one value: a building drawn
/// here and stood next to there, converted twice, is a fault invisible from either
/// side.
pub use mercs_assets::scene::SCENE_BASIS;

/// One world resource's contribution, kept for reporting rather than for drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldResource {
    pub name: String,
    /// Placements that named geometry.
    pub placed: usize,
    /// Instances that resolved to triangles.
    pub instances: usize,
    pub triangles: usize,
    /// **The acceptance criterion.** A placed identifier that resolves to nothing
    /// is a hole in the world, and Stage 4's gate is that this is zero.
    pub unresolved_geometry: usize,
    /// Whether this resource is the backdrop rather than the ground.
    pub backdrop: bool,
}

/// A mission's world, in the shape the renderer and the simulation both want.
#[derive(Debug, Clone, Default)]
pub struct MissionWorld {
    /// Everything a player can run into, in simulation world axes.
    pub triangles: Vec<Triangle>,
    /// The backdrop, kept apart because it is scenery in the literal sense: it has
    /// no surface to stand on and nothing should collide with it.
    pub backdrop: Vec<Triangle>,
    /// The same geometry as [`MissionWorld::triangles`], un-fanned and bound to
    /// images, for the textured draw.
    ///
    /// **Both are kept rather than one derived from the other.** The triangle
    /// list is what the support surface, the projectile targets and the flat
    /// draw consume, and it is a different shape from a submitted face; the face
    /// list exists because the per-polygon V rebasing is a property of the run
    /// and cannot be recovered once a face has been fanned. See
    /// [`mercs_assets::mesh::MeshFace`].
    pub faces: Vec<Face>,
    /// The backdrop's faces, apart for the same reason its triangles are.
    pub backdrop_faces: Vec<Face>,
    /// Textured backdrop faces rejected at image lookup, in authored order.
    /// Each entry is a biased registry channel and its binding failure. They
    /// draw nothing in both renderers, exposing other layers/the mission fill.
    pub backdrop_unbound: Vec<(u16, Unbound)>,
    /// **Those rejected faces, kept aside and drawn by nothing**, each with
    /// the place in [`MissionWorld::backdrop_faces`] it would have taken
    /// (the place of the first drawn face after it). A night lent to a scene
    /// whose registry leaves a channel of the dome unbound draws them with
    /// the night's images (`crate::environment::lend_night_dome`: rog1's
    /// dome binds no moon, mcc2's does).
    pub backdrop_omitted: Vec<(usize, Face)>,
    /// Where the backdrop's own node stands, in the same frame as its
    /// vertices.
    ///
    /// **The frame moves that node to the camera every frame**, which is what
    /// makes this worth keeping: `0x10055758` sets the backdrop object's root
    /// node translation to the view block's `x` and `z` with `y` held at zero,
    /// and recomputes its subtree. So a drawn backdrop's offset from here is
    /// the camera's horizontal position, not the authored one. See
    /// `docs/formats/poly.md`, *The backdrop is re-centred on the camera*.
    pub backdrop_origin: [f32; 3],
    /// Every image the world's faces reach, indexed by [`Face::image`].
    pub images: Vec<Texture>,
    /// **Copies of an image a client gave some faces of their own**, as
    /// `(copy, source)` places in [`MissionWorld::images`]: the same texels,
    /// so they draw as the source wherever an image is drawn as it is; empty
    /// as assembled. The Enhanced client gives a sheet laid over the ground
    /// as a marking (buz1's runway) its own image's remade texture this way,
    /// where the ground round it takes a slope pair's (wave 5, W13).
    pub image_aliases: Vec<(usize, usize)>,
    /// **A copy's albedo tint**, as `(copy, tint)`: a copy of
    /// [`MissionWorld::image_aliases`] whose remade material's albedo is
    /// multiplied by `tint` (linear, each in `[0, 1]`); empty as assembled.
    /// The Enhanced client gives a remade structure's material that carries
    /// a tint its own copy this way (world-remake-13, lane decksnow4: the iva
    /// bridge's deck snow dulled to the road's).
    pub image_tints: Vec<(usize, [f32; 3])>,
    /// The mission's resolved image registry, kept so that geometry placed *in*
    /// this world can bind into the same [`MissionWorld::images`].
    ///
    /// **A face names a registry identifier, and the registry is authored by
    /// the `BWD` chunks of whatever was loaded** — so what a Mech's face draws
    /// depends on the mission it is standing in, not on the chassis alone.
    /// Resolving a second registry for the actors would be a different question
    /// with a different answer, and would duplicate every image besides. See
    /// [`bind_face`].
    pub bindings: face_images::ImageBindings,
    /// Maps a slot in [`MissionWorld::bindings`] to one in
    /// [`MissionWorld::images`], for the bindings that decoded.
    pub image_index: Vec<Option<usize>>,
    /// The authored registry the bindings were resolved from, kept so a
    /// runtime clock can be started over it — see
    /// `mercs_formats::image_registry::RegistryClock`.
    pub registry: RegistryAuthoring,
    /// Why faces resolved to no image, counted by reason.
    ///
    /// Reported rather than hidden because the reasons mean very different
    /// things — an untextured class is authored, an unbound registry identifier
    /// is a hole — and a run where everything lands in one arm is a wiring fault
    /// rather than an authoring one.
    pub unbound_faces: Vec<(Unbound, usize)>,
    /// The world faces left out because the original submits nothing for
    /// them, and the placements drawn at their vehicle's frame
    /// ([`crate::world_repairs`]).
    pub omitted_images: Vec<crate::world_repairs::OmittedImage>,
    pub realigned: Vec<crate::world_repairs::Realigned>,
    /// The road built at its corrected scale and the wreck parts gathered
    /// in ([`crate::world_repairs::RESCALES`], [`crate::world_repairs::PART_MOVES`]).
    pub repaired: Vec<crate::world_repairs::Repaired>,
    /// The identifiers bound as the 8-bit build's libraries bind them, where
    /// this closure leaves them unbound, and their frames
    /// ([`crate::restored_images`]); already in [`MissionWorld::registry`].
    pub restored: crate::restored_images::Restored,
    /// The face tasks (`TSK\0` type 1) bound to the faces they rewrite
    /// ([`crate::face_tasks`], G8).
    pub face_tasks: crate::face_tasks::FaceTasks,
    /// The class 2 faces drawn, with their words ([`crate::class2_faces`],
    /// V12): the rotor discs, the radar, the force fields, the panels and
    /// the moon, which the client animates.
    pub class2: crate::class2_faces::Class2Faces,
    /// The class 0 and class 1 faces drawn, with their words
    /// ([`crate::palette_faces`], E6), which the client colours from the
    /// mission's palette.
    pub palette_faces: crate::palette_faces::PaletteFaces,
    /// What the city towers' crown bands were given
    /// ([`crate::tower_crowns`], W9).
    pub crowns: crate::tower_crowns::Report,
    /// **Each image's `CEL` name**, upper-cased, by [`MissionWorld::images`]'s
    /// index, where its binding names one in the archive's image group: the
    /// city slab's `STREET00`, `STREET01` and `SIDEWAL0` among them, which
    /// the roof tiers' layout 4 keeps its roofs over
    /// ([`crate::roof_tiers::slab`], ADR 0180). Empty unless assembled.
    pub image_names: Vec<Option<String>>,
    /// The placements lowered onto the ground
    /// ([`crate::world_repairs::SETTLEMENTS`], W10).
    pub settled: Vec<crate::world_repairs::Settled>,
    /// **The terrain sheets set down onto their floor** (`RULE` 108,
    /// [`crate::sheet_floats`]): each sheet the rule lowered and by how
    /// much, for the load log and for whatever resolves the closure again
    /// ([`crate::sheet_floats::replayed`]). Empty under
    /// [`crate::sheet_floats::SheetFloats::Authored`], the default.
    pub set_down: Vec<crate::sheet_floats::SetDown>,
    /// Every placement whose origin [`Self::set_down`] moved (a sheet's
    /// own, and anything placed in a sheet's space), for the statics'
    /// positions ([`Self::install`]).
    pub set_down_moved: Vec<crate::world_repairs::Settled>,
    /// What lowering `buz1scn1`'s mesa and drawing its top as one surface
    /// did ([`crate::buz1_mesa`], W12).
    pub buz1_mesa: crate::buz1_mesa::Applied,
    /// What drawing a model laid over another copy of itself as one
    /// surface did ([`crate::coincident_faces`]).
    pub coincident: crate::coincident_faces::Applied,
    pub resources: Vec<WorldResource>,
    /// The bounding sphere of each placed instance, keyed by the resource that
    /// placed it and the placement's **authored** instance key.
    ///
    /// That pair is what a `GT\0\0` record names, so this is the join between a
    /// static contact and the body it stands in. See
    /// [`mercs_assets::mission_runtime::PlacedStatic`].
    ///
    /// The sphere is the node's own, `+0x34..+0x3C` and `+0x40`, which
    /// `0x10003C5E` returns: the identification range's extent, and the
    /// target pane's camera target and size for a static.
    pub bodies: HashMap<(String, i16), BodySphere>,
    /// What an actor can stand on, which is **not** the geometry above.
    ///
    /// The support query dispatches on node kind and keeps candidates from kinds
    /// `0` and `5` only, so most of a world is scenery an actor walks through the
    /// base of while standing on the flat plane. Building this from `triangles`
    /// instead would put a roof under everything that has a roof. See
    /// [`mercs_sim::support`] for the rule and for what it does not reproduce.
    pub support: SupportSurface,
    /// The world as things a shot stops on, in the shape the projectile pool
    /// tests: an axis-aligned box gated by a bounding sphere.
    ///
    /// **Everything drawn except the backdrop**, because the original's broad
    /// phase never runs and its collider walks every object in the world. This is
    /// a different set from [`MissionWorld::support`] and deliberately so: what
    /// stops a shot and what holds a Mech up are two questions, and the archive
    /// answers them with two different subsets.
    pub scenery: Vec<Target>,
    /// The world-space polygons a kind-`5` entry in `scenery` indexes.
    pub scenery_polygons: Vec<[Vector3; 3]>,
    /// The placement each piece of `scenery` came from, parallel to it: the
    /// resource name, upper-cased, and the **authored** instance key — the
    /// pair a `GT\0\0` record names, so a collider can be joined to the
    /// static contact that gives it hit points. See [`MissionWorld::install`].
    pub scenery_keys: Vec<(String, i16)>,
    /// Each piece of `scenery`'s collision category, `OBJ +0x34 & 0xF0`,
    /// parallel to it; the damage path reads it off the node.
    pub scenery_categories: Vec<u8>,
    /// **The pieces of `scenery` that are turned boxes measured in their
    /// own frame** (ADR 0203, [`crate::turned_boxes`]), in order: a box of
    /// kind 0 or 1 whose collider is its own box's faces. Empty under
    /// `TurnedBoxes::World`, the default and both builds' box.
    pub turned_boxes: Vec<usize>,
    /// **The pieces of `scenery` that are slender boxes drawn as they are**
    /// (`RULE` 113, [`crate::slender_boxes`]), in order: a standing box of
    /// kind 0 or 1 whose closed mesh's hull fills little of its box, and
    /// one such a box carries alone (`slender_boxes::carried`, the dish's
    /// mount), whose collider is its own triangles. Empty under
    /// `SlenderBoxes::Boxed`, the
    /// default and both builds' box.
    pub slender_boxes: Vec<usize>,
    /// **The pieces of `scenery` that are sealed boxes drawn as they are**
    /// (`RULE` 120, [`crate::sealed_boxes`]), in order: a standing box of
    /// kind 0 or 1 whose every drawn shell is sealed and whose box holds a
    /// wide floor with nothing drawn over it (the DropShips), whose collider
    /// is its own triangles, each shell wound out. A piece `RULE` 113 takes
    /// is not here. Empty under `SealedBoxes::Boxed`, the default and both
    /// builds' box.
    pub sealed_boxes: Vec<usize>,
    /// **The pieces of `scenery` that are boxes with an opening in the air
    /// drawn as they are** (`RULE` 123, [`crate::open_boxes`]), in order: a
    /// standing box of kind 0 or 1 with a shell that is not sealed, whose box
    /// holds a wide floor with nothing drawn over it and no face that holds a
    /// Mech up low or thin over that floor, whose collider is its own
    /// triangles, each of an open shell both ways. Empty under
    /// `OpenBoxes::Boxed`, the default and both builds' box.
    pub open_boxes: Vec<usize>,
    /// The run of [`MissionWorld::faces`] each placement drew, by the same
    /// pair, for a client that stops drawing a destroyed object and draws its
    /// destroyed form instead. Backdrop placements are not here.
    pub placement_faces: HashMap<(String, i16), std::ops::Range<usize>>,
    /// Which placement each placement hangs off, by the same pair.
    ///
    /// **Hiding a node hides everything hanging off it**, and this is what a
    /// client needs to reproduce that. `0x1005F52B` walks every node once a
    /// frame and sets the hidden bit on any node whose parent carries it, so a
    /// reader that hides one node alone leaves its children standing in mid-air.
    ///
    /// That is not an edge case: it is how a destroyed form is authored. A
    /// building's `GT\0\0` names a tiny stub as its second placement, the loader
    /// hides that stub at load (`0x1005F27B`), and the wreck model hangs off the
    /// stub — so the wreck goes away with it and comes back when the building
    /// dies. Every one of the archive's 710 `SC`-named wrecks is parented this
    /// way. See `docs/formats/bwd-contact-records.md`.
    pub placement_parents: HashMap<(String, i16), i16>,
    /// Where each placement in [`MissionWorld::placement_faces`] stands: the
    /// world-space point its block matrix carries the model origin to. **The
    /// point the original registers the placement's node into the spatial
    /// grid by** (`0x10048B2E` reads it off the node's matrix through
    /// `0x1005A74F` and `0x10048AA0` cells it), so a client that draws only
    /// the cells the original gathers has the same cell for each object.
    pub placement_origins: HashMap<(String, i16), [f32; 3]>,
    /// Each placement's collision category, `OBJ +0x34 & 0xF0`, by the same
    /// pair. The frame draws category `0x90` — the far scenery — through a
    /// tree pass with no far distance, and everything else through the grid
    /// pass; see `docs/reverse-engineering/frame-draw-reach.md`.
    pub placement_categories: HashMap<(String, i16), u8>,
    /// **A wreck's parts**, by the wreck's placement pair, in block order:
    /// each part's run of [`MissionWorld::faces`], the point it hangs from,
    /// its reach, and its category. The loader makes each part of a wreck
    /// model its own node, so the removal can throw the wreck apart; see
    /// [`MissionWorld::install`] and `docs/behavior/effect-records.md`, *The
    /// removal*. Empty for every placement that is not a wreck.
    pub wreck_parts: HashMap<(String, i16), std::ops::Range<usize>>,
    /// Every wreck part, flat; [`MissionWorld::wreck_parts`] ranges over it,
    /// and a thrown piece's id is its index here.
    pub wreck_part_list: Vec<WreckPart>,
    /// Each placement's baked frame, by the same pair: the rotation and
    /// translation its geometry was baked with, less the build scale. The
    /// reveal carries a destroyed form from its own frame onto the standing
    /// object's; see `MissionRuntime::form_carry`.
    pub placement_frames: HashMap<(String, i16), Rigid>,
    /// **The placements path tasks move**, in closure and chunk order. The
    /// faces of each are its subtree's in [`MissionWorld::placement_faces`];
    /// [`MissionWorld::install`] hands the rest to the runtime. See
    /// `docs/formats/bwd-path-tasks.md`.
    pub path_tasks: Vec<WorldPathTask>,
    /// **Every placement that is a craft's shadow laid on the floor**
    /// ([`crate::world_repairs::GROUNDED_SHEETS`], `RULE` 109), by the pair
    /// [`MissionWorld::placement_faces`] is keyed by, moving or standing:
    /// what a client that casts real shadows leaves undrawn, and what a
    /// lifted carrier leaves at its authored height. Backdrop placements
    /// are not here.
    pub grounded_sheets: Vec<(String, i16)>,
    /// **Every placed body lying level on the floor** (lane wr3-dress,
    /// 2026-12-06), by the key [`MissionWorld::bodies`] takes: its triangles
    /// in plan (`x`, `z`), for a body whose every vertex is within
    /// [`LEVEL_SPREAD`] of one height, that height within
    /// [`crate::relief_masks::FLOOR_BAND`] of the floor. `tra1scn1`'s and
    /// `tra2scn1`'s road (`TL1ROADI`, laid 1.15 m up by
    /// [`crate::world_repairs::RESCALES`]), a strip 3.7 km long whose sphere
    /// is 1.86 km round it. Read by the training maps' dressing alone, which
    /// masks such a body by its own triangles, as a road, not by its sphere.
    pub level_bodies: HashMap<(String, i16), Vec<[[f32; 2]; 3]>>,
}

/// One part of a wreck, as the world baked it. See
/// [`MissionWorld::wreck_parts`].
#[derive(Debug, Clone, PartialEq)]
pub struct WreckPart {
    /// Its faces in [`MissionWorld::faces`].
    pub faces: std::ops::Range<usize>,
    /// Its node's origin in the world: the part's linkage vertex, placed.
    pub pivot: [f32; 3],
    /// Half its box's diagonal, the reach a thrown part lands and is struck
    /// by, as a chassis part's is taken.
    pub radius: f32,
    /// The collision category its node carries: the placement's own for the
    /// first part, and `0x50` for every later one, which the loader writes
    /// (`0x100745B7`).
    pub category: u8,
}

/// One placement a path task moves, as the world baked it.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldPathTask {
    /// The resource, upper-cased, and the placement's authored key: the pair
    /// [`MissionWorld::placement_faces`] is keyed by.
    pub resource: String,
    pub key: i16,
    /// The authored keys of the placement and everything hanging off it.
    pub subtree: Vec<i16>,
    pub points: Vec<path_motion::PathPoint>,
    pub mode: path_motion::PathMode,
    pub rotate: bool,
    /// The space the placement sits in, and its world matrix as baked.
    pub space: Rigid,
    pub load: Rigid,
    /// The colliders built from the subtree, with their baked geometry.
    pub colliders: Vec<MovingCollider>,
}

impl MissionWorld {
    /// **A path task's drawn corners, as baked** (`RULE` 121's base,
    /// `mercs_sim::path_ground::base_ring`): every corner of the faces its
    /// placement and what hangs off it drew, less a craft's shadow sheet
    /// ([`Self::grounded_sheets`]) and a destroyed form (a static's
    /// `destroyed_placement_key` and what hangs off it: hidden until the
    /// static dies), merged on a 10 cm grid.
    #[allow(clippy::cast_possible_truncation)]
    fn path_task_body(&self, task: &WorldPathTask, statics: &[PlacedStatic]) -> Vec<[f64; 3]> {
        let forms: Vec<i16> = statics
            .iter()
            .filter(|s| s.resource == task.resource && s.destroyed_placement_key >= 0)
            .map(|s| s.destroyed_placement_key)
            .collect();
        let in_form = |mut key: i16| {
            for _ in 0..=self.placement_parents.len() {
                if forms.contains(&key) {
                    return true;
                }
                let Some(parent) = self.placement_parents.get(&(task.resource.clone(), key)) else {
                    return false;
                };
                key = *parent;
            }
            false
        };
        let mut seen = std::collections::BTreeSet::new();
        let mut body = Vec::new();
        for key in &task.subtree {
            let pair = (task.resource.clone(), *key);
            if self.grounded_sheets.contains(&pair) || in_form(*key) {
                continue;
            }
            let Some(range) = self.placement_faces.get(&pair) else {
                continue;
            };
            for face in self.faces.get(range.clone()).unwrap_or_default() {
                for corner in face.positions.iter().take(face.corners) {
                    let point = [corner.x, corner.y, corner.z].map(f64::from);
                    if seen.insert(point.map(|v| (v / 10.0).round() as i64)) {
                        body.push(point);
                    }
                }
            }
        }
        body
    }

    /// **Each path task as the simulation moves it** ([`Self::install`]'s
    /// own, `runtime.path_tasks`), its motion started at `tick`. With no
    /// statics (`&[]`) what the simulation reads to place and ground a task,
    /// its points, space and colliders ([`mercs_sim::path_ground::drives`],
    /// [`MovingPlacement::placed_point`]), is the same: what relief recipe
    /// 12 lays a driving route's corridor by
    /// (`crate::relief_masks::mask_inputs_under`).
    #[must_use]
    pub fn path_placements(&self, statics: &[PlacedStatic], tick: i32) -> Vec<MovingPlacement> {
        let by_key: HashMap<(&str, i16), &PlacedStatic> = statics
            .iter()
            .map(|placed| ((placed.resource.as_str(), placed.placement_key), placed))
            .collect();
        self.path_tasks
            .iter()
            .map(|task| {
                let placed = |key: i16| by_key.get(&(task.resource.as_str(), key));
                MovingPlacement {
                    motion: PathMotion::new(task.points.clone(), task.mode, task.rotate, tick),
                    space: task.space,
                    load_inverse: task.load.orthogonal_inverse(),
                    carried: Rigid::IDENTITY,
                    unposed: false,
                    colliders: task.colliders.clone(),
                    statics: task
                        .subtree
                        .iter()
                        .filter_map(|key| {
                            let placed = placed(*key)?;
                            let origin =
                                self.placement_origins.get(&(task.resource.clone(), *key))?;
                            Some(MovingStatic {
                                handle: placed.handle,
                                origin: origin.map(f64::from),
                            })
                        })
                        .collect(),
                    hidden_by: placed(task.key).map(|p| p.handle).into_iter().collect(),
                    releases_rising: crate::spa2_cages::releases_rising(&task.resource, task.key),
                    leaves_at_cruise: crate::spa2_cages::leaves_at_cruise(&task.resource, task.key),
                    spa2_repairs: mercs_sim::spa2_repairs::Spa2Repairs::Corrected,
                    clearance: None,
                    holds_clearance: false,
                    rest: None,
                    touchdown: mercs_sim::path_ground::Touchdown::Unasked,
                    body: std::sync::Arc::new(self.path_task_body(task, statics)),
                    lift: 0.0,
                }
            })
            .collect()
    }

    /// Put this world under a runtime: what holds a Mech up, what stops a
    /// shot, and **which static object stands behind each piece of scenery**,
    /// joined by the pair its `GT\0\0` record names. One place, because the
    /// client, the soak and the archive-backed tests each used to copy the
    /// first two and none could make the third.
    pub fn install(&self, runtime: &mut MissionRuntime, statics: &[PlacedStatic]) {
        runtime.support = self.support.clone();
        runtime.scenery = self.scenery.clone();
        runtime.scenery_polygons = self.scenery_polygons.clone();
        // The pieces drawn open (`RULE` 123, 131), which Classic's AI probes
        // as their old box (`RULE` 132, `mercs_sim::open_probe`).
        runtime.open_pieces = self.open_boxes.clone();
        runtime.open_pieces.sort_unstable();
        runtime.scenery_removed.clear();
        let by_key: HashMap<(&str, i16), &PlacedStatic> = statics
            .iter()
            .map(|placed| ((placed.resource.as_str(), placed.placement_key), placed))
            .collect();
        runtime.path_tasks = self.path_placements(statics, runtime.tick);
        // **A settled static stands where its placement was built**
        // (`world_repairs::SETTLEMENTS`, W10): its contact was placed from
        // the authored closure, before the world lowered it.
        for settled in self
            .settled
            .iter()
            .chain(&self.buz1_mesa.moved)
            .chain(&self.set_down_moved)
        {
            let key = (settled.resource.clone(), settled.key);
            if let (Some(placed), Some(origin)) = (
                by_key.get(&(settled.resource.as_str(), settled.key)),
                self.placement_origins.get(&key),
            ) {
                let [x, y, z] = *origin;
                runtime
                    .world
                    .set_position(placed.handle, Vector3 { x, y, z });
            }
        }
        runtime.wreck_throws = self.wreck_throws(runtime, statics);
        runtime.form_carries.clear();
        runtime.form_frames = statics
            .iter()
            .filter(|placed| placed.destroyed_placement_key >= 0)
            .filter_map(|placed| {
                let frame = |key: i16| {
                    self.placement_frames
                        .get(&(placed.resource.clone(), key))
                        .copied()
                };
                Some(FormFrames {
                    standing: placed.handle,
                    standing_frame: frame(placed.placement_key)?,
                    form_frame: frame(placed.destroyed_placement_key)?,
                })
            })
            .collect();
        runtime.scenery_statics = self
            .scenery_keys
            .iter()
            .zip(&self.scenery_categories)
            .map(|((resource, key), category)| {
                by_key
                    .get(&(resource.as_str(), *key))
                    .map(|placed| SceneryStatic {
                        handle: placed.handle,
                        category: *category,
                    })
            })
            .collect();
        runtime.static_subtrees = statics
            .iter()
            .map(|root| {
                let descends = |resource: &str, mut key: i16| {
                    if resource != root.resource {
                        return false;
                    }
                    // The resolver normally makes an acyclic parent-before-child
                    // graph; bound the walk for hand-built diagnostic worlds too.
                    for _ in 0..=self.placement_parents.len() {
                        if key == root.placement_key {
                            return true;
                        }
                        let Some(parent) = self.placement_parents.get(&(resource.to_owned(), key))
                        else {
                            return false;
                        };
                        key = *parent;
                    }
                    false
                };
                StaticSubtree {
                    handle: root.handle,
                    children: statics
                        .iter()
                        .filter(|child| {
                            child.resource == root.resource
                                && self
                                    .placement_parents
                                    .get(&(child.resource.clone(), child.placement_key))
                                    == Some(&root.placement_key)
                        })
                        .map(|child| child.handle)
                        .collect(),
                    colliders: self
                        .scenery_keys
                        .iter()
                        .enumerate()
                        .filter(|(_, (resource, key))| descends(resource, *key))
                        .map(|(index, _)| index)
                        .collect(),
                }
            })
            .collect();
        // **`buz1scn1`'s markers, actors and class 2 craft lowered with its
        // top** (`buz1_mesa`, W12).
        if self.buz1_mesa.lowered {
            crate::buz1_mesa::lower_runtime(runtime);
        }
    }

    /// **The wreck each standing object's removal throws apart**: the
    /// placement hanging off its destroyed form's stub whose own `GT\0\0`
    /// slot carries `0x8000` (`0x1005F656`–`0x1005F687`), taken apart into
    /// the parts [`MissionWorld::wreck_parts`] measured. See
    /// [`mercs_sim::mission_runtime::WreckThrow`].
    fn wreck_throws(&self, runtime: &MissionRuntime, statics: &[PlacedStatic]) -> Vec<WreckThrow> {
        let by_key: HashMap<(&str, i16), &PlacedStatic> = statics
            .iter()
            .map(|placed| ((placed.resource.as_str(), placed.placement_key), placed))
            .collect();
        let mut throws = Vec::new();
        for standing in statics {
            if standing.destroyed_placement_key < 0 {
                continue;
            }
            let mut children: Vec<i16> = self
                .placement_parents
                .iter()
                .filter(|((resource, _), parent)| {
                    *resource == standing.resource && **parent == standing.destroyed_placement_key
                })
                .map(|((_, child), _)| *child)
                .collect();
            children.sort_unstable();
            for child in children {
                let Some(wreck) = by_key.get(&(standing.resource.as_str(), child)) else {
                    continue;
                };
                let thrown = runtime
                    .world
                    .flags(wreck.handle)
                    .is_some_and(|flags| flags.contains(ContactFlags::STATIC_WORLD_BIT));
                let Some(parts) = self.wreck_parts.get(&(standing.resource.clone(), child)) else {
                    continue;
                };
                if !thrown {
                    continue;
                }
                throws.push(WreckThrow {
                    standing: standing.handle,
                    wreck: wreck.handle,
                    pieces: parts
                        .clone()
                        .map(|id| {
                            let part = &self.wreck_part_list[id];
                            WreckPiece {
                                id,
                                pivot: Vector3 {
                                    x: part.pivot[0],
                                    y: part.pivot[1],
                                    z: part.pivot[2],
                                },
                                radius: part.radius,
                                flies: part.category != 0x70,
                            }
                        })
                        .collect(),
                });
            }
        }
        throws
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty() && self.backdrop.is_empty()
    }

    /// Placed geometry identifiers that resolved to nothing, across every resource.
    #[must_use]
    pub fn unresolved_geometry(&self) -> usize {
        self.resources.iter().map(|r| r.unresolved_geometry).sum()
    }

    /// The height of the world's **drawn** surface under a point, if there is one.
    ///
    /// **An instrument, and not the rule.** What holds a Mech up is
    /// [`MissionWorld::support`], which keeps candidates from node kinds `0` and
    /// `5` and answers with the ground plane everywhere else. This asks a
    /// different question — "is there any drawn geometry under here" — and the two
    /// disagree by design, because most of a world is scenery an actor walks
    /// through the base of.
    ///
    /// It is kept because the disagreement is worth being able to see: the
    /// coverage figures this project published before the support query landed
    /// were measured with it, and a column that cannot be recomputed is a column
    /// that cannot be compared.
    ///
    /// A downward ray from well above the point, against the solid triangles only —
    /// the backdrop is excluded because a dome that reaches the ground would
    /// otherwise answer for every point outside the map. **Returns the highest
    /// surface below `above`**, not the first one hit.
    #[must_use]
    pub fn ground_height_at(&self, x: f32, z: f32, above: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for triangle in &self.triangles {
            let Some(y) = triangle_height_at(triangle, x, z) else {
                continue;
            };
            if y > above {
                continue;
            }
            if best.is_none_or(|b| y > b) {
                best = Some(y);
            }
        }
        best
    }
}

/// **The category the load-time scan takes out of the world**, `OBJ +0x34 &
/// 0xF0`. The scan `0x1001BD1E` walks every descriptor in the world list, and
/// one of category `0x70` it hides (`0x10049335`, the hidden bit `0x1000`) and
/// unlinks from the list (`0x100492B6`, `0x800`); the tree show `0x1005ABC7`
/// skips such a node, so nothing draws it again. `docs/behavior/cockpit.md`
/// names the arm, *the throwables*.
///
/// Ten placements in the archive carry it with faces. Nine are `browscr1`, the
/// anchor every `*scri` resource places on `sol1`–`sol4` and `wol1`–`wol5`:
/// 21 small triangles 50 m up, which this project drew and the owner saw
/// floating in `wol1scn1`'s sky (2026-09-24). In the original the anchor's
/// extent sets the tile its ambient emitters follow the player by (the
/// `SCRG` chunk, `0x1005A040`), which is not built here. The tenth is
/// `rec1are4`'s `runlt`.
pub const HIDDEN_AT_LOAD: u8 = 0x70;

fn hidden_at_load(flags: u32) -> bool {
    flags & 0xF0 == u32::from(HIDDEN_AT_LOAD)
}

/// The category the loader gives every part of a model after the first
/// (`0x100745B7`), which is the thrown-part category.
pub const THROWN_PART_CATEGORY: u8 = 0x50;

/// Half the diagonal of the box around a run of faces.
fn reach_of(faces: &[Face], run: std::ops::Range<usize>) -> f32 {
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for face in &faces[run] {
        for corner in &face.positions[..face.corners] {
            for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                low[axis] = low[axis].min(value);
                high[axis] = high[axis].max(value);
            }
        }
    }
    if low[0] > high[0] {
        return 0.0;
    }
    let half = [
        (high[0] - low[0]) * 0.5,
        (high[1] - low[1]) * 0.5,
        (high[2] - low[2]) * 0.5,
    ];
    (half[0] * half[0] + half[1] * half[1] + half[2] * half[2]).sqrt()
}

/// Node kinds the support query takes a box top from.
///
/// **Kind `0` is recovered. Kind `1` is a deliberate divergence, and this is the
/// note that says so.**
///
/// The recovered dispatch is small: kind `5` descends a per-polygon hierarchy and
/// kind `0` gives the top of the node's box, and on that reading *every other
/// kind contributes nothing at all* — including kind `4`, which no record authors
/// and which 13,692 of the archive's 18,903 placements reach through the loader's
/// clamp. See `docs/reverse-engineering/scene-graph.md`.
///
/// **Kind 1 is added anyway, on the project owner's decision**, because on that
/// reading a Mech that jumps onto a building is held up by the collider and
/// cannot walk: the roof is not a surface, so the support under it is the terrain
/// far below, so the contact is classified as a wall rather than as ground, so
/// the supported flag is never set and the ground drive is gated off. The owner
/// reports that the original does allow it and holds that it should work either
/// way. That is a design call recorded as one, not a recovered rule.
///
/// **The archive agrees about what kind 1 is**, which is why this is the kind
/// added and not another. `tests/integration/support_kinds.rs` measures every scene closure:
/// 96% of kind 1's tall instances carry a horizontal face on top — the cleanest
/// flat-top signature in the archive, against 83% for kind `0`, which already is
/// a support surface. `bet3scn1` is a kind-1 city, 137 instances against kind
/// `0`'s 10.
///
/// **Kind 7 is deliberately not added**, though `scene-graph.md` pairs it with
/// kind 1 as the two authored kinds that contribute no support. Its signature is
/// nothing like kind 1's — only 40% of its tall instances are flat-topped — and
/// kinds 2 and 7 are *face sets* rather than boxes, at least one of which is
/// hollow. An axis-aligned box top over a hollow face set would be a floor in
/// mid-air.
///
/// The interior-ceiling worry that keeps this set small does not reach here: it
/// is about building support from the **drawn triangles**, where a roof would
/// become a surface under everything that has one. A support *box* is a single
/// top over the footprint, which is the treatment kind `0` already gets, and a
/// tall building's top sits outside [`mercs_sim::support::SUPPORT_BAND`] from
/// anyone standing on the ground beneath it.
const SUPPORT_BOX_KINDS: [i16; 2] = [0, 1];
const SUPPORT_POLYGON_KIND: i16 = 5;

/// Node kinds a shot stops on **as an axis-aligned box**.
///
/// **The node kind is the collider type.** Two specifications had this between
/// them and neither said so: `docs/reverse-engineering/scene-graph.md` names
/// `+0x24` as the node kind, and `docs/behavior/weapons-and-projectiles.md` calls
/// the same offset the "collider type" and tabulates the dispatch it drives. They
/// are one field, and the table reads:
///
/// ```text
/// kind 0, 1   the slab test against the object's box      1,892 placements
/// kind 2, 7   a walk over the object's own parts          1,022
/// kind 4      a stub that returns zero, always           13,692
/// kind 5      a descent over the object's polygons        2,297
/// kind 3, 6   no test at all                                  0
/// ```
///
/// **Kind 4 is the one that matters most.** No record authors it and 13,692 of
/// the archive's 18,903 placements reach it through the loader's clamp, so
/// **seventy-two per cent of everything placed in the world is not collidable at
/// all** and a shot passes straight through it. A reader who assumed "every
/// object" — which is true of the *candidate list*, since the broad phase never
/// runs — and stopped there gets a world where every shot dies in the tick it is
/// fired, because a Mech stands inside the bounding box of the ground it is
/// standing on.
///
/// Kinds 2, 5 and 7 are **not implemented**, which is 3,319 placements a shot
/// currently passes through that should stop it — terrain among them. Their tests
/// are at `0x1001855C` and `0x100183D6`; each walks a sub-structure this project
/// does not carry, and inventing one would be worse than a gap that is written
/// down.
const COLLIDABLE_BOX_KINDS: [i16; 2] = [0, 1];

/// Node kinds whose collider is the object's **own faces**, not its box.
///
/// Both share `0x1001855C` in the collider dispatch, which walks a parts block
/// hanging off the node and tests each face as a back-face-culled plane. This
/// project has no reader for that parts block, so the faces tested here are the
/// **drawn** triangles of the same instance — the same substitution kind `5`
/// already makes, and for the same reason: the original's structure is a
/// runtime one built from the model at load, and the model is what the archive
/// actually holds.
///
/// The substitution is not free and the difference is worth stating. The
/// original walks authored faces, which may be n-gons, and stops at the first
/// that answers; this walks their triangulation and keeps the nearest. For a
/// planar convex face those agree. What would not agree is a parts block that
/// carried faces the model does not draw, and nothing so far suggests one does.
///
/// 1,022 placements across the archive, and until now a shot, a probe and an
/// actor all passed straight through every one of them. See
/// `docs/reverse-engineering/collider-dispatch.md`.
const COLLIDABLE_FACE_KINDS: [i16; 2] = [2, 7];

/// The node kind whose box is the **root of a hierarchy** rather than the volume.
///
/// `0x100183D6` hands the descent the object's own box, so a kind-`5` candidate
/// is a kind-`0` candidate with the surface underneath it: sphere, then box, then
/// the polygons. Treating its box as solid instead would stop every shot fired
/// over the valley a terrain sheet spans.
const COLLIDABLE_MESH_KIND: i16 = 5;

/// A baked instance's triangles in world space, by their corners.
/// **A boxed piece the slender pieces may carry** (`RULE` 113's second
/// step): its place in the scenery, its box's place in the support, and its
/// drawn triangles wound out.
struct Carriable {
    scenery: usize,
    support: Option<usize>,
    faces: Vec<[Vector3; 3]>,
}

fn instance_triangles(instance: &scene::SceneInstance) -> Vec<[Vector3; 3]> {
    let corner = |index: u32| -> Option<Vector3> {
        let v = instance.vertices.get(index as usize)?;
        Some(Vector3 {
            x: v.x,
            y: v.y,
            z: v.z,
        })
    };
    instance
        .triangles
        .iter()
        .filter_map(|t| {
            Some([
                corner(t.indices[0])?,
                corner(t.indices[1])?,
                corner(t.indices[2])?,
            ])
        })
        .collect()
}

/// A baked instance's vertices, for a collider a path task rebuilds.
fn baked_points(vertices: &[MeshVertex]) -> Vec<[f64; 3]> {
    vertices
        .iter()
        .map(|v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)])
        .collect()
}

/// A scene matrix's upper three rows, which is all a rigid one carries.
fn rigid(matrix: &mercs_formats::bwd_scene::Matrix4) -> Rigid {
    Rigid {
        rows: [matrix.rows[0], matrix.rows[1], matrix.rows[2]],
    }
}

/// A placed instance's box and bounding sphere: what a shot is tested against,
/// and what a static contact takes its extent from.
///
/// **One measurement because the original makes one.** The projectile collider's
/// two stages read the sphere at object `+0x34`/`+0x40` and the box at `+0x4C`,
/// and the static-contact census reads the same `+0x40`. Measuring them apart
/// here would be two readings of one quantity, which is the fault this project
/// has now found four times.
///
/// **The sphere is the original's own arithmetic**, at `0x10003EFA`: the centre is the midpoint
/// of the vertex box and the radius is the exact greatest distance from that
/// centre to any *vertex* — not the box's half-diagonal, which would be larger.
/// [`mercs_assets::chassis_model::ChassisModel::sphere_radius`] is the same
/// measurement on a chassis and this is it on a placed world object, which is
/// deliberate: they are one quantity and the identification range adds either to
/// the same `20,000`.
///
/// It is measured from the instance's **world-space** vertices, which is where
/// this reading is a choice rather than a transcription — the original reads a
/// float off the model record and this project does not know whether that record
/// is shared between placements of one model or copied per placement. For an
/// unscaled, unrotated placement the two agree exactly; a rotated one moves the
/// box midpoint slightly and so the radius with it. Every world placement in the
/// archive that carries a static is authored unrotated, so nothing shipped
/// discriminates — except where a path task turns one, which is re-measured the
/// same way each tick (`mercs_sim::path_motion::measured_volume`).
fn placed_volume(actor: u32, vertices: &[MeshVertex]) -> Option<Target> {
    let first = vertices.first()?;
    let mut min = [first.x, first.y, first.z];
    let mut max = min;
    for vertex in vertices {
        for (axis, value) in [vertex.x, vertex.y, vertex.z].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    let centre = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];
    let mut furthest = 0.0f32;
    for vertex in vertices {
        let offset = [
            vertex.x - centre[0],
            vertex.y - centre[1],
            vertex.z - centre[2],
        ];
        furthest =
            furthest.max(offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]);
    }
    Some(Target {
        actor,
        min: Vector3 {
            x: min[0],
            y: min[1],
            z: min[2],
        },
        max: Vector3 {
            x: max[0],
            y: max[1],
            z: max[2],
        },
        sphere_centre: Vector3 {
            x: centre[0],
            y: centre[1],
            z: centre[2],
        },
        sphere_radius: furthest.sqrt(),
        // The caller decides: a kind-0 box is the volume, a kind-5 box is the
        // root of a descent over the surface underneath it, and which kinds an
        // actor can stand on is the same question a third time.
        polygons: None,
        contributes_support: false,
    })
}

/// **How far a level body's vertices may stand from one height**, world
/// units (10 cm): [`MissionWorld::level_bodies`].
pub const LEVEL_SPREAD: f32 = 10.0;

/// An instance's triangles in plan, when it lies level on the floor
/// ([`MissionWorld::level_bodies`]); `None` otherwise.
fn level_plan(instance: &scene::SceneInstance) -> Option<Vec<[[f32; 2]; 3]>> {
    let (low, high) = instance
        .vertices
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| {
            (lo.min(v.y), hi.max(v.y))
        });
    if instance.triangles.is_empty()
        || high - low > LEVEL_SPREAD
        || low < -crate::relief_masks::FLOOR_BAND
        || high > crate::relief_masks::FLOOR_BAND
    {
        return None;
    }
    instance
        .triangles
        .iter()
        .map(|triangle| {
            let corner = |k: usize| {
                let v = instance.vertices.get(triangle.indices[k] as usize)?;
                Some([v.x, v.z])
            };
            Some([corner(0)?, corner(1)?, corner(2)?])
        })
        .collect()
}

/// A placed instance's bounding sphere, in world space: the midpoint of its
/// vertex box and the greatest distance from there to a vertex (`0x10003EFA`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodySphere {
    pub centre: Vector3,
    pub radius: f32,
}

/// A kind-`0` instance's box, in the shape the support query wants.
///
/// Only the top matters — the dispatch reads the top of the node's axis-aligned
/// box and nothing else — but the footprint decides whether the query is over it
/// at all, so both are measured here from the same vertices.
fn support_box(vertices: &[MeshVertex]) -> Option<SupportBox> {
    let first = vertices.first()?;
    let mut candidate = SupportBox {
        min_x: first.x,
        max_x: first.x,
        min_z: first.z,
        max_z: first.z,
        top: first.y,
    };
    for vertex in vertices {
        candidate.min_x = candidate.min_x.min(vertex.x);
        candidate.max_x = candidate.max_x.max(vertex.x);
        candidate.min_z = candidate.min_z.min(vertex.z);
        candidate.max_z = candidate.max_z.max(vertex.z);
        candidate.top = candidate.top.max(vertex.y);
    }
    Some(candidate)
}

/// Where a triangle's plane sits above `(x, z)`, if the point is inside it.
///
/// Barycentric in the XZ plane. A triangle seen edge-on from above has zero area
/// there and cannot answer, which is reported as `None` rather than as a division
/// by zero — a wall contributes nothing to a ground height and that is correct.
fn triangle_height_at(triangle: &Triangle, x: f32, z: f32) -> Option<f32> {
    let [a, b, c] = triangle.positions;
    let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
    if area.abs() < f32::EPSILON {
        return None;
    }
    let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
    let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
    let w = 1.0 - u - v;
    if u < 0.0 || v < 0.0 || w < 0.0 {
        return None;
    }
    Some(u * a.y + v * b.y + w * c.y)
}

/// A surface class's colour.
///
/// **A stand-in, and a labelled one.** It is no longer the only path — a face now
/// resolves its channel to an authored image and [`MissionWorld::faces`] carries
/// the binding — but it is still what a face falls back to, and it is still what
/// [`MissionWorld::triangles`] carries, because a class-coloured view is the one
/// that makes a surface-class decomposition visible and a textured view is not.
/// Neither is a substitute for the other, so both are kept.
///
/// The colours themselves are invented. Nothing in the archive assigns a colour
/// to a surface class; these are eight distinguishable values chosen so that
/// ground reads differently from structure. A caller must not read meaning into
/// which colour a class gets.
///
/// **No longer what a class 0 or class 1 face is drawn in** (wave 5, E6): such
/// a face names a palette entry, which both builds draw
/// (`mercs_render::palette_shade`), and the client colours it from the
/// mission's palette ([`MissionWorld::palette_faces`], `mercs-client`'s
/// `palette_world`; `MERCS_PALETTE_FACES=standin` keeps this colour). What a
/// face is assembled with here is that fallback, and the triangle list's
/// class view.
fn albedo_for(class_nibble: u8) -> [u8; 3] {
    const PALETTE: [[u8; 3]; 8] = [
        [122, 126, 118],
        [138, 116, 88],
        [96, 118, 134],
        [110, 132, 96],
        [146, 138, 100],
        [124, 100, 122],
        [96, 132, 128],
        [140, 104, 100],
    ];
    PALETTE[usize::from(class_nibble) % PALETTE.len()]
}

/// The name prefixes the original's object loader binds as **the backdrop**,
/// the one object re-centred on the camera every frame.
///
/// `0x10073D2F` reads each `WTBO` block's name, and when its first seven
/// characters are `tl1skyd` or `tl1star` (`_strnicmp` against `0x100A11C0`
/// and `0x100A11C8`) the object it builds is stored at `[0x100B0080]`; a second
/// such block, with one already bound, is refused. The frame's ground-quad
/// pass moves that object under the camera (`0x10055758`) and the sky pass
/// draws it (`docs/formats/poly.md`, *The backdrop is re-centred on the
/// camera*). Nothing else is re-centred, however far it reaches.
///
/// The archive's three domes are `tl1skydm` (`skydome`, 60 scenes),
/// `tl1skydf` (`skydomf`, 5) and `tl1stard` (`skydom1`, the two space
/// scenes).
///
/// **This replaced a measurement on 2026-09-23.** A resource any of whose
/// fixed placements reached beyond 500,000 units was taken for the backdrop.
/// `sig2are1`, `sig3are1` and `sig4are1` each carry two landscape sheets
/// (`tl1sigca`, `tl1sigcg`) that reach about 590,000, so their compound walls
/// and buildings were re-centred on the camera with the dome and slid along
/// with the player; the owner saw it flying `sig2scn1`. Eight `*star`
/// resources, whose only content is `dummy_` points millions of units out,
/// were classed the same way and each replaced the dome's origin with one of
/// theirs. No extent separates the cases: `skydom1` reaches only 525,000.
const BACKDROP_NAMES: [&str; 2] = ["tl1skyd", "tl1star"];

/// Whether a `WTBO` block's name marks the backdrop ([`BACKDROP_NAMES`]).
fn is_backdrop_name(block: &str) -> bool {
    BACKDROP_NAMES.iter().any(|prefix| {
        block
            .get(..prefix.len())
            .is_some_and(|h| h.eq_ignore_ascii_case(prefix))
    })
}

/// Turn one assembled chassis face into a submitted one, bound to the mission's
/// own image registry.
///
/// **This is the join the client was missing.** A chassis assembles into
/// [`mercs_assets::chassis_model::ChassisFace`] — corners, texel coordinates
/// and a surface word — and the surface word is a registry identifier that only
/// means something against the registry the mission loaded. `bindings` and
/// `image_index` come off the [`MissionWorld`] the actor is standing in, so
/// every Mech indexes the same [`MissionWorld::images`] the ground does.
///
/// `fallback` is drawn where no image resolves. That is not a tint and not a
/// placeholder texture: the flat path stays whole, so an unbound face renders
/// exactly as it did before there was a textured path.
#[must_use]
pub fn bind_face(
    face: &mercs_assets::chassis_model::ChassisFace,
    bindings: &face_images::ImageBindings,
    image_index: &[Option<usize>],
    fallback: [u8; 3],
) -> Face {
    let mut out = Face {
        positions: [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS],
        texels: [[0.0; 2]; MAX_FACE_CORNERS],
        corners: face.corner_count.min(MAX_FACE_CORNERS),
        albedo: fallback,
        image: bindings
            .resolve(face.surface_word)
            .ok()
            .and_then(|slot| image_index.get(slot).copied().flatten()),
        // Derived rather than carried, because a `ChassisFace` keeps the raw
        // word and the bias is the word's own arithmetic.
        channel: mercs_formats::poly::SurfaceWord::new(face.surface_word).biased_channel(),
        // Absolute texel counts and no depth offset, as everything out of the
        // archive has. Only the ground quad differs on either; see
        // [`mercs_render::raster::Face::texels_normalised`].
        texels_normalised: false,
        ground_light: false,
        depth_offset_steps: 0.0,
        // Set by the client for a Mech's own parts; see
        // [`mercs_render::raster::Face::damage_level`].
        damage_level: 0,
        outline: None,
        normal_corners: face.normal_corners,
        palette_word: None,
    };
    for slot in 0..out.corners {
        let corner = face.corners[slot];
        out.positions[slot] = Vec3::new(corner.x, corner.y, corner.z);
        out.texels[slot] = [f32::from(corner.texel_u), f32::from(corner.texel_v)];
    }
    out
}

/// Assemble every world resource in a mission's closure.
///
/// Decodes each `POLY` resource once and shares it across placements, because a
/// map places the same rock forty times and decoding it forty times is the same
/// answer at forty times the cost.
#[must_use]
pub fn assemble(archive: &[u8], closure: &Closure) -> MissionWorld {
    assemble_with(archive, closure, AssembleOptions::default())
}

/// [`assemble`], with the corrections of [`crate::world_repairs`] chosen.
/// The unbound faces' rule changes drawing only; the realignment moves a
/// model's volumes with its faces unless
/// [`AssembleOptions::realign_volumes`] is off.
#[must_use]
pub fn assemble_with(archive: &[u8], closure: &Closure, options: AssembleOptions) -> MissionWorld {
    let Ok(poly_group) = prj_directory::parse_group(archive, "POLY") else {
        return MissionWorld::default();
    };
    let poly_by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        poly_group.resources.iter().map(|e| (e.id, e)).collect();
    let poly_names: HashMap<u16, &str> = poly_group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    let mut meshes: HashMap<u16, Option<mesh::Mesh>> = HashMap::new();
    // Geometry ids whose `POLY` names the backdrop; see [`BACKDROP_NAMES`].
    let mut sky_geometry: std::collections::HashSet<u16> = std::collections::HashSet::new();

    let mut world = MissionWorld::default();

    // **The registry is resolved over the whole closure, once.** Its authoring
    // language carries a current-set counter and a pending flag across chunks
    // and across resources, so resolving each resource on its own and merging
    // would produce a different identifier space. The original has one runtime
    // array that every resource in a load writes into, and this reproduces that.
    let registry = face_images::registry_from_closure(closure);
    let bindings = face_images::bind(archive, &registry);
    // A binding whose decoded record carries no mode word cannot be adopted, so
    // the indices are remapped rather than assumed to line up. On shipped data
    // the filter never fires — the binder already refused everything but class B
    // — but an index that silently shifts would bind every later face to the
    // wrong image, which is exactly the kind of fault that looks like a texture
    // bug rather than an indexing one.
    let mut image_index = vec![None; bindings.images().len()];
    for (slot, bound) in bindings.images().iter().enumerate() {
        if let Some(texture) = Texture::from_decoded(&bound.decoded) {
            image_index[slot] = Some(world.images.len());
            world.images.push(texture);
        }
    }
    world.bindings = bindings.clone();
    world.image_index.clone_from(&image_index);
    // What the 8-bit build's libraries bind and this closure leaves unbound,
    // bound as a face asks for it (E5, `crate::restored_images`).
    let mut restorer = crate::restored_images::Restorer::new(
        archive,
        closure,
        &registry,
        crate::restored_images::Restore {
            effect_cards: options.effect_cards,
            scenery: options.scenery_images,
        },
    );
    world.registry = registry;
    let mut unbound: HashMap<Unbound, usize> = HashMap::new();
    // Collected across the whole closure and handed over once, because
    // `SupportSurface` builds its own index from exactly what it is given.
    let mut support_boxes: Vec<SupportBox> = Vec::new();
    let mut support_polygons: Vec<[Vector3; 3]> = Vec::new();
    let mut scenery: Vec<Target> = Vec::new();
    let mut scenery_keys: Vec<(String, i16)> = Vec::new();
    let mut scenery_categories: Vec<u8> = Vec::new();
    // Kind-5 candidates index this, and it is a second copy of the same triangles
    // the support surface holds — the two are consumed differently, one by a point
    // query behind its own index and one by a segment query behind the box gate,
    // and sharing one array between them would tie two lifetimes together for a
    // few hundred kilobytes.
    let mut scenery_polygons: Vec<[Vector3; 3]> = Vec::new();
    // The boxed pieces the slender ones may carry (`RULE` 113's second
    // step), decided once the whole closure's colliders are in.
    let mut carriable_pieces: Vec<Carriable> = Vec::new();
    // The boxed pieces whose drawn shells are sealed and whose boxes hold a
    // wide free floor (`RULE` 120), drawn once `RULE` 113 has taken its own.
    let mut sealed_pieces: Vec<Carriable> = Vec::new();
    // The boxed pieces with an opening in the air that `RULE` 123 selects,
    // with the faces each holds a Mech up by.
    let mut open_pieces: Vec<(Carriable, Vec<[Vector3; 3]>)> = Vec::new();
    // **Resolved over the whole closure, once, in ingest order.** The `BLKX`
    // accumulator is a global in the module and an `INCL` does not disturb it, so
    // an included resource is placed by the transform standing when its `INCL`
    // was read. Resolving each resource from the compiled default instead draws
    // every include at its own authored coordinates, which stacked `rec1scn1`'s
    // four Mech hangars at the world origin. See `scene::resolve_closure`.
    // What the resources before have laid, for `coincident_faces` to cut a
    // later copy of a model by.
    let mut laid = crate::coincident_faces::Laid::default();
    for (inclusion, resource) in scene::resolve_closure(closure).iter().enumerate() {
        let name = &resource.name;
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        // **The language test.** A resource with no block scope is not a world, and
        // the model-state language a chassis uses never opens one.
        if resolved.blocks.is_empty() {
            continue;
        }
        let placed = resolved
            .placements
            .iter()
            .filter(|p| p.record.geometry_id > 0)
            .count();
        if placed == 0 {
            continue;
        }
        // **A placement scaled off the floor is built at its corrected
        // scale** (`world_repairs::RESCALES`, A6): tra1's and tra2's road.
        let rescaled = options
            .ground_road
            .then(|| {
                crate::world_repairs::rescaled(resolved, |id| {
                    poly_names.get(&u16::try_from(id).ok()?).copied()
                })
            })
            .flatten();
        let resolved = match &rescaled {
            Some((patched, keys)) => {
                for (key, poly) in keys {
                    world.repaired.push(crate::world_repairs::Repaired {
                        resource: name.to_ascii_uppercase(),
                        key: *key,
                        poly: (*poly).to_owned(),
                        what: "built at its corrected scale".to_owned(),
                    });
                }
                patched
            }
            None => resolved,
        };
        // **A structure placed off the ground is lowered onto it**
        // (`world_repairs::SETTLEMENTS`, W10 and W11): the table's entries
        // the options take in.
        let authored = resolved;
        let settled =
            crate::world_repairs::settled(resolved, name, options.settle_structures, |id| {
                poly_names.get(&u16::try_from(id).ok()?).copied()
            });
        let resolved = match &settled {
            Some((patched, moved)) => {
                world.settled.extend(moved.iter().cloned());
                patched
            }
            None => resolved,
        };
        // **`buz1scn1`'s top lowered with its mesa** (`buz1_mesa`, W12),
        // found by its authored numbers, after the footings.
        let poly_of = |id: i16| poly_names.get(&u16::try_from(id).ok()?).copied();
        let sheets = crate::buz1_mesa::sheets(authored, name, poly_of);
        let lowered =
            crate::buz1_mesa::lowered(authored, resolved, name, options.buz1_mesa, poly_of);
        let resolved = match &lowered {
            Some((patched, moved)) => {
                world.buz1_mesa.lowered = true;
                world.buz1_mesa.moved.extend(moved.iter().cloned());
                patched
            }
            None => resolved,
        };

        // A geometry identifier's mesh, built once a load.
        let mut mesh_of = |id: i16| {
            let key = u16::try_from(id).ok()?;
            meshes
                .entry(key)
                .or_insert_with(|| {
                    let entry = poly_by_id.get(&key)?;
                    let content = prj_directory::resource_content(archive, entry).ok()?;
                    let resource = poly::parse(content).ok()?;
                    if resource.blocks.iter().any(|b| is_backdrop_name(&b.name)) {
                        sky_geometry.insert(key);
                    }
                    Some(mesh::build(&resource, SCENE_BASIS))
                })
                .clone()
        };
        // **The terrain sheets held over the floor, set down** (`RULE`
        // 108, `sheet_floats`): each group of touching kind-5 sheets wholly
        // over the floor, within a metre of it, lowered to the authors' own
        // centimetre; measured on the placements as the footings and the
        // mesa left them.
        let set_down = crate::sheet_floats::set_down(
            resolved,
            name,
            options.sheet_floats,
            &mut mesh_of,
            poly_of,
        );
        let resolved = match &set_down {
            Some((patched, lowered, moved)) => {
                world.set_down.extend(lowered.iter().cloned());
                world.set_down_moved.extend(moved.iter().cloned());
                patched
            }
            None => resolved,
        };

        let mut assembled = scene::assemble(resolved, SCENE_BASIS, &mut mesh_of);

        // **Which task moves each placement**, if any: the nearest ancestor
        // that is a task's object, because a node's children follow it
        // (`0x1005AF3D`).
        let moved: Vec<Option<usize>> = (0..resolved.placements.len())
            .map(|mut index| {
                for _ in 0..resolved.placements.len() {
                    if let Some(task) = resource
                        .path_tasks
                        .iter()
                        .position(|t| t.placement == index)
                    {
                        return Some(task);
                    }
                    match resolved.placements.get(index)?.space {
                        mercs_formats::bwd_scene::PlacementSpace::ParentInstance { placement } => {
                            index = placement;
                        }
                        _ => return None,
                    }
                }
                None
            })
            .collect();
        // **By name, as the original binds it** ([`BACKDROP_NAMES`]).
        let backdrop = assembled.instances.iter().any(|instance| {
            u16::try_from(instance.geometry_id).is_ok_and(|id| sky_geometry.contains(&id))
        });
        // **Where a realigned model stands** (`world_repairs`): its offset
        // carried through its placement's build scale and frame, one shift
        // per instance. With its volumes (the default) the shift is made to
        // the placed vertices here, before the support, the colliders, the
        // body spheres, the solid triangles and the faces are built from
        // them; drawing only, the faces alone take it below.
        let shifts = realign_shifts(
            &mut world,
            resolved,
            &assembled,
            name,
            options,
            backdrop,
            |id| {
                let poly = *poly_names.get(&id)?;
                Some((poly, meshes.get(&id)?.as_ref()?))
            },
        );
        let face_shifts = if options.realign_volumes {
            for (instance, shift) in assembled.instances.iter_mut().zip(&shifts) {
                if *shift != [0.0; 3] {
                    shift_instance(instance, *shift);
                }
            }
            vec![[0.0; 3]; shifts.len()]
        } else {
            shifts
        };
        // **A wreck part hung away from its wreck is gathered in**
        // (`world_repairs::PART_MOVES`, A6), before anything is built from it.
        if options.gather_wreck_parts && !backdrop {
            let gathered =
                crate::world_repairs::gather_parts(resolved, &mut assembled, name, |id| {
                    let poly = *poly_names.get(&id)?;
                    Some((poly, meshes.get(&id)?.as_ref()?))
                });
            world.repaired.extend(gathered);
        }
        // **The mesa's walls drawn in and its top lowered, one surface where
        // two of its top's sheets coincide** (`buz1_mesa`, W12), **its walls
        // closed and its pits clean** (W14), before anything is built from
        // the vertices.
        if let Some(sheets) = &sheets {
            crate::buz1_mesa::shape(
                &mut assembled,
                sheets,
                lowered.is_some(),
                options.buz1_mesa,
                options.buz1_overlaps,
                &mut world.buz1_mesa,
            );
        }
        // **A sheet a resource included again lays over its own earlier
        // copy drawn as one surface** (`coincident_faces`; `med1scn1`'s
        // streets), in the drawn faces alone: a terrain sheet (kind 5) that
        // stands on its own, moved by no task, cut by what the resource's
        // earlier inclusions laid.
        if options.coincident == crate::coincident_faces::Coincident::OneSurface && !backdrop {
            let eligible: Vec<bool> = assembled
                .instances
                .iter()
                .map(|instance| {
                    moved.get(instance.placement).is_some_and(Option::is_none)
                        && resolved.placements.get(instance.placement).is_some_and(|p| {
                            p.record.authored_node_kind == 5
                                && !matches!(
                                    p.space,
                                    mercs_formats::bwd_scene::PlacementSpace::ParentInstance { .. }
                                )
                        })
                })
                .collect();
            crate::coincident_faces::clip(
                &mut assembled,
                &eligible,
                name,
                inclusion,
                |id| poly_of(id).map(str::to_owned),
                &mut laid,
                &mut world.coincident,
            );
        }
        let task_slots: Vec<Option<usize>> = if backdrop {
            Vec::new()
        } else {
            let spaces = scene::placement_spaces(resolved, SCENE_BASIS);
            let worlds = scene::world_matrices(resolved, SCENE_BASIS);
            resource
                .path_tasks
                .iter()
                .map(|task| {
                    let load = worlds.get(task.placement).copied().flatten()?;
                    let placement = resolved.placements.get(task.placement)?;
                    // **A path's points are world positions** unless the
                    // placement hangs from another instance. The loader bakes
                    // the enclosing block's matrix into an unparented node when
                    // it instantiates it (`bwd-scene-placement.md`), and the
                    // task then overwrites that node's local pose; with no
                    // parent, local is world. Composing the pose with the block
                    // as well moved every such object off its route by the
                    // block's offset: `wol1scn1`'s DropShips came down 2 km up
                    // and twice as far out as their landing zones, whose
                    // blocks sit at the paths' first points, as they do for
                    // every mover in the archive whose block is not at the
                    // origin (`wol1s_dropships_come_down_over_their_landing_zones`).
                    let space = match placement.space {
                        mercs_formats::bwd_scene::PlacementSpace::ParentInstance { .. } => {
                            spaces.get(task.placement).copied().flatten()?
                        }
                        _ => mercs_formats::bwd_scene::Matrix4::IDENTITY,
                    };
                    world.path_tasks.push(WorldPathTask {
                        resource: name.to_ascii_uppercase(),
                        key: placement.record.authored_instance_key,
                        subtree: Vec::new(),
                        points: scene::motion_points(&task.path),
                        mode: match task.task.mode {
                            mercs_formats::path_task::PathMode::Loop => path_motion::PathMode::Loop,
                            mercs_formats::path_task::PathMode::Repeat => {
                                path_motion::PathMode::Repeat
                            }
                            mercs_formats::path_task::PathMode::OneShot => {
                                path_motion::PathMode::OneShot
                            }
                        },
                        rotate: task.task.rotate,
                        space: rigid(&space),
                        load: rigid(&load),
                        colliders: Vec::new(),
                    });
                    Some(world.path_tasks.len() - 1)
                })
                .collect()
        };
        let moved_by = |index: usize| -> Option<usize> {
            let task = moved.get(index).copied().flatten()?;
            task_slots.get(task).copied().flatten()
        };
        for (index, placement) in resolved.placements.iter().enumerate() {
            if let Some(slot) = moved_by(index) {
                world.path_tasks[slot]
                    .subtree
                    .push(placement.record.authored_instance_key);
            }
        }
        // **A craft's shadow laid on the floor** (`RULE` 109,
        // `world_repairs::GROUNDED_SHEETS`), by its model's name.
        let grounded_sheet = |index: usize| -> bool {
            resolved.placements.get(index).is_some_and(|placement| {
                u16::try_from(placement.record.geometry_id)
                    .ok()
                    .and_then(|id| poly_names.get(&id))
                    .is_some_and(|poly| {
                        crate::world_repairs::GROUNDED_SHEETS
                            .iter()
                            .any(|sheet| sheet.eq_ignore_ascii_case(poly))
                    })
            })
        };
        if !backdrop {
            for (index, placement) in resolved.placements.iter().enumerate() {
                if grounded_sheet(index) {
                    world.grounded_sheets.push((
                        name.to_ascii_uppercase(),
                        placement.record.authored_instance_key,
                    ));
                }
            }
        }
        // **A turned box in its own frame** (ADR 0203, under
        // `TurnedBoxes::OwnFrame` alone): each standing kind-0 or kind-1
        // instance turned off the world's axes, its box along its own axes;
        // `None` for every other instance and always under `World`, both
        // builds' world box.
        let frames = scene::world_matrices(resolved, SCENE_BASIS);
        let own_box_of = |instance: &scene::SceneInstance| -> Option<crate::turned_boxes::OwnBox> {
            let placement = resolved.placements.get(instance.placement)?;
            if !COLLIDABLE_BOX_KINDS.contains(&placement.node_kind)
                || moved_by(instance.placement).is_some()
            {
                return None;
            }
            let frame = frames.get(instance.placement).copied().flatten()?;
            crate::turned_boxes::own_box(&instance.vertices, &frame)
        };
        let own_boxes: Vec<Option<crate::turned_boxes::OwnBox>> =
            if backdrop || options.turned_boxes == crate::turned_boxes::TurnedBoxes::World {
                vec![None; assembled.instances.len()]
            } else {
                assembled.instances.iter().map(own_box_of).collect()
            };
        // **`RULE` 102's own predicate, whatever its switch says**: a
        // standing piece turned off the world's axes is `RULE` 102's. Under
        // `TurnedBoxes::World` (a recording made before 102,
        // `MERCS_TURNED_BOXES=world`, the control of 102's own tests) it is
        // both builds' world box, and neither `RULE` 120 nor `RULE` 123 draws
        // it instead. `RULE` 122's lowered floor took FREB's 26 turned bridge
        // decks when 102 was off ("sealed boxes: Drawn, 26 drawn"), and the
        // server's `freb_bridges` control, a Mech held up on the world box
        // beside a deck, fell (the round's server suite, 2026-12-08).
        let turned: Vec<bool> = if backdrop {
            vec![false; assembled.instances.len()]
        } else if options.turned_boxes == crate::turned_boxes::TurnedBoxes::World {
            assembled
                .instances
                .iter()
                .map(|instance| own_box_of(instance).is_some())
                .collect()
        } else {
            own_boxes.iter().map(Option::is_some).collect()
        };
        // **A slender box drawn as it is** (`RULE` 113, under
        // `SlenderBoxes::Drawn` alone): each standing kind-0 or kind-1
        // instance the own frame leaves as it is, whose closed mesh's hull
        // fills less than `SLENDER_SHARE` of its box, its triangles wound
        // out; `None` for every other instance and always under `Boxed`,
        // both builds' world box. Beside it, each such instance that is not
        // slender but whose drawn mesh is closed and encloses a volume, its
        // triangles wound out: the pieces the slender ones may carry
        // (`RULE` 113's second step, decided once the whole closure is in).
        let mut slender: Vec<Option<Vec<[Vector3; 3]>>> = vec![None; assembled.instances.len()];
        let mut carriable: Vec<Option<Vec<[Vector3; 3]>>> = vec![None; assembled.instances.len()];
        if !backdrop && options.slender_boxes == crate::slender_boxes::SlenderBoxes::Drawn {
            for (i, (instance, own)) in assembled.instances.iter().zip(&own_boxes).enumerate() {
                let Some(placement) = resolved.placements.get(instance.placement) else {
                    continue;
                };
                if own.is_some()
                    || !COLLIDABLE_BOX_KINDS.contains(&placement.node_kind)
                    || moved_by(instance.placement).is_some()
                {
                    continue;
                }
                let triangles = instance_triangles(instance);
                let Some(shape) = crate::slender_boxes::measure(&triangles) else {
                    continue;
                };
                let faces = || crate::slender_boxes::collider(&triangles, &shape);
                if crate::slender_boxes::selects(&shape) {
                    slender[i] = Some(faces());
                } else if shape.closed && shape.enclosed_volume != 0.0 {
                    carriable[i] = Some(faces());
                }
            }
        }
        // **A sealed box drawn as it is** (`RULE` 120, under
        // `SealedBoxes::Drawn` alone): each standing kind-0 or kind-1
        // instance the own frame leaves as it is and `RULE` 113 does not
        // select, whose every drawn shell is sealed and whose box holds at
        // least `SEALED_FLOOR` of free floor, its shells' triangles each wound
        // out; `None` for every other instance and always under `Boxed`.
        let mut sealed: Vec<Option<Vec<[Vector3; 3]>>> = vec![None; assembled.instances.len()];
        if !backdrop && options.sealed_boxes == crate::sealed_boxes::SealedBoxes::Drawn {
            // The drawn corners of every standing piece `RULE` 113's own
            // predicate selects, whatever its switch says: a closed piece
            // within `CARRY_REACH` of one is `RULE` 113's to carry (its
            // second step), so this rule leaves it (`RULE` 122 lowered the
            // floor to 1,000 m2, under `mou1scn1`'s dish mount `S_1FOCAL`'s
            // 3,173: with `MERCS_SLENDER_BOXES=boxed` it was drawn here,
            // where the lever asks for both builds' boxes).
            let slender_corners: Vec<Vector3> = assembled
                .instances
                .iter()
                .zip(&own_boxes)
                .filter(|(instance, own)| {
                    own.is_none()
                        && moved_by(instance.placement).is_none()
                        && resolved
                            .placements
                            .get(instance.placement)
                            .is_some_and(|p| COLLIDABLE_BOX_KINDS.contains(&p.node_kind))
                })
                .flat_map(|(instance, _)| {
                    let triangles = instance_triangles(instance);
                    if crate::slender_boxes::measure(&triangles)
                        .is_some_and(|shape| crate::slender_boxes::selects(&shape))
                    {
                        triangles.into_iter().flatten().collect()
                    } else {
                        Vec::new()
                    }
                })
                .collect();
            for (i, (instance, own)) in assembled.instances.iter().zip(&own_boxes).enumerate() {
                let Some(placement) = resolved.placements.get(instance.placement) else {
                    continue;
                };
                if own.is_some()
                    || turned[i]
                    || slender[i].is_some()
                    || !COLLIDABLE_BOX_KINDS.contains(&placement.node_kind)
                    || moved_by(instance.placement).is_some()
                {
                    continue;
                }
                let triangles = instance_triangles(instance);
                // A piece `RULE` 113's own predicate selects is `RULE` 113's
                // whatever that rule's switch says: under `SlenderBoxes::Boxed`
                // (a recording made before 113, `MERCS_SLENDER_BOXES=boxed`,
                // the control of 113's own tests) it is boxed, and this rule
                // does not draw it instead. Two of the dish's arms (`S_1FOCLB`,
                // `S_1FOCLD`: sealed, and their boxes wide across both ground
                // axes) were taken here when 113 was off (the session's archive
                // suites, 2026-12-07: `dish_arms` and the census of 113).
                let shape = crate::slender_boxes::measure(&triangles);
                if shape.as_ref().is_some_and(crate::slender_boxes::selects) {
                    continue;
                }
                let Some(seal) = crate::sealed_boxes::seal(&triangles) else {
                    continue;
                };
                let reach = crate::slender_boxes::CARRY_REACH;
                if shape
                    .as_ref()
                    .is_some_and(|shape| shape.closed && shape.enclosed_volume != 0.0)
                    && slender_corners.iter().any(|c| {
                        c.x >= seal.min.x - reach
                            && c.x <= seal.max.x + reach
                            && c.y >= seal.min.y - reach
                            && c.y <= seal.max.y + reach
                            && c.z >= seal.min.z - reach
                            && c.z <= seal.max.z + reach
                    })
                {
                    continue;
                }
                // The least free floor is `RULE` 122's (`SealedFloor`): `RULE`
                // 120's 5,000 m2 before it.
                if crate::sealed_boxes::selects_at(&seal, options.sealed_floor) {
                    sealed[i] = Some(crate::sealed_boxes::collider(&triangles, &seal));
                }
            }
        }
        // **A box with an opening in the air drawn as it is** (`RULE` 123,
        // under `OpenBoxes::Drawn` alone): each standing kind-0 or kind-1
        // instance the own frame leaves as it is, that neither `RULE` 113 nor
        // `RULE` 120 takes, and that `open_boxes::select` selects; its open
        // form (`sealed_boxes::open_form`); `None` for every other instance
        // and always under `Boxed`.
        let mut open: Vec<Option<crate::sealed_boxes::OpenForm>> =
            vec![None; assembled.instances.len()];
        if !backdrop && options.open_boxes == crate::open_boxes::OpenBoxes::Drawn {
            for (i, (instance, own)) in assembled.instances.iter().zip(&own_boxes).enumerate() {
                let Some(placement) = resolved.placements.get(instance.placement) else {
                    continue;
                };
                if own.is_some()
                    || turned[i]
                    || slender[i].is_some()
                    || sealed[i].is_some()
                    || !COLLIDABLE_BOX_KINDS.contains(&placement.node_kind)
                    || moved_by(instance.placement).is_some()
                {
                    continue;
                }
                let triangles = instance_triangles(instance);
                // `RULE` 113's own predicate, whatever its switch says (as
                // `RULE` 120 reads it).
                if crate::slender_boxes::measure(&triangles)
                    .is_some_and(|shape| crate::slender_boxes::selects(&shape))
                {
                    continue;
                }
                // The least free floor is `RULE` 131's (`OpenFloor`): `RULE`
                // 123's 2,000 m2 before it.
                open[i] = crate::open_boxes::select_at(&triangles, options.open_floor);
            }
        }
        // Each instance's box in the support, by its place there, for a
        // carried piece to take out again.
        let mut support_slots: Vec<Option<usize>> = vec![None; assembled.instances.len()];
        // **The backdrop is not a surface.** It is the one part of a world that
        // must never be stood on, and a skydome whose rim reaches the ground would
        // otherwise be the support for every point outside the map.
        if !backdrop {
            for (i, ((instance, own), slender)) in assembled
                .instances
                .iter()
                .zip(&own_boxes)
                .zip(&slender)
                .enumerate()
            {
                let Some(placement) = resolved.placements.get(instance.placement) else {
                    continue;
                };
                // **A moving object holds nothing up.** The support index is
                // built once, so a surface baked at a car's first point would
                // stay there after the car left. See
                // `docs/formats/bwd-path-tasks.md`, *Where this project stands*.
                if moved_by(instance.placement).is_some() {
                    continue;
                }
                match placement.node_kind {
                    // A slender box holds a Mech up by its drawn upward
                    // triangles (`RULE` 113), the same triangles its
                    // collider carries, so a destroyed one's removal finds
                    // them.
                    kind if SUPPORT_BOX_KINDS.contains(&kind) && slender.is_some() => {
                        if let Some(faces) = slender {
                            support_polygons.extend(crate::slender_boxes::upward(faces));
                        }
                    }
                    // A turned box holds a Mech up by its own upward faces,
                    // within its world box's footprint, as a shot and a
                    // Mech's movement meet it under that box as root.
                    kind if SUPPORT_BOX_KINDS.contains(&kind) && own.is_some() => {
                        if let (Some(own), Some(world_box)) = (own, support_box(&instance.vertices))
                        {
                            support_polygons.extend(own.upward_within(
                                world_box.min_x,
                                world_box.max_x,
                                world_box.min_z,
                                world_box.max_z,
                            ));
                        }
                    }
                    kind if SUPPORT_BOX_KINDS.contains(&kind) => {
                        if let Some(candidate) = support_box(&instance.vertices) {
                            support_slots[i] = Some(support_boxes.len());
                            support_boxes.push(candidate);
                        }
                    }
                    SUPPORT_POLYGON_KIND => {
                        for triangle in &instance.triangles {
                            let vertex = |index: u32| -> Option<Vector3> {
                                let v = instance.vertices.get(index as usize)?;
                                Some(Vector3 {
                                    x: v.x,
                                    y: v.y,
                                    z: v.z,
                                })
                            };
                            let (Some(a), Some(b), Some(c)) = (
                                vertex(triangle.indices[0]),
                                vertex(triangle.indices[1]),
                                vertex(triangle.indices[2]),
                            ) else {
                                continue;
                            };
                            support_polygons.push([a, b, c]);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Each placed instance's own sphere, before the triangles are flattened
        // into one list and the placement they came from stops being recoverable.
        // Keyed by the authored instance key because that is what names it from
        // outside — a runtime index would be this function's own numbering.
        for (i, ((instance, own), slender)) in assembled
            .instances
            .iter()
            .zip(&own_boxes)
            .zip(&slender)
            .enumerate()
        {
            let Some(placement) = resolved.placements.get(instance.placement) else {
                continue;
            };
            let Some(volume) = placed_volume(
                mercs_sim::mission_runtime::SCENERY_TARGET_BASE + scenery.len() as u32,
                &instance.vertices,
            ) else {
                continue;
            };
            // **A turned box stops a shot and a Mech by its own faces** (ADR
            // 0203): the twelve faces of its box along its own axes, under
            // its world box as the root the descent starts from, as a kind-5
            // node's polygons are; its sphere, key and category unchanged.
            if let Some(faces) = slender {
                // **A slender box stops a shot and a Mech by its drawn
                // triangles** (`RULE` 113): under its world box as the root
                // the descent starts from, its sphere, key and category
                // unchanged.
                let start = scenery_polygons.len();
                scenery_polygons.extend_from_slice(faces);
                world.slender_boxes.push(scenery.len());
                scenery.push(Target {
                    polygons: Some(PolygonRange {
                        start: start as u32,
                        count: faces.len() as u32,
                    }),
                    contributes_support: SUPPORT_BOX_KINDS.contains(&placement.node_kind),
                    ..volume
                });
            } else if let Some(own) = own {
                let start = scenery_polygons.len();
                scenery_polygons.extend(own.faces);
                world.turned_boxes.push(scenery.len());
                scenery.push(Target {
                    polygons: Some(PolygonRange {
                        start: start as u32,
                        count: own.faces.len() as u32,
                    }),
                    contributes_support: SUPPORT_BOX_KINDS.contains(&placement.node_kind),
                    ..volume
                });
            } else if !backdrop && COLLIDABLE_BOX_KINDS.contains(&placement.node_kind) {
                // **A shot stops on kinds 0 and 1 and on nothing else here.**
                // The collider dispatch is keyed on the node kind, and only
                // those two reach the slab test this box is the input to. See
                // [`COLLIDABLE_BOX_KINDS`].
                scenery.push(Target {
                    // Both box kinds contribute a support height now, so a roof
                    // of either is walked over rather than steered around. The
                    // avoidance pass only dismisses a hit whose normal points up,
                    // so a building's **walls** are still obstacles — see
                    // [`SUPPORT_BOX_KINDS`] for why kind 1 is in this set.
                    contributes_support: SUPPORT_BOX_KINDS.contains(&placement.node_kind),
                    ..volume
                });
                if let Some(slot) = moved_by(instance.placement) {
                    world.path_tasks[slot].colliders.push(MovingCollider {
                        scenery: scenery.len() - 1,
                        points: baked_points(&instance.vertices),
                        polygons: None,
                        grounded: grounded_sheet(instance.placement),
                    });
                } else {
                    if let Some(faces) = carriable[i].take() {
                        carriable_pieces.push(Carriable {
                            scenery: scenery.len() - 1,
                            support: support_slots[i],
                            faces,
                        });
                    }
                    if let Some(faces) = sealed[i].take() {
                        sealed_pieces.push(Carriable {
                            scenery: scenery.len() - 1,
                            support: support_slots[i],
                            faces,
                        });
                    }
                    if let Some(form) = open[i].take() {
                        open_pieces.push((
                            Carriable {
                                scenery: scenery.len() - 1,
                                support: support_slots[i],
                                faces: form.faces,
                            },
                            form.support,
                        ));
                    }
                }
            } else if !backdrop
                && (placement.node_kind == COLLIDABLE_MESH_KIND
                    || COLLIDABLE_FACE_KINDS.contains(&placement.node_kind))
            {
                let start = scenery_polygons.len();
                for triangle in &instance.triangles {
                    let vertex = |index: u32| -> Option<Vector3> {
                        let v = instance.vertices.get(index as usize)?;
                        Some(Vector3 {
                            x: v.x,
                            y: v.y,
                            z: v.z,
                        })
                    };
                    let (Some(a), Some(b), Some(c)) = (
                        vertex(triangle.indices[0]),
                        vertex(triangle.indices[1]),
                        vertex(triangle.indices[2]),
                    ) else {
                        continue;
                    };
                    scenery_polygons.push([a, b, c]);
                }
                let count = scenery_polygons.len() - start;
                if count > 0 {
                    let terrain = placement.node_kind == COLLIDABLE_MESH_KIND;
                    scenery.push(Target {
                        polygons: Some(PolygonRange {
                            start: start as u32,
                            count: count as u32,
                        }),
                        // Terrain: the kind the support query walks, and the kind
                        // an actor climbs rather than skirts where it is shallow.
                        // A face set contributes no support — kinds 2 and 7 have
                        // no third entry in the collider dispatch table.
                        contributes_support: terrain,
                        ..volume
                    });
                    if let Some(slot) = moved_by(instance.placement) {
                        world.path_tasks[slot].colliders.push(MovingCollider {
                            scenery: scenery.len() - 1,
                            points: baked_points(&instance.vertices),
                            polygons: Some((
                                start,
                                scenery_polygons[start..]
                                    .iter()
                                    .map(|polygon| {
                                        polygon.map(|v| {
                                            [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
                                        })
                                    })
                                    .collect(),
                            )),
                            grounded: grounded_sheet(instance.placement),
                        });
                    }
                }
            }
            // Whichever branch pushed a collider, it came from this placement.
            while scenery_keys.len() < scenery.len() {
                scenery_keys.push((
                    name.to_ascii_uppercase(),
                    placement.record.authored_instance_key,
                ));
                scenery_categories.push(u8::try_from(placement.record.flags & 0xF0).unwrap_or(0));
            }
            if let Some(plan) = level_plan(instance) {
                world.level_bodies.insert(
                    (
                        name.to_ascii_uppercase(),
                        placement.record.authored_instance_key,
                    ),
                    plan,
                );
            }
            world.bodies.insert(
                // Upper-cased, because that is the form a `PlacedStatic` carries
                // and a key that agrees in one place and not the other is a join
                // that silently finds nothing.
                (
                    name.to_ascii_uppercase(),
                    placement.record.authored_instance_key,
                ),
                BodySphere {
                    centre: volume.sphere_centre,
                    radius: volume.sphere_radius,
                },
            );
        }
        // What the load-time scan takes out of the world before anything is
        // drawn (`HIDDEN_AT_LOAD`).
        let hidden = |instance: &scene::SceneInstance| {
            resolved
                .placements
                .get(instance.placement)
                .is_some_and(|placement| hidden_at_load(placement.record.flags))
        };
        let mut triangles = Vec::with_capacity(assembled.triangle_count());
        for instance in assembled.instances.iter().filter(|i| !hidden(i)) {
            for triangle in &instance.triangles {
                if backdrop
                    && crate::sky::missing_backdrop_image(
                        triangle.surface_word,
                        bindings.resolve(triangle.surface_word).is_ok(),
                    )
                {
                    continue;
                }
                let vertex = |index: u32| -> Option<Vec3> {
                    // **No frame change.** Unlike a chassis part, which takes
                    // `chassis_model::to_world_axes` on top of this. See the module
                    // note for the measurement that chose it and how to revisit it.
                    let v: &MeshVertex = instance.vertices.get(index as usize)?;
                    Some(Vec3::new(v.x, v.y, v.z))
                };
                let (Some(a), Some(b), Some(c)) = (
                    vertex(triangle.indices[0]),
                    vertex(triangle.indices[1]),
                    vertex(triangle.indices[2]),
                ) else {
                    continue;
                };
                triangles.push(Triangle {
                    positions: [a, b, c],
                    albedo: albedo_for(triangle.class as u8),
                });
            }
        }

        // The same geometry as faces, bound to images. Built alongside rather
        // than derived from the triangles above, because fanning is lossy: the
        // run a face was submitted as is not recoverable from its pieces.
        let mut faces = Vec::new();
        // The backdrop's faces with no image, by the place in `faces` each
        // would have taken.
        let mut set_aside: Vec<(usize, Face)> = Vec::new();
        // The class 2 faces among them, by their place in `faces` (V12).
        let mut class2 = Vec::new();
        // And the class 0 and class 1 faces (E6).
        let mut palette = Vec::new();
        // Each instance's own run of faces, so a placement can be found in
        // the flat list again after the extend below.
        let mut instance_faces: Vec<std::ops::Range<usize>> = Vec::new();
        // Each instance's parts, by the run of `faces` each became: a face is
        // dropped when it is incomplete, so a part's run is counted as it is
        // pushed rather than carried over from the instance's own numbering.
        let mut instance_parts: Vec<Vec<(std::ops::Range<usize>, [f32; 3])>> = Vec::new();
        for (instance, shift) in assembled.instances.iter().zip(&face_shifts) {
            let first_face = faces.len();
            let mut pushed_before = Vec::with_capacity(instance.faces.len() + 1);
            let pair = resolved
                .placements
                .get(instance.placement)
                .map(|p| (name.to_ascii_uppercase(), p.record.authored_instance_key));
            let drawn = if hidden(instance) {
                &instance.faces[..0]
            } else {
                &instance.faces[..]
            };
            for face in drawn {
                pushed_before.push(faces.len());
                let binding = bindings.resolve(face.surface_word);
                let restored = (!backdrop && binding.is_err())
                    .then(|| restorer.image(face.surface_word, &mut world.images))
                    .flatten();
                // A backdrop face with no image draws nothing; it is built
                // all the same and set aside ([`MissionWorld::backdrop_omitted`]).
                let omitted = backdrop
                    && crate::sky::missing_backdrop_image(face.surface_word, binding.is_ok());
                if omitted {
                    let reason = binding.expect_err("missing backdrop image");
                    *unbound.entry(reason).or_insert(0) += 1;
                    world.backdrop_unbound.push((face.biased_channel, reason));
                }
                if !backdrop
                    && restored.is_none()
                    && options.omit_unbound_images
                    && crate::world_repairs::missing_world_image(face.surface_word, &binding)
                    && let Some((resource, key)) = pair.clone()
                {
                    *unbound.entry(Unbound::RegistryIdUnbound).or_insert(0) += 1;
                    let corners = face
                        .live_indices()
                        .iter()
                        .take(face.corners.min(MAX_FACE_CORNERS))
                        .map(|index| {
                            let v = instance.vertices.get(*index as usize)?;
                            Some([v.x + shift[0], v.y + shift[1], v.z + shift[2]])
                        })
                        .collect::<Option<Vec<_>>>()
                        .unwrap_or_default();
                    world
                        .omitted_images
                        .push(crate::world_repairs::OmittedImage {
                            resource,
                            key,
                            channel: face.biased_channel,
                            corners,
                        });
                    continue;
                }
                let mut out = Face {
                    positions: [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS],
                    texels: [[0.0; 2]; MAX_FACE_CORNERS],
                    corners: face.corners.min(MAX_FACE_CORNERS),
                    albedo: albedo_for(face.class as u8),
                    image: match binding {
                        Ok(slot) => image_index.get(slot).copied().flatten(),
                        Err(_) if restored.is_some() => restored,
                        // Counted above.
                        Err(_) if omitted => None,
                        Err(reason) => {
                            *unbound.entry(reason).or_insert(0) += 1;
                            None
                        }
                    },
                    // **Carried, because the channel is part of the
                    // normalisation and not only part of the binding.** The
                    // skydome's cloud sheet is the face this exists for; see
                    // `mercs_render::texture::ANIMATED_SKY_CHANNEL`.
                    channel: face.biased_channel,
                    texels_normalised: false,
                    ground_light: false,
                    depth_offset_steps: 0.0,
                    // World geometry takes no damage appearance.
                    damage_level: 0,
                    outline: None,
                    normal_corners: face.normal_corners,
                    palette_word: None,
                };
                let mut complete = true;
                for (corner, index) in face.live_indices().iter().take(out.corners).enumerate() {
                    let Some(v) = instance.vertices.get(*index as usize) else {
                        complete = false;
                        break;
                    };
                    out.positions[corner] =
                        Vec3::new(v.x + shift[0], v.y + shift[1], v.z + shift[2]);
                    out.texels[corner] = [f32::from(v.texel_u), f32::from(v.texel_v)];
                }
                if restored.is_some() {
                    restorer.adjust(&mut out);
                }
                if omitted {
                    if complete && out.corners >= 3 {
                        set_aside.push((faces.len(), out));
                    }
                } else if complete && out.corners >= 3 {
                    if crate::class2_faces::is_class2(face.surface_word) {
                        class2.push((faces.len(), face.surface_word));
                    }
                    if crate::palette_faces::is_palette_class(face.surface_word) {
                        palette.push((faces.len(), face.surface_word));
                    }
                    faces.push(out);
                }
            }
            pushed_before.push(faces.len());
            instance_parts.push(
                instance
                    .parts
                    .iter()
                    .map(|part| {
                        (
                            pushed_before[part.faces.start]..pushed_before[part.faces.end],
                            [part.pivot.x, part.pivot.y, part.pivot.z],
                        )
                    })
                    .collect(),
            );
            instance_faces.push(first_face..faces.len());
        }

        world.resources.push(WorldResource {
            name: name.clone(),
            placed,
            instances: assembled.instances.len(),
            triangles: triangles.len(),
            unresolved_geometry: assembled.unresolved_geometry(),
            backdrop,
        });
        if backdrop {
            // The node the original re-centres is the object's root, so its
            // authored origin is what a re-centred draw is measured from.
            if let Some(origin) = assembled
                .instances
                .first()
                .and_then(|instance| {
                    scene::placement_origins(resolved, scene::SCENE_BASIS)
                        .get(instance.placement)
                        .copied()
                })
                .flatten()
            {
                world.backdrop_origin = origin;
            }
            world.backdrop.extend(triangles);
            world
                .class2
                .add_backdrop(world.backdrop_faces.len(), &class2);
            world
                .palette_faces
                .add_backdrop(world.backdrop_faces.len(), &palette);
            let base = world.backdrop_faces.len();
            world.backdrop_omitted.extend(
                set_aside
                    .into_iter()
                    .map(|(place, face)| (base + place, face)),
            );
            world.backdrop_faces.extend(faces);
        } else {
            let base = world.faces.len();
            let origins = scene::placement_origins(resolved, scene::SCENE_BASIS);
            let frames = scene::world_matrices(resolved, SCENE_BASIS);
            for ((instance, range), parts) in assembled
                .instances
                .iter()
                .zip(&instance_faces)
                .zip(&instance_parts)
            {
                if range.is_empty() {
                    continue;
                }
                let Some(placement) = resolved.placements.get(instance.placement) else {
                    continue;
                };
                let pair = (
                    name.to_ascii_uppercase(),
                    placement.record.authored_instance_key,
                );
                if world.placement_faces.contains_key(&pair) {
                    continue;
                }
                world
                    .placement_faces
                    .insert(pair.clone(), (base + range.start)..(base + range.end));
                if let mercs_formats::bwd_scene::PlacementSpace::ParentInstance {
                    placement: parent,
                } = placement.space
                    && let Some(parent) = resolved.placements.get(parent)
                {
                    world
                        .placement_parents
                        .insert(pair.clone(), parent.record.authored_instance_key);
                }
                if let Some(Some(origin)) = origins.get(instance.placement) {
                    world.placement_origins.insert(pair.clone(), *origin);
                }
                if let Some(Some(frame)) = frames.get(instance.placement) {
                    world.placement_frames.insert(pair.clone(), rigid(frame));
                }
                let category = u8::try_from(placement.record.flags & 0xF0).unwrap_or(0);
                if !parts.is_empty() {
                    let wreck: Vec<WreckPart> = parts
                        .iter()
                        .enumerate()
                        .map(|(index, (run, pivot))| {
                            let run = (base + run.start)..(base + run.end);
                            WreckPart {
                                radius: reach_of(&faces, run.start - base..run.end - base),
                                faces: run,
                                pivot: *pivot,
                                category: if index == 0 {
                                    category
                                } else {
                                    THROWN_PART_CATEGORY
                                },
                            }
                        })
                        .collect();
                    let first = world.wreck_part_list.len();
                    world.wreck_part_list.extend(wreck);
                    world
                        .wreck_parts
                        .insert(pair.clone(), first..world.wreck_part_list.len());
                }
                world.placement_categories.insert(pair, category);
            }
            world.triangles.extend(triangles);
            world.class2.add_world(base, &class2);
            world.palette_faces.add_world(base, &palette);
            world.faces.extend(faces);
        }
    }
    // **The Aerotechs' launches and the DropShip's descent lowered with the
    // top** (`buz1_mesa`, W12).
    if world.buz1_mesa.lowered {
        world.buz1_mesa.paths = crate::buz1_mesa::lower_paths(&mut world.path_tasks);
    }
    world.unbound_faces = {
        let mut counted: Vec<(Unbound, usize)> = unbound.into_iter().collect();
        // Sorted by count so the dominant reason reads first, and by the
        // debug name for ties so the order is stable across runs.
        counted.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| format!("{a:?}").cmp(&format!("{b:?}")))
        });
        counted
    };
    // **A piece the slender pieces carry, drawn as it is** (`RULE` 113's
    // second step; the owner, 2026-12-06, of `mou1scn1`'s dish mount:
    // "Change it too"): a boxed piece whose closed mesh encloses a volume,
    // within reach of a slender piece's drawn corner, and resting on
    // neither the ground nor any other collider
    // ([`crate::slender_boxes::carried`]), collides as its drawn triangles
    // as a slender piece does; its box leaves the support for its upward
    // triangles. All are judged before any is changed.
    // The support boxes the drawn pieces take out, by their place before any
    // is taken out (`RULE` 113's carried pieces and `RULE` 120's).
    let mut dropped: Vec<usize> = Vec::new();
    if !world.slender_boxes.is_empty() {
        let carried: Vec<&Carriable> = carriable_pieces
            .iter()
            .filter(|piece| {
                crate::slender_boxes::carried(&crate::slender_boxes::rest(
                    piece.scenery,
                    &scenery,
                    &scenery_polygons,
                    &world.slender_boxes,
                ))
            })
            .collect();
        for piece in carried {
            let start = scenery_polygons.len();
            scenery_polygons.extend_from_slice(&piece.faces);
            scenery[piece.scenery].polygons = Some(PolygonRange {
                start: start as u32,
                count: piece.faces.len() as u32,
            });
            if let Some(slot) = piece.support {
                dropped.push(slot);
                support_polygons.extend(crate::slender_boxes::upward(&piece.faces));
            }
            world.slender_boxes.push(piece.scenery);
        }
        world.slender_boxes.sort_unstable();
    }
    // **A sealed piece drawn as it is** (`RULE` 120): each boxed piece whose
    // drawn shells are all sealed and whose box holds a wide free floor
    // ([`crate::sealed_boxes::selects`]), and that `RULE` 113 did not carry,
    // collides as its drawn triangles, each shell wound out, under its world
    // box as the root; its box leaves the support for its upward triangles.
    for piece in &sealed_pieces {
        if world.slender_boxes.contains(&piece.scenery) {
            continue;
        }
        let start = scenery_polygons.len();
        scenery_polygons.extend_from_slice(&piece.faces);
        scenery[piece.scenery].polygons = Some(PolygonRange {
            start: start as u32,
            count: piece.faces.len() as u32,
        });
        if let Some(slot) = piece.support {
            dropped.push(slot);
            support_polygons.extend(crate::slender_boxes::upward(&piece.faces));
        }
        world.sealed_boxes.push(piece.scenery);
    }
    // **A piece with an opening in the air drawn as it is** (`RULE` 123):
    // each boxed piece `crate::open_boxes::select` selects, and that `RULE`
    // 113 did not carry, collides as its drawn triangles, a sealed shell
    // wound out and an open one both ways, under its world box as the root;
    // its box leaves the support for the upward faces of its shells wound
    // out (an open shell's underside is not stood on).
    for (piece, support) in &open_pieces {
        if world.slender_boxes.contains(&piece.scenery) {
            continue;
        }
        let start = scenery_polygons.len();
        scenery_polygons.extend_from_slice(&piece.faces);
        scenery[piece.scenery].polygons = Some(PolygonRange {
            start: start as u32,
            count: piece.faces.len() as u32,
        });
        if let Some(slot) = piece.support {
            dropped.push(slot);
            support_polygons.extend_from_slice(support);
        }
        world.open_boxes.push(piece.scenery);
    }
    if !dropped.is_empty() {
        let mut slot = 0;
        support_boxes.retain(|_| {
            slot += 1;
            !dropped.contains(&(slot - 1))
        });
    }
    world.support = SupportSurface::new(support_boxes, support_polygons);
    world.scenery = scenery;
    world.scenery_polygons = scenery_polygons;
    world.scenery_keys = scenery_keys;
    world.scenery_categories = scenery_categories;
    world.restored = restorer.finish(&mut world.registry);
    world.crowns = crate::tower_crowns::apply(&mut world, archive, options.tower_crowns);
    world.image_names = crate::tower_crowns::image_names(archive, &world);
    if closure.first().is_some_and(|(scene, _)| {
        let name = scene.as_bytes();
        name.len() == 8
            && name[..3].eq_ignore_ascii_case(b"ran")
            && name[3].is_ascii_digit()
            && name[4..].eq_ignore_ascii_case(b"scn1")
    }) {
        crate::tower_crowns::generated_facades(&mut world);
    }
    world.face_tasks = crate::face_tasks::FaceTasks::bind(closure, &world.placement_faces);
    world
}

/// **How far each instance of one resource moves** under the realignment
/// (`world_repairs::REALIGNMENTS`), in world axes, zero for every instance
/// the table does not name and for every one when `options.realign` is off;
/// each moved placement is recorded in [`MissionWorld::realigned`].
///
/// The table's offset is in the model's own axes, so it is carried through
/// the instance's build scale and its placement's world matrix, less where
/// that matrix carries the model origin.
fn realign_shifts<'m>(
    world: &mut MissionWorld,
    resolved: &mercs_formats::bwd_scene::SceneResolution,
    assembled: &scene::AssembledScene,
    name: &str,
    options: AssembleOptions,
    backdrop: bool,
    model: impl Fn(u16) -> Option<(&'m str, &'m mesh::Mesh)>,
) -> Vec<[f32; 3]> {
    let none = vec![[0.0; 3]; assembled.instances.len()];
    if !options.realign || backdrop {
        return none;
    }
    let frames = scene::world_matrices(resolved, SCENE_BASIS);
    assembled
        .instances
        .iter()
        .map(|instance| {
            let frame = frames.get(instance.placement).copied().flatten()?;
            let id = u16::try_from(instance.geometry_id).ok()?;
            let (poly, mesh) = model(id)?;
            let offset = crate::world_repairs::realignment(poly, mesh)?;
            let scaled = [0, 1, 2].map(|a| f64::from(offset[a] * instance.build_scale[a]));
            let [x, y, z] = frame.transform_point(scaled);
            let [ox, oy, oz] = frame.transform_point([0.0; 3]);
            #[allow(clippy::cast_possible_truncation)]
            let shift = [(x - ox) as f32, (y - oy) as f32, (z - oz) as f32];
            let placement = resolved.placements.get(instance.placement)?;
            world.realigned.push(crate::world_repairs::Realigned {
                resource: name.to_ascii_uppercase(),
                key: placement.record.authored_instance_key,
                poly: poly.to_owned(),
                shift,
            });
            Some(shift)
        })
        .map(|shift| shift.unwrap_or([0.0; 3]))
        .collect()
}

/// Move a placed instance's vertices and part pivots by `shift`: everything
/// the world builds from it follows.
fn shift_instance(instance: &mut scene::SceneInstance, shift: [f32; 3]) {
    let mut moved = |v: &mut MeshVertex| {
        v.x += shift[0];
        v.y += shift[1];
        v.z += shift[2];
    };
    instance.vertices.iter_mut().for_each(&mut moved);
    for part in &mut instance.parts {
        moved(&mut part.pivot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(positions: [[f32; 3]; 3]) -> Triangle {
        Triangle {
            positions: positions.map(|p| Vec3::new(p[0], p[1], p[2])),
            albedo: [0, 0, 0],
        }
    }

    /// Audit step: 5 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_tri_fixture_holds() {
        // a_flat_triangle_answers_only_under_itself
        // A point inside a flat triangle reads that triangle's height, and a point
        // outside it reads nothing.
        {
            let world = MissionWorld {
                triangles: vec![tri([
                    [0.0, 500.0, 0.0],
                    [100.0, 500.0, 0.0],
                    [0.0, 500.0, 100.0],
                ])],
                ..MissionWorld::default()
            };
            assert_eq!(
                world.ground_height_at(10.0, 10.0, 10_000.0),
                Some(500.0),
                "a_flat_triangle_answers_only_under_itself"
            );
            assert_eq!(
                world.ground_height_at(90.0, 90.0, 10_000.0),
                None,
                "a_flat_triangle_answers_only_under_itself"
            );
        }
        // a_slope_interpolates
        // A sloped triangle interpolates rather than answering with a vertex.
        {
            let world = MissionWorld {
                triangles: vec![tri([
                    [0.0, 0.0, 0.0],
                    [100.0, 100.0, 0.0],
                    [0.0, 0.0, 100.0],
                ])],
                ..MissionWorld::default()
            };
            let height = world
                .ground_height_at(50.0, 10.0, 10_000.0)
                .expect("inside the triangle");
            assert!(
                (height - 50.0).abs() < 0.01,
                "a_slope_interpolates: height {height}"
            );
        }
        // the_highest_surface_below_the_query_wins
        // **The highest surface below the query wins, not the first one found.** A
        // bridge over a valley must answer with the bridge for something standing on
        // it, and with the valley floor for something underneath.
        {
            let world = MissionWorld {
                triangles: vec![
                    tri([[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 0.0, 100.0]]),
                    tri([[0.0, 900.0, 0.0], [100.0, 900.0, 0.0], [0.0, 900.0, 100.0]]),
                ],
                ..MissionWorld::default()
            };
            assert_eq!(
                world.ground_height_at(10.0, 10.0, 10_000.0),
                Some(900.0),
                "the_highest_surface_below_the_query_wins"
            );
            assert_eq!(
                world.ground_height_at(10.0, 10.0, 500.0),
                Some(0.0),
                "the_highest_surface_below_the_query_wins"
            );
        }
        // a_vertical_face_declines_rather_than_dividing_by_zero
        // **A wall contributes no ground height.** Seen from above it has no area, and
        // the barycentric solve would divide by zero rather than declining.
        {
            let world = MissionWorld {
                triangles: vec![tri([
                    [0.0, 0.0, 0.0],
                    [100.0, 0.0, 0.0],
                    [0.0, 1000.0, 0.0],
                ])],
                ..MissionWorld::default()
            };
            assert_eq!(
                world.ground_height_at(10.0, 0.0, 10_000.0),
                None,
                "a_vertical_face_declines_rather_than_dividing_by_zero"
            );
        }
        // the_backdrop_is_not_a_surface_to_stand_on
        // The backdrop is not ground. A dome whose rim reaches the floor would
        // otherwise answer for every point outside the map, and an actor walking off
        // the edge would find a surface where the world has none.
        {
            let world = MissionWorld {
                backdrop: vec![tri([
                    [-1.0e6, 0.0, -1.0e6],
                    [1.0e6, 0.0, -1.0e6],
                    [0.0, 0.0, 1.0e6],
                ])],
                ..MissionWorld::default()
            };
            assert_eq!(
                world.ground_height_at(0.0, 0.0, 10_000.0),
                None,
                "the_backdrop_is_not_a_surface_to_stand_on"
            );
            assert!(
                !world.is_empty(),
                "the_backdrop_is_not_a_surface_to_stand_on: it is still geometry, just not ground"
            );
        }
    }
}
