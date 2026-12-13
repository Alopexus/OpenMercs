//! The small amount of linear algebra a rasteriser needs.
//!
//! Written out rather than pulled in, because the whole crate is a prototype
//! and a maths dependency would outlive the prototype it was added for.
//!
//! **Right-handed throughout**, matching the basis the mesh converter produces
//! with `Basis::RightHandedNegatedZ`: X right, Y up, Z backward. The authored
//! archive basis is left-handed and the converter is where that is reconciled;
//! nothing here re-does it. See
//! `docs/reverse-engineering/model-space-chirality.md`.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Named `minus` rather than `sub` so it is not mistaken for the standard
    /// `Sub` trait, which this type deliberately does not implement.
    pub fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Returns the zero vector for a zero-length input rather than producing
    /// `NaN`, which would then poison every pixel it reached.
    pub fn normalised(self) -> Self {
        let length = self.length();
        if length <= f32::EPSILON {
            Self::new(0.0, 0.0, 0.0)
        } else {
            Self::new(self.x / length, self.y / length, self.z / length)
        }
    }
}

/// A 4×4 matrix in row-major order, applied as `m * v`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
    pub const IDENTITY: Self = Self([
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);

    pub fn multiply(self, other: Self) -> Self {
        let mut out = [0.0f32; 16];
        for row in 0..4 {
            for column in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += self.0[row * 4 + k] * other.0[k * 4 + column];
                }
                out[row * 4 + column] = sum;
            }
        }
        Self(out)
    }

    /// Transform a point, returning homogeneous `(x, y, z, w)`.
    pub fn transform_point(self, point: Vec3) -> [f32; 4] {
        let m = &self.0;
        [
            m[0] * point.x + m[1] * point.y + m[2] * point.z + m[3],
            m[4] * point.x + m[5] * point.y + m[6] * point.z + m[7],
            m[8] * point.x + m[9] * point.y + m[10] * point.z + m[11],
            m[12] * point.x + m[13] * point.y + m[14] * point.z + m[15],
        ]
    }

    /// Right-handed look-at: the camera looks down its own −Z.
    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        Self::look_along(eye, target.minus(eye), up)
    }

    /// A view matrix from a **direction**, which is what a camera actually
    /// has.
    ///
    /// **Never subtract two world points to get a view direction.** A cockpit
    /// camera's target is its eye plus a unit vector, and a world coordinate
    /// of 164,677 has an `f32` spacing of 0.0196 — so the sum rounds, the
    /// difference comes back quantised to two per cent of a unit vector, and
    /// the whole view snaps in steps of about a degree. It is invisible near
    /// the world origin and grows with the distance from it, which is why one
    /// mission shows it and another does not. See
    /// [`crate::camera::Placement`].
    pub fn look_along(eye: Vec3, forward: Vec3, up: Vec3) -> Self {
        let forward = forward.normalised();
        let right = forward.cross(up).normalised();
        let true_up = right.cross(forward);
        Self([
            right.x,
            right.y,
            right.z,
            -right.dot(eye),
            true_up.x,
            true_up.y,
            true_up.z,
            -true_up.dot(eye),
            -forward.x,
            -forward.y,
            -forward.z,
            forward.dot(eye),
            0.0,
            0.0,
            0.0,
            1.0,
        ])
    }

    /// Right-handed perspective mapping `z` into `−1..1`.
    pub fn perspective(fov_y_radians: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y_radians / 2.0).tan();
        Self([
            f / aspect,
            0.0,
            0.0,
            0.0,
            0.0,
            f,
            0.0,
            0.0,
            0.0,
            0.0,
            (far + near) / (near - far),
            (2.0 * far * near) / (near - far),
            0.0,
            0.0,
            -1.0,
            0.0,
        ])
    }

    /// Right-handed orthographic projection: a box `2 × half_width` by
    /// `2 × half_height` about the view axis, `near..far` along it, into
    /// clip space with `w = 1`, so no fragment divides by its depth.
    ///
    /// It is the radar's projection. The original's plan emitter
    /// (`0x1004C8C6`) maps a vertex's view-space `x` and `y` straight to
    /// pixels through one divisor, `range / viewport_width`, and never by
    /// depth; see `docs/behavior/hud.md`, *The radar*. Depth still lands
    /// in `z`, `near` at `−1` and `far` at `+1`, so the depth buffer sorts
    /// a plan as it sorts a perspective frame.
    pub fn orthographic(half_width: f32, half_height: f32, near: f32, far: f32) -> Self {
        Self([
            1.0 / half_width,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0 / half_height,
            0.0,
            0.0,
            0.0,
            0.0,
            -2.0 / (far - near),
            -(far + near) / (far - near),
            0.0,
            0.0,
            0.0,
            1.0,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    /// The plan's projection: no divide by depth, the box's edges at the
    /// clip cube's, and the near and far at `−1` and `+1`.
    #[test]
    fn an_orthographic_projection_keeps_w_at_one_and_maps_the_box_to_the_cube() {
        let m = Mat4::orthographic(100.0, 50.0, 10.0, 1000.0);
        let edge = m.transform_point(Vec3::new(100.0, 50.0, -10.0));
        assert!(close(edge[0], 1.0) && close(edge[1], 1.0) && close(edge[2], -1.0));
        assert!(close(edge[3], 1.0));
        let far = m.transform_point(Vec3::new(-100.0, -50.0, -1000.0));
        assert!(close(far[0], -1.0) && close(far[1], -1.0) && close(far[2], 1.0));
        assert!(close(far[3], 1.0));
        // A point twice as deep is not drawn any smaller.
        let a = m.transform_point(Vec3::new(30.0, 0.0, -100.0));
        let b = m.transform_point(Vec3::new(30.0, 0.0, -200.0));
        assert!(close(a[0] / a[3], b[0] / b[3]));
    }

    #[test]
    fn identity_leaves_a_point_alone() {
        let p = Mat4::IDENTITY.transform_point(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!([p[0], p[1], p[2], p[3]], [1.0, 2.0, 3.0, 1.0]);
    }

    #[test]
    fn multiplying_by_identity_changes_nothing() {
        let m = Mat4::perspective(1.0, 1.5, 0.1, 100.0);
        assert_eq!(m.multiply(Mat4::IDENTITY), m);
        assert_eq!(Mat4::IDENTITY.multiply(m), m);
    }

    #[test]
    fn a_zero_length_vector_normalises_to_zero_rather_than_nan() {
        let n = Vec3::new(0.0, 0.0, 0.0).normalised();
        assert!(n.x.is_finite() && n.y.is_finite() && n.z.is_finite());
        assert_eq!((n.x, n.y, n.z), (0.0, 0.0, 0.0));
    }

    /// The basis is right-handed, so `x × y = z`. If this ever fails the
    /// renderer has silently become mirrored.
    #[test]
    fn the_cross_product_is_right_handed() {
        let z = Vec3::new(1.0, 0.0, 0.0).cross(Vec3::new(0.0, 1.0, 0.0));
        assert_eq!((z.x, z.y, z.z), (0.0, 0.0, 1.0));
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_look_at_fixture_holds() {
        // look_at_puts_the_eye_at_the_origin_of_view_space
        {
            let view = Mat4::look_at(
                Vec3::new(0.0, 0.0, 10.0),
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            );
            let p = view.transform_point(Vec3::new(0.0, 0.0, 10.0));
            assert!(
                close(p[0], 0.0) && close(p[1], 0.0) && close(p[2], 0.0),
                "look_at_puts_the_eye_at_the_origin_of_view_space"
            );
        }
        // a_point_to_the_right_projects_to_positive_x
        // A point to the camera's right must land at positive clip X, which is the
        // check that catches a mirrored projection.
        {
            let view = Mat4::look_at(
                Vec3::new(0.0, 0.0, 10.0),
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            );
            let projection = Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.1, 100.0);
            let clip = projection
                .multiply(view)
                .transform_point(Vec3::new(1.0, 0.0, 0.0));
            assert!(
                clip[3] > 0.0,
                "a_point_to_the_right_projects_to_positive_x: w must be positive in front of the camera"
            );
            assert!(
                clip[0] / clip[3] > 0.0,
                "a_point_to_the_right_projects_to_positive_x: right of centre must be +x"
            );
        }
        // a_point_above_centre_projects_to_positive_y
        {
            let view = Mat4::look_at(
                Vec3::new(0.0, 0.0, 10.0),
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            );
            let projection = Mat4::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.1, 100.0);
            let clip = projection
                .multiply(view)
                .transform_point(Vec3::new(0.0, 1.0, 0.0));
            assert!(
                clip[1] / clip[3] > 0.0,
                "a_point_above_centre_projects_to_positive_y"
            );
        }
    }

    /// A camera on +Z looking at the origin must see world −Z as further away.
    #[test]
    fn look_at_places_distant_geometry_further_down_view_z() {
        let view = Mat4::look_at(
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let near = view.transform_point(Vec3::new(0.0, 0.0, 0.0));
        let far = view.transform_point(Vec3::new(0.0, 0.0, -5.0));
        assert!(
            far[2] < near[2],
            "{} should be less than {}",
            far[2],
            near[2]
        );
    }
}

#[cfg(test)]
mod view_convention {
    use super::*;

    /// **The convention that decides which way a turn key must push.**
    ///
    /// The engine's forward is `+Z` and heading increases toward `+X`. A pilot
    /// facing `+Z` with `+Y` up therefore has `+X` on their **left**, so a
    /// *positive* yaw command turns them left and a client binding "turn right"
    /// to a positive value has it backwards. This is not a defect in the
    /// projection; it is a property of the recovered axes, and it is pinned here
    /// because it was got wrong once by reasoning about it instead of measuring.
    #[test]
    fn world_plus_x_is_on_the_pilots_left_when_facing_plus_z() {
        let view = Mat4::look_at(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let projection = Mat4::perspective(60f32.to_radians(), 1.0, 1.0, 1000.0);
        let clip = projection
            .multiply(view)
            .transform_point(Vec3::new(10.0, 0.0, 100.0));
        let ndc_x = clip[0] / clip[3];
        assert!(
            ndc_x < 0.0,
            "world +X should project to screen-left, got ndc x = {ndc_x}"
        );
    }
}
