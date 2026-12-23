//! **The modern near-field pass** (Enhanced, W7; the owner's Q62: "enhanced
//! gets a modern near-field rain/snow pass", and Q63: mcc3's fall stays ash
//! as the modern sky draws it).
//!
//! A box of 28 by 16 by 28 m about the camera holds a fixed number of drops
//! or flakes, the weather table's rate of a full field. Each has a place in
//! the box drawn from the scene's seed and falls, drifts and sways **as a
//! function of the mission's time alone**: its place at a time is its start
//! moved by its velocity, wrapped into the box about the camera. So the
//! field holds no state, a replay and both eyes of a headset see the same
//! drops, and nothing pops: a drop that wraps fades out at one face of the
//! box and in at the other.
//!
//! **Drawn in the world**: each drop's corners are placed in the world and
//! projected through each view's own projection about its own eye, depth
//! tested against the world and writing no depth, so a wall or the cockpit
//! stands in front and each eye of a headset sees its own parallax.
//!
//! **Comfortable in a headset**: a rain streak is no longer than its own
//! fall in a twelfth of a second, so it moves on smoothly from frame to
//! frame rather than strobing; nothing nearer than about a metre is drawn,
//! fading in between 0.4 and 1.5 m, so no streak sweeps across the whole
//! view; and a drop thinner than a pixel is drawn a pixel wide at its own
//! share of the alpha, so the field does not shimmer.
//!
//! **What is the data's and what is the expression's.** The kind (rain,
//! snow or ash), the rate (its share of a full field), the drift's
//! direction and its ratio to the fall (the record's velocity) and the
//! ash's colour (the record's first palette entry, as the weather table's
//! R2 reads it) are the mission's. The speeds, sizes, the box and the
//! colours of rain and snow are this pass's (ADR 0047 decision 24).
use super::{OnScreen, View, segment};
use mercs_render::device::DeviceVertex;
use mercs_render::math::Vec3;
use mercs_render::scene_light::SceneLight;
use mercs_texgen::weather::{Fall, Row};

/// Half the box's width on `x` and `z`, units.
const HALF: f64 = 1_400.0;
/// Half the box's height.
const HALF_Y: f64 = 800.0;
/// How far the box's centre stands above the camera: more falls above the
/// eye than below it, where the ground hides it.
const LIFT: f64 = 200.0;
/// The share of the box at each face over which a drop fades.
const EDGE_FADE: f64 = 0.15;
/// Nothing is drawn nearer than this, units, and it fades in to [`NEAR_IN`].
const NEAR_OUT: f32 = 40.0;
const NEAR_IN: f32 = 150.0;
/// The least a drop is drawn across, pixels.
const LEAST_PIXELS: f32 = 1.0;
/// The least a flake is drawn across, pixels.
const LEAST_FLAKE: f32 = 1.5;
/// A flake this many pixels across or more is drawn round and soft; a smaller
/// one is a dot whose shape does not show.
const ROUND_FROM: f32 = 3.0;
/// A round flake's rim from its middle, in sides of the square it stands for: a
/// cone of light over a round this wide holds nearly what the square did.
const ROUND_REACH: f32 = 0.95;
/// A rain streak's length is its fall in this many seconds.
const STREAK_SECONDS: f32 = 0.08;
/// The drift's share of the record's own sideways-to-down ratio.
const DRIFT_SHARE: f32 = 0.35;

/// One kind's look.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// How many make a full field.
    full: f32,
    /// Its fall, units a second.
    speed: f32,
    /// Its size, units: a streak's width, a flake's side.
    size: f32,
    /// How far a flake sways, units.
    sway: f32,
    /// Its colour, display bytes, before the light.
    colour: [u8; 3],
    /// Its opacity.
    alpha: f32,
}

const RAIN: Look = Look {
    full: 6_000.0,
    speed: 900.0,
    size: 0.6,
    sway: 0.0,
    colour: [196, 204, 218],
    alpha: 0.45,
};
const SNOW: Look = Look {
    full: 4_000.0,
    speed: 110.0,
    size: 3.5,
    sway: 30.0,
    colour: [242, 245, 255],
    alpha: 0.9,
};
const ASH: Look = Look {
    full: 4_000.0,
    speed: 80.0,
    size: 2.4,
    sway: 22.0,
    colour: [70, 58, 46],
    alpha: 0.85,
};

