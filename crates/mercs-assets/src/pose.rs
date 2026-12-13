//! Turning evaluated channel values into a per-part transform.
//!
//! [`mercs_sim::animation`] decides *how much* each track moves and
//! [`crate::chassis_model`] knows *which geometry* each node owns. This module
//! is the join: it composes a chassis's animated channels into one model-space
//! matrix per part, which a renderer applies before the actor's own placement.
//!
//! # Why a conjugation and not a re-composition
//!
//! The original poses a Mech by writing the animation into a node's **local**
//! transform and re-running `parent_world x local` down the subtree, because it
//! keeps live matrices per node. This project bakes its vertices into model
//! space at load, so re-composing would mean undoing the bake.
//!
//! The equivalent, and it is exactly equivalent, is to conjugate. A vertex is
//! already in model space; a node's world matrix `W` maps that node's own frame
//! into model space; so a rotation `R` authored in the node's frame acts on
//! model-space geometry as
//!
//! ```text
//! v' = W * R * W_inverse * v
//! ```
//!
//! and an ancestor's transform composes on the **left**, because it moves the
//! frame its descendants were already placed in.
//!
//! See `docs/reverse-engineering/node-transform-readers.md` and
//! `docs/behavior/animation.md`.

use std::collections::BTreeMap;

use mercs_formats::anim::{Axis, ChannelKind};
use mercs_formats::bwd_scene::Matrix4;

use crate::chassis_model::{ChassisModel, MAX_ATTACHMENT_DEPTH};

/// One evaluated channel: how far a node has moved on one axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Channel {
    /// The **authored** node key, as a `TSK\0` binding writes it.
    pub node_key: i32,
    /// What the channel drives.
    pub kind: ChannelKind,
    /// The accumulated value — degrees for a rotation, model units otherwise.
    ///
    /// This is the running sum the evaluator maintains, not one tick's delta.
    pub value: f32,
}

/// A composed pose: one model-space matrix per part.
///
/// Parallel to [`ChassisModel::part_nodes`], so a caller walks the two together
/// and applies `transforms[i]` to the triangles in `part_nodes[i].triangles`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub transforms: Vec<Matrix4>,
}

impl Pose {
    /// A pose that moves nothing, sized for `model`.
    #[must_use]
    pub fn rest(model: &ChassisModel) -> Self {
        Self {
            transforms: vec![Matrix4::IDENTITY; model.part_nodes.len()],
        }
    }

    /// A part's pose applied as a **turn about `pivot`**, with its
    /// translation dropped.
    ///
    /// **For geometry a camera follows in position but not in
    /// orientation**, which is the three-dimensional cockpit. The original's
    /// cockpit view sits at the aim node's own origin (`0x100235E1`), so the
    /// camera carries every translation the node takes — the walk cycle's
    /// included — but it fills its rotation from the *actor's* angles rather
    /// than the node's, and takes only half the node's roll
    /// (`[0x10087264]` is `2.0`). So what the pilot sees move is the
    /// cockpit's **turn** and never its position, which is what this
    /// reproduces: the pivot is the eye, and it does not move.
    ///
    /// `M x + t` restricted to `M` needs no access to the matrix itself:
    /// `M(p − pivot)` is `T(p − pivot) − T(0)`. A caller outside this crate
    /// cannot inspect a `Matrix4` — ADR 0006 — which is why this lives here.
    ///
    /// A part this pose does not hold is returned unmoved.
    #[must_use]
    pub fn turn_about(&self, part: usize, pivot: [f32; 3], point: [f32; 3]) -> [f32; 3] {
        let Some(matrix) = self.transforms.get(part) else {
            return point;
        };
        let about = [
            f64::from(point[0] - pivot[0]),
            f64::from(point[1] - pivot[1]),
            f64::from(point[2] - pivot[2]),
        ];
        let turned = matrix.transform_point(about);
        let origin = matrix.transform_point([0.0, 0.0, 0.0]);
        #[allow(clippy::cast_possible_truncation)]
        [
            pivot[0] + (turned[0] - origin[0]) as f32,
            pivot[1] + (turned[1] - origin[1]) as f32,
            pivot[2] + (turned[2] - origin[2]) as f32,
        ]
    }

