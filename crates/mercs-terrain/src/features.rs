//! **Recipe 5's ridges, troughs and hills inside the play area** (wave 5,
//! R8; the owner's T3 of 2026-10-16: "(b) ... We'll keep this as an
//! enhanced-only change", and Q1: "more ridges, troughs, hills").
//!
//! Recipe 4 holds the whole play area flat: every marker and spawn keeps a
//! 30 m clearing and then a 500 m rise, so the broad forms and the hills only
//! begin past it. Recipe 5 keeps that ground as it is and adds a second field
//! on top, **everywhere**, held flat only round what a mission placed:
//!
//! ```text
//! height = recipe 4's height + limit(H × features(x, z), E(x, z))
//! features = P × (σ × ridges + HILL_SHARE × hills) / (1 + HILL_SHARE)
//! ```
//!
//! - **ridges**: three octaves of turned gradient noise (480, 240 and 120 m
//!   times the breadth, each on its own turn), each folded to `p(1 − |g|)`,
//!   so it peaks along the winding line where the noise crosses zero: a
//!   ridge line, of three scales and three orientations crossing.
//!   `p(u) = u ((1 − s) + s u)`, `s` the sharpness: at 0 a plain fold, at 1
//!   a sharp crest over a broad foot.
//! - **σ**, a slow field in `[-1, 1]` (1.2 km): where it is positive the
//!   lines stand as ridges, where negative they sink as troughs, and between
//!   they fade through level ground.
//! - **hills**: round swells where a 400 m value noise is positive.
//! - **P**, the presence (1.6 km): patches of featured ground and of plain,
//!   its threshold the density.
//! - **H**, the features' height: [`FEATURE_SHARE`] of the amplitude the
//!   strength asks, up to [`FEATURE_CEILING`], times the size lever. At
//!   strength 20 on a 4 m class, 20 m.
//! - **The breadth** stretches every wavelength so the field's measured
//!   steepest slope is [`SLOPE_TAN`] (30°, the cap): the proven bound of the
//!   field per unit of height ([`unit_gradient_bound`]) times its measured
//!   share ([`MEASURED_SHARE`]), never under [`BREADTH_FLOOR`], so a
//!   low strength makes low features rather than fine ones.
//! - **E, the envelope**: the height may not rise or fall faster than
//!   [`ENVELOPE_TAN`] (25°) from the edge of anything's clearance
//!   ([`CLEARANCES`]: structures and pads 10 m, roads 5 m, vehicle routes
//!   15 m, nav markers and spawns 30 m, authored sheets 0), so what a
//!   mission placed stands on level ground and the features rise round it
//!   as a slope a Mech walks. `limit` is a soft limiter whose gradient is
//!   never more than the larger of the field's and the envelope's, so the
//!   cap holds through it.
//!
//! **Bit-identical on every machine**, as the rest of the crate: `+ - * /`,
//! `floor` and `sqrt` in `f64`, a fixed order, no `sin`, `exp` or `pow`.
//!
//! **Where a cliff goes** (T4 (c), the successor's): a cliff is a riser
//! steeper than the AI's 40°, so it cannot be a term of this field, which is
//! held to the cap by its breadth. It is a step added after the envelope's
//! limit, `height += cliff(x, z)`, and itself multiplied by the envelope's
//! reach (`s` of [`Mask::reach`] reaching one), so no clearing is walled in;
//! `mercs-tool relief-reach` then proves every spawn and marker still
//! reachable. See ADR 0048's recipe 5 section.

use crate::cliffs::Cliffs;
use crate::hash;
use crate::mask::{Mask, MaskInputs, MaskRules};
use crate::noise::{self, TURNS, fade};

/// **The levers of recipe 5's shapes** (the owner's T9 (b): "the shapes are
/// chosen live"). Every value a flight builds with is recorded with it, so
/// a replay rebuilds the same ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Features {
    /// The features' size: their height and their breadth together, so the
    /// slope stays at the cap. `1` is [`FEATURE_SHARE`] of the strength's
    /// amplitude; held to [`SIZE_RANGE`].
    pub size: f64,
    /// How sharp a ridge's crest and a trough's floor are, `0` a plain
    /// fold, `1` a sharp crest over a broad foot; held to `[0, 1]`.
    pub sharpness: f64,
    /// How much of the ground carries features, `0` few patches, `1`
    /// nearly all; held to `[0, 1]`.
    pub density: f64,
    /// **Recipe 6's cliffs** (R9), read by no other recipe: their height,
    /// frequency and steepness.
    pub cliffs: Cliffs,
}

