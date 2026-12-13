//! **The leg solve**: FABRIK in the leg's bend plane, seeded by the pose the
//! cycle gives (Phaethon's `solveLegIK`), so the knee's branch is the seed's
//! and needs no state; a reach clamp both ways; and a check that puts a knee
//! (or an ankle) back on the seed's side should the iteration fold it
//! through.
//!
//! Every leg joint in the corpus turns about its node's own `X`, and the two
//! (or three) hinges of a leg are parallel, so the leg is a planar chain and
//! the solve is two-dimensional: `u` along the body's forward, `v` up, both
//! in the plane the hinge is normal to.

/// A point in the bend plane.
pub type P2 = [f32; 2];

/// FABRIK's iterations: Phaethon's twelve, plus a margin for the
/// three-segment legs.
const ITERATIONS: usize = 16;

/// The share of the chain's length a target may stand at, at most.
pub const REACH_SHARE: f32 = 0.995;

/// The outcome of one solve.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved {
    /// The chain's points, hip first.
    pub points: Vec<P2>,
    /// Whether the target was pulled in (past the reach) or pushed out
    /// (closer than the fold allows).
    pub clamped: bool,
    /// How far the end missed the target after the solve, model units.
    pub miss: f32,
    /// How far the hip would have to come down (along `-v`) for the target
    /// to be in reach: zero when it is, infinite when no drop would do.
    pub short: f32,
    /// How far the hip would have to rise for the target to be no nearer
    /// than the fold allows: zero when it is.
    pub rise: f32,
}

/// How far a hip at the origin must rise for `goal` to be no nearer than
/// `least`.
fn overfold(goal: P2, least: f32) -> f32 {
    if len(goal) >= least || goal[0].abs() >= least {
        0.0
    } else {
        (goal[1] + (least * least - goal[0] * goal[0]).sqrt()).max(0.0)
    }
}

/// How far a hip at the origin must drop for `goal` to be within `reach`.
fn shortfall(goal: P2, reach: f32) -> f32 {
    if len(goal) <= reach {
        0.0
    } else if goal[0].abs() < reach {
        (-goal[1]) - (reach * reach - goal[0] * goal[0]).sqrt()
    } else {
        f32::INFINITY
    }
}

/// **Solve a planar chain** to put its end on `target`.
///
/// `seed` is the chain as the cycle poses it, hip first and the end last;
/// its segment lengths are the chain's. `least` is the nearest the end may
/// come to the hip (the cycle's most folded reach, less a margin). The hip
/// stays where it is.
#[must_use]
pub fn solve(
    seed: &[P2],
    target: P2,
    least: f32,
    ahead: &[Option<f32>],
    stub: Option<f32>,
) -> Solved {
    solve_reaching(seed, target, least, ahead, stub, REACH_SHARE)
}

