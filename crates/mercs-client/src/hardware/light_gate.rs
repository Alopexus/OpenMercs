//! **A point light reaches a whole mesh or none of it** (task N04, ADR 0045).
//!
//! The original's lighting pass (16-bit `mercsw.dll`, `0x1002EC0A`, its
//! dynamic loops `0x1002F1C9` and `0x1002F359`) asks once per drawn mesh
//! whether a light's box (its centre `±` the half side at `+0x30`) holds
//! **any vertex of the mesh** (`0x1002EA96`), and if it does, adds the
//! light to **every** vertex of it, by the cosine to the light where that
//! is positive, with no box per vertex and no falloff. The stage built here
//! tests the box against each face's centre instead, which is the same on a
//! small model and is not on a remade sheet: a 216,000-triangle canyon wall
//! three kilometres long is lit in a box-shaped patch, its edge toothed by
//! the triangles, which is the "geometric shadow" the owner saw on
//! `sig2scn1`'s slopes.
//!
//! So under the Enhanced variant a remade sheet's draw (a geomorph or smooth
//! sheet, whose morph is at least one) carries the lights that reach its
//! mesh as a mask, and the shader lights all of it by them. "Holds a
//! vertex" is answered conservatively from boxes: every [`BLOCK_FACES`]
//! consecutive faces (never across two coordinate origins) keep the box of
//! their corners as uploaded, every [`SUPER_BLOCKS`] blocks the box of
//! theirs, and a light reaches a draw when its box meets a block's box
//! placed by the draw's rows. Off (`MERCS_LIGHT_GATE=face`) leaves every
//! draw's mask empty and the shader's test is the stage's, as before.
//!
//! **The archive's geometry too** (wave 5, D5, the owner's Q9: "Yes it
//! should"): under the Enhanced variant every ordinary draw (morph under
//! one: the archive's faces, the original sheets, remade structures) is
//! gated the same way, its word `z` set, and the shader lights its faces
//! by the marked lights **per fragment** wherever the face's light was the
//! vertex stage's (a flat face, or an image with no material), by the
//! positive cosine, under the falloff by the fragment's own distance. So a
//! long original face, a road strip lit at its centre, no longer lights or
//! goes out whole. A draw never spans two of the world's chunks, each a
//! placement or a run no placement claims, so a draw is a placement's mesh
//! or such a run; a run that spans several models is gated as one mesh,
//! which under the original's box lights all of it, and under the falloff
//! does not matter, the light's sphere bounding it at the fragment.
//! `MERCS_LIGHT_GATE=sheets` gates the remade sheets alone, as N04 built it.

use mercs_render::device::ResidentWorldDraw;
use mercs_render::math::Vec3;
use mercs_render::raster::PointLight;
use std::ops::Range;

/// The lever, and its words: `mesh` (the default: the remade sheets and
/// every ordinary draw), `sheets` (the remade sheets alone, N04's) or
/// `face` (none).
pub const LEVER: &str = "MERCS_LIGHT_GATE";

/// How many consecutive faces share one box.
pub const BLOCK_FACES: u32 = 64;

/// How many blocks share one coarser box, tested first.
pub const SUPER_BLOCKS: usize = 64;

/// Whether a `MERCS_LIGHT_GATE` word asks for the mesh gate.
#[must_use]
pub fn meshes_of(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("face" | "faces" | "off" | "0")
    )
}

/// [`meshes_of`] the environment's word.
#[must_use]
pub fn meshes() -> bool {
    meshes_of(std::env::var(LEVER).ok().as_deref())
}

/// Whether a `MERCS_LIGHT_GATE` word gates the ordinary draws as well as
/// the remade sheets (Q9): every word [`meshes_of`] takes but `sheets`.
#[must_use]
pub fn ordinary_of(word: Option<&str>) -> bool {
    meshes_of(word)
        && !matches!(
            word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
            Some("sheets" | "sheet")
        )
}

