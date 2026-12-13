//! **Classic's HUD in a headset** (wave 5, B9; the owner's Q4 of stage 4,
//! 2026-10-18; ADR 0046, section 24, a placeholder).
//!
//! Under the original's HUD a headset drew no HUD at all, only `vr_hud`'s
//! green aim cross: the original's HUD is a desktop overlay, drawn over the
//! finished frame in the frame's own pixels, and a headset's eyes are not
//! that frame. The owner: "I'm now considering if we could project the
//! classic hud about 10 meters out in front of the player's view in the
//! headset and handle the classic hud that way within the headset", and,
//! after the coordinator's two cautions, "The target box should be drawn per
//! eye at the world's depth, I agree, and I agree that the plane should be
//! locked as well. I think fixed should probably be the default with an
//! option to enable horizon as well."
//!
//! So **the original's HUD is drawn on one plane ahead**, N06's single plane
//! as the head HUD's distance and width set it (10 m and 55 degrees by
//! default, his wave 4 Q14): the recovered drawing
//! (`mercs_render::hud_original::draw_on`, as the desktop composes it, its
//! start-up and shutdown sets and its palette) into a canvas of the
//! original's own largest frame, [`CANVAS`], 1024 by 768, whose art the
//! 1024-by-768 variant draws one to one; the canvas is then seen through each
//! eye on the plane, with no depth test, as the menu is (`Hardware::vr_panel`).
//!
//! **Locked, never rolling with the head** ([`Lock`]): fixed in the cockpit
//! by default (the plane faces the cockpit's eye along the cockpit's
//! forward, rides the cockpit's bounce and jolt as what else is fixed in it
//! does, B6, and is seen through each eye's cockpit pass), or held to the
//! horizon (it turns with the head's heading, level, at the cockpit eye's
//! height). The setting is `graphics.json`'s `vr_hud.classic`, stepped on
//! the mission menu's *HUD layout* row under the original's HUD and on the
//! Graphics tab; [`LOCK_ENV`] (`cockpit`, `horizon` or `off`) wins while it
//! is set, `off` drawing what a headset drew before (the control).
//!
//! **What marks the world stays off the plane.** A mark the original draws
//! at a place in the world, on a plane ten metres out, would stand off a
//! target hundreds of metres away, and stand off it differently in each eye
//! (the two eyes see the plane 6.4 cm apart, 0.37 degrees at 10 m, a target
//! at 400 m barely apart), so it would double. The census of what
//! `draw_on` draws, sorted:
//!
//! - **On the plane** (panels, placed by the frame and not by the world):
//!   the message bar and the Command Computer, the tracking line, the weapon
//!   columns and labels, the six panes (the wireframe, the target pane, the
//!   speed, altitude and heat panes), the target readout, the objectives,
//!   AUTOPILOT and MASC, the compass, the radar and its blips, and the
//!   target's **edge marker** when the target stands off the plane (a
//!   direction at the HUD's edge, not a place: computed against the plane as
//!   the desktop computes it against its frame, [`screen_view`]).
//! - **Per eye, at the world's depth** (`hud_original::draw_marks_on`): the
//!   reticle at the aim (in place of `vr_hud`'s green cross, which the
//!   original's own reticle replaces), the target box's corners round the
//!   target (and the nav point's shape on one), the lock-on flourish closing
//!   onto it, and the shot marks (an instrument, off by default). Each eye
//!   projects the target and the aim through its own lens
//!   (`Client::target_screen`, the box's half-size the original's extent
//!   over depth), and the marks' art is drawn at the plane's own scale in
//!   that eye ([`eye_scale`]), so they keep the desktop's proportion to the
//!   panels.
//!
//! **The panes' pictures** (B10, the owner's Q8 of stage 5: "I would like
//! to render the target's picture into the plane"): the desktop renders
//! them into its frame under the HUD before it draws (`render_view_panes`):
//! the target pane's view of the target (mode 8), and a pane set to a
//! camera view (modes 3 to 7: rear, own and down views, the map pane and
//! the weapon view). B9's plane left them out, so its target pane drew the
//! software path's picture, the target's wireframe (the paper doll the
//! owner saw), and a camera pane was empty. Now the same pass renders them
//! into the plane's canvas first, on the software rasteriser
//! ([`render_panes`]), and the panels are drawn over them as on the
//! desktop; [`PANES_ENV`] `off` leaves them out (B9's plane, the control).
//! The Enhanced HUD's headset layouts are untouched, and none of this runs
//! on the desktop or under the Enhanced HUD.
//!
//! Presentation only: nothing here reaches the simulation, a recording, a
//! replay or the desktop's frame. The lock is the machine's (`graphics.json`),
//! not the career's, so no `RULE` version stores it.

