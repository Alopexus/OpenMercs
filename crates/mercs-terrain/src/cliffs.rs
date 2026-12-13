//! **Recipe 6's cliffs inside the play area** (wave 5, R9; the owner's T4 of
//! 2026-10-16: "(a) and (c)": real cliffs past the AI's 40° that block
//! Mechs, the AI steering round them, no spawn, nav point or objective
//! walled in; Enhanced only, T3).
//!
//! A cliff is steeper than anything recipe 5's features may be (their
//! breadth holds them to the 30° cap), so it is a term of its own, added
//! after the features' envelope and held off the clearings by a ramp of its
//! own:
//!
//! ```text
//! height = recipe 5's height + C × P × S(d / W + ½) × q
//! ```
//!
//! - **The riser's line** is where a gradient noise of its own crosses zero
//!   ([`LINE_WAVE`] at the features' breadth, 750 m at strength 20 on a 4 m
//!   class): the long winding lines recipe 5's ridges are drawn along
//!   ([`noise::turned_gradient_noise`]), where the features' value-noise
//!   sign field (R8's suggestion, tried first) crosses zero in rounded
//!   squares that read as the lattice. The positive side stands up as a
//!   terrace. `d` is the signed distance from that line, the noise over its
//!   own gradient's length (the noise's exact derivative,
//!   [`noise::turned_gradient_noise_gradient`]), never over less than
//!   [`GRADIENT_FLOOR`] per wavelength: where the noise crosses zero slowly
//!   the riser widens and lies down, which is one of the ways a band
//!   breaks.
//! - **S** is the quintic fade over the riser's width `W` ([`RISER_WIDTH`],
//!   by the steepness lever): 0 below the line, 1 above it.
//! - **P**, the cliffs' presence ([`PRESENCE_WAVE`], 1.5 km): patches where
//!   the terrace stands and where it does not, its threshold the frequency
//!   lever, so a riser comes in from nothing over a few hundred metres,
//!   stands at its height and goes again: occasional broken bands and
//!   scarps, not a cliff along every line.
//! - **C**, the cliffs' height: [`CLIFF_SHARE`] of the height recipe 5's
//!   features take from the strength (before their size lever), times the
//!   height lever: **15 m at strength 20 on a 4 m class**, above the
//!   tallest Mech's swept body (the `ATLAS`'s 8.18 m clearance; a Mech's
//!   swept query runs at its clearance over its feet, so a riser lower than
//!   that is a ledge it steps up).
//! - **q**, the clearings' ramp: **0 within every clearing and the
//!   features' envelope round it** (structures 10 m, roads 5 m, vehicle
//!   routes 15 m, markers in use and spawns 30 m, then the envelope's reach,
//!   90 m at 20; [`crate::features::CLEARANCES`]), rising straight to 1 over
//!   [`CLIFF_RAMP`] (150 m) past it. So nothing a mission placed stands
//!   under, on or against a cliff, and the terrace's own rise from a
//!   clearing (6° at 15 m) never lies on the envelope's 25°: the first
//!   build multiplied the cliffs by the envelope's own reach, and a spawn on
//!   the terrace's high side sat in a pit whose walls took the two slopes
//!   together, past 40° all round (`dow2scn1`'s spawn 4, walled in).
//!
//! The cliffs stand at their full height past recipe 4's 500 m rise: the
//! terrace adds no slope where it is level, and halving it through the rise
//! (as the features are, `crate::relief::FEATURES_BEYOND`) added its own
//! (1.4° on `buz1scn1`'s steepest rise, tried and measured).
//!
//! **Bit-identical on every machine**, as the rest of the crate: `+ - * /`,
//! `floor` and `sqrt` in `f64`, a fixed order.
//!
//! **What a cliff does**: its riser is past the walkable `cos 40°` and the
//! ground-contact `0.7071` (45°), so the simulation's swept world query meets
//! it as a wall, the Mech's step is reflected and slid along it as at any
//! face, and the AI's avoidance probe sees a face it does not dismiss
//! (ADR 0048, recipe 6). `mercs-tool relief-reach --recipe 6` proves every
//! spawn and marker still reached on each scene.

use crate::features::{CLEARANCES, FEATURE_CEILING, FEATURE_SHARE};
use crate::mask::{Mask, MaskInputs, MaskRules};
use crate::noise::{self, TURNS, fade};

