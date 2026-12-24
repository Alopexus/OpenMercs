//! Standalone first-run and moved-media recovery (ADR 0341). What the player
//! gives is looked at and copied here (`finder`); the client does the
//! validation of the folder it is then played from.
use super::*;

#[derive(PartialEq, Clone, Copy)]
pub(super) enum Stage {
    Search,
    Folder,
    Music,
}

pub(super) fn section(ui: &mut Ui, title: &str) {
    ui.label(caption(title, 13., 0.14).color(DIM).line_height(Some(17.)));
}

pub(super) fn reading(ui: &mut Ui, body: &str) {
    ui.label(
        RichText::new(body)
            .size(16.)
            .line_height(Some(23.))
            .color(BODY),
    );
}

pub(super) fn field<'a>(value: &'a mut String, hint: &'a str, width: f32) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(value)
        .hint_text(hint)
        .font(egui::FontId::monospace(12.))
        .margin(egui::Margin::symmetric(14, 12))
        .desired_width((width - 28.).max(32.))
        .min_size(vec2(width, 44.))
}

pub(super) fn secondary(label: &str, width: f32) -> egui::Button<'_> {
    egui::Button::new(text(label, 15.)).min_size(vec2(width, 40.))
}

impl Pages {
    pub(super) fn choose_folder(&mut self) {
        if let Some(first) = self.waits() {
            self.notice = first.into();
        } else if self.setup.is_none() {
            self.original.clear();
            self.previous_media = Some(std::mem::take(&mut self.media));
            self.finder.halt();
            self.finder.trouble = None;
            self.finder.copied = false;
            self.finder.details = false;
            self.setup = Some(Stage::Folder);
            self.page = Page::Files;
            self.focus = true;
        }
    }

    pub(super) fn checked(&mut self, media: Media) {
        self.initial = false;
        self.original = media.archive.display().to_string();
        self.media = media;
        self.focus = true;
        match self.setup {
            // Nothing where the client looks: the launcher looks further.
            Some(Stage::Search) if !self.media.usable => self.look_around(false),
            Some(Stage::Search) => self.setup = Some(Stage::Folder),
            Some(Stage::Folder) if self.remember && self.media.usable => {
                self.previous_media = None;
                if self.first_run {
                    self.setup = Some(Stage::Music);
                    self.page = Page::Sound;
                    self.pending_track = self.machine.soundtrack;
                } else {
                    self.setup = None;
                    self.page = Page::Home;
                }
            }
            _ => {}
        }
    }

    fn return_to_home(&mut self) {
        self.finder.halt();
        if let Some(old) = self.previous_media.take() {
            self.media = old;
            self.original = self.media.archive.display().to_string();
        }
        self.setup = None;
        self.page = Page::Home;
        self.focus = true;
        self.notice.clear();
    }

    fn finish_setup(&mut self) {
        let mut next = self.machine.clone();
        next.soundtrack = self.pending_track;
        if let Some(profile) = &mut self.profile {
            match profile.save(next.clone()) {
                Ok(()) => {
                    self.machine = next;
                    self.first_run = false;
                    self.return_to_home();
                }
                Err(e) => self.notice = e,
            }
        }
    }

