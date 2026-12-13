//! **The foliage's cover field** (ADR 0209): one scalar field over the
//! ground that says where the low cover grows, read alike by the placement
//! (here) and by the ground's shader (`terrain_ground.wgsl`'s
//! `foliage_cover`), so the green the ground carries lies exactly under the
//! plants and carries on where they are too small to draw.
//!
//! Value noise over an integer hash at four spacings (64, 16, 4 and 1 m),
//! wrapped every [`WRAP`] world units, **laid out once as a table** of
//! [`SIDE`] texels a side, half a metre each ([`texels`]): the shader reads
//! the table as a texture (one read a fragment; hashing the four octaves
//! there cost the GTX 960 1.45 ms a frame) from the eye's place modulo the
//! wrap, so no world coordinate reaches it, and the placement reads the
//! same bytes the same way ([`raw`]).

/// The field repeats every so many world units (640 m): a whole number of
/// every spacing.
pub const WRAP: f64 = 64_000.0;

/// World units a metre.
const METRE: f64 = 100.0;

/// The spacings of the field's three shaping octaves, metres, their seeds
/// and their shares of the raw field.
pub const OCTAVES: [(f64, u32, f64); 3] = [(64.0, 1, 0.40), (16.0, 2, 0.33), (4.0, 3, 0.27)];
/// The plant-scale octave that breaks the patches' edges up: its spacing,
/// seed and reach either way in the raw field's units.
pub const FINE: (f64, u32, f64) = (1.0, 4, 0.06);
/// The raw field's value where cover begins, and half the width of its edge.
pub const THRESHOLD: f64 = 0.5;
pub const EDGE: f64 = 0.03;

/// **The moisture's waves** (the owner, 2026-11-15: "some parts of the
/// ground being more lush and full of life and other parts being drier and
/// mostly bare earth"): four sines across the ground, each a whole number
/// of cycles along `x` and along `z` over [`MOISTURE_WRAP`], and its phase.
/// Wavelengths of 690 m to 1.3 km, so a lush or a dry part is a few hundred
/// metres across and the pattern does not repeat within a map.
pub const MOISTURE_WAVES: [(f64, f64, f64); 4] = [
    (5.0, 3.0, 0.0),
    (-4.0, 7.0, 1.3),
    (9.0, -2.0, 2.1),
    (2.0, 11.0, 4.0),
];
/// The moisture repeats every so many world units (7.68 km).
pub const MOISTURE_WRAP: f64 = 768_000.0;
/// The waves' sum (within 4 either way) the moisture is dry under and lush
/// over: about a fifth of the ground wholly dry, a fifth wholly lush.
pub const MOISTURE_EDGE: f64 = 1.3;
/// A wholly dry part's share of the candidates the average ground stands.
pub const DRY_STAND: f64 = 0.6;

/// **The moisture** at world `(x, z)` (units), 0 dry to 1 lush: where the
/// cover begins in the raw field moves with it ([`GroundLook::span`]), so
/// the lush parts are mostly covered and the dry mostly bare, and a plant
/// of the dry parts is tan ([`GroundLook::leaf`]). Sines, not a table: the
/// ground's shader computes the same four from the eye's place modulo the
/// wrap.
#[must_use]
pub fn moisture(x: f64, z: f64) -> f64 {
    let k = std::f64::consts::TAU / MOISTURE_WRAP;
    let (x, z) = (x.rem_euclid(MOISTURE_WRAP), z.rem_euclid(MOISTURE_WRAP));
    let sum: f64 = MOISTURE_WAVES
        .iter()
        .map(|&(i, j, phase)| (k * (i * x + j * z) + phase).sin())
        .sum();
    smoothstep(-MOISTURE_EDGE, MOISTURE_EDGE, sum)
}

/// **How dry the plants are** at moisture `m`, 0 green to 1 tan: none of
/// it from the middle of the moisture up, all of it where the ground is
/// wholly dry. The ground's shader takes the far cover's colour by the
/// same law.
#[must_use]
pub fn dryness(m: f64) -> f64 {
    (1.0 - 2.0 * m).clamp(0.0, 1.0)
}

/// Where the cover begins in the raw field at moisture `m`.
fn threshold(m: f64) -> f64 {
    THRESHOLD + (1.0 - 2.0 * m) * f64::from(ground_look().span)
}

