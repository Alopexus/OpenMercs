//! **Two corrections to the world's drawn faces** (wave 4, N02): what the
//! owner saw on `sig2scn1` as flat rectangles over the cooling towers and as
//! turrets standing off the two vehicles beside the player. Both are read in
//! `docs/world-assets/sig2-towers-and-vehicles.md`.
//!
//! - **A textured face whose image identifier nothing binds draws nothing.**
//!   The 16-bit build's class 5, 6 and 7 submitter (`0x10001081`) asks the
//!   registry accessor (`0x1000219E`) for the biased channel and returns
//!   without submitting when the entry was never bound; the 8-bit build's
//!   (`0x10001090`) tests the same entry and returns the same way. Neither
//!   has a flat fallback. This project drew such a face in its class colour,
//!   which is how `SMO1_3` and `SMO1_4`, two smoke cards 58 and 39 metres
//!   across that `sig2are2` hangs over its towers, came out as tan sheets.
//!   S1 applied the rule to the backdrop alone; this applies it to the rest
//!   of the world, for the never-bound reason alone
//!   ([`Unbound::RegistryIdUnbound`]): 19 faces in 14 mission scenes over
//!   Titanium's archive. A correction towards the original, in both
//!   presets. **Those 19 are not unbound in the 8-bit build** (wave 5, E5):
//!   it reads an archive of its own whose map libraries bind them, so it
//!   draws a smoke column over each tower; N02's "both builds draw nothing"
//!   read its code against the 16-bit archive. [`crate::restored_images`]
//!   binds them as the 8-bit libraries do ([`AssembleOptions::effect_cards`],
//!   [`AssembleOptions::scenery_images`]), and this rule leaves out what
//!   stays unbound.
//! - **`V_BFLEEF`'s standing hull stands where its own vehicle stands**, in
//!   both presets: a correction of a data bug Titanium shipped (wave 5, A5;
//!   the owner's answers Q1 and Q3). The archive authors that model's
//!   geometry 7.23 m along its length, 0.44 m lower and 1.08 m to one side
//!   of the frame its three roof parts, its stub and its own wreck are
//!   authored in, and both Titanium builds draw it as authored. The offset
//!   is the archive's own: the hull's three wheel pairs sit exactly that far
//!   from the wreck's, its roof that far under the two roof parts, and its
//!   light mount that far under the third. **What the simulation stands
//!   on, shoots at and targets moves with the drawing** (Q1, "they should
//!   follow the drawn hull"): the placement's vertices are moved before
//!   anything is built from them, so its support, its colliders, its body
//!   sphere and its solid triangles follow. Its frame and origin do not
//!   move: they are already where the wreck and the roof parts are.
//!   [`AssembleOptions::realign_volumes`] off keeps the volumes where the
//!   archive puts them, for a recording made before the correction.
//! - **Structures the archive places off the ground stand on it**
//!   ([`SETTLEMENTS`]), in both presets: `sig2scn1`'s cooling towers and
//!   transformer (wave 5, W10), whose block the archive places 1.42 m over
//!   the floor, and the stage 6 census's 68 roots in sixteen more resources
//!   (W11: buz1's headquarters and power supply, rog1's reactors, tra1's and
//!   tra2's power plant and hangar, ...), up to 1.99 m up. Both builds draw
//!   and collide with them where the archive places them. Lowered before
//!   anything is built from them, so everything the simulation reads follows
//!   ([`AssembleOptions::settle_structures`]).

use mercs_assets::face_images::Unbound;
use mercs_assets::mesh::Mesh;

