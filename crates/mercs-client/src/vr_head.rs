//! **The head in the cockpit** (V4 of
//! [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md),
//! with V7's rule for the jolts; ADR 0046, section 10).
//!
//! V3 drew both eyes about the untracked cockpit eye and divided the head's
//! own orientation back out, so the whole view turned with the head and
//! nothing stayed put. Here **the head is tracked and the world locked**:
//!
//! - **The reference** is the head's pose in the session's seated (`LOCAL`)
//!   space when it was last recentred, its yaw alone (gravity stays down)
//!   and its place: [`Head::recentre`]. Each eye's located pose is taken
//!   against it, so turning the head turns each eye **within the cockpit's
//!   own frame**, and leaning moves it. Turn the head and the cockpit's side
//!   comes into view; look down and the dash does; the world stays where it
//!   is.
//! - **The cockpit's own frame** is the frame the desktop's camera looks
//!   from ([`HeadFrames`], `Client::head_frames`): the torso's facing at the
//!   untracked cockpit eye. Under VR the glance and free look are left out
//!   of it by default, the head doing the looking ([`Glance`]).
//! - **The view follows the head up to the cockpit's faces** ([`LeanVolume`],
//!   ADR 0333): a box about the eye in the cockpit's own axes with no face of
//!   the package in it. What an eye could see cut, itself and its near
//!   rectangle ([`VR_COCKPIT_NEAR`]), is held inside that box; the head's own
//!   eyes past it, and the head past [`ORDINARY`] movement, darken the view.
//! - **Recentred** at the session's first pose that holds still, on the
//!   runtime's own recentre (`XrEventDataReferenceSpaceChangePending` for
//!   `LOCAL`), on a key (keypad 5, [`request_recentre`] from the flight's
//!   keys), on the controllers' `recentre` action, unbound by default, on
//!   closing the mission menu that paused, and when the headset is put back
//!   on. Each takes the *upright* head's place ([`reference_of`]).
//! - **The jolts move the cockpit round the head, never the view** (the
//!   owner's rule, V7): under VR the world is seen from the still cockpit
//!   eye, and the cockpit pass (the interior, the dash, the canopy, the
//!   player's own remade body) from the desktop's jolted one, so the cockpit
//!   is thrown and the world's direction is not. The walk's bob already
//!   bounces the cockpit about a smooth eye (`Client::eye_bob`), on the
//!   desktop as under VR; [`Bob::Eye`] puts it on the eye instead.
//!
//! **Presentation only**: nothing here reaches the simulation, its effects
//! viewer (the untracked cockpit eye, as on the desktop), a replay or a
//! checkpoint. With VR off nothing here runs.
//!
//! Levers: [`GLANCE_ENV`], [`JOLT_ENV`], [`BOB_ENV`], [`LEAN_ENV`],
//! [`HUD_ENV`], [`RESUME_ENV`]; the stand-in's head [`HEAD_ENV`].

use std::cell::Cell;

use mercs_render::camera::{self, ViewMode};
use mercs_render::math::Vec3;
use mercs_render::overlay::Rect;
use mercs_xr::session::frame_loop::{EyeView, product, quaternion_yaw_pitch, rotate};
use mercs_xr::session::swapchain::EYES;

use crate::views::{self, Aim, Lens, Pose, Tangents, View};

/// `replace` (the default) or `add`: whether under VR the head replaces
/// the glance and free look in the cockpit's frame, or adds to them.
pub const GLANCE_ENV: &str = "MERCS_VR_GLANCE";
/// `cockpit` (the default, the owner's rule) or `view`: whether under VR a
/// jolt throws the cockpit round the head, or the view as on the desktop.
pub const JOLT_ENV: &str = "MERCS_VR_JOLT";
/// `cockpit` (the default, the desktop's) or `eye`: whether under VR the
/// walk's bob bounces the cockpit about a smooth eye, or moves the eye.
pub const BOB_ENV: &str = "MERCS_VR_BOB";
/// `clamp` (the default) or `free`: whether the lean is held inside the
/// cockpit.
pub const LEAN_ENV: &str = "MERCS_VR_LEAN";
/// `on` (V5 default) or `off`: the floating canopy HUD and depth-correct aim.
pub const HUD_ENV: &str = "MERCS_VR_HUD";
/// `on` (the default) or `off`: whether the head is recentred when the
/// mission menu that paused is closed, and when the headset is put back on.
pub const RESUME_ENV: &str = "MERCS_VR_RECENTRE_ON_RESUME";
/// The stand-in's head: `swing` (V2's, the default), `still`, `tour`, `sway`, or
/// `pose:<yaw>,<pitch>,<roll>[,<x>,<y>,<z>]`
/// (`mercs_xr::session::frame_loop::HeadScript`).
pub const HEAD_ENV: &str = "MERCS_VR_HEAD";

/// The world's units in a metre, as [`views`] scales a headset's metres.
const UNITS: f32 = views::UNITS_PER_METRE;

/// **The cockpit pass's near distance for a headset's eye**, world units:
/// 2 cm, where the desktop's is the original's 8 (`COCKPIT_NEAR_PLANE`). A
/// leaning head brings the dash and the canopy closer than a fixed eye
/// ever comes, and the pass has its own sliver of the depth range, so the
/// shorter distance costs the world nothing. This project's, for VR.
pub const VR_COCKPIT_NEAR: f32 = 2.0;

/// **The room asked for about the resting eye**, world units, each way, and
/// where the search for the rest of it starts: 10 cm. More than an eye and its
/// near rectangle reach from the head's middle whichever way the head turns
/// (3.6 cm and 4.7), so a head at rest is never moved.
pub const HEAD_CLEARANCE: f32 = 10.0;

/// **The farthest a side is searched**, world units, each way (70 cm). Beyond
/// it a side is open, not limited.
pub const LEAN_REACH: f32 = 70.0;

/// **Ordinary seated movement about the reference**, world units, in the
/// cockpit's model axes (`+X` left, `+Y` up, `+Z` ahead): 10 cm to each side,
/// up, down and back, 15 ahead. Within it the view is never darkened, and it
/// is the first room the volume is given.
pub const ORDINARY: LeanVolume = LeanVolume {
    min: [-10.0, -10.0, -10.0],
    max: [10.0, 10.0, 15.0],
};

/// What the eyes and their near rectangles take beyond the head's middle with
/// the head facing ahead, world units: sides, up and down, ahead, back.
const BODY: ([f32; 3], [f32; 3]) = ([8.0, 5.0, 1.5], [8.0, 5.0, 3.5]);

/// How far off a face the near rectangle is held, world units (5 mm).
const FACE_MARGIN: f32 = 0.5;

/// **The narrowest triangle that is a face**, world units (0.1 mm): a package
/// carries triangles of no width, which draw nothing. The Commando's has 266
/// in one line 10 cm behind the eye and 10 to 16 over it, and they alone left
/// the head no room to rise.
const FACE_WIDTH: f32 = 0.01;

/// The volume's search step, world units (5 mm).
const LEAN_STEP: f32 = 0.5;

/// **How still a head has settled**: held within this place (metres) and
/// this turn (degrees) for [`STILL_NANOS`].
const STILL_METRES: f32 = 0.02;
const STILL_DEGREES: f32 = 4.0;
const STILL_NANOS: i64 = 500_000_000;
/// The longest a recentre waits for a head to settle, and for a tracked pose
/// where it does not ask for a settled one. Then it takes the pose there is.
const SETTLE_LIMIT_NANOS: i64 = 5_000_000_000;
const TRACKED_LIMIT_NANOS: i64 = 1_000_000_000;

/// **How far to the side a head may look and still mean ahead**, degrees, for
/// the recentres nobody asked for by name ([`Recentre::keeps_a_glance`]).
const GLANCE_DEGREES: f32 = 45.0;

