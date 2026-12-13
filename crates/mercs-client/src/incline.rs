//! Ground-vehicle presentation. Fit the low hull once per draw, independent
//! of camera, LOD, elapsed render frames and whether this is a network puppet.
use super::{Client, Vec3};

#[derive(Clone, Copy)]
pub(super) struct Incline {
    right: Vec3,
    up: Vec3,
    forward: Vec3,
    rise: f32,
}

impl Incline {
    /// Gradients in the unturned hull frame. Keep the nose in its original
    /// vertical plane. The same orthonormal frame carries every articulated part.
    fn fit(
        half: [f32; 2],
        rest: f32,
        gap: f32,
        height_delta: impl Fn(f32, f32) -> f32,
    ) -> Option<Self> {
        let [w, l] = half;
        let radius = w.min(l);
        if radius < 1.0 || gap.abs() >= radius {
            return None;
        }
        // Support flags are absent on puppets. Fade through short airborne
        // transitions by distance from actual support, including the rest height.
        let weight = (1.0 - gap.abs() / radius).clamp(0.0, 1.0);
        // A symmetric least-squares fit over the contact patch smooths
        // triangle seams and crests. Don't tilt down a missing bridge edge
        // or ride up a wall belonging to a different support layer.
        let mut samples = [(0.0, 0.0, 0.0); 25];
        let (mut dx, mut dz) = (0.0, 0.0);
        for (i, sample) in samples.iter_mut().enumerate() {
            let x = [-w, -w * 0.5, 0.0, w * 0.5, w][i % 5];
            let z = [-l, -l * 0.5, 0.0, l * 0.5, l][i / 5];
            let h = height_delta(x, z);
            let limit = x.hypot(z).max(1.0);
            let h = h * ((1.0 - h.abs() / limit) * 4.0).clamp(0.0, 1.0);
            dx += x * h;
            dz += z * h;
            *sample = (x, z, h);
        }
        dx /= 12.5 * w * w;
        dz /= 12.5 * l * l;
        // Lift through a concavity only as far as the suspension can take up.
        let lift = samples
            .iter()
            .map(|&(x, z, h)| h - dx * x - dz * z)
            .fold(0.0_f32, f32::max)
            .min(radius * 0.25);
        if dx.abs() + dz.abs() < 0.0001 && lift < 0.01 {
            return None;
        }
        dx *= weight;
        dz *= weight;
        let up = Vec3::new(-dx, 1.0, -dz).normalised();
        let forward = Vec3::new(0.0, dz, 1.0).normalised();
        // Preserve perpendicular clearance between support and the root.
        let rise = rest * (up.y.recip() - 1.0) + lift * weight;
        Some(Self {
            right: up.cross(forward),
            up,
            forward,
            rise,
        })
    }

    pub(super) fn carry(self, v: Vec3) -> Vec3 {
        Vec3::new(
            self.right.x * v.x + self.up.x * v.y + self.forward.x * v.z,
            self.right.y * v.x + self.up.y * v.y + self.forward.y * v.z + self.rise,
            self.right.z * v.x + self.up.z * v.y + self.forward.z * v.z,
        )
    }

    pub(super) fn shift(self, delta: Vec3, heading: f32) -> [f32; 3] {
        let (s, c) = heading.to_radians().sin_cos();
        let v = Vec3::new(
            delta.x * c - delta.z * s,
            delta.y,
            delta.x * s + delta.z * c,
        );
        let q = self.carry(v).minus(v);
        [q.x * c + q.z * s, q.y, q.z * c - q.x * s]
    }
}

use mercs_sim::path_motion::{MovingPlacement, Rigid};
use mercs_sim::support::SupportSurface;