/// [`ordinary_of`] the environment's word, read once.
#[must_use]
pub fn ordinary() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| ordinary_of(std::env::var(LEVER).ok().as_deref()))
}

/// An axis-aligned box: the least corner, then the greatest.
type Aabb = [[f32; 3]; 2];

fn grown(b: &mut Aabb, p: [f32; 3]) {
    for i in 0..3 {
        b[0][i] = b[0][i].min(p[i]);
        b[1][i] = b[1][i].max(p[i]);
    }
}

fn joined(a: &Aabb, b: &Aabb) -> Aabb {
    let mut out = *a;
    grown(&mut out, b[0]);
    grown(&mut out, b[1]);
    out
}

const EMPTY: Aabb = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];

/// **The faces' boxes**, as the world's meshes are built.
#[derive(Debug, Default, Clone)]
pub struct Bounds {
    /// Each block's first face, ascending.
    starts: Vec<u32>,
    boxes: Vec<Aabb>,
    supers: Vec<Aabb>,
    /// The open block's coordinate origin, as the builder names it.
    origin: Option<[u64; 3]>,
}

impl Bounds {
    /// Face `face`'s corners, in its chunk's coordinates about `origin`.
    pub fn add(
        &mut self,
        face: u32,
        origin: [f64; 3],
        corners: impl IntoIterator<Item = [f32; 3]>,
    ) {
        let key = origin.map(f64::to_bits);
        let open = self.starts.last().copied();
        let fresh = match open {
            None => true,
            Some(start) => self.origin != Some(key) || face >= start + BLOCK_FACES,
        };
        if fresh {
            self.starts.push(face);
            self.boxes.push(EMPTY);
            self.origin = Some(key);
        }
        let last = self.boxes.last_mut().expect("a block is open");
        for p in corners {
            grown(last, p);
        }
    }

    /// Close the build: the coarser boxes.
    pub fn finish(&mut self) {
        self.supers = self
            .boxes
            .chunks(SUPER_BLOCKS)
            .map(|chunk| chunk.iter().fold(EMPTY, |a, b| joined(&a, b)))
            .collect();
    }

    /// How many blocks there are.
    #[must_use]
    pub fn blocks(&self) -> usize {
        self.boxes.len()
    }

    /// The blocks holding any face of `faces`.
    fn covering(&self, faces: &Range<u32>) -> Range<usize> {
        if faces.start >= faces.end {
            return 0..0;
        }
        let first = self
            .starts
            .partition_point(|&s| s <= faces.start)
            .saturating_sub(1);
        let end = self.starts.partition_point(|&s| s < faces.end);
        first..end.max(first)
    }

    /// **The lights that reach the mesh `faces`**, placed about the eye by
    /// `rows`: bit `i` for light `i` of `lights` (each its place about the
    /// eye and its box's half side), the first 32.
    #[must_use]
    pub fn mask(
        &self,
        faces: &Range<u32>,
        rows: &[[f32; 4]; 3],
        lights: &[([f64; 3], f32)],
    ) -> u32 {
        self.mask_counting(faces, rows, lights, stats_on())
    }

    /// [`Self::mask`], its box tests counted toward the gate's figures or
    /// not (the archive census below is not the gate's cost).
    fn mask_counting(
        &self,
        faces: &Range<u32>,
        rows: &[[f32; 4]; 3],
        lights: &[([f64; 3], f32)],
        counting: bool,
    ) -> u32 {
        let blocks = self.covering(faces);
        if blocks.is_empty() || self.supers.is_empty() {
            return 0;
        }
        let mut mask = 0u32;
        for (i, (at, half)) in lights.iter().take(32).enumerate() {
            let meets = |b: &Aabb| {
                if counting {
                    TESTS.with(|t| t.set(t.get() + 1));
                }
                meets(b, rows, *at, *half)
            };
            let first_super = blocks.start / SUPER_BLOCKS;
            let last_super = (blocks.end - 1) / SUPER_BLOCKS;
            let reaches = (first_super..=last_super).any(|s| {
                meets(&self.supers[s]) && {
                    let from = (s * SUPER_BLOCKS).max(blocks.start);
                    let to = ((s + 1) * SUPER_BLOCKS).min(blocks.end);
                    self.boxes[from..to].iter().any(meets)
                }
            });
            if reaches {
                mask |= 1 << i;
            }
        }
        mask
    }
}

