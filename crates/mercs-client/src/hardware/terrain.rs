//! **A resident terrain drawn by tiles** (stream F, task F6 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`): the hook the ground relief is
//! drawn through (G4), and the relief's debug view before it
//! (`crate::relief_view`).
//!
//! **A tile is a square of heights** ([`TERRAIN_SIDE`]² of them, a vertex
//! every `spacing` units), placed about the eye by the caller in `f64`. Its
//! level of detail is its spacing: the relief's finest level is the
//! simulation's own tile, a vertex every 4 m, and a coarser level is the
//! same square of vertices at twice the spacing and more
//! (`crate::terrain_tiles` chooses them and stitches their edges). Each cell
//! is two triangles split along the diagonal from its `+x` corner to its
//! `+z` corner, the split `mercs_sim::relief::ReliefTile` uses, wound as it
//! winds them; **a cell whose four corners are all exactly zero** is drawn in
//! the tile's flat colour, or left out when it has none (the simulation's
//! rule: there the ground is the original's own floor).
//!
//! **What is uploaded, and when**: a tile's heights and its index list, the
//! first time its key is drawn, into a slot of two fixed buffers; the slot
//! is kept for as long as it is drawn, and the one drawn least recently is
//! given to a new tile when every slot is taken. A slot named by a draw of
//! the pass not yet submitted is never given away, so a tile's heights
//! cannot change under a draw. **What is written each frame**: a block of
//! the pass's terms and a record a draw (its place about the eye, its
//! spacing, its colour).
//!
//! **What it draws**: each triangle lit flat by its own plane with the
//! stage's flat term (`ambient + (1 − ambient) |n · l| directional`), in the
//! tile's colour, fogged as the world is, and depth-tested and written with
//! the floor's depth offset, so a road in the floor's plane stays in front of
//! a flat cell as it stays in front of the floor.
//!
//! **Or in the ground's look** (stream G, G4: a frame's
//! [`TerrainFrame::ground`], `crate::relief_ground`): its own pipeline
//! (`terrain_ground.wgsl`, the image filter's variant as the world's shader
//! takes it), the floor's image bound beside the tiles (the device's own
//! image group, under either world renderer), and under the `enhanced`
//! variant the GPU world's material slots for the floor's image and the
//! steep material's. It draws a call's tiles in one instanced draw,
//! unindexed, each corner reading its triangle's corners from the index
//! list bound as storage, so every corner knows its triangle's plane; a
//! tile's slopes go up beside its heights.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no mission
use super::{Command, DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on, shadow_map};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{TERRAIN_SIDE, TerrainFrame, TerrainTile};
use mercs_render::raster::DEVICE_DEPTH_STEP;
use mercs_render::shadow::TERMS_FLOATS;
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::ops::Range;

/// The shader, with a hole for the depth step.
pub const SHADER_TEMPLATE: &str = include_str!("terrain.wgsl");
/// **The ground's shader** (stream G, G4): the tiles in the floor's look,
/// with holes for the depth step and the modulation's shift, the image
/// filter's variants and the materials' block. See [`ground_source`].
pub const GROUND_TEMPLATE: &str = concat!(
    include_str!("terrain_ground.wgsl"),
    include_str!("fog_layer.wgsl")
);
/// Cells along a tile's side.
pub const CELLS: usize = TERRAIN_SIDE - 1;
/// A tile's vertices.
pub const VERTICES: usize = TERRAIN_SIDE * TERRAIN_SIDE;
/// The most indices a tile's cells take: two triangles a cell.
pub const MOST_INDICES: usize = CELLS * CELLS * 6;
/// How many tiles the device holds at once.
pub const SLOTS: usize = 4_096;
/// The bytes of one vertex's slopes: the ground's two and the cliffs' two
/// (R9), four `f32`.
pub const SLOPE_BYTES: u64 = 16;
/// The shaders' `Frame`: the clip matrix and seventeen vec4s, the debug
/// view's five, the ground's six after them (`terrain_ground.wgsl`), the
/// material blend's (N12), the craters' and their bake's (ADR 0125), the
/// plants' bake's three (ADR 0206 section 7), then the ground's modern
/// shadows' terms (N18), and last the mist's layer of fog (ADR 0207).
const FRAME_SIZE: u64 = 80
    + 64
    + 17 * 16
    + mercs_render::shadow::TERMS_BYTES
    + 2 * MAX_GROUND_LIGHTS as u64 * 16
    + mercs_render::fog_layer::TERMS_BYTES;

/// **The point lights the ground lights by the pixel**, under the owner's
/// falloff only (2026-10-12): as many as the world takes. Under the box the
/// ground takes the floor's one share, as before, and these are empty.
const MAX_GROUND_LIGHTS: usize = super::world::MAX_LIGHTS;
const FRAME_SLOT: u64 = FRAME_SIZE.div_ceil(256) * 256;
/// The shader's `Draw`: two vec4s.
const DRAW_SIZE: u64 = 2 * 16;
/// **How far along the ground a tile's lights reach past it** (ADR 0147),
/// in world units, where the craters are drawn: the parallax moves a
/// fragment by six times the pressed height at most (`craters.wgsl`), so
/// six times the deepest; a fragment moved farther (a stack of rims) takes
/// every light (`terrain_ground.wgsl`'s `ground_point_lights`).
pub const LIGHT_CULL_ALONG: f32 = 6.0 * super::craters::DEEPEST;

/// **Where vertex `k` of an edge `levels` coarser than its tile is drawn**:
/// at the nearest vertex the coarser tile shares with it, every `2^levels`th,
/// the lower on a tie.
#[must_use]
pub fn snapped(k: usize, levels: u8) -> usize {
    let every = 1usize << levels.min(CELLS.trailing_zeros() as u8);
    let below = k / every * every;
    if (k - below) * 2 <= every {
        below
    } else {
        below + every
    }
}

/// **A tile's index list**: its raised cells' triangles, then its flat
/// cells', each by its vertex's place in the heights buffer (`base` plus
/// `j × side + i`), and how many indices are raised.
///
/// Cell `(i, j)`'s corners are `a = (i, j)`, `b = (i + 1, j)`, `c = (i, j +
/// 1)` and `d = (i + 1, j + 1)`; its triangles are `a c b` and `b c d`, as
/// `mercs_sim::relief::ReliefTile::triangles` builds them. A cell is flat
/// when its four corners are all exactly zero.
///
/// **Stitched to a coarser neighbour** (`edges`, as
/// [`TerrainTile::edges`] gives them): a vertex of such an edge is drawn at
/// the neighbour's nearest vertex ([`snapped`]), so the edge runs through
/// the neighbour's vertices alone and the two meet with no crack and no
/// T-junction; a triangle that collapses is left out. Moving a vertex along
/// its edge, never past the next, turns no triangle over.
#[must_use]
pub fn cell_indices(heights: &[f32], base: u32, edges: [u8; 4]) -> (Vec<u32>, usize) {
    cell_indices_cut(heights, base, edges, Cut::Simulation, 1.0)
}

/// `MERCS_RELIEF_CELL_CUT=cliffs|simulation|contour` (relief-cliffs; unset,
/// `cliffs`, the owner's pick of 2026-11-23): which diagonal the drawn
/// ground cuts a cell along ([`Cut`]). `simulation` is the look before (the
/// control), `contour` the cut on every cell. Read once.
pub const CUT_LEVER: &str = "MERCS_RELIEF_CELL_CUT";

/// **Which diagonal a drawn cell is cut along.** The simulation cuts every
/// cell from its `+x` corner to its `+z` corner, and a riser of the
/// relief's cliffs that runs across that diagonal is then drawn as a row of
/// folds, each triangle spanning the riser's whole drop: a sawtooth of
/// 3.6 m along a 15 m riser, against 2.1 m at the worst bearing when it
/// runs the other way (measured with a model of the riser).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Every cell as `mercs_sim::relief::ReliefTile::triangles` cuts it.
    Simulation,
    /// **Along the contour**: a cell whose other diagonal's corners are
    /// nearer in height by more than [`CONTOUR_MARGIN`] is cut along that
    /// one (`a d`: triangles `a c d` and `a d b`), so a riser's folds lie
    /// along it whichever way it runs. Only inside a tile: a cell on a
    /// stitched edge keeps the simulation's cut, as do the cells of gentle
    /// ground, which are then the simulation's triangles to the bit. The
    /// drawn ground inside a cell cut the other way is not the
    /// simulation's: by half the difference at its middle.
    Contour,
    /// **[`Self::Contour`] on a cliff's cells alone** (the default): a cell
    /// is turned only where both of its triangles in the simulation's cut
    /// are steeper than [`CLIFF_CELL_DEGREES`], past what a Mech's feet hold
    /// (45 degrees) and so past what the AI walks (40). Every face anything
    /// can stand on is then the simulation's triangle to the bit.
    Cliffs,
}

/// How much nearer in height the other diagonal's corners must be for
/// [`Cut::Contour`] to take it, in world units: half a metre.
pub const CONTOUR_MARGIN: f32 = 50.0;

/// The slope both of a cell's triangles (in the simulation's cut) must pass
/// for [`Cut::Cliffs`] to turn it: the ground contact's 45 degrees
/// (`0.7071`), which is past the AI's walkable 40.
pub const CLIFF_CELL_DEGREES: f32 = 45.0;

/// The AI's walkable slope, degrees, which the cut's census counts turned
/// cells against (`mercs_terrain::relief::AI_WALKABLE_DEGREES`).
const CENSUS_WALKABLE_DEGREES: f32 = 40.0;

/// **The cut's census**, over the tiles the device took up (each once, not
/// its restitchings): the raised cells, those turned, and those turned
/// that have a triangle under 40 degrees in the simulation's own cut.
static CUT_CENSUS: [std::sync::atomic::AtomicU64; 3] = [
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
    std::sync::atomic::AtomicU64::new(0),
];

/// [`CUT_CENSUS`] read: raised cells, turned, turned with a walkable face.
#[must_use]
pub fn cut_census() -> [u64; 3] {
    [0, 1, 2].map(|k| CUT_CENSUS[k].load(std::sync::atomic::Ordering::Relaxed))
}

/// [`CUT_LEVER`]'s cut: `contour`, `simulation`, or the cliffs' for anything
/// else.
#[must_use]
pub fn cut_of(word: Option<&str>) -> Cut {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("contour") => Cut::Contour,
        Some("simulation") => Cut::Simulation,
        _ => Cut::Cliffs,
    }
}

/// The cut this run draws by ([`CUT_LEVER`]), read once.
fn cut_in_force() -> Cut {
    static CUT: std::sync::OnceLock<Cut> = std::sync::OnceLock::new();
    *CUT.get_or_init(|| {
        let cut = cut_of(std::env::var(CUT_LEVER).ok().as_deref());
        match cut {
            Cut::Simulation => println!(
                "relief ground: every cell cut as the simulation cuts it ({CUT_LEVER}=simulation, the look before 2026-11-23)"
            ),
            Cut::Contour => println!(
                "relief ground: every cell cut along the contour where the other diagonal's corners are more than {} m nearer in height ({CUT_LEVER}=contour)",
                CONTOUR_MARGIN / 100.0
            ),
            Cut::Cliffs => {}
        }
        cut
    })
}

/// [`cell_indices`] by `cut`, for a tile whose vertices are `spacing` apart.
#[must_use]
pub fn cell_indices_cut(
    heights: &[f32],
    base: u32,
    edges: [u8; 4],
    cut: Cut,
    spacing: f32,
) -> (Vec<u32>, usize) {
    let (indices, raised, _) = cut_cells(heights, base, edges, cut, spacing);
    (indices, raised)
}

/// [`cell_indices_cut`], and its census: the raised cells, those turned,
/// and those turned that have a triangle under 40 degrees in the
/// simulation's own cut.
fn cut_cells(
    heights: &[f32],
    base: u32,
    edges: [u8; 4],
    cut: Cut,
    spacing: f32,
) -> (Vec<u32>, usize, [u64; 3]) {
    let mut census = [0u64; 3];
    let run = spacing * spacing;
    let cliff = CLIFF_CELL_DEGREES.to_radians().tan().powi(2);
    let walkable = CENSUS_WALKABLE_DEGREES.to_radians().tan().powi(2);
    let side = TERRAIN_SIDE;
    let last = side - 1;
    let at = |i: usize, j: usize| {
        let (mut i, mut j) = (i, j);
        if i == 0 && edges[0] > 0 {
            j = snapped(j, edges[0]);
        } else if i == last && edges[1] > 0 {
            j = snapped(j, edges[1]);
        }
        if j == 0 && edges[2] > 0 {
            i = snapped(i, edges[2]);
        } else if j == last && edges[3] > 0 {
            i = snapped(i, edges[3]);
        }
        base + (j * side + i) as u32
    };
    let h = |i: usize, j: usize| heights[j * side + i];
    let mut raised = Vec::with_capacity(MOST_INDICES);
    let mut flat = Vec::new();
    for j in 0..CELLS {
        for i in 0..CELLS {
            let is_flat = h(i, j) == 0.0
                && h(i + 1, j) == 0.0
                && h(i, j + 1) == 0.0
                && h(i + 1, j + 1) == 0.0;
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
            let out = if is_flat { &mut flat } else { &mut raised };
            let stitched = (i == 0 && edges[0] > 0)
                || (i + 1 == last && edges[1] > 0)
                || (j == 0 && edges[2] > 0)
                || (j + 1 == last && edges[3] > 0);
            let (ha, hb, hc, hd) = (h(i, j), h(i + 1, j), h(i, j + 1), h(i + 1, j + 1));
            // The gentler of the simulation's two triangles, as its
            // slope's tangent squared.
            let gentler = ((hb - ha).powi(2) + (hc - ha).powi(2))
                .min((hd - hc).powi(2) + (hd - hb).powi(2))
                / run;
            let nearer = (hb - hc).abs() - (ha - hd).abs() > CONTOUR_MARGIN;
            let along_contour = !stitched
                && nearer
                && match cut {
                    Cut::Simulation => false,
                    Cut::Contour => true,
                    Cut::Cliffs => gentler > cliff,
                };
            if !is_flat {
                census[0] += 1;
                census[1] += u64::from(along_contour);
                census[2] += u64::from(along_contour && gentler < walkable);
            }
            let triangles = if along_contour {
                [[a, c, d], [a, d, b]]
            } else {
                [[a, c, b], [b, c, d]]
            };
            for [p, q, r] in triangles {
                if p != q && q != r && r != p {
                    out.extend([p, q, r]);
                }
            }
        }
    }
    let count = raised.len();
    raised.extend(flat);
    (raised, count, census)
}

/// **`MERCS_RELIEF_MESH=indexed`** (ADR 0224): the ground's tiles drawn from
/// a grid they share. The ground's own path draws a tile as its index
/// list's corners, unindexed: 1,536 corners for [`VERTICES`] (289), each
/// reading its triangle's three corners from storage to know the triangle's
/// plane. On sig2scn1 that is 440,000 corners a frame in the view and
/// 317,000 in the cascades. Indexed, a vertex is run once and shared, one
/// index list ([`grid_indices`]) serves every tile, the triangle's plane is
/// the fragment's (`terrain_grid.wgsl`), and the casters run a vertex stage
/// that places a vertex and no more.
///
/// **A tile with a turned cell keeps the ground's own path** ([`Cut`], a
/// cliff's cells): a list every tile shares cannot turn one tile's cell.
/// A call's tiles are then two draws, the grid's and the rest.
///
/// **On by default** (the owner's word, 2026-12-03: wherever the indexed
/// world is). `own` (or `off`, `0`): every tile by the ground's own path,
/// its module the text it was.
pub const MESH_LEVER: &str = "MERCS_RELIEF_MESH";