    /// How many parts this pose actually moves.
    ///
    /// Exposed because a caller outside this crate cannot inspect a
    /// [`Matrix4`] — `mercs-client` sees `mercs-assets` and not
    /// `mercs-formats`, by ADR 0006 — and "the legs are moving" is otherwise
    /// invisible from there.
    #[must_use]
    pub fn moved_parts(&self) -> usize {
        self.transforms
            .iter()
            .filter(|matrix| matrix.rows != Matrix4::IDENTITY.rows)
            .count()
    }

    /// Whether every transform is the identity.
    #[must_use]
    pub fn is_rest(&self) -> bool {
        self.transforms
            .iter()
            .all(|matrix| matrix.rows == Matrix4::IDENTITY.rows)
    }

    /// **A part's transform as its top three rows**, `[linear | translation]`,
    /// for a device that applies the pose itself rather than to baked
    /// corners: the remade Mechs' pipeline (ADR 0043), which uploads its
    /// geometry once and turns each part on the GPU. `None` for a part this
    /// pose does not hold. A plain array because a caller outside this crate
    /// cannot inspect a [`Matrix4`] (ADR 0006).
    #[must_use]
    pub fn affine(&self, part: usize) -> Option<[[f64; 4]; 3]> {
        let rows = self.transforms.get(part)?.rows;
        Some([rows[0], rows[1], rows[2]])
    }
}

/// The inverse of a rigid transform: transpose the rotation, negate the
/// translation through it.
///
/// Every matrix here is a composition of rotations, translations and the basis
/// change, all orthogonal, so the transpose *is* the inverse of the linear part.
/// A general inverse would be wrong for the wrong reason — it would work, and
/// hide the assumption that this one states.
fn rigid_inverse(matrix: &Matrix4) -> Matrix4 {
    let mut out = Matrix4::IDENTITY;
    for row in 0..3 {
        for column in 0..3 {
            out.rows[row][column] = matrix.rows[column][row];
        }
    }
    for row in 0..3 {
        let mut sum = 0.0;
        for step in 0..3 {
            sum += out.rows[row][step] * matrix.rows[step][3];
        }
        out.rows[row][3] = -sum;
    }
    out
}

/// One channel's transform in its own node's frame.
fn local(kind: ChannelKind, value: f64) -> Matrix4 {
    match kind {
        ChannelKind::Rotate(Axis::X) => Matrix4::rotation_x(value),
        ChannelKind::Rotate(Axis::Y) => Matrix4::rotation_y(value),
        ChannelKind::Rotate(Axis::Z) => Matrix4::rotation_z(value),
        ChannelKind::Translate(Axis::X) => Matrix4::translation([value, 0.0, 0.0]),
        ChannelKind::Translate(Axis::Y) => Matrix4::translation([0.0, value, 0.0]),
        ChannelKind::Translate(Axis::Z) => Matrix4::translation([0.0, 0.0, value]),
    }
}

/// Compose evaluated channels into a per-part pose.
///
/// Channels naming a node the model does not carry are **ignored rather than
/// rejected**: a resource binds tracks by node key and a detail level may not
/// have composed every node, so a missing one is ordinary rather than an error.
///
/// # The axis convention
///
/// `kind` is in the **authored model basis**. This project's model-to-world map
/// negates `X`, so a caller that has not applied the three negations recorded in
/// `docs/behavior/animation.md` will get a mirrored walk cycle. That table is
/// `probable`, not confirmed, and only a rendered pose settles it — which is the
/// whole reason this function exists before the negations are certain.
#[must_use]
pub fn compose(model: &ChassisModel, channels: &[Channel]) -> Pose {
    compose_about(model, channels, |_| None)
}

