//! V1, the OpenXR spike: an OpenXR session on wgpu 26's Vulkan device, each
//! eye cleared to its own colour (left red, right blue). Since V2 it runs on
//! `mercs_xr::session::frame_loop`, the loop the client's VR mode uses.
//!
//! ```text
//! cargo run -p mercs-xr --release --example xr_clear -- [--seconds N] [--horizon] [--controllers]
//! cargo run -p mercs-xr --release --example xr_clear -- --stand-in
//! ```
//!
//! It prints each stage as it reaches it and stops at the first that fails,
//! naming it. Exit status: 0 when frames reached the headset, 2 when a
//! stage failed, 3 when the session never became ready.
//!
//! `--horizon` draws V2's world-locked horizon in each eye instead of the
//! flat colours (`mercs_xr::session::horizon`): it should stay put in the
//! world as the head turns.
//!
//! `--controllers` (V6b) also attaches the controllers' action set and reads
//! it every frame through the scheme `MERCS_VR_SCHEME` names (`grip` by
//! default): each binding table is printed taken or REFUSED, each change of
//! the pad buttons held is printed (`pad: View + DPadDown`), and both eyes
//! turn green while any is held (over the colours or the horizon), so a
//! press can be seen in the headset and read in the console afterwards. The
//! set is read only while the session runs, as the client reads it.
//!
//! `--stand-in` needs no runtime or headset: plain Vulkan stands in for
//! OpenXR (it creates the instance, device and a two-layer image the way the
//! runtime would), and wgpu adopts them through the same bridge, clears each
//! eye and reads the texels back. It proves the wgpu half only; exit 0 when
//! both eyes read back their colours. With `--horizon` it runs the stand-in
//! pacer (`frame_loop::StandIn`, a scripted head) for a second of frames
//! drawing the horizon, reads the eyes back and measures the line in each
//! eye's centre column against the row the last located view puts it at:
//! exit 0 when both agree. It has no controllers: with `--controllers` it
//! says so and reads the eyes back as ever.
//!
//! Environment:
//! - `MERCS_OPENXR_LOADER`: the OpenXR loader library to open, when
//!   `openxr_loader.dll` is not beside the executable or on `PATH`.
//! - `XR_RUNTIME_JSON`: the standard OpenXR override of the active runtime
//!   for this process only (for example SteamVR's `steamxr_win64.json`).
//! - `MERCS_VR_SCHEME`, `MERCS_VR_CHORD_MS`: the scheme `--controllers`
//!   reads through, as the client's.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use mercs_xr::input::{GAMEPAD_BUTTON_COUNT, GamepadButton, Mapper, Settings};
use mercs_xr::session::controllers::SessionReader;
use mercs_xr::session::frame_loop::{OpenXrLoop, Pacer, Pump, StandIn, device_report};
use mercs_xr::session::horizon::{Horizon, horizon_row};
use mercs_xr::session::swapchain::{
    EYES, clear_eyes, expected_srgb_texel, stand_in_clear, texels_match,
};
use mercs_xr::session::vulkan::{DeviceRequest, SharedDevice};
use mercs_xr::session::{Stage, XrError, loader_path_from_env, xr};

/// The left eye red, the right blue, so a swapped or missing layer shows.
const EYE_COLOURS: [wgpu::Color; EYES] = [
    wgpu::Color {
        r: 0.8,
        g: 0.1,
        b: 0.1,
        a: 1.0,
    },
    wgpu::Color {
        r: 0.1,
        g: 0.2,
        b: 0.9,
        a: 1.0,
    },
];

/// Both eyes while a controller holds a pad button (`--controllers`).
const PRESSED_COLOURS: [wgpu::Color; EYES] = [
    wgpu::Color {
        r: 0.1,
        g: 0.8,
        b: 0.2,
        a: 1.0,
    },
    wgpu::Color {
        r: 0.1,
        g: 0.8,
        b: 0.2,
        a: 1.0,
    },
];

/// How long to wait for the runtime to say the session is ready.
const READY_TIMEOUT: Duration = Duration::from_secs(30);

