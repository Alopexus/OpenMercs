// **The MechLab working copy**, included by `design_bay.rs`.
//
// **It is the campaign's own Mechlab** (the owner, 17 December 2026: "match
// the way that the mechlab works in the campaign shell within the mech bay,
// not adding an entirely new mechlab design"). EDIT A COPY swaps a scratch
// shell in over the player's (`Shell::design_lab`, as the co-op player's lab
// does), so the room and the Mechlab screen are the career's, on the desktop
// and on touch. The lab records each edit; the design is those edits done
// again on the stock Mech (`Draft::replay`).
//
// What is the working copy's own is a thin frame: the screen's bottom bar
// reads APPLY, SAVE AS, IMPORT and CANCEL (`mechlab_screen`, `shell_touch_lab`),
// and the `Lab` board's dialogs are drawn here over the lab.

#[derive(Default, PartialEq)]
enum Dialog {
    #[default]
    None,
    Discard,
    Save,
    Replace(PathBuf),
    /// The path typed (touch), or a file that could not be imported.
    Import,
}

/// Where the session stands with the shell it stands in for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Want {
    /// The lab's shell is to be made and swapped in.
    Open,
    Running,
    /// The player's shell is to be given back.
    Close,
}

struct Editor {
    /// The copy as the session opened it, or as it was last imported: the
    /// lab's shell is made from it.
    draft: Draft,
    title: String,
    want: Want,
    /// The player's own shell, while the lab's stands in its place.
    parked: Option<Box<Shell>>,
    /// How many edits the lab had on record when the copy was last opened
    /// or saved: more, or fewer, is unsaved work.
    kept: usize,
    /// The copy's livery when it was last opened or saved (ADR 0287): paint
    /// is no edit, so a change of it is counted here.
    kept_livery: mercs_campaign::livery::Livery,
    /// CANCEL asked from outside the lab's own bar (BACK, Escape).
    leave: bool,
    message: String,
    dialog: Dialog,
    import: String,
    import_error: String,
    /// A design file being chosen in the system's dialog.
    browsing: Option<std::sync::mpsc::Receiver<crate::folder_dialog::Chosen>>,
}

/// A weight in hundredths of a ton as the boards write it: "4 t", "0.25 t".
fn tons(hundredths: i32) -> String {
    let text = format!("{:.2}", f64::from(hundredths) / 100.0);
    format!("{} t", text.trim_end_matches('0').trim_end_matches('.'))
}

/// The location holding the critical slots of `code`.
fn location(config: &mercs_formats::mek::MekConfig, code: u32) -> Option<usize> {
    config.pieces.iter().position(|piece| {
        piece
            .active_critical_slots()
            .iter()
            .any(|&v| u32::from(v) == code)
    })
}

fn section_name(section: usize) -> String {
    mercs_shell::shell::SECTION_NAMES
        .get(section)
        .map_or_else(|| "nowhere".to_owned(), |name| name.to_lowercase())
}

fn weapon_mass(weapon_class: u32) -> i32 {
    mercs_campaign::catalog::SHELL_WEAPONS
        .get(weapon_class as usize)
        .map_or(0, |w| w.mass)
}

