//! The shell's last frame stays visible while the flight is assembled.
//! Only the game thread owns the mission. On Windows the outgoing presenter
//! can keep the activity light moving while that thread loads assets. On
//! Linux that thread turns its event loop between pieces of the load, so the
//! desktop finds the game answering ([`breathing`], ADR 0315). On macOS a
//! thread is lent the window's surface and keeps the light moving
//! ([`moving`]).
use crate::ui;
use egui::{Align2, Color32, Rect, pos2, vec2};
use mercs_render::raster::Framebuffer;
use mercs_shell::{Effect, theme::type_ramp};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Mission,
    Terrain,
    Mechs,
    Renderer,
}

pub(crate) fn departure(effect: Option<&Effect>, joining: bool) -> Option<&'static str> {
    if joining {
        return Some("MULTIPLAYER");
    }
    match effect {
        Some(Effect::InstantAction | Effect::InstantActionMission(_)) => Some("INSTANT ACTION"),
        Some(Effect::Launch(_)) => Some("CAMPAIGN"),
        _ => None,
    }
}

const GOLD: Color32 = Color32::from_rgb(249, 180, 61);
const PAPER: Color32 = Color32::from_rgb(251, 247, 232);
const INSET: f32 = 0.073;
const TRACK: f32 = 0.847;

pub(crate) fn draw(ctx: &egui::Context, mode: &str) {
    let screen = ctx.screen_rect();
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("flight-loading"),
    ));
    let (w, h) = (screen.width(), screen.height());
    let scale = (w / 1280.0).min(h / 720.0);
    let left = screen.left() + INSET * w;
    let top = screen.top();
    p.rect_filled(screen, 0.0, Color32::BLACK);
    crate::branding::paint_title_background(ctx, &p, screen);
    // Fade behind the type without obscuring the silhouette.
    let mut veil = egui::Mesh::default();
    for (x, y, alpha) in [(0., 0., 145), (0.74, 0., 0), (0., 1., 222), (0.74, 1., 0)] {
        veil.colored_vertex(
            screen.min + vec2(w * x, h * y),
            Color32::from_black_alpha(alpha),
        );
    }
    veil.add_triangle(0, 1, 2);
    veil.add_triangle(2, 1, 3);
    p.add(veil);
    if let Some((mark, uv, ink)) = crate::branding::wordmark_lettering(ctx) {
        let size = ink * (282.0 * scale / ink.x);
        p.image(
            mark.id(),
            Rect::from_min_size(pos2(left, top + h * 0.1), size),
            uv,
            Color32::WHITE,
        );
    }
    let text = |x, y, words: &str, size, bold, tint| {
        let mut font = ui::font_id(if bold {
            &type_ramp::DISPLAY
        } else {
            &type_ramp::DATA
        });
        font.size = size * scale;
        p.text(pos2(x, top + h * y), Align2::LEFT_CENTER, words, font, tint);
    };
    for i in 0..3 {
        let corner = pos2(left + i as f32 * 10.0 * scale, top + h * 0.442);
        p.rect_filled(
            Rect::from_center_size(corner + vec2(2.5 * scale, 0.0), vec2(5.0, 16.0) * scale),
            0.0,
            GOLD,
        );
    }
    text(left + 40.0 * scale, 0.442, mode, 21.0, false, GOLD);
    text(left - 3.0 * scale, 0.547, "LOADING", 98.0, true, PAPER);
    let foot = Rect::from_min_max(pos2(screen.left(), top + 0.779 * h), screen.max);
    p.rect_filled(foot, 0.0, Color32::from_rgba_unmultiplied(9, 10, 10, 226));
    let cell = (1.0 - 2.0 * INSET) * w / 4.0;
    for (i, name) in ["MISSION", "TERRAIN", "MECHS", "RENDERER"]
        .iter()
        .enumerate()
    {
        let x = left + i as f32 * cell;
        text(x, 0.901, &format!("0{}", i + 1), 17.0, false, GOLD);
        text(x + 36.0 * scale, 0.901, name, 22.0, true, PAPER);
    }
}

// A moving glint marks the current stage. No estimated percentages or delays.
/// The changed rows are the only part the headset needs to upload again.
pub(crate) fn track(frame: &mut Framebuffer, stage: Stage, elapsed: f32) -> std::ops::Range<usize> {
    let w = frame.width as usize;
    let h = frame.height as usize;
    let left = (w as f32 * INSET).round() as usize;
    let y = (h as f32 * TRACK) as usize;
    let rows = y..(y + (h / 160).max(2)).min(h);
    let cell = (w - left * 2) / 4;
    let length = cell.saturating_sub((cell / 20).max(1));
    let light = (elapsed * 0.78).fract() * 1.4 - 0.2;
    for i in 0..4 {
        let start = left + i * cell;
        for row in rows.clone() {
            let bar = &mut frame.colour[row * w + start..row * w + start + length];
            match i.cmp(&(stage as usize)) {
                std::cmp::Ordering::Less => bar.fill([209, 138, 39, 255]),
                std::cmp::Ordering::Greater => bar.fill([76, 68, 58, 255]),
                std::cmp::Ordering::Equal => {
                    for (j, pixel) in bar.iter_mut().enumerate() {
                        let brightness =
                            (1.0 - (j as f32 / length as f32 - light).abs() * 5.0).max(0.0);
                        *pixel = [
                            255,
                            181 + (70.0 * brightness) as u8,
                            56 + (164.0 * brightness) as u8,
                            255,
                        ];
                    }
                }
            }
        }
    }
    rows
}

