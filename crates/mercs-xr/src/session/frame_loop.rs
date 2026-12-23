//! **The XR frame loop** (V2 of
//! [the plan](../../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md)): the session's
//! events, `xrWaitFrame`, `xrBeginFrame`, the views located late, and
//! `xrEndFrame`, as one reusable loop a host drives a frame at a time.
//!
//! V1's `xr_clear` held this loop inline; it is here so the client can run
//! its own frames paced by the runtime. A host's frame is:
//!
//! 1. [`Pacer::pump`]: the runtime's events. The session begins when the
//!    runtime says `READY` and ends when it says `STOPPING`; until it is
//!    running there is nothing to pace and the host draws as it would without
//!    a headset.
//! 2. [`Pacer::begin`]: `xrWaitFrame`, which blocks until the runtime wants
//!    the next frame (that is the pacing), then `xrBeginFrame`. It returns
//!    the frame's predicted display time.
//! 3. The host's own work: the simulation's steps for the time that passed.
//! 4. [`Pacer::locate`]: the eyes' poses for the predicted display time,
//!    **as late as the host can ask**, just before it composes the world, so
//!    the pose the frame is drawn with is the freshest prediction.
//! 5. [`Pacer::end`]: the eyes drawn into the swapchain and the frame handed
//!    back (`xrEndFrame`) with the same poses, so the compositor reprojects
//!    from the pose the image was drawn for.
//!
//! **The head pose is presentation only.** Nothing here reaches a
//! simulation; a host keeps the located views to itself (plan V4, the
//! owner's answers: the effects viewer stays the untracked cockpit eye).
//!
//! Two pacers implement it: [`OpenXrLoop`], on a real runtime, and
//! [`StandIn`], which needs neither runtime nor headset: plain Vulkan stands
//! in for the device (V1's [`SharedDevice::create_direct`]), a timer for
//! `xrWaitFrame`, and a scripted head for the tracking, so a machine without
//! a headset runs the host's whole VR frame path.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::controllers::{ControllerActions, SessionReader, Suggestion};
use super::swapchain::{EYES, EyeSwapchain};
use super::vulkan::{DeviceRequest, SharedDevice};
use super::{Headset, Runtime, Session, Stage, VIEW_TYPE, XrError, load_entry, xr};

/// One frame's timing, as the runtime predicted it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameTiming {
    /// When the frame's image is predicted to reach the eyes, in the
    /// runtime's clock (nanoseconds; only differences mean anything).
    pub display_time_nanos: i64,
    /// The display's frame period as the runtime predicts it.
    pub period_nanos: i64,
    /// `false` when the runtime wants the frame ended without layers (the
    /// headset is off the face, the dashboard has focus): the host still
    /// ends it, and may skip drawing the eyes.
    pub should_render: bool,
}

/// A frame [`Pacer::begin`] began. It must go back through [`Pacer::end`]:
/// every `xrBeginFrame` needs its `xrEndFrame`.
#[must_use = "a begun frame must be ended with Pacer::end"]
#[derive(Debug)]
pub struct BegunFrame {
    pub timing: FrameTiming,
    /// How long `xrWaitFrame` (or the stand-in's timer) blocked.
    pub waited: Duration,
}

/// The field of view of one eye, in radians as OpenXR gives it: `left` and
/// `down` are negative for a view centred on its axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fov {
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

/// One eye's located view, in the session's `LOCAL` space: metres, `+Y` up,
/// `-Z` ahead, as OpenXR defines it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeView {
    /// A unit quaternion, `x, y, z, w`: the eye's orientation.
    pub orientation: [f32; 4],
    pub position: [f32; 3],
    pub fov: Fov,
}

impl EyeView {
    fn from_xr(view: &xr::View) -> Self {
        let q = view.pose.orientation;
        let p = view.pose.position;
        Self {
            orientation: [q.x, q.y, q.z, q.w],
            position: [p.x, p.y, p.z],
            fov: Fov {
                left: view.fov.angle_left,
                right: view.fov.angle_right,
                up: view.fov.angle_up,
                down: view.fov.angle_down,
            },
        }
    }

    fn to_xr_pose(self) -> xr::Posef {
        let [x, y, z, w] = self.orientation;
        let [px, py, pz] = self.position;
        xr::Posef {
            orientation: xr::Quaternionf { x, y, z, w },
            position: xr::Vector3f {
                x: px,
                y: py,
                z: pz,
            },
        }
    }

    fn to_xr_fov(self) -> xr::Fovf {
        xr::Fovf {
            angle_left: self.fov.left,
            angle_right: self.fov.right,
            angle_up: self.fov.up,
            angle_down: self.fov.down,
        }
    }

    /// The eye's heading (positive turns left, about `+Y`) and pitch
    /// (positive up), degrees: for a report, not for drawing.
    #[must_use]
    pub fn yaw_pitch_degrees(&self) -> (f32, f32) {
        // The view's forward, -Z, rotated by the orientation.
        let forward = rotate(self.orientation, [0.0, 0.0, -1.0]);
        let yaw = (-forward[0]).atan2(-forward[2]).to_degrees();
        let pitch = forward[1].clamp(-1.0, 1.0).asin().to_degrees();
        (yaw, pitch)
    }
}

/// `v` rotated by the unit quaternion `q` (`x, y, z, w`).
#[must_use]
pub fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q;
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let u = [qx, qy, qz];
    let t = cross(u, v).map(|c| 2.0 * c);
    let c = cross(u, t);
    [
        v[0] + qw * t[0] + c[0],
        v[1] + qw * t[1] + c[1],
        v[2] + qw * t[2] + c[2],
    ]
}

/// Where the session stands, after the runtime's events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pump {
    /// No session running: not yet `READY`, or between `STOPPING` and the
    /// runtime's next word. Nothing to pace.
    Idle,
    /// The session runs: begin a frame.
    Running,
    /// The runtime is done with the session (`EXITING`, `LOSS_PENDING`, or
    /// the instance lost): drop the pacer.
    Exited,
}

/// **The image a frame's eyes are drawn into**: one texture of [`EYES`]
/// layers (layer 0 the left eye, layer 1 the right), and a view of each
/// layer. It dereferences to the views, for a draw that renders into them;
/// a host that copies its own frame in (V3) copies into `texture`'s layers.
pub struct EyeImages<'a> {
    pub texture: &'a wgpu::Texture,
    pub views: &'a [wgpu::TextureView; EYES],
}

impl std::ops::Deref for EyeImages<'_> {
    type Target = [wgpu::TextureView; EYES];

    fn deref(&self) -> &Self::Target {
        self.views
    }
}

/// The eyes' draw: an encoder, the image (each eye's layer and its view),
/// and the eyes' located views.
pub type DrawEyes<'a> = dyn FnMut(&mut wgpu::CommandEncoder, &EyeImages<'_>, &[EyeView; EYES]) + 'a;

/// A frame loop paced by a runtime: see the module docs for the order.
pub trait Pacer: Send {
    /// A line for a log: the runtime, the headset, the eye size.
    fn describe(&self) -> String;

    /// The device the eyes are drawn on, for the host's own resources.
    fn device(&self) -> &SharedDevice;

    /// The format of the eyes' images.
    fn eye_format(&self) -> wgpu::TextureFormat;

    /// Each eye's image, width and height: the runtime's recommended size
    /// (or the stand-in's), which the eyes' swapchain is made at.
    fn eye_extent(&self) -> (u32, u32);

    /// The runtime's events, and where the session stands after them.
    fn pump(&mut self) -> Result<Pump, XrError>;

    /// Wait for the runtime's frame and begin it. Call only after
    /// [`Self::pump`] said [`Pump::Running`].
    fn begin(&mut self) -> Result<BegunFrame, XrError>;

    /// The eyes' views for the frame's predicted display time. Ask as late
    /// as the frame allows.
    fn locate(&mut self, frame: &BegunFrame) -> Result<[EyeView; EYES], XrError>;

    /// Draw the eyes with `views` (when given and the runtime wants the
    /// frame drawn) and end the frame. With no views the frame ends with no
    /// layers, which every runtime accepts.
    fn end(
        &mut self,
        frame: BegunFrame,
        views: Option<&[EyeView; EYES]>,
        draw: &mut DrawEyes<'_>,
    ) -> Result<(), XrError>;

    /// Ask the runtime to end the session; [`Self::pump`] reports
    /// [`Pump::Exited`] once it has.
    fn request_exit(&mut self) -> Result<(), XrError>;

    /// The stand-in, when this pacer is one: its eyes can be read back.
    fn as_stand_in(&self) -> Option<&StandIn> {
        None
    }

    /// The same, to script its head (V4).
    fn as_stand_in_mut(&mut self) -> Option<&mut StandIn> {
        None
    }

