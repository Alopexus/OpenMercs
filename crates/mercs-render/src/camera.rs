//! Where the view sits, and which way it looks.
//!
//! Takes plain presentation values rather than a simulation type, for the same
//! reason the HUD does: ADR 0006 keeps this crate off `mercs-sim`, and the
//! mapping belongs to the layer that owns both.
//!
//! **Everything here is presentation.** ADR 0008 fixes the simulation step and
//! decouples the render rate, so a camera reads state interpolated between two
//! simulation steps and nothing it produces may feed back. [`Interpolation`]
//! is the blend.
//!
//! The chirality hazard reaches this far. Authored forward is `+Z` and the mesh
//! converter negates Z, so a camera placed at `+Z` relative to its subject
//! frames it **from behind**. A chase camera wants to be behind the subject, so
//! it is placed **along** the subject's forward vector negated — the sign is
//! spelled out below rather than being arrived at by trying both.
//!
//! [`Interpolation`]: crate::Interpolation

use crate::math::{Mat4, Vec3};

/// How near the near clip plane sits, in world units — a hundred of which is a
/// metre.
///
/// **One value for every view, because deriving it from the camera is what went
/// wrong.** The client used to compute it as `placement.distance() * 0.01`, and
/// that reads correctly for a chase camera, where the distance is eye-to-subject
/// and the intent was that the subject cannot fall behind the plane. For a
/// **cockpit** [`place`] builds the target as `eye + a unit aim vector`, so
/// [`Placement::distance`] is `1.0` — the length of a unit vector, not a
/// distance to anything — and the near plane collapsed to one centimetre.
///
/// That is not a small mistake in a projection reaching four million units. A
/// near-to-far ratio of four million puts every surface a pilot can see inside
/// the top thousandth of the depth range, and the ground quad is the surface it
/// ruins first: near-plane clipping leaves the quad a vertex essentially at the
/// camera, and everything interpolated from it loses most of its significand.
/// The measured consequence, sweeping a cockpit camera over 24 headings and
/// three pitches on `bet1scn1`, is the floor taking pixels from the road it is
/// coplanar with:
///
/// ```text
/// near      1     212,756 pixels stolen in the worst single frame
/// near     10     161,749
/// near     25     0
/// near    100     0
/// ```
///
/// So the threshold is between 10 and 25 and this is four times the far side of
/// it. It is chosen for that margin and for being an honest distance — a metre
/// in front of a cockpit, where a Mech's own hull already keeps everything else
/// nine metres away, and where the player's own model is not drawn at all.
///
/// The chase camera is unaffected in practice: it sat at `81` under the old rule
/// and its subject is 8,100 units away.
pub const NEAR_PLANE: f32 = 100.0;

/// The share of the torso's tilt the **classic** cockpit view takes: none.
///
/// The view stays level and the whole of the tilt shows as the reticle's
/// travel up and down the frame, which is how the owner knows the original
/// to fly (2026-09-27, after a build at a share of one kept the reticle
/// centred); see [`ViewSubject::view_pitch_share`] for the reading this
/// stands against.
pub const CLASSIC_VIEW_PITCH_SHARE: f32 = 0.0;

/// The share that pins the reticle to the centre of the frame: all of the
/// field, which is the pitch the aim is built with
/// (`MechState::aim_direction` halves the tilt as the field does).
///
/// The Enhanced presentation's, `ViewPitch::Centred` (ADR 0044): the owner's
/// call, the modern way.
pub const CENTRED_VIEW_PITCH_SHARE: f32 = 1.0;

/// Where a Mech is and which way its parts point, for one rendered frame.
///
/// Angles are degrees. Heading zero points along `+Z`, matching the forward
/// basis the movement kernel derives, and pitch is positive upward.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewSubject {
    pub position: Vec3,
    /// Leg, and therefore actor, heading.
    pub heading_degrees: f32,
    /// Torso heading: the leg heading plus the torso pan.
    pub torso_heading_degrees: f32,
    /// Torso pitch, already halved for presentation.
    pub torso_pitch_degrees: f32,
    /// The body's own pitch, the object's `+0x5C`: zero standing, and what
    /// a topple has turned it to, positive tipping the top forward. The
    /// camera fills its rotation triple from the subject's `+0x5C`,
    /// `+0x60`, `+0x64` when attached to one (`0x100235E1`;
    /// `docs/formats/poly.md`), so the cockpit tips with the body: its aim
    /// pitches down by this, and its eye goes where the eye height lands on
    /// the pitched body. The chase view does not read it.
    pub body_pitch_degrees: f32,
    /// The bearing the chase camera watches from, which is **not** the
    /// subject's own heading.
    ///
    /// **A chase camera placed at a fixed offset from the subject's heading
    /// cannot show the subject turn.** Its eye is `−direction(heading) ×
    /// distance` and its target is the subject, so the subject's orientation
    /// *relative to the camera* is invariant under a heading change: the Mech
    /// sits stock still in frame while the world sweeps past it. That is not a
    /// bug in the steering — the heading integrates correctly — it is a camera
    /// that cannot report it, and it is why a turn looked like nothing was
    /// happening.
    ///
    /// A caller that wants the old rigid behaviour passes the subject's own
    /// heading. `mercs-client` eases this toward the heading instead, so a turn
    /// swings the Mech across the frame and then settles.
    pub chase_heading_degrees: f32,
    /// How much of the torso's tilt the **cockpit view** takes.
    ///
    /// **The original's view and its aim pitch apart, and that is what
    /// moves the reticle.** The cockpit view fill `0x100235E1` builds its
    /// rotation from the *actor's* own angles plus offsets (`+0x5C`,
    /// `+0x60` plus `+0x68`, `+0x6C`), while the aim ray `0x1006DE54`
    /// takes the aim node's yaw and roll and a **separate** pitch field,
    /// the object's `+0x1C`. The two are different quantities, and the
    /// HUD's overlay pass draws the reticle only "with the aim on
    /// screen" — a test that could never fail if the view looked along
    /// the aim. The reticle is projected (`0x10033E16`), not pinned, and
    /// it rides up and down the frame as the pilot tilts.
    ///
    /// **Classic takes none of it**, on the owner's knowledge of the
    /// original: the view stays level and the reticle rides the tilt
    /// ([`CLASSIC_VIEW_PITCH_SHARE`]). **The binary reads otherwise, and the
    /// two are not reconciled**: the physical update stores the tilt over
    /// `2.0` (`0x1003A1D0`) in the actor's `+0x68` when `+0xE40 & 0x2000` is
    /// set (`0x1003A398`), and the view fill adds `+0x68` to the view's
    /// pitch (`0x100236E2`), which would tilt the original's view by some
    /// share. A capture of the original tilting would settle it.
    /// [`CENTRED_VIEW_PITCH_SHARE`] follows the aim and pins the reticle to
    /// the middle of the frame, Enhanced's.
    pub view_pitch_share: f32,
    /// Where the cockpit eye sits, **in the chassis's frame** — relative to
    /// the actor's origin at its feet, before the body's pitch and the leg
    /// heading, which the cockpit placement applies in that order — with the
    /// torso's own pan and tilt already composed in by the caller.
    ///
    /// The original positions its cockpit view at the actor's aim node, the
    /// node the `EYEO` marker names and every shot's direction is read
    /// from; `mercs_app::geometry::cockpit_eye` supplies it composed. A
    /// straight-up offset is the fallback for a chassis that authors none.
    pub eye_offset: Vec3,
    /// **A glance out of the side of the cockpit**, degrees, positive to the
    /// pilot's left: the cockpit view turns about the eye by this much from
    /// the torso's heading, and the pitch it would take fades out as it
    /// turns (a pilot looking out of the side of a tilted torso sees the
    /// horizon level), all of it at a full side glance. Presentation only
    /// (ADR 0044): the aim, the HUD and the cockpit's own geometry stay where
    /// they are. The original has none; zero is its view.
    pub glance_degrees: f32,
    /// **Free look's tilt**, degrees, positive up: added to the cockpit
    /// view's pitch after the glance has levelled it. Presentation only,
    /// as the glance; the original has none.
    pub look_pitch_degrees: f32,
}

impl Default for ViewSubject {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, 0.0),
            heading_degrees: 0.0,
            torso_heading_degrees: 0.0,
            torso_pitch_degrees: 0.0,
            body_pitch_degrees: 0.0,
            chase_heading_degrees: 0.0,
            view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
            eye_offset: Vec3::new(0.0, 0.0, 0.0),
            glance_degrees: 0.0,
            look_pitch_degrees: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    /// From the cockpit, looking where the torso points.
    Cockpit,
    /// Behind and above, looking at the subject.
    Chase,
}

/// A placed camera, as an eye and a target rather than a matrix.
///
/// Both are kept because a caller wants them for more than the view matrix —
/// the near plane is chosen from the distance between them, and a chase camera
/// that would put the subject behind the near plane is a thing worth being able
/// to notice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub eye: Vec3,
    pub target: Vec3,
    /// **Which way the camera looks, kept rather than derived.**
    ///
    /// `target − eye` is the obvious way to get it and it is wrong at this
    /// world's scale. A cockpit camera's target is its eye plus a *unit*
    /// vector; an `f32` coordinate of 164,677 — which is where `tra1scn1`
    /// puts the player — has a spacing of 0.0196, so the sum rounds to that
    /// grid and the difference comes back quantised to about two per cent of
    /// a unit vector. The view matrix built from it snaps in steps of roughly
    /// a degree, at every turn rate, and the reticle projected through it
    /// jitters several pixels either way. The owner reported it as the view
    /// *clicking between positions*; the measurement is `--selftest-aim`,
    /// which read 78 distinct camera headings against 114 torso headings over
    /// 119 frames of a steady turn.
    ///
    /// It is invisible near the world origin and grows with the distance from
    /// it, which is why one mission showed it and another did not.
    forward: Vec3,
    /// **Which way is up for the camera, kept with the forward** (plan V4):
    /// the world's `+Y` for every camera but a headset's eye, whose roll
    /// tips it. With `forward` it is the camera's full orientation; the view
    /// matrix takes it as [`Mat4::look_along`]'s up, so it needs only to lie
    /// off the forward, not square to it.
    up: Vec3,
}

