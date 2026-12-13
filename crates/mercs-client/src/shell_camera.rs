//! Presentation-only eased camera motion. Every bay eye remains inside the
//! authored empty corridor; focusing never orbits another occupied stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub lens: [f32; 2],
    pub shift: [f32; 2],
}
impl Pose {
    fn mix(self, to: Self, t: f32) -> Self {
        let mix3 = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
        let mix2 = |a: [f32; 2], b: [f32; 2]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
        Self {
            eye: mix3(self.eye, to.eye),
            target: mix3(self.target, to.target),
            lens: mix2(self.lens, to.lens),
            shift: mix2(self.shift, to.shift),
        }
    }
}
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f32>()
        .sqrt()
}
/// Radius of the rounded corner a detour takes at its via point, in metres.
const DETOUR_CORNER: f32 = 4.;

/// The eye at fraction `s` of the way along `from` → `via` → `to` by length:
/// two straight legs whose meeting is replaced by a quadratic fillet with
/// `via` as its control point, so the eye never stops or snaps direction and
/// strays from the legs only inside that corner.
pub fn detour(from: [f32; 3], via: [f32; 3], to: [f32; 3], s: f32) -> [f32; 3] {
    let (first, second) = (distance(from, via), distance(via, to));
    let r = DETOUR_CORNER.min(first * 0.5).min(second * 0.5);
    if r <= 1e-3 {
        return std::array::from_fn(|i| from[i] + (to[i] - from[i]) * s);
    }
    let toward = |a: [f32; 3], b: [f32; 3], length: f32, d: f32| -> [f32; 3] {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * d / length)
    };
    let enter = toward(via, from, first, r);
    let leave = toward(via, to, second, r);
    // The fillet's length, by a chord polygon: close enough to keep the speed even.
    let bend = |u: f32| -> [f32; 3] {
        let (a, b, c) = ((1. - u) * (1. - u), 2. * (1. - u) * u, u * u);
        std::array::from_fn(|i| a * enter[i] + b * via[i] + c * leave[i])
    };
    let corner: f32 = (0..8)
        .map(|k| distance(bend(k as f32 / 8.), bend((k + 1) as f32 / 8.)))
        .sum();
    let (a, c) = (first - r, second - r);
    let d = s.clamp(0., 1.) * (a + corner + c);
    if d <= a {
        toward(from, enter, a.max(1e-6), d)
    } else if d <= a + corner {
        bend((d - a) / corner.max(1e-6))
    } else {
        toward(leave, to, c.max(1e-6), d - a - corner)
    }
}
#[derive(Default)]
pub struct Pan {
    current: Option<Pose>,
    from: Option<Pose>,
    goal: Option<Pose>,
    /// The eye's curve control point for the move in progress, if any.
    via: Option<[f32; 3]>,
    elapsed: f32,
    duration: f32,
}
impl Pan {
    pub fn snap(&mut self, pose: Pose) {
        self.current = Some(pose);
        self.from = Some(pose);
        self.goal = Some(pose);
        self.via = None;
        self.elapsed = 0.;
        self.duration = 0.;
    }
    pub fn moving(&self) -> bool {
        self.elapsed < self.duration
    }
    pub fn step(&mut self, goal: Pose, dt: f32, immediate: bool) -> Pose {
        self.step_paced(goal, dt, immediate, |distance| (distance / 32.).max(0.45))
    }
    /// As [`Self::step`], with the duration of a new move taken from the eye's
    /// travel in metres. The pace is read only when the goal changes.
    pub fn step_paced(
        &mut self,
        goal: Pose,
        dt: f32,
        immediate: bool,
        pace: impl Fn(f32) -> f32,
    ) -> Pose {
        self.step_via(goal, dt, immediate, pace, |_, _| None)
    }
    /// As [`Self::step_paced`], and a new move may route its eye through a
    /// point `via` chooses from the move's two ends: the two straight legs,
    /// joined by a short rounded corner at that point (see [`detour`]). The target, lens and shift still travel straight, so a detour
    /// never zooms. Chosen once, when the goal changes.
    pub fn step_via(
        &mut self,
        goal: Pose,
        dt: f32,
        immediate: bool,
        pace: impl Fn(f32) -> f32,
        via: impl FnOnce(Pose, Pose) -> Option<[f32; 3]>,
    ) -> Pose {
        if self.goal != Some(goal) {
            let from = self.current.unwrap_or(goal);
            self.from = Some(from);
            self.goal = Some(goal);
            self.via = via(from, goal);
            self.elapsed = 0.;
            let travel = self.via.map_or_else(
                || distance(from.eye, goal.eye),
                |via| distance(from.eye, via) + distance(via, goal.eye),
            );
            self.duration = pace(travel);
        }
        self.elapsed = if immediate {
            self.duration
        } else {
            self.elapsed + dt.clamp(0., 0.1)
        };
        let t = if self.duration == 0. {
            1.
        } else {
            (self.elapsed / self.duration).min(1.)
        };
        let s = t * t * (3. - 2. * t);
        let from = self.from.unwrap();
        let mut pose = from.mix(goal, s);
        if let Some(via) = self.via {
            pose.eye = detour(from.eye, via, goal.eye, s);
        }
        self.current = Some(pose);
        pose
    }
}