/// `MERCS_FOLIAGE=off`: the meadow placed over a grassland's map as it was
/// (ADR 0201) in place of the foliage (ADR 0209), which is on unless this
/// is set off (the owner, having flown it, 2026-11-16: "On by default,
/// carpet removed").
pub const LEVER: &str = "MERCS_FOLIAGE";

/// Whether the foliage is drawn: [`LEVER`] not set off. Read each time, a
/// few times a frame, so a test that pins the lever is not answered from an
/// earlier test's word.
#[must_use]
pub fn chosen() -> bool {
    !off(std::env::var(LEVER).ok().as_deref())
}

/// `MERCS_FOLIAGE_GROUND=off`: the foliage without its ground layer (the
/// plants on the ground as it was), so each can be judged apart. On with
/// [`LEVER`] otherwise.
pub const GROUND_LEVER: &str = "MERCS_FOLIAGE_GROUND";

/// `MERCS_FOLIAGE_SHADOWS=off`: the foliage without its plants' shadows
/// laid on the ground (ADR 0209 section 5), so they can be judged apart.
/// On with [`LEVER`] otherwise.
pub const SHADOWS_LEVER: &str = "MERCS_FOLIAGE_SHADOWS";

/// Whether the plants' shadows are drawn: [`SHADOWS_LEVER`] not set off.
#[must_use]
pub fn shadows_chosen() -> bool {
    !off(std::env::var(SHADOWS_LEVER).ok().as_deref())
}

/// Whether a lever's word turns its part off.
fn off(word: Option<&str>) -> bool {
    word.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false" | "no"
        )
    })
}

/// `MERCS_FOLIAGE_LEAN=off`: the plants upright whatever their ground, as
/// they stood before (the control). Unset, each leans with the ground it
/// stands on by its kind's share ([`Lean::BUILT`]);
/// `MERCS_FOLIAGE_LEAN=<low>:<stalks>:<bushes>[:<foot>]` gives the shares
/// (0 to 1) in the built ones' place, to try a look.
pub const LEAN_LEVER: &str = "MERCS_FOLIAGE_LEAN";

/// `MERCS_FOLIAGE_LEAN_TRACE=<degrees>` (an instrument): each cell made
/// prints its steepest plant's place and ground where that is steeper.
pub const LEAN_TRACE_LEVER: &str = "MERCS_FOLIAGE_LEAN_TRACE";

/// **Which of [`Lean::axis`]'s shares a carpet kind takes**
/// ([`crate::scatter::carpet::KINDS`]' order): 0 the low cover (the short
/// grasses and tufts, the rosette, the weed, the flowers and the ferns:
/// blades and fronds that fan from the foot), 1 the stalks (thistle, seed
/// and tall grass, flower spikes, dock: knee-high stems that reach up), 2
/// the bushes.
pub const LEAN_TIERS: [u8; crate::scatter::carpet::KINDS.len()] =
    [0, 0, 1, 1, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 2, 2, 2, 2];

/// **How far a plant leans with the ground it stands on** (the owner on
/// checklist 25: "our foliage details all point directly upward
/// irrespective of the slope of the ground"). Two shares a plant, 0 to 1:
/// how far its own `+y` turns toward the ground's normal (by its kind's
/// tier, [`LEAN_TIERS`]: the low cover, the stalks, the bushes), and how
/// far its foot's plane is laid on the ground's. Looks, not derivations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lean {
    pub axis: [f32; 3],
    pub foot: f32,
}

impl Lean {
    /// The built shares. The low cover wholly with its ground, as the
    /// scatter's tufts and shrubs follow theirs on every other biome; the
    /// stalks three quarters of the way and the bushes half (a stem grows
    /// toward the light, the more the taller it is); every foot wholly on
    /// its ground, so that no root shows in the air on the downhill side
    /// and none is buried on the uphill one, whatever the axis's share.
    pub const BUILT: Lean = Lean {
        axis: [1.0, 0.75, 0.5],
        foot: 1.0,
    };

    /// Upright, as the plants stood before: [`LEAN_LEVER`] set off.
    pub const UPRIGHT: Lean = Lean {
        axis: [0.0; 3],
        foot: 0.0,
    };