use std::cell::RefCell;

use mercs_render::camera::ViewMode;
use mercs_render::hud::{HudState, TargetScreen};
use mercs_render::hud_original::{self, HudArtRef};
use mercs_render::math::Vec3;
use mercs_render::overlay::Rect;
use mercs_render::raster::Framebuffer;

use crate::views::{Lens, Tangents, View};
use crate::vr_head::Frame;
use crate::vr_hud::Plane;

use super::layout::{Frames, Lock as PlaneLock};

/// `cockpit` (the default), `horizon` or `off`: Classic's HUD in a headset,
/// over the saved setting.
pub const LOCK_ENV: &str = "MERCS_VR_CLASSIC_HUD";

/// **The canvas the original's HUD is drawn into**, pixels: the original's
/// own largest frame, whose art variant (1024 by 768) it draws one to one.
pub const CANVAS: (u32, u32) = (1024, 768);

/// `vr_hud`'s near plane, world units.
const NEAR: f32 = 5.0;

/// **What Classic's HUD plane follows.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lock {
    /// **Fixed in the cockpit** (the default, the owner's "fixed should
    /// probably be the default"): ahead of the cockpit's eye along its
    /// forward, riding its bounce and jolt.
    #[default]
    Cockpit,
    /// **Held to the horizon** ("an option to enable horizon as well"): it
    /// turns with the head's heading and stays level at the eye's height.
    Horizon,
}

impl Lock {
    /// Both, in the order the menus step through them.
    pub const ALL: [Lock; 2] = [Lock::Cockpit, Lock::Horizon];

    /// Its word, as the lever and the settings file write it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Cockpit => "cockpit",
            Self::Horizon => "horizon",
        }
    }

    /// The settings rows' choice for it: where the plane is fixed.
    #[must_use]
    pub const fn button(self) -> &'static str {
        match self {
            Self::Cockpit => "COCKPIT",
            Self::Horizon => "HORIZON",
        }
    }

    /// **The layouts' lock it stands for**: the cockpit's frame, or the
    /// head's heading held level.
    #[must_use]
    pub const fn plane_lock(self) -> PlaneLock {
        match self {
            Self::Cockpit => PlaneLock::Cockpit,
            Self::Horizon => PlaneLock::Horizon,
        }
    }
}

/// **The lock a flight draws**: `None` where it draws no Classic HUD
/// (the lever's `off`), and whether the lever decided it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen {
    pub lock: Option<Lock>,
    pub lever: bool,
}

/// **The lever's word over `saved`**: unset or empty the setting; `Err`
/// beside the setting says why a word does not read.
#[must_use]
pub fn read(word: Option<&str>, saved: Lock) -> (Chosen, Option<String>) {
    let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return (
            Chosen {
                lock: Some(saved),
                lever: false,
            },
            None,
        );
    };
    let lock = match word.to_ascii_lowercase().as_str() {
        "cockpit" | "fixed" | "on" | "1" => Some(Some(Lock::Cockpit)),
        "horizon" => Some(Some(Lock::Horizon)),
        "off" | "0" | "none" => Some(None),
        _ => None,
    };
    match lock {
        Some(lock) => (Chosen { lock, lever: true }, None),
        None => (
            Chosen {
                lock: Some(saved),
                lever: false,
            },
            Some(format!(
                "vr: {LOCK_ENV}={word} is not cockpit, horizon or off; the setting stands"
            )),
        ),
    }
}