/// [`compose`], with each node turning about **a pivot the caller names**
/// where it names one, and about the node's own place otherwise.
///
/// **For a model drawn on this rig that is not the archive's**: the remade
/// Mechs of ADR 0043, whose hinges sit on the new model's joints. A node's
/// frame keeps its axes, which the walk data is authored in, and moves its
/// origin; the channels are the same channels. Everything the simulation
/// reads keeps [`compose`] and the archive's places.
///
/// A caller that names every node's place from [`ChassisModel::node_origin`]
/// also stops depending on which level [`ChassisModel::node_worlds`] kept,
/// which on a chassis whose levels disagree is the coarsest one's.
#[must_use]
pub fn compose_about(
    model: &ChassisModel,
    channels: &[Channel],
    pivot: impl Fn(i32) -> Option<[f32; 3]>,
) -> Pose {
    // Accumulate every channel that names one node into that node's own frame.
    let mut per_node: BTreeMap<i32, Matrix4> = BTreeMap::new();
    for channel in channels {
        if channel.value == 0.0 {
            continue;
        }
        let key = model.node_key_for_binding(channel.node_key);
        if !model.node_worlds.contains_key(&key) {
            continue;
        }
        let entry = per_node.entry(key).or_insert(Matrix4::IDENTITY);
        *entry = entry.multiply(&local(channel.kind, f64::from(channel.value)));
    }

    // Conjugate each into model space, once per node rather than once per part.
    let model_space: BTreeMap<i32, Matrix4> = per_node
        .iter()
        .filter_map(|(&key, local_transform)| {
            let mut world = *model.node_worlds.get(&key)?;
            if let Some(at) = pivot(key) {
                for (row, value) in at.iter().enumerate() {
                    world.rows[row][3] = f64::from(*value);
                }
            }
            let world = &world;
            Some((
                key,
                world
                    .multiply(local_transform)
                    .multiply(&rigid_inverse(world)),
            ))
        })
        .collect();

    let mut pose = Pose::rest(model);
    if model_space.is_empty() {
        return pose;
    }

    for (index, part) in model.part_nodes.iter().enumerate() {
        // Collect this part's chain leaf-first, then apply it root-first: an
        // ancestor moves the frame its descendants already sit in, so it
        // composes on the left.
        let mut chain = Vec::new();
        let mut key = part.node_key;
        for _ in 0..MAX_ATTACHMENT_DEPTH {
            if let Some(transform) = model_space.get(&key) {
                chain.push(*transform);
            }
            match model.node_parents.get(&key) {
                Some(&parent) if parent != key => key = parent,
                _ => break,
            }
        }
        let mut composed = Matrix4::IDENTITY;
        for transform in chain.iter().rev() {
            composed = composed.multiply(transform);
        }
        pose.transforms[index] = composed;
    }
    pose
}

/// The channels a torso articulation contributes, ready to append to a walk
/// cycle's own.
///
/// The physical update produces `torso pitch = powered ? tilt / 2 : 0`,
/// `torso yaw = pan`, `torso roll = 0`
/// (`docs/behavior/articulated-controls-and-jump-jets.md`), and
/// [`ChassisModel::torso_node`] identifies the child that receives them. This
/// turns that triple into channels.
///
/// # The two signs, and how each was settled
///
/// Both are pinned against a convention this repository already carries, not
/// against a flight.
///
/// **Yaw is `+pan`.** `Matrix4::rotation_y(θ)` is
/// `x' = x·cos + z·sin, z' = −x·sin + z·cos`, which is character for character
/// the yaw `mercs-client` applies for an actor's heading. A torso heading is
/// the leg heading plus the pan, so the same convention with the same sign is
/// what makes the two compose.
///
/// **Pitch is `−pitch`.** `camera::direction` builds `y = sin(pitch)`, so a
/// positive articulation pitch means looking *up*; `Matrix4::rotation_x(θ)`
/// sends a point in front to `y' = −sin(θ)·z`, which is *down*. The negation is
/// what keeps the drawn torso and the cockpit view pointing the same way.
///
/// **The chirality table does not apply here** and it is worth saying why, as
/// its "kind 4, rotate Y: negate" invites the opposite. That row is about
/// *authored samples*, which are in the authored basis; a torso pan is a
/// simulation quantity already expressed in the world's own convention.
///
/// # Order
///
/// Yaw first, then pitch, which [`compose`] accumulates as `R_y · R_x` — pitch
/// about the torso's own horizontal axis *after* it has been yawed. That is the
/// turret order, and the other one tips the aim sideways as the torso comes off
/// centre.
///
/// Returns nothing for a model with no torso: the tank, truck and aircraft
/// families, which have no child to twist.
#[must_use]
pub fn torso_channels(model: &ChassisModel, pitch_degrees: f32, yaw_degrees: f32) -> Vec<Channel> {
    let Some(node_key) = model.torso_node() else {
        return Vec::new();
    };
    articulation_channels(node_key, pitch_degrees, yaw_degrees)
}