/// How [`crate::world::assemble_with`] treats the two corrections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssembleOptions {
    /// Leave out a textured face whose identifier no bind created, as both
    /// builds do. On by default; `false` draws it flat in its class colour,
    /// as this project did before (`MERCS_WORLD_UNBOUND=flat`).
    pub omit_unbound_images: bool,
    /// Draw each model in [`REALIGNMENTS`] at its vehicle's frame. On by
    /// default in both presets (the owner's Q3); `false` is the archive's
    /// placement, Titanium's picture (`MERCS_WORLD_REALIGN=off`).
    pub realign: bool,
    /// With [`AssembleOptions::realign`], **move the model's volumes too**:
    /// its support, colliders, body sphere and solid triangles (Q1). On by
    /// default; `false` is wave 4's drawing-only realignment, which a flight
    /// recorded before the correction replays with. Read only with
    /// `realign`.
    pub realign_volumes: bool,
    /// **Bind the effect cards as the 8-bit build's libraries bind them**
    /// (wave 5, E5; [`crate::restored_images`]): the smoke and fire faces
    /// of `0x196..=0x1B8` the closure leaves unbound draw their animated
    /// frames. Classic's (`Presentation::effect_cards`); off by default, the
    /// Enhanced column, under which the faces stay omitted until the
    /// Enhanced effects stream recreates them.
    pub effect_cards: bool,
    /// **Bind the road line, the road and the billboard** the same way
    /// (`0x1E5..=0x1EE`, `0x1F2`): a correction in both presets, on by
    /// default; `false` is Titanium's omission (`MERCS_WORLD_UNBOUND=omit`).
    pub scenery_images: bool,
    /// **Lay `tra1scn1`'s and `tra2scn1`'s road on the ground** ([`RESCALES`];
    /// wave 5, A6, the owner's Q12 of stage 2): a correction in both presets,
    /// on by default; `false` draws it 242 m up, where both original builds
    /// draw the archive's placement (`MERCS_WORLD_ROAD=authored`). Drawing
    /// only: the road is node kind 4, which nothing stands on or meets.
    pub ground_road: bool,
    /// **Hang every part of `V_BAPRTA`'s wreck inside the truck**
    /// ([`PART_MOVES`]; wave 5, A6, the owner's Q23 of stage 1, "correct
    /// it."): a correction in both presets, on by default; `false` leaves the
    /// stray part 44 m out where the archive authors it. **It reaches the
    /// simulation** (the part is thrown from where it hangs, and a thrown part
    /// is struck and splashed), so it follows `Rules::wreck_parts`: a
    /// recording made before it keeps the authored part.
    pub gather_wreck_parts: bool,
    /// **What the city towers' crown bands draw** ([`crate::tower_crowns`];
    /// wave 5, W9, the owner's flight note of 2026-10-16): the archive's
    /// clear `ROOFn` band by default, as both presets' original draws it;
    /// the client asks for the tower's window wall in both presets (W10,
    /// the owner's Q8 of stage 4). Drawing only.
    pub tower_crowns: crate::tower_crowns::Crowns,
    /// **Settle the structures the archive places off the ground onto it**
    /// ([`SETTLEMENTS`]; wave 5, W10, the owner's flight note of 2026-10-18
    /// and his "yes, they should be fixed for classic too."; W11, his Q20
    /// and Q4 of stage 5): which of the table's entries apply. A correction
    /// in both presets, every entry by default ([`Footings::Doubtful`]);
    /// [`Footings::Authored`] stands them where both original builds do.
    /// **It reaches the simulation** (their colliders, support, bodies and
    /// the statics' positions move), so it follows `Rules::structure_footing`:
    /// a recording keeps the table it was flown with.
    pub settle_structures: Footings,
    /// **Where `buz1scn1`'s mesa stands** ([`crate::buz1_mesa`]; wave 5,
    /// W12, the owner's Q4 of stage 5: "making it just a hundred or so
    /// meters high", in both presets, his departure): 100 m tall with the
    /// play lowered with its top by default, its walls closed, its pits
    /// clean and its runway a few centimetres over it (W14,
    /// [`crate::buz1_mesa::Mesa::Mended`]); [`crate::buz1_mesa::Mesa::Authored`]
    /// is both original builds' 1,859 m. **It reaches the simulation**
    /// (the top's support, the structures, the paths, the markers, the
    /// actors), so it follows `Rules::buz1_mesa`: a recording made before
    /// `RULE` version 34 keeps the tall mesa, one made before 44 W12's
    /// lowered mesa ([`crate::buz1_mesa::Mesa::Lowered`]).
    pub buz1_mesa: crate::buz1_mesa::Mesa,
    /// **What the mesa's top draws where two sheets' faces coincide**
    /// ([`crate::buz1_mesa::clip_overlaps`]): one surface by default, in
    /// both presets (a correction: the original's tie does not shimmer);
    /// [`crate::buz1_mesa::Overlaps::Authored`] draws both. Drawing only.
    pub buz1_overlaps: crate::buz1_mesa::Overlaps,
    /// **What a terrain sheet a resource included again lays over its own
    /// earlier copy draws where the two coincide**
    /// ([`crate::coincident_faces`]; `med1scn1`'s streets): one
    /// surface by default, in both presets (a correction: the original's
    /// tie does not shimmer); [`crate::coincident_faces::Coincident::Authored`]
    /// draws both. Drawing only.
    pub coincident: crate::coincident_faces::Coincident,
    /// **How a standing box collider turned off the world's axes is
    /// measured** ([`crate::turned_boxes`], ADR 0203): both builds' world box
    /// of its turned vertices by default (the soak, the harnesses and every
    /// recording made before `RULE` 102); a flight's rules choose since
    /// `RULE` 102 (`mercs_session::world_repair::options`), its own frame in
    /// both presets' columns, so FREB's turned bridge decks and the
    /// campaign's 26 standing turned pieces stop a shot and hold a Mech up
    /// where they are drawn. A box a path task moves keeps its world box
    /// under either. **It reaches the simulation** (the colliders and the
    /// support), so a net game's server and clients take it from the match's
    /// rules alike (`mercs_session::net_game::assemble_match`).
    pub turned_boxes: crate::turned_boxes::TurnedBoxes,
    /// **Whether the terrain sheets a scene holds over its floor are set
    /// down** ([`crate::sheet_floats`]): as the archive places them by
    /// default (the soak, the harnesses and every recording made before
    /// `RULE` 108); a flight's rules choose since `RULE` 108
    /// (`mercs_session::world_repair::options`), set down in both presets'
    /// columns. **It reaches the simulation** (the support and the
    /// collision a Mech stands on), so a net game's server and clients take
    /// it from the match's rules alike.
    pub sheet_floats: crate::sheet_floats::SheetFloats,
    /// **How a standing slender box collider is measured**
    /// ([`crate::slender_boxes`], `RULE` 113, ADR 0234): both builds' world
    /// box of its vertices by default (the soak, the harnesses and every
    /// recording made before `RULE` 113); a flight's rules choose since
    /// `RULE` 113 (`mercs_session::world_repair::options`), its drawn
    /// triangles in both presets' columns, so `mou1scn1`'s dish arms stop a
    /// shot and a Mech and hold one up where they are drawn. **It reaches
    /// the simulation** (the colliders and the support), so a net game's
    /// server and clients take it from the match's rules alike.
    pub slender_boxes: crate::slender_boxes::SlenderBoxes,
    /// **How a standing boxed piece whose drawn shells are sealed is
    /// measured** ([`crate::sealed_boxes`], `RULE` 120, ADR 0242): both
    /// builds' world box of its vertices by default (the soak, the harnesses
    /// and every recording made before `RULE` 120); a flight's rules choose
    /// since `RULE` 120 (`mercs_session::world_repair::options`), its drawn
    /// triangles in both presets' columns. **It reaches the simulation**
    /// (the colliders and the support), so a net game's server and clients
    /// take it from the match's rules alike.
    pub sealed_boxes: crate::sealed_boxes::SealedBoxes,
    /// **How wide a floor a sealed piece's box must hold to collide as it is
    /// drawn** ([`crate::sealed_boxes::SealedFloor`], `RULE` 122, ADR 0244):
    /// `RULE` 120's by default (the soak, the harnesses and every recording
    /// made before `RULE` 122); a flight's rules choose since `RULE` 122, the
    /// lowered one in both presets' columns. Read only under
    /// `sealed_boxes: Drawn`.
    pub sealed_floor: crate::sealed_boxes::SealedFloor,
    /// **How a standing boxed piece with an opening in the air is measured**
    /// ([`crate::open_boxes`], `RULE` 123, ADR 0245): both builds' world box
    /// of its vertices by default (the soak, the harnesses and every
    /// recording made before `RULE` 123); a flight's rules choose since
    /// `RULE` 123, its drawn triangles in both presets' columns. **It reaches
    /// the simulation** (the colliders and the support), so a net game's
    /// server and clients take it from the match's rules alike.
    pub open_boxes: crate::open_boxes::OpenBoxes,
    /// **How wide a floor a piece with an opening must hold to collide as it
    /// is drawn** ([`crate::open_boxes::OpenFloor`], `RULE` 131, ADR 0257):
    /// `RULE` 123's by default (the soak, the harnesses and every recording
    /// made before `RULE` 131); a flight's rules choose since `RULE` 131, the
    /// lowered one in both presets' columns. Read only under
    /// `open_boxes: Drawn`.
    pub open_floor: crate::open_boxes::OpenFloor,
}

impl Default for AssembleOptions {
    fn default() -> Self {
        Self {
            omit_unbound_images: true,
            realign: true,
            realign_volumes: true,
            effect_cards: false,
            scenery_images: true,
            ground_road: true,
            gather_wreck_parts: true,
            tower_crowns: crate::tower_crowns::Crowns::Clear,
            settle_structures: Footings::Doubtful,
            buz1_mesa: crate::buz1_mesa::Mesa::Mended,
            buz1_overlaps: crate::buz1_mesa::Overlaps::OneSurface,
            coincident: crate::coincident_faces::Coincident::OneSurface,
            turned_boxes: crate::turned_boxes::TurnedBoxes::World,
            sheet_floats: crate::sheet_floats::SheetFloats::Authored,
            slender_boxes: crate::slender_boxes::SlenderBoxes::Boxed,
            sealed_boxes: crate::sealed_boxes::SealedBoxes::Boxed,
            sealed_floor: crate::sealed_boxes::SealedFloor::Wide,
            open_boxes: crate::open_boxes::OpenBoxes::Boxed,
            open_floor: crate::open_boxes::OpenFloor::Wide,
        }
    }
}

impl AssembleOptions {
    /// The archive's placement, drawn and simulated, and only its own
    /// bindings: Titanium's world.
    pub const AUTHORED: Self = Self {
        omit_unbound_images: true,
        realign: false,
        realign_volumes: false,
        effect_cards: false,
        scenery_images: false,
        ground_road: false,
        gather_wreck_parts: false,
        tower_crowns: crate::tower_crowns::Crowns::Clear,
        settle_structures: Footings::Authored,
        buz1_mesa: crate::buz1_mesa::Mesa::Authored,
        buz1_overlaps: crate::buz1_mesa::Overlaps::Authored,
        coincident: crate::coincident_faces::Coincident::Authored,
        turned_boxes: crate::turned_boxes::TurnedBoxes::World,
        sheet_floats: crate::sheet_floats::SheetFloats::Authored,
        slender_boxes: crate::slender_boxes::SlenderBoxes::Boxed,
        sealed_boxes: crate::sealed_boxes::SealedBoxes::Boxed,
        sealed_floor: crate::sealed_boxes::SealedFloor::Wide,
        open_boxes: crate::open_boxes::OpenBoxes::Boxed,
        open_floor: crate::open_boxes::OpenFloor::Wide,
    };
}

/// Whether a world face is one the original submits nothing for: a textured
/// class (`0x5000`, `0x6000`, `0x7000`) whose registry identifier was never
/// bound. The other refusals the accessor makes (no frame, no image, a
/// failed gate) are not this rule's: the census finds none of them on a
/// world face but `wol4scn1`'s frame sets, whose images an install may hold
/// as loose files, and those stay as they were.
#[must_use]
pub fn missing_world_image(surface_word: u16, binding: &Result<usize, Unbound>) -> bool {
    matches!(surface_word >> 12, 5..=7) && matches!(binding, Err(Unbound::RegistryIdUnbound))
}

