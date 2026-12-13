//! **The distant spires as geometry** (N17 of
//! `docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md`; ADR 0047): a ring of mountains
//! built from a dome's painted skyline, for the modern sky
//! (`MERCS_SKY=modern`) to draw in place of its painted range.
//!
//! **What it keeps.** Seen from the ring's centre, every column's crest
//! stands at the elevation the painted skyline stands at
//! ([`crate::sky::silhouette`], the column's mountain in texels of the
//! ring's strip), so a map keeps its own skyline, needle for needle. Nothing
//! rises above that line: the height at any radius is capped at the
//! painted line's elevation seen from the centre.
//!
//! **What it adds**: depth. Each column's crest lies on one ring
//! ([`Shape::crest`]) beyond the play area, with slopes falling inward and
//! outward over a width that grows with the crest's height, and two octaves
//! of ridged value noise that only cut the rock away (never raise it past
//! the line). From anywhere but the centre the ring now shows parallax, and
//! it takes the world's light and fog.
//!
//! **How it is drawn without a depth of its own.** The rows are rings of
//! one radius each, shared by every column, and the triangles are listed
//! outermost row first. From an eye inside the innermost ring the distance
//! from the centre only grows along any ray once the ray is inside the
//! annulus, so a triangle of an outer row is always farther along any ray
//! than one of an inner row: drawn in this order with back faces culled,
//! painter's order is exact between rows. Within a row two front faces can
//! meet one ray only where the noise folds the surface; the rows are thin
//! enough that this is rare and small.
//!
//! **Deterministic**: integer hashes and the four arithmetic operations
//! plus `sqrt` (correctly rounded on every machine); the sine and cosine
//! round the ring are a fixed polynomial ([`turn`]), not a library's.
//! The same skyline and shape give the same bytes everywhere.

/// The rows' offsets from the crest, in multiples of the shape's
/// [`Shape::width`]: fine near the crest, coarser out on the aprons; the
/// outer side runs farther, so the range has depth behind its crest.
pub const ROWS: [f32; 21] = [
    -3.0, -2.2, -1.6, -1.15, -0.8, -0.55, -0.36, -0.22, -0.11, -0.04, 0.0, 0.05, 0.13, 0.25, 0.42,
    0.65, 0.95, 1.35, 1.9, 2.7, 3.8,
];

/// **The ring's shape**, world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// The painted ring's radius and top, which the skyline's heights are
    /// shares of: the elevation of a column's crest seen from the centre is
    /// `share * top / radius`.
    pub ring_radius: f32,
    pub ring_top: f32,
    /// The crest's radius from the centre.
    pub crest: f32,
    /// The slopes' half-width at the crest's tallest: a column's own width
    /// is this times the root of its height's share of the tallest, held
    /// over [`Shape::least_width`].
    pub width: f32,
    pub least_width: f32,
    /// Columns round (the strip's own, or fewer by taking each group's
    /// tallest).
    pub columns: usize,
    /// The noise's seed.
    pub seed: u32,
}

/// **The mesh**: positions about the ring's centre (`y` up, the base at
/// zero), their normals, each corner's place in the painted strip (`u`
/// round from azimuth 0, `atan2(x, z)`; `v` from the strip's top, the
/// height seen from the centre as the painted ring would show it), each
/// corner's colour (the column's mean rock), and the triangles, outermost
/// row first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub texels: Vec<[f32; 2]>,
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    /// The innermost and outermost row's radius, and the tallest corner.
    pub inner: f32,
    pub outer: f32,
    pub top: f32,
}

