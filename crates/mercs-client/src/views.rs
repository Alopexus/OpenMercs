//! **A frame drawn for more than one view** (stream F's F5 of
//! [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md);
//! ADR 0045, section 7).
//!
//! A [`View`] is where a view draws (a rectangle of the device's frame) and
//! from where: its lens (a centred field, or an off-axis one as OpenXR gives
//! an eye's), its orientation, and its eye's **offset** from the frame's own
//! eye. `compose_world_views` (`main.rs`) draws the world's passes once per
//! view: the gather, the sort, the lights, the floor and the dash's
//! instruments are made once from the frame's eye, and every view draws
//! them through its own view-projection into its own rectangle. Nothing is
//! uploaded again for a second view: the world's meshes, the remade Mechs,
//! the interior and its screen atlas stay as the device holds them, and a
//! view adds only its own small uniform blocks.
//!
//! **The frame's eye is the untracked cockpit eye** (plan V4): it is what the
//! simulation's effects viewer, the gather's cull and the sort are made from,
//! so views are presentation only. A view's eye is the frame's plus its
//! `offset`, which is carried as a small vector and never derived by
//! subtracting two world points ([`View::offset`]).
//!
//! **One view over the whole frame from the frame's eye** ([`View::desktop`])
//! is the frame as it was before F5, to the bit: the same matrices from the
//! same expressions, no viewport begun, one boundary.
//!
//! **The views are viewports into one frame** (side by side for two eyes),
//! each ending its own pass so that each pass carries its own interior
//! shadow tiles and world fans. A headset's swapchain images take each
//! rectangle with [`crate::hardware::Hardware::copy_view`].
//!
//! - `MERCS_VIEWS=2` (or `stereo`): **the desktop's stereo preview**, the
//!   window's frame split into two eyes side by side, each an off-axis
//!   field 64 mm apart. A preview and a measurement, not a way to fly: the
//!   HUD is still laid over the whole frame (V5's).

use mercs_render::device::ResidentWorldDraw;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::overlay::Rect;
use mercs_xr::session::frame_loop::EyeView;

use crate::reach;

/// The lever for the desktop's stereo preview.
pub const VIEWS_LEVER: &str = "MERCS_VIEWS";

/// **The stereo preview's eyes apart**, metres: 64 mm, a common adult
/// interpupillary distance. A stand-in for the preview only; a headset's
/// eyes come located (`vr_head::compose`).
pub const PREVIEW_IPD_METRES: f32 = 0.064;

/// **How much the stereo preview's fields lean outward**: each eye's outer
/// half-field is `1 + PREVIEW_CANT` of a centred one's and its inner
/// `1 - PREVIEW_CANT`, as a headset's lenses give an eye more field outside
/// than toward the nose. A stand-in for the preview, labelled, so the
/// off-axis path is drawn on the desktop; a headset's own come located.
pub const PREVIEW_CANT: f32 = 0.1;

/// The world's units in a metre (`mercs_sim::audio::UNITS_PER_METRE`): a
/// headset's poses come in metres.
pub const UNITS_PER_METRE: f32 = mercs_sim::audio::UNITS_PER_METRE;

/// The tangents of a field's four half-angles from its axis, as OpenXR's
/// angles give them: `left` and `down` negative for a field about its axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tangents {
    pub left: f32,
    pub right: f32,
    pub down: f32,
    pub up: f32,
}

impl Tangents {
    /// From OpenXR's angles, radians.
    #[must_use]
    pub fn of_angles(left: f32, right: f32, down: f32, up: f32) -> Self {
        Self {
            left: left.tan(),
            right: right.tan(),
            down: down.tan(),
            up: up.tan(),
        }
    }
}

/// How a view projects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lens {
    /// **The desktop's**: a vertical field and an aspect about the axis,
    /// projected by [`Mat4::perspective`] exactly as the frame always was.
    Centred { fov_y: f32, aspect: f32 },
    /// **Off axis**, as a headset's eye: [`off_axis`].
    OffAxis(Tangents),
}

impl Lens {
    /// The projection between `near` and `far`, right-handed, depth into
    /// `-1..1` as [`Mat4::perspective`] maps it.
    #[must_use]
    pub fn projection(self, near: f32, far: f32) -> Mat4 {
        match self {
            Self::Centred { fov_y, aspect } => Mat4::perspective(fov_y, aspect, near, far),
            Self::OffAxis(tangents) => off_axis(tangents, near, far),
        }
    }

    /// Its field's four tangents.
    #[must_use]
    pub fn tangents(self) -> Tangents {
        match self {
            Self::Centred { fov_y, aspect } => {
                let up = (fov_y / 2.0).tan();
                let side = up * aspect;
                Tangents {
                    left: -side,
                    right: side,
                    down: -up,
                    up,
                }
            }
            Self::OffAxis(tangents) => tangents,
        }
    }
}

/// **An off-axis perspective**: the field `tangents` spans at unit depth,
/// between `near` and `far`, right-handed (the view looks down `-Z`), depth
/// into `-1..1` and `w` the view depth, as [`Mat4::perspective`]. A
/// symmetric field gives that projection to within rounding.
#[must_use]
pub fn off_axis(tangents: Tangents, near: f32, far: f32) -> Mat4 {
    let Tangents {
        left,
        right,
        down,
        up,
    } = tangents;
    let (width, height) = (right - left, up - down);
    Mat4([
        2.0 / width,
        0.0,
        (right + left) / width,
        0.0,
        0.0,
        2.0 / height,
        (up + down) / height,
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

/// **One view of a frame**: where it draws, how it projects, which way it
/// looks, and where its eye stands against the frame's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The rectangle of the device's frame it draws into.
    pub rect: Rect,
    pub lens: Lens,
    /// Which way it looks, and its up, in the world's axes.
    pub forward: Vec3,
    pub up: Vec3,
    /// **Its eye less the frame's eye**, in the world's units and axes: a
    /// headset's eye's place against the cockpit eye, a few centimetres.
    /// Carried, never derived from two world points (an `f32` at 164,677
    /// is a fiftieth of a unit apart; [`mercs_render::camera::Placement`]).
    pub offset: Vec3,
    /// **Where the cockpit's pass looks from, where it is not the view's**
    /// (V4, `vr_head`): a headset's eye under the owner's comfort rule sees
    /// the world from the still cockpit eye and the cockpit, which a jolt
    /// throws, from the desktop's jolted one; and its near plane. `None` for
    /// every view but a headset's: the cockpit is drawn from the view itself
    /// with the original's near distance.
    pub cockpit: Option<Aim>,
}

/// **The cockpit pass's own eye for a view** (V4): which way it looks, its
/// up, its offset from the frame's eye as [`View::offset`] is, and the near
/// distance the pass draws with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    pub forward: Vec3,
    pub up: Vec3,
    pub offset: Vec3,
    pub near: f32,
}

const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);
const WORLD_UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

