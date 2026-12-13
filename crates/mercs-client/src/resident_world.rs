//! **The mission world drawn from meshes the device holds** (stream F, tasks
//! F1 to F3 of `docs/PLAN_ENHANCED_WORLD_AND_VR.md`): which faces go that
//! way, how they are chunked and placed about the eye, the order the
//! translucent ones are drawn in, and the switch.
//!
//! **The Graphics page's world renderer, the GPU world by default**
//! ([ADR 0045], the owner's answer 12 of wave 2;
//! `crate::graphics_settings::world_renderer`, its lever
//! `MERCS_WORLD_RENDERER=cpu|gpu`), and under remade textures or assets
//! unless `MERCS_WORLD_RENDERER=cpu` explicitly requests diagnosis
//! (A3; [`requested`]). With *CPU* chosen and the original
//! textures nothing here is built, `Client::world_seen` hands every face to
//! the stage as before, and the frame is the stage's to the pixel. With
//! *GPU* (or the remade textures) and a hardware device
//! up, the mission's world faces, its backdrop and its floor are uploaded
//! once (`crate::hardware::world`) and each frame `Client::world_seen`
//! hands the device runs of them in place of the faces themselves, through
//! the same gather, the same node cull, the same destroyed-object
//! bookkeeping and the same carries the stage's faces go through. The
//! software renderer, and a device that refuses the upload, draw the world
//! through the stage whatever is chosen.
//!
//! [ADR 0045]: ../../../docs/decisions/0045-the-resident-world-renderer.md
//!
//! # What goes this way, and what stays with the stage
//!
//! **The world's faces**, every one the stage would draw from its own
//! corners: opaque, keyed (a translucent image), or on the animated sky
//! channel. A face with an outline or a depth offset stays with the stage;
//! the census (`mercs-app`'s `resident_world_census`) finds neither among the
//! world's 189,851 faces or the backdrop's 1,254, so in practice that is
//! none. **The backdrop**, re-centred on the camera by its placement rather
//! than by moving its faces, unlit, scrolled, keyed in the order it is
//! authored. **The floor**, its one face re-centred the same way, its
//! world-anchored texels handed in each frame, drawn with its depth offset
//! behind the roads in its plane.
//!
//! Everything else in the frame — the actors, the remade Mechs, the
//! shadows, sprites, particles, glows and the cockpit — is the stage's as
//! before, and the panes, the radar's plan and the image enhancement view
//! draw the world through the stage too.
//!
//! # The passes and their order
//!
//! Each run is drawn in the pass, with the reach and the sky animation, the
//! stage would have drawn its faces in, and at the same point in the frame:
//! the far scenery's runs (with no far distance, the sky held still, keyed
//! faces keyed in place), the lit world's opaque runs, the floor after the
//! stage's opaque faces, the backdrop after the remade Mechs, and **the
//! translucent faces merged into the stage's far-to-near tail**. The stage
//! sorts the frame's translucent faces by the mean of their corners' view
//! depth, stably, after the world's faces and before the actors'; the
//! world's translucent faces are kept out of the runs, measured with the
//! same expression on the same corners (carried where a carry moves them),
//! and merged with the stage's sorted list, ties to the world's
//! ([`interleave`]). The merged order is the stage's to the face.
//!
//! # What of the stage's look is not reproduced
//!
//! Measured on `--selftest` frames of eight maps under both presets (the
//! F2 report): at most about a tenth of a per cent of a frame's pixels
//! differ by more than 8 levels, and those are these.
//!
//! - **The world's coordinates.** The stage transforms `f32` world
//!   positions by a matrix holding the eye's translation; this path places
//!   each chunk about the eye in `f64`. Far from the origin (`sig2scn1`'s
//!   world reaches 300,000 units, where an `f32` is a fortieth of a unit
//!   apart, and the floor's corners twice that) the stage's corners and
//!   texels are quantised and this path's are not, so where a texel is
//!   minified many times over (the floor towards the horizon) the two pick
//!   different texels for scattered single pixels under the nearest fetch,
//!   and differ by a few levels under the linear one.
//! - **Rasterisation.** The stage fans the clipped polygon and the GPU clips
//!   each triangle, so a pixel on an edge can land on the other side. The
//!   texels do follow the stage's triangles: a face whose texels are not one
//!   affine map draws through the stage's own fan wherever a plane cuts it
//!   (see `crate::hardware::world`), and every other face shows the same
//!   texels however it is cut. That is Classic's; under Enhanced such a face
//!   keeps its own triangles ([`fan`], ADR 0045's departure), and differs
//!   from the stage wherever a plane cuts it, by design.
//! - **The light of a face a path task turns**: the stage takes the normal
//!   from the carried corners; this path turns the uploaded normal, so the
//!   two can differ in the last bit of the 8.8 intensity.
//! - **The near plane's crossings** that rebase a translucent image's `v`
//!   are found from the GPU's own clip coordinates, a few units' rounding
//!   from the stage's.
//! - **Depth ties between coplanar faces**: draws keep the face order within
//!   a pass, so ties resolve as the stage's do except where depth precision
//!   differs between the CPU's divide and the GPU's, and except between a
//!   world face and an actor's, whose opaque passes are now two.
//! - **The counts**: each pass's `DrawStats` and the profile's face counts
//!   no longer include what the device fills.
//!
//! # The remade textures
//!
//! [`textures`] dresses the world's images with the remade maps under
//! `MERCS_TEXTURES=remade` (T4, ADR 0047), as the world goes up, and the
//! images the archive actors bind ([`actor_images`]) with their remade
//! albedo on the stage, under either world renderer (T4a). Where a pair's
//! shallow material has a partner, [`material_blend`] blends a second one
//! into it (N12, a pilot off by default).
pub mod actor_images;
pub mod markings;
pub mod material_blend;
pub mod remade_images;
pub mod sheet_level_cells;
pub mod sheet_parts;
pub mod sheet_variety;
pub mod stage_world;
pub mod terrain_texturing;
pub mod terrain_variety;
pub mod textures;

use crate::hardware::Hardware;
use crate::hardware::world::{Chunk, Upload, WorldFan};
use crate::reach::DrawReach;
use crate::world_assets::Matched;
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::WorldFan as CareerFan;
use mercs_render::device::{ResidentWorldDraw, ResidentWorldFrame};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{Face, Lighting, Reach};
use mercs_render::texture::{ANIMATED_SKY_CHANNEL, SkyAnimation, Texture};
use mercs_sim::path_motion::Rigid;
use std::ops::Range;
use std::sync::Arc;

/// `MERCS_WORLD_RENDERER=gpu` draws the mission world from meshes the
/// device holds, any other word the stage's world; unset, the Graphics
/// page's choice ([`crate::graphics_settings::world_renderer`]).
pub const LEVER: &str = crate::graphics_settings::WORLD_RENDERER_LEVER;

/// Whether the resident world draws the mission: the Graphics selection,
/// temporarily promoted to GPU by remade textures/assets. An explicit
/// `MERCS_WORLD_RENDERER=cpu` keeps the diagnostic stage, with a warning
/// that visible original sheets can differ from remade collision. The
/// saved preference is untouched, and software always draws the stage.
#[must_use]
pub fn requested() -> bool {
    let explicit_cpu = crate::graphics_settings::lever(LEVER)
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("cpu"));
    let textures = textures::chosen();
    let assets = crate::world_assets::chosen() == crate::world_assets::Choice::Remade;
    let (gpu, switched) = drawn_by_gpu(
        crate::graphics_settings::world_renderer(),
        textures,
        assets,
        explicit_cpu,
    );
    if switched || (explicit_cpu && (textures || assets)) {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            if explicit_cpu {
                println!("renderer: WARNING: {LEVER}=cpu is the explicit diagnostic override; remade world textures/assets are not drawn. Relief sheet collision can still be remade, so the visible and colliding surfaces can differ");
            } else {
                println!("renderer: remade textures={textures}, world assets={assets} switch the selected CPU world to GPU, which draws their replacements");
            }
        });
    }
    gpu
}

/// Remade content needs the GPU; an explicit CPU diagnostic override wins.
#[must_use]
pub fn drawn_by_gpu(
    chosen: crate::graphics_settings::WorldRenderer,
    remade_textures: bool,
    remade_assets: bool,
    explicit_cpu: bool,
) -> (bool, bool) {
    let gpu = chosen == crate::graphics_settings::WorldRenderer::Gpu;
    let remade = remade_textures || remade_assets;
    (
        !explicit_cpu && (gpu || remade),
        !explicit_cpu && !gpu && remade,
    )
}
/// `MERCS_WORLD_FAN=original|faces`: whose triangles a non-affine face is
/// drawn with on this path, over the career's presentation
/// ([`lever_fan`] reads it).
pub const FAN_LEVER: &str = "MERCS_WORLD_FAN";

/// **The lever's word**: `original` (or `classic`) the original's fan,
/// `faces` (or `enhanced`) the faces' own triangles, anything else nothing.
/// `campaign::overrides_from` reads the lever with it into the flight's
/// presentation; [`fan`] reads it again over a replay's pinned ruleset, as
/// `MERCS_MECHS` is read over it.
#[must_use]
pub fn lever_fan(value: &str) -> Option<CareerFan> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("original") || value.eq_ignore_ascii_case("classic") {
        Some(CareerFan::Original)
    } else if value.eq_ignore_ascii_case("faces") || value.eq_ignore_ascii_case("enhanced") {
        Some(CareerFan::Faces)
    } else {
        None
    }
}

crate::flight_switch::flight_switch! {
    /// The flight's presentation's choice, set when its mission is built
    /// ([`set_career_fan`]); the faces, Enhanced's, until one is. A flight's
    /// switch (`flight_switch`): each test thread's own under test.
    static CAREER_ORIGINAL_FAN: bool = false;
}

/// Set what the flight's resolved presentation says.
pub fn set_career_fan(fan: CareerFan) {
    CAREER_ORIGINAL_FAN.set(fan == CareerFan::Original);
}

/// **Whose triangles a non-affine face is drawn with** (ADR 0045, the
/// owner's answer 2 of wave 1): `MERCS_WORLD_FAN` where it is set, and
/// otherwise the flight's presentation, the original's fan under Classic
/// and the faces' own triangles under Enhanced (a restarted flight's
/// ruleset already holds the lever, `preset_restart`). The stage always
/// draws the original's.
#[must_use]
pub fn fan() -> WorldFan {
    let career = if CAREER_ORIGINAL_FAN.get() {
        CareerFan::Original
    } else {
        CareerFan::Faces
    };
    device_fan(
        crate::preset_restart::lever(FAN_LEVER)
            .and_then(|v| lever_fan(&v))
            .unwrap_or(career),
    )
}

/// The presentation's choice as the device takes it.
#[must_use]
pub fn device_fan(fan: CareerFan) -> WorldFan {
    match fan {
        CareerFan::Original => WorldFan::Original,
        CareerFan::Faces => WorldFan::Faces,
    }
}

/// How a face of the world is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// By the stage, from its own corners.
    Stage,
    /// By the device, in a run.
    Opaque,
    /// By the device, alone and in the frame's far-to-near order: an image
    /// that carries alpha, off the sky channel, which the stage puts in its
    /// sorted tail with the actors'.
    Translucent,
}

/// What the device makes of `face`. See the module's account.
#[must_use]
pub fn claim(face: &Face, images: &[Texture]) -> Claim {
    // **A face drawn from the palette by its word** (E6, `crate::palette_world`):
    // the stage holds the palette and the rule.
    if face.outline.is_some() || face.depth_offset_steps != 0.0 || face.palette_word.is_some() {
        return Claim::Stage;
    }
    let alpha = face
        .image
        .and_then(|index| images.get(index))
        .is_some_and(Texture::carries_alpha);
    if alpha && face.channel != ANIMATED_SKY_CHANNEL {
        Claim::Translucent
    } else {
        Claim::Opaque
    }
}

/// One of the world's translucent faces the device draws: its draw, and the
/// carry that moved it, which its depth in the far-to-near order is measured
/// through.
#[derive(Debug, Clone)]
pub struct Translucent {
    pub draw: ResidentWorldDraw,
    pub carry: Option<Rigid>,
}

impl Translucent {
    /// The face's index in the world's list.
    #[must_use]
    pub fn face(&self) -> usize {
        self.draw.faces.start as usize
    }
}