impl Features {
    /// The defaults, R8's recommendation (the owner's Q20 of stage 4: "The
    /// defaults seem fine to me"), and R9's cliffs'.
    pub const DEFAULT: Features = Features {
        size: 1.0,
        sharpness: 0.5,
        density: 0.6,
        cliffs: Cliffs::DEFAULT,
    };

    /// These levers held to their ranges; a value that is not finite takes
    /// the default's.
    #[must_use]
    pub fn held(self) -> Features {
        let hold = |value: f64, default: f64, low: f64, high: f64| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                default
            }
        };
        Features {
            size: hold(self.size, Self::DEFAULT.size, SIZE_RANGE[0], SIZE_RANGE[1]),
            sharpness: hold(self.sharpness, Self::DEFAULT.sharpness, 0.0, 1.0),
            density: hold(self.density, Self::DEFAULT.density, 0.0, 1.0),
            cliffs: self.cliffs.held(),
        }
    }

    /// Read `size,sharpness,density` (any of them left empty keeps the
    /// default's): what `MERCS_RELIEF_FEATURES` and a recording carry; and
    /// after them, optionally, recipe 6's cliffs as `height,frequency,
    /// steepness` ([`Cliffs::parse`]), which a recording of recipe 6 carries
    /// ([`Features::recording_text`]). Three numbers keep the cliffs'
    /// defaults.
    #[must_use]
    pub fn parse(text: &str) -> Option<Features> {
        let parts: Vec<&str> = text.split(',').map(str::trim).collect();
        let (shapes, cliffs) = if parts.len() > 3 {
            (&parts[..3], Cliffs::parse(&parts[3..].join(","))?)
        } else {
            (&parts[..], Cliffs::DEFAULT)
        };
        let mut shapes = shapes.iter();
        let mut next = |default: f64| -> Option<f64> {
            match shapes.next() {
                None | Some(&"") => Some(default),
                Some(value) => value.parse::<f64>().ok().filter(|v| v.is_finite()),
            }
        };
        let features = Features {
            size: next(Self::DEFAULT.size)?,
            sharpness: next(Self::DEFAULT.sharpness)?,
            density: next(Self::DEFAULT.density)?,
            cliffs,
        };
        Some(features.held())
    }

    /// **The text a recording of recipe 6 carries**: the shapes and the
    /// cliffs, `size,sharpness,density,height,frequency,steepness`. A
    /// recording of recipe 5 carries the shapes alone (`Display`, R8's).
    #[must_use]
    pub fn recording_text(&self) -> String {
        format!("{self},{}", self.cliffs)
    }
}

impl Default for Features {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl std::fmt::Display for Features {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{},{},{}", self.size, self.sharpness, self.density)
    }
}

/// The size lever's range: a quarter to four times.
pub const SIZE_RANGE: [f64; 2] = [0.25, 4.0];

/// **The features' height as a share of the amplitude the strength asks**:
/// a quarter, so 20 m at strength 20 on a 4 m class, 25 m on sand and 30 m on
/// rock; 5 m at strength 5.
pub const FEATURE_SHARE: f64 = 0.25;

/// **The tallest the features grow from the strength: 30 m** (before the
/// size lever), so past strength 30 on a 4 m class a stronger ground grows
/// the land beyond the play area and not the features within it.
pub const FEATURE_CEILING: f64 = 3_000.0;

/// The ridges' three octaves at breadth one, `(wavelength, weight)`: 480,
/// 240 and 120 m, each half the last in weight, so a larger ridge carries a
/// smaller one on its flank.
pub const RIDGE_WAVES: [(f64, f64); 3] = [(48_000.0, 1.0), (24_000.0, 0.5), (12_000.0, 0.25)];

/// The sign field's wavelength: 1.2 km between ridge ground and trough
/// ground.
pub const SIGN_WAVE: f64 = 120_000.0;

