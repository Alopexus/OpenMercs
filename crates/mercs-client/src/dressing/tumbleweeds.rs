//! **Tumbleweeds** (item 11, ADR 0201; the owner, 2026-11-13: "Perhaps
//! occasional tumbleweeds for desert biomes as well"): a few balls of twigs
//! rolling downwind over the ground, driven by the map's wind and the same
//! gusts the grass swings in ([`super::gust`]). Client-only and cosmetic, as
//! the whole dressing is: nothing the simulation reads, nothing a Mech
//! touches.
//!
//! Each runs a **lane**: [`LANE`] metres straight downwind through a place
//! near a spawn, its ground's height read once when the dressing is made
//! (every [`STEP`] metres, from the surface the props stand on), so the
//! frame only reads the lane back. It rolls on at a speed the gust at its
//! place sets, turning about the axis square to the wind as far as it has
//! rolled over its radius, hopping a little; at the lane's end it fades out
//! and comes in again at its start. A frame's views (both eyes, a shadow
//! cascade) see one place: it moves only when the presentation's time does.
//! `MERCS_DRESSING_TUMBLEWEEDS=off` leaves them out, `=<n>` rolls `n`.

use super::{PropDraw, gust};
use crate::hardware::instanced::about_eye;
use mercs_render::device::{KEEP_ALL, ResidentInstance};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The lever: `off`, or how many roll.
pub const LEVER: &str = "MERCS_DRESSING_TUMBLEWEEDS";

/// **How many roll on a desert map**: a few, not a swarm.
pub const COUNT: usize = 6;

/// A lane's length, metres, and its ground's sampling.
pub const LANE: f64 = 480.0;
pub const STEP: f64 = 2.0;

/// The speed a tumbleweed rolls at under the mean gust, metres a second:
/// from about a third of it between gusts to twice it under a crest.
pub const SPEED: f64 = 3.2;

/// How far from a spawn the lanes' middles lie, metres at most.
const AROUND: f64 = 220.0;

/// The share of a lane faded in at its start and out at its end.
const FADE: f64 = 0.06;

/// How far it is drawn, and its levels' distances, metres.
const REACH: f64 = 320.0;
const LEVELS: [f64; 2] = [40.0, 120.0];

fn mix(z: u64) -> u64 {
    super::mix(z)
}

fn unit(h: u64) -> f64 {
    super::unit(h)
}

/// How many the lever asks for.
#[must_use]
pub fn count_of(lever: Option<&str>) -> usize {
    match lever.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("off") => 0,
        Some(v) => v.parse::<usize>().map_or(COUNT, |n| n.min(64)),
        None => COUNT,
    }
}

/// One tumbleweed's lane.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Lane {
    /// Its start, world units, and the wind's unit direction.
    start: [f64; 2],
    dir: [f64; 2],
    /// The ground's height every [`STEP`] metres along it, world units.
    heights: Vec<f64>,
    /// The library prop it is, its scale and its ball's radius at that
    /// scale (world units) and the centre's height over the prop's foot in
    /// the prop's own units.
    prop: usize,
    scale: f64,
    radius: f64,
    centre: f64,
    /// A turn about the vertical, radians, for variety.
    spin: f64,
}

/// The presentation's last seconds, and per lane: metres along it and the
/// turn rolled, radians.
type Rolled = (Option<f64>, Vec<(f64, f64)>);

/// **The map's tumbleweeds**: their lanes and where each has got to.
#[derive(Debug)]
pub(super) struct Tumbleweeds {
    lanes: Vec<Lane>,
    rolled: Mutex<Rolled>,
}

