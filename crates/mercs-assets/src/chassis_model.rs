//! A chassis's drawable geometry, at one level of detail.
//!
//! A chassis `BWD` does not name its geometry: it carries a **placement** per
//! part, each referencing a `POLY` resource by id. So building a Mech's model is
//! the same walk the world scene takes, applied to a chassis resource instead of
//! a scene one — [`bwd_scene::resolve`] then [`crate::scene::assemble`].
//!
//! **Every level of detail is present at once.** A Timber Wolf resolves to 126
//! placements: 15 parts at each of five detail levels, plus 51 that carry no
//! triangles at all. Drawing them all would stack five models in the same space,
//! so a caller picks a level and this filters to it.
//!
//! Geometry comes out in **world axes**, so a caller only has to yaw it by the
//! actor's heading and move it to the actor's position. Which axes those are, and
//! why the conversion is not a no-op, is [`MODEL_TO_WORLD_YAW_DEGREES`].

use std::collections::{BTreeMap, HashMap};

use mercs_formats::bwd_scene::Matrix4;
use mercs_formats::{bwd, bwd_scene, poly, prj_directory};

use crate::mesh::{self, Basis, MeshVertex};
use crate::{lod, scene};

/// The detail level a client should ask for.
///
/// Lower is more detailed, and level 1 is the most detailed that every shipped
/// chassis actually carries. `lod`'s own documentation warns that a selector
/// taking the lowest digit present draws nothing for seven chassis, so this is a
/// deliberate floor rather than a guess.
pub const NEAREST_DETAIL_LEVEL: u8 = 1;

/// **The detail level a wreck is drawn at**: the death rebuilds the actor
/// from its second level (`0x1001E9DF(slot, 1)`), which the client draws a
/// destroyed actor at (`mercs-client`'s own `WRECK_DETAIL_LEVEL`, the same
/// value). A chassis with no second level draws its wreck with its first.
pub const WRECK_DETAIL_LEVEL: u8 = 2;

/// The part symbols a chassis gives its feet.
///
/// A part symbol is `<code><detail digit><part>` and only the `<part>` half is
/// stable across chassis, which is the same split [`ChassisModel::part_box`]
/// matches on. See [`ChassisModel::foot_parts`] for why this list is closed.
///
/// **Enumerated from the corpus, not guessed, and it is exactly symmetric**: a
/// sole (`FOOT`) and four toe positions — front, rear, lateral and back — each
/// appearing as a left and a right, with matching counts on both sides
/// (19/19, 50/50, 45/45, 4/4, 3/3). Nothing else in any walking model's part
/// list contains `FOOT` or `TOE`.
///
/// **And the ankle, added 2026-09-11, which is what left two chassis wrong.**
/// Three models carry an `ANKL` part — `strmcrow`, `warhawk` and `direwolf`,
/// which are the `DIREANIM` and `DIRANIM2` families — and on **all three the
/// ankle's geometry reaches the model's own floor at rest**, span `+0` upward,
/// exactly as far down as the toe. On those chassis the ankle is the heel and
/// the toe is only the front of the foot; every other walking model runs the
/// lower leg straight into its toes and has no ankle part at all.
///
/// Leaving it out grounded them on the toe tip alone and drove the heel up to
/// **74 units** underground, which is what
/// `corpus_foot_contact.rs`'s dip test recorded. All three also carry a toe, so
/// this adds no model to the set that names a foot part and the identity with
/// the vertical-channel set is unchanged. See
/// `docs/behavior/animation.md`.
pub const FOOT_PART_SUFFIXES: [&str; 12] = [
    "LFOOT", "RFOOT", "LFTOE", "RFTOE", "LRTOE", "RRTOE", "LLTOE", "RLTOE", "LBTOE", "RBTOE",
    "LANKL", "RANKL",
];

/// The yaw that takes a converted mesh from model axes into **world** axes.
///
/// Three bases are in play and all three are settled:
///
/// | Basis | Right | Up | Forward | Handedness |
/// | --- | --- | --- | --- | --- |
/// | authored `POLY` | `+X` | `+Y` | `+Z` | left |
/// | after [`Basis::RightHandedNegatedZ`] | `+X` | `+Y` | `−Z` | right |
/// | the simulation's world | `−X` | `+Y` | `+Z` | right |
///
/// The first row is [model-space chirality](../../../docs/reverse-engineering/model-space-chirality.md).
/// The third is the render convention `mercs-render` carries a projection test for:
/// facing `+Z`, `+X` is on the pilot's **left**.
///
/// A vector's authored components mean `x·right + y·up + z·forward`. Re-expressing
/// that in the world's axes, where right is `−X`, gives `(−x, y, z)`: the authored
/// basis maps to the world basis by **negating X alone**.
///
/// **The net conversion is therefore a reflection, and that is correct.** The two
/// frames have *opposite* handedness, so the change of basis between them must have
/// determinant `−1`. It does not mirror the object; it re-expresses the same object
/// in a frame of the other chirality. The chirality document's warning — negate Z,
/// do not negate X — is aimed at a target frame where `X` still means *right*, which
/// the world's does not.
///
/// This value is what [`to_world_axes`] contributes **on top of** the basis
/// conversion the mesh builder already applied, and the two compose to that single
/// negation of X.
///
/// **That composition is only true of the whole model since the placement
/// transform started taking the basis change too.** Before that, the vertices were
/// mapped by `diag(-1, 1, 1)` and the translations by `diag(-1, 1, -1)` — the same
/// authored quantity converted two different ways, which mirrored every part inside
/// its own local frame and then offset it in the unmirrored one. See
/// [`crate::scene::world_matrices`], which owns the fix and the corpus measurement
/// behind it.
///
/// **Why it looked like a leg problem, twice.** The disagreement is invisible on a
/// roughly symmetric torso and not on a reverse-jointed leg, so the symptom that
/// came back was "the shins are rotated the wrong way". Turning the model around
/// was a real and necessary fix and it was not this one; both were needed, and only
/// the second moved the feet.
pub const MODEL_TO_WORLD_YAW_DEGREES: f32 = 180.0;

/// Take one converted vertex into world axes.
///
/// Negates `X` and `Z`. Composed with the mesh builder's own negation of `Z` the net
/// effect on an authored vertex is `x → −x` alone, which is the frame change
/// [`MODEL_TO_WORLD_YAW_DEGREES`] derives.
#[must_use]
pub fn to_world_axes(vertex: MeshVertex) -> MeshVertex {
    MeshVertex {
        x: -vertex.x,
        y: vertex.y,
        z: -vertex.z,
        ..vertex
    }
}

/// Take a node's **frame** into world axes, the same conversion
/// [`to_world_axes`] applies to a vertex.
///
/// **A frame and the geometry it moves have to be in one basis**, and this is
/// the conversion that was missed. [`fire_origins`] already does it — with a
/// comment saying why — and [`ChassisModel::node_worlds`] did not, so every
/// node's pivot sat mirrored in `X` and `Z` against the part it owned. On 109
/// of 112 models. See [`ChassisModel::node_worlds`].
///
/// **It is a conjugation, not a left-multiply**, and that distinction is the
/// whole of it. [`crate::scene::world_matrices`] already returns
/// `B * W_authored * B` — it conjugates, so the frame it hands back expresses a
/// node's *own* axes in the mesh builder's basis too. Carrying it the rest of
/// the way therefore has to conjugate as well:
///
/// ```text
/// stored  = B W B          B = diag(1, 1, -1),  the mesh builder's
/// wanted  = N W N          N = diag(-1, 1, 1),  authored to world, net
/// M (B W B) M = (MB) W (BM) = N W N      M = diag(-1, 1, -1)
/// ```
///
/// so `out = M * stored * M`, which negates rows `0` and `2` **and** columns
/// `0` and `2`. Left-multiplying alone would move the pivot to the right place
/// and leave the node's own axes in the old basis — the pivots would look
/// fixed and the rotations would not be.
///
/// The channel's own rotation needs no conversion to match: `N R_x N = R_x`,
/// which is the chirality table's "kind 3, rotate X: as authored", and every
/// one of the corpus's 668 leg rotations is about `X`.
///
/// `M` has determinant `+1` — it is the 180-degree yaw of
/// [`MODEL_TO_WORLD_YAW_DEGREES`], not a reflection — so the result is still
/// rigid and `pose`'s transpose-inverse stays valid.
#[must_use]
pub fn frame_to_world_axes(matrix: &Matrix4) -> Matrix4 {
    const SIGN: [f64; 4] = [-1.0, 1.0, -1.0, 1.0];
    let mut out = *matrix;
    for (row, signs) in out.rows.iter_mut().enumerate() {
        for (column, cell) in signs.iter_mut().enumerate() {
            *cell *= SIGN[row] * SIGN[column];
        }
    }
    out
}