/// **The levers of recipe 6's cliffs** (the owner's T9 (b): the shapes
/// "chosen live"). Carried with recipe 5's [`crate::features::Features`] in a
/// recording, so a replay rebuilds the same ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cliffs {
    /// The cliffs' height, `1` [`CLIFF_SHARE`] of the features' height from
    /// the strength; `0` no cliffs; held to [`HEIGHT_RANGE`].
    pub height: f64,
    /// How much of the risers' lines stand as cliffs, `0` few, `1` most;
    /// held to `[0, 1]`.
    pub frequency: f64,
    /// How steep a riser is: `0` the widest ([`RISER_WIDTH`]'s first), `1`
    /// the narrowest; held to `[0, 1]`.
    pub steepness: f64,
}

impl Cliffs {
    /// The defaults, R9's recommendation.
    pub const DEFAULT: Cliffs = Cliffs {
        height: 1.0,
        frequency: 0.5,
        steepness: 0.5,
    };

    /// These levers held to their ranges; a value that is not finite takes
    /// the default's.
    #[must_use]
    pub fn held(self) -> Cliffs {
        let hold = |value: f64, default: f64, low: f64, high: f64| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                default
            }
        };
        Cliffs {
            height: hold(
                self.height,
                Self::DEFAULT.height,
                HEIGHT_RANGE[0],
                HEIGHT_RANGE[1],
            ),
            frequency: hold(self.frequency, Self::DEFAULT.frequency, 0.0, 1.0),
            steepness: hold(self.steepness, Self::DEFAULT.steepness, 0.0, 1.0),
        }
    }

    /// Read `height,frequency,steepness` (any of them left empty keeps the
    /// default's): what `MERCS_RELIEF_CLIFFS` carries.
    #[must_use]
    pub fn parse(text: &str) -> Option<Cliffs> {
        let mut parts = text.split(',').map(str::trim);
        let mut next = |default: f64| -> Option<f64> {
            match parts.next() {
                None | Some("") => Some(default),
                Some(value) => value.parse::<f64>().ok().filter(|v| v.is_finite()),
            }
        };
        let cliffs = Cliffs {
            height: next(Self::DEFAULT.height)?,
            frequency: next(Self::DEFAULT.frequency)?,
            steepness: next(Self::DEFAULT.steepness)?,
        };
        if parts.next().is_some() {
            return None;
        }
        Some(cliffs.held())
    }
}

impl Default for Cliffs {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl std::fmt::Display for Cliffs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{},{},{}", self.height, self.frequency, self.steepness)
    }
}

/// The height lever's range: none to twice.
pub const HEIGHT_RANGE: [f64; 2] = [0.0, 2.0];

/// **The cliffs' height as a share of the features' height from the
/// strength**: three quarters, so 15 m at strength 20 on a 4 m class
/// (features 20 m), 18.75 m on sand and 22.5 m on rock; 3.75 m at strength 5,
/// a ledge.
pub const CLIFF_SHARE: f64 = 0.75;

/// **A riser's width**, in world units, at the steepness lever's ends: 12 m
/// at `0`, 4 m (one of the simulation's cells) at `1`; 8 m at the default.
/// The fade's steepest slope is `1.875 C / W`: 74° for 15 m over 8 m, 67°
/// over 12 m.
pub const RISER_WIDTH: [f64; 2] = [1_200.0, 400.0];

/// The least the sign noise's gradient is taken to be, per wavelength, when
/// its distance from the line is estimated: where it crosses zero more
/// slowly the riser widens by as much.
pub const GRADIENT_FLOOR: f64 = 0.5;

/// The cliffs' presence field's wavelength: 1.5 km patches, so a terrace's
/// height comes and goes over hundreds of metres and its own slope stays a
/// few degrees (at most 6° at 15 m by the value noise's proven bound).
pub const PRESENCE_WAVE: f64 = 150_000.0;

/// How sharply presence comes in about its threshold: from none to full
/// over two thirds of the noise's range.
pub const PRESENCE_GAIN: f64 = 1.5;

/// How far the frequency lever moves the presence's threshold from its
/// middle (`frequency` 0.5), either way.
pub const FREQUENCY_SPAN: f64 = 1.2;

/// The octave the presence hashes under: past the features' 16 to 21.
pub const PRESENCE_OCTAVE: u32 = 24;

/// **The risers' lines' wavelength at breadth one: 1.6 km**, times the
/// features' breadth (750 m at strength 20 on a 4 m class), so the lines
/// wind a few hundred metres apart and scale with the features.
pub const LINE_WAVE: f64 = 160_000.0;

