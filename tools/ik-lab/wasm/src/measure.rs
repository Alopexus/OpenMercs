//! **The bench's measurements**, as `corpus_planted_walk.rs` takes them:
//! each leg's contact points with the part that carries each, the sole's
//! middle and its least gap to the ground, in the world.

use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::gait::{self, LegRig};
use mercs_assets::pose::Pose;

/// Each leg's contact points with the part that carries each
/// (`corpus_planted_walk::soles`).
pub fn soles(model: &ChassisModel, legs: &[LegRig; 2]) -> [Vec<(usize, [f32; 3])>; 2] {
    let read = |leg: &LegRig| {
        leg.sole_points(model, 3.0)
            .into_iter()
            .filter_map(|p| {
                leg.below_knee
                    .iter()
                    .copied()
                    .find(|&part| {
                        model.triangles[model.part_nodes[part].triangles.clone()]
                            .iter()
                            .flatten()
                            .any(|v| v.x == p[0] && v.y == p[1] && v.z == p[2])
                    })
                    .map(|part| (part, p))
            })
            .collect()
    };
    [read(&legs[0]), read(&legs[1])]
}

/// A remade Mech's soles split by leg: each point to the leg whose parts
/// below the knee carry it.
pub fn split_soles(legs: &[LegRig; 2], soles: &[(usize, [f32; 3])]) -> [Vec<(usize, [f32; 3])>; 2] {
    let of = |leg: &LegRig| {
        soles
            .iter()
            .copied()
            .filter(|(part, _)| leg.below_knee.contains(part))
            .collect()
    };
    [of(&legs[0]), of(&legs[1])]
}

/// A sole's middle and its lowest point, model space, under `pose`
/// (`corpus_planted_walk::sole_at`).
pub fn sole_at(pose: &Pose, sole: &[(usize, [f32; 3])]) -> ([f32; 3], f32) {
    let n = sole.len().max(1) as f32;
    let mut mid = [0.0_f32; 3];
    let mut low = f32::MAX;
    for &(part, p) in sole {
        let q = gait::posed(pose, part, p);
        mid = [mid[0] + q[0] / n, mid[1] + q[1] / n, mid[2] + q[2] / n];
        low = low.min(q[1]);
    }
    (mid, low)
}

/// The sole's heel and toe tips: its rest points furthest back and
/// furthest forward.
pub fn sole_ends(sole: &[(usize, [f32; 3])]) -> [(usize, [f32; 3]); 2] {
    let by_z = |a: &&(usize, [f32; 3]), b: &&(usize, [f32; 3])| a.1[2].total_cmp(&b.1[2]);
    let heel = sole.iter().min_by(by_z).copied().unwrap_or((0, [0.0; 3]));
    let toe = sole.iter().max_by(by_z).copied().unwrap_or((0, [0.0; 3]));
    [heel, toe]
}

/// The model's frame in the world at `position` and `heading` (sin, cos):
/// a model point `p` sits at `position + Ry(heading) p`, as the gait's
/// `Placement` puts it.
#[derive(Clone, Copy)]
pub struct Place {
    pub position: [f32; 3],
    pub sin: f32,
    pub cos: f32,
}

impl Place {
    pub fn new(position: [f32; 3], heading_degrees: f32) -> Self {
        let (sin, cos) = heading_degrees.to_radians().sin_cos();
        Self { position, sin, cos }
    }

    /// `position + Ry p`. At heading zero this is the corpus's
    /// `p + position`, to the bit.
    pub fn world(&self, p: [f32; 3]) -> [f32; 3] {
        [
            self.position[0] + (p[0] * self.cos + p[2] * self.sin),
            self.position[1] + p[1],
            self.position[2] + (-p[0] * self.sin + p[2] * self.cos),
        ]
    }
}

/// **A sole's gap to the ground** (`corpus_planted_walk::sole_gap`, turned
/// to the heading): each contact point against the ground under it. The
/// least gap: negative is the deepest point buried, positive the foot
/// hanging clear by that much.
pub fn sole_gap(
    pose: &Pose,
    sole: &[(usize, [f32; 3])],
    place: &Place,
    ground: &dyn Fn(f32, f32) -> f32,
) -> f32 {
    sole.iter()
        .map(|&(part, p)| {
            let q = place.world(gait::posed(pose, part, p));
            q[1] - ground(q[0], q[2])
        })
        .fold(f32::MAX, f32::min)
}
