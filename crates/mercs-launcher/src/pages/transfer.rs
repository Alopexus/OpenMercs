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

#[derive(Default)]
pub(super) struct Transfer {
    reports: Option<Receiver<Progress>>,
    now: Option<Progress>,
    arrived: VecDeque<(Instant, u64)>,
    /// The player approved the update, and its files are checked once more.
    installing: bool,
}

impl Transfer {
    pub(super) fn begin(&mut self, action: &str) -> mpsc::Sender<Progress> {
        let (sender, receiver) = mpsc::channel();
        *self = Self {
            reports: Some(receiver),
            installing: action == "apply",
            ..Self::default()
        };
        sender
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
            // The connection rests while a pack is unpacked. That time is not
            // part of its speed.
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
        matches!(&*p.stage, "download" | "unpack")
            .then(|| format!("{}%", (self.part() * 100.) as u32))
    }

    fn title(&self) -> Option<String> {
        let p = self.now.as_ref()?;
        Some(match &*p.stage {
            "download" => format!("Downloading OpenMercs {}", p.version),
            "unpack" => format!("Checking and unpacking OpenMercs {}", p.version),
            "verify" if self.installing => format!("Installing OpenMercs {}", p.version),
            "verify" => format!("Checking the files of OpenMercs {}", p.version),
            _ => return None,
        })
    }

    fn detail(&self) -> String {
        let Some(p) = &self.now else {
            return String::new();
        };
        let mut parts = vec![format!("{} of {}", amount(p.done), amount(p.total))];
        if p.stage == "download" && p.done < p.total {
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

    /// The strip both pages draw. Nothing until the updater has something to
    /// count, so a check that finds no update shows nothing here.
    pub(super) fn draw(&self, ui: &mut Ui) -> bool {
        let Some(title) = self.title() else {
            return false;
        };
        ui.scope(|ui| {
            // The rest of the page rests while an update installs. This does not.
            ui.set_opacity(1.);
            ui.spacing_mut().item_spacing.y = 8.;
            ui.spacing_mut().interact_size.y = 22.;
            // The part still to come reads against both pages' backgrounds.
            ui.visuals_mut().extreme_bg_color = Color::from_white_alpha(34);
            ui.horizontal(|ui| {
                ui.label(text(&title, 17.).color(Color::WHITE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.monospace(format!("{}%", (self.part() * 100.) as u32));
                });
            });
            ui.add(
                egui::ProgressBar::new(self.part())
                    .desired_width(ui.available_width())
                    .desired_height(8.)
                    .corner_radius(4.)
                    .fill(AMBER),
            );
            ui.label(RichText::new(self.detail()).monospace().size(12.));
        });
        true
    }

    #[cfg(test)]
    pub(super) fn fixture(&mut self, stage: &str, done: u64, total: u64, speed: u64) {
        *self = Self {
            installing: self.installing,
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
    fn unpacking_between_packs_does_not_slow_the_connection() {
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
        t.begin("apply");
        t.fixture("verify", 5, 10, 0);
        assert_eq!(t.title().unwrap(), "Installing OpenMercs 1.0.2");
    }
}