fn main() -> ExitCode {
    let options = match parse_args(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            eprintln!(
                "usage: xr_clear [--seconds N] [--horizon] [--controllers] [--stand-in]   (default 20 s)"
            );
            return ExitCode::from(64);
        }
    };
    if options.stand_in {
        if options.controllers {
            println!(
                "      --controllers: the stand-in has no runtime and no controllers to read; the eyes only"
            );
        }
        let result = if options.horizon {
            stand_in_horizon()
        } else {
            stand_in()
        };
        return match result {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(2),
            Err(error) => {
                println!("stopped at {error}");
                ExitCode::from(2)
            }
        };
    }
    match run(
        Duration::from_secs_f64(options.seconds),
        options.horizon,
        options.controllers,
    ) {
        Ok(Outcome::Shown { frames }) => {
            println!("done: {frames} frames submitted with both eyes drawn");
            ExitCode::SUCCESS
        }
        Ok(Outcome::NeverReady) => {
            println!(
                "stopped: the session never became READY in {}s (is the headset awake and the runtime's view open?)",
                READY_TIMEOUT.as_secs()
            );
            ExitCode::from(3)
        }
        Err(error) => {
            println!("stopped at {error}");
            ExitCode::from(2)
        }
    }
}

#[derive(Debug, PartialEq)]
struct Options {
    seconds: f64,
    stand_in: bool,
    horizon: bool,
    controllers: bool,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        seconds: 20.0,
        stand_in: false,
        horizon: false,
        controllers: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seconds" => {
                let value = args.next().ok_or("--seconds needs a number")?;
                options.seconds = value
                    .parse::<f64>()
                    .ok()
                    .filter(|s| s.is_finite() && *s > 0.0)
                    .ok_or_else(|| format!("--seconds: not a positive number: {value}"))?;
            }
            "--stand-in" => options.stand_in = true,
            "--horizon" => options.horizon = true,
            "--controllers" => options.controllers = true,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(options)
}

/// Stages 4 to 6 and the eyes' clear with plain Vulkan in OpenXR's place.
fn stand_in() -> Result<bool, XrError> {
    println!("STAND-IN: no OpenXR runtime; plain Vulkan creates what the runtime would");
    let shared = SharedDevice::create_direct(&DeviceRequest::default())?;
    for (stage, line) in device_report(&shared, "directly (stand-in for OpenXR)") {
        reached(stage, &line);
    }
    let texels = stand_in_clear(&shared, EYE_COLOURS)?;
    let mut all = true;
    for (eye, (texel, colour)) in texels.iter().zip(EYE_COLOURS).enumerate() {
        let expected = expected_srgb_texel(colour);
        let ok = texels_match(*texel, expected);
        all &= ok;
        println!(
            "      eye {eye}: read {texel:?}, expected {expected:?}: {}",
            if ok { "ok" } else { "WRONG" }
        );
    }
    if all {
        reached(
            Stage::Frame,
            "stand-in image adopted by wgpu, each eye cleared and read back",
        );
    }
    Ok(all)
}

/// The stand-in pacer's frames this many, the horizon drawn, before its eyes
/// are read back: a second at its rate, so the scripted head has turned.
const STAND_IN_FRAMES: u32 = 90;

/// How far the measured line may sit from the row the view puts it at:
/// the line's own width.
const HORIZON_TOLERANCE_ROWS: f32 = 3.0;

/// The horizon on the stand-in pacer, its eyes read back and the line
/// measured against the pose each was drawn for.
fn stand_in_horizon() -> Result<bool, XrError> {
    println!(
        "STAND-IN: no OpenXR runtime; the stand-in pacer draws the horizon for a scripted head"
    );
    let mut pacer = StandIn::create(f64::from(STAND_IN_FRAMES), &DeviceRequest::default())?;
    for (stage, line) in device_report(pacer.device(), "directly (stand-in for OpenXR)") {
        reached(stage, &line);
    }
    let pattern = Horizon::new(&pacer.device().device, pacer.eye_format());
    let mut last = None;
    for _ in 0..STAND_IN_FRAMES {
        if pacer.pump()? != Pump::Running {
            break;
        }
        let frame = pacer.begin()?;
        let views = pacer.locate(&frame)?;
        let queue = pacer.device().queue.clone();
        pacer.end(frame, Some(&views), &mut |encoder, targets, eyes| {
            pattern.draw(&queue, encoder, targets, eyes);
        })?;
        last = Some(views);
    }
    let Some(views) = last else {
        return Err(XrError::new(Stage::Frame, "the stand-in drew no frame"));
    };
    let ((side, _), eyes) = pacer.read_eyes()?;
    let mut all = true;
    for (eye, (pixels, view)) in eyes.iter().zip(&views).enumerate() {
        let expected = horizon_row(view, side);
        let measured = measured_horizon_row(pixels, side);
        let ok = expected
            .zip(measured)
            .is_some_and(|(e, m)| (e - m).abs() <= HORIZON_TOLERANCE_ROWS);
        all &= ok;
        let (yaw, pitch) = view.yaw_pitch_degrees();
        println!(
            "      eye {eye}: head yaw {yaw:.1}, pitch {pitch:.1}; horizon expected at row {}, drawn at row {}: {}",
            expected.map_or_else(|| "-".to_owned(), |r| format!("{r:.1}")),
            measured.map_or_else(|| "-".to_owned(), |r| format!("{r:.0}")),
            if ok { "ok" } else { "WRONG" }
        );
    }
    if all {
        reached(
            Stage::Frame,
            &format!(
                "{STAND_IN_FRAMES} stand-in frames, the horizon drawn where each eye's pose puts it"
            ),
        );
    }
    Ok(all)
}