/// The world's up, every placed camera's but a rolled one's.
const WORLD_UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

impl Placement {
    /// A camera at `eye` looking along `forward`, which is what every camera
    /// this project places actually knows.
    #[must_use]
    pub fn looking(eye: Vec3, forward: Vec3) -> Self {
        Self {
            eye,
            target: Vec3::new(eye.x + forward.x, eye.y + forward.y, eye.z + forward.z),
            forward,
            up: WORLD_UP,
        }
    }

    /// **A camera with a full orientation** (plan V4): at `eye`, looking
    /// along `forward`, `up` its up, so it may roll (a headset's eye). With
    /// the world's up it is [`Placement::looking`], to the bit.
    #[must_use]
    pub fn oriented(eye: Vec3, forward: Vec3, up: Vec3) -> Self {
        Self {
            up,
            ..Self::looking(eye, forward)
        }
    }

    /// Its up, as given: the world's `+Y` unless [`Placement::oriented`]
    /// gave another.
    #[must_use]
    pub fn up(self) -> Vec3 {
        self.up
    }

    /// A camera at `eye` looking at `target`, for the two cameras that really
    /// are placed by a pair of points.
    ///
    /// Safe where the two are far apart — a chase camera's eight thousand
    /// units against a spacing of two hundredths is seven significant figures
    /// — and never to be used with a target a unit away. See
    /// [`Placement::forward`].
    #[must_use]
    pub fn at(eye: Vec3, target: Vec3) -> Self {
        Self {
            eye,
            target,
            forward: target.minus(eye),
            up: WORLD_UP,
        }
    }

    /// Which way it looks, as a vector.
    #[must_use]
    pub fn forward(self) -> Vec3 {
        self.forward
    }

    #[must_use]
    pub fn view(self) -> Mat4 {
        Mat4::look_along(self.eye, self.forward, self.up)
    }

    #[must_use]
    pub fn distance(self) -> f32 {
        self.target.minus(self.eye).length()
    }

    /// Which way the camera faces, in degrees, on this project's heading
    /// convention: zero along `+Z`, increasing toward `+X`.
    ///
    /// **The inverse of [`direction`]**, and the two are held together by a test
    /// below rather than by inspection.
    ///
    /// It exists for the animated sky channel, whose rotation is the view
    /// record's `+0x0C`. That field is the camera's heading, and the original
    /// arrives at it the same way: the extractor at `0x1003232A` computes it as
    /// `atan2` of the forward vector's `x` over its `z`. Deriving it from the
    /// placement rather than from a subject's own heading is what makes it
    /// correct in both view modes — a chase camera lags the Mech it follows, and
    /// the sky must turn with the *camera*.
    ///
    /// A camera looking straight up or down has no heading; this answers zero
    /// there, which is what `atan2(0, 0)` gives and is the same degenerate case
    /// the original's extractor substitutes a constant for.
    #[must_use]
    pub fn heading_degrees(self) -> f32 {
        self.forward.x.atan2(self.forward.z).to_degrees()
    }
}

/// Unit vector for a heading and pitch in degrees.
///
/// Heading zero points along `+Z`. This is the renderer's own copy of the
/// convention the movement kernel uses; the two agree by construction and the
/// test below is what holds them together.
#[must_use]
pub fn direction(heading_degrees: f32, pitch_degrees: f32) -> Vec3 {
    let heading = heading_degrees.to_radians();
    let pitch = pitch_degrees.to_radians();
    let horizontal = pitch.cos();
    Vec3::new(
        heading.sin() * horizontal,
        pitch.sin(),
        heading.cos() * horizontal,
    )
}

/// Place the camera for one frame.
///
/// `distance` and `height` apply to [`ViewMode::Chase`] and are ignored by the
/// cockpit, which sits at the subject's own eye.
#[must_use]
pub fn place(subject: ViewSubject, mode: ViewMode, distance: f32, height: f32) -> Placement {
    let eye_level = Vec3::new(
        subject.position.x,
        subject.position.y + subject.eye_offset.y,
        subject.position.z,
    );
    match mode {
        ViewMode::Cockpit => {
            // **The body's pitch, then the heading.** The eye is a point on
            // the body, and a body pitched about its feet carries it forward
            // and down; the aim tips with it, the torso's own pitch on top.
            // Then the legs' heading turns it, the order the movement kernel
            // places any point of the body in. A standing body at heading
            // zero leaves the offset exactly as it was.
            let (pitch_sin, pitch_cos) = subject.body_pitch_degrees.to_radians().sin_cos();
            let (heading_sin, heading_cos) = subject.heading_degrees.to_radians().sin_cos();
            let offset = subject.eye_offset;
            let (up, ahead) = (
                offset.y * pitch_cos - offset.z * pitch_sin,
                offset.y * pitch_sin + offset.z * pitch_cos,
            );
            let eye = Vec3::new(
                subject.position.x + offset.x * heading_cos + ahead * heading_sin,
                subject.position.y + up,
                subject.position.z - offset.x * heading_sin + ahead * heading_cos,
            );
            // **The view takes only its share of the torso's tilt**, and
            // the aim takes all of it, so the reticle rides the
            // difference. See [`ViewSubject::view_pitch_share`].
            // A glance turns the view about the eye; see
            // [`ViewSubject::glance_degrees`].
            let level = subject.glance_degrees.to_radians().cos().max(0.0);
            let aim = direction(
                subject.torso_heading_degrees + subject.glance_degrees,
                (subject.torso_pitch_degrees * subject.view_pitch_share
                    - subject.body_pitch_degrees)
                    * level
                    + subject.look_pitch_degrees,
            );
            Placement::looking(eye, aim)
        }
        ViewMode::Chase => {
            // **Behind** means against the subject's forward vector, not at
            // `+Z` of it. Authored forward is `+Z` and the converter negates
            // it, so "place it at +Z and it looks from behind" is a statement
            // about the *converter*, not about a subject that has a heading.
            let forward = direction(subject.chase_heading_degrees, 0.0);
            Placement::at(
                Vec3::new(
                    eye_level.x - forward.x * distance,
                    eye_level.y + height,
                    eye_level.z - forward.z * distance,
                ),
                eye_level,
            )
        }
    }
}

/// **The original's outside camera**, its view mode 1 (`0x100237C0`;
/// `docs/behavior/external-camera.md`): the camera the `c` key toggles to in
/// flight and the one a death forces. It stands [`Track::distance`] from the
/// subject's eye point on a bearing the orbit angle turns (180 behind), a
/// height above it, clear of the ground under it; each axis of its offset
/// from the eye point eases toward that spot, and its look eases toward the
/// eye point, so it drifts after a Mech rather than hanging off it. Its first
/// frame starts from wherever the camera was, which out of the cockpit is
/// the eye itself: the camera emerging from the Mech.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Track {
    /// **The distance**, world units: five of the player's extents, set the
    /// first time it is needed and kept (`[0x100A6E2C]`).
    pub distance: f32,
    /// The height over the eye point: an eighth of the distance.
    pub height: f32,
    /// **The orbit angle**, degrees, 180 behind, kept between uses
    /// (`[0x100902F4]`).
    pub orbit: f32,
    /// The distance it was first set to, which bounds the player's changes
    /// to it.
    base: f32,
    offset: [f32; 3],
    yaw: f32,
    pitch: f32,
    running: bool,
    /// Where [`Self::step_aim`]'s camera would stand with nothing in the
    /// way, from the eye point; `offset` is it, shortened to `boom`.
    free: [f32; 3],
    /// The height it keeps over, eased from the ground under it: a world
    /// height, `None` before its first frame.
    floor: Option<f32>,
    boom: Boom,
}

/// **How far out along its boom the follow camera stands** while something
/// is, or has just been, in the way. It is never past what is clear; it
/// comes in quickly toward what the way it is swinging leaves clear, and
/// goes out again only once more has been clear for [`BOOM_HOLD`], on a
/// spring that starts and ends gently. All of it by time: the same at any
/// frame rate.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Boom {
    /// The distance it is held at; `None` with its whole length clear.
    held: Option<f32>,
    /// How fast it is going out, units a second.
    speed: f32,
    /// How long more than `held` has been clear, seconds.
    clear: f32,
    /// The nearest thing lately met where it was swinging to, and how long
    /// ago, seconds: a narrow thing crosses that line and leaves it again
    /// before the boom itself gets there.
    met: Option<(f32, f32)>,
}

/// How long the way must have been clear before the boom goes out, seconds.
const BOOM_HOLD: f32 = 0.4;
/// The time constant it comes in with toward what is about to be in the
/// way, seconds.
const BOOM_IN: f32 = 0.05;
/// How long what stood where it was swinging to is remembered, seconds: over
/// the lag the boom swings with.
const BOOM_RECALL: f32 = 0.25;
/// Its spring going out, radians a second (critically damped): 95 % of the
/// way in 1.9 s.
const BOOM_OUT: f32 = 2.5;
/// How much more than `held` must be clear before it counts as clear, units.
const BOOM_SLACK: f32 = 10.0;
/// What the camera keeps between itself and a wall, units: its near plane.
const BOOM_MARGIN: f32 = 100.0;
/// The time constants the height it keeps over the ground under it rises and
/// sinks with, seconds.
const FLOOR_UP: f32 = 0.1;
const FLOOR_DOWN: f32 = 0.5;

impl Boom {
    /// One frame of `seconds`: `full` the boom's whole length, `clear_now`
    /// what is clear along it and `clear_ahead` along where it is swinging,
    /// each no longer than `full`. The distance to stand at.
    fn step(&mut self, seconds: f32, full: f32, clear_now: f32, clear_ahead: f32) -> f32 {
        self.met = match self.met {
            Some((near, age)) if clear_ahead >= near => {
                Some((near, age + seconds)).filter(|(_, age)| *age < BOOM_RECALL)
            }
            _ if clear_ahead < full => Some((clear_ahead, 0.0)),
            _ => None,
        };
        let recalled = self.met.map_or(full, |(near, _)| near);
        self.go(seconds, full, clear_now, clear_ahead.min(recalled))
    }

