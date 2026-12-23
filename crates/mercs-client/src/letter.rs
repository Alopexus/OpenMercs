//! Client-only intent. Saved selection and read flags never start audio.
use mercs_shell::{Screen, Shell};

const OPEN: &str = "open-founding-letter";
const PLAYING: &str = "playing-founding-letter";
const STOP: &str = "stop-founding-letter";

#[derive(Default)]
pub struct Letter {
    terminal: bool,
    queued: bool,
    playing: bool,
}

pub fn open(ctx: &egui::Context, index: usize) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(OPEN), index));
}

pub fn controls(ui: &mut egui::Ui) {
    let Some(active) = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(egui::Id::new(PLAYING)))
    else {
        return;
    };
    if crate::ui::follow_focus(ui.add_sized(
        [156., 44.],
        egui::Button::new(if active { "STOP VOICE" } else { "REPLAY VOICE" }),
    ))
    .clicked()
    {
        if active {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(STOP), true));
        } else {
            open(ui.ctx(), 0);
        }
    }
}

fn matches_start(index: usize, foundation: Option<&str>, dispatch: &str) -> bool {
    index == 0
        && foundation.is_some_and(|name| name.eq_ignore_ascii_case(dispatch))
        && ["CAMP", "NOVICE"]
            .iter()
            .any(|name| name.eq_ignore_ascii_case(dispatch))
}

impl Letter {
    pub fn pending(&self) -> bool {
        self.queued
    }

    fn step(&mut self, terminal: bool, matching: bool, open: bool, stop: bool, ready: bool) {
        if !matching || !terminal || stop {
            self.queued = false;
            self.playing = false;
        } else if !self.terminal || open {
            self.queued = true;
            self.playing = false;
        }
        self.terminal = terminal;
        if self.queued && ready {
            self.queued = false;
            self.playing = true;
        }
    }

    pub fn update(
        &mut self,
        ctx: &egui::Context,
        shell: &Shell,
        player: &mut crate::media::Player,
        sound: &mut crate::shell_sound::ShellSound,
        request: Option<String>,
        settled: bool,
    ) {
        let terminal = shell.screen == Screen::MercNet && request.is_none();
        let index = shell.selection.dispatch;
        let matching = terminal
            && shell.career.as_ref().is_some_and(|c| {
                let r = &c.records;
                r.from_founding
                    && r.dispatches.get(index).is_some_and(|d| {
                        matches_start(
                            index,
                            r.founding.as_ref().map(|f| f.definition.as_str()),
                            &d.definition,
                        )
                    })
            });
        let (open, stop) = ctx.data_mut(|d| {
            (
                d.remove_temp::<usize>(egui::Id::new(OPEN)) == Some(index),
                d.remove_temp::<bool>(egui::Id::new(STOP)).is_some(),
            )
        });
        let was = self.playing;
        if was && player.completed() {
            self.playing = false;
        }
        let volume = sound.voice_volume();
        self.step(
            terminal,
            matching,
            open,
            stop || volume <= 0.,
            settled && sound.quiet(),
        );
        if was && (!self.playing || open) {
            player.sync(None);
        }
        if self.playing {
            player.sync(Some("MLETTER".into()));
            player.letter_volume = Some(volume);
            if player.completed() {
                self.playing = false;
            }
        } else {
            player.sync(request);
            player.spoken = shell.screen == Screen::Briefing;
        }
        sound.letter_mix(self.playing, self.queued);
        ctx.data_mut(|d| {
            let id = egui::Id::new(PLAYING);
            if matching && volume > 0. {
                d.insert_temp(id, self.playing || self.queued);
            } else {
                d.remove::<bool>(id);
            }
        });
        if self.queued || was != self.playing {
            ctx.request_repaint();
        }
    }
}

#[test]
fn opening_intent_waits_for_chime_and_never_follows_background_selection() {
    for name in ["CAMP", "NOVICE"] {
        assert!(matches_start(0, Some(name), name));
        assert!(!matches_start(1, Some(name), name));
        assert!(!matches_start(0, None, name));
    }
    let mut l = Letter::default();
    l.step(true, true, false, false, false);
    assert!(l.queued && !l.playing);
    l.step(false, false, false, false, true);
    assert!(!l.queued && !l.playing);
    l.step(true, true, false, false, true);
    assert!(l.playing);
    l.step(true, false, false, false, true);
    l.step(true, true, false, false, true);
    assert!(!l.playing);
    l.step(true, true, true, false, true);
    assert!(l.playing);
    l.step(true, true, false, true, true);
    for _ in 0..100 {
        l.step(true, true, false, false, true);
    }
    assert!(!l.playing);
}