/// **The channels the torso articulation contributes on a chassis that is not
/// a Mech**: the same triple as [`torso_channels`], on the chassis's first
/// `THNG` node rather than on the node this project names a Mech's torso.
///
/// That is the original's rule for every class in the shared family. The
/// physical update ends by sending `(pitch, yaw, roll)` to the node at
/// `+0xD90` (`0x1003A3E3`, through `0x1005AACC`), and the constructor fills
/// that slot with the first `THNG` registration, as for class 3
/// ([`ChassisModel::mount_nodes`]). On a tank that is the turret: `KA1TURRT`
/// on `TANKA`. [`ChassisModel::torso_node`] agrees with it on 62 of the 67
/// Mechs and on none of the other chassis, which is why a Mech keeps it.
#[must_use]
pub fn mount_torso_channels(
    model: &ChassisModel,
    pitch_degrees: f32,
    yaw_degrees: f32,
) -> Vec<Channel> {
    let Some(mount) = model.mount_nodes().0 else {
        return Vec::new();
    };
    articulation_channels(
        mount - model.node_namespace_base,
        pitch_degrees,
        yaw_degrees,
    )
}

fn articulation_channels(node_key: i32, pitch_degrees: f32, yaw_degrees: f32) -> Vec<Channel> {
    let mut channels = Vec::new();
    if yaw_degrees != 0.0 {
        channels.push(Channel {
            node_key,
            kind: ChannelKind::Rotate(Axis::Y),
            value: yaw_degrees,
        });
    }
    if pitch_degrees != 0.0 {
        channels.push(Channel {
            node_key,
            kind: ChannelKind::Rotate(Axis::X),
            value: -pitch_degrees,
        });
    }
    channels
}

/// **The channel the aim's elevation contributes**: `degrees` about `X` on
/// the chassis's second `THNG` node, positive pitching it down, as
/// `mercs_sim::aim_distance::elevation_channel_degrees` gives it. On a Mech
/// that node carries both arms; on `TANKA` it is the barrel. Nothing for a
/// chassis with no second node, or for an angle of zero.
#[must_use]
pub fn elevation_channels(model: &ChassisModel, degrees: f32) -> Vec<Channel> {
    match model.mount_nodes().1 {
        Some(node) if degrees != 0.0 => vec![Channel {
            node_key: node - model.node_namespace_base,
            kind: ChannelKind::Rotate(Axis::X),
            value: degrees,
        }],
        _ => Vec::new(),
    }
}

/// **The channels an emplacement's aim contributes**: the pan about `Y` on its
/// pan node and the tilt about `X` on its tilt node
/// ([`ChassisModel::mount_nodes`]), with the signs [`torso_channels`]
/// settles for a Mech's torso. An emplacement authors no walk cycle, so these
/// are its whole pose.
#[must_use]
pub fn emplacement_channels(
    model: &ChassisModel,
    pitch_degrees: f32,
    yaw_degrees: f32,
) -> Vec<Channel> {
    let (pan, tilt) = model.mount_nodes();
    let authored = |key: i32| key - model.node_namespace_base;
    let mut channels = Vec::new();
    if let Some(pan) = pan
        && yaw_degrees != 0.0
    {
        channels.push(Channel {
            node_key: authored(pan),
            kind: ChannelKind::Rotate(Axis::Y),
            value: yaw_degrees,
        });
    }
    if let Some(tilt) = tilt
        && pitch_degrees != 0.0
    {
        channels.push(Channel {
            node_key: authored(tilt),
            kind: ChannelKind::Rotate(Axis::X),
            value: -pitch_degrees,
        });
    }
    channels
}