/// One model the archive authors off the frame its own object is built in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Realignment {
    /// The `POLY` name.
    pub poly: &'static str,
    /// [`mercs_assets::geometry_key::geometry_key`] of the decoded resource,
    /// so a different archive's model of the same name is left alone.
    pub geometry_key: &'static str,
    /// What to add to every vertex, in the resource's own authored axes
    /// (`POLY` units, `Z` as authored).
    pub authored_offset: [i32; 3],
}

/// **The whole table**, one entry. Further entries need the same proof: the
/// model's own wreck and companions agreeing on one offset.
pub const REALIGNMENTS: [Realignment; 1] = [Realignment {
    poly: "V_BFLEEF",
    geometry_key: "d5c13bc317c41ece23aa4dc5d1bde5265718b7b859e93fdcc1e91ce1c31ff79f",
    authored_offset: [-723, 44, 108],
}];

/// The offset to draw `mesh` (named `poly`) by, in the basis the mesh was
/// built in, or `None` for a model the table does not name.
#[must_use]
pub fn realignment(poly: &str, mesh: &Mesh) -> Option<[f32; 3]> {
    let entry = REALIGNMENTS
        .iter()
        .find(|entry| entry.poly.eq_ignore_ascii_case(poly))?;
    if mercs_assets::geometry_key::geometry_key(mesh) != entry.geometry_key {
        return None;
    }
    let [x, y, z] = entry.authored_offset.map(|value| value as f32);
    let z_sign = match mesh.basis {
        mercs_assets::mesh::Basis::LeftHandedAsAuthored => 1.0,
        mercs_assets::mesh::Basis::RightHandedNegatedZ => -1.0,
    };
    Some([x, y, z * z_sign])
}

/// **One placement the archive authors with a build scale its own
/// translation was not written for** (wave 5, A6).
///
/// Both builds scale a model's vertices by the placement's build scale as
/// the model is built (16-bit `0x10073BB5` stores it, `0x100741D4`-
/// `0x10074214` multiplies each vertex; 8-bit `0x10065AB0`,
/// `0x10065E20`-`0x10065E32`) and add the translation unscaled through the
/// placement's matrix (16-bit `0x1005E93D`-`0x1005E9A2`, the deferred
/// registration; `0x10070843`, the direct one). This project does the same
/// (`mercs_assets::scene::assemble`), so it draws what both originals draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rescale {
    /// The `POLY` name.
    pub poly: &'static str,
    /// The placement record as authored, its fingerprint: the build scale
    /// and the translation.
    pub authored_scale: [i32; 3],
    pub authored_translation: [i32; 3],
    /// The build scale the correction builds it with.
    pub corrected_scale: [i32; 3],
}

/// **The whole table**, one entry, placed twice: `TL1ROADI`, the road of
/// `tra1scn1` (`TRA1ARE1#0`) and `tra2scn1` (`TRA2ARE1#0`), the same record
/// in both resources. The model is one flat face 6,028 units up; the block
/// that places it scales every one of its placements `(1, 5, 1)`, the dunes
/// beside it included, and the road's translation, -5,913, cancels the
/// model's height at a scale of 1 (115 units, 1.15 m up) and not at 5
/// (24,227 units, 242 m up). A census of every placement whose `y` scale is
/// not 1 (`wreck_parts_and_roads::the_road_is_the_one_placement_its_scale_lifts`)
/// finds no other model lifted off the floor this way.
pub const RESCALES: [Rescale; 1] = [Rescale {
    poly: "TL1ROADI",
    authored_scale: [1, 5, 1],
    authored_translation: [64_086, -5_913, 73_720],
    corrected_scale: [1, 1, 1],
}];

/// The corrected build scale of a placement of `poly` authored with `scale`
/// and `translation`, or `None` for a placement [`RESCALES`] does not name.
#[must_use]
pub fn rescale(poly: &str, scale: [i32; 3], translation: [i32; 3]) -> Option<[i32; 3]> {
    RESCALES
        .iter()
        .find(|entry| {
            entry.poly.eq_ignore_ascii_case(poly)
                && entry.authored_scale == scale
                && entry.authored_translation == translation
        })
        .map(|entry| entry.corrected_scale)
}

/// `resolved` with every placement [`RESCALES`] names given its corrected
/// build scale, and the keys it changed, or `None` when it names none in
/// this resource. `poly` names a geometry identifier.
#[must_use]
pub fn rescaled<'p>(
    resolved: &mercs_formats::bwd_scene::SceneResolution,
    poly: impl Fn(i16) -> Option<&'p str>,
) -> Option<(
    mercs_formats::bwd_scene::SceneResolution,
    Vec<(i16, &'p str)>,
)> {
    let mut patched: Option<mercs_formats::bwd_scene::SceneResolution> = None;
    let mut keys = Vec::new();
    for (index, placement) in resolved.placements.iter().enumerate() {
        let record = placement.record;
        let Some(name) = poly(record.geometry_id) else {
            continue;
        };
        let Some(scale) = rescale(name, record.build_scale, record.translation) else {
            continue;
        };
        let copy = patched.get_or_insert_with(|| resolved.clone());
        copy.placements[index].record.build_scale = scale;
        keys.push((record.authored_instance_key, name));
    }
    patched.map(|copy| (copy, keys))
}

/// **One wreck part the archive hangs away from its wreck** (wave 5, A6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartMove {
    /// The wreck's `POLY` name.
    pub poly: &'static str,
    /// [`mercs_assets::geometry_key::geometry_key`] of the decoded wreck, so
    /// another archive's model of the same name is left alone.
    pub geometry_key: &'static str,
    /// The part's block name.
    pub block: &'static str,
    /// What to add to the part's vertices and its linkage, in the resource's
    /// own authored axes (`POLY` units, `Z` as authored).
    pub authored_offset: [i32; 3],
}

/// **The whole table**, one entry: `VCEAPRTA`, the wreck of `V_BAPRTA`, the
/// supply vehicle (dom1scn1 and five more placements). Five of its six parts
/// hang inside the truck's footprint (`x -988..1645`, `z -826..1335`, its
/// own axes); the sixth, `vc6aprta_0`, a 4 m piece the same shape as
/// `vc3aprta_0`, hangs from `(2416, 261, -3739)`, 44 m from the truck's
/// middle, and both archives author it so. The offset is **the least move
/// that puts the whole part inside the truck's footprint**, `(-965, 0,
/// 3118)` to a linkage at `(1451, 261, -621)`: the corner of the footprint
/// no other part takes, its height unchanged. A rule of this project's, put
/// to the owner with its renders; the census
/// (`wreck_parts_and_roads::every_wreck_part_against_its_standing_model`)
/// finds no other vehicle's wreck with a part hanging outside it.
pub const PART_MOVES: [PartMove; 1] = [PartMove {
    poly: "VCEAPRTA",
    geometry_key: VCEAPRTA_KEY,
    block: "vc6aprta_0",
    authored_offset: [-965, 0, 3118],
}];

/// `VCEAPRTA`'s geometry key in both archives (they hold the same bytes).
const VCEAPRTA_KEY: &str = "e42fa73d6533523e0234b9cb4084ec7131ae204149b37010cd91f224fa6e02d3";