/// How steeply the sign field turns from troughs to ridges: `σ` is full
/// where its noise is past `±0.4`.
pub const SIGN_GAIN: f64 = 1.25;

/// The presence field's wavelength: 1.6 km patches.
pub const PRESENCE_WAVE: f64 = 160_000.0;

/// How sharply presence comes in about its threshold.
pub const PRESENCE_GAIN: f64 = 2.0;

/// The hills' wavelength: 400 m.
pub const HILL_WAVE: f64 = 40_000.0;

/// How quickly a hill comes in over its noise: full where the noise is past
/// two thirds.
pub const HILL_GAIN: f64 = 1.5;

/// The hills' share beside the ridges'.
pub const HILL_SHARE: f64 = 0.5;

/// The octave numbers the features hash under: 16 to 21, apart from the
/// broad forms' 0 to 5, the hills' 8 to 13, the warp's 40 and 41 and the
/// regions' 48 and 49.
pub const FIRST_OCTAVE: u32 = 16;

/// **The steepest the features may be measured to be: 30°** (the owner's T4
/// (a): "steep faces up to the 30 degree cap"), `tan 30°`.
pub const SLOPE_TAN: f64 = 0.577_350_269_189_625_8;

/// **The share of its proven gradient bound the feature field is measured to
/// reach**: its steepest 4 m triangle over 6.4 km of 24 scenes at breadth
/// one, over [`unit_gradient_bound`], at the sharpness and density levers'
/// ends. Measured by `measure_feature_share` (an instrument), held by
/// `the_feature_field_stays_under_its_measured_share`.
pub const MEASURED_SHARE: f64 = 0.36;

/// **The greatest gradient of one octave of [`noise::turned_gradient_noise`]
/// times its wavelength**: 2.784 measured over a dense sweep of three seeds
/// and every turn (`gradient_noise_bound_is_the_sweep_maximum`), with a
/// margin.
pub const GRADIENT_NOISE_BOUND: f64 = 3.0;

/// **The narrowest the features grow: a third of their wavelengths**, the
/// shortest ridge 40 m, ten of the simulation's 4 m steps. Below the height
/// at which the cap sets a narrower breadth (about 7 m at the defaults) the
/// features keep this breadth and are gentler than the cap.
pub const BREADTH_FLOOR: f64 = 1.0 / 3.0;

/// **The envelope's slope from a clearing's edge: `tan 25°`**, so the ground
/// round a structure, a road or a spawn rises no faster than a Mech walks
/// comfortably, and five under the cap.
pub const ENVELOPE_TAN: f64 = 0.466_307_658_154_998_6;

/// The envelope's first 8 m bend from level to its slope, so a clearing's
/// edge is not a crease.
pub const ENVELOPE_BEND: f64 = 800.0;

/// **Recipe 5's clearings** (the brief's "their clearances stated"): what a
/// mission placed is held flat for this far beyond it, and the envelope
/// rises from there. Structures, pads and every placed collider 10 m (as
/// recipe 1's); roads 5 m either side; vehicle routes 15 m either side;
/// nav markers in use and every actor's spawn 30 m round; the authored
/// sheets to their edge. The falloff is the envelope's reach, set per relief.
pub const CLEARANCES: MaskRules = MaskRules {
    structure_clearance: 1_000.0,
    road_clearance: 500.0,
    route_clearance: 1_500.0,
    marker_clearance: 3_000.0,
    spawn_clearance: 3_000.0,
    sheet_clearance: 0.0,
    falloff: 1.0,
};