/// **The gate's own cost, for measuring** (2026-10-12): with
/// `MERCS_LIGHT_GATE_STATS=1` each view's gate is timed and its box tests
/// counted, and every [`STATS_VIEWS`] views a line gives the means and the
/// worst view. Off, nothing is timed.
pub const STATS_LEVER: &str = "MERCS_LIGHT_GATE_STATS";

/// How many views each line of the gate's figures sums.
pub const STATS_VIEWS: u64 = 180;

/// Whether the gate's figures are kept ([`STATS_LEVER`]).
#[must_use]
pub fn stats_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var(STATS_LEVER).is_ok_and(|v| v.trim() == "1"))
}

thread_local! {
    /// Box tests since the view began, counted by [`Bounds::mask`].
    static TESTS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// **The archive census** (wave 5, D5), since the view began: the
    /// ordinary draws (morph under one: archive geometry, original sheets,
    /// remade structures), those a light's box meets by their blocks, and
    /// the faces in those. Counted only with the figures on and the gate
    /// `mesh`, which is when the lights are placed for it.
    static ARCHIVE: std::cell::Cell<[u64; 3]> = const { std::cell::Cell::new([0; 3]) };
}

/// Take the box tests counted since the last take.
pub fn take_tests() -> u64 {
    TESTS.with(|t| t.replace(0))
}

fn take_archive() -> [u64; 3] {
    ARCHIVE.with(|a| a.replace([0; 3]))
}

#[derive(Default)]
struct Tally {
    views: u64,
    lights: u64,
    gated: u64,
    tests: u64,
    reached: u64,
    seconds: f64,
    worst: f64,
    archive: [u64; 3],
}

static TALLY: std::sync::Mutex<Tally> = std::sync::Mutex::new(Tally {
    views: 0,
    lights: 0,
    gated: 0,
    tests: 0,
    reached: 0,
    seconds: 0.0,
    worst: 0.0,
    archive: [0; 3],
});

/// One view's gate: its lights, the draws it gated, the box tests, the
/// light bits set, and the time its gate took.
pub fn record(lights: usize, gated: u64, tests: u64, reached: u64, seconds: f64) {
    let Ok(mut t) = TALLY.lock() else {
        return;
    };
    t.views += 1;
    t.lights += lights as u64;
    t.gated += gated;
    t.tests += tests;
    t.reached += reached;
    t.seconds += seconds;
    t.worst = t.worst.max(seconds);
    let archive = take_archive();
    for (sum, more) in t.archive.iter_mut().zip(archive) {
        *sum += more;
    }
    if t.views >= STATS_VIEWS {
        say(&t);
        *t = Tally::default();
    }
}

fn say(t: &Tally) {
    let n = t.views.max(1) as f64;
    println!(
        "light gate: {} views: a view's lights {:.1}, gated draws {:.0}, box tests {:.0}, light bits set {:.1}; {:.3} ms a view, worst {:.3}; ordinary draws {:.0}, reached by a light {:.1}, their faces {:.0}",
        t.views,
        t.lights as f64 / n,
        t.gated as f64 / n,
        t.tests as f64 / n,
        t.reached as f64 / n,
        t.seconds * 1e3 / n,
        t.worst * 1e3,
        t.archive[0] as f64 / n,
        t.archive[1] as f64 / n,
        t.archive[2] as f64 / n,
    );
}

/// **The figures so far**, for a run shorter than [`STATS_VIEWS`] views (a
/// probe's): the line for the views since the last, if there were any.
pub fn flush() {
    let Ok(mut t) = TALLY.lock() else {
        return;
    };
    if t.views > 0 {
        say(&t);
        *t = Tally::default();
    }
}