/// The offset to move a part of `mesh` (named `poly`) by, in the basis the
/// mesh was built in, and the part's index among the model's parts, or
/// `None` for a model or part the table does not name.
#[must_use]
pub fn part_move(poly: &str, mesh: &Mesh) -> Option<(usize, [f32; 3])> {
    let entry = PART_MOVES
        .iter()
        .find(|entry| entry.poly.eq_ignore_ascii_case(poly))?;
    if mercs_assets::geometry_key::geometry_key(mesh) != entry.geometry_key {
        return None;
    }
    let part = mesh
        .drawn_blocks(0.0)
        .filter(|block| block.linkage.is_some())
        .position(|block| block.name.eq_ignore_ascii_case(entry.block))?;
    let [x, y, z] = entry.authored_offset.map(|value| value as f32);
    let z_sign = match mesh.basis {
        mercs_assets::mesh::Basis::LeftHandedAsAuthored => 1.0,
        mercs_assets::mesh::Basis::RightHandedNegatedZ => -1.0,
    };
    Some((part, [x, y, z * z_sign]))
}

/// **Move each part [`PART_MOVES`] names**, in every instance of `assembled`
/// whose model it names: the part's vertices and its pivot, by the table's
/// offset carried through the instance's build scale and its placement's
/// world matrix. Returns what moved, for the load log. Everything the world
/// builds from the instance (the faces, the part's pivot and reach, the
/// body sphere) follows.
pub fn gather_parts<'m>(
    resolved: &mercs_formats::bwd_scene::SceneResolution,
    assembled: &mut mercs_assets::scene::AssembledScene,
    resource: &str,
    model: impl Fn(u16) -> Option<(&'m str, &'m Mesh)>,
) -> Vec<Repaired> {
    let frames = mercs_assets::scene::world_matrices(resolved, mercs_assets::scene::SCENE_BASIS);
    let mut moved = Vec::new();
    for instance in &mut assembled.instances {
        let Some(frame) = frames.get(instance.placement).copied().flatten() else {
            continue;
        };
        let Some((poly, mesh)) = u16::try_from(instance.geometry_id).ok().and_then(&model) else {
            continue;
        };
        let Some((part, offset)) = part_move(poly, mesh) else {
            continue;
        };
        let Some(range) = instance.parts.get(part).map(|p| p.faces.clone()) else {
            continue;
        };
        let scaled = [0, 1, 2].map(|a| f64::from(offset[a] * instance.build_scale[a]));
        let [x, y, z] = frame.transform_point(scaled);
        let [ox, oy, oz] = frame.transform_point([0.0; 3]);
        #[allow(clippy::cast_possible_truncation)]
        let shift = [(x - ox) as f32, (y - oy) as f32, (z - oz) as f32];
        let mut vertices: Vec<u32> = instance.faces[range]
            .iter()
            .flat_map(|face| face.live_indices().iter().copied())
            .collect();
        vertices.sort_unstable();
        vertices.dedup();
        for index in vertices {
            if let Some(v) = instance.vertices.get_mut(index as usize) {
                v.x += shift[0];
                v.y += shift[1];
                v.z += shift[2];
            }
        }
        let pivot = &mut instance.parts[part].pivot;
        pivot.x += shift[0];
        pivot.y += shift[1];
        pivot.z += shift[2];
        if let Some(placement) = resolved.placements.get(instance.placement) {
            moved.push(Repaired {
                resource: resource.to_ascii_uppercase(),
                key: placement.record.authored_instance_key,
                poly: poly.to_owned(),
                what: format!(
                    "part {} moved ({:.0}, {:.0}, {:.0})",
                    PART_MOVES
                        .iter()
                        .find(|e| e.poly.eq_ignore_ascii_case(poly))
                        .map_or("?", |e| e.block),
                    shift[0],
                    shift[1],
                    shift[2]
                ),
            });
        }
    }
    moved
}

/// **Which of [`SETTLEMENTS`]' entries a world applies** (wave 5, W10 and
/// W11; `Rules::structure_footing`), in the order they were added: each
/// takes in the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Footings {
    /// None: every structure where the archive places it, as both original
    /// builds stand it.
    Authored,
    /// `sig2scn1`'s power plant alone (W10, `RULE` version 31): what
    /// `StructureFooting::Settled` means, for a recording made then.
    Sig2,
    /// sig2's plant and the stage 6 census's entries (W11, `RULE` version
    /// 33, placeholder): what `StructureFooting::SettledAll` means, for a
    /// recording made at 33 or 34.
    Census,
    /// Every entry: the census's and the two doubtful rows the owner chose
    /// to settle, `wol1scn1`'s, `wol3scn1`'s and `wol5scn1`'s trees and
    /// `gra1scn1`'s boat (W13, his Q14 of stage 6; `RULE` version 35,
    /// placeholder): the default.
    Doubtful,
}

/// **The destroyed form a root's static reveals**, a stub the `GT` record
/// names (`+0x0A`), which stands at the root's place and must move with it
/// (its wreck hangs from it and follows): its fingerprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledStub {
    /// The authored instance key.
    pub key: i16,
    /// The `POLY` name of its geometry.
    pub poly: &'static str,
    /// Its translation in its block, raw world units, as authored.
    pub translation: [i32; 3],
}

/// **One block-scoped placement a settlement lowers**, as the archive
/// authors it: its fingerprint, how far it drops and its destroyed form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledRoot {
    /// The authored instance key.
    pub key: i16,
    /// The `POLY` name of its geometry.
    pub poly: &'static str,
    /// Its translation in its block, raw world units, as authored.
    pub translation: [i32; 3],
    /// How far it is lowered, raw world units: the least gap between its
    /// drawn bottom and the ground under it, so nothing ends up buried.
    pub drop: i32,
    /// Its destroyed form, lowered by the same drop; `None` for a root no
    /// static reveals another form of.
    pub stub: Option<SettledStub>,
}

/// One root of the table (the stub's translation the root's own, as every
/// census row has it).
const fn root(
    key: i16,
    poly: &'static str,
    translation: [i32; 3],
    drop: i32,
    stub: Option<(i16, &'static str)>,
) -> SettledRoot {
    SettledRoot {
        key,
        poly,
        translation,
        drop,
        stub: match stub {
            Some((key, poly)) => Some(SettledStub {
                key,
                poly,
                translation,
            }),
            None => None,
        },
    }
}

/// **A resource whose structures the archive places off the ground**
/// (wave 5, W10; generalised for W11).
///
/// Both builds place a static by its block's transform over a floor at
/// `y = 0` and settle nothing (`docs/formats/bwd-scene-placement.md`), so a
/// structure stands wherever its block and translation put it. The
/// correction lowers each named root's translation, and its destroyed
/// form's, by the root's own drop before the resource is assembled;
/// everything hung from either (its wreck, its smoke card) follows its
/// parent, so a complex keeps its own layout. **Each root is guarded by its
/// own fingerprint**: the resource's name, its block's transform, its key,
/// model and translation, and its stub's key, model and translation; a root
/// whose numbers differ in any of them is left as it is, and so is
/// everything else in the resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settlement {
    /// The resource, as a closure names it.
    pub resource: &'static str,
    /// The translation of the block every root is scoped to, with no
    /// rotation and a build scale of one (`[0; 3]` also matches a root no
    /// block scopes, which stands at its own translation).
    pub block_translation: [i32; 3],
    /// The placements lowered.
    pub roots: &'static [SettledRoot],
    /// The table it belongs to: applied when the world's
    /// [`AssembleOptions::settle_structures`] takes it in.
    pub since: Footings,
}