impl View {
    /// **The desktop's one view**: the whole frame of `size`, the centred
    /// field `fov_y` at the frame's aspect, looking along `forward` with
    /// the world's up, from the frame's eye.
    #[must_use]
    pub fn desktop(size: (u32, u32), forward: Vec3, fov_y: f32) -> Self {
        Self {
            rect: Rect::new(0, 0, size.0 as i32, size.1 as i32),
            lens: Lens::Centred {
                fov_y,
                aspect: size.0 as f32 / size.1 as f32,
            },
            forward,
            up: WORLD_UP,
            offset: ZERO,
            cockpit: None,
        }
    }

    /// **Whether the hit jolt turns it** (N18B): the desktop's views (no
    /// cockpit aim of their own) and a headset's where the cockpit is drawn
    /// from the view itself (`MERCS_VR_JOLT=view`, or nothing jolting). A
    /// headset's eye under the owner's rule (V7) sees the world from the
    /// still eye, the jolt on its cockpit aim alone.
    #[must_use]
    pub fn carries_jolt(&self) -> bool {
        self.cockpit
            .is_none_or(|aim| aim.forward == self.forward && aim.up == self.up)
    }

    /// Whether it is the desktop's one view of a frame of `size` looking
    /// along `forward`: a frame drawn for it alone is the frame as it was
    /// before F5.
    #[must_use]
    pub fn is_desktop(&self, size: (u32, u32), forward: Vec3) -> bool {
        matches!(self.lens, Lens::Centred { aspect, .. } if aspect == size.0 as f32 / size.1 as f32)
            && self.rect == Rect::new(0, 0, size.0 as i32, size.1 as i32)
            && self.forward == forward
            && self.up == WORLD_UP
            && self.offset == ZERO
            && self.cockpit.is_none()
    }

    /// **The view the cockpit's pass draws from**, and its near distance:
    /// this view with `near` where it carries no [`Aim`] (every view but a
    /// headset's eye), else the aim's.
    #[must_use]
    pub fn cockpit_pass(&self, near: f32) -> (Self, f32) {
        match self.cockpit {
            None => (*self, near),
            Some(aim) => (
                Self {
                    forward: aim.forward,
                    up: aim.up,
                    offset: aim.offset,
                    cockpit: None,
                    ..*self
                },
                aim.near,
            ),
        }
    }

    /// The rectangle's size, at least one pixel each way.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (
            self.rect.width.max(1) as u32,
            self.rect.height.max(1) as u32,
        )
    }

    /// Its eye, the frame's `anchor` moved by the offset; the anchor itself,
    /// to the bit, with none.
    #[must_use]
    pub fn eye_of(&self, anchor: Vec3) -> Vec3 {
        if self.offset == ZERO {
            anchor
        } else {
            Vec3::new(
                anchor.x + self.offset.x,
                anchor.y + self.offset.y,
                anchor.z + self.offset.z,
            )
        }
    }

    /// Its eye in `f64`, for placing models about it as the remade Mechs
    /// are placed.
    #[must_use]
    pub fn eye_f64(&self, anchor: Vec3) -> [f64; 3] {
        let at = [
            f64::from(anchor.x),
            f64::from(anchor.y),
            f64::from(anchor.z),
        ];
        if self.offset == ZERO {
            at
        } else {
            [
                at[0] + f64::from(self.offset.x),
                at[1] + f64::from(self.offset.y),
                at[2] + f64::from(self.offset.z),
            ]
        }
    }

    /// **Its camera**: at its eye, looking along its forward, its up its own
    /// (a headset's eye rolls, V4), as a placement with a full orientation.
    #[must_use]
    pub fn placement(&self, anchor: Vec3) -> mercs_render::camera::Placement {
        mercs_render::camera::Placement::oriented(self.eye_of(anchor), self.forward, self.up)
    }

    /// The world-to-view matrix from its eye: its camera's
    /// ([`Self::placement`]), built as
    /// [`mercs_render::camera::Placement::view`] builds the desktop's.
    #[must_use]
    pub fn view_matrix(&self, anchor: Vec3) -> Mat4 {
        self.placement(anchor).view()
    }

    /// The view's rotation alone, for what is placed about its eye.
    #[must_use]
    pub fn rotation(&self) -> Mat4 {
        Mat4::look_along(ZERO, self.forward, self.up)
    }

    /// Which way it faces, degrees, on [`mercs_render::camera::Placement::heading_degrees`]'
    /// convention.
    #[must_use]
    pub fn heading_degrees(&self) -> f32 {
        self.forward.x.atan2(self.forward.z).to_degrees()
    }

    /// Rows `[linear | translation]` placed about the frame's eye, placed
    /// about this view's instead: the translation less the offset.
    #[must_use]
    pub fn about_view(&self, rows: [[f32; 4]; 3]) -> [[f32; 4]; 3] {
        if self.offset == ZERO {
            return rows;
        }
        let shift = [self.offset.x, self.offset.y, self.offset.z];
        let mut rows = rows;
        for (row, by) in rows.iter_mut().zip(shift) {
            row[3] -= by;
        }
        rows
    }

    /// The world's runs placed about the frame's eye, placed about this
    /// view's: borrowed as they are with no offset.
    #[must_use]
    pub fn draws_about_view<'d>(
        &self,
        draws: &'d [ResidentWorldDraw],
    ) -> std::borrow::Cow<'d, [ResidentWorldDraw]> {
        if self.offset == ZERO {
            return std::borrow::Cow::Borrowed(draws);
        }
        std::borrow::Cow::Owned(
            draws
                .iter()
                .map(|draw| ResidentWorldDraw {
                    morph: draw.morph,
                    faces: draw.faces.clone(),
                    rows: self.about_view(draw.rows),
                })
                .collect(),
        )
    }

    /// **Whether any of a box can fall in its field** (audit finding 4,
    /// 2026-10-11): `false` only when the whole box, `low` to `high` in the
    /// world's coordinates, lies past one of the field's four side planes
    /// seen from `eye`. Conservative: a box it keeps may still draw nothing,
    /// and a box behind the eye it may keep. Worked in `f64` from the eye,
    /// so no world coordinate is subtracted in `f32`, with a unit of margin
    /// against the planes' rounding.
    #[must_use]
    pub fn sees_box(&self, eye: [f64; 3], low: [f64; 3], high: [f64; 3]) -> bool {
        let [right, up, forward] = self
            .axes()
            .map(|a| [f64::from(a.x), f64::from(a.y), f64::from(a.z)]);
        let Tangents {
            left,
            right: rightward,
            down,
            up: upward,
        } = self.lens.tangents();
        let centre: [f64; 3] = std::array::from_fn(|i| 0.5 * (low[i] + high[i]) - eye[i]);
        let half: [f64; 3] = std::array::from_fn(|i| 0.5 * (high[i] - low[i]).abs() + 1.0);
        // A side plane through the eye: a point lies past it where `sign`
        // times its offset along `axis`, less `tangent` times its depth, is
        // positive, and the box does where its nearest corner does.
        let past = |axis: [f64; 3], tangent: f32, sign: f64| {
            let normal: [f64; 3] =
                std::array::from_fn(|i| sign * (axis[i] - f64::from(tangent) * forward[i]));
            let at: f64 = (0..3).map(|i| normal[i] * centre[i]).sum();
            let reach: f64 = (0..3).map(|i| normal[i].abs() * half[i]).sum();
            at > reach
        };
        !(past(right, rightward, 1.0)
            || past(right, left, -1.0)
            || past(up, upward, 1.0)
            || past(up, down, -1.0))
    }

    /// Its own axes in the world's: right, up, forward, as
    /// [`Mat4::look_along`] makes them.
    fn axes(&self) -> [Vec3; 3] {
        let forward = self.forward.normalised();
        let right = forward.cross(self.up).normalised();
        let up = right.cross(forward);
        [right, up, forward]
    }
}