/// **This flight's lock** over the saved setting, a word that does not read
/// said once.
#[must_use]
pub fn chosen() -> Chosen {
    if let Some(lock) = *OVERRIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
    {
        return Chosen {
            lock: Some(lock),
            lever: false,
        };
    }
    static WARNED: std::sync::Once = std::sync::Once::new();
    let word = std::env::var(LOCK_ENV).ok();
    let (chosen, warning) = read(word.as_deref(), super::saved().classic);
    WARNED.call_once(|| {
        if let Some(line) = warning {
            println!("{line}");
        }
    });
    chosen
}

/// A review's override of the lock (`--probe vr-classic-review`), over the
/// lever and the setting.
static OVERRIDE: std::sync::Mutex<Option<Lock>> = std::sync::Mutex::new(None);

/// **Draw Classic's HUD under `lock`** until set again; `None` hands it back
/// to the lever and the setting. For a review only.
pub fn set_override(lock: Option<Lock>) {
    *OVERRIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = lock;
}

/// **The plane's frame** under `lock`: the cockpit's, or the head's heading
/// held level about the head's middle ([`Frames::of`]).
#[must_use]
pub fn plane_frame(lock: Lock, frames: &Frames) -> Frame {
    frames.of(lock.plane_lock())
}

/// **The plane**, [`CANVAS`] at `distance` (world units) and `degrees`
/// across, its middle straight ahead of the frame's eye.
#[must_use]
pub fn plane(frame: Frame, distance: f32, degrees: f32) -> Plane {
    Plane::with_field(frame, CANVAS, distance, degrees)
}

/// **The plane's pixels a radian**: half the canvas's width over the
/// tangent of half its width.
#[must_use]
pub fn plane_focal(degrees: f32) -> f32 {
    CANVAS.0 as f32 * 0.5 / (degrees * 0.5).to_radians().tan()
}

/// **An eye's pixels a radian**: its height over its lens's span in
/// tangents, as the target's marks are sized (B8).
#[must_use]
pub fn eye_focal(eye: &View) -> f32 {
    let t = eye.lens.tangents();
    eye.size().1 as f32 / (t.up - t.down).max(1e-3)
}

/// **An eye's pixels for one of the plane's**, at its middle: what the
/// marks drawn per eye are scaled by, so they subtend what the plane's art
/// does.
#[must_use]
pub fn eye_scale(eye: &View, degrees: f32) -> f32 {
    eye_focal(eye) / plane_focal(degrees)
}

/// **The plane as a screen** (the target's edge marker): a view from the
/// frame's eye along the plane's middle whose field is the plane's, its
/// rectangle the canvas, so `Client::target_screen` places the target on
/// it as the desktop places it on its frame.
#[must_use]
pub fn screen_view(frame: Frame, degrees: f32) -> View {
    let across = (degrees * 0.5).to_radians().tan();
    let up = across * CANVAS.1 as f32 / CANVAS.0 as f32;
    View {
        rect: Rect::new(0, 0, CANVAS.0 as i32, CANVAS.1 as i32),
        lens: Lens::OffAxis(Tangents {
            left: -across,
            right: across,
            down: -up,
            up,
        }),
        forward: frame.forward,
        up: frame.up,
        offset: frame.offset,
        cockpit: None,
    }
}

/// **A ring of the lock-on flourish moved into an eye**: from the plane's
/// screen, where it closes about the target at `on_plane`, to the eye,
/// where the target stands at `in_eye`, `scale` eye pixels a plane pixel.
#[must_use]
pub fn ring_in_eye(
    ring: mercs_render::hud::LockOnRing,
    on_plane: (i32, i32),
    in_eye: (i32, i32),
    scale: f32,
) -> mercs_render::hud::LockOnRing {
    #[allow(clippy::cast_possible_truncation)]
    let at = |d: i32| (d as f32 * scale).round() as i32;
    mercs_render::hud::LockOnRing {
        centre: (
            in_eye.0 + at(ring.centre.0 - on_plane.0),
            in_eye.1 + at(ring.centre.1 - on_plane.1),
        ),
        half: (at(ring.half.0), at(ring.half.1)),
        angle: ring.angle,
    }
}

