//! **The point lights culled per tile and per copy, exactly** (fleet round
//! five, lane light-cull, ADR 0147).
//!
//! The relief ground (`terrain_ground.wgsl`) and the props
//! (`instanced.wgsl`) looped over every one of the frame's point lights at
//! every fragment, up to 32, and the props over the street lamps' 16 too:
//! on the GTX 960 the ground's loop alone was 1.2 ms of the quiet city's
//! frame (`docs/perf/GTX960_FRAME_CENSUS.md`, item 2). A light adds nothing
//! past its reach: the ground's and a falloff light's `q = d² / r² >= 1`,
//! the box's `|d| > r` along an axis, a lamp's `q >= 1`. So here, on the
//! CPU, each ground tile and each prop copy is given the lights whose reach
//! meets what it can draw, as a mask, and the shaders run their own loop's
//! body over the marked lights alone, in the same order. A light left out
//! is one whose term the loop would have skipped at every fragment the tile
//! or copy draws, so **every pixel is lit by the same lights as before**,
//! the same sum in the same order.
//!
//! "What it can draw" is answered conservatively, and every test takes a
//! [`slack`] beyond it for the device's `f32` against the `f64` here: a
//! marked light that reaches no fragment costs only its own test, and a
//! light wrongly left out would change a pixel, so every doubt marks it.
//!
//! `MERCS_LIGHT_CULL=off` marks every light for every tile and copy, which
//! is the loops as they were (the control).

/// The lever: `off` (or `0`, `none`) marks every light everywhere.
pub const LEVER: &str = "MERCS_LIGHT_CULL";

/// Whether a `MERCS_LIGHT_CULL` word culls (unset: yes).
#[must_use]
pub fn on_of(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "none" | "no")
    )
}

/// [`on_of`] the environment's word, read once.
#[must_use]
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| on_of(std::env::var(LEVER).ok().as_deref()))
}

/// **A light's reach**: a ball about the eye, its centre as the device is
/// handed it (`f32`, widened) and the farthest it lights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub at: [f64; 3],
    pub radius: f64,
}

impl Reach {
    /// A light at `at` about the eye, as the shader reads it, lighting to
    /// `radius` (its sign dropped: the shaders square it).
    #[must_use]
    pub fn new(at: [f32; 3], radius: f32) -> Self {
        Self {
            at: at.map(f64::from),
            radius: f64::from(radius.abs()),
        }
    }

    /// **The original's box** of half side `half` (`light_reach`'s `w >= 0`):
    /// lit wherever no axis is past `half`, so within its corner's distance.
    #[must_use]
    pub fn of_box(at: [f32; 3], half: f32) -> Self {
        Self {
            at: at.map(f64::from),
            radius: f64::from(half.abs()) * 3f64.sqrt(),
        }
    }
}

/// **The slack every test takes**, in world units, for what is at `scale`
/// from the eye or the anchor: the device's `f32` interpolation and
/// differences there are a few of `f32`'s steps (about `1.2e-7` of the
/// size each), which this exceeds a thousandfold, and 16 units (16 cm)
/// besides.
#[must_use]
pub fn slack(scale: f64) -> f64 {
    16.0 + 1e-4 * scale.abs()
}

fn largest(v: [f64; 3]) -> f64 {
    v[0].abs().max(v[1].abs()).max(v[2].abs())
}

/// Whether the box `lo..hi` (about the eye) holds a point within `reach`,
/// with the slack.
#[must_use]
pub fn box_meets(lo: [f64; 3], hi: [f64; 3], reach: &Reach) -> bool {
    let mut gap = 0.0;
    for i in 0..3 {
        let c = reach.at[i];
        let d = if c < lo[i] {
            lo[i] - c
        } else if c > hi[i] {
            c - hi[i]
        } else {
            0.0
        };
        gap += d * d;
    }
    let scale = largest(lo).max(largest(hi)).max(largest(reach.at)) + reach.radius;
    let within = reach.radius + slack(scale);
    // A box or a light that is not a number marks the light.
    !matches!(
        gap.partial_cmp(&(within * within)),
        Some(std::cmp::Ordering::Greater)
    )
}