/// **The views the frame of `size` is drawn for**: the desktop's one, or
/// with [`VIEWS_LEVER`] the stereo preview's two eyes side by side.
#[must_use]
pub fn frame_views(size: (u32, u32), forward: Vec3, fov_y: f32) -> Vec<View> {
    if preview_requested() && size.0 >= 2 {
        say_once();
        stereo_preview(size, forward, fov_y).to_vec()
    } else {
        vec![View::desktop(size, forward, fov_y)]
    }
}

/// Whether the lever asks for the stereo preview.
#[must_use]
pub fn preview_requested() -> bool {
    std::env::var(VIEWS_LEVER).is_ok_and(|v| {
        let v = v.trim();
        v == "2" || v.eq_ignore_ascii_case("stereo")
    })
}

fn say_once() {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| {
        println!(
            "views: the frame is drawn for two eyes side by side, {} mm apart, off-axis fields \
             ({VIEWS_LEVER}=2, the stereo preview; the HUD still spans the frame)",
            PREVIEW_IPD_METRES * 1000.0
        );
    });
}

/// **The stereo preview's two eyes**: the frame of `size` halved, left eye
/// on the left; each the frame's vertical field `fov_y` at its half's
/// aspect, leaning outward by [`PREVIEW_CANT`], its eye half of
/// [`PREVIEW_IPD_METRES`] to its side along the view's right.
#[must_use]
pub fn stereo_preview(size: (u32, u32), forward: Vec3, fov_y: f32) -> [View; 2] {
    let half = (size.0 / 2).max(1);
    let height = size.1.max(1);
    let up = (fov_y / 2.0).tan();
    let side = up * half as f32 / height as f32;
    let (outer, inner) = (side * (1.0 + PREVIEW_CANT), side * (1.0 - PREVIEW_CANT));
    let desktop = View::desktop(size, forward, fov_y);
    let [right, _, _] = desktop.axes();
    let apart = 0.5 * PREVIEW_IPD_METRES * UNITS_PER_METRE;
    let eye = |index: i32, tangents: Tangents, along: f32| View {
        rect: Rect::new(index * half as i32, 0, half as i32, height as i32),
        lens: Lens::OffAxis(tangents),
        forward,
        up: WORLD_UP,
        offset: Vec3::new(right.x * along, right.y * along, right.z * along),
        cockpit: None,
    };
    [
        eye(
            0,
            Tangents {
                left: -outer,
                right: inner,
                down: -up,
                up,
            },
            -apart,
        ),
        eye(
            1,
            Tangents {
                left: -inner,
                right: outer,
                down: -up,
                up,
            },
            apart,
        ),
    ]
}

/// A pose in a headset's space: a unit quaternion `x, y, z, w` and a place,
/// metres, `+Y` up and `-Z` ahead, as OpenXR gives them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub orientation: [f32; 4],
    pub position: [f32; 3],
}

impl Pose {
    /// **Between two eyes**: their mid point, and their orientations'
    /// normalised mean. The head an untracked view stands at, both eyes
    /// placed about it (V3's, before V4 adds the head).
    #[must_use]
    pub fn between(a: &EyeView, b: &EyeView) -> Self {
        let (qa, mut qb) = (a.orientation, b.orientation);
        if (0..4).map(|i| qa[i] * qb[i]).sum::<f32>() < 0.0 {
            qb = qb.map(|c| -c);
        }
        let sum: [f32; 4] = std::array::from_fn(|i| qa[i] + qb[i]);
        let length = sum.iter().map(|c| c * c).sum::<f32>().sqrt();
        let orientation = if length > f32::EPSILON {
            sum.map(|c| c / length)
        } else {
            qa
        };
        Self {
            orientation,
            position: std::array::from_fn(|i| 0.5 * (a.position[i] + b.position[i])),
        }
    }
}