    /// Whether the runtime gave the session the input focus (`FOCUSED`):
    /// the player is in the headset and its input is this application's.
    /// A pacer with no runtime never has it.
    fn focused(&self) -> bool {
        false
    }

    /// **Whether the runtime moved the seated space since the last call**
    /// (V4): an `XrEventDataReferenceSpaceChangePending` for `LOCAL`, which
    /// a runtime sends when the player recentres in its own menu. The host
    /// recentres its head at the next located pose. Taken once.
    fn take_reference_change(&mut self) -> bool {
        false
    }

    /// **Whether the session was hidden and is shown again since the last
    /// call** ([`Shown`]): the headset was taken off and put back on. Taken
    /// once.
    fn take_shown_again(&mut self) -> bool {
        false
    }

    /// **What the runtime said of the last located views** (N07): the raw
    /// `XrViewStateFlags` bits `xrLocateViews` returned with them
    /// ([`VIEW_ORIENTATION_VALID`], [`VIEW_POSITION_VALID`],
    /// [`VIEW_ORIENTATION_TRACKED`], [`VIEW_POSITION_TRACKED`]), for the
    /// frame trace. `None` for a pacer with no runtime.
    fn view_flags(&self) -> Option<u64> {
        None
    }
}

/// `XrViewStateFlags`' orientation-valid bit, as [`Pacer::view_flags`]
/// gives it.
pub const VIEW_ORIENTATION_VALID: u64 = 0x1;
/// The position-valid bit.
pub const VIEW_POSITION_VALID: u64 = 0x2;
/// The orientation-tracked bit: the runtime is tracking it, not holding or
/// inferring it.
pub const VIEW_ORIENTATION_TRACKED: u64 = 0x4;
/// The position-tracked bit.
pub const VIEW_POSITION_TRACKED: u64 = 0x8;

/// **Whether a reference-space change is the seated space's** (V4): the
/// one the views are located in, `LOCAL`.
#[must_use]
pub fn moves_the_seat(space: xr::ReferenceSpaceType) -> bool {
    space == xr::ReferenceSpaceType::LOCAL
}

/// **Whether the player can see the session**, from its states: `VISIBLE` and
/// `FOCUSED` are seen, every other is not. A runtime takes a session out of
/// both when the headset comes off. Its own menu over the game takes the
/// focus alone and leaves the session `VISIBLE`, so it is not told as taking
/// the headset off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    seen: bool,
    hidden: bool,
    again: bool,
}

impl Shown {
    /// The session entered `state`.
    pub fn enter(&mut self, state: xr::SessionState) {
        if matches!(state, xr::SessionState::VISIBLE | xr::SessionState::FOCUSED) {
            self.again |= std::mem::take(&mut self.hidden);
            self.seen = true;
        } else if std::mem::take(&mut self.seen) {
            self.hidden = true;
        }
    }

    /// Whether it was hidden and is shown again since the last call.
    pub fn take_again(&mut self) -> bool {
        std::mem::take(&mut self.again)
    }
}

/// The session's state between events, kept apart from the OpenXR calls so
/// the rules can be tested without a runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopState {
    /// Created, waiting for `READY`.
    Waiting,
    /// `xrBeginSession` succeeded.
    Running,
    /// `xrEndSession` done after `STOPPING`; the runtime may begin it again
    /// (`READY`) or let it go (`EXITING`).
    Stopped,
    /// Done: drop the session.
    Exited,
}

/// What an event asks of the loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionCall {
    Begin,
    End,
}

/// The session events the loop acts on, from `XrEventDataSessionStateChanged`
/// and `XrEventDataInstanceLossPending`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    Ready,
    Stopping,
    Exiting,
    LossPending,
    InstanceLost,
    /// Any other state (`IDLE`, `SYNCHRONIZED`, `VISIBLE`, `FOCUSED`): no
    /// call, no change.
    Other,
}

impl SessionEvent {
    fn from_state(state: xr::SessionState) -> Self {
        match state {
            xr::SessionState::READY => Self::Ready,
            xr::SessionState::STOPPING => Self::Stopping,
            xr::SessionState::EXITING => Self::Exiting,
            xr::SessionState::LOSS_PENDING => Self::LossPending,
            _ => Self::Other,
        }
    }
}

/// The loop's rule: the state after `event`, and the call it needs.
/// `READY` begins the session and `STOPPING` ends it, as the OpenXR
/// lifecycle requires; `EXITING` and either loss leave.
#[must_use]
pub fn next_state(state: LoopState, event: SessionEvent) -> (LoopState, Option<SessionCall>) {
    match (state, event) {
        (LoopState::Exited, _) => (LoopState::Exited, None),
        (_, SessionEvent::Exiting | SessionEvent::LossPending | SessionEvent::InstanceLost) => {
            (LoopState::Exited, None)
        }
        (LoopState::Waiting | LoopState::Stopped, SessionEvent::Ready) => {
            (LoopState::Running, Some(SessionCall::Begin))
        }
        (LoopState::Running, SessionEvent::Stopping) => {
            (LoopState::Stopped, Some(SessionCall::End))
        }
        (state, _) => (state, None),
    }
}

/// What a start-up says about the device at stages 4 to 6: the Vulkan
/// version asked for, the queue, the adapter wgpu adopted. `how` says who
/// created the device ("through OpenXR", or the stand-in's "directly").
#[must_use]
pub fn device_report(shared: &SharedDevice, how: &str) -> [(Stage, String); 3] {
    let api = shared.api_version;
    let raw = shared.raw();
    let info = shared.adapter.get_info();
    let limits = shared.device.limits();
    [
        (
            Stage::VulkanRequirements,
            format!(
                "Vulkan {}.{} requested",
                ash::vk::api_version_major(api),
                ash::vk::api_version_minor(api)
            ),
        ),
        (
            Stage::Vulkan,
            format!(
                "instance and device created {how}, queue family {} index {}",
                raw.queue_family_index, raw.queue_index
            ),
        ),
        (
            Stage::Wgpu,
            format!(
                "wgpu adapter \"{}\" ({:?}, driver {}); a buffer up to {} MB, a storage binding up to {} MB",
                info.name,
                info.backend,
                info.driver_info,
                limits.max_buffer_size >> 20,
                limits.max_storage_buffer_binding_size >> 20
            ),
        ),
    ]
}

/// How long the loop waits for `EXITING` after it asked to leave and ended
/// the session, before it leaves anyway: a runtime that never says it must
/// not hold the host.
pub const EXIT_GRACE: Duration = Duration::from_secs(5);

/// The OpenXR pacer: a session on the runtime's headset, sharing the device
/// wgpu adopted (V1).
pub struct OpenXrLoop {
    // Dropped explicitly, in order, by `Drop`: the swapchain (after wgpu's
    // hold on its images), the session, then the device. The runtime may
    // touch the device until the session is gone.
    swapchain: Option<EyeSwapchain>,
    session: Option<Session>,
    shared: Option<SharedDevice>,
    headset: Headset,
    runtime: Runtime,
    state: LoopState,
    /// Whether the session runs, shared with the controllers' reader so it
    /// reads only between `xrBeginSession` and `xrEndSession`.
    running: Arc<AtomicBool>,
    /// The last state the runtime gave was `FOCUSED`.
    focused: bool,
    /// The runtime moved the seated space (V4), not yet taken.
    reference_changed: bool,
    /// The session hidden and shown again ([`Shown`]).
    shown: Shown,
    exit_requested_at: Option<Instant>,
    /// The flags `xrLocateViews` returned last ([`Pacer::view_flags`]).
    view_flags: Option<u64>,
}

impl OpenXrLoop {
    /// Stages 1 to 7: the loader (`loader`, or the platform's search), the
    /// instance, the headset, the device and the session. `progress` hears
    /// each stage as it is reached. The swapchain (stage 8) is made at the
    /// first frame the runtime wants drawn.
    pub fn start(
        loader: Option<&std::path::Path>,
        application_name: &str,
        request: &DeviceRequest<'_>,
        progress: &mut dyn FnMut(Stage, String),
    ) -> Result<Self, XrError> {
        let entry = load_entry(loader)?;
        progress(
            Stage::Loader,
            match loader {
                Some(path) => format!("opened {}", path.display()),
                None => "opened openxr_loader from the platform search".to_owned(),
            },
        );
        let runtime = Runtime::create(&entry, application_name)?;
        progress(
            Stage::Instance,
            format!("runtime \"{}\" {}", runtime.name, runtime.version),
        );
        let headset = runtime.headset()?;
        let (width, height) = headset.eye_extent();
        progress(
            Stage::System,
            format!(
                "headset \"{}\", {width}x{height} per eye recommended, blend {:?}",
                headset.name, headset.blend_mode
            ),
        );
        let shared = SharedDevice::create(&runtime, &headset, request)?;
        for (stage, line) in device_report(&shared, "through OpenXR") {
            progress(stage, line);
        }
        let session = Session::create(&runtime, &headset, &shared)?;
        progress(
            Stage::Session,
            "session created on the shared device".into(),
        );
        Ok(Self {
            swapchain: None,
            session: Some(session),
            shared: Some(shared),
            headset,
            runtime,
            state: LoopState::Waiting,
            running: Arc::new(AtomicBool::new(false)),
            focused: false,
            reference_changed: false,
            shown: Shown::default(),
            exit_requested_at: None,
            view_flags: None,
        })
    }