    /// The lean [`LEAN_LEVER`]'s word asks for: none, or one that is
    /// neither off nor three or four shares, is the built.
    #[must_use]
    pub fn with(word: Option<&str>) -> Lean {
        if off(word) {
            return Lean::UPRIGHT;
        }
        let shares: Option<Vec<f32>> = word.map(|w| {
            w.split(':')
                .map(|v| v.trim().parse::<f32>().ok().filter(|v| v.is_finite()))
                .collect::<Option<Vec<f32>>>()
                .unwrap_or_default()
        });
        match shares.as_deref() {
            Some([low, stalks, bushes, rest @ ..]) if rest.len() <= 1 => Lean {
                axis: [*low, *stalks, *bushes].map(|v| v.clamp(0.0, 1.0)),
                foot: rest.first().map_or(1.0, |v| v.clamp(0.0, 1.0)),
            },
            _ => Lean::BUILT,
        }
    }

    /// Carpet kind `kind`'s shares: its axis's and its foot's.
    #[must_use]
    pub fn of(&self, kind: u8) -> [f32; 2] {
        let tier = LEAN_TIERS.get(usize::from(kind)).copied().unwrap_or(0);
        [self.axis[usize::from(tier).min(2)], self.foot]
    }

    /// **A corner of a plant placed on its ground**, as `foliage.wgsl`'s
    /// `foliage_place` places it (these are its lines, kept here so the
    /// arithmetic is tested): `v` the corner about the plant's foot, turned
    /// and widened; `across` the ground's unit normal's `x` and `z`; `axis`
    /// and `foot` the plant's shares. The foot's plane is turned by the
    /// least turn that takes `+y` to the normal, `foot` of the way (by the
    /// sine), and `+y` goes to the normal `axis` of the way. With both
    /// shares 0 the corner comes back as it was, to the bit.
    #[must_use]
    pub fn place(across: [f32; 2], axis: f32, foot: f32, v: [f32; 3]) -> [f32; 3] {
        let b = [across[0] * foot, across[1] * foot];
        let by = (1.0 - (b[0] * b[0] + b[1] * b[1])).max(0.0).sqrt();
        let k = 1.0 / (1.0 + by);
        let a = [across[0] * axis, across[1] * axis];
        let up = [
            a[0],
            (1.0 - (a[0] * a[0] + a[1] * a[1])).max(0.0).sqrt(),
            a[1],
        ];
        let right = [1.0 - k * b[0] * b[0], -b[0], -k * b[0] * b[1]];
        let ahead = [-k * b[0] * b[1], -b[1], 1.0 - k * b[1] * b[1]];
        std::array::from_fn(|i| right[i] * v[0] + up[i] * v[1] + ahead[i] * v[2])
    }
}

/// The plants' lean, [`LEAN_LEVER`] read once.
#[must_use]
pub fn lean() -> Lean {
    static LEAN: std::sync::OnceLock<Lean> = std::sync::OnceLock::new();
    *LEAN.get_or_init(|| Lean::with(std::env::var(LEAN_LEVER).ok().as_deref()))
}

/// `MERCS_FOLIAGE_TUNE=earth=r:g:b,amount=,under=r:g:b,canopy=r:g:b,far=a:b,
/// span=,dry=r:g:b,leaf=r:g:b` (any of them): the foliage's look numbers
/// over the built ones, each a look to be shown the owner, none derived.
pub const TUNE_LEVER: &str = "MERCS_FOLIAGE_TUNE";

/// Whether the ground layer is drawn: neither [`LEVER`] nor
/// [`GROUND_LEVER`] set off.
#[must_use]
pub fn ground_chosen() -> bool {
    chosen() && !off(std::env::var(GROUND_LEVER).ok().as_deref())
}

/// **The ground layer's look**: the bare earth's colour as a multiple of
/// the ground's brightness and how far the ground is drawn toward it; the
/// cover's colour under the plants as a multiple of the earth's (the earth
/// in their shade: near the eye the green is the plants' own) and where
/// they are too small to draw as a multiple of the ground's (their mean
/// colour); and the distances the one gives way to the other over, metres.
/// Then the moisture's: how far the cover's beginning moves in the raw
/// field either way (0: the same share of cover everywhere), the dry
/// parts' far cover as a multiple of the ground's brightness, and a dry
/// plant's colour as a multiple of its own brightness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundLook {
    pub earth: [f32; 3],
    pub amount: f32,
    pub under: [f32; 3],
    pub canopy: [f32; 3],
    /// World units, as the shader reads them.
    pub far: [f32; 2],
    pub span: f32,
    pub dry: [f32; 3],
    pub leaf: [f32; 3],
}