/// **The eyes from the neck they turn about**, metres in the head's space
/// (`+Y` up, `-Z` ahead): 7.5 cm over it and 8 ahead, the figure the common
/// three-axis headsets' neck models use.
const NECK_TO_EYES: [f32; 3] = [0.0, 0.075, -0.08];

/// Whether the head replaces the glance and free look under VR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Glance {
    /// **The head does the looking** (the default): the cockpit's frame is
    /// the torso's, the glance and free look left out of it.
    #[default]
    Replace,
    /// The glance and free look turn the cockpit's frame, the head on top.
    Add,
}

/// Where a jolt goes under VR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Jolt {
    /// **The owner's rule**: the cockpit is thrown round the head.
    #[default]
    Cockpit,
    /// The desktop's: the view is.
    View,
}

/// Where the walk's bob goes under VR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bob {
    /// **The desktop's**: the cockpit bounces about a smooth eye.
    #[default]
    Cockpit,
    /// The eye bounces with the cockpit; the world bobs.
    Eye,
}

/// The levers, read once a flight.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    pub glance: Glance,
    pub jolt: Jolt,
    pub bob: Bob,
    /// The lean held inside the cockpit's volume.
    pub clamp: bool,
    /// Recentre when the menu that paused closes and when the headset is put
    /// back on ([`RESUME_ENV`]).
    pub on_resume: bool,
    /// V5's floating canopy HUD and scene-depth reticle.
    pub hud: bool,
    /// Lines for the log: a lever that did not read.
    pub warnings: Vec<String>,
}

impl Settings {
    #[must_use]
    pub fn from_env() -> Self {
        let read = |name: &str| std::env::var(name).ok();
        Self {
            on_resume: crate::vr_comfort::enabled(RESUME_ENV, true),
            ..Self::read(
                read(GLANCE_ENV).as_deref(),
                read(JOLT_ENV).as_deref(),
                read(BOB_ENV).as_deref(),
                read(LEAN_ENV).as_deref(),
                read(HUD_ENV).as_deref(),
            )
        }
    }

    /// From the levers' words; a word that does not read is said and left
    /// at the default.
    #[must_use]
    pub fn read(
        glance: Option<&str>,
        jolt: Option<&str>,
        bob: Option<&str>,
        lean: Option<&str>,
        hud: Option<&str>,
    ) -> Self {
        let mut settings = Self {
            clamp: true,
            on_resume: true,
            ..Self::default()
        };
        let mut word = |lever: &str, value: Option<&str>, choices: &[&str]| -> Option<usize> {
            let value = value?.trim().to_ascii_lowercase();
            if value.is_empty() {
                return None;
            }
            let found = choices.iter().position(|choice| *choice == value);
            if found.is_none() {
                settings.warnings.push(format!(
                    "vr: {lever}={value} is not one of {}; the default stands",
                    choices.join(", ")
                ));
            }
            found
        };
        let glance = word(GLANCE_ENV, glance, &["replace", "add"]);
        let jolt = word(JOLT_ENV, jolt, &["cockpit", "view"]);
        let bob = word(BOB_ENV, bob, &["cockpit", "eye"]);
        let lean = word(LEAN_ENV, lean, &["clamp", "free"]);
        let hud = word(HUD_ENV, hud, &["off", "on"]);
        if glance == Some(1) {
            settings.glance = Glance::Add;
        }
        if jolt == Some(1) {
            settings.jolt = Jolt::View;
        }
        if bob == Some(1) {
            settings.bob = Bob::Eye;
        }
        if lean == Some(1) {
            settings.clamp = false;
        }
        settings.hud = hud != Some(0);
        settings
    }
}

/// **One of the cockpit's frames**: which way it looks, its up, and its
/// eye's offset from the frame's eye (world units, carried, never derived
/// from two world points; [`View::offset`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub forward: Vec3,
    pub up: Vec3,
    pub offset: Vec3,
}

const WORLD_UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);

impl Frame {
    /// Looking along `forward` with the world's up, from the frame's eye.
    #[must_use]
    pub fn looking(forward: Vec3) -> Self {
        Self {
            forward,
            up: WORLD_UP,
            offset: ZERO,
        }
    }

    /// Its axes in the world's: right, up, ahead, as `Mat4::look_along`
    /// makes them.
    fn axes(&self) -> [Vec3; 3] {
        let ahead = self.forward.normalised();
        let right = ahead.cross(self.up).normalised();
        let up = right.cross(ahead);
        [right, up, ahead]
    }

    /// A vector in the head's space (`+X` right, `+Y` up, `-Z` ahead) in
    /// the world's axes.
    fn world(&self, v: [f32; 3]) -> Vec3 {
        let [right, up, ahead] = self.axes();
        Vec3::new(
            right.x * v[0] + up.x * v[1] - ahead.x * v[2],
            right.y * v[0] + up.y * v[1] - ahead.y * v[2],
            right.z * v[0] + up.z * v[1] - ahead.z * v[2],
        )
    }

    /// The world's vector `v` in the head's space.
    fn local(&self, v: Vec3) -> [f32; 3] {
        let [right, up, ahead] = self.axes();
        [v.dot(right), v.dot(up), -v.dot(ahead)]
    }

    /// **An eye turned by `turn` and standing `place` metres from the
    /// reference, in the head's space**: which way it looks, its up, and its
    /// offset from the frame's eye.
    fn eye(&self, turn: [f32; 4], place: [f32; 3]) -> (Vec3, Vec3, Vec3) {
        let forward = self.world(rotate(turn, [0.0, 0.0, -1.0]));
        let up = self.world(rotate(turn, [0.0, 1.0, 0.0]));
        let at = self.world(place.map(|c| c * UNITS));
        let offset = Vec3::new(
            self.offset.x + at.x,
            self.offset.y + at.y,
            self.offset.z + at.z,
        );
        (forward, up, offset)
    }
}

/// **The frames a frame's eyes are composed in** (`Client::head_frames`):
/// the world's and the cockpit pass's, and the cockpit's own rotation and
/// lean volume where it has them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadFrames {
    /// What the world is seen from: under VR in the cockpit, the still
    /// cockpit eye (no jolt), the glance and free look per [`Glance`].
    pub world: Frame,
    /// What the cockpit's pass is drawn from: the desktop's camera, its
    /// jolt included; the world's where nothing throws the cockpit.
    pub cockpit: Frame,
    /// The cockpit's model axes in the world's (`Client::cockpit_rotation`,
    /// rows), for the lean volume; `None` out of the cockpit.
    pub model: Option<[[f32; 3]; 3]>,
}

impl HeadFrames {
    /// One frame for both: the camera looking along `forward` from the
    /// frame's eye (out of the cockpit, and every frame with nothing to
    /// split).
    #[must_use]
    pub fn plain(forward: Vec3) -> Self {
        Self {
            world: Frame::looking(forward),
            cockpit: Frame::looking(forward),
            model: None,
        }
    }
}

/// **The room about the eye in the cockpit**: a box in the cockpit's model
/// axes (world units; `+X` the pilot's left, `+Y` up, `+Z` ahead, as the
/// package's are) with no face of the package in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeanVolume {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// Whether a triangle is wide enough to be drawn ([`FACE_WIDTH`]).
fn is_a_face(t: &[[f32; 3]; 3]) -> bool {
    let edges = [sub(t[1], t[0]), sub(t[2], t[1]), sub(t[0], t[2])];
    let normal = cross(edges[0], edges[1]);
    let longest = edges.iter().map(|e| dot(*e, *e)).fold(0.0, f32::max);
    // Twice the area over the longest edge, squared on both sides.
    dot(normal, normal) > FACE_WIDTH * FACE_WIDTH * longest
}