    /// **The controllers on this session** (V6b): the action set created on
    /// the instance, every binding table suggested (each one's fate in the
    /// list) and the set attached to the session. Call once, before the
    /// first frame. The reader reads only while the session runs, and
    /// disconnected unless it is focused.
    ///
    /// The reader holds the session: drop it before the loop, or the
    /// session outlives the device it was made on.
    pub fn attach_controllers(
        &self,
    ) -> Result<(Vec<Suggestion>, SessionReader<xr::Vulkan>), XrError> {
        let actions = ControllerActions::create(&self.runtime)?;
        let suggestions = actions.suggestions().to_vec();
        let reader = actions
            .attach(&self.session().session)?
            .gated(Arc::clone(&self.running));
        Ok((suggestions, reader))
    }

    /// The session's state.
    #[must_use]
    pub fn state(&self) -> LoopState {
        self.state
    }

    /// The swapchain's size, format and image count, once made.
    #[must_use]
    pub fn swapchain_info(&self) -> Option<(u32, u32, wgpu::TextureFormat, usize)> {
        self.swapchain
            .as_ref()
            .map(|s| (s.width, s.height, s.format, s.image_count()))
    }

    /// The runtime and its headset.
    #[must_use]
    pub fn runtime(&self) -> (&Runtime, &Headset) {
        (&self.runtime, &self.headset)
    }

    fn session(&self) -> &Session {
        self.session.as_ref().expect("the session lives until drop")
    }

    fn session_mut(&mut self) -> &mut Session {
        self.session.as_mut().expect("the session lives until drop")
    }

    fn shared(&self) -> &SharedDevice {
        self.shared.as_ref().expect("the device lives until drop")
    }

    fn call(&mut self, call: SessionCall) -> Result<(), XrError> {
        let session = &self.session().session;
        match call {
            SessionCall::Begin => session
                .begin(VIEW_TYPE)
                .map(|_| ())
                .map_err(|r| XrError::xr(Stage::Session, "xrBeginSession", r)),
            SessionCall::End => session
                .end()
                .map(|_| ())
                .map_err(|r| XrError::xr(Stage::Session, "xrEndSession", r)),
        }
    }
}

impl Pacer for OpenXrLoop {
    fn describe(&self) -> String {
        let (w, h) = self.headset.eye_extent();
        format!(
            "OpenXR runtime \"{}\" {}, headset \"{}\", {w}x{h} per eye",
            self.runtime.name, self.runtime.version, self.headset.name
        )
    }

    fn device(&self) -> &SharedDevice {
        self.shared()
    }

    /// The swapchain's format once [`Pacer::begin`] has made it (at the
    /// first frame the runtime wants drawn); before that, the sRGB RGBA the
    /// swapchain's rule prefers.
    fn eye_format(&self) -> wgpu::TextureFormat {
        self.swapchain
            .as_ref()
            .map_or(wgpu::TextureFormat::Rgba8UnormSrgb, |s| s.format)
    }

    fn eye_extent(&self) -> (u32, u32) {
        self.headset.eye_extent()
    }

    fn pump(&mut self) -> Result<Pump, XrError> {
        let mut events = xr::EventDataBuffer::new();
        loop {
            let event = self
                .runtime
                .instance
                .poll_event(&mut events)
                .map_err(|r| XrError::xr(Stage::Frame, "xrPollEvent", r))?;
            let Some(event) = event else { break };
            let event = match event {
                xr::Event::SessionStateChanged(change) => {
                    self.focused = change.state() == xr::SessionState::FOCUSED;
                    self.shown.enter(change.state());
                    SessionEvent::from_state(change.state())
                }
                xr::Event::InstanceLossPending(_) => SessionEvent::InstanceLost,
                // **The player recentred in the runtime's own menu** (V4):
                // the seated space moved, so the host's head recentres.
                xr::Event::ReferenceSpaceChangePending(change) => {
                    self.reference_changed |= moves_the_seat(change.reference_space_type());
                    SessionEvent::Other
                }
                _ => SessionEvent::Other,
            };
            let (state, call) = next_state(self.state, event);
            if let Some(call) = call {
                self.call(call)?;
            }
            self.state = state;
        }
        if self.state == LoopState::Stopped
            && self
                .exit_requested_at
                .is_some_and(|at| at.elapsed() > EXIT_GRACE)
        {
            self.state = LoopState::Exited;
        }
        self.running
            .store(self.state == LoopState::Running, Ordering::Relaxed);
        self.focused &= self.state == LoopState::Running;
        Ok(match self.state {
            LoopState::Running => Pump::Running,
            LoopState::Exited => Pump::Exited,
            LoopState::Waiting | LoopState::Stopped => Pump::Idle,
        })
    }

    fn begin(&mut self) -> Result<BegunFrame, XrError> {
        let started = Instant::now();
        let session = self.session_mut();
        let state = session
            .frame_waiter
            .wait()
            .map_err(|r| XrError::xr(Stage::Frame, "xrWaitFrame", r))?;
        let waited = started.elapsed();
        session
            .frame_stream
            .begin()
            .map_err(|r| XrError::xr(Stage::Frame, "xrBeginFrame", r))?;
        // The swapchain at the first frame the runtime wants drawn, so a
        // host learns the eyes' real format before it draws.
        if state.should_render && self.swapchain.is_none() {
            let created =
                EyeSwapchain::create(&self.session().session, &self.headset, self.shared())?;
            self.swapchain = Some(created);
        }
        Ok(BegunFrame {
            timing: FrameTiming {
                display_time_nanos: state.predicted_display_time.as_nanos(),
                period_nanos: state.predicted_display_period.as_nanos(),
                should_render: state.should_render,
            },
            waited,
        })
    }

    fn locate(&mut self, frame: &BegunFrame) -> Result<[EyeView; EYES], XrError> {
        let session = self.session();
        let (flags, views) = session
            .session
            .locate_views(
                VIEW_TYPE,
                xr::Time::from_nanos(frame.timing.display_time_nanos),
                &session.space,
            )
            .map_err(|r| XrError::xr(Stage::Frame, "xrLocateViews", r))?;
        self.view_flags = Some(flags.into_raw());
        if views.len() < EYES {
            return Err(XrError::new(
                Stage::Frame,
                format!("xrLocateViews gave {} views", views.len()),
            ));
        }
        Ok([EyeView::from_xr(&views[0]), EyeView::from_xr(&views[1])])
    }

    fn end(
        &mut self,
        frame: BegunFrame,
        views: Option<&[EyeView; EYES]>,
        draw: &mut DrawEyes<'_>,
    ) -> Result<(), XrError> {
        let time = xr::Time::from_nanos(frame.timing.display_time_nanos);
        let blend = self.headset.blend_mode;
        let Some(views) = views.filter(|_| frame.timing.should_render) else {
            return self
                .session_mut()
                .frame_stream
                .end(time, blend, &[])
                .map_err(|r| XrError::xr(Stage::Frame, "xrEndFrame", r));
        };
        if self.swapchain.is_none() {
            let created =
                EyeSwapchain::create(&self.session().session, &self.headset, self.shared())?;
            self.swapchain = Some(created);
        }
        // Split the borrows: the swapchain draws on the device; the session
        // ends the frame with the swapchain's sub-images.
        let Self {
            swapchain,
            session,
            shared,
            ..
        } = self;
        let (Some(eyes), Some(session), Some(shared)) =
            (swapchain.as_mut(), session.as_mut(), shared.as_ref())
        else {
            unreachable!("made above, and kept until drop")
        };
        eyes.draw(shared, |encoder, images| draw(encoder, images, views))?;
        let projection_views: Vec<_> = (0..EYES)
            .map(|eye| {
                xr::CompositionLayerProjectionView::new()
                    .pose(views[eye].to_xr_pose())
                    .fov(views[eye].to_xr_fov())
                    .sub_image(eyes.sub_image(eye))
            })
            .collect();
        session
            .frame_stream
            .end(
                time,
                blend,
                &[&xr::CompositionLayerProjection::new()
                    .space(&session.space)
                    .views(&projection_views)],
            )
            .map_err(|r| XrError::xr(Stage::Frame, "xrEndFrame", r))
    }

    fn focused(&self) -> bool {
        self.focused
    }

    fn take_reference_change(&mut self) -> bool {
        std::mem::take(&mut self.reference_changed)
    }

    fn take_shown_again(&mut self) -> bool {
        self.shown.take_again()
    }