impl GroundLook {
    /// The look built: the first stills' (2026-11-15, the owner's "earth
    /// between cover"), not derived.
    pub const BUILT: GroundLook = GroundLook {
        earth: [1.6, 1.36, 0.98],
        amount: 0.9,
        under: [0.6, 0.68, 0.52],
        canopy: [0.52, 0.72, 0.42],
        far: [4_000.0, 17_000.0],
        span: 0.1,
        dry: [1.22, 1.08, 0.66],
        leaf: [1.5, 1.24, 0.66],
    };

    /// The look with [`TUNE_LEVER`]'s words over it; a word it does not
    /// know, or one that does not parse, changes nothing.
    #[must_use]
    pub fn with(mut self, text: &str) -> GroundLook {
        for part in text.split(',') {
            let Some((key, value)) = part.split_once('=') else {
                continue;
            };
            let n: Vec<f32> = value
                .split(':')
                .filter_map(|v| v.trim().parse().ok())
                .collect();
            match (key.trim(), n.as_slice()) {
                ("earth", [r, g, b]) => self.earth = [*r, *g, *b],
                ("amount", [a]) => self.amount = a.clamp(0.0, 1.0),
                ("under", [r, g, b]) => self.under = [*r, *g, *b],
                ("canopy", [r, g, b]) => self.canopy = [*r, *g, *b],
                ("far", [a, b]) if b > a => self.far = [*a * 100.0, *b * 100.0],
                ("span", [a]) => self.span = a.clamp(0.0, 0.25),
                ("dry", [r, g, b]) => self.dry = [*r, *g, *b],
                ("leaf", [r, g, b]) => self.leaf = [*r, *g, *b],
                _ => {}
            }
        }
        self
    }
}

/// The ground layer's look, [`TUNE_LEVER`] read once.
#[must_use]
pub fn ground_look() -> GroundLook {
    static LOOK: std::sync::OnceLock<GroundLook> = std::sync::OnceLock::new();
    *LOOK.get_or_init(|| {
        std::env::var(TUNE_LEVER).map_or(GroundLook::BUILT, |text| GroundLook::BUILT.with(&text))
    })
}

impl GroundLook {
    /// **The ground's colour under the plants** over a floor whose mean
    /// colour is `floor` (sRGB, 0 to 1), as the ground's shader draws it
    /// near the eye: what a plant's root is drawn in.
    #[must_use]
    pub fn under_plants(&self, floor: [f32; 3]) -> [f32; 3] {
        let lum = 0.299 * floor[0] + 0.587 * floor[1] + 0.114 * floor[2];
        std::array::from_fn(|k| {
            (floor[k] + (lum * self.earth[k] - floor[k]) * self.amount) * self.under[k]
        })
    }
}

/// The share of the cover's own colour the dust over it takes: it is the
/// earth under the plants that is thrown up, and a little of them.
pub const DUST_COVER: f32 = 0.3;

impl GroundLook {
    /// **The dust the ground gives up** where its cover is `cover` and its
    /// moisture `moisture` (each 0 to 1), over a floor whose mean colour is
    /// `floor` (sRGB, 0 to 1): the earth's colour as the ground's shader
    /// draws it, toward the cover's (green where lush, tan where dry) by
    /// [`DUST_COVER`] of the cover. The owner, 2026-11-15: the footsteps'
    /// dust was "still a bright green even when the steps are on the
    /// earthy ground".
    #[must_use]
    pub fn dust(&self, floor: [f32; 3], cover: f32, moisture: f32) -> [f32; 3] {
        let lum = 0.299 * floor[0] + 0.587 * floor[1] + 0.114 * floor[2];
        std::array::from_fn(|k| {
            let earth = floor[k] + (lum * self.earth[k] - floor[k]) * self.amount;
            let (green, tan) = (floor[k] * self.canopy[k], lum * self.dry[k]);
            // Tan by the plants' own law ([`dryness`]).
            let canopy = tan + (green - tan) * (moisture * 2.0).min(1.0);
            earth + (canopy - earth) * cover * DUST_COVER
        })
    }
}

