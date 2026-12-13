//! The Enhanced Mech gait: legs planted by inverse kinematics on the
//! original's own walk cycle. See `docs/PLAN_MECH_IK.md`.
//!
//! **What is here so far is the rig**: each chassis's two legs read from its
//! node tree, which the census test
//! (`tests/integration/corpus_leg_rig.rs`) runs over every walking chassis in
//! the archive. The clock, the step planner and the solve follow in the
//! plan's M1. Nothing here is reachable from the simulation, and Classic
//! never calls it.
//!
//! # The rule
//!
//! A leg is the chain its part names spell, on one side (`L` or `R`):
//!
//! ```text
//! node 1 (the hips) ── [_LHIP] ── LULEG (hip) ── LLLEG (knee) ── [LANKL (ankle)] ── foot
//! ```
//!
//! Every leg joint in the corpus turns about its node's own `X`
//! (`corpus_foot_contact.rs`), so the hinge is the hip node's `X` in model
//! axes, and the leg bends in the plane that axis is normal to.
//!
//! The **foot** is what the shin (or the ankle) carries: one child that the
//! rest of the foot hangs off (`LFOOT`, or a toe the other toe hangs off) on
//! most chassis, or **two toes side by side** on the Catapult's and the
//! Timber Wolf's families, whose end point is then the midpoint of the two
//! toe pivots. The sole is the lowest geometry of everything below the knee.
//!
//! The **knee's side** is read from the pose, never from a table: the knee
//! against the line from the hip to the foot, along the chassis's forward
//! axis in the bend plane. Ahead is a forward knee (a human leg), behind a
//! reverse knee (the Catapult's).

pub mod cycle;
pub mod seed;
pub mod solve;
pub mod walk;

use crate::chassis_model::{ChassisModel, PartNode};
use crate::lod;
use crate::pose::Pose;

/// Which side of the chassis a leg is on, by its part names' first letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    /// The letter the side's part names start with.
    #[must_use]
    pub fn letter(self) -> char {
        match self {
            Side::Left => 'L',
            Side::Right => 'R',
        }
    }
}

/// How a leg's foot hangs off the shin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FootKind {
    /// One part the rest of the foot hangs off (`LFOOT`, or `LFTOE` with
    /// `LRTOE` under it): the shin ends at that part's pivot.
    Single,
    /// Two toes hang off the shin side by side, neither under the other
    /// (the Catapult, the Timber Wolf, the Crab): the shin ends at the
    /// midpoint of their pivots.
    TwinToes,
}

/// One joint of a leg chain.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// The part's name past its detail digit: `LULEG`, `LLLEG`, `LANKL`, ...
    pub name: String,
    /// The node's **authored** key, the one a walk-cycle binding names.
    pub node: i32,
    /// The part this node draws, as an index into
    /// [`ChassisModel::part_names`].
    pub part: usize,
    /// Where the node sits at rest, in the model's own (world) axes.
    pub rest: [f32; 3],
}

/// One leg, read from the node tree.
#[derive(Debug, Clone, PartialEq)]
pub struct LegRig {
    pub side: Side,
    /// A node between the hips and the thigh (`_LHIP` on the Kit Fox), which
    /// the chain carries but the solve leaves to the cycle.
    pub hip_mount: Option<Joint>,
    /// Hip, knee and, where the chassis has one, the ankle: the joints the
    /// solve turns.
    pub joints: Vec<Joint>,
    /// The foot's parts that hang directly off the last joint.
    pub foot: Vec<Joint>,
    pub foot_kind: FootKind,
    /// Every part below the knee, the knee's own excluded: what the sole is
    /// read from.
    pub below_knee: Vec<usize>,
    /// The hinge, the hip node's `X` in model axes, unit length.
    pub hinge: [f32; 3],
}

/// Why a chassis's legs could not be read. A census names each chassis that
/// returns one; nothing falls back silently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RigUnread {
    /// No part of this name on this side.
    Missing { side: Side, part: &'static str },
    /// The named parts are there, but not one under the other.
    Broken { side: Side, detail: String },
    /// The shin carries nothing that reaches the sole.
    NoFoot { side: Side },
}

impl LegRig {
    /// Where the shin ends at rest: the foot's pivot, or the midpoint of two
    /// side-by-side toes'.
    #[must_use]
    pub fn rest_end(&self) -> [f32; 3] {
        mean(self.foot.iter().map(|joint| joint.rest))
    }