/// One frame's draws of what the device holds, by the pass that draws them.
#[derive(Debug, Default)]
pub struct Draws {
    /// The far scenery's, drawn with no far distance.
    pub scenery: Vec<ResidentWorldDraw>,
    /// The lit world's opaque runs, drawn with the mission's.
    pub world: Vec<ResidentWorldDraw>,
    /// The lit world's translucent faces, in the world's order, to be
    /// merged into the frame's sorted tail.
    pub translucent: Vec<Translucent>,
    /// The backdrop, re-centred on the camera; empty when the stage draws
    /// it.
    pub backdrop: Vec<ResidentWorldDraw>,
    /// The floor, re-centred on the camera; `None` when the stage draws it.
    pub floor: Option<ResidentWorldDraw>,
}

impl Draws {
    /// Append `other`'s world runs and translucent faces after this one's.
    pub fn append(&mut self, other: Self) {
        self.scenery.extend(other.scenery);
        self.world.extend(other.world);
        self.translucent.extend(other.translucent);
    }
}

/// Which pass a range of the world's faces is recorded for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// The far scenery: every face the device draws, in order, keyed faces
    /// in place.
    Scenery,
    /// The lit world: opaque runs, and the translucent faces apart.
    World,
}

/// Where the backdrop lies in the device's list and how it is placed.
#[derive(Debug, Clone)]
struct Backdrop {
    faces: Range<usize>,
    /// Its chunk's centre less the backdrop's authored origin, in `f64`:
    /// with the eye's height taken off `y`, its placement about the eye.
    shift: [f64; 3],
}

/// **Whether a sheet the cover reaches takes the ground's layer on its
/// shallow layer** (`sheet_surface::COVER_GROUND`), or eases its foot into
/// the ground and draws the mountains' look (`COVER_FOOT`): the ground's
/// layer where every image it binds is the floor's own **and its package
/// is not a mountain**. A mountain is one by what it was made as, not by
/// the image a scene binds it to (the owner's checklist 28, question 7:
/// "Give them all Row 6."; the archive binds eight of the out maps'
/// mountains to the floor's image on med1scn1 and myb1scn1).
fn takes_ground(mountain: bool, floors_image: bool) -> bool {
    floors_image && !mountain
}

/// **A run of the world's faces drawn remade** (W4,
/// [`crate::world_assets`]): the original's run it stands in for, the
/// remade faces' place in the device's list after the floor, and the
/// chunk origin they are measured from.
#[derive(Debug, Clone)]
struct Remade {
    /// A terrain sheet's run (its package's role), not a structure's: what
    /// M9's variety selects ([`sheet_variety`]).
    sheet: bool,
    /// A sheet's package's own steep band, in degrees (ADR 0211,
    /// `world_assets::Package::slope_band`).
    band: Option<[f64; 2]>,
    /// The images its primitives bind (`world_assets::Binding::image`):
    /// what says a sheet's image is the floor's own (ADR 0211).
    images: Vec<Option<usize>>,
    /// **The images its road binds** (ADR 0252,
    /// `world_assets::Package::road_key`): the primitives its package names
    /// as its own surface, which `MERCS_SHEET_COVER=roads` leaves out of the
    /// cover; the rest of the run takes the cover as it would without it.
    /// Each with whether its package lays the road's UV on the edge's chart
    /// (`world_assets::Package::road_edge`), which the snow at its edges
    /// reads (ADR 0252's amendment, world-remake-8).
    roads: Vec<(usize, bool)>,
    /// **Its road's two ends** on the edge's chart (lane roadend,
    /// `sheet_surface::road_ends_of`): each `[x, y, z, s]`, the end's cap in
    /// the run's chunk (world units from [`Self::origin`]) and its `s`,
    /// before which the road's snow fades out. Empty for a road on the old
    /// chart and for every other run.
    road_ends: Vec<[f32; 4]>,
    /// **Its road for the snow's bake** (ADR 0252's third amendment,
    /// `sheet_surface::bake`): its triangles placed in the world with their
    /// chart, beside its chunk's origin. `None` where [`Self::road_ends`]
    /// is empty.
    road_sheet: Option<crate::hardware::sheet_surface::RoadSheet>,
    /// A sheet made anew (its package names its seat,
    /// `world_assets::Package::seat`): what the cover reaches by default
    /// (`sheet_surface::CoverScope::Anew`).
    anew: bool,
    /// A mountain by its package (`world_assets::Package::mountain`): it
    /// draws the mountains' look and eases its foot into the ground
    /// whatever image the scene binds it to ([`takes_ground`]).
    mountain: bool,
    smooth: bool,
    original: Range<usize>,
    faces: Range<usize>,
    origin: [f64; 3],
    lods: Vec<Range<usize>>,
    bounds: [[f32; 3]; 2],
    /// L13: a sheet's cells ([`sheet_parts`]), their device ranges and
    /// boxes; empty for a run drawn whole.
    parts: Vec<(Range<usize>, [[f32; 3]; 2])>,
    /// For each of its device faces, the package's triangle there, where
    /// [`Self::parts`] reordered them.
    order: Option<Vec<u32>>,
    /// L12: a sheet with levels put cell by cell, each level's cells and
    /// their device ranges ([`sheet_level_cells`]); `None` for one drawn
    /// whole.
    levelled: Option<sheet_level_cells::LevelCells>,
    /// The original's faces as the sheet's horizon ([`HORIZON_LEVER`]).
    horizon: Option<Horizon>,
}

/// **`MERCS_SHEET_HORIZON=on|off`** (the M2's frame, 2026-10-29, the
/// owner's suggestion): a remade sheet's cells that lie wholly past the
/// fog's end are not drawn, and the original's faces of the sheet that
/// reach past it are drawn there instead, by a pipeline that gives them the
/// fog's colour and leaves out whatever lies nearer than the fog's end. Past
/// it the fog takes the whole of every face's colour, so only the outline
/// against the sky can change: the original's where the remake's was. On
/// `sig2scn1` the remade sheets' far level was hundreds of thousands of
/// triangles there, about 2.8 ms of the heaviest views. Off by default;
/// the Mac's launcher turns it on (the owner's choice).
pub const HORIZON_LEVER: &str = "MERCS_SHEET_HORIZON";

/// **`MERCS_SHEET_BATCH=on|off`** (lane sheet-batch, 2026-11-22): a remade
/// sheet's placement is gathered and recorded **once**, where before it was
/// asked cell by cell and searched for draw by draw. On out1 the terrain
/// made anew stands in 381 placements of 51 packages, a crater of 354
/// triangles cut into the same 64 cells and their sub-cells as sig2's
/// canyon of 100,000: every frame, for the view and for each cascade, each
/// placement in reach tested about one box a triangle, and each of its
/// draws searched every remade range for its word. On (the default):
///
/// - a placement whose whole box the view's planes hold
///   (`reach::Frustum::holds_box`), or a cascade's box
///   (`modern_shadows::box_within`), keeps every cell and sub-cell without
///   asking; one whose box lies in one level's still distances besides is
///   one run, its level's whole range
///   ([`sheet_level_cells::LevelCells::draws_held`]);
/// - a cell the view holds keeps its sub-cells without asking;
/// - a draw's word is found by a search of the ranges in order
///   (`hardware::world`).
///
/// **The draws are the same draws**: the same ranges at the same levels
/// and morphs in the same order, so the picture is the same to the pixel.
/// `off` asks every cell and searches every range, as before.
///
/// **Why not one instanced draw a package** (the brief's first shape): a
/// placement holds its own mesh, baked about its own origin (positions
/// rounded to the world's `f32` before the origin is taken off, the flat
/// term, the steepness met with the floor), so two placements share no
/// vertex; and the draws themselves were 0.05 ms of the GTX 960's CPU for
/// 475 more of them, against 0.81 in the gather and 0.37 in the record.
pub const BATCH_LEVER: &str = crate::hardware::world::SHEET_BATCH_LEVER;

/// Whether [`BATCH_LEVER`] is on: anything but `off`.
#[must_use]
pub fn batch_on() -> bool {
    crate::hardware::world::sheet_batch_on()
}

/// A test of a world box, low corner then high: what a gather keeps
/// (`keep`), or what it holds whole (`holds`, [`BATCH_LEVER`]).
pub type BoxTest<'a> = &'a dyn Fn([f32; 3], [f32; 3]) -> bool;

/// **The split's counts of a frame's gathers** ([`BATCH_LEVER`], under
/// `MERCS_LIT_SPLIT`): the remade sheets' placements asked for their draws
/// (the view's and each cascade's), those held whole, those of them that
/// were one run, and the boxes tested (cells and sub-cells). Called once a
/// frame, after the world's lists are gathered.
pub fn tally_gather() {
    let [runs, whole, one, tests] = sheet_level_cells::take_counts();
    if crate::lit_split::on() {
        crate::lit_split::tally("n: sheet placements gathered", f64::from(runs));
        crate::lit_split::tally("n: sheet placements held whole", f64::from(whole));
        crate::lit_split::tally("n: sheet placements one run", f64::from(one));
        crate::lit_split::tally("n: sheet box tests", f64::from(tests));
    }
}

/// How much farther than the fog's end a cell must lie, in world units, to
/// be left to the horizon: past the most a remade sheet stands off the
/// original's surface (21.7 m, `world_assets`), so the original's face there
/// is past the fog's end too, and past the eyes of a pair of views.
const HORIZON_MARGIN: f32 = 10_000.0;

/// Whether [`HORIZON_LEVER`] says `on`.
#[must_use]
pub fn horizon_requested() -> bool {
    std::env::var(HORIZON_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("on"))
}

/// **The original's faces as a sheet's horizon**: their device range, in
/// the world's order, and each face's box.
#[derive(Debug, Clone)]
struct Horizon {
    faces: Range<usize>,
    boxes: Vec<[[f32; 3]; 2]>,
}

/// **Where the view's fog ends**, for [`ResidentWorld::record_where_seen`]:
/// the way the view looks and the depth along it at which the fog is
/// complete, in world units.
#[derive(Debug, Clone, Copy)]
pub struct HorizonView {
    pub forward: [f32; 3],
    pub fog_end: f32,
}

/// The least and the most depth along `forward` from `eye` of the box
/// `low`..`high`.
fn depths(low: [f32; 3], high: [f32; 3], eye: [f32; 3], forward: [f32; 3]) -> (f32, f32) {
    let (mut near, mut far) = (0.0f32, 0.0f32);
    for axis in 0..3 {
        let a = forward[axis] * (low[axis] - eye[axis]);
        let b = forward[axis] * (high[axis] - eye[axis]);
        near += a.min(b);
        far += a.max(b);
    }
    (near, far)
}

/// One remade run as [`ResidentWorld::remade_runs`] reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemadeRun {
    /// A terrain sheet's package, not a structure's.
    pub sheet: bool,
    /// The original's faces of the world it stands in for.
    pub original: Range<usize>,
    /// The device's faces of each of its levels, the full mesh first.
    pub levels: Vec<Range<usize>>,
    /// For each device face of the full mesh, the package's triangle there,
    /// where L13's parts reordered them.
    pub order: Option<Vec<u32>>,
    /// L12: for each level, for each of its device faces, the level's
    /// triangle there, where the cells reordered them (empty if not).
    pub orders: Vec<Vec<u32>>,
    /// L12: each cell's device range at each level (empty for a run
    /// without levels in cells).
    pub cells: Vec<Vec<Range<usize>>>,
}

/// The mission's world as the device holds it: which faces it draws, and
/// the chunks they are measured in.
#[derive(Debug)]
pub struct ResidentWorld {
    claims: Vec<Claim>,
    chunks: Vec<Chunk>,
    /// How many of the list's faces are the world's own.
    world_faces: usize,
    backdrop: Option<Backdrop>,
    /// The floor's index in the list.
    floor: Option<usize>,
    /// The runs drawn remade, in the world's face order; none unless
    /// `MERCS_WORLD_ASSETS=remade` found packages
    /// ([`ResidentWorld::with_assets`]).
    remade: Vec<Remade>,
    /// What they are drawn from.
    assets: Option<Arc<Matched>>,
    /// The word a remade sheet's draws carry (M9, [`sheet_variety::word`]),
    /// `None` for no mark.
    sheet_word: Option<u32>,
}

/// **The triangle of `remade`'s `level` at place `local` in its device
/// range**: the place itself, or (L12) where the cells reordered the level,
/// the level's triangle put there.
fn level_triangle(remade: &Remade, level: usize, local: usize) -> usize {
    remade
        .levelled
        .as_ref()
        .and_then(|l| l.orders.get(level)?.get(local))
        .map_or(local, |&i| i as usize)
}

/// The faces the device holds, in the order a draw names them: the world's,
/// the backdrop's, and the floor, built about the world's origin.
fn listed(world: &MissionWorld, floor: Option<&Face>) -> Vec<Face> {
    let mut faces = Vec::with_capacity(world.faces.len() + world.backdrop_faces.len() + 1);
    faces.extend_from_slice(&world.faces);
    faces.extend_from_slice(&world.backdrop_faces);
    faces.extend(floor.copied());
    faces
}