impl LeanVolume {
    /// **`at` moved as little as keeps `low` to `high` about it inside the
    /// box** (what the eyes take on each side of the head's middle). Where
    /// the box is narrower than that, the place nearest the resting eye.
    #[must_use]
    pub fn hold(&self, at: [f32; 3], low: [f32; 3], high: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| {
            let (from, to) = (self.min[i] - low[i], self.max[i] - high[i]);
            if from <= to {
                at[i].clamp(from, to)
            } else {
                0.0_f32.clamp(to, from)
            }
        })
    }

    /// How far `point` stands outside the box, each axis with its sign.
    #[must_use]
    pub fn past(&self, point: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| point[i] - point[i].clamp(self.min[i], self.max[i]))
    }

    /// **Measured from triangles about the eye** (model axes, world units):
    /// a box `room` each way about the eye, grown a step at a time while the
    /// step meets no face, always the side that has least; first to the room
    /// [`ORDINARY`] movement takes, then to `reach`. Triangles of no width
    /// ([`FACE_WIDTH`]) are not faces. Where a face is nearer the eye than
    /// `room` the box starts as much smaller, down to nothing: the view then
    /// stays at the eye, never inside a wall.
    #[must_use]
    pub fn measure(triangles: &[[[f32; 3]; 3]], room: f32, reach: f32) -> Self {
        // Each face with its bounds, low and high.
        type Bounded<'a> = ([f32; 3], [f32; 3], &'a [[f32; 3]; 3]);
        let faces: Vec<Bounded> = triangles
            .iter()
            .filter(|t| is_a_face(t))
            .map(|t| {
                (
                    std::array::from_fn(|i| t[0][i].min(t[1][i]).min(t[2][i])),
                    std::array::from_fn(|i| t[0][i].max(t[1][i]).max(t[2][i])),
                    t,
                )
            })
            .collect();
        let free = |low: [f32; 3], high: [f32; 3]| {
            let centre: [f32; 3] = std::array::from_fn(|i| 0.5 * (low[i] + high[i]));
            let half: [f32; 3] = std::array::from_fn(|i| 0.5 * (high[i] - low[i]));
            !faces.iter().any(|(a, b, t)| {
                (0..3).all(|i| a[i] <= high[i] && b[i] >= low[i])
                    && triangle_meets_box(centre, half, t)
            })
        };
        let mut start = room;
        while start > 0.0 && !free([-start; 3], [start; 3]) {
            start = (start - LEAN_STEP).max(0.0);
        }
        // Each side's extent from the eye: the three minima, the three maxima.
        let mut sides = [start; 6];
        let ordinary: [f32; 6] = std::array::from_fn(|k| {
            let i = k % 3;
            if k < 3 {
                BODY.0[i] - ORDINARY.min[i]
            } else {
                ORDINARY.max[i] + BODY.1[i]
            }
        });
        let bounds = |sides: &[f32; 6]| -> ([f32; 3], [f32; 3]) {
            (
                std::array::from_fn(|i| -sides[i]),
                std::array::from_fn(|i| sides[i + 3]),
            )
        };
        if start > 0.0 {
            for target in [ordinary, [reach; 6]] {
                let mut open: [bool; 6] = std::array::from_fn(|k| sides[k] < target[k]);
                while let Some(k) = (0..6)
                    .filter(|k| open[*k])
                    .min_by(|a, b| sides[*a].total_cmp(&sides[*b]))
                {
                    // The slab the step adds; the box already passed.
                    let to = (sides[k] + LEAN_STEP).min(target[k]);
                    let (mut low, mut high) = bounds(&sides);
                    if k < 3 {
                        (low[k], high[k]) = (-to, -sides[k]);
                    } else {
                        (low[k - 3], high[k - 3]) = (sides[k], to);
                    }
                    if free(low, high) {
                        sides[k] = to;
                        open[k] = to < target[k];
                    } else {
                        open[k] = false;
                    }
                }
            }
        }
        let (min, max) = bounds(&sides);
        Self { min, max }
    }

    /// **The remade cockpit's**, from its package's triangles (every part,
    /// the glass included), at [`HEAD_CLEARANCE`] and [`LEAN_REACH`].
    #[must_use]
    pub fn of_interior(interior: &crate::remake_cockpit::Interior) -> Self {
        Self::measure(&triangles_of(interior), HEAD_CLEARANCE, LEAN_REACH)
    }
}

/// The interior's triangles, in its model axes about the eye.
fn triangles_of(interior: &crate::remake_cockpit::Interior) -> Vec<[[f32; 3]; 3]> {
    interior
        .indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]].map(|i| interior.vertices[i as usize].position))
        .collect()
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// **Whether a triangle meets a box** (the separating axes: the box's
/// three, the triangle's normal, and the nine crosses of the box's axes with
/// its edges).
#[must_use]
pub fn triangle_meets_box(centre: [f32; 3], half: [f32; 3], triangle: &[[f32; 3]; 3]) -> bool {
    let v = triangle.map(|p| sub(p, centre));
    let separated = |axis: [f32; 3]| {
        let p = v.map(|corner| dot(corner, axis));
        let reach = half[0] * axis[0].abs() + half[1] * axis[1].abs() + half[2] * axis[2].abs();
        p[0].min(p[1]).min(p[2]) > reach || p[0].max(p[1]).max(p[2]) < -reach
    };
    for i in 0..3 {
        let mut unit = [0.0; 3];
        unit[i] = 1.0;
        if separated(unit) {
            return false;
        }
    }
    let edges = [sub(v[1], v[0]), sub(v[2], v[1]), sub(v[0], v[2])];
    if separated(cross(edges[0], edges[1])) {
        return false;
    }
    for i in 0..3 {
        let mut unit = [0.0; 3];
        unit[i] = 1.0;
        for edge in edges {
            let axis = cross(unit, edge);
            if dot(axis, axis) > 1e-12 && separated(axis) {
                return false;
            }
        }
    }
    true
}

/// **Whether a view's near rectangle cuts a face**: the box about the eye and
/// the rectangle, in the cockpit's model axes, meets one.
#[cfg(test)]
pub(crate) fn sees_inside(view: &View, model: &[[f32; 3]; 3], faces: &[[[f32; 3]; 3]]) -> bool {
    let aim = view.cockpit.expect("a headset's eye");
    let frame = Frame {
        forward: aim.forward,
        up: aim.up,
        offset: ZERO,
    };
    let in_model = |v: Vec3| -> [f32; 3] {
        std::array::from_fn(|c| Vec3::new(model[0][c], model[1][c], model[2][c]).dot(v))
    };
    let eye = in_model(aim.offset);
    let (mut low, mut high) = (eye, eye);
    let t = view.lens.tangents();
    for x in [t.left, t.right] {
        for y in [t.down, t.up] {
            let corner = in_model(frame.world([x * aim.near, y * aim.near, -aim.near]));
            for i in 0..3 {
                low[i] = low[i].min(eye[i] + corner[i]);
                high[i] = high[i].max(eye[i] + corner[i]);
            }
        }
    }
    let centre = std::array::from_fn(|i| 0.5 * (low[i] + high[i]));
    let half = std::array::from_fn(|i| 0.5 * (high[i] - low[i]));
    faces.iter().any(|t| triangle_meets_box(centre, half, t))
}

/// **Why the head was recentred.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recentre {
    /// The session's first pose: the first one located, and then the first
    /// that has settled.
    FirstPose,
    /// The runtime's own recentre (its seated space moved).
    Runtime,
    /// The flight's key ([`RECENTRE_KEY`]).
    Key,
    /// The controllers' `recentre` action.
    Action,
    /// The mission menu that paused was closed.
    Resume,
    /// The headset was put back on (the session was hidden and is shown).
    PutOn,
}

