//! **FIND MY GAME** (ADR 0341): one choice of any kind, a look around for the
//! copies that lie about, and the help beside every failure.
use super::{
    setup::{reading, secondary, section},
    *,
};
use crate::{
    disc,
    find::{self, Find, Findings, Place, Places},
    trouble::{self, Kind, Trouble},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(super) enum Step {
    /// The search is at this place.
    At(PathBuf),
    /// What it is doing, in words.
    Says(String),
    Looked(Findings),
    /// The copy checked, and whether it is one OpenMercs made.
    Checked(Result<(Media, bool), Stopped>),
}

/// Why a choice came to nothing.
pub(super) enum Stopped {
    Trouble(Trouble),
    /// The game's own program did not answer: nothing about his copy.
    Client(String),
}
impl From<Trouble> for Stopped {
    fn from(trouble: Trouble) -> Self {
        Self::Trouble(trouble)
    }
}

#[derive(Default)]
pub(super) struct Finder {
    pub job: Option<Receiver<Step>>,
    stop: Arc<AtomicBool>,
    /// What the job is at, in words.
    pub at: String,
    pub searching: bool,
    pub findings: Findings,
    /// A search has ended here, so an empty list means something.
    pub looked: bool,
    /// What was chosen last and why it cannot be used.
    pub trouble: Option<(PathBuf, Trouble)>,
    /// The copy shown is one OpenMercs made off a disc.
    pub copied: bool,
    pub details: bool,
    /// Dropped while the launcher was still starting.
    waiting: Option<PathBuf>,
    /// The guide's part shown here, and the one asked of the site.
    pub help: Option<&'static str>,
    pub asking: Option<(&'static str, Receiver<Option<String>>)>,
}

impl Finder {
    pub fn working(&self) -> bool {
        self.job.is_some()
    }

    fn begin(&mut self, at: &str) -> (mpsc::Sender<Step>, Arc<AtomicBool>) {
        self.halt();
        let (sender, receiver) = mpsc::channel();
        self.job = Some(receiver);
        self.stop = Arc::default();
        self.at = at.into();
        self.trouble = None;
        self.details = false;
        (sender, self.stop.clone())
    }

    /// End the job without waiting for it: what it still says is not heard.
    pub fn halt(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.job = None;
        self.searching = false;
    }

    /// Let a search give what it has by now.
    pub fn enough(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The client's check of a folder found, as a failure in plain words.
fn refused(media: &Media) -> Trouble {
    let lines: Vec<String> = std::iter::once(media.archive.display().to_string())
        .chain(
            media
                .checks
                .iter()
                .map(|(_, name, state)| format!("{name}: {state}")),
        )
        .collect();
    let gone = |name: &str, state: &str| {
        state.starts_with("Required file missing") || name == disc::ARCHIVE && state == "missing"
    };
    let missing = media
        .checks
        .iter()
        .any(|(_, name, state)| gone(name, state));
    let kind = if missing {
        Kind::Unfinished
    } else {
        Kind::Changed
    };
    Trouble::new(kind, lines.join("\n"))
}

fn bring(
    install: &Install,
    path: &Path,
    known: Option<Find>,
    stop: &Arc<AtomicBool>,
    say: &mpsc::Sender<Step>,
) -> Result<(Media, bool), Stopped> {
    let find = match known {
        Some(find) => find,
        None => find::look(path, stop)?,
    };
    let copied = !matches!(find.place, Place::Folder(_));
    if copied {
        let _ = say.send(Step::Says("Copying the game’s files…".into()));
    }
    let tell = |words| {
        let _ = say.send(Step::Says(words));
    };
    let folder = find::bring(&find, &disc::media_root()?, stop, &tell)?;
    let media = install
        .media(Request::Find(Some(folder)))
        .map_err(Stopped::Client)?;
    if media.usable {
        Ok((media, copied))
    } else {
        Err(refused(&media).into())
    }
}

impl Pages {
    /// **Whatever the player gave**, by drop, dialog or typed path: looked at,
    /// copied where it has to be, and checked, with no further question.
    pub(super) fn give(&mut self, path: PathBuf) {
        self.bring_in(path, None);
    }

    pub(super) fn bring_in(&mut self, path: PathBuf, known: Option<Find>) {
        if self.job.is_some() {
            self.finder.waiting = Some(path);
            return;
        }
        self.notice.clear();
        // Shown first, remembered when he presses CONTINUE.
        self.remember = false;
        self.original = path.display().to_string();
        self.media = Media::default();
        if self.setup == Some(Stage::Search) {
            self.setup = Some(Stage::Folder);
        }
        let (say, stop) = self.finder.begin("Looking inside…");
        let install = self.install.clone();
        std::thread::spawn(move || {
            let result = bring(&install, &path, known, &stop, &say);
            find::note(&match &result {
                Ok((media, _)) => format!("{} -> {}", path.display(), media.archive.display()),
                Err(Stopped::Trouble(trouble)) => {
                    format!("{} -> {}", path.display(), trouble.line())
                }
                Err(Stopped::Client(fault)) => format!("{} -> {fault}", path.display()),
            });
            let _ = say.send(Step::Checked(result));
        });
    }

    /// **SEARCH FOR ME**, and the first start's own look (`asked` false), which
    /// leaves a Mac's own question about each folder for when he asks.
    pub(super) fn look_around(&mut self, asked: bool) {
        self.search_in(Places::here(asked || !cfg!(target_os = "macos")));
    }

    pub(super) fn search_in(&mut self, places: Places) {
        self.media = Media::default();
        self.original.clear();
        let (say, stop) = self.finder.begin("");
        self.finder.searching = true;
        self.finder.findings = Findings::default();
        std::thread::spawn(move || {
            let findings = find::search(&places, &stop, &|at| {
                let _ = say.send(Step::At(at.to_owned()));
            });
            for find in &findings.finds {
                find::note(&format!("found {:?} {:?}", find.edition, find.place));
            }
            for (path, trouble) in &findings.near {
                find::note(&format!("{} -> {}", path.display(), trouble.line()));
            }
            let _ = say.send(Step::Looked(findings));
        });
    }

    pub(super) fn poll_finder(&mut self) -> bool {
        let mut changed = false;
        if self.job.is_none()
            && let Some(path) = self.finder.waiting.take()
        {
            self.give(path);
            changed = true;
        }
        while let Some(job) = &self.finder.job {
            match job.try_recv() {
                Ok(step) => {
                    changed = true;
                    self.step(step);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.finder.job = None;
                    self.finder.searching = false;
                    self.notice = "The look for the game stopped. Try again.".into();
                    changed = true;
                }
            }
        }
        if let Some((anchor, asking)) = &self.finder.asking {
            let anchor = *anchor;
            match asking.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                answer => {
                    self.finder.asking = None;
                    let opened = matches!(answer, Ok(Some(url)) if open_page(&url).is_ok());
                    if !opened {
                        self.finder.help = Some(anchor);
                    }
                    changed = true;
                }
            }
        }
        // The amber line moves while a job runs.
        changed || self.finder.working()
    }

    fn step(&mut self, step: Step) {
        match step {
            Step::At(place) => self.finder.at = middle(&place.display().to_string(), 80),
            Step::Says(words) => self.finder.at = words,
            Step::Looked(findings) => {
                self.finder.job = None;
                self.finder.searching = false;
                self.finder.looked = true;
                self.finder.findings = findings;
                self.focus = true;
                if self.setup == Some(Stage::Search) {
                    self.setup = Some(Stage::Folder);
                }
            }
            Step::Checked(result) => {
                self.finder.job = None;
                match result {
                    Ok((media, copied)) => {
                        self.finder.copied = copied;
                        self.checked(media);
                        self.invalidate_textures();
                    }
                    Err(Stopped::Client(fault)) => {
                        self.focus = true;
                        self.notice = fault;
                    }
                    Err(Stopped::Trouble(trouble)) => {
                        self.focus = true;
                        self.finder.trouble = Some((PathBuf::from(&self.original), trouble));
                    }
                }
            }
        }
    }

    /// The help at `anchor`: the site's guide where it answers, else the same
    /// text here.
    fn need_help(&mut self, anchor: &'static str) {
        if self.finder.asking.is_none() {
            self.finder.asking = Some((anchor, background(move || trouble::online(anchor))));
        }
    }

    pub(super) fn help_button(&mut self, ui: &mut Ui, anchor: &'static str) {
        let asking = matches!(self.finder.asking, Some((a, _)) if a == anchor);
        let label = if asking { "OPENING…" } else { "NEED HELP?" };
        if ui
            .add(secondary(label, 116.).min_size(vec2(116., 44.)))
            .clicked()
        {
            self.need_help(anchor);
        }
    }

    /// The guide's part, over the page, with its own way back.
    pub(super) fn help(&mut self, ctx: &egui::Context) {
        let Some((title, body)) = self.finder.help.and_then(trouble::section) else {
            return;
        };
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("game help"))
            .frame(
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(24, 20))
                    .fill(Color::from_rgb(20, 22, 26))
                    .corner_radius(6)
                    .stroke((1., Color::from_white_alpha(20))),
            )
            .backdrop_color(Color::from_black_alpha(153))
            .show(ctx, |ui| {
                ui.set_width(640.);
                ui.label(text(&title.to_uppercase(), 22.).color(Color::WHITE));
                ui.add_space(6.);
                egui::ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() - 220.)
                    .show(ui, |ui| prose(ui, body));
                ui.add_space(8.);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let back = ui.add(secondary("BACK", 90.));
                    if ctx.memory(|m| m.focused()) != Some(back.id) {
                        back.request_focus();
                    }
                    close = back.clicked();
                });
            });
        if close || modal.should_close() {
            self.finder.help = None;
            self.focus = true;
            ctx.request_repaint();
        }
    }

    /// The main button, and what stands beside it.
    pub(super) fn find_buttons(&mut self, ui: &mut Ui, anchor: Option<&'static str>, main: bool) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.;
            // One amber button on a page: beside a copy found it is that one's.
            let label = text("FIND MY GAME", 17.);
            let button = if main {
                egui::Button::new(label.color(INK)).fill(AMBER)
            } else {
                egui::Button::new(label)
            };
            let find = ui.add_sized([208., 44.], button);
            if self.focus && ui.is_enabled() {
                find.request_focus();
                self.focus = false;
            }
            if find.clicked() {
                self.ask_for_game();
            }
            if ui
                .add(secondary("SEARCH FOR ME", 146.).min_size(vec2(146., 44.)))
                .on_hover_text("Looks in the CD drives, the old installer’s folders, and your Downloads, Desktop and Documents.")
                .clicked()
            {
                self.look_around(true);
            }
            if let Some(anchor) = anchor {
                self.help_button(ui, anchor);
            }
        });
    }

    fn ask_for_game(&mut self) {
        let given = Path::new(self.original.trim());
        let start = given.ancestors().find(|p| p.is_dir()).map(Path::to_owned);
        self.dialog = Some((
            Page::Files,
            folder_dialog::choose_game(self.owner, start.as_deref()),
        ));
    }

    /// **Why what he chose cannot be used**, and what to do.
    pub(super) fn trouble_card(&mut self, ui: &mut Ui) {
        let Some((path, trouble)) = self.finder.trouble.clone() else {
            return;
        };
        let told = trouble.kind.told();
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(20, 14))
            .corner_radius(6)
            .fill(BAD.gamma_multiply(0.05))
            .stroke((1., BAD.gamma_multiply(0.5)))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 5.;
                ui.label(text(&told.title.to_uppercase(), 22.).color(Color::WHITE));
                ui.label(
                    RichText::new(middle(&path.display().to_string(), 88))
                        .monospace()
                        .size(12.)
                        .color(MUTED),
                );
                reading(ui, told.words);
                ui.label(
                    RichText::new(told.next)
                        .size(16.)
                        .line_height(Some(23.))
                        .color(BRIGHT),
                );
                ui.horizontal(|ui| {
                    self.help_button(ui, told.anchor);
                    self.details_button(ui);
                });
                if self.finder.details {
                    ui.label(
                        RichText::new(&trouble.detail)
                            .monospace()
                            .size(11.)
                            .color(MUTED),
                    );
                }
            });
    }

    fn details_button(&mut self, ui: &mut Ui) {
        let label = if self.finder.details {
            "HIDE DETAILS"
        } else {
            "DETAILS"
        };
        if ui
            .add(secondary(label, 116.).min_size(vec2(116., 44.)))
            .clicked()
        {
            self.finder.details = !self.finder.details;
        }
    }

    /// GAME FILES, for a remembered copy that no longer passes.
    pub(super) fn unusable(&mut self, ui: &mut Ui) {
        let kind = refused(&self.media).kind;
        let told = kind.told();
        ui.colored_label(BAD, format!("{}. {}", told.title, told.next));
        self.help_button(ui, told.anchor);
    }

    /// The copies found: one is asked about, several are a list.
    pub(super) fn find_cards(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        for (n, find) in self.finder.findings.finds.iter().take(6).enumerate() {
            let first = n == 0;
            let tone = if first {
                AMBER.gamma_multiply(0.55)
            } else {
                Color::from_white_alpha(36)
            };
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(20, 12))
                .corner_radius(6)
                .fill(if first {
                    AMBER.gamma_multiply(0.05)
                } else {
                    RAISED
                })
                .stroke((1., tone))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width() - 160.);
                            ui.spacing_mut().item_spacing.y = 2.;
                            ui.label(text(&find.edition.name().to_uppercase(), 17.).color(TEXT));
                            let path = find.path().display().to_string();
                            ui.label(
                                RichText::new(middle(&path, 70))
                                    .monospace()
                                    .size(12.)
                                    .color(BRIGHT),
                            )
                            .on_hover_text(path);
                            ui.label(RichText::new(find.what()).size(14.).color(BODY));
                            ui.label(RichText::new(find.standing()).size(14.).color(
                                if find.edition == disc::Edition::Titanium {
                                    GOOD
                                } else {
                                    AMBER
                                },
                            ));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let button = if first {
                                egui::Button::new(text("USE THIS ONE", 15.).color(INK)).fill(AMBER)
                            } else {
                                egui::Button::new(text("USE THIS ONE", 15.))
                            };
                            let button = ui.add(button.min_size(vec2(140., 44.)));
                            if first && self.focus && ui.is_enabled() {
                                button.request_focus();
                                self.focus = false;
                            }
                            if button.clicked() {
                                chosen = Some(find.clone());
                            }
                        });
                    });
                });
            ui.add_space(4.);
        }
        if let Some(find) = chosen {
            self.bring_in(find.path().to_owned(), Some(find));
        }
    }

    /// What the search saw and could not use.
    pub(super) fn near_rows(&mut self, ui: &mut Ui) {
        if self.finder.findings.near.is_empty() {
            return;
        }
        section(ui, "ALSO SEEN, BUT NOT USABLE");
        for (path, trouble) in self.finder.findings.near.clone() {
            let told = trouble.kind.told();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - 130.);
                    ui.spacing_mut().item_spacing.y = 1.;
                    ui.label(
                        RichText::new(middle(&path.display().to_string(), 80))
                            .monospace()
                            .size(12.)
                            .color(MUTED),
                    );
                    ui.label(
                        RichText::new(format!("{}.", told.title))
                            .size(14.)
                            .color(AMBER),
                    );
                });
                self.help_button(ui, told.anchor);
            });
        }
    }

    /// The copy that passed: its edition, what is missing of it, and more
    /// behind DETAILS.
    pub(super) fn ready(&mut self, ui: &mut Ui, compact: bool) {
        let name = self
            .media
            .edition
            .clone()
            .unwrap_or_else(|| "Mercenaries".into());
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(20, 14))
            .corner_radius(6)
            .fill(GOOD.gamma_multiply(0.05))
            .stroke((1., GOOD.gamma_multiply(0.45)))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.;
                ui.label(text(&name.to_uppercase(), 22.).color(Color::WHITE));
                ui.label(
                    RichText::new(middle(&self.media.archive.display().to_string(), 88))
                        .monospace()
                        .size(12.)
                        .color(MUTED),
                );
                if self.media.tested {
                    reading(ui, "Every file of the game was checked. Everything works with this edition.");
                } else {
                    reading(ui, "This edition is playable as a preview. Some of it may be missing.");
                }
                if self.finder.copied {
                    reading(ui, "OpenMercs made its own copy of the game’s files. You can put the disc or its image away.");
                }
            });
        for (_, name, state) in self.media.checks.iter().filter(|(found, ..)| !found) {
            ui.colored_label(AMBER, format!("{name}: {state}"));
        }
        ui.add_space(4.);
        ui.horizontal(|ui| {
            self.details_button(ui);
            if ui
                .add(secondary("USE ANOTHER COPY", 176.).min_size(vec2(176., 44.)))
                .clicked()
            {
                self.media = Media::default();
                self.original.clear();
                self.finder.details = false;
                self.focus = true;
            }
        });
        if self.finder.details {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                self.media_rows(ui, compact);
            });
        }
    }
}