impl Tumbleweeds {
    /// **The lanes**: `count` of them, each through a place within
    /// [`AROUND`] of one of the `spawns` (world units; the origin if none),
    /// running downwind along `wind`, each its prop one of the library's
    /// `tumbleweed_<variant>`s. `ground` is the props' surface at a place.
    /// None where the library has no tumbleweed or there is no wind.
    pub(super) fn lay(
        props: &[PropDraw],
        by_name: &std::collections::HashMap<&str, usize>,
        spawns: &[[f64; 2]],
        wind: [f32; 2],
        seed: u64,
        count: usize,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> Option<Tumbleweeds> {
        let variants: Vec<usize> = (0..3)
            .filter_map(|v| by_name.get(format!("tumbleweed_{v}").as_str()).copied())
            .collect();
        if variants.is_empty() || count == 0 || wind == [0.0; 2] {
            return None;
        }
        let dir = [f64::from(wind[0]), f64::from(wind[1])];
        let length = dir[0].hypot(dir[1]);
        let dir = [dir[0] / length, dir[1] / length];
        let origin = [[0.0, 0.0]];
        let spawns = if spawns.is_empty() {
            &origin[..]
        } else {
            spawns
        };
        let samples = (LANE / STEP).round() as usize;
        let lanes = (0..count)
            .map(|k| {
                let h = mix(seed ^ mix(0x7475_6d62_6c65 ^ k as u64));
                let at = spawns[k % spawns.len()];
                let (r, a) = (
                    AROUND * unit(h).sqrt(),
                    unit(mix(h)) * std::f64::consts::TAU,
                );
                let middle = [at[0] + r * 100.0 * a.cos(), at[1] + r * 100.0 * a.sin()];
                let start = [
                    middle[0] - dir[0] * LANE * 50.0,
                    middle[1] - dir[1] * LANE * 50.0,
                ];
                let heights = (0..=samples)
                    .map(|i| {
                        let s = i as f64 * STEP * 100.0;
                        ground(start[0] + dir[0] * s, start[1] + dir[1] * s)
                    })
                    .collect();
                let prop = variants[k % variants.len()];
                let scale = 0.85 + 0.3 * unit(mix(h ^ 2));
                // The ball's top is its library height; its centre nine
                // tenths of a radius over its foot (`pieces::tumbleweed`).
                let top = props[prop].height;
                let centre = top * 0.9 / 1.9;
                Lane {
                    start,
                    dir,
                    heights,
                    prop,
                    scale,
                    radius: centre / 0.9 * scale,
                    centre,
                    spin: unit(mix(h ^ 3)) * std::f64::consts::TAU,
                }
            })
            .collect::<Vec<_>>();
        let rolled = lanes
            .iter()
            .enumerate()
            .map(|(k, _)| (unit(mix(seed ^ k as u64 ^ 0x5eed)) * LANE, 0.0))
            .collect();
        Some(Tumbleweeds {
            lanes,
            rolled: Mutex::new((None, rolled)),
        })
    }

    /// How many roll.
    pub(super) fn len(&self) -> usize {
        self.lanes.len()
    }

    /// The ground's height `metres` along `lane`.
    fn height(lane: &Lane, metres: f64) -> f64 {
        let f = (metres / STEP).clamp(0.0, (lane.heights.len() - 1) as f64);
        let i = (f.floor() as usize).min(lane.heights.len() - 2);
        let t = f - i as f64;
        lane.heights[i] + (lane.heights[i + 1] - lane.heights[i]) * t
    }

    /// Roll each on to `seconds` (once a frame, whichever view asks first).
    fn roll(&self, seconds: f64, wind: [f32; 2]) {
        let Ok(mut rolled) = self.rolled.lock() else {
            return;
        };
        let (last, places) = &mut *rolled;
        // A second view of the frame sees one place; a time well back (a
        // replay started again) starts from where they are.
        if last.is_some_and(|l| seconds <= l) {
            if last.is_some_and(|l| seconds < l - 1.0) {
                *last = Some(seconds);
            }
            return;
        }
        let dt = last.map_or(0.0, |l| (seconds - l).min(0.25));
        *last = Some(seconds);
        for (lane, (along, turn)) in self.lanes.iter().zip(places.iter_mut()) {
            let x = lane.start[0] + lane.dir[0] * *along * 100.0;
            let z = lane.start[1] + lane.dir[1] * *along * 100.0;
            let g = f64::from(gust(x, z, wind, seconds));
            let speed = SPEED * (0.2 + 0.78 * g);
            let ds = speed * dt;
            *along = (*along + ds).rem_euclid(LANE);
            *turn += ds * 100.0 / lane.radius;
        }
    }

    /// **This view's tumbleweeds**: rolled on to `seconds`, each drawn
    /// within [`REACH`] of `camera_eye` and inside `planes` (about
    /// `view_eye`) as its library prop at the level its distance gives,
    /// added to `layer`'s copies.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &self,
        seconds: f64,
        wind: [f32; 2],
        (view_eye, camera_eye): ([f64; 3], [f64; 3]),
        planes: &[[f64; 4]; 4],
        props: &[PropDraw],
        layer: &mut BTreeMap<u32, Vec<ResidentInstance>>,
    ) -> u64 {
        self.roll(seconds, wind);
        let Ok(rolled) = self.rolled.lock() else {
            return 0;
        };
        let mut triangles = 0;
        for (lane, &(along, turn)) in self.lanes.iter().zip(&rolled.1) {
            let x = lane.start[0] + lane.dir[0] * along * 100.0;
            let z = lane.start[1] + lane.dir[1] * along * 100.0;
            let hop = 0.18 * (std::f64::consts::PI * along / 3.5).sin().abs() * 100.0;
            let y = Self::height(lane, along) + hop;
            let d = (x - camera_eye[0])
                .hypot(z - camera_eye[2])
                .hypot(y - camera_eye[1])
                / 100.0;
            if d > REACH {
                continue;
            }
            let r = lane.radius * 2.0;
            let low = [x - r - view_eye[0], y - view_eye[1], z - r - view_eye[2]];
            let high = [
                x + r - view_eye[0],
                y + r * 1.2 - view_eye[1],
                z + r - view_eye[2],
            ];
            if super::outside(planes, low, high) {
                continue;
            }
            let level = LEVELS.iter().filter(|&&l| d > l * lane.scale).count();
            let fade = ((along / LANE).min(1.0 - along / LANE) / FADE).clamp(0.0, 1.0);
            // Spun about the vertical, then rolled about the axis square to
            // the wind (up × downwind), about the ball's centre.
            let (ss, sc) = lane.spin.sin_cos();
            let spin = [[sc, 0.0, ss], [0.0, 1.0, 0.0], [-ss, 0.0, sc]];
            let axis = [lane.dir[1], 0.0, -lane.dir[0]];
            let roll = rotation(axis, turn);
            let m = multiply(roll, spin);
            let s = lane.scale;
            let centre = [x, y + lane.centre * s, z];
            let rows: [[f64; 4]; 3] = std::array::from_fn(|i| {
                let local = m[i][1] * lane.centre * s;
                [m[i][0] * s, m[i][1] * s, m[i][2] * s, centre[i] - local]
            });
            #[allow(clippy::cast_possible_truncation)]
            let instance = ResidentInstance {
                rows: about_eye(rows, view_eye),
                colour: [1.0, 1.0, 1.0, fade as f32],
                sway: [0.0, 0.0],
                lod_right: [1.0, 0.0],
                morph: 0.0,
                keep: KEEP_ALL,
                glow: 0.0,
            };
            let prop = &props[lane.prop];
            for &mesh in &prop.levels[level] {
                layer.entry(mesh).or_default().push(instance);
            }
            triangles += prop.triangles[level];
        }
        triangles
    }