impl Recentre {
    /// For the log.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::FirstPose => "at the session's first pose",
            Self::Runtime => "by the runtime (its seated space moved)",
            Self::Key => "by the key (keypad 5)",
            Self::Action => "by the controllers' recentre action",
            Self::Resume => "on unpausing",
            Self::PutOn => "on the headset being put back on",
        }
    }

    /// Whether it waits for the head to settle: nobody asked for it, and the
    /// headset may still be going on.
    const fn settles(self) -> bool {
        matches!(self, Self::FirstPose | Self::PutOn)
    }

    /// Whether a head looking far to the side keeps the heading it had: the
    /// player did not ask to be turned, so a glance does not turn the cockpit.
    const fn keeps_a_glance(self) -> bool {
        matches!(self, Self::Resume | Self::PutOn)
    }
}

/// **The flight's recentre key**: keypad 5. Free in this client and in the
/// live key files' actions: `GAMEKEY.MAP` binds nothing to it, and
/// `INPUTW.MAP` binds `Keypad5` to the original's four resets
/// (`torso_tilt_reset`, `pilot_tilt_reset`, `torso_pan_reset`,
/// `pilot_pan_reset`), the pilot's look and the torso set straight, which
/// this client's `Home` covers for the torso. The head's recentre is the
/// pilot's look set straight, so the key keeps its sense. Recorded in
/// `docs/divergences-from-the-original.md`.
pub const RECENTRE_KEY: winit::keyboard::KeyCode = winit::keyboard::KeyCode::Numpad5;

thread_local! {
    /// A recentre asked for by the key or the controllers, not yet taken.
    /// On the main thread, where the window's loop and the pad run.
    static REQUESTED: Cell<Option<Recentre>> = const { Cell::new(None) };
}

/// **Ask for the head to be recentred** at the next located pose. With VR
/// off nothing takes it, and the next ask replaces it.
pub fn request_recentre(why: Recentre) {
    REQUESTED.with(|cell| cell.set(Some(why)));
}

/// The recentre asked for since the last call, taken.
#[must_use]
pub fn take_recentre_request() -> Option<Recentre> {
    REQUESTED.with(Cell::take)
}

/// The heading of an orientation, radians (left positive), and level.
fn heading_of(orientation: [f32; 4]) -> f32 {
    let ahead = rotate(orientation, [0.0, 0.0, -1.0]);
    // Looking straight up or down the head's up points the way it faces.
    let along = if ahead[0].hypot(ahead[2]) > 1e-3 {
        ahead
    } else {
        let up = rotate(orientation, [0.0, 1.0, 0.0]);
        if ahead[1] < 0.0 { up } else { up.map(|c| -c) }
    };
    (-along[0]).atan2(-along[2])
}

/// **The reference a head is recentred to**: its heading alone, so gravity
/// stays down whatever the head's pitch and roll, and the place its eyes have
/// once it is upright again. A head bent 40 degrees down to find a key has its
/// eyes 7 cm lower and 3 further ahead by the neck's turn alone
/// ([`NECK_TO_EYES`]), and taken as it is it would leave the head at rest
/// above and behind its reference.
#[must_use]
pub fn reference_of(head: &Pose) -> Pose {
    upright(head, heading_of(head.orientation))
}

/// The head upright and level about its neck, facing `yaw`.
fn upright(head: &Pose, yaw: f32) -> Pose {
    let orientation = quaternion_yaw_pitch(yaw, 0.0);
    let bent = rotate(head.orientation, NECK_TO_EYES);
    let level = rotate(orientation, NECK_TO_EYES);
    Pose {
        orientation,
        position: std::array::from_fn(|i| head.position[i] - bent[i] + level[i]),
    }
}

/// How far apart two poses are: metres, and degrees of turn.
fn apart(a: &Pose, b: &Pose) -> (f32, f32) {
    let moved = sub(a.position, b.position);
    let same: f32 = (0..4).map(|i| a.orientation[i] * b.orientation[i]).sum();
    (
        dot(moved, moved).sqrt(),
        2.0 * same.abs().min(1.0).acos().to_degrees(),
    )
}

/// **When a pose was located, and how well** ([`Head::located`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sight {
    /// The display time it was located for, nanoseconds on the session's
    /// clock.
    pub nanos: i64,
    /// Whether the runtime was tracking both its place and its turn; `None`
    /// where there is no runtime to say (the stand-in).
    pub tracked: Option<bool>,
}

/// What the composition did with the lean, for the report and the tests.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lean {
    /// The head's middle from the reference, metres, in the head's space.
    pub head: [f32; 3],
    /// How far the clamp moved it, metres.
    pub clamped: f32,
    /// **How far an eye, unheld, is past the cockpit's faces with the head
    /// past [`ORDINARY`] movement**, metres: what darkens the view.
    pub excess: f32,
    /// Where the head stands unheld, from the reference, in the cockpit's
    /// model axes, world units (zero where no volume was measured).
    pub at: [f32; 3],
    /// **Each eye against the reference** (N07's trace): its turn and its
    /// place, metres in the head's space, the clamp's shift included.
    pub eyes: [EyeStage; EYES],
}

/// One eye taken against the reference, before the cockpit's frames place
/// it in the world ([`compose`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EyeStage {
    pub turn: [f32; 4],
    pub place: [f32; 3],
}

/// **The two eyes' views, the head tracked and the world locked**: each
/// located eye taken against `reference` and placed in `frames.world` for
/// the world and `frames.cockpit` for the cockpit pass, the head's middle
/// held inside `volume` (with `frames.model`), each view in its `rects`.
#[must_use]
pub fn compose(
    frames: &HeadFrames,
    reference: &Pose,
    eyes: &[EyeView; EYES],
    volume: Option<&LeanVolume>,
    rects: [Rect; EYES],
) -> ([View; EYES], Lean) {
    let inverse = [
        -reference.orientation[0],
        -reference.orientation[1],
        -reference.orientation[2],
        reference.orientation[3],
    ];
    let against = |p: [f32; 3]| rotate(inverse, sub(p, reference.position));
    let head = Pose::between(&eyes[0], &eyes[1]);
    let middle = against(head.position);
    // **The lean, held in the cockpit**: what the eyes could see cut, taken
    // about the head's middle in the cockpit's model axes, held inside the
    // volume, and every eye moved by as much.
    let mut shift = [0.0_f32; 3];
    let (mut excess, mut stood) = (0.0_f32, [0.0_f32; 3]);
    if let (Some(volume), Some(model)) = (volume, frames.model) {
        let column = |c: usize| Vec3::new(model[0][c], model[1][c], model[2][c]);
        let in_model = |metres: [f32; 3]| -> [f32; 3] {
            let world = frames.cockpit.world(metres.map(|c| c * UNITS));
            std::array::from_fn(|c| column(c).dot(world))
        };
        let at = in_model(middle);
        let (mut low, mut high) = ([0.0_f32; 3], [0.0_f32; 3]);
        let mut outside = 0.0_f32;
        for eye in eyes {
            let place = in_model(sub(against(eye.position), middle));
            let past = volume.past(std::array::from_fn(|i| at[i] + place[i]));
            outside = outside.max(dot(past, past).sqrt());
            let turn = product(inverse, eye.orientation);
            let near = VR_COCKPIT_NEAR / UNITS;
            let (x, y) = (
                [eye.fov.left, eye.fov.right].map(|a| a.tan() * near),
                [eye.fov.down, eye.fov.up].map(|a| a.tan() * near),
            );
            let corners = [[x[0], y[0]], [x[0], y[1]], [x[1], y[0]], [x[1], y[1]]]
                .map(|[x, y]| in_model(rotate(turn, [x, y, -near])));
            for i in 0..3 {
                low[i] = low[i].min(place[i] - FACE_MARGIN);
                high[i] = high[i].max(place[i] + FACE_MARGIN);
                for corner in &corners {
                    low[i] = low[i].min(place[i] + corner[i] - FACE_MARGIN);
                    high[i] = high[i].max(place[i] + corner[i] + FACE_MARGIN);
                }
            }
        }
        let beyond = ORDINARY.past(at);
        excess = outside.min(dot(beyond, beyond).sqrt()) / UNITS;
        stood = at;
        let held = volume.hold(at, low, high);
        if held != at {
            let moved = (0..3).fold(ZERO, |sum, c| {
                let by = held[c] - at[c];
                let axis = column(c);
                Vec3::new(
                    sum.x + axis.x * by,
                    sum.y + axis.y * by,
                    sum.z + axis.z * by,
                )
            });
            shift = frames.cockpit.local(moved).map(|c| c / UNITS);
        }
    }
    let stages: [EyeStage; EYES] = std::array::from_fn(|index| {
        let eye = &eyes[index];
        let place = against(eye.position);
        EyeStage {
            turn: product(inverse, eye.orientation),
            place: std::array::from_fn(|i| place[i] + shift[i]),
        }
    });
    let lean = Lean {
        head: std::array::from_fn(|i| middle[i] + shift[i]),
        clamped: dot(shift, shift).sqrt(),
        excess,
        at: stood,
        eyes: stages,
    };
    let split = frames.cockpit != frames.world;
    let views = std::array::from_fn(|index| {
        let eye = &eyes[index];
        let EyeStage { turn, place } = stages[index];
        let (forward, up, offset) = frames.world.eye(turn, place);
        let cockpit = if split {
            frames.cockpit.eye(turn, place)
        } else {
            (forward, up, offset)
        };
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
            cockpit: Some(Aim {
                forward: cockpit.0,
                up: cockpit.1,
                offset: cockpit.2,
                near: VR_COCKPIT_NEAR,
            }),
        }
    });
    (views, lean)
}