    /// The chain's points at rest, hip first and the shin's end last.
    #[must_use]
    pub fn rest_points(&self) -> Vec<[f32; 3]> {
        let mut points: Vec<[f32; 3]> = self.joints.iter().map(|joint| joint.rest).collect();
        points.push(self.rest_end());
        points
    }

    /// The chain's points under `pose`, hip first and the shin's end last.
    #[must_use]
    pub fn posed_points(&self, pose: &Pose) -> Vec<[f32; 3]> {
        let at = |joint: &Joint| posed(pose, joint.part, joint.rest);
        let mut points: Vec<[f32; 3]> = self.joints.iter().map(at).collect();
        points.push(mean(self.foot.iter().map(at)));
        points
    }

    /// **The foot's contact points** at rest: every vertex below the knee
    /// within `band` of the lowest, which is how the remade soles are found
    /// (the lowest share of each foot part's vertices). Every shipped chassis
    /// rests its soles on `y = 0`, so these are the authored footprint.
    #[must_use]
    pub fn sole_points(&self, model: &ChassisModel, band: f32) -> Vec<[f32; 3]> {
        let vertices = || {
            self.below_knee.iter().flat_map(|&part| {
                model.triangles[model.part_nodes[part].triangles.clone()]
                    .iter()
                    .flatten()
                    .map(|vertex| [vertex.x, vertex.y, vertex.z])
            })
        };
        let lowest = vertices().map(|v| v[1]).fold(f32::MAX, f32::min);
        let mut points: Vec<[f32; 3]> = vertices().filter(|v| v[1] <= lowest + band).collect();
        points.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        points.dedup();
        points
    }

    /// The whole chain's length at rest: its reach.
    #[must_use]
    pub fn chain_length(&self) -> f32 {
        self.segment_lengths().iter().sum()
    }

    /// Segment lengths at rest, hip to knee first.
    #[must_use]
    pub fn segment_lengths(&self) -> Vec<f32> {
        self.rest_points()
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]))
            .collect()
    }

    /// **The knee's side** under `pose`: how far the knee stands ahead of the
    /// line from the hip to the shin's end, along the chassis's forward axis
    /// (`+Z`) laid into the bend plane. Positive is a forward knee, negative a
    /// reverse knee. On a three-segment leg this is the knee against the
    /// hip-to-foot line; [`Self::ankle_offset`] is the ankle's.
    #[must_use]
    pub fn knee_offset(&self, pose: &Pose) -> f32 {
        let points = self.posed_points(pose);
        offset_from_line(
            points[0],
            points[1],
            points[points.len() - 1],
            self.forward(),
        )
    }

    /// The ankle's side, as [`Self::knee_offset`] does the knee's, against
    /// the line from the knee to the foot. `None` on a two-segment leg.
    #[must_use]
    pub fn ankle_offset(&self, pose: &Pose) -> Option<f32> {
        if self.joints.len() < 3 {
            return None;
        }
        let points = self.posed_points(pose);
        Some(offset_from_line(
            points[1],
            points[2],
            points[3],
            self.forward(),
        ))
    }

    /// The chassis's forward axis laid into the bend plane, unit length.
    #[must_use]
    pub fn forward(&self) -> [f32; 3] {
        let h = self.hinge;
        let forward = [0.0_f32, 0.0, 1.0];
        let along = dot(forward, h);
        normalize([
            forward[0] - along * h[0],
            forward[1] - along * h[1],
            forward[2] - along * h[2],
        ])
    }
}

/// Which way a knee bends, read from the walk cycle's own poses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KneeSide {
    /// Ahead of the hip-to-foot line: a human leg (the Commando's).
    Forward,
    /// Behind it: a bird's leg (the Catapult's, the Timber Wolf's).
    Reverse,
}

/// The knee's side over a set of poses, with its extremes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KneeReading {
    /// The side of the larger excursion.
    pub side: KneeSide,
    /// The knee's offset ([`LegRig::knee_offset`]) at its least and most.
    pub least: f32,
    pub most: f32,
}

impl KneeReading {
    /// How far the knee goes to the side it does not mostly bend to, as a
    /// share of the chain's length: zero for a knee that never crosses the
    /// hip-to-foot line.
    #[must_use]
    pub fn crossing(&self, chain_length: f32) -> f32 {
        let minor = match self.side {
            KneeSide::Forward => (-self.least).max(0.0),
            KneeSide::Reverse => self.most.max(0.0),
        };
        if chain_length > 0.0 {
            minor / chain_length
        } else {
            0.0
        }
    }
}

