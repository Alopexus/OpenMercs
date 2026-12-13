//! **The mist's layer of fog with depth** (ADR 0207, option C): a level
//! layer whose top is a world height and whose density rises from nothing
//! at the top with the depth below it, drawn by the hardware's fogging
//! passes (`fog_layer.wgsl`) beside the depth fog.
//!
//! Round twenty-four's look (the owner, after the first stills: "less
//! dense, a bit more cloud-like (not an even density throughout, but varied
//! and moving?) and a bit brighter"): the layer has its own colour, a pale
//! mist lit by the scene's light, brighter looking toward the sun; and a
//! **field** over the ground that varies its density (banks and gaps) and
//! lifts and lowers its top, drifting with the map's wind. With no
//! variation the layer is the even one the first build drew.
//!
//! [`FogLayer::share`] and [`FogLayer::sky_share`] are the shader's law on
//! the CPU (the falls and the debris trails take it), to the shader's
//! constants; the GPU's results differ from these in the last bits only.

use crate::scene_light::SceneLight;

/// **A level layer of fog with depth**: its top a world height, its density
/// rising from nothing at the top in proportion to the depth below it. A
/// sight line is fogged by the stretch of it below the top: with `L` that
/// stretch's length and `d` its mean depth below the top, the optical depth
/// is `density × L × d` times the field's thickness along it, and the
/// layer's share `1 − exp(−optical depth)`, toward the mist's colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogLayer {
    /// The layer's top, world `y`, in world units, where the field neither
    /// lifts nor lowers it.
    pub top: f32,
    /// The optical depth per unit of sight line per unit of depth below the
    /// top (per square world unit), where the field leaves it as it is.
    pub density: f32,
    /// The world height of the eye this view's fog was taken for, as the
    /// altitude term's scale is (the client's `DrawReach::fog_at`); zero
    /// before a view takes it.
    pub eye: f32,
    /// The eye's place along the ground, world `x` and `z`, for the field;
    /// zero before a view takes it.
    pub place: [f64; 2],
    /// **The mist's colour**, sRGB `0..=1`, as the scene lights it
    /// ([`FogLayer::lit`]); the fog's own colour, unlit, drew the first
    /// build's layer.
    pub colour: [f32; 3],
    /// Toward the sun (a unit vector, world axes), or zero for none.
    pub sun: [f32; 3],
    /// How much brighter the mist is looking straight at the sun: its
    /// colour times `1 + glow`.
    pub glow: f32,
    /// **How much the field varies the layer**, `0..=1`: none at 0 (the
    /// even layer), at 1 gaps of a tenth the density and banks of twice it,
    /// and the top swung by [`FogLayer::billow`].
    pub variation: f32,
    /// The field's larger cells, world units across: a bank's size.
    pub bank: f32,
    /// How far the field lifts and lowers the top at full variation, world
    /// units each way.
    pub billow: f32,
    /// How the field drifts, world units a second along `x` and `z` (its
    /// finer cells drift [`FIELD_DRIFT`] times as fast, so it changes as it
    /// moves).
    pub drift: [f32; 2],
    /// How long it has drifted, seconds of the mission.
    pub seconds: f64,
    /// **The depth the density stops rising at**, world units: below it
    /// the layer is as dense as there, so a deep basin fills with a mist
    /// and not a wall ([`NO_DEEPEST`] for the first build's law, rising
    /// for ever).
    pub deepest: f32,
}

/// [`FogLayer::deepest`] for none: the density rises with depth however
/// deep (10 km, past any relief).
pub const NO_DEEPEST: f32 = 1.0e6;

/// The floats of a shader's `fog_layer` block, `FogLayerTerms` in
/// `fog_layer.wgsl`: five rows.
pub const TERMS_FLOATS: usize = 20;
/// Its bytes.
pub const TERMS_BYTES: u64 = TERMS_FLOATS as u64 * 4;

