//! **The client's frames paced by a VR runtime** (V2 of
//! [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md)),
//! **and the world drawn in each eye** (V3).
//!
//! `MERCS_VR=1` (or `on`, `openxr`) starts an OpenXR session on the active
//! runtime (`mercs_xr::session::frame_loop::OpenXrLoop`) as the flight's
//! window is attached, before its hardware device; `MERCS_VR=stand-in` runs
//! the same path with no runtime or headset (`StandIn`: a timer, a scripted
//! head, plain Vulkan). **Off by default**, and while off nothing here runs:
//! the window's frames are what they were.
//!
//! **One device** (V3): the session's device, made through OpenXR (or the
//! stand-in's), is the one the client's hardware device is opened on
//! ([`VrFrames::window_device`], `Hardware::open_on`), so the frame the
//! world is composed into can be copied into the eyes' images. While the
//! session runs, **the frame is the two eyes side by side** at the
//! runtime's recommended size per eye ([`VrFrames::eye_frame`]), each eye's
//! view placed in the cockpit by `vr_head` ([`VrFrames::eye_views`]: the
//! head tracked against a recentred reference, the world locked, V4); the
//! window shows that frame
//! fitted to it (`hardware::mirror`) and presents without waiting for its
//! monitor (`Hardware::set_present_unpaced`), so a 60 Hz monitor no longer
//! holds a 90 Hz headset to 60. Where the device could not be shared (the
//! window's device refused the session's), the eyes show V2's horizon.
//!
//! While the session runs, a frame is:
//!
//! 1. [`VrFrames::begin`], at the top of the window's frame: the runtime's
//!    events, then `xrWaitFrame`, which blocks until the runtime wants the
//!    next frame. **That wait is the frame's pacing.** The time the
//!    simulation advances by is the runtime's predicted display time since
//!    the last frame's, so the steps follow the headset's clock.
//! 2. The window's frame as ever: input, the simulation's steps, the
//!    effects' viewer, the palette.
//! 3. [`VrFrames::locate`], **just before the world is composed**: the eyes'
//!    poses for the predicted display time, as late as the frame can ask;
//!    the head recentred there when a recentre is due (`vr_head`).
//! 4. The world composed for the two eyes' views into the frame, the HUD's
//!    tail over the whole frame (V5 floats it), and the frame presented to
//!    the window, which mirrors the flight.
//! 5. [`VrFrames::end`]: each eye's rectangle of the frame copied into its
//!    layer of the swapchain image (`Hardware::copy_view`), or V2's
//!    world-locked horizon (`mercs_xr::session::horizon`) where the world was
//!    not drawn for the eyes, and the frame handed back with the poses it
//!    was drawn for.
//!
//! **The head pose is presentation only.** The located views stay here: the
//! simulation, its effects viewer (the untracked cockpit eye), the replay
//! and the window's camera never see them (plan V4; the owner's answers).
//!
//! Until the runtime says the session is ready (or after it ends it), there
//! is nothing to pace and the window flies as it would without a headset. A
//! start-up or frame error is said once and VR is dropped for the flight;
//! the window flies on.
//!
//! **The controllers are the pad's second source** (V6b): with an OpenXR
//! session, the controllers' action set is attached as the session is
//! created and installed with `pad::set_second_source`, read through the
//! scheme `MERCS_VR_SCHEME` names (`MERCS_VR_CHORD_MS` its chord window),
//! and taken away before the session goes. The tables the runtime took or
//! refused are logged. The stand-in has no controllers and installs none.
//! **While the runtime gives the session the input focus, the pad counts
//! as the player's** ([`session_focused`]) whatever the desktop window's
//! focus: in the headset the window is seldom the focused one.
//!
//! - `MERCS_VR_SECONDS=<s>`: after that many seconds of frames shown, ask
//!   the runtime to end the session and leave the flight (a bounded run).
//! - `MERCS_VR_MIRROR=left|right`: the window shows that eye alone,
//!   cropped to the window's shape about where it looks ahead, instead of
//!   both fitted (`hardware::mirror`; for recording a flight).
//! - `MERCS_VR_RATE=<hz>`: the stand-in's rate (90 by default).
//! - `MERCS_VR_EYE=<width>x<height>`: the stand-in's eye size (512 square by
//!   default), for a headset's frame cost on a machine without one.
//! - `MERCS_OPENXR_LOADER`, `XR_RUNTIME_JSON`: as for `xr_clear`.
//! - `MERCS_VR_TRACE=<file>`: one CSV row a frame, its pacing, the
//!   runtime's raw views and each stage of their placing (`vr_trace`, N07).
//!
//! Interpolation (`interpolation`) is on under VR unless
//! `MERCS_INTERPOLATE=0`: at 90 Hz against the simulation's 182 the steps
//! per frame beat between one and three.

mod continuity;
mod loading_panel;
pub use continuity::campaign;
pub(crate) use continuity::loading_stage;
use continuity::{Hands, Loading};
use std::cell::Cell;
use std::time::{Duration, Instant};

use mercs_xr::session::frame_loop::{
    BegunFrame, EyeImages, EyeView, EyesRead, OpenXrLoop, Pacer, Pump, STAND_IN_SIDE, StandIn,
    device_report,
};
use mercs_xr::session::horizon::{Horizon, horizon_row};
use mercs_xr::session::swapchain::EYES;
use mercs_xr::session::vulkan::DeviceRequest;
use mercs_xr::session::{XrError, loader_path_from_env};

use crate::hardware::{Adopted, Hardware, gpu_timer};
use crate::views;
use crate::vr_head;

/// The lever.
pub const VR_ENV: &str = "MERCS_VR";
/// A bounded run, seconds.
pub const SECONDS_ENV: &str = "MERCS_VR_SECONDS";

/// The time outside a traced frame past which the log says so.
const OUTSIDE: std::time::Duration = std::time::Duration::from_millis(20);

thread_local! {
    /// When the last frame was handed back, for the gap to the next.
    static LAST_HANDED: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}
/// The stand-in's rate, frames a second.
pub const RATE_ENV: &str = "MERCS_VR_RATE";
/// The stand-in's eyes written to `MERCS_RENDER_OUT` at this frame, with
/// the horizon measured against the pose they were drawn for, or each eye
/// compared with its rectangle of the frame.
pub const SHOT_ENV: &str = "MERCS_VR_SHOT";
/// The stand-in's eye size, `<width>x<height>`.
pub const EYE_ENV: &str = "MERCS_VR_EYE";

/// **Which frames [`SHOT_ENV`] writes**: `<frame>`, or a sequence
/// `<first>,<count>,<every>` (N18's motion evidence: a turning head in both
/// eyes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shots {
    first: u64,
    count: u64,
    every: u64,
}

impl Shots {
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let numbers: Vec<u64> = value
            .split(',')
            .map(|v| v.trim().parse().ok())
            .collect::<Option<_>>()?;
        match numbers[..] {
            [first] => Some(Self {
                first,
                count: 1,
                every: 1,
            }),
            [first, count, every] if count > 0 && every > 0 => Some(Self {
                first,
                count,
                every,
            }),
            _ => None,
        }
    }

    /// Whether frame `frame` is one of them.
    #[must_use]
    pub fn wants(self, frame: u64) -> bool {
        frame >= self.first
            && (frame - self.first) % self.every == 0
            && (frame - self.first) / self.every < self.count
    }
}
/// The stand-in's rate by default: a common headset's.
pub const STAND_IN_RATE: f64 = 90.0;
/// How often the frame report is printed.
const REPORT_EVERY: Duration = Duration::from_secs(5);
/// A runtime frame time step longer than this is not a frame interval (a
/// session paused and resumed): the simulation is handed the window's own
/// clock instead.
const LONGEST_FRAME: Duration = Duration::from_millis(250);

thread_local! {
    /// The runtime gave the session the input focus, as of the last frame's
    /// events. On the main thread, where the window's loop runs.
    static SESSION_FOCUSED: Cell<bool> = const { Cell::new(false) };
}

/// **Whether an XR session has the input focus**: the player is in the
/// headset and the runtime gives this application its input. The window's
/// pad reads count it beside the window's own focus. False with VR off, on
/// the stand-in, and once the session has gone.
#[must_use]
pub fn session_focused() -> bool {
    SESSION_FOCUSED.with(Cell::get)
}

/// What the lever asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    OpenXr,
    StandIn,
}

impl Mode {
    /// `MERCS_VR`'s value: unset, empty, `0` or `off` is off; `1`, `on`,
    /// `openxr` the runtime; `stand-in` the stand-in. Anything else is said
    /// and taken as off.
    #[must_use]
    pub fn parse(value: Option<&str>) -> Self {
        let Some(value) = value.map(|v| v.trim().to_ascii_lowercase()) else {
            return Self::Off;
        };
        match value.as_str() {
            "" | "0" | "off" | "false" | "no" => Self::Off,
            "1" | "on" | "true" | "yes" | "openxr" => Self::OpenXr,
            "stand-in" | "standin" | "stand_in" => Self::StandIn,
            other => {
                println!("vr: {VR_ENV}={other} is not off, on or stand-in; VR stays off");
                Self::Off
            }
        }
    }

    #[must_use]
    pub fn from_env() -> Self {
        Self::parse(std::env::var(VR_ENV).ok().as_deref())
    }
}

/// The simulation's time for a frame paced by the runtime: the predicted
/// display times' difference, when there is a last one and the difference
/// is a frame's, not a pause's.
#[must_use]
pub fn display_interval(last_nanos: Option<i64>, now_nanos: i64) -> Option<Duration> {
    let delta = now_nanos.checked_sub(last_nanos?)?;
    let delta = Duration::from_nanos(u64::try_from(delta).ok()?);
    (delta > Duration::ZERO && delta <= LONGEST_FRAME).then_some(delta)
}

/// A frame begun by the runtime, from [`VrFrames::begin`] to
/// [`VrFrames::end`].
#[must_use = "a VR frame must be ended with VrFrames::end"]
pub struct VrFrame {
    begun: BegunFrame,
    /// The simulation's time for this frame, from the runtime's clock:
    /// `None` on the first frame, which takes the window's.
    pub elapsed: Option<Duration>,
    views: Option<[EyeView; EYES]>,
    waited_at: Instant,
    located_after: Option<Duration>,
}

fn valid_views(pacer: &dyn Pacer) -> bool {
    use mercs_xr::session::frame_loop::{VIEW_ORIENTATION_VALID, VIEW_POSITION_VALID};
    let valid = VIEW_ORIENTATION_VALID | VIEW_POSITION_VALID;
    pacer.view_flags().is_none_or(|bits| bits & valid == valid)
}

/// Whether the runtime was tracking the last located views, both their place
/// and their turn; `None` where no runtime says.
fn tracked_views(pacer: &dyn Pacer) -> Option<bool> {
    use mercs_xr::session::frame_loop::{VIEW_ORIENTATION_TRACKED, VIEW_POSITION_TRACKED};
    let tracked = VIEW_ORIENTATION_TRACKED | VIEW_POSITION_TRACKED;
    pacer.view_flags().map(|bits| bits & tracked == tracked)
}

/// The pacer, its pattern, and the frame report's sums.
pub struct VrFrames {
    mode: Mode,
    pacer: Option<Box<dyn Pacer>>,
    horizon: Option<Horizon>,
    /// One startup attempt per standalone flight or campaign session.
    tried: bool,
    last_display: Option<i64>,
    /// When the first frame reached the runtime, for `MERCS_VR_SECONDS`.
    shown_since: Option<Instant>,
    seconds: Option<f64>,
    shot: Option<Shots>,
    exit_requested: bool,
    /// Set once the session has gone after this client asked it to.
    leave: bool,
    /// The pad's second source while the session runs, in the shell and in a
    /// flight alike; the shell also reads them directly for its lasers.
    /// All readers must be released before the session goes.
    hands: Option<Hands>,
    loading: Option<Loading>,
    renderer: Option<crate::vr_shell::Renderer>,
    /// **The client's hardware device is open on the pacer's device** (V3):
    /// the eyes can take the frame's rectangles.
    adopted: bool,
    /// Why the eyes stopped taking the frame, said once; they show the
    /// horizon from then on.
    eyes_refused: Option<String>,
    /// The stand-in's rate and eye size ([`RATE_ENV`], [`EYE_ENV`]).
    stand_in: (f64, (u32, u32)),
    /// **The head in the cockpit** (V4): the levers, the recentred
    /// reference, the lean volume.
    head: vr_head::Head,
    comfort: crate::vr_comfort::Comfort,
    fade_on: bool,
    vignette_on: bool,
    report: Report,
    frames: u64,
    /// **The frame trace** (N07, `MERCS_VR_TRACE`): `None` unless asked.
    trace: Option<crate::vr_trace::Trace>,
}

#[derive(Default)]
struct Report {
    since: Option<Instant>,
    frames: u32,
    waited: Duration,
    located_after: Duration,
    period_nanos: i64,
    steps: u32,
    steps_min: u32,
    steps_max: u32,
    head: Option<(f32, f32)>,
    /// The head's lean from the reference, and the most the clamp held it
    /// back, metres.
    lean: ([f32; 3], f32),
    /// From the wait's return to the frame handed back: the frame's own
    /// work, the steps, the world, the window and the eyes.
    worked: Duration,
    /// Frames whose eyes took the world.
    world_frames: u32,
}

impl VrFrames {
    /// From the lever. Nothing starts until [`Self::begin`] first runs.
    #[must_use]
    pub fn from_env() -> Self {
        Self::resume(Mode::from_env())
    }