/// **One mission's near field**.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub kind: Fall,
    pub count: usize,
    look: Look,
    /// The drift, units a second, on `x` and `z`.
    drift: [f32; 2],
    seed: u32,
}

/// What a frame's field is drawn in.
pub struct Air {
    /// The mission's time.
    pub seconds: f64,
    /// The camera's eye: the box's centre, both eyes'.
    pub camera: [f64; 3],
    /// The scene's light this tick (a lightning flash lifts it).
    pub light: Option<SceneLight>,
    /// The world's fog: its distance and colour.
    pub fog: Option<(f32, [u8; 3])>,
    /// **The mist's layer of fog** (ADR 0207) for this eye, toward the
    /// fog's colour beside its distance.
    pub layer: Option<mercs_render::raster::FogLayer>,
    /// The record's first palette entry in the mission's palette, the ash's.
    pub ash: Option<[u8; 3]>,
}

impl Field {
    /// The field a weather table row asks for, `None` where nothing falls.
    #[must_use]
    pub fn of_row(
        row: &Row,
        record: Option<&mercs_formats::bwd::WeatherRecord>,
        seed: u32,
    ) -> Option<Self> {
        let look = match row.fall {
            Fall::Rain => RAIN,
            Fall::Snow => SNOW,
            Fall::Ash => ASH,
            Fall::None => return None,
        };
        let count = (look.full * row.fall_rate.clamp(0.0, 1.0)).round() as usize;
        if count == 0 {
            return None;
        }
        // The record's sideways speed to its fall, on x and z both, as the
        // original carries it.
        let drift = record.map_or([0.0; 2], |r| {
            let [vx, vy, _] = r.velocity_or_default();
            let down = (vy as f32).abs().max(1.0);
            let share = vx as f32 / down * DRIFT_SHARE * look.speed;
            [share, share]
        });
        Some(Self {
            kind: row.fall,
            count,
            look,
            drift,
            seed,
        })
    }