/// **The ways `draft` differs from the stock design it was made from**:
/// weapons removed, added, moved or regrouped, a group's fire mode, a
/// location's armour, the engine and the walking speed. Read from the two
/// configurations, so an edit undone counts for nothing.
fn changes(draft: &Draft) -> Vec<String> {
    let stock = &draft.stock().config;
    let now = &draft.preview().mech.config;
    let mut out = Vec::new();
    let place = |config: &mercs_formats::mek::MekConfig, gun: &mercs_formats::mek::MekWeapon| {
        location(config, gun.equipment_code)
            .map_or_else(String::new, |s| format!(", {}", section_name(s)))
    };
    for gun in &stock.weapons {
        if !now
            .weapons
            .iter()
            .any(|w| w.equipment_code == gun.equipment_code)
        {
            out.push(format!(
                "\u{2212} {}{} ({})",
                mercs_shell::shell::weapon_name(gun.weapon_class),
                place(stock, gun),
                tons(weapon_mass(gun.weapon_class))
            ));
        }
    }
    for gun in &now.weapons {
        let before = stock
            .weapons
            .iter()
            .find(|w| w.equipment_code == gun.equipment_code);
        let name = mercs_shell::shell::weapon_name(gun.weapon_class);
        match before {
            None => out.push(format!(
                "+ {name}{} ({})",
                place(now, gun),
                tons(weapon_mass(gun.weapon_class))
            )),
            Some(before) => {
                if location(stock, before.equipment_code) != location(now, gun.equipment_code) {
                    out.push(format!("~ {name} moved{}", place(now, gun)));
                }
                let (was, is) = (
                    before.constructor_selector().min(4),
                    gun.constructor_selector().min(4),
                );
                if was != is {
                    out.push(format!("~ {name}{} to group {}", place(now, gun), is + 1));
                }
            }
        }
    }
    for (group, &fire) in draft.modes.iter().enumerate() {
        if fire {
            out.push(format!("~ Group {} fires as a GROUP", group + 1));
        }
    }
    for (section, (was, is)) in stock.pieces.iter().zip(&now.pieces).enumerate() {
        if was.armor != is.armor || was.rear_armor != is.rear_armor {
            out.push(format!("~ {} armour", section_name(section)));
        }
    }
    if lab::has_alternate_engine(stock) != lab::has_alternate_engine(now) {
        out.push("~ engine".into());
    }
    if stock.movement != now.movement {
        out.push(format!(
            "~ Walk {} \u{2192} {}",
            stock.movement, now.movement
        ));
    }
    if stock.base_cooling != now.base_cooling || stock.jump != now.jump {
        out.push("~ heat sinks or jump jets".into());
    }
    if !draft.livery().is_default() {
        out.push("~ paint".into());
    }
    out
}

/// What the page's top notice says once a copy is applied to a slot.
fn applied_notice(slot: usize, d: &Design, archive: &Archive) -> String {
    let base = Design::stock(&d.code).base_label(archive).to_uppercase();
    if d.saved {
        format!(
            "APPLIED TO {} \u{00b7} SAVED AS \u{201c}{}\u{201d}",
            caption(slot),
            d.title.to_uppercase()
        )
    } else {
        format!(
            "APPLIED TO {} \u{00b7} THE STOCK {base} IS UNCHANGED",
            caption(slot)
        )
    }
}

impl Editor {
    fn new(draft: Draft, title: String) -> Self {
        Self {
            draft,
            title,
            want: Want::Open,
            parked: None,
            kept: 0,
            kept_livery: mercs_campaign::livery::Livery::default(),
            leave: false,
            message: String::new(),
            dialog: Dialog::None,
            import: String::new(),
            import_error: String::new(),
            browsing: None,
        }
    }