/// Whether a [`MESH_LEVER`] word leaves the grid on: all but `own`, `off`
/// or `0`.
#[must_use]
pub fn mesh_from(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("own" | "off" | "0")
    )
}

#[cfg(test)]
thread_local! {
    /// A test's own choice of [`MESH_LEVER`], this thread's.
    static MESH_FORCED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// [`mesh_from`] the environment's word.
fn mesh_on() -> bool {
    #[cfg(test)]
    if let Some(forced) = MESH_FORCED.with(std::cell::Cell::get) {
        return forced;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| mesh_from(std::env::var(MESH_LEVER).ok().as_deref()))
}

/// The grid's section of the ground's shader ([`grid_source`]).
pub const GRID_SECTION: &str = include_str!("terrain_grid.wgsl");

/// **The index list every grid tile draws by**: each cell's two triangles
/// as the simulation cuts it, `a c b` and `b c d`, by the vertex's place in
/// its tile (`j × side + i`). [`cell_indices`] for a tile with no stitched
/// edge and no flat cell, less its base.
#[must_use]
pub fn grid_indices() -> Vec<u16> {
    let side = TERRAIN_SIDE as u16;
    let mut indices = Vec::with_capacity(MOST_INDICES);
    for j in 0..CELLS as u16 {
        for i in 0..CELLS as u16 {
            let (a, b, c, d) = (
                j * side + i,
                j * side + i + 1,
                (j + 1) * side + i,
                (j + 1) * side + i + 1,
            );
            indices.extend([a, c, b, b, c, d]);
        }
    }
    indices
}

/// **A grid tile's edges as its draw's record holds them**: four bits an
/// edge, in [`TerrainTile::edges`]' order.
#[must_use]
pub fn grid_edges(edges: [u8; 4]) -> f32 {
    let most = CELLS.trailing_zeros() as u8;
    let word = edges
        .iter()
        .enumerate()
        .map(|(k, e)| u32::from((*e).min(most)) << (4 * k))
        .sum::<u32>();
    word as f32
}

/// **The grid's module**: `ground`, the ground's text as its own module is
/// handed it, with its fragment entry made a function the grid's entry
/// calls, and [`GRID_SECTION`] after it. `None` where the text has no such
/// entry.
#[must_use]
pub fn grid_source(ground: &str) -> Option<String> {
    const EARLY: &str = "@early_depth_test(greater_equal) ";
    const ENTRY: &str = "fn fs_main(in: Varyings) -> Output {";
    let early = ground.contains(&format!("{EARLY}{ENTRY}"));
    let own = if early {
        format!("@fragment\n{EARLY}{ENTRY}")
    } else {
        format!("@fragment\n{ENTRY}")
    };
    if ground.matches(&own).count() != 1 {
        return None;
    }
    let mut out = ground.replacen(&own, "fn ground_fragment(in: Varyings) -> Output {", 1);
    out.push_str(
        &GRID_SECTION
            .replace("{{GRID_LEVELS}}", &CELLS.trailing_zeros().to_string())
            .replace("{{GRID_EARLY}}", if early { EARLY } else { "" }),
    );
    Some(out)
}

/// The shader with its depth step filled.
#[must_use]
pub fn shader_source() -> String {
    SHADER_TEMPLATE.replace("{{DEVICE_DEPTH_STEP}}", &format!("{DEVICE_DEPTH_STEP:e}"))
}

/// Keep or drop the template's `//[[materials]]` blocks, each closed by
/// `//[[done]]`.
fn materials_blocks(template: &str, keep: bool) -> String {
    let mut out = String::with_capacity(template.len());
    let mut keeping = true;
    for line in template.lines() {
        match line.trim() {
            "//[[materials]]" => keeping = keep,
            "//[[done]]" => keeping = true,
            _ if keeping => {
                out.push_str(line);
                out.push('\n');
            }
            _ => {}
        }
    }
    out
}

/// **`MERCS_SLOPE_LEAN_GROUND=on|off|biplanar`** (ADR 0225): whether the
/// relief ground's steep rock is read as `MERCS_SLOPE_LEAN` says, with the
/// world's faces'. On by default, and **off by default on Android**: on the
/// owner's phone the ground read lean made bet1scn1's frame about 1.2 ms
/// longer (GPU busy 12.9 to 14.2 ms in the quiet seconds, 17.8 to 18.8
/// under fire, two runs of each), where the GTX 960's ground row was 0.3 to
/// 0.8 ms shorter and the desktop's 0.04 to 0.14. **Why** (2026-12-03, three
/// runs of each on bet1): the branches themselves; kept but all but never
/// skipping (`MERCS_SLOPE_LEAN=0.000001`) they cost 0.8 ms quiet and 1.0
/// under fire, and the skipping bought back 0.2 to 0.3 (the ground's rock
/// is on slopes leaning two ways, where few pixels drop an axis).
/// `biplanar` reads the ground's rock from two projections with no branch
/// ([`super::world::slope_surface_biplanar`]): six samples for nine, a
/// look change. `off` (or `0`) reads the ground's rock whole; any other
/// word reads it lean wherever the world's is.
pub const LEAN_GROUND_LEVER: &str = "MERCS_SLOPE_LEAN_GROUND";

/// Whether a [`LEAN_GROUND_LEVER`] word lets the ground's rock follow the
/// world's: all but `off` or `0`, and with no word all but Android.
#[must_use]
pub fn lean_ground_from(word: Option<&str>) -> bool {
    match word {
        Some(word) => !matches!(word.trim().to_ascii_lowercase().as_str(), "off" | "0"),
        None => !super::ANDROID,
    }
}

/// Whether a [`LEAN_GROUND_LEVER`] word asks the rock from two projections
/// (`biplanar`); no word does.
#[must_use]
pub fn biplanar_ground_from(word: Option<&str>) -> bool {
    word.is_some_and(|word| word.trim().eq_ignore_ascii_case("biplanar"))
}

/// **The ground's shader for an image look** (G4): `variant` is the
/// image filter's (`nearest`, `linear`) or `enhanced`, as the world's
/// shader takes it (`image_look::Look::world_shader`); `materials` keeps
/// the images' material groups, which only the `enhanced` variant reads.
/// `MERCS_ROCK_PROBE` ([`super::world::rock_probed`]) acts here.
#[must_use]
pub fn ground_source(variant: &str, materials: bool, mips: bool, linear_light: bool) -> String {
    let source = ground_source_with(
        variant,
        materials,
        mips,
        linear_light,
        FoliageRock::of(std::env::var(FOLIAGE_ROCK_LEVER).ok().as_deref()),
    );
    super::world::patch_formed(
        super::world::rock_formed(super::world::rock_probed(source, true), true),
        true,
    )
}

/// [`ground_source`] with the foliage's ground layer held off the rock as
/// `off_rock` says, where the materials are drawn (the rock is theirs).
#[must_use]
pub fn ground_source_with(
    variant: &str,
    materials: bool,
    mips: bool,
    linear_light: bool,
    off_rock: FoliageRock,
) -> String {
    let full = mercs_render::device::DeviceVertex::FULL;
    let off_rock = if materials && variant == "enhanced" {
        off_rock
    } else {
        FoliageRock::Off
    };
    let source = materials_blocks(
        &super::select_variant(GROUND_TEMPLATE, variant),
        materials && variant == "enhanced",
    )
    .replace("{{CLIFF_ROCK_FN}}", off_rock.function())
    .replace("{{FOLIAGE_OFF_ROCK}}", off_rock.factor())
    .replace("{{FOLIAGE_BARE_ROCK}}", off_rock.bare("colour").0)
    .replace("{{FOLIAGE_BARE_ROCK_COLOUR}}", &off_rock.bare("colour").1)
    .replace("{{FOLIAGE_BARE_ROCK_ALBEDO}}", &off_rock.bare("albedo").1)
    .replace("{{DEVICE_DEPTH_STEP}}", &format!("{DEVICE_DEPTH_STEP:e}"))
    .replace(
        "{{MODULATION_SHIFT}}",
        &format!("{}u", full.trailing_zeros()),
    )
    .replace("{{SLOPE_MATERIALS}}", include_str!("slope_materials.wgsl"))
    // ADR 0125: the craters pressed into the ground.
    .replace("{{CRATERS}}", &super::craters::shader_block())
    // ADR 0147: how far the craters may move a fragment within its
    // tile's lights.
    .replace("{{LIGHT_CULL_ALONG}}", &format!("{LIGHT_CULL_ALONG:?}"))
    .replace(
        "{{CRATER_BAKE_WINDOW}}",
        &format!("{:?}", super::crater_bake::WINDOW as f32),
    )
    .replace(
        "{{CRATER_BAKE_SIDE}}",
        &format!("{:?}", super::crater_bake::SIDE as f32),
    )
    // ADR 0209: the foliage's window (the cover field's wrap).
    .replace(
        "{{PLANT_SHADE_WINDOW}}",
        &format!("{:?}", mercs_render::device::PLANT_SHADE_WINDOW as f32),
    )
    // ADR 0209 section 1: the foliage's ground layer, compiled out when off.
    .replace("{{FOLIAGE_GROUND}}", &foliage_ground_constants()[0])
    .replace("{{FOLIAGE_EARTH}}", &foliage_ground_constants()[1])
    .replace("{{FOLIAGE_UNDER}}", &foliage_ground_constants()[2])
    .replace("{{FOLIAGE_CANOPY}}", &foliage_ground_constants()[3])
    .replace("{{FOLIAGE_FAR}}", &foliage_ground_constants()[4])
    .replace(
        "{{FOLIAGE_GAIN}}",
        &format!("{:?}", mercs_dressing::foliage::GAIN as f32),
    )
    .replace("{{FOLIAGE_SPAN}}", &foliage_moisture_constants()[0])
    .replace("{{FOLIAGE_DRY}}", &foliage_moisture_constants()[1])
    .replace("{{FOLIAGE_WAVES}}", &foliage_moisture_constants()[2])
    .replace(
        "{{FOLIAGE_MOISTURE_EDGE}}",
        &foliage_moisture_constants()[3],
    )
    // ADR 0209 sections 10 to 12: how far from the eye the wear is read.
    .replace(
        "{{FOLIAGE_WEAR_REACH}}",
        &format!("{:?}", mercs_dressing::wear::REACH as f32),
    )
    // M8: the relief ground's material by height, shape and patch.
    .replace("{{TERRAIN_VARIETY}}", &super::variety_path::shader_block())
    // The ground's noise baked (item 17, `ground_noise.rs`).
    .replace("{{GROUND_NOISE}}", &super::ground_noise::shader_constants())
    .replace("{{MIPS}}", if mips { "true" } else { "false" })
    .replace(
        "{{LINEAR_LIGHT}}",
        if linear_light { "true" } else { "false" },
    )
    .replace(
        "{{SHADING_DEBUG}}",
        &format!("{}u", super::image_look::shading_debug()),
    ) + &shadow_map::receiving_at(variant == "enhanced", "frame.shadow");
    // ADR 0225: the steep rock read only where it is seen, as the world's
    // shader reads it (`MERCS_SLOPE_LEAN`), where [`LEAN_GROUND_LEVER`]
    // lets the ground follow. The ground's rock and its riverbeds' stone
    // are the one function. `biplanar` reads it from two projections.
    if !(materials && variant == "enhanced") {
        return source;
    }
    let word = std::env::var(LEAN_GROUND_LEVER).ok();
    let (text, said) = if biplanar_ground_from(word.as_deref())
        && let Some(two) = super::world::slope_surface_biplanar(&source)
    {
        (two, "from two projections, no branch")
    } else if lean_ground_from(word.as_deref())
        && let Some(lean) = super::world::slope_lean()
            .and_then(|least| super::world::slope_surface_lean(&source, least))
    {
        (lean, "lean")
    } else {
        return source;
    };
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!("ground shader: the steep rock read {said} ({LEAN_GROUND_LEVER})");
    }
    text
}

/// **A terrain shader's depth declared conservative** where the device can
/// say so (`SHADER_EARLY_DEPTH_TEST`, native only): its fragments write
/// their depth, which would otherwise keep the device from testing it
/// before shading, but only ever push it back (the offset's steps are
/// never below zero), so `greater_equal` is true and a fragment behind
/// what is drawn is dropped unshaded. The depth written is the same.
/// Without the feature the source is as it was.
fn conservative(device: &wgpu::Device, source: String) -> String {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !device
        .features()
        .contains(wgpu::Features::SHADER_EARLY_DEPTH_TEST)
    {
        if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            println!(
                "terrain: the ground's depth is tested after shading (no early depth test on this device)"
            );
        }
        return source;
    }
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!(
            "terrain: the ground's depth is tested before shading where it can be (early depth test, greater or equal)"
        );
    }
    debug_assert_eq!(source.matches("fn fs_main(").count(), 1);
    source.replacen(
        "fn fs_main(",
        "@early_depth_test(greater_equal) fn fs_main(",
        1,
    )
}

/// **How the ground's depth offset is drawn** (the Mac's frame cost,
/// 2026-10-27). `Shader`: the fragment writes it, as the world's `fs_offset`
/// does, and [`conservative`] lets the device test it before shading. A
/// device without `SHADER_EARLY_DEPTH_TEST` (wgpu's Metal) then shades every
/// ground fragment, hidden or not: 17 ms of a 56 ms frame on the owner's
/// M2. `Bias`: the offset's constant part at the vertex (`vs_offset`), its
/// slope part the pipeline's slope-scaled bias, and no depth written, so
/// any device drops hidden ground unshaded. The default is `Shader` where
/// the device has the early test and `Bias` elsewhere;
/// `MERCS_GROUND_DEPTH=shader|bias` chooses. `none` drops the offset
/// altogether, which changes the picture where the floor ties a road: a
/// control for comparing the other two, and the Mac's measurement of the
/// offset's cost. Not a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroundDepth {
    Shader,
    Bias,
    None,
}

const GROUND_DEPTH_LEVER: &str = "MERCS_GROUND_DEPTH";

fn ground_depth(device: &wgpu::Device) -> GroundDepth {
    match std::env::var(GROUND_DEPTH_LEVER)
        .ok()
        .as_deref()
        .map(str::trim)
    {
        Some("shader") => GroundDepth::Shader,
        Some("bias") => GroundDepth::Bias,
        Some("none") => GroundDepth::None,
        // The offset at the vertex for the early reject (ADR 0264).
        _ if early_reject_on() => GroundDepth::Bias,
        _ if device
            .features()
            .contains(wgpu::Features::SHADER_EARLY_DEPTH_TEST) =>
        {
            GroundDepth::Shader
        }
        _ => GroundDepth::Bias,
    }
}