/// **The whole table**: `sig2are2` (W10) and the stage 6 census's rows
/// (W11; `scratch-coordinator-6/research/stage6-buz1-footings-turrets.md`,
/// section 2, and its `w11-rows.md`). Every gap is authored placement height
/// in both archives over the floor plane or, for gra1, lut3/4/6, iva3/5 and
/// buz1, over the archive's sheet under the structure; both builds stand
/// them where they are authored. Each drop is the root's least gap
/// (16-bit archive), so its stub lands within 3 units of the ground.
/// **The research's doubtful rows the owner chose** (W13, his Q14 of stage
/// 6: "yes, the wol trees and gra1's boat need to be settled.") are entries
/// of their own, [`Footings::Doubtful`]: `wol1are1`'s, `wol3are1`'s and
/// `wol5are1`'s trees, 1.76 m and 11.76 m over their marsh sheets, and
/// `gra1are1`'s boat, 73 cm over the dry seabed (its own model starts there).
/// **Not here** (his Q14: the other doubtful rows "stay as authored", and his
/// Q15: the sunk ones "leave them"): the raised pipes, the hovering DropShips
/// and their shadow cards, the Aerotechs 416 m up, the crash pieces, out1's
/// ramps, mcc4's platform; and every sunk structure.
pub const SETTLEMENTS: [Settlement; 21] = [
    // `sig2are2`, the power plant of `sig2scn1` (the only scene whose
    // closure holds it, through `sig2wld1`), placed by `sig2wld1`'s `BLKX`
    // at `(20100, 1000, -100300)`. Its two cooling towers `S_BNUCTR` (#1,
    // #7, "Nuclear Reactor"), its transformer `S_BNUCBA` (#3, "Power
    // Transformer") and their stubs `SAANUCTR` (#0, #6) and `SAANUCBA` (#2)
    // sit at `-858` in the block, so their bases stand at `1000 - 858 =
    // 142` over the floor (the towers' and stubs' lowest vertex is 0, the
    // transformer's -3: 1.42 and 1.39 m up). The wrecks `SCFNUCTR` (#5, #8)
    // and `SCFNUCBA` (#4) hang at the stubs' origins, the smoke cards
    // `SMO1_3` (#9) and `SMO1_4` (#10) 36 m over the towers. One number for
    // the whole block, 142: the towers and stubs land flush and the
    // transformer's collider 3 cm under the floor (the owner's Q20 of stage
    // 5: "This is fine.").
    Settlement {
        resource: "sig2are2",
        block_translation: [20_100, 1_000, -100_300],
        roots: &[
            SettledRoot {
                key: 1,
                poly: "S_BNUCTR",
                translation: [-2_100, -858, -3_800],
                drop: 142,
                stub: Some(SettledStub {
                    key: 0,
                    poly: "SAANUCTR",
                    translation: [-2_100, -858, -2_500],
                }),
            },
            SettledRoot {
                key: 3,
                poly: "S_BNUCBA",
                translation: [700, -858, 1_000],
                drop: 142,
                stub: Some(SettledStub {
                    key: 2,
                    poly: "SAANUCBA",
                    translation: [700, -858, 600],
                }),
            },
            SettledRoot {
                key: 7,
                poly: "S_BNUCTR",
                translation: [1_938, -858, -3_800],
                drop: 142,
                stub: Some(SettledStub {
                    key: 6,
                    poly: "SAANUCTR",
                    translation: [1_938, -858, -2_153],
                }),
            },
        ],
        since: Footings::Sig2,
    },
    // buz1scn1's platform: the headquarters `S_BAPBSE` 1.99 m over the
    // plateau's sheet (`TL1CRCLD`, y 185,904), its stub 21 cm under once
    // lowered; the power supply `S_BNUCBE` ("Structure") 1.96 m over
    // `TL1CRCLC`, flush, its stub 3 cm proud (the owner's Q4 of stage 5).
    Settlement {
        resource: "buz1are1",
        block_translation: [0; 3],
        roots: &[
            root(
                1,
                "S_BAPBSE",
                [-34_708, 186_103, 7_855],
                199,
                Some((0, "SA1APBSE")),
            ),
            root(
                10,
                "S_BNUCBE",
                [20_177, 186_103, -4_539],
                196,
                Some((8, "SA1NUCBE")),
            ),
        ],
        since: Footings::Census,
    },
    // dow2scn1's downed supply ship, 16 cm up.
    Settlement {
        resource: "dow2are1",
        block_translation: [0; 3],
        roots: &[root(
            2,
            "V_1DROPX",
            [1_566, 0, 8_908],
            16,
            Some((1, "VA1DROPX")),
        )],
        since: Footings::Census,
    },
    // gra1scn1's ten church buildings, 31 cm over the town's sheet
    // (`TL1GRAVA`).
    Settlement {
        resource: "gra1are1",
        block_translation: [0; 3],
        roots: &[
            root(
                17,
                "S_BCHRCA",
                [-14_565, 3_393, 40_543],
                31,
                Some((16, "SA1CHRCA")),
            ),
            root(
                19,
                "S_BCHRCB",
                [-636, 3_393, 46_327],
                31,
                Some((18, "SA1CHRCB")),
            ),
            root(
                21,
                "S_BCHRCC",
                [-2_785, 3_393, 42_079],
                31,
                Some((20, "SA1CHRCC")),
            ),
            root(
                23,
                "S_BCHRCD",
                [-1_985, 3_393, 36_279],
                31,
                Some((22, "SA1CHRCD")),
            ),
            root(
                25,
                "S_BCHRCE",
                [-7_185, 3_393, 46_979],
                31,
                Some((24, "SA1CHRCE")),
            ),
            root(
                27,
                "S_BCHRCH",
                [-15_985, 3_393, 45_479],
                31,
                Some((26, "SA1CHRCH")),
            ),
            root(
                29,
                "S_BCHRCI",
                [-15_275, 3_393, 34_109],
                31,
                Some((28, "SA1CHRCI")),
            ),
            root(
                31,
                "S_BCHRCF",
                [-8_953, 3_393, 39_211],
                31,
                Some((30, "SA1CHRCF")),
            ),
            root(
                33,
                "S_BCHRCG",
                [-3_485, 3_393, 31_279],
                31,
                Some((32, "SA1CHRCG")),
            ),
            root(
                35,
                "S_BCHRCJ",
                [-11_957, 3_393, 30_809],
                31,
                Some((34, "SA1CHRCJ")),
            ),
        ],
        since: Footings::Census,
    },
    // gra1scn1's two water-tank yards, 36 cm over `TL1GRAVA`; the fourth
    // tank of the first yard is a bare stub (#9) no contact names, always
    // drawn.
    Settlement {
        resource: "gra1are2",
        block_translation: [-24_200, 3_400, 36_100],
        roots: &[
            root(1, "S_1BSTNK", [-2_000, 0, 2_000], 36, Some((0, "SA1BSTNK"))),
            root(4, "S_1BSTNK", [2_000, 0, 2_000], 36, Some((3, "SA1BSTNK"))),
            root(
                7,
                "S_1BSTNK",
                [-2_000, 0, -2_000],
                36,
                Some((6, "SA1BSTNK")),
            ),
            root(9, "SA1BSTNK", [2_000, 0, -2_000], 36, None),
        ],
        since: Footings::Census,
    },
    Settlement {
        resource: "gra1are3",
        block_translation: [5_400, 3_400, 39_700],
        roots: &[
            root(1, "S_1BSTNK", [-2_000, 0, 2_000], 36, Some((0, "SA1BSTNK"))),
            root(4, "S_1BSTNK", [2_000, 0, 2_000], 36, Some((3, "SA1BSTNK"))),
            root(
                7,
                "S_1BSTNK",
                [-2_000, 0, -2_000],
                36,
                Some((6, "SA1BSTNK")),
            ),
            root(
                10,
                "S_1BSTNK",
                [2_000, 0, -2_000],
                36,
                Some((9, "SA1BSTNK")),
            ),
        ],
        since: Footings::Census,
    },
    // iva3scn1's and iva5scn1's ATV, 56 cm over the canyon floor's sheet
    // (`TL1IVAMF`).
    Settlement {
        resource: "iva3are1",
        block_translation: [0; 3],
        roots: &[root(
            15,
            "V_BAPRTA",
            [-87_789, 25_894, -74_163],
            56,
            Some((14, "VA1APRTA")),
        )],
        since: Footings::Census,
    },
    Settlement {
        resource: "iva5are1",
        block_translation: [0; 3],
        roots: &[root(
            15,
            "V_BAPRTA",
            [-87_789, 25_894, -74_163],
            56,
            Some((14, "VA1APRTA")),
        )],
        since: Footings::Census,
    },
    // lut3scn1's, lut4scn1's and lut6scn1's scrap, 16.5 to 28.5 cm over the
    // valley's sloping sheet (`TL1LUTRA`).
    Settlement {
        resource: "lut3are1",
        block_translation: [0; 3],
        roots: &[root(
            8,
            "S_1DEADC",
            [-23_442, 5_358, -30_033],
            16,
            Some((7, "SA1DEADC")),
        )],
        since: Footings::Census,
    },
    Settlement {
        resource: "lut4are1",
        block_translation: [0; 3],
        roots: &[root(
            134,
            "S_1DEADC",
            [-23_442, 5_358, -30_033],
            16,
            Some((133, "SA1DEADC")),
        )],
        since: Footings::Census,
    },
    Settlement {
        resource: "lut6are1",
        block_translation: [0; 3],
        roots: &[root(
            8,
            "S_1DEADC",
            [-23_442, 5_358, -30_033],
            16,
            Some((7, "SA1DEADC")),
        )],
        since: Footings::Census,
    },
    // med1scn1's medical facility and the eight posts at its translation,
    // 28 cm up (the "28" family, with rog1 and sur1).
    Settlement {
        resource: "med1are1",
        block_translation: [0; 3],
        roots: &[
            root(
                25,
                "S_1FLRAA",
                [-220_442, 28, -187_190],
                28,
                Some((24, "SA1FLRAA")),
            ),
            root(44, "S_1BSTLA", [-220_442, 28, -187_190], 28, None),
            root(45, "S_1BSTLB", [-220_442, 28, -187_190], 28, None),
            root(46, "S_1BSTLC", [-220_442, 28, -187_190], 28, None),
            root(47, "S_1BSTLD", [-220_442, 28, -187_190], 28, None),
            root(48, "S_1BSTLE", [-220_442, 28, -187_190], 28, None),
            root(49, "S_1BSTLF", [-220_442, 28, -187_190], 28, None),
            root(50, "S_1BSTLG", [-220_442, 28, -187_190], 28, None),
            root(51, "S_1BSTLH", [-220_442, 28, -187_190], 28, None),
        ],
        since: Footings::Census,
    },
    // out1scn1's town: five buildings 84 cm up, nine 29 cm.
    Settlement {
        resource: "out1are3",
        block_translation: [0, 0, 86_600],
        roots: &[
            root(1, "S_1LUTBF", [2_020, 84, 1_494], 84, Some((0, "SA1LUTBF"))),
            root(3, "S_1LUTBI", [7_180, 84, 3_221], 84, Some((2, "SA1LUTBI"))),
            root(5, "S_1LUTBM", [5_477, 84, 6_647], 84, Some((4, "SA1LUTBM"))),
            root(7, "S_1LUTBO", [9_609, 84, -878], 84, Some((6, "SA1LUTBO"))),
            root(9, "S_1LUTBP", [1_904, 84, 5_511], 84, Some((8, "SA1LUTBP"))),
            root(
                16,
                "S_1LUTBH",
                [-3_776, 29, 10_514],
                29,
                Some((15, "SA1LUTBH")),
            ),
            root(
                18,
                "S_1LUTBJ",
                [358, 29, 10_775],
                29,
                Some((17, "SA1LUTBJ")),
            ),
            root(
                20,
                "S_1LUTBK",
                [-3_388, 29, 6_027],
                29,
                Some((19, "SA1LUTBK")),
            ),
            root(
                22,
                "S_1LUTBL",
                [3_730, 29, 10_317],
                29,
                Some((21, "SA1LUTBL")),
            ),
            root(
                28,
                "S_1LUTBF",
                [-4_185, 29, -3_552],
                29,
                Some((27, "SA1LUTBF")),
            ),
            root(
                30,
                "S_1LUTBI",
                [975, 29, -1_826],
                29,
                Some((29, "SA1LUTBI")),
            ),
            root(
                32,
                "S_1LUTBM",
                [-728, 29, 1_601],
                29,
                Some((31, "SA1LUTBM")),
            ),
            root(
                34,
                "S_1LUTBO",
                [5_821, 29, -3_024],
                29,
                Some((33, "SA1LUTBO")),
            ),
            root(
                36,
                "S_1LUTBP",
                [-4_301, 29, 464],
                29,
                Some((35, "SA1LUTBP")),
            ),
        ],
        since: Footings::Census,
    },
    // rog1scn1's nuclear complex at y 28: four reactors, the transformer
    // (its base -3, so 25 lands it flush and its stub 3 cm proud) and five
    // structures.
    Settlement {
        resource: "rog1are1",
        block_translation: [0; 3],
        roots: &[
            root(
                17,
                "S_BNUCTR",
                [168_450, 28, 77_503],
                28,
                Some((16, "SAANUCTR")),
            ),
            root(
                19,
                "S_BNUCBA",
                [171_550, 28, 74_703],
                25,
                Some((18, "SAANUCBA")),
            ),
            root(
                21,
                "S_BNUCBB",
                [174_450, 28, 75_503],
                29,
                Some((20, "SAANUCBB")),
            ),
            root(
                26,
                "S_BNUCBB",
                [174_450, 28, 77_503],
                29,
                Some((25, "SAANUCBB")),
            ),
            root(
                29,
                "S_BNUCBB",
                [174_450, 28, 79_503],
                29,
                Some((28, "SAANUCBB")),
            ),
            root(
                32,
                "S_BNUCBB",
                [174_450, 28, 73_503],
                29,
                Some((31, "SAANUCBB")),
            ),
            root(
                35,
                "S_BNUCBB",
                [174_450, 28, 71_503],
                29,
                Some((34, "SAANUCBB")),
            ),
            root(
                38,
                "S_BNUCTR",
                [168_797, 28, 73_465],
                28,
                Some((37, "SAANUCTR")),
            ),
            root(
                41,
                "S_BNUCTR",
                [163_450, 28, 77_603],
                28,
                Some((40, "SAANUCTR")),
            ),
            root(
                44,
                "S_BNUCTR",
                [163_350, 28, 72_003],
                28,
                Some((43, "SAANUCTR")),
            ),
        ],
        since: Footings::Census,
    },
    // sur1scn1's chemical plant at y 28 (its raised pipes, #15 and #19, are
    // the owner's to decide).
    Settlement {
        resource: "sur1are1",
        block_translation: [0; 3],
        roots: &[
            root(
                11,
                "S_BCHEMC",
                [182_845, 28, 183_278],
                28,
                Some((10, "SAACHEMC")),
            ),
            root(
                13,
                "S_BCHEME",
                [187_345, 28, 184_278],
                28,
                Some((12, "SA1CHEME")),
            ),
            root(
                17,
                "S_BCHEMA",
                [179_660, 28, 187_307],
                28,
                Some((16, "SA1CHEMA")),
            ),
            root(
                25,
                "S_BCHEMA",
                [181_783, 28, 187_307],
                28,
                Some((24, "SA1CHEMA")),
            ),
            root(
                28,
                "S_BCHEMA",
                [183_781, 28, 187_307],
                28,
                Some((27, "SA1CHEMA")),
            ),
        ],
        since: Footings::Census,
    },
    // tra1scn1's and tra2scn1's hangar `S_BAPBSE` 42 cm up and power plant
    // `S_BNUCBE` 1.42 m up (buz1's models).
    Settlement {
        resource: "tra1are1",
        block_translation: [0; 3],
        roots: &[
            root(
                27,
                "S_BAPBSE",
                [29_014, 42, 154_049],
                42,
                Some((26, "SA1APBSE")),
            ),
            root(
                36,
                "S_BNUCBE",
                [29_333, 145, 166_247],
                142,
                Some((34, "SA1NUCBE")),
            ),
        ],
        since: Footings::Census,
    },
    Settlement {
        resource: "tra2are1",
        block_translation: [0; 3],
        roots: &[
            root(
                27,
                "S_BAPBSE",
                [29_014, 42, 154_049],
                42,
                Some((26, "SA1APBSE")),
            ),
            root(
                36,
                "S_BNUCBE",
                [29_333, 145, 166_247],
                142,
                Some((34, "SA1NUCBE")),
            ),
        ],
        since: Footings::Census,
    },
    // **The owner's doubtful rows** (W13, his Q14 of stage 6). gra1scn1's
    // boat `S_1BOATA` ("Boat", #11), on the dry seabed's floor (`GRA1GRO1`,
    // Gravenhague's dry ocean: no water is drawn there), its own model
    // starting 73 cm over its origin; its stub `SA1BOATA` (#10) at its
    // place. gra1are1's census entry above holds the churches; this one
    // the boat alone.
    Settlement {
        resource: "gra1are1",
        block_translation: [0; 3],
        roots: &[root(
            11,
            "S_1BOATA",
            [-14_076, 0, -15_937],
            73,
            Some((10, "SA1BOATA")),
        )],
        since: Footings::Doubtful,
    },
    // wol1scn1's two trees `S_BTREEA` ("Tree", #8 and #11), destructible
    // statics with a stub `SA1TREEA` each (not the Enhanced dressing's
    // trees), 1.76 m over the marsh's sheets (`TLAWOLMA`, `TLAWOLMD`, y
    // 1,901).
    Settlement {
        resource: "wol1are1",
        block_translation: [0; 3],
        roots: &[
            root(
                8,
                "S_BTREEA",
                [82_701, 2_077, 17_754],
                176,
                Some((7, "SA1TREEA")),
            ),
            root(
                11,
                "S_BTREEA",
                [-89_787, 2_077, 21_104],
                176,
                Some((10, "SA1TREEA")),
            ),
        ],
        since: Footings::Doubtful,
    },
    // wol3scn1's and wol5scn1's: the same trees placed 1,000 units higher
    // over sheets at the same height, 11.76 m up.
    Settlement {
        resource: "wol3are1",
        block_translation: [0; 3],
        roots: &[
            root(
                17,
                "S_BTREEA",
                [82_701, 3_077, 17_754],
                1_176,
                Some((16, "SA1TREEA")),
            ),
            root(
                20,
                "S_BTREEA",
                [-89_787, 3_077, 21_104],
                1_176,
                Some((19, "SA1TREEA")),
            ),
        ],
        since: Footings::Doubtful,
    },
    Settlement {
        resource: "wol5are1",
        block_translation: [0; 3],
        roots: &[
            root(
                32,
                "S_BTREEA",
                [82_701, 3_077, 17_754],
                1_176,
                Some((31, "SA1TREEA")),
            ),
            root(
                35,
                "S_BTREEA",
                [25_763, 3_077, 103_161],
                1_176,
                Some((34, "SA1TREEA")),
            ),
            root(
                38,
                "S_BTREEA",
                [-89_787, 3_077, 21_104],
                1_176,
                Some((37, "SA1TREEA")),
            ),
        ],
        since: Footings::Doubtful,
    },
];