fn enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        !std::env::var("MERCS_VEHICLE_INCLINE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// RULE 114 already inclines traffic on open relief. For unbanked paths on
/// authored decks and sheets use only stationary ground, never the moving
/// collider of the vehicle itself. All carried geometry uses this transform.
#[allow(clippy::cast_possible_truncation)]
pub(super) fn path(task: &MovingPlacement, support: &SupportSurface) -> Rigid {
    use mercs_sim::path_ground;
    let carry = task.carried;
    if !enabled() || task.unposed || task.rest.is_some() || !path_ground::drives(task) {
        return carry;
    }
    let Some(pose) = task.motion.pose() else {
        return carry;
    };
    let mut node = task.placed_point(pose.position);
    node[1] += task.lift;
    let width = path_ground::reach(task) as f32 * 0.6;
    sheet(carry, node, width, support)
}

#[allow(clippy::cast_possible_truncation)]
fn sheet(carry: Rigid, node: [f64; 3], width: f32, support: &SupportSurface) -> Rigid {
    use mercs_sim::path_ground;
    let [x, y, z] = node.map(|v| v as f32);
    let ground = |dx, dz| support.landing_ground(x + dx, z + dz, y + width);
    let base = ground(0.0, 0.0);
    let Some(frame) = Incline::fit([width; 2], 0.0, y - base, |dx, dz| ground(dx, dz) - base)
    else {
        return carry;
    };
    let normal = [frame.up.x, frame.up.y, frame.up.z].map(f64::from);
    path_ground::rested(
        &carry,
        node,
        &path_ground::Rest {
            normal,
            lift: f64::from(frame.rise),
        },
    )
}

impl Client {
    pub(super) fn vehicle_incline(&self, index: usize) -> Option<Incline> {
        if !enabled() {
            return None;
        }
        let mech = self.mech_of_actor(index)?;
        if !mech.is_shared_family_vehicle() || mech.flies() {
            return None;
        }
        // Use the live hull even for the second-detail wreck to avoid a
        // discontinuity. Omit high overhangs such as the turret's barrel.
        let model = self.models.get(self.actor_chassis.get(index)?)?;
        let low = model.min_y + model.height() * 0.25;
        let mut half = [0.0_f32; 2];
        for p in model.triangles.iter().flatten().filter(|p| p.y <= low) {
            half[0] = half[0].max(p.x.abs());
            half[1] = half[1].max(p.z.abs());
        }
        let at = mech.support_query();
        let (s, c) = mech.heading_degrees.to_radians().sin_cos();
        let rule = mercs_sim::actor_rest::ground_for(
            self.runtime.actor_rest,
            self.runtime.actor_ground,
            mech,
        );
        let ground = |x, z| self.runtime.support.actor_ground_at(x, z, at.y, rule);
        let base = ground(at.x, at.z);
        let rest = mech.resting_height();
        Incline::fit(half, rest, mech.position.y - rest - base, |x, z| {
            ground(at.x + x * c + z * s, at.z - x * s + z * c) - base
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_carries_traffic_and_emitter_together_excluding_own_roof() {
        use mercs_sim::{movement::Vector3, support::SupportBox};
        let p = |x, z| Vector3 {
            x,
            y: 300.0 + x * 0.2,
            z,
        };
        let mut support = SupportSurface::new(
            vec![],
            vec![
                [p(-500.0, -500.0), p(-500.0, 500.0), p(500.0, 500.0)],
                [p(-500.0, -500.0), p(500.0, 500.0), p(500.0, -500.0)],
            ],
        );
        support.set_moving(
            vec![SupportBox {
                min_x: -120.0,
                max_x: 120.0,
                min_z: -120.0,
                max_z: 120.0,
                top: 380.0,
            }],
            vec![],
        );
        let node = [0.0, 300.0, 0.0];
        let pose = sheet(Rigid::IDENTITY, node, 100.0, &support);
        let [x, y, _] = pose.apply([80.0, 300.0, 0.0]);
        assert!((y - 300.0 - 0.2 * x).abs() < 0.001);
        let [x, y, _] = pose.apply([80.0, 350.0, 0.0]);
        assert!(((y - 300.0 - 0.2 * x) / 1.04_f64.sqrt() - 50.0).abs() < 0.001);
    }

    #[test]
    fn corners_hover_and_attachments_use_one_rigid_frame() {
        for (dx, dz) in [(0.0, 0.3), (0.0, -0.3), (-0.4, 0.0), (0.2, 0.4)] {
            let pose = Incline::fit([80.0, 200.0], 65.0, 0.0, |x, z| dx * x + dz * z).unwrap();
            assert_eq!(pose.forward.x, 0.0);
            for x in [-80.0, 80.0] {
                for z in [-200.0, 200.0] {
                    let p = pose.carry(Vec3::new(x, -55.0, z));
                    assert!(((65.0 + p.y - dx * p.x - dz * p.z) * pose.up.y - 10.0).abs() < 0.001);
                }
            }
            let p = Vec3::new(33.0, 87.0, 150.0);
            let q = pose.carry(p);
            let offset = pose.shift(Vec3::new(p.z, p.y, -p.x), 90.0);
            let expected = Vec3::new(q.z - p.z, q.y - p.y, p.x - q.x);
            assert!(
                expected
                    .minus(Vec3::new(offset[0], offset[1], offset[2]))
                    .length()
                    < 0.001
            );
            assert!(
                (q.minus(pose.carry(Vec3::new(0.0, 0.0, 0.0))).length() - p.length()).abs() < 0.001
            );
        }
    }

    #[test]
    fn flat_deck_drop_air_and_crest() {
        let fit = |gap, f: fn(f32, f32) -> f32| Incline::fit([100.0, 200.0], 40.0, gap, f);
        assert!(fit(0.0, |_, _| 0.0).is_none());
        assert!(fit(0.0, |_, z| if z > 0.0 { -1500.0 } else { 0.0 }).is_none());
        assert!(fit(120.0, |_, z| 0.25 * z).is_none());
        let airborne = fit(75.0, |_, z| 0.25 * z).unwrap();
        assert!(airborne.forward.y > 0.0 && airborne.forward.y < 0.07);
        assert!(fit(0.0, |_, z| -z.abs() * 0.2).is_none());
        assert!((fit(0.0, |_, z| z.abs() * 0.1).unwrap().rise - 20.0).abs() < 0.01);
    }
}