    fn view_flags(&self) -> Option<u64> {
        self.view_flags
    }

    fn request_exit(&mut self) -> Result<(), XrError> {
        if self.exit_requested_at.is_some() {
            return Ok(());
        }
        self.exit_requested_at = Some(Instant::now());
        match self.state {
            LoopState::Running => self
                .session()
                .session
                .request_exit()
                .map_err(|r| XrError::xr(Stage::Frame, "xrRequestExitSession", r)),
            // Not running: nothing for the runtime to stop.
            LoopState::Waiting | LoopState::Stopped => {
                self.state = LoopState::Exited;
                Ok(())
            }
            LoopState::Exited => Ok(()),
        }
    }
}

impl Drop for OpenXrLoop {
    fn drop(&mut self) {
        // A reader kept past the loop reads nothing more.
        self.running.store(false, Ordering::Relaxed);
        if let (Some(eyes), Some(shared)) = (self.swapchain.take(), self.shared.as_ref()) {
            eyes.destroy(shared);
        }
        drop(self.session.take());
        drop(self.shared.take());
    }
}

/// **The stand-in pacer**: no runtime, no headset. A timer at `rate_hz`
/// stands in for `xrWaitFrame`, a scripted head for the tracking (a slow
/// look left and right, and up and down), and a two-layer image on a plain
/// Vulkan device (V1's stand-in device) for the swapchain. It runs a host's
/// whole VR frame path on a desktop machine; what it cannot prove is the
/// runtime's half.
pub struct StandIn {
    eyes: wgpu::Texture,
    eye_views: [wgpu::TextureView; EYES],
    shared: SharedDevice,
    format: wgpu::TextureFormat,
    extent: (u32, u32),
    period: Duration,
    epoch: Instant,
    next: Option<Instant>,
    exit_requested: bool,
    /// What its head does (V4): V2's swing unless told otherwise.
    script: HeadScript,
    /// A runtime's recentre, announced and not yet taken (V4's tests).
    reference_changed: bool,
    /// The headset put back on, announced and not yet taken.
    shown_again: bool,
    /// What it says of its views, as a runtime does ([`Pacer::view_flags`]).
    flags: Option<u64>,
}

/// **One pose of the stand-in's head** (V4): turned `yaw_degrees` to the
/// left, then pitched `pitch_degrees` up, then rolled `roll_degrees` to the
/// right (the head tipped toward the right shoulder), standing at
/// `position` in the seated space (metres; `+X` right, `+Y` up, `-Z`
/// ahead, as OpenXR's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeadPose {
    pub yaw_degrees: f32,
    pub pitch_degrees: f32,
    pub roll_degrees: f32,
    pub position: [f32; 3],
}

/// **The stand-in head's script** (V4), `MERCS_VR_HEAD` in the client.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum HeadScript {
    /// V2's slow look left and right and up and down
    /// ([`StandIn::head_with_aspect`]).
    #[default]
    Swing,
    /// One pose, held.
    Pose(HeadPose),
    /// **A tour of the cockpit** ([`TOUR`]), each pose held
    /// [`TOUR_HOLD_SECONDS`], round again.
    Tour,
    /// **A slow sway** (N07): the head moved [`SWAY_METRES`] each way along
    /// its `x` and turned [`SWAY_DEGREES`] each way, once every
    /// [`SWAY_SECONDS`]: motion from nothing to about half a millimetre a
    /// frame at 90 Hz, for tracing whether small motion survives the path.
    Sway,
    /// **A slow nod to the dash and back** (N15): the head pitched from
    /// level down to [`NOD_DEGREES`] and up again once every
    /// [`NOD_SECONDS`], for the status HUD's glance hide.
    Nod,
    /// **A slow roam about the cockpit** (N20): turned up to
    /// [`ROAM_YAW_DEGREES`] each way, pitched down to [`ROAM_PITCH_DEGREES`]
    /// and back, and rolled up to [`ROAM_ROLL_DEGREES`] each way, all at
    /// once and smoothly, once every [`ROAM_SECONDS`]: the status HUD's
    /// layouts in motion.
    Roam,
    /// **A sideways glance down** (B5): level and ahead while the session
    /// takes its reference, turned to the given yaw (degrees, left
    /// positive as [`HeadPose`] turns), held, then nodding down to
    /// [`NOD_DEGREES`] and back as [`HeadScript::Nod`] does, at that yaw,
    /// again and again ([`glance_at`]): the dash-glance hide in the
    /// direction the head looks.
    Glance(f32),
    /// **A grid of looks** (B8): level and ahead while the session takes
    /// its reference, then each of [`GRID`]'s yaws and pitches in turn,
    /// eased over [`GRID_MOVE_SECONDS`] and held [`GRID_HOLD_SECONDS`]
    /// ([`grid_at`]), round again: the cockpit-fixed HUD against the
    /// horizon's, turned and pitched.
    Grid,
}

/// **The grid's looks** (B8), degrees, yaw left positive as [`HeadPose`]
/// turns it, then pitch up: ahead, 30 and 60 degrees right and left, each
/// level, 20 down and 20 up.
pub const GRID: [(f32, f32); 15] = [
    (0.0, 0.0),
    (0.0, -20.0),
    (0.0, 20.0),
    (-30.0, 0.0),
    (-30.0, -20.0),
    (-30.0, 20.0),
    (30.0, 0.0),
    (30.0, -20.0),
    (30.0, 20.0),
    (-60.0, 0.0),
    (-60.0, -20.0),
    (-60.0, 20.0),
    (60.0, 0.0),
    (60.0, -20.0),
    (60.0, 20.0),
];
/// The grid's move from one look to the next, seconds.
pub const GRID_MOVE_SECONDS: f64 = 1.0;
/// The grid's hold at each look, seconds.
pub const GRID_HOLD_SECONDS: f64 = 3.0;