/// A placement [`AssembleOptions::settle_structures`] lowered, for the load
/// log and for the statics' positions ([`crate::world::MissionWorld::install`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Settled {
    /// The resource, upper-cased, and the placement's authored key.
    pub resource: String,
    pub key: i16,
    pub poly: String,
    /// How far its origin moved, in world axes.
    pub shift: [f32; 3],
}

/// The entries of [`SETTLEMENTS`] for `resource` that `footings` takes in,
/// in the table's order (a resource may have one a table: `gra1are1`'s
/// churches are the census's, its boat the owner's doubtful row's).
pub fn settlements(
    resource: &str,
    footings: Footings,
) -> impl Iterator<Item = &'static Settlement> + '_ {
    SETTLEMENTS.iter().filter(move |entry| {
        entry.since != Footings::Authored
            && entry.since <= footings
            && entry.resource.eq_ignore_ascii_case(resource)
    })
}

/// `resolved` (the resource `resource`) with every root of the entries of
/// [`SETTLEMENTS`] `footings` takes in lowered by its drop, with its stub,
/// and every placement that moved; `None` when no entry applies or no
/// root's numbers are its entry's. `poly` names a geometry identifier.
#[must_use]
pub fn settled<'p>(
    resolved: &mercs_formats::bwd_scene::SceneResolution,
    resource: &str,
    footings: Footings,
    poly: impl Fn(i16) -> Option<&'p str>,
) -> Option<(mercs_formats::bwd_scene::SceneResolution, Vec<Settled>)> {
    let mut lowered: Vec<(usize, i32)> = Vec::new();
    for entry in settlements(resource, footings) {
        lowered.extend(lowered_roots(resolved, entry, &poly));
    }
    if lowered.is_empty() {
        return None;
    }
    let mut patched = resolved.clone();
    for &(index, drop) in &lowered {
        patched.placements[index].record.translation[1] -= drop;
    }
    let before = mercs_assets::scene::placement_origins(resolved, mercs_assets::scene::SCENE_BASIS);
    let after = mercs_assets::scene::placement_origins(&patched, mercs_assets::scene::SCENE_BASIS);
    let moved = resolved
        .placements
        .iter()
        .enumerate()
        .filter(|(_, p)| p.record.geometry_id > 0)
        .filter_map(|(index, placement)| {
            let (Some(Some(a)), Some(Some(b))) = (before.get(index), after.get(index)) else {
                return None;
            };
            (a != b).then(|| {
                let record = placement.record;
                Settled {
                    resource: resource.to_ascii_uppercase(),
                    key: record.authored_instance_key,
                    poly: poly(record.geometry_id).unwrap_or("?").to_owned(),
                    shift: [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                }
            })
        })
        .collect();
    Some((patched, moved))
}

/// Each root of `entry` found in `resolved` with its numbers, and its stub,
/// by their placements' indices, with the root's drop.
fn lowered_roots<'p>(
    resolved: &mercs_formats::bwd_scene::SceneResolution,
    entry: &Settlement,
    poly: &impl Fn(i16) -> Option<&'p str>,
) -> Vec<(usize, i32)> {
    use mercs_formats::bwd_scene::PlacementSpace;
    // The placement of `key`, if it is scoped as the entry says and its
    // model and translation are the authored ones.
    let find = |key: i16, name: &str, translation: [i32; 3]| -> Option<usize> {
        let (index, placement) = resolved
            .placements
            .iter()
            .enumerate()
            .find(|(_, p)| p.record.authored_instance_key == key)?;
        let scoped = match placement.space {
            PlacementSpace::Block { block } => {
                let transform = resolved.blocks.get(block)?.transform;
                transform.translation == entry.block_translation
                    && transform.rotation == [0; 3]
                    && transform.build_scale == [1; 3]
            }
            PlacementSpace::Unattached => entry.block_translation == [0; 3],
            PlacementSpace::ParentInstance { .. } => false,
        };
        (scoped
            && placement.record.translation == translation
            && poly(placement.record.geometry_id).is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .then_some(index)
    };
    let mut lowered: Vec<(usize, i32)> = Vec::new();
    for root in entry.roots {
        let Some(index) = find(root.key, root.poly, root.translation) else {
            continue;
        };
        let stub = match root.stub {
            Some(stub) => match find(stub.key, stub.poly, stub.translation) {
                Some(stub) => Some(stub),
                None => continue,
            },
            None => None,
        };
        lowered.push((index, root.drop));
        lowered.extend(stub.map(|stub| (stub, root.drop)));
    }
    lowered
}

/// A placement [`AssembleOptions::ground_road`] or
/// [`AssembleOptions::gather_wreck_parts`] changed, for the load log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repaired {
    pub resource: String,
    pub key: i16,
    pub poly: String,
    /// What was done, in words.
    pub what: String,
}