    #[must_use]
    pub fn new(mode: Mode) -> Self {
        let seconds = std::env::var(SECONDS_ENV)
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s > 0.0);
        Self {
            mode,
            pacer: None,
            horizon: None,
            tried: false,
            last_display: None,
            shown_since: None,
            seconds,
            shot: std::env::var(SHOT_ENV).ok().and_then(|v| Shots::parse(&v)),
            exit_requested: false,
            leave: false,
            hands: None,
            loading: None,
            renderer: None,
            adopted: false,
            eyes_refused: None,
            stand_in: (
                std::env::var(RATE_ENV)
                    .ok()
                    .and_then(|v| v.trim().parse::<f64>().ok())
                    .filter(|r| r.is_finite() && *r > 0.0)
                    .unwrap_or(STAND_IN_RATE),
                std::env::var(EYE_ENV)
                    .ok()
                    .and_then(|v| parse_extent(&v))
                    .unwrap_or((STAND_IN_SIDE, STAND_IN_SIDE)),
            ),
            head: vr_head::Head::new(if mode == Mode::Off {
                vr_head::Settings::default()
            } else {
                vr_head::Settings::from_env()
            }),
            comfort: crate::vr_comfort::Comfort::default(),
            fade_on: mode != Mode::Off
                && crate::vr_comfort::enabled(crate::vr_comfort::FADE_ENV, true),
            vignette_on: mode != Mode::Off
                && crate::vr_comfort::enabled(crate::vr_comfort::VIGNETTE_ENV, false),
            report: Report::default(),
            frames: 0,
            trace: if mode == Mode::Off {
                None
            } else {
                crate::vr_trace::Trace::from_env()
            },
        }
    }

    /// Whether the frame trace is being written (`MERCS_VR_TRACE`).
    #[must_use]
    pub fn tracing(&self) -> bool {
        self.trace.is_some()
    }

    /// **The frame's simulation, for the trace**: its steps, the
    /// interpolation's alpha, the tick and the frame's own eye.
    pub fn trace_simulation(&mut self, simulation: crate::vr_trace::Simulation) {
        if let Some(trace) = self.trace.as_mut() {
            trace.simulation(simulation);
        }
    }

    /// **A CPU moment of the frame, for the trace** (N08).
    pub fn trace_phase(&mut self, phase: crate::vr_trace::Phase) {
        if let Some(trace) = self.trace.as_mut() {
            trace.phase(phase, Instant::now());
        }
    }

    /// Whether the trace takes the composition's CPU phases: it is written
    /// and the GPU timers run in the flight (N08).
    #[must_use]
    pub fn trace_wants_phases(&self) -> bool {
        self.trace
            .as_ref()
            .is_some_and(crate::vr_trace::Trace::expects_gpu)
    }

    /// **The composition's CPU phases, for the trace** (N08).
    pub fn trace_cpu(&mut self, seconds: &[f64]) {
        if let Some(trace) = self.trace.as_mut() {
            trace.cpu(seconds);
        }
    }

    /// **The GPU timers' frame, for the trace** (N08,
    /// `Hardware::gpu_timer_flight_end`).
    pub fn trace_gpu(&mut self, ended: &gpu_timer::FlightFrame) {
        if let Some(trace) = self.trace.as_mut() {
            trace.gpu(ended);
        }
    }

    /// The head's levers (`vr_head`).
    #[must_use]
    pub fn head_settings(&self) -> &vr_head::Settings {
        &self.head.settings
    }

    /// Whether V5 draws the floating canopy HUD and scene-depth reticle.
    /// On by default; `MERCS_VR_HUD=off` leaves the menu usable.
    #[must_use]
    pub fn hud_over_eyes(&self) -> bool {
        self.head.settings.hud
    }

    /// **The device the window's hardware device should be opened on** (V3):
    /// the session's, started here if it has not been (once a flight). `None`
    /// with VR off, or when the session did not start; the window then opens
    /// its own device, and the eyes show the horizon. Tell the outcome with
    /// [`Self::set_adopted`].
    pub fn window_device(&mut self) -> Option<Adopted> {
        if self.mode == Mode::Off {
            return None;
        }
        if !self.tried {
            self.start();
        }
        // XR_KHR_vulkan_enable concurrency: xrBeginFrame, xrEndFrame and
        // swapchain operations can submit to this same queue. Join before
        // configuring a surface or uploading assets, not just at first draw.
        self.finish_loading();
        Some(self.shared_device()?.0)
    }

    /// Whether the window's hardware device was opened on
    /// [`Self::window_device`]'s.
    pub fn set_adopted(&mut self, adopted: bool) {
        self.adopted = adopted && self.active();
        if self.adopted
            && let Some((shared, (w, h))) = self.shared_device()
        {
            let most = shared.device.limits().max_texture_dimension_2d;
            if 2 * w > most || h > most {
                let reason = format!(
                    "two {w}x{h} eyes side by side are wider than the device's {most} texels"
                );
                println!(
                    "vr: the eyes cannot take the frame ({reason}); each eye shows the horizon"
                );
                self.eyes_refused = Some(reason);
                return;
            }
        }
        if self.adopted {
            println!(
                "vr: the window's device is the session's: the world is drawn in each eye, the eyes side by side in one frame the window mirrors"
            );
        } else if self.pacer.is_some() {
            println!("vr: the window's device is not the session's; each eye shows the horizon");
        }
    }

    /// **The frame's size while the session runs and the eyes take it**: two
    /// eyes side by side at the runtime's recommended size each. `None` with
    /// no session, a device of the window's own, or the eyes refused.
    #[must_use]
    pub fn eye_frame(&self) -> Option<(u32, u32)> {
        if !self.adopted || self.eyes_refused.is_some() {
            return None;
        }
        let (w, h) = self
            .loading
            .as_ref()
            .map(|l| l.extent)
            .or_else(|| self.pacer.as_ref().map(|p| p.eye_extent()))?;
        Some((2 * w, h))
    }

    /// **The two eyes' views of this frame** (V3, V4): the head tracked
    /// against its recentred reference and placed in the cockpit's `frames`
    /// (`Client::head_frames`, about the frame's own eye), its lean held
    /// inside the volume `interior` affords, each eye in its half of a frame
    /// of `size` (`vr_head::compose`). `None` unless the eyes were located
    /// and the frame is [`Self::eye_frame`]'s.
    pub fn eye_views(
        &mut self,
        frame: &VrFrame,
        frames: &vr_head::HeadFrames,
        interior: Option<&crate::remake_cockpit::Interior>,
        size: (u32, u32),
    ) -> Option<[views::View; EYES]> {
        let eyes = frame.views.as_ref()?;
        if self.eye_frame()? != size {
            return None;
        }
        let volume = frames.model.and(self.head.volume(interior));
        let views = self.head.views(
            frames,
            eyes,
            volume.as_ref(),
            views::side_by_side(size.0 / 2, size.1),
        );
        if let (Some(trace), Some(views)) = (self.trace.as_mut(), views.as_ref()) {
            trace.composed(views, &self.head.lean);
        }
        self.comfort.update(
            frames.world.forward,
            self.head.lean.excess,
            frame.elapsed.map_or(0.0, |d| d.as_secs_f32()),
            self.fade_on,
            self.vignette_on,
        );
        if let Some(line) = self.head.say_dark(self.comfort.fade) {
            println!("{line}");
        }
        views
    }

    pub fn draw_comfort(
        &mut self,
        hardware: &mut Hardware,
        eyes: &[views::View],
    ) -> Result<(), String> {
        self.comfort.draw(hardware, eyes)
    }

    /// Whether the lever asked for VR (whether or not a session started).
    #[must_use]
    pub fn wanted(&self) -> bool {
        self.mode != Mode::Off
    }

    /// Whether the flight should end: `MERCS_VR_SECONDS` ran out and the
    /// session is gone.
    #[must_use]
    pub fn leave_due(&self) -> bool {
        self.leave
    }

    fn start(&mut self) {
        self.tried = true;
        // A test that starts a session brings a GPU device up (the tests'
        // gate, shared; `hardware::test_gate`).
        #[cfg(test)]
        crate::hardware::test_gate::share();
        // What the client's own device asks for (`hardware::request_device`):
        // the profile's timers where the GPU has them, and the adapter's own
        // ceilings on a buffer, so the remade world assets (W4) are held on
        // the session's device as on the window's (H2).
        let request = DeviceRequest {
            label: "mercs-client vr",
            optional_features: gpu_timer::wanted_anywhere()
                | wgpu::Features::TEXTURE_COMPRESSION_BC
                | wgpu::Features::SHADER_EARLY_DEPTH_TEST
                | crate::hardware::gpu_counts::optional(),
            adapter_buffer_limits: true,
            ..DeviceRequest::default()
        };
        let started: Result<Box<dyn Pacer>, XrError> = match self.mode {
            Mode::Off => return,
            Mode::OpenXr => {
                println!(
                    "vr: starting an OpenXR session ({VR_ENV}); the window keeps flying if it stops"
                );
                let loader = loader_path_from_env();
                OpenXrLoop::start(
                    loader.as_deref(),
                    "OpenMercs",
                    &request,
                    &mut |stage, line| {
                        println!("vr: [{}/9] {}: {line}", stage.number(), stage.name());
                    },
                )
                .map(|pacer| {
                    self.hands = install_controllers(&pacer);
                    Box::new(pacer) as Box<dyn Pacer>
                })
            }
            Mode::StandIn => {
                let (rate, extent) = self.stand_in;
                StandIn::create_sized(rate, extent, &request).map(|mut pacer| {
                    // **The stand-in's head** (V4), `MERCS_VR_HEAD`.
                    if let Ok(word) = std::env::var(vr_head::HEAD_ENV) {
                        match mercs_xr::session::frame_loop::HeadScript::parse(&word) {
                            Some(script) => {
                                println!("vr: the stand-in's head: {script:?}");
                                pacer.set_script(script);
                            }
                            None => println!(
                                "vr: {}={word} is not swing, still, tour, sway or pose:<yaw>,<pitch>,<roll>[,<x>,<y>,<z>]; the head swings",
                                vr_head::HEAD_ENV
                            ),
                        }
                    }
                    for (stage, line) in device_report(pacer.device(), "directly (stand-in)") {
                        println!("vr: [{}/9] {}: {line}", stage.number(), stage.name());
                    }
                    Box::new(pacer) as Box<dyn Pacer>
                })
            }
        };
        match started {
            Ok(pacer) => {
                println!("vr: {}", pacer.describe());
                self.pacer = Some(pacer);
            }
            Err(error) => {
                println!("vr: stopped at {error}; flying on the window alone");
            }
        }
    }

    /// The controllers away from the pad, and the focus with them: before
    /// the pacer goes, since the reader holds its session.
    fn uninstall(&mut self) {
        SESSION_FOCUSED.with(|focused| focused.set(false));
        self.finish_loading();
        self.renderer = None;
        if self.hands.take().is_some() {
            crate::pad::set_second_source(None);
        }
    }

    /// **What holds the session's device, taken for a bounded teardown**
    /// (wave 3, H2): the controllers away first, then the horizon's
    /// pipelines and the pacer, with its swapchain, session and device. The
    /// caller drops them by the deadline (`gpu_wait::release`).
    pub fn take_devices(&mut self) -> (Option<Horizon>, Option<Box<dyn Pacer>>) {
        self.uninstall();
        self.adopted = false;
        (self.horizon.take(), self.pacer.take())
    }

    /// A desktop-only device can fail independently of the headset.
    /// Only retire the session if the shell was using its device.
    pub fn release_lost_device(&mut self) {
        if self.adopted {
            println!("vr: shared device lost, continuing on the desktop");
            mercs_xr::gpu_wait::release(self.take_devices(), "releasing the lost headset device");
        }
    }

    fn drop_pacer(&mut self, why: &str) {
        self.uninstall();
        // The device lives on in the window's hardware device, which holds
        // its own share of it; the eyes are gone with the session.
        self.adopted = false;
        if self.pacer.take().is_some() {
            self.horizon = None;
            println!(
                "vr: {why}; flying on the window alone after {} frames",
                self.frames
            );
        }
        if self.exit_requested {
            self.leave = true;
        }
    }

    /// **The top of the window's frame**: the runtime's events, and while
    /// the session runs, the wait that paces the frame. `None` when there is
    /// nothing to pace (VR off, not started, not running).
    pub fn begin(&mut self) -> Option<VrFrame> {
        if self.mode == Mode::Off {
            return None;
        }
        if !self.tried {
            self.start();
        }
        self.finish_loading();
        let pacer = self.pacer.as_mut()?;
        // **Time the frame's trace does not see** (2026-10-12): the owner's
        // flight on radar-map.exe stalled 275-565 ms three times between one
        // frame handed back and the next one's wait, and its replay on the
        // stand-in not at all. Said on the log where it passes `OUTSIDE`:
        // the loop's own time since the hand-back, and the runtime's events.
        let began = Instant::now();
        if let Some(handed) = LAST_HANDED.with(std::cell::Cell::take) {
            let gap = began.duration_since(handed);
            if gap > OUTSIDE {
                println!(
                    "vr: {:.1} ms between frame {} handed back and the next one begun (the window's events, the loop's other work)",
                    gap.as_secs_f64() * 1e3,
                    self.frames
                );
            }
        }
        let pumped = pacer.pump();
        let pump = began.elapsed();
        if pump > OUTSIDE {
            println!(
                "vr: the runtime's events took {:.1} ms before frame {} (xrPollEvent)",
                pump.as_secs_f64() * 1e3,
                self.frames + 1
            );
        }
        let focused = pacer.focused();
        SESSION_FOCUSED.with(|cell| cell.set(focused));
        match pumped {
            Ok(Pump::Running) => {}
            Ok(Pump::Idle) => return None,
            Ok(Pump::Exited) => {
                self.drop_pacer("the runtime ended the session");
                return None;
            }
            Err(error) => {
                self.drop_pacer(&format!("stopped at {error}"));
                return None;
            }
        }
        if let (Some(seconds), Some(since)) = (self.seconds, self.shown_since)
            && !self.exit_requested
            && since.elapsed().as_secs_f64() >= seconds
        {
            self.exit_requested = true;
            println!("vr: {SECONDS_ENV}={seconds} ran out; asking the runtime to end the session");
            if let Err(error) = pacer.request_exit() {
                self.drop_pacer(&format!("stopped at {error}"));
                return None;
            }
        }
        match pacer.begin() {
            Ok(begun) => {
                let returned = Instant::now();
                let elapsed = display_interval(self.last_display, begun.timing.display_time_nanos);
                if let Some(trace) = self.trace.as_mut() {
                    let delta = self
                        .last_display
                        .map(|last| begun.timing.display_time_nanos.saturating_sub(last));
                    trace.begun(self.frames + 1, &begun, returned, delta);
                }
                self.last_display = Some(begun.timing.display_time_nanos);
                Some(VrFrame {
                    begun,
                    elapsed,
                    views: None,
                    waited_at: returned,
                    located_after: None,
                })
            }
            Err(error) => {
                self.drop_pacer(&format!("stopped at {error}"));
                None
            }
        }
    }

    /// **Just before the world is composed**: the eyes' poses for the
    /// frame's predicted display time. Kept in the frame, never handed on.
    pub fn locate(&mut self, frame: &mut VrFrame) {
        let Some(pacer) = self.pacer.as_mut() else {
            return;
        };
        if !frame.begun.timing.should_render {
            return;
        }
        match pacer.locate(&frame.begun) {
            Ok(views) => {
                if !valid_views(pacer.as_ref()) {
                    return;
                }
                frame.views = Some(views);
                frame.located_after = Some(frame.waited_at.elapsed());
                // **A recentre, where one is due** (V4): the first pose,
                // the runtime's own, the headset put back on, the key's, the
                // controllers' or the menu's.
                let moved = pacer.take_reference_change();
                let put_on = pacer.take_shown_again();
                let sight = vr_head::Sight {
                    nanos: frame.begun.timing.display_time_nanos,
                    tracked: tracked_views(pacer.as_ref()),
                };
                let why = self.head.located(&views, moved, put_on, sight);
                if let Some(trace) = self.trace.as_mut() {
                    trace.located(Instant::now(), &views, pacer.view_flags());
                    trace.reference(self.head.reference().copied(), why.map(|w| w.says()));
                }
            }
            Err(error) => println!("vr: no views this frame: {error}"),
        }
    }

    /// **After the window's frame**: each eye drawn for its located view,
    /// and the frame handed back. `steps` is how many simulation steps the
    /// frame ran, for the report. `drawn` is the hardware device whose
    /// finished frame holds the two eyes side by side, composed for
    /// [`Self::eye_views`]: each eye's rectangle is copied into its layer of
    /// the swapchain image. Without it (the eyes' views were not drawn this
    /// frame) each eye shows the horizon.
    pub fn end(&mut self, frame: VrFrame, steps: u32, drawn: Option<&mut Hardware>) {
        self.submit(frame, steps, drawn, None);
    }

    pub fn end_shell(
        &mut self,
        frame: VrFrame,
        panel: Option<crate::vr_shell::Panel>,
        device: Option<&Hardware>,
    ) {
        self.submit(frame, 0, None, panel.zip(device.map(Hardware::shell_view)));
    }

    fn submit(
        &mut self,
        frame: VrFrame,
        steps: u32,
        drawn: Option<&mut Hardware>,
        shell: Option<(crate::vr_shell::Panel, &wgpu::TextureView)>,
    ) {
        let Some(pacer) = self.pacer.as_mut() else {
            // The pacer went between begin and end: nothing to end.
            return;
        };
        let extent = pacer.eye_extent();
        let drawn_here = drawn
            .as_deref()
            .filter(|hardware| hardware.size() == (2 * extent.0, extent.1));
        let format = pacer.eye_format();
        if frame.views.is_some() && self.horizon.as_ref().is_none_or(|h| h.format() != format) {
            self.horizon = Some(Horizon::new(&pacer.device().device, format));
        }
        let queue = pacer.device().queue.clone();
        let renderer = shell.map(|_| {
            self.renderer.get_or_insert_with(|| {
                crate::vr_shell::Renderer::new(&pacer.device().device, format)
            })
        });
        let device = pacer.device().device.clone();
        let horizon = self.horizon.as_ref();
        let VrFrame {
            begun,
            views,
            waited_at,
            located_after,
            ..
        } = frame;
        let timing = begun.timing;
        let waited = begun.waited;
        let mut refused = None;
        let mut world = false;
        let handed = Instant::now();
        let result = pacer.end(begun, views.as_ref(), &mut |encoder, images, eyes| {
            if let (Some((panel, source)), Some(renderer)) = (shell, renderer.as_deref()) {
                renderer.draw((&device, &queue), encoder, images, eyes, source, panel);
                return;
            }
            if let Some(hardware) = drawn_here {
                match copy_eyes(hardware, encoder, images, extent) {
                    Ok(()) => {
                        world = true;
                        return;
                    }
                    Err(reason) => refused = Some(reason),
                }
            }
            if let Some(horizon) = horizon {
                horizon.draw(&queue, encoder, images, eyes);
            }
        });
        let done = Instant::now();
        if let Some(trace) = self.trace.as_mut() {
            trace.ended(handed, done, world, result.is_ok());
        }
        LAST_HANDED.with(|cell| cell.set(Some(done)));
        if let Some(reason) = refused {
            println!(
                "vr: the eyes cannot take the frame ({reason}); each eye shows the horizon from here on"
            );
            self.eyes_refused = Some(reason);
        }
        if let Err(error) = result {
            self.drop_pacer(&format!("stopped at {error}"));
            return;
        }
        self.frames += 1;
        if let Some(views) = views.as_ref()
            && self.shot.is_some_and(|shots| shots.wants(self.frames))
        {
            self.eye_shot(views, drawn.filter(|_| world), shell.is_some());
        }
        if views.is_some() && self.shown_since.is_none() {
            self.shown_since = Some(Instant::now());
            if shell.is_some() {
                println!(
                    "vr: the first shell panel reached the runtime, {}x{} per eye",
                    extent.0, extent.1
                );
            } else if world {
                println!(
                    "vr: the first frame reached the runtime: the world in each eye, {}x{} each",
                    extent.0, extent.1
                );
            } else {
                println!(
                    "vr: the first frame reached the runtime: a world-locked horizon in each eye, left warm, right cool"
                );
            }
        }
        let report = &mut self.report;
        let now = Instant::now();
        let since = *report.since.get_or_insert(now);
        if report.frames == 0 {
            report.steps_min = u32::MAX;
        }
        report.frames += 1;
        report.waited += waited;
        report.located_after += located_after.unwrap_or_default();
        report.period_nanos = timing.period_nanos;
        report.steps += steps;
        report.steps_min = report.steps_min.min(steps);
        report.steps_max = report.steps_max.max(steps);
        report.worked += waited_at.elapsed();
        report.world_frames += u32::from(world);
        if let Some(views) = views {
            report.head = Some(views[0].yaw_pitch_degrees());
            let lean = self.head.lean;
            report.lean = (lean.head, report.lean.1.max(lean.clamped));
        }
        let span = now.duration_since(since);
        if span >= REPORT_EVERY {
            let frames = f64::from(report.frames);
            let seconds = span.as_secs_f64();
            #[allow(clippy::cast_precision_loss)]
            let period_ms = report.period_nanos as f64 * 1e-6;
            let (yaw, pitch) = report.head.unwrap_or_default();
            let ([x, y, z], clamped) = report.lean;
            println!(
                "vr: {} frames in {seconds:.1} s ({:.1} a second; the runtime's period {period_ms:.2} ms), waited {:.2} ms a frame, views located {:.2} ms after the wait, {:.2} ms from the wait to the frame handed back, {:.2} steps a frame ({} to {}); the world in the eyes in {} of them; head yaw {yaw:.1}, pitch {pitch:.1}, leaning ({:.0}, {:.0}, {:.0}) cm, held back at most {:.0} cm",
                report.frames,
                frames / seconds,
                report.waited.as_secs_f64() * 1e3 / frames,
                report.located_after.as_secs_f64() * 1e3 / frames,
                report.worked.as_secs_f64() * 1e3 / frames,
                f64::from(report.steps) / frames,
                report.steps_min,
                report.steps_max,
                report.world_frames,
                x * 100.0,
                y * 100.0,
                z * 100.0,
                clamped * 100.0,
            );
            *report = Report {
                since: Some(now),
                ..Report::default()
            };
        }
    }

    /// **The stand-in's eyes at [`SHOT_ENV`]'s frame**: each written to
    /// `MERCS_RENDER_OUT` as `vr-eye-<n>-<frame>.png`. Where the eyes took
    /// the world from `drawn`'s frame, each is compared with its rectangle
    /// of that frame, which must match in every pixel; where they show the
    /// horizon, its row in the centre column is measured against the row the
    /// located view puts it at. Either is the check that the eye shows what
    /// was drawn for the pose the frame was handed back with.
    fn eye_shot(&self, views: &[EyeView; EYES], mut drawn: Option<&mut Hardware>, panel: bool) {
        let Some(((width, height), eyes)) = self.stand_in_eyes() else {
            println!("vr: {SHOT_ENV} reads back the stand-in's eyes only");
            return;
        };
        let directory = std::env::var("MERCS_RENDER_OUT").ok();
        let rects = views::side_by_side(width, height);
        for (eye, (pixels, view)) in eyes.iter().zip(views).enumerate() {
            let (yaw, pitch) = view.yaw_pitch_degrees();
            if let Some(hardware) = drawn.as_deref_mut() {
                let verdict = match hardware.read_frame(rects[eye]) {
                    Ok(frame) => {
                        let differ = differing_pixels(pixels, &frame);
                        format!(
                            "{differ} of its {} pixels differ from its rectangle {:?} of the frame",
                            width * height,
                            rects[eye]
                        )
                    }
                    Err(reason) => format!("the frame could not be read back: {reason}"),
                };
                println!(
                    "vr: eye {eye} at frame {}: head yaw {yaw:.2}, pitch {pitch:.2}; the world drawn, {verdict}",
                    self.frames,
                );
            } else if panel {
                println!("vr: shell eye {eye} at frame {}", self.frames);
            } else {
                let expected = horizon_row(view, height);
                let measured = measured_horizon_row(pixels, width, height);
                println!(
                    "vr: eye {eye} at frame {}: head yaw {yaw:.2}, pitch {pitch:.2}; horizon expected at row {}, drawn at row {}",
                    self.frames,
                    expected.map_or_else(|| "-".to_owned(), |r| format!("{r:.1}")),
                    measured.map_or_else(|| "-".to_owned(), |r| r.to_string()),
                );
            }
            if let Some(directory) = &directory {
                let _ = std::fs::create_dir_all(directory);
                let path = std::path::Path::new(directory)
                    .join(format!("vr-eye-{eye}-{}.png", self.frames));
                let texels: Vec<[u8; 4]> = pixels
                    .chunks_exact(4)
                    .map(|t| [t[0], t[1], t[2], t[3]])
                    .collect();
                let png = mercs_render::png::encode_rgba(width, height, &texels);
                match std::fs::write(&path, png) {
                    Ok(()) => println!("vr: wrote {}", path.display()),
                    Err(error) => println!("vr: could not write {}: {error}", path.display()),
                }
            }
        }
    }

    /// The stand-in's eyes as they were last drawn, for a check: each eye's
    /// width and height, and its RGBA8 texels. `None` unless the stand-in is
    /// the pacer.
    pub fn stand_in_eyes(&self) -> Option<EyesRead> {
        // Only the stand-in reads back; a runtime's images are its own.
        let stand_in = self.pacer.as_ref()?.as_stand_in()?;
        match stand_in.read_eyes() {
            Ok(eyes) => Some(eyes),
            Err(error) => {
                println!("vr: could not read the stand-in's eyes back: {error}");
                None
            }
        }
    }
}