impl Mesh {
    /// The triangles.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

/// **The sine and cosine of a turn**, `t` in turns, from a fixed
/// polynomial: the angle reduced to an eighth of a turn and a Taylor
/// series to the 13th power there, good to about 1e-7.
#[must_use]
pub fn turn(t: f32) -> (f32, f32) {
    let t = f64::from(t) - f64::from(t).floor();
    // Octant and the angle within it.
    let scaled = t * 8.0;
    let octant = scaled.floor() as i64;
    let within = (scaled - octant as f64) / 8.0; // 0..1/8 of a turn
    let a = within * std::f64::consts::TAU;
    let series = |x: f64| -> (f64, f64) {
        let x2 = x * x;
        let mut sin = x;
        let mut cos = 1.0;
        let mut term_s = x;
        let mut term_c = 1.0;
        for k in 1..8 {
            let k = f64::from(k);
            term_s = -term_s * x2 / ((2.0 * k) * (2.0 * k + 1.0));
            term_c = -term_c * x2 / ((2.0 * k - 1.0) * (2.0 * k));
            sin += term_s;
            cos += term_c;
        }
        (sin, cos)
    };
    let (s, c) = series(a);
    // Rotate by the octant's whole eighths.
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let (s, c) = match octant.rem_euclid(8) {
        0 => (s, c),
        1 => (h * (s + c), h * (c - s)),
        2 => (c, -s),
        3 => (h * (c - s), -h * (s + c)),
        4 => (-s, -c),
        5 => (-h * (s + c), h * (s - c)),
        6 => (-c, s),
        _ => (h * (s - c), h * (s + c)),
    };
    (s as f32, c as f32)
}

/// The lowbias32 hash.
fn mix32(v: u32) -> u32 {
    let mut x = v;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn lattice(x: i64, y: i64, period: i64, seed: u32) -> f32 {
    let x = x.rem_euclid(period) as u32;
    let h = mix32(x ^ mix32((y as u32) ^ mix32(seed)));
    (h & 0xFFFF) as f32 / 65_535.0
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Value noise at `(x, y)` cells, periodic in `x` over `period`, `0..1`.
fn value(x: f32, y: f32, period: i64, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - x0), smooth(y - y0));
    let (ix, iy) = (x0 as i64, y0 as i64);
    let a = lattice(ix, iy, period, seed);
    let b = lattice(ix + 1, iy, period, seed);
    let c = lattice(ix, iy + 1, period, seed);
    let d = lattice(ix + 1, iy + 1, period, seed);
    let top = a + (b - a) * fx;
    let bottom = c + (d - c) * fx;
    top + (bottom - top) * fy
}

/// Ridged: one at the ridge lines, falling to nothing between.
fn ridged(x: f32, y: f32, period: i64, seed: u32) -> f32 {
    let v = 1.0 - (value(x, y, period, seed) * 2.0 - 1.0).abs();
    v * v
}

/// The slope's fall at `u` widths from the crest: one at the crest, half at
/// one width, a twentieth past three; a rational curve, no exponential.
fn fall(u: f32) -> f32 {
    let q = 1.0 + 0.6 * u * u;
    1.0 / (q * q)
}

/// **The painted skyline's treads made ramps** (W9, the owner's Q13 of
/// stage 3: the spires' tops "jagged", a ridge climbing in short
/// flat-topped steps).
///
/// The skyline is read in whole texels (`crate::sky::silhouette` counts a
/// column's mountain texels), so a ridge the painting rises slowly along
/// reads as runs of equal height, each a texel above the last: a tread,
/// then a one-texel riser across one column. At the spires' crest a texel
/// of the 128-row strip is about 26 m and a column about 40 m (bet5scn1),
/// so the ridge climbs in steps of 26 m: the staircase. The true line lies
/// somewhere within the texel above each count, so this reads it as the
/// line through the middle of each tread: between two runs one texel
/// apart, each column takes the height on the straight line from one run's
/// middle to the next's; a jump of more than a texel (a cliff, a needle's
/// side) keeps its edge, and a run's middle keeps its own height, so every
/// peak and needle stands as tall as it was. Circular: the last column
/// meets the first. Heights stay within a texel of the count.
#[must_use]
pub fn untread(heights: &[f32]) -> Vec<f32> {
    let n = heights.len();
    // Where a run starts: a column unlike the one before it (round).
    let Some(first) = (0..n).find(|&i| heights[i] != heights[(i + n - 1) % n]) else {
        return heights.to_vec();
    };
    // Runs from `first`, round: (start, length, height), start unrolled.
    let mut runs: Vec<(usize, usize, f32)> = Vec::new();
    let mut at = first;
    while at < first + n {
        let height = heights[at % n];
        let mut length = 1;
        while length < n && heights[(at + length) % n] == height {
            length += 1;
        }
        runs.push((at, length, height));
        at += length;
    }
    let count = runs.len();
    let middle = |k: usize| -> f32 {
        let (start, length, _) = runs[k];
        start as f32 + (length as f32 - 1.0) / 2.0
    };
    let mut out = heights.to_vec();
    for k in 0..count {
        let (start, length, height) = runs[k];
        let m = middle(k);
        let before = (k + count - 1) % count;
        let after = (k + 1) % count;
        // The neighbours' middles, unrolled to lie either side of this one.
        let mut m_before = middle(before);
        if m_before >= m {
            m_before -= n as f32;
        }
        let mut m_after = middle(after);
        if m_after <= m {
            m_after += n as f32;
        }
        for offset in 0..length {
            let i = start + offset;
            let x = i as f32;
            let (neighbour, m_neighbour) = if x < m {
                (runs[before].2, m_before)
            } else if x > m {
                (runs[after].2, m_after)
            } else {
                continue;
            };
            if (neighbour - height).abs() != 1.0 {
                continue;
            }
            let t = (x - m) / (m_neighbour - m);
            out[i % n] = height + (neighbour - height) * t;
        }
    }
    out
}

/// **The painted strip draped by height** (W9, the owner's Q13: the
/// texture just under the spires' ridge "streaked vertically").
///
/// [`build`] gives each corner the painted strip's row the centre would
/// see it at, `h * ring_radius / r`. Near the crest the rows' heights are
/// capped at the painted line seen from the centre (`h <= r * tangent`),
/// so every capped row lies on one sight line from the centre and takes
/// the same strip row, the column's topmost: the band under the ridge,
/// which an eye off the centre sees as a steep face, is one texel row
/// stretched down it, a vertical streak a column. And at a one-texel step
/// between two columns the sample between them reaches the lower column's
/// clear texel above its mountain, which the shader draws in the column's
/// mean colour: a dark notch at every riser.
///
/// Draped instead, a corner takes the strip row at its own height's share
/// of its column's crest, from the column's mountain foot (`v = 1`) up to
/// half a texel inside the lowest of its own and its two neighbours'
/// painted tops (`tops`, texels of a `rows`-tall strip), so every row under
/// the ridge takes its own texel row, and no sample between two columns
/// reaches past either's mountain.
pub fn drape_by_height(mesh: &mut Mesh, tops: &[f32], rows: u32) {
    let columns = tops.len();
    if columns == 0 || mesh.positions.len() != ROWS.len() * columns {
        return;
    }
    let Some(crest_row) = ROWS.iter().position(|&r| r == 0.0) else {
        return;
    };
    let rows = rows.max(1) as f32;
    for j in 0..columns {
        let lowest = tops[(j + columns - 1) % columns]
            .min(tops[j])
            .min(tops[(j + 1) % columns]);
        let safe = ((lowest - 0.5) / rows).clamp(0.0, 1.0);
        let crest = mesh.positions[crest_row * columns + j][1];
        for k in 0..ROWS.len() {
            let i = k * columns + j;
            let share = if crest > 0.0 {
                (mesh.positions[i][1] / crest).clamp(0.0, 1.0)
            } else {
                0.0
            };
            mesh.texels[i][1] = 1.0 - safe * share;
        }
    }
}

/// Where [`drape_top`] begins to take over from the centre's mapping: the
/// corner's height as a share of its column's crest.
pub const DRAPE_TOP_FROM: f32 = 0.8;

/// **The top draped by height, the rest as the centre sees it** (W9, the
/// default): [`build`]'s mapping held inside the painted tops as
/// [`keep_inside_tops`] holds it, blended into [`drape_by_height`]'s over
/// the top fifth of each column's height (a smoothstep from
/// [`DRAPE_TOP_FROM`] of the crest's height to the crest), where the two
/// meet. So the band under the ridge takes its own strip rows and no notch,
/// and the faces below keep the look N17 and S9 gave them.
pub fn drape_top(mesh: &mut Mesh, tops: &[f32], rows: u32) {
    let columns = tops.len();
    if columns == 0 || mesh.positions.len() != ROWS.len() * columns {
        return;
    }
    let Some(crest_row) = ROWS.iter().position(|&r| r == 0.0) else {
        return;
    };
    let mut centre = mesh.clone();
    keep_inside_tops(&mut centre, tops, rows);
    let mut draped = mesh.clone();
    drape_by_height(&mut draped, tops, rows);
    for j in 0..columns {
        let crest = mesh.positions[crest_row * columns + j][1];
        for k in 0..ROWS.len() {
            let i = k * columns + j;
            let share = if crest > 0.0 {
                (mesh.positions[i][1] / crest).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let x = ((share - DRAPE_TOP_FROM) / (1.0 - DRAPE_TOP_FROM)).clamp(0.0, 1.0);
            let t = x * x * (3.0 - 2.0 * x);
            let (c, d) = (centre.texels[i][1], draped.texels[i][1]);
            mesh.texels[i][1] = c + (d - c) * t;
        }
    }
}

/// **Only the risers' notches mended** (W9, a review choice beside
/// [`drape_by_height`]): [`build`]'s mapping as the centre sees it, each
/// corner's strip row held no higher than half a texel inside the lowest
/// of its own and its two neighbours' painted tops (`tops`, texels of a
/// `rows`-tall strip). The band under the ridge keeps its one stretched
/// row.
pub fn keep_inside_tops(mesh: &mut Mesh, tops: &[f32], rows: u32) {
    let columns = tops.len();
    if columns == 0 || mesh.positions.len() != ROWS.len() * columns {
        return;
    }
    let rows = rows.max(1) as f32;
    for j in 0..columns {
        let lowest = tops[(j + columns - 1) % columns]
            .min(tops[j])
            .min(tops[(j + 1) % columns]);
        let highest_row = 1.0 - ((lowest - 0.5) / rows).clamp(0.0, 1.0);
        for k in 0..ROWS.len() {
            let texel = &mut mesh.texels[k * columns + j];
            texel[1] = texel[1].max(highest_row);
        }
    }
}

/// **The ring's wrap given corners of its own** (wave 5, W13, the owner's
/// flight note: "several unusual vertical lines going up" the spire due
/// north). [`build`] closes the ring through its indices, so the quads
/// between the last column and the first take the first column's corners,
/// whose `u` is `0.5 / columns` against the last's `1 - 0.5 / columns`:
/// across that one quad, a column's width at azimuth 0, the strip is
/// sampled backwards over its whole round, every column's streaks squeezed
/// into it. Here each row's first corner is copied after the mesh with `u`
/// one more (the strip's sampler repeats round), and the wrap's quads take
/// the copies. Positions, normals, colours and the triangles' order are
/// unchanged; [`build`]'s mesh grows by one corner a row. Call it after
/// the drapes, which read the mesh as [`build`] laid it.
pub fn close_seam(mesh: &mut Mesh, columns: usize) {
    let rows = ROWS.len();
    if columns < 3 || mesh.positions.len() != rows * columns {
        return;
    }
    let base = (rows * columns) as u32;
    for k in 0..rows {
        let i = k * columns;
        mesh.positions.push(mesh.positions[i]);
        mesh.normals.push(mesh.normals[i]);
        let [u, v] = mesh.texels[i];
        mesh.texels.push([u + 1.0, v]);
        mesh.colours.push(mesh.colours[i]);
    }
    let column = |i: u32| i as usize % columns;
    for triangle in mesh.indices.chunks_exact_mut(3) {
        let wraps = triangle.iter().any(|&i| column(i) == columns - 1)
            && triangle.iter().any(|&i| column(i) == 0);
        if wraps {
            for i in triangle.iter_mut().filter(|i| column(**i) == 0) {
                *i = base + (*i as usize / columns) as u32;
            }
        }
    }
}

/// The height under which [`build`] takes a quad for flat on the ground and
/// skips it (all four corners), world units: a metre.
const FLAT_UNDER: f32 = 100.0;

/// **Each spire's feet filled down to the innermost row** (wave 5, W14, the
/// owner's Q16 of stage 7: "one spire out to 55 degrees ... looks like it's
/// floating above the ground and may need to be settled"). [`build`] skips
/// a quad whose four corners all stand under [`FLAT_UNDER`], as flat on the
/// ground; under each spire that leaves its innermost rows out (the slope
/// falls to nothing well inside the inner row) between the lowest quad
/// drawn and the innermost row [`hang_skirt`] hangs from. From an eye a few
/// metres up those quads lie a hair under the horizon, and where the
/// world's ground stops short of them (the relief ground drawn to its
/// square, lower than the floor plane) the sky shows through, a pale band
/// under the spire's foot. Here, for each column whose quads are not all
/// flat, the flat quads under its lowest drawn quad are added, wound as
/// [`build`] winds them, after its triangles (they are the innermost); a
/// column flat all the way out (a gap between spires) is left as it was.
/// The corners no quad of [`build`]'s used take the strip's row of the
/// lowest corner of their column that one does, so the feet are the rock
/// of the spire's foot above them, not the glow painted along the strip's
/// bottom (and the skirt, which takes the innermost corners' row, with
/// them). Call it on [`build`]'s layout after the drapes (which map every
/// corner's strip row again) and before [`close_seam`], which takes the
/// wrap's added quads with the rest. Returns the quads added.
pub fn fill_feet(mesh: &mut Mesh, columns: usize) -> usize {
    let rows = ROWS.len();
    if columns < 3 || mesh.positions.len() != rows * columns {
        return 0;
    }
    let low = |k: usize, j: usize| mesh.positions[k * columns + j][1] < FLAT_UNDER;
    // Each column of quads' lowest drawn quad, none where it is flat out.
    let lowest: Vec<Option<usize>> = (0..columns)
        .map(|j| {
            let j1 = (j + 1) % columns;
            (0..rows - 1).find(|&k| !(low(k, j) && low(k, j1) && low(k + 1, j) && low(k + 1, j1)))
        })
        .collect();
    // The corners under the lowest a drawn quad uses take its strip row.
    for j in 0..columns {
        let used = [lowest[(j + columns - 1) % columns], lowest[j]]
            .into_iter()
            .flatten()
            .min();
        if let Some(from) = used {
            let v = mesh.texels[from * columns + j][1];
            for k in 0..from {
                mesh.texels[k * columns + j][1] = v;
            }
        }
    }
    let mut added = Vec::new();
    for (j, lowest) in lowest.iter().enumerate() {
        let j1 = (j + 1) % columns;
        let Some(lowest) = *lowest else {
            continue;
        };
        for k in 0..lowest {
            let a = (k * columns + j) as u32;
            let b = (k * columns + j1) as u32;
            let c = ((k + 1) * columns + j) as u32;
            let d = ((k + 1) * columns + j1) as u32;
            added.extend([a, c, d, a, d, b]);
        }
    }
    let quads = added.len() / 6;
    mesh.indices.extend(added);
    quads
}

/// **A skirt hung from the innermost row** (wave 5, W13, the owner's flight
/// note on gra4scn1: "the bottoms of the spires are also exposed at ground
/// level ... making them see-through at the bottom"). [`build`]'s innermost
/// row stands at a fortieth of each crest's height (`fall` three widths
/// in), 70 m up under the tallest, and nothing is under it: from an eye on
/// the ground the sky shows beneath every spire's foot, between it and the
/// world's farthest ground. The skirt hangs a wall from each corner of that
/// row straight down to `depth` under the floor's plane, facing the centre,
/// in the row's own colour and strip row, drawn last (it is the innermost):
/// the spires are drawn behind everything the world draws, so the skirt
/// shows only where the world leaves the frame clear under them. After
/// [`close_seam`] when `seamed`, whose copies it takes at the wrap.
pub fn hang_skirt(mesh: &mut Mesh, columns: usize, depth: f32, seamed: bool) {
    let rows = ROWS.len();
    let expected = rows * columns + if seamed { rows } else { 0 };
    if columns < 3 || mesh.positions.len() != expected {
        return;
    }
    let base = mesh.positions.len() as u32;
    // The row's corners round, the wrap's own copy last where there is one.
    let mut top: Vec<u32> = (0..columns as u32).collect();
    top.push(if seamed { (rows * columns) as u32 } else { 0 });
    for &t in &top {
        let p = mesh.positions[t as usize];
        let r = (p[0] * p[0] + p[2] * p[2]).sqrt().max(1.0);
        mesh.positions.push([p[0], -depth, p[2]]);
        mesh.normals.push([-p[0] / r, 0.0, -p[2] / r]);
        mesh.texels.push(mesh.texels[t as usize]);
        mesh.colours.push(mesh.colours[t as usize]);
    }
    for j in 0..columns as u32 {
        let (a, b) = (base + j, base + j + 1);
        let (c, d) = (top[j as usize], top[j as usize + 1]);
        mesh.indices.extend([a, c, d, a, d, b]);
    }
}

/// **Each column's crest share** at `columns` round from the strip's
/// `heights` (texels of a `rows`-tall strip): the tallest of each group, so
/// a needle one column wide survives fewer columns.
#[must_use]
pub fn crests(heights: &[f32], rows: u32, columns: usize) -> Vec<f32> {
    let n = heights.len().max(1);
    let columns = columns.clamp(1, n);
    (0..columns)
        .map(|c| {
            let from = c * n / columns;
            let to = ((c + 1) * n / columns).max(from + 1);
            heights[from..to.min(n)]
                .iter()
                .fold(0.0f32, |m, &h| m.max(h))
                / rows.max(1) as f32
        })
        .collect()
}

/// **Each column's colour** at `columns` round from the strip's own: the
/// mean of each group, as [`crests`] groups them.
#[must_use]
pub fn crests_colours(colours: &[[u8; 3]], columns: usize) -> Vec<[u8; 3]> {
    let n = colours.len().max(1);
    let columns = columns.clamp(1, n);
    (0..columns)
        .map(|c| {
            let from = c * n / columns;
            let to = ((c + 1) * n / columns).max(from + 1).min(n);
            let mut sum = [0u32; 3];
            for colour in colours.get(from..to).unwrap_or(&[]) {
                for (s, &v) in sum.iter_mut().zip(colour) {
                    *s += u32::from(v);
                }
            }
            let count = (to - from).max(1) as u32;
            sum.map(|s| ((s + count / 2) / count) as u8)
        })
        .collect()
}

/// **The mesh for a skyline**: `shares` each column's crest as a share of
/// the ring's top ([`crests`]), `colours` each column's mean rock (sRGB),
/// laid round from azimuth 0 as the strip is.
#[must_use]
pub fn build(shares: &[f32], colours: &[[u8; 3]], shape: &Shape) -> Mesh {
    let columns = shares.len();
    if columns < 3 || shape.ring_radius <= 0.0 || shape.crest <= 0.0 {
        return Mesh::default();
    }
    let tallest = shares.iter().fold(0.0f32, |m, &s| m.max(s)).max(1e-6);
    // The elevation's tangent of each column's crest seen from the centre.
    let tangent: Vec<f32> = shares
        .iter()
        .map(|s| s.clamp(0.0, 1.0) * shape.ring_top / shape.ring_radius)
        .collect();
    let rows = ROWS.len();
    let radius = |k: usize| -> f32 { shape.crest + ROWS[k] * shape.width };
    let width_of = |j: usize| -> f32 {
        let share = (shares[j] / tallest).clamp(0.0, 1.0);
        (shape.width * share.sqrt()).max(shape.least_width)
    };
    // Heights on the grid: row-major by row, then column.
    let mut height = vec![0.0f32; rows * columns];
    for k in 0..rows {
        let r = radius(k);
        for j in 0..columns {
            let crest_height = shape.crest * tangent[j];
            let u = (r - shape.crest) / width_of(j);
            // Two octaves that cut the rock away: gullies along the slope,
            // finer breaks across it.
            let around = j as f32 / columns as f32;
            let cut = 0.22 * ridged(around * 96.0, r / 120_000.0, 96, shape.seed)
                + 0.12 * ridged(around * 384.0, r / 35_000.0, 384, shape.seed ^ 0x51ab);
            let crest_keep = 1.0 - fall(u * 3.0);
            let h = crest_height * fall(u) * (1.0 - cut * crest_keep);
            // Never past the painted line, seen from the centre.
            height[k * columns + j] = h.min(r * tangent[j]).max(0.0);
        }
    }
    let mut mesh = Mesh {
        inner: radius(0),
        outer: radius(rows - 1),
        ..Mesh::default()
    };
    // Corners: one per grid point, round the ring (the last column meets
    // the first through the indices).
    let around: Vec<(f32, f32)> = (0..columns)
        .map(|j| turn((j as f32 + 0.5) / columns as f32))
        .collect();
    for k in 0..rows {
        let r = radius(k);
        for j in 0..columns {
            let (s, c) = around[j];
            let h = height[k * columns + j];
            mesh.positions.push([r * s, h, r * c]);
            mesh.top = mesh.top.max(h);
            // The normal from the grid's slopes, in polar terms turned out.
            let at = |kk: usize, jj: usize| height[kk * columns + jj % columns];
            let (k0, k1) = (k.saturating_sub(1), (k + 1).min(rows - 1));
            let dr = (radius(k1) - radius(k0)).max(1.0);
            let dh_dr = (at(k1, j) - at(k0, j)) / dr;
            let arc = r * std::f32::consts::TAU / columns as f32;
            let dh_dt = (at(k, j + 1) - at(k, j + columns - 1)) / (2.0 * arc).max(1.0);
            // Outward (s, c), along the ring (c, -s): n = up - dh_dr out - dh_dt along.
            let n = [-dh_dr * s - dh_dt * c, 1.0, -dh_dr * c + dh_dt * s];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            mesh.normals
                .push([n[0] / length, n[1] / length, n[2] / length]);
            let seen = if r > 0.0 {
                h * shape.ring_radius / r
            } else {
                0.0
            };
            mesh.texels.push([
                (j as f32 + 0.5) / columns as f32,
                (1.0 - seen / shape.ring_top.max(1.0)).clamp(0.0, 1.0),
            ]);
            let colour = colours.get(j).copied().unwrap_or([96, 96, 96]);
            mesh.colours.push([colour[0], colour[1], colour[2], 255]);
        }
    }
    // Triangles, outermost row first; a quad flat on the ground is skipped.
    // Wound so that its face, seen from the centre side and above, is the
    // front (counter-clockwise looking down its normal).
    for k in (0..rows - 1).rev() {
        for j in 0..columns {
            let j1 = (j + 1) % columns;
            let a = (k * columns + j) as u32;
            let b = (k * columns + j1) as u32;
            let c = ((k + 1) * columns + j) as u32;
            let d = ((k + 1) * columns + j1) as u32;
            let flat = [a, b, c, d]
                .iter()
                .all(|&i| mesh.positions[i as usize][1] < FLAT_UNDER);
            if flat {
                continue;
            }
            // The outer pair first: c, d are the outer row.
            mesh.indices.extend([a, c, d, a, d, b]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape() -> Shape {
        Shape {
            ring_radius: 184_518.0,
            ring_top: 93_993.0,
            crest: 800_000.0,
            width: 160_000.0,
            least_width: 15_000.0,
            columns: 64,
            seed: 7,
        }
    }

    /// **The polynomial turn is a sine and cosine**: on the unit circle
    /// everywhere, a quarter turn on is the cosine and less the sine, its
    /// known values at a twelfth and an eighth, and exact at the quarters.
    /// (Compared against identities, not a library's sine, which this file
    /// may not call.)
    #[test]
    fn the_turn_is_a_sine_and_cosine() {
        for k in 0..=4096 {
            let t = k as f32 / 4096.0;
            let (s, c) = turn(t);
            assert!((s * s + c * c - 1.0).abs() < 2e-6, "{t}");
            let (s2, c2) = turn(t + 0.25);
            assert!((s2 - c).abs() < 2e-6 && (c2 + s).abs() < 2e-6, "{t}");
            // Twice the angle: sin 2a = 2 sin a cos a.
            let (s4, _) = turn(2.0 * t);
            assert!((s4 - 2.0 * s * c).abs() < 4e-6, "{t}");
        }
        let (s, c) = turn(1.0 / 12.0);
        assert!((s - 0.5).abs() < 1e-6 && (c - 0.75f32.sqrt()).abs() < 1e-6);
        let (s, c) = turn(0.125);
        assert!((s - 0.5f32.sqrt()).abs() < 1e-6 && (c - 0.5f32.sqrt()).abs() < 1e-6);
        assert_eq!(turn(0.25), (1.0, 0.0));
        assert_eq!(turn(0.0), (0.0, 1.0));
    }

    /// **The skyline is kept, and never exceeded**: seen from the centre,
    /// each column's highest corner stands at the painted crest's elevation
    /// (the crest row's own corner) and no corner of the column above it.
    #[test]
    fn the_crest_is_the_painted_line_and_nothing_rises_past_it() {
        let shares: Vec<f32> = (0..64)
            .map(|j| 0.1 + 0.6 * ((j * 37) % 64) as f32 / 64.0)
            .collect();
        let colours = vec![[90, 80, 70]; 64];
        let s = shape();
        let mesh = build(&shares, &colours, &s);
        let crest_row = ROWS.iter().position(|&r| r == 0.0).unwrap();
        for (j, share) in shares.iter().enumerate() {
            let want = share * s.ring_top / s.ring_radius;
            let mut best = 0.0f32;
            for k in 0..ROWS.len() {
                let p = mesh.positions[k * 64 + j];
                let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
                let seen = p[1] / r;
                assert!(
                    seen <= want * 1.0001,
                    "column {j} row {k}: {seen} over {want}"
                );
                best = best.max(seen);
            }
            let crest = mesh.positions[crest_row * 64 + j];
            let r = (crest[0] * crest[0] + crest[2] * crest[2]).sqrt();
            assert!(
                (crest[1] / r - want).abs() < want * 0.02 + 1e-5,
                "column {j}"
            );
            assert!((best - want).abs() < want * 0.02 + 1e-5);
        }
    }

    /// **Outermost row first**: every triangle's farthest corner from the
    /// centre lies no nearer than the next triangle's, row by row.
    #[test]
    fn the_triangles_run_from_the_outer_row_in() {
        let shares = vec![0.5; 64];
        let mesh = build(&shares, &[[90, 80, 70]; 64], &shape());
        let row_of = |i: u32| i as usize / 64;
        let mut last = usize::MAX;
        for tri in mesh.indices.chunks_exact(3) {
            let row = tri.iter().map(|&i| row_of(i)).min().unwrap();
            assert!(row <= last, "row {row} after {last}");
            last = row;
        }
        assert!(mesh.triangles() > 0);
    }

    /// **Each triangle faces the centre side or the sky**: its winding's
    /// normal agrees with the corners' own normals, so a renderer culling
    /// back faces keeps the slopes the centre sees.
    #[test]
    fn the_winding_faces_the_normals() {
        let shares: Vec<f32> = (0..64)
            .map(|j| 0.2 + 0.5 * ((j * 13) % 64) as f32 / 64.0)
            .collect();
        let mesh = build(&shares, &[[90, 80, 70]; 64], &shape());
        let mut agree = 0;
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| mesh.positions[i as usize]);
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let m = mesh.normals[tri[0] as usize];
            if n[0] * m[0] + n[1] * m[1] + n[2] * m[2] > 0.0 {
                agree += 1;
            }
        }
        assert_eq!(
            agree,
            mesh.triangles(),
            "every triangle wound with its normal"
        );
    }

    /// **The same bytes every time**, and a needle one column wide keeps
    /// its height through fewer columns.
    #[test]
    fn it_is_deterministic_and_keeps_needles() {
        let shares = vec![0.4; 64];
        let a = build(&shares, &[[1, 2, 3]; 64], &shape());
        let b = build(&shares, &[[1, 2, 3]; 64], &shape());
        assert_eq!(a, b);
        let mut strip = vec![10.0f32; 1024];
        strip[517] = 100.0;
        let c = crests(&strip, 128, 256);
        assert_eq!(c.len(), 256);
        assert!((c[129] - 100.0 / 128.0).abs() < 1e-6, "{}", c[129]);
        assert!((c[0] - 10.0 / 128.0).abs() < 1e-6);
    }

    /// **A staircase becomes a ramp, and nothing else moves much**: treads
    /// a texel apart join on the line through their middles (so no two
    /// neighbours along it are equal), each tread's middle keeps its
    /// height, a cliff and a needle keep their edges and heights, every
    /// height stays within a texel of its count, and it is round.
    #[test]
    fn untread_ramps_one_texel_steps_and_keeps_cliffs_and_needles() {
        // A climb of five treads of four columns, a cliff, a needle.
        let mut heights: Vec<f32> = (0..20).map(|i| 10.0 + (i / 4) as f32).collect();
        heights.extend([30.0; 6]);
        heights.extend([12.0, 12.0, 60.0, 12.0, 12.0]);
        heights.extend([10.0; 5]);
        let n = heights.len();
        let ramped = untread(&heights);
        for (i, (&h, &r)) in heights.iter().zip(&ramped).enumerate() {
            assert!((r - h).abs() <= 1.0, "column {i}: {h} to {r}");
        }
        // Along the climb the ramp rises strictly to the last tread's
        // middle (17.5).
        for i in 0..17 {
            assert!(ramped[i + 1] > ramped[i], "column {i}: {:?}", &ramped[..20]);
        }
        // A tread's middle between two columns: each takes the line's
        // height there, a quarter of a texel off the tread.
        assert!((ramped[9] - 11.875).abs() < 1e-5 && (ramped[10] - 12.125).abs() < 1e-5);
        // The cliff's top (30) and the needle (60) keep their heights and
        // edges: the columns beside them keep their own.
        assert_eq!(&ramped[20..26], &[30.0; 6]);
        assert_eq!(ramped[28], 60.0);
        assert_eq!((ramped[19], ramped[26], ramped[27]), (14.0, 12.0, 12.0));
        // Round: the tail (10) and the first tread (10) are one run, whose
        // middle, the last column, keeps its height; the climb starts there.
        assert_eq!(ramped[n - 1], 10.0);
        assert!(ramped[0] > 10.0 && ramped[0] < 10.5, "{}", ramped[0]);
        // A flat skyline is left alone.
        assert_eq!(untread(&[7.0; 9]), vec![7.0; 9]);
    }

    /// **Draped by height**: the crest takes half a texel inside the lowest
    /// of its column's and its neighbours' painted tops, the foot the strip's
    /// bottom, and the rows under the ridge take distinct strip rows where
    /// the centre's view gave one.
    #[test]
    fn the_drape_follows_each_corners_height() {
        let shares: Vec<f32> = (0..64)
            .map(|j| (40.0 + ((j * 13) % 9) as f32) / 128.0)
            .collect();
        let s = shape();
        let mut mesh = build(&shares, &[[90, 80, 70]; 64], &s);
        let crest_row = ROWS.iter().position(|&r| r == 0.0).unwrap();
        let tops: Vec<f32> = shares.iter().map(|share| share * 128.0).collect();
        drape_by_height(&mut mesh, &tops, 128);
        for j in 0..64 {
            let lowest = tops[(j + 63) % 64].min(tops[j]).min(tops[(j + 1) % 64]);
            let v = mesh.texels[crest_row * 64 + j][1];
            assert!(
                (v - (1.0 - (lowest - 0.5) / 128.0)).abs() < 1e-5,
                "column {j}: {v}"
            );
            let mut seen = Vec::new();
            for k in crest_row.saturating_sub(4)..=crest_row {
                let v = mesh.texels[k * 64 + j][1];
                assert!((0.0..=1.0).contains(&v));
                seen.push((v * 128.0 * 4.0).round() as i32);
            }
            seen.dedup();
            assert!(seen.len() > 1, "column {j}: one strip row under the ridge");
        }
        // The top alone: the drape at and near the crest, the guarded
        // centre's mapping below a fifth of the crest's height down.
        let mut top = build(&shares, &[[90, 80, 70]; 64], &s);
        drape_top(&mut top, &tops, 128);
        let mut guard = top.clone();
        guard.texels = build(&shares, &[[90, 80, 70]; 64], &s).texels;
        keep_inside_tops(&mut guard, &tops, 128);
        for j in 0..64 {
            let crest = top.positions[crest_row * 64 + j][1];
            for k in 0..ROWS.len() {
                let i = k * 64 + j;
                let share = top.positions[i][1] / crest;
                if k == crest_row {
                    assert!((top.texels[i][1] - mesh.texels[i][1]).abs() < 1e-5);
                } else if share <= DRAPE_TOP_FROM {
                    assert!((top.texels[i][1] - guard.texels[i][1]).abs() < 1e-6);
                }
            }
        }
        // The guard alone: the centre's mapping, no corner above the
        // lowest neighbouring top, the rest untouched.
        let centre = build(&shares, &[[90, 80, 70]; 64], &s);
        let mut guarded = centre.clone();
        keep_inside_tops(&mut guarded, &tops, 128);
        for (i, (a, b)) in centre.texels.iter().zip(&guarded.texels).enumerate() {
            let j = i % 64;
            let lowest = tops[(j + 63) % 64].min(tops[j]).min(tops[(j + 1) % 64]);
            let highest = 1.0 - (lowest - 0.5) / 128.0;
            assert!(b[1] >= highest - 1e-6);
            if a[1] >= highest {
                assert_eq!(a, b);
            }
        }
    }

    /// **The wrap samples one column, not the round** (W13): before
    /// [`close_seam`] the wrap's quads span `u` across the whole strip; after,
    /// no triangle spans more than one column and a half, the wrap's take the
    /// copies (`u` past one), and the corners and the triangles' count and
    /// order are otherwise [`build`]'s.
    #[test]
    fn the_seam_closes_on_its_own_corners() {
        let shares: Vec<f32> = (0..64).map(|j| 0.2 + 0.01 * j as f32).collect();
        let mesh = build(&shares, &[[90, 80, 70]; 64], &shape());
        let span = |m: &Mesh| {
            m.indices
                .chunks_exact(3)
                .map(|t| {
                    let u: Vec<f32> = t.iter().map(|&i| m.texels[i as usize][0]).collect();
                    u.iter().fold(f32::MIN, |a, &b| a.max(b))
                        - u.iter().fold(f32::MAX, |a, &b| a.min(b))
                })
                .fold(0.0f32, f32::max)
        };
        assert!(span(&mesh) > 0.9, "the open wrap spans the round");
        let mut closed = mesh.clone();
        close_seam(&mut closed, 64);
        assert!(span(&closed) <= 1.5 / 64.0 + 1e-6, "{}", span(&closed));
        assert_eq!(closed.positions.len(), mesh.positions.len() + ROWS.len());
        assert_eq!(closed.indices.len(), mesh.indices.len());
        assert_eq!(
            &closed.positions[..mesh.positions.len()],
            &mesh.positions[..]
        );
        for (k, copy) in closed.texels[mesh.positions.len()..].iter().enumerate() {
            assert_eq!(
                *copy,
                [mesh.texels[k * 64][0] + 1.0, mesh.texels[k * 64][1]]
            );
        }
        let changed = mesh
            .indices
            .iter()
            .zip(&closed.indices)
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            changed > 0
                && closed.indices.iter().zip(&mesh.indices).all(|(c, m)| {
                    c == m || (*c as usize >= mesh.positions.len() && *m as usize % 64 == 0)
                })
        );
    }

    /// **The skirt hangs from the innermost row to the depth, facing the
    /// centre, drawn last** (W13): a wall under every column, wound with its
    /// normals, its tops the row's corners (the wrap's copy at the seam).
    #[test]
    fn the_skirt_hangs_under_the_innermost_row() {
        let shares: Vec<f32> = (0..64)
            .map(|j| 0.2 + 0.5 * ((j * 13) % 64) as f32 / 64.0)
            .collect();
        let mut mesh = build(&shares, &[[90, 80, 70]; 64], &shape());
        close_seam(&mut mesh, 64);
        let before = mesh.indices.len();
        let corners = mesh.positions.len();
        hang_skirt(&mut mesh, 64, 300_000.0, true);
        assert_eq!(mesh.positions.len(), corners + 65);
        assert_eq!(mesh.indices.len(), before + 64 * 6);
        for p in &mesh.positions[corners..] {
            assert_eq!(p[1], -300_000.0);
        }
        for tri in mesh.indices[before..].chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| mesh.positions[i as usize]);
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            // Toward the centre: against the corner's outward direction.
            assert!(n[0] * a[0] + n[2] * a[2] < 0.0, "a skirt face turned out");
            let m = mesh.normals[tri[0] as usize];
            assert!(n[0] * m[0] + n[1] * m[1] + n[2] * m[2] > 0.0);
            for &i in tri {
                let i = i as usize;
                assert!(i < 64 || i == ROWS.len() * 64 || i >= corners, "corner {i}");
            }
        }
        // Unseamed, the wrap's top is the first corner.
        let mut open = build(&shares, &[[90, 80, 70]; 64], &shape());
        hang_skirt(&mut open, 64, 1_000.0, false);
        assert_eq!(*open.indices.iter().rev().nth(3).unwrap(), 0);
    }