/// **The state the plane draws**: everything but the marks; the target's
/// screen kept only as an edge marker (`plane_target` off the plane).
#[must_use]
pub fn panels_of(state: &HudState, plane_target: Option<TargetScreen>) -> HudState {
    let mut panels = *state;
    panels.reticle = None;
    panels.lead = None;
    panels.lock_on = mercs_render::hud::LockOn::default();
    panels.shot_marks = [None; mercs_render::hud::SHOT_MARKS];
    if let Some(target) = panels.target.as_mut() {
        target.screen = match plane_target {
            Some(off @ TargetScreen::OffScreen { .. }) => Some(off),
            _ => None,
        };
    }
    panels
}

thread_local! {
    /// The canvas, kept between frames so a frame allocates nothing.
    static LAYER: RefCell<Option<Framebuffer>> = const { RefCell::new(None) };
}

/// **Draw Classic's HUD in the eyes**, as `vr_hud::draw` asks before its
/// own: `Ok(false)` (nothing drawn) under the Enhanced HUD, with the lever
/// `off`, or without the original's art, so the caller draws what it drew
/// before; `Ok(true)` once the plane and each eye's marks are drawn.
/// `frame` is the cockpit's frame (`HeadFrames::world`), `ride` the
/// interior's move this frame (`vr_hud::map_mfd::ride`) and `read` the
/// glance's reading of the head, for the trace.
pub fn draw(
    hardware: &mut crate::hardware::Hardware,
    client: &crate::Client,
    view: ViewMode,
    frame: Frame,
    ride: [f32; 3],
    eyes: &[View],
    read: super::GlanceRead,
) -> Result<bool, String> {
    if crate::enhanced_hud::enabled() || client.hud_host {
        return Ok(false);
    }
    let Some(art) = client.hud_art.as_ref() else {
        return Ok(false);
    };
    let chosen = chosen();
    let Some(lock) = chosen.lock else {
        return Ok(false);
    };
    let placed = super::resolved();
    let (distance, degrees) = (placed.placement.distance(), placed.placement.size());
    let frames = Frames {
        head: super::head_frame(eyes).unwrap_or(frame),
        cockpit: Frame {
            offset: Vec3::new(ride[0], ride[1], ride[2]),
            ..frame
        },
    };
    let on = plane_frame(lock, &frames);
    let plane = plane(on, distance, degrees);
    let riding = lock == Lock::Cockpit;
    announce(lock, chosen.lever, &placed, art, eyes.first());
    // **The state as the desktop builds it**, its sets for the canvas.
    let mut state = client.hud_original();
    if let Some(sets) = client.set_frame(CANVAS, client.hud_frame_ticks.take()) {
        crate::apply_set_frame(&mut state, &sets);
    }
    state.enhanced = false;
    // Nothing paints the radar's pane before the plan (`0x1004F802` fills
    // only for the map), so the world shows through it, as on the desktop.
    state.radar_pane_rendered = true;
    client.note_combat(&state);
    let anchor = client.placement(view).eye;
    // **The target against the plane as a screen**: its edge marker, and
    // the lock-on flourish's centre.
    let screen = screen_view(on, degrees);
    let screen_mvp = screen
        .lens
        .projection(NEAR, 1_000_000.0)
        .multiply(screen.view_matrix(anchor));
    let plane_target = client.target_screen(screen_mvp, CANVAS.0, CANVAS.1);
    if let Some(target) = state.target.as_mut() {
        target.screen = plane_target;
    }
    client.step_lock_on(&state, CANVAS);
    state.lock_on = client.lock_on.get();
    let colours = crate::hud_palette(client);
    // **The plane's canvas**: the panes' pictures, then the panels, drawn
    // once for both eyes.
    let revision = crate::ui::next_revision();
    LAYER.with(|held| -> Result<(), String> {
        let mut held = held.borrow_mut();
        let layer = held.get_or_insert_with(|| Framebuffer::new(CANVAS.0, CANVAS.1));
        layer.colour.fill([0, 0, 0, 0]);
        if panes_on() {
            let drawn = render_panes(layer, client, art, &mut state);
            note_panes(&drawn);
        }
        let panels = panels_of(&state, plane_target);
        {
            let art_ref = HudArtRef {
                art,
                colours: &colours,
                scale: None,
            };
            let mut canvas = mercs_render::hud_canvas::FramebufferCanvas::new(layer, &colours);
            hud_original::draw_on(&mut canvas, CANVAS, &panels, &art_ref);
        }
        for eye in eyes {
            let seen = if riding {
                eye.cockpit_pass(NEAR).0
            } else {
                *eye
            };
            hardware.vr_panel(layer, revision, &plane.inverse(&seen), eye.rect)?;
        }
        Ok(())
    })?;
    // **Each eye's marks at the world's depth**: the reticle at the aim,
    // the box round the target, the flourish closing onto it, the shot
    // marks, each projected through the eye's own lens.
    let (origin, direction, reach) = client.runtime.presentation_aim_ray();
    let reach = if reach.is_finite() { reach } else { 150_000.0 };
    #[allow(clippy::cast_possible_truncation)]
    let aim = Vec3::new(
        (f64::from(origin.x) - f64::from(anchor.x) + f64::from(direction.x) * f64::from(reach))
            as f32,
        (f64::from(origin.y) - f64::from(anchor.y) + f64::from(direction.y) * f64::from(reach))
            as f32,
        (f64::from(origin.z) - f64::from(anchor.z) + f64::from(direction.z) * f64::from(reach))
            as f32,
    );
    // **The trace's HUD columns**: the head's gaze, and the plane's middle
    // in each eye (`vr_hud_place::noted` reads a plane of the status HUD's
    // canvas, so it is handed this plane shifted to put that canvas's
    // middle on this one's).
    let shift = |a: Vec3, k: f32| Vec3::new(a.x * k, a.y * k, a.z * k);
    let (dx, dy) = (
        CANVAS.0 as f32 * 0.5 - crate::vr_hud::CANVAS.0 as f32 * 0.5,
        CANVAS.1 as f32 * 0.5 - crate::vr_hud::CANVAS.1 as f32 * 0.5,
    );
    let noted_plane = Plane {
        origin: Vec3::new(
            plane.origin.x + shift(plane.right, dx).x + shift(plane.down, dy).x,
            plane.origin.y + shift(plane.right, dx).y + shift(plane.down, dy).y,
            plane.origin.z + shift(plane.right, dx).z + shift(plane.down, dy).z,
        ),
        right: plane.right,
        down: plane.down,
    };
    super::note(Some(super::Noted {
        pitch_down: read.pitch_down,
        gaze: read.gaze,
        at: read.at,
        ride_cm: Some(
            ride.iter().map(|c| c * c).sum::<f32>().sqrt() * 100.0 / crate::views::UNITS_PER_METRE,
        ),
        ..super::noted(&placed, &noted_plane, eyes, Some(aim))
    }));
    let plane_centre = match plane_target {
        Some(TargetScreen::OnScreen { x, y, .. } | TargetScreen::OffScreen { x, y }) => (x, y),
        None => (CANVAS.0 as i32 / 2, CANVAS.1 as i32 / 2),
    };
    let base = hud_original::art_scale(art, CANVAS.1 as i32);
    let marks: Vec<(HudState, f32, (u32, u32), Rect)> = eyes
        .iter()
        .map(|eye| {
            let k = eye_scale(eye, degrees);
            let size = eye.size();
            let mvp = eye
                .lens
                .projection(NEAR, 1_000_000.0)
                .multiply(eye.view_matrix(anchor));
            let mut marked = state;
            #[allow(clippy::cast_possible_truncation)]
            let reticle = crate::vr_hud::project(eye, aim)
                .map(|p| (p[0].round() as i32, p[1].round() as i32));
            marked.reticle = reticle;
            let in_eye = match client.target_screen(mvp, size.0, size.1) {
                Some(TargetScreen::OnScreen { x, y, half }) => Some(TargetScreen::OnScreen {
                    x: x + eye.rect.x,
                    y: y + eye.rect.y,
                    half,
                }),
                _ => None,
            };
            if let Some(target) = marked.target.as_mut() {
                target.screen = in_eye;
            }
            // The flourish where the eye sees the target, at the eye's scale.
            marked.lock_on.rings = match in_eye {
                Some(TargetScreen::OnScreen { x, y, .. }) => state
                    .lock_on
                    .rings
                    .map(|r| r.map(|r| ring_in_eye(r, plane_centre, (x, y), k))),
                _ => [None; mercs_render::hud::LOCK_ON_RINGS],
            };
            marked.shot_marks = if client.show_shot_marks {
                client
                    .shot_marks(mvp, size.0, size.1)
                    .map(|m| m.map(|(x, y)| (x + eye.rect.x, y + eye.rect.y)))
            } else {
                [None; mercs_render::hud::SHOT_MARKS]
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let scaled = (
                (CANVAS.0 as f32 * k).round().max(1.0) as u32,
                (CANVAS.1 as f32 * k).round().max(1.0) as u32,
            );
            (marked, base * k, scaled, eye.rect)
        })
        .collect();
    let art_ref = HudArtRef {
        art,
        colours: &colours,
        scale: None,
    };
    let size = hardware.size();
    crate::draw_original_hud(hardware, size, None, &art_ref, |canvas| {
        for (marked, scale, scaled, rect) in &marks {
            let art_eye = HudArtRef {
                art,
                colours: &colours,
                scale: Some(*scale),
            };
            hud_original::draw_marks_on(canvas, *scaled, marked, &art_eye, Some(*rect));
        }
    });
    Ok(true)
}

/// `on` (the default) or `off`: the panes' pictures (the target's, mode 8;
/// a camera pane's view, modes 3 to 7) rendered into Classic's plane, as
/// the desktop renders them into its frame under the HUD (B10). `off`
/// leaves them out, as B9 drew the plane (the control): the target pane
/// then shows the target's wireframe, the software path's picture.
pub const PANES_ENV: &str = "MERCS_VR_CLASSIC_PANES";

/// **The lever's word**: unset or empty on; `Err` says why a word does not
/// read (on then stands).
pub fn panes_of(word: Option<&str>) -> Result<bool, String> {
    let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return Ok(true);
    };
    match word.to_ascii_lowercase().as_str() {
        "on" | "1" | "yes" => Ok(true),
        "off" | "0" | "no" => Ok(false),
        _ => Err(format!(
            "vr: {PANES_ENV}={word} is not on or off; the panes' pictures are drawn on Classic's plane"
        )),
    }
}