fn hash(x: i64, z: i64, period: i64, seed: u32) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (xi, zi) = (x.rem_euclid(period) as u32, z.rem_euclid(period) as u32);
    let mut h = xi.wrapping_mul(0x9e37_79b9) ^ zi.wrapping_mul(0x85eb_ca6b) ^ seed;
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    f64::from(h & 0xffff) / 65535.0
}

/// Value noise in `[0, 1]` at `(x, z)` metres, a lattice point every `cell`
/// metres.
fn noise(x: f64, z: f64, cell: f64, seed: u32) -> f64 {
    #[allow(clippy::cast_possible_truncation)]
    let period = (WRAP / METRE / cell).round() as i64;
    let (px, pz) = (x / cell, z / cell);
    let (ix, iz) = (px.floor(), pz.floor());
    let (fx, fz) = (px - ix, pz - iz);
    let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    #[allow(clippy::cast_possible_truncation)]
    let (ix, iz) = (ix as i64, iz as i64);
    let a = hash(ix, iz, period, seed);
    let b = hash(ix + 1, iz, period, seed);
    let c = hash(ix, iz + 1, period, seed);
    let d = hash(ix + 1, iz + 1, period, seed);
    let (top, bottom) = (a + (b - a) * ux, c + (d - c) * ux);
    top + (bottom - top) * uz
}

/// The field as its octaves give it at `(x, z)` metres, about `[0.1,
/// 0.9]`: the shaping octaves and the plant-scale one. What the table is
/// checked against.
#[cfg(test)]
fn computed(x: f64, z: f64) -> f64 {
    let shaped: f64 = OCTAVES
        .iter()
        .map(|&(cell, seed, share)| share * noise(x, z, cell, seed))
        .sum();
    shaped + (noise(x, z, FINE.0, FINE.1) * 2.0 - 1.0) * FINE.2
}

/// The table's texels along a side: half a metre each across the wrap.
pub const SIDE: usize = 1_280;

/// **How a texel holds the field**: the field about its threshold, `GAIN`
/// times as steep, so a byte's steps are fine where an edge is drawn. The
/// shader's `FOLIAGE_GAIN` is this.
pub const GAIN: f64 = 1.6;

/// One octave's lattice, hashed once: [`noise`] over it is [`noise`]'s
/// own arithmetic with the four hashes read instead of made.
struct Lattice {
    cell: f64,
    period: usize,
    values: Vec<f64>,
}

impl Lattice {
    fn of(cell: f64, seed: u32) -> Lattice {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let period = (WRAP / METRE / cell).round() as usize;
        let mut values = Vec::with_capacity(period * period);
        for z in 0..period {
            for x in 0..period {
                values.push(hash(x as i64, z as i64, period as i64, seed));
            }
        }
        Lattice {
            cell,
            period,
            values,
        }
    }

    /// [`noise`] at `(x, z)` metres, within the wrap.
    fn at(&self, x: f64, z: f64) -> f64 {
        let (px, pz) = (x / self.cell, z / self.cell);
        let (ix, iz) = (px.floor(), pz.floor());
        let (fx, fz) = (px - ix, pz - iz);
        let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (ix, iz) = (ix as usize % self.period, iz as usize % self.period);
        let (jx, jz) = ((ix + 1) % self.period, (iz + 1) % self.period);
        let v = |i: usize, j: usize| self.values[j * self.period + i];
        let (a, b, c, d) = (v(ix, iz), v(jx, iz), v(ix, jz), v(jx, jz));
        let (top, bottom) = (a + (b - a) * ux, c + (d - c) * ux);
        top + (bottom - top) * uz
    }
}

/// A texel's byte for the field's value `v` ([`GAIN`]).
fn held(v: f64) -> u8 {
    let held = ((v - THRESHOLD) * GAIN + 0.5).clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        (held * 255.0).round() as u8
    }
}