/// The conjugate of a unit quaternion: its inverse.
#[cfg(test)]
fn conjugate(q: [f32; 4]) -> [f32; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

/// `a` then `b` applied after it: the Hamilton product `a * b`.
#[cfg(test)]
fn product(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// **The views of a headset's two eyes, placed in the cockpit** (V3's
/// entry): each eye's located pose and field (`eyes`, from
/// `mercs_xr::session::frame_loop`), taken against `head`, the pose the
/// frame's eye stands for, and turned into the world by the frame's own axes
/// (looking along `forward` with the world's up), drawn into `rects`.
///
/// An eye's orientation against the head's turns its view; its place
/// against the head's, in metres, is its offset in the world's units. For
/// stereo with no head tracking (V3) `head` is [`Pose::between`] the eyes.
/// A flight composes V4's tracked head with `vr_head::compose` instead,
/// which takes the same turn against a recentred reference in each of the
/// cockpit's frames, clamps the lean and gives the cockpit pass its own
/// eye; this stays the untracked composition its tests pin.
#[cfg(test)]
#[must_use]
pub fn eye_views(forward: Vec3, head: &Pose, eyes: &[EyeView; 2], rects: [Rect; 2]) -> [View; 2] {
    let frame = View::desktop((1, 1), forward, 1.0);
    let [right, up, ahead] = frame.axes();
    // A vector in the head's space (+X right, +Y up, -Z ahead) in the world.
    let world = |v: [f32; 3]| {
        Vec3::new(
            right.x * v[0] + up.x * v[1] - ahead.x * v[2],
            right.y * v[0] + up.y * v[1] - ahead.y * v[2],
            right.z * v[0] + up.z * v[1] - ahead.z * v[2],
        )
    };
    let inverse = conjugate(head.orientation);
    std::array::from_fn(|index| {
        let eye = &eyes[index];
        let turn = product(inverse, eye.orientation);
        let forward = world(mercs_xr::session::frame_loop::rotate(
            turn,
            [0.0, 0.0, -1.0],
        ));
        let up = world(mercs_xr::session::frame_loop::rotate(turn, [0.0, 1.0, 0.0]));
        let place: [f32; 3] = std::array::from_fn(|i| eye.position[i] - head.position[i]);
        let place = mercs_xr::session::frame_loop::rotate(inverse, place);
        let offset = world(place.map(|c| c * UNITS_PER_METRE));
        View {
            rect: rects[index],
            lens: Lens::OffAxis(Tangents::of_angles(
                eye.fov.left,
                eye.fov.right,
                eye.fov.down,
                eye.fov.up,
            )),
            forward,
            up,
            offset,
            cockpit: None,
        }
    })
}

/// Two rectangles side by side, each `width` by `height`: a frame for two
/// eyes at their per-eye size.
#[must_use]
pub fn side_by_side(width: u32, height: u32) -> [Rect; 2] {
    let (w, h) = (width as i32, height as i32);
    [Rect::new(0, 0, w, h), Rect::new(w, 0, w, h)]
}

/// **The axis a frame's views were made about** (N18B), for the cone that
/// encloses them: the camera's `jolted` forward where the views turn with
/// the jolt ([`View::carries_jolt`]), the `steady` one (the jolt left out)
/// where a headset's eyes see the world from the still eye. Measured about
/// the jolted axis, a headset's still eyes widened the gather's cone by the
/// jolt, and with it what the frame gathered to draw and to cast shadows.
/// The same forward where nothing jolts.
#[must_use]
pub fn world_axis(steady: Vec3, jolted: Vec3, views: &[View]) -> Vec3 {
    if views.iter().all(View::carries_jolt) {
        jolted
    } else {
        steady
    }
}

/// **The gather's cull for a frame of several views**: a frustum from the
/// frame's eye looking along `forward` whose sides enclose every view's
/// field. A view that looks more than a right angle from `forward` widens it
/// to nearly a half-space.
///
/// Its apex is the frame's eye, not each view's: a body the gather drops
/// for it is outside the frame's field by less than a view's offset at
/// the apex, a few centimetres for a headset's eye, where nothing but the
/// cockpit stands (which is drawn by its own pass). The apex stays because
/// the gather places what the device holds about it.
#[must_use]
pub fn enclosing_frustum(eye: Vec3, forward: Vec3, views: &[View]) -> reach::Frustum {
    let mut frustum = reach::Frustum::looking(eye, forward, 1.0, 1.0);
    // The widest a side may lean, as a tangent: a little short of a right
    // angle, where the plane's distance law still holds.
    const WIDEST: f32 = 1.0e3;
    let (mut side, mut upward) = (0.0f32, 0.0f32);
    for view in views {
        let [right, up, ahead] = view.axes();
        let t = view.lens.tangents();
        for (x, y) in [
            (t.left, t.down),
            (t.left, t.up),
            (t.right, t.down),
            (t.right, t.up),
        ] {
            let ray = Vec3::new(
                ahead.x + right.x * x + up.x * y,
                ahead.y + right.y * x + up.y * y,
                ahead.z + right.z * x + up.z * y,
            );
            let depth = ray.dot(frustum.forward);
            if depth <= 1.0e-3 {
                side = WIDEST;
                upward = WIDEST;
                continue;
            }
            side = side.max(ray.dot(frustum.right).abs() / depth).min(WIDEST);
            upward = upward.max(ray.dot(frustum.up).abs() / depth).min(WIDEST);
        }
    }
    frustum.k_side = 1.0 / side.max(1.0e-6);
    frustum.k_up = 1.0 / upward.max(1.0e-6);
    frustum
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::camera;

    fn close(a: f32, b: f32, tolerance: f32) -> bool {
        (a - b).abs() <= tolerance * a.abs().max(b.abs()).max(1.0)
    }

    fn project(m: Mat4, p: Vec3) -> [f32; 3] {
        let c = m.transform_point(p);
        [c[0] / c[3], c[1] / c[3], c[2] / c[3]]
    }

    /// **The off-axis projection's frustum lands on the frame's edges**:
    /// each corner ray at the near and far planes on `±1`, depth `-1` near
    /// and `+1` far; and a symmetric field gives the desktop's projection
    /// to within rounding.
    #[test]
    fn an_off_axis_field_maps_its_corners_to_the_frames_corners() {
        let t = Tangents::of_angles(
            -50_f32.to_radians(),
            40_f32.to_radians(),
            -48_f32.to_radians(),
            42_f32.to_radians(),
        );
        let (near, far) = (camera::NEAR_PLANE, 4_000_000.0);
        let m = off_axis(t, near, far);
        for (x, y, nx, ny) in [
            (t.left, t.down, -1.0, -1.0),
            (t.left, t.up, -1.0, 1.0),
            (t.right, t.down, 1.0, -1.0),
            (t.right, t.up, 1.0, 1.0),
        ] {
            for (depth, nz) in [(near, -1.0), (far, 1.0)] {
                let p = project(m, Vec3::new(x * depth, y * depth, -depth));
                assert!(close(p[0], nx, 1e-5), "{p:?}");
                assert!(close(p[1], ny, 1e-5), "{p:?}");
                assert!(close(p[2], nz, 1e-4), "{p:?}");
            }
        }
        // `w` is the view depth, as the stage's fog and sort read it.
        let c = m.transform_point(Vec3::new(3.0, -2.0, -700.0));
        assert_eq!(c[3], 700.0);
        let symmetric = Lens::Centred {
            fov_y: 60_f32.to_radians(),
            aspect: 16.0 / 9.0,
        };
        let a = symmetric.projection(near, far);
        let b = off_axis(symmetric.tangents(), near, far);
        for (a, b) in a.0.iter().zip(b.0) {
            assert!(close(*a, b, 1e-6), "{a} against {b}");
        }
    }

    /// **The desktop's view is the frame's camera to the bit**: its
    /// projection is `Mat4::perspective`'s and its view the placement's.
    #[test]
    fn the_desktop_view_builds_the_placements_own_matrices() {
        let eye = Vec3::new(164_677.3, 812.25, -98_123.7);
        let forward = camera::direction(37.0, -6.0);
        let placement = camera::Placement::looking(eye, forward);
        let fov_y = 0.9;
        let view = View::desktop((1920, 1080), placement.forward(), fov_y);
        assert!(view.is_desktop((1920, 1080), placement.forward()));
        assert_eq!(view.view_matrix(eye), placement.view());
        assert_eq!(
            view.lens.projection(camera::NEAR_PLANE, 4_000_000.0),
            Mat4::perspective(fov_y, 1920.0 / 1080.0, camera::NEAR_PLANE, 4_000_000.0)
        );
        // Two ways to one arc tangent, which Apple's differs by a bit in.
        let (ours, its) = (view.heading_degrees(), placement.heading_degrees());
        assert!((ours - its).abs() < 1e-3, "{ours} and {its}");
        assert_eq!(view.eye_of(eye), eye);
        let rows = [
            [1.0, 0.0, 0.0, 5.0],
            [0.0, 1.0, 0.0, 6.0],
            [0.0, 0.0, 1.0, 7.0],
        ];
        assert_eq!(view.about_view(rows), rows);
        // And a preview's eye is not.
        let [left, _] = stereo_preview((1920, 1080), placement.forward(), fov_y);
        assert!(!left.is_desktop((1920, 1080), placement.forward()));
    }

    /// **The stereo preview halves the frame**: two rectangles side by side,
    /// eyes 64 mm apart along the view's right, the left eye's field
    /// leaning left, both keeping the frame's vertical field.
    #[test]
    fn the_stereo_preview_puts_two_eyes_side_by_side() {
        let forward = camera::direction(90.0, 0.0);
        let [left, right] = stereo_preview((4032, 2240), forward, 1.2);
        assert_eq!(left.rect, Rect::new(0, 0, 2016, 2240));
        assert_eq!(right.rect, Rect::new(2016, 0, 2016, 2240));
        let apart = right.offset.minus(left.offset);
        assert!(close(apart.length(), 6.4, 1e-5), "{apart:?}");
        // Heading 90 looks along +X, so the view's right is -Z... or +Z:
        // the right eye stands to the view's right either way.
        let [axis, _, _] = left.axes();
        assert!(apart.dot(axis) > 6.39);
        let (Lens::OffAxis(l), Lens::OffAxis(r)) = (left.lens, right.lens) else {
            panic!("both eyes are off axis");
        };
        assert!(-l.left > l.right && r.right > -r.left);
        assert!(close(l.up, (0.6_f32).tan(), 1e-6));
        // Each eye keeps its half's aspect, 2016 by 2240.
        assert!(close(l.right - l.left, 2.0 * (0.6_f32).tan() * 0.9, 1e-5));
    }

    /// **A headset's eyes are placed in the cockpit**: level eyes about a
    /// head between them look along the cockpit's forward, stand half
    /// their distance apart along its right, and keep their fields.
    #[test]
    fn a_headsets_eyes_look_along_the_cockpit_and_stand_apart() {
        use mercs_xr::session::frame_loop::Fov;
        let fov = Fov {
            left: -0.9,
            right: 0.8,
            up: 0.85,
            down: -0.88,
        };
        let level = [0.0, 0.0, 0.0, 1.0];
        let eyes = [
            EyeView {
                orientation: level,
                position: [-0.032, 1.2, 0.3],
                fov,
            },
            EyeView {
                orientation: level,
                position: [0.032, 1.2, 0.3],
                fov: Fov {
                    left: -0.8,
                    right: 0.9,
                    ..fov
                },
            },
        ];
        let head = Pose::between(&eyes[0], &eyes[1]);
        let forward = camera::direction(30.0, 0.0);
        let views = eye_views(forward, &head, &eyes, side_by_side(2016, 2240));
        let cockpit = View::desktop((1, 1), forward, 1.0);
        let [right, _, _] = cockpit.axes();
        for (view, side) in views.iter().zip([-1.0, 1.0]) {
            assert!(view.forward.minus(forward).length() < 1e-6);
            assert!(view.up.minus(WORLD_UP).length() < 1e-6);
            assert!(close(view.offset.dot(right), side * 3.2, 1e-4), "{view:?}");
            assert!(view.offset.y.abs() < 1e-5);
        }
        assert_eq!(views[1].rect, Rect::new(2016, 0, 2016, 2240));
        assert_eq!(
            views[0].lens,
            Lens::OffAxis(Tangents::of_angles(-0.9, 0.8, -0.88, 0.85))
        );
        // The head turned 90 degrees left in its own space turns the view
        // with it: the eye's view now looks along the cockpit's left.
        let turned = |q: [f32; 4]| EyeView {
            orientation: q,
            ..eyes[0]
        };
        let yaw = mercs_xr::session::frame_loop::quaternion_yaw_pitch(90_f32.to_radians(), 0.0);
        let level_head = Pose {
            orientation: level,
            position: head.position,
        };
        let [look, _] = eye_views(
            forward,
            &level_head,
            &[turned(yaw), eyes[1]],
            side_by_side(8, 8),
        );
        assert!(look.forward.dot(right) < -0.999, "{look:?}");
    }

    /// **The gather's frustum encloses every view**: each eye's corner rays
    /// are inside it, and for the desktop's one view it is the frame's own.
    #[test]
    fn the_gathers_frustum_encloses_every_views_field() {
        let eye = Vec3::new(1000.0, 200.0, -3000.0);
        let forward = camera::direction(-20.0, 4.0);
        let views = stereo_preview((4032, 2240), forward, 1.1);
        let frustum = enclosing_frustum(eye, forward, &views);
        for view in &views {
            let [right, up, ahead] = view.axes();
            let t = view.lens.tangents();
            for (x, y) in [(t.left, t.down), (t.right, t.up), (t.left, t.up)] {
                let ray = Vec3::new(
                    ahead.x + right.x * x + up.x * y,
                    ahead.y + right.y * x + up.y * y,
                    ahead.z + right.z * x + up.z * y,
                );
                let depth = ray.dot(frustum.forward);
                assert!(ray.dot(frustum.right).abs() * frustum.k_side <= depth * 1.000_01);
                assert!(ray.dot(frustum.up).abs() * frustum.k_up <= depth * 1.000_01);
            }
        }
        let desktop = View::desktop((1920, 1080), forward, 1.1);
        let one = enclosing_frustum(eye, forward, &[desktop]);
        let own = reach::Frustum::looking(eye, forward, 1.1, 1920.0 / 1080.0);
        assert!(close(one.k_side, own.k_side, 1e-5) && close(one.k_up, own.k_up, 1e-5));
        assert_eq!((one.eye, one.forward), (own.eye, own.forward));
    }

    /// **A GPU test that hangs is aborted** after two minutes rather than
    /// left holding the GPU (`hardware::world`'s tests).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    /// The pixels of `frame`'s rectangle `rect` that differ in RGB from
    /// `alone`, a frame of that rectangle's size.
    fn differing(
        frame: &mercs_render::raster::Framebuffer,
        rect: Rect,
        alone: &mercs_render::raster::Framebuffer,
    ) -> usize {
        let (x0, w, h) = (rect.x as usize, rect.width as usize, rect.height as usize);
        assert_eq!((alone.width as usize, alone.height as usize), (w, h));
        (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let a = frame.colour[y * frame.width as usize + x0 + x];
                let b = alone.colour[y * w + x];
                a[..3] != b[..3]
            })
            .count()
    }

    /// `frame`'s rectangle `rect`, as a frame of its own.
    fn crop(
        frame: &mercs_render::raster::Framebuffer,
        rect: Rect,
    ) -> mercs_render::raster::Framebuffer {
        let (w, h) = (rect.width as u32, rect.height as u32);
        let mut out = mercs_render::raster::Framebuffer::new(w, h);
        for y in 0..h as usize {
            let from = (rect.y as usize + y) * frame.width as usize + rect.x as usize;
            out.colour[y * w as usize..(y + 1) * w as usize]
                .copy_from_slice(&frame.colour[from..from + w as usize]);
        }
        out
    }

    /// **How an eye drawn in its rectangle differs from the eye drawn alone
    /// at the origin**, in RGB.
    #[derive(Debug, Default)]
    struct Compared {
        /// Pixels that differ at all.
        differ: usize,
        /// The most levels one differs by in a channel.
        worst: u8,
        /// Those by more than [`ROUNDING_LEVELS`].
        far: usize,
        /// And of those, how many took a neighbouring pixel's colour
        /// (within 4 levels): a pixel on an edge that fell to the triangle
        /// beside it.
        far_on_an_edge: usize,
    }

    /// A difference of a level or two is a varying interpolated a hair
    /// apart and rounded the other way.
    const ROUNDING_LEVELS: u8 = 2;

    fn compared(
        frame: &mercs_render::raster::Framebuffer,
        rect: Rect,
        alone: &mercs_render::raster::Framebuffer,
    ) -> Compared {
        let ours = crop(frame, rect);
        let (w, h) = (i64::from(alone.width), i64::from(alone.height));
        let at =
            |f: &mercs_render::raster::Framebuffer, x: i64, y: i64| f.colour[(y * w + x) as usize];
        let mut out = Compared::default();
        for y in 0..h {
            for x in 0..w {
                let (a, b) = (at(&ours, x, y), at(alone, x, y));
                let difference = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
                if difference == 0 {
                    continue;
                }
                out.differ += 1;
                out.worst = out.worst.max(difference);
                if difference <= ROUNDING_LEVELS {
                    continue;
                }
                out.far += 1;
                let neighbour = (-1..=1)
                    .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
                    .filter(|&(dx, dy)| (dx, dy) != (0, 0))
                    .map(|(dx, dy)| (x + dx, y + dy))
                    .filter(|&(x, y)| x >= 0 && y >= 0 && x < w && y < h)
                    .any(|(qx, qy)| {
                        let q = at(alone, qx, qy);
                        (0..3).all(|c| a[c].abs_diff(q[c]) <= 4)
                    });
                out.far_on_an_edge += usize::from(neighbour);
            }
        }
        out
    }

    /// **The pixels an eye drawn at the origin of a frame of its own may
    /// differ in** from the same eye drawn in a rectangle 2,016 pixels to
    /// the right, per 100,000 of its pixels, and how many of them by more
    /// than [`ROUNDING_LEVELS`]. The rasteriser adds the rectangle's corner
    /// to every position before it snaps it to its sub-pixel grid, and a
    /// position near 4,000 keeps fewer bits of its fraction than one near
    /// 2,000, so an interpolated varying (the world's texels, the dash's
    /// screens' texel coordinates) rounds a hair apart: on `sig2scn1` about
    /// 1,200 pixels of the right eye by a level or two, and a handful by
    /// more where an edge or a glyph's edge falls the other way. The left
    /// eye, at the frame's corner, matches in every pixel. The views
    /// themselves share nothing they should not: each eye matches itself
    /// drawn alone in its own rectangle in every pixel.
    const ORIGIN_TOLERANCE: usize = 50;
    const ORIGIN_FAR: usize = 8;

    /// One eye's size: a headset's, per eye.
    const EYE: (u32, u32) = (2016, 2240);

    /// **The stereo tests' flight**: `sig2scn1` from the remade Catapult's
    /// cockpit under `ruleset`, powered and past the start-up as the
    /// self-test's frames are (so the dash's screens show their pages), a
    /// second in; a device for two eyes side by side and one for an eye
    /// alone, each holding the world, the Mechs and the interior; the world
    /// for the GPU renderer; and the stereo preview's two eyes.
    struct Stereo {
        client: crate::Client,
        pair: crate::hardware::Hardware,
        alone: crate::hardware::Hardware,
        resident: Option<crate::resident_world::ResidentWorld>,
        eyes: [View; 2],
    }

    /// `None` with no hardware device.
    fn stereo(
        bytes: &[u8],
        path: &str,
        ruleset: mercs_campaign::ruleset::Ruleset,
    ) -> Option<Stereo> {
        use crate::hardware::Hardware;
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation;
        use mercs_render::camera::ViewMode;
        let (eye_w, eye_h) = EYE;
        let arguments: Vec<String> = ["sig2scn1", "--mech", "catapult"]
            .map(String::from)
            .to_vec();
        let mut ruleset = ruleset;
        ruleset.presentation.mech_models = mercs_campaign::ruleset::MechModels::Remade;
        crate::campaign::pin_ruleset(Some(ruleset));
        let built = crate::build_mission(
            bytes,
            path,
            &arguments,
            Some("catapult".to_owned()),
            None,
            crate::audio::SoundHost::null(bytes),
        );
        crate::campaign::pin_ruleset(None);
        let mut client = built.expect("the mission builds").client;
        client.boot_watch.skip = true;
        client.runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
        for _ in 0..181 {
            client.step(&ActionState::default());
            client.leave_cockpit_due();
        }
        client.eight_bit = false;
        let (Ok(mut pair), Ok(mut alone)) = (
            Hardware::headless(2 * eye_w, eye_h),
            Hardware::headless(eye_w, eye_h),
        ) else {
            return None;
        };
        let floor = client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO);
        let mut resident = None;
        for device in [&mut pair, &mut alone] {
            device.upload_images(&client.world.images);
            let remade = client
                .remade
                .as_ref()
                .expect("the Catapult is drawn remade");
            remade
                .upload(device)
                .expect("the device holds the remade Mechs");
            let world = crate::resident_world::ResidentWorld::of(
                &client.world,
                &client.reach,
                floor.as_ref(),
            );
            assert!(world.upload(
                &client.world,
                floor.as_ref(),
                crate::resident_world::fan(),
                device
            ));
            resident = Some(world);
        }
        assert!(
            mercs_render::device::Device::holds_interior(&pair),
            "the interior is drawn"
        );
        let placement = client.placement(ViewMode::Cockpit);
        let eyes = stereo_preview(
            (2 * eye_w, eye_h),
            placement.forward(),
            client.fov_y(ViewMode::Cockpit),
        );
        Some(Stereo {
            client,
            pair,
            alone,
            resident,
            eyes,
        })
    }

    /// One frame of the world's passes from the cockpit, for `views`.
    fn draw_views(client: &crate::Client, device: &mut crate::hardware::Hardware, views: &[View]) {
        assert_eq!(device.begin_frame(client.background), Ok(true));
        let size = device.size();
        let mut laps = crate::Laps::new(None);
        crate::compose_world_views(
            device,
            size,
            client,
            mercs_render::camera::ViewMode::Cockpit,
            views,
            &mut laps,
        );
    }

    /// **Two eyes drawn at once are each eye drawn alone** (F5's
    /// acceptance): `sig2scn1` from the remade Catapult's cockpit, its
    /// interior, its dash and the world, under both presets and both world
    /// renderers. The stereo pair at a headset's per-eye size, 2016x2240
    /// each, side by side in one 4032x2240 frame, two off-axis fields 64 mm
    /// apart; and each eye alone in a 2016x2240 frame of its own, from the
    /// same camera; and each eye alone in its own rectangle of the pair's
    /// frame. Every pixel of each eye's rectangle must match the eye drawn
    /// alone in that rectangle; drawn at the origin of a frame of its own it
    /// may differ within [`ORIGIN_TOLERANCE`], for the reason given there.
    /// **The control**: the two eyes differ from each other.
    /// `MERCS_VIEWS_OUT=<folder>` writes the frames.
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU"]
    fn two_eyes_drawn_at_once_are_each_eye_drawn_alone() {
        use mercs_campaign::ruleset::Ruleset;
        // The far cascade every other frame (the owner's Q74 default) reads
        // the layer the last frame drew, so an eye drawn alone on another
        // frame sees it a frame older. This test compares the views' own
        // geometry: every frame draws its own cascades here.
        let mut env = crate::test_switches::Environment::hold();
        env.set("MERCS_SHADOW_REFRESH", "1");
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let out = std::env::var("MERCS_VIEWS_OUT").ok();
        let (eye_w, eye_h) = EYE;
        // The ground as this test's tolerance was measured on: the floor.
        // Since R8 Enhanced's column flies the relief at 20, whose ridges add
        // edges that fall the other way at the origin: each eye still matches
        // itself in its rectangle in every pixel, and the right eye drawn at
        // the origin differs in 3,239 pixels (the CPU world, past
        // ORIGIN_TOLERANCE's 2,257 at this size) against 1,250 on the floor.
        // This test compares the views, not the relief. The dash's
        // radar map is waited for: drawn on a thread and arriving between
        // draws, it differs in about 120,000.
        let _maps = crate::radar_map::wait_on_this_thread();
        let mut enhanced = Ruleset::ENHANCED;
        enhanced.rules.ground_relief = mercs_campaign::ruleset::GroundRelief::Flat;
        for (preset, ruleset) in [("enhanced", enhanced), ("classic", Ruleset::CLASSIC)] {
            let _watchdog = watchdog("two_eyes_drawn_at_once_are_each_eye_drawn_alone");
            let Some(Stereo {
                mut client,
                mut pair,
                mut alone,
                mut resident,
                eyes,
            }) = stereo(&bytes, &path, ruleset)
            else {
                eprintln!("no hardware device; skipped");
                return;
            };
            let draw =
                |client: &crate::Client, device: &mut crate::hardware::Hardware, views: &[View]| {
                    draw_views(client, device, views);
                    device.read_back().expect("the frame reads back")
                };
            let held = resident.take();
            for (renderer, world) in [("cpu", None), ("gpu", held)] {
                client.resident_world = world;
                let both = draw(&client, &mut pair, &eyes);
                // Each eye alone, in its own rectangle of the same frame,
                // and in a frame of its own at the origin.
                let shifted: Vec<_> = eyes
                    .iter()
                    .map(|eye| draw(&client, &mut pair, std::slice::from_ref(eye)))
                    .collect();
                let alone_frames: Vec<_> = eyes
                    .iter()
                    .map(|eye| {
                        let view = View {
                            rect: Rect::new(0, 0, eye_w as i32, eye_h as i32),
                            ..*eye
                        };
                        draw(&client, &mut alone, &[view])
                    })
                    .collect();
                let pixels = (eye_w * eye_h) as usize;
                let mut verdicts = Vec::new();
                for (k, eye) in eyes.iter().enumerate() {
                    let exact = differing(&both, eye.rect, &crop(&shifted[k], eye.rect));
                    let origin = compared(&both, eye.rect, &alone_frames[k]);
                    println!(
                        "views: {preset}, {renderer} world, eye {k}: {exact} pixels differ from the eye drawn alone in its rectangle; \
                         {} of {pixels} from the eye drawn alone in a frame of its own, at most {} levels, {} by more than {ROUNDING_LEVELS} \
                         ({} of them a neighbour's colour)",
                        origin.differ, origin.worst, origin.far, origin.far_on_an_edge
                    );
                    verdicts.push((k, exact, origin));
                }
                let parallax = differing(&both, eyes[0].rect, &alone_frames[1]);
                println!("views: {preset}, {renderer} world: the eyes differ in {parallax} pixels");
                if let Some(folder) = &out {
                    let _ = std::fs::create_dir_all(folder);
                    let write = |name: String, frame: &mercs_render::raster::Framebuffer| {
                        let png = mercs_render::png::encode_rgba(
                            frame.width,
                            frame.height,
                            &frame.colour,
                        );
                        std::fs::write(std::path::Path::new(folder).join(name), png)
                            .expect("the frame writes");
                    };
                    write(format!("{preset}-{renderer}-pair.png"), &both);
                    for (k, frame) in alone_frames.iter().enumerate() {
                        write(format!("{preset}-{renderer}-eye{k}-alone.png"), frame);
                    }
                }
                for (k, exact, origin) in verdicts {
                    assert_eq!(
                        exact, 0,
                        "{preset}, {renderer} world, eye {k}, in its rectangle"
                    );
                    assert!(
                        origin.differ <= ORIGIN_TOLERANCE * pixels / 100_000
                            && origin.far <= ORIGIN_FAR,
                        "{preset}, {renderer} world, eye {k}, at the origin: {origin:?}"
                    );
                }
                assert!(
                    parallax > pixels / 100,
                    "the control: two eyes are two pictures"
                );
                client.resident_world = None;
            }
        }
    }

    /// **What a second eye costs** (F5's measurement, beside the standard
    /// run's): the world's passes from the Catapult's cockpit at a
    /// headset's per-eye size, one eye in a frame of its own against two
    /// side by side, alternated in one process so both see the machine's
    /// same load: twelve rounds of twenty frames of each, after ten to
    /// warm, per preset and world renderer. Per frame, the CPU's time to
    /// compose and submit it, and the time until the device is idle after
    /// it. The HUD and the panes are not in it (they are drawn once a frame
    /// whatever the views), nor the dash's redraws (the flight stands
    /// still, so no page changes). Prints the medians.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU; a measurement: run alone with --nocapture"]
    fn a_second_eye_costs() {
        use mercs_campaign::ruleset::Ruleset;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let (eye_w, eye_h) = EYE;
        for (preset, ruleset) in [
            ("enhanced", Ruleset::ENHANCED),
            ("classic", Ruleset::CLASSIC),
        ] {
            let Some(Stereo {
                mut client,
                mut pair,
                mut alone,
                mut resident,
                eyes,
            }) = stereo(&bytes, &path, ruleset)
            else {
                eprintln!("no hardware device; skipped");
                return;
            };
            let one = View {
                rect: Rect::new(0, 0, eye_w as i32, eye_h as i32),
                ..eyes[0]
            };
            for renderer in ["cpu", "gpu"] {
                let _watchdog = watchdog("a_second_eye_costs");
                client.resident_world = if renderer == "gpu" {
                    resident.take()
                } else {
                    None
                };
                // Milliseconds: composing and submitting, and until idle.
                let mut times: [(Vec<f64>, Vec<f64>); 2] = Default::default();
                for round in 0..13 {
                    for (k, (device, views)) in [
                        (&mut alone, std::slice::from_ref(&one)),
                        (&mut pair, &eyes[..]),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        for _ in 0..if round == 0 { 10 } else { 20 } {
                            let began = std::time::Instant::now();
                            draw_views(&client, device, views);
                            let composed = began.elapsed().as_secs_f64() * 1e3;
                            device.wait().expect("the device finishes");
                            let idle = began.elapsed().as_secs_f64() * 1e3;
                            if round > 0 {
                                times[k].0.push(composed);
                                times[k].1.push(idle);
                            }
                        }
                    }
                }
                let median = |v: &mut Vec<f64>| {
                    v.sort_by(f64::total_cmp);
                    v[v.len() / 2]
                };
                let [(mut c1, mut i1), (mut c2, mut i2)] = times;
                let (c1, i1, c2, i2) = (
                    median(&mut c1),
                    median(&mut i1),
                    median(&mut c2),
                    median(&mut i2),
                );
                println!(
                    "views: {preset}, {renderer} world, {eye_w}x{eye_h} an eye, median of 240 frames: \
                     one eye {c1:.2} ms composed, {i1:.2} ms to idle; two eyes {c2:.2} ms composed ({:.2}x), \
                     {i2:.2} ms to idle ({:.2}x)",
                    c2 / c1,
                    i2 / i1
                );
                assert!(c1 > 0.0 && c2 > 0.0);
                if renderer == "gpu" {
                    resident = client.resident_world.take();
                }
            }
        }
    }

    /// **The world's runs move about a view's eye**: the translation less
    /// the offset, the linear part kept, and borrowed as they are with none.
    #[test]
    fn a_views_runs_are_placed_about_its_own_eye() {
        let draws = [ResidentWorldDraw {
            morph: 0.0,
            faces: 3..9,
            rows: [
                [0.0, 0.0, 1.0, 10.0],
                [0.0, 1.0, 0.0, -4.0],
                [-1.0, 0.0, 0.0, 2.5],
            ],
        }];
        let forward = camera::direction(0.0, 0.0);
        let [left, _] = stereo_preview((200, 100), forward, 1.0);
        let moved = left.draws_about_view(&draws);
        assert!(matches!(moved, std::borrow::Cow::Owned(_)));
        assert_eq!(moved[0].faces, 3..9);
        let offset = [left.offset.x, left.offset.y, left.offset.z];
        for ((moved, drawn), by) in moved[0].rows.iter().zip(&draws[0].rows).zip(offset) {
            assert_eq!(moved[..3], drawn[..3]);
            assert_eq!(moved[3], drawn[3] - by);
        }
        let desktop = View::desktop((200, 100), forward, 1.0);
        assert!(matches!(
            desktop.draws_about_view(&draws),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    /// **A view keeps every box its projection shows** (audit finding 4):
    /// boxes about an eye far from the origin, each sampled on a grid and
    /// projected through the view's own matrices from its eye; any sample on
    /// the frame means [`View::sees_box`] keeps the box. An off-axis eye that
    /// looks down and rolls, as a headset's does, and the desktop's. The
    /// cull must also reject: most boxes about the eye lie outside a field.
    #[test]
    fn a_view_keeps_every_box_its_projection_shows() {
        let eye = [164_677.25_f64, 1_234.5, -80_321.75];
        let forward = Vec3::new(0.3, -0.35, -0.89).normalised();
        let roll = Vec3::new(0.2, 1.0, 0.1);
        let up = forward.cross(roll).cross(forward).normalised();
        let headset = View {
            lens: Lens::OffAxis(Tangents::of_angles(-0.96, 0.77, -0.89, 0.81)),
            forward,
            up,
            ..View::desktop((100, 100), forward, 1.0)
        };
        let desktop = View::desktop((1920, 1080), forward, 1.1);
        // A small linear congruential generator: the same boxes each run.
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        for view in [headset, desktop] {
            let turn = Mat4::look_along(ZERO, view.forward, view.up);
            let projection = view.lens.projection(1.0, 1.0e6);
            let (mut shown, mut rejected) = (0, 0);
            for _ in 0..4_000 {
                let centre: [f64; 3] = std::array::from_fn(|i| eye[i] + (next() - 0.5) * 6_000.0);
                let half: [f64; 3] = std::array::from_fn(|_| 1.0 + next() * 400.0);
                let low: [f64; 3] = std::array::from_fn(|i| centre[i] - half[i]);
                let high: [f64; 3] = std::array::from_fn(|i| centre[i] + half[i]);
                let on_frame = (0..6 * 6 * 6).any(|n| {
                    let along = [n % 6, n / 6 % 6, n / 36].map(|k| k as f64 / 5.0);
                    let at = Vec3::new(
                        (low[0] + along[0] * (high[0] - low[0]) - eye[0]) as f32,
                        (low[1] + along[1] * (high[1] - low[1]) - eye[1]) as f32,
                        (low[2] + along[2] * (high[2] - low[2]) - eye[2]) as f32,
                    );
                    let [x, y, _, w] = projection.multiply(turn).transform_point(at);
                    w > 0.0 && x.abs() <= w && y.abs() <= w
                });
                let kept = view.sees_box(eye, low, high);
                assert!(
                    kept || !on_frame,
                    "{:?}: a box on the frame was culled: {low:?} to {high:?}",
                    view.lens
                );
                shown += usize::from(on_frame);
                rejected += usize::from(!kept);
            }
            assert!(
                shown > 200,
                "{:?}: only {shown} boxes on the frame",
                view.lens
            );
            assert!(rejected > 1_500, "{:?}: only {rejected} culled", view.lens);
        }
    }
}