/// **The lights whose reach meets the box** `lo..hi` about the eye: bit
/// `i` for `reaches[i]`, the first 32.
#[must_use]
pub fn box_mask(lo: [f64; 3], hi: [f64; 3], reaches: &[Reach]) -> u32 {
    let mut mask = 0;
    for (i, reach) in reaches.iter().take(32).enumerate() {
        if box_meets(lo, hi, reach) {
            mask |= 1 << i;
        }
    }
    mask
}

/// **The cull's own figures, for measuring**: with
/// `MERCS_LIGHT_CULL_STATS=1` each call's cull is timed and its marks
/// counted, and every [`STATS_CALLS`] calls of a kind a line gives the
/// means and the worst call. Off, nothing is timed.
pub const STATS_LEVER: &str = "MERCS_LIGHT_CULL_STATS";

/// How many calls of a kind each line of the figures sums.
pub const STATS_CALLS: u64 = 180;

/// Whether the figures are kept ([`STATS_LEVER`]).
#[must_use]
pub fn stats_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var(STATS_LEVER).is_ok_and(|v| v.trim() == "1"))
}

/// What is culled: the ground's tiles, or the props' copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Tiles,
    Copies,
}

#[derive(Default, Clone, Copy)]
struct Tally {
    calls: u64,
    items: u64,
    lights: u64,
    marked: u64,
    seconds: f64,
    worst: f64,
}

static TALLIES: std::sync::Mutex<[Tally; 2]> = std::sync::Mutex::new(
    [Tally {
        calls: 0,
        items: 0,
        lights: 0,
        marked: 0,
        seconds: 0.0,
        worst: 0.0,
    }; 2],
);

/// One call's cull: the tiles or copies it marked, the lights it had, the
/// bits it set over all of them, and the time it took.
pub fn record(kind: Kind, items: u64, lights: u64, marked: u64, seconds: f64) {
    let Ok(mut tallies) = TALLIES.lock() else {
        return;
    };
    let t = &mut tallies[kind as usize];
    t.calls += 1;
    t.items += items;
    t.lights += lights;
    t.marked += marked;
    t.seconds += seconds;
    t.worst = t.worst.max(seconds);
    if t.calls >= STATS_CALLS {
        say(kind, t);
        *t = Tally::default();
    }
}

fn say(kind: Kind, t: &Tally) {
    let n = t.calls.max(1) as f64;
    println!(
        "light cull {}: {} calls: a call's {} {:.0}, lights {:.1}, marked a {} {:.2}; {:.3} ms a call, worst {:.3}",
        match kind {
            Kind::Tiles => "ground",
            Kind::Copies => "props",
        },
        t.calls,
        match kind {
            Kind::Tiles => "tiles",
            Kind::Copies => "copies",
        },
        t.items as f64 / n,
        t.lights as f64 / n,
        match kind {
            Kind::Tiles => "tile",
            Kind::Copies => "copy",
        },
        t.marked as f64 / t.items.max(1) as f64,
        t.seconds * 1e3 / n,
        t.worst * 1e3,
    );
}

/// **The figures so far**, for a run shorter than [`STATS_CALLS`] calls.
pub fn flush() {
    let Ok(mut tallies) = TALLIES.lock() else {
        return;
    };
    for (kind, t) in [Kind::Tiles, Kind::Copies]
        .into_iter()
        .zip(tallies.iter_mut())
    {
        if t.calls > 0 {
            say(kind, t);
            *t = Tally::default();
        }
    }
}

/// Every one of `count` lights marked (the lever's `off`).
#[must_use]
pub fn all(count: usize) -> u64 {
    if count >= 64 {
        u64::MAX
    } else {
        (1u64 << count) - 1
    }
}