/// How far a posed model has to move vertically to stand on its own feet.
///
/// # Why a pose needs this at all
///
/// **The root's translation channel carries an authored bias that the original
/// never renders.** Every one of the 105 translation bindings in the corpus
/// drives node `1`, the model root, on `X` and `Y` and never on `Z`, while the
/// 705 rotation bindings spread over 24 nodes — translation is a root channel
/// and nothing else. And the bias in it is large and arbitrary: integrated over
/// the walk segment it runs from `0` on `GARGANIM` to `+298` on `MARAANIM`,
/// a continuum across 31 resources rather than two modes.
///
/// It is arbitrary because the original **stands a Mech on its animated feet**
/// and so never sees it. `0x10039B70` resolves each of the two foot nodes'
/// world positions, asks the ground query under each, and when neither is down
/// displaces the whole body onto its legs; the ground snap catches the other
/// direction. Either way the authored bias is cancelled every update, which is
/// why an author could put anything in it. See
/// `docs/behavior/mech-movement.md`, which recovered that pass, and
/// `docs/behavior/animation.md`.
///
/// # The divergence, stated
///
/// The original displaces the **body** — the change feeds back into the
/// physics, and the query is asked separately under each foot, so on a slope
/// the two answers differ. This displaces the **drawn model** against one
/// support height. On flat ground the two agree; on a slope this plants the
/// lower foot and lets the higher one hang. The faithful form belongs in the
/// physical update beside the ground snap, not here.
///
/// # The invariant that makes it safe
///
/// **A model at rest returns exactly zero.** Every shipped chassis is authored
/// with its soles on `y = 0`, so an unposed actor is unaffected and this cannot
/// move anything that was already right.
///
/// Returns `0.0` for a model that names no feet — the aircraft, hover, tank and
/// truck families, which are exactly the 49 models that bind no vertical
/// channel either.
#[must_use]
pub fn foot_contact_lift(model: &ChassisModel, pose: &Pose) -> f32 {
    let mut lowest = f64::MAX;
    for index in model.foot_parts() {
        let (Some(part), Some(transform)) =
            (model.part_nodes.get(index), pose.transforms.get(index))
        else {
            continue;
        };
        for triangle in &model.triangles[part.triangles.clone()] {
            for vertex in triangle {
                let moved = transform.transform_point([
                    f64::from(vertex.x),
                    f64::from(vertex.y),
                    f64::from(vertex.z),
                ]);
                lowest = lowest.min(moved[1]);
            }
        }
    }
    if lowest == f64::MAX {
        return 0.0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let lift = -lowest as f32;
    lift
}

/// [`foot_contact_lift`] over **points the caller names**, each on a part of
/// the pose: the soles of a model drawn on this rig that is not the
/// archive's (ADR 0043), whose feet are its own and turn about its own
/// hinges. Zero where no point is given.
#[must_use]
pub fn contact_lift(pose: &Pose, feet: impl IntoIterator<Item = (usize, [f32; 3])>) -> f32 {
    let mut lowest = f64::MAX;
    for (part, point) in feet {
        let Some(transform) = pose.transforms.get(part) else {
            continue;
        };
        let moved = transform.transform_point(point.map(f64::from));
        lowest = lowest.min(moved[1]);
    }
    if lowest == f64::MAX {
        return 0.0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let lift = -lowest as f32;
    lift
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chassis_model::PartNode;

    /// A three-node chain: root 1, upper leg 4 under it, lower leg 5 under 4.
    /// Each node's world matrix is a pure translation up the model.
    fn chain_model() -> ChassisModel {
        // The namespace base is zero here so the test's node keys are the
        // authored ones; a real chassis rebases by 0x10000.
        let mut model = ChassisModel {
            node_namespace_base: 0,
            ..ChassisModel::default()
        };
        for (key, parent, height) in [
            (1_i32, None, 0.0_f64),
            (4, Some(1), 100.0),
            (5, Some(4), 50.0),
        ] {
            if let Some(parent) = parent {
                model.node_parents.insert(key, parent);
            }
            model
                .node_worlds
                .insert(key, Matrix4::translation([0.0, height, 0.0]));
            model.part_nodes.push(PartNode {
                placement: usize::try_from(key).unwrap_or(0),
                node_key: key,
                parent_key: parent,
                triangles: 0..0,
                faces: 0..0,
            });
        }
        model
    }

    fn point(matrix: &Matrix4, p: [f64; 3]) -> [f64; 3] {
        matrix.transform_point(p)
    }

    /// **No channels means no movement**, and that is the property that makes
    /// this safe to land before an evaluator drives it.
    #[test]
    fn a_pose_with_no_channels_is_the_rest_pose() {
        let model = chain_model();
        let pose = compose(&model, &[]);
        assert!(pose.is_rest());
        assert_eq!(pose.transforms.len(), model.part_nodes.len());

        // A zero-valued channel is the same as no channel.
        let pose = compose(
            &model,
            &[Channel {
                node_key: 4,
                kind: ChannelKind::Rotate(Axis::X),
                value: 0.0,
            }],
        );
        assert!(pose.is_rest());
    }

    /// A rotation about a node turns that node's geometry **about its own
    /// pivot**, not about the model origin.
    #[test]
    fn a_rotation_turns_a_limb_about_its_own_pivot() {
        let model = chain_model();
        let pose = compose(
            &model,
            &[Channel {
                node_key: 4,
                kind: ChannelKind::Rotate(Axis::X),
                value: 90.0,
            }],
        );

        // Node 4's own origin sits at y = 100 and must not move.
        let moved = point(&pose.transforms[1], [0.0, 100.0, 0.0]);
        assert!(moved[1] > 99.999 && moved[1] < 100.001, "{moved:?}");
        assert!(
            moved[0].abs() < 0.001 && moved[2].abs() < 0.001,
            "{moved:?}"
        );

        // A point below the pivot swings out to the side.
        let moved = point(&pose.transforms[1], [0.0, 50.0, 0.0]);
        assert!(
            (moved[1] - 100.0).abs() < 0.001,
            "it should have left the vertical: {moved:?}"
        );
        assert!(moved[2].abs() > 49.0, "it should swing in z: {moved:?}");
    }

    /// The root moves everything; a leg moves itself and what hangs off it.
    #[test]
    fn an_ancestor_carries_its_descendants_and_a_sibling_stays_put() {
        let model = chain_model();

        let pose = compose(
            &model,
            &[Channel {
                node_key: 1,
                kind: ChannelKind::Translate(Axis::Y),
                value: 10.0,
            }],
        );
        for transform in &pose.transforms {
            let moved = point(transform, [0.0, 0.0, 0.0]);
            assert!((moved[1] - 10.0).abs() < 0.001, "{moved:?}");
        }

        // A transform at 4 leaves the root alone and carries 5.
        let pose = compose(
            &model,
            &[Channel {
                node_key: 4,
                kind: ChannelKind::Translate(Axis::Y),
                value: 7.0,
            }],
        );
        assert_eq!(pose.transforms[0].rows, Matrix4::IDENTITY.rows);
        for index in [1, 2] {
            let moved = point(&pose.transforms[index], [0.0, 0.0, 0.0]);
            assert!((moved[1] - 7.0).abs() < 0.001, "part {index}: {moved:?}");
        }
    }

    /// **Two transforms on one chain compose**, and the ancestor is applied
    /// last: a hip rotation moves the knee's pivot, and the knee's own rotation
    /// happens in the frame the hip left it in.
    #[test]
    fn a_hip_and_a_knee_compose_in_hierarchy_order() {
        let model = chain_model();
        let pose = compose(
            &model,
            &[
                Channel {
                    node_key: 4,
                    kind: ChannelKind::Translate(Axis::Y),
                    value: 3.0,
                },
                Channel {
                    node_key: 5,
                    kind: ChannelKind::Translate(Axis::Y),
                    value: 4.0,
                },
            ],
        );

        // Node 5's geometry takes both.
        let moved = point(&pose.transforms[2], [0.0, 0.0, 0.0]);
        assert!((moved[1] - 7.0).abs() < 0.001, "{moved:?}");
        // Node 4's takes only its own.
        let moved = point(&pose.transforms[1], [0.0, 0.0, 0.0]);
        assert!((moved[1] - 3.0).abs() < 0.001, "{moved:?}");
    }

    /// A three-node model with a torso: hips 1, a torso 2 above it carrying the
    /// cockpit 3.
    fn torso_model() -> ChassisModel {
        let mut model = ChassisModel {
            node_namespace_base: 0,
            ..ChassisModel::default()
        };
        for (key, parent, height, name) in [
            (1_i32, None, 0.0_f64, "XX1_HIPS"),
            (2, Some(1), 500.0, "XX1_BODY"),
            (3, Some(2), 700.0, "XX1WINSH"),
        ] {
            if let Some(parent) = parent {
                model.node_parents.insert(key, parent);
            }
            model
                .node_worlds
                .insert(key, Matrix4::translation([0.0, height, 0.0]));
            model.part_names.push(name.to_string());
            model.part_nodes.push(PartNode {
                placement: usize::try_from(key).unwrap_or(0),
                node_key: key,
                parent_key: parent,
                triangles: 0..0,
                faces: 0..0,
            });
        }
        model
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_torso_model_fixture_holds() {
        // the_torso_node_is_the_upper_body_root
        // **The torso is the child of the hips on the way to the cockpit**, and
        // not the cockpit itself or the hips.
        {
            assert_eq!(
                torso_model().torso_node(),
                Some(2),
                "the_torso_node_is_the_upper_body_root"
            );
        }
        // a_positive_pitch_raises_the_torso
        // **A positive pitch raises the torso**, matching `camera::direction`,
        // which builds `y = sin(pitch)` — so positive is up there and has to be up
        // here.
        {
            let model = torso_model();
            let pose = compose(&model, &torso_channels(&model, 30.0, 0.0));
            let moved = pose.transforms[1].transform_point([0.0, 500.0, 100.0]);
            assert!(
                moved[1] > 500.0,
                "a_positive_pitch_raises_the_torso: a point in front of the torso should rise: {moved:?}"
            );
        }
        // the_torso_yaws_before_it_pitches
        // **Yaw is applied before pitch**, which is the turret order: the pitch
        // axis follows the torso round rather than staying with the legs.
        {
            let model = torso_model();
            let pose = compose(&model, &torso_channels(&model, 30.0, 90.0));
            // Yawed 90 degrees, "in front" is +x; pitching up then has to raise a
            // point out along +x rather than one out along +z.
            let ahead = pose.transforms[1].transform_point([0.0, 500.0, 100.0]);
            assert!(
                ahead[0] > 50.0 && ahead[1] > 500.0,
                "the_torso_yaws_before_it_pitches: the forward point should swing to +x and rise: {ahead:?}"
            );
        }
    }

    /// **A positive pan turns the torso the way a positive heading turns the
    /// Mech.** Both have to use one convention or the drawn torso and the
    /// cockpit view part company; `Matrix4::rotation_y` is the client's own
    /// heading yaw, so the pan is applied unnegated.
    #[test]
    fn a_positive_pan_yaws_the_torso_the_way_a_heading_does() {
        let model = torso_model();
        let pose = compose(&model, &torso_channels(&model, 0.0, 90.0));

        // A point one unit in front of the torso's pivot, at its own height.
        let moved = pose.transforms[1].transform_point([0.0, 500.0, 1.0]);
        // The client's heading yaw by the same angle: x' = x·cos + z·sin,
        // z' = −x·sin + z·cos. At 90 degrees that sends (0, 1) to (1, 0).
        assert!(
            (moved[0] - 1.0).abs() < 1e-9 && moved[2].abs() < 1e-9,
            "a +90 pan should send a forward point to +x: {moved:?}"
        );
        // The pivot itself does not move, and the hips do not turn with it.
        let pivot = pose.transforms[1].transform_point([0.0, 500.0, 0.0]);
        assert!(pivot[0].abs() < 1e-9 && pivot[2].abs() < 1e-9, "{pivot:?}");
        assert_eq!(pose.transforms[0].rows, Matrix4::IDENTITY.rows);
        // And the cockpit rides with the torso.
        assert_ne!(pose.transforms[2].rows, Matrix4::IDENTITY.rows);
    }

    /// **Naming each node's own place as its pivot changes nothing**, and
    /// naming another moves the hinge and nothing hung below it at rest.
    #[test]
    fn a_pose_about_named_pivots_turns_about_them() {
        let model = chain_model();
        let channels = [
            Channel {
                node_key: 4,
                kind: ChannelKind::Rotate(Axis::X),
                value: 30.0,
            },
            Channel {
                node_key: 5,
                kind: ChannelKind::Rotate(Axis::Z),
                value: -20.0,
            },
        ];
        let own = |key: i32| -> Option<[f32; 3]> {
            let rows = model.node_worlds.get(&key)?.rows;
            Some([rows[0][3] as f32, rows[1][3] as f32, rows[2][3] as f32])
        };
        assert_eq!(
            compose_about(&model, &channels, own),
            compose(&model, &channels)
        );

        // The knee's hinge 10 higher: a point on it stays put, while the
        // archive's knee swings it.
        let moved = |key: i32| (key == 5).then_some([0.0, 60.0, 0.0]);
        let turn = [Channel {
            node_key: 5,
            kind: ChannelKind::Rotate(Axis::X),
            value: 90.0,
        }];
        let about = compose_about(&model, &turn, moved);
        let at = about.transforms[2].transform_point([0.0, 60.0, 0.0]);
        assert!((at[1] - 60.0).abs() < 1e-9 && at[2].abs() < 1e-9, "{at:?}");
        let archive = compose(&model, &turn).transforms[2].transform_point([0.0, 60.0, 0.0]);
        assert!(archive[2].abs() > 9.0, "{archive:?}");
    }

    /// The lift over named points stands the lowest of them on `y = 0`, and
    /// a rest pose lifts points already there by nothing.
    #[test]
    fn the_contact_lift_stands_the_lowest_named_point_on_the_ground() {
        let model = chain_model();
        let rest = Pose::rest(&model);
        assert_eq!(
            contact_lift(&rest, [(2, [3.0, 0.0, 1.0]), (1, [0.0, 7.0, 0.0])]),
            0.0
        );
        assert_eq!(contact_lift(&rest, []), 0.0);
        let dropped = compose(
            &model,
            &[Channel {
                node_key: 1,
                kind: ChannelKind::Translate(Axis::Y),
                value: -12.0,
            }],
        );
        let lift = contact_lift(&dropped, [(2, [0.0, 5.0, 0.0])]);
        assert!((lift - 7.0).abs() < 1e-5, "{lift}");
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_chain_model_fixture_holds() {
        // a_model_with_no_torso_contributes_no_channels
        // A model with no torso contributes nothing rather than guessing.
        {
            let model = chain_model();
            assert_eq!(
                model.torso_node(),
                None,
                "a_model_with_no_torso_contributes_no_channels"
            );
            assert!(
                torso_channels(&model, 30.0, 30.0).is_empty(),
                "a_model_with_no_torso_contributes_no_channels"
            );
        }
        // an_unknown_node_is_ignored_rather_than_fatal
        // A channel naming a node the model does not carry is ignored.
        {
            let model = chain_model();
            let pose = compose(
                &model,
                &[Channel {
                    node_key: 99,
                    kind: ChannelKind::Rotate(Axis::Y),
                    value: 45.0,
                }],
            );
            assert!(
                pose.is_rest(),
                "an_unknown_node_is_ignored_rather_than_fatal"
            );
        }
    }

    /// The inverse really is the inverse, on a matrix carrying both a rotation
    /// and a translation.
    #[test]
    fn the_rigid_inverse_round_trips() {
        let matrix = Matrix4::rotation_y(37.0).multiply(&Matrix4::translation([5.0, -2.0, 11.0]));
        let back = matrix.multiply(&rigid_inverse(&matrix));
        for row in 0..4 {
            for column in 0..4 {
                let expected = Matrix4::IDENTITY.rows[row][column];
                assert!(
                    (back.rows[row][column] - expected).abs() < 1e-9,
                    "cell {row},{column} is {}",
                    back.rows[row][column]
                );
            }
        }
    }
}