    /// **The lab's shell for this copy**: the campaign's Mechlab on the
    /// stock Mech, with the copy's own edits made again in it, so its record
    /// of edits is the whole design. A design saved before the lab's groups
    /// were edits has its groups and modes put in as edits here.
    fn lab_shell(
        &self,
        slot: usize,
        ruleset: mercs_campaign::ruleset::Ruleset,
        archive: &Archive,
    ) -> Result<Shell, String> {
        let stock = self.draft.stock().clone();
        let base = Design::stock(&stock.designation).base_label(archive);
        let store = mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-design-lab-{}", std::process::id())),
        );
        let mut lab = Shell::design_lab(store, stock, self.draft.parts(), caption(slot), &base);
        lab.ruleset = ruleset;
        // What the copy wears (ADR 0287), on the lab's Mech for PAINT.
        lab.set_design_livery(self.draft.livery().clone());
        for edit in self.draft.edits() {
            lab.lab_replay(*edit)?;
        }
        for gun in &self.draft.preview().mech.config.weapons {
            let bench = lab.lab_bench().ok_or("The lab has no Mech on its bench.")?;
            let Some(at) = bench
                .config
                .weapons
                .iter()
                .position(|w| w.equipment_code == gun.equipment_code)
            else {
                continue;
            };
            let group = gun.constructor_selector().min(4) as usize;
            if bench.config.weapons[at].constructor_selector().min(4) as usize != group {
                lab.lab_replay(LabEdit::WeaponGroup { weapon: at, group })?;
            }
        }
        for (group, &group_fire) in self.draft.modes.iter().enumerate() {
            if lab
                .lab_bench()
                .is_some_and(|m| m.group_fire[group] != group_fire)
            {
                lab.lab_replay(LabEdit::GroupFire { group, group_fire })?;
            }
        }
        Ok(lab)
    }

    /// The design as the lab has it now: its edits done again, and what
    /// PAINT chose for it (ADR 0287).
    fn current(&self, lab: &Shell, archive: &Archive) -> Result<Draft, String> {
        let mut draft = Draft::replay(archive, &self.draft, lab.lab_edits())?;
        draft.set_livery(lab.design_livery())?;
        Ok(draft)
    }

    /// Whether the lab holds work that no file has.
    fn dirty(&self, lab: &Shell) -> bool {
        lab.lab_edits().len() != self.kept || lab.design_livery() != self.kept_livery
    }

    /// The first free name after the title: "Brawler 2", "Brawler 3".
    fn free_name(&self, archive: &Archive) -> String {
        let taken: Vec<String> = saved(archive)
            .unwrap_or_default()
            .into_iter()
            .map(|(_, d)| d.title.to_lowercase())
            .collect();
        let base = self.title.trim();
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|name| !taken.contains(&name.to_lowercase()))
            .unwrap_or_else(|| base.to_owned())
    }

    fn save(
        &mut self,
        lab: &Shell,
        archive: &Archive,
        overwrite: Option<PathBuf>,
    ) -> Result<(), String> {
        self.save_in(lab, archive, overwrite, &folder()?)
    }

    /// [`Self::save`] into the designs folder `root`.
    fn save_in(
        &mut self,
        lab: &Shell,
        archive: &Archive,
        overwrite: Option<PathBuf>,
        root: &std::path::Path,
    ) -> Result<(), String> {
        let title = self.title.trim().to_owned();
        if title.is_empty() {
            return Err("Give the design a name.".into());
        }
        std::fs::create_dir_all(root).map_err(|e| unwritten(&title, root, &e))?;
        let replace = overwrite.is_some();
        let path = if let Some(path) = overwrite {
            path
        } else {
            if let Some((path, _)) = saved_in(archive, root)?
                .into_iter()
                .find(|(_, d)| d.title.to_lowercase() == title.to_lowercase())
            {
                self.dialog = Dialog::Replace(path);
                return Ok(());
            }
            // Names are for display. Never interpret a name as a path.
            let id = mercs_net::identity::hex(&mercs_net::identity::sha256(title.as_bytes()));
            root.join(format!("{}.omd", &id[..24]))
        };
        let bytes = self.current(lab, archive)?.to_bytes(&title)?;
        loadout::write_file(&path, &bytes, replace).map_err(|e| unwritten(&title, root, &e))?;
        self.kept = lab.lab_edits().len();
        self.kept_livery = lab.design_livery();
        self.title = title;
        self.dialog = Dialog::None;
        self.message.clear();
        Ok(())
    }

    /// Import `path` as the copy. A file that cannot be read leaves the
    /// copy untouched and says why; one that can is opened in the lab.
    fn import_file(&mut self, archive: &Archive, path: &std::path::Path) {
        self.import = path.display().to_string();
        match read_design(archive, path) {
            Ok(Design {
                title,
                draft: Some(draft),
                ..
            }) => {
                self.title = title;
                self.draft = draft;
                self.import_error.clear();
                self.dialog = Dialog::None;
                self.want = Want::Open;
            }
            Ok(_) => {
                self.import_error = "This file holds no design.".into();
                self.dialog = Dialog::Import;
            }
            Err(why) => {
                self.import_error = why;
                self.dialog = Dialog::Import;
            }
        }
    }
}

/// **Why a design was not saved**, the dialog's one sentence: which design,
/// the folder, and the reason, in the game's words where the player can act
/// on it (the storage full, a folder the game may not write), else the
/// system's kind of error. The system's whole error goes to the console
/// (on Android, the log).
fn unwritten(title: &str, folder: &std::path::Path, error: &std::io::Error) -> String {
    use std::io::ErrorKind;
    println!(
        "design: \"{title}\" not saved in {}: {error}",
        folder.display()
    );
    let why = match error.kind() {
        ErrorKind::StorageFull => "the storage is full".to_owned(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "the game may not write there".to_owned()
        }
        ErrorKind::AlreadyExists => "a file is in the way".to_owned(),
        kind => kind.to_string(),
    };
    format!(
        "The design \u{201c}{title}\u{201d} could not be saved in {}: {why}.",
        folder.display()
    )
}