/// **The field's table**: [`SIDE`]² bytes, row by row along `z`, each row
/// along `x`, texel `(i, j)` the field at its centre `((i + 0.5) / 2, (j +
/// 0.5) / 2)` metres, held as [`GAIN`] says. Made once, from each
/// octave's lattice hashed once (hashing at every texel took 1.7 s on the
/// GTX 960's machine, on whichever thread asked first); the dressing asks
/// for it while a map loads, so no frame and no cell waits on it.
#[must_use]
pub fn texels() -> &'static [u8] {
    static TABLE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let shaping = OCTAVES.map(|(cell, seed, share)| (Lattice::of(cell, seed), share));
        let fine = Lattice::of(FINE.0, FINE.1);
        let mut table = Vec::with_capacity(SIDE * SIDE);
        for j in 0..SIDE {
            for i in 0..SIDE {
                #[allow(clippy::cast_precision_loss)]
                let (x, z) = ((i as f64 + 0.5) * 0.5, (j as f64 + 0.5) * 0.5);
                let shaped: f64 = shaping
                    .iter()
                    .map(|(lattice, share)| share * lattice.at(x, z))
                    .sum();
                table.push(held(shaped + (fine.at(x, z) * 2.0 - 1.0) * FINE.2));
            }
        }
        table
    })
}

/// **The raw field** at world `(x, z)` (units): the table read as the
/// shader's sampler reads it (bilinear between texel centres, wrapped),
/// about `[0.19, 0.81]` (the table's range about the threshold).
#[must_use]
pub fn raw(x: f64, z: f64) -> f64 {
    let table = texels();
    let (tx, tz) = (
        x.rem_euclid(WRAP) / METRE * 2.0 - 0.5,
        z.rem_euclid(WRAP) / METRE * 2.0 - 0.5,
    );
    let (ix, iz) = (tx.floor(), tz.floor());
    let (fx, fz) = (tx - ix, tz - iz);
    #[allow(clippy::cast_possible_truncation)]
    let at = |i: f64, j: f64| -> f64 {
        let (i, j) = (
            (i as i64).rem_euclid(SIDE as i64) as usize,
            (j as i64).rem_euclid(SIDE as i64) as usize,
        );
        f64::from(table[j * SIDE + i]) / 255.0
    };
    let top = at(ix, iz) + (at(ix + 1.0, iz) - at(ix, iz)) * fx;
    let bottom = at(ix, iz + 1.0) + (at(ix + 1.0, iz + 1.0) - at(ix, iz + 1.0)) * fx;
    (top + (bottom - top) * fz - 0.5) / GAIN + THRESHOLD
}

