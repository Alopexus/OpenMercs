//! What a running update says of itself: how much has arrived, how fast, and
//! how long is left. The updater reports a few times a second
//! ([`runtime::Progress`]); the speed is worked out here, from the last few
//! seconds of reports.
use super::*;
use crate::runtime::Progress;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How far back the speed looks.
const WINDOW: Duration = Duration::from_secs(6);
/// How much of the window must have passed before a speed is worth showing.
const SETTLED: Duration = Duration::from_millis(1500);

/// What a player can ask of a download.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ask {
    Pause,
    Resume,
    Cancel,
}

#[derive(Default)]
pub(super) struct Transfer {
    reports: Option<Receiver<Progress>>,
    orders: Option<mpsc::Sender<&'static str>>,
    now: Option<Progress>,
    arrived: VecDeque<(Instant, u64)>,
    /// The player approved the update, and its files are checked once more.
    installing: bool,
    /// An updater is at work on it.
    running: bool,
    /// Told to end, and not ended yet.
    asked: Option<Ask>,
    /// Why it broke off, when nobody asked it to.
    broken: Option<String>,
}

impl Transfer {
    /// The two ends the updater's own thread takes: where it reports, and
    /// where it hears the player.
    pub(super) fn begin(
        &mut self,
        action: &str,
    ) -> (mpsc::Sender<Progress>, Receiver<&'static str>) {
        let (sender, receiver) = mpsc::channel();
        let (orders, heard) = mpsc::channel();
        // A held download stays in view while it starts again.
        let held = self.held() && action != "apply";
        *self = Self {
            reports: Some(receiver),
            orders: Some(orders),
            now: self.now.take().filter(|_| held),
            installing: action == "apply",
            running: true,
            ..Self::default()
        };
        (sender, heard)
    }

    /// The updater has ended. A download that did not finish stays in view.
    pub(super) fn end(&mut self, code: u8, why: &str) {
        self.poll();
        let shown = self
            .now
            .as_ref()
            .is_some_and(|p| matches!(&*p.stage, "download" | "paused" | "stopped"));
        let broke = code != 11;
        if self.installing || matches!(code, 0 | 10) || !shown {
            *self = Self::default();
            return;
        }
        (self.reports, self.orders, self.asked) = (None, None, None);
        self.running = false;
        self.broken = broke.then(|| {
            // The title says that it stopped.
            why.trim_start_matches("OpenMercs setup: ")
                .trim_start_matches("The download stopped: ")
                .to_owned()
        });
    }

    /// Waiting for the player, with no updater at work.
    pub(super) fn held(&self) -> bool {
        !self.running && self.now.is_some()
    }

    /// Worth a place on Home.
    pub(super) fn visible(&self) -> bool {
        self.held() || self.percent().is_some()
    }

    /// Tell a running download. False when none is there to hear it.
    pub(super) fn order(&mut self, ask: Ask) -> bool {
        let word = if ask == Ask::Cancel {
            "cancel"
        } else {
            "pause"
        };
        let heard = self.running && self.orders.as_ref().is_some_and(|o| o.send(word).is_ok());
        if heard {
            self.asked = Some(ask);
        }
        heard
    }

    pub(super) fn poll(&mut self) -> bool {
        let new: Vec<_> = self.reports.iter().flat_map(Receiver::try_iter).collect();
        let changed = !new.is_empty();
        for report in new {
            self.note(Instant::now(), report);
        }
        changed
    }

    fn note(&mut self, at: Instant, report: Progress) {
        if report.stage == "download" {
            // Time spent on another stage is not part of the speed.
            if self.now.as_ref().is_some_and(|p| p.stage != "download") {
                self.arrived.clear();
            }
            self.arrived.push_back((at, report.done));
            while self.arrived.len() > 2 && at.duration_since(self.arrived[1].0) >= WINDOW {
                self.arrived.pop_front();
            }
        }
        self.now = Some(report);
    }

    /// Bytes a second, once there is enough to tell.
    fn speed(&self) -> Option<f64> {
        let ((from, had), (to, has)) = (self.arrived.front()?, self.arrived.back()?);
        let span = to.duration_since(*from);
        (span >= SETTLED).then(|| has.saturating_sub(*had) as f64 / span.as_secs_f64())
    }