/// The frame's first `most` lights about `eye`, the difference taken in
/// `f64` as the frame's block takes it, with their boxes' half sides.
#[must_use]
pub fn about_eye(lights: &[PointLight], eye: Vec3, most: usize) -> Vec<([f64; 3], f32)> {
    lights
        .iter()
        .take(most)
        .map(|light| {
            (
                [
                    f64::from(light.position.x) - f64::from(eye.x),
                    f64::from(light.position.y) - f64::from(eye.y),
                    f64::from(light.position.z) - f64::from(eye.z),
                ],
                light.radius,
            )
        })
        .collect()
}

/// **A draw's gate**, the shader's `Draw.gate`: `x` the lights that reach
/// its mesh, `y` one where the gate replaces the stage's per-face box (a
/// remade sheet's draw, its morph at least one, with the gate `on`, and an
/// ordinary draw's too unless the lever says `sheets`), `z` one on an
/// ordinary draw, whose faces lit at the vertex stage take the lights per
/// fragment instead; all zero elsewhere, which leaves the shader's
/// arithmetic as it was.
#[must_use]
pub fn gate(
    bounds: &Bounds,
    on: bool,
    draw: &ResidentWorldDraw,
    lights: &[([f64; 3], f32)],
) -> [u32; 4] {
    gate_with(bounds, on, ordinary(), draw, lights)
}

/// [`gate`] with the ordinary draws' part given (the lever's `sheets`
/// leaves it off).
#[must_use]
pub fn gate_with(
    bounds: &Bounds,
    on: bool,
    ordinary: bool,
    draw: &ResidentWorldDraw,
    lights: &[([f64; 3], f32)],
) -> [u32; 4] {
    if draw.morph < 1.0 && stats_on() {
        let reached = bounds.mask_counting(&draw.faces, &draw.rows, lights, false) != 0;
        let faces = u64::from(draw.faces.end.saturating_sub(draw.faces.start));
        ARCHIVE.with(|a| {
            let [draws, hit, held] = a.get();
            a.set([
                draws + 1,
                hit + u64::from(reached),
                held + if reached { faces } else { 0 },
            ]);
        });
    }
    if !on {
        return [0; 4];
    }
    if draw.morph < 1.0 {
        if !ordinary {
            return [0; 4];
        }
        return [bounds.mask(&draw.faces, &draw.rows, lights), 1, 1, 0];
    }
    [bounds.mask(&draw.faces, &draw.rows, lights), 1, 0, 0]
}

