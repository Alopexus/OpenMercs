//! **The props stood on their ground** (P5): the placement half of the
//! dressing's thread. The scatter's candidates, each stood on the support
//! ([`support::Ground::support`]) or dropped, a tuft's or shrub's larger
//! size kept where its footprint stays on its ground, the copies packed in
//! their cells, and the lean of every copy that follows its ground.
//!
//! **Every prop where it always stood**, made cheaper two ways (P5):
//!
//! - **Each relief height read once** ([`Corners`]): a ground sample is the
//!   simulation's surface ([`super::surface`]), three of the relief's
//!   heights at its tiles' vertices, and a support query takes fifty of
//!   them, nearly all at the same few vertices. The vertices' heights are
//!   kept as the surface rounds them, to `f32`, in a grid over the dressing
//!   area, each read from the relief the first time it is asked for; a
//!   vertex off the grid is read every time, as before.
//! - **On the machine's threads** ([`THREADS_LEVER`]): the support queries,
//!   the larger footprints and the leans over disjoint runs of the
//!   placements, merged back in their order. A query reads only the
//!   support and the relief, both shared and unchanged, so a run's answers
//!   are the same on any thread.
//!
//! Neither moves a prop: the digest ([`digest`]) of every copy and cell is
//! the launch base's on each scene and strength tested (the archive test
//! below).
//!
//! **The instrument**, [`PROFILE_LEVER`] (`MERCS_DRESSING_PROFILE=1`): each
//! phase's time on the machine it runs on, with its counts beside it (the
//! ground samples, the relief heights they read, the support's queries and
//! the triangles they test), so a phase's share is read within one run.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use mercs_dressing::scatter::{self, Layer, Placement, Scatter};

use super::{
    Cell, PropDraw, Standing, grid, layer_index, low_factor, mix, support, surface, surface_by,
};

/// `MERCS_DRESSING_PROFILE=1`: the placement's phases, timed and counted.
pub const PROFILE_LEVER: &str = "MERCS_DRESSING_PROFILE";

/// `MERCS_DRESSING_THREADS=<n>`: the threads the placement's queries run
/// on; `1` runs them on the dressing's own thread alone. Unset, the
/// machine's when the load waits for the props (`MERCS_DRESSING_WAIT`), and
/// the dressing's own thread alone when the flight starts bare, so a
/// flight's frames never share the machine with more than that one thread,
/// as before.
pub const THREADS_LEVER: &str = "MERCS_DRESSING_THREADS";

/// `MERCS_DRESSING_CORNERS=off`: every ground sample reads the relief's
/// three heights afresh, as before P5; an instrument, for the profile.
pub const CORNERS_LEVER: &str = "MERCS_DRESSING_CORNERS";

/// Whether [`PROFILE_LEVER`] asks for the placement's phases.
#[must_use]
pub fn profiling() -> bool {
    std::env::var(PROFILE_LEVER).is_ok_and(|v| matches!(v.trim(), "1" | "on" | "yes" | "true"))
}

/// The placement's threads: [`THREADS_LEVER`], or the machine's when the
/// load is `waiting` for the props and one otherwise.
#[must_use]
pub(super) fn threads(waiting: bool) -> usize {
    std::env::var(THREADS_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|n| *n > 0)
        .unwrap_or_else(|| {
            if waiting {
                std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
            } else {
                1
            }
        })
        .min(64)
}

/// Whether the vertices' heights are kept ([`CORNERS_LEVER`]).
fn corners_on() -> bool {
    !std::env::var(CORNERS_LEVER).is_ok_and(|v| matches!(v.trim(), "off" | "0" | "no" | "false"))
}

/// What the placement made.
pub(super) struct Placed {
    pub copies: Vec<Standing>,
    pub cells: Vec<Cell>,
    pub counts: BTreeMap<String, usize>,
}

/// A vertex not yet read.
const UNREAD: u32 = u32::MAX;
/// How far past the dressing area the grid reaches, world units: a
/// footprint's reach and the slope's one-unit steps, with room to spare.
const MARGIN: f64 = 4_000.0;
/// The most vertices the grid holds (48 MiB); a larger area keeps none.
const MOST_CORNERS: usize = 12 << 20;

/// **The relief's heights at its tiles' vertices, each read once**: what
/// [`super::surface`] reads at vertex `(i, j)` (the height at
/// `(i·TILE_STEP, j·TILE_STEP)`, rounded to `f32`), kept in a grid over the
/// dressing area the first time it is asked for. Threads may read one
/// vertex together; each stores the same bits.
pub(super) struct Corners<F> {
    height: F,
    low: [i64; 2],
    width: usize,
    rows: usize,
    heights: Vec<AtomicU32>,
    /// Vertices read from the relief, and asked for.
    read: AtomicU64,
}

impl<F: Fn(f64, f64) -> f64> Corners<F> {
    /// The grid over `area` and [`MARGIN`] past it, under `height`.
    pub fn over(height: F, area: &scatter::Area) -> Self {
        let step = mercs_sim::relief::TILE_STEP as f64;
        let low = [0, 1].map(|a| ((area.min[a] - MARGIN) / step).floor() as i64);
        let high = [0, 1].map(|a| ((area.max[a] + MARGIN) / step).ceil() as i64);
        let (width, rows) = (
            usize::try_from(high[0] - low[0] + 1).unwrap_or(0),
            usize::try_from(high[1] - low[1] + 1).unwrap_or(0),
        );
        let (width, rows) = match width.checked_mul(rows) {
            Some(n) if n <= MOST_CORNERS => (width, rows),
            _ => (0, 0),
        };
        Self {
            height,
            low,
            width,
            rows,
            heights: (0..width * rows).map(|_| AtomicU32::new(UNREAD)).collect(),
            read: AtomicU64::new(0),
        }
    }

    /// Vertex `(i, j)`'s height as the surface reads it.
    pub fn corner(&self, i: i64, j: i64) -> f64 {
        let (di, dj) = (i - self.low[0], j - self.low[1]);
        let slot = (usize::try_from(di).ok())
            .zip(usize::try_from(dj).ok())
            .filter(|&(di, dj)| di < self.width && dj < self.rows)
            .map(|(di, dj)| &self.heights[dj * self.width + di]);
        if let Some(slot) = slot {
            let bits = slot.load(Ordering::Relaxed);
            if bits != UNREAD {
                return f64::from(f32::from_bits(bits));
            }
            let height = self.read(i, j);
            slot.store(height.to_bits(), Ordering::Relaxed);
            return f64::from(height);
        }
        f64::from(self.read(i, j))
    }