/// **The ground's early reject** (ADR 0264, the owner's word on checklist 8;
/// the default, `MERCS_GROUND_EARLY_REJECT=off` the lever back): the
/// ground's hidden fragments dropped before they are shaded.
/// In a city the relief lies in the plane of the paving, whose depth is
/// drawn first, and loses to it by the floor's offset; but the device
/// (NVIDIA under Vulkan, the 3090 and the GTX 960 alike) tests a ground
/// fragment's depth only after shading it while the fragment either
/// discards (the floor's square) or writes its depth (the offset), so
/// bet1scn1 from its street shaded 313,000 ground fragments a frame for
/// 2,500 that passed. On: the offset at the vertex and the pipeline's slope
/// bias ([`GroundDepth::Bias`], unless `MERCS_GROUND_DEPTH` names another),
/// and the grid's tiles that lie wholly inside the floor's square
/// ([`inside_square`]) drawn first by a pipeline whose fragment has no
/// discard, which no fragment of theirs could take; the tiles at the
/// square's edge, and those with a turned cell, as before. Off (`off`
/// alone) the shaders and pipelines are the flown build's of 2026-12-09
/// (`wr9-1-ad7c5a1b`), and so are its frames.
pub const EARLY_REJECT_LEVER: &str = "MERCS_GROUND_EARLY_REJECT";

/// Whether an [`EARLY_REJECT_LEVER`] word leaves it on: every word but
/// `off`, and none.
#[must_use]
pub fn early_reject_from(word: Option<&str>) -> bool {
    !word.is_some_and(|w| w.trim().eq_ignore_ascii_case("off"))
}

fn early_reject_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = early_reject_from(std::env::var(EARLY_REJECT_LEVER).ok().as_deref());
        if on {
            println!(
                "terrain: the ground's hidden fragments dropped before shading: its offset at the vertex, and its tiles inside the floor's square drawn with no discard (ADR 0264; {EARLY_REJECT_LEVER}=off for before)"
            );
        } else {
            println!(
                "terrain: the ground's early reject off ({EARLY_REJECT_LEVER}=off): its depth and its discard as before ADR 0264"
            );
        }
        on
    })
}

/// The floor square's discard as the ground's fragment holds it.
const SQUARE_DISCARD: &str =
    "    if max(off.x, off.y) > frame.floor_light.w {\n        discard;\n    }\n";

/// **The ground's text without the floor square's discard**
/// ([`EARLY_REJECT_LEVER`]), for the tiles wholly inside the square; `None`
/// where the text does not hold it exactly once.
#[must_use]
pub fn without_square_discard(source: &str) -> Option<String> {
    (source.matches(SQUARE_DISCARD).count() == 1).then(|| source.replacen(SQUARE_DISCARD, "", 1))
}

/// **Whether a tile lies wholly inside the floor's square**, by a margin
/// (a metre and a thousandth of the half side), as the fragment measures
/// it: its corners from the anchor, less the eye and the square's centre
/// from the eye (`TerrainGround::centre`), within the half side along `x`
/// and `z`. No fragment of such a tile is discarded.
#[must_use]
pub fn inside_square(
    origin: [f32; 3],
    spacing: f32,
    eye: [f32; 3],
    centre: [f32; 2],
    half_extent: f32,
) -> bool {
    let reach = CELLS as f32 * spacing;
    let limit = half_extent - (1.0 + half_extent * 1.0e-3);
    [
        (origin[0], eye[0], centre[0]),
        (origin[2], eye[2], centre[1]),
    ]
    .into_iter()
    .all(|(o, e, c)| {
        let low = o - e - c;
        low >= -limit && low + reach <= limit
    })
}

/// **The ground's shader with its depth left to the pipeline**
/// ([`GroundDepth::Bias`]): the fragment's depth output and its write gone.
fn depth_by_bias(source: String) -> String {
    let dropped = |line: &str| {
        let line = line.trim();
        line == "@builtin(frag_depth) depth: f32," || line.starts_with("out.depth = clamp(")
    };
    debug_assert_eq!(source.lines().filter(|l| dropped(l)).count(), 2);
    source
        .lines()
        .filter(|line| !dropped(line))
        .flat_map(|line| [line, "\n"])
        .collect()
}

/// **The slope part of the floor's offset** under [`GroundDepth::Bias`]:
/// one step of the window depth's largest gradient, as the shader's
/// `max(|dpdx|, |dpdy|)`. The ground's steps are the floor's, always one
/// (`mercs_app::ground`).
const GROUND_SLOPE_BIAS: wgpu::DepthBiasState = wgpu::DepthBiasState {
    constant: 0,
    slope_scale: 1.0,
    clamp: 0.0,
};

/// **The ground's pipeline** (G4), made on the first ground drawn, and made
/// again when the world's material slots it binds change (a new mission's
/// world): the slots' layout it was made with, if any.
struct GroundPipeline {
    pipeline: wgpu::RenderPipeline,
    materials: Option<wgpu::BindGroupLayout>,
    /// **The modern shadows' caster** (N18): the ground's depth alone into
    /// a cascade, under the Enhanced variant with the map drawn.
    caster: Option<wgpu::RenderPipeline>,
    /// **The tiles drawn from the grid they share** ([`MESH_LEVER`]).
    grid: Option<Grid>,
}

/// The grid's pipeline, its caster, and the index list every grid tile
/// draws by ([`grid_indices`]).
struct Grid {
    pipeline: wgpu::RenderPipeline,
    /// **The tiles inside the floor's square** ([`EARLY_REJECT_LEVER`]):
    /// the grid's pipeline with no discard; `None` with the lever off.
    inside: Option<wgpu::RenderPipeline>,
    caster: Option<wgpu::RenderPipeline>,
    indices: wgpu::Buffer,
}

/// What a recorded ground call binds besides the tiles: the floor's image,
/// and the steep material's image.
#[derive(Clone, Copy)]
pub(super) struct GroundBinds {
    image: Option<u32>,
    steep: Option<u32>,
}

/// What a slot holds: a tile's key and its stitched edges.
type SlotKey = (u64, [u8; 4]);

/// One slot of the store: the key it holds, its raised and flat index
/// counts, and when it was last drawn.
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    key: Option<SlotKey>,
    raised: u32,
    flat: u32,
    last: u64,
    /// Its heights' lowest and highest (ADR 0147: its lights' box).
    heights: (f32, f32),
    /// How many of its cells are cut along their other diagonal ([`Cut`]):
    /// with none, the grid every tile shares draws it ([`MESH_LEVER`]).
    turned: u32,
}

/// What the device holds.
pub(super) struct Terrain {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    /// The group the ground's caster is drawn with (N18): the shadow map's
    /// stand-in bound, as the map's own pass may not bind it.
    caster_group: wgpu::BindGroup,
    frames: wgpu::Buffer,
    draws: wgpu::Buffer,
    heights: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// The ground's slope at each vertex, `[dh/dx, dh/dz]`, and the cliffs'
    /// alone after it, `[dc/dx, dc/dz]` (R9), by slot (G4): 16 bytes a vertex.
    slopes: wgpu::Buffer,
    /// **The craters' words** (ADR 0125, [`super::craters`]), and the
    /// words last written to them.
    craters: wgpu::Buffer,
    craters_held: std::sync::Arc<Vec<u32>>,
    /// The craters' words last packed, and from what (ADR 0200's "Cost").
    packed: Option<Packed>,
    /// The soles' masks' words last written past the craters' (ADR 0200).
    masks_held: Vec<u32>,
    /// **The craters' field baked about the eye** (ADR 0125's "Cost",
    /// [`super::crater_bake`]), which the ground's group samples, and
    /// whether it is chosen (`MERCS_CRATERS_BAKE`).
    bake: super::crater_bake::Bake,
    bake_on: bool,
    /// **The foliage's window on the ground** (ADR 0209: the cover field
    /// and its wear), which the ground's group samples.
    plants: PlantTexture,
    /// The ground's pipeline (G4), and whether the device refused it.
    ground: Option<GroundPipeline>,
    ground_refused: bool,
    slots: Vec<Slot>,
    by_key: HashMap<SlotKey, usize>,
    /// The slot last taken up with each tile's heights, whatever its edges.
    by_tile: HashMap<u64, usize>,
    /// Per slot, whether a draw of the pass not yet submitted names it.
    named: Vec<bool>,
    /// Counts draws, for the least recently drawn slot.
    clock: u64,
    /// How many tiles have been taken up, for the log.
    pub uploads: u64,
    /// How many held tiles had only their cells stitched again.
    pub restitched: u64,
    /// The modern shadows' map the group binds for the ground (N18).
    shadow: shadow_map::Binding,
}

/// What the device keeps for the terrain: the store, made on the first
/// draw; whether the device refused its pipeline, which it then does not
/// try again; and whether a pass that named every slot was reported.
#[derive(Default)]
pub(super) struct Held {
    store: Option<Terrain>,
    refused: bool,
    full_reported: bool,
    /// **The soles' masks** (ADR 0200) as last handed, and their words
    /// ([`super::craters::mask_words`]), which the craters' buffer takes
    /// from [`super::craters::MASKS`].
    soles: Vec<mercs_render::device::SoleMask>,
    masks: Vec<u32>,
    /// Whether the ground takes the foliage's layer (ADR 0209 section 1),
    /// and the window's blocks handed before the store was made.
    foliage_ground: bool,
    plant_blocks: Vec<([u32; 2], Vec<u8>)>,
    /// **The window again, for the remade sheets** (ADR 0211,
    /// `MERCS_SHEET_COVER`): a second texture of the same blocks, which the
    /// world's group binds. Made when a world whose sheets take the cover
    /// is uploaded ([`Self::sheet_cover`]), and let go when one that takes
    /// none is ([`Self::no_sheet_cover`]); `None`, and nothing made, until
    /// then and with the lever off.
    sheet_cover: Option<PlantTexture>,
}

impl Held {
    /// Whether the ground of the frames now drawn takes the foliage's
    /// layer (ADR 0209 section 1).
    pub(super) fn foliage_ground(&self) -> bool {
        self.foliage_ground
    }

    /// The sheets' copy of the foliage's window, made on first asking: its
    /// view and its sampler, for the world's group.
    pub(super) fn sheet_cover(
        &mut self,
        device: &wgpu::Device,
    ) -> (wgpu::TextureView, wgpu::Sampler) {
        let held = self
            .sheet_cover
            .get_or_insert_with(|| PlantTexture::new(device));
        (held.view.clone(), held.sampler.clone())
    }

    /// The world uploaded takes no cover: the sheets' copy is let go, so a
    /// mission without a covered sheet holds no second window.
    pub(super) fn no_sheet_cover(&mut self) {
        self.sheet_cover = None;
    }

    /// **The soles' masks' words** as last handed (ADR 0200), which the
    /// world's craters' buffer takes too where the remade sheets draw the
    /// prints (`footprints::SHEETS_LEVER`).
    pub(super) fn sole_mask_words(&self) -> &[u32] {
        &self.masks
    }
}

/// **The foliage's window's texture** (ADR 0209): four bytes a texel
/// (the cover field, how bare, how charred, a spare), with its mip levels,
/// and its trilinear sampler, which wraps as the torus does.
struct PlantTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
}