    /// [`Self::step`] with what it recalls in `clear_ahead`.
    fn go(&mut self, seconds: f32, full: f32, clear_now: f32, clear_ahead: f32) -> f32 {
        let target = clear_now.min(clear_ahead).min(full);
        let Some(held) = self.held else {
            if target >= full {
                return full;
            }
            self.held = Some(full);
            return self.go(seconds, full, clear_now, clear_ahead);
        };
        let mut out = held;
        if target < out {
            out = target + (out - target) * (-seconds / BOOM_IN).exp();
            (self.speed, self.clear) = (0.0, 0.0);
        } else if target < full && target - out <= BOOM_SLACK {
            // As far out as the wall lets it stand.
            (self.speed, self.clear) = (0.0, 0.0);
        } else {
            let before = self.clear;
            self.clear += seconds;
            let run = seconds.min((before + seconds - BOOM_HOLD).max(0.0));
            if run > 0.0 {
                // The critically damped spring's own solution over `run`.
                let short = out - target;
                let decay = (-BOOM_OUT * run).exp();
                let pull = (self.speed + BOOM_OUT * short) * run;
                out = target + (short + pull) * decay;
                self.speed = ((self.speed - BOOM_OUT * pull) * decay).max(0.0);
            }
        }
        out = out.min(clear_now);
        self.held = Some(out).filter(|out| target < full || full - *out > 1.0);
        if self.held.is_none() {
            (self.speed, self.clear) = (0.0, 0.0);
            return full;
        }
        out
    }

    /// Hold it at `out`, nearer than it stood: something is where it would
    /// stand.
    fn hold(&mut self, out: f32) {
        *self = Self {
            held: Some(out),
            met: self.met,
            ..Self::default()
        };
    }
}

/// **The orbit a death forces**, degrees a tick: a quarter, 45.25 a second,
/// one turn in about eight seconds.
pub const TRACK_DEATH_ORBIT_PER_TICK: f32 = 0.25;

/// **Its keys' rates** (`eyepoint_pan_delta`, `track_distance_delta`,
/// `track_height_delta`): the orbit 72 degrees a second, the distance and
/// the height 3600 units (36 m) a second, either way.
pub const TRACK_PAN_PER_SECOND: f32 = 72.0;
const TRACK_SLIDE_PER_SECOND: f32 = 3600.0;

/// How many of the player's extents the camera stands off.
const TRACK_EXTENTS: f32 = 5.0;
/// Its easing, ticks: across 0.5 s, up 0.7 s, its look 0.2 s, at 181 a second.
const TRACK_EASE_ACROSS: f32 = 0.5 * 181.0;
const TRACK_EASE_UP: f32 = 0.7 * 181.0;
const TRACK_EASE_LOOK: f32 = 0.2 * 181.0;
/// How far it keeps above the ground under it, world units: 5 m, and 2 m
/// where the ground is at or below zero.
const TRACK_CLEARANCE: f32 = 500.0;
const TRACK_CLEARANCE_LOW: f32 = 200.0;

impl Default for Track {
    fn default() -> Self {
        Self {
            distance: 0.0,
            height: 0.0,
            orbit: 180.0,
            base: 0.0,
            offset: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            running: false,
            free: [0.0; 3],
            floor: None,
            boom: Boom::default(),
        }
    }
}

/// `value` eased toward `target` by `ticks` of a time constant `over`
/// ticks, landing on it where the step would pass it.
fn ease(value: f32, target: f32, ticks: f32, over: f32) -> f32 {
    let k = ticks / over;
    if k >= 1.0 {
        target
    } else {
        value + (target - value) * k
    }
}

/// An angle in degrees brought into `-180..180`.
fn wrap_degrees(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

impl Track {
    /// **Its distance**, the first time: five of `extent` (the original's
    /// `+0xE1C` of the player's Mech), its height an eighth of that.
    pub fn size(&mut self, extent: f32) {
        if self.distance <= 0.0 && extent > 0.0 {
            self.distance = TRACK_EXTENTS * extent;
            self.base = self.distance;
            self.height = self.distance / 8.0;
        }
    }

    /// **The player's keys** over `ticks`: `farther` and `higher` each `-1`,
    /// `0` or `1`, the distance held between a 1.75th of its first value and
    /// four times it, the height between `-low` (the Mech's `MGEO` field 0)
    /// and four first distances.
    pub fn steer(&mut self, farther: f32, higher: f32, ticks: f32, low: f32) {
        if self.base <= 0.0 {
            return;
        }
        let step = TRACK_SLIDE_PER_SECOND * ticks / 181.0;
        self.distance = (self.distance + farther * step).clamp(self.base / 1.75, 4.0 * self.base);
        self.height = (self.height + higher * step).clamp(-low, 4.0 * self.base);
    }

    /// **Where it is heading**, as an offset from the eye point `at`: on the
    /// bearing `yaw - orbit` at its distance, its height up, raised clear of
    /// `ground` under it.
    fn goal(&self, at: Vec3, yaw: f32, ground: &dyn Fn(f32, f32, f32) -> f32) -> [f32; 3] {
        let bearing = direction(wrap_degrees(yaw - self.orbit), 0.0);
        let (x, z) = (bearing.x * self.distance, bearing.z * self.distance);
        let floor = ground(at.x + x, at.z + z, at.y + self.height);
        let clearance = if floor <= 0.0 {
            TRACK_CLEARANCE_LOW
        } else {
            TRACK_CLEARANCE
        };
        [x, self.height.max(floor + clearance - at.y), z]
    }

    /// The look from `offset` to the eye point, as a yaw and a pitch.
    fn look(offset: [f32; 3]) -> (f32, f32) {
        let [x, y, z] = offset.map(|v| -v);
        (x.atan2(z).to_degrees(), y.atan2(x.hypot(z)).to_degrees())
    }

    /// **One frame of it**, `ticks` since the last, about the eye point `at`
    /// with the subject's `yaw`, the orbit turning `orbit_per_tick`, the
    /// camera having last stood at `previous_eye` (where its first frame
    /// starts from), `ground` the surface under a point.
    pub fn step(
        &mut self,
        at: Vec3,
        yaw: f32,
        ticks: f32,
        orbit_per_tick: f32,
        previous_eye: Vec3,
        ground: &dyn Fn(f32, f32, f32) -> f32,
    ) {
        if !self.running {
            let from = previous_eye.minus(at);
            self.offset = [from.x, from.y, from.z];
            (self.yaw, self.pitch) = Self::look(self.goal(at, yaw, ground));
            self.running = true;
        }
        self.orbit = (self.orbit + orbit_per_tick * ticks).rem_euclid(360.0);
        let goal = self.goal(at, yaw, ground);
        let over = [TRACK_EASE_ACROSS, TRACK_EASE_UP, TRACK_EASE_ACROSS];
        for k in 0..3 {
            self.offset[k] = ease(self.offset[k], goal[k], ticks, over[k]);
        }
        let (to_yaw, to_pitch) = Self::look(self.offset);
        self.yaw = wrap_degrees(
            self.yaw + ease(0.0, wrap_degrees(to_yaw - self.yaw), ticks, TRACK_EASE_LOOK),
        );
        self.pitch = ease(self.pitch, to_pitch, ticks, TRACK_EASE_LOOK);
        // The follow camera takes over from where this one stands.
        self.free = self.offset;
        (self.floor, self.boom) = (None, Boom::default());
    }

    /// Follow a point on the pilot's aim ray, independently of input device.
    /// Orbit keys rotate that ray and the boom together. Keep the horizontal
    /// boom behind the subject even when looking up from near the ground.
    /// The obstruction query returns the nearest distance along the boom:
    /// where it shortens the boom and how that eases is [`Boom`]'s.
    #[allow(clippy::too_many_arguments)]
    pub fn step_aim(
        &mut self,
        at: Vec3,
        ray: Vec3,
        ticks: f32,
        orbit_per_tick: f32,
        previous_eye: Vec3,
        ground: &dyn Fn(f32, f32, f32) -> f32,
        obstruction: impl Fn(Vec3, Vec3) -> Option<f32>,
    ) {
        let first = !self.running;
        if first {
            let from = previous_eye.minus(at);
            self.free = [from.x, from.y, from.z];
            (self.floor, self.boom) = (None, Boom::default());
            self.running = true;
        }
        self.orbit = (self.orbit + orbit_per_tick * ticks).rem_euclid(360.0);
        let yaw = ray.x.atan2(ray.z).to_degrees() + 180.0 - self.orbit;
        let horizontal = ray.x.hypot(ray.z);
        let pitch = ray.y.atan2(horizontal);
        let bearing = direction(yaw, 0.0);
        let seconds = ticks.max(0.0) / 181.0;
        let reach = self.distance * pitch.cos();
        let goal = [
            -bearing.x * reach,
            self.height - pitch.sin() * self.distance,
            -bearing.z * reach,
        ];
        // Dampen the boom separately so a reversal never drags the sight
        // through the long easing of the original camera.
        for (v, target) in self.free.iter_mut().zip(goal) {
            *v += (target - *v) * (1.0 - (-seconds / 0.11).exp());
        }
        // The height to keep over the ground under `[x, y, z]`, and the one it
        // never goes under. A roof or a hillside over both the camera and the
        // Mech's eye is no ground to stand on: the camera would vault on to
        // it, and the boom's own cast stops it short instead.
        let ground_under = |[x, y, z]: [f32; 3]| {
            let eye = at.y + y;
            let floor = ground(at.x + x, at.z + z, eye);
            let clear = if floor <= 0.0 {
                TRACK_CLEARANCE_LOW
            } else {
                TRACK_CLEARANCE
            };
            if floor <= at.y {
                (floor + clear, floor + TRACK_CLEARANCE_LOW)
            } else if floor <= eye {
                (floor + clear, eye)
            } else {
                (eye, eye)
            }
        };
        let over = |[x, y, z]: [f32; 3], height: f32| [x, y.max(height - at.y), z];
        // That height eases, so a ledge the camera swings over lifts it and
        // does not throw it.
        let (height, least) = ground_under(self.free);
        let kept = self.floor.map_or(height, |kept| {
            let constant = if height > kept { FLOOR_UP } else { FLOOR_DOWN };
            height + (kept - height) * (-seconds / constant).exp()
        });
        self.floor = Some(kept);
        let whole = over(self.free, kept.max(least));
        // What is clear along the boom, a metre kept between the lens and a
        // wall, one standing just past the boom's end among them.
        let clear = |[x, y, z]: [f32; 3]| {
            let length = Vec3::new(x, y, z).length();
            let reach = (length + BOOM_MARGIN) / length.max(1.0);
            let end = Vec3::new(at.x + x * reach, at.y + y * reach, at.z + z * reach);
            let clear =
                obstruction(at, end).map_or(length, |hit| (hit - BOOM_MARGIN).clamp(0.0, length));
            (length, clear)
        };
        let (full, now) = clear(whole);
        // And along where it is swinging to, so it has come in by the time
        // the corner of a wall gets there.
        let (length, ahead) = clear(over(goal, ground_under(goal).0));
        let ahead = if ahead < length {
            ahead.min(full)
        } else {
            full
        };
        let mut out = self.boom.step(seconds, full, now, ahead);
        let along = |distance: f32| whole.map(|v| v * distance / full.max(1.0));
        // A pole the whole boom reaches past may stand where the shortened
        // one ends.
        if out < full {
            let (_, there) = clear(along(out));
            if there < out - 1.0 {
                self.boom.hold(there);
                out = there;
            }
        }
        self.offset = along(out);
        let [x, _, z] = self.offset;
        // Correct parallax from the actual, possibly raised eye.
        let (to_yaw, to_pitch) = Self::look([
            x - bearing.x * horizontal,
            self.offset[1] - ray.y,
            z - bearing.z * horizontal,
        ]);
        if first {
            (self.yaw, self.pitch) = (to_yaw, to_pitch);
        } else {
            // Leave half a degree of play on each axis. Exponential decay
            // composes across frame boundaries at the same elapsed time.
            let follow =
                |delta: f32| (delta - delta.clamp(-0.5, 0.5)) * (1.0 - (-seconds / 0.055).exp());
            self.yaw = wrap_degrees(self.yaw + follow(wrap_degrees(to_yaw - self.yaw)));
            self.pitch += follow(to_pitch - self.pitch);
        }
    }

    /// Not in use: the next use starts again from wherever the camera is.
    pub fn stop(&mut self) {
        self.running = false;
    }

    /// Whether it has run since it last stopped: the next step is not its
    /// first frame.
    #[must_use]
    pub fn running(&self) -> bool {
        self.running
    }

    /// **Where it stands about `at`**: as eased while it runs; before its
    /// first frame, settled on its goal, looking at the eye point (a frame
    /// composed with no step, a self-test's).
    #[must_use]
    pub fn placement(
        &self,
        at: Vec3,
        yaw: f32,
        ground: &dyn Fn(f32, f32, f32) -> f32,
    ) -> Placement {
        let (offset, (look_yaw, look_pitch)) = if self.running {
            (self.offset, (self.yaw, self.pitch))
        } else {
            let goal = self.goal(at, yaw, ground);
            (goal, Self::look(goal))
        };
        let eye = Vec3::new(at.x + offset[0], at.y + offset[1], at.z + offset[2]);
        Placement::looking(eye, direction(look_yaw, look_pitch))
    }
}

/// **The original's ejection view**, its view mode 4 (`0x10023E24`;
/// `docs/behavior/external-camera.md`, *Mode 4: the ejection*): the camera
/// shoots straight up out of the cockpit, looking straight down, over the
/// subject's eye point, and the picture spins faster and faster. Nothing
/// eases: across it stands on the eye point every frame, up it climbs from
/// where it was under a constant acceleration, and its yaw turns from where
/// the cockpit looked. **It starts again** (the climb and the spin from
/// rest, at the height and yaw it has) each time the original resets its
/// view: the death latch, five seconds in, and each viewpoint walk.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ejection {
    /// The tick it last started on, its height then, and its yaw then.
    start: Option<(i32, f32, f32)>,
}