/// [`solve`], **the chain reaching `share` of its length** at the most
/// instead of [`REACH_SHARE`]: one, a target out of reach leaves the chain
/// straight (a knee that changes sides there, the Panther's, does so
/// without a jump).
#[must_use]
pub fn solve_reaching(
    seed: &[P2],
    target: P2,
    least: f32,
    ahead: &[Option<f32>],
    stub: Option<f32>,
    share: f32,
) -> Solved {
    let n = seed.len();
    let lengths: Vec<f32> = seed.windows(2).map(|w| dist(w[0], w[1])).collect();
    let reach: f32 = lengths.iter().sum();
    let hip = seed[0];
    if let (4, Some(angle)) = (n, stub) {
        // Three segments with the last one's direction given (Phaethon's
        // stub chain): the ankle goes a stub back from the target along it,
        // and the hip and knee reach the ankle exactly.
        let dir = rotate([1.0, 0.0], angle);
        let ankle_goal = sub(target, scale(dir, lengths[2]));
        let to = sub(ankle_goal, hip);
        let d = len(to);
        let most = (lengths[0] + lengths[1]) * share;
        let least2 = (lengths[0] - lengths[1]).abs() + 1.0;
        let clamped = d > most || d < least2;
        let wanted = match ahead.first().copied().flatten() {
            Some(sign) if sign != 0.0 => sign,
            _ => ahead_of_line(seed[0], seed[1], seed[2]),
        };
        let three = two_bone(hip, lengths[0], lengths[1], ankle_goal, wanted);
        let end = add(three[2], scale(dir, lengths[2]));
        let points = vec![three[0], three[1], three[2], end];
        if points.iter().all(|p| p[0].is_finite() && p[1].is_finite()) {
            return Solved {
                miss: dist(end, target),
                points,
                clamped,
                short: shortfall(sub(ankle_goal, hip), most),
                rise: overfold(sub(ankle_goal, hip), least2.max(least - lengths[2])),
            };
        }
    }
    let mut goal = target;
    let mut clamped = false;
    let to = sub(goal, hip);
    let d = len(to);
    let most = reach * share;
    if d > most && d > 0.0 {
        goal = add(hip, scale(to, most / d));
        clamped = true;
    } else if d < least {
        // Too close to fold to: push it out along the hip-to-target line, or
        // straight down the seed's own line when the target sits on the hip.
        let dir = if d > 1e-3 {
            scale(to, 1.0 / d)
        } else {
            let line = sub(seed[n - 1], hip);
            let l = len(line).max(1e-3);
            scale(line, 1.0 / l)
        };
        goal = add(hip, scale(dir, least));
        clamped = true;
    }

    if n == 3 {
        // Two segments: the exact solution, the knee on its side.
        let wanted = match ahead.first().copied().flatten() {
            Some(sign) if sign != 0.0 => sign,
            _ => ahead_of_line(seed[0], seed[1], seed[2]),
        };
        let points = two_bone(hip, lengths[0], lengths[1], goal, wanted);
        if points.iter().all(|p| p[0].is_finite() && p[1].is_finite()) {
            return Solved {
                miss: dist(points[2], target),
                points,
                clamped,
                short: shortfall(sub(target, hip), most),
                rise: overfold(sub(target, hip), least),
            };
        }
    }

    let mut points = seed.to_vec();
    for _ in 0..ITERATIONS {
        // Backward: the end to the goal, walking to the hip.
        points[n - 1] = goal;
        for i in (0..n - 1).rev() {
            let dir = unit_or(sub(points[i], points[i + 1]), sub(seed[i], seed[i + 1]));
            points[i] = add(points[i + 1], scale(dir, lengths[i]));
        }
        // Forward: the hip back in place, walking to the end.
        points[0] = hip;
        for i in 1..n {
            let dir = unit_or(sub(points[i], points[i - 1]), sub(seed[i], seed[i - 1]));
            points[i] = add(points[i - 1], scale(dir, lengths[i - 1]));
        }
        if dist(points[n - 1], goal) < 0.01 {
            break;
        }
    }

    // A joint the iteration folded through to the other side of its
    // neighbours' line goes back: to the side `ahead` names for it (`+1`
    // ahead along `u`, `-1` behind: the chassis's knee), or else to the
    // seed's side. The branch is never the solve's.
    for joint in 1..n - 1 {
        let now = ahead_of_line(points[joint - 1], points[joint], points[joint + 1]);
        let wanted = match ahead.get(joint - 1).copied().flatten() {
            Some(sign) => sign,
            None => ahead_of_line(seed[joint - 1], seed[joint], seed[joint + 1]),
        };
        if wanted != 0.0 && now * wanted.signum() < -0.5 {
            points[joint] = reflect(points[joint], points[joint - 1], points[joint + 1]);
        }
    }

    let miss = dist(points[n - 1], target);
    if points
        .iter()
        .any(|p| !p[0].is_finite() || !p[1].is_finite())
    {
        return Solved {
            points: seed.to_vec(),
            clamped: true,
            miss: dist(seed[n - 1], target),
            short: 0.0,
            rise: 0.0,
        };
    }
    Solved {
        points,
        clamped,
        miss,
        short: shortfall(sub(target, hip), most),
        rise: overfold(sub(target, hip), least),
    }
}