impl PlantTexture {
    fn new(device: &wgpu::Device) -> Self {
        use mercs_render::device::{PLANT_SHADE_LEVELS as LEVELS, PLANT_SHADE_SIDE as SIDE};
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("plant shade"),
            size: wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("plant shade"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        Self {
            texture,
            view,
            sampler,
        }
    }

    /// A block's levels (laid end to end) into the texture at its corner.
    fn write(&self, queue: &wgpu::Queue, at: [u32; 2], levels: &[u8]) {
        use mercs_render::device::{
            PLANT_SHADE_BLOCK as CELL_TEXELS, PLANT_SHADE_LEVELS as LEVELS,
            plant_shade_level_offset as level_offset,
        };
        for l in 0..LEVELS {
            let side = CELL_TEXELS >> l;
            let from = level_offset(l);
            let bytes = 4 * (side * side) as usize;
            let Some(texels) = levels.get(from..from + bytes) else {
                return;
            };
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: l,
                    origin: wgpu::Origin3d {
                        x: at[0] >> l,
                        y: at[1] >> l,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                texels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * side),
                    rows_per_image: Some(side),
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}

/// What a pass accumulates for the terrain between its first submission
/// and the boundary: the frames' blocks and the draws' records.
#[derive(Default)]
pub(super) struct Pending {
    frames: Vec<u8>,
    draws: Vec<u8>,
    /// **The craters' words for the pass** (ADR 0125), packed about the
    /// first call's eye that has any, and the grid's origin in world `x`
    /// and `z`.
    craters: std::sync::Arc<Vec<u32>>,
    crater_origin: Option<[f64; 2]>,
}

/// **The craters' words last packed** (ADR 0200's "Cost"), the list and
/// the grid's origin they were packed from: a pass whose list and origin
/// are those takes the words as they are.
pub(super) struct Packed {
    origin: [f64; 2],
    list: Vec<mercs_render::device::TerrainCrater>,
    words: std::sync::Arc<Vec<u32>>,
}

/// One recorded call, replayed in the world's render pass: its frame block
/// and its pieces (a range of the index buffer and the draw record it is
/// placed by).
pub(super) struct Recorded {
    frame: u32,
    pieces: Vec<(Range<u32>, u32)>,
    /// A ground call's binds (G4), drawn by the ground's pipeline; `None`
    /// for the debug view's plain colours.
    ground: Option<GroundBinds>,
    /// **The call's tiles drawn from the grid** ([`MESH_LEVER`]): their
    /// draw records, consecutive; empty with the lever off, and for the
    /// tiles in `pieces`, which keep the ground's own path.
    grid: Range<u32>,
    /// **How many of `grid`'s first tiles lie wholly inside the floor's
    /// square** ([`EARLY_REJECT_LEVER`]), drawn by the grid's pipeline with
    /// no discard; none with the lever off.
    grid_inside: u32,
}

impl Recorded {
    /// The triangles a ground call's caster runs its vertex stage for (N18):
    /// the longest list for every tile, a corner past its own tile's list
    /// drawing nothing; and the grid's for each of its tiles.
    pub(super) fn caster_triangles(&self) -> u64 {
        let own = match (self.ground, self.pieces.first(), self.pieces.last()) {
            (Some(_), Some((range, first)), Some((_, last))) => {
                u64::from(range.end - range.start) / 3 * u64::from(last - first + 1)
            }
            _ => 0,
        };
        own + (MOST_INDICES / 3) as u64 * u64::from(self.grid.end - self.grid.start)
    }
}

impl Terrain {
    fn buffer(
        device: &wgpu::Device,
        label: &str,
        size: u64,
        usage: wgpu::BufferUsages,
    ) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn bind(&mut self, device: &wgpu::Device) {
        let buffers = [
            &self.frames,
            &self.draws,
            &self.heights,
            &self.indices,
            &self.slopes,
            &self.craters,
        ];
        let (bake, plants) = (&self.bake, &self.plants);
        let group = Self::group_of(
            device,
            &self.layout,
            buffers,
            bake,
            plants,
            self.shadow.entries(),
        );
        let caster = Self::group_of(
            device,
            &self.layout,
            buffers,
            bake,
            plants,
            self.shadow.caster_entries(),
        );
        self.group = group;
        self.caster_group = caster;
    }

    /// The group over the frames, the draws, the heights, the index lists
    /// (as storage, which the ground's pipeline reads its triangles from)
    /// and the slopes, the craters' words (ADR 0125), and the shadow map's
    /// two entries (N18).
    fn group_of(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        [frames, draws, heights, indices, slopes, craters]: [&wgpu::Buffer; 6],
        bake: &super::crater_bake::Bake,
        plants: &PlantTexture,
        [map, compare]: [wgpu::BindGroupEntry<'_>; 2],
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: frames,
                        offset: 0,
                        size: NonZeroU64::new(FRAME_SIZE),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: draws.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: heights.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: indices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: slopes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: craters.as_entire_binding(),
                },
                // The craters' bake (ADR 0125's "Cost"): its three targets
                // and its sampler.
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&bake.views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&bake.views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&bake.views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&bake.sampler),
                },
                // The plants' bake (ADR 0206 section 7) and its sampler.
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::TextureView(&plants.view),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::Sampler(&plants.sampler),
                },
                map,
                compare,
            ],
        })
    }

    /// The pipeline and the buffers, empty.
    fn new(device: &wgpu::Device, shadow: shadow_map::Binding) -> Self {
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let [map_entry, compare_entry] = shadow_map::layout_entries();
        let storage = |binding: u32, min: u64| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(min),
            },
            count: None,
        };
        let bake_texture = |binding: u32, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: both,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(FRAME_SIZE),
                    },
                    count: None,
                },
                storage(1, DRAW_SIZE),
                storage(2, 4),
                storage(3, 4),
                storage(4, SLOPE_BYTES),
                // The craters' words (ADR 0125), read by the fragment.
                wgpu::BindGroupLayoutEntry {
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ..storage(5, 4)
                },
                // The craters' bake (ADR 0125's "Cost"): `a` and `b`
                // filtered, `c` read by the texel.
                bake_texture(6, wgpu::TextureSampleType::Float { filterable: true }),
                bake_texture(7, wgpu::TextureSampleType::Float { filterable: true }),
                bake_texture(8, wgpu::TextureSampleType::Uint),
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // The plants' bake (ADR 0206 section 7).
                bake_texture(10, wgpu::TextureSampleType::Float { filterable: true }),
                wgpu::BindGroupLayoutEntry {
                    binding: 11,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                map_entry,
                compare_entry,
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("terrain.wgsl"),
            source: wgpu::ShaderSource::Wgsl(conservative(device, shader_source()).into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            // No cull: a tile is ground, seen from above; from below it is
            // drawn too, which a debug view wants.
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let frames = Self::buffer(
            device,
            "terrain frames",
            4 * FRAME_SLOT,
            wgpu::BufferUsages::UNIFORM,
        );
        let draws = Self::buffer(
            device,
            "terrain draws",
            1024 * DRAW_SIZE,
            wgpu::BufferUsages::STORAGE,
        );
        let heights = Self::buffer(
            device,
            "terrain heights",
            (SLOTS * VERTICES * 4) as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let indices = Self::buffer(
            device,
            "terrain indices",
            (SLOTS * MOST_INDICES * 4) as u64,
            // Indexed by the debug view's pipeline; read as storage by the
            // ground's, which finds its triangles' corners there.
            wgpu::BufferUsages::INDEX | wgpu::BufferUsages::STORAGE,
        );
        let slopes = Self::buffer(
            device,
            "terrain slopes",
            (SLOTS * VERTICES * SLOPE_BYTES as usize) as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let craters = Self::buffer(
            device,
            "terrain craters",
            (super::craters::WORDS * 4) as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let bake = super::crater_bake::Bake::new(device, &craters);
        let plants = PlantTexture::new(device);
        // A placeholder group until `bind` makes the real one.
        let buffers = [&frames, &draws, &heights, &indices, &slopes, &craters];
        let group = Self::group_of(device, &layout, buffers, &bake, &plants, shadow.entries());
        let caster_group = Self::group_of(
            device,
            &layout,
            buffers,
            &bake,
            &plants,
            shadow.caster_entries(),
        );
        Self {
            pipeline,
            layout,
            group,
            caster_group,
            frames,
            draws,
            heights,
            indices,
            slopes,
            craters,
            craters_held: std::sync::Arc::default(),
            packed: None,
            masks_held: Vec::new(),
            bake,
            bake_on: super::crater_bake::chosen(),
            plants,
            ground: None,
            ground_refused: false,
            slots: vec![Slot::default(); SLOTS],
            by_key: HashMap::new(),
            by_tile: HashMap::new(),
            named: vec![false; SLOTS],
            clock: 0,
            uploads: 0,
            restitched: 0,
            shadow,
        }
    }

    /// **The slot holding `tile`**, taking its heights up into one when it
    /// is not held: a free slot, or the one drawn least recently that the
    /// pass's draws do not name. `None` when every slot is named, or the
    /// heights are not a tile's. The slot is named from now until the pass
    /// is submitted.
    fn slot_of(&mut self, queue: &wgpu::Queue, tile: &TerrainTile<'_>) -> Option<usize> {
        self.clock += 1;
        let key = (tile.key, tile.edges);
        if let Some(&slot) = self.by_key.get(&key) {
            self.slots[slot].last = self.clock;
            self.named[slot] = true;
            return Some(slot);
        }
        if tile.heights.len() != VERTICES {
            return None;
        }
        // **The tile held with other edges** (2026-10-12): when its slot is
        // not named by the pass, its heights and slopes are already there,
        // so only its cells are stitched again. A new 16 m square restitches
        // about half the tiles it draws; each was taken up whole into a new
        // slot, 1-2 ms on the owner's recorded fight.
        if let Some(&slot) = self.by_tile.get(&tile.key)
            && !self.named[slot]
        {
            self.named[slot] = true;
            if let Some(old) = self.slots[slot].key.take() {
                self.by_key.remove(&old);
            }
            let (indices, raised, census) = cut_cells(
                tile.heights,
                (slot * VERTICES) as u32,
                tile.edges,
                cut_in_force(),
                tile.spacing,
            );
            self.put_indices(queue, slot, &indices);
            self.slots[slot] = Slot {
                key: Some(key),
                raised: raised as u32,
                flat: (indices.len() - raised) as u32,
                last: self.clock,
                heights: super::light_cull::height_span(tile.heights),
                turned: census[1] as u32,
            };
            self.by_key.insert(key, slot);
            self.restitched += 1;
            return Some(slot);
        }
        let slot = (0..SLOTS)
            .filter(|&slot| !self.named[slot])
            .min_by_key(|&slot| (self.slots[slot].key.is_some(), self.slots[slot].last))?;
        self.named[slot] = true;
        if let Some(old) = self.slots[slot].key.take() {
            self.by_key.remove(&old);
            if self.by_tile.get(&old.0) == Some(&slot) {
                self.by_tile.remove(&old.0);
            }
        }
        let base = (slot * VERTICES) as u32;
        let (indices, raised, census) =
            cut_cells(tile.heights, base, tile.edges, cut_in_force(), tile.spacing);
        for (total, count) in CUT_CENSUS.iter().zip(census) {
            total.fetch_add(count, std::sync::atomic::Ordering::Relaxed);
        }
        let bytes: Vec<u8> = tile.heights.iter().flat_map(|h| h.to_le_bytes()).collect();
        queue.write_buffer(&self.heights, (slot * VERTICES * 4) as u64, &bytes);
        // The slopes, or level ground where the tile carries none.
        let bytes: Vec<u8> = if tile.slopes.len() == VERTICES {
            tile.slopes
                .iter()
                .flatten()
                .flat_map(|s| s.to_le_bytes())
                .collect()
        } else {
            vec![0; VERTICES * SLOPE_BYTES as usize]
        };
        queue.write_buffer(
            &self.slopes,
            (slot * VERTICES * SLOPE_BYTES as usize) as u64,
            &bytes,
        );
        self.put_indices(queue, slot, &indices);
        self.slots[slot] = Slot {
            key: Some(key),
            raised: raised as u32,
            flat: (indices.len() - raised) as u32,
            last: self.clock,
            heights: super::light_cull::height_span(tile.heights),
            turned: census[1] as u32,
        };
        self.by_key.insert(key, slot);
        self.by_tile.insert(tile.key, slot);
        self.uploads += 1;
        Some(slot)
    }

    /// Slot `slot`'s index list.
    fn put_indices(&self, queue: &wgpu::Queue, slot: usize, indices: &[u32]) {
        if !indices.is_empty() {
            let bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            queue.write_buffer(&self.indices, (slot * MOST_INDICES * 4) as u64, &bytes);
        }
    }
}

/// The terms of one call as the shader's `Frame` reads them.
fn frame_floats(
    frame: &TerrainFrame<'_>,
    depth_range: (f32, f32),
    shadow: &[f32; TERMS_FLOATS],
    craters: [f32; 8],
    plants: [f32; 12],
) -> Vec<f32> {
    let world = &frame.frame;
    let lighting = &world.lighting;
    let direction = lighting.sun_direction();
    let mut floats: Vec<f32> = Vec::with_capacity((FRAME_SIZE / 4) as usize);
    floats.extend(super::remade::clip_matrix(
        world.view_projection,
        depth_range,
    ));
    floats.extend(mercs_render::scene_light::SceneLight::uniform(
        lighting.scene,
        world.eye,
    ));
    floats.extend([direction.x, direction.y, direction.z, lighting.ambient]);
    floats.extend([
        lighting.directional,
        frame.depth_offset_steps,
        if world.fog.is_some() { 1.0 } else { 0.0 },
        frame.contour.max(0.0),
    ]);
    match world.fog {
        Some(fog) => {
            floats.extend([fog.distance, fog.scale, fog.curve.index(), 0.0]);
            floats.extend(fog.colour.map(|c| f32::from(c) / 255.0));
            floats.push(0.0);
        }
        None => floats.extend([0.0; 8]),
    }
    floats.extend(frame.eye);
    floats.push(0.0);
    // **The ground's terms** (G4), after the debug view's.
    if let Some(ground) = &frame.ground {
        floats.extend(ground.texel_origin);
        floats.push(1.0 / ground.span);
        floats.push(if ground.image.is_some() { 1.0 } else { 0.0 });
        floats.extend(ground.floor_light);
        floats.push(ground.half_extent);
        floats.extend(ground.dynamic);
        // How many falloff lights follow the shadow terms.
        floats.push(if crate::light_pick::skipped("ground") {
            0.0
        } else {
            ground_lights(lighting).count() as f32
        });
        floats.extend(ground.centre);
        floats.extend(ground.steep_slopes);
        floats.extend(ground.albedo.map(f32::from));
        floats.push(if ground.steep.is_some() { 1.0 } else { 0.0 });
    }
    floats.resize(
        (FRAME_SIZE / 4) as usize
            - 28
            - TERMS_FLOATS
            - 8 * MAX_GROUND_LIGHTS
            - mercs_render::fog_layer::TERMS_FLOATS,
        0.0,
    );
    floats.extend(super::world_materials::slope_origin(world.eye));
    floats.extend(super::world_materials::blend_origin(world.eye));
    floats.extend(craters);
    floats.extend(plants);
    floats.extend(shadow);
    // The falloff lights, about the eye, the difference in `f64`.
    for light in ground_lights(lighting) {
        floats.extend([
            (f64::from(light.position.x) - f64::from(world.eye.x)) as f32,
            (f64::from(light.position.y) - f64::from(world.eye.y)) as f32,
            (f64::from(light.position.z) - f64::from(world.eye.z)) as f32,
            light.radius,
        ]);
        floats.extend(light.colour);
        floats.push(0.0);
    }
    // The mist's layer of fog (ADR 0207), the block's last row.
    floats.resize(
        (FRAME_SIZE / 4) as usize - mercs_render::fog_layer::TERMS_FLOATS,
        0.0,
    );
    floats.extend(mercs_render::raster::FogLayer::terms(
        world.fog.and_then(|fog| fog.layer),
    ));
    floats
}

/// **A ground call's foliage terms** (ADR 0209 section 1) as the shader's
/// `plant_shade`, `plant_keep` and `plant_near` read them: the eye's world
/// `x` and `z` modulo the window (its texel there), the same modulo the
/// moisture's wrap (`frame.plant_keep.xy`), and 1 in the last where the
/// map takes the layer. All zero for a call that is not the Enhanced
/// ground's, or a map without the layer. The floats between were the
/// carpet's bake's (ADR 0206 section 7) and are spare.
fn plant_terms(frame: &TerrainFrame<'_>, foliage: bool) -> [f32; 12] {
    let mut terms = [0.0; 12];
    if frame.ground.is_none() || !foliage {
        return terms;
    }
    let eye = frame.frame.eye;
    let within = |v: f32, wrap: f64| f64::from(v).rem_euclid(wrap) as f32;
    let window = mercs_render::device::PLANT_SHADE_WINDOW;
    let wrap = mercs_dressing::foliage::MOISTURE_WRAP;
    terms[0] = within(eye.x, window);
    terms[1] = within(eye.z, window);
    terms[4] = within(eye.x, wrap);
    terms[5] = within(eye.z, wrap);
    terms[11] = 1.0;
    terms
}

// The foliage's field wraps where the bake's window does, and its table
// is the window's texels: the ground reads the one in the other's place.
const _: () = assert!(mercs_dressing::foliage::WRAP == mercs_render::device::PLANT_SHADE_WINDOW);
const _: () =
    assert!(mercs_dressing::foliage::SIDE == mercs_render::device::PLANT_SHADE_SIDE as usize);

/// The moisture's constants as the ground's shader reads them (ADR 0209
/// section 8): how far the cover's beginning moves, the dry parts' far
/// cover, the four sines as one expression over `q` (the fragment's place
/// modulo the wrap), and the sum the moisture is dry under and lush over.
fn foliage_moisture_constants() -> [String; 4] {
    use mercs_dressing::foliage::{MOISTURE_EDGE, MOISTURE_WAVES, MOISTURE_WRAP};
    let look = mercs_dressing::foliage::ground_look();
    let k = (std::f64::consts::TAU / MOISTURE_WRAP) as f32;
    let waves = MOISTURE_WAVES
        .iter()
        .map(|&(i, j, phase)| {
            format!(
                "sin({k:?} * ({:?} * q.x + {:?} * q.y) + {:?})",
                i as f32, j as f32, phase as f32
            )
        })
        .collect::<Vec<_>>()
        .join(" + ");
    [
        format!("{:?}", look.span),
        format!("{:?}, {:?}, {:?}", look.dry[0], look.dry[1], look.dry[2]),
        waves,
        format!("{:?}", MOISTURE_EDGE as f32),
    ]
}

/// **The foliage's ground layer as another shader reads it** (ADR 0211,
/// [`super::sheet_surface`]): the ground template's own lines (its
/// constants, the moisture, the cover field's read and the ground's colour
/// under it), filled as [`ground_source`] fills them, so a remade sheet
/// reads the layer by the text the relief ground does.
#[must_use]
pub fn foliage_layer_block() -> String {
    const FROM: &str = "// **The foliage's ground layer** (ADR 0209 section 1): compiled in only";
    const TO: &str = "// How far inside the window's edge a fragment must be to read it";
    let from = GROUND_TEMPLATE.find(FROM).expect("the layer's first line");
    let to = GROUND_TEMPLATE.find(TO).expect("the line after the layer");
    GROUND_TEMPLATE[from..to]
        .replace("{{FOLIAGE_GROUND}}", &foliage_ground_constants()[0])
        .replace("{{FOLIAGE_EARTH}}", &foliage_ground_constants()[1])
        .replace("{{FOLIAGE_UNDER}}", &foliage_ground_constants()[2])
        .replace("{{FOLIAGE_CANOPY}}", &foliage_ground_constants()[3])
        .replace("{{FOLIAGE_FAR}}", &foliage_ground_constants()[4])
        .replace(
            "{{FOLIAGE_GAIN}}",
            &format!("{:?}", mercs_dressing::foliage::GAIN as f32),
        )
        .replace("{{FOLIAGE_SPAN}}", &foliage_moisture_constants()[0])
        .replace("{{FOLIAGE_DRY}}", &foliage_moisture_constants()[1])
        .replace("{{FOLIAGE_WAVES}}", &foliage_moisture_constants()[2])
        .replace(
            "{{FOLIAGE_MOISTURE_EDGE}}",
            &foliage_moisture_constants()[3],
        )
        .replace(
            "{{FOLIAGE_WEAR_REACH}}",
            &format!("{:?}", mercs_dressing::wear::REACH as f32),
        )
}

/// The foliage's ground layer's constants as the ground's shader reads
/// them (ADR 0209 section 1): whether it is compiled in at all, the bare
/// earth's colour over the ground's brightness and its share, the cover's
/// colour over the ground's under the plants and past them, and the
/// distances between (world units).
fn foliage_ground_constants() -> [String; 5] {
    let look = mercs_dressing::foliage::ground_look();
    let list = |v: &[f32]| {
        v.iter()
            .map(|x| format!("{x:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    [
        if mercs_dressing::foliage::ground_chosen() {
            "true"
        } else {
            "false"
        }
        .to_owned(),
        list(&[look.earth[0], look.earth[1], look.earth[2], look.amount]),
        list(&look.under),
        list(&look.canopy),
        list(&look.far),
    ]
}

/// `MERCS_FOLIAGE_ROCK=bare|off|cliffs|rock` (relief-cliffs; unset, `bare`,
/// the owner's pick of 2026-11-23): whether the foliage's ground layer is
/// held off the ground's steep rock ([`FoliageRock`]). `off` is the look
/// before (the control). Read when the ground's shader is filled.
pub const FOLIAGE_ROCK_LEVER: &str = "MERCS_FOLIAGE_ROCK";

/// **Where the foliage's ground layer is held off the rock.** The layer
/// (ADR 0209 section 1) is laid over the ground's colour wherever the cover
/// field is covered, whatever the ground's slope, so the face of one of the
/// relief's cliffs, drawn in the map's steep rock, takes the plants' shade
/// near the eye and the cover's green past them, where no plant stands
/// (the owner, 2026-11-23: "they also sometimes get the ground relief
/// colour when they should probably stay as rocky cliff-sides").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoliageRock {
    /// Laid over the rock as over the ground: the look to 2026-11-23, and
    /// the shader's text as it was to the byte.
    Off,
    /// Held off by the steep rock's weight from the cliffs' own slope alone
    /// (`cliff_slope`, R9): a riser's face stays rock; the rock the ground's
    /// own slope and M8's variety show keeps the layer.
    Cliffs,
    /// Held off by the steep rock's whole weight (the mask channel's red):
    /// wherever the ground is drawn as rock.
    Rock,
    /// **The whole layer off the cliffs**, its bare earth's colour with its
    /// cover: a riser's face is the map's rock as the material draws it
    /// (as the meadow, `MERCS_FOLIAGE=off`, shows it), where [`Self::Cliffs`]
    /// leaves the rock in the bare earth's tone.
    Bare,
}

impl FoliageRock {
    /// [`FOLIAGE_ROCK_LEVER`]'s word; `bare` for anything else.
    #[must_use]
    pub fn of(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("cliffs") => Self::Cliffs,
            Some("rock") => Self::Rock,
            Some("off") => Self::Off,
            _ => Self::Bare,
        }
    }

    /// What follows the cover's share in the shader's two calls of
    /// `foliage_ground` (`{{FOLIAGE_OFF_ROCK}}`).
    fn factor(self) -> &'static str {
        match self {
            Self::Off | Self::Bare => "",
            Self::Cliffs => " * (1.0 - cliff_rock(in))",
            Self::Rock => " * (1.0 - debug_mask.x)",
        }
    }

    /// The function [`Self::Cliffs`] calls, after `texturing_normal`
    /// (`{{CLIFF_ROCK_FN}}`); nothing otherwise.
    fn function(self) -> &'static str {
        match self {
            Self::Cliffs | Self::Bare => {
                "\n// The steep rock's weight by the cliffs' own slope alone (MERCS_FOLIAGE_ROCK=cliffs).\nfn cliff_rock(in: Varyings) -> f32 {\n    return relief_weight(normalize(vec3<f32>(-in.cliff_slope.x, 1.0, -in.cliff_slope.y)));\n}"
            }
            Self::Off | Self::Rock => "",
        }
    }

    /// What wraps each of the layer's two results under [`Self::Bare`]
    /// (`{{FOLIAGE_BARE_ROCK}}` before it, then after it the ground's own
    /// value and the cliffs' rock's weight): the opening, and the closing
    /// for `name` (`colour` or `albedo`).
    fn bare(self, name: &str) -> (&'static str, String) {
        match self {
            Self::Bare => ("mix(", format!(", {name}, cliff_rock(in))")),
            Self::Off | Self::Cliffs | Self::Rock => ("", String::new()),
        }
    }
}

/// The words as the device reads them, little-endian.
fn words_le(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// **A ground call's craters' terms** (ADR 0125): the grid's origin less
/// the call's anchor, a cell's side, and 1 when the pass's words hold any;
/// the words packed about the first call's eye that hands any craters,
/// which every call of the pass then reads. None for the debug view's
/// colours, a call with no craters (a cascade's casters), or none in the
/// grid. Then the bake's window (ADR 0125's "Cost", `baked`): its base less
/// the grid's origin and its turn, or an `x` below 0 for none.
fn crater_terms(
    pending: &mut Pending,
    packed: &mut Option<Packed>,
    frame: &TerrainFrame<'_>,
    baked: bool,
) -> [f32; 8] {
    let none = [0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0];
    let (Some(_), Some(craters)) = (frame.ground, frame.craters) else {
        return none;
    };
    let anchor = craters.anchor;
    let origin = match pending.crater_origin {
        Some(origin) => origin,
        None => {
            let eye = [
                anchor[0] + f64::from(frame.eye[0]),
                anchor[2] + f64::from(frame.eye[2]),
            ];
            let origin = super::craters::origin_about(eye);
            let packing = std::time::Instant::now();
            // Packed again only when the craters, the prints or the
            // grid's origin changed (ADR 0200's "Cost": most frames none
            // did); else the same words, shared.
            match packed {
                Some(held) if held.origin == origin && held.list == craters.list => {
                    pending.craters = std::sync::Arc::clone(&held.words);
                }
                _ => {
                    pending.craters =
                        std::sync::Arc::new(super::craters::pack(craters.list, origin));
                    super::crater_bake::count(8, 1);
                    *packed = Some(Packed {
                        origin,
                        list: craters.list.to_vec(),
                        words: std::sync::Arc::clone(&pending.craters),
                    });
                }
            }
            super::crater_bake::count_cpu(7, packing);
            pending.crater_origin = Some(origin);
            origin
        }
    };
    if pending.craters.is_empty() {
        return none;
    }
    let from = super::crater_bake::FROM_ORIGIN;
    let turn = super::crater_bake::turn([origin[0] + from, origin[1] + from]);
    [
        (origin[0] - anchor[0]) as f32,
        (origin[1] - anchor[2]) as f32,
        super::craters::FINE_CELL as f32,
        1.0,
        if baked { from as f32 } else { -1.0 },
        from as f32,
        turn[0],
        turn[1],
    ]
}

/// **The falloff lights as the shader reads them** (ADR 0147): each about
/// the eye, its difference taken in `f64` and rounded as the block's, and
/// its radius; none where the block hands none (`frame_floats`'s count).
fn tile_reaches(frame: &TerrainFrame<'_>) -> Vec<super::light_cull::Reach> {
    let world = &frame.frame;
    if frame.ground.is_none() || crate::light_pick::skipped("ground") {
        return Vec::new();
    }
    ground_lights(&world.lighting)
        .map(|light| {
            super::light_cull::Reach::new(
                [
                    (f64::from(light.position.x) - f64::from(world.eye.x)) as f32,
                    (f64::from(light.position.y) - f64::from(world.eye.y)) as f32,
                    (f64::from(light.position.z) - f64::from(world.eye.z)) as f32,
                ],
                light.radius,
            )
        })
        .collect()
}

/// The lights the ground takes by the pixel: those that fall off, as many
/// as it holds.
fn ground_lights<'l>(
    lighting: &'l mercs_render::raster::Lighting<'_>,
) -> impl Iterator<Item = &'l mercs_render::raster::PointLight> {
    lighting
        .dynamic
        .iter()
        .filter(|light| light.falloff)
        .take(MAX_GROUND_LIGHTS)
}