/// **The grid's pose `seconds` in** ([`HeadScript::Grid`]): level and ahead
/// for [`GLANCE_LEVEL_SECONDS`], then each look of [`GRID`] in turn, eased
/// from the last over [`GRID_MOVE_SECONDS`] and held for
/// [`GRID_HOLD_SECONDS`]; with the look's index while it is held.
#[must_use]
pub fn grid_at(seconds: f64) -> (HeadPose, Option<usize>) {
    let step = GRID_MOVE_SECONDS + GRID_HOLD_SECONDS;
    let since = (seconds - GLANCE_LEVEL_SECONDS).max(0.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (since / step) as usize;
    let into = since - step * n as f64;
    let at = n % GRID.len();
    let from = if n == 0 {
        (0.0, 0.0)
    } else {
        GRID[(n - 1) % GRID.len()]
    };
    let to = GRID[at];
    let k = (into / GRID_MOVE_SECONDS).clamp(0.0, 1.0);
    let eased = 0.5 - 0.5 * (k * std::f64::consts::PI).cos();
    #[allow(clippy::cast_possible_truncation)]
    let blend = |a: f32, b: f32| (f64::from(a) + (f64::from(b) - f64::from(a)) * eased) as f32;
    (
        HeadPose {
            yaw_degrees: blend(from.0, to.0),
            pitch_degrees: blend(from.1, to.1),
            roll_degrees: 0.0,
            position: [0.0; 3],
        },
        (seconds >= GLANCE_LEVEL_SECONDS && into >= GRID_MOVE_SECONDS).then_some(at),
    )
}

/// The glance's level hold before it turns, seconds: the session's
/// reference is taken from a level head ahead. The stand-in's clock runs
/// from the session's start, and a flight's first located frame can come
/// a second into it (half a second turned 5 degrees of 45 first).
pub const GLANCE_LEVEL_SECONDS: f64 = 2.0;
/// The glance's turn to its yaw, seconds.
pub const GLANCE_TURN_SECONDS: f64 = 1.0;
/// The glance's hold at its yaw before the nods, seconds.
pub const GLANCE_HOLD_SECONDS: f64 = 2.0;

/// **The glance's pose `seconds` in** ([`HeadScript::Glance`]): level and
/// ahead for [`GLANCE_LEVEL_SECONDS`], turned to `yaw` over
/// [`GLANCE_TURN_SECONDS`] (eased), held level there for
/// [`GLANCE_HOLD_SECONDS`], then [`nod_at`]'s nods at that yaw.
#[must_use]
pub fn glance_at(yaw: f32, seconds: f64) -> HeadPose {
    let turned = ((seconds - GLANCE_LEVEL_SECONDS) / GLANCE_TURN_SECONDS).clamp(0.0, 1.0);
    let eased = 0.5 - 0.5 * (turned * std::f64::consts::PI).cos();
    let nodding = seconds - GLANCE_LEVEL_SECONDS - GLANCE_TURN_SECONDS - GLANCE_HOLD_SECONDS;
    #[allow(clippy::cast_possible_truncation)]
    HeadPose {
        yaw_degrees: (f64::from(yaw) * eased) as f32,
        pitch_degrees: if nodding > 0.0 {
            nod_at(nodding).pitch_degrees
        } else {
            0.0
        },
        roll_degrees: 0.0,
        position: [0.0; 3],
    }
}

/// The roam's turn each way, degrees.
pub const ROAM_YAW_DEGREES: f32 = 45.0;
/// The roam's reach below level, degrees.
pub const ROAM_PITCH_DEGREES: f32 = 30.0;
/// The roam's roll each way, degrees.
pub const ROAM_ROLL_DEGREES: f32 = 20.0;
/// One roam, seconds.
pub const ROAM_SECONDS: f64 = 12.0;

/// **The roam's pose `seconds` in** ([`HeadScript::Roam`]): the turn once
/// round each roam, the pitch down and back twice and the roll each way
/// twice, the roll at its most half way down; level and ahead at the
/// start.
#[must_use]
pub fn roam_at(seconds: f64) -> HeadPose {
    let phase = seconds / ROAM_SECONDS * std::f64::consts::TAU;
    #[allow(clippy::cast_possible_truncation)]
    HeadPose {
        yaw_degrees: (f64::from(ROAM_YAW_DEGREES) * phase.sin()) as f32,
        pitch_degrees: (-f64::from(ROAM_PITCH_DEGREES) * (0.5 - 0.5 * (2.0 * phase).cos())) as f32,
        roll_degrees: (f64::from(ROAM_ROLL_DEGREES) * (2.0 * phase).sin()) as f32,
        position: [0.0; 3],
    }
}

/// The nod's reach below level, degrees: past V4's look down at the dash.
pub const NOD_DEGREES: f32 = 35.0;
/// One nod, seconds.
pub const NOD_SECONDS: f64 = 6.0;

/// **The nod's pose `seconds` in** ([`HeadScript::Nod`]): level at the
/// start of each nod, [`NOD_DEGREES`] down half way, eased both ways.
#[must_use]
pub fn nod_at(seconds: f64) -> HeadPose {
    let phase = 0.5 - 0.5 * (seconds / NOD_SECONDS * std::f64::consts::TAU).cos();
    #[allow(clippy::cast_possible_truncation)]
    HeadPose {
        yaw_degrees: 0.0,
        pitch_degrees: (-f64::from(NOD_DEGREES) * phase) as f32,
        roll_degrees: 0.0,
        position: [0.0; 3],
    }
}

/// The sway's reach each way along the head's `x`, metres.
pub const SWAY_METRES: f32 = 0.05;
/// The sway's turn each way, degrees.
pub const SWAY_DEGREES: f32 = 3.0;
/// One sway, seconds.
pub const SWAY_SECONDS: f64 = 8.0;

/// **The sway's pose `seconds` in** ([`HeadScript::Sway`]): computed in
/// `f64` from the clock, so the pose itself keeps every nanosecond's motion.
#[must_use]
pub fn sway_at(seconds: f64) -> HeadPose {
    let phase = (seconds / SWAY_SECONDS * std::f64::consts::TAU).sin();
    #[allow(clippy::cast_possible_truncation)]
    HeadPose {
        yaw_degrees: (f64::from(SWAY_DEGREES) * phase) as f32,
        pitch_degrees: 0.0,
        roll_degrees: 0.0,
        position: [(f64::from(SWAY_METRES) * phase) as f32, 0.0, 0.0],
    }
}

/// **The tour's poses**: ahead, turned 45 and 90 degrees left, pitched down
/// to the dash, leaned 15 cm forward and 5 cm down, rolled 20 degrees, and
/// turned 90 degrees right leaning 10 cm left: each of V4's checks, and a
/// look over each shoulder.
pub const TOUR: [HeadPose; 7] = [
    HeadPose {
        yaw_degrees: 0.0,
        pitch_degrees: 0.0,
        roll_degrees: 0.0,
        position: [0.0; 3],
    },
    HeadPose {
        yaw_degrees: 45.0,
        pitch_degrees: 0.0,
        roll_degrees: 0.0,
        position: [0.0; 3],
    },
    HeadPose {
        yaw_degrees: 90.0,
        pitch_degrees: 0.0,
        roll_degrees: 0.0,
        position: [0.0; 3],
    },
    HeadPose {
        yaw_degrees: 0.0,
        pitch_degrees: -35.0,
        roll_degrees: 0.0,
        position: [0.0; 3],
    },
    HeadPose {
        yaw_degrees: 0.0,
        pitch_degrees: 0.0,
        roll_degrees: 0.0,
        position: [0.0, -0.05, -0.15],
    },
    HeadPose {
        yaw_degrees: 0.0,
        pitch_degrees: 0.0,
        roll_degrees: 20.0,
        position: [0.0; 3],
    },
    HeadPose {
        yaw_degrees: -90.0,
        pitch_degrees: 0.0,
        roll_degrees: 0.0,
        position: [-0.10, 0.0, 0.0],
    },
];

/// How long the tour holds each pose, seconds.
pub const TOUR_HOLD_SECONDS: f64 = 2.0;

impl HeadScript {
    /// `swing`, `still`, `tour`, `sway`, `nod`, `roam`, `grid`, `glance:<yaw>`, or
    /// `pose:<yaw>,<pitch>,<roll>[,<x>,<y>,<z>]` (degrees, then metres);
    /// `None` for anything else.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        match value.as_str() {
            "swing" => return Some(Self::Swing),
            "still" => return Some(Self::Pose(HeadPose::default())),
            "tour" => return Some(Self::Tour),
            "sway" => return Some(Self::Sway),
            "nod" => return Some(Self::Nod),
            "roam" => return Some(Self::Roam),
            "grid" => return Some(Self::Grid),
            _ => {}
        }
        if let Some(yaw) = value.strip_prefix("glance:") {
            return yaw
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|y| y.is_finite() && y.abs() <= 180.0)
                .map(Self::Glance);
        }
        let numbers: Vec<f32> = value
            .strip_prefix("pose:")?
            .split(',')
            .map(|n| n.trim().parse::<f32>().ok().filter(|n| n.is_finite()))
            .collect::<Option<_>>()?;
        match numbers[..] {
            [yaw, pitch, roll] => Some(Self::Pose(HeadPose {
                yaw_degrees: yaw,
                pitch_degrees: pitch,
                roll_degrees: roll,
                position: [0.0; 3],
            })),
            [yaw, pitch, roll, x, y, z] => Some(Self::Pose(HeadPose {
                yaw_degrees: yaw,
                pitch_degrees: pitch,
                roll_degrees: roll,
                position: [x, y, z],
            })),
            _ => None,
        }
    }

    /// The two eyes `seconds` into the script, for eyes `aspect` across.
    #[must_use]
    pub fn eyes_at(self, seconds: f64, aspect: f32) -> [EyeView; EYES] {
        match self {
            Self::Swing => StandIn::head_with_aspect(seconds, aspect),
            Self::Pose(pose) => StandIn::eyes_at(pose, aspect),
            Self::Tour => {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    clippy::cast_precision_loss
                )]
                let step = (seconds.max(0.0) / TOUR_HOLD_SECONDS) as usize % TOUR.len();
                StandIn::eyes_at(TOUR[step], aspect)
            }
            Self::Sway => StandIn::eyes_at(sway_at(seconds), aspect),
            Self::Nod => StandIn::eyes_at(nod_at(seconds), aspect),
            Self::Roam => StandIn::eyes_at(roam_at(seconds), aspect),
            Self::Glance(yaw) => StandIn::eyes_at(glance_at(yaw, seconds), aspect),
            Self::Grid => StandIn::eyes_at(grid_at(seconds).0, aspect),
        }
    }
}

/// Both eyes' images read back ([`StandIn::read_eyes`]): each eye's width
/// and height, then each eye's RGBA8 texels, sRGB-encoded, rows top first.
pub type EyesRead = ((u32, u32), [Vec<u8>; EYES]);

/// The stand-in's eye image by default: square, this many texels a side.
pub const STAND_IN_SIDE: u32 = 512;

/// The stand-in head's field of view, each way, degrees: about an Index's.
pub const STAND_IN_HALF_FOV_DEGREES: f32 = 50.0;

/// The stand-in head: yaw swings this far each way, pitch half as far.
pub const STAND_IN_SWING_DEGREES: f32 = 20.0;

/// One swing of the stand-in head, seconds.
pub const STAND_IN_SWING_SECONDS: f32 = 4.0;

impl StandIn {
    /// A stand-in at `rate_hz` frames a second, on a plain Vulkan device,
    /// its eyes [`STAND_IN_SIDE`] square.
    pub fn create(rate_hz: f64, request: &DeviceRequest<'_>) -> Result<Self, XrError> {
        Self::create_sized(rate_hz, (STAND_IN_SIDE, STAND_IN_SIDE), request)
    }