impl ResidentWorld {
    /// Mark and chunk the mission's world, its backdrop and `floor` (the
    /// floor's face as the ground builds it about the world's origin).
    /// **A chunk is a placement's faces or a run no placement claims**,
    /// split wherever any of them begins or ends, so every range the frame
    /// asks for falls on chunk boundaries; the backdrop and the floor are a
    /// chunk each. Each is measured from its own box centre, in `f64`.
    #[must_use]
    pub fn of(world: &MissionWorld, reach: &DrawReach, floor: Option<&Face>) -> Self {
        let count = world.faces.len();
        // **A restored card that animates stays with the stage** (E5), which
        // draws the frame the registry's clock is on; the device's copy of a
        // face holds one image. **So does a face a face task rewrites** (G8,
        // `mercs_app::face_tasks`): its colour is the mission clock's. **So
        // does a class 2 face** (V12, `crate::class2_world`): a rotor disc's
        // frame or turn is the tick's.
        let mut claims: Vec<Claim> = world
            .faces
            .iter()
            .enumerate()
            .map(|(index, face)| {
                if world.restored.animates(face.channel)
                    || world.face_tasks.covers(index)
                    || world.class2.covers(index)
                {
                    Claim::Stage
                } else {
                    claim(face, &world.images)
                }
            })
            .collect();
        let mut cuts = vec![0, count];
        for range in reach
            .bodies
            .iter()
            .map(|body| &body.faces)
            .chain(&reach.unplaced)
            .chain(world.placement_faces.values())
        {
            cuts.extend([range.start.min(count), range.end.min(count)]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        let mut chunks: Vec<Chunk> = cuts
            .windows(2)
            .map(|pair| Chunk {
                faces: pair[0]..pair[1],
                origin: box_centre(&world.faces[pair[0]..pair[1]]),
            })
            .collect();
        // **The backdrop, whole or not at all**: its pass draws it in the
        // order it is authored, keyed shells over each other, so it cannot
        // be split between the device and the stage.
        let backdrop_faces = &world.backdrop_faces;
        let backdrop_range = count..count + backdrop_faces.len();
        let held = !backdrop_faces.is_empty()
            && backdrop_faces
                .iter()
                .all(|face| face.outline.is_none() && face.depth_offset_steps == 0.0);
        claims.extend(
            backdrop_faces
                .iter()
                .map(|_| if held { Claim::Opaque } else { Claim::Stage }),
        );
        let backdrop = held.then(|| {
            let centre = box_centre(backdrop_faces);
            chunks.push(Chunk {
                faces: backdrop_range.clone(),
                origin: centre,
            });
            let origin = world.backdrop_origin.map(f64::from);
            Backdrop {
                faces: backdrop_range.clone(),
                shift: std::array::from_fn(|axis| centre[axis] - origin[axis]),
            }
        });
        // **The floor**, which carries the depth offset the device draws it
        // with.
        let floor = floor.map(|face| {
            let index = backdrop_range.end;
            claims.push(Claim::Opaque);
            chunks.push(Chunk {
                faces: index..index + 1,
                origin: box_centre(std::slice::from_ref(face)),
            });
            index
        });
        Self {
            claims,
            chunks,
            world_faces: count,
            backdrop,
            floor,
            remade: Vec::new(),
            assets: None,
            sheet_word: None,
        }
    }

    /// **Draw `assets`' remade runs in place of the original's** (W4): each
    /// substitute's faces go after the floor in the device's list as a chunk
    /// of their own, measured from the centre of the original's run, and
    /// the original's faces of the run are claimed, so the stage never
    /// draws them, and never uploaded. [`ResidentWorld::record`] then draws
    /// the remade run wherever it would have drawn the original's, through
    /// the same carry.
    #[must_use]
    pub fn with_assets(mut self, world: &MissionWorld, assets: Arc<Matched>) -> Self {
        let mut next = self.claims.len();
        for substitute in &assets.substitutes {
            let count = substitute.count();
            let original = substitute.original.start.min(self.world_faces)
                ..substitute.original.end.min(self.world_faces);
            if count == 0 || original.is_empty() {
                continue;
            }
            let faces = next..next + count;
            let origin = box_centre(&world.faces[original.clone()]);
            self.chunks.push(Chunk {
                faces: faces.clone(),
                origin,
            });
            self.claims
                .extend(std::iter::repeat_n(Claim::Opaque, count));
            self.claims[original.clone()].fill(Claim::Opaque);
            next += count;
            let mut lods = Vec::new();
            if substitute.package.lods.is_some() {
                lods.push(faces.clone());
                for level in 1..3 {
                    let count = crate::world_assets::sheet_lod::count(substitute, level);
                    let range = next..next + count;
                    self.chunks.push(Chunk {
                        faces: range.clone(),
                        origin,
                    });
                    self.claims
                        .extend(std::iter::repeat_n(Claim::Opaque, count));
                    lods.push(range);
                    next += count;
                }
            }
            // The original's faces again, as the sheet's horizon, after its
            // levels; `upload` puts them there in the world's order.
            let horizon = if substitute.package.sheet && !lods.is_empty() && horizon_requested() {
                let count = original.len();
                let range = next..next + count;
                self.chunks.push(Chunk {
                    faces: range.clone(),
                    origin,
                });
                self.claims
                    .extend(std::iter::repeat_n(Claim::Opaque, count));
                next += count;
                let boxes = world.faces[original.clone()]
                    .iter()
                    .map(|face| {
                        let mut low = [f32::INFINITY; 3];
                        let mut high = [f32::NEG_INFINITY; 3];
                        for p in face.live_positions() {
                            for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                                low[axis] = low[axis].min(v);
                                high[axis] = high[axis].max(v);
                            }
                        }
                        [low, high]
                    })
                    .collect();
                Some(Horizon {
                    faces: range,
                    boxes,
                })
            } else {
                None
            };
            let bounds = substitute.bounds();
            // L12d: the ground tally's sheet surface, for its relief census.
            if substitute.package.sheet && crate::ground_tally::on() {
                crate::ground_tally::sheet_surface(&substitute.triangles());
            }
            // L12: a sheet with levels is put in the list level by level,
            // each level cell by cell.
            let levelled =
                (substitute.package.sheet && !lods.is_empty() && sheet_parts::requested())
                    .then(|| sheet_level_cells::LevelCells::of(substitute, &lods))
                    .flatten();
            // L13: a sheet drawn whole is put in the list cell by cell.
            let (parts, order) = if let Some(levelled) = &levelled {
                (Vec::new(), levelled.orders.first().cloned())
            } else if substitute.package.sheet && lods.is_empty() && sheet_parts::requested() {
                let cells = sheet_parts::of(&substitute.triangles());
                let parts = cells
                    .parts
                    .into_iter()
                    .map(|(r, b)| (faces.start + r.start..faces.start + r.end, b))
                    .collect();
                (parts, Some(cells.order))
            } else {
                (Vec::new(), None)
            };
            self.remade.push(Remade {
                sheet: substitute.package.sheet,
                band: substitute
                    .package
                    .slope_band
                    .filter(|_| substitute.package.sheet),
                images: substitute.bindings.iter().map(|b| b.image).collect(),
                roads: substitute
                    .package
                    .road_key
                    .as_ref()
                    .filter(|_| substitute.package.sheet)
                    .and_then(|key| {
                        substitute
                            .package
                            .blocks
                            .get(&substitute.block)
                            .map(|p| (key, p))
                    })
                    .map(|(key, primitives)| {
                        primitives
                            .iter()
                            .zip(&substitute.bindings)
                            .filter(|(p, _)| {
                                p.material == crate::world_assets::MaterialName::Keyed(key.clone())
                            })
                            .filter_map(|(_, b)| b.image)
                            .map(|image| (image, substitute.package.road_edge))
                            .collect()
                    })
                    .unwrap_or_default(),
                road_ends: road_ends(substitute, origin),
                road_sheet: road_sheet(substitute, origin),
                anew: substitute.package.sheet && substitute.package.seat.is_some(),
                mountain: substitute.package.sheet && substitute.package.mountain,
                smooth: substitute.package.sheet && crate::world_assets::sheet_normals::requested(),
                original,
                faces,
                origin,
                lods,
                bounds,
                parts,
                order,
                levelled,
                horizon,
            });
        }
        self.assets = Some(assets);
        self
    }

    /// **The word its remade sheets' draws carry** (M9,
    /// [`sheet_variety::word`]); `None`, the default, marks none.
    #[must_use]
    pub fn with_sheet_word(mut self, word: Option<u32>) -> Self {
        self.sheet_word = word;
        self
    }

    /// **The steep bands its sheets' packages name** (ADR 0211), each once,
    /// in the runs' order; none where `lever` (`MERCS_SHEET_STEEP`) names a
    /// band, which overrides every row and a package's with them.
    fn sheet_bands(&self, lever: Option<&str>) -> Vec<[f64; 2]> {
        let mut bands: Vec<[f64; 2]> = Vec::new();
        if crate::relief_ground::lever_band(lever).is_some() {
            return bands;
        }
        for band in self.remade.iter().filter_map(|r| r.band) {
            if !bands.contains(&band) && bands.len() < crate::hardware::sheet_surface::MAX_BANDS {
                bands.push(band);
            }
        }
        bands
    }

    /// The device's face ranges of its remade sheets' runs and their visual
    /// levels, each with the word their draws carry: M9's in its low byte,
    /// and past it the run's place in `bands` where its package names one
    /// (ADR 0211). With `grounds` (the cover on: for each run the cover
    /// reaches, whether its image is the floor's own; `None` for a run it
    /// does not reach) a sheet's word also says which way it takes the
    /// ground's layer: on its shallow layer, or at its foot. A run whose
    /// word is 0 is left out, as before.
    fn sheet_marks(
        &self,
        bands: &[[f64; 2]],
        grounds: Option<&[Option<bool>]>,
    ) -> Vec<(Range<usize>, u32)> {
        use crate::hardware::sheet_surface::{COVER_FOOT, COVER_GROUND};
        self.remade
            .iter()
            .enumerate()
            .flat_map(|(at, r)| {
                let mut ranges = vec![r.faces.clone()];
                ranges.extend(r.lods.iter().skip(1).cloned());
                let band = r
                    .band
                    .and_then(|band| bands.iter().position(|b| *b == band))
                    .map_or(0, crate::hardware::sheet_surface::band_bits);
                let cover = match grounds.and_then(|grounds| grounds.get(at).copied().flatten()) {
                    Some(true) => COVER_GROUND,
                    Some(false) => COVER_FOOT,
                    None => 0,
                };
                let word = self.sheet_word.unwrap_or(0) | band | cover;
                sheet_variety::marks([(r.sheet, ranges)], (word != 0).then_some(word))
            })
            .collect()
    }

    /// The remade run face `index` of the world lies in, if any.
    fn remade_at(&self, index: usize) -> Option<&Remade> {
        let at = self.remade.partition_point(|r| r.original.end <= index);
        self.remade.get(at).filter(|r| r.original.start <= index)
    }

    /// Where the next remade run at or after `index` begins.
    fn next_remade(&self, index: usize) -> usize {
        let at = self.remade.partition_point(|r| r.original.end <= index);
        self.remade
            .get(at)
            .map_or(usize::MAX, |r| r.original.start.max(index))
    }

    /// Whether `range` of the world's faces is wholly drawn remade, as a
    /// wreck's part is (its block's run).
    #[must_use]
    pub fn remade_covers(&self, range: Range<usize>) -> bool {
        !range.is_empty()
            && self
                .remade_at(range.start)
                .is_some_and(|r| r.original.start == range.start && r.original.end >= range.end)
    }

    /// **The world box of the remade run standing for all of `range`**
    /// (L12g, a shadow cascade's cull of a remade sheet by its own box),
    /// low corner then high; `None` where `range` is not wholly drawn
    /// remade ([`Self::remade_covers`]).
    #[must_use]
    pub fn remade_bounds(&self, range: Range<usize>) -> Option<[[f32; 3]; 2]> {
        if !self.remade_covers(range.clone()) {
            return None;
        }
        self.remade_at(range.start).map(|r| r.bounds)
    }

    /// Whether world face `index` lies in a run drawn remade (W4), so the
    /// device draws the package in its place.
    #[must_use]
    pub fn drawn_remade(&self, index: usize) -> bool {
        self.remade_at(index).is_some()
    }

    /// How many runs and faces are drawn remade.
    #[must_use]
    pub fn remade_counts(&self) -> (usize, usize) {
        (
            self.remade.len(),
            self.remade.iter().map(|r| r.faces.len()).sum(),
        )
    }

    /// **The remade runs as the device numbers them** (L13, the reach
    /// census, `crate::probe::reach_census`): each run's role, the
    /// original's faces it stands in for, and its levels' face ranges in
    /// the device's list, the full mesh first.
    #[must_use]
    pub fn remade_runs(&self) -> Vec<RemadeRun> {
        self.remade
            .iter()
            .map(|r| RemadeRun {
                sheet: r.sheet,
                original: r.original.clone(),
                levels: if r.lods.is_empty() {
                    vec![r.faces.clone()]
                } else {
                    r.lods.clone()
                },
                order: r.order.clone(),
                orders: r
                    .levelled
                    .as_ref()
                    .map_or_else(Vec::new, |l| l.orders.clone()),
                cells: r.levelled.as_ref().map_or_else(Vec::new, |l| {
                    l.cells.iter().map(|(_, ranges)| ranges.clone()).collect()
                }),
            })
            .collect()
    }

    /// Whether the device draws world face `index`, which the stage then
    /// must not.
    #[must_use]
    pub fn claims(&self, index: usize) -> bool {
        index < self.world_faces && self.claims.get(index).is_some_and(|c| *c != Claim::Stage)
    }

    /// Whether the device draws the backdrop.
    #[must_use]
    pub fn holds_backdrop(&self) -> bool {
        self.backdrop.is_some()
    }

    /// The chunk face `index` lies in.
    fn chunk_of(&self, index: usize) -> Option<&Chunk> {
        self.chunks.get(
            self.chunks
                .partition_point(|chunk| chunk.faces.end <= index),
        )
    }

    /// The world faces of `range` the device draws this frame, placed about
    /// `eye` (through `carry` where a path task or a destroyed form's reveal
    /// has moved them): every claimed face that `skipped` does not leave
    /// out, as runs split where a chunk ends, into `out` for `pass`. In the
    /// lit world a translucent face is a draw of its own in
    /// [`Draws::translucent`].
    pub fn record(
        &self,
        range: Range<usize>,
        skipped: &[bool],
        carry: Option<&Rigid>,
        eye: Vec3,
        pass: Pass,
        out: &mut Draws,
    ) {
        self.record_where(range, skipped, carry, eye, pass, out, None);
    }

    /// **[`Self::record`] with the remade runs `keep` turns away left
    /// out** (N18, a shadow cascade's casters): `keep` is handed each
    /// remade run's world box, low corner then high, and (L13) each cell's
    /// of a sheet put in parts ([`sheet_parts`]), so only the cells it keeps
    /// are drawn (the view's frustum, `Client::world_seen`).
    #[allow(clippy::too_many_arguments)] // `record`'s, and the filter
    pub fn record_where(
        &self,
        range: Range<usize>,
        skipped: &[bool],
        carry: Option<&Rigid>,
        eye: Vec3,
        pass: Pass,
        out: &mut Draws,
        keep: Option<&dyn Fn([f32; 3], [f32; 3]) -> bool>,
    ) {
        self.record_where_seen(range, skipped, carry, eye, pass, out, keep, None, None);
    }

    /// [`Self::record_where`] for a view whose fog ends as `horizon` says:
    /// a remade sheet with a horizon ([`HORIZON_LEVER`]) leaves its cells
    /// wholly past the fog's end out, and draws its original's faces that
    /// reach past it. **`holds`** ([`BATCH_LEVER`]) says of a box that
    /// `keep` keeps every box within it: a sheet whose whole box it holds
    /// is not asked cell by cell, and its draws are the ones the cells
    /// would have made; `None` asks every cell, as before.
    #[allow(clippy::too_many_arguments)]
    pub fn record_where_seen(
        &self,
        range: Range<usize>,
        skipped: &[bool],
        carry: Option<&Rigid>,
        eye: Vec3,
        pass: Pass,
        out: &mut Draws,
        keep: Option<&dyn Fn([f32; 3], [f32; 3]) -> bool>,
        horizon: Option<HorizonView>,
        holds: Option<BoxTest<'_>>,
    ) {
        let end = range.end.min(self.world_faces);
        let apart = |index: usize| pass == Pass::World && self.claims[index] == Claim::Translucent;
        // L12c: the ground tally's eye and draws (`crate::ground_tally`).
        crate::ground_tally::eye([eye.x, eye.y, eye.z]);
        let mut index = range.start;
        while index < end {
            // **A remade run in place of the original's** (W4): drawn whole,
            // once, where any face of it is shown, through the same carry.
            if let Some(remade) = self.remade_at(index) {
                let stop = remade.original.end.min(end);
                let kept = keep.is_none_or(|keep| keep(remade.bounds[0], remade.bounds[1]));
                if kept && (index..stop).any(|i| !skipped.get(i).copied().unwrap_or(false)) {
                    let mut selected = &remade.faces;
                    let mut morph = if remade.lods.is_empty() && !remade.smooth {
                        0.0
                    } else {
                        1.0
                    };
                    let at = [eye.x, eye.y, eye.z];
                    if !remade.lods.is_empty() && carry.is_none() {
                        let distance = sheet_level_cells::distance(&remade.bounds, at);
                        let (level, fraction) = crate::world_assets::sheet_lod::for_draw(distance);
                        selected = &remade.lods[level];
                        if level < 2 {
                            morph = 1.0 + fraction;
                        }
                    }
                    // L13: a sheet put cell by cell, only the cells `keep`
                    // can see (the view's frustum, a cascade's slab); L12:
                    // with levels, each cell at its own distance's level.
                    // The horizon's view, where this sheet has one and is not
                    // carried.
                    let seen = horizon.filter(|_| remade.horizon.is_some() && carry.is_none());
                    let keep_cell = |low: [f32; 3], high: [f32; 3]| {
                        keep.is_none_or(|keep| keep(low, high))
                            && seen.is_none_or(|h| {
                                depths(low, high, at, h.forward).0 <= h.fog_end + HORIZON_MARGIN
                            })
                    };
                    // Lane sheet-batch: where the gather holds the run's whole
                    // box, no cell of it is asked (never under a horizon,
                    // whose cells are also asked about the fog's end).
                    let holds = holds.filter(|_| seen.is_none());
                    let whole =
                        holds.is_some_and(|holds| holds(remade.bounds[0], remade.bounds[1]));
                    let every: BoxTest<'_> = &|_, _| true;
                    let runs: Vec<(Range<usize>, f32)> = match (keep, &remade.levelled) {
                        (_, Some(levelled)) if carry.is_none() => {
                            levelled.draws_held(&remade.bounds, at, &keep_cell, whole, holds)
                        }
                        (Some(keep), _) if !remade.parts.is_empty() && carry.is_none() => {
                            sheet_parts::seen_runs(&remade.parts, if whole { every } else { keep })
                                .into_iter()
                                .map(|run| (run, morph))
                                .collect()
                        }
                        _ => vec![(selected.clone(), morph)],
                    };
                    let rows = rows_about(remade.origin, carry, eye);
                    // The original's faces that reach past the fog's end, in
                    // runs of the world's order; their pipeline leaves out
                    // whatever of them lies nearer.
                    let mut horizon_runs: Vec<(Range<usize>, f32)> = Vec::new();
                    if let (Some(h), Some(own)) = (seen, &remade.horizon) {
                        let mut open: Option<usize> = None;
                        for (i, b) in own.boxes.iter().enumerate() {
                            let shown = keep.is_none_or(|keep| keep(b[0], b[1]))
                                && depths(b[0], b[1], at, h.forward).1 > h.fog_end;
                            match (shown, open) {
                                (true, None) => open = Some(i),
                                (false, Some(from)) => {
                                    horizon_runs
                                        .push((own.faces.start + from..own.faces.start + i, 0.0));
                                    open = None;
                                }
                                _ => {}
                            }
                        }
                        if let Some(from) = open {
                            horizon_runs.push((
                                own.faces.start + from..own.faces.start + own.boxes.len(),
                                0.0,
                            ));
                        }
                    }
                    for (run, morph) in runs.into_iter().chain(horizon_runs) {
                        crate::ground_tally::draw(remade.sheet, run.len());
                        let draw = ResidentWorldDraw {
                            morph,
                            faces: run.start as u32..run.end as u32,
                            rows,
                        };
                        match pass {
                            Pass::Scenery => out.scenery.push(draw),
                            Pass::World => out.world.push(draw),
                        }
                    }
                }
                index = stop;
                continue;
            }
            if self.claims[index] == Claim::Stage || skipped.get(index).copied().unwrap_or(false) {
                index += 1;
                continue;
            }
            let Some(chunk) = self.chunk_of(index) else {
                return;
            };
            let rows = rows_about(chunk.origin, carry, eye);
            if apart(index) {
                crate::ground_tally::draw(false, 1);
                out.translucent.push(Translucent {
                    draw: ResidentWorldDraw {
                        morph: 0.0,
                        faces: index as u32..index as u32 + 1,
                        rows,
                    },
                    carry: carry.copied(),
                });
                index += 1;
                continue;
            }
            let start = index;
            let stop = end.min(chunk.faces.end).min(self.next_remade(index));
            while index < stop
                && self.claims[index] != Claim::Stage
                && !apart(index)
                && !skipped.get(index).copied().unwrap_or(false)
            {
                index += 1;
            }
            crate::ground_tally::draw(false, index - start);
            let draw = ResidentWorldDraw {
                morph: 0.0,
                faces: start as u32..index as u32,
                rows,
            };
            match pass {
                Pass::Scenery => out.scenery.push(draw),
                Pass::World => out.world.push(draw),
            }
        }
    }

    /// **The backdrop re-centred on the camera at `eye`**, as
    /// `Client::backdrop_at` moves its faces: across to the eye, its height
    /// held, so about the eye it stands where it was authored less the
    /// eye's height. Empty when the stage draws it.
    #[must_use]
    pub fn backdrop_draws(&self, eye: Vec3) -> Vec<ResidentWorldDraw> {
        let Some(backdrop) = &self.backdrop else {
            return Vec::new();
        };
        let shift = backdrop.shift;
        let rows = [
            [1.0, 0.0, 0.0, shift[0] as f32],
            [0.0, 1.0, 0.0, (shift[1] - f64::from(eye.y)) as f32],
            [0.0, 0.0, 1.0, shift[2] as f32],
        ];
        vec![ResidentWorldDraw {
            morph: 0.0,
            faces: backdrop.faces.start as u32..backdrop.faces.end as u32,
            rows,
        }]
    }

    /// **The floor re-centred on the camera at `eye`**, as
    /// `mercs_app::ground::Ground::face` builds it there; `None` when the
    /// stage draws it.
    #[must_use]
    pub fn floor_draw(&self, eye: Vec3) -> Option<ResidentWorldDraw> {
        let index = self.floor?;
        let chunk = self.chunk_of(index)?;
        let at = [f64::from(eye.x), 0.0, f64::from(eye.z)];
        let rows = rows_about(
            std::array::from_fn(|axis| chunk.origin[axis] + at[axis]),
            None,
            eye,
        );
        Some(ResidentWorldDraw {
            morph: 0.0,
            faces: index as u32..index as u32 + 1,
            rows,
        })
    }

    /// **Make the world resident on `device`**, which must hold the
    /// mission's images already, a non-affine face drawn with `fan`'s
    /// triangles. Prints what it did, or why not.
    pub fn upload(
        &self,
        world: &MissionWorld,
        floor: Option<&Face>,
        fan: WorldFan,
        device: &mut Hardware,
    ) -> bool {
        let began = std::time::Instant::now();
        let mut faces = listed(world, floor);
        faces.reserve_exact(self.claims.len().saturating_sub(faces.len()));
        let mut drawn: Vec<bool> = self.claims.iter().map(|c| *c != Claim::Stage).collect();
        // The remade faces after the floor, in the order `with_assets`
        // numbered them; the original's runs they replace are never drawn
        // here, so they are not uploaded.
        if let Some(assets) = &self.assets {
            for substitute in &assets.substitutes {
                if let Some(remade) = self
                    .remade
                    .iter()
                    .find(|r| r.original.start == substitute.original.start)
                {
                    // L13: a sheet in parts goes up cell by cell.
                    match &remade.order {
                        Some(order) => {
                            let own = substitute.faces();
                            faces.extend(order.iter().map(|&i| own[i as usize]));
                        }
                        None => faces.extend(substitute.faces()),
                    }
                    if substitute.package.lods.is_some() {
                        for level in 1..3 {
                            let own = crate::world_assets::sheet_lod::faces(substitute, level);
                            // L12: a level in cells goes up cell by cell.
                            match remade.levelled.as_ref().and_then(|l| l.orders.get(level)) {
                                Some(order) => faces.extend(order.iter().map(|&i| own[i as usize])),
                                None => faces.extend(own),
                            }
                        }
                    }
                    if remade.horizon.is_some() {
                        faces.extend(world.faces[remade.original.clone()].iter().copied());
                    }
                }
            }
            for remade in &self.remade {
                drawn[remade.original.clone()].fill(false);
            }
        }
        if faces.len() != drawn.len() {
            println!(
                "renderer: the remade world assets did not number as built ({} faces for {} claims); the stage draws the world",
                faces.len(),
                drawn.len()
            );
            return false;
        }
        let morph_target = |index: usize| {
            let assets = self.assets.as_ref()?;
            for remade in &self.remade {
                if remade.smooth && remade.lods.is_empty() && remade.faces.contains(&index) {
                    return Some(faces[index]);
                }
                for (level, range) in remade.lods.iter().enumerate() {
                    if range.contains(&index) {
                        let sub = assets
                            .substitutes
                            .iter()
                            .find(|s| s.original == remade.original)?;
                        return crate::world_assets::sheet_lod::target(
                            sub,
                            level,
                            level_triangle(remade, level, index - range.start),
                        );
                    }
                }
            }
            None
        };
        let smooth_normals = |index: usize| {
            let assets = self.assets.as_ref()?;
            for remade in self.remade.iter().filter(|r| r.smooth) {
                let sub = assets
                    .substitutes
                    .iter()
                    .find(|s| s.original == remade.original)?;
                if remade.lods.is_empty() && remade.faces.contains(&index) {
                    let local = index - remade.faces.start;
                    let local = remade
                        .order
                        .as_ref()
                        .map_or(local, |order| order[local] as usize);
                    return crate::world_assets::sheet_normals::corners(sub, None, local);
                }
                for (level, range) in remade.lods.iter().enumerate() {
                    if range.contains(&index) {
                        return crate::world_assets::sheet_normals::corners(
                            sub,
                            Some(level),
                            level_triangle(remade, level, index - range.start),
                        );
                    }
                }
            }
            None
        };
        let smooth_runs = self.remade.iter().filter(|r| r.smooth).count();
        if smooth_runs > 0 {
            println!(
                "sheet normals: {smooth_runs} remade runs use smooth normals and continuous normal endpoints; positions and collision unchanged (MERCS_SHEET_NORMALS=flat restores flat shading)"
            );
        }
        let sheet_runs = self.remade.iter().filter(|r| r.sheet).count();
        if sheet_runs > 0 {
            println!(
                "sheet batch: {} ({BATCH_LEVER}): of {sheet_runs} remade sheets' placements, {} cut in cells",
                if batch_on() {
                    "on, a placement held whole by a view or a cascade is gathered without asking its cells, and a draw's word is searched for"
                } else {
                    "off, every cell asked and every range searched, as before"
                },
                self.remade
                    .iter()
                    .filter(|r| r.sheet && (r.levelled.is_some() || !r.parts.is_empty()))
                    .count()
            );
        }
        let keys = image_keys(world);
        let bands = self.sheet_bands(
            std::env::var(crate::slope_materials::SHEET_LEVER)
                .ok()
                .as_deref(),
        );
        if !bands.is_empty() {
            println!(
                "sheet bands: {} of the remade sheets' runs take their package's own steep band ({}; remake.json's {}), the rest their material's",
                self.remade
                    .iter()
                    .filter(|r| r.band.is_some_and(|b| bands.contains(&b)))
                    .count(),
                bands
                    .iter()
                    .map(|[from, to]| format!("{from}-{to} degrees"))
                    .collect::<Vec<_>>()
                    .join(", "),
                crate::world_assets::SLOPE_BAND_FIELD
            );
        }
        let sheet_bands: Vec<[f32; 2]> = bands
            .iter()
            .map(|b| crate::hardware::sheet_surface::slopes(*b))
            .collect();
        // **The ground's layer on the sheets** (ADR 0211,
        // `MERCS_SHEET_COVER`): where the foliage's ground layer is drawn at
        // all and the floor has an image, each sheet's run the cover reaches
        // says whether its image is the floor's own (the layer on its
        // shallow layer) or not (its foot eased in). By default it reaches
        // the sheets made anew alone, and a world with none of them is
        // uploaded with no cover at all: its shader is the one it was.
        use crate::hardware::sheet_surface::CoverScope;
        let reached =
            |r: &Remade, scope: CoverScope| r.sheet && (scope == CoverScope::All || r.anew);
        let scope = crate::hardware::sheet_surface::cover()
            .filter(|_| mercs_dressing::foliage::ground_chosen())
            .filter(|(_, scope)| self.remade.iter().any(|r| reached(r, *scope)));
        let cover = scope.and_then(|(metres, _)| {
            let floor = floor?;
            let image = floor.image?;
            // The floor's colour as it is drawn: a floor image that carries
            // no alpha (dou1scn1's `GRASS00`) has a mean too.
            let mean = crate::debris::mean_colour_drawn(world.images.get(image)?)?;
            Some((
                crate::hardware::sheet_surface::Cover {
                    floor: mean.map(|c| f32::from(c) / 255.0),
                    floor_y: floor.positions[0].y,
                    foot: metres * 100.0,
                    floor_image: Some(image),
                },
                image,
            ))
        });
        let grounds: Option<Vec<Option<bool>>> =
            cover.zip(scope).map(|((_, floor_image), (_, scope))| {
                let same = |image: Option<usize>| {
                    image.is_some_and(|image| {
                        image == floor_image
                            || matches!(
                                (keys.get(image), keys.get(floor_image)),
                                (Some(Some(a)), Some(Some(b))) if a == b
                            )
                    })
                };
                self.remade
                    .iter()
                    .map(|r| {
                        reached(r, scope).then(|| {
                            takes_ground(
                                r.mountain,
                                !r.images.is_empty() && r.images.iter().all(|i| same(*i)),
                            )
                        })
                    })
                    .collect()
            });
        if let (Some((cover, _)), Some(grounds)) = (&cover, &grounds) {
            let sheets = self.remade.iter().filter(|r| r.sheet).count();
            let ground = grounds.iter().filter(|g| **g == Some(true)).count();
            let foot = grounds.iter().filter(|g| **g == Some(false)).count();
            let mountains = self
                .remade
                .iter()
                .zip(grounds)
                .filter(|(r, g)| r.mountain && **g == Some(false))
                .count();
            println!(
                "sheet cover: of {sheets} remade sheets' runs, {ground} take the ground's layer on their shallow layer (their image the floor's own, and not a mountain), {foot} ease their foot into the ground over {} m ({mountains} of them mountains by their package, whatever their image) and {} are drawn as they were ({}: unset, the sheets made anew; on, every remade sheet; off, none)",
                cover.foot / 100.0,
                sheets - ground - foot,
                crate::hardware::sheet_surface::COVER_LEVER
            );
        }
        // **A road's own surface** (ADR 0252, `MERCS_SHEET_COVER=roads`
        // or `roads-bare` alone): the images the covered runs' roads bind,
        // whose pieces the renderer draws without the cover's bits, and
        // under `roads` the snow's bits they take in their place (the
        // amendment of world-remake-8). Empty otherwise, and nothing of it is
        // asked.
        let sheet_roads: Vec<(usize, u32)> = match (
            &grounds,
            crate::hardware::sheet_surface::roads(),
        ) {
            (Some(grounds), Some(look)) => {
                let roads = crate::hardware::sheet_surface::road_images(
                    self.remade
                        .iter()
                        .zip(grounds)
                        .filter(|(_, g)| g.is_some())
                        .flat_map(|(r, _)| r.roads.iter().copied()),
                    look,
                );
                println!(
                    "sheet cover: roads: {} covered runs carry a road; its images and bits {:?} are drawn as their own surface, without the cover ({}={}: {})",
                    self.remade
                        .iter()
                        .zip(grounds)
                        .filter(|(r, g)| g.is_some() && !r.roads.is_empty())
                        .count(),
                    roads,
                    crate::hardware::sheet_surface::COVER_LEVER,
                    look.word(),
                    look.says(),
                );
                roads
            }
            _ => Vec::new(),
        };
        // **The roads' ends** (lane roadend): under `roads` alone, the
        // covered runs' roads on the edge's chart, before whose ends the
        // snow fades out; none otherwise, and the road's text is the one it
        // was.
        let ends: Vec<[f32; 4]> = match (&grounds, crate::hardware::sheet_surface::roads()) {
            (Some(grounds), Some(crate::hardware::sheet_surface::RoadLook::Snow)) => self
                .remade
                .iter()
                .zip(grounds)
                .filter(|(_, g)| g.is_some())
                .flat_map(|(r, _)| r.road_ends.iter().copied())
                .collect(),
            _ => Vec::new(),
        };
        if !ends.is_empty() {
            println!(
                "sheet cover: roads: the snow fades out before {} road ends (in their runs' chunks, [x, y, z, s]): {:?}",
                ends.len(),
                ends
            );
        }
        crate::hardware::sheet_surface::set_road_ends(ends);
        // **The roads for the snow's bake** (ADR 0252's third amendment):
        // the same covered runs' roads, their triangles; none otherwise.
        let road_sheets = match (&grounds, crate::hardware::sheet_surface::roads()) {
            (Some(grounds), Some(crate::hardware::sheet_surface::RoadLook::Snow)) => self
                .remade
                .iter()
                .zip(grounds)
                .filter(|(_, g)| g.is_some())
                .filter_map(|(r, _)| r.road_sheet.clone())
                .collect(),
            _ => Vec::new(),
        };
        crate::hardware::sheet_surface::set_road_sheets(road_sheets);
        let mut sheets = self.sheet_marks(&bands, grounds.as_deref());
        if let Some(word) = self.sheet_word.filter(|_| !sheets.is_empty()) {
            println!(
                "sheet variety: {} face ranges of the remade sheets' runs and levels marked {} ({}); every other draw 0",
                sheets.len(),
                word,
                if word == sheet_variety::VARIED {
                    "they draw M8's variety"
                } else {
                    "marked for the debug view only, drawn as before"
                }
            );
        }
        // The horizons' faces marked for their own pipeline.
        let horizons: Vec<Range<usize>> = self
            .remade
            .iter()
            .filter_map(|r| r.horizon.as_ref())
            .map(|h| h.faces.clone())
            .collect();
        if !horizons.is_empty() {
            println!(
                "sheet horizon: {} remade sheets drawn past the fog's end by the original's {} faces ({HORIZON_LEVER})",
                horizons.len(),
                horizons.iter().map(Range::len).sum::<usize>()
            );
        }
        sheets.extend(
            horizons
                .into_iter()
                .map(|r| (r, crate::hardware::world::HORIZON_WORD)),
        );
        // **The remade runs as indexed meshes** (ADR 0223,
        // `hardware::world::mesh`, `MERCS_WORLD_MESH=indexed`): each run's
        // faces, or each of a sheet's levels, a mesh of its own; the
        // horizon's faces are the original's and stay faces.
        let meshes: Vec<Range<usize>> = if crate::hardware::world::mesh::on() {
            self.remade
                .iter()
                .flat_map(|r| {
                    if r.lods.is_empty() {
                        vec![r.faces.clone()]
                    } else {
                        r.lods.clone()
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        match device.upload_world(&Upload {
            meshes: &meshes,
            sheets: &sheets,
            sheet_bands: &sheet_bands,
            sheet_cover: cover.map(|(cover, _)| cover),
            sheet_roads: &sheet_roads,
            faces: &faces,
            morph_target: Some(&morph_target),
            smooth_normals: (smooth_runs > 0)
                .then_some(&smooth_normals as crate::hardware::world::SmoothNormalSource<'_>),
            images: &world.images,
            keys: &keys,
            chunks: &self.chunks,
            drawn: &drawn,
            floor: self.floor,
            lighting: Lighting::default(),
            fan,
        }) {
            Ok(held) => {
                // L12c: the resident bytes by kind and level.
                if crate::ground_tally::on() {
                    let level = |sheet: bool, l: usize| -> usize {
                        self.remade
                            .iter()
                            .filter(|r| r.sheet == sheet)
                            .map(|r| match (l, r.lods.get(l)) {
                                (0, _) => r.faces.len(),
                                (_, Some(range)) => range.len(),
                                _ => 0,
                            })
                            .sum()
                    };
                    let remade: usize = (0..3).map(|l| level(true, l) + level(false, l)).sum();
                    let drawn_faces = drawn.iter().filter(|d| **d).count();
                    crate::ground_tally::resident(
                        &[
                            ("sheet_full", level(true, 0)),
                            ("sheet_level1", level(true, 1)),
                            ("sheet_level2", level(true, 2)),
                            (
                                "structures",
                                level(false, 0) + level(false, 1) + level(false, 2),
                            ),
                            ("archive", drawn_faces.saturating_sub(remade)),
                        ],
                        std::mem::size_of::<crate::hardware::world::Vertex>(),
                    );
                }
                let translucent = self
                    .claims
                    .iter()
                    .take(self.world_faces)
                    .filter(|c| **c == Claim::Translucent)
                    .count();
                println!(
                    "renderer: the world is resident (the GPU world renderer; {LEVER}=cpu draws the stage): {held} of {} faces in {} chunks ({} of the world's {}, {translucent} of them translucent; the backdrop's {} {}; the floor {}); the rest stay with the stage; {}",
                    faces.len(),
                    self.chunks.len(),
                    self.claims[..self.world_faces]
                        .iter()
                        .filter(|c| **c != Claim::Stage)
                        .count(),
                    self.world_faces,
                    world.backdrop_faces.len(),
                    if self.backdrop.is_some() {
                        "held"
                    } else {
                        "with the stage"
                    },
                    if self.floor.is_some() {
                        "held"
                    } else {
                        "not drawn"
                    },
                    match fan {
                        WorldFan::Original => format!(
                            "a non-affine face through the original's fan, cut once a frame ({FAN_LEVER}=faces keeps its own triangles)"
                        ),
                        WorldFan::Faces => format!(
                            "a non-affine face keeps its own triangles at the frame's edge, the Enhanced departure ({FAN_LEVER}=original for the original's fan)"
                        ),
                    },
                );
                println!(
                    "renderer: the world's point lights {} (ADR 0052, {}=on|off)",
                    if crate::hardware::world::light_falloff() {
                        "fall off with distance to nothing at their radius, the Enhanced departure"
                    } else {
                        "light their whole box at full, the original's"
                    },
                    crate::hardware::world::FALLOFF_LEVER
                );
                if !self.remade.is_empty() {
                    let (runs, remade) = self.remade_counts();
                    println!(
                        "renderer: the world's remade assets are drawn (W4, {}=remade): {runs} runs, {remade} faces in place of {} of the original's, {}; the world built and uploaded in {} ms",
                        crate::world_assets::LEVER,
                        self.remade.iter().map(|r| r.original.len()).sum::<usize>(),
                        if meshes.is_empty() {
                            format!(
                                "about {} MB of vertices",
                                (remade
                                    * 3
                                    * std::mem::size_of::<crate::hardware::world::Vertex>())
                                    >> 20
                            )
                        } else {
                            format!(
                                "as {} indexed meshes where the shader is the Enhanced variant's (ADR 0223, {}=indexed; the device's line above gives their bytes)",
                                meshes.len(),
                                crate::hardware::world::mesh::LEVER
                            )
                        },
                        began.elapsed().as_millis()
                    );
                }
                held > 0
            }
            Err(reason) => {
                println!(
                    "renderer: the device could not hold the world ({reason}); the stage draws it"
                );
                false
            }
        }
    }
}

/// Build the mission's resident world and put it on `device`, when the
/// Graphics option (or its lever) asks for it: what `Client::resident_world`
/// holds, `None` with the stage chosen or when the device refused. `floor` is the ground's face about the
/// world's origin, or `None` where the mission draws no floor. The remade
/// textures, when their lever asks, are made ready first ([`textures`]),
/// the archive actors' albedo (`actors`) whichever renderer draws the world.
pub fn upload(
    world: &MissionWorld,
    reach: &DrawReach,
    floor: Option<&Face>,
    assets: Option<&Arc<Matched>>,
    actors: &actor_images::ActorImages,
    device: &mut Hardware,
) -> Option<ResidentWorld> {
    if !requested() {
        textures::stage_draws();
        textures::prepare(world, None, floor, actors, device);
        return None;
    }
    // **The remade world assets where they are held** (W4); a device that
    // cannot hold them draws the archive's world, still resident.
    if let Some(assets) = assets {
        // M9: the remade sheets' field for M8's variety, before the
        // textures (whose paired materials carry it) are made.
        let floor_y = floor.map_or(0.0, |f| f64::from(f.positions[0].y));
        sheet_variety::census(world, assets);
        let sheet_word = sheet_variety::word(sheet_variety::for_world(assets, floor_y));
        let remade = ResidentWorld::of(world, reach, floor)
            .with_assets(world, assets.clone())
            .with_sheet_word(sheet_word);
        textures::prepare(world, Some(&remade), floor, actors, device);
        if remade.upload(world, floor, fan(), device) {
            return Some(remade);
        }
        // Visual levels are optional. On refusal, try unchanged full remade
        // geometry before the archive. upload_world validates limits first.
        if assets.substitutes.iter().any(|s| s.package.lods.is_some()) {
            let mut full = Matched {
                substitutes: assets.substitutes.clone(),
                report: Vec::new(),
            };
            for substitute in &mut full.substitutes {
                if substitute.package.lods.is_some() {
                    std::sync::Arc::make_mut(&mut substitute.package).lods = None;
                }
            }
            let full = ResidentWorld::of(world, reach, floor)
                .with_assets(world, Arc::new(full))
                .with_sheet_word(sheet_word);
            println!(
                "renderer: visual sheet LoDs exceed device capacity; retrying full remade drawing"
            );
            if full.upload(world, floor, fan(), device) {
                return Some(full);
            }
        }
        println!(
            "renderer: the device could not hold the world's remade assets; the GPU world draws the archive's"
        );
    }
    let resident = ResidentWorld::of(world, reach, floor);
    textures::prepare(world, Some(&resident), floor, actors, device);
    if resident.upload(world, floor, fan(), device) {
        Some(resident)
    } else {
        crate::hardware::world_materials::expect_none();
        None
    }
}

/// **Each of the world's images' texture keys** (T1's
/// `mercs_texgen::pixel_key`, ADR 0047), by its place in
/// [`MissionWorld::images`]: over the decoded pixels the census keys, before
/// the device's alpha nibble (`mercs_render::texture::device_alpha`) is
/// taken, so a key here is the census's and the recipes'. What a material is
/// found by on the GPU world (F4, `hardware::world_materials`).
#[must_use]
pub fn image_keys(world: &MissionWorld) -> Vec<Option<mercs_texgen::TextureKey>> {
    let mut keys = vec![None; world.images.len()];
    for (slot, bound) in world.bindings.images().iter().enumerate() {
        let Some(Some(index)) = world.image_index.get(slot) else {
            continue;
        };
        let image = &bound.decoded.image;
        if let Some(key) = keys.get_mut(*index) {
            *key = mercs_texgen::pixel_key(image.width, image.height, &image.pixels).ok();
        }
    }
    // A copy a marking draws is found by its source's key turned (W13,
    // [`markings::own_key`]); a tinted copy by its source's key and its tint
    // ([`crate::world_assets::tinted_key`]).
    for &(alias, source) in &world.image_aliases {
        let tint = world
            .image_tints
            .iter()
            .find(|(copy, _)| *copy == alias)
            .map(|(_, tint)| *tint);
        let own = keys.get(source).copied().flatten().map(|key| {
            tint.map_or_else(
                || markings::own_key(key),
                |t| crate::world_assets::tinted_key(key, t),
            )
        });
        if let Some(key) = keys.get_mut(alias) {
            *key = own;
        }
    }
    // A restored palette image is found by its name (P10,
    // [`remade_images::restored_keys`]).
    remade_images::restored_keys(world, &mut keys);
    keys
}

/// The centre of the box round a run of faces' live corners, in `f64`.
/// **A sheet's road's ends in its run's chunk** ([`Remade::road_ends`]):
/// the road primitives' ends on the edge's chart, placed as drawing places
/// them, less the chunk's `origin`.
fn road_ends(substitute: &crate::world_assets::Substitute, origin: [f64; 3]) -> Vec<[f32; 4]> {
    let package = &substitute.package;
    let (Some(key), true, true) = (&package.road_key, package.road_edge, package.sheet) else {
        return Vec::new();
    };
    let road = crate::world_assets::MaterialName::Keyed(key.clone());
    package
        .blocks
        .get(&substitute.block)
        .into_iter()
        .flatten()
        .filter(|p| p.material == road)
        .filter_map(|p| crate::hardware::sheet_surface::road_ends_of(&p.positions, &p.uvs))
        .flatten()
        .map(|(at, s)| {
            let p = crate::world_assets::place(&substitute.world, substitute.scale, at);
            [
                (f64::from(p.x) - origin[0]) as f32,
                (f64::from(p.y) - origin[1]) as f32,
                (f64::from(p.z) - origin[2]) as f32,
                s,
            ]
        })
        .collect()
}

/// **A sheet's road for the snow's bake** ([`Remade::road_sheet`]): the
/// road primitives on the edge's chart, each corner placed as drawing
/// places it, beside the run's chunk's `origin`.
fn road_sheet(
    substitute: &crate::world_assets::Substitute,
    origin: [f64; 3],
) -> Option<crate::hardware::sheet_surface::RoadSheet> {
    let package = &substitute.package;
    let (Some(key), true, true) = (&package.road_key, package.road_edge, package.sheet) else {
        return None;
    };
    let road = crate::world_assets::MaterialName::Keyed(key.clone());
    let triangles: Vec<[[f32; 5]; 3]> = package
        .blocks
        .get(&substitute.block)
        .into_iter()
        .flatten()
        .filter(|p| p.material == road)
        .flat_map(|p| {
            let placed: Vec<[f32; 3]> = p
                .positions
                .iter()
                .map(|&at| {
                    let w = crate::world_assets::place(&substitute.world, substitute.scale, at);
                    [w.x, w.y, w.z]
                })
                .collect();
            crate::hardware::sheet_surface::road_triangles(&placed, &p.uvs, &p.triangles)
        })
        .collect();
    (!triangles.is_empty())
        .then_some(crate::hardware::sheet_surface::RoadSheet { origin, triangles })
}

fn box_centre(faces: &[Face]) -> [f64; 3] {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for face in faces {
        for p in face.live_positions() {
            for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
                min[axis] = min[axis].min(f64::from(value));
                max[axis] = max[axis].max(f64::from(value));
            }
        }
    }
    if min[0] > max[0] {
        return [0.0; 3];
    }
    std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5)
}

/// A chunk's placement about the eye, `[linear | translation]`: the carry's
/// turn (none for a face where the world baked it), and the chunk's origin
/// carried and less the eye, **all in `f64`**, only the result rounded.
#[must_use]
pub fn rows_about(origin: [f64; 3], carry: Option<&Rigid>, eye: Vec3) -> [[f32; 4]; 3] {
    let eye = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
    let carry = carry.copied().unwrap_or(Rigid::IDENTITY);
    let at = carry.apply(origin);
    std::array::from_fn(|r| {
        [
            carry.rows[r][0] as f32,
            carry.rows[r][1] as f32,
            carry.rows[r][2] as f32,
            (at[r] - eye[r]) as f32,
        ]
    })
}

/// **The carry of a thrown wreck piece**: its faces, baked where the part
/// hung, turned about `pivot` by `orientation` (row by row) and carried to
/// `position`, as `Client::world_seen` turns the stage's copy of them;
/// here in `f64`.
#[must_use]
pub fn piece_carry(orientation: [[f32; 3]; 3], position: [f32; 3], pivot: [f32; 3]) -> Rigid {
    Rigid {
        rows: std::array::from_fn(|i| {
            let r = orientation[i].map(f64::from);
            let turned: f64 = (0..3).map(|j| r[j] * f64::from(pivot[j])).sum();
            [r[0], r[1], r[2], f64::from(position[i]) - turned]
        }),
    }
}

/// One pass's terms for the device, from what the stage's pass takes: the
/// projection times the view's rotation alone (the eye at the origin), the
/// light, the reach's fog, far distance and back-face test, and the sky
/// animation.
#[must_use]
pub fn frame<'a>(
    projection: Mat4,
    forward: Vec3,
    eye: Vec3,
    lighting: Lighting<'a>,
    reach: Reach,
    sky: SkyAnimation,
) -> ResidentWorldFrame<'a> {
    ResidentWorldFrame {
        view_projection: projection.multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            forward,
            Vec3::new(0.0, 1.0, 0.0),
        )),
        eye,
        lighting,
        fog: reach.fog,
        far: reach.far,
        backface: reach.eye.is_some(),
        sky,
        floor_texels: None,
    }
}