/// The octave the risers' line hashes under.
pub const LINE_OCTAVE: u32 = 25;

/// **The cliffs' ramp past the features' envelope: 150 m**, over which
/// they rise from nothing to their height, so the terrace's own slope there
/// is `C / 150 m` (5.7° at 15 m, 8.5° at 22.5 m on rock).
pub const CLIFF_RAMP: f64 = 15_000.0;

/// **Recipe 6's cliffs for one scene**: built once, then a pure function of
/// position.
#[derive(Debug, Clone)]
pub struct CliffField {
    seed: u64,
    /// `C`, in world units.
    height: f64,
    /// `W`, in world units.
    width: f64,
    /// The risers' lines' wavelength, at the features' breadth.
    line_wave: f64,
    /// The presence's threshold, from the frequency.
    threshold: f64,
    levers: Cliffs,
    /// The clearings, their falloff the envelope's reach and the ramp.
    clearings: Mask,
    /// Where the ramp starts past a clearance's edge: the features'
    /// envelope's reach, in world units.
    start: f64,
}

impl CliffField {
    /// The cliffs of a scene whose seed is `seed`, for an amplitude
    /// `requested` (the strength's, before any cap), beside features of
    /// breadth `breadth` whose envelope reaches `start` past a clearance's
    /// edge, over `inputs`' clearings.
    #[must_use]
    pub fn new(
        seed: u64,
        requested: f64,
        breadth: f64,
        levers: Cliffs,
        inputs: &MaskInputs,
        start: f64,
    ) -> CliffField {
        let levers = levers.held();
        let base = if requested.is_finite() && requested > 0.0 {
            (requested * FEATURE_SHARE).min(FEATURE_CEILING)
        } else {
            0.0
        };
        let width = RISER_WIDTH[0] + (RISER_WIDTH[1] - RISER_WIDTH[0]) * levers.steepness;
        let height = base * CLIFF_SHARE * levers.height;
        let start = if start.is_finite() {
            start.max(0.0)
        } else {
            0.0
        };
        let clearings = if height > 0.0 {
            Mask::smoothed(
                inputs,
                &MaskRules {
                    falloff: start + CLIFF_RAMP,
                    ..CLEARANCES
                },
                crate::mask::CREASE_ROUNDING,
            )
        } else {
            Mask::default()
        };
        CliffField {
            seed,
            height,
            width,
            line_wave: LINE_WAVE * breadth,
            threshold: (0.5 - levers.frequency) * FREQUENCY_SPAN,
            levers,
            clearings,
            start,
        }
    }