/// **The proven bound on the feature field's gradient**, per world unit per
/// unit of height, at breadth one and sharpness `sharpness`:
///
/// ```text
/// |∇F| ≤ (|∇P| (1 + c) + |∇σ| + |∇R| + c |∇hills|) / (1 + c)
/// ```
///
/// with `P`, `|σ|`, `R` and `hills` in `[0, 1]`, each term its field's own
/// bound: the value noise's [`noise::OCTAVE_GRADIENT_BOUND`] or the gradient
/// noise's [`GRADIENT_NOISE_BOUND`] over its wavelength, through the fade's
/// [`noise::FADE_SLOPE_MAX`] and the gains, and the fold's `1 + s`.
#[must_use]
pub fn unit_gradient_bound(sharpness: f64) -> f64 {
    let fade_max = noise::FADE_SLOPE_MAX;
    let value = noise::OCTAVE_GRADIENT_BOUND;
    let presence = fade_max * PRESENCE_GAIN * value / PRESENCE_WAVE;
    let sign = 2.0 * fade_max * SIGN_GAIN * value / SIGN_WAVE;
    let mut ridges = 0.0;
    let mut weights = 0.0;
    for (wavelength, weight) in RIDGE_WAVES {
        ridges += weight * GRADIENT_NOISE_BOUND / wavelength;
        weights += weight;
    }
    let ridges = (1.0 + sharpness) * ridges / weights;
    let hills = fade_max * HILL_GAIN * value / HILL_WAVE;
    (presence * (1.0 + HILL_SHARE) + sign + ridges + HILL_SHARE * hills) / (1.0 + HILL_SHARE)
}

/// **Recipe 5's play-area features for one scene**: built once, then a pure
/// function of position.
#[derive(Debug, Clone)]
pub struct PlayFeatures {
    seed: u64,
    /// `H`, in world units.
    height: f64,
    /// How many times wider than breadth one the features are.
    breadth: f64,
    levers: Features,
    /// The presence field's threshold, from the density.
    threshold: f64,
    /// The clearings, their falloff the envelope's reach.
    envelope: Mask,
    /// The envelope's reach: where its height passes twice `H`, so past it
    /// the limit takes nothing.
    reach: f64,
}

impl PlayFeatures {
    /// The features of a scene whose seed is `seed`, for an amplitude
    /// `requested` (the strength's, before any cap), over `inputs`.
    #[must_use]
    pub fn new(seed: u64, requested: f64, levers: Features, inputs: &MaskInputs) -> PlayFeatures {
        let levers = levers.held();
        let base = if requested.is_finite() && requested > 0.0 {
            (requested * FEATURE_SHARE).min(FEATURE_CEILING)
        } else {
            0.0
        };
        let height = base * levers.size;
        let breadth = (height * unit_gradient_bound(levers.sharpness) * MEASURED_SHARE / SLOPE_TAN)
            .max(BREADTH_FLOOR);
        let reach = 2.0 * height / ENVELOPE_TAN + 0.5 * ENVELOPE_BEND;
        let envelope = if height > 0.0 {
            Mask::smoothed(
                inputs,
                &MaskRules {
                    falloff: reach,
                    ..CLEARANCES
                },
                crate::mask::CREASE_ROUNDING,
            )
        } else {
            Mask::default()
        };
        PlayFeatures {
            seed,
            height,
            breadth,
            levers,
            threshold: (0.5 - levers.density) * 1.2,
            envelope,
            reach,
        }
    }

