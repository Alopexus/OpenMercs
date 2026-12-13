//! **The foliage held and chosen** (ADR 0209): a grassland's low cover,
//! in place of the meadow's grass and shrub layers (`MERCS_FOLIAGE=off`
//! places those as before).
//!
//! **Its meshes** ([`Library`]) are the dressing's own: each carpet kind's
//! prop at two of its levels, laid out corner by corner at one unit of
//! height and handed to the device once
//! ([`mercs_render::device::FoliageLibrary`]).
//!
//! **Its cells** ([`Cells`]) are made once each
//! (`mercs_dressing::scatter::carpet`'s `foliage_cell`: hashing and the
//! cover field), masked and stood on the support the props stand on (the
//! relief and the authored sheets, read here at run time), packed into the
//! device's record, tallest plant first, and kept until the eye is well
//! past them. They are made off the frame, by a few threads that take the
//! nearest cell the frame still wants. A frame chooses the cells within
//! each class's reach and in view, and how many of each cell's plants are
//! tall enough to draw at its nearest point; the device draws them from
//! what it holds. No plant is walked in a frame.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use mercs_dressing::scatter::carpet::{FOLIAGE_CLASSES, KINDS};
use mercs_render::device::{
    Device, FOLIAGE_CORNER_FLOATS, FOLIAGE_PLANT_BYTES, FoliageCell, FoliageLibrary, FoliageTerms,
    ResidentWorldFrame, Wind,
};

use super::carpet::Carpet;
use super::{OwnedMesh, PropDraw, outside, surface_by};

/// The foliage's classes.
const CLASSES: usize = FOLIAGE_CLASSES.len();

/// The dressing's levels the fine and the coarse meshes are taken from: a
/// level and the next coarser, which its morph lands on.
const LEVELS: [usize; 2] = [1, 2];

/// **How far a plant stands, over its height** (ADR 0209 section 2): at 60
/// degrees of vertical field and 1080 lines a plant this many times its
/// height away is 3 pixels tall. It sinks into the ground over the last
/// fifth of it. A look, not a derivation.
pub const PER_HEIGHT: f64 = 312.0;

/// The share of a plant's reach its shadow is gone by; the shader's
/// `SHADOW_REACH` is this.
const SHADOW_REACH: f64 = 0.3;

/// **A quality level's share of the candidates it stands** (ADR 0189), and
/// whether it draws the plants' shadows and the ground's layer. Low six
/// tenths of the plants and no shadows, so that on the GTX 960 its plants
/// cost about what the meadow did at Low (half the reach and every plant
/// cost 0.24 ms more); it draws the ground's layer since the owner asked
/// for the earth and the dry grass at Low too (2026-11-16; before, its
/// plants stood in their clumps on the floor as it was). **How far the
/// plants stand is a row of its own** (`graphics_settings::foliage_distance`),
/// which a level only suggests: Low 30 and Medium 75 percent of the reach
/// as first built, the shares they had here before the row; High 150 and
/// Max 200.
fn level_share() -> (f64, bool, bool) {
    use crate::graphics_settings::Quality;
    match crate::graphics_settings::played().and_then(|g| g.quality()) {
        Some(Quality::Low) => (0.6, false, true),
        Some(Quality::Medium | Quality::Max | Quality::High) | None => (1.0, true, true),
    }
}

/// Whether the ground draws the foliage's layer: its lever, and a quality
/// level that takes it.
pub(super) fn ground_layer() -> bool {
    mercs_dressing::foliage::ground_chosen() && level_share().2
}

/// **A class's share of the reach at a foliage distance** `v` (the row's
/// percent over 100; ADR 0209, section 2). Up to the reach as first built
/// (`v` of 1) a class keeps its own shorter share (`FoliageClass::far`:
/// the tufts 0.65, the stalks 0.85), and the whole reach is scaled by `v`
/// ([`reach_share`]). That share is what made the growth the owner saw: a
/// tuft left at 203 times its height, 4.6 pixels tall at 1080 lines. Past
/// it every class is brought to one reach for its height: by 1.5 they all
/// stand to 1.5 times the built reach (468 heights, under 2.4 pixels), and
/// from there to `v` times it.
#[must_use]
pub fn class_share(class: f64, v: f64) -> f64 {
    if v <= 1.0 {
        class
    } else if v < 1.5 {
        class + (1.5 - class) * (v - 1.0) / 0.5
    } else {
        v
    }
}

/// The share of the built reach every class is scaled by at a foliage
/// distance `v`: `v` itself up to 1 (Low's 0.3, Medium's 0.75, as they
/// were), and 1 past it, where [`class_share`] carries the rest.
#[must_use]
pub fn reach_share(v: f64) -> f64 {
    v.min(1.0)
}

/// **The height on screen a plant is nothing at and whole at**, pixels, at
/// a foliage distance `v`: as built up to 1 ([`Look::BUILT`]), and smaller
/// past it, so the vertex stage's own sink does not cut a plant off before
/// the farther reach does: 1.55 and 2.4 at 1.5, 1.06 and 1.8 at 2.
#[must_use]
pub fn pixels_at(v: f64) -> [f32; 2] {
    if v <= 1.0 {
        return Look::BUILT.pixels;
    }
    #[allow(clippy::cast_possible_truncation)]
    let whole = ((3.6 / v) as f32).min(Look::BUILT.pixels[1]);
    [whole - (0.4 + 0.1875 * whole), whole]
}

/// **How far a tuft `height` metres tall stands at a foliage distance of
/// `percent`**, metres: the row's words.
#[must_use]
pub fn tuft_stands_to(percent: u16, height: f64) -> f64 {
    let v = f64::from(percent) / 100.0;
    height * PER_HEIGHT * reach_share(v) * class_share(FOLIAGE_CLASSES[0].far, v)
}

/// Within this of the eye (world units) a cell draws the fine level, which
/// morphs onto the coarse over the distance's last two fifths.
const FINE: f64 = 3_000.0;

/// **The classes whose plants are drawn whole at every distance**: the
/// large ferns (2) and the bushes (3). The library's coarse level drops
/// cards by sinking each to a point on the ground (a large fern's third
/// frond, 6 m long as drawn; sixteen of a bush's twenty-four leaf cards),
/// so over the fine level's last two fifths, 18 to 30 m from the eye, a
/// plant the player walks toward grew a frond out of the ground. The
/// owner, checklist 30: "the big ferns and bushes that only emerge from the
/// ground gradually as the player approaches ... should not grow in as they
/// do currently. I suspect it may be LOD." Such a class draws its fine
/// level's corners with no morph in both regions, three times the
/// triangles past [`FINE`] for these two classes alone.
///
/// **And the knee-high plants (1)**, the owner's checklist 31: "The ferns
/// are fixed, the smaller size frond (there's more than one design also
/// affected) should also get the same fix." Class 1's `fern`, `dock` and
/// `grass_tall` are three cards of which the coarse level drops one, the
/// fern's tip travelling up to 4.7 m; all six of its kinds drop cards. On
/// the GTX 960 class 1 whole costs 0.07 to 0.19 ms of GPU a frame at its
/// own foliage distance and 0.38 to 0.44 ms at High's.
///
/// **And the ankle-high tufts (0)**: every one of its kinds drops cards
/// too, by 0.3 to 2.6 m, and there are four times as many plants: whole
/// they cost the 960 0.02 to 0.14 ms more at its own distance and 0.5 to
/// 0.8 ms more at High's. The owner, shown the three and their cost
/// (2026-11-25): "whole."
///
/// So every class is whole and the coarse level is drawn by none.
/// `MERCS_FOLIAGE_WHOLE=off` is the levels as they were; a list of classes
/// names the whole ones (`2,3` build 31's, `1,2,3` without the tufts).
pub const WHOLE_LEVER: &str = "MERCS_FOLIAGE_WHOLE";
const WHOLE: [bool; CLASSES] = [true; CLASSES];