    pub(super) fn media_rows(&self, ui: &mut Ui, compact: bool) {
        section(ui, "WHAT IS THERE");
        ui.label(
            RichText::new(middle(&self.media.archive.display().to_string(), 94))
                .monospace()
                .size(12.)
                .color(MUTED),
        );
        ui.add_space(2.);
        for (found, name, state) in &self.media.checks {
            let (topic, tone) = match name.as_str() {
                "MW2.PRJ" => (
                    "The game’s archive, missions, sounds and screens",
                    if !self.media.usable {
                        BAD
                    } else if self.media.tested {
                        GOOD
                    } else {
                        AMBER
                    },
                ),
                _ => (
                    match name.as_str() {
                        "SKYGND.PAR" => "The skies and the ground colours",
                        "MW2SHELL.DLL" => "The random contracts catalogue",
                        "DATABASE.MW2" => "The menu sounds",
                        "SMK" => "The videos",
                        "KEATING" => "Sgt. Unther's training voice lines",
                        "Missions" => "The MercNet maps",
                        _ => "Game files",
                    },
                    if *found {
                        GOOD
                    } else if !self.media.usable
                        && !matches!(name.as_str(), "SMK" | "KEATING" | "Missions")
                    {
                        BAD
                    } else {
                        AMBER
                    },
                ),
            };
            ui.separator();
            ui.horizontal(|ui| {
                ui.set_min_height(if compact { 36. } else { 42. });
                let (dot, _) = ui.allocate_exact_size(vec2(8., 8.), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4., tone);
                ui.add_sized(
                    [126., 20.],
                    egui::Label::new(RichText::new(name).monospace().size(13.))
                        .halign(egui::Align::Min),
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    ui.label(RichText::new(topic).size(14.));
                    ui.label(RichText::new(state).monospace().size(12.).color(tone));
                });
            });
        }
        ui.separator();
    }

    fn check_source(&mut self) {
        let typed = self.original.trim().trim_matches('"');
        if typed.is_empty() {
            return;
        }
        match crate::absolute(typed) {
            Ok(path) => self.give(path),
            Err(e) => self.notice = e,
        }
    }

    /// The page where a copy is chosen: what came of the last choice, what the
    /// search found, then the one button and what it takes.
    fn folder(&mut self, ui: &mut Ui, compact: bool) {
        if self.media.usable {
            return self.ready(ui, compact);
        }
        let trouble = self.finder.trouble.is_some();
        let finds = !trouble && !self.finder.findings.finds.is_empty();
        if trouble {
            self.trouble_card(ui);
            ui.add_space(6.);
        } else if finds {
            self.find_cards(ui);
            section(ui, "SOMETHING ELSE");
        } else {
            reading(
                ui,
                "OpenMercs needs your own copy of MechWarrior 2: Mercenaries, and reads it by itself. The original’s installer is not needed. Choose the CD, a disc image, a folder, or a ZIP, 7z or RAR of one of them.",
            );
            if let Some(old) = &self.previous_media
                && !old.usable
                && !old.archive.as_os_str().is_empty()
            {
                ui.colored_label(
                    BAD,
                    format!(
                        "Your game was here, and cannot be used from there now: {}",
                        middle(&old.archive.display().to_string(), 60)
                    ),
                );
            }
            if self.finder.looked && self.finder.findings.near.is_empty() {
                ui.colored_label(
                    AMBER,
                    "No copy was found in the usual places. It can still be anywhere else.",
                );
            }
        }
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(20, if compact { 12 } else { 18 }))
            .corner_radius(6)
            .fill(AMBER.gamma_multiply(0.03))
            .stroke((1., AMBER.gamma_multiply(0.55)))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                // A failure's own help stands on its card.
                let help = (!trouble).then_some(crate::trouble::START);
                self.find_buttons(ui, help, !finds);
                ui.label(
                    RichText::new(
                        "Or drop the CD, the file or the folder anywhere on this window. SEARCH FOR ME looks in the usual places.",
                    )
                    .size(15.)
                    .color(BODY),
                );
            });
        if !trouble {
            self.near_rows(ui);
        }
        if !trouble && !finds {
            section(ui, "WHICH EDITION WORKS");
            ui.scope(|ui| {
                ui.spacing_mut().interact_size.y = 20.;
                for (tone, name, state) in [
                    (
                        GOOD,
                        "Titanium Edition, 1998",
                        "Everything works. The disc is called TITAN_MERCS.",
                    ),
                    (
                        AMBER,
                        "3Dfx and early Windows editions",
                        "Playable as a preview. Some graphics are missing.",
                    ),
                    (
                        BAD,
                        "First release, 1996, for DOS",
                        "Cannot be played. The disc is called MERCENARIES.",
                    ),
                ] {
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(vec2(8., 20.), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4., tone);
                        let (at, _) = ui.allocate_exact_size(vec2(232., 20.), egui::Sense::hover());
                        ui.painter().text(
                            at.left_center(),
                            egui::Align2::LEFT_CENTER,
                            name,
                            egui::FontId::proportional(15.),
                            TEXT,
                        );
                        ui.label(RichText::new(state).size(14.).color(MUTED));
                    });
                }
            });
        }
        ui.horizontal(|ui| {
            let edit = ui.add(field(
                &mut self.original,
                "Or paste the path of the file or folder here",
                ui.available_width() - 100.,
            ));
            if ui
                .add(secondary("CHECK", 85.).min_size(vec2(85., 44.)))
                .clicked()
                || edit.lost_focus()
                    && ui.is_enabled()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                self.check_source();
            }
        });
        if !trouble && !finds {
            ui.label(RichText::new("If you do not own the game, OpenMercs cannot play. It contains none of the original missions, Mechs or sounds.").color(MUTED).size(14.));
        }
    }

    /// The moving line under a page that waits for something.
    fn moving(ui: &mut Ui) {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 6.), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 3, Color::from_white_alpha(20));
        let offset = ui.input(|i| (i.time / 1.2).fract() as f32);
        let mut segment = rect;
        segment.set_left(rect.left() + rect.width() * 0.72 * offset);
        segment.set_width(rect.width() * 0.28);
        ui.painter().rect_filled(segment, 3, AMBER);
    }

    /// A search, or a choice being looked at and copied.
    fn at_work(&mut self, ui: &mut Ui) {
        ui.add_space(10.);
        Self::moving(ui);
        ui.label(
            RichText::new(if self.finder.at.is_empty() {
                "…"
            } else {
                &self.finder.at
            })
            .monospace()
            .size(12.)
            .color(MUTED),
        );
        ui.add_space(8.);
        if !self.finder.searching && self.finder.working() {
            if ui
                .add(secondary("STOP", 90.).min_size(vec2(90., 44.)))
                .clicked()
            {
                self.finder.halt();
                self.original.clear();
                self.focus = true;
            }
            return;
        }
        if self.finder.searching {
            reading(
                ui,
                "OpenMercs looks in the CD drives, the folders the old installer used, and your Downloads, Desktop and Documents. Nowhere else.",
            );
            ui.add_space(4.);
            if ui
                .add(secondary("STOP LOOKING", 140.).min_size(vec2(140., 44.)))
                .clicked()
            {
                self.finder.enough();
            }
        }
    }

    pub(super) fn track_cards(&mut self, ui: &mut Ui) {
        ui.columns(2, |cols| {
            for (col, (track, title, description)) in cols.iter_mut().zip([
                (
                    Track::Remade,
                    "REMADE",
                    "The soundtrack made for OpenMercs.",
                ),
                (Track::Original, "ORIGINAL CD", "Tracks from your own copy."),
            ]) {
                let selected = self.pending_track == track;
                let (rect, action) =
                    col.allocate_exact_size(vec2(col.available_width(), 88.), egui::Sense::click());
                if selected {
                    entry_focus(&action);
                }
                let p = col.painter();
                let color = if selected {
                    AMBER
                } else {
                    Color::from_white_alpha(51)
                };
                p.rect(
                    rect,
                    6,
                    if selected {
                        AMBER.gamma_multiply(0.06)
                    } else if action.hovered() {
                        Color::from_white_alpha(20)
                    } else {
                        RAISED
                    },
                    (1., color),
                    egui::StrokeKind::Inside,
                );
                let center = rect.left_center() + vec2(28., 0.);
                p.circle_stroke(center, 9., (1., color));
                if selected {
                    p.circle_filled(center, 5., AMBER);
                }
                p.text(
                    center + vec2(28., -12.),
                    egui::Align2::LEFT_CENTER,
                    title,
                    egui::FontId::new(17., egui::FontFamily::Name("condensed-700".into())),
                    TEXT,
                );
                p.text(
                    center + vec2(28., 12.),
                    egui::Align2::LEFT_CENTER,
                    description,
                    egui::FontId::proportional(15.),
                    BODY,
                );
                if action.clicked() {
                    self.pending_track = track;
                }
            }
        });
    }

    pub(super) fn music_folder(&mut self, ui: &mut Ui) {
        section(ui, "ORIGINAL SOUNDTRACK FOLDER");
        ui.horizontal(|ui| {
            ui.add(field(
                &mut self.music,
                "Folder with your CD tracks",
                ui.available_width() - 280.,
            ));
            if ui.add(secondary("BROWSE", 95.)).clicked() {
                self.browse(&self.music.clone());
            }
            if ui.add(secondary("CHECK AND SAVE", 150.)).clicked() {
                match crate::absolute(self.music.trim()) {
                    Ok(path) => {
                        self.notice.clear();
                        self.request(Request::Sound {
                            volume: None,
                            library: None,
                            originals: Some(path),
                        });
                    }
                    Err(e) => self.notice = e,
                }
            }
        });
        if !self.state.music.is_empty() {
            ui.label(&self.state.music);
        }
    }

    fn draw_stage(&mut self, ui: &mut Ui, stage: Stage, compact: bool) {
        let looking = stage == Stage::Search;
        let music = stage == Stage::Music;
        let (logo, _) = ui.allocate_exact_size(vec2(180., 15.), egui::Sense::hover());
        ui.painter()
            .image(self.logo.id(), logo, wordmark_uv(), Color::WHITE);
        ui.add_space(if compact { 4. } else { 21. });
        let title = match stage {
            _ if self.finder.searching => "LOOKING FOR YOUR GAME",
            Stage::Search => "LOOKING FOR YOUR GAME",
            Stage::Folder if self.finder.working() => "OPENING YOUR GAME",
            Stage::Folder if self.media.usable && self.finder.copied => "YOUR GAME IS READY",
            Stage::Folder if self.media.usable => "IS THIS YOUR GAME?",
            Stage::Folder
                if self
                    .finder
                    .trouble
                    .as_ref()
                    .is_some_and(|(_, t)| t.kind.passes()) =>
            {
                "THAT DID NOT WORK"
            }
            Stage::Folder if self.finder.trouble.is_some() => "NOT THIS ONE",
            Stage::Folder if self.finder.findings.finds.len() == 1 => "IS THIS IT?",
            Stage::Folder if self.finder.findings.finds.len() > 1 => "WHICH ONE IS IT?",
            Stage::Folder => "YOU DO NOT NEED TO INSTALL THE ORIGINAL",
            Stage::Music => "CHOOSE YOUR SOUNDTRACK",
        };
        ui.label(text(title, 34.).line_height(Some(36.)).color(Color::WHITE));
        ui.add_space(4.);
        if looking || self.finder.working() {
            if looking {
                reading(
                    ui,
                    "You do not need to install the original. If you have its CD or a disc image, drop it here at any time.",
                );
            }
            self.at_work(ui);
        } else {
            ui.add_enabled_ui(!self.busy() && self.dialog.is_none(), |ui| {
                if music {
                    reading(
                        ui,
                        "New careers use this choice. Saved careers keep their own soundtrack.",
                    );
                    self.track_cards(ui);
                    if self.pending_track == Track::Original {
                        self.music_folder(ui);
                    }
                } else {
                    self.folder(ui, compact);
                }
            });
            if self.dialog.is_some() {
                ui.colored_label(BRIGHT, "Choose it in the window that opened. For a CD or a folder: open it, then press the button there.");
            } else if self.busy() {
                ui.colored_label(BRIGHT, "One moment…");
            }
        }
        if !self.notice.is_empty() {
            ui.colored_label(BAD, &self.notice);
        }
        ui.add_space(12.);
    }
    pub(super) fn setup_page(&mut self, ctx: &egui::Context, stage: Stage) {
        let compact = ctx.screen_rect().height() < 680.;
        let looking = stage == Stage::Search;
        let music = stage == Stage::Music;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(FIELD))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                let p = ui.painter();
                p.rect_filled(
                    egui::Rect::from_min_size(bounds.min, vec2(bounds.width(), 2.)),
                    0,
                    AMBER,
                );
                let mut bar = bounds;
                bar.set_top(bounds.bottom() - 72.);
                p.rect_filled(bar, 0, RAISED);
                p.hline(bar.x_range(), bar.top(), (1., Color::from_white_alpha(20)));
                let mut area = bounds;
                area.set_bottom(bar.top());
                let mut body = ui.new_child(egui::UiBuilder::new().max_rect(area));
                body.set_clip_rect(area);
                egui::ScrollArea::vertical()
                    .id_salt(stage as u8)
                    .auto_shrink([false, false])
                    .show(&mut body, |ui| {
                        let pad = ((ui.available_width() - 760.) / 2.).max(32.);
                        ui.add_space(if compact { 20. } else { 40. });
                        ui.horizontal_top(|ui| {
                            ui.add_space(pad);
                            ui.vertical(|ui| {
                                ui.set_width(760.);
                                self.draw_stage(ui, stage, compact);
                            });
                        });
                    });
                let enabled = !self.busy() && self.dialog.is_none();
                let valid = match stage {
                    Stage::Search => false,
                    Stage::Folder => self.media.usable,
                    Stage::Music => {
                        self.pending_track == Track::Remade
                            || self.state.originals.as_deref() == Some(Path::new(&self.music))
                    }
                };
                let mut footer = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(bar.shrink2(vec2(40., 0.)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let back = footer.add_enabled(
                    looking || enabled || self.finder.working(),
                    secondary(if self.first_run { "QUIT" } else { "BACK" }, 73.),
                );
                let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
                if self.focus && looking {
                    back.request_focus();
                    self.focus = false;
                }
                let escape = escape && self.finder.help.is_none();
                if back.clicked()
                    || escape && (looking || (enabled || self.finder.working()) && !self.first_run)
                {
                    if self.first_run {
                        self.quit = true;
                    } else {
                        self.return_to_home();
                    }
                }
                footer.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_continue = enabled && valid;
                    let next = ui.add_enabled(
                        can_continue,
                        egui::Button::new(text("CONTINUE", 17.).color(if can_continue {
                            INK
                        } else {
                            MUTED
                        }))
                        .fill(if can_continue {
                            AMBER
                        } else {
                            Color::from_white_alpha(10)
                        })
                        .min_size(vec2(135., 44.)),
                    );
                    if self.focus && can_continue {
                        next.request_focus();
                        self.focus = false;
                    }
                    if next.clicked() {
                        self.notice.clear();
                        self.finder.findings = Default::default();
                        if music {
                            self.finish_setup();
                        } else {
                            self.request(Request::Remember(self.media.archive.clone()));
                        }
                    }
                });
            });
        self.help(ctx);
        focus_ring(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_check_focus_soundtrack_and_home() {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(600.);
        let mut pages = Pages::new(Install::here().unwrap(), host.context());
        pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
        pages.first_run = true;
        pages.setup = Some(Stage::Search);
        let file = PathBuf::from(".");
        let frame = |host: &mut crate::ui::UiHost, pages: &mut Pages| {
            for _ in 0..2 {
                let _ = host.run((960, 600), |ctx| pages.draw(ctx));
            }
            host.context()
                .memory(|m| m.focused())
                .and_then(|id| host.context().read_response(id))
                .map(|r| r.rect)
        };
        assert!(frame(&mut host, &mut pages).unwrap().left() < 100.);
        // The client found nothing: the launcher's own look, here at nothing.
        pages.setup = Some(Stage::Folder);
        pages.focus = true;
        let find = frame(&mut host, &mut pages).unwrap();
        assert_eq!(find.size(), vec2(208., 44.), "FIND MY GAME has the focus");
        let checked = || Media {
            usable: true,
            tested: true,
            edition: Some("Mercenaries Titanium".into()),
            archive: file.clone(),
            checks: vec![(true, "MW2.PRJ".into(), "found".into()); 6],
        };
        pages.checked(checked());
        let next = frame(&mut host, &mut pages).unwrap();
        assert!(next.left() > 740. && next.bottom() < 600., "{next:?}");
        pages.remember = true;
        pages.checked(checked());
        assert!(pages.setup == Some(Stage::Music));
        assert_eq!(frame(&mut host, &mut pages).unwrap(), next);
        pages.first_run = false;
        pages.return_to_home();
        assert_eq!(
            frame(&mut host, &mut pages).unwrap().size(),
            vec2(180., 52.)
        );
        if crate::machine::paths::env_path("MERCS_PRJ").is_some() {
            return;
        }
        host.push_key(egui::Key::Enter);
        frame(&mut host, &mut pages);
        assert!(pages.setup == Some(Stage::Folder));
        assert!(pages.original.is_empty() && pages.previous_media.is_some());
    }
}