    fn part(&self) -> f32 {
        self.now
            .as_ref()
            .map_or(0., |p| p.done as f32 / p.total.max(1) as f32)
    }

    /// For the rail: the share of a download that has arrived.
    pub(super) fn percent(&self) -> Option<String> {
        let p = self.now.as_ref()?;
        matches!(&*p.stage, "download" | "unpack" | "paused").then(|| self.share())
    }

    fn share(&self) -> String {
        format!("{}%", (self.part() * 100.) as u32)
    }

    fn title(&self) -> Option<String> {
        let p = self.now.as_ref()?;
        let v = &p.version;
        Some(match (&*p.stage, self.asked) {
            _ if self.broken.is_some() => format!("The download of OpenMercs {v} stopped"),
            ("download", Some(Ask::Cancel)) => "Cancelling the download…".into(),
            ("download", Some(_)) => "Pausing the download…".into(),
            ("download", None) => format!("Downloading OpenMercs {v}"),
            ("paused" | "stopped", _) if self.running => {
                format!("Starting the download of OpenMercs {v}…")
            }
            ("paused", _) => format!("The download of OpenMercs {v} is paused"),
            ("stopped", _) => format!("OpenMercs {v} is available"),
            ("unpack", _) => format!("Checking and unpacking OpenMercs {v}"),
            ("verify", _) if self.installing => format!("Installing OpenMercs {v}"),
            ("verify", _) => format!("Checking the files of OpenMercs {v}"),
            _ => return None,
        })
    }

    fn detail(&self) -> String {
        let Some(p) = &self.now else {
            return String::new();
        };
        if p.stage == "stopped" {
            return format!("{} to download", amount(p.total));
        }
        let mut parts = vec![format!("{} of {}", amount(p.done), amount(p.total))];
        if p.stage == "download"
            && p.done < p.total
            && self.asked.is_none()
            && self.broken.is_none()
        {
            match self.speed() {
                Some(speed) if speed >= 1. => {
                    parts.push(format!("{}/s", amount(speed as u64)));
                    parts.push(left((p.total - p.done) as f64 / speed));
                }
                Some(_) => parts.push("waiting for the connection".into()),
                None => {}
            }
        }
        parts.join("   ·   ")
    }

    /// The buttons that make sense now, the main one last.
    fn choices(&self) -> &'static [(&'static str, Ask)] {
        let stage = self.now.as_ref().map(|p| &*p.stage);
        match stage {
            Some("stopped") if self.held() && self.broken.is_none() => {
                &[("START DOWNLOAD", Ask::Resume)]
            }
            Some(_) if self.held() => &[("CANCEL", Ask::Cancel), ("RESUME", Ask::Resume)],
            Some("download") if self.asked.is_none() => {
                &[("CANCEL", Ask::Cancel), ("PAUSE", Ask::Pause)]
            }
            _ => &[],
        }
    }

    /// What is asked before a download is thrown away.
    pub(super) fn cancelling(&self) -> String {
        let done = self.now.as_ref().map_or(0, |p| p.done);
        format!(
            "The {} that has arrived will be deleted. You can start again whenever you like.",
            amount(done)
        )
    }

    /// The strip both pages draw, and the button pressed on it. Nothing until
    /// the updater has something to count, so a check that finds no update
    /// shows nothing here.
    pub(super) fn draw(&self, ui: &mut Ui) -> Option<Option<(Ask, egui::Id)>> {
        let title = self.title()?;
        let stopped = self.now.as_ref().is_some_and(|p| p.stage == "stopped");
        let mut pressed = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 8.;
            ui.spacing_mut().interact_size.y = 22.;
            // The part still to come reads against both pages' backgrounds.
            ui.visuals_mut().extreme_bg_color = Color::from_white_alpha(34);
            ui.horizontal(|ui| {
                ui.label(text(&title, 17.).color(Color::WHITE));
                if !stopped {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.monospace(self.share());
                    });
                }
            });
            if !stopped {
                let resting = self.held() || self.asked.is_some();
                ui.add(
                    egui::ProgressBar::new(self.part())
                        .desired_width(ui.available_width())
                        .desired_height(8.)
                        .corner_radius(4.)
                        .fill(if resting { MUTED } else { AMBER }),
                );
            }
            if let Some(why) = &self.broken {
                ui.label(RichText::new(why).size(14.));
            }
            ui.horizontal(|ui| {
                ui.set_min_height(30.);
                ui.label(RichText::new(self.detail()).monospace().size(12.));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (label, ask) in self.choices().iter().rev() {
                        let button =
                            ui.add(egui::Button::new(text(label, 14.)).min_size(vec2(88., 30.)));
                        #[cfg(test)]
                        ui.data_mut(|d| d.insert_temp(egui::Id::new(*label), button.rect));
                        if button.clicked() {
                            pressed = Some((*ask, button.id));
                        }
                    }
                });
            });
        });
        Some(pressed)
    }

    #[cfg(test)]
    pub(super) fn fixture(&mut self, stage: &str, done: u64, total: u64, speed: u64) {
        *self = Self {
            installing: self.installing,
            running: !matches!(stage, "paused" | "stopped"),
            orders: self.orders.take(),
            ..Self::default()
        };
        let now = Instant::now();
        for (ago, done) in [(4, done.saturating_sub(4 * speed)), (0, done)] {
            let at = now.checked_sub(Duration::from_secs(ago)).unwrap();
            self.note(
                at,
                Progress {
                    stage: stage.into(),
                    version: "1.0.2".into(),
                    done,
                    total,
                },
            );
        }
    }
}