/// **A recentre waiting for its pose**: why, since when, and the pose the
/// head has kept to, with when it came to it.
struct Due {
    why: Recentre,
    since: i64,
    still: (i64, Pose),
}

/// **The head's state in a flight**: the levers, the reference, and the
/// lean volume of the cockpit it was measured for.
pub struct Head {
    pub settings: Settings,
    reference: Option<Pose>,
    /// Why the reference was taken last, and when (the session's clock).
    taken: Option<(Recentre, i64)>,
    /// A recentre asked for whose pose has not come yet.
    due: Option<Due>,
    /// The last located pose's time.
    now: i64,
    /// A half-dark view has been said this flight.
    said_dark: bool,
    /// Recentres, per trigger, for the log and the tests, in
    /// [`Recentre`]'s order.
    pub recentres: [u32; 6],
    /// The interior the volume was measured from (by its address), and the
    /// volume.
    volume: Option<(usize, Option<LeanVolume>)>,
    /// The last frame's lean.
    pub lean: Lean,
}

impl Head {
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        for line in &settings.warnings {
            println!("{line}");
        }
        Self {
            settings,
            reference: None,
            taken: None,
            due: None,
            now: 0,
            said_dark: false,
            recentres: [0; 6],
            volume: None,
            lean: Lean::default(),
        }
    }

    /// The reference the eyes are taken against, once recentred.
    #[must_use]
    pub fn reference(&self) -> Option<&Pose> {
        self.reference.as_ref()
    }

    /// **Another flight of the same session**: the reference stays; the
    /// cockpit is measured afresh, and what is said once a flight is said
    /// again.
    pub fn another_flight(&mut self) {
        self.volume = None;
        self.said_dark = false;
    }

    /// **Recentre on `head`**: its heading alone and its upright place. A
    /// recentre nobody asked for by name keeps the heading of a head that is
    /// looking aside ([`Recentre::keeps_a_glance`]).
    fn recentre(&mut self, head: &Pose, why: Recentre) {
        let yaw = heading_of(head.orientation);
        let kept = self
            .reference
            .filter(|_| why.keeps_a_glance())
            .map(|old| heading_of(old.orientation))
            .filter(|old| {
                let off = yaw - old;
                off.sin().atan2(off.cos()).abs().to_degrees() > GLANCE_DEGREES
            });
        self.reference = Some(kept.map_or_else(|| reference_of(head), |old| upright(head, old)));
        self.recentres[why as usize] += 1;
        self.taken = Some((why, self.now));
        println!(
            "vr: the head recentred {}{}",
            why.says(),
            if kept.is_some() {
                ", its place alone (it looks aside)"
            } else {
                ""
            }
        );
    }

    /// **This frame's recentre, if any is due**, on the located `eyes`: the
    /// first pose, then the runtime's (`runtime_moved`), the headset put back
    /// on (`put_on`), or a key's, the controllers' or the menu's ask. The
    /// first pose is taken as it comes, so there is something to draw
    /// against, and again once it is tracked and has settled; every other is
    /// taken at the first tracked pose, the headset's own once settled, and
    /// each wait has its limit. Why it recentred, where it did.
    pub fn located(
        &mut self,
        eyes: &[EyeView; EYES],
        runtime_moved: bool,
        put_on: bool,
        sight: Sight,
    ) -> Option<Recentre> {
        let head = Pose::between(&eyes[0], &eyes[1]);
        self.now = sight.nanos;
        let asked = take_recentre_request().filter(|why| {
            self.settings.on_resume || !matches!(why, Recentre::Resume | Recentre::PutOn)
        });
        let first = self.reference.is_none();
        let ask = if first {
            Some(Recentre::FirstPose)
        } else if runtime_moved {
            Some(Recentre::Runtime)
        } else if put_on && self.settings.on_resume {
            Some(Recentre::PutOn)
        } else {
            asked
        };
        if let Some(why) = ask {
            self.due = Some(Due {
                why,
                since: sight.nanos,
                still: (sight.nanos, head),
            });
        }
        if first {
            self.recentre(&head, Recentre::FirstPose);
            // With no runtime there is no headset to go on.
            if sight.tracked.is_none() {
                self.due = None;
            }
            return Some(Recentre::FirstPose);
        }
        let due = self.due.as_mut()?;
        let (moved, turned) = apart(&head, &due.still.1);
        let tracked = sight.tracked != Some(false);
        if moved > STILL_METRES || turned > STILL_DEGREES || !tracked {
            due.still = (sight.nanos, head);
        }
        let (still, limit) = if due.why.settles() {
            (STILL_NANOS, SETTLE_LIMIT_NANOS)
        } else {
            (0, TRACKED_LIMIT_NANOS)
        };
        let settled = tracked && sight.nanos.saturating_sub(due.still.0) >= still;
        if !settled && sight.nanos.saturating_sub(due.since) < limit {
            return None;
        }
        let why = due.why;
        self.due = None;
        self.recentre(&head, why);
        Some(why)
    }

    /// **The first time this flight the view goes half dark**: which side,
    /// by how much, and the reference's age and reason, so that a player's
    /// log answers the question by itself.
    pub fn say_dark(&mut self, fade: f32) -> Option<String> {
        if fade < 0.5 || self.said_dark {
            return None;
        }
        self.said_dark = true;
        // The side the head is furthest past its ordinary movement on.
        let beyond = ORDINARY.past(self.lean.at);
        let axis = (0..3).max_by(|a, b| beyond[*a].abs().total_cmp(&beyond[*b].abs()))?;
        let side = [
            ["to the right", "to the left"],
            ["down", "up"],
            ["back", "ahead"],
        ][axis][usize::from(beyond[axis] > 0.0)];
        let (why, at) = self.taken?;
        #[allow(clippy::cast_precision_loss)]
        let age = self.now.saturating_sub(at) as f64 * 1e-9;
        let [x, y, z] = self.lean.at;
        Some(format!(
            "vr: the view is {:.0}% dark: the head is {:.1} cm {side} of where it was recentred, an eye {:.1} cm past the cockpit's face (left {x:.1}, up {y:.1}, ahead {z:.1} cm); recentred {age:.0} s ago {}",
            fade * 100.0,
            self.lean.at[axis].abs(),
            self.lean.excess * 100.0,
            why.says()
        ))
    }

    /// **The lean volume for the cockpit drawn**: measured once per
    /// interior, said once; `None` with no remade interior (the archive's
    /// shell is not measured, and the lean is free there) or with the
    /// clamp off.
    pub fn volume(
        &mut self,
        interior: Option<&crate::remake_cockpit::Interior>,
    ) -> Option<LeanVolume> {
        if !self.settings.clamp {
            return None;
        }
        let interior = interior?;
        let key = std::ptr::from_ref(interior) as usize;
        if let Some((held, volume)) = self.volume
            && held == key
        {
            return volume;
        }
        let started = std::time::Instant::now();
        let v = LeanVolume::of_interior(interior);
        println!(
            "vr: the cockpit's faces stand {:.1} cm to the left, {:.1} to the right, {:.1} up, {:.1} down, {:.1} ahead, {:.1} back of the eye; the view follows the head to them and darkens past them (measured in {:.0} ms)",
            v.max[0],
            -v.min[0],
            v.max[1],
            -v.min[1],
            v.max[2],
            -v.min[2],
            started.elapsed().as_secs_f64() * 1e3
        );
        let volume = Some(v);
        self.volume = Some((key, volume));
        volume
    }

    /// **The eyes' views this frame**, against the reference; `None` before
    /// the first recentre.
    pub fn views(
        &mut self,
        frames: &HeadFrames,
        eyes: &[EyeView; EYES],
        volume: Option<&LeanVolume>,
        rects: [Rect; EYES],
    ) -> Option<[View; EYES]> {
        let reference = self.reference?;
        let (views, lean) = compose(frames, &reference, eyes, volume, rects);
        self.lean = lean;
        Some(views)
    }
}

