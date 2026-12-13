//! **A splintered tree's branches and splinters** (item 10; the owner,
//! 2026-10-25: "there should be branches and wood splinters sent off it all
//! directions, broken off from the tree itself when it's hit").
//!
//! When a missile, an autocannon, a gauss rifle or a PPC splinters a tree
//! (and a machine gun's last hit, with half as many), a burst of pieces
//! flies off from where it was hit: [`CHIPS`] splinters, sticks of bark
//! drawn with the tree's own bark ([`chip_mesh`]), and [`BRANCHES`]
//! branches, the tree's own model at a fifth to a third of its size. Each
//! flies in any direction, leaning up and along the shot, tumbling, falls
//! under gravity to the tree's ground, settles flat over a quarter second,
//! lies [`LIE_SECONDS`] and sinks away over [`SINK_SECONDS`].
//!
//! **Stateless**, as item 9's particles are: a piece is placed by its
//! burst, its number and the clock alone ([`Burst::piece`]), so nothing is
//! stepped and a replay draws the same. Presentation only. **A burst out of
//! the player's sight** for [`UNSEEN_SECONDS`] is culled for good (the
//! owner: "if the debris is outside of the player's field of view for
//! greater than 15 seconds, it can then also be culled").
//!
//! **And the tree leaves a stump** (the owner: "Yes, if we can have it, I'd
//! like to have the stump option as well please"): it is drawn twice from
//! its own mesh, its stump standing below the cut ([`super::breakage::Break::cut`],
//! the height it was hit at) and its top above it, the top pivoting where
//! it broke as it falls, its broken end sliding off the stump to the
//! ground ([`top_rows`]). Splinters stand jagged round the stump's rim and
//! hang from the top's broken end ([`spikes`]).

/// The splinters and branches of a heavy weapon's burst; a machine gun's
/// last hit throws half as many.
pub const CHIPS: u32 = 48;
pub const BRANCHES: u32 = 8;
/// A shredded shrub's twigs and leafy pieces.
pub const SHRUB_CHIPS: u32 = 16;
pub const SHRUB_BRANCHES: u32 = 5;
/// How long a piece lies once down, and how long it takes to sink away.
pub const LIE_SECONDS: f64 = 60.0;
pub const SINK_SECONDS: f64 = 3.0;
/// How much brighter than its bark a splinter is drawn: split wood is
/// pale inside.
pub const SPLIT_WOOD: f32 = 1.8;
/// The fall, world units a second squared (9.8 m/s²).
const GRAVITY: f64 = 980.0;
/// How long a landed piece takes to settle flat.
const SETTLE_SECONDS: f64 = 0.25;
/// How long a burst may go unseen before it is culled.
pub const UNSEEN_SECONDS: f64 = 15.0;
/// The splinters round a stump's rim, and on the top's broken end.
pub const RIM_SPIKES: u32 = 6;
pub const END_SPIKES: u32 = 4;

/// One tree's burst: the tree (its copy), the tick, where it was hit, the
/// tree's foot and height, the way the shot flew along the ground, and
/// whether it was a heavy weapon's (or the machine gun's last hit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burst {
    pub tree: u32,
    pub tick: i32,
    pub hit: [f64; 3],
    pub foot: [f64; 3],
    pub top: f64,
    pub along: [f64; 2],
    pub heavy: bool,
    /// A shrub's: fewer, smaller pieces, its leafy pieces a larger share
    /// of it ([`SHRUB_CHIPS`], [`SHRUB_BRANCHES`]).
    pub small: bool,
    /// The tick the player last saw it, and whether it has gone unseen
    /// too long and is culled ([`UNSEEN_SECONDS`]).
    pub seen: i32,
    pub culled: bool,
}

/// What a piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    /// A splinter: [`chip_mesh`], one unit long, scaled.
    Chip,
    /// A branch: the tree's own model, scaled.
    Branch,
}

/// A piece placed: what it is, and its transform's top three rows
/// `[linear | translation]`, world axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub piece: Piece,
    pub rows: [[f64; 4]; 3],
}