    /// One line for the log.
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "the modern near field: {} {} in {:.0} x {:.0} x {:.0} m about the eye, falling {:.1} m/s, drifting ({:.2}, {:.2}) m/s",
            self.count,
            self.kind.word(),
            HALF * 2.0 / 100.0,
            HALF_Y * 2.0 / 100.0,
            HALF * 2.0 / 100.0,
            self.look.speed / 100.0,
            self.drift[0] / 100.0,
            self.drift[1] / 100.0,
        )
    }

    /// A number in `0..1` for drop `i`'s `k`th draw.
    fn unit(&self, i: u32, k: u32) -> f32 {
        let mut h = self.seed ^ i.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b);
        h ^= h >> 16;
        h = h.wrapping_mul(0x7feb_352d);
        h ^= h >> 15;
        h = h.wrapping_mul(0x846c_a68b);
        h ^= h >> 16;
        (h >> 8) as f32 / (1u32 << 24) as f32
    }

    /// **Drop `i`'s place at a time**, in the world, and how far inside
    /// the box it stands (`0` at a face, `1` past the fade).
    #[must_use]
    pub fn place(&self, i: u32, seconds: f64, camera: [f64; 3]) -> ([f64; 3], f32) {
        let speed = f64::from(self.look.speed * (0.85 + 0.3 * self.unit(i, 3)));
        let sway = f64::from(self.look.sway);
        let rate = 1.5 + 1.5 * f64::from(self.unit(i, 4));
        let phase = std::f64::consts::TAU * f64::from(self.unit(i, 5));
        let t = seconds;
        let moved = [
            f64::from(self.drift[0]) * t + sway * (rate * t + phase).sin(),
            -speed * t,
            f64::from(self.drift[1]) * t + sway * (0.8 * rate * t + phase * 1.7).cos(),
        ];
        let half = [HALF, HALF_Y, HALF];
        let low = [
            camera[0] - HALF,
            camera[1] + LIFT - HALF_Y,
            camera[2] - HALF,
        ];
        let mut place = [0.0; 3];
        let mut inside = f64::INFINITY;
        for axis in 0..3 {
            let side = 2.0 * half[axis];
            let start = f64::from(self.unit(i, axis as u32)) * side;
            // Anchored in the world, wrapped into the box about the eye.
            let into = (start + moved[axis] - low[axis]).rem_euclid(side);
            place[axis] = low[axis] + into;
            inside = inside.min(into.min(side - into) / (EDGE_FADE * side));
        }
        (place, inside.clamp(0.0, 1.0) as f32)
    }

    /// **The field's quads in one view.**
    pub fn quads(&self, out: &mut Vec<[DeviceVertex; 4]>, view: &View, air: Air) {
        let lit = lit_by(air.light);
        let base = match self.kind {
            Fall::Ash => air.ash.unwrap_or(self.look.colour),
            _ => self.look.colour,
        };
        let velocity = Vec3::new(self.drift[0], -self.look.speed, self.drift[1]);
        let along = velocity.normalised();
        let streak = self.look.speed * STREAK_SECONDS;
        for i in 0..self.count as u32 {
            let (place, inside) = self.place(i, air.seconds, air.camera);
            let p = view.relative(place);
            let distance = p.length();
            let near = smooth(NEAR_OUT, NEAR_IN, distance);
            let fade = smooth(0.0, 1.0, inside) * near;
            if fade <= 0.0 {
                continue;
            }
            let (mut colour, mut fogged) = in_fog(base, lit, distance, air.fog);
            // The mist's layer of fog (ADR 0207) beside the depth fog, toward
            // its own colour.
            if let Some(layer) = air.layer.filter(|_| air.fog.is_some()) {
                let share = layer.share([p.x, p.y, p.z]);
                if share > 0.0 {
                    let mist = layer.mist([p.x, p.y, p.z]);
                    colour =
                        std::array::from_fn(|k| colour[k] + (mist[k] * 255.0 - colour[k]) * share);
                    fogged = mercs_render::raster::FogLayer::combined(fogged, share);
                }
            }
            let alpha = self.look.alpha * fade * (1.0 - 0.5 * fogged);
            match self.kind {
                Fall::Rain => {
                    let tail = Vec3::new(
                        p.x - along.x * streak,
                        p.y - along.y * streak,
                        p.z - along.z * streak,
                    );
                    let (Some(a), Some(b)) = (view.project(p), view.project(tail)) else {
                        continue;
                    };
                    let width = pixels_across(view, p, a, along, self.look.size);
                    let (drawn, share) = if width < LEAST_PIXELS {
                        (LEAST_PIXELS, width / LEAST_PIXELS)
                    } else {
                        (width, 1.0)
                    };
                    let head = bytes(colour, alpha * share);
                    let foot = bytes(colour, 0.0);
                    out.push(segment(a, b, drawn, drawn, [head, foot]));
                }
                Fall::Snow | Fall::Ash => {
                    let Some(a) = view.project(p) else {
                        continue;
                    };
                    let flake = self.look.size * (0.7 + 0.6 * self.unit(i, 6));
                    let side = pixels_across(view, p, a, Vec3::new(0.0, 1.0, 0.0), flake);
                    let (drawn, share) = if side < LEAST_FLAKE {
                        (LEAST_FLAKE, (side / LEAST_FLAKE).powi(2))
                    } else {
                        (side, 1.0)
                    };
                    if drawn < ROUND_FROM {
                        out.push(square(a, drawn, bytes(colour, alpha * share)));
                    } else {
                        out.extend(round(a, drawn, bytes(colour, alpha), |k| {
                            self.unit(i, 7 + k)
                        }));
                    }
                }
                Fall::None => {}
            }
        }
    }
}

/// **How many pixels a length across the view's ray is at a point**: the
/// screen distance from the point to the point moved by `size` across both
/// the ray and `along`.
fn pixels_across(view: &View, p: Vec3, at: OnScreen, along: Vec3, size: f32) -> f32 {
    let across = along.cross(p).normalised();
    let across = if across.length() < 0.5 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        across
    };
    let moved = Vec3::new(
        p.x + across.x * size,
        p.y + across.y * size,
        p.z + across.z * size,
    );
    view.project(moved)
        .map_or(0.0, |b| (b.x - at.x).hypot(b.y - at.y))
}

/// A flake: a square of `side` pixels about its point.
fn square(at: OnScreen, side: f32, colour: [u8; 4]) -> [DeviceVertex; 4] {
    let h = side * 0.5;
    let corner = |dx: f32, dy: f32| DeviceVertex {
        x: at.x + dx,
        y: at.y + dy,
        depth: at.depth,
        reciprocal_w: at.reciprocal_w,
        intensity: [DeviceVertex::FULL; 3],
        colour,
        fog: 255,
        u: 0.0,
        v: 0.0,
    };
    [corner(-h, -h), corner(-h, h), corner(h, h), corner(h, -h)]
}