impl crate::Client {
    /// **The cockpit's frames for a headset's eyes** (V4): the world seen
    /// from the still cockpit eye and the cockpit pass from the desktop's
    /// jolted one ([`Jolt`]), the glance and free look in or out
    /// ([`Glance`]), the bob on the cockpit or the eye ([`Bob`]). Offsets
    /// are from the frame's own eye, `Client::placement`'s, which stays the
    /// simulation's effects viewer. Out of the cockpit, or under a review or
    /// an inspection camera, one plain frame.
    pub(crate) fn head_frames(&self, view: ViewMode, settings: &Settings) -> HeadFrames {
        let anchor = self.placement(view);
        if view != ViewMode::Cockpit || self.review_camera.is_some() || self.inspection().is_some()
        {
            return HeadFrames::plain(anchor.forward());
        }
        let mut subject = self.view_subject();
        if settings.glance == Glance::Replace {
            subject.glance_degrees = 0.0;
            subject.look_pitch_degrees = 0.0;
        }
        // As `Client::placement` jolts the desktop's camera: the jolt's
        // turn about the eye and its shift of the eye, in the world's axes.
        let jolt = self.jolt_now();
        // **The recoil in a headset** (`recoil`, ADR 0228; off unless the
        // VR tab's *Recoil* asks, `Client::step_recoil`): its turn throws
        // the cockpit as the jolt's does, under the same rule, its roll on
        // the cockpit's up; its push is the desktop's alone.
        let kick = if self.headset {
            self.recoil_now()
        } else {
            crate::recoil::Kick::default()
        };
        let still = camera::place(subject, ViewMode::Cockpit, 0.0, 0.0);
        let mut thrown = subject;
        thrown.glance_degrees += jolt.yaw + kick.yaw;
        thrown.look_pitch_degrees -= jolt.pitch - kick.pitch_up;
        let jolted = camera::place(thrown, ViewMode::Cockpit, 0.0, 0.0);
        let bob = match settings.bob {
            Bob::Cockpit => ZERO,
            Bob::Eye => {
                let [x, y, z] = self.eye_bob_world();
                Vec3::new(x, y, z)
            }
        };
        // The frame's eye is the jolted one: the cockpit pass looks from it
        // as the desktop does, and the still world from the shift back.
        let cockpit = Frame {
            forward: jolted.forward(),
            up: crate::recoil::rolled(jolted.forward(), WORLD_UP, kick.roll),
            offset: bob,
        };
        let world = match settings.jolt {
            Jolt::View => cockpit,
            Jolt::Cockpit => {
                let [x, y, z] = jolt.shift;
                Frame {
                    forward: still.forward(),
                    up: WORLD_UP,
                    offset: Vec3::new(bob.x - x, bob.y - y, bob.z - z),
                }
            }
        };
        HeadFrames {
            world,
            cockpit,
            model: self.cockpit_rotation(),
        }
    }