    /// The same with each eye `extent` (width, height) texels: a headset's
    /// size, for a host's frame cost at it.
    pub fn create_sized(
        rate_hz: f64,
        extent: (u32, u32),
        request: &DeviceRequest<'_>,
    ) -> Result<Self, XrError> {
        if !(rate_hz.is_finite() && rate_hz > 0.0) {
            return Err(XrError::new(
                Stage::Frame,
                format!("stand-in rate {rate_hz} is not a positive number"),
            ));
        }
        if extent.0 == 0 || extent.1 == 0 {
            return Err(XrError::new(
                Stage::Frame,
                format!("stand-in eye size {}x{} is empty", extent.0, extent.1),
            ));
        }
        let shared = SharedDevice::create_direct(request)?;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        // As a runtime's swapchain images are: drawn into, or copied into
        // (V3's host copies its frame's rectangles), and read back here.
        let eyes = shared.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("xr stand-in eyes"),
            size: wgpu::Extent3d {
                width: extent.0,
                height: extent.1,
                depth_or_array_layers: EYES as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let eye_views = [0_u32, 1].map(|layer| {
            eyes.create_view(&wgpu::TextureViewDescriptor {
                label: Some("xr stand-in eye"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..wgpu::TextureViewDescriptor::default()
            })
        });
        Ok(Self {
            eyes,
            eye_views,
            shared,
            format,
            extent,
            period: Duration::from_secs_f64(1.0 / rate_hz),
            epoch: Instant::now(),
            next: None,
            exit_requested: false,
            script: HeadScript::Swing,
            reference_changed: false,
            shown_again: false,
            flags: None,
        })
    }

    /// **What its head does** from now (V4).
    pub fn set_script(&mut self, script: HeadScript) {
        self.script = script;
    }

    /// **A runtime's recentre, stood in for** (V4): the next
    /// [`Pacer::take_reference_change`] says the seated space moved.
    pub fn announce_reference_change(&mut self) {
        self.reference_changed = true;
    }

    /// **The headset put back on, stood in for**: the next
    /// [`Pacer::take_shown_again`] says the session was hidden and is shown.
    pub fn announce_shown_again(&mut self) {
        self.shown_again = true;
    }

    /// **A runtime's view flags, stood in for**: what
    /// [`Pacer::view_flags`] says from now.
    pub fn set_view_flags(&mut self, flags: Option<u64>) {
        self.flags = flags;
    }

    /// **The two eyes of a head at `pose`**, for eyes `aspect` across: the
    /// field as [`Self::head_with_aspect`]'s, the eyes 64 mm apart along the
    /// head's own `x`, about its place.
    #[must_use]
    pub fn eyes_at(pose: HeadPose, aspect: f32) -> [EyeView; EYES] {
        let orientation = product(
            quaternion_yaw_pitch(
                pose.yaw_degrees.to_radians(),
                pose.pitch_degrees.to_radians(),
            ),
            quaternion_roll(pose.roll_degrees.to_radians()),
        );
        let half = STAND_IN_HALF_FOV_DEGREES.to_radians();
        let across = (half.tan() * aspect).atan();
        let fov = Fov {
            left: -across,
            right: across,
            up: half,
            down: -half,
        };
        [-0.032_f32, 0.032].map(|x| {
            let apart = rotate(orientation, [x, 0.0, 0.0]);
            EyeView {
                orientation,
                position: std::array::from_fn(|i| pose.position[i] + apart[i]),
                fov,
            }
        })
    }

    /// The stand-in head's two eyes at `seconds` on its clock, for square
    /// eyes.
    #[must_use]
    pub fn head_at(seconds: f64) -> [EyeView; EYES] {
        Self::head_with_aspect(seconds, 1.0)
    }

    /// The same for eyes `aspect` (width over height) across: the vertical
    /// field [`STAND_IN_HALF_FOV_DEGREES`] each way, the horizontal one
    /// widened or narrowed with the image, so its texels are square.
    #[must_use]
    pub fn head_with_aspect(seconds: f64, aspect: f32) -> [EyeView; EYES] {
        #[allow(clippy::cast_possible_truncation)]
        let phase = (seconds / f64::from(STAND_IN_SWING_SECONDS) * std::f64::consts::TAU) as f32;
        let yaw = (STAND_IN_SWING_DEGREES * phase.sin()).to_radians();
        let pitch = (0.5 * STAND_IN_SWING_DEGREES * (0.5 * phase).sin()).to_radians();
        let orientation = quaternion_yaw_pitch(yaw, pitch);
        let half = STAND_IN_HALF_FOV_DEGREES.to_radians();
        let across = (half.tan() * aspect).atan();
        let fov = Fov {
            left: -across,
            right: across,
            up: half,
            down: -half,
        };
        // 64 mm between the eyes, along the head's own x axis.
        [-0.032_f32, 0.032].map(|x| EyeView {
            orientation,
            position: rotate(orientation, [x, 0.0, 0.0]),
            fov,
        })
    }

    /// Read both eyes' images back: each eye's width and height, then each
    /// eye's RGBA8 texels, sRGB-encoded, rows top first.
    pub fn read_eyes(&self) -> Result<EyesRead, XrError> {
        let (width, height) = self.extent;
        // Rows padded to the copy's alignment, and packed again below.
        let row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let layer = u64::from(row) * u64::from(height);
        let buffer = self.shared.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("xr stand-in readback"),
            size: layer * EYES as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            self.shared
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("xr stand-in readback"),
                });
        encoder.copy_texture_to_buffer(
            self.eyes.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: EYES as u32,
            },
        );
        self.shared.queue.submit([encoder.finish()]);
        crate::gpu_wait::map_read(
            &self.shared.device,
            buffer.slice(..),
            "reading the stand-in's eyes back",
        )
        .map_err(|e| XrError::new(Stage::Frame, e))?;
        let eyes = {
            let bytes = buffer.slice(..).get_mapped_range();
            let (size, row, packed) = (layer as usize, row as usize, width as usize * 4);
            [0, 1].map(|eye| {
                bytes[eye * size..(eye + 1) * size]
                    .chunks_exact(row)
                    .flat_map(|r| &r[..packed])
                    .copied()
                    .collect()
            })
        };
        buffer.unmap();
        Ok(((width, height), eyes))
    }

    fn clock_nanos(&self, at: Instant) -> i64 {
        i64::try_from(at.duration_since(self.epoch).as_nanos()).unwrap_or(i64::MAX)
    }
}

/// A unit quaternion turning `yaw` about `+Y` (left), then `pitch` about the
/// turned `+X` (up), radians.
#[must_use]
pub fn quaternion_yaw_pitch(yaw: f32, pitch: f32) -> [f32; 4] {
    let (sy, cy) = (0.5 * yaw).sin_cos();
    let (sp, cp) = (0.5 * pitch).sin_cos();
    // q_yaw * q_pitch, with q_yaw = (0, sy, 0, cy) and q_pitch = (sp, 0, 0, cp).
    [cy * sp, sy * cp, -sy * sp, cy * cp]
}

/// A unit quaternion rolling `roll` radians to the right: about the view's
/// forward, `-Z`, so the head's up leans toward `+X`.
#[must_use]
pub fn quaternion_roll(roll: f32) -> [f32; 4] {
    let (s, c) = (-0.5 * roll).sin_cos();
    [0.0, 0.0, s, c]
}

