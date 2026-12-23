//! Client-owned native movie playback. The helper is a replaceable process;
//! indexed frames/PCM cross a bounded pipe, never native pointers.
pub mod native;
mod sound;
use native::{Event, Info, Worker};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Once,
    Hold,
    Loop,
}
#[derive(Clone, Copy, Default)]
enum Command {
    #[default]
    Pause,
    Replay,
    Skip,
}
#[derive(Clone, Default)]
struct View {
    texture: Option<egui::TextureHandle>,
    status: String,
    paused: bool,
    ended: bool,
    position: f64,
    duration: f64,
    presenting: bool,
}
#[derive(Default)]
pub struct Player {
    pub(crate) letter_volume: Option<f32>,
    /// A clip that is someone speaking over a still or a map (a contract's
    /// briefing), and so follows the player's level for speech. Any other
    /// is a film, its sound already mixed, and follows the master alone.
    pub(crate) spoken: bool,
    key: Option<String>,
    path: Option<PathBuf>,
    worker: Option<Worker>,
    info: Option<Info>,
    texture: Option<egui::TextureHandle>,
    sound: Option<sound::Sound>,
    frame: u32,
    start: Option<Instant>,
    pause: Option<Instant>,
    held: Duration,
    ended: bool,
    status: String,
    last_progress: Option<Instant>,
    policy: Option<Policy>,
    max_lateness: f64,
}
pub fn requested(shell: &mercs_shell::Shell) -> Option<String> {
    match shell.screen {
        // The credits between the ending's film and its page keep the film,
        // played, so that the page does not play it again.
        mercs_shell::Screen::Cinematic if shell.credits_lead_to_the_ending() => {
            shell.ending_film().map(str::to_owned)
        }
        mercs_shell::Screen::Cinematic => shell
            .cinematic()
            .and_then(|c| c.resource())
            .map(str::to_owned),
        mercs_shell::Screen::Takeoff => Some("MTO".into()),
        mercs_shell::Screen::Briefing => shell
            .contract
            .as_ref()
            .map(|c| mercs_shell::shell::briefing_clip(c).to_owned()),
        mercs_shell::Screen::Ending => shell.ending_film().map(str::to_owned),
        _ => None,
    }
}
pub(crate) fn root() -> PathBuf {
    if let Some(path) = std::env::var_os("MERCS_MEDIA") {
        return path.into();
    }
    let parent = crate::install::start_archive()
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .to_path_buf();
    std::fs::read_dir(&parent)
        .ok()
        .and_then(|d| {
            d.filter_map(Result::ok)
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("smk"))
                .map(|e| e.path())
        })
        .unwrap_or(parent.join("SMK"))
}
impl Player {
    pub fn advance_shell(&mut self, shell: &mut mercs_shell::Shell) -> mercs_shell::Effect {
        if let Some(film) = shell.cinematic().and_then(|c| c.resource())
            && self.key.as_deref() == Some(film)
            && self.ended
        {
            let failure = (!matches!(self.status.as_str(), "Video complete" | "Video skipped"))
                .then(|| format!("{film}: {}", self.status));
            let effect = shell.finish_cinematic();
            if let Some(failure) = failure {
                shell.notice = Some(match shell.notice.take() {
                    Some(notice) => format!("{notice} · {failure}"),
                    None => failure,
                });
            }
            self.sync(requested(shell));
            return effect;
        }
        if shell.credits_due() && self.key.as_deref() == shell.ending_film() && self.ended {
            shell.ending_film_over();
        }
        if shell.screen == mercs_shell::Screen::Takeoff
            && self.key.as_deref() == Some("MTO")
            && self.ended
        {
            shell.finish_takeoff();
            self.sync(requested(shell));
        }
        mercs_shell::Effect::None
    }
    pub fn active(&self) -> bool {
        self.worker.is_some() && self.pause.is_none() && !self.ended
    }
    fn elapsed(&self) -> f64 {
        // Audio consumption is the presentation clock while PCM is queued.
        // Silent clips and an exhausted/missing device use the monotonic clock.
        if self.start.is_some()
            && let Some(sound) = &self.sound
            && sound.available()
        {
            let pcm = sound.pcm.lock().unwrap_or_else(|e| e.into_inner());
            if !pcm.empty() {
                return pcm.position();
            }
        }
        self.start.map_or(0.0, |start| {
            self.pause
                .unwrap_or_else(Instant::now)
                .saturating_duration_since(start)
                .saturating_sub(self.held)
                .as_secs_f64()
        })
    }
    fn stop(&mut self) {
        self.worker = None;
        self.sound = None;
        self.ended = true;
    }
    pub fn report(&self) -> String {
        format!(
            "{} / {} decoded frames; {}; maximum frame lateness {:.3}s",
            self.frame,
            self.info.as_ref().map_or(0, |i| i.frames),
            self.status,
            self.max_lateness
        )
    }
    pub fn completed(&self) -> bool {
        self.ended
    }
    pub fn successful(&self) -> bool {
        self.status == "Video complete"
    }
    pub fn playback_seconds(&self) -> f64 {
        self.elapsed()
    }
    fn replay(&mut self) {
        self.stop();
        self.frame = 0;
        self.start = None;
        self.pause = None;
        self.held = Duration::ZERO;
        self.info = None;
        self.ended = false;
        self.last_progress = Some(Instant::now());
        self.status = "Opening video…".into();
        if let Some(path) = &self.path {
            match Worker::open(path) {
                Ok(w) => self.worker = Some(w),
                Err(e) => {
                    self.status = e;
                    self.ended = true;
                }
            }
        }
    }
    pub fn sync(&mut self, key: Option<String>) {
        if self.key == key {
            return;
        }
        self.stop();
        *self = Self::default();
        self.key = key;
        if let Some(key) = &self.key {
            match native::resolve(&root(), key) {
                Ok(p) => {
                    self.path = Some(p);
                    self.policy = Some(Policy::Once);
                    self.replay();
                }
                Err(e) => {
                    self.status = e;
                    self.ended = true;
                }
            }
        }
    }
    /// What the sound is multiplied by now. The letter's volume has the
    /// level for speech in it already.
    fn gain(&self) -> f32 {
        let kind = if self.spoken {
            mercs_audio::Kind::Speech
        } else {
            mercs_audio::Kind::Film
        };
        self.letter_volume
            .unwrap_or_else(|| crate::sound_settings::levels().of(kind))
    }
    pub fn publish(&mut self, context: &egui::Context) {
        if let Some(sound) = &self.sound {
            sound.set_gain(self.gain());
        }
        if self.letter_volume.is_some() && self.sound.as_ref().is_some_and(|s| !s.available()) {
            self.stop();
        }
        if self.active() {
            for _ in 0..4 {
                let due = self
                    .info
                    .as_ref()
                    .map_or(0.0, |i| f64::from(self.frame) * f64::from(i.micros) / 1e6);
                if self.frame > 0 && self.elapsed() < due {
                    break;
                }
                let event = self.worker.as_ref().and_then(Worker::receive);
                let Some(event) = event else {
                    break;
                };
                self.last_progress = Some(Instant::now());
                match event {
                    Event::Info(i) => {
                        let sound = sound::Sound::new(self.gain());
                        if self.letter_volume.is_some()
                            && (!sound.available() || !i.audio.iter().any(|a| a[0] != 0))
                        {
                            self.stop();
                            break;
                        }
                        self.sound = Some(sound);
                        self.info = Some(i);
                    }
                    Event::Frame(f) => {
                        if self.frame > 0 {
                            self.max_lateness =
                                self.max_lateness.max((self.elapsed() - due).max(0.0));
                        }
                        let Some(i) = &self.info else {
                            break;
                        };
                        let rgba: Vec<u8> = f
                            .indices
                            .iter()
                            .flat_map(|&p| {
                                let p = usize::from(p) * 3;
                                [f.palette[p], f.palette[p + 1], f.palette[p + 2], 255]
                            })
                            .collect();
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [i.width as usize, i.height as usize],
                            &rgba,
                        );
                        if let Some(t) = &mut self.texture {
                            t.set(image, egui::TextureOptions::LINEAR);
                        } else {
                            self.texture = Some(context.load_texture(
                                "campaign-movie",
                                image,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                        if let Some(sound) = &self.sound
                            && sound.available()
                            && let Some(t) = i.audio.iter().position(|a| a[0] != 0)
                        {
                            let [rate, channels, depth] = i.audio[t];
                            let result = sound.pcm.lock().unwrap_or_else(|e| e.into_inner()).push(
                                &f.audio[t],
                                rate,
                                channels,
                                depth,
                            );
                            if let Err(e) = result {
                                self.status = e.into();
                                self.stop();
                                break;
                            }
                        }
                        self.start.get_or_insert_with(Instant::now);
                        self.frame += 1;
                        self.status = if self.sound.as_ref().is_some_and(|s| !s.available()) {
                            "Playing · audio device unavailable"
                        } else {
                            "Playing"
                        }
                        .into();
                    }
                    Event::End => {
                        if self.sound.as_ref().is_some_and(|s| {
                            s.available()
                                && !s.pcm.lock().unwrap_or_else(|e| e.into_inner()).empty()
                        }) {
                            self.status = "Finishing audio…".into();
                        } else {
                            self.finish();
                        }
                        break;
                    }
                    Event::Error(e) => {
                        self.status = format!("Video unavailable: {e}");
                        self.stop();
                        break;
                    }
                }
            }
            if self.status == "Finishing audio…"
                && self.sound.as_ref().is_none_or(|s| {
                    !s.available() || s.pcm.lock().unwrap_or_else(|e| e.into_inner()).empty()
                })
            {
                self.finish();
            }
            if self.active()
                && self.status != "Finishing audio…"
                && self
                    .last_progress
                    .is_some_and(|t| t.elapsed() > Duration::from_secs(10))
            {
                self.status = "Video decoder timed out; briefing text remains available".into();
                self.stop();
            }
        }
        let view = View {
            texture: self.texture.clone(),
            status: self.status.clone(),
            paused: self.pause.is_some(),
            ended: self.ended,
            position: self.elapsed(),
            duration: self
                .info
                .as_ref()
                .map_or(0.0, |i| f64::from(i.frames) * f64::from(i.micros) / 1e6),
            presenting: self.key.is_some()
                && !self.ended
                && self
                    .info
                    .as_ref()
                    .is_none_or(|i| i.width > 8 || i.height > 8),
        };
        context.data_mut(|d| d.insert_temp(egui::Id::new("movie-view"), view));
        if self.active() {
            context.request_repaint_after(Duration::from_millis(16));
        }
    }
    fn finish(&mut self) {
        if self.policy == Some(Policy::Loop) {
            self.replay();
        } else {
            self.stop();
            self.policy = Some(Policy::Hold);
            self.status = "Video complete".into();
        }
    }
    pub fn commands(&mut self, context: &egui::Context) {
        let command =
            context.data_mut(|d| d.remove_temp::<Command>(egui::Id::new("movie-command")));
        match command {
            Some(Command::Replay) => self.replay(),
            Some(Command::Skip) => {
                self.stop();
                self.status = "Video skipped".into();
            }
            Some(Command::Pause) => {
                if let Some(at) = self.pause.take() {
                    self.held += at.elapsed();
                    self.last_progress = Some(Instant::now());
                } else {
                    self.pause = Some(Instant::now());
                }
                if let Some(s) = &self.sound {
                    s.pcm.lock().unwrap_or_else(|e| e.into_inner()).paused = self.pause.is_some();
                }
            }
            None => {}
        }
    }
}
pub fn draw(ui: &mut egui::Ui, height: f32) {
    let view = ui
        .ctx()
        .data(|d| d.get_temp::<View>(egui::Id::new("movie-view")))
        .unwrap_or_default();
    if let Some(texture) = &view.texture {
        let native = texture.size_vec2();
        let scale = (ui.available_width() / native.x).min(height / native.y);
        if native.x <= 8.0 && native.y <= 8.0 {
            ui.label("Audio transmission");
        } else {
            ui.add(egui::Image::new(texture).fit_to_exact_size(native * scale));
        }
    }
    ui.label(&view.status);
    if view.duration > 0.0 {
        ui.label(format!(
            "{:.1} / {:.1} s",
            view.position.min(view.duration),
            view.duration
        ));
    }
    controls(ui, &view);
}

fn controls(ui: &mut egui::Ui, view: &View) {
    ui.horizontal(|ui| {
        for (title, command, enabled) in [
            (
                if view.paused { "RESUME" } else { "PAUSE" },
                Command::Pause,
                !view.ended,
            ),
            ("REPLAY", Command::Replay, view.duration > 0.0),
            ("SKIP VIDEO", Command::Skip, !view.ended),
        ] {
            let response = ui.add_enabled(enabled, egui::Button::new(title));
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(("movie-action", title)), response.rect));
            if response.clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new("movie-command"), command));
            }
        }
    });
}