/// **A slow field for the placement's own use** (which kind grows in a
/// patch, how tall): value noise in `[0, 1]` at world `(x, z)` (units), a
/// lattice point every `cell` metres (a divisor of the wrap), by `seed`.
#[must_use]
pub fn patch(x: f64, z: f64, cell: f64, seed: u32) -> f64 {
    noise(
        x.rem_euclid(WRAP) / METRE,
        z.rem_euclid(WRAP) / METRE,
        cell,
        0x100 + seed,
    )
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// **The cover** at world `(x, z)`, 0 bare earth to 1 covered: what the
/// ground's shader draws.
#[must_use]
pub fn cover(x: f64, z: f64) -> f64 {
    let t = threshold(moisture(x, z));
    smoothstep(t - EDGE, t + EDGE, raw(x, z))
}

/// **A candidate's chance of standing** at world `(x, z)`: none on the bare
/// earth, rising over the cover's edge to all of them in a patch's body, so
/// a patch is dense at its heart and loose at its rim; and fewer of them
/// in the dry parts ([`DRY_STAND`]), where the patches are smaller too:
/// by the plants' own law ([`dryness`]), so the average ground and the
/// lush stand every candidate, as the ground the owner approved did (the
/// first build thinned by the moisture itself, and the average ground
/// stood a fifth fewer).
#[must_use]
pub fn stand(x: f64, z: f64) -> f64 {
    let m = moisture(x, z);
    let t = threshold(m);
    smoothstep(t - EDGE, t + 3.0 * EDGE, raw(x, z)) * (1.0 - (1.0 - DRY_STAND) * dryness(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_the_octaves_field_at_its_texels_centres() {
        let table = texels();
        assert_eq!(table.len(), SIDE * SIDE);
        for j in (0..SIDE).step_by(37) {
            for i in (0..SIDE).step_by(41) {
                #[allow(clippy::cast_precision_loss)]
                let v = computed((i as f64 + 0.5) * 0.5, (j as f64 + 0.5) * 0.5);
                assert_eq!(table[j * SIDE + i], held(v), "texel ({i}, {j})");
            }
        }
        // And made fast enough to be asked for while a map loads.
        let began = std::time::Instant::now();
        let fine = Lattice::of(FINE.0, FINE.1);
        let sum: f64 = (0..SIDE).map(|i| fine.at(i as f64 * 0.5, 3.25)).sum();
        assert!(sum > 0.0 && began.elapsed().as_secs() < 5);
    }

    #[test]
    fn the_dust_is_the_earths_colour_and_not_the_floors_green() {
        let floor = [62.0 / 255.0, 88.0 / 255.0, 46.0 / 255.0];
        let look = GroundLook::BUILT;
        let bare = look.dust(floor, 0.0, 0.5);
        // The floor is green (more green than red); the earth is not.
        assert!(
            floor[1] > floor[0] && bare[0] > bare[1] && bare[1] > bare[2],
            "{bare:?}"
        );
        // Over lush cover it is greener than over bare earth, and still
        // nearer the earth's colour than the floor's.
        let lush = look.dust(floor, 1.0, 1.0);
        assert!(lush[1] - lush[0] > bare[1] - bare[0]);
        assert!(lush[0] > floor[0]);
    }

    #[test]
    fn the_moisture_wraps_and_makes_lush_parts_and_dry() {
        let (mut dry, mut lush, mut covered) = (0.0, 0.0, [0.0f64; 2]);
        let mut counted = [0.0f64; 2];
        let n = 160;
        for i in 0..n {
            for j in 0..n {
                let (x, z) = (f64::from(i) * 4_801.0, f64::from(j) * 4_799.0);
                let m = moisture(x, z);
                assert!((0.0..=1.0).contains(&m));
                assert!((m - moisture(x - MOISTURE_WRAP, z + 3.0 * MOISTURE_WRAP)).abs() < 1e-9);
                dry += f64::from(u8::from(m < 0.02));
                lush += f64::from(u8::from(m > 0.98));
                if !(0.2..=0.8).contains(&m) {
                    let k = usize::from(m > 0.5);
                    covered[k] += cover(x, z);
                    counted[k] += 1.0;
                }
            }
        }
        let all = f64::from(n * n);
        // Some of the ground wholly dry and some wholly lush, most between.
        assert!((0.05..0.35).contains(&(dry / all)), "dry {}", dry / all);
        assert!((0.05..0.35).contains(&(lush / all)), "lush {}", lush / all);
        // The dry parts mostly bare, the lush mostly covered.
        let (bare, full) = (covered[0] / counted[0], covered[1] / counted[1]);
        assert!(bare < 0.4 && full > 0.6, "dry {bare}, lush {full}");
    }

    #[test]
    fn the_field_wraps_and_covers_about_half_the_ground() {
        let mut covered = 0.0;
        let mut n = 0.0;
        for i in 0..200 {
            for j in 0..200 {
                let (x, z) = (f64::from(i) * 317.0, f64::from(j) * 293.0);
                let c = cover(x, z);
                assert!((0.0..=1.0).contains(&c));
                assert!((raw(x, z) - raw(x + WRAP, z - WRAP)).abs() < 1e-9);
                covered += c;
                n += 1.0;
            }
        }
        let share = covered / n;
        assert!((0.35..0.65).contains(&share), "cover {share}");
    }

    #[test]
    fn the_leans_lever_is_off_the_built_or_its_shares() {
        assert_eq!(Lean::with(None), Lean::BUILT);
        assert_eq!(Lean::with(Some("on")), Lean::BUILT);
        assert_eq!(Lean::with(Some("1:2")), Lean::BUILT);
        assert_eq!(Lean::with(Some("1:0.5:x")), Lean::BUILT);
        for word in ["off", "OFF", "0", "false", "no"] {
            assert_eq!(Lean::with(Some(word)), Lean::UPRIGHT, "{word}");
        }
        assert_eq!(
            Lean::with(Some("1:0.6:0.25")),
            Lean {
                axis: [1.0, 0.6, 0.25],
                foot: 1.0
            }
        );
        assert_eq!(
            Lean::with(Some(" 0.9 : 0.5 : 2 : 0 ")),
            Lean {
                axis: [0.9, 0.5, 1.0],
                foot: 0.0
            }
        );
        // Every tier is some kind's, and each kind's is the one its name says.
        let tier = |recipe: &str| {
            let kind = crate::scatter::carpet::KINDS
                .iter()
                .position(|k| k.recipe == recipe)
                .expect(recipe);
            LEAN_TIERS[kind]
        };
        for (recipe, expected) in [
            ("grass_short", 0),
            ("rosette", 0),
            ("fern_large", 0),
            ("thistle", 1),
            ("grass_tall", 1),
            ("dock", 1),
            ("bush_round", 2),
            ("shrub_leafy", 2),
        ] {
            assert_eq!(tier(recipe), expected, "{recipe}");
        }
        let lean = Lean::BUILT;
        #[allow(clippy::cast_possible_truncation)]
        let kind = |recipe: &str| {
            crate::scatter::carpet::KINDS
                .iter()
                .position(|k| k.recipe == recipe)
                .expect(recipe) as u8
        };
        assert_eq!(lean.of(kind("grass_lush")), [1.0, 1.0]);
        assert_eq!(lean.of(kind("thistle")), [0.75, 1.0]);
        assert_eq!(lean.of(kind("bush_upright")), [0.5, 1.0]);
        assert_eq!(Lean::UPRIGHT.of(kind("bush_upright")), [0.0, 0.0]);
    }

    #[test]
    fn a_plant_is_placed_on_its_ground_by_its_shares() {
        // A slope of 30 degrees falling toward +x and a little toward -z.
        let n = {
            let (x, z) = (0.46f32, -0.19f32);
            [x, (1.0 - x * x - z * z).sqrt(), z]
        };
        let across = [n[0], n[2]];
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let length = |a: [f32; 3]| dot(a, a).sqrt();
        let corners = [
            [0.31f32, 0.0, -0.22],
            [-0.4, 0.73, 0.18],
            [0.0, 1.0, 0.0],
            [0.25, 0.4, 0.6],
        ];
        // Upright: the corner as it was, to the bit (the lever's off).
        for v in corners {
            let placed = Lean::place(across, 0.0, 0.0, v);
            for i in 0..3 {
                assert_eq!(placed[i].to_bits(), (v[i] + 0.0).to_bits(), "{v:?}");
            }
        }
        // Wholly with its ground: the plant turned whole, its +y the normal,
        // its foot's plane the ground's.
        let up = Lean::place(across, 1.0, 1.0, [0.0, 1.0, 0.0]);
        for i in 0..3 {
            assert!((up[i] - n[i]).abs() < 1.0e-6, "{up:?} against {n:?}");
        }
        for v in corners {
            let placed = Lean::place(across, 1.0, 1.0, v);
            assert!((length(placed) - length(v)).abs() < 1.0e-5, "{v:?}");
            assert!(
                (dot(placed, n) - v[1]).abs() < 1.0e-5,
                "{v:?}: its height over the ground's plane"
            );
        }
        // Whatever the axis's share, a foot wholly on its ground leaves a
        // corner of the foot's plane on the ground's plane: no root in the
        // air downhill, none buried uphill.
        for axis in [0.0, 0.5, 0.75, 1.0] {
            let placed = Lean::place(across, axis, 1.0, [0.31, 0.0, -0.22]);
            assert!(dot(placed, n).abs() < 1.0e-6, "axis {axis}: {placed:?}");
            // And its +y is a unit vector between straight up and the normal.
            let y = Lean::place(across, axis, 1.0, [0.0, 1.0, 0.0]);
            assert!((length(y) - 1.0).abs() < 1.0e-6);
            let tilt = y[1].acos().to_degrees();
            let whole = n[1].acos().to_degrees();
            assert!(
                (tilt - whole * axis).abs() < 1.0,
                "axis {axis}: {tilt} of {whole} degrees"
            );
        }
        // A foot left level (share 0) with a leaning axis: the foot's plane
        // is the world's.
        let level = Lean::place(across, 1.0, 0.0, [0.31, 0.0, -0.22]);
        assert_eq!(level, [0.31, 0.0, -0.22]);
    }
}