/// **A flake near enough to have a shape** (the owner, 2026-12-23: near the
/// camera they were hard white squares): a soft, slightly uneven round about its
/// point, its middle at full and its rim clear, in four quads of three rim
/// points each. As wide as takes the light of a square of `side` pixels.
fn round(
    at: OnScreen,
    side: f32,
    colour: [u8; 4],
    unit: impl Fn(u32) -> f32,
) -> [[DeviceVertex; 4]; 4] {
    let vertex = |x: f32, y: f32, alpha: u8| DeviceVertex {
        x,
        y,
        depth: at.depth,
        reciprocal_w: at.reciprocal_w,
        intensity: [DeviceVertex::FULL; 3],
        colour: [colour[0], colour[1], colour[2], alpha],
        fog: 255,
        u: 0.0,
        v: 0.0,
    };
    let turn = std::f32::consts::TAU * unit(0);
    let rim: [DeviceVertex; 8] = std::array::from_fn(|k| {
        let reach = side * ROUND_REACH * (0.82 + 0.36 * unit(1 + k as u32));
        let (sin, cos) = (turn + std::f32::consts::FRAC_PI_4 * k as f32).sin_cos();
        vertex(at.x + reach * cos, at.y + reach * sin, 0)
    });
    let middle = vertex(at.x, at.y, colour[3]);
    std::array::from_fn(|q| [middle, rim[2 * q], rim[2 * q + 1], rim[(2 * q + 2) % 8]])
}

/// **How bright a falling thing is under the scene's light**: the ambient
/// and half of each directional light, a drop being lit from every side;
/// a lightning flash lifts the ambient, so the field flashes with the
/// world. With no authored light, the stand-in's.
#[must_use]
pub fn lit_by(light: Option<SceneLight>) -> [f32; 3] {
    let Some(light) = light else {
        return [0.7; 3];
    };
    let mut sum = light.ambient;
    for source in light.lights.iter().filter(|l| !l.point) {
        for (channel, colour) in sum.iter_mut().zip(source.colour) {
            *channel += 0.5 * colour;
        }
    }
    sum.map(|c| c.clamp(0.0, 1.6))
}

/// The colour lit and drawn towards the fog by its distance, and how far.
fn in_fog(
    base: [u8; 3],
    lit: [f32; 3],
    distance: f32,
    fog: Option<(f32, [u8; 3])>,
) -> ([f32; 3], f32) {
    let lit = std::array::from_fn(|k| (f32::from(base[k]) * lit[k]).min(255.0));
    match fog.filter(|(d, _)| *d > 0.0) {
        Some((reach, colour)) => {
            let f = (distance / reach).clamp(0.0, 1.0);
            (
                std::array::from_fn(|k| lit[k] + (f32::from(colour[k]) - lit[k]) * f),
                f,
            )
        }
        None => (lit, 0.0),
    }
}