/// **The climb's acceleration**, world units a tick a tick (`[0x10090310]`,
/// integrated exactly by `0x100060A0`): 38.8 m up after a second, 970 m after
/// five.
pub const EJECTION_RISE_PER_TICK_SQUARED: f32 = 0.2368;

/// **The spin**, degrees: each frame the original adds this times the ticks
/// since it started (`[0x100872A4]`), not scaled by the frame's ticks, so
/// its rate depends on the frame rate; at the original's measured 2.5 ticks
/// a frame ([`EJECTION_ORIGINAL_TICKS_PER_FRAME`]) it turns 92 degrees a
/// second after one second, 459 after five.
pub const EJECTION_SPIN_PER_FRAME_TICK: f64 = 0.007;

/// The original's ticks a frame, measured (reference runs), which turns its
/// per-frame spin into a rate this client steps a tick at a time.
pub const EJECTION_ORIGINAL_TICKS_PER_FRAME: f64 = 2.5;

/// **Its pitch**, degrees below level: the original's 90, short by a tenth
/// so the view and the cull, which build their axes against the world's
/// up, keep the spin (straight down has no up to turn about).
const EJECTION_PITCH: f32 = 89.9;

impl Ejection {
    /// **Start it** (or again) at `tick`, from a camera at height `y`
    /// looking along `yaw`.
    pub fn start(&mut self, tick: i32, y: f32, yaw: f32) {
        self.start = Some((tick, y, yaw));
    }

    /// Whether it is running.
    #[must_use]
    pub fn running(&self) -> bool {
        self.start.is_some()
    }

    /// Not in use.
    pub fn stop(&mut self) {
        self.start = None;
    }

    /// **Its height and yaw at `tick`**: the climb from rest, and the spin
    /// summed a tick at a time (`ticks (ticks + 1) / 2` of the per-tick
    /// rate), in `f64` and wrapped, since it never stops.
    #[must_use]
    pub fn height_and_yaw(&self, tick: i32) -> Option<(f32, f32)> {
        let (from, y, yaw) = self.start?;
        let ticks = f64::from((tick - from).max(0));
        let height = f64::from(y) + 0.5 * f64::from(EJECTION_RISE_PER_TICK_SQUARED) * ticks * ticks;
        let per_tick = EJECTION_SPIN_PER_FRAME_TICK / EJECTION_ORIGINAL_TICKS_PER_FRAME;
        let turned = per_tick * ticks * (ticks + 1.0) / 2.0;
        let yaw = (f64::from(yaw) + turned).rem_euclid(360.0);
        #[allow(clippy::cast_possible_truncation)]
        Some((height as f32, yaw as f32))
    }

    /// **Where it stands at `tick`** over the eye point `at`, looking down
    /// with the top of the picture along its yaw; `None` when not running.
    #[must_use]
    pub fn placement(&self, at: Vec3, tick: i32) -> Option<Placement> {
        let (height, yaw) = self.height_and_yaw(tick)?;
        Some(Placement::looking(
            Vec3::new(at.x, height, at.z),
            direction(yaw, -EJECTION_PITCH),
        ))
    }
}

/// **The original's free camera**, its view mode 2 (`0x10023EE7`;
/// `docs/behavior/external-camera.md`, *Mode 2: the free camera*): a
/// developer's camera there (a debug launch switch or a cheat), a player's
/// here (the owner, 2026-10-01). It starts wherever the camera is and stays
/// in the world, never looking at the subject: it turns, tilts, rises and
/// slides at once, and drives forward and back on a one-second ease, over
/// horizontal ground only, kept clear of the ground under it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Free {
    /// Where it stands, which way it looks (heading, and pitch positive
    /// up), and its forward speed in units a tick (negative is back);
    /// `None` when not in use.
    pose: Option<(Vec3, f32, f32, f32)>,
}

/// **Its keys' inputs**, each `-1` to `1`, as the original's: `turn`
/// (`eyepoint_pan`, raising the heading), `tilt` (`eyepoint_tilt`,
/// positive looking up), `rise` (`track_height`), `forward`
/// (`track_distance`, negated: positive drives along the view) and `slide`
/// (`eyepoint_slide`, along `(cos, -sin)` of the heading). **On this
/// client's screen a rising heading turns left** (the cockpit adds the
/// glance to the heading, positive left), so a positive `turn` or `slide`
/// goes left.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FreeKeys {
    pub turn: f32,
    pub tilt: f32,
    pub rise: f32,
    pub forward: f32,
    pub slide: f32,
}

/// Its rates, world units or degrees a second: the slide's
/// `eyepoint_slide_delta` (3600), the height's eight times
/// `track_height_delta` (288 m/s), the forward ease's goal 32 times
/// `track_distance_delta` (1152 m/s), the turn 72 and the tilt 45 a second.
const FREE_SLIDE_PER_SECOND: f32 = 3600.0;
const FREE_RISE_PER_SECOND: f32 = 8.0 * 3600.0;
const FREE_FORWARD_PER_SECOND: f32 = 32.0 * 3600.0;
const FREE_TURN_PER_SECOND: f32 = 72.0;
const FREE_TILT_PER_SECOND: f32 = 45.0;
/// The forward ease's time constant, ticks: one second.
const FREE_FORWARD_EASE: f32 = 181.0;
/// **Its tilt's reach**, degrees either way: the original's 90, short by a
/// tenth for the world's-up basis, as [`EJECTION_PITCH`].
const FREE_PITCH_LIMIT: f32 = 89.9;

impl Free {
    /// **Start it** where a camera stands, looking along `heading` at
    /// `pitch` (positive up), standing still; its roll is level.
    pub fn start(&mut self, eye: Vec3, heading: f32, pitch: f32) {
        let pitch = pitch.clamp(-FREE_PITCH_LIMIT, FREE_PITCH_LIMIT);
        self.pose = Some((eye, heading, pitch, 0.0));
    }