/// **The knee's side, from the seed**: the side of the knee's larger
/// excursion from the hip-to-foot line over `poses` (the walk cycle's). The
/// rest pose alone cannot answer it: on most forward-kneed chassis the
/// authored stance is a straight leg with the knee a few units *behind* the
/// line, and the bend only shows once the cycle runs.
#[must_use]
pub fn read_knee_side<'a>(leg: &LegRig, poses: impl IntoIterator<Item = &'a Pose>) -> KneeReading {
    let (mut least, mut most) = (f32::MAX, f32::MIN);
    for pose in poses {
        let offset = leg.knee_offset(pose);
        least = least.min(offset);
        most = most.max(offset);
    }
    if least > most {
        least = 0.0;
        most = 0.0;
    }
    let side = if most >= -least {
        KneeSide::Forward
    } else {
        KneeSide::Reverse
    };
    KneeReading { side, least, most }
}

/// Read both legs, left first.
///
/// # Errors
///
/// [`RigUnread`] names the first thing the rule could not find; the census
/// tables every chassis that returns one.
pub fn read_legs(model: &ChassisModel) -> Result<[LegRig; 2], RigUnread> {
    Ok([read_leg(model, Side::Left)?, read_leg(model, Side::Right)?])
}

fn read_leg(model: &ChassisModel, side: Side) -> Result<LegRig, RigUnread> {
    let base = model.node_namespace_base;
    let joint = |index: usize| -> Joint {
        let node: &PartNode = &model.part_nodes[index];
        Joint {
            name: suffix(&model.part_names[index]),
            node: node.node_key - base,
            part: index,
            rest: model.node_origin(node.node_key).unwrap_or([0.0; 3]),
        }
    };
    let find = |part: &'static str| -> Result<usize, RigUnread> {
        let wanted = format!("{}{}", side.letter(), part);
        model
            .part_names
            .iter()
            .position(|name| suffix(name).eq_ignore_ascii_case(&wanted))
            .filter(|&index| index < model.part_nodes.len())
            .ok_or(RigUnread::Missing { side, part })
    };
    let parent_of = |index: usize| model.part_nodes[index].parent_key;

    let hip = find("ULEG")?;
    let knee = find("LLEG")?;
    let ankle = find("ANKL").ok();
    if parent_of(knee) != Some(model.part_nodes[hip].node_key) {
        return Err(RigUnread::Broken {
            side,
            detail: "the knee does not hang off the hip".to_string(),
        });
    }
    // The hip hangs off the hips (node 1), or off one mount that does.
    let hips = base + 1;
    let hip_mount = match parent_of(hip) {
        Some(parent) if parent == hips => None,
        Some(parent) => {
            let mount = model
                .part_nodes
                .iter()
                .position(|node| node.node_key == parent)
                .filter(|&index| parent_of(index) == Some(hips))
                .ok_or_else(|| RigUnread::Broken {
                    side,
                    detail: format!("the hip hangs off node {} and not the hips", parent - base),
                })?;
            Some(joint(mount))
        }
        None => {
            return Err(RigUnread::Broken {
                side,
                detail: "the hip has no parent".to_string(),
            });
        }
    };

    let mut joints = vec![joint(hip), joint(knee)];
    let mut last = knee;
    if let Some(ankle) = ankle {
        if parent_of(ankle) != Some(model.part_nodes[knee].node_key) {
            return Err(RigUnread::Broken {
                side,
                detail: "the ankle does not hang off the knee".to_string(),
            });
        }
        joints.push(joint(ankle));
        last = ankle;
    }

    // The foot: the parts hanging directly off the last joint that are the
    // foot (a `FOOT` or a toe), not decals or a knee cap.
    let last_key = model.part_nodes[last].node_key;
    let foot: Vec<Joint> = (0..model.part_nodes.len())
        .filter(|&index| parent_of(index) == Some(last_key))
        .filter(|&index| is_foot_name(&suffix(&model.part_names[index]), side))
        .map(joint)
        .collect();
    let foot_kind = match foot.len() {
        0 => return Err(RigUnread::NoFoot { side }),
        1 => FootKind::Single,
        2 => FootKind::TwinToes,
        n => {
            return Err(RigUnread::Broken {
                side,
                detail: format!("{n} foot parts hang off the last joint"),
            });
        }
    };

    let knee_key = model.part_nodes[knee].node_key;
    let below_knee = model
        .parts_moved_by(knee_key)
        .into_iter()
        .filter(|&index| index != knee)
        .collect();

    let hinge = model
        .node_worlds
        .get(&model.part_nodes[hip].node_key)
        .map_or([1.0, 0.0, 0.0], |world| {
            #[allow(clippy::cast_possible_truncation)]
            normalize([
                world.rows[0][0] as f32,
                world.rows[1][0] as f32,
                world.rows[2][0] as f32,
            ])
        });

    Ok(LegRig {
        side,
        hip_mount,
        joints,
        foot,
        foot_kind,
        below_knee,
        hinge,
    })
}