/// **How far `target` may move along `dir`** before [`solve`] would find it
/// nearer the hip than the fold allows, the fold widened by `margin` (a
/// share, 1.05 for 5%): zero when it is already there, infinite when the
/// line passes the fold by. The fold is the one `solve` clamps at: `least`,
/// or for a stub chain the knee's own fold, measured at the ankle a stub
/// back from the target (ADR 0181: a swing raised toward the hip as far as
/// this, no further, is never clamped by the raise).
pub fn fold_room(
    seed: &[P2],
    target: P2,
    least: f32,
    stub: Option<f32>,
    dir: P2,
    margin: f32,
) -> f32 {
    let hip = seed[0];
    let (end, fold) = match (seed.len(), stub) {
        (4, Some(angle)) => {
            let lengths: Vec<f32> = seed.windows(2).map(|w| dist(w[0], w[1])).collect();
            let ankle = sub(target, scale(rotate([1.0, 0.0], angle), lengths[2]));
            (ankle, (lengths[0] - lengths[1]).abs() + 1.0)
        }
        _ => (target, least),
    };
    let p = sub(end, hip);
    let fold = fold * margin;
    let a = dir[0] * dir[0] + dir[1] * dir[1];
    let b = 2.0 * (p[0] * dir[0] + p[1] * dir[1]);
    let c = p[0] * p[0] + p[1] * p[1] - fold * fold;
    if c <= 0.0 {
        return 0.0;
    }
    let disc = b * b - 4.0 * a * c;
    if a < 1e-9 || b >= 0.0 || disc < 0.0 {
        return f32::INFINITY;
    }
    (-b - disc.sqrt()) / (2.0 * a)
}

/// The two-segment chain from `hip` to `goal` (within reach), its knee on
/// the side `wanted` names (ahead along `u` when positive).
fn two_bone(hip: P2, a: f32, b: f32, goal: P2, wanted: f32) -> Vec<P2> {
    let to = sub(goal, hip);
    let d = len(to).clamp((a - b).abs() + 1e-3, a + b - 1e-3);
    let dir = if len(to) > 1e-6 {
        scale(to, 1.0 / len(to))
    } else {
        [0.0, -1.0]
    };
    let cos = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
    let turn = cos.acos();
    let end = add(hip, scale(dir, d));
    let one = add(hip, scale(rotate(dir, turn), a));
    let other = add(hip, scale(rotate(dir, -turn), a));
    let knee = if ahead_of_line(hip, one, end) * wanted >= ahead_of_line(hip, other, end) * wanted {
        one
    } else {
        other
    };
    vec![hip, knee, end]
}

/// Which side of the line `a`-`c` the point `b` is on: the sign of the turn.
#[cfg(test)]
fn side(a: P2, b: P2, c: P2) -> f32 {
    let ab = sub(b, a);
    let ac = sub(c, a);
    ac[0] * ab[1] - ac[1] * ab[0]
}

/// How far `b` stands ahead (along `u`) of the line from `a` to `c`.
#[must_use]
pub fn ahead_of_line(a: P2, b: P2, c: P2) -> f32 {
    let line = sub(c, a);
    let l2 = line[0] * line[0] + line[1] * line[1];
    let t = if l2 > 0.0 {
        ((b[0] - a[0]) * line[0] + (b[1] - a[1]) * line[1]) / l2
    } else {
        0.0
    };
    b[0] - (a[0] + line[0] * t)
}

/// `p` mirrored across the line through `a` and `b`.
fn reflect(p: P2, a: P2, b: P2) -> P2 {
    let line = sub(b, a);
    let l2 = line[0] * line[0] + line[1] * line[1];
    if l2 <= 0.0 {
        return p;
    }
    let ap = sub(p, a);
    let t = (ap[0] * line[0] + ap[1] * line[1]) / l2;
    let foot = add(a, scale(line, t));
    sub(scale(foot, 2.0), p)
}

/// The angle of `v` from `u`'s axis, radians.
#[must_use]
pub fn angle(v: P2) -> f32 {
    v[1].atan2(v[0])
}

#[must_use]
pub fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

#[must_use]
pub fn add(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}

#[must_use]
pub fn scale(a: P2, k: f32) -> P2 {
    [a[0] * k, a[1] * k]
}