/// One stretch of the frame's translucent tail: faces of the stage's sorted
/// list, or draws of the device's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Span {
    Stage(Range<usize>),
    Resident(Range<usize>),
}

/// **The frame's translucent tail, the stage's order to the face.**
///
/// `stage` is the stage's translucent list as `compose_world` sorts it,
/// farthest first by `depth` (the mean of the corners' view depth),
/// stably; `resident` the world's translucent faces the device draws, in
/// the order the world's lists gave them, which in the stage's own list
/// comes before every actor's face. `face_of` gives a resident face's
/// corners where the stage would have had them (carried, where a carry
/// moves it). The resident faces are sorted by the same `depth` stably and
/// merged in, a tie going to the resident face: which is the stable sort of
/// the stage's whole list, since a stable sort keeps each part's own order
/// and breaks a tie by the list's. Returns the spans in drawing order and
/// the resident draws they index.
pub fn interleave(
    stage: &[Face],
    resident: &[Translucent],
    face_of: impl Fn(&Translucent) -> Face,
    depth: impl Fn(&Face) -> f32,
) -> (Vec<Span>, Vec<ResidentWorldDraw>) {
    // Nothing held: the stage's one call, as it was before the device held
    // any of it.
    if resident.is_empty() {
        return (vec![Span::Stage(0..stage.len())], Vec::new());
    }
    let resident_depths: Vec<f32> = resident.iter().map(|t| depth(&face_of(t))).collect();
    let mut order: Vec<usize> = (0..resident.len()).collect();
    order.sort_by(|&a, &b| resident_depths[b].total_cmp(&resident_depths[a]));
    let stage_depths: Vec<f32> = stage.iter().map(&depth).collect();
    let mut spans: Vec<Span> = Vec::new();
    let mut draws = Vec::with_capacity(resident.len());
    let (mut s, mut r) = (0usize, 0usize);
    while s < stage.len() || r < order.len() {
        let take_stage = r == order.len()
            || (s < stage.len()
                && stage_depths[s].total_cmp(&resident_depths[order[r]])
                    == std::cmp::Ordering::Greater);
        if take_stage {
            match spans.last_mut() {
                Some(Span::Stage(range)) => range.end = s + 1,
                _ => spans.push(Span::Stage(s..s + 1)),
            }
            s += 1;
        } else {
            let at = draws.len();
            draws.push(resident[order[r]].draw.clone());
            match spans.last_mut() {
                Some(Span::Resident(range)) => range.end = at + 1,
                _ => spans.push(Span::Resident(at..at + 1)),
            }
            r += 1;
        }
    }
    (spans, draws)
}