/// **A ground tile's box about the eye**: the tile's [`super::terrain::CELLS`]
/// cells from `origin` (about the anchor) at `spacing`, its heights from
/// `low` to `high`, less `eye` (the eye less the anchor), widened along the
/// ground by `along` (the craters' parallax moves a fragment that far at
/// most).
#[must_use]
pub fn tile_box(
    origin: [f32; 3],
    spacing: f32,
    cells: usize,
    heights: (f32, f32),
    eye: [f32; 3],
    along: f64,
) -> ([f64; 3], [f64; 3]) {
    let o = origin.map(f64::from);
    let e = eye.map(f64::from);
    let side = f64::from(spacing) * cells as f64;
    let (low, high) = (f64::from(heights.0), f64::from(heights.1));
    let (x0, x1) = (o[0].min(o[0] + side), o[0].max(o[0] + side));
    let (z0, z1) = (o[2].min(o[2] + side), o[2].max(o[2] + side));
    // The slack's scale is the anchor's coordinates too: the device
    // interpolates the fragment about the anchor, then takes the eye off.
    let about_anchor = largest([x0, o[1] + low, z0]).max(largest([x1, o[1] + high, z1]));
    let more = slack(about_anchor + largest(e));
    (
        [
            x0 - e[0] - along - more,
            o[1] + low - e[1] - more,
            z0 - e[2] - along - more,
        ],
        [
            x1 - e[0] + along + more,
            o[1] + high - e[1] + more,
            z1 - e[2] + along + more,
        ],
    )
}

/// The lowest and highest of a tile's heights (none for an empty slice).
#[must_use]
pub fn height_span(heights: &[f32]) -> (f32, f32) {
    heights
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &h| {
            (lo.min(h), hi.max(h))
        })
}

/// **Two 16-bit halves of a mask as exact whole `f32`s** (the ground's
/// `Draw.colour.zw`): a storage load of a float may flush a subnormal, so
/// the bits never travel as a float's.
#[must_use]
pub fn halves(mask: u32) -> [f32; 2] {
    [(mask & 0xFFFF) as f32, (mask >> 16) as f32]
}

/// **The lights of one call of copies, found by a grid along the ground**:
/// the frame's point lights (bits 0 to 31) and the street lamps (bits 32 to
/// 47), each a ball about the eye. A copy asks the cells its own ball's
/// square covers, and only the lights those list are tested.
#[derive(Debug, Default)]
pub struct Field {
    reaches: Vec<(u8, Reach)>,
    /// The grid's least corner along `x` and `z`, its cell's side, and its
    /// cells along each.
    origin: [f64; 2],
    cell: f64,
    side: usize,
    cells: Vec<u64>,
}

/// The cells along each side of a [`Field`]'s grid, at most.
pub const FIELD_SIDE: usize = 32;