    /// The remade cockpit's interior, where the player's is drawn.
    pub(crate) fn drawn_interior(&self) -> Option<&crate::remake_cockpit::Interior> {
        self.remade
            .as_ref()
            .and_then(|mission| mission.cockpit())
            .map(AsRef::as_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::camera::direction;
    use mercs_xr::session::frame_loop::{HeadPose, StandIn};

    const RECTS: [Rect; EYES] = [Rect::new(0, 0, 512, 512), Rect::new(512, 0, 512, 512)];

    fn close(a: Vec3, b: Vec3, tolerance: f32) -> bool {
        a.minus(b).length() <= tolerance
    }

    fn at_rest() -> Pose {
        reference_of(&Pose::between(
            &StandIn::eyes_at(HeadPose::default(), 1.0)[0],
            &StandIn::eyes_at(HeadPose::default(), 1.0)[1],
        ))
    }

    fn pose(yaw: f32, pitch: f32, roll: f32, position: [f32; 3]) -> [EyeView; EYES] {
        StandIn::eyes_at(
            HeadPose {
                yaw_degrees: yaw,
                pitch_degrees: pitch,
                roll_degrees: roll,
                position,
            },
            1.0,
        )
    }

    include!("vr_head_tests.rs");

    /// **The levers read**: the defaults are the head replacing the glance,
    /// the jolt on the cockpit, the bob on the cockpit, the lean clamped and
    /// the floating HUD on; each other word reads; a stray one is said.
    #[test]
    fn the_levers_read_with_their_defaults() {
        let defaults = Settings::read(None, None, None, None, None);
        assert_eq!(defaults.glance, Glance::Replace);
        assert_eq!(defaults.jolt, Jolt::Cockpit);
        assert_eq!(defaults.bob, Bob::Cockpit);
        assert!(defaults.clamp && defaults.hud && defaults.warnings.is_empty());
        let other = Settings::read(
            Some("ADD"),
            Some("view"),
            Some(" eye"),
            Some("free"),
            Some("on"),
        );
        assert_eq!(
            (other.glance, other.jolt, other.bob, other.clamp, other.hud),
            (Glance::Add, Jolt::View, Bob::Eye, false, true)
        );
        let stray = Settings::read(Some("both"), None, None, None, None);
        assert_eq!(stray.glance, Glance::Replace);
        assert_eq!(stray.warnings.len(), 1);
    }

    /// **The world stays put as the head turns** (V4's rule, against V3's):
    /// a head turned 0, 45 and 90 degrees left, pitched 35 down and rolled
    /// 20 right turns each eye by as much within the cockpit's frame, so a
    /// world point's direction in the world is fixed and where it falls in
    /// each eye is where a camera turned that far puts it; V3's composition
    /// turned the eye not at all.
    #[test]
    fn the_world_stays_put_as_the_head_turns() {
        let forward = direction(30.0, -4.0);
        let frames = HeadFrames::plain(forward);
        let reference = at_rest();
        let frame = Frame::looking(forward);
        for (yaw, pitch, roll) in [
            (0.0, 0.0, 0.0),
            (45.0, 0.0, 0.0),
            (90.0, 0.0, 0.0),
            (0.0, -35.0, 0.0),
            (0.0, 0.0, 20.0),
            (-90.0, 10.0, -15.0),
        ] {
            let eyes = pose(yaw, pitch, roll, [0.0; 3]);
            let (views, lean) = compose(&frames, &reference, &eyes, None, RECTS);
            assert_eq!(lean.clamped, 0.0);
            let turn = product(
                quaternion_yaw_pitch(f32::to_radians(yaw), f32::to_radians(pitch)),
                mercs_xr::session::frame_loop::quaternion_roll(f32::to_radians(roll)),
            );
            let expected_forward = frame.world(rotate(turn, [0.0, 0.0, -1.0]));
            let expected_up = frame.world(rotate(turn, [0.0, 1.0, 0.0]));
            for view in &views {
                assert!(
                    close(view.forward, expected_forward, 1e-5),
                    "{yaw} {pitch} {roll}: {view:?}"
                );
                assert!(
                    close(view.up, expected_up, 1e-5),
                    "{yaw} {pitch} {roll}: {view:?}"
                );
                // A world point a kilometre off: its direction from the eye
                // in the eye's own axes is the head's turn undone.
                let point = Vec3::new(40_000.0, 3_000.0, 90_000.0);
                let seen = view.view_matrix(ZERO).transform_point(point);
                let seen = Vec3::new(seen[0], seen[1], seen[2]).normalised();
                let from_eye = point.minus(view.eye_of(ZERO)).normalised();
                let back = frame.local(from_eye);
                let inverse = [-turn[0], -turn[1], -turn[2], turn[3]];
                let in_head = rotate(inverse, back);
                assert!(
                    close(seen, Vec3::new(in_head[0], in_head[1], in_head[2]), 1e-4),
                    "{yaw} {pitch} {roll}"
                );
            }
            // **The control**: V3's composition, the head between the eyes,
            // leaves every eye looking along the cockpit's forward.
            let head = Pose::between(&eyes[0], &eyes[1]);
            let untracked = views::eye_views(forward, &head, &eyes, RECTS);
            assert!(close(untracked[0].forward, forward.normalised(), 1e-5));
        }
    }

    /// **A lean moves the eye against the cockpit**, in the cockpit's axes
    /// and in world units (15 cm forward is 15 units along the frame's
    /// forward), and so moves the dash against the world: parallax.
    #[test]
    fn a_lean_moves_the_eye_and_the_dash_against_the_world() {
        let forward = direction(0.0, 0.0);
        let frames = HeadFrames::plain(forward);
        let reference = at_rest();
        let ([still, _], _) = compose(
            &frames,
            &reference,
            &pose(0.0, 0.0, 0.0, [0.0; 3]),
            None,
            RECTS,
        );
        let ([leant, _], lean) = compose(
            &frames,
            &reference,
            &pose(0.0, 0.0, 0.0, [0.0, -0.05, -0.15]),
            None,
            RECTS,
        );
        let moved = leant.offset.minus(still.offset);
        assert!(close(moved, Vec3::new(0.0, -5.0, 15.0), 1e-4), "{moved:?}");
        assert!((lean.head[2] + 0.15).abs() < 1e-6);
        // A dash point 60 cm ahead and 30 down moves across the eye's
        // field; a world point a kilometre ahead does not.
        let project = |view: &View, p: Vec3| {
            let m = view
                .lens
                .projection(2.0, 1.0e6)
                .multiply(view.view_matrix(ZERO));
            let c = m.transform_point(p);
            [c[0] / c[3], c[1] / c[3]]
        };
        let dash = Vec3::new(0.0, -30.0, 60.0);
        let far = Vec3::new(0.0, 0.0, 100_000.0);
        let dash_moved = project(&leant, dash)[1] - project(&still, dash)[1];
        let far_moved = project(&leant, far)[1] - project(&still, far)[1];
        // The dash 0.42 to 0.47 of the half-field down (25 cm under the eye
        // 45 ahead, against 30 under 60); the far point 4 parts in 100,000.
        assert!((dash_moved + 0.0466).abs() < 1e-3, "{dash_moved}");
        assert!(far_moved.abs() < 1e-4, "{far_moved}");
    }

    /// **The lean is held inside the volume** in the cockpit's own axes,
    /// whichever way the cockpit faces, and both eyes move by as much.
    #[test]
    fn the_lean_is_clamped_in_the_cockpits_axes() {
        // A cockpit facing 90 degrees (+X): its model's +Z ahead is the
        // world's +X, its +X (the pilot's left) the world's -Z.
        let forward = direction(90.0, 0.0);
        let model = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let frames = HeadFrames {
            model: Some(model),
            ..HeadFrames::plain(forward)
        };
        let volume = LeanVolume {
            min: [-20.0, -10.0, -5.0],
            max: [20.0, 15.0, 12.0],
        };
        let reference = at_rest();
        let eyes = pose(0.0, 0.0, 0.0, [0.0, 0.0, -0.40]);
        let (views, lean) = compose(&frames, &reference, &eyes, Some(&volume), RECTS);
        // The near rectangles 2 units ahead of the eyes, half a unit off.
        assert!((lean.clamped - 0.305).abs() < 1e-4, "{lean:?}");
        assert!((lean.head[2] + 0.095).abs() < 1e-5, "{lean:?}");
        // The eyes 28 past the volume, the head 25 past ordinary movement.
        assert!((lean.excess - 0.25).abs() < 1e-4, "{lean:?}");
        // The middle of the eyes 9.5 units ahead along the world's +X.
        let middle = Vec3::new(
            0.5 * (views[0].offset.x + views[1].offset.x),
            0.5 * (views[0].offset.y + views[1].offset.y),
            0.5 * (views[0].offset.z + views[1].offset.z),
        );
        assert!(close(middle, Vec3::new(9.5, 0.0, 0.0), 1e-3), "{middle:?}");
        // The eyes stay 6.4 apart.
        assert!((views[1].offset.minus(views[0].offset).length() - 6.4).abs() < 1e-3);
        // Inside it nothing moves.
        let (_, inside) = compose(
            &frames,
            &reference,
            &pose(0.0, 0.0, 0.0, [0.0, 0.0, -0.09]),
            Some(&volume),
            RECTS,
        );
        assert_eq!(inside.clamped, 0.0);
    }

    /// **A jolt throws the cockpit, not the world**: with the frames split,
    /// each eye's world view is the still frame's and its cockpit aim the
    /// jolted frame's, the same head turn in both; unsplit, the aim is the
    /// view.
    #[test]
    fn a_jolt_splits_the_cockpit_from_the_world() {
        let still = direction(10.0, 0.0);
        let thrown = direction(14.0, -5.0);
        let frames = HeadFrames {
            world: Frame {
                offset: Vec3::new(-3.0, 1.0, 2.0),
                ..Frame::looking(still)
            },
            cockpit: Frame::looking(thrown),
            model: None,
        };
        let eyes = pose(45.0, 0.0, 0.0, [0.0; 3]);
        let (views, _) = compose(&frames, &at_rest(), &eyes, None, RECTS);
        let (alone, _) = compose(&HeadFrames::plain(still), &at_rest(), &eyes, None, RECTS);
        for (view, alone) in views.iter().zip(&alone) {
            assert!(close(view.forward, alone.forward, 1e-6));
            let aim = view
                .cockpit
                .expect("a headset's eye carries the cockpit's aim");
            assert!(!close(aim.forward, view.forward, 1e-3));
            assert_eq!(aim.near, VR_COCKPIT_NEAR);
            // Each eye stands 3.2 units from its own frame's eye: the
            // view's from the still one, the aim's from the jolted one.
            let from_still = view.offset.minus(Vec3::new(-3.0, 1.0, 2.0));
            assert!((from_still.length() - 3.2).abs() < 1e-4, "{from_still:?}");
            assert!((aim.offset.length() - 3.2).abs() < 1e-4, "{aim:?}");
            let (pass, near) = view.cockpit_pass(8.0);
            assert_eq!((pass.forward, near), (aim.forward, VR_COCKPIT_NEAR));
        }
        let (plain, _) = compose(&HeadFrames::plain(still), &at_rest(), &eyes, None, RECTS);
        let aim = plain[0].cockpit.unwrap();
        assert_eq!(
            (aim.forward, aim.up, aim.offset),
            (plain[0].forward, plain[0].up, plain[0].offset)
        );
        // A desktop view has none: its cockpit pass is itself at the
        // original's near.
        let desktop = View::desktop((640, 480), still, 1.0);
        assert_eq!(desktop.cockpit_pass(8.0), (desktop, 8.0));
    }

    /// **Recentring takes the heading alone**: a head turned 30 left,
    /// pitched down and rolled, recentred, then held still, sees straight
    /// ahead level, its place the reference's; turned 45 more, 45.
    #[test]
    fn a_recentre_takes_the_heading_and_the_place() {
        let mut head = Head::new(Settings::read(None, None, None, None, None));
        let sight = Sight {
            nanos: 0,
            tracked: None,
        };
        let tilted = pose(30.0, -20.0, 10.0, [0.1, 0.2, -0.05]);
        head.located(&tilted, false, false, sight);
        assert_eq!(head.recentres, [1, 0, 0, 0, 0, 0]);
        let reference = *head.reference().unwrap();
        let (yaw, _) = EyeView {
            orientation: reference.orientation,
            ..tilted[0]
        }
        .yaw_pitch_degrees();
        assert!((yaw - 30.0).abs() < 1e-3, "{yaw}");
        // The head upright about its neck.
        let level = pose(30.0, 0.0, 0.0, reference.position);
        let forward = direction(0.0, 0.0);
        let views = head
            .views(&HeadFrames::plain(forward), &level, None, RECTS)
            .unwrap();
        assert!(close(views[0].forward, forward, 1e-5), "{:?}", views[0]);
        let [x, y, z] = head.lean.head;
        assert!(close(Vec3::new(x, y, z), ZERO, 1e-5));
        // The runtime's recentre, then a key's, each recentre once.
        let turned = pose(75.0, 0.0, 0.0, [0.0; 3]);
        head.located(&turned, true, false, sight);
        request_recentre(Recentre::Key);
        head.located(&turned, false, false, sight);
        request_recentre(Recentre::Action);
        head.located(&turned, false, false, sight);
        head.located(&turned, false, false, sight);
        assert_eq!(head.recentres, [1, 1, 1, 1, 0, 0]);
        assert_eq!(take_recentre_request(), None);
    }

    /// **The measured volume reaches every wall and no further**: a box room
    /// 1 m a side about the eye, 40 cm ahead to the dash and 30 to the seat
    /// (within a step); and where a wall is nearer than the room asked for,
    /// it starts smaller.
    #[test]
    fn the_volume_reaches_every_face_and_no_further() {
        // Two triangles a wall, at x = ±50, y = -40 and +50, z = -30 and +40.
        let wall = |axis: usize, at: f32| -> [[[f32; 3]; 3]; 2] {
            let point = |u: f32, v: f32| {
                let mut p = [0.0; 3];
                p[axis] = at;
                p[(axis + 1) % 3] = u;
                p[(axis + 2) % 3] = v;
                p
            };
            [
                [
                    point(-200.0, -200.0),
                    point(200.0, -200.0),
                    point(200.0, 200.0),
                ],
                [
                    point(-200.0, -200.0),
                    point(200.0, 200.0),
                    point(-200.0, 200.0),
                ],
            ]
        };
        let room: Vec<[[f32; 3]; 3]> = [
            wall(0, -50.0),
            wall(0, 50.0),
            wall(1, -40.0),
            wall(1, 50.0),
            wall(2, -30.0),
            wall(2, 40.0),
        ]
        .into_iter()
        .flatten()
        .collect();
        let volume = LeanVolume::measure(&room, 10.0, 60.0);
        for (got, want) in volume.min.iter().zip([-50.0, -40.0, -30.0]) {
            assert!(
                *got >= want - 1e-3 && *got <= want + LEAN_STEP + 1e-3,
                "{volume:?}"
            );
        }
        for (got, want) in volume.max.iter().zip([50.0, 50.0, 40.0]) {
            assert!(
                *got >= want - LEAN_STEP - 1e-3 && *got <= want + 1e-3,
                "{volume:?}"
            );
        }
        // Asked for more room than the seat leaves, the same room.
        let asked = LeanVolume::measure(&room, 31.0, 60.0);
        assert!((asked.min[2] + 30.0).abs() <= LEAN_STEP, "{asked:?}");
        // An open side (no wall at x = -50) reaches the search's limit.
        let open: Vec<_> = room[2..].to_vec();
        let wide = LeanVolume::measure(&open, 10.0, 60.0);
        assert_eq!(wide.min[0], -60.0);
    }

    /// **The Catapult's cockpit affords the head a volume** (from the
    /// committed package): the dash is ahead within a seated reach, and the
    /// whole box is clear of every face.
    #[test]
    fn the_catapults_cockpit_holds_the_lean() {
        let dir = crate::remake::root().join("catapult");
        let interior = crate::remake_cockpit::load(&dir)
            .expect("it validates")
            .expect("it has one");
        let volume = LeanVolume::of_interior(&interior);
        println!("vr_head: the Catapult's lean volume {volume:?}");
        assert!(volume.max[2] < LEAN_REACH, "{volume:?}");
        let centre: [f32; 3] = std::array::from_fn(|i| 0.5 * (volume.min[i] + volume.max[i]));
        let half: [f32; 3] = std::array::from_fn(|i| 0.5 * (volume.max[i] - volume.min[i]) - 0.01);
        assert!(
            !triangles_of(&interior)
                .iter()
                .filter(|t| is_a_face(t))
                .any(|t| triangle_meets_box(centre, half, t))
        );
    }

    /// **The box test**: a triangle through the box meets it; one beside it,
    /// one leaning past a corner and one parallel above it do not.
    #[test]
    fn a_triangle_meets_a_box_only_where_it_does() {
        let (centre, half) = ([0.0; 3], [1.0; 3]);
        assert!(triangle_meets_box(
            centre,
            half,
            &[[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [0.0, 0.0, 5.0]]
        ));
        assert!(!triangle_meets_box(
            centre,
            half,
            &[[3.0, 0.0, 0.0], [4.0, 0.0, 0.0], [3.0, 1.0, 0.0]]
        ));
        assert!(!triangle_meets_box(
            centre,
            half,
            &[[2.5, 0.0, -9.0], [0.0, 2.5, -9.0], [1.25, 1.25, 9.0]]
        ));
        assert!(!triangle_meets_box(
            centre,
            half,
            &[[-5.0, 1.5, -5.0], [5.0, 1.5, -5.0], [0.0, 1.5, 5.0]]
        ));
    }
}