/// A face [`AssembleOptions::omit_unbound_images`] left out, for the load log.
#[derive(Debug, Clone, PartialEq)]
pub struct OmittedImage {
    /// The resource, upper-cased, and the placement's authored key.
    pub resource: String,
    pub key: i16,
    /// The face's biased channel, the identifier nothing bound.
    pub channel: u16,
    /// **Where the face stood**, its corners in world axes as it would have
    /// been drawn: what the Enhanced plumes stand on the card's place and
    /// size by (item 9). Empty when a corner's vertex was missing.
    pub corners: Vec<[f32; 3]>,
}

/// A placement [`AssembleOptions::realign`] moved, for the load log.
#[derive(Debug, Clone, PartialEq)]
pub struct Realigned {
    pub resource: String,
    pub key: i16,
    pub poly: String,
    /// How far its faces moved, in world axes.
    pub shift: [f32; 3],
}

/// **The models that are a craft's shadow laid on the floor** (`RULE` 109,
/// `mercs_sim::path_clearance`): `S_1CRSDW`, the flat black sheet, 101 by
/// 110 m, that the archive hangs 30 m under the carrier `S_1CRIER` so that
/// it lies on `y = 0` while the hull flies at 30 m (`dou1scn1`, `dom1scn1`
/// and `rec2scn1` on a path task; `rec1scn1` and `sur1scn1` standing, which
/// the owner left as authored). The only such sheet any placed object
/// carries (every `OBJ` record of the archive scanned, 2026-11-25).
///
/// What follows from being one: when the rule lifts a carrier over a
/// mountain the sheet **stays at its authored height**, in the simulation
/// (its box is a collider and a surface a Mech stands on) and drawn (the
/// owner: "Stays on the floor"); and a client that casts real shadows does
/// not draw it at all (his checklist 31: "we should remove it in enhanced
/// mode"). [`crate::world::MissionWorld::grounded_sheets`] lists the
/// placements.
pub const GROUNDED_SHEETS: [&str; 1] = ["S_1CRSDW"];

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_assets::mesh::{Basis, Mesh};

    /// The rule takes the three textured classes and the one reason.
    #[test]
    fn only_an_unbound_textured_face_is_left_out() {
        let unbound = Err(Unbound::RegistryIdUnbound);
        for word in [0x5DE5_u16, 0x6123, 0x7FAD] {
            assert!(missing_world_image(word, &unbound), "{word:#06x}");
            assert!(
                !missing_world_image(word, &Ok(3)),
                "a bound {word:#06x} draws"
            );
            assert!(
                !missing_world_image(word, &Err(Unbound::NoFrame)),
                "a frame set the install may hold draws"
            );
        }
        for word in [0x0012_u16, 0x1012, 0x4012, 0xA012] {
            assert!(
                !missing_world_image(word, &unbound),
                "{word:#06x} is untextured and has its own consumer"
            );
        }
    }

    /// The options default to the corrections, the realigned volumes with
    /// the drawing; the authored world is Titanium's.
    #[test]
    fn the_defaults_are_the_corrections() {
        let options = AssembleOptions::default();
        assert!(options.omit_unbound_images);
        assert!(options.realign && options.realign_volumes);
        assert!(
            options.scenery_images,
            "the road line and billboard, both presets"
        );
        assert!(!options.effect_cards, "the cards are Classic's");
        assert_eq!(options.buz1_mesa, crate::buz1_mesa::Mesa::Mended);
        assert_eq!(
            options.buz1_overlaps,
            crate::buz1_mesa::Overlaps::OneSurface
        );
        let authored = AssembleOptions::AUTHORED;
        assert_eq!(authored.buz1_mesa, crate::buz1_mesa::Mesa::Authored);
        assert_eq!(authored.buz1_overlaps, crate::buz1_mesa::Overlaps::Authored);
        assert!(authored.omit_unbound_images);
        assert!(!authored.realign && !authored.realign_volumes);
        assert!(!authored.effect_cards && !authored.scenery_images);
        assert_eq!(authored.settle_structures, Footings::Authored);
        assert_eq!(options.settle_structures, Footings::Doubtful);
    }

    /// **The footings' tables**: `Sig2` (a recording at `RULE` 31 or 32)
    /// takes sig2's plant alone, `Census` (33 or 34) it and the census's,
    /// `Doubtful` every entry, `Authored` none; the table holds sig2's three
    /// roots, the census's 68 in sixteen resources and the owner's doubtful
    /// rows' 8 in four (gra1are1's boat beside its census entry), each key
    /// once in its resource, each census drop between 1 cm and 2 m and each
    /// doubtful one the research's gap (73 cm, 1.76 m, 11.76 m).
    #[test]
    fn the_footings_take_their_own_entries() {
        let applied = |footings| {
            SETTLEMENTS
                .iter()
                .filter(|e| settlements(e.resource, footings).any(|s| s == *e))
                .map(|e| e.resource)
                .collect::<Vec<_>>()
        };
        assert!(applied(Footings::Authored).is_empty());
        assert_eq!(applied(Footings::Sig2), ["sig2are2"]);
        assert_eq!(applied(Footings::Census).len(), 17);
        assert_eq!(applied(Footings::Doubtful).len(), SETTLEMENTS.len());
        assert_eq!(
            settlements("SIG2ARE2", Footings::Sig2).collect::<Vec<_>>(),
            [&SETTLEMENTS[0]]
        );
        assert_eq!(settlements("buz1are1", Footings::Sig2).count(), 0);
        assert_eq!(settlements("BUZ1ARE1", Footings::Census).count(), 1);
        assert_eq!(settlements("wol3are1", Footings::Census).count(), 0);
        assert_eq!(settlements("WOL3ARE1", Footings::Doubtful).count(), 1);
        assert_eq!(settlements("gra1are1", Footings::Census).count(), 1);
        assert_eq!(settlements("GRA1ARE1", Footings::Doubtful).count(), 2);
        let of = |since| -> Vec<&Settlement> {
            SETTLEMENTS.iter().filter(|e| e.since == since).collect()
        };
        let census = of(Footings::Census);
        assert_eq!(census.len(), 16);
        assert_eq!(census.iter().map(|e| e.roots.len()).sum::<usize>(), 68);
        let doubtful = of(Footings::Doubtful);
        assert_eq!(
            doubtful.iter().map(|e| e.resource).collect::<Vec<_>>(),
            ["gra1are1", "wol1are1", "wol3are1", "wol5are1"]
        );
        assert_eq!(doubtful.iter().map(|e| e.roots.len()).sum::<usize>(), 8);
        assert_eq!(SETTLEMENTS[0].roots.len(), 3);
        let mut resources: Vec<&str> = SETTLEMENTS.iter().map(|e| e.resource).collect();
        resources.dedup();
        for resource in resources {
            let mut keys: Vec<i16> = settlements(resource, Footings::Doubtful)
                .flat_map(|e| e.roots)
                .flat_map(|r| std::iter::once(r.key).chain(r.stub.map(|s| s.key)))
                .collect();
            let count = keys.len();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), count, "{resource}: a key twice");
        }
        for entry in &SETTLEMENTS {
            for root in entry.roots {
                let drops: &[i32] = if entry.since == Footings::Doubtful {
                    &[73, 176, 1_176]
                } else {
                    &[]
                };
                assert!(
                    (1..=200).contains(&root.drop) && drops.is_empty()
                        || drops.contains(&root.drop),
                    "{}#{}",
                    entry.resource,
                    root.key
                );
            }
        }
    }

    /// A model of the right name with other geometry is not moved.
    #[test]
    fn the_key_guards_the_name() {
        let mesh = Mesh {
            blocks: Vec::new(),
            basis: Basis::RightHandedNegatedZ,
        };
        assert_eq!(realignment("V_BFLEEF", &mesh), None);
        assert_eq!(realignment("S_1BSTNK", &mesh), None);
    }
}