    /// Whether it is in use.
    #[must_use]
    pub fn running(&self) -> bool {
        self.pose.is_some()
    }

    /// Not in use.
    pub fn stop(&mut self) {
        self.pose = None;
    }

    /// **One frame of it**, `ticks` since the last, in the original's
    /// order (`0x10023EE7`): the sines from the pose the frame starts with;
    /// the slide across the view, the tilt, the rise, the forward ease
    /// along the view's horizontal, the turn; then the floor, 5 m over the
    /// ground (2 m where the ground is at or below zero).
    pub fn step(&mut self, keys: FreeKeys, ticks: f32, ground: &dyn Fn(f32, f32, f32) -> f32) {
        let Some((mut eye, mut heading, mut pitch, mut speed)) = self.pose else {
            return;
        };
        let seconds = ticks / 181.0;
        let (sin_h, cos_h) = heading.to_radians().sin_cos();
        let cos_p = pitch.to_radians().cos();
        let slide = keys.slide * FREE_SLIDE_PER_SECOND * seconds;
        eye.x += slide * cos_h;
        eye.z -= slide * sin_h;
        pitch = (pitch
            + keys.tilt.signum() * f32::from(keys.tilt != 0.0) * FREE_TILT_PER_SECOND * seconds)
            .clamp(-FREE_PITCH_LIMIT, FREE_PITCH_LIMIT);
        eye.y += keys.rise * FREE_RISE_PER_SECOND * seconds;
        let goal = keys.forward * FREE_FORWARD_PER_SECOND / 181.0;
        speed = ease(speed, goal, ticks, FREE_FORWARD_EASE);
        let step = speed * ticks;
        eye.x += step * cos_p * sin_h;
        eye.z += step * cos_p * cos_h;
        heading = (heading + keys.turn * FREE_TURN_PER_SECOND * seconds).rem_euclid(360.0);
        let floor = ground(eye.x, eye.z, eye.y);
        let clearance = if floor <= 0.0 {
            TRACK_CLEARANCE_LOW
        } else {
            TRACK_CLEARANCE
        };
        eye.y = eye.y.max(floor + clearance);
        self.pose = Some((eye, heading, pitch, speed));
    }