impl Drop for VrFrames {
    fn drop(&mut self) {
        // The reader in the pad holds the session: away before the pacer
        // drops its swapchain, session and device.
        self.uninstall();
    }
}

/// **The controllers on the session, as the pad's second source**: the
/// action set attached, each binding table's fate logged, and `pad::XrPad`
/// installed over the reader with the scheme the levers name. Whether it
/// was installed; a failure is said once and the flight goes on without
/// them.
fn install_controllers(pacer: &OpenXrLoop) -> Option<Hands> {
    match pacer.attach_controllers() {
        Ok((suggestions, reader)) => {
            for suggestion in &suggestions {
                println!(
                    "vr: controller table {} ({} bindings): {}",
                    suggestion.profile,
                    suggestion.bindings,
                    suggestion
                        .refused
                        .map_or_else(|| "taken".to_owned(), |r| format!("REFUSED, {r:?}"))
                );
            }
            Some(install_hands(Hands(std::rc::Rc::new(
                std::cell::RefCell::new(reader),
            ))))
        }
        Err(error) => {
            println!("vr: no controllers: {error}; the flight goes on without them");
            None
        }
    }
}

/// **The hands installed as the pad's second source**, through the scheme
/// the levers name: as a session's controllers are attached, and a test's
/// stand-in hands the same way.
fn install_hands(hands: Hands) -> Hands {
    let pad = crate::pad::XrPad::new(hands.clone());
    println!(
        "vr: the controllers are the pad's second source, read through the {} scheme",
        pad.scheme_name()
    );
    crate::pad::set_second_source(Some(Box::new(pad)));
    hands
}

/// **Copy each eye's rectangle of `hardware`'s finished frame into its
/// layer of the eyes' image** (V3), each eye `extent` across, then leave each
/// layer as a colour target, the layout OpenXR wants an image released in
/// (`mercs_xr::session::swapchain`). An `Err` is why the eyes could not
/// take the frame.
fn copy_eyes(
    hardware: &Hardware,
    encoder: &mut wgpu::CommandEncoder,
    images: &EyeImages<'_>,
    extent: (u32, u32),
) -> Result<(), String> {
    let rects = views::side_by_side(extent.0, extent.1);
    // The GPU timers' row for the copy (N08, `MERCS_GPU_TIMERS`).
    hardware.timer_open(encoder, gpu_timer::Part::EyeCopy);
    // A refusal records nothing for its eye; the caller then draws over
    // both eyes, so a first eye copied before the second is refused is
    // never shown.
    for (layer, rect) in rects.iter().enumerate() {
        if let Err(reason) =
            hardware.copy_view(encoder, *rect, images.texture, [0, 0], layer as u32)
        {
            hardware.timer_close(encoder);
            return Err(reason);
        }
    }
    for view in images.views {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("xr eye released as a colour target"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
    }
    hardware.timer_close(encoder);
    Ok(())
}

/// How many pixels of two RGBA8 images of one size differ in RGB.
#[must_use]
pub fn differing_pixels(a: &[u8], b: &[u8]) -> usize {
    if a.len() != b.len() {
        return a.len().max(b.len()) / 4;
    }
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(p, q)| p[..3] != q[..3])
        .count()
}