    #[allow(clippy::cast_possible_truncation)]
    fn read(&self, i: i64, j: i64) -> f32 {
        self.read.fetch_add(1, Ordering::Relaxed);
        let step = mercs_sim::relief::TILE_STEP;
        (self.height)((i * step) as f64, (j * step) as f64) as f32
    }

    /// The vertices read from the relief so far.
    pub fn reads(&self) -> u64 {
        self.read.load(Ordering::Relaxed)
    }
}

/// What the work on the threads sampled: the ground samples and the time
/// they took, summed over the threads.
#[derive(Debug, Clone, Copy, Default)]
struct Sampled {
    samples: u64,
    nanos: u64,
}

impl std::ops::AddAssign for Sampled {
    fn add_assign(&mut self, other: Sampled) {
        self.samples += other.samples;
        self.nanos += other.nanos;
    }
}

/// A ground sample's function, shared by the threads.
type Floor<'a> = &'a (dyn Fn(f64, f64) -> f64 + Sync);

/// One item's work, given the run's ground samples.
type Work<'a, T, R> = &'a (dyn Fn(&dyn Fn(f64, f64) -> f64, &T) -> R + Sync);

/// **`work` over every item, on up to `threads` threads**: disjoint runs of
/// `items`, their answers back in the items' order. Each run's ground
/// samples go through `floor`, timed when `profile` asks. A run whose
/// thread cannot be made runs here.
fn across<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    profile: bool,
    floor: Floor<'_>,
    work: Work<'_, T, R>,
) -> (Vec<R>, Sampled) {
    let run = |part: &[T]| -> (Vec<R>, Sampled) {
        let samples = std::cell::Cell::new(0u64);
        let nanos = std::cell::Cell::new(0u64);
        let timed = |x: f64, z: f64| {
            if !profile {
                return floor(x, z);
            }
            let started = Instant::now();
            let h = floor(x, z);
            nanos.set(nanos.get() + started.elapsed().as_nanos() as u64);
            samples.set(samples.get() + 1);
            h
        };
        let answers = part.iter().map(|item| work(&timed, item)).collect();
        (
            answers,
            Sampled {
                samples: samples.get(),
                nanos: nanos.get(),
            },
        )
    };
    let per = items.len().div_ceil(threads.max(1)).max(1);
    if threads <= 1 || items.len() <= per {
        return run(items);
    }
    let parts: Vec<(Vec<R>, Sampled)> = std::thread::scope(|scope| {
        let run = &run;
        let handles: Vec<_> = items
            .chunks(per)
            .map(|part| {
                std::thread::Builder::new()
                    .name("dressing-place".to_owned())
                    .spawn_scoped(scope, move || run(part))
                    .map_err(|_| part)
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| match handle {
                Ok(handle) => handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
                Err(part) => run(part),
            })
            .collect()
    });
    let mut answers = Vec::with_capacity(items.len());
    let mut sampled = Sampled::default();
    for (part, counted) in parts {
        answers.extend(part);
        sampled += counted;
    }
    (answers, sampled)
}

/// What the instrument read at a phase's edge.
#[derive(Clone, Copy)]
struct Mark {
    at: Instant,
    sampled: Sampled,
    tally: support::Tally,
    reads: u64,
}

/// **The props' ground at `(x, z)`** (world units): the surface a prop's
/// foot finds there, the relief's or the floor's and any sheet over it, as
/// [`place`] reads it (without its cache of the relief's corners): what the
/// tumbleweeds' lanes are laid on (item 11).
pub(super) fn ground(
    relief: Option<&mercs_app::relief_install::TerrainRelief>,
    support: &support::Ground,
    x: f64,
    z: f64,
) -> f64 {
    let floor = |a: f64, b: f64| -> f64 {
        relief.map_or(0.0, |r| surface(&|i, j| r.relief.height(i, j), a, b))
    };
    support.at(&floor, x, z).height
}

/// **The placement**: `scatter`'s candidates over `area`, stood on
/// `support` over `relief` (the floor at zero without one), as copies of
/// `props` (`by_name` names them), grown by `low` ([`low_factor`]), its
/// queries on `threads` threads ([`threads`]).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn place(
    scatter: &Scatter,
    area: &scatter::Area,
    relief: Option<&mercs_app::relief_install::TerrainRelief>,
    support: &support::Ground,
    seed: u64,
    low: [f64; 2],
    props: &[PropDraw],
    by_name: &HashMap<&str, usize>,
    threads: usize,
) -> Placed {
    let profile = support.counting;
    let corners = relief
        .filter(|_| corners_on())
        .map(|r| Corners::over(|x: f64, z: f64| r.relief.height(x, z), area));
    let floor = |x: f64, z: f64| -> f64 {
        match (relief, &corners) {
            (None, _) => 0.0,
            (Some(_), Some(corners)) => surface_by(&|i, j| corners.corner(i, j), x, z),
            (Some(r), None) => surface(&|a, b| r.relief.height(a, b), x, z),
        }
    };
    let mut sampled = Sampled::default();
    let mark = |sampled: Sampled| Mark {
        at: Instant::now(),
        sampled,
        tally: support.tally(),
        reads: corners.as_ref().map_or(0, Corners::reads),
    };
    let mut phases: Vec<(&'static str, usize, Mark, Mark)> = Vec::new();

    let begun = mark(sampled);
    let mut placed = scatter.place(area, |_, _| 0.0);
    // **Nothing stands in a river** (item 11): a prop whose footprint
    // reaches the bed or its wet bank is not placed.
    if let Some(rivers) = relief.and_then(|r| r.relief.rivers()) {
        let before = placed.len();
        placed.retain(|p| !rivers.reaches(p.position[0], p.position[2], p.reach));
        println!(
            "dressing: {} kept out of the river's bed and wet banks",
            before - placed.len()
        );
    }
    let candidates = placed.len();
    let scattered = mark(sampled);
    phases.push(("scatter", candidates, begun, scattered));

    let (contacts, counted) = across(&placed, threads, profile, &floor, &|floor, p| {
        support.support(floor, p)
    });
    sampled += counted;
    // **The road's props** (ADR 0252, amendment): what would stand but for
    // a sheet's road, counted by layer and by centre or footprint; the same
    // under `MERCS_DRESSING_ROAD_PROPS=kept`, where they do stand.
    if support.has_road() {
        let (touching, _) = across(&placed, threads, false, &floor, &|floor, p| {
            support.road_only(floor, p)
        });
        let mut by_layer = [[0usize; 2]; 4];
        for (p, touch) in placed.iter().zip(&touching) {
            if let Some(centre) = touch {
                by_layer[layer_index(p.layer)][usize::from(*centre)] += 1;
            }
        }
        let all: usize = by_layer.iter().flatten().sum();
        println!(
            "dressing: road props: {all} of {candidates} would stand on a sheet's road ({}); {}",
            Layer::ALL
                .iter()
                .map(|l| {
                    let [edge, centre] = by_layer[layer_index(*l)];
                    format!(
                        "{} {}: {centre} on it, {edge} by its edge",
                        l.name(),
                        centre + edge
                    )
                })
                .collect::<Vec<_>>()
                .join("; "),
            if support.roads_kept {
                format!("{} = kept, they stand", support::ROAD_PROPS_LEVER)
            } else {
                format!(
                    "kept off it ({}=kept puts them back)",
                    support::ROAD_PROPS_LEVER
                )
            }
        );
    }
    let mut contacts = contacts.into_iter();
    let mut raised = 0usize;
    let mut highest = 0.0_f64;
    placed.retain_mut(|p| {
        let Some(contact) = contacts.next().flatten() else {
            return false;
        };
        p.position[1] = contact.height;
        raised += usize::from(contact.sheet);
        highest = highest.max(contact.height);
        true
    });
    let supported = mark(sampled);
    phases.push(("support", candidates, scattered, supported));
    println!(
        "dressing: support accepted {} / {candidates}, {raised} on authored/remade sheets, highest foot {highest:.3} units",
        placed.len()
    );
    let counts = Scatter::census(&placed);
    // A larger tuft or shrub keeps its library size where its larger
    // footprint would leave the surface it stands on (a raised sheet's
    // edge, a step): the same check the scatter's footprint passed. Each
    // placement's answer is made here, and the grid takes it in its order.
    let (sizes, counted) = across(&placed, threads, profile, &floor, &|floor, p| {
        let factor = low_factor(low, p.layer);
        if factor == 1.0 {
            return (1.0, false);
        }
        let mut larger = p.clone();
        larger.reach *= factor;
        if support.support(floor, &larger).is_some() {
            (factor, false)
        } else {
            (1.0, true)
        }
    });
    sampled += counted;
    let grown_at = mark(sampled);
    phases.push(("grow", placed.len(), supported, grown_at));
    let kept_small = std::cell::Cell::new(0usize);
    let grown = |index: usize, _: &Placement| -> f64 {
        let (factor, small) = sizes[index];
        kept_small.set(kept_small.get() + usize::from(small));
        factor
    };
    let (mut copies, cells) = grid(&placed, by_name, props, seed, &grown, &|p| scatter.tone(p));
    let gridded = mark(sampled);
    phases.push(("pack", placed.len(), grown_at, gridded));
    println!(
        "dressing: {} tufts and shrubs keep their library size, their larger footprint off their ground",
        kept_small.get()
    );
    // Trees stay upright; low vegetation and rocks follow support normals.
    let tree = layer_index(Layer::Tree);
    let (leans, counted) = across(&copies, threads, profile, &floor, &|floor, copy| {
        (props[copy.prop as usize].layer != tree)
            .then(|| support.at(floor, copy.at[0], copy.at[2]).normal)
    });
    sampled += counted;
    let mut leaning = 0usize;
    for (copy, lean) in copies.iter_mut().zip(leans) {
        if let Some(up) = lean {
            copy.up = up;
            leaning += 1;
        }
    }
    let leaned = mark(sampled);
    phases.push(("lean", leaning, gridded, leaned));

    if profile {
        let (triangles, fullest, broad) = support.census();
        println!(
            "dressing profile ({PROFILE_LEVER}; this machine's time, compare phases within one run): \
             {:.2} s in all on {threads} thread{}; the support indexes {triangles} triangles, the \
             fullest cell {fullest}, {broad} in every query's list; a ground sample reads {} relief \
             heights at the tiles' vertices, {}",
            leaned.at.duration_since(begun.at).as_secs_f64(),
            if threads == 1 { "" } else { "s" },
            if relief.is_some() { 3 } else { 0 },
            match (&corners, relief) {
                (_, None) => "none: the floor is flat".to_owned(),
                (Some(c), _) => format!(
                    "each read once into a grid of {} by {} vertices ({CORNERS_LEVER}=off reads them every time)",
                    c.width, c.rows
                ),
                (None, Some(_)) => format!("every time ({CORNERS_LEVER})"),
            }
        );
        for (name, items, from, to) in &phases {
            let seconds = to.at.duration_since(from.at).as_secs_f64();
            let samples = to.sampled.samples - from.sampled.samples;
            let sample_seconds = (to.sampled.nanos - from.sampled.nanos) as f64 / 1e9;
            let tally = to.tally - from.tally;
            let per = |n: u64| n as f64 / (*items).max(1) as f64;
            println!(
                "dressing profile: {name}: {seconds:.2} s over {items}; {samples} ground samples \
                 ({:.1} each) taking {sample_seconds:.2} s of the threads' time, {} vertices read \
                 from the relief; {} support queries ({:.1} each) testing {} triangles ({:.1} a query)",
                per(samples),
                to.reads - from.reads,
                tally.queries,
                per(tally.queries),
                tally.tested,
                tally.tested as f64 / tally.queries.max(1) as f64,
            );
        }
    }
    // The copies as a list, to compare two placements by (road lever on and
    // off): `MERCS_DRESSING_LIST=<path>`, one line a copy.
    if let Some(path) = std::env::var_os("MERCS_DRESSING_LIST") {
        use std::fmt::Write as _;
        let mut text = String::new();
        for c in &copies {
            let _ = writeln!(
                text,
                "{} {:.3} {:.3} {:.3} {:.4}",
                c.prop, c.at[0], c.at[1], c.at[2], c.turn[2]
            );
        }
        if let Err(e) = std::fs::write(&path, text) {
            println!("dressing: the list could not be written: {e}");
        }
    }
    Placed {
        copies,
        cells,
        counts,
    }
}

/// **Every copy and cell, bit for bit**, as one number: what the dressing
/// placed, so a change meant to move no prop is held to that (P5).
#[must_use]
pub(super) fn digest(copies: &[Standing], cells: &[Cell]) -> u64 {
    let mut hash = 0x5035_6469_6765_7374_u64;
    let mut eat = |word: u64| hash = mix(hash ^ word).wrapping_add(0x9e37_79b9_7f4a_7c15);
    eat(copies.len() as u64);
    for copy in copies {
        copy.at.iter().for_each(|v| eat(v.to_bits()));
        copy.turn.iter().for_each(|v| eat(u64::from(v.to_bits())));
        eat(u64::from(copy.prop));
        eat(u64::from(copy.tint.to_bits()));
        // A painted street prop's colour; a white one, every scatter copy,
        // eats nothing, so the scatter's digests stand.
        if copy.paint != [1.0; 3] {
            copy.paint.iter().for_each(|v| eat(u64::from(v.to_bits())));
        }
        eat(u64::from(copy.phase.to_bits()));
        copy.up.iter().for_each(|v| eat(v.to_bits()));
        eat(copy.reach.to_bits());
    }
    eat(cells.len() as u64);
    for cell in cells {
        eat(cell.layer as u64);
        cell.centre.iter().for_each(|v| eat(v.to_bits()));
        eat(cell.low.to_bits());
        eat(cell.high.to_bits());
        eat(u64::from(cell.copies.start));
        eat(u64::from(cell.copies.end));
        eat(cell.padding.to_bits());
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A height with something in every digit, nowhere flat.
    fn hilly(x: f64, z: f64) -> f64 {
        900.0 * (x * 0.000_37).sin() * (z * 0.000_53).cos() + 0.013 * x - 0.007 * z + 0.1
    }

    /// **A kept vertex is the one the surface reads**: every sample through
    /// the grid, on it and off its edge, is [`super::surface`]'s to the bit,
    /// and each vertex on the grid is read from the height once.
    #[test]
    fn the_kept_vertices_give_the_surface_to_the_bit() {
        let area = scatter::Area {
            min: [-10_000.0, 5_000.0],
            max: [10_000.0, 30_000.0],
        };
        let corners = Corners::over(hilly, &area);
        let mut asked = 0;
        for k in 0..20_000 {
            let t = f64::from(k);
            // Inside the area, in its margin and past the grid's edge.
            let x = -20_000.0 + (t * 7.919).rem_euclid(40_000.0) + 0.37;
            let z = -5_000.0 + (t * 3.137).rem_euclid(45_000.0) - 0.61;
            let through = surface_by(&|i, j| corners.corner(i, j), x, z);
            assert_eq!(
                through.to_bits(),
                surface(&hilly, x, z).to_bits(),
                "({x}, {z})"
            );
            asked += 3;
        }
        // Asked again, a vertex on the grid is not read again; one off it is.
        let (x, z) = (1_234.5, 6_789.25);
        let _ = surface_by(&|i, j| corners.corner(i, j), x, z);
        let before = corners.reads();
        let _ = surface_by(&|i, j| corners.corner(i, j), x, z);
        assert_eq!(corners.reads(), before, "{asked} corners asked");
        let (x, z) = (-30_000.5, 6_789.25);
        let _ = surface_by(&|i, j| corners.corner(i, j), x, z);
        let before = corners.reads();
        let _ = surface_by(&|i, j| corners.corner(i, j), x, z);
        assert_eq!(corners.reads(), before + 3);
    }

    /// **An area too large for the grid keeps none**, and still answers.
    #[test]
    fn a_vast_area_reads_every_vertex() {
        let area = scatter::Area {
            min: [-1.0e7, -1.0e7],
            max: [1.0e7, 1.0e7],
        };
        let corners = Corners::over(hilly, &area);
        assert_eq!((corners.width, corners.rows), (0, 0));
        let (x, z) = (123.0, 456.0);
        assert_eq!(
            surface_by(&|i, j| corners.corner(i, j), x, z).to_bits(),
            surface(&hilly, x, z).to_bits()
        );
        assert_eq!(corners.reads(), 3);
    }

    /// **The threads' answers come back in the items' order**, whatever the
    /// number of threads, and their samples are all counted.
    #[test]
    fn the_runs_merge_in_order() {
        let items: Vec<u64> = (0..10_007).collect();
        let floor = |x: f64, z: f64| x + z;
        let work = |floor: &dyn Fn(f64, f64) -> f64, item: &u64| {
            floor(*item as f64, 1.0).to_bits() ^ item.rotate_left(17)
        };
        let (one, counted_one) = across(&items, 1, true, &floor, &work);
        assert_eq!(counted_one.samples, 10_007);
        for threads in [2, 3, 16, 64] {
            let (many, counted) = across(&items, threads, true, &floor, &work);
            assert_eq!(many, one, "{threads} threads");
            assert_eq!(counted.samples, 10_007);
        }
        let (none, _) = across(&[] as &[u64], 16, false, &floor, &work);
        assert!(none.is_empty());
    }

    /// The levers a placement reads, pinned as the owner's flights set them
    /// (`Launch-WorldReview.ps1`'s defaults since `3dfcb626`), the remade
    /// sheets' packages left to the caller's `MERCS_WORLD_ASSETS_DIR`.
    const PINNED: [(&str, &str); 16] = [
        // The meadow placed over the map (ADR 0201), not the foliage's
        // cells made round the eye (ADR 0209, the client's default), which
        // place nothing and hold the meadow's grass and shrub layers off:
        // the grassland's rows pin the scatter's placements, as before it.
        (mercs_dressing::foliage::LEVER, "off"),
        // The base predates the roof tiers (RULE 82, ADR 0108): under
        // Enhanced each tier is one more copy (bet1's 331 at layout 2), so
        // the base is compared bare; `roof_tiers::` counts the tiers.
        ("MERCS_ROOF_TIERS", "bare"),
        // And the city's packages, shipped and on with no lever since
        // ADR 0173: their copies come after the base's and leave those
        // untouched (bet1's 20,382 more, 15,335 street and edge props and
        // 5,047 on the bare roofs). [`CITY`] pins them.
        (crate::dressing::urban::LEVER, "off"),
        (crate::dressing::urban::ROOF_LEVER, "off"),
        ("MERCS_DRESSING", "on"),
        ("MERCS_DRESSING_WAIT", "1"),
        // The owner's dense meadow (round twenty-two, ADR 0201): eight
        // passes, the grass budget left to the grassland's default of
        // 1,600,000 (`GRASSLAND_GRASS_BUDGET`; four passes and 400,000
        // before it).
        ("MERCS_DRESSING_GRASS_GRASSLAND", "8"),
        ("MERCS_DRESSING_GRASS_DESERT", "1"),
        ("MERCS_DRESSING_GRASS_BURNT_FOREST", "1"),
        ("MERCS_DRESSING_TRANSITIONS", "morph"),
        ("MERCS_DRESSING_SCALE", "1.5"),
        ("MERCS_DRESSING_SNAGS", "kept"),
        ("MERCS_RELIEF_RECIPE", "3"),
        ("MERCS_WORLD_ASSETS", "remade"),
        ("MERCS_WORLD_ASSETS_SHEETS", "relief"),
        ("MERCS_WORLD_RENDERER", "gpu"),
    ];

    /// **The launch base's placements** (P5): each scene, relief strength
    /// and thread count's digest, as the base's placement made it (the base
    /// `beee41b2` with the instrument alone, whose placement is the base's
    /// code moved; logged by `--probe dressing <scene>` on 2026-10-13, the
    /// owner's sheet packages `scratch-w5b/batch-01`). Relief 10 is the
    /// control: it must differ from 20.
    ///
    /// **The formation frame is a placement input** (`RULE` 64, R14): the
    /// masks keep the props clear of every actor's start, and the correction
    /// moves bet1's and sig2's formation members, so these rows are read at
    /// the base's starts (`MERCS_FORMATION_FRAME=before`), which reproduces
    /// every one of them; [`CORRECTED`] holds the corrected starts' rows.
    /// The grassland's rows re-pinned with its meadow (item 11, ADR 0201;
    /// before it bet1's was `0x7047_a5ea_7797_b49e` over the same count,
    /// the grass layer held to its budget either way). sig2's (the desert's)
    /// re-pinned with the desert's set pieces (item 11's second part,
    /// generator version 3; before them `0xc138_c3cb_d69e_2eeb` over 311,883
    /// at relief 20): the brush and the ribcages take some of its clusters,
    /// and the rock layer's mask widens to the pieces' reach. bet1's stand,
    /// the control that no other biome's scatter moved. bet1's re-pinned
    /// with the owner's dense meadow (round twenty-two: eight passes and
    /// 1,600,000 grass copies a map; before it `0xe541_ef16_3086_42d2` over
    /// 411,920): the grass layer at its new budget, 1,200,000 more; sig2's
    /// stand, the control that the desert's dressing did not move. bet1's
    /// re-pinned with the meadow's variety (ADR 0201 section 10; before it
    /// `0xfb3f_590b_3a10_0f86` over 1,611,920): its kinds by zone, sizes and
    /// bushes; sig2's stand, the control. sig2's re-pinned with the ribcage
    /// whole and half its size (generator version 7, ADR 0201 section 11;
    /// before it `0xdf4c_5f29_0e9e_08d7`, `0x64fd_c35b_2b33_c3bc` and
    /// `0xb3b8_67a5_02f4_781a` over the same counts): no copy moved, only
    /// the tops of the cells holding a ribcage; bet1's stand, the control.
    /// Both re-pinned with the fans fanned out (generator version 8, ADR
    /// 0206 section 6; before it `0xff0d_1ab8_eacf_1414`,
    /// `0x091b_2c82_31e3_bbd1`, `0x33cd_584b_5d18_994a` and
    /// `0xb360_ffb8_a980_9c38` over the same counts): a fan's reach grew
    /// with its lower cards, so the grass layer's mask (the grassland's)
    /// and the pieces' (the desert's brush) widen by it; no control.
    /// bet1's re-pinned on a fresh dressing cache (round twenty-four's
    /// archive run, at `d63e96b9` and at the candidate alike; was
    /// `0xe666_a4c6_d00d_e39f`): that pin was read through the lane's own
    /// cache, whose generator-8 grassland library an earlier trial of the
    /// fans had written (the cache is keyed by the generator version
    /// alone), so it was never the committed meshes'. sig2's (the desert's)
    /// stand, the control.
    const BASE: [(&str, &str, &str, u64, usize); 5] = [
        ("bet1scn1", "20", "", 0xef84_9f04_64ec_f222, 1_614_623),
        ("bet1scn1", "20", "1", 0xef84_9f04_64ec_f222, 1_614_623),
        ("sig2scn1", "20", "", 0x883c_a642_308a_350e, 307_946),
        ("sig2scn1", "off", "", 0x044f_58a6_9197_8fde, 307_262),
        ("sig2scn1", "10", "", 0x92fa_6aad_2e89_e3a8, 307_945),
    ];

    /// **The corrected starts' placements** at relief 20 (`RULE` 64's
    /// default; logged at `ce28540b`, stage 11's flight build): they must
    /// differ from the base's at the same strength, the frame's control.
    const CORRECTED: [(&str, u64, usize); 2] = [
        // Re-pinned with the meadow (item 11): `0x0a94_d086_d300_f3a1`;
        // with the dense meadow (round twenty-two): `0xc829_e959_bbda_2818`
        // over 411,929; with the meadow's variety (ADR 0201 section 10):
        // `0x41c1_47d5_00ff_71ee` over 1,611,929; with the fans fanned out
        // (ADR 0206 section 6): `0xac87_0920_808a_64ec`; on a fresh dressing
        // cache (round twenty-four, the lane's pin read a stale library):
        // `0x6f1d_0901_f607_2e64`.
        ("bet1scn1", 0x8a28_507e_a09e_4b4a, 1_614_631),
        // Re-pinned with the desert's set pieces: `0x1bb7_d542_801e_d244`;
        // with the ribcage whole and halved (ADR 0201 section 11):
        // `0xcee4_7727_30b5_82fc`; with the fans fanned out (ADR 0206
        // section 6): `0x6158_c3c9_a6ad_b1fd`.
        ("sig2scn1", 0x7700_fae6_217f_55c3, 308_042),
    ];

    /// **The city's props as a flight under Enhanced stands them** (ADR
    /// 0173: the street and roof packages shipped, on with no lever): each
    /// city scene's digest and count with the city's levers unset, the roof
    /// tiers as the rule raises them (layout 3), relief 20 and the
    /// corrected starts, and its street props (with the city's edge and its
    /// planted trees), roof props and tiers counted apart. Logged at
    /// `08def094`, the candidate the packages first shipped on. The tiers
    /// are lane city-bet35's census at layout 3; bet1's roof props are the
    /// self-test count (5,503), its
    /// street props the census's 9,398 with the 3,852 at the city's edge and
    /// a tree in each of its 2,085 planters. mcc4 and mcc7 (ADR 0180) logged
    /// at `ede916d7`, layout 4 with the tiers and the roof props kept to the
    /// city's blocks: the desert library's sparse props, so far fewer copies
    /// than bet's, and the tiers `city_census`'s (328 and 354); planted hot
    /// since round thirteen (ADR 0180 as amended, [`ROUND_TWELVE`] the
    /// control): the same placements, a tree in 1,632 of mcc4's 3,241
    /// planters and 1,641 of mcc7's 3,321, in the hot climate's leaf
    /// colours, and the edge's 741 and 738 dry snags; the rest of the
    /// planters sown with succulents since lane desert-plant2 (3,955 on
    /// mcc4, 4,064 on mcc7, in place of the desert's scrub).
    /// The five grassland cities re-pinned with the meadow (item 11, ADR
    /// 0201): bet5's grass, under its budget before, gained 10,611 copies.
    /// The desert cities (`mcc4`, `mcc7`) re-pinned with the desert's set
    /// pieces (before them `0x82e5_46b2_5acd_7420` over 58,842 and
    /// `0xf7cb_e18c_5f30_220d` over 56,488): their street, roof and tier
    /// counts stand, only the scatter's share moved. The five grassland
    /// cities re-pinned with the owner's dense meadow (round twenty-two:
    /// eight passes, 1,600,000 grass copies a map; before it
    /// `0x7da1_10bd_7156_dbba` over 433,098, `0xbe4f_c10a_3cde_f858` over
    /// 440,460, `0x1230_d3ae_a1f6_210a` over 430,943, `0x1000_3286_1f91_5ceb`
    /// over 431,760 and `0x9fc2_6e36_8ec6_cb37` over 428,395): bet1, bet2
    /// and bet3 fill the new budget, bet4 and bet5 stop short of it; their
    /// street, roof and tier counts stand, and mcc4's and mcc7's digests,
    /// the control. The five grassland cities re-pinned with the meadow's
    /// variety (ADR 0201 section 10; before it `0x8ed0_2696_332a_8917` over
    /// 1,633,098, `0x2c4f_5a79_f2f9_6f62` over 1,640,460,
    /// `0x2dd6_1299_fb07_3bc8` over 1,436,341, `0xcbee_f66b_ae43_a122` over
    /// 1,631,760 and `0x5d25_098a_82ae_9087` over 1,022,669): only the
    /// scatter's share moved; their street, roof and tier counts and their
    /// hedges' and planters' shrubs stand (the meadow's bushes are kept out
    /// of them), and mcc4's and mcc7's digests under both plantings, the
    /// control. mcc4 and mcc7 re-pinned under both plantings with the
    /// ribcage whole and half its size (generator version 7, ADR 0201
    /// section 11; before it `0x113a_7483_b114_43ae`, `0x3d6f_c185_ac20_4373`,
    /// and planted temperate `0x9697_dcee_0497_7dde`, `0xdaf6_2fa8_8eda_6997`):
    /// their counts stand, only the tops of the cells holding a ribcage
    /// moved; the five grassland cities' stand, the control. All seven
    /// re-pinned with the fans fanned out (generator version 8, ADR 0206
    /// section 6; before it, in this order, `0xe3e6_cf95_3922_68b5`,
    /// `0xf4fc_fe87_426a_a7cb`, `0xa684_3218_d9f7_72db` over 1,435,540,
    /// `0x30a3_bbb9_e198_3a3d` over 1,634,455, `0xfda3_75f4_7265_edfb` over
    /// 1,021,799, `0x96b7_991f_e78b_f692`, `0xa7c1_11ac_54eb_5a19`): the
    /// masks widened by the fans' reach take 785, 6 and 544 of the
    /// scatter's copies from bet4, bet3 and bet5; their street, roof and
    /// tier counts stand; no control. The five grassland cities re-pinned
    /// on a fresh dressing cache (round twenty-four's archive run; before
    /// it `0x623a_fdde_4c6b_2ec1`, `0x852a_0a8d_6569_db3d`,
    /// `0xccaa_b24b_21e0_5b7c`, `0xee20_4021_56c9_9a15` and
    /// `0xf8bd_508b_fd9d_21ae`, read through a cache holding an earlier
    /// trial's generator-8 grassland library): every count stands, and
    /// mcc4's and mcc7's digests under both plantings, the control.
    const CITY: [(&str, u64, usize, [usize; 3]); 7] = [
        (
            "bet1scn1",
            0xdd11_af34_e952_b8f7,
            1_635_800,
            [15_335, 5_503, 331],
        ),
        (
            "bet2scn1",
            0x050f_2beb_c314_b75a,
            1_644_872,
            [14_843, 5_271, 312],
        ),
        (
            "bet4scn1",
            0x3a0e_8cdc_7574_706c,
            1_434_755,
            [15_381, 5_352, 308],
        ),
        (
            "bet3scn1",
            0xc23d_78f5_d62c_c421,
            1_634_449,
            [15_191, 5_173, 305],
        ),
        (
            "bet5scn1",
            0x5722_537e_d0bf_b265,
            1_021_255,
            [15_384, 5_207, 317],
        ),
        (
            "mcc4scn1",
            0x496a_d55e_226f_5682,
            58_627,
            [27_643, 6_016, 328],
        ),
        (
            "mcc7scn1",
            0x8b0b_cf35_1a98_8fa7,
            56_283,
            [27_240, 6_091, 354],
        ),
    ];

    /// **The desert city as round twelve planted it**, under
    /// `MERCS_DRESSING_PLANTING=temperate` (the control): its digests as
    /// [`CITY`] pinned them at `ede916d7`, a tree in every planter, the
    /// city's leaf colours and no edge trees. Re-pinned with the desert's
    /// set pieces (item 11), which moved the scatter's share under them:
    /// `0xd53a_2511_988f_f574` over 55,755 and `0x3efc_8ac0_845b_4458` over
    /// 53,366 before; with the fans fanned out (ADR 0206 section 6),
    /// `0x4baa_f58a_7164_acdb` and `0x2d1a_5f4c_f6b7_3538` over the same
    /// counts.
    const ROUND_TWELVE: [(&str, u64, usize, [usize; 3]); 2] = [
        (
            "mcc4scn1",
            0xf928_572b_4fb2_dba3,
            55_540,
            [24_556, 6_016, 328],
        ),
        (
            "mcc7scn1",
            0x6178_0e65_e651_1489,
            53_161,
            [24_118, 6_091, 354],
        ),
    ];

    fn mission_of(scene: &str) -> crate::Client {
        let path = std::env::var("MERCS_PRJ").expect("explicit archive");
        let bytes = std::fs::read(&path).expect("archive reads");
        crate::build_mission(
            &bytes,
            &path,
            &[scene.to_owned()],
            Some("catapult".into()),
            None,
            crate::audio::SoundHost::null(&bytes),
        )
        .expect("mission builds")
        .client
    }

    fn digest_of(scene: &str) -> (u64, usize) {
        let client = mission_of(scene);
        let dressing = client.dressing.as_ref().expect("dressing on");
        (
            dressing.digest().expect("made before the first frame"),
            dressing.placed(),
        )
    }

    /// **Every prop where the launch base put it** (P5): the placed copies'
    /// digest per scene, relief strength and thread count is the base's,
    /// and the control at another strength differs.
    #[test]
    #[ignore = "archive CPU check: explicit MERCS_PRJ and MERCS_WORLD_ASSETS_DIR; builds five missions"]
    fn the_placements_are_the_launch_bases() {
        assert!(
            std::env::var_os(crate::world_assets::DIR_LEVER).is_some(),
            "the owner's sheet packages ({})",
            crate::world_assets::DIR_LEVER
        );
        let mut env = crate::test_switches::Environment::hold();
        for (name, value) in PINNED {
            env.set(name, value);
        }
        let mut seen = Vec::new();
        let rows = BASE
            .iter()
            .map(|&(scene, relief, threads, digest, count)| {
                (scene, relief, threads, "before", digest, count)
            })
            .chain(
                CORRECTED
                    .iter()
                    .map(|&(scene, digest, count)| (scene, "20", "", "scene", digest, count)),
            );
        for (scene, relief, threads, frame, expected, count) in rows {
            env.set("MERCS_RELIEF", relief);
            env.set(crate::campaign::FORMATION_FRAME_LEVER, frame);
            if threads.is_empty() {
                env.remove(THREADS_LEVER);
            } else {
                env.set(THREADS_LEVER, threads);
            }
            let (digest, placed) = digest_of(scene);
            println!(
                "P5_DIGEST {scene} relief {relief} threads {threads:?} frame {frame}: {digest:016x} over {placed} copies"
            );
            seen.push((scene, relief, frame, digest, expected, placed, count));
        }
        for (scene, relief, frame, digest, expected, placed, count) in &seen {
            assert_eq!(
                (*digest, *placed),
                (*expected, *count),
                "{scene} at relief {relief}, formation frame {frame}"
            );
        }
        let of = |scene: &str, relief: &str, frame: &str| {
            seen.iter()
                .find(|(s, r, f, ..)| *s == scene && *r == relief && *f == frame)
                .map(|s| s.3)
        };
        assert_ne!(
            of("sig2scn1", "10", "before"),
            of("sig2scn1", "20", "before"),
            "the control at another strength"
        );
        for scene in ["bet1scn1", "sig2scn1"] {
            assert_ne!(
                of(scene, "20", "before"),
                of(scene, "20", "scene"),
                "{scene}: the control at the corrected starts"
            );
        }
    }

    /// **Every city prop where it was shipped** (ADR 0173): each city
    /// scene's copies, base and city together, at a flight's levers, with
    /// its street props, roof props and tiers counted, every one of them
    /// standing on every scene (the control); and the desert city under the
    /// planting's control lever as round twelve planted it.
    #[test]
    #[ignore = "archive CPU check: explicit MERCS_PRJ and MERCS_WORLD_ASSETS_DIR; builds nine missions"]
    fn the_city_props_are_where_they_were_shipped() {
        assert!(
            std::env::var_os(crate::world_assets::DIR_LEVER).is_some(),
            "the owner's sheet packages ({})",
            crate::world_assets::DIR_LEVER
        );
        let mut env = crate::test_switches::Environment::hold();
        for (name, value) in PINNED {
            env.set(name, value);
        }
        for name in [
            "MERCS_ROOF_TIERS",
            crate::dressing::urban::LEVER,
            crate::dressing::urban::ROOF_LEVER,
            crate::dressing::urban::PLANTING_LEVER,
            crate::campaign::FORMATION_FRAME_LEVER,
            THREADS_LEVER,
        ] {
            env.remove(name);
        }
        env.set("MERCS_RELIEF", "20");
        let mut seen = Vec::new();
        let rows = CITY
            .iter()
            .map(|&row| ("", row))
            .chain(ROUND_TWELVE.iter().map(|&row| ("temperate", row)));
        for (planting, (scene, digest, count, counted)) in rows {
            if planting.is_empty() {
                env.remove(crate::dressing::urban::PLANTING_LEVER);
            } else {
                env.set(crate::dressing::urban::PLANTING_LEVER, planting);
            }
            let client = mission_of(scene);
            let dressing = client.dressing.as_ref().expect("dressing on");
            let built = dressing.built().expect("made before the first frame");
            let city = ["street props", "roof props", "roof tiers"]
                .map(|k| built.counts.get(k).copied().unwrap_or(0));
            let made = (built.digest(), built.copies.len(), city);
            // Among the street props: the city's trees, the biome's shrubs
            // (the edge's hedge and the planters'), its snags (the edge's),
            // the desert city's succulents (its treeless planters').
            let of = |prefix: &str| -> usize {
                built
                    .counts
                    .iter()
                    .filter(|(k, _)| k.starts_with(prefix))
                    .map(|(_, n)| n)
                    .sum()
            };
            println!(
                "CITY_PLANTED {scene} {planting}: city trees {}, shrubs {}, snags {}, succulents {}",
                of("street/street_"),
                of("street/shrub_"),
                of("street/snag_"),
                of("street/succulent_")
            );
            println!(
                "CITY_DIGEST {scene}{}: {:016x} over {} copies; street {}, roof {}, tiers {}",
                if planting.is_empty() {
                    String::new()
                } else {
                    format!(" planted {planting}")
                },
                made.0,
                made.1,
                city[0],
                city[1],
                city[2]
            );
            seen.push((
                format!("{scene} {planting}"),
                made,
                (digest, count, counted),
            ));
        }
        for (scene, made, expected) in &seen {
            assert!(made.2.iter().all(|&n| n > 0), "{scene}: a city stood bare");
            assert_eq!(made, expected, "{scene}");
        }
    }

    /// Whether `p` lies inside the polygon `corners`.
    fn inside(corners: &[[f64; 2]], p: [f64; 2]) -> bool {
        let mut inside = false;
        let mut j = corners.len() - 1;
        for i in 0..corners.len() {
            let (a, b) = (corners[i], corners[j]);
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    /// **The city's props stand clear of its buildings and its roads**
    /// (ADR 0180): on the desert city, mcc4 and mcc7, with bet1 (flown and
    /// approved) the control, every street and lot prop and every edge
    /// placement as `mercs_dressing::urban` places it, against the drawn
    /// world: none under a drawn surface 3 m or more over its ground (in a
    /// building), no edge placement on the slab, and nothing but a vehicle
    /// on a road: a `STREET00` face's road side of its kerb (the image's
    /// `v` short of the kerb's 0.725) or a junction's `STREET01` tile, but
    /// a junction's own sign, lamp or bollard. The vehicles on the roads
    /// and the edge are counted, so the census reads something.
    #[test]
    #[ignore = "archive CPU check: explicit MERCS_PRJ; builds three missions"]
    #[allow(clippy::cast_possible_truncation, clippy::too_many_lines)]
    fn the_city_props_stand_clear_of_buildings_and_roads() {
        use mercs_dressing::urban::UrbanKind;
        use mercs_terrain::streets::StreetKind;
        const GRID: f64 = 1_000.0;
        let mut env = crate::test_switches::Environment::hold();
        // The placements alone: the dressing itself is not made.
        env.set("MERCS_DRESSING", "off");
        env.remove(crate::dressing::urban::LEVER);
        let vehicle =
            |k: UrbanKind| matches!(k, UrbanKind::Car | UrbanKind::Van | UrbanKind::Truck);
        let junction_own =
            |k: UrbanKind| matches!(k, UrbanKind::Sign | UrbanKind::Lamp | UrbanKind::Bollard);
        let mut failures = Vec::new();
        for scene in ["bet1scn1", "mcc4scn1", "mcc7scn1"] {
            let client = mission_of(scene);
            let request = crate::dressing::urban::request(scene, &client.world).expect("a city");
            let inputs =
                mercs_app::relief_masks::mask_inputs(&client.world, &client.runtime).inputs;
            let placements = request.placements(&inputs.boxes);
            let edge = request.edge(&inputs.boxes);
            let faces = request.faces();
            // The drawn triangles that are not walls, nor the sky's or the
            // backdrop's (none wider than 300 m), by 10 m square.
            let mut grid: HashMap<(i64, i64), Vec<[[f64; 3]; 3]>> = HashMap::new();
            for t in &client.world.triangles {
                let t = t
                    .positions
                    .map(|p| [f64::from(p.x), f64::from(p.y), f64::from(p.z)]);
                let lo = [0, 2].map(|k| t.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min));
                let hi = [0, 2].map(|k| t.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max));
                let plan = ((t[1][0] - t[0][0]) * (t[2][2] - t[0][2])
                    - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2]))
                    .abs();
                if plan < 1.0 || hi[0] - lo[0] > 30_000.0 || hi[1] - lo[1] > 30_000.0 {
                    continue;
                }
                for i in (lo[0] / GRID).floor() as i64..=(hi[0] / GRID).floor() as i64 {
                    for j in (lo[1] / GRID).floor() as i64..=(hi[1] / GRID).floor() as i64 {
                        grid.entry((i, j)).or_default().push(t);
                    }
                }
            }
            // Each drawn height over `p`.
            let over = |p: [f64; 2]| -> Vec<f64> {
                let key = ((p[0] / GRID).floor() as i64, (p[1] / GRID).floor() as i64);
                grid.get(&key).map_or_else(Vec::new, |ts| {
                    ts.iter()
                        .filter_map(|t| {
                            let (a, b, c) = (t[0], t[1], t[2]);
                            let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
                            let l1 =
                                ((b[2] - c[2]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[2])) / d;
                            let l2 =
                                ((c[2] - a[2]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[2])) / d;
                            let l3 = 1.0 - l1 - l2;
                            (l1 >= 0.0 && l2 >= 0.0 && l3 >= 0.0)
                                .then(|| l1 * a[1] + l2 * b[1] + l3 * c[1])
                        })
                        .collect()
                })
            };
            let floor = |p: [f64; 2]| {
                client
                    .runtime
                    .support
                    .relief()
                    .and_then(|f| f.height_at(p[0] as f32, p[1] as f32))
                    .map_or(0.0, f64::from)
            };
            // Under a drawn surface 3 m or more over the lowest under it.
            let in_building = |p: [f64; 2]| {
                let heights = over(p);
                let base = heights.iter().copied().fold(floor(p), f64::min);
                heights.iter().any(|&h| h >= base + 300.0)
            };
            let on_road = |p: [f64; 2]| {
                faces.iter().any(|f| {
                    f.kind == StreetKind::Edge
                        && inside(&f.corners, p)
                        && mercs_dressing::urban::uv_gradient(f).is_some_and(|g| {
                            let v = f.uv[0][1]
                                + g[1][0] * (p[0] - f.corners[0][0])
                                + g[1][1] * (p[1] - f.corners[0][1]);
                            v - v.floor() < 0.725 - 1e-3
                        })
                })
            };
            let in_junction = |p: [f64; 2]| {
                faces
                    .iter()
                    .any(|f| f.kind == StreetKind::Road && inside(&f.corners, p))
            };
            let on_slab = |p: [f64; 2]| faces.iter().any(|f| inside(&f.corners, p));
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            let mut bad: BTreeMap<String, usize> = BTreeMap::new();
            for p in &placements {
                let name = p.kind.name();
                if in_building(p.at) {
                    *bad.entry(format!("{name} in a building")).or_default() += 1;
                }
                if vehicle(p.kind) {
                    if on_road(p.at) || in_junction(p.at) {
                        *counts.entry("vehicles on a road").or_default() += 1;
                    }
                    continue;
                }
                if on_road(p.at) {
                    *bad.entry(format!("{name} on a road")).or_default() += 1;
                }
                if in_junction(p.at) && !junction_own(p.kind) {
                    *bad.entry(format!("{name} in a junction")).or_default() += 1;
                }
            }
            for e in &edge {
                *counts.entry("edge placements").or_default() += 1;
                let what = if e.tree { "edge tree" } else { "edge shrub" };
                if on_slab(e.at) {
                    *bad.entry(format!("{what} on the slab")).or_default() += 1;
                }
                if in_building(e.at) {
                    *bad.entry(format!("{what} in a building")).or_default() += 1;
                }
            }
            println!(
                "CLEAR {scene}: {} street props, {} edge; {counts:?}; out of place {bad:?}",
                placements.len(),
                edge.len()
            );
            assert!(
                counts.get("vehicles on a road").copied().unwrap_or(0) > 100,
                "{scene}: the census reads no vehicle on a road"
            );
            assert!(
                counts.get("edge placements").copied().unwrap_or(0) > 1_000,
                "{scene}: no edge"
            );
            if !bad.is_empty() {
                failures.push((scene, bad));
            }
        }
        assert!(failures.is_empty(), "{failures:?}");
    }
}