/// **This flight's word on the panes' pictures**, read once and said once.
fn panes_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let word = std::env::var(PANES_ENV).ok();
        let on = panes_of(word.as_deref()).unwrap_or_else(|warning| {
            println!("{warning}");
            true
        });
        println!(
            "vr: Classic's plane {} the panes' pictures (the target's in the target pane, mode 8; a camera pane's view, modes 3 to 7), {} ({PANES_ENV}{})",
            if on { "renders" } else { "leaves out" },
            if on {
                "rendered into its canvas on the CPU as the desktop renders them into its frame, under the HUD"
            } else {
                "so the target pane shows the target's wireframe"
            },
            if word.is_some() { " set" } else { "" }
        );
        on
    })
}

/// **What the panes drew into the canvas this frame**: each pane's mode and
/// rectangle, whether the target's picture was among them, and the
/// rasteriser's counts.
#[derive(Debug, Clone, Default)]
pub struct PanesDrawn {
    pub panes: Vec<(u8, Rect)>,
    pub target: bool,
    pub stats: mercs_render::raster::DrawStats,
}

/// **The panes' pictures into the plane's canvas** (B10, the owner's Q8 of
/// stage 5: "I would like to render the target's picture into the plane"):
/// the desktop's own pass (`render_view_panes`: the frame's blanks decided,
/// then each pane in a picture mode rendered into its rectangle, the target
/// pane's `target_pane_rendered` set so the panels outline it rather than
/// drawing the wireframe), on the software rasteriser over the canvas
/// (whose pixels it writes opaque, so the plane shows them over the world
/// as the desktop's frame does). The panels are drawn over it after, as on
/// the desktop. Nothing outside the running set, as the desktop's pass.
pub fn render_panes(
    layer: &mut Framebuffer,
    client: &crate::Client,
    art: &mercs_assets::hud_art::HudArt,
    state: &mut HudState,
) -> PanesDrawn {
    use mercs_render::device::Device;
    let space = hud_original::Space::new(CANVAS.0 as i32, CANVAS.1 as i32);
    let mut stats = mercs_render::raster::DrawStats::default();
    let lights = client.point_lights();
    {
        let mut device = mercs_render::software::SoftwareDevice::new(layer, &client.world.images);
        crate::render_view_panes(&mut device, client, art, space, state, &lights, &mut stats);
        device.frame_boundary();
    }
    let running = state.lifecycle == mercs_render::hud::Lifecycle::Running && state.hud_on;
    PanesDrawn {
        panes: if running {
            hud_original::view_panes(art, space, &client.pane_modes, &state.pane_blanked)
        } else {
            Vec::new()
        },
        target: state.target_pane_rendered,
        stats,
    }
}