#[cfg(test)]
mod crown_census;

#[cfg(test)]
mod tests {
    use super::*;

    /// **The remade textures switch the GPU world on** (the owner's answer
    /// 3 of wave 2): with the stage chosen they move the world to the GPU
    /// and say they did; with the GPU chosen there is nothing to switch;
    /// with the original textures the choice stands.
    #[test]
    fn remade_content_selects_gpu_unless_cpu_is_explicit() {
        use crate::graphics_settings::WorldRenderer::{Cpu, Gpu};
        // Both preset paths use this renderer policy, independently of filtering.
        for chosen in [Cpu, Gpu] {
            for textures in [false, true] {
                for assets in [false, true] {
                    let expected = chosen == Gpu || textures || assets;
                    assert_eq!(
                        drawn_by_gpu(chosen, textures, assets, false),
                        (expected, chosen == Cpu && (textures || assets))
                    );
                    assert_eq!(drawn_by_gpu(chosen, textures, assets, true), (false, false));
                }
            }
        }
    }
    fn face_at(x: f32) -> Face {
        Face::triangle(
            [
                Vec3::new(x, 0.0, 0.0),
                Vec3::new(x + 1.0, 0.0, 0.0),
                Vec3::new(x, 1.0, 0.0),
            ],
            [9, 9, 9],
        )
    }