pub(crate) fn first(frame: &mut Framebuffer) {
    track(frame, Stage::Mission, 0.5);
}

#[cfg(target_os = "windows")]
mod presenter {
    use super::{Framebuffer, Stage, track};
    use crate::hardware::{Hardware, gpu_wait};
    use std::{
        cell::RefCell,
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    struct Active {
        send: mpsc::Sender<Stage>,
        worker: thread::JoinHandle<()>,
    }
    thread_local! {
        static ACTIVE: RefCell<Option<Active>> = const {RefCell::new(None)};
    }

    pub(super) fn start(device: Hardware, mut frame: Framebuffer) {
        let (send, receive) = mpsc::channel();
        let mut device = Box::new(device);
        let worker = thread::Builder::new()
            .name("flight loading".into())
            .spawn(move || {
                let began = Instant::now();
                let mut stage = Stage::Mission;
                loop {
                    match receive.recv_timeout(Duration::from_millis(66)) {
                        Ok(next) => stage = next,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                    track(&mut frame, stage, began.elapsed().as_secs_f32());
                    if let Err(error) = device.show(&frame) {
                        eprintln!("Loading screen unavailable ({error})");
                        break;
                    }
                }
                gpu_wait::release(device, "releasing the loading screen");
            });
        if let Ok(worker) = worker {
            ACTIVE.with(|active| *active.borrow_mut() = Some(Active { send, worker }));
        }
    }

    pub(crate) fn stage(next: Stage) {
        ACTIVE.with(|active| {
            if let Some(display) = active.borrow().as_ref() {
                let _ = display.send.send(next);
            }
        });
    }

    pub(crate) fn finish() {
        if let Some(Active { send, worker }) = ACTIVE.with(|active| active.borrow_mut().take()) {
            drop(send);
            gpu_wait::bounded(
                "finishing the loading screen",
                gpu_wait::bring_up_deadline(),
                move || {
                    let _ = worker.join();
                },
            );
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) use presenter::finish;

pub(crate) mod moving;

#[cfg(target_os = "linux")]
pub(crate) mod breathing;
#[cfg(target_os = "linux")]
pub(crate) use breathing::{Breathing, breathe};

#[cfg(any(target_os = "android", test))]
pub(crate) mod android_input;
#[cfg(target_os = "android")]
pub(crate) use android_input::breathe;

/// During mission assembly Android drains input between load steps.
/// The other non-Linux platforms need no work here.
#[cfg(not(target_os = "linux"))]
pub(crate) struct Breathing<'a> {
    #[cfg(target_os = "android")]
    _input: android_input::LoadingInput,
    _loop: std::marker::PhantomData<&'a mut winit::event_loop::EventLoop<()>>,
}
#[cfg(not(target_os = "linux"))]
impl<'a> Breathing<'a> {
    pub(crate) fn new(_event_loop: &'a mut winit::event_loop::EventLoop<()>) -> Self {
        Self {
            #[cfg(target_os = "android")]
            _input: android_input::LoadingInput::new(),
            _loop: std::marker::PhantomData,
        }
    }

    /// Release the input reader before returning to the window loop.
    pub(crate) fn end(self) {}
}
#[cfg(not(any(target_os = "linux", target_os = "android")))]
#[inline]
pub(crate) fn breathe() {}

#[cfg_attr(target_os = "linux", track_caller)]
pub(crate) fn stage(next: Stage) {
    breathe();
    #[cfg(target_os = "linux")]
    breathing::at_stage(next as usize);
    crate::vr_frames::loading_stage(next);
    #[cfg(target_os = "windows")]
    presenter::stage(next);
    moving::stage(next);
}
#[cfg(not(target_os = "windows"))]
pub(crate) fn finish() {}

/// Scope the old surface to this launch attempt, including an early refusal.
pub(crate) struct Transition;
impl Transition {
    pub(crate) fn new(
        device: &mut Option<crate::hardware::Hardware>,
        layer: &mut Framebuffer,
    ) -> Self {
        #[cfg(target_os = "windows")]
        if let Some(device) = device.take() {
            presenter::start(device, std::mem::replace(layer, Framebuffer::new(1, 1)));
        }
        #[cfg(not(target_os = "windows"))]
        let _ = device;
        moving::start(layer);
        Self
    }
}
impl Drop for Transition {
    fn drop(&mut self) {
        finish();
        moving::finish_waiting();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_flights_change_the_shell_frame() {
        assert_eq!(departure(None, false), None);
        assert_eq!(departure(Some(&Effect::Quit), false), None);
        assert_eq!(departure(Some(&Effect::None), false), None);
        assert_eq!(
            departure(Some(&Effect::InstantAction), false),
            Some("INSTANT ACTION")
        );
        assert_eq!(departure(None, true), Some("MULTIPLAYER"));
    }
    #[test]
    fn activity_and_stage_change_only_the_progress_track() {
        for (w, h) in [(1, 1), (320, 200), (960, 600), (1509, 873), (2560, 720)] {
            let mut frame = Framebuffer::new(w, h);
            first(&mut frame);
            let before = frame.colour.clone();
            track(&mut frame, Stage::Mission, 0.15);
            if w >= 320 {
                assert_ne!(before, frame.colour);
            }
            track(&mut frame, Stage::Renderer, 0.5);
            let until = ((h as f32 * TRACK) as usize) * w as usize;
            assert_eq!(frame.colour[..until], before[..until]);
        }
    }
}