/// Whether the box `b`, placed by `rows` (`[linear | translation]`), meets
/// the light's box about `at` with half side `half`.
fn meets(b: &Aabb, rows: &[[f32; 4]; 3], at: [f64; 3], half: f32) -> bool {
    if b[0][0] > b[1][0] {
        return false;
    }
    let centre: [f64; 3] = std::array::from_fn(|j| (f64::from(b[0][j]) + f64::from(b[1][j])) / 2.0);
    let extent: [f64; 3] = std::array::from_fn(|j| (f64::from(b[1][j]) - f64::from(b[0][j])) / 2.0);
    (0..3).all(|i| {
        let r = rows[i].map(f64::from);
        let c = r[0] * centre[0] + r[1] * centre[1] + r[2] * centre[2] + r[3];
        let e = r[0].abs() * extent[0] + r[1].abs() * extent[1] + r[2].abs() * extent[2];
        (c - at[i]).abs() <= e + f64::from(half)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: [[f32; 4]; 3] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];

    /// A long wall of faces along `x`, each 10 units, one origin.
    fn wall(faces: u32) -> Bounds {
        let mut b = Bounds::default();
        for f in 0..faces {
            let x = f as f32 * 10.0;
            b.add(f, [0.0; 3], [[x, 0., 0.], [x + 10., 0., 0.], [x, 100., 0.]]);
        }
        b.finish();
        b
    }

    #[test]
    fn a_light_near_one_end_reaches_the_whole_mesh_and_a_far_one_none() {
        let b = wall(10_000);
        assert!(b.blocks() >= 10_000 / BLOCK_FACES as usize);
        let near = ([5.0, 50.0, 30.0], 50.0);
        let far = ([5.0, 50.0, 300.0], 50.0);
        assert_eq!(b.mask(&(0..10_000), &IDENTITY, &[near, far]), 0b01);
        // A range of faces 90 km along holds no face near the light.
        assert_eq!(
            b.mask(&(9_000..10_000), &IDENTITY, &[near]),
            0,
            "a different mesh"
        );
    }

    #[test]
    fn only_a_remade_sheets_draw_is_gated_and_only_with_the_lever() {
        let b = wall(64);
        let light = [([5.0, 50.0, 30.0], 50.0)];
        let draw = |morph: f32| ResidentWorldDraw {
            morph,
            faces: 0..64,
            rows: IDENTITY,
        };
        // N04's alone (`sheets`): an ordinary draw keeps the stage's
        // per-face box, all zero.
        assert_eq!(gate_with(&b, true, false, &draw(1.0), &light), [1, 1, 0, 0]);
        assert_eq!(gate_with(&b, true, false, &draw(1.6), &light), [1, 1, 0, 0]);
        assert_eq!(gate_with(&b, true, false, &draw(0.0), &light), [0; 4]);
        // Q9 (`mesh`): an ordinary draw is gated too, lit by the fragment.
        assert_eq!(gate_with(&b, true, true, &draw(0.0), &light), [1, 1, 1, 0]);
        assert_eq!(gate_with(&b, true, true, &draw(1.0), &light), [1, 1, 0, 0]);
        // Off (`face`, or the Classic variant): nothing.
        assert_eq!(gate_with(&b, false, true, &draw(1.0), &light), [0; 4]);
        assert_eq!(gate_with(&b, false, true, &draw(0.0), &light), [0; 4]);
        // Gated with no light reaching it: lit by none.
        assert_eq!(gate_with(&b, true, true, &draw(1.0), &[]), [0, 1, 0, 0]);
        assert_eq!(gate_with(&b, true, true, &draw(0.0), &[]), [0, 1, 1, 0]);
    }

    #[test]
    fn the_rows_place_the_boxes_about_the_eye() {
        let b = wall(64);
        // The wall moved 1000 along z, about the eye.
        let rows = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 1_000.]];
        let light = ([5.0, 50.0, 1_030.0], 50.0);
        assert_eq!(b.mask(&(0..64), &IDENTITY, &[light]), 0);
        assert_eq!(b.mask(&(0..64), &rows, &[light]), 1);
        // A reflection keeps the box.
        let mirror = [[-1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
        assert_eq!(b.mask(&(0..64), &mirror, &[([-5.0, 50.0, 30.0], 50.0)]), 1);
    }

    #[test]
    fn a_block_never_spans_two_origins() {
        let mut b = Bounds::default();
        b.add(0, [0.0; 3], [[0., 0., 0.]]);
        b.add(1, [0.0; 3], [[1., 0., 0.]]);
        b.add(2, [5.0, 0.0, 0.0], [[0., 0., 0.]]);
        b.finish();
        assert_eq!(b.blocks(), 2);
        assert_eq!(b.covering(&(2..3)), 1..2);
        assert_eq!(b.covering(&(0..2)), 0..1);
        assert_eq!(b.covering(&(1..3)), 0..2);
    }

    #[test]
    fn the_lever_reads_mesh_by_default() {
        assert!(meshes_of(None));
        assert!(meshes_of(Some("mesh")));
        assert!(!meshes_of(Some("face")));
        assert!(!meshes_of(Some(" Off ")));
        // The ordinary draws are gated by default and by `mesh`, not by
        // `sheets` (N04's alone) nor `face`.
        assert!(ordinary_of(None));
        assert!(ordinary_of(Some("mesh")));
        assert!(meshes_of(Some("sheets")) && !ordinary_of(Some(" Sheets ")));
        assert!(!ordinary_of(Some("face")));
    }
}