/// [`WHOLE_LEVER`]'s word: [`WHOLE`] where it is unset or empty, none under
/// `off`, else the classes it lists.
fn whole_classes(word: Option<&str>) -> [bool; CLASSES] {
    match word.map(str::trim) {
        None | Some("") => WHOLE,
        Some(word) if word.eq_ignore_ascii_case("off") => [false; CLASSES],
        Some(word) => {
            let mut whole = [false; CLASSES];
            for class in word
                .split(',')
                .filter_map(|c| c.trim().parse::<usize>().ok())
            {
                if let Some(slot) = whole.get_mut(class) {
                    *slot = true;
                }
            }
            whole
        }
    }
}

/// `corners` with every corner's morph target its own place, sway and
/// mapping: a level that is drawn as it is at any distance.
fn unmorphed(mut corners: Vec<f32>) -> Vec<f32> {
    for corner in corners.chunks_exact_mut(FOLIAGE_CORNER_FLOATS) {
        let (own, rest) = corner.split_at_mut(4);
        rest[..4].copy_from_slice(own);
        let (uv, to) = rest[4..].split_at_mut(2);
        to[..2].copy_from_slice(uv);
    }
    corners
}

/// **A slot's triangles as cards** (`hardware::foliage::QUADS_LEVER`): its
/// corners, three a triangle, laid out four a card for the quads' index
/// pattern (`0 1 2`, `0 2 3`). Two triangles in a row that are `a b c` and
/// `a c d` (corners equal to the bit: `Mesh::quad`'s order) are one card
/// `a b c d`; any other triangle `x y z` is a card `x y z z`, whose second
/// triangle has no area. So the pattern draws every triangle with its three
/// corners in their order and in its place.
fn as_quads(corners: &[f32]) -> Vec<f32> {
    let per = FOLIAGE_CORNER_FLOATS;
    let corner = |i: usize| &corners[i * per..(i + 1) * per];
    let same = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
    let triangles = corners.len() / per / 3;
    let mut out = Vec::with_capacity(corners.len() / 3 * 4);
    let mut t = 0;
    while t < triangles {
        let (a, b, c) = (corner(t * 3), corner(t * 3 + 1), corner(t * 3 + 2));
        if t + 1 < triangles && same(corner(t * 3 + 3), a) && same(corner(t * 3 + 4), c) {
            for k in [a, b, c, corner(t * 3 + 5)] {
                out.extend_from_slice(k);
            }
            t += 2;
        } else {
            for k in [a, b, c, c] {
                out.extend_from_slice(k);
            }
            t += 1;
        }
    }
    out
}

/// A view waits for the cells within this of the camera (world units) to
/// be made, for at most [`WAIT_MOST`]: a map's first view, or a cut. The
/// rest arrive from their makers in the frames that follow, nearest first.
const WAIT_WITHIN: f64 = 6_000.0;
const WAIT_MOST: Duration = Duration::from_millis(400);

/// How long a cell that came late takes to grow in, the mission's seconds. A walk's cells come at
/// their reach, where their plants are nothing yet, so this shows only
/// after a cut, past the cells the view waited for.
const GROW: f64 = 0.6;

/// **The foliage's meshes**, made from the dressing's: every corner, both
/// levels' and every class's; where each level's each class's kinds lie
/// (the first corner and the corners a kind: a class's kinds are padded to
/// its own largest, so a tuft is not drawn with a bush's corners); the
/// material they are drawn in; and each carpet kind's variants' slots
/// within their class.
pub(super) struct Library {
    corners: Vec<f32>,
    regions: [[(u32, u32); CLASSES]; 2],
    material: u32,
    slots: Vec<Vec<Option<u8>>>,
}