impl Hardware {
    /// **The terrain's store made**, once: its pipelines and buffers.
    /// `false` when the device refused it, which it then does not try again.
    fn terrain_store(&mut self) -> bool {
        if self.terrain.refused {
            return false;
        }
        if self.terrain.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let terrain = Terrain::new(device, self.gpu.shadow.binding());
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("terrain: the device will not draw it ({error})");
                self.terrain.refused = true;
                return false;
            }
            for (at, levels) in self.terrain.plant_blocks.drain(..) {
                terrain.plants.write(&self.gpu.queue, at, &levels);
            }
            self.terrain.store = Some(terrain);
        }
        true
    }

    /// **The terrain's store and the ground's pipeline made at load**
    /// ([`Hardware::warm_up`]) rather than by the first frame's first tile:
    /// with the driver's shader cache cold, as after every new build, the
    /// ground's pipeline alone cost frame 0 about 170 ms.
    pub(super) fn warm_terrain(&mut self) {
        if self.terrain_store() {
            // A load turns the window's loop between them (ADR 0315).
            crate::flight_loading::breathe();
            self.ground_pipeline();
        }
    }

    /// **Record one call's tiles into the pass**: each tile's slot (taken
    /// up when it is not held), the frame's block, a record a drawn range,
    /// and one command for the lot. `false` when the device could not make
    /// the pipeline, which it then does not try again.
    pub(super) fn record_terrain(
        &mut self,
        frame: &TerrainFrame<'_>,
        tiles: &[TerrainTile<'_>],
    ) -> bool {
        if !self.terrain_store() {
            return false;
        }
        // **The ground's pipeline** (G4), for this look and the world's
        // material slots in force.
        let ground = match frame.ground {
            Some(ground) => {
                if !self.ground_pipeline() {
                    return false;
                }
                Some(GroundBinds {
                    image: ground.image,
                    steep: ground.steep,
                })
            }
            None => None,
        };
        let Some(terrain) = self.terrain.store.as_mut() else {
            return false;
        };
        if tiles.is_empty() {
            return true;
        }
        let pending = &mut self.pass.terrain;
        // **A pass's first call**: no draw of it names a slot yet, and every
        // pass before it is submitted.
        if pending.frames.is_empty() {
            terrain.named.fill(false);
        }
        let craters = crater_terms(pending, &mut terrain.packed, frame, terrain.bake_on);
        let plants = plant_terms(frame, self.terrain.foliage_ground);
        let floats = frame_floats(
            frame,
            self.viewport.depth_range,
            &self.shadow.floats_for("ground"),
            craters,
            plants,
        );
        let at = pending.frames.len().div_ceil(256) * 256;
        pending.frames.resize(at, 0);
        for f in &floats {
            pending.frames.extend_from_slice(&f.to_le_bytes());
        }
        pending.frames.resize(at + FRAME_SLOT as usize, 0);
        // **The lights each tile takes** (ADR 0147): the falloff lights the
        // frame block hands, as the shader reads them, and how far along
        // the ground the craters may move a fragment.
        let reaches = tile_reaches(frame);
        let along = if craters[3] > 0.5 {
            f64::from(LIGHT_CULL_ALONG)
        } else {
            0.0
        };
        let culling = super::light_cull::on();
        let stats = super::light_cull::stats_on() && !reaches.is_empty();
        let (mut cull_seconds, mut marked, mut culled) = (0.0f64, 0u64, 0u64);
        let mut pieces = Vec::new();
        let mut dropped = 0usize;
        // **The tiles the grid draws** ([`MESH_LEVER`]): their records, kept
        // apart and put before the rest's, so each kind's are consecutive.
        let gridded = ground.is_some()
            && terrain
                .ground
                .as_ref()
                .is_some_and(|held| held.grid.is_some());
        // **The grid's tiles inside the floor's square first**
        // ([`EARLY_REJECT_LEVER`]), where the grid has their pipeline: the
        // square as the frame's terms carry it.
        let square = frame
            .ground
            .filter(|_| {
                terrain
                    .ground
                    .as_ref()
                    .and_then(|held| held.grid.as_ref())
                    .is_some_and(|grid| grid.inside.is_some())
            })
            .map(|g| (g.centre, g.half_extent));
        let mut inside_records: Vec<u8> = Vec::new();
        let mut grid_records: Vec<u8> = Vec::new();
        let mut own_records: Vec<u8> = Vec::new();
        for tile in tiles {
            let Some(slot) = terrain.slot_of(&self.gpu.queue, tile) else {
                dropped += 1;
                continue;
            };
            let held = terrain.slots[slot];
            let start = (slot * MOST_INDICES) as u32;
            // **The ground draws every cell, and every tile in one draw**:
            // a tile's record carries where its index list starts and how
            // long it is, and one instanced draw of the longest list covers
            // them all, a corner past its tile's list drawing nothing. Its
            // shader tells a raised triangle from a flat one by its corners
            // (one with all three exactly zero lies in the floor's plane,
            // and is lit as the floor). The debug view draws the two lists
            // apart, in their colours, a draw each.
            if ground.is_some() {
                let instance = (pending.draws.len() as u64 / DRAW_SIZE) as u32;
                let began = stats.then(std::time::Instant::now);
                let lights = if reaches.is_empty() {
                    0
                } else if culling {
                    let (lo, hi) = super::light_cull::tile_box(
                        tile.origin,
                        tile.spacing,
                        CELLS,
                        held.heights,
                        frame.eye,
                        along,
                    );
                    super::light_cull::box_mask(lo, hi, &reaches)
                } else {
                    super::light_cull::all(reaches.len()) as u32
                };
                if let Some(began) = began {
                    cull_seconds += began.elapsed().as_secs_f64();
                    marked += u64::from(lights.count_ones());
                    culled += 1;
                }
                let [low, high] = super::light_cull::halves(lights);
                // By the grid where no cell of the tile is turned: where its
                // heights start, and its edges' levels.
                if gridded && held.turned == 0 {
                    let records = match square {
                        Some((centre, half))
                            if inside_square(
                                tile.origin,
                                tile.spacing,
                                frame.eye,
                                centre,
                                half,
                            ) =>
                        {
                            &mut inside_records
                        }
                        _ => &mut grid_records,
                    };
                    for f in [
                        tile.origin[0],
                        tile.origin[1],
                        tile.origin[2],
                        tile.spacing,
                        (slot * VERTICES) as f32,
                        grid_edges(tile.edges),
                        low,
                        high,
                    ] {
                        records.extend_from_slice(&f.to_le_bytes());
                    }
                    continue;
                }
                for f in [
                    tile.origin[0],
                    tile.origin[1],
                    tile.origin[2],
                    tile.spacing,
                    // Whole numbers under 2^24, exact in `f32`.
                    start as f32,
                    (held.raised + held.flat) as f32,
                    low,
                    high,
                ] {
                    own_records.extend_from_slice(&f.to_le_bytes());
                }
                pieces.push((
                    0..MOST_INDICES as u32,
                    instance + (own_records.len() as u64 / DRAW_SIZE) as u32 - 1,
                ));
                continue;
            }
            let ranges = [
                (start..start + held.raised, Some(tile.raised), 1.0),
                (
                    start + held.raised..start + held.raised + held.flat,
                    tile.flat,
                    0.0,
                ),
            ];
            for (range, colour, raised) in ranges {
                let Some(colour) = colour.filter(|_| !range.is_empty()) else {
                    continue;
                };
                let instance = (pending.draws.len() as u64 / DRAW_SIZE) as u32;
                for f in [
                    tile.origin[0],
                    tile.origin[1],
                    tile.origin[2],
                    tile.spacing,
                    f32::from(colour[0]) / 255.0,
                    f32::from(colour[1]) / 255.0,
                    f32::from(colour[2]) / 255.0,
                    raised,
                ] {
                    pending.draws.extend_from_slice(&f.to_le_bytes());
                }
                pieces.push((range, instance));
            }
        }
        if stats {
            super::light_cull::record(
                super::light_cull::Kind::Tiles,
                culled,
                reaches.len() as u64,
                marked,
                cull_seconds,
            );
        }
        if dropped > 0 && !self.terrain.full_reported {
            eprintln!("terrain: {dropped} tiles not drawn: all {SLOTS} slots are named this pass");
            self.terrain.full_reported = true;
        }
        // A ground call's records: the grid's, then the rest's, whose
        // pieces were numbered from the call's first and now follow the
        // grid's.
        // The grid's inside the square first ([`EARLY_REJECT_LEVER`]; none
        // with it off).
        let first = (pending.draws.len() as u64 / DRAW_SIZE) as u32;
        let grid_inside = (inside_records.len() as u64 / DRAW_SIZE) as u32;
        let grid_count = grid_inside + (grid_records.len() as u64 / DRAW_SIZE) as u32;
        if ground.is_some() {
            for (_, instance) in &mut pieces {
                *instance += grid_count;
            }
            pending.draws.extend_from_slice(&inside_records);
            pending.draws.extend_from_slice(&grid_records);
            pending.draws.extend_from_slice(&own_records);
            crate::lit_split::tally("n: ground tiles by the grid", f64::from(grid_count));
            #[allow(clippy::cast_precision_loss)]
            crate::lit_split::tally("n: ground tiles by their own list", pieces.len() as f64);
        }
        self.pass.commands.push(Command::Terrain(Recorded {
            frame: at as u32,
            pieces,
            ground,
            grid: first..first + grid_count,
            grid_inside,
        }));
        true
    }

    /// **The world's material slots the ground binds** (G4): the GPU
    /// world's, under a look that draws materials; none otherwise (the CPU
    /// stage's world, the nearest fetch, which samples no material, and
    /// Classic's look, which draws the archive's images as they are).
    fn ground_materials(&self) -> Option<&super::world_materials::Slots> {
        if self.gpu.look.filter == super::TextureFilter::Nearest
            || super::image_look::classic_images()
        {
            return None;
        }
        self.world
            .as_ref()
            .and_then(|world| world.materials.as_ref())
    }

    /// **Make the ground's pipeline** (G4) when there is none or the world's
    /// material slots have changed since it was made. `false` when the
    /// device refused it, which it then does not try again.
    fn ground_pipeline(&mut self) -> bool {
        let materials = self.ground_materials().map(|slots| slots.layout.clone());
        let Some(terrain) = self.terrain.store.as_ref() else {
            return false;
        };
        if terrain.ground_refused {
            return false;
        }
        if terrain
            .ground
            .as_ref()
            .is_some_and(|held| held.materials == materials)
        {
            return true;
        }
        let look = self.gpu.look;
        let variant = if look.filter == super::TextureFilter::Nearest {
            "nearest"
        } else if look.enhanced() || materials.is_some() {
            "enhanced"
        } else {
            "linear"
        };
        let device = &self.gpu.device;
        let depth = ground_depth(device);
        let source = ground_source(
            variant,
            materials.is_some(),
            look.mipmapped(),
            look.linear_light(),
        );
        let source = match depth {
            GroundDepth::Shader => conservative(device, source),
            GroundDepth::Bias => {
                println!(
                    "terrain: the ground's depth offset is the vertex's and the pipeline's slope bias, tested before shading ({GROUND_DEPTH_LEVER}=shader writes it per fragment)"
                );
                depth_by_bias(source)
            }
            GroundDepth::None => {
                println!(
                    "terrain: the ground's depth offset is off ({GROUND_DEPTH_LEVER}=none, a control)"
                );
                depth_by_bias(source)
            }
        };
        // The grid's module ([`MESH_LEVER`]): this text, its section after.
        let grid_text = mesh_on().then(|| grid_source(&source)).flatten();
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("terrain_ground.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let mut groups = vec![&terrain.layout, &self.gpu.image_layout];
        if let Some(layout) = &materials {
            groups.extend([layout, layout]);
        }
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain ground"),
            bind_group_layouts: &groups,
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain ground"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(match depth {
                    GroundDepth::Shader | GroundDepth::None => "vs_main",
                    GroundDepth::Bias => "vs_offset",
                }),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            // No cull, as the debug view's: a tile seen from below is drawn.
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: match depth {
                    GroundDepth::Shader | GroundDepth::None => wgpu::DepthBiasState::default(),
                    GroundDepth::Bias => GROUND_SLOPE_BIAS,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        // **The modern shadows' caster** (N18): the same vertex stage, the
        // ground's depth alone, under the Enhanced variant with the map
        // drawn. A tile's square edge is not cut, as nothing past the floor
        // could be shadowed by it from inside the shadows' reach.
        let caster = (self.gpu.shadow.live() && variant == "enhanced").then(|| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some("terrain ground caster"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: shadow_map::caster_primitive(),
                depth_stencil: Some(shadow_map::caster_depth()),
                multisample: wgpu::MultisampleState::default(),
                fragment: None,
                multiview: None,
                cache: None,
            })
        });
        // **The grid** ([`MESH_LEVER`]): the ground's pipeline again with
        // the grid's entries and no vertex buffer still (a vertex is its
        // place in the grid, its heights read once), its caster a vertex
        // stage that places a vertex and no more, and the index list.
        let grid = grid_text.map(|text| {
            use wgpu::util::DeviceExt as _;
            // The tiles inside the floor's square with no discard
            // ([`EARLY_REJECT_LEVER`]): the same text less it.
            let inside_text = early_reject_on()
                .then(|| without_square_discard(&text))
                .flatten();
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("terrain_grid.wgsl"),
                source: wgpu::ShaderSource::Wgsl(text.into()),
            });
            let make = |module: &wgpu::ShaderModule, label: &str| {
                device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module,
                        entry_point: Some(match depth {
                            GroundDepth::Shader | GroundDepth::None => "vs_grid",
                            GroundDepth::Bias => "vs_grid_offset",
                        }),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull_mode: None,
                        ..wgpu::PrimitiveState::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: true,
                        depth_compare: wgpu::CompareFunction::LessEqual,
                        stencil: wgpu::StencilState::default(),
                        bias: match depth {
                            GroundDepth::Shader | GroundDepth::None => {
                                wgpu::DepthBiasState::default()
                            }
                            GroundDepth::Bias => GROUND_SLOPE_BIAS,
                        },
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module,
                        entry_point: Some("fs_grid"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FRAME_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview: None,
                    cache: None,
                })
            };
            let pipeline = make(&module, "terrain ground grid");
            let inside = inside_text.map(|inside| {
                let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("terrain_grid.wgsl, inside the square"),
                    source: wgpu::ShaderSource::Wgsl(inside.into()),
                });
                make(&module, "terrain ground grid inside the square")
            });
            let caster = (self.gpu.shadow.live() && variant == "enhanced").then(|| {
                device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                    label: Some("terrain ground grid caster"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_grid_shadow"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[],
                    },
                    primitive: shadow_map::caster_primitive(),
                    depth_stencil: Some(shadow_map::caster_depth()),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: None,
                    multiview: None,
                    cache: None,
                })
            });
            let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("terrain grid indices"),
                contents: &grid_indices()
                    .iter()
                    .flat_map(|i| i.to_le_bytes())
                    .collect::<Vec<u8>>(),
                usage: wgpu::BufferUsages::INDEX,
            });
            Grid {
                pipeline,
                inside,
                caster,
                indices,
            }
        });
        let refused = block_on(device.pop_error_scope());
        let Some(terrain) = self.terrain.store.as_mut() else {
            return false;
        };
        if let Some(error) = refused {
            eprintln!("terrain: the device will not draw the ground ({error})");
            terrain.ground_refused = true;
            terrain.ground = None;
            return false;
        }
        if grid.is_some() {
            println!(
                "terrain: the ground's tiles are drawn from a grid they share, a vertex once ({MESH_LEVER}=indexed); a tile with a turned cell by its own list, as before"
            );
        }
        terrain.ground = Some(GroundPipeline {
            pipeline,
            materials,
            caster,
            grid,
        });
        true
    }

    /// **The soles' masks the footprints take** (ADR 0200), handed every
    /// frame: their words made again only when they changed, and written
    /// past the craters' words at the next pass.
    /// **The foliage's window handed** (ADR 0209): whether the ground
    /// takes its layer, kept for the ground's frames, and its blocks
    /// written (or kept until the store is made).
    pub fn set_plant_shade(&mut self, shade: &mercs_render::device::PlantShade) {
        self.terrain.foliage_ground = shade.foliage_ground;
        if shade.blocks.is_empty() {
            return;
        }
        // ADR 0211: the sheets' copy takes the same blocks. It is there
        // where the world uploaded takes the cover (the world is uploaded
        // before a mission's first frame hands the window), and is made
        // here only under the lever's `on`, as the preview made it.
        let all = matches!(
            super::sheet_surface::cover(),
            Some((_, super::sheet_surface::CoverScope::All))
        );
        if all && self.terrain.sheet_cover.is_none() {
            self.terrain.sheet_cover = Some(PlantTexture::new(&self.gpu.device));
        }
        if let Some(copy) = &self.terrain.sheet_cover {
            for (at, levels) in &shade.blocks {
                copy.write(&self.gpu.queue, *at, levels);
            }
        }
        match &self.terrain.store {
            Some(terrain) => {
                for (at, levels) in &shade.blocks {
                    terrain.plants.write(&self.gpu.queue, *at, levels);
                }
            }
            None => self
                .terrain
                .plant_blocks
                .extend(shade.blocks.iter().cloned()),
        }
    }

    pub fn set_sole_masks(&mut self, masks: &[mercs_render::device::SoleMask]) {
        if self.terrain.soles != masks {
            self.terrain.soles = masks.to_vec();
            self.terrain.masks = super::craters::mask_words(masks);
        }
    }

    /// Put the pass's terrain blocks in their buffers, growing them and the
    /// bind group when the pass outgrew them.
    pub(super) fn upload_terrain_pass(&mut self) {
        let Some(terrain) = &mut self.terrain.store else {
            return;
        };
        let pending = &self.pass.terrain;
        if pending.frames.is_empty() {
            return;
        }
        let device = &self.gpu.device;
        let mut rebind = false;
        for (buffer, label, wanted, usage) in [
            (
                &mut terrain.frames,
                "terrain frames",
                pending.frames.len() as u64,
                wgpu::BufferUsages::UNIFORM,
            ),
            (
                &mut terrain.draws,
                "terrain draws",
                pending.draws.len() as u64,
                wgpu::BufferUsages::STORAGE,
            ),
        ] {
            if wanted > buffer.size() {
                *buffer = Terrain::buffer(device, label, wanted.next_power_of_two(), usage);
                rebind = true;
            }
        }
        if rebind {
            terrain.bind(device);
        }
        self.gpu
            .queue
            .write_buffer(&terrain.frames, 0, &pending.frames);
        // The craters' words (ADR 0125), when they are not those held.
        // The same words shared (ADR 0200's "Cost") are not compared.
        if !pending.craters.is_empty()
            && !std::sync::Arc::ptr_eq(&pending.craters, &terrain.craters_held)
            && pending.craters != terrain.craters_held
        {
            self.gpu
                .queue
                .write_buffer(&terrain.craters, 0, &words_le(&pending.craters));
        }
        if !pending.craters.is_empty() {
            terrain.craters_held = std::sync::Arc::clone(&pending.craters);
        }
        // The soles' masks (ADR 0200), past the craters' words, when they
        // are not those held.
        if self.terrain.masks != terrain.masks_held {
            self.gpu.queue.write_buffer(
                &terrain.craters,
                (super::craters::MASKS * 4) as u64,
                &words_le(&self.terrain.masks),
            );
            terrain.masks_held.clone_from(&self.terrain.masks);
        }
        if !pending.draws.is_empty() {
            self.gpu
                .queue
                .write_buffer(&terrain.draws, 0, &pending.draws);
        }
    }

    /// **Draw the craters' bake** (ADR 0125's "Cost") for the pass's
    /// words, ahead of its render pass: what changed since it last drew,
    /// its full targets made (and the ground's group bound to them) the
    /// first time. Nothing when the bake is not chosen, the ground has no
    /// pipeline or the pass no craters.
    pub(super) fn encode_crater_bake(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(terrain) = &mut self.terrain.store else {
            return;
        };
        let pending = &self.pass.terrain;
        let Some(origin) = pending.crater_origin else {
            return;
        };
        if !terrain.bake_on || terrain.ground.is_none() || pending.craters.is_empty() {
            return;
        }
        if terrain.bake.placeholder() {
            terrain.bake.grow(&self.gpu.device);
            terrain.bind(&self.gpu.device);
        }
        let from = super::crater_bake::FROM_ORIGIN;
        let base = [origin[0] + from, origin[1] + from];
        let baking = std::time::Instant::now();
        // The words it last drew from, about the same window: nothing to
        // read (ADR 0200's "Cost").
        if !terrain.bake.holds(&pending.craters, base) {
            let keys = super::crater_bake::keys(&pending.craters, origin);
            terrain
                .bake
                .encode(&self.gpu.queue, encoder, base, origin, keys);
            terrain.bake.keep(&pending.craters, base);
        }
        super::crater_bake::count_cpu(9, baking);
    }

    /// Replay one recorded call in the world's render pass. Leaves the
    /// pass's pipeline, bind group and index buffer changed.
    pub(super) fn encode_terrain(&self, pass: &mut wgpu::RenderPass<'_>, recorded: &Recorded) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "terrain encode_terrain");
        let Some(terrain) = &self.terrain.store else {
            return;
        };
        if recorded.pieces.is_empty() && recorded.grid.is_empty() {
            return;
        }
        // **The ground** (G4): its own pipeline, the floor's image, the
        // world's materials for it and for the steep, and one instanced
        // draw for the call's tiles, consecutive instances, each corner read
        // from its tile's index list.
        if let Some(binds) = recorded.ground {
            let Some(ground) = &terrain.ground else {
                return;
            };
            pass.set_pipeline(&ground.pipeline);
            pass.set_bind_group(0, &terrain.group, &[recorded.frame]);
            let image = binds
                .image
                .and_then(|index| self.textures.get(index as usize))
                .and_then(Option::as_ref)
                .unwrap_or(&self.gpu.blank);
            pass.set_bind_group(1, image, &[]);
            if ground.materials.is_some()
                && let Some(slots) = self.ground_materials()
            {
                pass.set_bind_group(2, slots.group(binds.image), &[]);
                pass.set_bind_group(3, slots.group(binds.steep.or(binds.image)), &[]);
            }
            // **The tiles the grid draws** ([`MESH_LEVER`]): one indexed
            // draw by the list they share, the same groups; then the rest
            // by the ground's own pipeline.
            if let Some(grid) = ground.grid.as_ref().filter(|_| !recorded.grid.is_empty()) {
                pass.set_index_buffer(grid.indices.slice(..), wgpu::IndexFormat::Uint16);
                // Those inside the floor's square first, with no discard
                // ([`EARLY_REJECT_LEVER`]), then the rest.
                let split = recorded.grid.start + recorded.grid_inside;
                if let Some(inside) = grid.inside.as_ref().filter(|_| recorded.grid_inside > 0) {
                    pass.set_pipeline(inside);
                    pass.draw_indexed(0..MOST_INDICES as u32, 0, recorded.grid.start..split);
                }
                if split < recorded.grid.end {
                    pass.set_pipeline(&grid.pipeline);
                    pass.draw_indexed(0..MOST_INDICES as u32, 0, split..recorded.grid.end);
                }
                if !recorded.pieces.is_empty() {
                    pass.set_pipeline(&ground.pipeline);
                }
            }
            if let (Some((range, first)), Some((_, last))) =
                (recorded.pieces.first(), recorded.pieces.last())
            {
                pass.draw(range.clone(), *first..*last + 1);
            }
            return;
        }
        pass.set_pipeline(&terrain.pipeline);
        pass.set_bind_group(0, &terrain.group, &[recorded.frame]);
        pass.set_index_buffer(terrain.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (range, instance) in &recorded.pieces {
            pass.draw_indexed(range.clone(), 0, *instance..*instance + 1);
        }
    }

    /// **Replay one recorded ground call into a cascade of the shadow map**
    /// (N18): its tiles through the ground's caster, with the groups its
    /// layout names. The relief's debug view casts nothing.
    pub(super) fn encode_terrain_caster(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        recorded: &Recorded,
    ) {
        let pass =
            &mut crate::hardware::pass_census::In::new(pass, "terrain encode_terrain_caster");
        let Some(terrain) = &self.terrain.store else {
            return;
        };
        let (Some(binds), Some(ground)) = (recorded.ground, &terrain.ground) else {
            return;
        };
        let Some(caster) = &ground.caster else {
            return;
        };
        pass.set_pipeline(caster);
        pass.set_bind_group(0, &terrain.caster_group, &[recorded.frame]);
        let image = binds
            .image
            .and_then(|index| self.textures.get(index as usize))
            .and_then(Option::as_ref)
            .unwrap_or(&self.gpu.blank);
        pass.set_bind_group(1, image, &[]);
        if ground.materials.is_some()
            && let Some(slots) = self.ground_materials()
        {
            pass.set_bind_group(2, slots.group(binds.image), &[]);
            pass.set_bind_group(3, slots.group(binds.steep.or(binds.image)), &[]);
        }
        // The grid's tiles through the grid's caster, then the rest.
        if let Some((grid, grid_caster)) = ground
            .grid
            .as_ref()
            .and_then(|grid| Some((grid, grid.caster.as_ref()?)))
            .filter(|_| !recorded.grid.is_empty())
        {
            pass.set_pipeline(grid_caster);
            pass.set_index_buffer(grid.indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..MOST_INDICES as u32, 0, recorded.grid.clone());
            if !recorded.pieces.is_empty() {
                pass.set_pipeline(caster);
            }
        }
        if let (Some((range, first)), Some((_, last))) =
            (recorded.pieces.first(), recorded.pieces.last())
        {
            pass.draw(range.clone(), *first..*last + 1);
        }
    }

    /// How many tiles the device has taken up, how many it stitched again
    /// in place, and how many it holds.
    #[must_use]
    pub fn terrain_census(&self) -> Option<(u64, u64, usize)> {
        self.terrain
            .store
            .as_ref()
            .map(|terrain| (terrain.uploads, terrain.restitched, terrain.by_key.len()))
    }
}