/// The field's finer cells: this many to a larger one, turned 37 degrees
/// (`[ratio × cos, ratio × sin]`), as `fog_layer.wgsl`'s `FOG_LAYER_TURN`.
pub const FIELD_TURN: [f32; 2] = [1.7011, 1.2819];
/// The finer cells' drift, times the larger's.
pub const FIELD_DRIFT: f64 = 1.6;
/// The finer cells' place against the larger's, in their own cells, so the
/// two lattices never meet at the eye.
const FIELD_OFFSET: [f64; 2] = [91.7, 37.3];
/// The field's two octaves' weights and its stretch about one half,
/// as `fog_layer.wgsl`'s.
const FIELD_WEIGHTS: [f32; 2] = [0.65, 0.35];
const FIELD_GAIN: f32 = 1.1;
/// A gap's density, times the layer's, at full variation; a bank's is
/// twice. The field's middle half ramps between (`FIELD_RAMP`).
pub const THINNEST: f32 = 0.1;
const FIELD_RAMP: [f32; 2] = [0.25, 0.75];
/// How much of the scene light's own hue the mist takes: a little, so a
/// green-gold sun does not make it olive (the owner: "sickly").
pub const MIST_TINT: f32 = 0.15;
/// The mist's glow toward the sun, at its brightest.
pub const MIST_GLOW: f32 = 0.35;

impl FogLayer {
    /// **An even layer** of `colour` (sRGB bytes), unlit: no field, no
    /// drift, no glow; the layer as round twenty-four's first build drew
    /// it.
    #[must_use]
    pub fn even(top: f32, density: f32, colour: [u8; 3]) -> Self {
        Self {
            top,
            density,
            eye: 0.0,
            place: [0.0; 2],
            colour: colour.map(|c| f32::from(c) / 255.0),
            sun: [0.0; 3],
            glow: 0.0,
            variation: 0.0,
            bank: 4_000.0,
            billow: 0.0,
            drift: [0.0; 2],
            seconds: 0.0,
            deepest: NO_DEEPEST,
        }
    }

    /// The layer for a view from `eye` (world units).
    #[must_use]
    pub fn seen_from(self, eye: [f32; 3]) -> Self {
        Self {
            eye: eye[1],
            place: [f64::from(eye[0]), f64::from(eye[2])],
            ..self
        }
    }

    /// **The mist lit by the scene**: `albedo` (sRGB `0..=1`) times the
    /// light a level top takes (the ambient and every directional light
    /// from above, as the ground's), at that light's brightness and only
    /// [`MIST_TINT`] of its hue; and toward the brightest directional
    /// light above the horizon, a glow of [`MIST_GLOW`]. With no light,
    /// a grey one of 0.8.
    #[must_use]
    pub fn lit(self, albedo: [f32; 3], light: Option<SceneLight>) -> Self {
        let mut sum = [0.8_f32; 3];
        let mut sun = [0.0_f32; 3];
        let mut brightest = 0.0_f32;
        if let Some(light) = light {
            sum = light.ambient;
            for l in light.lights.iter().filter(|l| !l.point) {
                let towards = [-l.vector.x, -l.vector.y, -l.vector.z];
                let size =
                    (towards[0] * towards[0] + towards[1] * towards[1] + towards[2] * towards[2])
                        .sqrt();
                if size <= 1e-6 || towards[1] <= 0.0 {
                    continue;
                }
                let up = towards[1] / size;
                for (s, c) in sum.iter_mut().zip(l.colour) {
                    *s += c.max(0.0) * up;
                }
                let strength = luma(l.colour);
                if strength > brightest {
                    brightest = strength;
                    sun = towards.map(|t| t / size);
                }
            }
        }
        let level = luma(sum).clamp(0.0, 1.5);
        let colour = std::array::from_fn(|k| {
            let hue = if level > 1e-4 { sum[k] / level } else { 1.0 };
            (albedo[k] * level * (1.0 + (hue - 1.0) * MIST_TINT)).clamp(0.0, 1.0)
        });
        Self {
            colour,
            sun,
            glow: if brightest > 0.0 { MIST_GLOW } else { 0.0 },
            ..self
        }
    }