/// One chassis's triangles, in world axes.
#[derive(Debug, Clone)]
pub struct ChassisModel {
    /// Triangles as explicit vertex triples, so a caller needs no index walk.
    pub triangles: Vec<[MeshVertex; 3]>,
    /// The same geometry un-fanned, for a textured draw.
    ///
    /// A textured draw needs the face rather than its fan, because the
    /// per-polygon V rebasing is a property of the run being submitted; see
    /// [`crate::mesh::MeshFace`]. Both are kept because everything that measures
    /// this model — its box, its sphere, its parts — measures triangles.
    pub faces: Vec<ChassisFace>,
    /// Parts that contributed, for reporting.
    pub parts: usize,
    /// The POLY symbol of each contributing part, for reporting.
    pub part_names: Vec<String>,
    /// Which body section each contributing part falls off with, parallel
    /// to [`Self::part_names`]: zero-based over the eight locations in
    /// `mercs_sim::damage::BodyLocation`'s order, from the chassis's own
    /// `OBJL` tags, or `None` for a part no tag names — the decals, in the
    /// shipped archive, which stay on the wreck.
    ///
    /// The original's section-destruction handler throws every model node
    /// whose descriptor carries the destroyed section's tag; see
    /// `docs/formats/bwd-model-states.md`, *`OBJL` is a section tag*, and
    /// [`Self::section_parts`].
    pub part_sections: Vec<Option<u8>>,
    /// Which node moved each contributing part, parallel to [`Self::part_names`].
    ///
    /// Empty until the placement chain resolves; a model that fails to compose
    /// carries none. See [`PartNode`], and [`Self::parts_moved_by`] for the
    /// subtree walk a pose needs.
    pub part_nodes: Vec<PartNode>,
    /// Every placement's parent, by instance key — **including the nodes that
    /// carry no geometry of their own**.
    ///
    /// A bare articulation node is exactly the kind a limb hangs off, so a
    /// parent map built only from [`Self::part_nodes`] would break the chain at
    /// the first one and strand everything under it. This is the same reason
    /// `scene::assemble` composes every placement's matrix before binding any of
    /// them to geometry.
    pub node_parents: BTreeMap<i32, i32>,
    /// The parent a node's attachment **names** where this project's
    /// resolver did not find it registered, by node key.
    ///
    /// On every shipped chassis that is one node, key 1, naming key 0: key
    /// 0 is the `GP\0\0`'s top node, placed outside the model-state region,
    /// and the resolver keeps the two regions' keys apart, so key 1 degrades
    /// to a root ([`Self::node_parents`] leaves it out). The original hangs
    /// it under key 0 — the physical update moves the actor by writing key 0
    /// alone, and a destroyed Mech run into comes apart whole — which is
    /// what [`Self::scatter_throws`] walks.
    pub node_named_parents: BTreeMap<i32, i32>,
    /// Every placement's instance key, in chunk order, **once each** —
    /// geometry or not.
    ///
    /// **This is the attachment order.** The loader attaches each placement to
    /// its parent as it reads it, by prepending to the parent's first-child /
    /// next-sibling chain (`0x1005B0A8`: `child.sibling = parent.child;
    /// parent.child = child`), and the section-destruction thrower walks the
    /// chain last to first, which is this order; see
    /// [`Self::section_part_throws`]. A map keyed by instance key could not
    /// supply it, because key order is not chunk order.
    ///
    /// Once each because a chassis's five model states are five appearances of
    /// the same tree with the same keys, and the runtime tree at any one
    /// detail level has each node once.
    pub node_order: Vec<i32>,
    /// The section every tagged node falls off with, by node key — geometry
    /// or not — from the chassis's `OBJL` tags, zero-based. The per-part view
    /// is [`Self::part_sections`]; this one is kept because a node with no
    /// geometry at the drawn level can still carry a tag, and the thrower
    /// reads the tag on the node.
    pub node_sections: BTreeMap<i32, u8>,
    /// Every placement's authored category nibble (`flags & 0xF0`), by node
    /// key. The per-node throw reads it from the node descriptor (`+0x02`):
    /// a node of category [`THROWABLE_CATEGORY`] is thrown with a mover
    /// whether or not it is tagged. See `docs/formats/bwd-objects.md`.
    pub node_categories: BTreeMap<i32, u8>,
    /// Each node's **whole** descriptor halfword at `+0x02`, of which
    /// [`ChassisModel::node_categories`] is the `0xF0` nibble.
    ///
    /// Kept because the per-face surface filter reads more of it than the
    /// kind: `0x1001B48B` tests bit `0x400` on a class-4 face and returns the
    /// surface word untouched when it is set, which is what decides whether
    /// the face reaches the filter's tail and takes an alpha from its
    /// authored mid-nibble. See `docs/behavior/cockpit.md`.
    pub node_flags: BTreeMap<i32, u32>,
    /// The node keys the chassis's `THNG` markers register, in chunk order,
    /// rebased. The original claims the first two at spawn as the actor's body
    /// nodes (`movement->[0xD90]`, `+0xD94`): across the shipped chassis the
    /// torso node and the arm or shoulder mount. See [`Self::landing_nodes`].
    pub thing_nodes: Vec<i32>,
    /// Every placement's world matrix, by node key — geometry or not.
    ///
    /// **A pose needs these as a basis, not as a transform to re-apply.** The
    /// vertices in [`Self::triangles`] already carry them, so a rotation `R`
    /// authored in a node's own frame becomes `world * R * world_inverse` in
    /// model space. Bare articulation nodes are included because an animated
    /// node need not own geometry — an arm mount is exactly that.
    ///
    /// **In world axes, like [`Self::triangles`] and unlike the resolver that
    /// produces them.** `scene::world_matrices` works in the mesh builder's
    /// basis; [`frame_to_world_axes`] carries each one the rest of the way.
    /// Without it a pivot sits mirrored in `X` and `Z` against the geometry it
    /// owns, which is a hinge in the wrong place — and the error is exactly
    /// twice the pivot's `Z`, so it is invisible on a chassis whose leg joints
    /// sit near the centre line and ruinous on one whose do not. A pivot
    /// belongs inside its own part's box, and
    /// `mercs-assets/tests/integration/corpus_part_nodes.rs` asserts that it is.
    pub node_worlds: BTreeMap<i32, Matrix4>,
    /// The namespace rebase every one of this chassis's node keys carries.
    ///
    /// **A `TSK\0` animation binding names the *authored* key, not this one.**
    /// A Jenner's bindings say `1`, `4`, `5` and so on; the placements resolve
    /// to `0x10001`, `0x10004`, `0x10005`, because the loader rebases each key
    /// by the enclosing namespace. Matching a track to its geometry without
    /// adding this back finds nothing, silently — the binding is simply inert.
    ///
    /// One value because a chassis carries exactly one `MON\0` namespace. A
    /// model whose placements disagree would be a finding; see
    /// [`Self::node_namespace_split`].
    pub node_namespace_base: i32,
    /// Whether the placements disagreed about the namespace base.
    ///
    /// False for every shipped chassis. Reported rather than enforced.
    pub node_namespace_split: bool,
    /// Each contributing part's own box, parallel to [`Self::part_names`].
    ///
    /// **The whole model's box cannot answer a question about one part.** A
    /// chassis is authored as named components — hips, head, windshield, two
    /// arms — and a caller that wants a height for one of them, rather than for
    /// the silhouette, has to measure that component. See [`Self::part_box`].
    pub part_bounds: Vec<Aabb>,
    /// Lowest and highest `y` any vertex reaches.
    ///
    /// **A composed chassis model stands on its own origin.** A Timber Wolf spans
    /// `1..1156`, so `feet_offset` is about zero and a caller's lift is a no-op. It
    /// is kept because it is derived rather than assumed: before the placement chain
    /// was composed the same model spanned `-532..623` and the lift was doing real
    /// work, and a chassis that fails to compose would need it again.
    pub min_y: f32,
    pub max_y: f32,
    /// The model's axis-aligned bounding box in its own frame.
    ///
    /// **This is the volume the original sweeps a projectile against.** Its
    /// collider reads six floats from the object and runs a slab test on them, and
    /// those floats are the box of the model's *world-space* vertices, refreshed
    /// whenever the node transforms. See
    /// `docs/behavior/weapons-and-projectiles.md`.
    pub bounds: Aabb,
    /// The bounding sphere the original's broad phase gates on.
    ///
    /// Built the way the original builds it at `0x10003EFA`: the centre is the
    /// **midpoint of the vertex box** and the radius is the exact greatest distance
    /// from that centre to any vertex — not the box's half-diagonal, which would be
    /// larger. It encloses the model but not necessarily the box.
    pub sphere_centre: [f32; 3],
    pub sphere_radius: f32,
    /// Where a shot leaves this chassis, per body location, in world axes and
    /// relative to the model's own origin.
    ///
    /// **Authored, not derived.** A chassis carries one `POFO` chunk per body
    /// location naming the placement that is that location's fire origin, and the
    /// original stores the named node on the firing object before it creates a
    /// projectile. See [`fire_origins`] and
    /// `docs/behavior/weapons-and-projectiles.md`.
    ///
    /// Indexed by the `MEK` record's own body-location order, zero-based: head,
    /// left torso, centre torso, right torso, left arm, right arm, left leg,
    /// right leg. `None` where the chassis authors no origin for that location,
    /// which every Mech-shaped chassis does for none of them and a building does
    /// for all eight.
    pub fire_origins: [Option<[f32; 3]>; FIRE_ORIGIN_COUNT],
    /// The node each fire origin is, by rebased instance key, parallel to
    /// [`Self::fire_origins`] — so a caller can walk its parent chain
    /// ([`Self::fire_origin_chain`]) and ask what it hangs off.
    pub fire_origin_nodes: [Option<i32>; FIRE_ORIGIN_COUNT],
    /// Where the chassis's **aim node** sits, in world axes and relative to
    /// the model's own origin: the node the `EYEO` marker names, which the
    /// original stores on the actor's object at `+0x44`. Every shot's
    /// direction is read from that node's facing, and **the cockpit camera
    /// sits on it** — the view fill takes its position from the node's
    /// world matrix (`0x100235E1`). `None` where the chassis authors no
    /// `EYEO`, as scenery does. See [`fire_origins`] and
    /// `docs/formats/bwd-model-states.md`, *`EYEO` is the aim node*.
    pub eye_origin: Option<[f32; 3]>,
    /// The aim node itself, by rebased instance key, parallel to
    /// [`Self::eye_origin`] — so a caller can walk its chain
    /// ([`Self::eye_chain`]) and ask what it hangs off.
    pub eye_node: Option<i32>,
    /// Where every placement sits in the chassis's frame, in world axes, by
    /// rebased instance key, **first registration wins** — the most detailed
    /// level's, the one the fire origins are read from and the one drawn at
    /// [`NEAREST_DETAIL_LEVEL`]. [`Self::node_worlds`] is filled in chunk
    /// order with the last appearance of a key winning, which on a chassis
    /// whose levels place a node differently is the coarsest level's: a
    /// Timber Wolf's head node sits 91 higher and 174 further forward here
    /// than there. See [`Self::node_origin`].
    pub node_origins: BTreeMap<i32, [f32; 3]>,
}