/// The horizon line's row in an eye image's centre column: the middle of
/// the run of near-white texels the pattern draws it with (as the client's
/// `vr_frames` measures it).
fn measured_horizon_row(pixels: &[u8], side: u32) -> Option<f32> {
    let side = side as usize;
    let column = side / 2;
    let rows: Vec<usize> = (0..side)
        .filter(|&row| {
            let at = (row * side + column) * 4;
            pixels
                .get(at..at + 3)
                .is_some_and(|rgb| rgb.iter().all(|&c| c > 205))
        })
        .collect();
    let (first, last) = (*rows.first()?, *rows.last()?);
    #[allow(clippy::cast_precision_loss)]
    (last - first <= 8).then_some((first + last) as f32 * 0.5)
}

enum Outcome {
    Shown { frames: u64 },
    NeverReady,
}

fn reached(stage: Stage, what: &str) {
    println!(
        "[{}/{}] {}: {what}",
        stage.number(),
        Stage::ALL.len(),
        stage.name()
    );
}

/// The controllers read each frame through the scheme, for `--controllers`.
struct Probe {
    reader: SessionReader<xr::Vulkan>,
    mapper: Mapper,
    held: [bool; GAMEPAD_BUTTON_COUNT],
    profile: Option<&'static str>,
}

impl Probe {
    fn create(pacer: &OpenXrLoop) -> Result<Self, XrError> {
        let (suggestions, reader) = pacer.attach_controllers()?;
        for suggestion in &suggestions {
            println!(
                "      controller table {} ({} bindings): {}",
                suggestion.profile,
                suggestion.bindings,
                suggestion
                    .refused
                    .map_or_else(|| "taken".to_owned(), |r| format!("REFUSED, {r:?}"))
            );
        }
        let settings = Settings::from_env();
        for warning in &settings.warnings {
            println!("      {warning}");
        }
        println!(
            "      controllers read through the {} scheme",
            settings.scheme.name()
        );
        Ok(Self {
            reader,
            mapper: Mapper::from_settings(&settings, 0.5),
            held: [false; GAMEPAD_BUTTON_COUNT],
            profile: None,
        })
    }

    /// Read a frame; whether any pad button is held.
    fn frame(&mut self) -> bool {
        use mercs_xr::input::ActionReader;
        let state = self.mapper.map(&self.reader.read());
        if state.profile != self.profile {
            println!(
                "      controllers: {}",
                state.profile.unwrap_or("none reported")
            );
            self.profile = state.profile;
        }
        let mut held = state.buttons;
        held[GamepadButton::LeftTrigger.index()] |= state.triggers[0] > 0.5;
        held[GamepadButton::RightTrigger.index()] |= state.triggers[1] > 0.5;
        if held != self.held {
            let names: Vec<String> = GamepadButton::ALL
                .into_iter()
                .filter(|button| held[button.index()])
                .map(|button| format!("{button:?}"))
                .collect();
            println!(
                "      pad: {}",
                if names.is_empty() {
                    "-".to_owned()
                } else {
                    names.join(" + ")
                }
            );
            self.held = held;
        }
        held.iter().any(|held| *held)
    }
}