#[must_use]
pub fn len(a: P2) -> f32 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}

#[must_use]
pub fn dist(a: P2, b: P2) -> f32 {
    len(sub(a, b))
}

/// `v` to unit length, or `fallback`'s direction when `v` has none (a
/// three.js normalise turns a zero vector into zero, which is how Phaethon
/// once wrote a NaN pose).
fn unit_or(v: P2, fallback: P2) -> P2 {
    let l = len(v);
    if l > 1e-6 {
        return scale(v, 1.0 / l);
    }
    let l = len(fallback);
    if l > 1e-6 {
        scale(fallback, 1.0 / l)
    } else {
        [0.0, -1.0]
    }
}

/// `p` turned by `radians` about the origin.
#[must_use]
pub fn rotate(p: P2, radians: f32) -> P2 {
    let (s, c) = radians.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A forward knee: hip at the top, knee ahead, foot below.
    fn leg() -> Vec<P2> {
        vec![[0.0, 100.0], [10.0, 50.0], [0.0, 0.0]]
    }

    #[test]
    fn a_reachable_target_is_reached_and_the_lengths_kept() {
        let seed = leg();
        let solved = solve(&seed, [30.0, 20.0], 10.0, &[], None);
        assert!(solved.miss < 0.05, "{solved:?}");
        assert!(!solved.clamped);
        for i in 0..2 {
            let a = dist(seed[i], seed[i + 1]);
            let b = dist(solved.points[i], solved.points[i + 1]);
            assert!((a - b).abs() < 0.01);
        }
    }

    #[test]
    fn the_knee_stays_on_the_seeds_side() {
        // A forward knee stays forward and a reverse one stays back, for a
        // target that pulls the leg both ways.
        for target in [[40.0, 20.0], [-40.0, 20.0], [0.0, 40.0]] {
            let forward = solve(&leg(), target, 10.0, &[Some(1.0)], None);
            assert!(
                side([0.0, 100.0], forward.points[1], forward.points[2])
                    * side([0.0, 100.0], [10.0, 50.0], [0.0, 0.0])
                    > 0.0
            );
            let reverse_seed = vec![[0.0, 100.0], [-10.0, 50.0], [0.0, 0.0]];
            let reverse = solve(&reverse_seed, target, 10.0, &[Some(-1.0)], None);
            assert!(reverse.points[1][0] < reverse.points[0][0].max(reverse.points[2][0]) + 1.0);
            assert!(
                side([0.0, 100.0], reverse.points[1], reverse.points[2])
                    * side([0.0, 100.0], [-10.0, 50.0], [0.0, 0.0])
                    > 0.0
            );
        }
    }

    #[test]
    fn a_target_past_the_reach_is_pulled_in() {
        let solved = solve(&leg(), [0.0, -200.0], 10.0, &[], None);
        assert!(solved.clamped);
        let reach = dist(solved.points[0], solved.points[2]);
        let full = dist([0.0, 100.0], [10.0, 50.0]) * 2.0;
        assert!(reach <= full * REACH_SHARE + 0.01 && reach > full * 0.98);
    }

    #[test]
    fn a_target_on_the_hip_never_writes_a_nan() {
        let solved = solve(&leg(), [0.0, 100.0], 30.0, &[], None);
        assert!(
            solved
                .points
                .iter()
                .all(|p| p[0].is_finite() && p[1].is_finite())
        );
        assert!(solved.clamped);
    }

    #[test]
    fn a_three_segment_leg_keeps_both_bends() {
        // Hip, reverse knee, forward-bent ankle, toe.
        let seed = vec![[0.0, 150.0], [-20.0, 100.0], [10.0, 50.0], [0.0, 0.0]];
        let solved = solve(&seed, [25.0, 15.0], 20.0, &[], None);
        assert!(solved.miss < 0.5, "{solved:?}");
        for joint in 1..3 {
            let a = side(seed[joint - 1], seed[joint], seed[joint + 1]);
            let b = side(
                solved.points[joint - 1],
                solved.points[joint],
                solved.points[joint + 1],
            );
            assert!(a * b > 0.0, "joint {joint} flipped: {solved:?}");
        }
    }
}