/// One face of a chassis, with its corners already in world axes.
///
/// Corners are explicit rather than indices, matching
/// [`ChassisModel::triangles`], because a chassis composes several placements
/// into one model and an index into any one of their vertex arrays is
/// meaningless afterwards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChassisFace {
    pub corners: [MeshVertex; mesh::MAX_FACE_INDICES],
    pub corner_count: usize,
    /// The raw surface word, which is the only thing in the record that reaches
    /// an image.
    pub surface_word: u16,
    pub class: mercs_formats::poly::SurfaceClass,
    /// The corners the face's normal is taken from; see
    /// [`mesh::normal_corners`].
    pub normal_corners: [u8; 3],
}

/// Which scene node moved a run of this model's geometry, and where that node is.
///
/// **This is the association the original never loses and this project used to
/// throw away.** The original keeps one parts block per node and re-skins it
/// from `node + 0x3C` whenever the transform version moves, so a pose written by
/// the animation evaluator reaches the screen with no further work. This model
/// bakes its geometry at load instead, which is right for a Mech that never
/// articulates and useless for one that does — a correct evaluator would render
/// a rigid Mech, because nothing would record which vertices the moving node
/// owns.
///
/// Keeping the ranges and the node identity restores it without changing what a
/// non-animating caller sees: [`ChassisModel::triangles`] and
/// [`ChassisModel::faces`] are untouched, and these index into them.
///
/// See `docs/reverse-engineering/node-transform-readers.md` and
/// `docs/behavior/animation.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct PartNode {
    /// Index into the scene resolution's placements.
    pub placement: usize,
    /// The node instance key, which is what a `TSK\0` animation binding names.
    ///
    /// A binding's left-hand side is this number, so matching a track to the
    /// geometry it moves is a lookup on this field. See
    /// `docs/formats/anim.md`.
    pub node_key: i32,
    /// The parent's instance key, or `None` for a root or an unresolved parent.
    pub parent_key: Option<i32>,
    /// Half-open range into [`ChassisModel::triangles`].
    pub triangles: core::ops::Range<usize>,
    /// Half-open range into [`ChassisModel::faces`].
    pub faces: core::ops::Range<usize>,
}

/// Body locations a chassis can author a fire origin for.
///
/// Re-exported from the crate that specifies the chunk: the firing object carries
/// an array of exactly this many scene-node pointers, cleared entry by entry when
/// the object is constructed, and a weapon selects one of them by the body location
/// its critical slot put it in.
pub use bwd_scene::FIRE_ORIGIN_COUNT;

/// One node a section's destruction detaches. See
/// [`ChassisModel::section_part_throws`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartThrow {
    /// The node's instance key, which is what a runtime tracks so a node
    /// thrown once is not thrown again by a later section.
    pub node: i32,
    /// The node's geometry at this model's level, as an index into
    /// [`ChassisModel::part_nodes`], or `None` for a node that draws nothing.
    pub part: Option<usize>,
    /// Where the body is thrown from, in the model's own axes, unlifted: the
    /// centre of the part's own box, or the node's position for a bare node.
    pub centre: [f32; 3],
    /// Half the part's box diagonal, which the debris mover lands on; zero
    /// for a bare node.
    pub radius: f32,
    /// Half the part's own box on each axis, in the model's axes, which a
    /// hit resolver sweeps a shot's line against; zero for a bare node.
    pub half_extents: [f32; 3],
    /// Whether the node gets a body with a mover, or is only removed. The
    /// per-node throw gives a mover to a tagged node or one of category
    /// [`THROWABLE_CATEGORY`] and finishes any other at once (`0x10014D05`,
    /// `0x10014D6A`).
    pub flies: bool,
}

/// One of the two body nodes the physical update tests against the ground.
/// See [`ChassisModel::landing_nodes`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LandingNode {
    /// The node's own position in the model's axes, unlifted.
    pub position: [f32; 3],
    /// The bounding-sphere radius of the node's geometry; zero for a bare
    /// node.
    pub radius: f32,
}

/// The authored category nibble whose nodes the per-node throw finishes
/// without a mover, whatever their tag (`0x10014CFD`–`0x10014D05`, then
/// `0x10014D6A`). It used to be read as the category that flies; see
/// `ChassisModel::push_throw`.
///
/// In the shipped chassis it is what the bare muzzle and mount nodes carry
/// (1,027 of 1,028 untagged bare nodes), plus ten untagged parts; the 209
/// untagged decals and logos are category zero and are removed without a
/// body too. Measured by `corpus_section_tags.rs`.
pub const THROWABLE_CATEGORY: u8 = 0x70;

/// The authored category nibble the frame's **cockpit pass** selects.
///
/// The load-time scan `0x1001BD1E` walks the world list and keeps the one
/// object descriptor whose `+0x02` carries it into `[0x100A6750]`; frame
/// pass 7 (`0x1001C0E0`) then draws that descriptor's node tree with the
/// near distance at `8.0`, the fog off and a cull that tests the hidden bit
/// alone. The ordinary passes' cull rejects the same descriptor while the
/// cockpit is on, so it is drawn once, there. See
/// `docs/reverse-engineering/frame-draw-reach.md`.
pub const COCKPIT_CATEGORY: u8 = 0xA0;

/// The detail level the cockpit is authored at.
///
/// **Measured, not chosen.** Every one of the 65 category-[`COCKPIT_CATEGORY`]
/// objects in the archive is a placement in a chassis's **fifth** model state
/// and none is anywhere else: 61 are the state's `_HEAD` part, two its `_BODY`
/// and two its `_MAIN`. So the fifth `REPR` slot is the chassis as its own
/// pilot sees it, and the part that is the head from outside is the cockpit
/// from inside — which is why the archive holds no separate cockpit model and
/// why no scene places one. `corpus_cockpit.rs` asserts the census.
pub const COCKPIT_DETAIL_LEVEL: u8 = 5;

/// An axis-aligned box, as the collider's six floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Default for Aabb {
    fn default() -> Self {
        Self {
            min: [0.0; 3],
            max: [0.0; 3],
        }
    }
}

/// The axis-aligned box of a run of triangles.
///
/// Shared by the whole model and by each of its parts, so a part's box and the
/// silhouette's are measured the same way and cannot drift.
fn measure_box(triangles: &[[MeshVertex; 3]]) -> Aabb {
    if triangles.is_empty() {
        return Aabb::default();
    }
    let mut min = [f32::MAX; 3];
    let mut max = [f32::MIN; 3];
    for face in triangles {
        for vertex in face {
            let point = [vertex.x, vertex.y, vertex.z];
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
    }
    Aabb { min, max }
}

impl Aabb {
    /// The box's centre.
    #[must_use]
    pub fn centre(&self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }

    /// Half the box's size on each axis.
    #[must_use]
    pub fn half_extents(&self) -> [f32; 3] {
        [
            (self.max[0] - self.min[0]) * 0.5,
            (self.max[1] - self.min[1]) * 0.5,
            (self.max[2] - self.min[2]) * 0.5,
        ]
    }

    /// Whether the box has no volume, which an empty model produces.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.min[0] >= self.max[0] && self.min[1] >= self.max[1] && self.min[2] >= self.max[2]
    }
}

impl Default for ChassisModel {
    fn default() -> Self {
        Self {
            triangles: Vec::new(),
            faces: Vec::new(),
            parts: 0,
            part_names: Vec::new(),
            part_sections: Vec::new(),
            part_nodes: Vec::new(),
            node_parents: BTreeMap::new(),
            node_named_parents: BTreeMap::new(),
            node_order: Vec::new(),
            node_sections: BTreeMap::new(),
            node_categories: BTreeMap::new(),
            node_flags: BTreeMap::new(),
            thing_nodes: Vec::new(),
            node_worlds: BTreeMap::new(),
            node_namespace_base: 0,
            node_namespace_split: false,
            part_bounds: Vec::new(),
            min_y: 0.0,
            max_y: 0.0,
            bounds: Aabb::default(),
            sphere_centre: [0.0; 3],
            sphere_radius: 0.0,
            fire_origins: [None; FIRE_ORIGIN_COUNT],
            fire_origin_nodes: [None; FIRE_ORIGIN_COUNT],
            eye_origin: None,
            eye_node: None,
            node_origins: BTreeMap::new(),
        }
    }
}

impl ChassisModel {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// The parts a body section's destruction throws, as indices into
    /// [`Self::part_nodes`]: every part whose `OBJL` tag names the section.
    #[must_use]
    pub fn section_parts(&self, section: u8) -> Vec<usize> {
        self.part_sections
            .iter()
            .enumerate()
            .filter(|(_, tagged)| **tagged == Some(section))
            .map(|(index, _)| index)
            .collect()
    }

    /// The box around a section's parts, in the model's own axes, or `None`
    /// for a section no part is tagged with.
    #[must_use]
    pub fn section_box(&self, section: u8) -> Option<Aabb> {
        let mut union: Option<Aabb> = None;
        for part in self.section_parts(section) {
            let bounds = self.part_bounds.get(part)?;
            if bounds.is_empty() {
                continue;
            }
            union = Some(match union {
                None => *bounds,
                Some(so_far) => Aabb {
                    min: [
                        so_far.min[0].min(bounds.min[0]),
                        so_far.min[1].min(bounds.min[1]),
                        so_far.min[2].min(bounds.min[2]),
                    ],
                    max: [
                        so_far.max[0].max(bounds.max[0]),
                        so_far.max[1].max(bounds.max[1]),
                        so_far.max[2].max(bounds.max[2]),
                    ],
                },
            });
        }
        union
    }