/// Whether a part name is a foot on `side`: `FOOT` or a toe.
fn is_foot_name(name: &str, side: Side) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.starts_with(side.letter()) && (upper.ends_with("FOOT") || upper.ends_with("TOE"))
}

/// A part symbol past its detail digit, or the whole symbol.
fn suffix(symbol: &str) -> String {
    lod::parse(symbol).map_or_else(|| symbol.to_string(), |detail| detail.part)
}

/// Where a point of `part` sits under `pose`.
#[must_use]
pub fn posed(pose: &Pose, part: usize, point: [f32; 3]) -> [f32; 3] {
    let Some(matrix) = pose.transforms.get(part) else {
        return point;
    };
    let moved = matrix.transform_point([
        f64::from(point[0]),
        f64::from(point[1]),
        f64::from(point[2]),
    ]);
    #[allow(clippy::cast_possible_truncation)]
    [moved[0] as f32, moved[1] as f32, moved[2] as f32]
}

/// **The model with its nodes moved to `pivots`** (by rebased node key):
/// what [`crate::pose::compose`] composes on it is exactly what
/// [`crate::pose::compose_about`] composes on `model` about those pivots,
/// and [`ChassisModel::node_origin`] answers the pivots. For the gait of a
/// remade Mech (ADR 0043), whose hinges sit on its own joints: the rig, the
/// seed and the solve then turn about the remade hinges with no change of
/// their own. Keys `pivots` does not name keep their place.
#[must_use]
pub fn pivoted(
    model: &ChassisModel,
    pivots: &std::collections::BTreeMap<i32, [f32; 3]>,
) -> ChassisModel {
    let mut moved = model.clone();
    for (key, at) in pivots {
        if let Some(world) = moved.node_worlds.get_mut(key) {
            for (row, value) in at.iter().enumerate() {
                world.rows[row][3] = f64::from(*value);
            }
        }
        if moved.node_origins.contains_key(key) || moved.node_worlds.contains_key(key) {
            moved.node_origins.insert(*key, *at);
        }
    }
    moved
}

/// `point`'s distance ahead of the line from `a` to `b`, along `forward`.
fn offset_from_line(a: [f32; 3], point: [f32; 3], b: [f32; 3], forward: [f32; 3]) -> f32 {
    let line = sub(b, a);
    let length_squared = dot(line, line);
    let t = if length_squared > 0.0 {
        dot(sub(point, a), line) / length_squared
    } else {
        0.0
    };
    let closest = [a[0] + line[0] * t, a[1] + line[1] * t, a[2] + line[2] * t];
    dot(sub(point, closest), forward)
}

fn mean(points: impl Iterator<Item = [f32; 3]>) -> [f32; 3] {
    let mut sum = [0.0_f32; 3];
    let mut count = 0.0_f32;
    for point in points {
        sum = [sum[0] + point[0], sum[1] + point[1], sum[2] + point[2]];
        count += 1.0;
    }
    if count == 0.0 {
        return sum;
    }
    [sum[0] / count, sum[1] / count, sum[2] / count]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = dot(v, v).sqrt();
    if length > 0.0 {
        [v[0] / length, v[1] / length, v[2] / length]
    } else {
        [0.0, 0.0, 0.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_knee_ahead_of_the_line_is_positive() {
        let forward = [0.0, 0.0, 1.0];
        let hip = [0.0, 100.0, 0.0];
        let foot = [0.0, 0.0, 0.0];
        assert!(offset_from_line(hip, [0.0, 50.0, 20.0], foot, forward) > 19.9);
        assert!(offset_from_line(hip, [0.0, 50.0, -20.0], foot, forward) < -19.9);
    }

    #[test]
    fn the_foot_names_are_feet_and_toes_on_one_side() {
        assert!(is_foot_name("LFOOT", Side::Left));
        assert!(is_foot_name("LFTOE", Side::Left));
        assert!(!is_foot_name("RFTOE", Side::Left));
        assert!(!is_foot_name("LKNEE", Side::Left));
        assert!(!is_foot_name("DECLL", Side::Left));
    }
}