impl Library {
    /// The library of `carpet`'s kinds from the dressing's `props` and
    /// `meshes`, or `None` where no kind has a mesh.
    pub fn build(carpet: &Carpet, props: &[PropDraw], meshes: &[OwnedMesh]) -> Option<Library> {
        let per = FOLIAGE_CORNER_FLOATS;
        let variants = carpet.generator().variants() as usize;
        let mut slots: Vec<Vec<Option<u8>>> = vec![vec![None; variants]; KINDS.len()];
        // Each class's slots' corners at the two levels.
        let mut made: [Vec<[Vec<f32>; 2]>; CLASSES] = std::array::from_fn(|_| Vec::new());
        let whole = whole_classes(std::env::var(WHOLE_LEVER).ok().as_deref());
        // Four corners a card, drawn through the device's index pattern.
        let quads = crate::hardware::foliage::quads();
        // A padded corner marked for the vertex stage to skip.
        let mut padding = crate::hardware::foliage::skip_padding();
        println!(
            "foliage: classes drawn whole at every distance, no card growing out of the ground as the eye nears ({WHOLE_LEVER}=off for the two levels as they were): {:?}",
            whole
                .iter()
                .enumerate()
                .filter_map(|(class, on)| on.then_some(class))
                .collect::<Vec<_>>()
        );
        let mut material = None;
        for (class, c) in FOLIAGE_CLASSES.iter().enumerate() {
            let mut seen = Vec::new();
            for &kind in c.kinds {
                let kind = usize::from(kind);
                if seen.contains(&kind) || kind >= KINDS.len() {
                    continue;
                }
                seen.push(kind);
                #[allow(clippy::needless_range_loop)]
                for variant in 0..variants {
                    let Some((prop, height)) = carpet.prop(kind, variant) else {
                        continue;
                    };
                    let Some(prop) = props.get(usize::from(prop)) else {
                        continue;
                    };
                    // The material of the prop's first mesh is the foliage
                    // atlas; a part in another (a bush's bark) is left out.
                    let Some(first) = prop.levels[LEVELS[0]]
                        .first()
                        .and_then(|m| meshes.get(*m as usize))
                    else {
                        continue;
                    };
                    let atlas = *material.get_or_insert(first.material);
                    let level = |l: usize| -> Vec<f32> {
                        // A prop with no such level takes its last.
                        let list = (0..=l)
                            .rev()
                            .map(|k| &prop.levels[k])
                            .find(|list| !list.is_empty());
                        list.into_iter()
                            .flatten()
                            .filter_map(|m| meshes.get(*m as usize))
                            .filter(|m| m.material == atlas)
                            .flat_map(|m| corners(m, height))
                            .collect()
                    };
                    let mut both = if whole[class] {
                        let fine = unmorphed(level(LEVELS[0]));
                        [fine.clone(), fine]
                    } else {
                        [level(LEVELS[0]), level(LEVELS[1])]
                    };
                    if quads {
                        both = both.map(|corners| as_quads(&corners));
                    }
                    if both[0].is_empty() || both[1].is_empty() || made[class].len() >= 255 {
                        continue;
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    {
                        slots[kind][variant] = Some(made[class].len() as u8);
                    }
                    made[class].push(both);
                }
            }
        }
        let material = material?;
        if made.iter().all(Vec::is_empty) {
            return None;
        }
        // The mark is a sway weight no real corner has.
        if padding
            && made
                .iter()
                .flatten()
                .flatten()
                .any(|level| level.chunks_exact(per).any(|c| c[3] < 0.0 || c[7] < 0.0))
        {
            println!("foliage: a corner sways below 0, so the padding is not marked");
            padding = false;
        }
        let pad: [f32; FOLIAGE_CORNER_FLOATS] = if padding {
            let s = crate::hardware::foliage::PADDING_SWAY;
            [0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0]
        } else {
            [0.0; FOLIAGE_CORNER_FLOATS]
        };
        let mut out: Vec<f32> = Vec::new();
        let mut regions = [[(0u32, 0u32); CLASSES]; 2];
        for l in 0..2 {
            for (class, slots) in made.iter().enumerate() {
                let most = slots.iter().map(|m| m[l].len()).max().unwrap_or(0);
                #[allow(clippy::cast_possible_truncation)]
                {
                    regions[l][class] = ((out.len() / per) as u32, (most / per) as u32);
                }
                for slot in slots {
                    out.extend_from_slice(&slot[l]);
                    for _ in 0..(most - slot[l].len()) / per {
                        out.extend_from_slice(&pad);
                    }
                }
            }
        }
        for (class, slots) in made.iter().enumerate() {
            if quads {
                let corners: Vec<usize> = slots.iter().map(|m| m[0].len() / per).collect();
                println!(
                    "foliage: class {class}: corners a plant as cards (least, mean, most): ({}, {}, {})",
                    corners.iter().min().copied().unwrap_or(0),
                    corners.iter().sum::<usize>() / corners.len().max(1),
                    corners.iter().max().copied().unwrap_or(0)
                );
                continue;
            }
            let census = |l: usize| {
                let counts: Vec<usize> = slots.iter().map(|m| m[l].len() / per / 3).collect();
                (
                    counts.iter().min().copied().unwrap_or(0),
                    counts.iter().sum::<usize>() / counts.len().max(1),
                    counts.iter().max().copied().unwrap_or(0),
                )
            };
            println!(
                "foliage: class {class}: {} meshes; triangles a plant (least, mean, most): fine {:?}, coarse {:?}",
                slots.len(),
                census(0),
                census(1)
            );
        }
        Some(Library {
            corners: out,
            regions,
            material,
            slots,
        })
    }

    fn slot(&self, kind: u8, variant: u8) -> Option<u8> {
        *self
            .slots
            .get(usize::from(kind))?
            .get(usize::from(variant))?
    }
}

/// A mesh's triangles corner by corner at one unit of height (`height` its
/// prop's, in its own units): [`FOLIAGE_CORNER_FLOATS`] a corner.
fn corners(mesh: &OwnedMesh, height: f64) -> Vec<f32> {
    #[allow(clippy::cast_possible_truncation)]
    let k = (1.0 / height.max(1.0e-6)) as f32;
    let mut out = Vec::with_capacity(mesh.indices.len() * FOLIAGE_CORNER_FLOATS);
    for &index in &mesh.indices {
        let i = index as usize;
        let (Some(p), Some(uv)) = (mesh.positions.get(i), mesh.uvs.get(i)) else {
            out.extend([0.0; FOLIAGE_CORNER_FLOATS]);
            continue;
        };
        let sway = mesh.sway.get(i).copied().unwrap_or(0.0);
        let (q, q_sway, q_uv) = mesh.morph.as_ref().map_or((*p, sway, *uv), |m| {
            (
                m.positions.get(i).copied().unwrap_or(*p),
                m.sway.get(i).copied().unwrap_or(sway),
                m.uvs.get(i).copied().unwrap_or(*uv),
            )
        });
        out.extend([p[0] * k, p[1] * k, p[2] * k, sway]);
        out.extend([q[0] * k, q[1] * k, q[2] * k, q_sway]);
        out.extend([uv[0], uv[1], q_uv[0], q_uv[1]]);
    }
    out
}

/// **What making the cells took**, nanoseconds of their threads: the
/// generator (the hash, the field, the kinds and tones), the scatter's
/// mask, the relief's vertices read, standing the plants on the support,
/// and the whole. The run's line splits the making by them.
static SPLIT: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// **How the plants made stand** (`MERCS_FOLIAGE_LEAN`), for the run's line:
/// the plants stood, those on ground steeper than [`LEANS_OVER`] degrees,
/// and those of them on a support triangle (a terrain sheet) and not the
/// relief.
static STOOD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The slope, degrees, past which a plant's lean is plain to see.
const LEANS_OVER: f64 = 5.0;

fn charge(part: usize, since: Instant) {
    #[allow(clippy::cast_possible_truncation)]
    SPLIT[part].fetch_add(since.elapsed().as_nanos() as u64, Ordering::Relaxed);
}

/// One cell made: its key on the device, its plants' records (tallest
/// first), their heights (world units), its origin, and the band of
/// heights its feet stand in.
struct Made {
    key: u64,
    bytes: Vec<u8>,
    heights: Vec<f32>,
    origin: [f64; 3],
    low: f64,
    high: f64,
    /// The mission's seconds when the frame took it from its maker, for a
    /// cell that came after its map's first view and was not waited for:
    /// its plants grow in over [`GROW`], so a cut's far cells rise and do
    /// not appear.
    born: Option<f64>,
}

/// A cell's name: its class and its place in the class's grid.
type CellId = (u8, i64, i64);

/// `MERCS_FOLIAGE_LIST=lean` (the android lane, 2026-11-29): the frame's
/// cell list kept cheaper, the same cells chosen and drawn in the same
/// order. On the phone the foliage's choosing took 13.7% of a flight's main
/// thread (about 1 ms a frame): the wanted list rebuilt, its missing cells
/// looked up with SipHash and handed to the makers, who were woken every
/// frame to scan it again. Under the lever the cells' maps hash a cell's
/// name with a multiply-and-rotate ([`CellHash`]), the makers' list is
/// replaced and they are woken only when the missing cells changed, and
/// the frame's lists keep their buffers. **Unset: `lean` on Android, off
/// elsewhere** (the owner, 2026-11-29); `off` as before anywhere.
pub const LIST_LEVER: &str = "MERCS_FOLIAGE_LIST";

/// Whether [`LIST_LEVER`] is `lean`.
fn list_lean() -> bool {
    static LEAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LEAN.get_or_init(|| {
        crate::hardware::lever_or_android(
            std::env::var(LIST_LEVER).ok().as_deref(),
            "lean",
            crate::hardware::ANDROID,
        )
    })
}

/// **The cells' maps' hashing** ([`LIST_LEVER`]): the standard random
/// SipHash, or under the lever a multiply-and-rotate over the name's three
/// numbers (the cells' maps are the client's own; nothing outside chooses
/// their keys).
#[derive(Clone)]
struct CellHash(Option<std::hash::RandomState>);

impl Default for CellHash {
    fn default() -> Self {
        Self((!list_lean()).then(std::hash::RandomState::new))
    }
}

impl std::hash::BuildHasher for CellHash {
    type Hasher = CellHasher;
    fn build_hasher(&self) -> CellHasher {
        match &self.0 {
            Some(random) => CellHasher::Sip(random.build_hasher()),
            None => CellHasher::Fast(0),
        }
    }
}

enum CellHasher {
    Sip(std::hash::DefaultHasher),
    Fast(u64),
}

impl CellHasher {
    /// One word mixed in (FxHash's step).
    fn mix(state: &mut u64, word: u64) {
        *state = (state.rotate_left(5) ^ word).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl std::hash::Hasher for CellHasher {
    fn write(&mut self, bytes: &[u8]) {
        match self {
            Self::Sip(h) => h.write(bytes),
            Self::Fast(s) => {
                for chunk in bytes.chunks(8) {
                    let mut word = [0u8; 8];
                    word[..chunk.len()].copy_from_slice(chunk);
                    Self::mix(s, u64::from_le_bytes(word));
                }
            }
        }
    }
    fn write_u8(&mut self, n: u8) {
        match self {
            Self::Sip(h) => h.write_u8(n),
            Self::Fast(s) => Self::mix(s, u64::from(n)),
        }
    }
    fn write_i64(&mut self, n: i64) {
        match self {
            Self::Sip(h) => h.write_i64(n),
            #[allow(clippy::cast_sign_loss)]
            Self::Fast(s) => Self::mix(s, n as u64),
        }
    }
    fn finish(&self) -> u64 {
        match self {
            Self::Sip(h) => h.finish(),
            Self::Fast(s) => *s,
        }
    }
}

/// The made cells by name.
type CellMap = HashMap<CellId, Made, CellHash>;

/// **What the makers share**: the map's carpet (its generator, mask and
/// support) and the library, the cells the frame still wants (nearest
/// first) and the ones a maker has taken, the relief's vertices read so
/// far (the three classes stand on the same ground), and the next key.
struct Shared {
    carpet: Arc<Carpet>,
    library: Arc<Library>,
    /// The share of the candidates that stand: the Options' density times
    /// the quality level's.
    density: f64,
    queue: Mutex<Queue>,
    wake: Condvar,
    vertices: Mutex<HashMap<(i64, i64), f32>>,
    next: AtomicU64,
}

#[derive(Default)]
struct Queue {
    wanted: Vec<CellId>,
    taken: HashSet<CellId, CellHash>,
    stop: bool,
}

/// The vertices kept before the store is emptied (a long flight's).
const VERTICES_KEPT: usize = 600_000;

impl Shared {
    /// The relief's height at vertex `(i, j)`, read once for every class.
    fn corner(&self, i: i64, j: i64) -> f64 {
        if let Some(h) = self
            .vertices
            .lock()
            .ok()
            .and_then(|v| v.get(&(i, j)).copied())
        {
            return f64::from(h);
        }
        let began = Instant::now();
        let h = self.carpet.corner(i, j);
        charge(2, began);
        if let Ok(mut vertices) = self.vertices.lock() {
            if vertices.len() >= VERTICES_KEPT {
                vertices.clear();
            }
            #[allow(clippy::cast_possible_truncation)]
            vertices.insert((i, j), h as f32);
        }
        h
    }
}

/// **The threads that make the cells** off the frame: each takes the
/// nearest cell the frame wants that no other has taken, makes it and
/// hands it back. They end when this is dropped.
struct Makers {
    shared: Arc<Shared>,
    done: Receiver<(CellId, Made)>,
}

impl Makers {
    fn start(carpet: Arc<Carpet>, library: Arc<Library>, density: f64, first_key: u64) -> Makers {
        let shared = Arc::new(Shared {
            carpet,
            library,
            density,
            queue: Mutex::default(),
            wake: Condvar::new(),
            vertices: Mutex::default(),
            next: AtomicU64::new(first_key),
        });
        let (sender, done) = std::sync::mpsc::channel();
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(2))
            .clamp(1, 4);
        for k in 0..threads {
            let shared = shared.clone();
            let sender = sender.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("foliage cells {k}"))
                .spawn(move || {
                    loop {
                        let id = {
                            let Ok(mut queue) = shared.queue.lock() else {
                                return;
                            };
                            loop {
                                if queue.stop {
                                    return;
                                }
                                let next = queue
                                    .wanted
                                    .iter()
                                    .find(|id| !queue.taken.contains(*id))
                                    .copied();
                                if let Some(id) = next {
                                    queue.taken.insert(id);
                                    break id;
                                }
                                let Ok(woken) = shared.wake.wait(queue) else {
                                    return;
                                };
                                queue = woken;
                            }
                        };
                        let key = shared.next.fetch_add(1, Ordering::Relaxed);
                        let began = Instant::now();
                        let made = make(&shared, usize::from(id.0), (id.1, id.2), key);
                        charge(4, began);
                        if sender.send((id, made)).is_err() {
                            return;
                        }
                    }
                });
            if let Err(error) = spawned {
                println!("foliage: a cell maker did not start: {error}");
            }
        }
        Makers { shared, done }
    }
}

impl Drop for Makers {
    fn drop(&mut self) {
        if let Ok(mut queue) = self.shared.queue.lock() {
            queue.stop = true;
        }
        self.shared.wake.notify_all();
    }
}

/// **The cells made so far**, kept by the dressing from frame to frame for
/// one [`super::Built`]: its library, whether the device holds it, its
/// makers, and each cell by its class and place.
#[derive(Default)]
pub(super) struct Cells {
    key: Option<u64>,
    /// The share of the candidates its cells were made at.
    density: f64,
    library: Option<Arc<Library>>,
    uploaded: bool,
    makers: Option<Makers>,
    cells: CellMap,
    next: u64,
    /// The mission's seconds at the view before this one: when a cell
    /// taken now is held to have come. A cell made since then was ready
    /// some time in the gap, so a long gap (a self-test's stills seconds
    /// apart, a pause) leaves it grown; stamped with this view's own
    /// seconds, every cell taken at a still stood at nothing in it.
    seen: Option<f64>,
    /// Views drawn, plants drawn, cells drawn, cells taken from the
    /// makers, the frame's time waiting on them (microseconds), and the
    /// views that waited, for the run's line.
    tally: [u64; 6],
    /// The frame's wanted cells, its buffer kept between views
    /// ([`LIST_LEVER`]).
    wanted: Vec<(CellId, f64)>,
    /// The wanted cells not yet made, its buffer kept ([`LIST_LEVER`]).
    missing: Vec<CellId>,
}

impl Cells {
    /// **The device let the foliage go** (it does when the dressing's
    /// meshes are put on it again, `Hardware::upload_instanced_with`): its
    /// library and pipelines are taken up again at the next view, and each
    /// cell's plants the first time the device is handed it.
    pub fn device_lost(&mut self) {
        self.uploaded = false;
    }