impl Field {
    /// The field of `points` (the first 32) and `lamps` (the first 16).
    #[must_use]
    pub fn new(points: &[Reach], lamps: &[Reach]) -> Self {
        let mut reaches: Vec<(u8, Reach)> = Vec::new();
        for (i, r) in points.iter().take(32).enumerate() {
            reaches.push((i as u8, *r));
        }
        for (i, r) in lamps.iter().take(16).enumerate() {
            reaches.push((32 + i as u8, *r));
        }
        let mut field = Self {
            reaches,
            ..Self::default()
        };
        if field.reaches.is_empty() {
            return field;
        }
        // Each light's square along the ground, with its slack.
        let square = |r: &Reach| {
            let more = r.radius + slack(largest(r.at) + r.radius);
            [
                r.at[0] - more,
                r.at[2] - more,
                r.at[0] + more,
                r.at[2] + more,
            ]
        };
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for (_, r) in &field.reaches {
            let s = square(r);
            bounds[0] = bounds[0].min(s[0]);
            bounds[1] = bounds[1].min(s[1]);
            bounds[2] = bounds[2].max(s[2]);
            bounds[3] = bounds[3].max(s[3]);
        }
        let extent = (bounds[2] - bounds[0]).max(bounds[3] - bounds[1]);
        if !extent.is_finite() || extent <= 0.0 {
            // No grid: every copy tests every light.
            field.side = 0;
            return field;
        }
        field.origin = [bounds[0], bounds[1]];
        field.side = FIELD_SIDE;
        field.cell = extent / FIELD_SIDE as f64;
        field.cells = vec![0; FIELD_SIDE * FIELD_SIDE];
        let reaches = field.reaches.clone();
        for (bit, r) in &reaches {
            let s = square(r);
            let (i0, i1) = field.span(s[0], s[2], 0);
            let (j0, j1) = field.span(s[1], s[3], 1);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    field.cells[j * FIELD_SIDE + i] |= 1u64 << bit;
                }
            }
        }
        field
    }

    /// Whether the field holds no light.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.reaches.is_empty()
    }

    /// The cells from `from` to `to` along axis `axis` (0 `x`, 1 `z`),
    /// clamped to the grid.
    fn span(&self, from: f64, to: f64, axis: usize) -> (usize, usize) {
        let last = (self.side - 1) as f64;
        let cell = |v: f64| {
            ((v - self.origin[axis]) / self.cell)
                .floor()
                .clamp(0.0, last) as usize
        };
        (cell(from), cell(to))
    }

    /// **The lights that reach a ball** about the eye at `centre` of
    /// `radius`: a point light's bit `i`, a lamp's `32 + i`.
    #[must_use]
    pub fn mask(&self, centre: [f64; 3], radius: f64) -> u64 {
        if self.reaches.is_empty() {
            return 0;
        }
        let candidates = if self.side == 0 {
            u64::MAX
        } else {
            let more = radius + slack(largest(centre) + radius);
            let s = [
                centre[0] - more,
                centre[2] - more,
                centre[0] + more,
                centre[2] + more,
            ];
            let end = [
                self.origin[0] + self.cell * self.side as f64,
                self.origin[1] + self.cell * self.side as f64,
            ];
            // Wholly off the grid (a number that is not one falls through
            // to the tests).
            if s[2] < self.origin[0] || s[3] < self.origin[1] || s[0] > end[0] || s[1] > end[1] {
                return 0;
            }
            let (i0, i1) = self.span(s[0], s[2], 0);
            let (j0, j1) = self.span(s[1], s[3], 1);
            let mut any = 0u64;
            for j in j0..=j1 {
                for i in i0..=i1 {
                    any |= self.cells[j * self.side + i];
                }
            }
            any
        };
        if candidates == 0 {
            return 0;
        }
        let mut mask = 0u64;
        for (bit, r) in &self.reaches {
            if candidates & (1u64 << bit) == 0 {
                continue;
            }
            let d = [
                r.at[0] - centre[0],
                r.at[1] - centre[1],
                r.at[2] - centre[2],
            ];
            let gap = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let within =
                r.radius + radius + slack(largest(r.at).max(largest(centre)) + r.radius + radius);
            if !matches!(gap.partial_cmp(&within), Some(std::cmp::Ordering::Greater)) {
                mask |= 1u64 << bit;
            }
        }
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_culls_by_default() {
        assert!(on_of(None));
        assert!(on_of(Some("on")));
        assert!(!on_of(Some(" Off ")));
        assert!(!on_of(Some("0")));
    }

    #[test]
    fn a_box_meets_a_light_within_its_reach_and_not_past_it() {
        let lo = [0.0, 0.0, 0.0];
        let hi = [1_600.0, 100.0, 1_600.0];
        let near = Reach::new([1_700.0, 50.0, 800.0], 200.0);
        let far = Reach::new([2_000.0, 50.0, 800.0], 200.0);
        let corner = Reach::new([1_800.0, 50.0, 1_800.0], 300.0);
        assert!(box_meets(lo, hi, &near));
        assert!(!box_meets(lo, hi, &far));
        // 283 from the corner: within 300.
        assert!(box_meets(lo, hi, &corner));
        assert_eq!(box_mask(lo, hi, &[far, near, far, corner]), 0b1010);
        // A light that is not a number is marked.
        assert!(box_meets(lo, hi, &Reach::new([f32::NAN, 0.0, 0.0], 1.0)));
    }

    #[test]
    fn the_slack_never_leaves_out_a_light_at_its_reach() {
        // Exactly at the reach's edge, and a little inside it, at 50 km.
        let lo = [5_000_000.0, 0.0, 0.0];
        let hi = [5_001_600.0, 0.0, 1_600.0];
        let edge = Reach::new([5_001_600.0 + 3_000.0, 0.0, 800.0], 3_000.0);
        assert!(box_meets(lo, hi, &edge));
        let beyond = Reach::new([5_001_600.0 + 4_000.0, 0.0, 800.0], 3_000.0);
        assert!(!box_meets(lo, hi, &beyond));
    }

    #[test]
    fn a_tiles_box_holds_its_cells_and_the_craters_reach() {
        let (lo, hi) = tile_box(
            [100.0, 5.0, -200.0],
            50.0,
            16,
            (-3.0, 40.0),
            [10.0, 20.0, 30.0],
            300.0,
        );
        assert!(lo[0] <= 100.0 - 10.0 - 300.0 && hi[0] >= 100.0 + 800.0 - 10.0 + 300.0);
        assert!(lo[1] <= 5.0 - 3.0 - 20.0 && hi[1] >= 5.0 + 40.0 - 20.0);
        assert!(lo[2] <= -200.0 - 30.0 - 300.0 && hi[2] >= -200.0 + 800.0 - 30.0 + 300.0);
        assert_eq!(height_span(&[3.0, -1.0, 7.0]), (-1.0, 7.0));
    }

    #[test]
    fn the_halves_are_exact() {
        for mask in [0u32, 1, 0xFFFF, 0x1_0000, 0xDEAD_BEEF, u32::MAX] {
            let [lo, hi] = halves(mask);
            assert_eq!((lo as u32) | ((hi as u32) << 16), mask);
        }
        assert_eq!(all(0), 0);
        assert_eq!(all(3), 0b111);
        assert_eq!(all(64), u64::MAX);
    }

    /// The grid against the plain test, over a scatter of copies and lights.
    #[test]
    fn the_fields_grid_marks_what_the_plain_test_marks() {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut points = Vec::new();
        for _ in 0..32 {
            let at = [
                next() * 40_000.0 - 20_000.0,
                next() * 2_000.0,
                next() * 40_000.0 - 20_000.0,
            ];
            points.push(Reach::new(at.map(|v| v as f32), (next() * 4_000.0) as f32));
        }
        let lamps: Vec<_> = (0..16)
            .map(|i| Reach::new([i as f32 * 900.0 - 7_000.0, 600.0, 1_000.0], 2_500.0))
            .collect();
        let field = Field::new(&points, &lamps);
        let mut marked = 0;
        for _ in 0..4_000 {
            let centre = [
                next() * 60_000.0 - 30_000.0,
                next() * 1_000.0,
                next() * 60_000.0 - 30_000.0,
            ];
            let radius = next() * 1_500.0;
            let mut plain = 0u64;
            for (bit, r) in points
                .iter()
                .enumerate()
                .chain(lamps.iter().enumerate().map(|(i, r)| (32 + i, r)))
            {
                let gap = ((r.at[0] - centre[0]).powi(2)
                    + (r.at[1] - centre[1]).powi(2)
                    + (r.at[2] - centre[2]).powi(2))
                .sqrt();
                if gap <= r.radius + radius {
                    plain |= 1 << bit;
                }
            }
            let mask = field.mask(centre, radius);
            assert_eq!(mask & plain, plain, "every light the plain test marks");
            marked += mask.count_ones();
        }
        assert!(marked > 0);
        assert_eq!(Field::new(&[], &[]).mask([0.0; 3], 10.0), 0);
    }
}