    /// Where a section's parts are thrown from, in the model's own axes: the
    /// centre of [`Self::section_box`], with half its diagonal as the radius
    /// the mover lands on. `None` for an untagged section.
    #[must_use]
    pub fn section_throw_point(&self, section: u8) -> Option<([f32; 3], f32)> {
        let bounds = self.section_box(section)?;
        let centre = [
            (bounds.min[0] + bounds.max[0]) / 2.0,
            (bounds.min[1] + bounds.max[1]) / 2.0,
            (bounds.min[2] + bounds.max[2]) / 2.0,
        ];
        let radius = ((bounds.max[0] - bounds.min[0]).powi(2)
            + (bounds.max[1] - bounds.min[1]).powi(2)
            + (bounds.max[2] - bounds.min[2]).powi(2))
        .sqrt()
            / 2.0;
        Some((centre, radius))
    }

    /// What a section's destruction detaches from the Mech, one entry per
    /// node, **in the order the original throws them**, which is the order
    /// their random throws are drawn in.
    ///
    /// The thrower `0x1005B528(node, section)` handles a node's later siblings
    /// first and then the node: a node tagged with the section has its whole
    /// subtree thrown (`0x10014E39`) and then itself (`0x10014CD0`); any other
    /// node is searched. Since the loader prepends children
    /// ([`Self::node_order`]), siblings are handled in attachment order and the
    /// search is depth-first. The subtree throw recurses into a node's first
    /// child, then its next sibling, then throws the node, so for a node with
    /// children `a_1..a_k` in attachment order it yields the descendants of
    /// `a_k`, then of `a_{k-1}`, … then of `a_1`, and then `a_1, a_2, …, a_k`
    /// themselves — descendants before their parents, the last-attached
    /// child's first.
    ///
    /// **A child inside a thrown subtree comes off with it whatever its own
    /// tag says**, because it is detached with its parent; and the per-node
    /// throw gives a mover only to a node that is tagged or whose category is
    /// [`THROWABLE_CATEGORY`] — anything else in the subtree is detached and
    /// finished at once, with no body and no draws. Both are reported through
    /// [`PartThrow::flies`]. A node with no geometry at this model's level is
    /// still listed, with no part, because the original gives it a mover of
    /// its own: an Atlas's muzzle markers are category `0x70` nodes under its
    /// arms.
    ///
    /// **Which sections reach the thrower is the runtime's** — the handler
    /// throws for arms, legs and the centre torso only — so this answers for
    /// every section and a caller asks for the ones the handler throws.
    #[must_use]
    pub fn section_part_throws(&self, section: u8) -> Vec<PartThrow> {
        let mut thrown = Vec::new();
        for &key in &self.node_order {
            if self.parent_of(key).is_none() {
                self.search_throws(key, section, 0, &mut thrown);
            }
        }
        thrown
    }

    /// What a destroyed actor's **scatter** detaches, one entry per node, in
    /// the order the original throws them: the whole model, from the top
    /// node down.
    ///
    /// `0x1003551A` — reached when something runs into a wreck, or a wreck
    /// still in the air meets something or lands hard — calls
    /// `0x10014E39(obj->[0x40], 0x1001F411, 0x3E7)`: the subtree throw from
    /// the `GP\0\0`'s top node, key 0, with a section argument that is not
    /// zero. So every node comes off in the subtree throw's order (see
    /// [`Self::section_part_throws`]), the top node last; a tagged node that
    /// is not of category `0x70` flies, and every other node — the top node,
    /// the muzzle markers, the untagged decals — is finished at once
    /// (`0x10014CD0`, [`PartThrow::flies`]). Nothing of the actor is left
    /// standing.
    ///
    /// Key 1 is walked as key 0's child, as its attachment names it; see
    /// [`Self::node_named_parents`].
    #[must_use]
    pub fn scatter_throws(&self) -> Vec<PartThrow> {
        let top = self.node_namespace_base;
        let mut thrown = Vec::new();
        if self.node_order.contains(&top) {
            self.scatter_subtree(top, 0, &mut thrown);
            self.push_throw(top, &mut thrown);
        } else {
            for &key in &self.node_order {
                if self.scatter_parent_of(key).is_none() {
                    self.scatter_subtree(key, 0, &mut thrown);
                    self.push_throw(key, &mut thrown);
                }
            }
        }
        thrown
    }

    /// A node's parent for the scatter: the resolved one, or the one its
    /// attachment names.
    fn scatter_parent_of(&self, key: i32) -> Option<i32> {
        self.parent_of(key).or_else(|| {
            self.node_named_parents
                .get(&key)
                .copied()
                .filter(|parent| *parent != key)
        })
    }

    /// [`Self::subtree_throws`] over [`Self::scatter_parent_of`].
    fn scatter_subtree(&self, key: i32, depth: usize, thrown: &mut Vec<PartThrow>) {
        if depth > MAX_ATTACHMENT_DEPTH {
            return;
        }
        let children: Vec<i32> = self
            .node_order
            .iter()
            .copied()
            .filter(|child| self.scatter_parent_of(*child) == Some(key))
            .collect();
        for &child in children.iter().rev() {
            self.scatter_subtree(child, depth + 1, thrown);
        }
        for &child in &children {
            self.push_throw(child, thrown);
        }
    }

    /// A node's parent, or `None` for a root or the archive's one
    /// self-parenting record.
    fn parent_of(&self, key: i32) -> Option<i32> {
        self.node_parents
            .get(&key)
            .copied()
            .filter(|parent| *parent != key)
    }