    /// **The floats of a shader's `fog_layer` block** (`FogLayerTerms`):
    /// - the shape: the top less the eye's height (positive with the eye
    ///   under it), the density, 1 when there is a layer, the variation;
    /// - the mist's colour and its glow;
    /// - toward the sun, and the top's swing (the billow times the
    ///   variation);
    /// - where the field's two octaves stand under the eye, each in its own
    ///   cells and wrapped over the lattice's 256;
    /// - the larger cells a world unit, the field at the eye, the depth the
    ///   density stops rising at, one spare.
    ///
    /// All zero for none.
    #[must_use]
    pub fn terms(layer: Option<Self>) -> [f32; TERMS_FLOATS] {
        let Some(l) = layer else {
            return [0.0; TERMS_FLOATS];
        };
        let origins = l.origins();
        let at_eye = if l.variation > 0.0 {
            field(origins, 1.0 / l.bank, [0.0, 0.0])
        } else {
            0.5
        };
        [
            l.top - l.eye,
            l.density,
            1.0,
            l.variation,
            l.colour[0],
            l.colour[1],
            l.colour[2],
            l.glow,
            l.sun[0],
            l.sun[1],
            l.sun[2],
            l.billow * l.variation,
            origins[0],
            origins[1],
            origins[2],
            origins[3],
            1.0 / l.bank,
            at_eye,
            l.deepest,
            0.0,
        ]
    }

    /// Where the field's two octaves stand under the eye, each in its own
    /// cells, the drift taken off, wrapped over the lattice's 256 cells (so
    /// the shader's numbers stay small however far the eye goes or the
    /// mission runs).
    #[must_use]
    fn origins(self) -> [f32; 4] {
        let inverse = 1.0 / f64::from(self.bank);
        let moved = |speed: f64| {
            [
                self.place[0] - f64::from(self.drift[0]) * speed * self.seconds,
                self.place[1] - f64::from(self.drift[1]) * speed * self.seconds,
            ]
        };
        let large = moved(1.0);
        let fine = moved(FIELD_DRIFT);
        let (c, s) = (f64::from(FIELD_TURN[0]), f64::from(FIELD_TURN[1]));
        #[allow(clippy::cast_possible_truncation)]
        let wrap = |v: f64| {
            let w = (v - 256.0 * (v / 256.0).floor()) as f32;
            if w >= 256.0 { 0.0 } else { w }
        };
        [
            wrap(large[0] * inverse),
            wrap(large[1] * inverse),
            wrap((c * fine[0] + s * fine[1]) * inverse + FIELD_OFFSET[0]),
            wrap((-s * fine[0] + c * fine[1]) * inverse + FIELD_OFFSET[1]),
        ]
    }

    /// The mean depth below the top along a straight sight line whose ends
    /// lie `a` and `b` below it (negative above), over the whole line, each
    /// point's depth taken no deeper than `deepest`: the integral of
    /// `clamp(depth, 0, deepest)` over the line, by its antiderivative
    /// ([`depth_integral`]) where the line leaves the band, and exactly as
    /// the first build took it (half the ends' sum) where it does not.
    #[must_use]
    pub fn mean_depth(a: f32, b: f32, deepest: f32) -> f32 {
        let (low, high) = (a.min(b), a.max(b));
        if high - low < 1.0 {
            (0.5 * (a + b)).clamp(0.0, deepest)
        } else if low >= 0.0 && high <= deepest {
            0.5 * (a + b)
        } else if low >= deepest {
            deepest
        } else if high <= 0.0 {
            0.0
        } else {
            (depth_integral(high, deepest) - depth_integral(low, deepest)) / (high - low)
        }
    }

    /// Where along a sight line (0 the eye, 1 its far end) the stretch
    /// under the top has its depth-weighted middle, its ends `a` and `b`
    /// below the top: two thirds of the way down a stretch that deepens
    /// from the top, a third down one that rises to it.
    #[must_use]
    pub fn centre(a: f32, b: f32) -> f32 {
        if a >= 0.0 && b >= 0.0 {
            (a + 2.0 * b) / (3.0 * (a + b)).max(1e-6)
        } else if b > 0.0 {
            let enters = a / (a - b);
            enters + (1.0 - enters) * (2.0 / 3.0)
        } else if a > 0.0 {
            a / (3.0 * (a - b))
        } else {
            0.5
        }
    }

    /// The field's thickness for a field value: the density's factor there.
    #[must_use]
    pub fn thickness(self, n: f32) -> f32 {
        let x = ((n - FIELD_RAMP[0]) / (FIELD_RAMP[1] - FIELD_RAMP[0])).clamp(0.0, 1.0);
        let ramp = x * x * (3.0 - 2.0 * x);
        1.0 + (THINNEST + (2.0 - THINNEST) * ramp - 1.0) * self.variation
    }