#[cfg(test)]
#[path = "terrain_grid_tests.rs"]
pub(super) mod grid_tests;

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// **A GPU test that outlives its deadline ends the process**, as the
    /// world's do (`hardware::world`'s tests).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    /// **The ground takes the searchlight with or without a material**: its
    /// material's path added it before; the path that draws the floor's own
    /// image (a grassland's ground under its plants at night) adds it to
    /// the light the image is lit by, by the face's plane; once each, and
    /// the module validates either way.
    #[test]
    fn searchlight_reaches_the_ground_with_no_material() {
        for materials in [true, false] {
            let ground = ground_source("enhanced", materials, true, true);
            let shade = &ground[ground
                .find("fn shade_enhanced(")
                .expect("the Enhanced look")..];
            let plain = &shade[shade.find("    if !done {").expect("the image's path")..];
            let plain = &plain[..plain.find("\n    }\n").expect("its end")];
            assert_eq!(
                plain
                    .matches(
                        "light += searchlight(frame.shadow, in.from_anchor - frame.eye.xyz, plane);"
                    )
                    .count(),
                1,
                "materials {materials}"
            );
            let module = wgpu::naga::front::wgsl::parse_str(&ground)
                .unwrap_or_else(|e| panic!("parses: {}", e.emit_to_string(&ground)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("validates: {e:?}"));
        }
    }

    /// **Every variant of the ground's shader compiles on a device**: the
    /// nearest fetch, the linear filter, and the `enhanced` variant with
    /// and without the materials' groups, with mips and linear light each
    /// way.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn every_variant_of_the_grounds_shader_compiles() {
        let _watchdog = watchdog("every_variant_of_the_grounds_shader_compiles");
        let hardware = Hardware::headless(64, 64).expect("an adapter");
        let device = &hardware.gpu.device;
        for (variant, materials, mips, linear_light) in [
            ("nearest", false, false, false),
            ("linear", false, false, false),
            ("enhanced", false, true, false),
            ("enhanced", false, false, true),
            ("enhanced", true, false, false),
            ("enhanced", true, true, true),
        ] {
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let _module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("terrain_ground.wgsl"),
                source: wgpu::ShaderSource::Wgsl(
                    ground_source(variant, materials, mips, linear_light).into(),
                ),
            });
            let error = block_on(device.pop_error_scope());
            assert!(
                error.is_none(),
                "{variant} materials {materials} mips {mips} linear light {linear_light}: {error:?}"
            );
        }
    }

    /// **Every path of the variants' cells validates** (ground-variety,
    /// round five: `MERCS_TERRAIN_VARIETY_PATH`) in the ground's shader,
    /// each of its paths (the world's: `world::tests`): a WGSL error
    /// would refuse the pipeline and draw no ground.
    pub(crate) fn every_variety_path_validates() {
        use crate::hardware::variety_path::{self as variety, path, path_of};
        let ours = variety::path_line(path_of(std::env::var(variety::PATH_LEVER).ok().as_deref()));
        let ground = ground_source("enhanced", true, true, true);
        assert!(ground.contains(&ours), "{ours}");
        for bits in 0..8u32 {
            let source = ground.replace(&ours, &variety::path_line(bits));
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("path {bits} parses: {}", e.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("path {bits} validates: {e:?}"));
        }
        // The timing instrument's bits (`PROBE_LEVER`), each and all.
        let probe = ground
            .lines()
            .find(|l| l.starts_with("const VARIETY_PROBE: u32 = "))
            .expect("the probe's line")
            .to_owned();
        for bits in (0..18).map(|b| 1u32 << b).chain([(1 << 18) - 1]) {
            let source = ground.replace(&probe, &format!("const VARIETY_PROBE: u32 = {bits}u;"));
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("probe {bits} parses: {}", e.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("probe {bits} validates: {e:?}"));
        }
        assert_eq!(path_of(Some("full")), 0);
        assert_eq!(path_of(Some(" Sum ")), path::SUM);
        assert_eq!(path_of(Some("layers")), path::SUM | path::LAYERS);
        assert_eq!(path_of(Some("sideways")), path::DEFAULT);
        assert_eq!(path_of(None), path::DEFAULT);
        assert_eq!(path::DEFAULT, path::SUM | path::LAYERS);
        assert_eq!(path_of(Some("emission")), path::DEFAULT | path::EMISSION);
        // The bake's layers packed or as item 17 laid them out
        // (`ground_noise::PACKED_LEVER`), each with every probe bit at once.
        let packed = ground
            .lines()
            .find(|l| l.starts_with("const GROUND_NOISE_PACKED: bool = "))
            .expect("the layout's line")
            .to_owned();
        for (on, bits) in [
            (true, 0u32),
            (false, 0),
            (true, (1 << 18) - 1),
            (false, (1 << 18) - 1),
        ] {
            let source = ground
                .replace(&packed, &format!("const GROUND_NOISE_PACKED: bool = {on};"))
                .replace(&probe, &format!("const VARIETY_PROBE: u32 = {bits}u;"));
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("packed {on} parses: {}", e.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("packed {on} validates: {e:?}"));
        }
    }

    /// **The ground's depth left to the pipeline** ([`GroundDepth::Bias`]):
    /// every variant parses and validates with no device, writes no depth,
    /// and keeps both vertex stages (the shadow caster's `vs_main`); the
    /// shader's own form still writes it. A WGSL error would refuse the
    /// pipeline and draw no ground.
    pub(crate) fn the_biased_ground_validates_and_writes_no_depth() {
        let validate = |source: &str, what: &str| {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
        };
        for (variant, materials) in [("nearest", false), ("linear", false), ("enhanced", true)] {
            let shader = ground_source(variant, materials, true, true);
            assert!(shader.contains("@builtin(frag_depth)"), "{variant}");
            validate(&shader, variant);
            let biased = depth_by_bias(shader);
            assert!(!biased.contains("frag_depth"), "{variant}");
            // (The vertex's `out.depth`, the fog's view depth, stays.)
            assert!(!biased.contains("out.depth = clamp("), "{variant}");
            for entry in ["fn vs_main(", "fn vs_offset(", "fn fs_main("] {
                assert!(biased.contains(entry), "{variant} {entry}");
            }
            validate(&biased, variant);
        }
    }

    /// **The layout is the shader's**: the side and the vertex count, the
    /// frame's and the draw's sizes.
    #[test]
    fn the_layout_is_the_shaders() {
        assert_eq!(VERTICES, 289);
        assert_eq!(MOST_INDICES, 1_536);
        for constant in ["const SIDE: u32 = 17u;", "const VERTICES: u32 = 289u;"] {
            assert!(SHADER_TEMPLATE.contains(constant), "{constant}");
        }
        // The material blend's origin (N12) after the slope origin, and the
        // ground's modern shadows' terms (N18) last: four matrices and seven
        // vec4s, not counted among the vec4 fields below; then the falloff's
        // lights (2026-10-12), two vec4s each.
        // ADR 0125's craters' vec4 after the blend's origin, and the crater
        // bake's vec4 after it (ADR 0125, Cost, 2026-11-04). The plants'
        // bake's three vec4s after the crater bake's (ADR 0206 section 7),
        // and the mist's layer of fog last (ADR 0207).
        assert_eq!(FRAME_SIZE, 416 + 784 + 2 * 32 * 16 + 80);
        // Count the actual ground schema, including all five authored-light
        // vectors. G4b uses the old spare vec4; a tail-padding assumption would
        // place its texture phase one vec4 beyond the field the shader reads.
        let body = GROUND_TEMPLATE
            .split("struct Frame {")
            .nth(1)
            .unwrap()
            .split("\n}")
            .next()
            .unwrap();
        let vector_fields = body
            .lines()
            .filter(|line| line.contains(": vec4<f32>") || line.contains(": array<vec4<f32>, 5>"))
            .count();
        assert_eq!(
            FRAME_SIZE as usize,
            64 + (vector_fields + 4) * 16
                + mercs_render::shadow::TERMS_BYTES as usize
                + 2 * MAX_GROUND_LIGHTS * 16
                + mercs_render::fog_layer::TERMS_BYTES as usize
        );
        assert!(body.contains("shadow: ShadowTerms,"));
        assert!(
            body.contains(&format!(
                "lights: array<vec4<f32>, {}>,",
                2 * MAX_GROUND_LIGHTS
            )),
            "the shader's light array holds MAX_GROUND_LIGHTS"
        );
        // The lights after the shadow terms, and only the mist's layer of
        // fog (ADR 0207) after them.
        assert!(
            body.trim_end().ends_with(&format!(
                "lights: array<vec4<f32>, {}>,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,",
                2 * MAX_GROUND_LIGHTS
            )),
            "the lights come after the shadow terms, the layer last"
        );
        assert_eq!(DRAW_SIZE, 32);
        assert!(!shader_source().contains("{{"));
        for constant in ["const SIDE: u32 = 17u;", "const VERTICES: u32 = 289u;"] {
            assert!(GROUND_TEMPLATE.contains(constant), "{constant}");
        }
    }

    /// **Every variant of the ground's shader is filled and keeps one image
    /// binding**, the materials' groups only under `enhanced` with
    /// materials.
    #[test]
    fn the_grounds_variants_select_their_blocks() {
        for (variant, materials) in [
            ("nearest", false),
            ("linear", false),
            ("enhanced", false),
            ("enhanced", true),
            // Materials are the `enhanced` variant's alone.
            ("linear", true),
        ] {
            let source = ground_source(variant, materials, true, false);
            assert!(!source.contains("{{"), "{variant} {materials}");
            assert!(!source.contains("[["), "{variant} {materials}");
            assert_eq!(
                source.matches("@group(1) @binding(0)").count(),
                1,
                "{variant}"
            );
            assert_eq!(source.matches("fn fetch(").count(), 1, "{variant}");
            let keeps = materials && variant == "enhanced";
            assert_eq!(source.contains("@group(3)"), keeps, "{variant} {materials}");
            assert_eq!(
                source.contains("fn shade_enhanced("),
                variant == "enhanced",
                "{variant}"
            );
        }
    }

    /// **The ground's steep rock read lean validates** (`MERCS_SLOPE_LEAN`,
    /// ADR 0225): under the lever the ground's text with its materials has
    /// the rock's function reading an axis only at the least weight, the
    /// nine samples still nine in the text, and it validates as the ground's
    /// own module and as the grid's. Off, and in a variant without the
    /// materials, the text is the one it was.
    pub(crate) fn the_grounds_steep_rock_read_lean_validates() {
        use crate::hardware::world::SLOPE_LEAN_FORCED;
        let validate = |source: &str, what: &str| {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
        };
        let both = |variant: &str, materials: bool, linear: bool| {
            SLOPE_LEAN_FORCED.with(|forced| forced.set(Some(None)));
            let whole = ground_source_with(variant, materials, true, linear, FoliageRock::Off);
            SLOPE_LEAN_FORCED.with(|forced| forced.set(Some(Some(0.01))));
            let lean = ground_source_with(variant, materials, true, linear, FoliageRock::Off);
            SLOPE_LEAN_FORCED.with(|forced| forced.set(None));
            (whole, lean)
        };
        for linear in [false, true] {
            let (whole, lean) = both("enhanced", true, linear);
            assert_ne!(whole, lean);
            assert!(!whole.contains("if w.x >= 0.01 {") && lean.contains("if w.x >= 0.01 {"));
            assert_eq!(
                lean.matches("textureSampleGrad(slope_").count(),
                whole.matches("textureSampleGrad(slope_").count()
            );
            assert_eq!(lean.matches("fn slope_surface(").count(), 1);
            validate(&lean, &format!("the ground lean, linear light {linear}"));
            validate(
                &grid_source(&lean).expect("the ground's entry under the lean text"),
                &format!("the grid lean, linear light {linear}"),
            );
        }
        for (variant, materials) in [("nearest", false), ("linear", false), ("enhanced", false)] {
            let (whole, lean) = both(variant, materials, true);
            assert_eq!(whole, lean, "{variant} {materials}");
        }
        // The ground follows the world's lever by default, but on Android.
        assert_eq!(lean_ground_from(None), !crate::hardware::ANDROID);
        assert!(lean_ground_from(Some("on")) && lean_ground_from(Some("")));
        assert!(!lean_ground_from(Some(" Off ")) && !lean_ground_from(Some("0")));
        // `biplanar`: two projections, six samples for nine, no branch
        // around them, and it validates as the ground's and the grid's.
        assert!(lean_ground_from(Some("biplanar")) && biplanar_ground_from(Some(" Biplanar ")));
        assert!(!biplanar_ground_from(None) && !biplanar_ground_from(Some("on")));
        for linear in [false, true] {
            let (whole, _) = both("enhanced", true, linear);
            let two = crate::hardware::world::slope_surface_biplanar(&whole).expect("the function");
            assert_eq!(whole.matches("textureSampleGrad(slope_").count(), 9);
            assert_eq!(two.matches("textureSampleGrad(slope_").count(), 6);
            assert!(!two.contains("if w.x") && two.contains("fn slope_plane("));
            validate(&two, &format!("the ground biplanar, linear light {linear}"));
            validate(
                &grid_source(&two).expect("the ground's entry under the biplanar text"),
                &format!("the grid biplanar, linear light {linear}"),
            );
        }
        let (plain, _) = both("nearest", false, true);
        assert!(crate::hardware::world::slope_surface_biplanar(&plain).is_none());
    }

    /// **The foliage's ground layer keeps off the rock only under its
    /// lever** (relief-cliffs): off, the shader's text holds no trace of the
    /// candidates; each candidate changes the layer's two calls and
    /// validates.
    #[test]
    fn the_foliage_keeps_off_the_rock_only_under_its_lever() {
        // Off: no trace of the candidate in any variant, and no hole left.
        for (variant, materials) in [
            ("nearest", false),
            ("linear", false),
            ("enhanced", false),
            ("enhanced", true),
        ] {
            let source = ground_source_with(variant, materials, true, true, FoliageRock::Off);
            assert!(!source.contains("cliff_rock"), "{variant} {materials}");
            assert!(
                !source.contains("{{CLIFF_ROCK_FN}}") && !source.contains("{{FOLIAGE_"),
                "{variant} {materials}"
            );
            // Without the materials there is no rock to keep off, whatever
            // the lever says.
            if !materials {
                for lever in [FoliageRock::Cliffs, FoliageRock::Rock, FoliageRock::Bare] {
                    assert_eq!(
                        ground_source_with(variant, materials, true, true, lever),
                        source,
                        "{variant} {lever:?}"
                    );
                }
            }
        }
        // The template with its two holes cut is the text before them, so
        // `Off` is the shader as it was to the byte.
        let off = ground_source_with("enhanced", true, true, true, FoliageRock::Off);
        assert!(off.contains("foliage_ground(colour, cover.x, in.depth, moist)"));
        // Each candidate changes the two calls and validates.
        for (lever, factor) in [
            (FoliageRock::Cliffs, "cover.x * (1.0 - cliff_rock(in)),"),
            (FoliageRock::Rock, "cover.x * (1.0 - debug_mask.x),"),
            (FoliageRock::Bare, ", cliff_rock(in));"),
        ] {
            for linear_light in [false, true] {
                let source = ground_source_with("enhanced", true, true, linear_light, lever);
                assert_eq!(source.matches(factor).count(), 2, "{lever:?}");
                assert_ne!(source, off, "{lever:?}");
                let module = wgpu::naga::front::wgsl::parse_str(&source)
                    .unwrap_or_else(|e| panic!("{lever:?} parses: {}", e.emit_to_string(&source)));
                wgpu::naga::valid::Validator::new(
                    wgpu::naga::valid::ValidationFlags::all(),
                    wgpu::naga::valid::Capabilities::all(),
                )
                .validate(&module)
                .unwrap_or_else(|e| panic!("{lever:?} validates: {e:?}"));
            }
        }
        assert_eq!(FoliageRock::of(None), FoliageRock::Bare);
        assert_eq!(FoliageRock::of(Some(" Off ")), FoliageRock::Off);
        assert_eq!(FoliageRock::of(Some(" Cliffs ")), FoliageRock::Cliffs);
        assert_eq!(FoliageRock::of(Some("rock")), FoliageRock::Rock);
        assert_eq!(FoliageRock::of(Some("bare")), FoliageRock::Bare);
        assert_eq!(FoliageRock::of(Some("on")), FoliageRock::Bare);
    }

    /// **The contour cut** (relief-cliffs): a riser that runs across the
    /// simulation's diagonal is cut along the other one, a riser along it
    /// and gentle ground keep the simulation's cut to the index, a cell on
    /// a stitched edge keeps it too, and every triangle still faces up.
    #[test]
    fn the_contour_cut_turns_only_a_riser_s_cells() {
        let at = |i: usize, j: usize| (j * TERRAIN_SIDE + i) as u32;
        let tile = |height: &dyn Fn(f32, f32) -> f32| -> Vec<f32> {
            (0..VERTICES)
                .map(|k| height((k % TERRAIN_SIDE) as f32, (k / TERRAIN_SIDE) as f32))
                .collect()
        };
        // A 15 m step two cells wide whose line runs along `a d` (the
        // heights constant along x = z): across the simulation's `b c`.
        let across = tile(&|i, j| 1.0 + 1_500.0 * ((i - j + 1.0) / 2.0).clamp(0.0, 1.0));
        let (sim, _) = cell_indices(&across, 0, [0; 4]);
        let (cut, raised) = cell_indices_cut(&across, 0, [0; 4], Cut::Contour, 400.0);
        assert_eq!(raised, CELLS * CELLS * 6);
        assert_eq!(cut.len(), sim.len());
        assert_ne!(cut, sim);
        // Cell (5, 5) lies on the riser: a c d, a d b.
        let cell = (5 * CELLS + 5) * 6;
        assert_eq!(
            cut[cell..cell + 6],
            [at(5, 5), at(5, 6), at(6, 6), at(5, 5), at(6, 6), at(6, 5)]
        );
        // Cell (12, 2) is level ground off the riser: the simulation's.
        let cell = (2 * CELLS + 12) * 6;
        assert_eq!(cut[cell..cell + 6], sim[cell..cell + 6]);
        for triangle in cut.chunks_exact(3) {
            let p = |index: u32| ((index % 17) as f32, (index / 17) as f32);
            let (a, b, c) = (p(triangle[0]), p(triangle[1]), p(triangle[2]));
            let up = (b.1 - a.1) * (c.0 - a.0) - (b.0 - a.0) * (c.1 - a.1);
            assert!(up > 0.0, "{triangle:?}");
        }
        // The same step along the simulation's own diagonal, and gentle
        // ground (5 cm a cell either way), keep its cut whole.
        let along = tile(&|i, j| 1.0 + 1_500.0 * ((i + j - 15.0) / 2.0).clamp(0.0, 1.0));
        let gentle = tile(&|i, j| 1.0 + 5.0 * i - 5.0 * j);
        for heights in [&along, &gentle] {
            assert_eq!(
                cell_indices_cut(heights, 0, [0; 4], Cut::Contour, 400.0),
                cell_indices(heights, 0, [0; 4])
            );
        }
        // A stitched edge's cells keep the simulation's cut.
        let (sim, _) = cell_indices(&across, 0, [1, 0, 0, 0]);
        let (cut, _) = cell_indices_cut(&across, 0, [1, 0, 0, 0], Cut::Contour, 400.0);
        let edge: Vec<u32> = cut
            .chunks_exact(3)
            .filter(|t| t.iter().any(|&v| v % 17 == 0))
            .flatten()
            .copied()
            .collect();
        let edge_sim: Vec<u32> = sim
            .chunks_exact(3)
            .filter(|t| t.iter().any(|&v| v % 17 == 0))
            .flatten()
            .copied()
            .collect();
        assert_eq!(edge, edge_sim);
        assert_eq!(cut_of(None), Cut::Cliffs);
        assert_eq!(cut_of(Some(" Simulation ")), Cut::Simulation);
        assert_eq!(cut_of(Some(" Contour ")), Cut::Contour);
        assert_eq!(cut_of(Some("on")), Cut::Cliffs);
        // **The default turns a cliff's cells alone**: the 15 m riser's cell
        // as the contour turns it; a 3 m step of the same shape (28 degrees)
        // keeps the simulation's cut whole, where the contour turns it; and
        // no cell the default turns has a face under 40 degrees.
        let (cliffs, _) = cell_indices_cut(&across, 0, [0; 4], Cut::Cliffs, 400.0);
        let (contour, _) = cell_indices_cut(&across, 0, [0; 4], Cut::Contour, 400.0);
        let cell = (5 * CELLS + 5) * 6;
        assert_eq!(cliffs[cell..cell + 6], contour[cell..cell + 6]);
        let low = tile(&|i, j| 1.0 + 300.0 * ((i - j + 1.0) / 2.0).clamp(0.0, 1.0));
        let simulation = cell_indices(&low, 0, [0; 4]);
        assert_eq!(
            cell_indices_cut(&low, 0, [0; 4], Cut::Cliffs, 400.0),
            simulation
        );
        assert_ne!(
            cell_indices_cut(&low, 0, [0; 4], Cut::Contour, 400.0),
            simulation
        );
        for heights in [&across, &low] {
            let (_, _, census) = cut_cells(heights, 0, [0; 4], Cut::Cliffs, 400.0);
            assert_eq!(census[2], 0, "{census:?}");
        }
        let (_, _, census) = cut_cells(&across, 0, [0; 4], Cut::Cliffs, 400.0);
        assert!(census[1] > 0, "{census:?}");
        let (_, _, census) = cut_cells(&low, 0, [0; 4], Cut::Contour, 400.0);
        assert!(census[1] > 0 && census[2] == census[1], "{census:?}");
    }

    /// **The cells are the simulation's**: a flat cell is one whose four
    /// corners are all exactly zero, the raised cells come first, and each
    /// cell's two triangles are `a c b` and `b c d`.
    #[test]
    fn a_tiles_cells_split_as_the_simulations() {
        let mut heights = vec![0.0f32; VERTICES];
        // One corner raised: the four cells round vertex (5, 7) are raised.
        heights[7 * TERRAIN_SIDE + 5] = 12.5;
        // A negative zero is zero.
        heights[0] = -0.0;
        let (indices, raised) = cell_indices(&heights, 1_000, [0; 4]);
        assert_eq!(raised, 4 * 6);
        assert_eq!(indices.len(), CELLS * CELLS * 6);
        // Cell (4, 6) comes first: a = (4, 6), b = (5, 6), c = (4, 7), d = (5, 7).
        let at = |i: u32, j: u32| 1_000 + j * 17 + i;
        assert_eq!(
            indices[..6],
            [at(4, 6), at(4, 7), at(5, 6), at(5, 6), at(4, 7), at(5, 7)]
        );
        // Every triangle faces up, as the simulation winds them.
        for triangle in indices.chunks_exact(3) {
            let p = |index: u32| {
                let local = index - 1_000;
                ((local % 17) as f32, (local / 17) as f32)
            };
            let (a, b, c) = (p(triangle[0]), p(triangle[1]), p(triangle[2]));
            let up = (b.1 - a.1) * (c.0 - a.0) - (b.0 - a.0) * (c.1 - a.1);
            assert!(up > 0.0, "{triangle:?}");
        }
    }

    /// **An edge stitched to a coarser neighbour runs through the
    /// neighbour's vertices alone**: the tile's open edges along it are the
    /// neighbour's cells' sides, no triangle collapses or turns over, and
    /// inside every edge is shared.
    #[test]
    fn a_stitched_edge_meets_its_coarser_neighbour_with_no_t_junction() {
        assert_eq!(
            (0..=16).map(|k| snapped(k, 1)).collect::<Vec<_>>(),
            [0, 0, 2, 2, 4, 4, 6, 6, 8, 8, 10, 10, 12, 12, 14, 14, 16]
        );
        assert_eq!(
            (0..=8).map(|k| snapped(k, 2)).collect::<Vec<_>>(),
            [0, 0, 0, 4, 4, 4, 4, 8, 8]
        );
        let heights = vec![1.0f32; VERTICES];
        for (edges, edge, every) in [
            ([1, 0, 0, 0], 0usize, 2usize),
            ([0, 2, 0, 0], 1, 4),
            ([0, 0, 3, 0], 2, 8),
            ([0, 0, 0, 4], 3, 16),
            ([2, 0, 1, 0], 0, 4),
        ] {
            let (indices, raised) = cell_indices(&heights, 0, edges);
            assert_eq!(raised, indices.len());
            let point = |index: u32| ((index % 17) as i32, (index / 17) as i32);
            let mut uses: HashMap<(u32, u32), i32> = HashMap::new();
            for t in indices.chunks_exact(3) {
                let (a, b, c) = (point(t[0]), point(t[1]), point(t[2]));
                let up = (b.1 - a.1) * (c.0 - a.0) - (b.0 - a.0) * (c.1 - a.1);
                assert!(up > 0, "{edges:?}: {t:?} collapses or turns over");
                for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *uses.entry((p.min(q), p.max(q))).or_default() += 1;
                }
            }
            // The open edges along the stitched side: every one spans the
            // coarser tile's cell exactly.
            let on_side = |index: u32| {
                let (i, j) = point(index);
                [i == 0, i == 16, j == 0, j == 16][edge]
            };
            let mut open: Vec<(u32, u32)> = uses
                .iter()
                .filter(|&(&(p, q), &n)| n == 1 && on_side(p) && on_side(q))
                .map(|(&e, _)| e)
                .collect();
            open.sort_unstable();
            assert_eq!(open.len(), 16 / every, "{edges:?}: {open:?}");
            for (p, q) in open {
                let (a, b) = (point(p), point(q));
                let span = (a.0 - b.0).abs() + (a.1 - b.1).abs();
                assert_eq!(span as usize, every, "{edges:?}");
            }
            // Inside, every edge is shared by two triangles: no crack.
            let border = |index: u32| {
                let (i, j) = point(index);
                i == 0 || i == 16 || j == 0 || j == 16
            };
            for (&(p, q), &n) in &uses {
                if !(border(p) && border(q)) {
                    assert_eq!(n, 2, "{edges:?}: {:?} {:?}", point(p), point(q));
                }
            }
        }
    }
}