    /// A node's children in attachment order.
    fn children_of(&self, key: i32) -> impl Iterator<Item = i32> + '_ {
        self.node_order
            .iter()
            .copied()
            .filter(move |child| self.parent_of(*child) == Some(key))
    }

    /// `0x1005B528` at one node: throw its subtree and itself if it is tagged
    /// with the section, else search its children.
    fn search_throws(&self, key: i32, section: u8, depth: usize, thrown: &mut Vec<PartThrow>) {
        if depth > MAX_ATTACHMENT_DEPTH {
            return;
        }
        if self.node_sections.get(&key) == Some(&section) {
            self.subtree_throws(key, depth, thrown);
            self.push_throw(key, thrown);
        } else {
            for child in self.children_of(key) {
                self.search_throws(child, section, depth + 1, thrown);
            }
        }
    }

    /// `0x10014E39` over a node's children: every descendant, the
    /// last-attached child's subtree first, then the children in attachment
    /// order.
    fn subtree_throws(&self, key: i32, depth: usize, thrown: &mut Vec<PartThrow>) {
        if depth > MAX_ATTACHMENT_DEPTH {
            return;
        }
        let children: Vec<i32> = self.children_of(key).collect();
        for &child in children.iter().rev() {
            self.subtree_throws(child, depth + 1, thrown);
        }
        for &child in &children {
            self.push_throw(child, thrown);
        }
    }

    /// `0x10014CD0` at one node: a body with a mover for a tagged node that is
    /// not of category `0x70`, a detach-and-finish for anything else.
    ///
    /// **Corrected 2026-09-18.** This flew a `0x70` node and a tagged one. The
    /// branch at `0x10014CF9`–`0x10014D6E` marks a `0x70` node — and, in a
    /// section throw, an untagged one — at `0x10014D2E` and finishes every
    /// marked node at `0x10014D70`; only an unmarked node reaches the mover
    /// at `0x10014D91`. On the shipped chassis the difference is the bare
    /// muzzle and mount markers, which drew nothing either way and no longer
    /// take a mover's six Gaussian draws, and ten untagged `0x70` parts,
    /// which no longer fly.
    fn push_throw(&self, key: i32, thrown: &mut Vec<PartThrow>) {
        let flies = self.node_sections.contains_key(&key)
            && self.node_categories.get(&key) != Some(&THROWABLE_CATEGORY);
        let part = self.part_nodes.iter().position(|part| part.node_key == key);
        let (centre, radius, half_extents) =
            match part.and_then(|index| self.part_bounds.get(index)) {
                Some(bounds) if !bounds.is_empty() => {
                    let half = bounds.half_extents();
                    (
                        bounds.centre(),
                        (half[0] * half[0] + half[1] * half[1] + half[2] * half[2]).sqrt(),
                        half,
                    )
                }
                _ => {
                    // A node with no geometry is thrown from where it sits.
                    let at = self
                        .node_worlds
                        .get(&key)
                        .map_or([0.0; 3], |world| world.transform_point([0.0; 3]));
                    #[allow(clippy::cast_possible_truncation)]
                    ([at[0] as f32, at[1] as f32, at[2] as f32], 0.0, [0.0; 3])
                }
            };
        thrown.push(PartThrow {
            node: key,
            part,
            centre,
            radius,
            half_extents,
            flies,
        });
    }

    /// The two body nodes the physical update tests against the ground: the
    /// first two `THNG` registrations, each as its node's own position in the
    /// model's axes and the bounding-sphere radius of the geometry at that
    /// node — the greatest vertex distance from its box's midpoint, as
    /// `0x10003EFA` measures a model — or zero for a node with no geometry at
    /// this level. `None` where the chassis registers fewer.
    ///
    /// The pass reads the node's position (`0x1005A74F`) and the radius of
    /// its descriptor's model (`0x10003C5E`) and asks whether the position
    /// less half the radius has reached the support under it; a legged
    /// Mech's fall ends on the first node that has. See
    /// `docs/behavior/mech-movement.md`, *The topple*.
    #[must_use]
    pub fn landing_nodes(&self) -> [Option<LandingNode>; 2] {
        let mut nodes = [None; 2];
        for (slot, key) in nodes.iter_mut().zip(&self.thing_nodes) {
            let Some(world) = self.node_worlds.get(key) else {
                continue;
            };
            let at = world.transform_point([0.0; 3]);
            let radius = self
                .part_nodes
                .iter()
                .position(|part| part.node_key == *key)
                .map_or(0.0, |index| self.part_sphere_radius(index));
            #[allow(clippy::cast_possible_truncation)]
            let position = [at[0] as f32, at[1] as f32, at[2] as f32];
            *slot = Some(LandingNode { position, radius });
        }
        nodes
    }

    /// One part's bounding-sphere radius, measured as the original measures a
    /// model at `0x10003EFA`: the greatest distance from the midpoint of the
    /// part's vertex box to any of its vertices.
    #[must_use]
    pub fn part_sphere_radius(&self, index: usize) -> f32 {
        let (Some(part), Some(bounds)) = (self.part_nodes.get(index), self.part_bounds.get(index))
        else {
            return 0.0;
        };
        let centre = bounds.centre();
        let mut furthest = 0.0f32;
        for face in &self.triangles[part.triangles.clone()] {
            for vertex in face {
                let offset = [
                    vertex.x - centre[0],
                    vertex.y - centre[1],
                    vertex.z - centre[2],
                ];
                furthest = furthest
                    .max(offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]);
            }
        }
        furthest.sqrt()
    }

    /// How far to lift the model so its lowest point rests at the actor's origin.
    #[must_use]
    pub fn feet_offset(&self) -> f32 {
        -self.min_y
    }

    /// The parts that carry this chassis's feet, as indices into
    /// [`Self::part_names`].
    ///
    /// **This stands in for the two authored foot nodes the original keeps at
    /// `actor->[0xD90]` and `actor->[0xD94]`.** How the original picks them is
    /// not recovered; what is recovered is that it asks the ground query under
    /// each of them and moves the body onto its legs when neither is down. See
    /// `docs/behavior/mech-movement.md`.
    ///
    /// The suffix rule is corpus-verified rather than guessed. Over all 112
    /// models that bind a walk cycle, **the set that names a foot part and the
    /// set that binds a vertical root channel are the same 63 models** — no
    /// model has one without the other, and the other 49 are the aircraft,
    /// hover, tank and truck families, which neither walk nor translate. A
    /// chassis names two, four or eight of them.
    #[must_use]
    pub fn foot_parts(&self) -> Vec<usize> {
        self.part_names
            .iter()
            .enumerate()
            .filter(|(_, name)| {
                crate::lod::parse(name).is_some_and(|detail| {
                    FOOT_PART_SUFFIXES
                        .iter()
                        .any(|suffix| detail.part.eq_ignore_ascii_case(suffix))
                })
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// The node the torso articulation drives — **"one model child"**.
    ///
    /// The physical update sends `(pitch, yaw, roll)` to a single child of the
    /// actor's model, and
    /// `docs/behavior/articulated-controls-and-jump-jets.md` records that
    /// arrangement as confirmed while leaving *which* child as model-format
    /// work. This is that work, done from the archive.
    ///
    /// **The rule is: the ancestor of the cockpit that hangs directly off the
    /// hips.** Walk up from the `_HEAD` part, or from `WINSH` on a chassis that
    /// has no head, and take the last node before the root.
    ///
    /// **It is corpus-verified against an independent identification.** 37 of
    /// the 112 models that bind a walk cycle also bind a `Rotate(Y)` channel,
    /// and a torso yaw is exactly what such a channel is; on **all 37 the two
    /// agree, with no disagreements**. The rule then extends to 68 further
    /// models that carry no yaw track, leaving 7 with neither: the tanks and
    /// vehicles, which have no torso, and `CICADA`, whose model **root** is its
    /// body — `CC1_HEAD` is node 1 with the legs hanging off it. Twisting that
    /// would twist the legs with it, so the rule requires the torso to be a
    /// child of the hips and [`Self::named_torso_node`] returns `None` there
    /// rather than the root. (This function, which prefers the registration
    /// below, returns the root on `CICADA` and leaves only `VEHICLEA` with
    /// neither; `corpus_part_nodes` pins both.)
    ///
    /// Returns the **authored** key, the one a `TSK\0` binding and a
    /// [`crate::pose::Channel`] name, not the rebased instance key.
    ///
    /// **The chassis's first `THNG` registration wins where it has one**,
    /// because that is the node the original turns: the constructor takes it
    /// into `+0xD90` (`0x10070DBD`) and the physical update sends the
    /// articulation there (`0x1003A3E3`) for every class in the shared family.
    /// The name rule below agrees on 62 of the 67 Mechs; on `CICADA`,
    /// `DUMBFUCK`, `PEGASUS`, `SAVANNA` and `VEHICLEI` it picked another node
    /// or none, and the owner asked on 2026-09-18 for the original's. On
    /// `CICADA` that node is the model's root, so its legs turn with the body,
    /// as they do in the original. [`Self::named_torso_node`] keeps the rule
    /// for a model with no registration.
    #[must_use]
    pub fn torso_node(&self) -> Option<i32> {
        match self.mount_nodes().0 {
            Some(first) => Some(first - self.node_namespace_base),
            None => self.named_torso_node(),
        }
    }

    /// The torso by name: the ancestor of `_HEAD`, or of `WINSH` on a chassis
    /// with no head, that hangs directly off the hips. See
    /// [`Self::torso_node`], which prefers the first `THNG` registration.
    #[must_use]
    pub fn named_torso_node(&self) -> Option<i32> {
        let anchor = self
            .part_names
            .iter()
            .position(|name| name.to_ascii_uppercase().ends_with("_HEAD"))
            .or_else(|| {
                self.part_names
                    .iter()
                    .position(|name| name.to_ascii_uppercase().ends_with("WINSH"))
            })?;
        let root = self.node_namespace_base + 1;
        let mut key = self.part_nodes.get(anchor)?.node_key;
        let mut child_of_root = key;
        for _ in 0..MAX_ATTACHMENT_DEPTH {
            match self.node_parents.get(&key) {
                Some(&parent) if parent != key => {
                    child_of_root = key;
                    key = parent;
                }
                _ => break,
            }
        }
        // The chain has to end at the hips, and the torso cannot *be* the hips —
        // that would twist the legs with it.
        (key == root && child_of_root != root).then(|| child_of_root - self.node_namespace_base)
    }

    /// Total height, which is what a cockpit height should be derived from rather
    /// than guessed.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.max_y - self.min_y
    }

    /// Where a node sits in the chassis's frame, in world axes, at the most
    /// detailed level ([`Self::node_origins`]). `None` for a key the model
    /// did not resolve.
    #[must_use]
    pub fn node_origin(&self, key: i32) -> Option<[f32; 3]> {
        self.node_origins.get(&key).copied()
    }

    /// The rebased key of the torso node, [`Self::torso_node`] as the parent
    /// map carries it.
    fn torso_instance_key(&self) -> Option<i32> {
        Some(self.node_namespace_base + self.torso_node()?)
    }

    /// The torso's pivot: where the torso node sits, in the chassis's frame.
    /// A muzzle that hangs off the torso turns about this, not about the
    /// feet; a head origin at 944 turned about the feet moves three times as
    /// far as it should. `None` for a model with no torso.
    #[must_use]
    pub fn torso_pivot(&self) -> Option<[f32; 3]> {
        self.node_origin(self.torso_instance_key()?)
    }

    /// A fire origin's parent chain, from the origin's own node up to the
    /// root: each node's rebased key and where it sits. The skeleton the
    /// origin hangs off, which decides which transforms compose onto it.
    /// Empty for a location the chassis authors no origin for.
    #[must_use]
    pub fn fire_origin_chain(&self, location: usize) -> Vec<(i32, [f32; 3])> {
        match self.fire_origin_nodes.get(location).copied() {
            Some(Some(key)) => self.node_chain(key),
            _ => Vec::new(),
        }
    }

    /// **Which sections' throws carry each fire location's muzzle**: bit `s`
    /// of entry `l` is set when [`Self::section_part_throws`] for section `s`
    /// lists location `l`'s muzzle node or one of its ancestors, so the
    /// muzzle comes off with that throw. A location with no authored origin
    /// is carried by nothing. What the runtime does with it is
    /// `mercs_sim::thrown_muzzles`' (`RULE` 95's second column, ADR 0167).
    #[must_use]
    pub fn muzzle_carriers(&self) -> [u8; FIRE_ORIGIN_COUNT] {
        let lists: [Vec<PartThrow>; 8] =
            std::array::from_fn(|section| self.section_part_throws(section as u8));
        std::array::from_fn(|location| Self::carriers_of(&lists, &self.fire_origin_chain(location)))
    }

    /// **Which sections' throws carry the aim node**, as
    /// [`Self::muzzle_carriers`] says for a fire location: what a weapon
    /// that borrows the aim node for its muzzle goes with
    /// (`mercs_sim::missing_muzzles`, `RULE` 97). None for a chassis with no
    /// `EYEO`.
    #[must_use]
    pub fn aim_node_carriers(&self) -> u8 {
        let lists: [Vec<PartThrow>; 8] =
            std::array::from_fn(|section| self.section_part_throws(section as u8));
        Self::carriers_of(&lists, &self.eye_chain())
    }

    /// The sections whose throw lists name a node of `chain`.
    fn carriers_of(lists: &[Vec<PartThrow>; 8], chain: &[(i32, [f32; 3])]) -> u8 {
        let chain: Vec<i32> = chain.iter().map(|(key, _)| *key).collect();
        if chain.is_empty() {
            return 0;
        }
        lists
            .iter()
            .enumerate()
            .filter(|(_, list)| list.iter().any(|throw| chain.contains(&throw.node)))
            .fold(0u8, |bits, (section, _)| bits | (1u8 << section))
    }

    /// The aim node's parent chain, as [`Self::fire_origin_chain`] gives a
    /// fire origin's. Empty for a chassis with no `EYEO`.
    #[must_use]
    pub fn eye_chain(&self) -> Vec<(i32, [f32; 3])> {
        self.eye_node
            .map_or_else(Vec::new, |key| self.node_chain(key))
    }

    /// One node's chain up to the root: each node's rebased key and where it
    /// sits, starting from the node itself.
    fn node_chain(&self, mut key: i32) -> Vec<(i32, [f32; 3])> {
        let mut chain = Vec::new();
        for _ in 0..MAX_ATTACHMENT_DEPTH {
            chain.push((key, self.node_origin(key).unwrap_or([0.0; 3])));
            match self.node_parents.get(&key) {
                Some(&parent) if parent != key => key = parent,
                _ => break,
            }
        }
        chain
    }

    /// Whether a fire origin hangs off the torso node — is it, or has it
    /// among its ancestors — and so turns with the torso's pan and tilt
    /// about [`Self::torso_pivot`]. On every shipped Mech the head, the
    /// three torsos and, through a shoulder line, both arms do, and the
    /// legs hang off the root.
    #[must_use]
    pub fn fire_origin_hangs_off_torso(&self, location: usize) -> bool {
        self.chain_hangs_off_torso(&self.fire_origin_chain(location))
    }

    /// Whether the aim node hangs off the torso node, and so the cockpit
    /// eye turns with the torso's pan and tilt about [`Self::torso_pivot`].
    #[must_use]
    pub fn eye_hangs_off_torso(&self) -> bool {
        self.chain_hangs_off_torso(&self.eye_chain())
    }

    /// **The two nodes an actor's aim turns**, the chassis's first two `THNG`
    /// registrations, as rebased instance keys: the mount and what hangs off it.
    ///
    /// The constructor takes the two from the registration cursor
    /// (`0x10070DBD`) into `+0xD90` and `+0xD94`. An emplacement's physical
    /// update turns the first about `Y` by the pan and the second about `X` by
    /// the tilt (`0x10058A82`–`0x10058AFA`); on every shipped turret the second
    /// hangs off the first, `TI1MOUNT` and `TI1BIGUN` on `TURRETI`. See
    /// `docs/behavior/class-3-emplacements.md`.
    ///
    /// **The shared family's physical update uses the same pair**: the torso
    /// articulation goes to the first (`0x1003A3E3`) and an elevation towards
    /// the aim point to the second (`0x1003A365`). On a tank the first is the
    /// turret, `KA1TURRT` on `TANKA`. See
    /// [`crate::pose::mount_torso_channels`].
    #[must_use]
    pub fn mount_nodes(&self) -> (Option<i32>, Option<i32>) {
        (
            self.thing_nodes.first().copied(),
            self.thing_nodes.get(1).copied(),
        )
    }

    /// **The height the model's root node is authored at**, in the chassis's
    /// frame: the node every other part hangs off. This project draws this
    /// node at the actor's origin, which rests `MGEO` field 0 above the
    /// support, so the difference between the two is how far above its
    /// support the model frame stands. See
    /// `mercs_sim::mech::ChassisSpec::rest_height`.
    ///
    /// **The original's physical update writes key 0 at the origin, not this
    /// node** (`GP\0\0 +8` is 0 in every chunk; read 2026-09-18), and why
    /// that does not float every Mech by its hip height is unread. See
    /// `docs/behavior/animation.md`, *Why the original never sees it*.
    #[must_use]
    pub fn root_height(&self) -> Option<f32> {
        self.node_origin(self.node_namespace_base + 1)
            .map(|origin| origin[1])
    }

    /// An actor's mount pivot: where its first `THNG` node sits, in the
    /// chassis's frame. A muzzle on the gun turns about it with the pan, and
    /// this project turns it about the same point with the tilt, which for a
    /// chassis outside class 3 is exactly where the tilt is applied.
    #[must_use]
    pub fn mount_pivot(&self) -> Option<[f32; 3]> {
        self.node_origin(self.mount_nodes().0?)
    }

    /// **An emplacement's tilt pivot**: where its tilt node, the second `THNG`
    /// registration, sits in the chassis's frame.
    #[must_use]
    pub fn tilt_pivot(&self) -> Option<[f32; 3]> {
        self.node_origin(self.mount_nodes().1?)
    }

    /// Whether an emplacement's tilt carries this node: the tilt node and
    /// everything hanging off it.
    #[must_use]
    pub fn turns_with_tilt(&self, node_key: i32) -> bool {
        let Some(tilt) = self.mount_nodes().1 else {
            return false;
        };
        self.node_chain(node_key)
            .iter()
            .any(|(key, _)| *key == tilt)
    }

    /// Whether a fire origin hangs off an emplacement's tilt node.
    #[must_use]
    pub fn fire_origin_hangs_off_tilt(&self, location: usize) -> bool {
        let Some(tilt) = self.mount_nodes().1 else {
            return false;
        };
        self.fire_origin_chain(location)
            .iter()
            .any(|(key, _)| *key == tilt)
    }

    /// Whether the aim node hangs off an emplacement's tilt node.
    #[must_use]
    pub fn eye_hangs_off_tilt(&self) -> bool {
        let Some(tilt) = self.mount_nodes().1 else {
            return false;
        };
        self.eye_chain().iter().any(|(key, _)| *key == tilt)
    }

    /// Whether an actor's mount carries this node, by instance key: the
    /// mount itself and everything hanging off it. The mount's
    /// counterpart of [`Self::turns_with_torso`].
    #[must_use]
    pub fn turns_with_mount(&self, node_key: i32) -> bool {
        let Some(mount) = self.mount_nodes().0 else {
            return false;
        };
        self.node_chain(node_key)
            .iter()
            .any(|(key, _)| *key == mount)
    }

    /// Whether a fire origin hangs off an actor's mount node.
    #[must_use]
    pub fn fire_origin_hangs_off_mount(&self, location: usize) -> bool {
        let Some(mount) = self.mount_nodes().0 else {
            return false;
        };
        self.fire_origin_chain(location)
            .iter()
            .any(|(key, _)| *key == mount)
    }

    /// **The second aim node's origin**: where the chassis's second `THNG`
    /// registration sits in the chassis's frame. On every shipped Mech it is
    /// the bare node both arms hang off, on `TANKA` the barrel. The shared
    /// family elevates it toward the aim (`0x1003A1DF`); an emplacement turns
    /// the same node by its tilt, as [`Self::tilt_pivot`].
    #[must_use]
    pub fn elevation_origin(&self) -> Option<[f32; 3]> {
        self.node_origin(self.mount_nodes().1?)
    }

    /// Whether the second aim node hangs off the torso node.
    #[must_use]
    pub fn elevation_hangs_off_torso(&self) -> bool {
        self.mount_nodes()
            .1
            .is_some_and(|node| self.chain_hangs_off_torso(&self.node_chain(node)))
    }

    /// Whether the second aim node hangs off an actor's mount node.
    #[must_use]
    pub fn elevation_hangs_off_mount(&self) -> bool {
        let (Some(mount), Some(node)) = self.mount_nodes() else {
            return false;
        };
        self.node_chain(node).iter().any(|(key, _)| *key == mount)
    }

    /// Whether the aim node hangs off an actor's mount node.
    #[must_use]
    pub fn eye_hangs_off_mount(&self) -> bool {
        let Some(mount) = self.mount_nodes().0 else {
            return false;
        };
        self.eye_chain().iter().any(|(key, _)| *key == mount)
    }

    fn chain_hangs_off_torso(&self, chain: &[(i32, [f32; 3])]) -> bool {
        let Some(torso) = self.torso_instance_key() else {
            return false;
        };
        chain.iter().any(|(key, _)| *key == torso)
    }

    /// The box of the part whose symbol ends in `suffix`, if the model carries one.
    ///
    /// **Matched on the suffix, not on the whole symbol.** A part's symbol is
    /// `<code><detail digit><part>` — `TW1_LARM` on a Timber Wolf, `AT1_LARM` on
    /// an Atlas — so the chassis code and the level vary and the part name does
    /// not. See [`crate::lod::parse`], which owns that split.
    ///
    /// The first match wins. Only the scenery resources repeat a part, and no
    /// chassis names one twice.
    #[must_use]
    pub fn part_box(&self, suffix: &str) -> Option<Aabb> {
        self.part_names
            .iter()
            .position(|name| {
                crate::lod::parse(name)
                    .is_some_and(|detail| detail.part.eq_ignore_ascii_case(suffix))
            })
            .and_then(|index| self.part_bounds.get(index).copied())
            .filter(|box_| !box_.is_empty())
    }
}

/// Zero the root's translation in plan: the root is the placement authored
/// with key 1 that sits in no block and hangs off no resolved parent (its
/// parent is key 0, the actor's own node, which a chassis does not place).
/// Nothing moves when a resource has no such placement.
fn root_onto_origin(resolved: &mut bwd_scene::SceneResolution) {
    for placement in &mut resolved.placements {
        if placement.record.authored_instance_key == 1
            && placement.block.is_none()
            && !matches!(
                placement.attachment,
                bwd_scene::ResolvedAttachment::Instance { .. }
            )
        {
            placement.record.translation[0] = 0;
            placement.record.translation[2] = 0;
        }
    }
}

/// **Where a chassis's root stands over its own origin in plan** (`RULE`
/// version 106, ADR 0213; `mercs_sim::chassis_roots`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RootPlace {
    /// As the archive authors it: the root's own translation off key 0.
    #[default]
    Authored,
    /// The chassis [`ROOTS_ON_ORIGIN`] names stand with their root over
    /// their origin in plan; its authored height stays.
    OnOrigin,
}