fn run(duration: Duration, horizon: bool, controllers: bool) -> Result<Outcome, XrError> {
    let loader = loader_path_from_env();
    if let Some(json) = std::env::var_os("XR_RUNTIME_JSON") {
        println!("      XR_RUNTIME_JSON = {}", json.to_string_lossy());
    }
    let mut pacer = OpenXrLoop::start(
        loader.as_deref(),
        "OpenMercs xr_clear",
        &DeviceRequest::default(),
        &mut |stage, line| reached(stage, &line),
    )?;
    let mut probe = if controllers {
        Some(Probe::create(&pacer)?)
    } else {
        None
    };
    let result = frames(&mut pacer, duration, horizon, probe.as_mut());
    // The reader holds the session: let it go before the loop drops its
    // swapchain, session and device, in order.
    drop(probe);
    drop(pacer);
    result
}

fn frames(
    pacer: &mut OpenXrLoop,
    duration: Duration,
    horizon: bool,
    mut probe: Option<&mut Probe>,
) -> Result<Outcome, XrError> {
    let started = Instant::now();
    let mut shown_since: Option<Instant> = None;
    let mut exit_requested = false;
    let mut frames = 0_u64;
    let mut pattern: Option<Horizon> = None;
    let mut swapchain_reported = false;
    let mut last_state = pacer.state();
    loop {
        let pump = pacer.pump()?;
        if pacer.state() != last_state {
            last_state = pacer.state();
            println!("      session {last_state:?}");
        }
        match pump {
            Pump::Exited => return Ok(Outcome::Shown { frames }),
            Pump::Idle => {
                if frames == 0 && started.elapsed() > READY_TIMEOUT {
                    return Ok(Outcome::NeverReady);
                }
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            Pump::Running => {}
        }
        if !exit_requested && shown_since.is_some_and(|since| since.elapsed() >= duration) {
            pacer.request_exit()?;
            exit_requested = true;
        }
        let frame = pacer.begin()?;
        // The controllers between the wait and the draw, as the client
        // reads its pad between its wait and its world.
        let pressed = probe.as_deref_mut().is_some_and(Probe::frame);
        let views = if frame.timing.should_render {
            Some(pacer.locate(&frame)?)
        } else {
            None
        };
        // `begin` made the swapchain at the first frame to draw.
        if !swapchain_reported && let Some((w, h, format, count)) = pacer.swapchain_info() {
            swapchain_reported = true;
            reached(
                Stage::Swapchain,
                &format!("{w}x{h} x{EYES} layers, {format:?}, {count} images as wgpu textures"),
            );
        }
        if horizon
            && pattern
                .as_ref()
                .is_none_or(|p| p.format() != pacer.eye_format())
        {
            pattern = Some(Horizon::new(&pacer.device().device, pacer.eye_format()));
        }
        let queue = pacer.device().queue.clone();
        pacer.end(frame, views.as_ref(), &mut |encoder, targets, eyes| {
            if pressed {
                clear_eyes(encoder, targets, PRESSED_COLOURS);
            } else if let Some(pattern) = &pattern {
                pattern.draw(&queue, encoder, targets, eyes);
            } else {
                clear_eyes(encoder, targets, EYE_COLOURS);
            }
        })?;
        if views.is_some() {
            frames += 1;
            if frames == 1 {
                reached(
                    Stage::Frame,
                    if horizon {
                        "first frame submitted: a world-locked horizon in each eye, left warm, right cool"
                    } else {
                        "first frame submitted: left eye red, right eye blue"
                    },
                );
                shown_since = Some(Instant::now());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Options, parse_args};

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn arguments_default_and_parse() {
        let options = |seconds, stand_in, horizon, controllers| {
            Ok(Options {
                seconds,
                stand_in,
                horizon,
                controllers,
            })
        };
        assert_eq!(parse_args(args(&[])), options(20.0, false, false, false));
        assert_eq!(
            parse_args(args(&["--seconds", "5"])),
            options(5.0, false, false, false)
        );
        assert_eq!(
            parse_args(args(&["--stand-in"])),
            options(20.0, true, false, false)
        );
        assert_eq!(
            parse_args(args(&["--horizon"])),
            options(20.0, false, true, false)
        );
        assert_eq!(
            parse_args(args(&["--controllers", "--seconds", "60"])),
            options(60.0, false, false, true)
        );
        assert_eq!(
            parse_args(args(&["--horizon", "--controllers", "--stand-in"])),
            options(20.0, true, true, true)
        );
        assert!(parse_args(args(&["--seconds", "-1"])).is_err());
        assert!(parse_args(args(&["--seconds"])).is_err());
        assert!(parse_args(args(&["--frames"])).is_err());
    }
}