    /// The run's line: what the views drew and what the cells cost.
    pub fn census(&self) -> Option<String> {
        let [views, plants, drawn, made, waited, waits] = self.tally;
        (views > 0).then(|| {
            let held: usize = self.cells.values().map(|c| c.heights.len()).sum();
            #[allow(clippy::cast_precision_loss)]
            let split = SPLIT
                .each_ref()
                .map(|n| n.load(Ordering::Relaxed) as f64 / 1.0e6);
            #[allow(clippy::cast_precision_loss)]
            let waited = waited as f64 / 1000.0;
            let stood = STOOD.each_ref().map(|n| n.load(Ordering::Relaxed));
            let lean = mercs_dressing::foliage::lean();
            format!(
                "dressing: the foliage over {views} views: a mean of {} plants in {} cells a view; {made} cells made off the frame in {:.1} ms of their threads (the plants {:.1}, the mask {:.1}, the relief's vertices {:.1}, the support {:.1}); {waits} views waited for near cells, {waited:.1} ms in all; {} cells and {held} plants held at the end; of {} plants stood {} stand on ground steeper than {LEANS_OVER} degrees ({} of them on sheets), leaning by {}:{}:{} of the way (the low cover, the stalks, the bushes), their feet {} on their ground",
                plants / views,
                drawn / views,
                split[4],
                split[0],
                split[1],
                split[2],
                split[3],
                self.cells.len(),
                stood[0],
                stood[1],
                stood[2],
                lean.axis[0],
                lean.axis[1],
                lean.axis[2],
                lean.foot,
            )
        })
    }
}

/// One view's terms for [`draw`].
pub(super) struct View<'a> {
    pub planes: &'a [[f64; 4]; 4],
    pub view_eye: [f64; 3],
    pub camera_eye: [f64; 3],
    /// The frame's limit (its far distance and its fog), world units.
    pub limit: f64,
    /// The ground's colour under the cover (sRGB, 0 to 1).
    pub ground: [f32; 3],
    /// The mission's seconds, as the wind takes them: what a late cell
    /// grows in by (not the wall clock: a self-test runs faster than it).
    pub seconds: f64,
}