#[derive(Default)]
pub struct Sway {
    pub cursor: [f32; 2],
    angles: [f32; 2],
}
impl Sway {
    pub fn reset(&mut self) {
        self.angles = [0., 0.];
    }
    pub fn apply(&mut self, mut pose: Pose, dt: f32, immediate: bool, frozen: bool) -> Pose {
        use mercs_render::math::Vec3;
        if immediate {
            self.reset();
            return pose;
        }
        if !frozen {
            let amount = 1. - (-dt.clamp(0., 0.1) / 0.16).exp();
            for i in 0..2 {
                let target =
                    self.cursor[i].clamp(-1., 1.) * [3_f32.to_radians(), 2_f32.to_radians()][i];
                self.angles[i] += (target - self.angles[i]) * amount;
            }
        }
        let eye = Vec3::new(pose.eye[0], pose.eye[1], pose.eye[2]);
        let ray = Vec3::new(pose.target[0], pose.target[1], pose.target[2]).minus(eye);
        let f = ray.normalised();
        let r = f.cross(Vec3::new(0., 0., 1.)).normalised();
        let u = r.cross(f);
        let (sy, cy) = self.angles[0].sin_cos();
        let (sp, cp) = self.angles[1].sin_cos();
        let direction = [
            f.x * cy * cp + r.x * sy * cp + u.x * sp,
            f.y * cy * cp + r.y * sy * cp + u.y * sp,
            f.z * cy * cp + r.z * sy * cp + u.z * sp,
        ];
        pose.target = std::array::from_fn(|i| pose.eye[i] + direction[i] * ray.length());
        pose
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pose(x: f32) -> Pose {
        Pose {
            eye: [x, -8., 9.],
            target: [x, 18., 6.],
            lens: [1.5, 2.66],
            shift: [0., 0.],
        }
    }
    #[test]
    fn interrupted_pan_stays_in_empty_corridor_and_finishes_latest_target() {
        let mut pan = Pan::default();
        pan.step(pose(-30.), 0., true);
        for i in 0..200 {
            let p = pan.step(pose(if i < 15 { 30. } else { -10. }), 0.02, false);
            assert!((-30. ..=30.).contains(&p.eye[0]));
            assert_eq!(p.eye[1], -8.);
            assert!(p.eye.iter().all(|v| v.is_finite()));
        }
        assert!(!pan.moving());
        assert_eq!(pan.current, Some(pose(-10.)));
        assert_eq!(pan.step(pose(30.), 0., true), pose(30.));
    }
    #[test]
    fn a_detour_keeps_to_its_legs_outside_a_rounded_corner_and_never_jumps() {
        let (from, via, to) = ([12., -25., 16.2], [0., -12., 17.], [-10., 8.5, 4.]);
        assert_eq!(detour(from, via, to, 0.), from);
        let end = detour(from, via, to, 1.);
        assert!(distance(end, to) < 1e-3);
        let mut last = from;
        let mut closest = f32::MAX;
        for k in 1..=400 {
            let eye = detour(from, via, to, k as f32 / 400.);
            assert!(distance(eye, last) < 0.3, "no jump at {k}");
            closest = closest.min(distance(eye, via));
            last = eye;
        }
        assert!(closest < DETOUR_CORNER, "the corner is near the via point");
        let mut pan = Pan::default();
        pan.snap(pose(0.));
        let mut goal = pose(0.);
        goal.eye = to;
        let middle = pan.step_via(goal, 0., false, |_| 1., |_, _| Some(via));
        assert_eq!(middle.eye, pose(0.).eye);
        let halfway = pan.step_via(goal, 0.05, false, |_| 0.1, |_, _| None);
        assert!(halfway.eye.iter().all(|v| v.is_finite()));
    }
    #[test]
    fn cursor_sway_is_bounded_damped_and_preserves_eye_distance() {
        let p = Pose {
            eye: [0., 0., 2.],
            target: [0., 10., 2.],
            lens: [1., 1.],
            shift: [0., 0.],
        };
        let mut sway = Sway {
            cursor: [10., 10.],
            ..Default::default()
        };
        let first = sway.apply(p, 0.016, false, false);
        assert!(first.target[0] > 0. && first.target[0] < 0.2);
        let mut settled = p;
        for _ in 0..200 {
            settled = sway.apply(p, 0.016, false, false);
        }
        assert_eq!(settled.eye, p.eye);
        let ray = mercs_render::math::Vec3::new(
            settled.target[0],
            settled.target[1],
            settled.target[2] - 2.,
        );
        assert!((ray.length() - 10.).abs() < 0.001);
        assert!((ray.x.atan2(ray.y).to_degrees() - 3.).abs() < 0.001);
        assert!(((ray.z / 10.).asin().to_degrees() - 2.).abs() < 0.001);
        sway.cursor = [-1., -1.];
        assert_eq!(
            sway.apply(p, 0.016, false, true),
            settled,
            "overlays freeze the offset"
        );
        assert_eq!(
            sway.apply(p, 0.016, true, false),
            p,
            "reduced motion is immediate neutral"
        );
    }
}