/// **The chassis whose root is moved onto its origin** under
/// [`RootPlace::OnOrigin`]: `TURRETE`, the DropShip emplacement of
/// `out3scn1` and `out4scn1`, whose root (authored key 1, which every part
/// hangs under) is authored 8,382 and 4,020 units off key 0, so its hull,
/// its volume and its muzzles stood 93 m from where it is spawned, marked
/// and locked. Every other chassis the missions fly has its root within
/// 4.2 m of its origin and is left as authored (the census in
/// `mercs-app/tests/integration/dropship_places.rs`).
pub const ROOTS_ON_ORIGIN: [&str; 1] = ["TURRETE"];

/// Whether `chassis_resource` is one [`RootPlace::OnOrigin`] moves.
#[must_use]
pub fn root_moves(chassis_resource: &str) -> bool {
    ROOTS_ON_ORIGIN
        .iter()
        .any(|name| name.eq_ignore_ascii_case(chassis_resource))
}

/// Build one chassis's model at the given detail level, its root as the
/// archive authors it ([`RootPlace::Authored`]).
///
/// Returns an empty model rather than an error when the chassis has no geometry:
/// a caller drawing a lance should lose one glyph, not the frame.
#[must_use]
pub fn geometry(archive: &[u8], chassis_resource: &str, level: u8) -> ChassisModel {
    geometry_placed(archive, chassis_resource, level, RootPlace::Authored)
}