    /// **Where it stands**; `None` when not in use.
    #[must_use]
    pub fn placement(&self) -> Option<Placement> {
        let (eye, heading, pitch, _) = self.pose?;
        Some(Placement::looking(eye, direction(heading, pitch)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_follow_reverses_and_settles_across_frame_rates() {
        let at = Vec3::new(0.0, 1100.0, 0.0);
        let mut times = Vec::new();
        for fps in [30, 60, 120] {
            let mut track = Track::default();
            track.size(800.0);
            let mut settled = None;
            for frame in 0..=fps * 4 {
                let time = frame as f32 / fps as f32;
                let (pan, tilt) = if time < 1.0 {
                    (time * 30.0, 0.0)
                } else if time < 2.0 {
                    (80.0, 45.0)
                } else if time < 3.0 {
                    (-80.0, -45.0)
                } else {
                    (0.0, 0.0)
                };
                let d = direction(pan, tilt);
                let ray = Vec3::new(d.x * 20000.0, d.y * 20000.0, d.z * 20000.0);
                let ground = |_: f32, _: f32, _: f32| {
                    if (1.0..2.0).contains(&time) {
                        400.0
                    } else {
                        0.0
                    }
                };
                track.step_aim(at, ray, 181.0 / fps as f32, 0.0, at, &ground, |_, _| None);
                let pose = track.placement(at, 0.0, &ground);
                assert!(pose.eye.y >= ground(0.0, 0.0, 0.0) + 199.99);
                let sight = ray.minus(pose.eye.minus(at)).normalised();
                let error = sight
                    .dot(pose.forward())
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees();
                println!("aim_trace,{fps},{time:.5},{error:.4}");
                if time >= 2.0 && error < 1.0 {
                    settled.get_or_insert(time - 2.0);
                }
                if [2, 3, 4].iter().any(|&t| frame == t * fps - 1) {
                    assert!(error < 0.8, "{error}");
                }
            }
            times.push(settled.unwrap());
        }
        assert!(
            times
                .iter()
                .all(|t| *t < 0.5 && (t - times[0]).abs() < 0.05),
            "{times:?}"
        );
    }

    #[test]
    fn aim_follow_closes_against_a_wall_then_eases_back() {
        let at = Vec3::new(0.0, 1100.0, 0.0);
        let ray = Vec3::new(0.0, 0.0, 20000.0);
        let mut camera = Track::default();
        camera.size(800.0);
        let flat = |_: f32, _: f32, _: f32| 0.0;
        for fps in [30, 60, 120] {
            camera.stop();
            for frame in 0..fps {
                let wall = 3000.0 - 2000.0 * frame as f32 / fps as f32;
                camera.step_aim(at, ray, 181.0 / fps as f32, 0.0, at, &flat, |a, b| {
                    (b.z < -wall).then(|| b.minus(a).length() * wall / -b.z)
                });
                let eye = camera.placement(at, 0.0, &flat).eye;
                assert!(eye.z > -wall);
            }
            let before = camera.offset[2];
            // The wall gone, it waits a moment, then eases out.
            camera.step_aim(at, ray, 181.0 / fps as f32, 0.0, at, &flat, |_, _| None);
            assert!((camera.offset[2] - before).abs() < 0.1);
            for _ in 0..fps {
                camera.step_aim(at, ray, 181.0 / fps as f32, 0.0, at, &flat, |_, _| None);
            }
            assert!(camera.offset[2] < before - 500.0 && camera.offset[2] > -3900.0);
        }
    }

    /// The follow camera of a standing Mech over `seconds`, a frame every
    /// `1/fps`: its distance from the eye point at each frame, `clear(t)` the
    /// distance along the boom that is clear at that time.
    fn boom_over(fps: usize, seconds: f32, clear: impl Fn(f32) -> Option<f32>) -> Vec<f32> {
        let at = Vec3::new(0.0, 1100.0, 0.0);
        let ray = Vec3::new(0.0, 0.0, 20000.0);
        let flat = |_: f32, _: f32, _: f32| 0.0;
        let mut camera = Track::default();
        camera.size(800.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * fps as f32) as usize;
        (0..frames)
            .map(|frame| {
                let wall = clear(frame as f32 / fps as f32);
                camera.step_aim(at, ray, 181.0 / fps as f32, 0.0, at, &flat, |a, b| {
                    wall.filter(|wall| b.minus(a).length() > *wall)
                });
                let eye = camera.placement(at, 0.0, &flat).eye;
                let distance = eye.minus(at).length();
                assert!(wall.is_none_or(|wall| distance <= wall), "through the wall");
                distance
            })
            .collect()
    }

    /// **A wall behind a standing Mech holds the camera still**: it stood on
    /// the wall's near side and eased out into it again the next frame, so
    /// it rocked between the two at any frame rate, worst at a high one.
    #[test]
    fn a_wall_behind_holds_the_camera_still() {
        // Near the Mech, and just short of the camera's whole distance.
        for (fps, wall) in [30, 60, 90, 180]
            .map(|f| [(f, 2000.0), (f, 3500.0)])
            .concat()
        {
            let distances = boom_over(fps, 5.0, |_| Some(wall));
            let settled = &distances[2 * fps..];
            let (low, high) = settled
                .iter()
                .fold((f32::MAX, 0.0_f32), |(l, h), d| (l.min(*d), h.max(*d)));
            println!("wall at {wall}: {fps} fps: {low:.1} to {high:.1}");
            assert!(high - low < 1.0, "{fps} fps: {low} to {high}");
        }
    }

    /// **What comes and goes behind the Mech does not pump the camera**: the
    /// way blocked a tenth of a second in every half, it stays in at the
    /// shorter distance; clear for good, it goes out slowly, starting and
    /// ending gently, all the way.
    #[test]
    fn a_way_that_comes_and_goes_does_not_pump_the_camera() {
        for fps in [60, 180] {
            let blinking = |t: f32| (t < 6.0 && t % 0.5 < 0.1).then_some(2000.0);
            let distances = boom_over(fps, 12.0, blinking);
            let held = &distances[fps..5 * fps];
            let out = held.iter().fold(0.0_f32, |far, d| far.max(*d));
            println!("blink: {fps} fps: out to {out:.1}");
            assert!(out < 2000.0, "{fps} fps: pumped out to {out}");
            let fastest = distances[6 * fps..]
                .windows(2)
                .map(|d| (d[1] - d[0]) * fps as f32)
                .fold(0.0_f32, f32::max);
            println!("blink: {fps} fps: out at {fastest:.0} a second");
            assert!(fastest < 4_000.0, "{fps} fps: out at {fastest} a second");
            assert!(*distances.last().unwrap() > 3_990.0, "all the way out");
        }
    }

    /// **The follow camera takes over from the recovered one where it
    /// stands**: a scene over, or the viewpoint back from another actor.
    #[test]
    fn the_follow_camera_takes_over_where_the_other_stood() {
        let at = Vec3::new(0.0, 1100.0, 0.0);
        let ray = Vec3::new(0.0, 0.0, 20000.0);
        let flat = |_: f32, _: f32, _: f32| 0.0;
        let mut camera = Track::default();
        camera.size(800.0);
        for _ in 0..120 {
            camera.step_aim(at, ray, 3.0, 0.0, at, &flat, |_, _| None);
        }
        for _ in 0..120 {
            camera.step(at, 90.0, 3.0, 0.0, at, &flat);
        }
        let stood = camera.placement(at, 0.0, &flat).eye;
        camera.step_aim(at, ray, 1.0, 0.0, at, &flat, |_, _| None);
        let moved = camera.placement(at, 0.0, &flat).eye.minus(stood).length();
        // The two stand a quarter turn apart; one tick eases a twentieth.
        assert!(moved < 400.0, "{moved}");
    }

    /// **A thing a metre or two wide the camera swings past brings it in over
    /// some frames**: the look ahead meets it and is past it again before the
    /// boom gets there, and is remembered until it does.
    #[test]
    fn a_thing_swung_past_brings_the_camera_in_over_frames() {
        let at = Vec3::new(0.0, 1100.0, 0.0);
        let flat = |_: f32, _: f32, _: f32| 0.0;
        for fps in [60_usize, 180] {
            let mut camera = Track::default();
            camera.size(800.0);
            let mut last: Option<f32> = None;
            let mut most = 0.0_f32;
            let mut nearest = f32::MAX;
            for frame in 0..4 * fps {
                let time = frame as f32 / fps as f32;
                let aim = direction(60.0 * time, 0.0);
                let ray = Vec3::new(aim.x * 20000.0, 0.0, aim.z * 20000.0);
                // It stands 20 m off at a bearing of 120 to 124 degrees
                // behind the aim's zero, so the boom meets it at two seconds.
                camera.step_aim(at, ray, 181.0 / fps as f32, 0.0, at, &flat, |a, b| {
                    let d = b.minus(a);
                    let bearing = (-d.x).atan2(-d.z).to_degrees().rem_euclid(360.0);
                    ((120.0..124.0).contains(&bearing) && d.length() > 2000.0).then_some(2000.0)
                });
                let distance = camera.placement(at, 0.0, &flat).eye.minus(at).length();
                if let Some(last) = last.filter(|_| time > 1.0) {
                    most = most.max(last - distance);
                }
                nearest = nearest.min(if time > 1.0 { distance } else { f32::MAX });
                last = Some(distance);
            }
            println!("swung past: {fps} fps: in by at most {most:.0} a frame, to {nearest:.0}");
            assert!(nearest <= 1900.1, "it comes in: {nearest}");
            assert!(most < 48_000.0 / fps as f32, "{fps} fps: {most} in a frame");
        }
    }

    /// **Ground that comes up under the camera lifts it, not throws it**: a
    /// ledge 14 m up the camera swings out over, and off again.
    #[test]
    fn a_ledge_lifts_the_camera_gently() {
        let at = Vec3::new(0.0, 1100.0, 0.0);
        let ray = Vec3::new(0.0, 0.0, 20000.0);
        for fps in [60_usize, 180] {
            let mut camera = Track::default();
            camera.size(800.0);
            let mut last: Option<f32> = None;
            let mut most = 0.0_f32;
            for frame in 0..6 * fps {
                let time = frame as f32 / fps as f32;
                let floor = if (2.0..4.0).contains(&time) {
                    1_400.0
                } else {
                    0.0
                };
                let ground = |_: f32, _: f32, _: f32| floor;
                camera.step_aim(at, ray, 181.0 / fps as f32, 0.0, at, &ground, |_, _| None);
                let y = camera.placement(at, 0.0, &ground).eye.y;
                assert!(y >= floor + 200.0 - 0.1, "under the ledge: {y}");
                if let Some(last) = last.filter(|_| time > 1.0) {
                    most = most.max((y - last).abs());
                }
                last = Some(y);
                if (3.5..4.0).contains(&time) {
                    assert!(y > floor + 495.0, "clear of it: {y}");
                }
            }
            println!("ledge: {fps} fps: at most {most:.1} a frame");
            assert!(most < 4_500.0 / fps as f32, "{fps} fps: {most} in a frame");
        }
    }

    /// **The camera moves by time, not by frames**: a wall that closes in,
    /// stands and draws off gives the same distances at 60 and at 180 frames
    /// a second.
    #[test]
    fn the_boom_moves_the_same_at_any_frame_rate() {
        let wall = |t: f32| match t {
            t if t < 2.0 => None,
            t if t < 4.0 => Some(3500.0 - 900.0 * (t - 2.0)),
            t if t < 5.0 => Some(1700.0),
            t if t < 7.0 => Some(1700.0 + 700.0 * (t - 5.0)),
            _ => None,
        };
        let slow = boom_over(60, 10.0, wall);
        let fast = boom_over(180, 10.0, wall);
        let apart = slow
            .iter()
            .enumerate()
            .skip(60)
            .map(|(k, d)| (d - fast[3 * k + 2]).abs())
            .fold(0.0_f32, f32::max);
        println!("rates: at most {apart:.1} apart");
        assert!(apart < 40.0, "{apart}");
    }

    #[test]
    fn aim_follow_respects_orbit_stop_and_angle_wrap() {
        let at = Vec3::new(0.0, 1100.0, 0.0);
        let mut track = Track::default();
        track.size(800.0);
        let flat = |_: f32, _: f32, _: f32| 0.0;
        for x in [100.0, -100.0] {
            track.step_aim(
                at,
                Vec3::new(x, 0.0, -20000.0),
                2.0,
                0.0,
                at,
                &flat,
                |_, _| None,
            );
            assert!(track.yaw.abs() > 179.0);
        }
        track.stop();
        track.step_aim(
            at,
            Vec3::new(0.0, 0.0, 20000.0),
            90.0,
            1.0,
            at,
            &flat,
            |_, _| None,
        );
        assert_eq!(track.orbit, 270.0);
        assert!((track.yaw + 90.0).abs() < 0.01);
    }

    /// **A full orientation changes no existing camera** (plan V4): with the
    /// world's up an oriented placement is the looking one, its view matrix
    /// to the bit, and `at`'s and `looking`'s up is the world's. A rolled one
    /// tips the view about its forward: its forward is kept, and with its up
    /// leaning right a point straight above the eye is seen to the left.
    #[test]
    fn a_placement_keeps_its_up_and_the_worlds_by_default() {
        let eye = Vec3::new(164_677.3, 812.25, -98_123.7);
        let forward = direction(37.0, -6.0);
        let looking = Placement::looking(eye, forward);
        assert_eq!(looking.up(), WORLD_UP);
        assert_eq!(Placement::oriented(eye, forward, WORLD_UP), looking);
        assert_eq!(
            Placement::oriented(eye, forward, WORLD_UP).view(),
            Mat4::look_along(eye, forward, Vec3::new(0.0, 1.0, 0.0))
        );
        assert_eq!(Placement::at(eye, Vec3::new(0.0, 0.0, 0.0)).up(), WORLD_UP);
        // Rolled 30 degrees to the right about a forward along +Z: up leans
        // toward the view's right, which is -X there.
        let ahead = direction(0.0, 0.0);
        let (s, c) = 30_f32.to_radians().sin_cos();
        let rolled = Placement::oriented(Vec3::new(0.0, 0.0, 0.0), ahead, Vec3::new(-s, c, 0.0));
        assert_eq!(rolled.forward(), ahead);
        let above = rolled.view().transform_point(Vec3::new(0.0, 100.0, 1000.0));
        let level = Placement::looking(Vec3::new(0.0, 0.0, 0.0), ahead)
            .view()
            .transform_point(Vec3::new(0.0, 100.0, 1000.0));
        assert!(level[0].abs() < 1e-3, "{level:?}");
        assert!((above[0] + 50.0).abs() < 1e-2, "{above:?}");
        assert!((above[1] - 100.0 * c).abs() < 1e-2, "{above:?}");
    }

    /// **The free camera at the original's rates**: a second's turn 72
    /// degrees, a second's rise 288 m, a second's slide 36 m (to the left);
    /// forward eases (63% of 1152 m/s after a second, along the view's
    /// horizontal); the tilt stops short of straight up; the floor holds it
    /// 5 m over the ground; it never looks at anything.
    #[test]
    fn the_free_camera_moves_at_the_originals_rates() {
        let flat = |_: f32, _: f32, _: f32| 0.0;
        let still = Vec3::new(0.0, 10_000.0, 0.0);
        let mut camera = Free::default();
        assert!(camera.placement().is_none());
        camera.start(still, 0.0, 0.0);
        let keys = |f: fn(&mut FreeKeys)| {
            let mut k = FreeKeys::default();
            f(&mut k);
            k
        };
        camera.step(keys(|k| k.turn = 1.0), 181.0, &flat);
        assert!((camera.placement().unwrap().heading_degrees() - 72.0).abs() < 1e-3);

        camera.start(still, 0.0, 0.0);
        camera.step(keys(|k| k.rise = 1.0), 181.0, &flat);
        assert!((camera.placement().unwrap().eye.y - 38_800.0).abs() < 1.0);

        camera.start(still, 90.0, 0.0);
        camera.step(keys(|k| k.slide = 1.0), 181.0, &flat);
        let eye = camera.placement().unwrap().eye;
        assert!(
            eye.z < -3599.0 && eye.x.abs() < 1.0,
            "facing +X, a positive slide goes to -Z, the left: {eye:?}"
        );

        camera.start(still, 0.0, 0.0);
        for _ in 0..181 {
            camera.step(keys(|k| k.forward = 1.0), 1.0, &flat);
        }
        let speed = camera.pose.unwrap().3 * 181.0;
        assert!((speed / 115_200.0 - 0.632).abs() < 0.01, "{speed}");
        let eye = camera.placement().unwrap().eye;
        assert!(eye.z > 0.0 && eye.x.abs() < 1.0 && eye.y == 10_000.0);

        camera.start(still, 0.0, 0.0);
        camera.step(keys(|k| k.tilt = 1.0), 181.0 * 3.0, &flat);
        let forward = camera.placement().unwrap().forward();
        assert!(forward.y > 0.999 && forward.y < 1.0);

        camera.start(Vec3::new(0.0, 100.0, 0.0), 0.0, 0.0);
        camera.step(FreeKeys::default(), 1.0, &|_, _, _| 50.0);
        assert_eq!(camera.placement().unwrap().eye.y, 550.0);
    }

    /// **The ejection's climb and spin** at the original's numbers: 38.8 m
    /// after a second and 970 m after five, from rest; the spin turned about
    /// 46 degrees by one second and 1150 by five (wrapped); straight down;
    /// and a restart keeps the height and yaw it had.
    #[test]
    fn the_ejection_climbs_and_spins_as_the_original() {
        let mut camera = Ejection::default();
        assert!(camera.placement(Vec3::new(0.0, 0.0, 0.0), 0).is_none());
        camera.start(100, 1000.0, 30.0);
        let (height, _) = camera.height_and_yaw(100 + 181).unwrap();
        assert!((height - 1000.0 - 3879.0).abs() < 1.0, "{height}");
        let (height, yaw) = camera.height_and_yaw(100 + 905).unwrap();
        assert!((height - 1000.0 - 96_972.0).abs() < 5.0, "{height}");
        let turned = 0.0028 * 905.0 * 906.0 / 2.0;
        let expected = (30.0 + turned) % 360.0;
        assert!(
            (f64::from(yaw) - expected).abs() < 1e-3,
            "{yaw} against {expected}"
        );
        assert!((1140.0..1160.0).contains(&turned));
        let looks = camera
            .placement(Vec3::new(5.0, 0.0, 7.0), 100 + 905)
            .unwrap();
        assert!(looks.forward().y < -0.999 && looks.eye.x == 5.0 && looks.eye.z == 7.0);
        camera.start(100 + 905, height, yaw);
        assert_eq!(camera.height_and_yaw(100 + 905), Some((height, yaw)));
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// Heading zero points along `+Z`, which is the movement kernel's
    /// convention. If these ever disagree the camera looks somewhere the Mech
    /// is not driving, and it will look plausible while doing it.
    #[test]
    fn heading_zero_points_along_positive_z() {
        let forward = direction(0.0, 0.0);
        assert!(close(forward.x, 0.0) && close(forward.y, 0.0) && close(forward.z, 1.0));
        let right = direction(90.0, 0.0);
        assert!(close(right.x, 1.0) && close(right.z, 0.0), "{right:?}");
    }

    #[test]
    fn a_direction_is_a_unit_vector_at_any_pitch() {
        for heading in [0.0, 37.0, 180.0, -95.0] {
            for pitch in [0.0, 20.0, -35.0] {
                assert!(close(direction(heading, pitch).length(), 1.0));
            }
        }
    }

    /// The cockpit looks where the **torso** points, not where the legs do.
    /// That is the whole reason torso articulation exists.
    #[test]
    fn the_cockpit_looks_along_the_torso_rather_than_the_legs() {
        let subject = ViewSubject {
            view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
            heading_degrees: 0.0,
            torso_heading_degrees: 90.0,
            eye_offset: Vec3::new(0.0, 10.0, 0.0),
            ..ViewSubject::default()
        };
        let placement = place(subject, ViewMode::Cockpit, 0.0, 0.0);
        assert!(close(placement.eye.y, 10.0), "eye should be at eye height");
        let aim = placement.target.minus(placement.eye);
        assert!(close(aim.x, 1.0) && close(aim.z, 0.0), "{aim:?}");
    }

    /// **The cockpit tips with the body.** A legged Mech toppled flat
    /// forward has its eye on the ground a body's height ahead of its feet
    /// and looks straight down; one on its back looks straight up; a body
    /// half-way down tips the aim by exactly its pitch, with the torso's own
    /// pitch on top. The chase view reads none of it.
    #[test]
    fn the_cockpit_pitches_with_the_body() {
        let standing = ViewSubject {
            view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
            eye_offset: Vec3::new(0.0, 100.0, 0.0),
            ..ViewSubject::default()
        };
        let flat = ViewSubject {
            view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
            body_pitch_degrees: 90.0,
            ..standing
        };
        let placement = place(flat, ViewMode::Cockpit, 0.0, 0.0);
        assert!(
            close(placement.eye.y, 0.0) && close(placement.eye.z, 100.0),
            "the eye lies a body's height ahead, on the ground: {:?}",
            placement.eye
        );
        let aim = placement.target.minus(placement.eye);
        assert!(close(aim.y, -1.0), "and looks straight down: {aim:?}");

        let on_its_back = place(
            ViewSubject {
                view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
                body_pitch_degrees: -90.0,
                ..standing
            },
            ViewMode::Cockpit,
            0.0,
            0.0,
        );
        let aim = on_its_back.target.minus(on_its_back.eye);
        assert!(
            close(aim.y, 1.0),
            "on its back it looks straight up: {aim:?}"
        );
        assert!(close(on_its_back.eye.z, -100.0), "{:?}", on_its_back.eye);

        // Half-way down, at a heading, with the torso raised: the eye goes
        // forward along the heading, and the view takes the body's pitch
        // and **none of the torso's** at the classic share — the torso's
        // tilt goes to the reticle instead. See
        // [`ViewSubject::view_pitch_share`].
        let halfway = place(
            ViewSubject {
                view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
                heading_degrees: 90.0,
                torso_heading_degrees: 90.0,
                torso_pitch_degrees: 10.0,
                body_pitch_degrees: 45.0,
                ..standing
            },
            ViewMode::Cockpit,
            0.0,
            0.0,
        );
        let expected = direction(90.0, -45.0);
        let aim = halfway.target.minus(halfway.eye);
        assert!(
            close(aim.x, expected.x) && close(aim.y, expected.y) && close(aim.z, expected.z),
            "{aim:?} against {expected:?}"
        );
        assert!(
            close(halfway.eye.x, 100.0 * 45f32.to_radians().sin())
                && close(halfway.eye.y, 100.0 * 45f32.to_radians().cos())
                && close(halfway.eye.z, 0.0),
            "{:?}",
            halfway.eye
        );

        let chase_standing = place(standing, ViewMode::Chase, 100.0, 40.0);
        let chase_flat = place(flat, ViewMode::Chase, 100.0, 40.0);
        assert_eq!(chase_standing, chase_flat, "the chase view is unchanged");
    }

    /// The torso's tilt raises and lowers the view **only where the share
    /// says so**, which is the whole of the reticle's travel.
    #[test]
    fn the_view_takes_its_share_of_the_torso_tilt() {
        let tilted = |share: f32, pitch: f32| {
            place(
                ViewSubject {
                    view_pitch_share: share,
                    torso_pitch_degrees: pitch,
                    ..ViewSubject::default()
                },
                ViewMode::Cockpit,
                0.0,
                0.0,
            )
        };
        let pitch_of = |p: Placement| {
            let d = p.forward();
            (d.y / (d.x * d.x + d.z * d.z).sqrt()).atan().to_degrees()
        };
        // Centred: the view takes the field whole, the pitch the aim is
        // built with, so the aim stays in the middle of the frame.
        for pitch in [15.0f32, -15.0] {
            let up = tilted(CENTRED_VIEW_PITCH_SHARE, pitch);
            assert!((pitch_of(up) - pitch).abs() < 1e-3, "{up:?}");
        }
        // Classic: the view does not move at all, so the reticle carries
        // the whole tilt up and down the frame.
        for pitch in [30.0f32, -30.0, 0.0] {
            let held = tilted(CLASSIC_VIEW_PITCH_SHARE, pitch);
            assert!(
                close(held.target.y, held.eye.y),
                "the classic view is level at {pitch} degrees of tilt: {held:?}"
            );
        }
    }

    /// **A glance turns the cockpit view about the eye**, to the pilot's
    /// left for a positive angle, and levels it at a full side glance; the
    /// eye does not move.
    #[test]
    fn a_glance_turns_the_cockpit_view_about_the_eye() {
        let subject = ViewSubject {
            torso_pitch_degrees: 10.0,
            view_pitch_share: CENTRED_VIEW_PITCH_SHARE,
            eye_offset: Vec3::new(0.0, 500.0, 50.0),
            ..ViewSubject::default()
        };
        let ahead = place(subject, ViewMode::Cockpit, 0.0, 0.0);
        let left = place(
            ViewSubject {
                glance_degrees: 90.0,
                ..subject
            },
            ViewMode::Cockpit,
            0.0,
            0.0,
        );
        let right = place(
            ViewSubject {
                glance_degrees: -90.0,
                ..subject
            },
            ViewMode::Cockpit,
            0.0,
            0.0,
        );
        assert_eq!(ahead.eye, left.eye, "the eye stays put");
        let (l, r, a) = (left.forward(), right.forward(), ahead.forward());
        assert!(a.z > 0.9 && a.y > 0.1, "ahead looks forward and up: {a:?}");
        // The pilot's left is `+X` at heading zero.
        assert!(close(l.x, 1.0) && close(l.y, 0.0), "left, and level: {l:?}");
        assert!(
            close(r.x, -1.0) && close(r.y, 0.0),
            "right, and level: {r:?}"
        );
    }

    /// **A chase camera that tracks the heading rigidly cannot show a turn.**
    ///
    /// The measurement is where the subject's own nose lands *sideways* in the
    /// camera's view. Rigid, the eye is `−direction(heading) × distance` from
    /// the subject and the nose is `+direction(heading) × length` from it, so
    /// the two are collinear: the nose sits dead centre at **every** heading and
    /// the Mech presents the identical face however far it has turned. Let the
    /// bearing lag and the nose swings off centre, which is the turn becoming
    /// visible.
    ///
    /// This is why the steering looked broken when it was not — the heading was
    /// integrating correctly the whole time and the camera could not report it.
    #[test]
    fn a_rigid_chase_camera_cannot_show_the_subject_turn() {
        /// How far off the view's centre line the subject's nose falls.
        fn nose_offset(subject: ViewSubject) -> f32 {
            let placement = place(subject, ViewMode::Chase, 100.0, 0.0);
            let nose = direction(subject.heading_degrees, 0.0);
            let to_nose = Vec3::new(
                subject.position.x + nose.x * 30.0 - placement.eye.x,
                0.0,
                subject.position.z + nose.z * 30.0 - placement.eye.z,
            );
            // The view's own left, on the ground plane: forward turned 90.
            let forward = direction(subject.chase_heading_degrees, 0.0);
            to_nose.x * forward.z - to_nose.z * forward.x
        }

        for heading in [0.0, 45.0, 90.0, 180.0, -120.0] {
            let rigid = ViewSubject {
                view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
                heading_degrees: heading,
                chase_heading_degrees: heading,
                ..ViewSubject::default()
            };
            assert!(
                nose_offset(rigid).abs() < 1e-3,
                "at heading {heading} a rigid camera still shows the nose dead \
                 centre, which is the whole problem"
            );
        }

        // The same subject, with the camera a quarter-turn behind: the nose is
        // now well off centre, so the rotation is on screen.
        let lagging = ViewSubject {
            view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
            heading_degrees: 90.0,
            chase_heading_degrees: 65.0,
            ..ViewSubject::default()
        };
        assert!(
            nose_offset(lagging).abs() > 10.0,
            "a lagging camera must show the turn: {}",
            nose_offset(lagging)
        );
    }

    /// A chase camera sits **behind its own bearing**, which means against that
    /// bearing's forward vector. Putting it at `+Z` instead would frame the
    /// subject from the front for every bearing but zero — and correctly at
    /// zero, which is exactly how that error survives a first look.
    ///
    /// The bearing is [`ViewSubject::chase_heading_degrees`] and it is not the
    /// subject's heading: see
    /// [`a_rigid_chase_camera_cannot_show_the_subject_turn`]. Here they are set
    /// together, because the geometry under test is the same either way.
    #[test]
    fn the_chase_camera_sits_behind_its_bearing_at_every_angle() {
        for heading in [0.0, 45.0, 90.0, 180.0, -120.0] {
            let subject = ViewSubject {
                view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
                heading_degrees: heading,
                chase_heading_degrees: heading,
                ..ViewSubject::default()
            };
            let placement = place(subject, ViewMode::Chase, 50.0, 20.0);
            let forward = direction(heading, 0.0);
            let to_eye = placement.eye.minus(subject.position);
            // The horizontal part of the eye offset opposes the forward vector.
            let along = to_eye.x * forward.x + to_eye.z * forward.z;
            assert!(
                along < -49.0,
                "at heading {heading} the camera was {along} along forward, not behind"
            );
            assert!(placement.eye.y > subject.position.y, "and above it");
        }
    }

    /// The subject must land in front of the camera, or the near plane clips
    /// the thing the view exists to show.
    #[test]
    fn the_subject_is_in_front_of_a_chase_camera() {
        let subject = ViewSubject {
            view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
            heading_degrees: 33.0,
            eye_offset: Vec3::new(0.0, 12.0, 0.0),
            ..ViewSubject::default()
        };
        let placement = place(subject, ViewMode::Chase, 60.0, 25.0);
        assert!(placement.distance() > 60.0, "{}", placement.distance());
        // In view space the camera looks down its own −Z, so the subject must
        // have a negative view-space Z.
        let view = placement.view();
        let seen = view.transform_point(placement.target);
        assert!(
            seen[2] < 0.0,
            "the subject projected behind the eye: {seen:?}"
        );
        assert!(close(seen[0], 0.0) && close(seen[1], 0.0), "and off-centre");
    }

    /// **A cockpit camera far from the world origin must still turn
    /// smoothly**, which is the fault this caught and the one it exists to
    /// stop coming back.
    ///
    /// The camera's forward vector used to be `target − eye`, and a cockpit
    /// target is the eye plus a **unit** vector. At `tra1scn1`'s opening mark
    /// — 59,513 out on `x` and 164,677 on `z` — an `f32` spaces its values
    /// 0.0196 apart, so the sum rounded to that grid and the difference came
    /// back quantised to two per cent of a unit vector. The view snapped in
    /// steps of about a degree at every turn rate, and the owner reported it
    /// as the view clicking between positions.
    ///
    /// A twentieth of a degree a step is finer than the quantisation was by a
    /// factor of twenty, so a placement that reconstructs its direction fails
    /// this and one that keeps it passes.
    #[test]
    fn a_cockpit_camera_far_from_the_origin_turns_by_every_step_it_is_given() {
        let step = 0.05_f32;
        let mut moved = 0;
        let mut previous: Option<f32> = None;
        for index in 0..200 {
            let heading = 50.0 + step * index as f32;
            let subject = ViewSubject {
                view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
                position: Vec3::new(-59_513.4, 1_383.0, -164_676.8),
                heading_degrees: 50.0,
                torso_heading_degrees: heading,
                eye_offset: Vec3::new(0.0, 821.0, 0.0),
                ..ViewSubject::default()
            };
            let placement = place(subject, ViewMode::Cockpit, 0.0, 0.0);
            let drawn = placement.heading_degrees();
            assert!(
                (drawn - heading).abs() < 1e-3,
                "the camera drew {drawn} for a torso at {heading}"
            );
            if previous.is_some_and(|was| (drawn - was).abs() > 1e-6) {
                moved += 1;
            }
            previous = Some(drawn);
        }
        assert_eq!(moved, 199, "the view held still on some of the 199 steps");
    }
    /// The camera must move with the Mech rather than staying at the origin,
    /// which is the failure a camera framing a fixed subject never shows.
    #[test]
    fn the_camera_follows_the_subject_across_the_world() {
        let far = ViewSubject {
            view_pitch_share: CLASSIC_VIEW_PITCH_SHARE,
            position: Vec3::new(1_000.0, 0.0, -2_000.0),
            eye_offset: Vec3::new(0.0, 12.0, 0.0),
            ..ViewSubject::default()
        };
        for mode in [ViewMode::Cockpit, ViewMode::Chase] {
            let placement = place(far, mode, 50.0, 20.0);
            assert!(
                (placement.eye.x - far.position.x).abs() < 60.0
                    && (placement.eye.z - far.position.z).abs() < 60.0,
                "{mode:?} left the camera at {:?}",
                placement.eye
            );
        }
    }

    /// **`heading_degrees` is the inverse of `direction`**, held together here
    /// rather than by inspection, because the animated sky channel's rotation
    /// depends on the two agreeing and a sign error there turns the cloud sheet
    /// the wrong way.
    #[test]
    fn a_placements_heading_inverts_the_direction_it_was_built_from() {
        for heading in [-179.0f32, -90.0, -1.0, 0.0, 1.0, 45.0, 90.0, 179.0] {
            let aim = direction(heading, 0.0);
            let placement = Placement::looking(Vec3::new(100.0, 200.0, 300.0), aim);
            let round_trip = placement.heading_degrees();
            assert!(
                (round_trip - heading).abs() < 1e-3,
                "heading {heading} came back as {round_trip}"
            );
        }
    }

    /// And a pitched camera keeps the heading it was aimed with, which is what
    /// makes it safe to read off a cockpit view that is looking up or down.
    #[test]
    fn pitch_does_not_disturb_the_heading() {
        for pitch in [-60.0f32, -20.0, 0.0, 20.0, 60.0] {
            let aim = direction(30.0, pitch);
            let placement = Placement::looking(Vec3::new(0.0, 0.0, 0.0), aim);
            let heading = placement.heading_degrees();
            assert!(
                (heading - 30.0).abs() < 1e-3,
                "pitch {pitch} moved the heading to {heading}"
            );
        }
    }

    /// **The outside camera, the original's mode 1**: sized once at five
    /// extents, an eighth of that up; settled behind the subject and
    /// looking at it; out of the cockpit it starts at the eye and is most of
    /// the way out in a second and a half; the death's orbit turns it 45
    /// degrees a second; it keeps clear of the ground.
    #[test]
    fn the_outside_camera_eases_out_and_orbits() {
        // World units, to a hundredth: sin(180) is not quite zero in f32.
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        let flat = |_: f32, _: f32, _: f32| 0.0;
        let at = Vec3::new(1000.0, 800.0, 2000.0);
        let mut track = Track::default();
        track.size(810.0);
        track.size(99.0);
        assert!(near(track.distance, 4050.0) && near(track.height, 506.25));
        // Heading 0 faces +Z: behind is -Z.
        let settled = track.placement(at, 0.0, &flat);
        assert!(near(settled.eye.z, 2000.0 - 4050.0) && near(settled.eye.x, 1000.0));
        assert!(near(settled.eye.y, 800.0 + 506.25));
        assert!(
            settled.forward.z > 0.0 && settled.forward.y < 0.0,
            "at the Mech"
        );
        // Out of the cockpit: from the eye itself.
        let mut ticks = 0;
        track.step(at, 0.0, 0.0, 0.0, at, &flat);
        let start = track.placement(at, 0.0, &flat).eye;
        assert!(near(start.z, 2000.0), "starts at the eye: {start:?}");
        while ticks < 272 {
            track.step(at, 0.0, 1.0, 0.0, at, &flat);
            ticks += 1;
        }
        let out = 2000.0 - track.placement(at, 0.0, &flat).eye.z;
        assert!(
            out > 0.9 * 4050.0 && out < 4050.0,
            "most of the way out: {out}"
        );
        // The death's orbit: 181 ticks, 45.25 degrees.
        let before = track.orbit;
        for _ in 0..181 {
            track.step(at, 0.0, 1.0, TRACK_DEATH_ORBIT_PER_TICK, at, &flat);
        }
        assert!(near(wrap_degrees(track.orbit - before), 45.25));
        // Over ground higher than it would stand, it rises clear.
        // The player's keys: 36 m a second, held between a 1.75th and four
        // times the first distance, the height above minus the Mech's own.
        track.steer(1.0, 0.0, 181.0, 800.0);
        assert!(near(track.distance, 4050.0 + 3600.0));
        track.steer(-1.0, 0.0, 181.0 * 10.0, 800.0);
        assert!(near(track.distance, 4050.0 / 1.75));
        track.steer(0.0, -1.0, 181.0 * 10.0, 800.0);
        assert!(near(track.height, -800.0));
        track.steer(0.0, 1.0, 181.0 * 100.0, 800.0);
        assert!(near(track.height, 4.0 * 4050.0));
        let hill = |_: f32, _: f32, _: f32| 2000.0;
        let mut fresh = Track::default();
        fresh.size(810.0);
        let high = fresh.placement(at, 0.0, &hill);
        assert!(near(high.eye.y, 2500.0), "{high:?}");
    }
}