/// The guide's few marks: paragraphs, points, bold words and a command line.
fn prose(ui: &mut Ui, body: &str) {
    ui.spacing_mut().item_spacing.y = 8.;
    for part in body.split("\n\n").flat_map(|part| {
        // Points follow each other line by line; other text does not.
        let points = part.starts_with("- ");
        part.split(move |c| points && c == '\n')
    }) {
        if let Some(command) = part.strip_prefix("    ") {
            ui.label(RichText::new(command).monospace().size(13.).color(BRIGHT));
            continue;
        }
        let (point, words) = match part.strip_prefix("- ") {
            Some(rest) => (true, rest),
            None => (false, part),
        };
        let mut job = egui::text::LayoutJob::default();
        for (n, piece) in words.split("**").enumerate() {
            let format = egui::TextFormat {
                font_id: egui::FontId::proportional(15.),
                line_height: Some(21.),
                color: if n % 2 == 1 { BRIGHT } else { BODY },
                ..Default::default()
            };
            job.append(&piece.replace('*', ""), 0., format);
        }
        ui.horizontal_top(|ui| {
            if point {
                ui.add_space(6.);
                ui.label(RichText::new("•").size(15.).color(AMBER));
            }
            ui.add(egui::Label::new(job).wrap());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disc::{Edition, tests as made};

    fn pages(host: &crate::ui::UiHost) -> Pages {
        let mut pages = Pages::new(Install::here().unwrap(), host.context());
        pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
        pages.first_run = true;
        pages.setup = Some(Stage::Folder);
        pages
    }

    /// As the last frame drew it, and as the launcher's own turn sees it.
    fn until(pages: &mut Pages, what: impl Fn(&Pages) -> bool) {
        let start = std::time::Instant::now();
        while !what(pages) {
            assert!(start.elapsed().as_secs() < 30, "waited in vain");
            pages.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// **A drop is looked at with no further question**, in the first second
    /// of a start and in the middle of a search too, and what fails is told.
    #[test]
    fn a_drop_is_taken_whatever_the_launcher_is_doing() {
        let host = crate::ui::UiHost::new();
        let mut pages = pages(&host);
        let dir = made::scratch("drop");
        let zip = dir.join("Mercenaries.zip");
        std::fs::write(&zip, b"PK\x03\x04 packed").unwrap();
        let kind = |pages: &Pages| pages.finder.trouble.as_ref().map(|(_, t)| t.kind);

        pages.setup = Some(Stage::Search);
        let (client, job) = mpsc::channel();
        pages.job = Some(job);
        pages.dropped(zip.clone());
        assert!(pages.finder.waiting.is_some() && !pages.finder.working());
        client.send(Err("no answer".into())).unwrap();
        until(&mut pages, |p| kind(p) == Some(Kind::PackedDamaged));
        assert!(pages.setup == Some(Stage::Folder));

        pages.search_in(Places {
            shelves: vec![dir.clone()],
            ..Default::default()
        });
        assert!(kind(&pages).is_none() && pages.finder.searching);
        pages.remember = true;
        pages.dropped(dir.join("not there"));
        assert!(!pages.remember, "a new choice is shown before it is kept");
        assert!(!pages.finder.searching, "his own choice ends the search");
        until(&mut pages, |p| kind(p) == Some(Kind::Gone));

        // A search that ends shows what it found.
        pages.search_in(Places {
            shelves: vec![dir.clone()],
            ..Default::default()
        });
        until(&mut pages, |p| p.finder.looked);
        assert!(!pages.busy() && pages.finder.findings.finds.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// **NEED HELP? shows the launcher's own text where the site has none**,
    /// and BACK or Escape puts it away without leaving the page.
    #[test]
    fn help_without_the_site_is_the_launchers_own() {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(640.);
        let mut pages = pages(&host);
        let (site, asking) = mpsc::channel();
        pages.finder.asking = Some(("dos-version", asking));
        pages.poll();
        assert!(pages.finder.help.is_none());
        site.send(None).unwrap();
        pages.poll();
        assert_eq!(pages.finder.help, Some("dos-version"));
        for _ in 0..2 {
            let _ = host.run((960, 640), |ctx| pages.draw(ctx));
        }
        host.push_key(egui::Key::Escape);
        let _ = host.run((960, 640), |ctx| pages.draw(ctx));
        assert!(pages.finder.help.is_none() && !pages.quit);
        assert!(pages.setup == Some(Stage::Folder));
    }

    /// **Every state of the page, drawn**: its amber button is on the first
    /// screen at both sizes. `MERCS_REVIEW_UI` keeps the pictures.
    #[test]
    fn every_state_is_drawn_at_both_sizes() {
        let image = |name: &str, edition| Find {
            place: Place::Image(PathBuf::from(name)),
            edition,
            holds: None,
        };
        for (w, h) in [(1280, 720), (960, 640)] {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(h as f32);
            let mut pages = pages(&host);
            let mut shot = |pages: &mut Pages, name: &str| {
                let mut frame = mercs_render::raster::Framebuffer::new(w, h);
                for _ in 0..3 {
                    let (paint, _) = host.run((w, h), |ctx| pages.draw(ctx));
                    frame.clear_transparent();
                    paint.paint(&mut frame);
                }
                if let Some(dir) = std::env::var_os("MERCS_REVIEW_UI") {
                    image::RgbaImage::from_raw(w, h, frame.colour.into_flattened())
                        .unwrap()
                        .save(PathBuf::from(dir).join(format!("{name}-{w}x{h}.png")))
                        .unwrap();
                }
                host.context()
                    .memory(|m| m.focused())
                    .and_then(|id| host.context().read_response(id))
                    .map(|r| r.rect)
            };
            let fresh = |pages: &mut Pages| {
                pages.finder = Finder::default();
                pages.media = Media::default();
                pages.original.clear();
                pages.focus = true;
            };
            let on_screen = |rect: Option<egui::Rect>, what: &str| {
                let rect = rect.unwrap_or_else(|| panic!("{what}: nothing has the focus"));
                assert!(
                    rect.height() == 44. && rect.bottom() < h as f32 - 72.,
                    "{what} at {w}x{h}: {rect:?}"
                );
            };

            // Held open: a sender that says nothing.
            let (_held, job) = mpsc::channel();
            pages.setup = Some(Stage::Search);
            pages.finder.job = Some(job);
            pages.finder.searching = true;
            pages.finder.at = r"E:\".into();
            shot(&mut pages, "01-looking");
            pages.setup = Some(Stage::Folder);

            fresh(&mut pages);
            on_screen(shot(&mut pages, "02-start"), "start");
            pages.finder.looked = true;
            pages.finder.findings.near = vec![
                (
                    r"C:\Program Files (x86)\Activision\Mercenaries Titanium".into(),
                    Trouble::new(Kind::Unfinished, ""),
                ),
                (
                    r"D:\Downloads\Mercenaries.zip".into(),
                    Trouble::new(Kind::Packed, ""),
                ),
            ];
            on_screen(shot(&mut pages, "03-start-half-install"), "near");

            fresh(&mut pages);
            let disc = Find {
                place: Place::Disc(PathBuf::from(r"E:\")),
                edition: Edition::Titanium,
                holds: None,
            };
            pages.finder.findings.finds = vec![disc.clone()];
            on_screen(shot(&mut pages, "04-found-one"), "one");
            pages.focus = true;
            pages.finder.findings.finds = vec![
                disc,
                image(r"D:\Downloads\TITAN_MERCS.mdf", Edition::Titanium),
                image(r"D:\Documents\Old games\mercs 3dfx.iso", Edition::ThreeDfx),
            ];
            on_screen(shot(&mut pages, "05-found-several"), "several");

            fresh(&mut pages);
            let (_held, job) = mpsc::channel();
            pages.finder.job = Some(job);
            pages.finder.at = "Copying the game’s files…".into();
            shot(&mut pages, "06-copying");

            fresh(&mut pages);
            pages.finder.copied = true;
            pages.media = Media {
                usable: true,
                tested: true,
                edition: Some("Mercenaries Titanium".into()),
                archive: r"C:\Users\You\AppData\Local\Mercs\Media\4f1c\MW2.PRJ".into(),
                checks: [
                    "MW2.PRJ",
                    "SKYGND.PAR",
                    "MW2SHELL.DLL",
                    "DATABASE.MW2",
                    "SMK",
                    "KEATING",
                    "Missions",
                ]
                .map(|name| (true, name.into(), "found".into()))
                .to_vec(),
            };
            shot(&mut pages, "07-ready");

            fresh(&mut pages);
            let packed = |name: &str, what: &str, room, titanium| Find {
                place: Place::Packed(name.into()),
                edition: if titanium {
                    Edition::Titanium
                } else {
                    Edition::Unopened
                },
                holds: Some(crate::packed::Holds {
                    what: what.into(),
                    room,
                    titanium,
                }),
            };
            pages.finder.findings.finds = vec![
                packed(
                    r"D:\Downloads\Old games.zip",
                    "In this file: the game’s folder.",
                    330_000_000,
                    true,
                ),
                packed(
                    r"D:\Downloads\mercs.7z",
                    "In this file: a disc image, TITAN_MERCS.mdf.",
                    771_000_000,
                    false,
                ),
            ];
            on_screen(shot(&mut pages, "08-found-packed"), "packed");
            fresh(&mut pages);
            let (_held, job) = mpsc::channel();
            pages.finder.job = Some(job);
            pages.finder.at =
                "Opening mercs.7z. This takes 602 MB of room for a moment.  45 %".into();
            shot(&mut pages, "09-opening-packed");

            for (n, kind) in Kind::ALL.into_iter().enumerate() {
                fresh(&mut pages);
                pages.finder.trouble = Some((
                    r"D:\Downloads\Mercenaries.img".into(),
                    Trouble::new(kind, "MERCS/MW2.PRJ: 41479843 bytes, CRC-32 C309D592"),
                ));
                let name = format!("{:02}-{}", n + 10, kind.told().anchor);
                on_screen(shot(&mut pages, &name), &name);
            }
            pages.finder.trouble.as_mut().unwrap().1.kind = Kind::DosVersion;
            pages.finder.details = true;
            shot(&mut pages, "41-details");
            pages.finder.help = Some("dos-version");
            shot(&mut pages, "42-help");
            pages.finder.help = Some("make-a-disc-image");
            shot(&mut pages, "43-help-image");
            pages.finder.help = Some("packed-file");
            shot(&mut pages, "44-help-packed");
        }
    }
}