pub(crate) fn edit(slot: usize, code: &str, archive: &Archive) {
    BAY.with_borrow_mut(|b| {
        let current = b.current(slot, code);
        b.slot = slot;
        b.notice.clear();
        match current.working(archive) {
            Ok(draft) => b.screen = ViewMode::Lab(Box::new(Editor::new(draft, current.title))),
            Err(e) => b.status = e,
        }
    });
}
/// Why the lab could not open, or another line for the page's footer.
pub(super) fn status() -> Option<String> {
    BAY.with_borrow(|b| (!b.status.is_empty()).then(|| b.status.clone()))
}

/// **The working copy's lab swapped in or out**, on the shell's loop with
/// the shell itself (as `coop_remote::swap_lab` does for a co-op player's):
/// EDIT A COPY puts the lab's shell in the player's place, and APPLY, a
/// CANCEL carried through, or an import puts the player's back. Whether
/// the shell changed.
pub(crate) fn swap_lab(shell: &mut Shell, archive: &Archive) -> bool {
    BAY.with_borrow_mut(|bay| {
        let slot = bay.slot;
        let ViewMode::Lab(lab) = &mut bay.screen else {
            return false;
        };
        match lab.want {
            Want::Running => false,
            Want::Open => {
                // An import opens the new copy from the player's own shell.
                if let Some(mut own) = lab.parked.take() {
                    std::mem::swap(shell, &mut own);
                }
                match lab.lab_shell(slot, shell.ruleset, archive) {
                    Ok(mut made) => {
                        std::mem::swap(shell, &mut made);
                        lab.parked = Some(Box::new(made));
                        lab.kept = shell.lab_edits().len();
                        lab.kept_livery = shell.design_livery();
                        lab.want = Want::Running;
                    }
                    Err(why) => {
                        bay.status = why;
                        bay.screen = ViewMode::Roster;
                    }
                }
                true
            }
            Want::Close => {
                if let Some(mut own) = lab.parked.take() {
                    std::mem::swap(shell, &mut own);
                }
                bay.screen = ViewMode::Roster;
                true
            }
        }
    })
}

/// **The working copy's frame, each pass**: what the lab's bottom bar asked
/// for is answered, and a dialog is drawn over the lab. `shell` is the lab's
/// while the copy is open, and nothing happens otherwise.
pub(crate) fn lab_frame(context: &egui::Context, shell: &mut Shell, archive: &Archive) {
    use mercs_shell::shell::DesignAsk;
    if shell.design_lab_state().is_none() {
        return;
    }
    BAY.with_borrow_mut(|bay| {
        let slot = bay.slot;
        let ViewMode::Lab(lab) = &mut bay.screen else {
            return;
        };
        if lab.want != Want::Running {
            return;
        }
        // A file chosen in the system's dialog.
        if let Some(waiting) = &lab.browsing {
            match waiting.try_recv() {
                Ok(crate::folder_dialog::Chosen::Folder(path)) => {
                    lab.browsing = None;
                    lab.import_file(archive, &path);
                }
                Ok(crate::folder_dialog::Chosen::Unavailable(_)) => {
                    lab.browsing = None;
                    lab.dialog = Dialog::Import;
                }
                Ok(crate::folder_dialog::Chosen::Cancelled) => lab.browsing = None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => lab.browsing = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => context.request_repaint(),
            }
        }
        let b = B::of(context);
        let mut ask = shell.take_design_ask();
        if std::mem::take(&mut lab.leave) && lab.dialog == Dialog::None {
            ask = Some(DesignAsk::Cancel);
        }
        match ask {
            Some(DesignAsk::Apply) => {
                match lab
                    .current(shell, archive)
                    .and_then(|d| d.validate().map(|()| d))
                {
                    Ok(draft) => {
                        let d = Design {
                            code: draft.preview().mech.designation.clone(),
                            title: lab.title.clone(),
                            saved: !lab.dirty(shell) && !lab.title.is_empty(),
                            draft: Some(draft),
                            error: None,
                        };
                        bay.notice = applied_notice(slot, &d, archive);
                        bay.pending = Some((slot, d));
                        lab.want = Want::Close;
                    }
                    Err(why) => lab.message = why,
                }
            }
            Some(DesignAsk::SaveAs) => {
                lab.message.clear();
                lab.dialog = Dialog::Save;
            }
            Some(DesignAsk::Import) => {
                lab.import_error.clear();
                lab.message.clear();
                if b.touch {
                    lab.dialog = Dialog::Import;
                } else {
                    let start = folder().ok().filter(|f| f.exists());
                    lab.browsing =
                        Some(crate::folder_dialog::choose_design(None, start.as_deref()));
                }
            }
            Some(DesignAsk::Cancel) => {
                if lab.dirty(shell) {
                    lab.dialog = Dialog::Discard;
                } else {
                    lab.want = Want::Close;
                }
            }
            None => {}
        }
        if lab.want != Want::Running {
            context.request_repaint();
            return;
        }
        if lab.dialog == Dialog::None {
            // The frame's own line goes where the lab says its own.
            if !lab.message.is_empty() {
                shell.notice = Some(std::mem::take(&mut lab.message));
            }
            return;
        }
        let whole = context.screen_rect();
        egui::Area::new(egui::Id::new("design-lab-dialog"))
            .order(egui::Order::Foreground)
            .fixed_pos(whole.min)
            .show(context, |ui| {
                ui.set_clip_rect(whole);
                lab.dialog_box(ui, b, whole, slot, shell, archive);
            });
        if lab.want != Want::Running {
            context.request_repaint();
        }
    });
}