/// `<width>x<height>`, each at least one.
fn parse_extent(value: &str) -> Option<(u32, u32)> {
    let (w, h) = value.trim().split_once(['x', 'X'])?;
    let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

/// The row of the horizon line in an eye image's centre column: the run of
/// near-white texels [`Horizon`] draws it with (above 205 in every channel
/// under either eye's tint, where the lines that cross it stay below), its
/// middle row.
#[must_use]
pub fn measured_horizon_row(pixels: &[u8], width: u32, height: u32) -> Option<u32> {
    let (width, height) = (width as usize, height as usize);
    let column = width / 2;
    let rows: Vec<u32> = (0..height)
        .filter(|&row| {
            let at = (row * width + column) * 4;
            pixels
                .get(at..at + 3)
                .is_some_and(|rgb| rgb.iter().all(|&c| c > 205))
        })
        .filter_map(|row| u32::try_from(row).ok())
        .collect();
    let (first, last) = (*rows.first()?, *rows.last()?);
    // One line, not scattered texels.
    (last - first <= 8).then_some((first + last) / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_is_off_unless_asked() {
        assert_eq!(Mode::parse(None), Mode::Off);
        assert_eq!(Mode::parse(Some("")), Mode::Off);
        assert_eq!(Mode::parse(Some("0")), Mode::Off);
        assert_eq!(Mode::parse(Some("off")), Mode::Off);
        assert_eq!(Mode::parse(Some("1")), Mode::OpenXr);
        assert_eq!(Mode::parse(Some(" OpenXR ")), Mode::OpenXr);
        assert_eq!(Mode::parse(Some("stand-in")), Mode::StandIn);
        assert_eq!(Mode::parse(Some("headset please")), Mode::Off);
    }

    #[test]
    fn the_simulation_takes_the_runtimes_display_interval() {
        let ms = 1_000_000_i64;
        assert_eq!(display_interval(None, 5 * ms), None);
        assert_eq!(
            display_interval(Some(0), 11 * ms),
            Some(Duration::from_millis(11))
        );
        // Backwards, still, or a pause's gap: the window's clock instead.
        assert_eq!(display_interval(Some(11 * ms), 11 * ms), None);
        assert_eq!(display_interval(Some(11 * ms), 0), None);
        assert_eq!(display_interval(Some(0), 2_000 * ms), None);
    }

    #[test]
    fn the_horizon_is_found_in_the_centre_column() {
        let side = 64_u32;
        let mut pixels = vec![40_u8; (side * side * 4) as usize];
        for row in 30..33 {
            let at = ((row * side + side / 2) * 4) as usize;
            pixels[at..at + 3].copy_from_slice(&[240, 225, 215]);
        }
        assert_eq!(measured_horizon_row(&pixels, side, side), Some(31));
        // The control: no line, no row.
        assert_eq!(
            measured_horizon_row(&vec![40_u8; pixels.len()], side, side),
            None
        );
    }

    #[test]
    fn off_begins_nothing_and_never_leaves() {
        let mut frames = VrFrames::new(Mode::Off);
        assert!(!frames.wanted());
        assert!(frames.begin().is_none());
        assert!(!frames.leave_due());
        assert_eq!(frames.frames, 0);
        // No session: no controllers in the pad, and the window's focus
        // alone decides whether the pad is read.
        assert!(frames.hands.is_none());
        assert!(!session_focused());
        // No session, no device to share, no frame for the eyes.
        assert!(frames.window_device().is_none());
        assert_eq!(frames.eye_frame(), None);
    }

    #[test]
    fn the_stand_ins_eye_size_reads_width_by_height() {
        assert_eq!(parse_extent("2016x2240"), Some((2016, 2240)));
        assert_eq!(parse_extent(" 640 X 480 "), Some((640, 480)));
        assert_eq!(parse_extent("0x480"), None);
        assert_eq!(parse_extent("512"), None);
    }

    #[test]
    fn differing_pixels_reads_colour_not_alpha() {
        let a = [10, 20, 30, 255, 1, 2, 3, 255];
        assert_eq!(differing_pixels(&a, &a), 0);
        // Alpha alone is not a difference; a colour is.
        assert_eq!(differing_pixels(&a, &[10, 20, 30, 0, 1, 2, 4, 255]), 1);
    }
}

/// **The eyes in a flight, on the stand-in** (V3's acceptance and its cost):
/// `sig2scn1` from the remade Catapult's cockpit, the stand-in's device
/// shared with the client's hardware device as a VR flight shares the
/// session's, the eyes located by the stand-in's scripted head and placed
/// in the cockpit by [`VrFrames::eye_views`], composed side by side, and
/// copied into the stand-in's images by [`VrFrames::end`].
#[cfg(test)]
mod eye_tests {
    use super::*;
    use crate::views::View;
    use mercs_render::camera::ViewMode;
    use mercs_render::overlay::Rect;
    use mercs_render::raster::Framebuffer;

    /// A headset's per eye, as F5's tests (`views`).
    const EYE: (u32, u32) = (2016, 2240);

    /// **What an eye drawn at the origin of a frame of its own may differ
    /// in** from the same eye drawn in its half of the pair, per 100,000 of
    /// its pixels, and how many by more than [`ROUNDING_LEVELS`]: F5's
    /// tolerance (`views`' `ORIGIN_TOLERANCE` and `ORIGIN_FAR`, and the
    /// reason there: the rasteriser snaps positions 2,016 pixels apart).
    /// Measured again (50 and 8 before) when the owner's Blender pass of
    /// 2026-11-30 lowered the Catapult's dash: the second eye then showed
    /// more of the far ground over the glare shield and its centre display's
    /// map at another scale (4,238 to 4,583 pixels differ, from 2,148 to
    /// 2,466), and 11 pixels along the left display's slanted screen edge
    /// took the bezel's colour in one draw and the screen's in the other (13
    /// to 17 strong, from 2 to 4; no crack: each is one neighbour's colour).
    const ORIGIN_TOLERANCE: usize = 100;
    const ORIGIN_FAR: usize = 20;
    const ROUNDING_LEVELS: u8 = 2;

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

    /// `sig2scn1` from the remade Catapult's cockpit under `ruleset`,
    /// powered and past the start-up as the self-test's frames are, a second
    /// in (F5's flight, `views`' `stereo`).
    fn flight(
        bytes: &[u8],
        path: &str,
        ruleset: mercs_campaign::ruleset::Ruleset,
    ) -> crate::Client {
        flight_in(bytes, path, ruleset, "catapult")
    }

    /// The same from another remade `chassis`'s cockpit.
    fn flight_in(
        bytes: &[u8],
        path: &str,
        ruleset: mercs_campaign::ruleset::Ruleset,
        chassis: &str,
    ) -> crate::Client {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation;
        let arguments: Vec<String> = ["sig2scn1", "--mech", chassis].map(String::from).to_vec();
        let mut ruleset = ruleset;
        ruleset.presentation.mech_models = mercs_campaign::ruleset::MechModels::Remade;
        crate::campaign::pin_ruleset(Some(ruleset));
        let built = crate::build_mission(
            bytes,
            path,
            &arguments,
            Some(chassis.to_owned()),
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
        client
    }

    /// The mission's images, Mechs and world made resident on `device`, as
    /// the window's device holds them in a flight; the world for the GPU
    /// renderer.
    fn hold(client: &crate::Client, device: &mut Hardware) -> crate::resident_world::ResidentWorld {
        device.upload_images(&client.world.images);
        client
            .remade
            .as_ref()
            .expect("the Catapult is drawn remade")
            .upload(device)
            .expect("the device holds the remade Mechs");
        if let Some(art) = &client.hud_art {
            device
                .upload_hud_art(art)
                .expect("the device holds the HUD's art");
        }
        let floor = client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO);
        let world =
            crate::resident_world::ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
        assert!(world.upload(
            &client.world,
            floor.as_ref(),
            crate::resident_world::fan(),
            device
        ));
        world
    }

    /// **Lend `world` to the client for `draw`** under the GPU world
    /// renderer (`gpu`), and take it back after; under the CPU's the client
    /// holds none. Each device holds its own.
    fn with_world<T>(
        client: &mut crate::Client,
        world: &mut Option<crate::resident_world::ResidentWorld>,
        gpu: bool,
        draw: impl FnOnce(&crate::Client) -> T,
    ) -> T {
        client.resident_world = if gpu { world.take() } else { None };
        let out = draw(client);
        if gpu {
            *world = client.resident_world.take();
        }
        out
    }

    /// The stand-in at `extent` an eye, its device the hardware device's:
    /// the pacer, and a headless device for the two eyes side by side.
    fn shared(extent: (u32, u32), rate: f64) -> Option<(VrFrames, Hardware)> {
        let mut frames = VrFrames::new(Mode::StandIn);
        frames.stand_in = (rate, extent);
        frames.seconds = None;
        frames.shot = None;
        let adopted = frames.window_device()?;
        // **The head held at rest** (V4): the reference is the first
        // located pose, so a head read by the clock would turn every view.
        frames.pacer.as_mut()?.as_stand_in_mut()?.set_script(
            mercs_xr::session::frame_loop::HeadScript::Pose(
                mercs_xr::session::frame_loop::HeadPose::default(),
            ),
        );
        let pair = Hardware::headless_on(2 * extent.0, extent.1, adopted).ok()?;
        frames.set_adopted(true);
        assert_eq!(frames.eye_frame(), Some((2 * extent.0, extent.1)));
        Some((frames, pair))
    }

    /// **The headset's panel shows the preview studio's Mech** (ADR 0310):
    /// the panel draws the shell's frame (`Hardware::shell_view`), which the
    /// studio draws into under the interface. Instant Action's page on the
    /// stand-in (no runtime, no headset), drawn with the studio and without
    /// it (the lane left as the interface leaves it: the control): the
    /// panel's source differs in the lane by the Mech, and each eye by its
    /// picture of the panel. `MERCS_RENDER_OUT` keeps the stills:
    /// `vr-panel-source-<studio|control>.png`, `vr-eye-<studio|control>.png`.
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU"]
    fn the_headsets_panel_shows_the_studios_mech() {
        let _watch = watchdog("VR panel and the preview studio");
        let Some((mut vr, mut hardware)) = shared((640, 640), 90.) else {
            eprintln!("vr: stand-in Vulkan unavailable, skipping");
            return;
        };
        let size = (1280, 720);
        let mut pictures = Vec::new();
        for studio in [true, false] {
            let lane = crate::campaign::studio_instant_action_frame(&mut hardware, size, studio);
            let mut f = vr.begin().unwrap();
            vr.locate(&mut f);
            let panel = vr.panel(Some(&f), size).0.unwrap();
            vr.end_shell(f, Some(panel), Some(&hardware));
            let (_, eyes) = vr.stand_in_eyes().unwrap();
            let source = hardware.read_back().unwrap();
            let name = if studio { "studio" } else { "control" };
            if let Some(out) = std::env::var_os("MERCS_RENDER_OUT") {
                let out = std::path::PathBuf::from(out);
                let _ = std::fs::create_dir_all(&out);
                std::fs::write(
                    out.join(format!("vr-panel-source-{name}.png")),
                    mercs_render::png::encode_rgba(source.width, source.height, &source.colour),
                )
                .unwrap();
                let pixels: Vec<[u8; 4]> = eyes[0]
                    .chunks_exact(4)
                    .map(|p| [p[0], p[1], p[2], 255])
                    .collect();
                std::fs::write(
                    out.join(format!("vr-eye-{name}.png")),
                    mercs_render::png::encode_rgba(640, 640, &pixels),
                )
                .unwrap();
            }
            pictures.push((lane, source, eyes));
        }
        let ((lane, with, eyes_with), (_, without, eyes_without)) = (&pictures[0], &pictures[1]);
        let at = |x: u32, y: u32| (y * with.width + x) as usize;
        let in_lane = (lane[1]..lane[1] + lane[3])
            .flat_map(|y| (lane[0]..lane[0] + lane[2]).map(move |x| at(x, y)))
            .filter(|&i| with.colour[i] != without.colour[i])
            .count();
        let outside = (0..with.colour.len())
            .filter(|&i| {
                let (x, y) = (i as u32 % with.width, i as u32 / with.width);
                let inside = (lane[0]..lane[0] + lane[2]).contains(&x)
                    && (lane[1]..lane[1] + lane[3]).contains(&y);
                !inside && with.colour[i] != without.colour[i]
            })
            .count();
        let eye_differs = differing_pixels(&eyes_with[0], &eyes_without[0]);
        println!(
            "vr: the panel's source differs in the lane {lane:?} by {in_lane} pixels and outside it by {outside}; the left eye by {eye_differs}"
        );
        assert!(in_lane > 20_000, "no studio Mech in the panel's source");
        // The interface is the same page both times; what moves outside the
        // lane is only what animates by the clock between the two.
        assert!(
            outside * 20 < in_lane,
            "the frames differ outside the lane: {outside}"
        );
        assert!(
            eye_differs > 2_000,
            "the eyes do not show the Mech: {eye_differs}"
        );
    }

    #[test]
    fn vr_shell_device_loss_retires_only_a_shared_session() {
        let _watch = watchdog("VR shell device loss");
        let Some((mut vr, hardware)) = shared((64, 64), 90.) else {
            eprintln!("vr: stand-in Vulkan unavailable, skipping");
            return;
        };
        vr.set_adopted(false);
        vr.release_lost_device();
        assert!(vr.active());
        vr.set_adopted(true);
        hardware.lose_for_test("stand-in headset");
        vr.release_lost_device();
        assert!(!vr.active());
        assert!(vr.eye_frame().is_none());
        assert!(vr.begin().is_none());
        assert!(vr.window_device().is_none());
    }

    #[test]
    fn vr_shell_title_loading_flight_and_return() {
        use mercs_render::device::Device;
        let _watch = watchdog("VR shell");
        let _campaign = campaign();
        let Some((mut vr, mut hardware)) = shared((640, 640), 90.) else {
            eprintln!("vr: stand-in Vulkan unavailable, skipping");
            return;
        };
        let size = (1280, 720);
        let mut host = crate::ui::UiHost::new();
        let (paint, _, _) = crate::campaign::test_title(&mut host, size);
        let mut layer = Framebuffer::new(size.0, size.1);
        paint.paint(&mut layer);
        hardware.resize_frame(size.0, size.1);
        assert!(hardware.begin_frame([0, 0, 0, 255]).unwrap());
        hardware.frame_boundary();
        hardware.screen(&layer, crate::ui::next_revision());
        hardware.present().unwrap();

        let title = |vr: &mut VrFrames, h: &Hardware| {
            let mut f = vr.begin().unwrap();
            vr.locate(&mut f);
            let panel = vr.panel(Some(&f), size).0.unwrap();
            vr.end_shell(f, Some(panel), Some(h));
            let (_, eyes) = vr.stand_in_eyes().unwrap();
            for pixels in &eyes {
                assert!(pixels.chunks_exact(4).filter(|p| p[0] > 100).count() > 1000);
            }
            assert!(differing_pixels(&eyes[0], &eyes[1]) > 1000);
            eyes
        };
        let initial = title(&mut vr, &hardware);
        let device = vr.window_device().unwrap().device;
        let (paint, _) = host.run(size, |ctx| {
            crate::flight_loading::draw(ctx, "INSTANT ACTION")
        });
        let mut card = Framebuffer::new(size.0, size.1);
        paint.paint(&mut card);
        crate::flight_loading::first(&mut card);
        assert!(hardware.begin_frame([0, 0, 0, 255]).unwrap());
        hardware.frame_boundary();
        hardware.screen(&card, crate::ui::next_revision());
        hardware.present().unwrap();
        let expected = title(&mut vr, &hardware);
        vr.park(Some(card));
        loading_stage(crate::flight_loading::Stage::Terrain);
        let mut flight = VrFrames::resume(Mode::StandIn);
        flight
            .loading
            .as_ref()
            .unwrap()
            .presented
            .recv_timeout(Duration::from_secs(10))
            .expect("a loading frame reached both eyes");
        assert!(flight.shared_device().is_none());
        assert_eq!(flight.window_device().unwrap().device, device);
        assert!(flight.loading.is_none());
        let (_, loading) = flight.stand_in_eyes().unwrap();
        for i in 0..2 {
            // The glint and stage can change, but the card must stay in
            // the same place in each eye, with the same artwork as the shell.
            assert!(differing_pixels(&initial[i], &expected[i]) > 5000);
            assert!(differing_pixels(&loading[i], &expected[i]) < 4000);
        }
        flight.set_adopted(true);
        let mut frame = flight.begin().unwrap();
        assert!(frame.elapsed.is_none());
        flight.locate(&mut frame);
        hardware.resize_frame(1280, 640);
        assert!(hardware.begin_frame([215, 40, 100, 255]).unwrap());
        hardware.present().unwrap();
        flight.end(frame, 0, Some(&mut hardware));
        let (_, eyes) = flight.stand_in_eyes().unwrap();
        assert!(eyes.iter().all(|p| p[0] > 150 && p[1] < 80));
        flight.park(None);
        let mut returned = VrFrames::resume(Mode::StandIn);
        assert!(returned.shared_device().is_none());
        assert_eq!(returned.window_device().unwrap().device, device);
        assert!(returned.loading.is_none());
        returned.set_adopted(true);
        hardware.resize_frame(size.0, size.1);
        assert!(hardware.begin_frame([0, 0, 0, 255]).unwrap());
        hardware.frame_boundary();
        hardware.screen(&layer, crate::ui::next_revision());
        hardware.present().unwrap();
        let after = title(&mut returned, &hardware);
        assert_eq!(differing_pixels(&initial[0], &after[0]), 0);
        assert_eq!(differing_pixels(&initial[1], &after[1]), 0);
        assert_eq!(returned.frames, 4);
        returned.pacer.as_mut().unwrap().request_exit().unwrap();
        assert!(returned.begin().is_none());
        assert!(!returned.active());
        assert!(returned.eye_frame().is_none());
        println!("vr: stand-in title, flight frame and title return used the same device");
    }

    /// **Stand-in hands**: the session's controllers connected, the left
    /// stick pushed up, pointing nowhere. The stand-in session has no
    /// controllers of its own.
    struct StandInHands;

    impl continuity::HandReader for StandInHands {
        fn read(&mut self) -> mercs_xr::input::ActionSnapshot {
            use mercs_xr::input::{Action, ActionSnapshot, ActionValue};
            let mut snapshot = ActionSnapshot::connected();
            snapshot.profile = Some("/interaction_profiles/oculus/touch_controller");
            snapshot
                .set(Action::LeftStick, ActionValue::Vector2([0.0, 1.0]))
                .unwrap();
            snapshot
        }

        fn aim(&self, _: i64) -> [Option<mercs_xr::session::controllers::Ray>; 2] {
            [None; 2]
        }
    }

    /// **The hands are the VR shell's pad on every route into it**, as the
    /// campaign's loop takes them: the shell started fresh (its session and
    /// hands start after the shell's frames are made, `start` installing
    /// them, here the stand-in hands through the same `install_hands`), the
    /// flight it parks for, and the shell made again on the way back
    /// (`for_shell`). On each the pad reads the hands; once the session is
    /// gone it reads none.
    #[test]
    fn vr_shell_hands_are_the_pad_on_every_route() {
        let _watch = watchdog("VR shell hands");
        let _campaign = campaign();
        let reads_the_hands = || {
            let state = crate::pad::poll();
            state.connected && state.hands && state.left[1] > 0.9
        };
        let fresh = VrFrames::shell(Mode::StandIn);
        assert!(fresh.hands.is_none(), "a fresh shell has no hands yet");
        drop(fresh);
        let Some((mut shell, _hardware)) = shared((64, 64), 90.) else {
            eprintln!("vr: stand-in Vulkan unavailable, skipping");
            return;
        };
        shell.hands = Some(install_hands(Hands(std::rc::Rc::new(
            std::cell::RefCell::new(StandInHands),
        ))));
        let mut routes = vec![("a fresh start", reads_the_hands())];
        shell.park(None);
        let mut flight = VrFrames::resume(Mode::StandIn);
        assert!(flight.window_device().is_some());
        routes.push(("the flight from it", reads_the_hands()));
        flight.park(None);
        let mut returned = VrFrames::shell(Mode::StandIn);
        assert!(returned.window_device().is_some());
        routes.push(("back from the flight", reads_the_hands()));
        println!("vr: the pad reads the hands: {routes:?}");
        assert!(routes.iter().all(|(_, hands)| *hands), "{routes:?}");
        returned.pacer.as_mut().unwrap().request_exit().unwrap();
        assert!(returned.begin().is_none());
        assert!(!returned.active());
        assert!(!reads_the_hands(), "the hands go with the session");
    }

    /// **When the stand-in's scripted head is read**, seconds into its
    /// swing: at rest, looking straight ahead, so every frame of the test
    /// sees the same eyes to the bit.
    ///
    /// The stand-in placed its head by the wall clock since it was made
    /// (`StandIn::locate`, V2's swing), and under V3 a turned head changed no
    /// eye's view, only its rounding: each eye was placed about the head
    /// between the two ([`views::eye_views`]), so the turn cancelled to
    /// within about 10⁻⁸. (Under V4 a turned head turns the view, so
    /// [`shared`] holds the stand-in's head still and the reference, its
    /// first located pose, is at rest.) That was enough to move one edge on
    /// the wall to the left, a column 140 pixels long lying across pixel
    /// centres in eye 1, to the other side of them in one of the two
    /// renders compared (the single view's, at the frame's origin, against
    /// the eye's, 2,016 pixels in). Read by the clock, the head reached this
    /// test's frames
    /// 1.3 to 1.5 seconds in, as long as the flight's set-up took, and
    /// about a third of the swing's poses flip that edge: 142 pixels by
    /// more than [`ROUNDING_LEVELS`] instead of 4, against [`ORIGIN_FAR`]'s
    /// 8. The test passed or failed by how long the machine took to get
    /// there, on V3's own branch as on the merge.
    const HEAD_AT_SECONDS: f64 = 0.0;

    /// One VR frame of the flight: begun, the eyes located, their views
    /// composed into `pair` with the tail, and the eyes copied. The views,
    /// and the frame as composed. The eyes are the stand-in head's at
    /// [`HEAD_AT_SECONDS`], not at the frame's clock.
    fn vr_frame(
        frames: &mut VrFrames,
        pair: &mut Hardware,
        client: &crate::Client,
        layer: &mut Framebuffer,
    ) -> ([View; EYES], Framebuffer) {
        let mut frame = frames.begin().expect("the stand-in begins a frame");
        frames.locate(&mut frame);
        assert!(frame.views.is_some(), "the stand-in locates the eyes");
        let (eye_w, eye_h) = frames.stand_in.1;
        frame.views = Some(StandIn::head_with_aspect(
            HEAD_AT_SECONDS,
            eye_w as f32 / eye_h as f32,
        ));
        let head = client.head_frames(ViewMode::Cockpit, frames.head_settings());
        let views = frames
            .eye_views(&frame, &head, client.drawn_interior(), pair.size())
            .expect("the eyes' views");
        let drawn = crate::compose_hardware_views(
            pair,
            client,
            ViewMode::Cockpit,
            None,
            layer,
            Some(&views),
        )
        .expect("the frame composes");
        assert!(drawn.is_some(), "the frame was drawn");
        let composed = pair.read_back().expect("the frame reads back");
        frames.end(frame, 0, Some(pair));
        (views, composed)
    }

    /// A frame drawn for `views` alone through the same path, read back.
    fn drawn_for(
        device: &mut Hardware,
        client: &crate::Client,
        layer: &mut Framebuffer,
        views: &[View],
    ) -> Framebuffer {
        crate::compose_hardware_views(device, client, ViewMode::Cockpit, None, layer, Some(views))
            .expect("the frame composes")
            .expect("the frame was drawn");
        device.read_back().expect("the frame reads back")
    }

    /// `rect` of `frame` as RGBA bytes, rows top first.
    fn crop(frame: &Framebuffer, rect: Rect) -> Vec<u8> {
        let mut out = Vec::with_capacity((rect.width * rect.height * 4) as usize);
        for y in rect.y..rect.y + rect.height {
            let row = y as usize * frame.width as usize;
            for x in rect.x..rect.x + rect.width {
                out.extend_from_slice(&frame.colour[row + x as usize]);
            }
        }
        out
    }

    /// How two RGBA images of one size differ: pixels at all, the most
    /// levels in a channel, and pixels by more than [`ROUNDING_LEVELS`].
    fn compared(a: &[u8], b: &[u8]) -> (usize, u8, usize) {
        assert_eq!(a.len(), b.len());
        let (mut differ, mut worst, mut far) = (0, 0, 0);
        for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
            let most = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0);
            if most > 0 {
                differ += 1;
                worst = worst.max(most);
                far += usize::from(most > ROUNDING_LEVELS);
            }
        }
        (differ, worst, far)
    }

    /// Error mass, measured in max-channel byte levels per pixel. Capping
    /// at two keeps the inherited edge exceptions under their separate bound.
    /// The budget is the old count budget times its existing two-level
    /// rounding allowance, not a new count fitted to the current screenshot.
    #[derive(Debug)]
    struct SoftOrigin {
        mass: usize,
        far: usize,
        new_far: usize,
        amplified_far: usize,
    }

    impl SoftOrigin {
        fn within(&self, budget: usize) -> bool {
            self.mass <= budget
                && self.far <= ORIGIN_FAR
                && self.new_far == 0
                && self.amplified_far == 0
        }
    }

    fn origin_deltas(a: &[u8], b: &[u8]) -> Vec<u8> {
        assert_eq!(a.len(), b.len());
        a.chunks_exact(4)
            .zip(b.chunks_exact(4))
            .map(|(p, q)| (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0))
            .collect()
    }

    fn soft_origin(deltas: &[u8], legacy: &[u8]) -> SoftOrigin {
        assert_eq!(deltas.len(), legacy.len(), "the same origin fixture extent");
        let mut result = SoftOrigin {
            mass: 0,
            far: 0,
            new_far: 0,
            amplified_far: 0,
        };
        for (&d, &old) in deltas.iter().zip(legacy) {
            result.mass += usize::from(d.min(ROUNDING_LEVELS));
            if d > ROUNDING_LEVELS {
                result.far += 1;
                result.new_far += usize::from(old <= ROUNDING_LEVELS);
                result.amplified_far += usize::from(d > old.saturating_add(ROUNDING_LEVELS));
            }
        }
        result
    }

    #[test]
    fn soft_origin_guard_rejects_mass_new_edges_and_amplification() {
        // Two two-level rounding pixels and four one-level pixels use the
        // same inherited worst-case mass; broad one-level drift does not.
        assert!(soft_origin(&[2, 2, 0, 0], &[0; 4]).within(4));
        assert!(soft_origin(&[1; 4], &[0; 4]).within(4));
        assert!(!soft_origin(&[1; 5], &[0; 5]).within(4));
        assert!(!soft_origin(&[3, 0], &[0; 2]).within(100));
        assert!(soft_origin(&[6, 0], &[4, 0]).within(100));
        assert!(!soft_origin(&[7, 0], &[4, 0]).within(100));
        assert!(!soft_origin(&[4; ORIGIN_FAR + 1], &[4; ORIGIN_FAR + 1]).within(100));
        assert_eq!(
            usize::from(ROUNDING_LEVELS) * (ORIGIN_TOLERANCE * 4_515_840 / 100_000),
            9030
        );
    }

    /// **The stand-in's two eyes are each eye drawn alone** (V3's
    /// acceptance), under both presets and both world renderers, at a
    /// headset's per-eye size, 2016x2240: the stand-in's scripted head, its
    /// eyes 64 mm apart, read at rest ([`HEAD_AT_SECONDS`]), each placed in
    /// the cockpit about the untracked cockpit eye.
    ///
    /// - **The copy**: each eye's image in the stand-in is its rectangle of
    ///   the frame composed for both, in every pixel, the HUD included.
    /// - **Each eye alone**: with the HUD off (it spans the frame until V5
    ///   floats it, so it is not an eye's), each eye's image is the eye
    ///   drawn alone in its own rectangle of the frame in every pixel, and
    ///   the eye drawn alone at the origin of a frame of its own, a
    ///   single-view render of its camera, within F5's tolerance.
    /// - **The cockpit**: the interior is drawn and the dash's screens are
    ///   in view.
    /// - **The control**: the two eyes differ from each other.
    ///
    /// Legacy fog is pinned at 50000 units with the unchanged count bound.
    /// Enhanced soft fog is pinned at 75000: it keeps exact copies, the
    /// existing strong-error cap and the old worst-case two-level rounding
    /// mass, and permits no new strong-error sites versus the legacy render.
    /// All renderers finish before numeric verdicts are asserted.
    /// `MERCS_VIEWS_OUT=<folder>` writes distinct legacy/soft eye images.
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU"]
    fn the_stand_ins_eyes_are_each_eye_drawn_alone() {
        use mercs_campaign::ruleset::Ruleset;
        // The cockpit's shadow tiles held to 2 degrees (the owner's default
        // everywhere since 2026-12-03, `MERCS_COCKPIT_SHADOW_HOLD`) keep the
        // tile a light drew when it last turned that far. An eye of the
        // stereo frame and the same camera in a frame of its own have each
        // their own history of draws, so a held tile can differ between them
        // (classic-legacy's second eye under the CPU's world: 21 pixels over
        // two levels where 20 are allowed). This test compares the two, so
        // every tile is drawn for the frame it is read in.
        let mut env = crate::test_switches::Environment::hold();
        env.set("MERCS_COCKPIT_SHADOW_HOLD", "off");
        // The archive Mechs' paint is the `surface` blend by default since
        // 2026-12-11 (ADR 0265's second amendment). sig2's distant archive
        // Mech has one pixel (1012, 1136 of the second eye) that already
        // differed by 7 levels between the stereo frame and a frame of its
        // own under the legacy fog; the blend's stronger contrast takes the
        // same pixel to 10 under the soft fog, one amplified site where none
        // is allowed, in both renderers (seen in the archive suites' run of
        // that morning, and gone with the lever back: 16 and 14 far sites,
        // none amplified). No new site appears. The eyes' geometry is what
        // this test checks, so it holds the paint its budgets were measured
        // with.
        env.set(crate::archive_paint::LEVER, crate::archive_paint::ARCHIVE);
        // Each device asks for the dash's radar map itself, and the map is
        // drawn on a thread: the second device's first frames would have the
        // radar without its contours (70,703 pixels of an eye, all on the
        // centre display), for as long as the machine took to draw it.
        let _maps = crate::radar_map::wait_on_this_thread();
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let out = std::env::var("MERCS_VIEWS_OUT").ok();
        let (eye_w, eye_h) = EYE;
        let pixels = (eye_w * eye_h) as usize;
        let count_budget = ORIGIN_TOLERANCE * pixels / 100_000;
        let mass_budget = usize::from(ROUNDING_LEVELS) * count_budget;
        let mut legacy_errors = vec![Vec::<u8>::new(); 4];
        let mut outcomes = Vec::new();
        for (preset, ruleset, distance, soft) in [
            ("enhanced-legacy", Ruleset::ENHANCED, 50_000.0, false),
            ("enhanced-soft", Ruleset::ENHANCED, 75_000.0, true),
            ("classic-legacy", Ruleset::CLASSIC, 50_000.0, false),
        ] {
            let _watchdog = watchdog("the_stand_ins_eyes_are_each_eye_drawn_alone");
            // The budgets were measured with sig2's power plant where the
            // archive places it. W10's settled footing (RULE 31) lowers it
            // 1.42 m, which takes one edge pixel of a cooling tower past the
            // soft origin's rounding in the CPU world's second eye (`new_far`
            // 1): the eyes' geometry is what this test checks, so it holds
            // the authored footing.
            let mut ruleset = ruleset;
            ruleset.rules.structure_footing = mercs_campaign::ruleset::StructureFooting::Authored;
            let mut client = flight(&bytes, &path, ruleset);
            // Fixture-local pin, without mutating process-global environment.
            // Preserve the legacy F5 bound and test the new fog separately.
            client.reach.fog.as_mut().expect("sig2 authors fog").0 = distance;
            // And the line the fixture was written for, whatever N11's
            // Enhanced curve defaults to.
            client.reach.curve = mercs_render::raster::FogCurve::Linear;
            println!("vr: {preset}: explicit fixture fog distance {distance}");
            let Some((mut frames, mut pair)) = shared(EYE, 1000.0) else {
                eprintln!("no stand-in device; skipped");
                return;
            };
            let Ok(mut alone) = Hardware::headless(eye_w, eye_h) else {
                eprintln!("no hardware device; skipped");
                return;
            };
            let mut held = Some(hold(&client, &mut pair));
            let mut held_alone = Some(hold(&client, &mut alone));
            assert!(
                mercs_render::device::Device::holds_interior(&pair),
                "the interior is drawn"
            );
            let mut layer = Framebuffer::new(1, 1);
            for (renderer_index, (renderer, gpu)) in
                [("cpu", false), ("gpu", true)].into_iter().enumerate()
            {
                // The copy, the HUD drawn.
                client.hud_off = false;
                let (_, composed) = with_world(&mut client, &mut held, gpu, |client| {
                    vr_frame(&mut frames, &mut pair, client, &mut layer)
                });
                assert!(
                    client.displays_in_view.get(),
                    "the dash's screens are in view"
                );
                let ((w, h), eyes) = frames.stand_in_eyes().expect("the eyes read back");
                assert_eq!((w, h), EYE);
                let rects = views::side_by_side(w, h);
                for (k, eye) in eyes.iter().enumerate() {
                    let copied = differing_pixels(eye, &crop(&composed, rects[k]));
                    println!(
                        "vr: {preset}, {renderer} world, eye {k}: {copied} pixels differ from its rectangle of the frame (the HUD drawn)"
                    );
                    outcomes.push((
                        format!("{preset}, {renderer} world, eye {k}, copy: {copied}"),
                        copied == 0,
                    ));
                }
                // Each eye against a single view of its camera, the HUD off.
                client.hud_off = true;
                let (views, _) = with_world(&mut client, &mut held, gpu, |client| {
                    vr_frame(&mut frames, &mut pair, client, &mut layer)
                });
                let (_, eyes) = frames.stand_in_eyes().expect("the eyes read back");
                let mut verdicts = Vec::new();
                for (k, eye) in eyes.iter().enumerate() {
                    let shifted = with_world(&mut client, &mut held, gpu, |client| {
                        drawn_for(&mut pair, client, &mut layer, &views[k..=k])
                    });
                    let exact = differing_pixels(eye, &crop(&shifted, rects[k]));
                    let single = View {
                        rect: Rect::new(0, 0, eye_w as i32, eye_h as i32),
                        ..views[k]
                    };
                    let own = with_world(&mut client, &mut held_alone, gpu, |client| {
                        drawn_for(&mut alone, client, &mut layer, &[single])
                    });
                    let own_bytes = crop(&own, single.rect);
                    let (differ, worst, far) = compared(eye, &own_bytes);
                    println!(
                        "vr: {preset}, {renderer} world, eye {k}: {exact} pixels differ from the eye drawn alone in its rectangle; \
                         {differ} of {pixels} from a single-view render of its camera in a frame of its own, at most {worst} levels, \
                         {far} by more than {ROUNDING_LEVELS}"
                    );
                    if let Some(folder) = &out {
                        let _ = std::fs::create_dir_all(folder);
                        let write = |name: String, bytes: &[u8]| {
                            let texels: Vec<[u8; 4]> = bytes
                                .chunks_exact(4)
                                .map(|t| [t[0], t[1], t[2], t[3]])
                                .collect();
                            let png = mercs_render::png::encode_rgba(eye_w, eye_h, &texels);
                            std::fs::write(std::path::Path::new(folder).join(name), png)
                                .expect("the image writes");
                        };
                        write(format!("{preset}-{renderer}-eye{k}-stand-in.png"), eye);
                        write(format!("{preset}-{renderer}-eye{k}-single.png"), &own_bytes);
                    }
                    let deltas = origin_deltas(eye, &own_bytes);
                    let slot = renderer_index * EYES + k;
                    let origin_ok = if soft {
                        let quality = soft_origin(&deltas, &legacy_errors[slot]);
                        println!(
                            "vr: {preset}, {renderer} world, eye {k}: soft origin {quality:?}; \
                             mass budget {mass_budget}; historical count {differ}/{count_budget}, overrun {} (diagnostic)",
                            differ.saturating_sub(count_budget)
                        );
                        quality.within(mass_budget)
                    } else {
                        if preset == "enhanced-legacy" {
                            legacy_errors[slot] = deltas;
                        }
                        differ <= count_budget && far <= ORIGIN_FAR
                    };
                    verdicts.push((k, exact, differ, far, origin_ok));
                }
                let parallax = differing_pixels(&eyes[0], &eyes[1]);
                println!("vr: {preset}, {renderer} world: the eyes differ in {parallax} pixels");
                for (k, exact, differ, far, origin_ok) in verdicts {
                    outcomes.push((
                        format!("{preset}, {renderer} world, eye {k}, in its rectangle: {exact}"),
                        exact == 0,
                    ));
                    outcomes.push((
                        format!("{preset}, {renderer} world, eye {k}, origin: {differ} differ, {far} far"),
                        origin_ok,
                    ));
                }
                outcomes.push((
                    format!("{preset}, {renderer} world, parallax control: {parallax}"),
                    parallax > pixels / 100,
                ));
            }
        }
        // A CPU origin diagnostic must not prevent the GPU case rendering.
        let failures: Vec<_> = outcomes.into_iter().filter(|(_, ok)| !ok).collect();
        assert!(failures.is_empty(), "eye comparison failures: {failures:?}");
    }

    /// **The stand-in's two eyes see one remade sky** (T5, "at infinity"):
    /// `sig2scn1`'s cockpit drawn for the stand-in's eyes (one orientation,
    /// one lens, 64 mm apart) with the original's backdrop and then with the
    /// remade sky; the sky is the pixels the remade sky changed, and over the
    /// pixels that are sky in both eyes the two eyes agree in all but at most
    /// two in a hundred thousand (shells blended over a far world face keep
    /// the world's parallax), under both world renderers. The original's dome, 184,518 units out at
    /// its ring, is printed over the same pixels for comparison.
    ///
    /// **The sky alone**: the world's translucent puffs are left out, as
    /// `MERCS_PLUMES=off` and `MERCS_ATMOSPHERICS=off` leave them out. Since
    /// item 9's plumes (`e8721aa2`) sig2's two cooling towers smoke into the
    /// sky on both world renderers, and since the atmospherics (`d79386a6`)
    /// the GPU world draws its puffs there too; a puff stands at a finite
    /// distance, so the eyes see it a fraction of a pixel apart, and every
    /// pixel it covers over the sky is a sky pixel that differs by a level
    /// or three: 4,753 of 212,876 on the CPU world, 15,126 on the GPU's
    /// (3,960 of them the atmospherics'), against 1 and 2 with both left out
    /// (2026-11-14). That parallax is the world's, which the test does not
    /// measure. `remade-sky-<renderer>-differ.png` beside the eyes in
    /// `MERCS_VIEWS_OUT` marks the sky pixels (blue) and those that differ
    /// (magenta).
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU"]
    fn the_stand_ins_eyes_see_one_remade_sky() {
        use mercs_campaign::ruleset::Ruleset;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let out = std::env::var("MERCS_VIEWS_OUT").ok();
        let _watchdog = watchdog("the_stand_ins_eyes_see_one_remade_sky");
        // The sky is the pixels two draws differ in: the dash's radar map,
        // drawn on a thread, must not arrive between them.
        let _maps = crate::radar_map::wait_on_this_thread();
        let mut client = flight(&bytes, &path, Ruleset::ENHANCED);
        client.plumes = crate::plumes::Plumes::default();
        client.atmospherics = crate::atmospherics::Atmospherics::new(false);
        let extent = (768, 768);
        let Some((mut frames, mut pair)) = shared(extent, 1000.0) else {
            eprintln!("no stand-in device; skipped");
            return;
        };
        let mut held = Some(hold(&client, &mut pair));
        let mut layer = Framebuffer::new(1, 1);
        client.hud_off = true;
        let remade = crate::sky_remade::RemadeSky::build(&client.world, 1)
            .expect("sig2scn1's dome is remade");
        for (renderer, gpu) in [("cpu", false), ("gpu", true)] {
            let mut eyes_of = |client: &mut crate::Client| {
                with_world(client, &mut held, gpu, |client| {
                    vr_frame(&mut frames, &mut pair, client, &mut layer)
                });
                frames.stand_in_eyes().expect("the eyes read back").1
            };
            client.remade_sky = None;
            let original = eyes_of(&mut client);
            client.remade_sky = Some(remade.clone());
            let skied = eyes_of(&mut client);
            client.remade_sky = None;
            fn texel(eye: &[u8], i: usize) -> &[u8] {
                &eye[i * 4..i * 4 + 4]
            }
            let pixels = (extent.0 * extent.1) as usize;
            let sky = |k: usize, i: usize| texel(&skied[k], i) != texel(&original[k], i);
            let both: Vec<usize> = (0..pixels).filter(|&i| sky(0, i) && sky(1, i)).collect();
            let differ = both
                .iter()
                .filter(|&&i| texel(&skied[0], i) != texel(&skied[1], i))
                .count();
            let differ_original = both
                .iter()
                .filter(|&&i| texel(&original[0], i) != texel(&original[1], i))
                .count();
            let parallax = differing_pixels(&skied[0], &skied[1]);
            println!(
                "vr: remade sky, {renderer} world: {} pixels are sky in both eyes; \
                 the eyes differ in {differ} of them (the original's dome in {differ_original}); \
                 in {parallax} of {pixels} over the whole eye",
                both.len()
            );
            if let Some(folder) = &out {
                let _ = std::fs::create_dir_all(folder);
                for (k, eye) in skied.iter().enumerate() {
                    let texels: Vec<[u8; 4]> = eye
                        .chunks_exact(4)
                        .map(|t| [t[0], t[1], t[2], t[3]])
                        .collect();
                    let png = mercs_render::png::encode_rgba(extent.0, extent.1, &texels);
                    std::fs::write(
                        std::path::Path::new(folder)
                            .join(format!("remade-sky-{renderer}-eye{k}.png")),
                        png,
                    )
                    .expect("the image writes");
                }
                // Where the sky is and where the eyes differ over it: the
                // first eye dimmed, its sky pixels blue, those that differ
                // magenta.
                let mut mask: Vec<[u8; 4]> = skied[0]
                    .chunks_exact(4)
                    .map(|t| [t[0] / 3, t[1] / 3, t[2] / 3, 255])
                    .collect();
                for &i in &both {
                    mask[i] = if texel(&skied[0], i) == texel(&skied[1], i) {
                        [0, 0, 160, 255]
                    } else {
                        [255, 0, 255, 255]
                    };
                }
                let png = mercs_render::png::encode_rgba(extent.0, extent.1, &mask);
                std::fs::write(
                    std::path::Path::new(folder).join(format!("remade-sky-{renderer}-differ.png")),
                    png,
                )
                .expect("the image writes");
            }
            assert!(both.len() > pixels / 10, "the sky is in view");
            // The sky the frame shows where the world left it clear is one
            // sky to the pixel; where the dome's shells are blended over a
            // world face beyond them (the original's depths, `hardware::sky`),
            // the world behind them keeps its own parallax, so a pixel or two
            // in a hundred thousand may differ.
            assert!(
                differ * 100_000 <= both.len() * 2,
                "{renderer} world: one sky in both eyes, {differ} differ"
            );
            assert!(
                differ * 1_000 < differ_original.max(1),
                "{renderer} world: the remade sky against the original's dome"
            );
            assert!(
                parallax > 0,
                "the control: the cockpit differs between the eyes"
            );
        }
    }

    /// **What a VR frame costs on the stand-in** (V3's measurement): the
    /// flight's frame for the headset, the two eyes composed side by side
    /// with the HUD's tail and copied into the stand-in's images, against
    /// one eye's single view composed alone in a frame of its own, the
    /// desktop's frame at the eye's size, alternated in one process so both
    /// see the machine's same load: twelve rounds of twenty frames of each
    /// after ten to warm, per eye size (`MERCS_VR_COST_EYES`, by default the
    /// stand-in's 512 square and a headset's 2016x2240), preset and world
    /// renderer. Per frame, the CPU's time to compose, submit and copy, and
    /// the time until the device is idle after it. The flight stands still,
    /// so the dash's screens redraw nothing. Prints the medians.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU; a measurement: run alone with --nocapture"]
    fn a_stand_in_vr_frame_costs() {
        use mercs_campaign::ruleset::Ruleset;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let sizes: Vec<(u32, u32)> = std::env::var("MERCS_VR_COST_EYES")
            .ok()
            .map(|v| v.split(',').filter_map(parse_extent).collect())
            .unwrap_or_else(|| vec![(STAND_IN_SIDE, STAND_IN_SIDE), EYE]);
        for &(eye_w, eye_h) in &sizes {
            for (preset, ruleset) in [
                ("enhanced", Ruleset::ENHANCED),
                ("classic", Ruleset::CLASSIC),
            ] {
                let mut client = flight(&bytes, &path, ruleset);
                // The stand-in never waits: the frames are measured, not
                // paced.
                let Some((mut frames, mut pair)) = shared((eye_w, eye_h), 100_000.0) else {
                    eprintln!("no stand-in device; skipped");
                    return;
                };
                let Ok(mut alone) = Hardware::headless(eye_w, eye_h) else {
                    eprintln!("no hardware device; skipped");
                    return;
                };
                let mut held = Some(hold(&client, &mut pair));
                let mut held_alone = Some(hold(&client, &mut alone));
                let mut layer = Framebuffer::new(1, 1);
                for renderer in ["cpu", "gpu"] {
                    let _watchdog = watchdog("a_stand_in_vr_frame_costs");
                    let gpu = renderer == "gpu";
                    // Milliseconds: composing and submitting (and copying),
                    // and until idle.
                    let mut times: [(Vec<f64>, Vec<f64>); 2] = Default::default();
                    for round in 0..13 {
                        for (k, sums) in times.iter_mut().enumerate() {
                            for _ in 0..if round == 0 { 10 } else { 20 } {
                                let (began, composed) = if k == 0 {
                                    with_world(&mut client, &mut held_alone, gpu, |client| {
                                        let single = View::desktop(
                                            (eye_w, eye_h),
                                            client.placement(ViewMode::Cockpit).forward(),
                                            client.fov_y(ViewMode::Cockpit),
                                        );
                                        let began = std::time::Instant::now();
                                        crate::compose_hardware_views(
                                            &mut alone,
                                            client,
                                            ViewMode::Cockpit,
                                            None,
                                            &mut layer,
                                            Some(&[single]),
                                        )
                                        .expect("the frame composes");
                                        let composed = began.elapsed().as_secs_f64() * 1e3;
                                        alone.wait().expect("the device finishes");
                                        (began, composed)
                                    })
                                } else {
                                    with_world(&mut client, &mut held, gpu, |client| {
                                        let mut frame =
                                            frames.begin().expect("the stand-in begins a frame");
                                        let began = std::time::Instant::now();
                                        frames.locate(&mut frame);
                                        let head = client
                                            .head_frames(ViewMode::Cockpit, frames.head_settings());
                                        let views = frames
                                            .eye_views(
                                                &frame,
                                                &head,
                                                client.drawn_interior(),
                                                pair.size(),
                                            )
                                            .expect("the eyes' views");
                                        crate::compose_hardware_views(
                                            &mut pair,
                                            client,
                                            ViewMode::Cockpit,
                                            None,
                                            &mut layer,
                                            Some(&views),
                                        )
                                        .expect("the frame composes");
                                        frames.end(frame, 0, Some(&mut pair));
                                        let composed = began.elapsed().as_secs_f64() * 1e3;
                                        pair.wait().expect("the device finishes");
                                        (began, composed)
                                    })
                                };
                                let idle = began.elapsed().as_secs_f64() * 1e3;
                                if round > 0 {
                                    sums.0.push(composed);
                                    sums.1.push(idle);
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
                        "vr: {preset}, {renderer} world, {eye_w}x{eye_h} an eye, median of 240 frames: \
                         one eye alone {c1:.2} ms composed, {i1:.2} ms to idle; the VR frame (two eyes, \
                         the HUD's tail, the copy) {c2:.2} ms composed ({:.2}x), {i2:.2} ms to idle ({:.2}x); \
                         the budget at 90 Hz 11.11 ms",
                        c2 / c1,
                        i2 / i1
                    );
                    assert!(c1 > 0.0 && c2 > 0.0);
                }
            }
        }
    }

    // ---- V4: the head in the cockpit -------------------------------------

    use crate::vr_head;
    use mercs_render::math::Vec3;
    use mercs_xr::session::frame_loop::{HeadPose, HeadScript};

    /// **The poses V4 is measured at**: ahead, turned 45 and 90 degrees
    /// left, pitched 35 down to the dash, rolled 20 right, leaned 15 cm
    /// forward and 5 down, and turned 90 right leaning 10 left (the
    /// stand-in's tour).
    const POSES: [(&str, HeadPose); 7] = [
        ("ahead", mercs_xr::session::frame_loop::TOUR[0]),
        ("left-45", mercs_xr::session::frame_loop::TOUR[1]),
        ("left-90", mercs_xr::session::frame_loop::TOUR[2]),
        ("down-35", mercs_xr::session::frame_loop::TOUR[3]),
        ("lean", mercs_xr::session::frame_loop::TOUR[4]),
        ("roll-20", mercs_xr::session::frame_loop::TOUR[5]),
        ("right-90-lean", mercs_xr::session::frame_loop::TOUR[6]),
    ];

    /// The stand-in's head held at `pose` from the next frame.
    fn hold_head(frames: &mut VrFrames, pose: HeadPose) {
        frames
            .pacer
            .as_mut()
            .and_then(|pacer| pacer.as_stand_in_mut())
            .expect("the stand-in")
            .set_script(HeadScript::Pose(pose));
    }

    /// One VR frame at the stand-in's own located pose (no override): the
    /// views, and each eye's image as the stand-in holds it.
    fn posed_frame(
        frames: &mut VrFrames,
        pair: &mut Hardware,
        client: &crate::Client,
        layer: &mut Framebuffer,
    ) -> ([View; EYES], [Vec<u8>; EYES]) {
        let mut frame = frames.begin().expect("the stand-in begins a frame");
        frames.locate(&mut frame);
        let head = client.head_frames(ViewMode::Cockpit, frames.head_settings());
        let views = frames
            .eye_views(&frame, &head, client.drawn_interior(), pair.size())
            .expect("the eyes' views");
        crate::compose_hardware_views(pair, client, ViewMode::Cockpit, None, layer, Some(&views))
            .expect("the frame composes")
            .expect("the frame was drawn");
        frames.end(frame, 0, Some(pair));
        let (_, eyes) = frames.stand_in_eyes().expect("the eyes read back");
        (views, eyes)
    }

    /// **A camera turned as a head is, built apart from `vr_head`**: the
    /// frame's axes from `look_along`'s rule, the head's turn as rotation
    /// matrices (yaw about up, pitch about right, roll about forward) where
    /// `vr_head` composes quaternions, the eye `x` metres along the turned
    /// head's right from its middle at `pose.position`.
    fn turned_camera(frame: &vr_head::Frame, pose: HeadPose, x: f32) -> (Vec3, Vec3, Vec3) {
        let ahead = frame.forward.normalised();
        let right = ahead.cross(frame.up).normalised();
        let up = right.cross(ahead);
        let (sy, cy) = pose.yaw_degrees.to_radians().sin_cos();
        let (sp, cp) = pose.pitch_degrees.to_radians().sin_cos();
        let (sr, cr) = pose.roll_degrees.to_radians().sin_cos();
        // Columns of R = Ry(yaw) Rx(pitch) Rz(-roll), in the head's space
        // (+X right, +Y up, +Z back).
        let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
        let rx = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
        let rz = [[cr, sr, 0.0], [-sr, cr, 0.0], [0.0, 0.0, 1.0]];
        let mul = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| -> [[f32; 3]; 3] {
            std::array::from_fn(|r| {
                std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum())
            })
        };
        let r = mul(mul(ry, rx), rz);
        let apply = |v: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|i| (0..3).map(|k| r[i][k] * v[k]).sum())
        };
        let world = |v: [f32; 3]| {
            Vec3::new(
                right.x * v[0] + up.x * v[1] - ahead.x * v[2],
                right.y * v[0] + up.y * v[1] - ahead.y * v[2],
                right.z * v[0] + up.z * v[1] - ahead.z * v[2],
            )
        };
        let side = apply([x, 0.0, 0.0]);
        let place: [f32; 3] = std::array::from_fn(|i| (pose.position[i] + side[i]) * 100.0);
        let at = world(place);
        (
            world(apply([0.0, 0.0, -1.0])),
            world(apply([0.0, 1.0, 0.0])),
            Vec3::new(
                frame.offset.x + at.x,
                frame.offset.y + at.y,
                frame.offset.z + at.z,
            ),
        )
    }

    /// **The world stays put as the head turns** (V4's acceptance): the
    /// stand-in's head held at each of [`POSES`] in turn, `sig2scn1` from
    /// the remade Catapult's cockpit at a headset's per-eye size, both
    /// presets and both world renderers, the HUD off (the owner's answer
    /// 11). Each eye's image is
    ///
    /// - **its own camera drawn alone in its rectangle**, in every pixel
    ///   (and at the origin of a frame of its own, printed: F5's rounding
    ///   of a rectangle 2,016 pixels in, which a turned head's nearer walls
    ///   raise to about 5,000 pixels by a level or two in the right eye);
    /// - **a world-locked camera built apart** ([`turned_camera`]: the
    ///   cockpit's still frame turned as the head is, by rotation matrices)
    ///   drawn alone, within a rounding tolerance: the two cameras agree to
    ///   about 10⁻⁷, which moves a few edges and glyphs across pixel
    ///   centres (at most 0.1% of the pixels by more than two levels) and
    ///   rounds up to 2% of the pixels' interpolated varyings a level or two
    ///   the other way.
    ///
    /// **The control**: V3's composition, the head's own turn divided back
    /// out, draws the 45 and 90 degree poses as the pose ahead, far from the
    /// eye. The head never reaches the simulation: its tick and the
    /// effects' viewer are the same after every pose. `MERCS_VIEWS_OUT`
    /// writes each eye.
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU"]
    fn the_world_stays_put_as_the_head_turns() {
        use mercs_campaign::ruleset::Ruleset;
        // The far cascade every other frame (the owner's Q74 default) keeps
        // the last frame's layer, a frame behind as the head turns; this test
        // compares each eye with its own camera, so every frame draws its own.
        let mut env = crate::test_switches::Environment::hold();
        env.set("MERCS_SHADOW_REFRESH", "1");
        // And the dash's radar map waited for: drawn on a thread, it would
        // arrive between the frames compared.
        let _maps = crate::radar_map::wait_on_this_thread();
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let out = std::env::var("MERCS_VIEWS_OUT").ok();
        let (eye_w, eye_h) = EYE;
        let pixels = (eye_w * eye_h) as usize;
        for (preset, ruleset) in [
            ("enhanced", Ruleset::ENHANCED),
            ("classic", Ruleset::CLASSIC),
        ] {
            let mut client = flight(&bytes, &path, ruleset);
            client.hud_off = true;
            let Some((mut frames, mut pair)) = shared(EYE, 1000.0) else {
                eprintln!("no stand-in device; skipped");
                return;
            };
            let Ok(mut alone) = Hardware::headless(eye_w, eye_h) else {
                eprintln!("no hardware device; skipped");
                return;
            };
            let mut held = Some(hold(&client, &mut pair));
            let mut held_alone = Some(hold(&client, &mut alone));
            let mut layer = Framebuffer::new(1, 1);
            let tick = client.runtime.tick;
            for (renderer, gpu) in [("cpu", false), ("gpu", true)] {
                let _watchdog = watchdog("the_world_stays_put_as_the_head_turns");
                let mut ahead: Option<[Vec<u8>; EYES]> = None;
                for (name, pose) in POSES {
                    hold_head(&mut frames, pose);
                    let (views, eyes) = with_world(&mut client, &mut held, gpu, |client| {
                        posed_frame(&mut frames, &mut pair, client, &mut layer)
                    });
                    assert_eq!(
                        frames.head.recentres,
                        [1, 0, 0, 0, 0, 0],
                        "recentred once, at the first pose"
                    );
                    let head = client.head_frames(ViewMode::Cockpit, frames.head_settings());
                    let mut verdicts = Vec::new();
                    for (k, eye) in eyes.iter().enumerate() {
                        let own = View {
                            rect: Rect::new(0, 0, eye_w as i32, eye_h as i32),
                            ..views[k]
                        };
                        let (forward, up, offset) =
                            turned_camera(&head.world, pose, [-0.032, 0.032][k]);
                        let apart = View {
                            forward,
                            up,
                            offset,
                            cockpit: Some(views::Aim {
                                forward,
                                up,
                                offset,
                                near: vr_head::VR_COCKPIT_NEAR,
                            }),
                            ..own
                        };
                        // How far apart the two cameras are: their forwards'
                        // and ups' angles, and their eyes, in world units.
                        let angle = forward
                            .normalised()
                            .cross(views[k].forward.normalised())
                            .length()
                            .asin()
                            .to_degrees()
                            .max(
                                up.normalised()
                                    .cross(views[k].up.normalised())
                                    .length()
                                    .asin()
                                    .to_degrees(),
                            );
                        let apart_by = offset.minus(views[k].offset).length();
                        let [a, b] = [own, apart].map(|view| {
                            let drawn = with_world(&mut client, &mut held_alone, gpu, |client| {
                                drawn_for(&mut alone, client, &mut layer, &[view])
                            });
                            compared(eye, &crop(&drawn, view.rect))
                        });
                        let rects = views::side_by_side(eye_w, eye_h);
                        let in_place = with_world(&mut client, &mut held, gpu, |client| {
                            drawn_for(&mut pair, client, &mut layer, &views[k..=k])
                        });
                        let exact = differing_pixels(eye, &crop(&in_place, rects[k]));
                        println!(
                            "vr4: {preset}, {renderer} world, {name}, eye {k}: against its own camera in its rectangle {exact} differ; at the origin {} of {pixels}, {} by more than {ROUNDING_LEVELS}; \
                             against the world-locked camera built apart ({angle:.1e} degrees and {apart_by:.1e} units off) {} differ, {} far",
                            a.0, a.2, b.0, b.2
                        );
                        if let Some(folder) = &out {
                            let _ = std::fs::create_dir_all(folder);
                            let texels: Vec<[u8; 4]> = eye
                                .chunks_exact(4)
                                .map(|t| [t[0], t[1], t[2], t[3]])
                                .collect();
                            let png = mercs_render::png::encode_rgba(eye_w, eye_h, &texels);
                            std::fs::write(
                                std::path::Path::new(folder)
                                    .join(format!("{preset}-{renderer}-{name}-eye{k}.png")),
                                png,
                            )
                            .expect("the eye writes");
                        }
                        verdicts.push((k, exact, b));
                    }
                    for (k, exact, b) in verdicts {
                        assert_eq!(
                            exact, 0,
                            "{preset}, {renderer}, {name}, eye {k}, its own camera in its rectangle"
                        );
                        // Rounding: two per cent at most by a level or two
                        // (the varyings of 4.5 million pixels interpolated
                        // from cameras 10^-7 apart), a tenth of one by more
                        // (edges and the dash's glyphs).
                        assert!(
                            b.0 <= pixels / 50 && b.2 <= pixels / 1000,
                            "{preset}, {renderer}, {name}, eye {k}, the world-locked camera: {b:?}"
                        );
                    }
                    match &ahead {
                        None => ahead = Some(eyes.clone()),
                        Some(first) if name.starts_with("left") => {
                            // The control: V3's views of this pose are the
                            // pose ahead; ours are far from it.
                            let head_between = views::Pose::between(
                                &StandIn::eyes_at(pose, eye_w as f32 / eye_h as f32)[0],
                                &StandIn::eyes_at(pose, eye_w as f32 / eye_h as f32)[1],
                            );
                            let untracked = views::eye_views(
                                head.world.forward,
                                &head_between,
                                &StandIn::eyes_at(pose, eye_w as f32 / eye_h as f32),
                                views::side_by_side(eye_w, eye_h),
                            );
                            let turned = untracked[0]
                                .forward
                                .normalised()
                                .dot(head.world.forward.normalised());
                            let moved = differing_pixels(&first[0], &eyes[0]);
                            println!(
                                "vr4: {preset}, {renderer} world, {name}: V3's eye looks {:.2} degrees from ahead; ours differs from the eye ahead in {moved} of {pixels} pixels",
                                turned.clamp(-1.0, 1.0).acos().to_degrees()
                            );
                            assert!(turned > 0.999_999);
                            assert!(moved > pixels / 4, "{name}: {moved}");
                        }
                        Some(_) => {}
                    }
                }
                // Hold the head ahead again for the next renderer.
                hold_head(&mut frames, POSES[0].1);
            }
            // **Nothing of the head reached the simulation**: no step ran.
            assert_eq!(client.runtime.tick, tick);
        }
    }

    /// **A jolt throws the cockpit, not the world** (the owner's rule, V7,
    /// built in V4): `sig2scn1` from the Catapult's cockpit, the head at
    /// rest, an Enhanced side hit held 30 ticks in (`held_jolt`, as
    /// `MERCS_SELFTEST_JOLT` holds one), both world renderers. Measured:
    ///
    /// - the eyes' world views with the jolt are the views without it (no
    ///   angle, no offset), and the cockpit's aim turns by the jolt;
    /// - **with the cockpit hidden** the frame with the jolt is the frame
    ///   without it, but for the player's own body (thrown with the
    ///   cockpit) and rounding: the frame's eye moves with the jolt and the
    ///   world's view stands back from it by as much, so the world's eye is
    ///   the same to an `f32`'s spacing out there, and a few per cent of the
    ///   pixels round a level or two the other way; few by more. Under
    ///   `MERCS_VR_JOLT=view` (the desktop's rule on the head, the control)
    ///   the whole world moves;
    /// - with the cockpit shown the jolt moves it: many pixels by more than
    ///   rounding.
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU"]
    fn a_jolt_throws_the_cockpit_not_the_world() {
        use mercs_campaign::ruleset::Ruleset;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let out = std::env::var("MERCS_VIEWS_OUT").ok();
        let pixels = (EYE.0 * EYE.1) as usize;
        let mut client = flight(&bytes, &path, Ruleset::ENHANCED);
        client.hud_off = true;
        let Some((mut frames, mut pair)) = shared(EYE, 1000.0) else {
            eprintln!("no stand-in device; skipped");
            return;
        };
        let mut held = Some(hold(&client, &mut pair));
        let mut layer = Framebuffer::new(1, 1);
        let kick = crate::hit_jolt::enhanced_kick(
            mercs_sim::movement::Vector3 {
                x: 1.0,
                y: -0.2,
                z: 0.3,
            },
            client.runtime.pilots[0].mech.torso_heading_degrees(),
            1.0,
            crate::hit_jolt::enhanced_full(),
        )
        .expect("a side hit kicks");
        for (renderer, gpu) in [("cpu", false), ("gpu", true)] {
            let _watchdog = watchdog("a_jolt_throws_the_cockpit_not_the_world");
            // A frame, and how far the frame's own eye was moved (the
            // jolt's shift: a small vector, so the world's eye is compared
            // without subtracting two world points).
            let mut draw = |client: &mut crate::Client,
                            frames: &mut VrFrames,
                            jolt: bool,
                            rule: vr_head::Jolt,
                            cockpit: bool| {
                client.held_jolt = jolt.then_some((kick, 30));
                client.cockpit_drawn = cockpit;
                frames.head.settings.jolt = rule;
                let [x, y, z] = client.jolt_shift();
                let (views, eyes) = with_world(client, &mut held, gpu, |client| {
                    posed_frame(frames, &mut pair, client, &mut layer)
                });
                client.held_jolt = None;
                client.cockpit_drawn = true;
                frames.head.settings.jolt = vr_head::Jolt::Cockpit;
                (views, eyes, Vec3::new(x, y, z))
            };
            use vr_head::Jolt::{Cockpit, View as OnView};
            let (still, still_eyes, _) = draw(&mut client, &mut frames, false, Cockpit, true);
            let (thrown, thrown_eyes, shift) = draw(&mut client, &mut frames, true, Cockpit, true);
            let (_, bare, _) = draw(&mut client, &mut frames, false, Cockpit, false);
            let (_, bare_thrown, _) = draw(&mut client, &mut frames, true, Cockpit, false);
            let (viewed, bare_viewed, _) = draw(&mut client, &mut frames, true, OnView, false);
            let angle = |a: Vec3, b: Vec3| {
                a.normalised()
                    .dot(b.normalised())
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees()
            };
            let aim = |view: &View| view.cockpit.expect("a headset's eye carries an aim");
            let world_turn = angle(still[0].forward, thrown[0].forward);
            // The world's eye: the frame's eye plus the view's offset.
            let world_moved = thrown[0]
                .offset
                .minus(still[0].offset)
                .minus(Vec3::new(-shift.x, -shift.y, -shift.z))
                .length();
            let aim_turn = angle(aim(&still[0]).forward, aim(&thrown[0]).forward);
            let aim_moved = aim(&still[0]).offset.minus(aim(&thrown[0]).offset).length();
            let view_turn = angle(still[0].forward, viewed[0].forward);
            let (_, _, cockpit_moved) = compared(&still_eyes[0], &thrown_eyes[0]);
            let (kept_any, kept_worst, world_kept) = compared(&bare[0], &bare_thrown[0]);
            let (_, _, world_viewed) = compared(&bare[0], &bare_viewed[0]);
            println!(
                "vr4: {renderer} world, a jolt {kick:?}: the world's view turned {world_turn:.4} degrees and moved {world_moved:.3} units; \
                 the cockpit's aim turned {aim_turn:.3} degrees and moved {aim_moved:.2} units; \
                 the frame with the cockpit differs in {cockpit_moved} of {pixels} pixels by more than {ROUNDING_LEVELS} levels, \
                 without it in {world_kept} ({kept_any} at all, at most {kept_worst} levels); \
                 under MERCS_VR_JOLT=view the view turns {view_turn:.3} degrees and the frame without the cockpit differs in {world_viewed}"
            );
            if let Some(folder) = &out {
                let _ = std::fs::create_dir_all(folder);
                for (name, eye) in [
                    ("still", &still_eyes[0]),
                    ("thrown", &thrown_eyes[0]),
                    ("bare", &bare[0]),
                    ("bare-thrown", &bare_thrown[0]),
                    ("bare-view-rule", &bare_viewed[0]),
                ] {
                    let texels: Vec<[u8; 4]> = eye
                        .chunks_exact(4)
                        .map(|t| [t[0], t[1], t[2], t[3]])
                        .collect();
                    let png = mercs_render::png::encode_rgba(EYE.0, EYE.1, &texels);
                    std::fs::write(
                        std::path::Path::new(folder)
                            .join(format!("jolt-{renderer}-{name}-eye0.png")),
                        png,
                    )
                    .expect("the eye writes");
                }
            }
            assert!(
                world_turn < 1e-4 && world_moved < 1e-3,
                "the world's view keeps still"
            );
            assert!(
                world_kept < pixels / 1000,
                "the world keeps still: {world_kept}"
            );
            assert!(
                aim_turn > 1.0,
                "the cockpit's aim turns by the jolt: {aim_turn}"
            );
            assert!(view_turn > 1.0, "the control's view turns: {view_turn}");
            assert!(
                cockpit_moved > pixels / 50,
                "the cockpit moves: {cockpit_moved}"
            );
            assert!(
                world_viewed > pixels / 5,
                "the control moves the world: {world_viewed}"
            );
        }
    }

    /// **Recentring, per trigger** (V4), on the stand-in alone (a device,
    /// no archive): the session's first located pose; the runtime's own
    /// (its seated space moved); the key (keypad 5) and the controllers'
    /// action, each through `vr_head::request_recentre` as the flight's key
    /// handler and `pad::XrPad` ask. Each takes the head's heading then, so a
    /// head held where it was recentred looks along the cockpit's frame,
    /// and one turned since looks that far off it.
    #[test]
    fn every_trigger_recentres_the_head() {
        let _watchdog = watchdog("every_trigger_recentres_the_head");
        let mut frames = VrFrames::new(Mode::StandIn);
        frames.stand_in = (1000.0, (64, 64));
        frames.seconds = None;
        frames.shot = None;
        if frames.window_device().is_none() {
            eprintln!("no stand-in device; skipped");
            return;
        }
        let _ = vr_head::take_recentre_request();
        let forward = mercs_render::camera::direction(0.0, 0.0);
        let plain = vr_head::HeadFrames::plain(forward);
        // One frame at `yaw`: the views' first eye's heading off the frame.
        let at = |frames: &mut VrFrames, yaw: f32| -> f32 {
            hold_head(
                frames,
                HeadPose {
                    yaw_degrees: yaw,
                    ..HeadPose::default()
                },
            );
            let mut frame = frames.begin().expect("the stand-in begins a frame");
            frames.locate(&mut frame);
            let eyes = frame.views.expect("located");
            let views = frames
                .head
                .views(&plain, &eyes, None, views::side_by_side(64, 64))
                .expect("recentred");
            frames.end(frame, 0, None);
            views[0].heading_degrees()
        };
        let off = at(&mut frames, 30.0);
        assert_eq!(frames.head.recentres, [1, 0, 0, 0, 0, 0], "the first pose");
        assert!(off.abs() < 1e-3, "{off}");
        let off = at(&mut frames, 75.0);
        assert!((off - 45.0).abs() < 1e-3, "turned 45 since: {off}");
        frames
            .pacer
            .as_mut()
            .and_then(|pacer| pacer.as_stand_in_mut())
            .expect("the stand-in")
            .announce_reference_change();
        let off = at(&mut frames, 75.0);
        assert_eq!(frames.head.recentres, [1, 1, 0, 0, 0, 0], "the runtime's");
        assert!(off.abs() < 1e-3, "{off}");
        vr_head::request_recentre(vr_head::Recentre::Key);
        let off = at(&mut frames, -20.0);
        assert_eq!(frames.head.recentres, [1, 1, 1, 0, 0, 0], "the key's");
        assert!(off.abs() < 1e-3, "{off}");
        vr_head::request_recentre(vr_head::Recentre::Action);
        let off = at(&mut frames, 10.0);
        assert_eq!(frames.head.recentres, [1, 1, 1, 1, 0, 0], "the action's");
        assert!(off.abs() < 1e-3, "{off}");
        // Nothing asked: no recentre, the turn shows.
        let off = at(&mut frames, 40.0);
        assert_eq!(frames.head.recentres, [1, 1, 1, 1, 0, 0]);
        assert!((off - 30.0).abs() < 1e-3, "{off}");
    }

    /// **The lean is held inside the Catapult's cockpit** (V4), in a flight
    /// (no device): the volume measured from the package the flight draws,
    /// the head leaned 60 cm forward, 60 to each side, 40 up and down and
    /// back, each clamped to the volume in the cockpit's own axes, the eyes
    /// then clear of every face of the interior by the clearance less an
    /// eye's 3.2 cm. And the jolt's frames from the flight: with a jolt
    /// held, the world's frame is the still eye's and the cockpit's the
    /// desktop camera's.
    #[test]
    #[ignore = "needs original MW2.PRJ"]
    fn the_lean_is_held_inside_the_catapults_cockpit() {
        use mercs_campaign::ruleset::Ruleset;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let mut client = flight(&bytes, &path, Ruleset::ENHANCED);
        let settings = vr_head::Settings::read(None, None, None, None, None);
        let mut head = vr_head::Head::new(settings.clone());
        let interior = client.drawn_interior().expect("the Catapult's interior");
        let volume = head.volume(Some(interior)).expect("a volume");
        let frames = client.head_frames(ViewMode::Cockpit, &settings);
        let model = frames.model.expect("the cockpit's axes");
        let triangles: Vec<[[f32; 3]; 3]> = interior
            .indices
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]].map(|i| interior.vertices[i as usize].position))
            .collect();
        let rest = StandIn::eyes_at(HeadPose::default(), 1.0);
        head.located(
            &rest,
            false,
            false,
            vr_head::Sight {
                nanos: 0,
                tracked: None,
            },
        );
        for lean in [
            [0.0, 0.0, -0.6],
            [0.6, 0.0, 0.0],
            [-0.6, 0.0, 0.0],
            [0.0, 0.4, 0.0],
            [0.0, -0.4, 0.0],
            [0.0, 0.0, 0.4],
            [0.3, 0.3, -0.5],
        ] {
            for yaw in [0.0, 60.0, -90.0] {
                let eyes = StandIn::eyes_at(
                    HeadPose {
                        yaw_degrees: yaw,
                        position: lean,
                        ..HeadPose::default()
                    },
                    1.0,
                );
                let views = head
                    .views(&frames, &eyes, Some(&volume), views::side_by_side(8, 8))
                    .expect("recentred");
                assert!(head.lean.clamped > 0.0, "{lean:?} is past the cockpit");
                for view in &views {
                    // What the near plane cuts: its rectangle, no face in it.
                    assert!(
                        !vr_head::sees_inside(view, &model, &triangles),
                        "an eye sees inside a wall (lean {lean:?}, yaw {yaw})"
                    );
                }
                for view in &views {
                    // The eye in the cockpit's model axes, about its eye.
                    let o = view.offset;
                    let at: [f32; 3] = std::array::from_fn(|c| {
                        model[0][c] * o.x + model[1][c] * o.y + model[2][c] * o.z
                    });
                    let half = [0.49; 3];
                    assert!(
                        !triangles
                            .iter()
                            .any(|t| vr_head::triangle_meets_box(at, half, t)),
                        "an eye at {at:?} (lean {lean:?}, yaw {yaw})"
                    );
                }
                println!(
                    "vr4: a lean of {lean:?} m at yaw {yaw}: held back {:.1} cm, the head at {:?} m",
                    head.lean.clamped * 100.0,
                    head.lean.head
                );
            }
        }
        // The jolt's frames: a kick held, the world still, the cockpit the
        // desktop's camera.
        let still = client.head_frames(ViewMode::Cockpit, &settings);
        client.held_jolt = Some((
            crate::hit_jolt::classic_kick(mercs_sim::movement::Vector3 {
                x: 0.3,
                y: -1.0,
                z: 0.2,
            })
            .expect("a landing kicks"),
            30,
        ));
        let jolted = client.head_frames(ViewMode::Cockpit, &settings);
        let desktop = client.placement(ViewMode::Cockpit);
        assert_eq!(jolted.world.forward, still.world.forward);
        assert_eq!(jolted.cockpit.forward, desktop.forward());
        let [x, y, z] = client.jolt_shift();
        let back = jolted.world.offset;
        assert!(
            (back.x + x).abs() < 1e-6 && (back.y + y).abs() < 1e-6 && (back.z + z).abs() < 1e-6
        );
        println!(
            "vr4: a landing's jolt: the cockpit's frame {:.2} degrees off the world's, the eye moved {:.1} units",
            jolted
                .cockpit
                .forward
                .normalised()
                .dot(jolted.world.forward.normalised())
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees(),
            (x * x + y * y + z * z).sqrt()
        );
        assert!(jolted.cockpit.forward != jolted.world.forward);
    }

    /// **What a turned head costs** (V4's measurement): the VR frame at a
    /// headset's per-eye size with the head ahead against the head turned 90
    /// degrees left (the gather's frustum widened to enclose a view at a
    /// right angle to the cockpit's forward), alternated in one process:
    /// twelve rounds of twenty frames of each after ten to warm, per preset
    /// and world renderer. Per frame, the CPU's time to compose, submit and
    /// copy, and the time until the device is idle, and the objects the
    /// gather kept. Prints the medians against the 11.1 ms budget.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU; a measurement: run alone with --nocapture"]
    fn a_turned_head_costs() {
        use mercs_campaign::ruleset::Ruleset;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        for (preset, ruleset) in [
            ("enhanced", Ruleset::ENHANCED),
            ("classic", Ruleset::CLASSIC),
        ] {
            let mut client = flight(&bytes, &path, ruleset);
            client.hud_off = true;
            let Some((mut frames, mut pair)) = shared(EYE, 100_000.0) else {
                eprintln!("no stand-in device; skipped");
                return;
            };
            let mut held = Some(hold(&client, &mut pair));
            let mut layer = Framebuffer::new(1, 1);
            for (renderer, gpu) in [("cpu", false), ("gpu", true)] {
                let _watchdog = watchdog("a_turned_head_costs");
                let poses = [POSES[0].1, POSES[2].1];
                let mut times: [(Vec<f64>, Vec<f64>, Vec<usize>); 2] = Default::default();
                for round in 0..13 {
                    for (k, pose) in poses.iter().enumerate() {
                        hold_head(&mut frames, *pose);
                        for _ in 0..if round == 0 { 10 } else { 20 } {
                            let (composed, idle) =
                                with_world(&mut client, &mut held, gpu, |client| {
                                    let mut frame =
                                        frames.begin().expect("the stand-in begins a frame");
                                    let began = std::time::Instant::now();
                                    frames.locate(&mut frame);
                                    let head = client
                                        .head_frames(ViewMode::Cockpit, frames.head_settings());
                                    let views = frames
                                        .eye_views(
                                            &frame,
                                            &head,
                                            client.drawn_interior(),
                                            pair.size(),
                                        )
                                        .expect("the eyes' views");
                                    crate::compose_hardware_views(
                                        &mut pair,
                                        client,
                                        ViewMode::Cockpit,
                                        None,
                                        &mut layer,
                                        Some(&views),
                                    )
                                    .expect("the frame composes");
                                    frames.end(frame, 0, Some(&mut pair));
                                    let composed = began.elapsed().as_secs_f64() * 1e3;
                                    pair.wait().expect("the device finishes");
                                    (composed, began.elapsed().as_secs_f64() * 1e3)
                                });
                            if round > 0 {
                                times[k].0.push(composed);
                                times[k].1.push(idle);
                                times[k].2.push(client.last_gather.get().drawn);
                            }
                        }
                    }
                }
                let median = |v: &mut Vec<f64>| {
                    v.sort_by(f64::total_cmp);
                    v[v.len() / 2]
                };
                let [(mut c0, mut i0, g0), (mut c1, mut i1, g1)] = times;
                let (c0, i0, c1, i1) = (
                    median(&mut c0),
                    median(&mut i0),
                    median(&mut c1),
                    median(&mut i1),
                );
                let gathered = |g: &[usize]| g.iter().sum::<usize>() / g.len().max(1);
                println!(
                    "vr4: {preset}, {renderer} world, {}x{} an eye, median of 240 frames: head ahead {c0:.2} ms composed, {i0:.2} ms to idle, \
                     {} objects gathered; head turned 90 left {c1:.2} ms composed ({:.2}x), {i1:.2} ms to idle ({:.2}x), {} objects gathered; \
                     the budget at 90 Hz 11.11 ms",
                    EYE.0,
                    EYE.1,
                    gathered(&g0),
                    c1 / c0,
                    i1 / i0,
                    gathered(&g1),
                );
                assert!(c0 > 0.0 && c1 > 0.0);
            }
        }
    }
    /// V5's actual stand-in/device path, with RGB controls and numerical
    /// projections. Run separately for MERCS_RELIEF=off and =1.
    #[test]
    #[ignore = "needs original MW2.PRJ and GPU; functional evidence only"]
    fn vr5_panels_and_aim_are_stereo_and_world_locked() {
        use mercs_campaign::ruleset::{GroundRelief, Ruleset};
        let path = std::env::var("MERCS_PRJ").expect("archive");
        let bytes = std::fs::read(&path).expect("archive reads");
        let out = std::env::var("MERCS_VIEWS_OUT").expect("fresh evidence folder");
        std::fs::create_dir_all(&out).unwrap();
        let extent = std::env::var(EYE_ENV)
            .ok()
            .and_then(|v| parse_extent(&v))
            .unwrap_or(EYE);
        let relief_on = std::env::var("MERCS_RELIEF").is_ok_and(|v| v == "1");
        for (preset, mut ruleset) in [
            ("enhanced", Ruleset::ENHANCED),
            ("classic", Ruleset::CLASSIC),
        ] {
            // This helper pins a ruleset, so environment overrides cannot select relief.
            ruleset.rules.ground_relief = if relief_on {
                GroundRelief::Detailed
            } else {
                GroundRelief::Flat
            };
            ruleset.rules.ground_relief_strength = 1.0;
            let mut client = flight(&bytes, &path, ruleset);
            assert_eq!(client.runtime.relief.is_some(), relief_on);
            assert_eq!(client.relief_ground.is_some(), relief_on);
            println!("vr5: {preset} relief installed={relief_on}, drawn={relief_on}");
            let tick = client.runtime.tick;
            let aim = client.runtime.presentation_aim_ray();
            let Some((mut frames, mut pair)) = shared(extent, 1000.0) else {
                panic!("stand-in GPU unavailable");
            };
            let mut held = Some(hold(&client, &mut pair));
            let mut layer = Framebuffer::new(1, 1);
            // First located pose is the reference; later poses must not recenter.
            client.hud_off = true;
            with_world(&mut client, &mut held, true, |c| {
                posed_frame(&mut frames, &mut pair, c, &mut layer);
            });
            for (renderer, gpu) in [("cpu", false), ("gpu", true)] {
                let _watchdog = watchdog("vr5_panels_and_aim_are_stereo_and_world_locked");
                for (name, pose) in POSES {
                    hold_head(&mut frames, pose);
                    client.hud_off = true;
                    let (_, bare) = with_world(&mut client, &mut held, gpu, |c| {
                        posed_frame(&mut frames, &mut pair, c, &mut layer)
                    });
                    client.hud_off = false;
                    let (views, eyes) = with_world(&mut client, &mut held, gpu, |c| {
                        posed_frame(&mut frames, &mut pair, c, &mut layer)
                    });
                    let head = client.head_frames(ViewMode::Cockpit, frames.head_settings());
                    for (k, eye) in views.iter().enumerate() {
                        let plane = crate::vr_hud_place::plane(
                            &crate::vr_hud_place::resolved(),
                            head.world,
                            &views,
                        );
                        let panel =
                            crate::instrument::apply(&plane.projection(eye), [640.0, 540.0]);
                        let anchor = client.placement(ViewMode::Cockpit).eye;
                        let reach = if aim.2.is_finite() { aim.2 } else { 150000.0 };
                        let relative = Vec3::new(
                            aim.0.x - anchor.x + aim.1.x * reach,
                            aim.0.y - anchor.y + aim.1.y * reach,
                            aim.0.z - anchor.z + aim.1.z * reach,
                        );
                        let projected = crate::vr_hud::project(eye, relative);
                        if let Some(p) = projected {
                            let d = relative.minus(eye.offset);
                            let ahead = eye.forward.normalised();
                            let right = ahead.cross(eye.up).normalised();
                            let up = right.cross(ahead);
                            let depth = d.dot(ahead);
                            let t = eye.lens.tangents();
                            let x = eye.rect.x as f32
                                + (d.dot(right) / depth - t.left) / (t.right - t.left)
                                    * eye.rect.width as f32;
                            let y = eye.rect.y as f32
                                + (t.up - d.dot(up) / depth) / (t.up - t.down)
                                    * eye.rect.height as f32;
                            assert!((p[0] - x).abs() < 0.01 && (p[1] - y).abs() < 0.01);
                        }
                        let changed = differing_pixels(&bare[k], &eyes[k]);
                        println!(
                            "vr5: {preset},{renderer},{name},eye={k},reach={},aim={projected:?},panel={panel:?},hud_rgb_pixels={changed}",
                            aim.2
                        );
                        if name == "ahead" && preset == "enhanced" {
                            assert!(changed > 100, "HUD must visibly activate");
                        }
                        let pixels: Vec<[u8; 4]> = eyes[k]
                            .chunks_exact(4)
                            .map(|p| p.try_into().unwrap())
                            .collect();
                        let png = mercs_render::png::encode_rgba(extent.0, extent.1, &pixels);
                        std::fs::write(
                            std::path::Path::new(&out)
                                .join(format!("{preset}-{renderer}-{name}-eye{k}.png")),
                            png,
                        )
                        .unwrap();
                    }
                    assert_eq!(client.runtime.tick, tick);
                    assert_eq!(
                        client.runtime.presentation_aim_ray(),
                        aim,
                        "head/menu cannot alter simulation aim"
                    );
                }
                hold_head(&mut frames, POSES[0].1);
                let (_, before_map) = with_world(&mut client, &mut held, gpu, |c| {
                    posed_frame(&mut frames, &mut pair, c, &mut layer)
                });
                let radar = client.radar_mode;
                client.radar_mode = 4;
                let (_, map_eyes) = with_world(&mut client, &mut held, gpu, |c| {
                    posed_frame(&mut frames, &mut pair, c, &mut layer)
                });
                client.radar_mode = radar;
                let (_, after_map) = with_world(&mut client, &mut held, gpu, |c| {
                    posed_frame(&mut frames, &mut pair, c, &mut layer)
                });
                for k in 0..2 {
                    assert!(
                        differing_pixels(&before_map[k], &map_eyes[k]) > 1000,
                        "map panel is visible"
                    );
                    assert_eq!(
                        differing_pixels(&before_map[k], &after_map[k]),
                        0,
                        "closing map restores cockpit"
                    );
                    let pixels: Vec<[u8; 4]> = map_eyes[k]
                        .chunks_exact(4)
                        .map(|p| p.try_into().unwrap())
                        .collect();
                    std::fs::write(
                        std::path::Path::new(&out)
                            .join(format!("{preset}-{renderer}-map-eye{k}.png")),
                        mercs_render::png::encode_rgba(extent.0, extent.1, &pixels),
                    )
                    .unwrap();
                }
                assert_eq!(client.runtime.tick, tick);
                assert_eq!(
                    client.runtime.presentation_aim_ray(),
                    aim,
                    "map presentation cannot change simulation"
                );
                let mut menu = crate::mission_menu::MissionMenu::default();
                menu.open();
                let situation = crate::mission_menu::Situation {
                    shell_behind: false,
                    campaign: false,
                    flies_again: false,
                    coop: None,
                    over: false,
                    cockpit: Some(crate::cockpit_modes::Mode::Active),
                    displays_in_view: true,
                    vr: true,
                    restart_as: None,
                    remade_cockpit: true,
                    classic_look: false,
                    controls: Default::default(),
                };
                let mut ui = crate::ui::UiHost::new();
                let (paint, _) = ui.run(crate::vr_hud::CANVAS, |c| {
                    crate::mission_menu::draw(c, menu, situation, "V5 stand-in menu");
                });
                let mut menu_layer =
                    Framebuffer::new(crate::vr_hud::CANVAS.0, crate::vr_hud::CANVAS.1);
                menu_layer.clear_transparent();
                paint.paint(&mut menu_layer);
                let menu_layer = std::rc::Rc::new(menu_layer);
                for (menu_pose, pose) in [POSES[0], POSES[4], POSES[5]] {
                    hold_head(&mut frames, pose);
                    let (_, before) = with_world(&mut client, &mut held, gpu, |c| {
                        posed_frame(&mut frames, &mut pair, c, &mut layer)
                    });
                    client.ui_layer = Some(std::rc::Rc::clone(&menu_layer));
                    client.ui_revision = crate::ui::next_revision();
                    let (_, eyes) = with_world(&mut client, &mut held, gpu, |c| {
                        posed_frame(&mut frames, &mut pair, c, &mut layer)
                    });
                    for k in 0..2 {
                        assert!(
                            differing_pixels(&before[k], &eyes[k]) > 1000,
                            "menu visible in each eye"
                        );
                        let pixels: Vec<[u8; 4]> = eyes[k]
                            .chunks_exact(4)
                            .map(|p| p.try_into().unwrap())
                            .collect();
                        std::fs::write(
                            std::path::Path::new(&out)
                                .join(format!("{preset}-{renderer}-menu-{menu_pose}-eye{k}.png")),
                            mercs_render::png::encode_rgba(extent.0, extent.1, &pixels),
                        )
                        .unwrap();
                    }
                    client.ui_layer = None;
                }
            }
        }
    }
    include!("vr_comfort_tests.rs");
    include!("vr_head_eye_tests.rs");
    include!("vr_hud_place_eye_tests.rs");
}