    /// **The feet filled down to the innermost row** (W14): under each
    /// column with a spire, every quad [`build`] skipped as flat is added
    /// below its lowest drawn quad, wound as [`build`] winds its own (the
    /// face up and toward the centre), so the column's quads run unbroken
    /// from the innermost row; a column flat all the way out (a gap) gets
    /// none.
    #[test]
    fn the_feet_reach_the_innermost_row() {
        // Tall spires among low ones, whose slopes fall to nothing well
        // inside the innermost row, and a gap.
        let mut shares: Vec<f32> = (0..64)
            .map(|j| if j % 8 == 0 { 0.7 } else { 0.04 })
            .collect();
        for gap in &mut shares[20..26] {
            *gap = 0.0;
        }
        let mut mesh = build(&shares, &[[90, 80, 70]; 64], &shape());
        let before = mesh.indices.len();
        let quads = fill_feet(&mut mesh, 64);
        assert!(quads > 0, "the inner rows were skipped");
        assert_eq!(mesh.indices.len(), before + quads * 6);
        let rows = ROWS.len();
        let quad_of = |tri: &[u32]| {
            let k = tri.iter().map(|&i| i as usize / 64).min().unwrap();
            let js: Vec<usize> = tri.iter().map(|&i| i as usize % 64).collect();
            let j = if js.contains(&63) && js.contains(&0) {
                63
            } else {
                *js.iter().min().unwrap()
            };
            (k, j)
        };
        let drawn: std::collections::HashSet<(usize, usize)> =
            mesh.indices.chunks_exact(3).map(quad_of).collect();
        for j in 0..64 {
            let column: Vec<usize> = (0..rows - 1).filter(|&k| drawn.contains(&(k, j))).collect();
            if column.is_empty() {
                assert!((20..25).contains(&j), "column {j} lost its quads");
                continue;
            }
            // Unbroken from the innermost row up to its last quad.
            assert_eq!(column[0], 0, "column {j}");
            assert!(
                column.windows(2).all(|w| w[1] == w[0] + 1),
                "column {j}: {column:?}"
            );
        }
        for tri in mesh.indices[before..].chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| mesh.positions[i as usize]);
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            // As the corner's own normal, the way build's faces turn.
            let m = mesh.normals[tri[0] as usize];
            assert!(
                n[0] * m[0] + n[1] * m[1] + n[2] * m[2] > 0.0,
                "a foot turned away"
            );
        }
        // Twice adds nothing more than once would on a fresh mesh, and a
        // mesh past build's layout is left alone.
        close_seam(&mut mesh, 64);
        assert_eq!(fill_feet(&mut mesh, 64), 0);
    }
}