/// [`geometry`], with the root placed by `place`: under
/// [`RootPlace::OnOrigin`] a chassis [`ROOTS_ON_ORIGIN`] names is resolved
/// with its root's translation zeroed in `x` and `z` before anything is
/// composed from it, so every part, node, bound and fire origin moves with
/// it; every other chassis, and every chassis under
/// [`RootPlace::Authored`], is the same model to the bit.
#[must_use]
pub fn geometry_placed(
    archive: &[u8],
    chassis_resource: &str,
    level: u8,
    place: RootPlace,
) -> ChassisModel {
    let (Ok(bwd_group), Ok(poly_group)) = (
        prj_directory::parse_group(archive, "BWD"),
        prj_directory::parse_group(archive, "POLY"),
    ) else {
        return ChassisModel::default();
    };
    let Some(symbol) = bwd_group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(chassis_resource))
    else {
        return ChassisModel::default();
    };
    let Some(entry) = bwd_group
        .resources
        .iter()
        .find(|r| r.id == symbol.resource_id)
    else {
        return ChassisModel::default();
    };
    let Ok(content) = prj_directory::resource_content(archive, entry) else {
        return ChassisModel::default();
    };
    let Ok(file) = bwd::parse(content) else {
        return ChassisModel::default();
    };
    let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
        return ChassisModel::default();
    };

    let poly_by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        poly_group.resources.iter().map(|r| (r.id, r)).collect();
    let mut resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
    if place == RootPlace::OnOrigin && root_moves(chassis_resource) {
        root_onto_origin(&mut resolved);
    }
    // The same matrices `assemble` composes internally. Recomputing them costs a
    // second pass over the placements and buys the pose its basis: a vertex in
    // the model already carries its node's world matrix, so moving that node
    // means conjugating by it.
    let node_worlds = scene::world_matrices(&resolved, Basis::RightHandedNegatedZ);
    let assembled = scene::assemble(&resolved, Basis::RightHandedNegatedZ, |id| {
        let entry = poly_by_id.get(&u16::try_from(id).ok()?)?;
        let content = prj_directory::resource_content(archive, entry).ok()?;
        let resource = poly::parse(content).ok()?;
        Some(mesh::build(&resource, Basis::RightHandedNegatedZ))
    });

    // The detail level lives in the POLY *symbol*, not in the placement, so the
    // filter needs the id-to-name direction of the symbol table.
    let name_by_id: HashMap<u16, &str> = poly_group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();

    let mut model = ChassisModel::default();
    let mut namespace_bases: std::collections::BTreeSet<i32> = std::collections::BTreeSet::new();
    for placement in &resolved.placements {
        namespace_bases.insert(placement.namespace_base);
        if !model.node_order.contains(&placement.instance_key) {
            model.node_order.push(placement.instance_key);
        }
        model.node_categories.insert(
            placement.instance_key,
            u8::try_from(placement.record.flags & 0xF0).unwrap_or(0),
        );
        model
            .node_flags
            .insert(placement.instance_key, placement.record.flags);
        if let Some(Some(world)) = node_worlds.get(placement.index) {
            // **Into the same basis as the vertices**, or a pose rotates a limb
            // about a pivot mirrored in `X` and `Z`. See
            // [`frame_to_world_axes`].
            model
                .node_worlds
                .insert(placement.instance_key, frame_to_world_axes(world));
        }
        match placement.attachment {
            bwd_scene::ResolvedAttachment::Instance { key, .. } => {
                model.node_parents.insert(placement.instance_key, key);
            }
            bwd_scene::ResolvedAttachment::Degraded { requested_key } => {
                model
                    .node_named_parents
                    .insert(placement.instance_key, requested_key);
            }
            _ => {}
        }
    }
    model.node_namespace_base = namespace_bases.iter().copied().next().unwrap_or(0);
    model.node_namespace_split = namespace_bases.len() > 1;
    for instance in &assembled.instances {
        let Some(name) = u16::try_from(instance.geometry_id)
            .ok()
            .and_then(|id| name_by_id.get(&id).copied())
        else {
            continue;
        };
        // An unlevelled part is not an error and carries no triangles in practice;
        // a levelled one only draws at the level asked for.
        if lod::parse(name).is_none_or(|detail| detail.level != level) {
            continue;
        }
        if instance.triangles.is_empty() {
            continue;
        }
        model.parts += 1;
        model.part_names.push(name.to_string());
        let face_start = model.faces.len();
        // The part's own box is measured from the triangles it contributes, not
        // from its vertex array: a placement can carry vertices no face uses,
        // and those would stretch a box around geometry that is never drawn.
        let first = model.triangles.len();
        for triangle in &instance.triangles {
            let fetch = |index: u32| {
                instance
                    .vertices
                    .get(index as usize)
                    .copied()
                    .map(to_world_axes)
            };
            if let (Some(a), Some(b), Some(c)) = (
                fetch(triangle.indices[0]),
                fetch(triangle.indices[1]),
                fetch(triangle.indices[2]),
            ) {
                model.triangles.push([a, b, c]);
            }
        }
        for face in &instance.faces {
            let mut out = ChassisFace {
                corners: [MeshVertex::at(0.0, 0.0, 0.0); mesh::MAX_FACE_INDICES],
                corner_count: face.corners.min(mesh::MAX_FACE_INDICES),
                surface_word: face.surface_word,
                class: face.class,
                normal_corners: face.normal_corners,
            };
            let mut complete = true;
            for (slot, index) in face
                .live_indices()
                .iter()
                .take(out.corner_count)
                .enumerate()
            {
                match instance.vertices.get(*index as usize) {
                    Some(vertex) => out.corners[slot] = to_world_axes(*vertex),
                    None => {
                        complete = false;
                        break;
                    }
                }
            }
            if complete && out.corner_count >= 3 {
                model.faces.push(out);
            }
        }
        model
            .part_bounds
            .push(measure_box(&model.triangles[first..]));
        // The association a pose needs: which node owns this run of geometry,
        // where that node sits, and who its parent is. Recorded here rather than
        // derived later, because after the flatten there is nothing left to
        // derive it from.
        let placement = &resolved.placements[instance.placement];
        model.part_nodes.push(PartNode {
            placement: instance.placement,
            node_key: placement.instance_key,
            parent_key: match placement.attachment {
                bwd_scene::ResolvedAttachment::Instance { key, .. } => Some(key),
                _ => None,
            },
            triangles: first..model.triangles.len(),
            faces: face_start..model.faces.len(),
        });
    }
    let authored = fire_origins(&chunks, &resolved);
    model.fire_origins = authored.locations;
    model.fire_origin_nodes = authored.nodes;
    model.eye_origin = authored.eye;
    model.eye_node = authored.eye_node;
    model.node_origins = authored.node_origins;
    // **The section tags, by node key.** An `OBJL`'s key rebases by the same
    // namespace base every placement of the chassis registered under.
    let tags: HashMap<i32, u8> = resolved
        .actor_markers
        .iter()
        .filter_map(|marker| {
            Some((
                i32::from(marker.section_tag_instance_key()?) + model.node_namespace_base,
                marker.section_tag_location()?,
            ))
        })
        .collect();
    model.part_sections = model
        .part_nodes
        .iter()
        .map(|part| tags.get(&part.node_key).copied())
        .collect();
    model.node_sections = tags.into_iter().collect();
    model.thing_nodes = resolved
        .actor_markers
        .iter()
        .filter_map(|marker| {
            Some(i32::from(marker.thing_instance_key()?) + model.node_namespace_base)
        })
        .collect();
    model.measure();
    model
}

impl ChassisModel {
    /// Every part a transform at `node_key` moves: that node's own geometry and
    /// everything below it in the attachment chain.
    ///
    /// This is the repository's answer to what `0x1005AF3D` does in the
    /// original — refresh a node and the whole subtree under it — expressed as
    /// the set of geometry runs affected rather than as a tree walk over live
    /// matrices. Returns indices into [`Self::part_nodes`].
    ///
    /// **The walk is depth-bounded, and that is not defensive programming.** The
    /// archive contains a record that is its own parent: `WARHAWK`'s node 0 has
    /// an attachment equal to its own instance key, the only such record among
    /// 18,903. An unbounded parent walk hangs on it. See
    /// `docs/formats/anim.md`.
    #[must_use]
    pub fn parts_moved_by(&self, node_key: i32) -> Vec<usize> {
        let mut moved = Vec::new();
        for (index, part) in self.part_nodes.iter().enumerate() {
            let mut key = part.node_key;
            for _ in 0..MAX_ATTACHMENT_DEPTH {
                if key == node_key {
                    moved.push(index);
                    break;
                }
                match self.node_parents.get(&key) {
                    Some(&parent) if parent != key => key = parent,
                    _ => break,
                }
            }
        }
        moved
    }

    /// Every part a `TSK\0` binding's authored node key moves.
    ///
    /// The binding-facing form of [`Self::parts_moved_by`]: it applies
    /// [`Self::node_namespace_base`] first, so a caller passes the number the
    /// archive actually wrote — `1`, `4`, `5` — rather than the rebased key.
    /// **This is the one an animation consumer wants**; the raw form exists for
    /// callers that already hold a resolved key.
    #[must_use]
    pub fn parts_moved_by_binding(&self, authored_key: i32) -> Vec<usize> {
        self.parts_moved_by(self.node_key_for_binding(authored_key))
    }

    /// The resolved node key a `TSK\0` binding's authored key refers to.
    #[must_use]
    pub fn node_key_for_binding(&self, authored_key: i32) -> i32 {
        self.node_namespace_base.saturating_add(authored_key)
    }