    /// The layer's share of the mist's colour for a point `about` the eye
    /// (world axes, world units). With the field: the top at the eye lifted
    /// or lowered by the field there, the far end's by the field at the
    /// stretch's depth-weighted middle (which, for a line seen from above,
    /// lies near that end), and the density taken through the field at the
    /// eye (while under) and at that middle (twice): an approximation of the
    /// field along the line by two samples, one a fragment, as the shader
    /// takes it.
    #[must_use]
    pub fn share(self, about: [f32; 3]) -> f32 {
        let mut a = self.top - self.eye;
        let mut b = a - about[1];
        let swing = self.billow * self.variation;
        if a.max(b) + swing <= 0.0 {
            return 0.0;
        }
        let length = (about[0] * about[0] + about[1] * about[1] + about[2] * about[2]).sqrt();
        if self.variation <= 0.0 {
            return 1.0 - (-self.density * length * Self::mean_depth(a, b, self.deepest)).exp();
        }
        let origins = self.origins();
        let cells = 1.0 / self.bank;
        let at_eye = field(origins, cells, [0.0, 0.0]);
        a += swing * (2.0 * at_eye - 1.0);
        let centre = Self::centre(a, b);
        let at_centre = field(origins, cells, [about[0] * centre, about[2] * centre]);
        b += swing * (2.0 * at_centre - 1.0);
        let even = self.density * length * Self::mean_depth(a, b, self.deepest);
        let we = f32::from(u8::from(a > 0.0));
        let thick = (we * self.thickness(at_eye) + 2.0 * self.thickness(at_centre)) / (we + 2.0);
        1.0 - (-even * thick).exp()
    }

    /// The share for a ray to the sky along `direction`: the whole of it
    /// for a ray that stays in the layer for ever (level or downward with
    /// the eye under the top, or downward from above), else what the
    /// stretch from the eye up to the top leaves, `a² / (2 sin e)`, through
    /// the field at the eye (one value a frame).
    #[must_use]
    pub fn sky_share(self, direction: [f32; 3]) -> f32 {
        let mut a = self.top - self.eye;
        let length = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-6);
        let up = direction[1] / length;
        let at_eye = if self.variation > 0.0 {
            field(self.origins(), 1.0 / self.bank, [0.0, 0.0])
        } else {
            0.5
        };
        a += self.billow * self.variation * (2.0 * at_eye - 1.0);
        if up <= 0.0 {
            return if a > 0.0 || up < 0.0 { 1.0 } else { 0.0 };
        }
        if a <= 0.0 {
            return 0.0;
        }
        let thick = self.thickness(at_eye);
        // The stretch up to the top, `a / up` long, at a mean depth of its
        // integral over `a`.
        1.0 - (-self.density * depth_integral(a, self.deepest) / up * thick).exp()
    }

    /// The mist's colour along a sight line `about` the eye: brighter
    /// toward the sun (over 1 where the glow takes it there; the caller
    /// clamps).
    #[must_use]
    pub fn mist(self, about: [f32; 3]) -> [f32; 3] {
        let length = (about[0] * about[0] + about[1] * about[1] + about[2] * about[2])
            .sqrt()
            .max(1e-6);
        let towards = ((about[0] * self.sun[0] + about[1] * self.sun[1] + about[2] * self.sun[2])
            / length)
            .max(0.0);
        let s2 = towards * towards;
        let s4 = s2 * s2;
        let glow = 1.0 + self.glow * s4 * s2;
        self.colour.map(|c| c * glow)
    }

    /// Two shares of the fog colour combined as their transmittances
    /// multiply: the depth fog's and the layer's; the depth fog's to the bit
    /// where the layer takes none.
    #[must_use]
    pub fn combined(fraction: f32, share: f32) -> f32 {
        if share <= 0.0 {
            return fraction;
        }
        1.0 - (1.0 - fraction) * (1.0 - share)
    }
}

/// The integral of `clamp(depth, 0, deepest)` from no depth to `x`: half
/// its square to `deepest`, then `deepest` a unit.
#[must_use]
pub fn depth_integral(x: f32, deepest: f32) -> f32 {
    let inside = x.clamp(0.0, deepest);
    0.5 * inside * inside + deepest * (x - deepest).max(0.0)
}

