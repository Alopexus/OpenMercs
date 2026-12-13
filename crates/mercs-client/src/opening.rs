//! The launcher opening and the hidden replay from Options → About.
mod fox;
mod passage;
#[cfg(test)]
mod tests;

use crate::{branding, music, shell_sound::ShellSound, ui::UiHost};
use egui::{Align2, Color32, FontId, Key, Rect, pos2, vec2};
use mercs_render::raster::Framebuffer;
use std::time::Instant;

const FOX_END: f32 = 3.0;
const CARD_START: f32 = 3.44;
const CARD_FADE: f32 = 6.16;
const MENU_START: f32 = 6.78;
const END: f32 = 7.38;
const LOGO_Y: f32 = -52.;

fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub fn soundtrack(library: &music::Library) -> Result<Vec<[f32; 2]>, String> {
    let mut track = library.open(20)?;
    track.start_at(4.53);
    let rate = mercs_audio::music::RATE as f32;
    let count = (END * rate).round() as usize;
    let mut frames = Vec::with_capacity(count);
    track.fill(&mut frames, count)?;
    if frames.len() != count {
        return Err("track 20 ends before the opening finishes".into());
    }
    // Sample-timed ramps keep both ends clean even on a slow first frame.
    for (i, frame) in frames.iter_mut().enumerate() {
        let t = i as f32 / rate;
        let gain = smooth(0., 0.16, t) * (1. - smooth(CARD_FADE, END, t));
        frame[0] *= gain;
        frame[1] *= gain;
    }
    Ok(frames)
}

pub struct Opening {
    start: Option<Instant>,
    skip: bool,
    skipped_at: Option<f32>,
    burst: Option<f32>,
    fox: Option<fox::Fox>,
}

impl Opening {
    pub fn for_launch() -> Option<Self> {
        if std::env::var_os("MERCS_SUPERVISED").is_none()
            || std::env::var_os("MERCS_START_PAGE").is_some()
            || std::env::var("MERCS_SHELL_REDUCED_MOTION").as_deref() == Ok("1")
        {
            return None;
        }
        Some(Self::new())
    }

    fn new() -> Self {
        Self {
            start: None,
            skip: false,
            skipped_at: None,
            burst: None,
            fox: None,
        }
    }

    pub fn fox() -> Self {
        Self {
            fox: Some(fox::Fox::new()),
            ..Self::new()
        }
    }

    pub fn skip(&mut self) {
        self.skip = true;
    }

    // Start decoding immediately. Upload the backdrop once the green pulses
    // have passed. About already has its own backdrop.
    pub fn prepare_title(&self) -> bool {
        self.fox.is_none()
            && self
                .start
                .is_none_or(|start| start.elapsed().as_secs_f32() >= 2.65)
    }

    /// None while this frame belongs to the opening. During the final
    /// dissolve the shell paints normally under a receding black curtain.
    pub fn frame(
        &mut self,
        ui: &mut UiHost,
        layer: &mut Framebuffer,
        music: &mut music::Music,
        sound: &ShellSound,
    ) -> Option<f32> {
        let t = self
            .start
            .get_or_insert_with(|| {
                let effects = (self.fox.is_none() && sound.available()).then(passage::queue);
                music.start_opening();
                sound.start_opening(effects);
                Instant::now()
            })
            .elapsed()
            .as_secs_f32();
        if self.skip && self.skipped_at.is_none() && t < MENU_START {
            self.skipped_at = Some(t);
            music.skip_opening();
            sound.skip_opening();
        }
        self.paint(ui, layer, t)
    }

    fn paint(&mut self, ui: &mut UiHost, layer: &mut Framebuffer, t: f32) -> Option<f32> {
        let exit = self.skipped_at.map(|at| t - at);
        if let Some(age) = exit {
            if age >= 0.17 {
                return Some(smooth(0.17, 0.45, age));
            }
        } else if t >= MENU_START {
            return Some(smooth(MENU_START, END, t));
        }
        let fade = exit.map_or(1., |age| 1. - smooth(0., 0.17, age));
        let mut pointer = None;
        let replay = self.fox.is_some();
        let (paint, _) = ui.run((layer.width, layer.height), |ctx| {
            let rect = ctx.screen_rect();
            ctx.input(|i| {
                pointer = i
                    .pointer
                    .hover_pos()
                    .map(|p| (p - rect.center()) / (rect.size() * 0.5));
                if [Key::Escape, Key::Enter, Key::Space]
                    .iter()
                    .any(|&key| i.key_pressed(key))
                {
                    self.skip();
                }
                if i.pointer.primary_pressed() {
                    if !replay || self.burst.is_some_and(|at| at < t) || t >= FOX_END {
                        self.skip();
                    } else {
                        self.burst = Some(t);
                    }
                }
            });
            if !replay || t >= CARD_START {
                card(ctx, replay, t, fade);
            }
        });
        if let Some(fox) = &mut self.fox
            && t < CARD_START
        {
            let opacity = fade * (1. - smooth(FOX_END, CARD_START, t));
            fox.draw(layer, t, pointer, self.burst, opacity);
        } else {
            layer.colour.fill([0, 0, 0, 255]);
            paint.paint(layer);
            if !replay {
                passage::light(layer, t, fade);
            }
        }
        None
    }
}

pub fn curtain(ctx: &egui::Context, visible: f32) {
    ctx.debug_painter().rect_filled(
        ctx.screen_rect(),
        0.,
        Color32::from_black_alpha(((1. - visible) * 255.) as u8),
    );
}

fn card(ctx: &egui::Context, replay: bool, t: f32, fade: f32) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let unit = (screen.height() / 720.).min(screen.width() / 760.);
    let center = screen.center()
        + if replay {
            egui::Vec2::ZERO
        } else {
            passage::shake(t) * unit
        };
    let out = fade * (1. - smooth(CARD_FADE, MENU_START - 0.08, t));
    let alpha = |start| out * smooth(start, start + 0.48, t);
    let at = |y| pos2(center.x, center.y + y * unit);
    let text = |y, size, family: &'static str, colour: Color32, delay, label: &str| {
        painter.text(
            at(y),
            Align2::CENTER_CENTER,
            label,
            FontId::new(size * unit, egui::FontFamily::Name(family.into())),
            colour.gamma_multiply(alpha(delay)),
        );
    };
    if let Some((texture, uv, size)) = branding::wordmark_lettering(ctx) {
        let width = if replay { 562. } else { 610. } * unit;
        let rect = Rect::from_center_size(
            at(if replay { -65. } else { LOGO_Y }),
            vec2(width, width * size.y / size.x),
        );
        painter.image(
            texture.id(),
            rect,
            uv,
            Color32::WHITE.gamma_multiply(if replay {
                alpha(CARD_START)
            } else {
                out * smooth(0., 0.88, t)
            }),
        );
    }
    text(
        22.,
        18.,
        "mono-400",
        Color32::from_rgb(244, 173, 91),
        if replay { CARD_START + 0.20 } else { 2.85 },
        "openmercs.com",
    );
    let footer = screen.height() * 0.5 / unit - 70.;
    let grey = Color32::from_rgb(166, 177, 188);
    let notice = if replay { CARD_START + 0.22 } else { 1.03 };
    text(
        footer,
        17.,
        "body-500",
        grey,
        notice,
        "OpenMercs is an independent fan project created by Alopex.",
    );
    text(
        footer + 24.,
        17.,
        "body-400",
        grey,
        notice,
        "Unaffiliated with and not endorsed by the BattleTech or MechWarrior rights holders.",
    );
}