/// Decimal units, as the release page and most connections count.
fn amount(bytes: u64) -> String {
    let n = bytes as f64;
    match bytes {
        0..1_000_000 => format!("{:.0} KB", n / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", n / 1e6),
        _ => format!("{:.2} GB", n / 1e9),
    }
}

fn left(seconds: f64) -> String {
    let minutes = (seconds / 60.).ceil() as u64;
    match minutes {
        0..=1 if seconds < 50. => "less than a minute left".into(),
        0..=1 => "about a minute left".into(),
        2..=90 => format!("about {minutes} minutes left"),
        _ => format!("about {} hours left", (seconds / 3600.).round().max(2.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(stage: &str, done: u64) -> Progress {
        Progress {
            stage: stage.into(),
            version: "1.0.2".into(),
            done,
            total: 3_000_000_000,
        }
    }

    #[test]
    fn the_speed_is_of_the_last_seconds_and_a_stall_is_named() {
        let start = Instant::now();
        let mut t = Transfer::default();
        let mut done = 0;
        for tick in 0..80 {
            // Ten seconds at 2 MB/s, then ten at 8 MB/s.
            done += if tick < 40 { 500_000 } else { 2_000_000 };
            t.note(
                start + Duration::from_millis(250 * tick),
                report("download", done),
            );
            if tick == 3 {
                assert_eq!(t.speed(), None, "a speed from under a second");
                assert_eq!(t.detail(), "2.0 MB of 3.00 GB");
            }
        }
        let speed = t.speed().unwrap();
        assert!((speed - 8e6).abs() < 1e5, "{speed}");
        assert_eq!(
            t.detail(),
            "100.0 MB of 3.00 GB   ·   8.0 MB/s   ·   about 7 minutes left"
        );
        for tick in 80..110 {
            t.note(
                start + Duration::from_millis(250 * tick),
                report("download", done),
            );
        }
        assert_eq!(
            t.detail(),
            "100.0 MB of 3.00 GB   ·   waiting for the connection"
        );
    }

    #[test]
    fn another_stage_does_not_slow_the_connection() {
        let start = Instant::now();
        let at = |s: f64| start + Duration::from_secs_f64(s);
        let mut t = Transfer::default();
        t.note(at(0.), report("download", 0));
        t.note(at(4.), report("download", 40_000_000));
        t.note(at(4.), report("unpack", 40_000_000));
        assert_eq!(t.percent().unwrap(), "1%");
        assert_eq!(t.detail(), "40.0 MB of 3.00 GB");
        t.note(at(9.), report("download", 40_000_000));
        t.note(at(11.), report("download", 60_000_000));
        assert_eq!(t.speed().map(|s| s.round()), Some(1e7));
    }

    #[test]
    fn amounts_and_times_read_as_a_player_would_say_them() {
        assert_eq!(
            [900, 84_700_000, 3_126_319_623].map(amount),
            ["1 KB", "84.7 MB", "3.13 GB"]
        );
        assert_eq!(
            [20., 55., 61., 600., 7300., 20_000.].map(left),
            [
                "less than a minute left",
                "about a minute left",
                "about 2 minutes left",
                "about 10 minutes left",
                "about 2 hours left",
                "about 6 hours left"
            ]
        );
    }

    #[test]
    fn nothing_is_shown_until_there_is_something_to_count() {
        let t = Transfer::default();
        assert!(t.title().is_none() && t.percent().is_none());
        let mut t = Transfer::default();
        t.fixture("verify", 5, 10, 0);
        assert!(t.title().unwrap().starts_with("Checking the files"));
        assert!(t.percent().is_none(), "the rail counts downloads alone");
        let _ends = t.begin("apply");
        t.fixture("verify", 5, 10, 0);
        assert_eq!(t.title().unwrap(), "Installing OpenMercs 1.0.2");
    }

    #[test]
    fn a_download_can_be_paused_resumed_cancelled_and_started() {
        let labels = |t: &Transfer| t.choices().iter().map(|c| c.0).collect::<Vec<_>>();
        let mut t = Transfer::default();
        let (reports, heard) = t.begin("check");
        assert!(!t.visible() && labels(&t).is_empty(), "nothing to hold yet");
        reports.send(report("download", 1_000_000_000)).unwrap();
        assert!(t.poll() && t.visible());
        assert_eq!(labels(&t), ["CANCEL", "PAUSE"]);
        assert!(t.order(Ask::Pause));
        assert_eq!(heard.recv(), Ok("pause"));
        assert_eq!(t.title().unwrap(), "Pausing the download…");
        assert!(labels(&t).is_empty(), "asked twice");
        reports.send(report("paused", 1_100_000_000)).unwrap();
        t.end(11, "");
        assert_eq!(
            t.title().unwrap(),
            "The download of OpenMercs 1.0.2 is paused"
        );
        assert_eq!(t.detail(), "1.10 GB of 3.00 GB");
        assert_eq!(
            (labels(&t), t.percent().unwrap()),
            (vec!["CANCEL", "RESUME"], "36%".into())
        );
        assert!(!t.order(Ask::Cancel), "nobody is there to hear it");
        // Resuming keeps the strip while the kept packs are looked over.
        let (reports, _heard) = t.begin("check");
        assert!(t.title().unwrap().starts_with("Starting the download"));
        assert!(t.visible() && labels(&t).is_empty());
        reports.send(report("download", 1_100_000_000)).unwrap();
        t.poll();
        assert!(t.order(Ask::Cancel));
        reports.send(report("stopped", 0)).unwrap();
        t.end(11, "");
        assert_eq!(t.title().unwrap(), "OpenMercs 1.0.2 is available");
        assert_eq!((labels(&t), t.percent()), (vec!["START DOWNLOAD"], None));
        assert_eq!(t.detail(), "3.00 GB to download");
    }

    #[test]
    fn a_download_that_breaks_off_says_why_and_can_be_resumed() {
        let mut t = Transfer::default();
        let (reports, _heard) = t.begin("check");
        reports.send(report("download", 1_000_000_000)).unwrap();
        t.end(1, "OpenMercs setup: The download stopped: too slow.");
        assert_eq!(t.broken.as_deref(), Some("too slow."));
        assert!(t.held() && t.choices().iter().any(|c| c.0 == "RESUME"));
        assert!(!t.detail().contains("connection"));
        // Offline at start-up there was never a download to speak of.
        let _ends = t.begin("apply");
        t.end(1, "no");
        assert!(!t.visible() && t.now.is_none());
        let _ends = t.begin("check");
        t.end(1, "no network");
        assert!(!t.visible());
    }
}