/// `a` then `b` applied after it in `a`'s frame: the Hamilton product `a * b`.
#[must_use]
pub fn product(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

impl Pacer for StandIn {
    fn describe(&self) -> String {
        format!(
            "stand-in pacer at {:.1} Hz, {}x{} per eye, no runtime (plain Vulkan, scripted head)",
            1.0 / self.period.as_secs_f64(),
            self.extent.0,
            self.extent.1
        )
    }

    fn device(&self) -> &SharedDevice {
        &self.shared
    }

    fn eye_format(&self) -> wgpu::TextureFormat {
        self.format
    }

    fn eye_extent(&self) -> (u32, u32) {
        self.extent
    }

    fn pump(&mut self) -> Result<Pump, XrError> {
        Ok(if self.exit_requested {
            Pump::Exited
        } else {
            Pump::Running
        })
    }

    /// Sleeps to the next frame boundary, as `xrWaitFrame` blocks; a host
    /// that fell more than a frame behind is resynchronised to now rather
    /// than paying the frames back.
    fn begin(&mut self) -> Result<BegunFrame, XrError> {
        let started = Instant::now();
        let due = match self.next {
            Some(due) if due + self.period > started => due,
            _ => started,
        };
        if due > started {
            std::thread::sleep(due - started);
        }
        self.next = Some(due + self.period);
        let period_nanos = i64::try_from(self.period.as_nanos()).unwrap_or(i64::MAX);
        Ok(BegunFrame {
            timing: FrameTiming {
                // Shown one period after the wait returns, as a runtime
                // predicts for a frame begun now.
                display_time_nanos: self.clock_nanos(due).saturating_add(period_nanos),
                period_nanos,
                should_render: true,
            },
            waited: started.elapsed(),
        })
    }

    fn locate(&mut self, frame: &BegunFrame) -> Result<[EyeView; EYES], XrError> {
        #[allow(clippy::cast_precision_loss)]
        let seconds = frame.timing.display_time_nanos as f64 * 1e-9;
        #[allow(clippy::cast_precision_loss)]
        let aspect = self.extent.0 as f32 / self.extent.1 as f32;
        Ok(self.script.eyes_at(seconds, aspect))
    }

    fn end(
        &mut self,
        frame: BegunFrame,
        views: Option<&[EyeView; EYES]>,
        draw: &mut DrawEyes<'_>,
    ) -> Result<(), XrError> {
        let Some(views) = views.filter(|_| frame.timing.should_render) else {
            return Ok(());
        };
        let mut encoder =
            self.shared
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("xr stand-in eyes"),
                });
        draw(
            &mut encoder,
            &EyeImages {
                texture: &self.eyes,
                views: &self.eye_views,
            },
            views,
        );
        self.shared.queue.submit([encoder.finish()]);
        // Reclaim finished work without waiting, as a compositor would not
        // make the host wait either.
        let _ = self.shared.device.poll(wgpu::PollType::Poll);
        Ok(())
    }

    fn request_exit(&mut self) -> Result<(), XrError> {
        self.exit_requested = true;
        Ok(())
    }

    fn as_stand_in(&self) -> Option<&StandIn> {
        Some(self)
    }

    fn as_stand_in_mut(&mut self) -> Option<&mut StandIn> {
        Some(self)
    }

    fn take_reference_change(&mut self) -> bool {
        std::mem::take(&mut self.reference_changed)
    }

    fn take_shown_again(&mut self) -> bool {
        std::mem::take(&mut self.shown_again)
    }

    fn view_flags(&self) -> Option<u64> {
        self.flags
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The headset taken off and put back on** is a session hidden and
    /// shown again: not its first showing, and not the runtime's own menu,
    /// which takes the focus alone.
    #[test]
    fn a_headset_put_back_on_is_told_once() {
        use xr::SessionState as S;
        let mut shown = Shown::default();
        for state in [S::IDLE, S::READY, S::SYNCHRONIZED, S::VISIBLE, S::FOCUSED] {
            shown.enter(state);
        }
        assert!(!shown.take_again(), "the first showing");
        shown.enter(S::VISIBLE);
        shown.enter(S::FOCUSED);
        assert!(!shown.take_again(), "the runtime's menu");
        for state in [S::VISIBLE, S::SYNCHRONIZED] {
            shown.enter(state);
        }
        assert!(!shown.take_again(), "still off");
        shown.enter(S::VISIBLE);
        shown.enter(S::FOCUSED);
        assert!(shown.take_again());
        assert!(!shown.take_again(), "taken once");
    }

    #[test]
    fn ready_begins_and_stopping_ends() {
        use LoopState as S;
        use SessionEvent as E;
        assert_eq!(
            next_state(S::Waiting, E::Ready),
            (S::Running, Some(SessionCall::Begin))
        );
        assert_eq!(
            next_state(S::Running, E::Stopping),
            (S::Stopped, Some(SessionCall::End))
        );
        // A runtime may make the session READY again after a stop.
        assert_eq!(
            next_state(S::Stopped, E::Ready),
            (S::Running, Some(SessionCall::Begin))
        );
        assert_eq!(next_state(S::Running, E::Other), (S::Running, None));
        // No begin twice, no end of a session that is not running.
        assert_eq!(next_state(S::Running, E::Ready), (S::Running, None));
        assert_eq!(next_state(S::Waiting, E::Stopping), (S::Waiting, None));
    }

    #[test]
    fn exiting_or_loss_leaves_from_any_state() {
        for state in [LoopState::Waiting, LoopState::Running, LoopState::Stopped] {
            for event in [
                SessionEvent::Exiting,
                SessionEvent::LossPending,
                SessionEvent::InstanceLost,
            ] {
                assert_eq!(next_state(state, event), (LoopState::Exited, None));
            }
        }
        // Once left, nothing brings it back.
        assert_eq!(
            next_state(LoopState::Exited, SessionEvent::Ready),
            (LoopState::Exited, None)
        );
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn yaw_turns_left_and_pitch_up() {
        let left = quaternion_yaw_pitch(90_f32.to_radians(), 0.0);
        // Forward (-Z) turned 90 degrees left is -X.
        assert!(close(rotate(left, [0.0, 0.0, -1.0]), [-1.0, 0.0, 0.0]));
        let up = quaternion_yaw_pitch(0.0, 90_f32.to_radians());
        assert!(close(rotate(up, [0.0, 0.0, -1.0]), [0.0, 1.0, 0.0]));
        let view = EyeView {
            orientation: quaternion_yaw_pitch(30_f32.to_radians(), -10_f32.to_radians()),
            position: [0.0; 3],
            fov: Fov {
                left: -1.0,
                right: 1.0,
                up: 1.0,
                down: -1.0,
            },
        };
        let (yaw, pitch) = view.yaw_pitch_degrees();
        assert!((yaw - 30.0).abs() < 1e-3, "{yaw}");
        assert!((pitch + 10.0).abs() < 1e-3, "{pitch}");
    }

    #[test]
    fn the_stand_in_head_swings_and_keeps_its_eyes_apart() {
        let still = StandIn::head_at(0.0);
        assert!(still[0].yaw_pitch_degrees().0.abs() < 1e-4);
        // A quarter of a swing: the full yaw to the left.
        let quarter = StandIn::head_at(f64::from(STAND_IN_SWING_SECONDS) / 4.0);
        let (yaw, _) = quarter[0].yaw_pitch_degrees();
        assert!((yaw - STAND_IN_SWING_DEGREES).abs() < 1e-3, "{yaw}");
        for eyes in [still, quarter] {
            let d: f32 = (0..3)
                .map(|i| (eyes[1].position[i] - eyes[0].position[i]).powi(2))
                .sum::<f32>()
                .sqrt();
            assert!((d - 0.064).abs() < 1e-5, "{d}");
        }
    }

    /// **The stand-in's scripted poses** (V4): a pose's eyes look where it
    /// turns and pitches, keep 64 mm apart about its place, and a roll tips
    /// their up to the right; the levers' words read; the tour visits each
    /// pose in turn; only `LOCAL`'s change moves the seat.
    #[test]
    fn the_stand_in_holds_a_scripted_pose() {
        let pose = HeadPose {
            yaw_degrees: 45.0,
            pitch_degrees: -20.0,
            roll_degrees: 0.0,
            position: [0.1, -0.05, -0.15],
        };
        let eyes = StandIn::eyes_at(pose, 1.0);
        let (yaw, pitch) = eyes[0].yaw_pitch_degrees();
        assert!((yaw - 45.0).abs() < 1e-3 && (pitch + 20.0).abs() < 1e-3);
        let middle: [f32; 3] =
            std::array::from_fn(|i| 0.5 * (eyes[0].position[i] + eyes[1].position[i]));
        assert!(close(middle, pose.position));
        let rolled = StandIn::eyes_at(
            HeadPose {
                roll_degrees: 30.0,
                ..HeadPose::default()
            },
            1.0,
        );
        let up = rotate(rolled[0].orientation, [0.0, 1.0, 0.0]);
        assert!(close(up, [0.5, 30_f32.to_radians().cos(), 0.0]), "{up:?}");
        assert!(close(
            rotate(rolled[0].orientation, [0.0, 0.0, -1.0]),
            [0.0, 0.0, -1.0]
        ));
        assert_eq!(HeadScript::parse(" Tour "), Some(HeadScript::Tour));
        assert_eq!(
            HeadScript::parse("still"),
            Some(HeadScript::Pose(HeadPose::default()))
        );
        assert_eq!(
            HeadScript::parse("pose:90,0,0"),
            Some(HeadScript::Pose(HeadPose {
                yaw_degrees: 90.0,
                ..HeadPose::default()
            }))
        );
        assert_eq!(
            HeadScript::parse("pose:0,0,0,0,0,-0.2"),
            Some(HeadScript::Pose(HeadPose {
                position: [0.0, 0.0, -0.2],
                ..HeadPose::default()
            }))
        );
        assert_eq!(HeadScript::parse("pose:1,2"), None);
        assert_eq!(HeadScript::parse("shake"), None);
        for (k, pose) in TOUR.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let at = (k as f64 + 0.5) * TOUR_HOLD_SECONDS;
            assert_eq!(
                HeadScript::Tour.eyes_at(at, 1.0),
                StandIn::eyes_at(*pose, 1.0)
            );
        }
        assert!(moves_the_seat(xr::ReferenceSpaceType::LOCAL));
        assert!(!moves_the_seat(xr::ReferenceSpaceType::STAGE));
        assert!(!moves_the_seat(xr::ReferenceSpaceType::VIEW));
    }

    /// **The sway moves a little every frame** (N07): its word reads, it
    /// starts at rest, reaches its full reach and turn a quarter in, and at
    /// 90 Hz every frame's head stands somewhere new, the smallest step
    /// under a tenth of a millimetre. And the view flags' bits are
    /// OpenXR's.
    /// **The nod reads, starts level, reaches the dash half way and comes
    /// back** (N15).
    #[test]
    fn the_nod_goes_down_to_the_dash_and_back() {
        assert_eq!(HeadScript::parse(" NOD "), Some(HeadScript::Nod));
        assert_eq!(nod_at(0.0), HeadPose::default());
        assert!((nod_at(NOD_SECONDS / 2.0).pitch_degrees + NOD_DEGREES).abs() < 1e-4);
        assert!(nod_at(NOD_SECONDS).pitch_degrees.abs() < 1e-4);
        let pose = nod_at(NOD_SECONDS / 4.0);
        assert!((pose.pitch_degrees + NOD_DEGREES / 2.0).abs() < 1e-3);
        assert_eq!(
            (pose.yaw_degrees, pose.roll_degrees, pose.position),
            (0.0, 0.0, [0.0; 3])
        );
    }

    /// **The roam reads, starts level and ahead, and reaches each of its
    /// turn, pitch and roll** (N20).
    #[test]
    fn the_roam_turns_pitches_and_rolls() {
        assert_eq!(HeadScript::parse(" Roam "), Some(HeadScript::Roam));
        assert_eq!(roam_at(0.0).yaw_degrees, 0.0);
        assert_eq!(roam_at(0.0).pitch_degrees, 0.0);
        assert_eq!(roam_at(0.0).roll_degrees.abs(), 0.0);
        let poses: Vec<HeadPose> = (0..1200).map(|k| roam_at(f64::from(k) / 100.0)).collect();
        let most = |f: fn(&HeadPose) -> f32| poses.iter().map(f).fold(f32::MIN, f32::max);
        let least = |f: fn(&HeadPose) -> f32| poses.iter().map(f).fold(f32::MAX, f32::min);
        assert!((most(|p| p.yaw_degrees) - ROAM_YAW_DEGREES).abs() < 0.1);
        assert!((least(|p| p.yaw_degrees) + ROAM_YAW_DEGREES).abs() < 0.1);
        assert!((least(|p| p.pitch_degrees) + ROAM_PITCH_DEGREES).abs() < 0.1);
        assert!(most(|p| p.pitch_degrees) <= 0.0);
        assert!((least(|p| p.roll_degrees) + ROAM_ROLL_DEGREES).abs() < 0.1);
        assert!((most(|p| p.roll_degrees) - ROAM_ROLL_DEGREES).abs() < 0.1);
        // Smooth: no step between 100 Hz samples larger than a degree.
        for pair in poses.windows(2) {
            let d = (pair[1].yaw_degrees - pair[0].yaw_degrees).abs()
                + (pair[1].pitch_degrees - pair[0].pitch_degrees).abs()
                + (pair[1].roll_degrees - pair[0].roll_degrees).abs();
            assert!(d < 1.0, "{pair:?}");
        }
    }

    /// **The glance reads, starts level and ahead, turns to its yaw and
    /// nods there** (B5).
    #[test]
    fn the_glance_turns_then_nods_at_its_yaw() {
        assert_eq!(
            HeadScript::parse(" Glance:-30 "),
            Some(HeadScript::Glance(-30.0))
        );
        assert_eq!(HeadScript::parse("glance:"), None);
        assert_eq!(HeadScript::parse("glance:200"), None);
        assert_eq!(glance_at(60.0, 0.0), HeadPose::default());
        assert_eq!(glance_at(60.0, GLANCE_LEVEL_SECONDS), HeadPose::default());
        let start = GLANCE_LEVEL_SECONDS + GLANCE_TURN_SECONDS + GLANCE_HOLD_SECONDS;
        let held = glance_at(60.0, start - 0.01);
        assert!((held.yaw_degrees - 60.0).abs() < 1e-4 && held.pitch_degrees == 0.0);
        let down = glance_at(60.0, start + NOD_SECONDS / 2.0);
        assert!((down.yaw_degrees - 60.0).abs() < 1e-4);
        assert!((down.pitch_degrees + NOD_DEGREES).abs() < 1e-3);
        let back = glance_at(60.0, start + NOD_SECONDS);
        assert!(back.pitch_degrees.abs() < 1e-3);
        // Smooth: no step between 100 Hz samples larger than a degree.
        let poses: Vec<HeadPose> = (0..1200)
            .map(|k| glance_at(60.0, f64::from(k) / 100.0))
            .collect();
        for pair in poses.windows(2) {
            let d = (pair[1].yaw_degrees - pair[0].yaw_degrees).abs()
                + (pair[1].pitch_degrees - pair[0].pitch_degrees).abs();
            assert!(d < 1.0, "{pair:?}");
        }
    }

    /// **The grid reads, starts level and ahead, and holds each look**
    /// (B8): every look of [`GRID`] is held exactly, its index named while
    /// held and not while moving; the moves are smooth.
    #[test]
    fn the_grid_holds_each_look_in_turn() {
        assert_eq!(HeadScript::parse(" Grid "), Some(HeadScript::Grid));
        assert_eq!(grid_at(0.0), (HeadPose::default(), None));
        let step = GRID_MOVE_SECONDS + GRID_HOLD_SECONDS;
        for (k, (yaw, pitch)) in GRID.iter().enumerate() {
            let start = GLANCE_LEVEL_SECONDS + step * k as f64;
            let (pose, at) = grid_at(start + GRID_MOVE_SECONDS + 0.5 * GRID_HOLD_SECONDS);
            assert_eq!(at, Some(k));
            assert!(
                (pose.yaw_degrees - yaw).abs() < 1e-4 && (pose.pitch_degrees - pitch).abs() < 1e-4
            );
            assert_eq!(grid_at(start + 0.5 * GRID_MOVE_SECONDS).1, None);
        }
        // Round again.
        let again = GLANCE_LEVEL_SECONDS + step * GRID.len() as f64 + GRID_MOVE_SECONDS + 0.1;
        assert_eq!(grid_at(again).1, Some(0));
        let poses: Vec<HeadPose> = (0..7000).map(|k| grid_at(f64::from(k) / 100.0).0).collect();
        for pair in poses.windows(2) {
            let d = (pair[1].yaw_degrees - pair[0].yaw_degrees).abs()
                + (pair[1].pitch_degrees - pair[0].pitch_degrees).abs();
            // The longest move, 120 degrees of yaw and 20 of pitch eased over a
            // second, peaks at 2.2 a sample.
            assert!(d < 2.25, "{pair:?}");
        }
    }

    #[test]
    fn the_sway_moves_a_little_every_frame() {
        assert_eq!(HeadScript::parse("Sway"), Some(HeadScript::Sway));
        assert_eq!(sway_at(0.0), HeadPose::default());
        let quarter = sway_at(SWAY_SECONDS / 4.0);
        assert!((quarter.position[0] - SWAY_METRES).abs() < 1e-7);
        assert!((quarter.yaw_degrees - SWAY_DEGREES).abs() < 1e-5);
        let mut smallest = f32::MAX;
        let mut last = HeadScript::Sway.eyes_at(0.0, 1.0);
        for frame in 1..=720_u32 {
            let eyes = HeadScript::Sway.eyes_at(f64::from(frame) / 90.0, 1.0);
            let moved = (eyes[0].position[0] - last[0].position[0]).abs();
            assert!(moved > 0.0, "frame {frame} stood still");
            smallest = smallest.min(moved);
            last = eyes;
        }
        assert!(smallest < 1e-4, "{smallest}");
        assert_eq!(
            VIEW_ORIENTATION_VALID,
            xr::ViewStateFlags::ORIENTATION_VALID.into_raw()
        );
        assert_eq!(
            VIEW_POSITION_VALID,
            xr::ViewStateFlags::POSITION_VALID.into_raw()
        );
        assert_eq!(
            VIEW_ORIENTATION_TRACKED,
            xr::ViewStateFlags::ORIENTATION_TRACKED.into_raw()
        );
        assert_eq!(
            VIEW_POSITION_TRACKED,
            xr::ViewStateFlags::POSITION_TRACKED.into_raw()
        );
    }

    #[test]
    fn eye_views_round_trip_through_openxr_types() {
        let view = StandIn::head_at(1.3)[1];
        let xr_view = xr::View {
            pose: view.to_xr_pose(),
            fov: view.to_xr_fov(),
        };
        assert_eq!(EyeView::from_xr(&xr_view), view);
    }
}