    /// Whether the torso twist carries this node, by **instance** key: the
    /// torso node itself and every node hanging off it.
    ///
    /// This is the same reach [`crate::pose::compose`] gives the torso's
    /// channels, which walk each part's parent chain and apply every ancestor
    /// transform they meet. The hips and the legs are outside it, which is the
    /// whole point of [`Self::torso_node`] refusing a torso that *is* the root.
    #[must_use]
    pub fn turns_with_torso(&self, node_key: i32) -> bool {
        let Some(torso) = self.torso_instance_key() else {
            return false;
        };
        let mut key = node_key;
        for _ in 0..MAX_ATTACHMENT_DEPTH {
            if key == torso {
                return true;
            }
            match self.node_parents.get(&key) {
                Some(&parent) if parent != key => key = parent,
                _ => break,
            }
        }
        false
    }

    /// The part whose geometry hangs directly off `node_key`, if any.
    #[must_use]
    pub fn part_at_node(&self, node_key: i32) -> Option<&PartNode> {
        self.part_nodes
            .iter()
            .find(|part| part.node_key == node_key)
    }

    /// The node the frame's cockpit pass is handed, if this model carries
    /// one: the placement whose category is [`COCKPIT_CATEGORY`].
    ///
    /// Only a model decoded at [`COCKPIT_DETAIL_LEVEL`] answers, because that
    /// is the only model state the nibble is authored in — but the category
    /// map is filled from every placement in the resource, so this returns the
    /// same key whatever level the geometry was taken at. What differs is
    /// whether [`Self::cockpit_parts`] finds anything hanging off it.
    #[must_use]
    pub fn cockpit_node(&self) -> Option<i32> {
        self.node_categories
            .iter()
            .find(|(_, category)| **category == COCKPIT_CATEGORY)
            .map(|(key, _)| *key)
    }

    /// The parts frame pass 7 draws: the cockpit node's own geometry and
    /// **everything under it**.
    ///
    /// The whole subtree because the tree walk `0x10056204` recurses over a
    /// node's children unconditionally — the cull decides whether the node
    /// itself is submitted and never prunes — so the pass reaches the
    /// canopy, the decals and, through the bare mount nodes, the arms. See
    /// [`Self::parts_moved_by`], which is the same subtree walk a pose uses.
    #[must_use]
    pub fn cockpit_parts(&self) -> Vec<usize> {
        self.cockpit_node()
            .map(|key| self.parts_moved_by(key))
            .unwrap_or_default()
    }
}

/// How far a parent walk will follow the attachment chain before giving up.
///
/// The archive's deepest authored chain is a few links; this is a bound against
/// the self-parenting record, not a real limit. See
/// [`ChassisModel::parts_moved_by`].
pub const MAX_ATTACHMENT_DEPTH: usize = 64;

/// The chassis's authored fire origins, one per body location.
///
/// **The `POFO` chunk is two `i16`, not one opaque word.** Twelve bytes: the tag,
/// the length, then `+0x08` the **instance key** of the placement that is the fire
/// origin and `+0x0A` the **body location** it serves. The loader reads exactly
/// those two halves — it resolves the key to a scene node and stores the node in
/// the firing object's eight-entry array at the location's index — and the array's
/// only reader is the weapon update, which picks an entry by the firing slot's own
/// body location and hands it to the projectile creator as the shot's origin.
///
/// The location half is **zero-based** over the `MEK` record's own eight-record
/// order, which is what the eight-entry array and the archive agree on: across the
/// 115 resources that author any `POFO`, every location seen is in `0..=7`, and
/// every Mech-shaped chassis authors all eight.
///
/// An unresolved key is left `None` rather than substituted. A muzzle in the wrong
/// place is worse than a muzzle a caller knows it does not have, because the caller
/// has a labelled fallback and a wrong origin has nothing to notice it by.
///
/// # The key is rebased, and the same key is authored five times
///
/// Two things make the lookup more than a search. A chassis **opens a namespace**,
/// so an authored key of 19 is instance key `0x10000 + 19` — and it authors the
/// same key once per detail level, so five placements answer to it. The loader
/// registers a key **first-wins**, and the first level in the file is the most
/// detailed, which is the one a fire origin should sit on. Searching for the last
/// match, or ignoring the rebase, both silently pick a different node.
///
/// # And the aim node, which the same pass reads
///
/// The `EYEO` marker that follows the `POFO` run names one more node the same
/// way — an instance key at `+0x08`, rebased by the namespace in force — and
/// the loader's arm beside `POFO`'s stores it on the actor's object at `+0x44`.
/// That is the node the projectile direction helper reads its facing from and
/// the node the cockpit view is positioned at, so it is read here beside the
/// origins, by the same registry and the same first-wins rule.
fn fire_origins(
    chunks: &[bwd_scene::SceneChunk<'_>],
    resolved: &bwd_scene::SceneResolution,
) -> AuthoredOrigins {
    let origins = scene::placement_origins(resolved, Basis::RightHandedNegatedZ);
    // First registration wins, which is the resolver's own rule. Placements come
    // out in chunk order, so this is that rule applied to that order.
    let mut registry: HashMap<i32, usize> = HashMap::new();
    for placement in &resolved.placements {
        registry
            .entry(placement.instance_key)
            .or_insert(placement.index);
    }

    // Every node's position at the level that won, in the vertices' axes,
    // so a chain walked from an origin reads positions from the same level
    // as the origin itself.
    let node_origins: BTreeMap<i32, [f32; 3]> = registry
        .iter()
        .filter_map(|(key, index)| {
            let origin = (*origins.get(*index)?)?;
            let converted = to_world_axes(MeshVertex::at(origin[0], origin[1], origin[2]));
            Some((*key, [converted.x, converted.y, converted.z]))
        })
        .collect();
    let mut found = [None; FIRE_ORIGIN_COUNT];
    let mut nodes = [None; FIRE_ORIGIN_COUNT];
    let mut eye = None;
    let mut eye_node = None;
    // Where a rebased key's placement sits, in the vertices' axes — the same
    // conversion the vertices take, so a marker's node and the geometry around
    // it are in one frame. See `to_world_axes`.
    let placed = |key: i32| -> Option<[f32; 3]> {
        let origin = (*registry.get(&key).and_then(|index| origins.get(*index))?)?;
        let converted = to_world_axes(MeshVertex::at(origin[0], origin[1], origin[2]));
        Some([converted.x, converted.y, converted.z])
    };
    // The rebase in force, tracked across the chunk stream because a marker carries
    // no record of its own namespace and the chassis is inside one.
    let mut namespace_counter = 0;
    let mut namespace_base = 0;
    for chunk in chunks {
        match chunk.tag() {
            Some(bwd_scene::NAMESPACE_OPEN_TAG) => {
                namespace_counter += bwd_scene::NAMESPACE_STRIDE;
                namespace_base = namespace_counter;
            }
            Some(bwd_scene::NAMESPACE_RESET_TAG) => {
                namespace_base = 0;
            }
            Some(bwd_scene::ACTOR_FORM_TAG) => {
                // The record's own reader, so the two halves are split in the
                // crate that specifies the chunk rather than here.
                let Ok(marker) = bwd_scene::read_actor_form(*chunk) else {
                    continue;
                };
                let (Some(authored), Some(location)) = (
                    marker.fire_origin_instance_key(),
                    marker.fire_origin_location(),
                ) else {
                    continue;
                };
                let key = namespace_base.wrapping_add(i32::from(authored));
                let location = usize::from(location);
                let Some(origin) = placed(key) else {
                    continue;
                };
                found[location] = Some(origin);
                nodes[location] = Some(key);
            }
            Some(bwd_scene::ACTOR_EYE_TAG) => {
                let Ok(marker) = bwd_scene::read_actor_eye(*chunk) else {
                    continue;
                };
                let Some(authored) = marker.eye_instance_key() else {
                    continue;
                };
                let key = namespace_base + i32::from(authored);
                // First wins, as the registry's own rule is; no shipped
                // chassis authors a second one.
                if eye.is_none()
                    && let Some(origin) = placed(key)
                {
                    eye = Some(origin);
                    eye_node = Some(key);
                }
            }
            _ => {}
        }
    }
    AuthoredOrigins {
        locations: found,
        nodes,
        eye,
        eye_node,
        node_origins,
    }
}

/// What [`fire_origins`] reads off a chassis: the eight origins, the node
/// each one is, the aim node and where it sits, and every node's position at
/// the level the origins are on.
struct AuthoredOrigins {
    locations: [Option<[f32; 3]>; FIRE_ORIGIN_COUNT],
    nodes: [Option<i32>; FIRE_ORIGIN_COUNT],
    eye: Option<[f32; 3]>,
    eye_node: Option<i32>,
    node_origins: BTreeMap<i32, [f32; 3]>,
}

impl ChassisModel {
    /// Derive the bounding volumes from the assembled triangles.
    ///
    /// **The sphere is built from the vertices, not from the box.** The original
    /// takes the box's midpoint as the centre and then the exact greatest distance
    /// from it to any *vertex* — so a model whose extreme vertices sit away from
    /// the box's corners gets a tighter sphere than the half-diagonal. Using the
    /// half-diagonal instead would be a different, larger volume.
    fn measure(&mut self) {
        if self.triangles.is_empty() {
            self.min_y = 0.0;
            self.max_y = 0.0;
            self.bounds = Aabb::default();
            self.sphere_centre = [0.0; 3];
            self.sphere_radius = 0.0;
            return;
        }

        self.bounds = measure_box(&self.triangles);
        self.min_y = self.bounds.min[1];
        self.max_y = self.bounds.max[1];

        let centre = self.bounds.centre();
        let mut furthest = 0.0f32;
        for face in &self.triangles {
            for vertex in face {
                let offset = [
                    vertex.x - centre[0],
                    vertex.y - centre[1],
                    vertex.z - centre[2],
                ];
                let squared = offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2];
                furthest = furthest.max(squared);
            }
        }
        self.sphere_centre = centre;
        self.sphere_radius = furthest.sqrt();
    }
}