/// One plant stood and packed into `bytes`, or nothing where it is masked,
/// its ground too steep or its kind without a mesh. Its ground: its foot's
/// height and the normal there, which it leans with by `lean`'s shares for
/// its kind (ADR 0209 section 13).
fn pack(
    carpet: &Carpet,
    library: &Library,
    lean: &mercs_dressing::foliage::Lean,
    plant: &mercs_dressing::scatter::carpet::FoliagePlant,
    origin: [f64; 3],
    floor: &dyn Fn(f64, f64) -> f64,
    bytes: &mut Vec<u8>,
) -> Option<super::support::Contact> {
    let slot = library.slot(plant.kind, plant.variant)?;
    let [x, z] = plant.at;
    let began = Instant::now();
    let masked = carpet.masked(x, z, plant.gate);
    charge(1, began);
    if masked {
        return None;
    }
    let began = Instant::now();
    let contact = carpet.contact(floor, x, z);
    charge(3, began);
    let contact = contact?;
    let turn = |radians: f32| -> u8 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            (f64::from(radians) / std::f64::consts::TAU * 256.0).rem_euclid(256.0) as u8
        }
    };
    #[allow(clippy::cast_possible_truncation)]
    let at = [
        (x - origin[0]) as f32,
        (contact.height - origin[1]) as f32,
        (z - origin[2]) as f32,
    ];
    for f in at {
        bytes.extend_from_slice(&f.to_le_bytes());
    }
    bytes.extend_from_slice(&(plant.height * 100.0).to_le_bytes());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let wider = (plant.wider * 32.0).clamp(1.0, 255.0) as u8;
    bytes.extend_from_slice(&[turn(plant.yaw), slot, turn(plant.phase), wider]);
    #[allow(clippy::cast_possible_truncation)]
    let signed = |n: f64| (n.clamp(-1.0, 1.0) * 127.0).round() as i8;
    // The ground's normal, then how far the plant's axis and its foot's
    // plane turn with it: both 0 under `MERCS_FOLIAGE_LEAN=off`, the two
    // spare bytes as they were.
    let [axis, foot] = lean.of(plant.kind);
    bytes.extend_from_slice(&[
        signed(contact.normal[0]).to_le_bytes()[0],
        signed(contact.normal[2]).to_le_bytes()[0],
        signed(f64::from(axis).clamp(0.0, 1.0)).to_le_bytes()[0],
        signed(f64::from(foot).clamp(0.0, 1.0)).to_le_bytes()[0],
    ]);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let tone = plant
        .tone
        .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let dry = (plant.dry.clamp(0.0, 1.0) * 255.0).round() as u8;
    bytes.extend_from_slice(&[tone[0], tone[1], tone[2], dry]);
    bytes.extend_from_slice(&[0; 4]);
    Some(contact)
}

/// `MERCS_FOLIAGE_LEAN_TRACE=<degrees>`: the slope past which a cell made
/// prints its steepest plant, read once.
fn lean_trace() -> Option<f64> {
    static TRACE: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *TRACE.get_or_init(|| {
        std::env::var(mercs_dressing::foliage::LEAN_TRACE_LEVER)
            .ok()
            .and_then(|v| v.trim().parse().ok())
    })
}

/// Class `class`'s cell `(i, j)` made: its plants masked, stood and packed.
/// The relief's vertices under it are read once each (the drawn ground is
/// flat between them, and the relief's function costs about 27 µs a
/// vertex: asked three times a plant, out1's first view took 107 s).
fn make(shared: &Shared, class: usize, (i, j): (i64, i64), key: u64) -> Made {
    let carpet = &*shared.carpet;
    let side = FOLIAGE_CLASSES[class].cell;
    let began = Instant::now();
    let plants = carpet.generator().foliage_cell(class, i, j, shared.density);
    charge(0, began);
    #[allow(clippy::cast_precision_loss)]
    let (x0, z0) = (i as f64 * side, j as f64 * side);
    let corner = |a: i64, b: i64| -> f64 { shared.corner(a, b) };
    let floor = |a: f64, b: f64| -> f64 { surface_by(&corner, a, b) };
    let base = floor(x0 + side * 0.5, z0 + side * 0.5);
    let origin = [x0, base, z0];
    let mut bytes = Vec::with_capacity(plants.len() * FOLIAGE_PLANT_BYTES);
    let mut heights = Vec::with_capacity(plants.len());
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    let lean = mercs_dressing::foliage::lean();
    let over = LEANS_OVER.to_radians().cos();
    // The plants on a slope and those of them on a sheet, and the steepest.
    let (mut sloped, mut sheets) = (0u64, 0u64);
    let mut steepest: Option<([f64; 2], super::support::Contact)> = None;
    for plant in &plants {
        let stood = pack(
            carpet,
            &shared.library,
            &lean,
            plant,
            origin,
            &floor,
            &mut bytes,
        );
        if let Some(ground) = stood {
            heights.push(plant.height * 100.0);
            low = low.min(ground.height);
            high = high.max(ground.height);
            if ground.normal[1] < over {
                sloped += 1;
                sheets += u64::from(ground.sheet);
            }
            if steepest.is_none_or(|(_, s)| ground.normal[1] < s.normal[1]) {
                steepest = Some((plant.at, ground));
            }
        }
    }
    STOOD[0].fetch_add(heights.len() as u64, Ordering::Relaxed);
    STOOD[1].fetch_add(sloped, Ordering::Relaxed);
    STOOD[2].fetch_add(sheets, Ordering::Relaxed);
    if let (Some(least), Some(([x, z], ground))) = (lean_trace(), steepest) {
        let degrees = ground.normal[1].clamp(-1.0, 1.0).acos().to_degrees();
        if degrees > least {
            println!(
                "foliage lean: class {class} cell ({i}, {j}): {sloped} of {} plants over {LEANS_OVER} degrees ({sheets} on sheets); the steepest {degrees:.1} degrees at {x:.0}, {:.0}, {z:.0}, its ground's normal {:.3}, {:.3}, {:.3}{}",
                heights.len(),
                ground.height,
                ground.normal[0],
                ground.normal[1],
                ground.normal[2],
                if ground.sheet {
                    ", a sheet"
                } else {
                    ", the relief"
                },
            );
        }
    }
    if heights.is_empty() {
        (low, high) = (base, base);
    }
    Made {
        key,
        bytes,
        heights,
        origin,
        low,
        high,
        born: None,
    }
}