/// Rec. 709 luma.
fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// **The field** at `q` about the eye (world `x`, `z`): two octaves of value
/// noise on a lattice of 256 cells a side, the larger `cells` a world unit,
/// the finer [`FIELD_TURN`] times as fine and turned; about one half, most
/// of it between a quarter and three quarters. `fog_layer.wgsl`'s
/// `fog_layer_field`.
#[must_use]
pub fn field(origins: [f32; 4], cells: f32, q: [f32; 2]) -> f32 {
    let large = noise([q[0] * cells + origins[0], q[1] * cells + origins[1]]);
    let turned = [
        FIELD_TURN[0] * q[0] + FIELD_TURN[1] * q[1],
        -FIELD_TURN[1] * q[0] + FIELD_TURN[0] * q[1],
    ];
    let fine = noise([
        turned[0] * cells + origins[2],
        turned[1] * cells + origins[3],
    ]);
    let n = FIELD_WEIGHTS[0] * large + FIELD_WEIGHTS[1] * fine;
    0.5 + (n - 0.5) * FIELD_GAIN
}

/// Value noise on the 256-cell lattice: the four corners' hashes blended
/// with a smoothstep.
fn noise(p: [f32; 2]) -> f32 {
    let cell = p.map(f32::floor);
    let f = [p[0] - cell[0], p[1] - cell[1]];
    let u = f.map(|x| x * x * (3.0 - 2.0 * x));
    let low = cell.map(|c| c - 256.0 * (c / 256.0).floor());
    let high = low.map(|c| if c >= 255.0 { 0.0 } else { c + 1.0 });
    let a = hash(low[0] + 256.0 * low[1]);
    let b = hash(high[0] + 256.0 * low[1]);
    let c = hash(low[0] + 256.0 * high[1]);
    let d = hash(high[0] + 256.0 * high[1]);
    let near = a + (b - a) * u[0];
    let far = c + (d - c) * u[0];
    near + (far - near) * u[1]
}