    /// **What stays with the stage**: an outlined face and the floor's
    /// offset; an opaque image, a flat face and the sky channel go to the
    /// device in runs, and a translucent image alone.
    #[test]
    fn the_device_takes_every_face_but_the_outlined_and_the_offset() {
        let opaque = Texture {
            width: 2,
            height: 2,
            mode_word: 0,
            texels: vec![[1, 2, 3, 255]; 4],
        };
        let keyed = Texture {
            mode_word: 2,
            ..opaque.clone()
        };
        assert!(opaque.is_consistent() && !opaque.carries_alpha());
        assert!(keyed.carries_alpha());
        let images = [opaque, keyed];
        let flat = face_at(0.0);
        assert_eq!(claim(&flat, &images), Claim::Opaque);
        let mut textured = flat;
        textured.image = Some(0);
        assert_eq!(claim(&textured, &images), Claim::Opaque);
        let mut translucent = flat;
        translucent.image = Some(1);
        assert_eq!(claim(&translucent, &images), Claim::Translucent);
        let mut sky = translucent;
        sky.channel = ANIMATED_SKY_CHANNEL;
        assert_eq!(claim(&sky, &images), Claim::Opaque);
        let mut floor = flat;
        floor.depth_offset_steps = 1.0;
        assert_eq!(claim(&floor, &images), Claim::Stage);
        let mut outlined = flat;
        outlined.outline = Some([1, 2, 3]);
        assert_eq!(claim(&outlined, &images), Claim::Stage);
    }