/// **The foliage's cells for one view**, handed to `device`: the library
/// the first time, then the cells within each class's reach of the camera
/// and in the view, each with the count of its plants tall enough to be
/// seen from its nearest point. The cells still to be made are asked of
/// the makers, nearest first; a view waits only for a cell within
/// [`WAIT_WITHIN`] of the camera (a map's first view, or a cut), and
/// cells well past their reach are let go.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn draw(
    carpet: &Arc<Carpet>,
    props: &[PropDraw],
    meshes: &[OwnedMesh],
    cells: &mut Cells,
    worn: &mut super::wear::Worn,
    key: u64,
    device: &mut dyn Device,
    frame: &ResidentWorldFrame<'_>,
    wind: Wind,
    view: &View<'_>,
) {
    // How far a plant stands over its height and how many stand, by the
    // quality level and the lever, and whether the level draws the plants'
    // shadows.
    let look = super::foliage_look();
    let (stands, shadows, _) = level_share();
    let shadows = shadows && mercs_dressing::foliage::shadows_chosen();
    // The row's distance: the whole reach's share, and each class's.
    let distance = f64::from(crate::graphics_settings::foliage_distance()) / 100.0;
    let per_height = PER_HEIGHT * reach_share(distance) * f64::from(look.reach);
    let far_of = |class: f64| look.far_of(class_share(class, distance), distance);
    let pixels = if look.pixels == Look::BUILT.pixels {
        pixels_at(distance)
    } else {
        look.pixels
    };
    let density = carpet.density() * stands;
    if cells.key != Some(key) {
        let stale: Vec<u64> = cells.cells.values().map(|c| c.key).collect();
        device.forget_foliage(&stale);
        let next = cells.next + 1_000_000;
        *cells = Cells {
            key: Some(key),
            density,
            library: Library::build(carpet, props, meshes).map(Arc::new),
            next,
            ..Cells::default()
        };
    }
    // A change of the level's or the Options' density makes the cells
    // again: their plants were stood at the old one.
    #[allow(clippy::float_cmp)]
    if cells.density != density {
        let stale: Vec<u64> = cells.cells.values().map(|c| c.key).collect();
        device.forget_foliage(&stale);
        cells.cells.clear();
        cells.makers = None;
        cells.next += 1_000_000;
        cells.density = density;
    }
    let Some(library) = cells.library.clone() else {
        return;
    };
    // **The device let the foliage go** (the owner's co-op pass 6: a
    // guest flew with no plants): its pipelines are made beside the
    // dressing set it holds, and a set handed after them (the roof tiers'
    // first, the whole dressing a moment later, when the dressing is made
    // after the flight's first frame) drops them. Handed again; the cells
    // come back from their plants, which every frame passes.
    if cells.uploaded && !device.holds_foliage() {
        println!("foliage: the device let it go with a later dressing set; handed again");
        cells.uploaded = false;
    }
    if !cells.uploaded {
        cells.uploaded = device.upload_foliage(&FoliageLibrary {
            corners: &library.corners,
            material: library.material,
        });
        if !cells.uploaded {
            // A device that draws none (the software rasteriser).
            cells.library = None;
            return;
        }
        // The device's wear is blank again.
        worn.forget_plants();
    }
    // What the cover has been through (ADR 0209 sections 10 to 12): the
    // frame's upkeep, and the slots it changed written.
    worn.upkeep(view.seconds, view.camera_eye);
    let slots = worn.plants();
    if !slots.is_empty() {
        device.set_foliage_wear(&slots);
    }
    let next = cells.next;
    let makers = cells
        .makers
        .get_or_insert_with(|| Makers::start(carpet.clone(), library.clone(), density, next));
    let [ex, _, ez] = view.camera_eye;
    // The cells within reach, nearest first (the buffer kept under
    // `LIST_LEVER`).
    let lean = list_lean();
    let mut wanted: Vec<(CellId, f64)> = if lean {
        std::mem::take(&mut cells.wanted)
    } else {
        Vec::new()
    };
    wanted.clear();
    let mut reaches = [0.0f64; CLASSES];
    for (class, c) in FOLIAGE_CLASSES.iter().enumerate() {
        // The class's tallest plant's reach, held to the frame's limit.
        let reach = (c.tallest * 100.0 * per_height * far_of(c.far)).min(view.limit);
        reaches[class] = reach;
        #[allow(clippy::cast_possible_truncation)]
        let span =
            |v: f64| ((v - reach) / c.cell).floor() as i64..=((v + reach) / c.cell).floor() as i64;
        for i in span(ex) {
            for j in span(ez) {
                #[allow(clippy::cast_precision_loss)]
                let (x0, z0) = (i as f64 * c.cell, j as f64 * c.cell);
                let dx = (x0 - ex).max(ex - x0 - c.cell).max(0.0);
                let dz = (z0 - ez).max(ez - z0 - c.cell).max(0.0);
                let near = dx.hypot(dz);
                if near < reach {
                    #[allow(clippy::cast_possible_truncation)]
                    wanted.push(((class as u8, i, j), near));
                }
            }
        }
    }
    wanted.sort_by(|a, b| a.1.total_cmp(&b.1));
    if crate::lit_split::on() {
        #[allow(clippy::cast_precision_loss)]
        crate::lit_split::tally("n: foliage cells wanted", wanted.len() as f64);
    }
    // What the makers finished, and what they are asked for next.
    let mut made = 0u64;
    let first = cells.cells.is_empty();
    // A late cell came at the view before this one, at the latest.
    let came = cells
        .seen
        .map_or(view.seconds, |seen| seen.min(view.seconds));
    cells.seen = Some(view.seconds);
    let mut take = |cells: &mut CellMap, (id, mut cell): (CellId, Made), late: bool| {
        cell.born = late.then_some(came);
        // Out of the wanted list and the taken set under one lock: between
        // the two a maker would find it wanted and untaken, and make it
        // again.
        if let Ok(mut queue) = makers.shared.queue.lock() {
            queue.wanted.retain(|w| *w != id);
            queue.taken.remove(&id);
        }
        cells.insert(id, cell);
        made += 1;
    };
    while let Ok(done) = makers.done.try_recv() {
        take(&mut cells.cells, done, !first);
    }
    let missing = |cells: &CellMap| -> Vec<CellId> {
        wanted
            .iter()
            .filter(|(id, _)| !cells.contains_key(id))
            .map(|(id, _)| *id)
            .collect()
    };
    if lean {
        // The makers' list replaced, and they woken, only when the missing
        // cells changed: a cell taken leaves the list as it is taken, so
        // otherwise nothing a waiting maker could take has appeared.
        let mut missing = std::mem::take(&mut cells.missing);
        missing.clear();
        missing.extend(
            wanted
                .iter()
                .filter(|(id, _)| !cells.cells.contains_key(id))
                .map(|(id, _)| *id),
        );
        let changed = makers.shared.queue.lock().is_ok_and(|mut queue| {
            // A cell a maker holds is neither made nor missing: it stays taken.
            let changed = queue.wanted != missing;
            if changed {
                queue.wanted.clone_from(&missing);
            }
            changed
        });
        if changed {
            makers.shared.wake.notify_all();
        }
        cells.missing = missing;
    } else {
        if let Ok(mut queue) = makers.shared.queue.lock() {
            // A cell a maker holds is neither made nor missing: it stays taken.
            queue.wanted = missing(&cells.cells);
        }
        makers.shared.wake.notify_all();
    }
    // A cell this near the camera is waited for: a map's first view, or a
    // cut. A walk's cells are made at their reach, long before: so never
    // one past half its class's reach (Low's reaches are short of
    // `WAIT_WITHIN`, and a walk there waited a few milliseconds a cell).
    let began = Instant::now();
    let mut waited = false;
    while wanted
        .iter()
        .take_while(|(_, near)| *near < WAIT_WITHIN)
        .any(|(id, near)| *near < reaches[usize::from(id.0)] * 0.5 && !cells.cells.contains_key(id))
        && began.elapsed() < WAIT_MOST
    {
        waited = true;
        match makers.done.recv_timeout(Duration::from_millis(20)) {
            Ok(done) => take(&mut cells.cells, done, false),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let spent = began.elapsed();
    // The cells in view.
    let [vx, vy, vz] = view.view_eye;
    let mut drawn: Vec<FoliageCell<'_>> = Vec::new();
    let mut plants = 0u64;
    for (id, near) in &wanted {
        let Some(cell) = cells.cells.get(id) else {
            continue;
        };
        if cell.heights.is_empty() {
            continue;
        }
        let class = usize::from(id.0);
        let side = FOLIAGE_CLASSES[class].cell;
        // Its box about the view's eye, a plant's height and reach over it.
        let low = [
            cell.origin[0] - vx - 300.0,
            cell.low - vy - 50.0,
            cell.origin[2] - vz - 300.0,
        ];
        let high = [
            cell.origin[0] + side - vx + 300.0,
            cell.high - vy + 200.0,
            cell.origin[2] + side - vz + 300.0,
        ];
        if outside(view.planes, low, high) {
            continue;
        }
        // The plants tall enough to stand at the cell's nearest point.
        #[allow(clippy::cast_possible_truncation)]
        let over = per_height * far_of(FOLIAGE_CLASSES[class].far);
        #[allow(clippy::cast_possible_truncation)]
        let least = (*near / over) as f32;
        let count = cell.heights.partition_point(|h| *h > least);
        if count == 0 {
            continue;
        }
        plants += count as u64;
        let level = usize::from(*near >= FINE);
        let (first, stride) = library.regions[level][class];
        #[allow(clippy::cast_possible_truncation)]
        drawn.push(FoliageCell {
            key: cell.key,
            plants: &cell.bytes,
            count: count as u32,
            first,
            stride,
            per_height: [(over * 0.8) as f32, over as f32],
            grown: cell.born.map_or(1.0, |born| {
                let t = (((view.seconds - born) / GROW) as f32).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            }),
            origin: [
                (cell.origin[0] - vx) as f32,
                (cell.origin[1] - vy) as f32,
                (cell.origin[2] - vz) as f32,
            ],
            level: u8::from(*near >= FINE),
            reach: [(reaches[class] * 0.85) as f32, reaches[class] as f32],
            // A plant's shadow is gone by three tenths of its reach
            // (`foliage.wgsl`'s `SHADOW_REACH`), so a cell past that of
            // its class's draws none.
            shadows: shadows && *near < reaches[class] * SHADOW_REACH,
            window: [
                cell.origin[0].rem_euclid(mercs_dressing::foliage::WRAP) as f32,
                cell.origin[2].rem_euclid(mercs_dressing::foliage::WRAP) as f32,
            ],
        });
    }
    #[allow(clippy::cast_possible_truncation)]
    let terms = FoliageTerms {
        pixels,
        morph: [(FINE * 0.6) as f32, FINE as f32],
        ground: view.ground,
        root: look.root,
        shadow: look.shadow,
        sway: look.sway,
        wear: worn.terms(view.seconds),
    };
    if !drawn.is_empty() {
        device.draw_foliage(frame, wind, &terms, &drawn);
    }
    let cells_drawn = drawn.len() as u64;
    drop(drawn);
    if lean {
        cells.wanted = wanted;
    }
    // Cells two of their own sides past their reach are let go.
    let mut gone = Vec::new();
    cells.cells.retain(|id, cell| {
        let class = usize::from(id.0);
        let side = FOLIAGE_CLASSES[class].cell;
        let dx = (cell.origin[0] - ex)
            .max(ex - cell.origin[0] - side)
            .max(0.0);
        let dz = (cell.origin[2] - ez)
            .max(ez - cell.origin[2] - side)
            .max(0.0);
        let keep = dx.hypot(dz) < reaches[class] + 2.0 * side;
        if !keep {
            gone.push(cell.key);
        }
        keep
    });
    if !gone.is_empty() {
        device.forget_foliage(&gone);
    }
    #[allow(clippy::cast_possible_truncation)]
    {
        let t = &mut cells.tally;
        *t = [
            t[0] + 1,
            t[1] + plants,
            t[2] + cells_drawn,
            t[3] + made,
            t[4] + if waited { spent.as_micros() as u64 } else { 0 },
            t[5] + u64::from(waited),
        ];
    }
    if waited {
        println!(
            "foliage: a view waited {:.1} ms for the cells within {} m of the camera (and half their reach)",
            spent.as_secs_f64() * 1000.0,
            WAIT_WITHIN / 100.0
        );
    }
}

/// **The cover field's table as the ground's window holds it** (ADR 0209
/// section 1): the bake's blocks, each its texels and their levels down to
/// one, the field in every channel. Handed once; the ground's shader reads
/// it where the carpet's bake would be.
pub(super) fn field_blocks() -> Vec<([u32; 2], Vec<u8>)> {
    use mercs_render::device::{PLANT_SHADE_BLOCK as BLOCK, PLANT_SHADE_SIDE as SIDE};
    let table = mercs_dressing::foliage::texels();
    let (block, side) = (BLOCK as usize, SIDE as usize);
    let mut out = Vec::with_capacity((side / block) * (side / block));
    for by in 0..side / block {
        for bx in 0..side / block {
            let mut level: Vec<u8> = (0..block)
                .flat_map(|y| {
                    let row = (by * block + y) * side + bx * block;
                    table[row..row + block].iter().copied()
                })
                .collect();
            let mut bytes = Vec::with_capacity(block * block * 4 * 4 / 3 + 4);
            let mut across = block;
            loop {
                for v in &level {
                    // The field alone: nothing bare, nothing charred
                    // (`mercs_dressing::wear` lays its blocks out the same).
                    bytes.extend_from_slice(&[*v, 0, 0, 255]);
                }
                if across == 1 {
                    break;
                }
                let half = across / 2;
                let mut next = Vec::with_capacity(half * half);
                for y in 0..half {
                    for x in 0..half {
                        let at = |dx: usize, dy: usize| {
                            u32::from(level[(y * 2 + dy) * across + x * 2 + dx])
                        };
                        #[allow(clippy::cast_possible_truncation)]
                        next.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                    }
                }
                level = next;
                across = half;
            }
            #[allow(clippy::cast_possible_truncation)]
            out.push(([(bx * block) as u32, (by * block) as u32], bytes));
        }
    }
    out
}

/// **The foliage's look** (`MERCS_FOLIAGE_TUNE`): the height on screen
/// (pixels) a plant is nothing at and whole at, the root's share of its
/// height drawn in the ground's colour, its shadow's strength and its
/// tip's sway over its height. Looks, not derivations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Look {
    pub pixels: [f32; 2],
    pub root: f32,
    pub shadow: f32,
    pub sway: f32,
    /// The reach over the built ([`PER_HEIGHT`]).
    pub reach: f32,
    /// Whether a class of low plants stands a shorter way than the tallest
    /// (`FoliageClass::far`), as built; without it every class stands as
    /// far as the tallest, for its height.
    pub classes: bool,
}

impl Look {
    pub const BUILT: Look = Look {
        pixels: [2.2, 3.2],
        root: 0.3,
        shadow: 0.42,
        sway: 0.05,
        reach: 1.0,
        classes: true,
    };

    /// A class's share of the reach under this look: `class`, the row's
    /// ([`class_share`]), or with the lever's `classes=0` every class to
    /// the row's whole distance (1 where that is nearer than built).
    pub fn far_of(self, class: f64, distance: f64) -> f64 {
        if self.classes {
            class
        } else {
            distance.max(1.0)
        }
    }

    /// The look with the lever's words over it (`pixels=a:b`, `root=`,
    /// `shadow=`, `sway=`, `reach=`, `classes=0|1`); the rest are the
    /// ground's.
    pub fn with(mut self, text: &str) -> Look {
        for part in text.split(',') {
            let Some((key, value)) = part.split_once('=') else {
                continue;
            };
            let n: Vec<f32> = value
                .split(':')
                .filter_map(|v| v.trim().parse().ok())
                .collect();
            match (key.trim(), n.as_slice()) {
                ("pixels", [a, b]) if b > a => self.pixels = [*a, *b],
                ("root", [a]) => self.root = a.clamp(0.0, 1.0),
                ("shadow", [a]) => self.shadow = a.clamp(0.0, 1.0),
                ("sway", [a]) => self.sway = a.max(0.0),
                ("reach", [a]) => self.reach = a.clamp(0.1, 4.0),
                ("classes", [a]) => self.classes = *a > 0.5,
                _ => {}
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The cards drawn through the quads' pattern are the triangles as
    /// they were**: every triangle's three corners, in their order and in
    /// its place, and nothing else but the lone triangles' cards' second
    /// triangles, which have no area (two corners the same).
    #[test]
    fn a_slots_cards_draw_its_triangles() {
        let per = FOLIAGE_CORNER_FLOATS;
        #[allow(clippy::cast_precision_loss)]
        let point = |n: usize| -> Vec<f32> { (0..per).map(|k| (n * 100 + k) as f32).collect() };
        // Two cards in `Mesh::quad`'s order, a lone triangle between them,
        // and two triangles that share two corners but not as a card does.
        let order = [
            [1, 2, 3],
            [1, 3, 4],
            [5, 6, 7],
            [8, 9, 10],
            [8, 10, 11],
            [12, 13, 14],
            [15, 14, 16],
        ];
        let corners: Vec<f32> = order.iter().flatten().flat_map(|&n| point(n)).collect();
        let quads = as_quads(&corners);
        assert_eq!(quads.len() % (4 * per), 0);
        #[allow(clippy::cast_possible_truncation)]
        let pattern = crate::hardware::foliage::quad_pattern((quads.len() / per / 4) as u32);
        let corner = |i: u32| &quads[i as usize * per..(i as usize + 1) * per];
        let drawn: Vec<f32> = pattern
            .chunks_exact(3)
            .filter(|t| corner(t[1]) != corner(t[2]))
            .flat_map(|t| t.iter().flat_map(|&i| corner(i).to_vec()))
            .collect();
        assert_eq!(drawn, corners);
        // Two cards of four corners and three lone triangles' cards.
        assert_eq!(quads.len() / per, 5 * 4);
        assert!(as_quads(&[]).is_empty());
    }

    /// **Every plant is drawn whole at every distance** unless the lever
    /// says otherwise, and a whole level's corners morph onto themselves:
    /// place, sway and mapping.
    #[test]
    fn the_big_plants_are_drawn_whole() {
        assert_eq!(whole_classes(None), [true; CLASSES]);
        assert_eq!(whole_classes(Some("  ")), [true; CLASSES]);
        assert_eq!(whole_classes(Some("off")), [false; CLASSES]);
        assert_eq!(whole_classes(Some("2,3")), [false, false, true, true]);
        assert_eq!(whole_classes(Some("1, 2,3")), [false, true, true, true]);
        assert_eq!(whole_classes(Some("9")), [false; CLASSES]);
        let corner: Vec<f32> = (0u8..24).map(f32::from).collect();
        assert_eq!(corner.len(), 2 * FOLIAGE_CORNER_FLOATS);
        let whole = unmorphed(corner.clone());
        for (was, now) in corner
            .chunks_exact(FOLIAGE_CORNER_FLOATS)
            .zip(whole.chunks_exact(FOLIAGE_CORNER_FLOATS))
        {
            assert_eq!(now[..4], was[..4], "its own place and sway are kept");
            assert_eq!(now[4..8], was[..4], "the morph's target is itself");
            assert_eq!(now[8..10], was[8..10], "its own mapping is kept");
            assert_eq!(now[10..12], was[8..10], "the morph's mapping is its own");
        }
    }

    /// Up to the reach as first built a class keeps its own share and the
    /// whole reach is scaled: Low's 0.3 and Medium's 0.75 are to the bit
    /// what they were as shares of a level. Past it every class comes to
    /// one reach: 1.5 times the built by 1.5, and the row's own from there.
    #[test]
    #[allow(clippy::float_cmp)]
    fn a_class_keeps_its_share_to_the_built_reach_and_joins_the_rest_past_it() {
        let tufts = FOLIAGE_CLASSES[0].far;
        assert_eq!(tufts, 0.65);
        for v in [0.3, 0.75, 1.0] {
            assert_eq!(reach_share(v), v);
            for class in FOLIAGE_CLASSES {
                assert_eq!(class_share(class.far, v), class.far);
            }
            // The arithmetic before the row: PER_HEIGHT * share * far.
            assert_eq!(
                PER_HEIGHT * reach_share(v) * class_share(tufts, v),
                PER_HEIGHT * v * tufts
            );
            assert_eq!(pixels_at(v), Look::BUILT.pixels);
        }
        for v in [1.5, 2.0, 4.0] {
            assert_eq!(reach_share(v), 1.0);
            for class in FOLIAGE_CLASSES {
                assert_eq!(class_share(class.far, v), v);
            }
        }
        // Between, each class climbs from its own share, the low ones
        // fastest, and none stands nearer than at a lower setting.
        let mut last = [0.0f64; 4];
        for step in 0..=60 {
            let v = 1.0 + f64::from(step) * 0.05;
            for (k, class) in FOLIAGE_CLASSES.iter().enumerate() {
                let share = reach_share(v) * class_share(class.far, v);
                assert!(share >= last[k], "class {k} at {v}");
                last[k] = share;
            }
        }
        // What a tuft's sink is seen at, at 1080 lines and 60 degrees
        // (935 pixels a height over a distance): 4.6 pixels as built,
        // 2.0 at 150 percent, 1.5 at 200.
        let pixels = |percent: u16| 935.3 / (tuft_stands_to(percent, 1.0));
        assert!((pixels(100) - 4.61).abs() < 0.01, "{}", pixels(100));
        assert!((pixels(150) - 2.0).abs() < 0.01, "{}", pixels(150));
        assert!((pixels(200) - 1.5).abs() < 0.01, "{}", pixels(200));
        // And the vertex stage's own sink stays under that size, so the
        // farther reach is not cut short by it.
        for percent in [150u16, 200, 300, 400] {
            let [nothing, whole] = pixels_at(f64::from(percent) / 100.0);
            assert!(nothing > 0.0 && nothing < whole);
            assert!(
                f64::from(whole) <= pixels(percent) * 1.21,
                "{percent}: {whole}"
            );
        }
        // The lever's `classes=0` stands every class to the row's whole
        // distance, and never nearer than built.
        let whole = Look {
            classes: false,
            ..Look::BUILT
        };
        assert_eq!(whole.far_of(class_share(tufts, 0.75), 0.75), 1.0);
        assert_eq!(whole.far_of(class_share(tufts, 2.0), 2.0), 2.0);
        assert_eq!(Look::BUILT.far_of(class_share(tufts, 1.0), 1.0), tufts);
    }
}