/// Every video owns the entire viewport while playing, including when paused.
/// Briefing text and ending summaries become available on completion or skip.
/// The tiny audio-only MLETTER keeps its text presentation.
pub fn draw_fullscreen(context: &egui::Context) -> bool {
    let view = context
        .data(|d| d.get_temp::<View>(egui::Id::new("movie-view")))
        .unwrap_or_default();
    if !view.presenting {
        return false;
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(egui::Color32::BLACK))
        .show(context, |ui| {
            let viewport = ui.max_rect();
            if let Some(texture) = &view.texture {
                let picture = movie_rect(
                    viewport,
                    texture.size_vec2(),
                    std::env::var("MERCS_FMV_ASPECT").as_deref() == Ok("original"),
                );
                ui.painter().image(
                    texture.id(),
                    picture,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                #[cfg(test)]
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new("movie-picture"), (viewport, picture))
                });
            }
        });
    let (now, moved, near_controls) = context.input(|i| {
        (
            i.time,
            i.pointer.delta() != egui::Vec2::ZERO,
            i.pointer
                .hover_pos()
                .is_some_and(|p| p.y >= i.screen_rect().bottom() - 96.0),
        )
    });
    let last_motion = context.data_mut(|d| {
        let id = egui::Id::new("movie-last-motion");
        let last = if moved {
            now
        } else {
            d.get_temp::<f64>(id).unwrap_or(now)
        };
        d.insert_temp(id, last);
        last
    });
    if view.paused || view.position < 2.0 || now - last_motion < 2.0 || near_controls {
        egui::Area::new(egui::Id::new("movie-overlay"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -16.0))
            .order(egui::Order::Foreground)
            .show(context, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_black_alpha(210))
                    .inner_margin(12)
                    .show(ui, |ui| controls(ui, &view));
            });
    }
    true
}