    /// **About the eye, in `f64`**: a chunk 600,000 units out, seen from
    /// half a unit away, lands half a unit away, which an `f32` difference
    /// of the two world points could not say to better than a sixteenth.
    #[test]
    fn a_far_chunk_is_placed_about_the_eye_exactly() {
        let origin = [600_000.25, 10.0, -600_000.5];
        let eye = Vec3::new(600_000.0, 10.0, -600_000.0);
        let rows = rows_about(origin, None, eye);
        assert_eq!(rows[0], [1.0, 0.0, 0.0, 0.25]);
        assert_eq!(rows[1], [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(rows[2], [0.0, 0.0, 1.0, -0.5]);
        // A carry of a quarter turn about Y moves the origin and turns.
        let carry = Rigid {
            rows: [
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [-1.0, 0.0, 0.0, 0.0],
            ],
        };
        let rows = rows_about([1.0, 2.0, 3.0], Some(&carry), Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(rows[0], [0.0, 0.0, 1.0, 3.0]);
        assert_eq!(rows[2], [-1.0, 0.0, 0.0, -1.0]);
    }

    fn resident(claims: Vec<Claim>) -> ResidentWorld {
        ResidentWorld {
            world_faces: claims.len(),
            claims,
            chunks: vec![
                Chunk {
                    faces: 0..4,
                    origin: [0.0; 3],
                },
                Chunk {
                    faces: 4..6,
                    origin: [10.0, 0.0, 0.0],
                },
            ],
            backdrop: None,
            floor: None,
            remade: Vec::new(),
            assets: None,
            sheet_word: None,
        }
    }

    /// **A range is the claimed, unskipped faces of it, split at chunks**;
    /// in the lit world a translucent face is apart, in the far scenery it
    /// is drawn in its place.
    #[test]
    fn a_range_records_its_claimed_runs_by_chunk() {
        use Claim::{Opaque, Stage, Translucent as Apart};
        let resident = resident(vec![Opaque, Opaque, Stage, Opaque, Apart, Opaque]);
        let skipped = [false, false, false, false, false, false];
        let eye = Vec3::new(0.0, 0.0, 0.0);
        let mut out = Draws::default();
        resident.record(0..6, &skipped, None, eye, Pass::World, &mut out);
        let faces: Vec<_> = out.world.iter().map(|d| d.faces.clone()).collect();
        assert_eq!(faces, vec![0..2, 3..4, 5..6]);
        assert_eq!(out.world[2].rows[0][3], 10.0);
        assert_eq!(out.translucent.len(), 1);
        assert_eq!(out.translucent[0].face(), 4);
        assert_eq!(out.translucent[0].draw.rows[0][3], 10.0);
        let mut scenery = Draws::default();
        let skipped = [false, true, false, false, false, false];
        resident.record(0..6, &skipped, None, eye, Pass::Scenery, &mut scenery);
        let faces: Vec<_> = scenery.scenery.iter().map(|d| d.faces.clone()).collect();
        assert_eq!(faces, vec![0..1, 3..4, 4..6]);
        assert!(scenery.translucent.is_empty() && scenery.world.is_empty());
        assert!(!resident.claims(2) && resident.claims(4) && !resident.claims(99));
    }

    /// **A remade run is drawn in place of the original's** (W4): once,
    /// whole, from its own chunk, wherever a range reaches any shown face of
    /// the original's run, through the range's carry; never where every face
    /// of it is skipped; and the runs about it end where it begins.
    #[test]
    fn a_remade_run_is_drawn_in_place_of_the_original() {
        let mut resident = resident(vec![Claim::Opaque; 6]);
        resident.remade.push(Remade {
            sheet: false,
            band: None,
            images: Vec::new(),
            roads: Vec::new(),
            road_ends: Vec::new(),
            road_sheet: None,
            anew: false,
            mountain: false,
            smooth: false,
            lods: Vec::new(),
            bounds: [[0.0; 3]; 2],
            parts: Vec::new(),
            order: None,
            levelled: None,
            horizon: None,
            original: 1..3,
            faces: 6..9,
            origin: [5.0, 0.0, 0.0],
        });
        let eye = Vec3::new(0.0, 0.0, 0.0);
        let none = [false; 6];
        let mut out = Draws::default();
        resident.record(0..6, &none, None, eye, Pass::World, &mut out);
        let faces: Vec<_> = out.world.iter().map(|d| d.faces.clone()).collect();
        assert_eq!(faces, vec![0..1, 6..9, 3..4, 4..6]);
        assert_eq!(out.world[1].rows[0][3], 5.0);
        // A range from inside the run draws it, once.
        let mut out = Draws::default();
        resident.record(2..4, &none, None, eye, Pass::Scenery, &mut out);
        let faces: Vec<_> = out.scenery.iter().map(|d| d.faces.clone()).collect();
        assert_eq!(faces, vec![6..9, 3..4]);
        // Every face of it skipped: nothing of it.
        let skipped = [false, true, true, false, false, false];
        let mut out = Draws::default();
        resident.record(0..6, &skipped, None, eye, Pass::World, &mut out);
        let faces: Vec<_> = out.world.iter().map(|d| d.faces.clone()).collect();
        assert_eq!(faces, vec![0..1, 3..4, 4..6]);
        // Carried, its chunk's origin is carried.
        let carry = Rigid {
            rows: [
                [1.0, 0.0, 0.0, 100.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
        };
        let mut out = Draws::default();
        resident.record(1..3, &none, Some(&carry), eye, Pass::World, &mut out);
        assert_eq!(out.world[0].rows[0][3], 105.0);
        assert!(resident.remade_covers(1..3) && !resident.remade_covers(0..2));
        assert!(!resident.remade_covers(2..3) && !resident.remade_covers(4..5));
        assert!(resident.claims(1) && resident.claims(2));
    }

    /// **Lane sheet-batch: a remade sheet in parts, held whole, draws what
    /// its parts draw**, and one the view only reaches is asked part by
    /// part as before; the lever is on unless it says `off`.
    #[test]
    fn a_sheet_in_parts_held_whole_draws_what_its_parts_draw() {
        let mut resident = resident(vec![Claim::Opaque; 6]);
        resident.remade.push(Remade {
            sheet: true,
            band: None,
            images: Vec::new(),
            roads: Vec::new(),
            road_ends: Vec::new(),
            road_sheet: None,
            anew: false,
            mountain: false,
            smooth: false,
            lods: Vec::new(),
            bounds: [[0.0; 3], [40.0, 0.0, 10.0]],
            parts: (0..4)
                .map(|k| {
                    let x = k as f32 * 10.0;
                    (6 + k * 2..8 + k * 2, [[x, 0.0, 0.0], [x + 10.0, 0.0, 10.0]])
                })
                .collect(),
            order: None,
            levelled: None,
            horizon: None,
            original: 1..3,
            faces: 6..14,
            origin: [5.0, 0.0, 0.0],
        });
        let eye = Vec3::new(0.0, 0.0, 0.0);
        let none = [false; 6];
        let runs = |from: f32, holds: bool| {
            let keep = move |_: [f32; 3], high: [f32; 3]| high[0] > from;
            let held = move |low: [f32; 3], _: [f32; 3]| low[0] > from;
            let mut out = Draws::default();
            resident.record_where_seen(
                1..3,
                &none,
                None,
                eye,
                Pass::World,
                &mut out,
                Some(&keep),
                None,
                holds.then_some(&held as BoxTest<'_>),
            );
            out.world
                .iter()
                .map(|d| d.faces.clone())
                .collect::<Vec<_>>()
        };
        // The whole sheet inside the view: one run either way.
        assert_eq!(runs(-5.0, false), vec![6..14]);
        assert_eq!(runs(-5.0, true), vec![6..14]);
        // The view reaches its last two parts: the same two, asked or not.
        assert_eq!(runs(25.0, false), vec![10..14]);
        assert_eq!(runs(25.0, true), vec![10..14]);
        // Past it: nothing.
        assert!(runs(45.0, true).is_empty() && runs(45.0, false).is_empty());
        let batch_from = crate::hardware::world::sheet_batch_from;
        assert!(batch_from(None) && batch_from(Some("on")) && batch_from(Some("")));
        assert!(!batch_from(Some(" OFF ")));
    }

    /// **A sheet's draws name its package's own steep band** (ADR 0211):
    /// past the word's low byte, by the band's place among the flight's;
    /// a sheet without one and a structure carry M9's word alone, as
    /// before; and `MERCS_SHEET_STEEP` naming a band leaves none.
    #[test]
    fn a_sheets_draws_name_its_packages_own_band() {
        use crate::hardware::sheet_surface::band_bits;
        let run = |sheet: bool, band: Option<[f64; 2]>, at: usize| Remade {
            sheet,
            band,
            images: Vec::new(),
            roads: Vec::new(),
            road_ends: Vec::new(),
            road_sheet: None,
            anew: false,
            mountain: false,
            smooth: false,
            lods: vec![at..at + 3, at + 3..at + 5],
            bounds: [[0.0; 3]; 2],
            parts: Vec::new(),
            order: None,
            levelled: None,
            horizon: None,
            original: at..at + 1,
            faces: at..at + 3,
            origin: [0.0; 3],
        };
        let mut resident = resident(vec![Claim::Opaque; 6]);
        resident.remade.extend([
            run(true, Some([18.0, 32.0]), 10),
            run(true, None, 20),
            run(false, Some([18.0, 32.0]), 30),
            run(true, Some([10.0, 20.0]), 40),
            run(true, Some([18.0, 32.0]), 50),
        ]);
        // With no band and no word, no mark at all: the list M9 made.
        assert!(resident.sheet_marks(&[], None).is_empty());
        let bands = resident.sheet_bands(None);
        assert_eq!(bands, vec![[18.0, 32.0], [10.0, 20.0]]);
        assert!(resident.sheet_bands(Some("18,32")).is_empty());
        assert_eq!(resident.sheet_bands(Some("map")), bands);
        // No variety word: only the sheets with a band are marked.
        assert_eq!(
            resident.sheet_marks(&bands, None),
            vec![
                (10..13, band_bits(0)),
                (13..15, band_bits(0)),
                (40..43, band_bits(1)),
                (43..45, band_bits(1)),
                (50..53, band_bits(0)),
                (53..55, band_bits(0)),
            ]
        );
        // With M9's word every sheet carries it, the band beside it; with
        // no band in force the words are M9's alone.
        resident.sheet_word = Some(sheet_variety::VARIED);
        let marks = resident.sheet_marks(&bands, None);
        assert_eq!(marks.len(), 8);
        assert_eq!(marks[0], (10..13, 1 | band_bits(0)));
        assert_eq!(marks[2], (20..23, 1));
        assert!(
            resident
                .sheet_marks(&[], None)
                .iter()
                .all(|(_, word)| *word == sheet_variety::VARIED)
        );
        // The cover's lever on: a sheet whose image is the floor's takes
        // the ground's layer, every other sheet eases its foot; a structure
        // (the third run) carries nothing.
        use crate::hardware::sheet_surface::{COVER_FOOT, COVER_GROUND};
        let grounds = [
            Some(true),
            Some(false),
            Some(true),
            Some(false),
            Some(false),
        ];
        let marks = resident.sheet_marks(&bands, Some(&grounds));
        assert_eq!(marks.len(), 8);
        assert_eq!(marks[0], (10..13, 1 | band_bits(0) | COVER_GROUND));
        assert_eq!(marks[2], (20..23, 1 | COVER_FOOT));
        assert_eq!(marks[4], (40..43, 1 | band_bits(1) | COVER_FOOT));
        assert!(marks.iter().all(|(range, _)| range.start != 30));
        // A mountain eases its foot whatever image it binds; any other sheet
        // takes the ground's layer only where its image is the floor's.
        assert!(takes_ground(false, true));
        assert!(!takes_ground(true, true));
        assert!(!takes_ground(false, false));
        assert!(!takes_ground(true, false));
        // The default's scope: a run the cover does not reach (a sheet not
        // made anew) carries its word as it did, with no bit of the cover.
        let grounds = [Some(true), None, Some(true), Some(false), None];
        let marks = resident.sheet_marks(&bands, Some(&grounds));
        assert_eq!(marks[0], (10..13, 1 | band_bits(0) | COVER_GROUND));
        assert_eq!(marks[2], (20..23, 1));
        assert_eq!(marks[4], (40..43, 1 | band_bits(1) | COVER_FOOT));
    }

    /// **A sheet's horizon** (`MERCS_SHEET_HORIZON`): of the original's
    /// faces, only those reaching past the fog's end along the view are
    /// drawn, after the remade run; with no view's fog, none.
    #[test]
    fn the_horizon_draws_the_originals_past_the_fog() {
        let mut resident = resident(vec![Claim::Opaque; 6]);
        resident.claims.extend([Claim::Opaque; 5]);
        resident.chunks.push(Chunk {
            faces: 6..11,
            origin: [5.0, 0.0, 0.0],
        });
        resident.remade.push(Remade {
            sheet: true,
            band: None,
            images: Vec::new(),
            roads: Vec::new(),
            road_ends: Vec::new(),
            road_sheet: None,
            anew: false,
            mountain: false,
            smooth: false,
            lods: Vec::new(),
            bounds: [[0.0; 3], [300_000.0, 10.0, 10.0]],
            parts: Vec::new(),
            order: None,
            levelled: None,
            horizon: Some(Horizon {
                faces: 9..11,
                boxes: vec![
                    [[0.0, 0.0, 0.0], [10_000.0, 10.0, 10.0]],
                    [[90_000.0, 0.0, 0.0], [300_000.0, 10.0, 10.0]],
                ],
            }),
            original: 1..3,
            faces: 6..9,
            origin: [5.0, 0.0, 0.0],
        });
        let eye = Vec3::new(0.0, 0.0, 0.0);
        let none = [false; 6];
        let view = HorizonView {
            forward: [1.0, 0.0, 0.0],
            fog_end: 100_000.0,
        };
        let mut out = Draws::default();
        resident.record_where_seen(
            0..6,
            &none,
            None,
            eye,
            Pass::World,
            &mut out,
            None,
            Some(view),
            None,
        );
        let runs: Vec<_> = out.world.iter().map(|d| d.faces.clone()).collect();
        assert!(runs.contains(&(6..9)), "{runs:?}");
        assert!(runs.contains(&(10..11)), "the far face: {runs:?}");
        assert!(
            !runs.iter().any(|r| r.contains(&9)),
            "the near face: {runs:?}"
        );
        let mut out = Draws::default();
        resident.record_where_seen(
            0..6,
            &none,
            None,
            eye,
            Pass::World,
            &mut out,
            None,
            None,
            None,
        );
        assert!(
            !out.world.iter().any(|d| d.faces.start >= 9),
            "no fog, no horizon"
        );
        assert_eq!(
            depths([1.0, -2.0, 0.0], [3.0, 2.0, 5.0], [0.0; 3], [0.0, 1.0, 0.0]),
            (-2.0, 2.0)
        );
    }

    /// **A thrown piece's carry is the stage's turn**: a corner turned about
    /// the pivot and carried to the piece's place.
    #[test]
    fn a_thrown_piece_is_carried_as_the_stage_turns_it() {
        // A quarter turn about `y`, row by row: x' = z, z' = -x.
        let orientation = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let carry = piece_carry(orientation, [1_000.0, 50.0, -200.0], [10.0, 0.0, 20.0]);
        // The stage: position + R (corner - pivot).
        let corner = [13.0, 4.0, 25.0];
        let d = [3.0, 4.0, 5.0];
        let expected = [1_000.0 + d[2], 50.0 + d[1], -200.0 - d[0]];
        assert_eq!(carry.apply(corner), expected);
    }

    /// **The backdrop and the floor are placed as the stage moves them**:
    /// the backdrop's authored place less the eye's height, the floor under
    /// the eye.
    #[test]
    fn the_backdrop_and_the_floor_follow_the_camera() {
        let mut resident = resident(vec![Claim::Opaque; 6]);
        resident.backdrop = Some(Backdrop {
            faces: 6..9,
            shift: [5.0, -20.0, 7.5],
        });
        resident.chunks.push(Chunk {
            faces: 6..9,
            origin: [105.0, 80.0, 57.5],
        });
        resident.chunks.push(Chunk {
            faces: 9..10,
            origin: [0.0; 3],
        });
        resident.floor = Some(9);
        let eye = Vec3::new(300_000.0, 12.0, -250_000.0);
        let backdrop = resident.backdrop_draws(eye);
        assert_eq!(backdrop.len(), 1);
        assert_eq!(backdrop[0].faces, 6..9);
        assert_eq!(
            [
                backdrop[0].rows[0][3],
                backdrop[0].rows[1][3],
                backdrop[0].rows[2][3]
            ],
            [5.0, -32.0, 7.5]
        );
        let floor = resident.floor_draw(eye).expect("a floor");
        assert_eq!(floor.faces, 9..10);
        assert_eq!(
            [floor.rows[0][3], floor.rows[1][3], floor.rows[2][3]],
            [0.0, -12.0, 0.0]
        );
    }

    /// **The merged tail is the stable sort of the whole list**: the
    /// resident faces came first in it, so a tie goes to them, and each
    /// part keeps its own order.
    #[test]
    fn the_translucent_tail_is_the_stages_order() {
        let at = |depth: f32| {
            let mut face = face_at(0.0);
            face.positions[0].z = depth;
            face
        };
        let depth = |face: &Face| face.positions[0].z;
        // The whole list as the stage would hold it: three world faces,
        // then three actors' faces.
        let world = [at(5.0), at(9.0), at(5.0)];
        let actors = [at(7.0), at(5.0), at(1.0)];
        let mut whole: Vec<(bool, usize, f32)> = world
            .iter()
            .enumerate()
            .map(|(i, f)| (true, i, depth(f)))
            .chain(actors.iter().enumerate().map(|(i, f)| (false, i, depth(f))))
            .collect();
        whole.sort_by(|a, b| b.2.total_cmp(&a.2));
        let mut stage: Vec<Face> = actors.to_vec();
        stage.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
        let resident: Vec<Translucent> = (0..world.len())
            .map(|i| Translucent {
                draw: ResidentWorldDraw {
                    morph: 0.0,
                    faces: i as u32..i as u32 + 1,
                    rows: [[0.0; 4]; 3],
                },
                carry: None,
            })
            .collect();
        let (spans, draws) = interleave(&stage, &resident, |t| world[t.face()], depth);
        let mut merged: Vec<(bool, f32, usize)> = Vec::new();
        for span in &spans {
            match span {
                Span::Stage(range) => {
                    merged.extend(range.clone().map(|i| (false, depth(&stage[i]), i)))
                }
                Span::Resident(range) => merged.extend(range.clone().map(|i| {
                    (
                        true,
                        depth(&world[draws[i].faces.start as usize]),
                        draws[i].faces.start as usize,
                    )
                })),
            }
        }
        let expected: Vec<(bool, f32)> = whole.iter().map(|(r, _, d)| (*r, *d)).collect();
        let got: Vec<(bool, f32)> = merged.iter().map(|(r, d, _)| (*r, *d)).collect();
        assert_eq!(got, expected);
        // The two world faces at 5 keep their order.
        let world_order: Vec<usize> = merged.iter().filter(|m| m.0).map(|m| m.2).collect();
        assert_eq!(world_order, vec![1, 0, 2]);
        assert_eq!(
            spans,
            vec![
                Span::Resident(0..1),
                Span::Stage(0..1),
                Span::Resident(1..3),
                Span::Stage(1..3)
            ]
        );
        // With nothing resident it is the stage's list, one span.
        let (spans, draws) = interleave(&stage, &[], |t| world[t.face()], depth);
        assert_eq!((spans, draws.len()), (vec![Span::Stage(0..3)], 0));
    }
}