impl Editor {
    /// **A dialog**: a box 440 wide over the darkened lab.
    #[allow(clippy::too_many_lines)]
    fn dialog_box(
        &mut self,
        ui: &mut Ui,
        b: B,
        screen: egui::Rect,
        slot: usize,
        lab: &Shell,
        archive: &Archive,
    ) {
        let painter = ui.painter().clone();
        // The scrim takes every press outside the box.
        ui.interact(screen, ui.id().with("lab-scrim"), egui::Sense::click());
        painter.rect_filled(screen, 0.0, tone::black(0.6));
        let id = ui.id().with("lab-dialog");
        let stock = Design::stock(&self.draft.stock().designation);
        let base = stock.base_label(archive);
        let count = self.current(lab, archive).map_or(0, |d| changes(&d).len());
        let counted = format!("{count} change{}", if count == 1 { "" } else { "s" });
        let width = b.px(440.0).min(screen.width() - b.px(32.0));
        let pad = b.px(20.0);
        let text_w = width - 2.0 * pad;

        struct Line {
            words: String,
            face: Face,
            size: f32,
            ink: egui::Color32,
        }
        let plain = |words: String| Line {
            words,
            face: Face::B4,
            size: 13.0,
            ink: colour(palette::TEXT_BODY),
        };
        let mono = |words: String| Line {
            words,
            face: Face::M4,
            size: 11.0,
            ink: colour(palette::TEXT_MUTED),
        };
        let bad = |words: String| Line {
            words,
            face: Face::B4,
            size: 13.0,
            ink: egui::Color32::from_rgb(0xFF, 0xB3, 0xA8),
        };
        let failed = !self.import_error.is_empty();
        let (title, edge, has_field, lines): (String, egui::Color32, bool, Vec<Line>) =
            match &self.dialog {
                Dialog::Save => (
                    "SAVE THIS DESIGN".into(),
                    colour(palette::AMBER),
                    true,
                    vec![
                        plain("Saved designs appear under SAVED in the selector, in Instant Action and multiplayer alike.".into()),
                        mono(format!(
                            "Base: {base} \u{00b7} {} \u{00b7} {counted}",
                            stock.code.to_uppercase()
                        )),
                    ],
                ),
                Dialog::Replace(_) => (
                    format!(
                        "A DESIGN CALLED \u{201c}{}\u{201d} EXISTS",
                        self.title.trim().to_uppercase()
                    ),
                    colour(palette::AMBER),
                    true,
                    vec![
                        plain("Overwriting replaces the saved design of that name. No other design is touched.".into()),
                        plain(format!(
                            "Or keep both: SAVE AS \u{201c}{}\u{201d}.",
                            self.free_name(archive)
                        )),
                    ],
                ),
                Dialog::Import if failed => (
                    "THIS FILE CANNOT BE IMPORTED".into(),
                    tone::RED,
                    false,
                    vec![
                        bad(self.import_error.clone()),
                        mono({
                            let path = std::path::Path::new(self.import.trim());
                            let name = path.file_name().map_or_else(
                                || self.import.clone(),
                                |n| n.to_string_lossy().into_owned(),
                            );
                            match std::fs::metadata(path) {
                                Ok(meta) => {
                                    format!("{name} \u{00b7} {:.1} KB", meta.len() as f64 / 1024.0)
                                }
                                Err(_) => format!("{name} \u{00b7} not found"),
                            }
                        }),
                        plain("Your working copy is unchanged.".into()),
                    ],
                ),
                Dialog::Import => (
                    "IMPORT A DESIGN".into(),
                    colour(palette::AMBER),
                    true,
                    vec![plain("The path of an .omd design file. A file that cannot be read leaves this copy as it is.".into())],
                ),
                Dialog::Discard => (
                    "DISCARD THIS COPY\u{2019}S EDITS?".into(),
                    colour(palette::AMBER),
                    false,
                    vec![
                        plain(format!(
                            "{} keeps what it has now. You return to the roster exactly as you left it.",
                            caption(slot)
                        )),
                        mono(format!("{counted} from the stock {base}, not saved")),
                    ],
                ),
                Dialog::None => return,
            };
        let galleys: Vec<_> = lines
            .iter()
            .map(|l| {
                (
                    lb::paragraph(&painter, b, &l.words, l.face, l.size, 1.45, text_w, 5),
                    l.ink,
                )
            })
            .collect();
        let message = (!self.message.is_empty())
            .then(|| lb::paragraph(&painter, b, &self.message, Face::B4, 12.0, 1.4, text_w, 3));
        let field_h = if has_field {
            b.px(10.0 + 5.0) + b.pick(36.0, 48.0) + b.px(12.0)
        } else {
            0.0
        };
        let btn_h = b.pick(34.0, 48.0);
        let text_h: f32 = galleys
            .iter()
            .map(|(g, _)| g.size().y + b.px(12.0))
            .sum::<f32>()
            + message.as_ref().map_or(0.0, |g| g.size().y + b.px(12.0));
        let height = pad + b.px(18.0) + b.px(12.0) + field_h + text_h + b.px(4.0) + btn_h + pad;
        let rect = egui::Rect::from_center_size(screen.center(), egui::vec2(width, height));
        ui.interact(rect, id.with("ground"), egui::Sense::click());
        lb::boxed(&painter, rect, tone::DIALOG, edge);
        let left = rect.left() + pad;
        let mut y = rect.top() + pad;
        lb::left(
            &painter,
            left,
            y + b.px(9.0),
            lb::text(&painter, b, &title, Face::C7, 18.0, 0.06, Some(text_w)),
            colour(palette::TEXT_TITLE),
        );
        y += b.px(18.0 + 12.0);
        let mut entered = false;
        if has_field {
            let importing = self.dialog == Dialog::Import;
            let (label, hint) = if importing {
                ("FILE", "Path to an .omd file")
            } else {
                ("NAME", "Name this copy")
            };
            lb::heading(&painter, b, egui::pos2(left, y), label);
            y += b.px(10.0 + 5.0);
            let at = egui::Rect::from_min_size(
                egui::pos2(left, y),
                egui::vec2(text_w, b.pick(36.0, 48.0)),
            );
            let value = if importing {
                &mut self.import
            } else {
                &mut self.title
            };
            let response = lb::field(
                ui,
                b,
                at,
                id.with("field"),
                value,
                hint,
                15.0,
                10.0,
                0.0,
                true,
                false,
            );
            let text = value.clone();
            crate::osk::offer(
                ui.ctx(),
                &response,
                if importing {
                    "Design file"
                } else {
                    "Design name"
                },
                &text,
                false,
            );
            if !b.touch && !ui.ctx().wants_keyboard_input() {
                response.request_focus();
            }
            entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            y += at.height() + b.px(12.0);
        }
        for (galley, ink) in galleys {
            let h = galley.size().y;
            painter.galley(egui::pos2(left, y), galley, ink);
            y += h + b.px(12.0);
        }
        if let Some(galley) = message {
            let h = galley.size().y;
            painter.galley(egui::pos2(left, y), galley, tone::RED_INK);
            y += h + b.px(12.0);
        }
        y += b.px(4.0);
        // The buttons, from the right: the last is the dialog's own action.
        #[derive(Clone, Copy, PartialEq)]
        enum Act {
            Close,
            Save,
            SaveFree,
            Rename,
            Overwrite,
            Import,
            Browse,
            Discard,
        }
        let free = self.free_name(archive);
        let save_free = format!("SAVE AS \u{201c}{}\u{201d}", free.to_uppercase());
        let mut buttons: Vec<(String, Look, Act)> = match &self.dialog {
            Dialog::Save => vec![
                ("CANCEL".into(), Look::Outline, Act::Close),
                ("SAVE".into(), Look::Primary, Act::Save),
            ],
            Dialog::Replace(_) => vec![
                ("RENAME".into(), Look::Outline, Act::Rename),
                (save_free, Look::Outline, Act::SaveFree),
                ("OVERWRITE".into(), Look::Danger, Act::Overwrite),
            ],
            Dialog::Import if failed => vec![
                ("CHOOSE ANOTHER FILE".into(), Look::Outline, Act::Browse),
                ("OK".into(), Look::Primary, Act::Close),
            ],
            Dialog::Import => vec![
                ("CANCEL".into(), Look::Outline, Act::Close),
                ("IMPORT".into(), Look::Primary, Act::Import),
            ],
            Dialog::Discard => vec![
                ("KEEP EDITING".into(), Look::Outline, Act::Close),
                ("DISCARD AND RETURN".into(), Look::Danger, Act::Discard),
            ],
            Dialog::None => Vec::new(),
        };
        // The touch lab's bar has one button for the design's file: its
        // dialog offers the import beside the save.
        if b.touch && self.dialog == Dialog::Save {
            buttons.insert(0, ("IMPORT\u{2026}".into(), Look::Outline, Act::Browse));
        }
        let mut right = rect.right() - pad;
        let mut act = None;
        let primary = buttons.last().map(|b| b.2);
        for (i, (label, look, what)) in buttons.iter().enumerate().rev() {
            let w = lb::button_width(&painter, b, label, *look, 14.0);
            let at = egui::Rect::from_min_size(egui::pos2(right - w, y), egui::vec2(w, btn_h));
            if lb::button(ui, b, at, id.with(("button", i)), label, *look, true).clicked() {
                act = Some(*what);
            }
            right = at.left() - b.px(8.0);
        }
        if entered {
            act = primary;
        }
        let outcome = match act {
            None => return,
            Some(Act::Close) => {
                self.dialog = Dialog::None;
                self.import_error.clear();
                self.message.clear();
                Ok(())
            }
            Some(Act::Rename) => {
                self.dialog = Dialog::Save;
                Ok(())
            }
            Some(Act::Save) => self.save(lab, archive, None),
            Some(Act::SaveFree) => {
                self.title = free;
                self.save(lab, archive, None)
            }
            Some(Act::Overwrite) => match &self.dialog {
                Dialog::Replace(path) => self.save(lab, archive, Some(path.clone())),
                _ => Ok(()),
            },
            Some(Act::Import) => {
                let path = PathBuf::from(self.import.trim());
                self.import_file(archive, &path);
                Ok(())
            }
            Some(Act::Browse) => {
                self.import_error.clear();
                self.message.clear();
                if b.touch {
                    self.dialog = Dialog::Import;
                } else {
                    self.dialog = Dialog::None;
                    let start = folder().ok().filter(|f| f.exists());
                    self.browsing =
                        Some(crate::folder_dialog::choose_design(None, start.as_deref()));
                }
                Ok(())
            }
            Some(Act::Discard) => {
                self.dialog = Dialog::None;
                self.want = Want::Close;
                Ok(())
            }
        };
        if let Err(why) = outcome {
            self.message = why;
        }
    }
}