    /// The cliffs' height `C`, in world units.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.height
    }

    /// A riser's width `W`, in world units.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The levers they were built with, held.
    #[must_use]
    pub fn levers(&self) -> Cliffs {
        self.levers
    }

    /// **The steepest a full riser is**, as a tangent: the fade's
    /// `1.875 C / W`, the distance's own gradient taken as one (it is one on
    /// the line, where the riser stands).
    #[must_use]
    pub fn riser_tan(&self) -> f64 {
        noise::FADE_SLOPE_MAX * self.height / self.width
    }

    /// **The cliffs' height at `(x, z)`**, above recipe 5's ground: exactly
    /// `+0.0` within every clearing and the features' envelope round it, and
    /// where no terrace stands.
    #[must_use]
    pub fn at(&self, x: f64, z: f64) -> f64 {
        if self.height == 0.0 {
            return 0.0;
        }
        let unit = self.unit(x, z);
        if unit == 0.0 {
            return 0.0;
        }
        let q = self.ramp(x, z);
        if q == 0.0 {
            return 0.0;
        }
        self.height * unit * q
    }

    /// **The clearings' ramp `q` at `(x, z)`**, in `[0, 1]`: 0 within a
    /// clearance and the envelope past it, rising straight over
    /// [`CLIFF_RAMP`] to 1. The distance is the clearings' smoothed one
    /// ([`Mask::reach`] times its falloff), never more than the true one.
    #[must_use]
    pub fn ramp(&self, x: f64, z: f64) -> f64 {
        let distance = self.clearings.reach(x, z) * (self.start + CLIFF_RAMP);
        ((distance - self.start) / CLIFF_RAMP).clamp(0.0, 1.0)
    }

    /// **The terrace per unit of height**, in `[0, 1]`, before the clearings:
    /// `P × S(d / W + ½)`.
    #[must_use]
    pub fn unit(&self, x: f64, z: f64) -> f64 {
        let presence = self.presence(x, z);
        if presence == 0.0 {
            return 0.0;
        }
        let step = self.step(x, z);
        if step == 0.0 {
            return 0.0;
        }
        presence * step
    }

    /// The cliffs' presence `P` at `(x, z)`, in `[0, 1]`.
    #[must_use]
    pub fn presence(&self, x: f64, z: f64) -> f64 {
        let noise = noise::turned_noise(self.seed, PRESENCE_OCTAVE, PRESENCE_WAVE, &TURNS[5], x, z);
        fade(((noise - self.threshold) * PRESENCE_GAIN + 0.5).clamp(0.0, 1.0))
    }

    /// The terrace's step `S` at `(x, z)`, in `[0, 1]`: 1 on the line's
    /// positive side, 0 on its negative.
    #[must_use]
    pub fn step(&self, x: f64, z: f64) -> f64 {
        let [value, gx, gz] = noise::turned_gradient_noise_gradient(
            self.seed,
            LINE_OCTAVE,
            self.line_wave,
            &TURNS[0],
            x,
            z,
        );
        let gradient = (gx * gx + gz * gz)
            .sqrt()
            .max(GRADIENT_FLOOR / self.line_wave);
        let distance = value / gradient;
        fade((distance / self.width + 0.5).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{Features, PlayFeatures, seed};
    use crate::mask::MaskInputs;

    #[test]
    fn the_levers_parse_and_hold() {
        assert_eq!(Cliffs::parse(""), Some(Cliffs::DEFAULT));
        assert_eq!(
            Cliffs::parse("2"),
            Some(Cliffs {
                height: 2.0,
                ..Cliffs::DEFAULT
            })
        );
        assert_eq!(
            Cliffs::parse(" 0.5 ,0.25, 1"),
            Some(Cliffs {
                height: 0.5,
                frequency: 0.25,
                steepness: 1.0
            })
        );
        assert_eq!(Cliffs::parse("9,2,-1").unwrap().height, HEIGHT_RANGE[1]);
        assert_eq!(Cliffs::parse("9,2,-1").unwrap().frequency, 1.0);
        assert_eq!(Cliffs::parse("9,2,-1").unwrap().steepness, 0.0);
        assert_eq!(Cliffs::parse("tall"), None);
        assert_eq!(Cliffs::parse("1,1,1,1"), None);
        let text = Cliffs::DEFAULT.to_string();
        assert_eq!(Cliffs::parse(&text), Some(Cliffs::DEFAULT));
    }

    /// **The terrace raises about half the ground and the presence about
    /// half of that**, over 20 km of three seeds: the line splits the ground
    /// on either side, and few points stand on a riser.
    #[test]
    fn the_terrace_splits_the_ground() {
        for scene in ["sig2scn1", "bet1scn1", "buz1scn1"] {
            let field = open_field(scene, Cliffs::DEFAULT);
            let (mut up, mut down, mut riser, mut present) = (0, 0, 0, 0);
            let n = 200;
            for i in 0..n {
                for j in 0..n {
                    let (x, z) = (
                        -1_000_000.0 + f64::from(i) * 10_037.0,
                        -1_000_000.0 + f64::from(j) * 9_973.0,
                    );
                    let step = field.step(x, z);
                    up += usize::from(step == 1.0);
                    down += usize::from(step == 0.0);
                    riser += usize::from(step > 0.0 && step < 1.0);
                    present += usize::from(field.presence(x, z) > 0.5);
                }
            }
            let total = f64::from(n * n);
            let (up, down, riser, present) = (
                up as f64 / total,
                down as f64 / total,
                riser as f64 / total,
                present as f64 / total,
            );
            println!(
                "{scene}: raised {up:.3}, lowered {down:.3}, on a riser {riser:.4}, present {present:.3}"
            );
            assert!(
                (0.3..0.7).contains(&up) && (0.3..0.7).contains(&down),
                "{up} {down}"
            );
            assert!(riser > 0.0 && riser < 0.05, "{riser}");
            assert!((0.25..0.75).contains(&present), "{present}");
        }
    }

    /// A scene's cliffs over open ground (no clearing anywhere), at strength
    /// 20 on a 4 m class (an 80 m amplitude asked) beside features of breadth
    /// 0.47 whose envelope reaches 90 m.
    fn open_field(scene: &str, levers: Cliffs) -> CliffField {
        CliffField::new(
            seed(scene),
            8_000.0,
            0.47,
            levers,
            &MaskInputs::default(),
            9_000.0,
        )
    }

    /// The cliffs' height from the strength: 15 m at 20 on a 4 m class (an
    /// 80 m amplitude asked), none at height 0 or strength 0.
    #[test]
    fn the_height_follows_the_features() {
        let field = open_field("sig2scn1", Cliffs::DEFAULT);
        assert_eq!(field.height(), 1_500.0);
        assert_eq!(field.width(), 800.0);
        let degrees = field.riser_tan().atan().to_degrees();
        assert!(degrees > 70.0 && degrees < 75.0, "{degrees}");
        let none = open_field(
            "sig2scn1",
            Cliffs {
                height: 0.0,
                ..Cliffs::DEFAULT
            },
        );
        assert_eq!(none.height(), 0.0);
        assert_eq!(none.at(1_000.0, 2_000.0).to_bits(), 0);
        let flat = CliffField::new(
            seed("sig2scn1"),
            0.0,
            0.47,
            Cliffs::DEFAULT,
            &MaskInputs::default(),
            9_000.0,
        );
        assert_eq!(flat.height(), 0.0);
    }

    /// **Exactly zero in every clearing and the envelope round it**, rising
    /// over the ramp (half at 75 m past it), the terrace in `[0, C]`
    /// everywhere, and risers past the walkable 40° in open ground: the
    /// steepest of the simulation's 4 m triangles over 2 km of open ground,
    /// with the share of triangles past 45° (the ground contact's limit) as
    /// a control that the field draws cliffs at all and draws them rarely.
    #[test]
    fn clearings_are_flat_and_risers_stand_past_the_walkable_limit() {
        let inputs = MaskInputs {
            spawns: vec![[0.0, 0.0]],
            ..MaskInputs::default()
        };
        let features = PlayFeatures::new(seed("sig2scn1"), 8_000.0, Features::DEFAULT, &inputs);
        let cliffs = CliffField::new(
            seed("sig2scn1"),
            8_000.0,
            features.breadth(),
            Cliffs::DEFAULT,
            &inputs,
            features.reach(),
        );
        // The spawn's 30 m clearance, then the envelope's reach.
        let edge = 3_000.0 + features.reach();
        for (x, z) in [
            (0.0, 0.0),
            (2_900.0, 0.0),
            (0.0, -2_999.0),
            (edge - 10.0, 0.0),
            (0.0, -edge + 10.0),
        ] {
            assert_eq!(cliffs.ramp(x, z).to_bits(), 0, "({x}, {z})");
            assert_eq!(cliffs.at(x, z).to_bits(), 0, "({x}, {z})");
        }
        let half = cliffs.ramp(edge + 0.5 * CLIFF_RAMP, 0.0);
        assert!((half - 0.5).abs() < 0.01, "{half}");
        assert_eq!(cliffs.ramp(edge + CLIFF_RAMP + 100.0, 0.0), 1.0);
        let step = 400.0;
        let (x0, z0, n) = (-100_000.0, 100_000.0, 501_usize);
        let height = |i: usize, j: usize| {
            let (x, z) = (x0 + i as f64 * step, z0 + j as f64 * step);
            let h = cliffs.at(x, z);
            assert!((0.0..=cliffs.height()).contains(&h), "{h}");
            h
        };
        let mut steepest: f64 = 0.0;
        let mut past = 0_usize;
        let mut cells = 0_usize;
        let mut near: Vec<f64> = (0..n).map(|i| height(i, 0)).collect();
        for j in 1..n {
            let far: Vec<f64> = (0..n).map(|i| height(i, j)).collect();
            for i in 0..n - 1 {
                let (a, b, c, d) = (near[i], near[i + 1], far[i], far[i + 1]);
                for (sx, sz) in [
                    ((b - a) / step, (c - a) / step),
                    ((d - c) / step, (d - b) / step),
                ] {
                    let tan = (sx * sx + sz * sz).sqrt();
                    steepest = steepest.max(tan);
                    past += usize::from(tan > 1.0);
                    cells += 1;
                }
            }
            near = far;
        }
        let degrees = steepest.atan().to_degrees();
        let share = past as f64 / cells as f64;
        println!(
            "cliffs: steepest {degrees:.1}°, {past} of {cells} triangles past 45° ({share:.4})"
        );
        assert!(degrees > 60.0, "the steepest riser {degrees:.1}°");
        assert!(share > 0.0005 && share < 0.05, "{share}");
    }
}