    /// Where each is now, world units, for a test or a census.
    #[cfg(test)]
    pub(super) fn places(&self) -> Vec<[f64; 2]> {
        let rolled = self.rolled.lock().unwrap();
        self.lanes
            .iter()
            .zip(&rolled.1)
            .map(|(lane, &(along, _))| {
                [
                    lane.start[0] + lane.dir[0] * along * 100.0,
                    lane.start[1] + lane.dir[1] * along * 100.0,
                ]
            })
            .collect()
    }
}

/// A turn of `angle` radians about the unit `axis` (Rodrigues), as rows.
fn rotation(axis: [f64; 3], angle: f64) -> [[f64; 3]; 3] {
    let (s, c) = angle.sin_cos();
    let [x, y, z] = axis;
    let t = 1.0 - c;
    [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
    ]
}

fn multiply(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weed() -> PropDraw {
        PropDraw {
            name: "tumbleweed_0".into(),
            layer: 3,
            levels: [vec![0], vec![1], vec![2], Vec::new()],
            triangles: [12, 6, 4, 0],
            height: 95.0,
        }
    }

    fn laid(count: usize) -> Option<Tumbleweeds> {
        let props = vec![weed()];
        let by_name = [("tumbleweed_0", 0usize)].into_iter().collect();
        Tumbleweeds::lay(
            &props,
            &by_name,
            &[[0.0, 0.0]],
            [1.0, 0.0],
            9,
            count,
            &|x, _| x * 0.1,
        )
    }

    #[test]
    fn the_lever_asks_for_a_few_or_none() {
        assert_eq!(count_of(None), COUNT);
        assert_eq!(count_of(Some("off")), 0);
        assert_eq!(count_of(Some("3")), 3);
        assert_eq!(count_of(Some("nonsense")), COUNT);
        assert!(laid(0).is_none());
    }

    /// They roll downwind, by as much as the gusts say, turning as far as
    /// they roll over their radius, and stay on their lane.
    #[test]
    fn a_tumbleweed_rolls_downwind_over_its_lane() {
        let weeds = laid(4).expect("laid");
        weeds.roll(10.0, [1.0, 0.0]);
        let before = weeds.places();
        let turned = weeds.rolled.lock().unwrap().1.clone();
        weeds.roll(10.2, [1.0, 0.0]);
        let after = weeds.places();
        let now = weeds.rolled.lock().unwrap().1.clone();
        for k in 0..before.len() {
            let moved = (after[k][0] - before[k][0]) / 100.0;
            // Downwind (+x) unless it wrapped to its start, by 0.2 s of at
            // most twice the speed and at least a fifth of it.
            if moved > -LANE * 0.5 {
                assert!(
                    moved > 0.2 * SPEED * 0.2 * 0.9 && moved < 0.2 * SPEED * 2.0,
                    "{moved}"
                );
                assert!((after[k][1] - before[k][1]).abs() < 1e-6);
                let rolled = (now[k].1 - turned[k].1) * weeds.lanes[k].radius / 100.0;
                assert!((rolled - moved).abs() < 1e-6, "{rolled} {moved}");
            }
        }
        // The same time again moves nothing: a second view sees one place.
        weeds.roll(10.2, [1.0, 0.0]);
        assert_eq!(weeds.places(), after);
    }

    #[test]
    fn a_roll_is_a_rotation() {
        let r = rotation([0.0, 0.0, -1.0], 0.7);
        let m = multiply(r, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        // Rolling toward +x turns the top toward +x.
        let top = [m[0][1], m[1][1], m[2][1]];
        assert!(top[0] > 0.6 && top[1] > 0.7);
        for row in &m {
            let n: f64 = row.iter().map(|v| v * v).sum();
            assert!((n - 1.0).abs() < 1e-9);
        }
    }
}