/// A hash of the burst's tree, the piece's number and a channel, to `[0, 1)`.
pub(crate) fn unit(tree: u32, piece: u32, channel: u32) -> f64 {
    let mut h = u64::from(tree).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(piece).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ u64::from(channel).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    #[allow(clippy::cast_precision_loss)]
    let v = (h >> 11) as f64 / (1u64 << 53) as f64;
    v
}

/// A rotation as a unit quaternion `[x, y, z, w]`.
pub(crate) type Quat = [f64; 4];

pub(crate) fn about(axis: [f64; 3], angle: f64) -> Quat {
    let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2])
        .sqrt()
        .max(1e-12);
    let (s, c) = (angle * 0.5).sin_cos();
    [
        axis[0] / length * s,
        axis[1] / length * s,
        axis[2] / length * s,
        c,
    ]
}

pub(crate) fn times(a: Quat, b: Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

pub(crate) fn slerp(a: Quat, b: Quat, t: f64) -> Quat {
    let mut dot = a.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>();
    let b = if dot < 0.0 {
        dot = -dot;
        b.map(|v| -v)
    } else {
        b
    };
    let mixed: Quat = if dot > 0.9995 {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    } else {
        let theta = dot.acos();
        let (wa, wb) = (
            ((1.0 - t) * theta).sin() / theta.sin(),
            (t * theta).sin() / theta.sin(),
        );
        std::array::from_fn(|i| a[i] * wa + b[i] * wb)
    };
    let length = mixed.iter().map(|v| v * v).sum::<f64>().sqrt();
    mixed.map(|v| v / length)
}

/// The rotation's matrix, rows.
pub(crate) fn matrix(q: Quat) -> [[f64; 3]; 3] {
    let [x, y, z, w] = q;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

impl Burst {
    /// **The player's view at `tick`**: seen (`in_view`) now, or culled
    /// for good once unseen for [`UNSEEN_SECONDS`].
    pub fn look(&mut self, in_view: bool, tick: i32) {
        if self.culled {
            return;
        }
        if in_view {
            self.seen = tick;
        } else if f64::from(tick - self.seen) / super::STEPS_PER_SECOND > UNSEEN_SECONDS {
            self.culled = true;
        }
    }

    /// How many pieces it throws, and how many of them are branches.
    #[must_use]
    pub fn pieces(&self) -> (u32, u32) {
        if self.small {
            (SHRUB_CHIPS + SHRUB_BRANCHES, SHRUB_BRANCHES)
        } else if self.heavy {
            (CHIPS + BRANCHES, BRANCHES)
        } else {
            (CHIPS / 2 + BRANCHES / 2, BRANCHES / 2)
        }
    }

    /// Whether the burst is over, `seconds` after it: every piece sunk.
    #[must_use]
    pub fn over(&self, seconds: f64) -> bool {
        seconds > 6.0 + LIE_SECONDS + SINK_SECONDS
    }

    /// **Piece `n` placed `seconds` after the burst**, with `scale` the
    /// tree's (the branches' size is a share of it), or `None` once it has
    /// sunk away. Branches are the first of the burst's pieces.
    #[must_use]
    pub fn piece(&self, n: u32, seconds: f64, scale: f64, height: f64) -> Option<Placed> {
        let r = |channel: u32| unit(self.tree, n, channel);
        let branch = n < self.pieces().1;
        let piece = if branch { Piece::Branch } else { Piece::Chip };
        // Its size: a branch's share of the tree, a splinter's length and
        // thickness, world units (the chip mesh is one unit long).
        let (size, length) = if branch {
            let share = if self.small {
                0.3 + 0.2 * r(1)
            } else {
                0.2 + 0.13 * r(1)
            };
            (scale * share, height * scale * share)
        } else {
            // A shrub's twigs: 15 to 45 cm.
            let length = if self.small {
                15.0 + 30.0 * r(1)
            } else {
                50.0 + 120.0 * r(1)
            };
            (length, length)
        };
        // A splinter's thickness over its length: 4 to 10 cm across a metre.
        let thick = if branch { 1.0 } else { 0.8 + 1.2 * r(2) };
        // Where it starts: a splinter from the hit, a branch from the crown.
        let spin = r(3) * std::f64::consts::TAU;
        let start = if branch {
            let up = self.top * (0.5 + 0.35 * r(4));
            // From the crown's edge, so it is seen leaving it.
            let out = self.top * (0.25 + 0.1 * r(5));
            [
                self.foot[0] + spin.cos() * out,
                self.foot[1] + up,
                self.foot[2] + spin.sin() * out,
            ]
        } else {
            [
                self.hit[0] + spin.cos() * 30.0,
                self.hit[1] + (r(4) - 0.5) * 60.0,
                self.hit[2] + spin.sin() * 30.0,
            ]
        };
        // Its flight: any way along the ground, leaning up and along the
        // shot.
        // A shrub's pieces land within a few metres of it.
        let speed = match (self.small, branch) {
            (true, true) => 200.0 + 300.0 * r(6),
            (true, false) => 300.0 + 500.0 * r(6),
            (false, true) => 600.0 + 700.0 * r(6),
            (false, false) => 1_000.0 + 1_500.0 * r(6),
        };
        let rise = 0.35 + 0.55 * r(7);
        let flat = (1.0 - rise * rise).sqrt();
        let mut velocity = [spin.cos() * flat, rise, spin.sin() * flat].map(|v| v * speed);
        let push = speed * 0.6;
        velocity[0] += self.along[0] * push;
        velocity[2] += self.along[1] * push;
        // Its tumble.
        let axis = [r(8) - 0.5, r(9) - 0.5, r(10) - 0.5];
        let rate = if branch {
            2.0 + 3.0 * r(11)
        } else {
            6.0 + 9.0 * r(11)
        };
        let first = about([r(12) - 0.5, r(13) - 0.5, r(14) - 0.5], r(15) * 6.0);
        // Down where its fall meets the tree's ground, a splinter lying on
        // it, a branch's middle a little over it.
        let ground = self.foot[1]
            + if branch {
                size * height * 0.08
            } else {
                0.05 * length * thick
            };
        let drop = (start[1] - ground).max(0.0);
        let landed =
            (velocity[1] + (velocity[1] * velocity[1] + 2.0 * GRAVITY * drop).sqrt()) / GRAVITY;
        let t = seconds.max(0.0);
        let flying = t.min(landed);
        let mut at: [f64; 3] = std::array::from_fn(|i| start[i] + velocity[i] * flying);
        at[1] -= 0.5 * GRAVITY * flying * flying;
        let tumbling = times(about(axis, rate * flying), first);
        let turn = if t < landed {
            tumbling
        } else {
            // Settled flat: its length along the ground, turned as it came
            // down.
            let flat = times(
                about([0.0, 1.0, 0.0], spin + r(16)),
                about([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2),
            );
            slerp(tumbling, flat, ((t - landed) / SETTLE_SECONDS).min(1.0))
        };
        // Sunk away after lying.
        let sunk = ((t - landed - LIE_SECONDS) / SINK_SECONDS).max(0.0);
        if sunk >= 1.0 {
            return None;
        }
        at[1] -= sunk * length * 0.6;
        let m = matrix(turn);
        // The piece's middle is where it is: a chip's mesh runs one unit up
        // from its origin, a branch's model its height.
        let half_up = if branch {
            height * size * 0.5
        } else {
            0.5 * length
        };
        let stretch = if branch {
            [size; 3]
        } else {
            [length * thick * 0.9, length, length * thick]
        };
        let rows = std::array::from_fn(|i| {
            [
                m[i][0] * stretch[0],
                m[i][1] * stretch[1],
                m[i][2] * stretch[2],
                at[i] - m[i][1] * half_up,
            ]
        });
        Some(Placed { piece, rows })
    }
}

/// **A splintered tree's top**, as its transform's top three rows: its
/// scaled basis `columns` leaned `lean` along `away` about the break, `cut`
/// up its mesh, with the broken end sliding off the stump to the ground
/// as it comes down (a third of the break's height back from the fall, all
/// the way down at [`super::breakage::REST`]). Upright, the copy's own.
#[must_use]
pub fn top_rows(
    columns: [[f64; 3]; 3],
    foot: [f64; 3],
    cut: f64,
    away: [f64; 2],
    lean: f64,
) -> [[f64; 4]; 3] {
    let turned = super::breakage::toppled(columns, away, lean);
    let down = (lean / super::breakage::REST).clamp(0.0, 1.0);
    let rise = columns[1].map(|v| v * cut);
    let height = rise.iter().map(|v| v * v).sum::<f64>().sqrt();
    let away3 = [away[0], 0.0, away[1]];
    let pivot: [f64; 3] =
        std::array::from_fn(|i| foot[i] + rise[i] * (1.0 - down) - away3[i] * height * 0.3 * down);
    std::array::from_fn(|i| {
        [
            turned[0][i],
            turned[1][i],
            turned[2][i],
            pivot[i] - turned[1][i] * cut,
        ]
    })
}

/// The rows `outer` carrying a transform given in its own frame, `inner`.
fn carried(outer: &[[f64; 4]; 3], inner: &[[f64; 4]; 3]) -> [[f64; 4]; 3] {
    std::array::from_fn(|i| {
        let row = |j: usize| (0..3).map(|k| outer[i][k] * inner[k][j]).sum::<f64>();
        [row(0), row(1), row(2), outer[i][3] + row(3)]
    })
}

/// **The jagged ends at a splintered tree's break**: [`RIM_SPIKES`]
/// splinters standing round the stump's rim, leaning out, carried by the
/// stump's rows `stump`, and [`END_SPIKES`] hanging from the top's broken
/// end, carried by `top`; each the chip mesh, placed in the tree's own
/// frame at its break `cut` up a mesh `height` tall, about a trunk of 3%
/// of the height across.
#[must_use]
pub fn spikes(
    stump: &[[f64; 4]; 3],
    top: &[[f64; 4]; 3],
    cut: f64,
    height: f64,
    tree: u32,
) -> Vec<[[f64; 4]; 3]> {
    let trunk = height * 0.03;
    let thick = trunk * 0.35 / 0.05;
    let mut placed = Vec::with_capacity((RIM_SPIKES + END_SPIKES) as usize);
    for n in 0..RIM_SPIKES + END_SPIKES {
        let r = |channel: u32| unit(tree ^ 0x5A5A_0000, n, channel);
        let rim = n < RIM_SPIKES;
        let count = if rim { RIM_SPIKES } else { END_SPIKES };
        #[allow(clippy::cast_precision_loss)]
        let around = std::f64::consts::TAU * (f64::from(n % count) + 0.4 * r(1)) / f64::from(count);
        let tilt = (10.0 + 25.0 * r(2)).to_radians();
        let length = height
            * if rim {
                0.03 + 0.05 * r(3)
            } else {
                0.03 + 0.03 * r(3)
            };
        let (side, up) = (tilt.sin(), if rim { tilt.cos() } else { -tilt.cos() });
        let d = [side * around.cos(), up, side * around.sin()];
        let base = [
            trunk * 0.75 * around.cos(),
            cut + if rim { -0.15 } else { 0.15 } * length,
            trunk * 0.75 * around.sin(),
        ];
        // A frame with its `y` along `d`.
        let x = {
            let c = [d[1], -d[0], 0.0];
            let l = (c[0] * c[0] + c[1] * c[1]).sqrt().max(1e-9);
            [c[0] / l, c[1] / l, 0.0]
        };
        let z = [
            x[1] * d[2] - x[2] * d[1],
            x[2] * d[0] - x[0] * d[2],
            x[0] * d[1] - x[1] * d[0],
        ];
        let inner: [[f64; 4]; 3] =
            std::array::from_fn(|i| [x[i] * thick, d[i] * length, z[i] * thick, base[i]]);
        placed.push(carried(if rim { stump } else { top }, &inner));
    }
    placed
}

/// A mesh's positions, normals, coordinates and indices.
pub type MeshParts = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>);

/// **A splinter's mesh**: a six-sided stick one unit long up `y`, tapering
/// from a radius of 0.05 to a point that leans off its axis, so it reads as
/// torn wood. Flat-shaded sides; coordinates round and along it for the
/// bark's tiling map. Positions, normals, coordinates, indices.
#[must_use]
pub fn chip_mesh() -> MeshParts {
    const SIDES: u32 = 6;
    let (base, tip) = (0.05_f32, [0.02_f32, 1.0, 0.01]);
    let (mut positions, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    #[allow(clippy::cast_precision_loss)]
    for k in 0..SIDES {
        let a0 = std::f32::consts::TAU * k as f32 / SIDES as f32;
        let a1 = std::f32::consts::TAU * (k + 1) as f32 / SIDES as f32;
        let p0 = [base * a0.cos(), 0.0, base * a0.sin()];
        let p1 = [base * a1.cos(), 0.0, base * a1.sin()];
        // The face's normal, `(p1 - p0) × (tip - p0)`, turned outward;
        // its corners wound counter-clockwise seen from outside (the pass
        // culls nothing, so only the normal counts).
        let (e1, e2) = (
            [p1[0] - p0[0], 0.0, p1[2] - p0[2]],
            [tip[0] - p0[0], tip[1], tip[2] - p0[2]],
        );
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let middle = (a0 + a1) * 0.5;
        let outward = n[0] * middle.cos() + n[2] * middle.sin() >= 0.0;
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let n = n.map(|v| (if outward { v } else { -v }) / length);
        let first = positions.len() as u32;
        positions.extend([p0, p1, tip]);
        normals.extend([n, n, n]);
        let u = k as f32 / SIDES as f32;
        uvs.extend([[u, 0.0], [u + 1.0 / SIDES as f32, 0.0], [u, 2.0]]);
        if outward {
            indices.extend([first, first + 1, first + 2]);
        } else {
            indices.extend([first, first + 2, first + 1]);
        }
    }
    (positions, normals, uvs, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn burst() -> Burst {
        Burst {
            tree: 7,
            tick: 0,
            hit: [0.0, 300.0, 0.0],
            foot: [0.0, 0.0, 0.0],
            top: 1_000.0,
            along: [1.0, 0.0],
            heavy: true,
            small: false,
            seen: 0,
            culled: false,
        }
    }

    #[test]
    fn a_burst_unseen_for_fifteen_seconds_is_culled_for_good() {
        let mut b = burst();
        let second = 181;
        b.look(true, 0);
        b.look(false, 14 * second);
        assert!(!b.culled);
        // Seen again: unseen afresh from then.
        b.look(true, 14 * second);
        b.look(false, 28 * second);
        assert!(!b.culled);
        b.look(false, 29 * second + 1);
        assert!(b.culled);
        b.look(true, 30 * second);
        assert!(b.culled, "culled for good");
    }

    #[test]
    fn the_top_falls_from_the_break_and_comes_to_the_ground() {
        let columns = [[2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]];
        let foot = [100.0, 50.0, -20.0];
        let cut = 150.0; // 3 m up a copy at scale 2
        // Upright, the copy's own.
        let upright = top_rows(columns, foot, cut, [1.0, 0.0], 0.0);
        for i in 0..3 {
            assert!((upright[i][3] - foot[i]).abs() < 1e-9);
        }
        // Down: the broken end on the ground, behind the stump; the crown out
        // along the fall.
        let rest = top_rows(columns, foot, cut, [1.0, 0.0], super::super::breakage::REST);
        let at = |p: [f64; 3]| -> [f64; 3] {
            std::array::from_fn(|i| rest[i][3] + (0..3).map(|k| rest[i][k] * p[k]).sum::<f64>())
        };
        let end = at([0.0, cut, 0.0]);
        assert!((end[1] - foot[1]).abs() < 1e-6, "{end:?}");
        assert!(end[0] < foot[0]);
        let crown = at([0.0, 1_000.0, 0.0]);
        assert!(crown[0] > foot[0] + 1_500.0, "{crown:?}");
    }

    #[test]
    fn the_spikes_stand_on_the_stump_and_hang_from_the_top() {
        let whole: [[f64; 4]; 3] = [
            [1.0, 0.0, 0.0, 10.0],
            [0.0, 1.0, 0.0, 20.0],
            [0.0, 0.0, 1.0, 30.0],
        ];
        let placed = spikes(&whole, &whole, 300.0, 1_000.0, 4);
        assert_eq!(placed.len(), (RIM_SPIKES + END_SPIKES) as usize);
        for (n, rows) in placed.iter().enumerate() {
            // Its base near the break, its length up for the rim's and down
            // for the end's.
            assert!((rows[1][3] - 320.0).abs() < 20.0, "{n}: {rows:?}");
            let up = rows[1][1];
            assert!(
                if n < RIM_SPIKES as usize {
                    up > 0.0
                } else {
                    up < 0.0
                },
                "{n}"
            );
        }
    }

    #[test]
    fn the_pieces_fly_every_way_and_come_down_on_the_ground() {
        let b = burst();
        let (count, branches) = b.pieces();
        assert_eq!((count, branches), (CHIPS + BRANCHES, BRANCHES));
        let mut quarters = [0; 4];
        for n in 0..count {
            let start = b.piece(n, 0.0, 1.0, 1_000.0).unwrap();
            let later = b.piece(n, 0.3, 1.0, 1_000.0).unwrap();
            let (dx, dz) = (
                later.rows[0][3] - start.rows[0][3],
                later.rows[2][3] - start.rows[2][3],
            );
            let q = usize::from(dx < 0.0) * 2 + usize::from(dz < 0.0);
            quarters[q] += 1;
            // Down and lying, its middle near the ground.
            let down = b.piece(n, 10.0, 1.0, 1_000.0).unwrap();
            assert!(
                down.rows[1][3] > -60.0 && down.rows[1][3] < 200.0,
                "{n}: {down:?}"
            );
            assert!(down.rows[1][3] - start.rows[1][3] < 1_000.0);
            // And still there before it sinks, gone after.
            assert_eq!(
                b.piece(n, 10.0, 1.0, 1_000.0),
                b.piece(n, 30.0, 1.0, 1_000.0)
            );
            assert!(
                b.piece(n, 6.0 + LIE_SECONDS + SINK_SECONDS + 1.0, 1.0, 1_000.0)
                    .is_none()
            );
        }
        // Every way along the ground, more of them along the shot.
        assert!(quarters.iter().all(|&q| q > 0), "{quarters:?}");
        assert!(
            quarters[0] + quarters[1] > quarters[2] + quarters[3],
            "{quarters:?}"
        );
        assert!(b.over(6.0 + LIE_SECONDS + SINK_SECONDS + 1.0));
    }

    #[test]
    fn a_burst_is_the_same_each_time_and_a_machine_gun_throws_half() {
        let b = burst();
        assert_eq!(b.piece(3, 0.4, 1.0, 1_000.0), b.piece(3, 0.4, 1.0, 1_000.0));
        let light = Burst { heavy: false, ..b };
        assert_eq!(light.pieces(), (CHIPS / 2 + BRANCHES / 2, BRANCHES / 2));
    }

    #[test]
    fn a_splinter_is_a_closed_ring_of_faces_turned_out() {
        let (p, n, uv, i) = chip_mesh();
        assert_eq!(p.len(), 18);
        assert_eq!((n.len(), uv.len(), i.len()), (18, 18, 18));
        for face in i.chunks_exact(3) {
            let [a, b, c] = [face[0], face[1], face[2]].map(|k| p[k as usize]);
            let cross = [
                (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
                (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
            ];
            let middle = [(a[0] + b[0]) * 0.5, (a[2] + b[2]) * 0.5];
            // Counter-clockwise from outside: the winding's normal points
            // away from the axis.
            assert!(
                cross[0] * middle[0] + cross[2] * middle[1] > 0.0,
                "{face:?}"
            );
        }
    }
}