/// A lattice point's value, `0..1`, from its index (a whole number under
/// 65,536): arithmetic only, no `sin` (memory `shader-hash-integer`).
fn hash(i: f32) -> f32 {
    let mut p = i * 0.1031;
    p -= p.floor();
    p *= p + 33.33;
    p *= p + p;
    p - p.floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer() -> FogLayer {
        FogLayer {
            variation: 1.0,
            billow: 300.0,
            drift: [150.0, 0.0],
            ..FogLayer::even(233.0, 0.0015 / 10_000.0, [126, 136, 78])
        }
    }

    #[test]
    fn the_field_varies_about_a_half_and_tiles_over_its_lattice() {
        let l = layer();
        let origins = l.origins();
        let cells = 1.0 / l.bank;
        let mut sum = 0.0;
        let mut low = 1.0_f32;
        let mut high = 0.0_f32;
        let n = 200;
        for i in 0..n {
            for j in 0..n {
                let v = field(
                    origins,
                    cells,
                    [
                        i as f32 * 1_000.0 - 100_000.0,
                        j as f32 * 1_000.0 - 100_000.0,
                    ],
                );
                sum += v;
                low = low.min(v);
                high = high.max(v);
            }
        }
        let mean = sum / (n * n) as f32;
        assert!((mean - 0.5).abs() < 0.05, "{mean}");
        assert!(low < 0.2 && high > 0.8, "{low} {high}");
        // 256 cells along either axis is the same field.
        let a = noise([3.25, 7.5]);
        let b = noise([3.25 + 256.0, 7.5 - 512.0]);
        assert!((a - b).abs() < 1e-5, "{a} {b}");
        // And the edge of the lattice meets its start.
        let edge = noise([255.999, 10.0]);
        let start = noise([-0.001, 10.0]);
        assert!((edge - start).abs() < 1e-3, "{edge} {start}");
    }

    #[test]
    fn the_field_drifts_with_the_wind_and_the_eye_moves_through_it() {
        let l = layer();
        let still = l.seen_from([1_000.0, 0.0, 2_000.0]);
        // A second's drift of 150 units along x moves the larger cells'
        // place back by 150 units' worth.
        let later = FogLayer {
            seconds: 1.0,
            ..still
        };
        let (a, b) = (still.origins(), later.origins());
        assert!(((a[0] - b[0]) * l.bank - 150.0).abs() < 0.05, "{a:?} {b:?}");
        assert!((a[1] - b[1]).abs() < 1e-6);
        // The eye moved by 400 units sees at 0 what it saw at 400 before.
        let moved = l.seen_from([1_400.0, 0.0, 2_000.0]);
        let cells = 1.0 / l.bank;
        let before = field(still.origins(), cells, [400.0, 0.0]);
        let after = field(moved.origins(), cells, [0.0, 0.0]);
        assert!((before - after).abs() < 1e-4, "{before} {after}");
        // Far along: still small numbers, wrapped.
        let far = FogLayer {
            seconds: 36_000.0,
            ..l.seen_from([9.0e6, 0.0, -9.0e6])
        };
        assert!(far.origins().iter().all(|o| (0.0..256.0).contains(o)));
    }

    #[test]
    fn with_no_variation_the_layer_is_the_even_one() {
        let even = FogLayer::even(233.0, 0.003 / 10_000.0, [126, 136, 78]);
        let eye = even.seen_from([0.0, 233.0 - 500.0, 0.0]);
        let varied_off = FogLayer {
            drift: [150.0, 0.0],
            billow: 300.0,
            seconds: 12.0,
            ..eye
        };
        for about in [
            [10_000.0, 0.0, 0.0],
            [3_000.0, -400.0, 2_000.0],
            [0.0, 800.0, 100.0],
        ] {
            let a = 233.0 - eye.eye;
            let b = a - about[1];
            let length = (about[0] * about[0] + about[1] * about[1] + about[2] * about[2]).sqrt();
            let law = 1.0 - (-eye.density * length * FogLayer::mean_depth(a, b, NO_DEEPEST)).exp();
            assert!((varied_off.share(about) - law).abs() < 1e-7);
        }
        assert_eq!(FogLayer::terms(Some(eye))[3], 0.0);
        assert_eq!(
            FogLayer::terms(Some(eye))[4..8],
            [126.0 / 255.0, 136.0 / 255.0, 78.0 / 255.0, 0.0]
        );
    }

    #[test]
    fn the_field_thins_and_thickens_the_layer_and_never_clears_it() {
        let l = layer().seen_from([0.0, 233.0 - 1_000.0, 0.0]);
        assert!((l.thickness(0.0) - THINNEST).abs() < 1e-6);
        assert!((l.thickness(1.0) - 2.0).abs() < 1e-6);
        assert!((l.thickness(0.5) - 1.05).abs() < 1e-6);
        let half = FogLayer {
            variation: 0.5,
            ..l
        };
        assert!((half.thickness(0.0) - 0.55).abs() < 1e-6);
        // Level sight lines 100 m out round the eye: their shares spread.
        let shares: Vec<f32> = (0..36)
            .map(|k| {
                let t = (k as f32 * 10.0).to_radians();
                l.share([10_000.0 * t.cos(), 0.0, 10_000.0 * t.sin()])
            })
            .collect();
        let low = shares.iter().copied().fold(1.0, f32::min);
        let high = shares.iter().copied().fold(0.0, f32::max);
        assert!(high - low > 0.05, "{low} {high}");
        assert!(low > 0.0);
    }

    #[test]
    fn the_centre_of_a_stretch_lies_toward_its_deeper_end() {
        assert!((FogLayer::centre(1.0, 1.0) - 0.5).abs() < 1e-6);
        assert!((FogLayer::centre(0.0, 3.0) - 2.0 / 3.0).abs() < 1e-6);
        assert!((FogLayer::centre(3.0, 0.0) - 1.0 / 3.0).abs() < 1e-6);
        // Entering halfway: two thirds of the way down the rest.
        assert!((FogLayer::centre(-1.0, 1.0) - (0.5 + 0.5 * 2.0 / 3.0)).abs() < 1e-6);
        // Leaving halfway: a third of the stretch.
        assert!((FogLayer::centre(1.0, -1.0) - 0.5 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn the_mist_is_pale_lit_by_the_scene_and_brighter_toward_the_sun() {
        // wol1's light (SKYGND.PAR): ambient 84,75,17, the sun 205,220,129
        // from 45 degrees up, a second light from below.
        let light = SceneLight {
            ambient: [84.0, 75.0, 17.0].map(|c| c / 255.0),
            lights: [
                crate::scene_light::FixedLight {
                    colour: [205.0, 220.0, 129.0].map(|c| c / 255.0),
                    vector: crate::math::Vec3::new(-1.0, -1.0, 0.0),
                    point: false,
                },
                crate::scene_light::FixedLight {
                    colour: [100.0 / 255.0; 3],
                    vector: crate::math::Vec3::new(1.0, 1.0, 0.0),
                    point: false,
                },
            ],
        };
        let lit = layer().lit([0.9, 0.91, 0.9], Some(light));
        // Paler and brighter than the fog's olive, and nearly grey.
        let [r, g, b] = lit.colour;
        assert!(r > 0.7 && g > 0.7 && b > 0.6, "{:?}", lit.colour);
        assert!(r.max(g) - b < 0.1, "{:?}", lit.colour);
        assert!((lit.sun[0] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert!((lit.sun[1] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        let toward = lit.mist([1.0, 1.0, 0.0]);
        let away = lit.mist([-1.0, 0.0, 0.0]);
        assert_eq!(away, lit.colour);
        assert!(toward[1] > away[1] * 1.3, "{toward:?} {away:?}");
        // No light: a grey one.
        let unlit = layer().lit([1.0; 3], None);
        assert!(unlit.colour.iter().all(|c| (c - 0.8).abs() < 1e-6));
        assert_eq!(unlit.glow, 0.0);
    }

    #[test]
    fn a_ray_to_the_sky_takes_the_stretch_up_to_the_top() {
        let l = layer().seen_from([0.0, 233.0 - 500.0, 0.0]);
        let even = FogLayer {
            variation: 0.0,
            ..l
        };
        let up = even.sky_share([0.0, 1.0, 0.0]);
        let law = 1.0 - (-even.density * 500.0 * 500.0 / 2.0).exp();
        assert!((up - law).abs() < 1e-6);
        assert_eq!(l.sky_share([1.0, 0.0, 0.0]), 1.0);
        let varied = l.sky_share([1.0, 0.2, 0.0]);
        assert!(varied > 0.0 && varied < 1.0);
        let above = layer().seen_from([0.0, 233.0 + 2_000.0, 0.0]);
        assert_eq!(above.sky_share([0.0, 1.0, 0.0]), 0.0);
        // Capped at 2 m: straight up from 5 m under, 2 m of the climb at
        // up to 2 m deep (2 x 2 / 2) and 3 m at 2 m (2 x 3): 8 square metres.
        let capped = FogLayer {
            deepest: 200.0,
            ..even
        };
        let law = 1.0 - (-even.density * 80_000.0).exp();
        assert!((capped.sky_share([0.0, 1.0, 0.0]) - law).abs() < 1e-6);
    }

    #[test]
    fn the_density_stops_rising_at_its_deepest() {
        let d = 600.0;
        // Within the band: half the ends' sum, as the first build.
        assert_eq!(FogLayer::mean_depth(100.0, 500.0, d), 300.0);
        // All below it: the deepest.
        assert_eq!(FogLayer::mean_depth(700.0, 2_000.0, d), d);
        // From the top down to 1,200: half the line rises to 600 (mean
        // 300), half stays there: 450.
        assert!((FogLayer::mean_depth(0.0, 1_200.0, d) - 450.0).abs() < 1e-3);
        // Crossing the top as the first build took it, with no deepest.
        let first = FogLayer::mean_depth(-300.0, 900.0, NO_DEEPEST);
        assert!(
            (first - 900.0 * 900.0 / (2.0 * 1_200.0)).abs() < 1e-2,
            "{first}"
        );
        // Above it: none; a level line deep down: the deepest.
        assert_eq!(FogLayer::mean_depth(-50.0, -10.0, d), 0.0);
        assert_eq!(FogLayer::mean_depth(1_500.0, 1_500.0, d), d);
        // A layer seen from a hill across a basin 40 m under the top: the
        // cap thins it.
        let l = FogLayer {
            deepest: d,
            ..FogLayer::even(233.0, 0.0015 / 10_000.0, [0; 3])
        }
        .seen_from([0.0, 233.0 + 2_400.0, 0.0]);
        let open = FogLayer {
            deepest: NO_DEEPEST,
            ..l
        };
        let basin = [30_000.0, -6_400.0, 0.0];
        assert!(
            l.share(basin) < open.share(basin) - 0.1,
            "{} {}",
            l.share(basin),
            open.share(basin)
        );
    }
}
