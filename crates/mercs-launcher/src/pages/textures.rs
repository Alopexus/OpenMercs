use super::*;
use crate::machine::TextureStatus;
use std::time::{Duration, Instant};

type Status = Result<TextureStatus, String>;

#[derive(Default)]
pub(super) struct Panel {
    result: Option<Status>,
    worker: Option<Receiver<Status>>,
    progress: Option<Receiver<TextureStatus>>,
    cancel: Option<mpsc::Sender<()>>,
    checked: Option<Instant>,
    done_until: Option<Instant>,
}
impl Panel {
    pub(super) fn running(&self) -> bool {
        self.cancel.is_some()
    }
}

impl Pages {
    pub(super) fn invalidate_textures(&mut self) {
        if !self.textures.running() {
            self.textures = Panel::default();
        }
    }
    fn check_textures(&mut self, prepare: bool) {
        let install = self.install.clone();
        let archive = self.media.archive.clone();
        let panel = &mut self.textures;
        panel.done_until = None;
        panel.worker = Some(if prepare {
            let (cancel, rx) = mpsc::channel();
            let (tx, progress) = mpsc::channel();
            panel.progress = Some(progress);
            panel.cancel = Some(cancel);
            background(move || install.prepare(archive, rx, tx))
        } else {
            background(move || {
                match install.ask(Request::Textures {
                    archive,
                    prepare: false,
                })? {
                    Reply::Textures(value) => Ok(value),
                    _ => Err("Check the installed game version.".into()),
                }
            })
        });
    }
    pub(super) fn poll_textures(&mut self) -> bool {
        let panel = &mut self.textures;
        let mut changed = false;
        if let Some(rx) = &panel.progress {
            for p in rx.try_iter() {
                panel.result = Some(Ok(p));
                changed = true;
            }
        }
        if let Some(job) = &panel.worker {
            match job.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return changed,
                answer => {
                    let result = answer
                        .unwrap_or_else(|_| Err("Texture worker stopped. Retry to resume.".into()));
                    let finished = panel.running()
                        && result
                            .as_ref()
                            .is_ok_and(|s| s.completed == s.total && !s.cancelled);
                    *panel = Panel {
                        result: Some(result),
                        checked: Some(Instant::now()),
                        done_until: finished.then(|| Instant::now() + Duration::from_secs(5)),
                        ..Default::default()
                    };
                    return true;
                }
            }
        }
        if panel
            .done_until
            .is_some_and(|until| Instant::now() >= until)
        {
            panel.done_until = None;
            changed = true;
        }
        if self.state.texture_preparation
            && self.media.usable
            && !self.busy()
            && self.page == Page::Home
            && self.setup.is_none()
            && self.lease.is_some()
            && self
                .textures
                .checked
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(60))
            && !matches!(self.textures.result, Some(Err(_)))
        {
            self.check_textures(false);
            return true;
        }
        changed
    }
    pub(super) fn texture_row(&mut self, ui: &mut Ui) {
        if !self.media.usable || !self.state.texture_preparation {
            return;
        }
        let enabled = self.still() && self.update.is_none();
        let first = self.waits();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.;
            match &self.textures.result {
                Some(Ok(s)) if self.textures.running() => {
                    ui.label(text(
                        &format!("Preparing remade textures   {} / {}", s.completed, s.total),
                        16.,
                    ));
                    ui.add(
                        egui::ProgressBar::new(s.completed as f32 / s.total.max(1) as f32)
                            .desired_width(160.),
                    );
                    if ui.button("Cancel").clicked()
                        && let Some(cancel) = &self.textures.cancel
                    {
                        let _ = cancel.send(());
                    }
                }
                Some(Ok(s)) if s.completed < s.total => {
                    let left = s.total - s.completed;
                    let size = s.size;
                    if ui
                        .add_enabled(enabled, setup::secondary("Prepare remade textures", 220.))
                        .clicked()
                    {
                        self.check_textures(true);
                    }
                    ui.label(text(&format!("{left} remaining   /   {size} px"), 15.).color(BODY));
                    if let Some(first) = first {
                        ui.label(RichText::new(first).size(14.).color(AMBER));
                    }
                }
                Some(Ok(_)) if self.textures.done_until.is_some() => {
                    ui.label(text("Remade textures ready", 16.).color(GOOD));
                }
                Some(Err(e)) => {
                    ui.label(text(e, 14.).color(BODY));
                    if ui
                        .add_enabled(enabled, egui::Button::new("Retry"))
                        .clicked()
                    {
                        self.check_textures(false);
                    }
                }
                None => {
                    ui.label(text("Checking remade textures...", 15.).color(BODY));
                }
                _ => {}
            }
        });
    }
}

#[cfg(test)]
impl Panel {
    pub(super) fn fixture(&mut self, completed: usize, total: usize, running: bool) {
        self.result = Some(Ok(TextureStatus {
            completed,
            total,
            size: 2048,
            cancelled: false,
        }));
        self.cancel = running.then(|| mpsc::channel().0);
        self.done_until = (completed == total).then(Instant::now);
    }
}