/// The log's line the first time a pane's picture reaches the plane.
fn note_panes(drawn: &PanesDrawn) {
    static NOTED: std::sync::Once = std::sync::Once::new();
    if drawn.panes.is_empty() {
        return;
    }
    NOTED.call_once(|| {
        println!(
            "vr: Classic's plane drew its first panes' pictures: {} (the target's picture {}); {} triangles rasterised, {} submitted",
            drawn
                .panes
                .iter()
                .map(|(mode, rect)| format!(
                    "mode {mode} at {}x{} from ({}, {})",
                    rect.width, rect.height, rect.x, rect.y
                ))
                .collect::<Vec<_>>()
                .join(", "),
            if drawn.target { "rendered" } else { "not rendered" },
            drawn.stats.rasterised,
            drawn.stats.submitted
        );
    });
}

/// The log's line, once a flight.
fn announce(
    lock: Lock,
    lever: bool,
    placed: &super::Resolved,
    art: &mercs_assets::hud_art::HudArt,
    eye: Option<&View>,
) {
    static ANNOUNCED: std::sync::Once = std::sync::Once::new();
    ANNOUNCED.call_once(|| {
        let degrees = placed.placement.size();
        let (scale, glyph) = eye.map_or((0.0, 0.0), |eye| {
            let k = eye_scale(eye, degrees);
            let base = hud_original::art_scale(art, CANVAS.1 as i32);
            #[allow(clippy::cast_precision_loss)]
            let height = art.font.height as f32;
            (k, height * base * k)
        });
        println!(
            "vr: Classic's HUD drawn on one plane {} ({LOCK_ENV}{}), {:.2} m ahead and {} degrees across, the original's {}x{} canvas (art variant {}, magnified {:.2}); {scale:.2} eye pixels a canvas pixel, its {}-pixel font {glyph:.1} eye pixels tall; the reticle, the target box, its edge marker off the plane aside, the lock-on flourish and the shot marks drawn per eye at the world's depth",
            match lock {
                Lock::Cockpit => "fixed in the cockpit",
                Lock::Horizon => "held to the horizon",
            },
            if lever { " set" } else { "" },
            f32::from(placed.placement.distance_cm) / 100.0,
            placed.placement.size_degrees,
            CANVAS.0,
            CANVAS.1,
            art.resolution,
            hud_original::art_scale(art, CANVAS.1 as i32),
            art.font.height,
        );
    });
}

#[cfg(test)]
#[path = "vr_hud_classic_tests.rs"]
mod tests;