fn bytes(colour: [f32; 3], alpha: f32) -> [u8; 4] {
    [
        colour[0].round().clamp(0.0, 255.0) as u8,
        colour[1].round().clamp(0.0, 255.0) as u8,
        colour[2].round().clamp(0.0, 255.0) as u8,
        (alpha * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

/// `0` at or below `a`, `1` at or above `b`, smooth between.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(fall: Fall, rate: f32) -> Row {
        let mut row = mercs_texgen::weather::for_scene("wol1scn1").expect("wol1's row");
        row.fall = fall;
        row.fall_rate = rate;
        row
    }

    /// **The field is the table's share of a full one**, and nothing for a
    /// scene where nothing falls.
    #[test]
    fn the_count_is_the_table_s_rate() {
        let wol1 = mercs_texgen::weather::for_scene("wol1scn1").unwrap();
        let rain = Field::of_row(&wol1, None, 1).expect("wol1 rains");
        assert_eq!(rain.kind, Fall::Rain);
        assert_eq!(rain.count, (6_000.0f32 * wol1.fall_rate).round() as usize);
        let sig2 = mercs_texgen::weather::for_scene("sig2scn1").unwrap();
        assert_eq!(Field::of_row(&sig2, None, 1), None);
        assert_eq!(Field::of_row(&row(Fall::Snow, 0.0), None, 1), None);
    }

    /// **Every drop stands in the box about the camera at every time**, and
    /// a drop wrapping out of one face comes back at the other at a fade of
    /// zero, so nothing pops.
    #[test]
    fn every_drop_stays_in_the_box_and_wraps_at_a_fade_of_zero() {
        let field = Field::of_row(&row(Fall::Rain, 1.0), None, 5).unwrap();
        let camera = [123_456.0, 900.0, -98_765.0];
        for step in 0..200 {
            let seconds = 1_000.0 + f64::from(step) * 0.013;
            for i in 0..field.count as u32 {
                let (place, inside) = field.place(i, seconds, camera);
                assert!((place[0] - camera[0]).abs() <= HALF + 1e-6);
                assert!((place[2] - camera[2]).abs() <= HALF + 1e-6);
                let up = place[1] - camera[1] - LIFT;
                assert!(up.abs() <= HALF_Y + 1e-6);
                assert!((0.0..=1.0).contains(&inside));
            }
        }
        // A drop a step from the floor and a step after it wraps: both
        // faded nearly out.
        let i = 3;
        let (a, fa) = field.place(i, 50.0, camera);
        let (b, fb) = field.place(i, 50.0 + 1.0 / 181.0, camera);
        if b[1] > a[1] {
            assert!(fa < 0.05 && fb < 0.05, "{fa} {fb}");
        }
    }

    /// **A drop is anchored in the world**: moving the camera by less than
    /// the box leaves a drop that stays inside it where it was.
    #[test]
    fn a_drop_is_anchored_in_the_world_not_the_eye() {
        let field = Field::of_row(&row(Fall::Snow, 1.0), None, 8).unwrap();
        let seconds = 12.0;
        let camera = [5_000.0, 500.0, 5_000.0];
        let moved = [5_050.0, 500.0, 4_970.0];
        let mut same = 0;
        for i in 0..200u32 {
            let (a, inside) = field.place(i, seconds, camera);
            let (b, _) = field.place(i, seconds, moved);
            if inside > 0.5 {
                same += usize::from((0..3).all(|k| (a[k] - b[k]).abs() < 1e-6));
            }
        }
        assert!(same > 100, "{same}");
    }

    /// The light: the ambient and half the key, lifted by a flash.
    /// **A near flake is a soft round, not a square**: its rim clear, its
    /// middle at the flake's own alpha, no corner standing out, and the light
    /// it takes near the square's; a far one is one small dot.
    #[test]
    fn a_near_flake_is_round_and_soft() {
        let at = OnScreen {
            x: 100.0,
            y: 80.0,
            depth: 0.5,
            reciprocal_w: 1.0,
            w: 1.0,
        };
        for flake in 0..50_u32 {
            let quads = round(at, 20.0, [240, 244, 255, 200], |k| {
                ((flake * 37 + k * 101) % 97) as f32 / 97.0
            });
            let mut held = 0.0;
            for quad in &quads {
                assert_eq!(
                    (quad[0].x, quad[0].y, quad[0].colour[3]),
                    (100.0, 80.0, 200)
                );
                for rim in &quad[1..] {
                    assert_eq!(rim.colour[3], 0, "the rim is clear");
                    let reach = (rim.x - at.x).hypot(rim.y - at.y);
                    assert!((15.0..23.0).contains(&reach), "a rim at {reach}");
                }
                for pair in quad[1..].windows(2) {
                    let (a, b) = (&pair[0], &pair[1]);
                    let area = ((a.x - at.x) * (b.y - at.y) - (b.x - at.x) * (a.y - at.y)).abs();
                    held += 0.5 * area * 200.0 / 3.0;
                }
            }
            let square = 20.0 * 20.0 * 200.0;
            assert!((0.6..1.2).contains(&(held / square)), "{}", held / square);
        }
    }

    #[test]
    fn a_drop_is_lit_by_the_ambient_and_half_the_key() {
        let light = SceneLight {
            ambient: [0.2; 3],
            lights: [
                mercs_render::scene_light::FixedLight {
                    colour: [0.6; 3],
                    vector: Vec3::new(0.0, -1.0, 0.0),
                    point: false,
                },
                mercs_render::scene_light::FixedLight {
                    colour: [0.9; 3],
                    vector: Vec3::new(0.0, 100.0, 0.0),
                    point: true,
                },
            ],
        };
        let lit = lit_by(Some(light));
        assert!((lit[0] - 0.5).abs() < 1e-6);
        assert_eq!(lit_by(None), [0.7; 3]);
    }
}