    /// The features' height `H`, in world units: no point is further than
    /// this from recipe 4's ground.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.height
    }

    /// How many times wider than breadth one the features are.
    #[must_use]
    pub fn breadth(&self) -> f64 {
        self.breadth
    }

    /// The levers they were built with, held.
    #[must_use]
    pub fn levers(&self) -> Features {
        self.levers
    }

    /// The envelope's reach from a clearing's edge, in world units.
    #[must_use]
    pub fn reach(&self) -> f64 {
        self.reach
    }

    /// The clearings' mask.
    #[must_use]
    pub fn clearings(&self) -> &Mask {
        &self.envelope
    }

    /// **The features' height at `(x, z)`**, above or below recipe 4's
    /// ground: exactly `+0.0` within every clearing and where no feature is.
    #[must_use]
    pub fn at(&self, x: f64, z: f64) -> f64 {
        if self.height == 0.0 {
            return 0.0;
        }
        let s = self.envelope.reach(x, z);
        if s == 0.0 {
            return 0.0;
        }
        let field = self.unit(x, z);
        if field == 0.0 {
            return 0.0;
        }
        let wanted = self.height * field;
        if s >= 1.0 {
            return wanted;
        }
        let distance = s * self.reach;
        let bent = if distance < ENVELOPE_BEND {
            distance * distance / (2.0 * ENVELOPE_BEND)
        } else {
            distance - 0.5 * ENVELOPE_BEND
        };
        limit(wanted, ENVELOPE_TAN * bent)
    }

    /// **The feature field per unit of height**, in `[-1, 1]`, before the
    /// envelope: `P × (σ × ridges + c × hills) / (1 + c)`.
    #[must_use]
    pub fn unit(&self, x: f64, z: f64) -> f64 {
        let b = self.breadth;
        let presence_noise = noise::turned_noise(
            self.seed,
            FIRST_OCTAVE + 4,
            PRESENCE_WAVE * b,
            &TURNS[1],
            x,
            z,
        );
        let presence =
            fade(((presence_noise - self.threshold) * PRESENCE_GAIN + 0.5).clamp(0.0, 1.0));
        if presence == 0.0 {
            return 0.0;
        }
        let sign_noise =
            noise::turned_noise(self.seed, FIRST_OCTAVE + 3, SIGN_WAVE * b, &TURNS[4], x, z);
        let sign = 2.0 * fade((0.5 + SIGN_GAIN * sign_noise).clamp(0.0, 1.0)) - 1.0;
        let s = self.levers.sharpness;
        let mut ridges = 0.0;
        let mut weights = 0.0;
        for (k, (wavelength, weight)) in RIDGE_WAVES.iter().enumerate() {
            let g = noise::turned_gradient_noise(
                self.seed,
                FIRST_OCTAVE + k as u32,
                wavelength * b,
                &TURNS[(2 * k + 3) % 6],
                x,
                z,
            );
            let u = 1.0 - g.abs();
            ridges += weight * (u * ((1.0 - s) + s * u));
            weights += weight;
        }
        let ridges = ridges / weights;
        let hill_noise =
            noise::turned_noise(self.seed, FIRST_OCTAVE + 5, HILL_WAVE * b, &TURNS[2], x, z);
        let hills = fade((hill_noise * HILL_GAIN).clamp(0.0, 1.0));
        presence * (sign * ridges + HILL_SHARE * hills) / (1.0 + HILL_SHARE)
    }

    /// The proven bound on the features' slope, as a tangent: the field's
    /// bound at this breadth times the height, or the envelope's, whichever
    /// is the greater.
    #[must_use]
    pub fn slope_bound(&self) -> f64 {
        (self.height * unit_gradient_bound(self.levers.sharpness) / self.breadth).max(ENVELOPE_TAN)
    }
}

/// **A soft limiter**: `f` itself while `|f| ≤ e / 2`, bending to approach
/// `±e` beyond, `sign(f) (e − e² / 4|f|)`. Continuous with its first
/// derivative at the bend, never past `e` in size, exactly `+0.0` at
/// `e ≤ 0`. Its gradient is `a² ∇f + (1 − a) ∇e` past the bend (`a =
/// e / 2|f|`), whose two weights sum to at most one, so it is never steeper
/// than the steeper of `f` and `e`.
#[must_use]
pub fn limit(f: f64, e: f64) -> f64 {
    if e <= 0.0 {
        return 0.0;
    }
    let size = f.abs();
    if size <= 0.5 * e {
        return f;
    }
    let bent = e - e * e / (4.0 * size);
    if f < 0.0 { -bent } else { bent }
}