/// The movie's view as the last update left it.
fn current(context: &egui::Context) -> View {
    context
        .data(|d| d.get_temp::<View>(egui::Id::new("movie-view")))
        .unwrap_or_default()
}

/// Whether the film asked for has played, been skipped or not opened.
pub fn ended(context: &egui::Context) -> bool {
    current(context).ended
}

/// **The touch shell's picture** (board 2): black at `rect`, and the
/// movie's frame stretched to it (the owner's choice for the window, ADR
/// 0033) where one is shown; a tiny audio-only frame (the MLETTER) is not
/// drawn. Answers whether a movie is presenting.
pub fn touch_picture(ui: &egui::Ui, rect: egui::Rect) -> bool {
    let view = current(ui.ctx());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
    if let Some(texture) = &view.texture {
        let native = texture.size_vec2();
        if native.x > 8.0 || native.y > 8.0 {
            painter.image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
    }
    view.presenting
}

/// **The movie's three controls as the touch kit's glass buttons**: PAUSE
/// or RESUME, REPLAY, SKIP VIDEO at `rects` (`None` leaves one out), each
/// enabled as the desktop's are, sending the same command.
pub fn touch_controls(ui: &mut egui::Ui, rects: [Option<egui::Rect>; 3]) {
    use crate::ui::touch::kit;
    let view = current(ui.ctx());
    for ((name, title, command, enabled), rect) in [
        (
            "pause",
            if view.paused { "RESUME" } else { "PAUSE" },
            Command::Pause,
            !view.ended,
        ),
        ("replay", "REPLAY", Command::Replay, view.duration > 0.0),
        ("skip", "SKIP VIDEO", Command::Skip, !view.ended),
    ]
    .into_iter()
    .zip(rects)
    {
        let Some(rect) = rect else {
            continue;
        };
        let id = egui::Id::new(("touch-movie", name));
        if kit::button(ui, id, rect, title, kit::Kind::Glass, enabled).clicked() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("movie-command"), command));
        }
    }
}

/// The movie's own skip, as SKIP VIDEO sends it.
pub fn touch_skip(context: &egui::Context) {
    context.data_mut(|d| d.insert_temp(egui::Id::new("movie-command"), Command::Skip));
}

fn movie_rect(viewport: egui::Rect, native: egui::Vec2, preserve_aspect: bool) -> egui::Rect {
    // The owner explicitly chose stretching to the window's shape (ADR 0033).
    if !preserve_aspect {
        return viewport;
    }
    let scale = (viewport.width() / native.x).min(viewport.height() / native.y);
    egui::Rect::from_center_size(viewport.center(), native * scale)
}

#[cfg(test)]
mod tests;