/// The seed recipe 5's features hash under: the scene's own.
#[must_use]
pub fn seed(scene: &str) -> u64 {
    hash::seed(scene, crate::relief::RULE_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limiter_bends_and_holds() {
        assert_eq!(limit(3.0, 10.0), 3.0);
        assert_eq!(limit(-5.0, 10.0), -5.0);
        assert_eq!(limit(5.0, 0.0).to_bits(), 0);
        assert_eq!(limit(-5.0, 0.0).to_bits(), 0);
        assert_eq!(limit(0.0, 0.0).to_bits(), 0);
        for f in [5.000_001, 6.0, 20.0, 1e6] {
            let bent = limit(f, 10.0);
            assert!(bent > 5.0 && bent < 10.0, "{f} -> {bent}");
            assert_eq!(limit(-f, 10.0), -bent);
        }
        // Continuous at the bend.
        assert!((limit(5.0 + 1e-9, 10.0) - 5.0).abs() < 1e-8);
    }

    #[test]
    fn the_levers_parse_and_hold() {
        assert_eq!(Features::parse(""), Some(Features::DEFAULT));
        assert_eq!(
            Features::parse("2"),
            Some(Features {
                size: 2.0,
                ..Features::DEFAULT
            })
        );
        assert_eq!(
            Features::parse("1, 0.25 ,0.9"),
            Some(Features {
                size: 1.0,
                sharpness: 0.25,
                density: 0.9,
                cliffs: Cliffs::DEFAULT,
            })
        );
        assert_eq!(
            Features::parse(",,1"),
            Some(Features {
                density: 1.0,
                ..Features::DEFAULT
            })
        );
        assert_eq!(Features::parse("9,2,-1").unwrap().size, SIZE_RANGE[1]);
        assert_eq!(Features::parse("9,2,-1").unwrap().sharpness, 1.0);
        assert_eq!(Features::parse("9,2,-1").unwrap().density, 0.0);
        assert_eq!(Features::parse("tall"), None);
        let text = Features::DEFAULT.to_string();
        assert_eq!(Features::parse(&text), Some(Features::DEFAULT));
    }

    /// **The gradient noise's bound**: its steepest central difference over
    /// a dense sweep of cells of three seeds and every turn, times the
    /// wavelength, stays under [`GRADIENT_NOISE_BOUND`]; and the sweep finds
    /// most of it (the control that it measured anything).
    #[test]
    fn gradient_noise_bound_is_the_sweep_maximum() {
        let wavelength = 6_400.0;
        let h = 0.25;
        let mut steepest: f64 = 0.0;
        let mut range: f64 = 0.0;
        for scene in ["sig2scn1", "bet1scn1", "lut4scn1"] {
            let seed = seed(scene);
            for i in 0..300 {
                for j in 0..300 {
                    let x = 100_000.0 + f64::from(i) * 61.0;
                    let z = -50_000.0 + f64::from(j) * 59.0;
                    for turn in &TURNS {
                        let at =
                            |x, z| noise::turned_gradient_noise(seed, 16, wavelength, turn, x, z);
                        let gx = (at(x + h, z) - at(x - h, z)) / (2.0 * h);
                        let gz = (at(x, z + h) - at(x, z - h)) / (2.0 * h);
                        steepest = steepest.max((gx * gx + gz * gz).sqrt());
                        range = range.max(at(x, z).abs());
                    }
                }
            }
        }
        let measured = steepest * wavelength;
        println!("gradient noise: steepest {measured:.3} per wavelength, range {range:.3}");
        assert!(measured <= GRADIENT_NOISE_BOUND, "{measured}");
        assert!(measured > 0.6 * GRADIENT_NOISE_BOUND, "{measured}");
        assert!(range <= 1.0 && range > 0.6, "{range}");
    }

    /// The feature field's steepest 4 m triangle over a square of half side
    /// `half` round the origin at breadth one, as a share of its proven
    /// bound.
    fn field_share(scene: &str, levers: Features, half: f64, step: f64) -> f64 {
        // Breadth one and a height of one unit: the field as its bound is
        // proven.
        let features = PlayFeatures::new(seed(scene), 0.0, levers, &MaskInputs::default());
        let field = PlayFeatures {
            height: 1.0,
            breadth: 1.0,
            ..features
        };
        let n = (2.0 * half / step) as usize + 1;
        let row = |j: usize| -> Vec<f64> {
            let z = -half + j as f64 * step;
            (0..n)
                .map(|i| field.unit(-half + i as f64 * step, z))
                .collect()
        };
        let mut steepest: f64 = 0.0;
        let mut near = row(0);
        for j in 1..n {
            let far = row(j);
            for i in 0..n - 1 {
                let (a, b, c, d) = (near[i], near[i + 1], far[i], far[i + 1]);
                for (sx, sz) in [
                    ((b - a) / step, (c - a) / step),
                    ((d - c) / step, (d - b) / step),
                ] {
                    steepest = steepest.max((sx * sx + sz * sz).sqrt());
                }
            }
            near = far;
        }
        steepest / unit_gradient_bound(levers.sharpness)
    }

    #[cfg(feature = "instruments")]
    /// Scenes for the instruments, as `relief`'s tests take them.
    const INSTRUMENT_SCENES: [&str; 24] = [
        "sig2scn1", "lut4scn1", "bet1scn1", "out1scn1", "mcc1scn1", "gra3scn1", "iva1scn1",
        "tra1scn1", "wol1scn1", "med1scn1", "dou1scn1", "rev1scn1", "rog1scn1", "sur1scn1",
        "wou1scn1", "big1scn1", "dom1scn1", "dow2scn1", "mou1scn1", "myb1scn1", "rec1scn1",
        "buz1scn1", "spa1scn1", "sol5scn1",
    ];

    /// The levers' corners an instrument and a test sweep.
    const LEVER_CORNERS: [Features; 5] = [
        Features::DEFAULT,
        Features {
            size: 1.0,
            sharpness: 0.0,
            density: 0.0,
            cliffs: Cliffs::DEFAULT,
        },
        Features {
            size: 1.0,
            sharpness: 1.0,
            density: 1.0,
            cliffs: Cliffs::DEFAULT,
        },
        Features {
            size: 1.0,
            sharpness: 0.0,
            density: 1.0,
            cliffs: Cliffs::DEFAULT,
        },
        Features {
            size: 1.0,
            sharpness: 1.0,
            density: 0.0,
            cliffs: Cliffs::DEFAULT,
        },
    ];

    /// The field stays under [`MEASURED_SHARE`] of its bound over 2 km of
    /// three seeds at the levers' corners.
    #[test]
    fn the_feature_field_stays_under_its_measured_share() {
        for scene in ["sig2scn1", "bet1scn1", "mcc1scn1"] {
            for levers in LEVER_CORNERS {
                let share = field_share(scene, levers, 100_000.0, 400.0);
                assert!(share <= MEASURED_SHARE, "{scene} {levers}: {share}");
                // The control, where the ground is featured at all: density
                // 0 leaves a 2 km window bare on most seeds.
                if levers.density >= 0.5 {
                    assert!(
                        share > 0.15,
                        "{scene} {levers}: the sweep found too little ({share})"
                    );
                }
            }
        }
    }

    /// **An instrument**: [`MEASURED_SHARE`]'s measurement over 6.4 km of 24
    /// scenes at the levers' corners. `--release -- --ignored --nocapture`.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "an instrument; slow in a debug build"]
    fn measure_feature_share() {
        let mut greatest: f64 = 0.0;
        for scene in INSTRUMENT_SCENES {
            for levers in LEVER_CORNERS {
                let share = field_share(scene, levers, 320_000.0, 400.0);
                greatest = greatest.max(share);
                println!("{scene} {levers}: {share:.4}");
            }
        }
        println!("greatest share {greatest:.4} (MEASURED_SHARE {MEASURED_SHARE})");
    }

    /// Exactly zero within a clearing, and the field's own value in open
    /// ground; never more than `H` from recipe 4's.
    #[test]
    fn a_clearing_is_flat_and_open_ground_is_the_field() {
        let inputs = MaskInputs {
            spawns: vec![[0.0, 0.0]],
            boxes: vec![crate::mask::Footprint {
                min: [50_000.0, 50_000.0],
                max: [52_000.0, 53_000.0],
            }],
            ..MaskInputs::default()
        };
        let features = PlayFeatures::new(seed("sig2scn1"), 8_000.0, Features::DEFAULT, &inputs);
        assert_eq!(features.height(), 2_000.0);
        for (x, z) in [
            (0.0, 0.0),
            (2_900.0, 0.0),
            (51_000.0, 51_000.0),
            (53_000.0, 50_000.0),
        ] {
            assert_eq!(features.at(x, z).to_bits(), 0, "({x}, {z})");
        }
        let mut open = 0;
        for i in 0..400 {
            let (x, z) = (-400_000.0 + f64::from(i) * 997.0, 300_000.0);
            let h = features.at(x, z);
            assert!(h.abs() <= features.height(), "{h}");
            assert_eq!(h, features.height() * features.unit(x, z));
            open += usize::from(h != 0.0);
        }
        assert!(open > 100, "features cover open ground: {open}");
    }
}
