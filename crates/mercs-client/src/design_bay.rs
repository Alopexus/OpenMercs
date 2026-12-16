// Shared preview-first selection. Keep all working copies outside the career
// and use the same validated OMD files in both modes.
use super::menu_pages::{Kind, action, note, section};
use super::title_screen::Part;
use super::*;
use mercs_campaign::{coop::LabEdit, lab, progression::ResourceSource};
use mercs_coop::loadout::{self, Draft};
use std::{cell::RefCell, path::PathBuf};

pub(super) const NETWORK: usize = 6;
const LABELS: [&str; 7] = [
    "YOU",
    "FRIEND 1",
    "FRIEND 2",
    "ENEMY 1",
    "ENEMY 2",
    "ENEMY 3",
    "PREFERRED SEAT",
];
const SPECIAL_EMPTY: &str = "-";
const SPECIAL_RANDOM: &str = "?";

#[derive(Clone, Default)]
struct Design {
    code: String,
    title: String,
    draft: Option<Draft>,
    error: Option<String>,
    saved: bool,
}
impl Design {
    fn stock(code: &str) -> Self {
        Self {
            code: code.to_ascii_lowercase(),
            ..Default::default()
        }
    }
    fn row(&self) -> Option<&'static mercs_campaign::catalog::Chassis> {
        mercs_campaign::catalog::chassis_by_key(self.code.get(..3)?)
    }
    fn name(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        match self.code.as_str() {
            "" => "Server's choice".into(),
            SPECIAL_EMPTY => "Empty".into(),
            SPECIAL_RANDOM => "Random".into(),
            code => crate::designations::chassis_name(code)
                .unwrap_or(code)
                .to_owned(),
        }
    }
    fn tons(&self) -> i32 {
        self.row().map_or(0, |c| c.tonnage)
    }
    fn clan(&self) -> bool {
        self.row().is_some_and(|c| c.technology_base == 0)
    }
    fn origin(&self) -> &'static str {
        if self.error.is_some() {
            "UNAVAILABLE"
        } else if self.saved {
            "SAVED"
        } else if self.draft.is_some() {
            "EDITED"
        } else if mercs_addons::active()
            .ok()
            .and_then(|a| a.variant(&self.code))
            .is_some()
        {
            "ADD-ON"
        } else {
            "STOCK"
        }
    }
    fn working(&self, source: &Archive) -> Result<Draft, String> {
        if let Some(why) = &self.error {
            return Err(why.clone());
        }
        match &self.draft {
            Some(d) => Ok(d.clone()),
            None => Draft::new(source, &self.code),
        }
    }
    fn headline(&self) -> String {
        if self.tons() == 0 {
            return self.name();
        }
        format!(
            "{}   {}   {}t",
            self.name(),
            self.code.to_uppercase(),
            self.tons()
        )
    }
}
fn folder() -> Result<PathBuf, String> {
    crate::pad_bindings::path()
        .and_then(|p| p.parent().map(|p| p.join("designs")))
        .ok_or_else(|| "No controls folder available.".into())
}
fn read_design(source: &Archive, path: &std::path::Path) -> Result<Design, String> {
    let (title, draft) = Draft::load(source, path)?;
    let code = draft.preview().mech.designation.clone();
    Ok(Design {
        code,
        title,
        draft: Some(draft),
        saved: true,
        error: None,
    })
}
fn saved(source: &Archive) -> Result<Vec<(PathBuf, Design)>, String> {
    let root = folder()?;
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut designs = Vec::new();
    for entry in std::fs::read_dir(root).map_err(|e| e.to_string())? {
        let file = entry.map_err(|e| e.to_string())?;
        let path = file.path();
        if !file.file_type().is_ok_and(|t| t.is_file())
            || !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("omd"))
        {
            continue;
        }
        let item = read_design(source, &path).unwrap_or_else(|why| Design {
            title: file.file_name().to_string_lossy().into_owned(),
            error: Some(why),
            saved: true,
            ..Default::default()
        });
        designs.push((path, item));
    }
    designs.sort_by(|a, b| a.1.title.cmp(&b.1.title).then(a.0.cmp(&b.0)));
    Ok(designs)
}

struct ResultRow {
    design: Design,
    search: String,
}
impl ResultRow {
    fn new(d: Design, archive: &Archive) -> Self {
        let mut search = d.headline();
        if let Some(row) = d.row() {
            search.push_str(&format!(" {} {}", row.key, row.stem));
            if let Some(m) = archive.mek(&d.code) {
                let names: Vec<_> = m
                    .weapons
                    .iter()
                    .filter_map(|w| {
                        mercs_sim::weapon_catalog::entry_at(w.weapon_class).map(|e| e.name)
                    })
                    .collect();
                for side in [
                    crate::designations::Side::InnerSphere,
                    crate::designations::Side::Clan,
                ] {
                    if let Some((name, variant)) = crate::designations::of(&d.code, &names, side) {
                        search.push_str(&format!(" {name} {}", variant.unwrap_or_default()));
                    }
                }
                search.push_str(&format!(" {}", m.display_name));
            }
        }
        Self {
            design: d,
            search: search.to_lowercase(),
        }
    }
}
#[derive(Default)]
struct Picker {
    rows: Vec<ResultRow>,
    query: String,
    source: usize,
    class: usize,
    tech: usize,
    focus: usize,
    reveal: bool,
    error: String,
}
impl Picker {
    fn accepts(&self, row: &ResultRow) -> bool {
        let d = &row.design;
        let class = match d.tons() {
            0 => 0,
            1..=35 => 1,
            36..=55 => 2,
            56..=75 => 3,
            _ => 4,
        };
        (self.source == 0 || (self.source == 2) == d.saved)
            && (self.class == 0 || self.class == class)
            && (self.tech == 0 || (class != 0 && (self.tech == 2) == d.clan()))
            && loadout::matches(&self.query, &row.search, &d.code, &d.title)
    }
    fn selected(&self) -> Option<&Design> {
        self.rows
            .get(self.focus)
            .filter(|r| self.accepts(r))
            .map(|r| &r.design)
    }
    fn draw(&mut self, ui: &mut Ui, h: f32, current: &Design) -> bool {
        let start = ui.cursor().top();
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text("Search chassis, variant or design")
                .desired_width(ui.available_width())
                .min_size(egui::vec2(0., row_height(ui))),
        );
        if self.reveal && !ui::touch::kit::fitted(ui.ctx()) && self.query.is_empty() {
            search.request_focus();
        }
        let enter = search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut changed = search.changed();
        egui::ScrollArea::horizontal()
            .id_salt("filters")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    for (at, names) in [
                        (&mut self.source, &["ALL", "STOCK", "SAVED"][..]),
                        (
                            &mut self.class,
                            &["ANY", "LIGHT", "MEDIUM", "HEAVY", "ASSAULT"][..],
                        ),
                        (&mut self.tech, &["BOTH", "IS", "CLAN"][..]),
                    ] {
                        for (i, name) in names.iter().enumerate() {
                            if chip(ui, name, *at == i) {
                                *at = if *at == i { 0 } else { i };
                                changed = true;
                            }
                        }
                    }
                })
            });
        let matches: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| self.accepts(r).then_some(i))
            .collect();
        if changed || !matches.contains(&self.focus) {
            self.focus = matches.first().copied().unwrap_or(usize::MAX);
            self.reveal = true;
        }
        if search.has_focus()
            && let Some(pos) = matches.iter().position(|&i| i == self.focus)
        {
            let step = ui.input(|i| {
                i.key_pressed(egui::Key::ArrowDown) as isize
                    - i.key_pressed(egui::Key::ArrowUp) as isize
            });
            if step != 0
                && let Some(&i) = matches.get(pos.saturating_add_signed(step))
            {
                self.focus = i;
                self.reveal = true;
            }
        }
        if let Some(index) = ui
            .ctx()
            .data_mut(|d| d.remove_temp::<usize>(search.id.with("suggestion")))
            && let Some(&id) = matches.get(index)
        {
            self.focus = id;
            self.reveal = true;
        }
        let best = matches
            .iter()
            .take(3)
            .map(|&i| self.rows[i].design.headline())
            .collect();
        crate::osk::offer_with(ui.ctx(), &search, "Find Mech", &self.query, false, best);
        let height = (h - (ui.cursor().top() - start) - 54.).max(row_height(ui));
        let reveal = std::mem::take(&mut self.reveal);
        egui::ScrollArea::vertical()
            .id_salt("results")
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                if matches.is_empty() {
                    note(ui, "No matches. Clear the search or change filters.");
                }
                for i in matches {
                    let d = &self.rows[i].design;
                    let line = if let Some(why) = &d.error {
                        format!("{}  /  {why}", d.name())
                    } else {
                        format!("{}   {}", d.headline(), d.origin())
                    };
                    let r = sized_row(
                        ui,
                        &line,
                        i == self.focus,
                        ui.available_width(),
                        if ui::touch::kit::fitted(ui.ctx()) {
                            56.
                        } else {
                            68.
                        },
                    );
                    if r.clicked() || r.gained_focus() {
                        self.focus = i;
                    }
                    if reveal && i == self.focus {
                        r.scroll_to_me_animation(
                            Some(Align::Center),
                            egui::style::ScrollAnimation::none(),
                        );
                    }
                }
            });
        if let Some(d) = self.selected() {
            if let Some(why) = &d.error {
                note(ui, why);
            } else if current.tons() > 0 && d.tons() > 0 {
                note(
                    ui,
                    &format!(
                        "{}   /   {:+} t vs {}   /   Not chosen yet",
                        d.code.to_uppercase(),
                        d.tons() - current.tons(),
                        current.code.to_uppercase()
                    ),
                );
            } else {
                note(ui, &format!("Selected   {}   /   Not chosen yet", d.name()));
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error);
        }
        enter
    }
}

#[derive(Default)]
enum ViewMode {
    #[default]
    Roster,
    Picker(Picker),
    Lab(Box<Editor>),
    Mission,
}
#[derive(Default)]
struct Bay {
    screen: ViewMode,
    slot: usize,
    slots: [Option<Design>; 7],
    pending: Option<(usize, Design)>,
    status: String,
}
thread_local! {static BAY:RefCell<Bay>=RefCell::new(Bay::default());}
pub(super) fn reset_ia() {
    BAY.with_borrow_mut(|b| {
        b.slots[..6].fill(None);
        b.screen = ViewMode::Roster;
        b.pending = None;
    });
}
pub(super) fn busy() -> bool {
    BAY.with_borrow(|b| !matches!(b.screen, ViewMode::Roster))
}
pub(crate) fn back() -> bool {
    BAY.with_borrow_mut(|b| {
        match &mut b.screen {
            ViewMode::Roster => return false,
            ViewMode::Lab(lab) if lab.dialog != Dialog::None => lab.dialog = Dialog::None,
            ViewMode::Lab(lab) if lab.dirty => lab.dialog = Dialog::Discard,
            _ => b.screen = ViewMode::Roster,
        }
        true
    })
}
pub(super) fn forget(slot: usize) {
    BAY.with_borrow_mut(|b| b.slots[slot] = None);
}
pub(super) fn name(slot: usize, code: &str) -> String {
    BAY.with_borrow(|b| b.current(slot, code).headline())
}
impl Bay {
    fn current(&self, slot: usize, code: &str) -> Design {
        self.slots[slot]
            .as_ref()
            .filter(|d| d.code.eq_ignore_ascii_case(code))
            .cloned()
            .unwrap_or_else(|| Design::stock(code))
    }
}
pub(super) fn open(
    slot: usize,
    code: &str,
    codes: impl Iterator<Item = String>,
    archive: &Archive,
) {
    BAY.with_borrow_mut(|b| {
        let current = b.current(slot, code);
        b.slot = slot;
        let mut picker = Picker {
            reveal: true,
            ..Default::default()
        };
        let mut choices = Vec::new();
        if slot == NETWORK {
            choices.push(Design::stock(""));
        }
        if matches!(slot, 1 | 2 | 4 | 5) {
            choices.push(Design::stock(SPECIAL_EMPTY));
        }
        if (3..6).contains(&slot) {
            choices.push(Design::stock(SPECIAL_RANDOM));
        }
        let mut stock: Vec<_> = codes
            .filter(|s| !s.is_empty())
            .map(|s| Design::stock(&s))
            .collect();
        stock.sort_by_key(Design::name);
        if current.draft.is_some() && !current.saved {
            choices.push(current.clone());
        }
        match saved(archive) {
            Ok(files) => {
                for (_, mut d) in files {
                    if !stock.iter().any(|s| s.code == d.code) && d.error.is_none() {
                        d.error = Some("Base variant unavailable for this roster.".into());
                    }
                    choices.push(d);
                }
            }
            Err(why) => picker.error = why,
        }
        choices.append(&mut stock);
        picker.focus = choices
            .iter()
            .position(|d| d.code == current.code && d.title == current.title)
            .unwrap_or(0);
        picker.rows = choices
            .into_iter()
            .map(|d| ResultRow::new(d, archive))
            .collect();
        b.screen = ViewMode::Picker(picker);
    });
}
pub(super) fn take(slot: usize) -> Option<String> {
    BAY.with_borrow_mut(|b| {
        if b.pending.as_ref()?.0 != slot {
            return None;
        }
        let (_, d) = b.pending.take()?;
        let code = d.code.clone();
        b.slots[slot] = d.draft.is_some().then_some(d);
        Some(code)
    })
}
pub(super) fn mission() {
    BAY.with_borrow_mut(|b| b.screen = ViewMode::Mission);
}
pub(super) fn editing_mission() -> bool {
    BAY.with_borrow(|b| matches!(b.screen, ViewMode::Mission))
}
pub(super) fn row_height(ui: &Ui) -> f32 {
    if ui::touch::kit::fitted(ui.ctx()) {
        48.
    } else {
        36.
    }
}
pub(super) fn row(ui: &mut Ui, label: &str, selected: bool, width: f32) -> egui::Response {
    sized_row(ui, label, selected, width, row_height(ui))
}
pub(super) fn roster_row(ui: &mut Ui, label: &str, selected: bool, width: f32) -> egui::Response {
    sized_row(
        ui,
        label,
        selected,
        width,
        if ui::touch::kit::fitted(ui.ctx()) {
            48.
        } else {
            54.
        },
    )
}
fn sized_row(ui: &mut Ui, label: &str, selected: bool, width: f32, height: f32) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width.max(1.), height), egui::Sense::click());
    let r = ui::follow_focus(r);
    super::menu_pages::claim_focus(ui, &r);
    let hot = selected || r.hovered() || r.has_focus();
    let accent = if hot {
        palette::AMBER
    } else {
        palette::AMBER_DIM
    };
    super::menu_pages::paint_glass(ui.painter(), rect, if hot { 0.7 } else { 0. }, accent);
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(3., rect.height())),
            0.,
            colour(palette::AMBER),
        );
    }
    let g = if height >= 50. && rect.width() > 160. {
        let mut job = egui::text::LayoutJob::single_section(
            label.to_owned(),
            egui::TextFormat {
                font_id: egui::FontId::new(21., egui::FontFamily::Name("condensed-700".into())),
                color: egui::Color32::PLACEHOLDER,
                ..Default::default()
            },
        );
        job.wrap.max_width = rect.width() - 18.;
        job.wrap.max_rows = 1;
        ui.painter().layout_job(job)
    } else {
        super::ia_page::chassis_label(ui.painter(), label, (rect.width() - 18.).max(1.))
    };
    ui.painter().with_clip_rect(rect).galley(
        egui::pos2(rect.left() + 9., rect.center().y - g.size().y * 0.5),
        g,
        colour(if hot {
            palette::AMBER_BRIGHT
        } else {
            palette::TEXT
        }),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    r.on_hover_text(label)
}
pub(super) fn chip(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let width = (label.chars().count() as f32 * 8.2 + 21.).max(row_height(ui));
    row(ui, label, selected, width).clicked()
}
fn weapon(index: u32) -> String {
    mercs_sim::weapon_catalog::entry_at(index)
        .map_or_else(|| format!("Entry {index}"), |e| e.name.to_uppercase())
}
pub(super) fn preview(ui: &mut Ui, archive: &Archive, slot: usize, code: &str, height: f32) {
    BAY.with_borrow(|b| draw_preview(ui, archive, &b.current(slot, code), height, false));
}
fn draw_preview(ui: &mut Ui, archive: &Archive, d: &Design, height: f32, candidate: bool) {
    let title = d.name().to_uppercase();
    let w = ui.available_width();
    let g = super::title_screen::tracked(
        ui.painter(),
        &title,
        if ui::touch::kit::fitted(ui.ctx()) {
            22.
        } else {
            32.
        },
        0.06,
        true,
    );
    let g = if g.size().x > w {
        super::ia_page::chassis_label(ui.painter(), &title, w)
    } else {
        g
    };
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, g.size().y.max(24.)), egui::Sense::hover());
    ui.painter().galley(r.min, g, colour(palette::TEXT_TITLE));
    let Some(chassis) = d.row() else {
        note(
            ui,
            d.error
                .as_deref()
                .unwrap_or("Choose a Mech to see its loadout."),
        );
        return;
    };
    note(
        ui,
        &format!(
            "{}  /  {} t  /  {}  /  {}{}",
            d.code.to_uppercase(),
            d.tons(),
            if d.clan() { "CLAN" } else { "IS" },
            d.origin(),
            if candidate && !ui::touch::kit::fitted(ui.ctx()) {
                "  /  NOT CHOSEN YET"
            } else {
                ""
            }
        ),
    );
    let entry = mercs_shell::shell::HangarRow {
        list: mercs_shell::shell::BayList::ForSale,
        index: 0,
        mech: mercs_shell::shell::MechLine {
            identity: None,
            designation: d.code.clone(),
            display_name: title,
            chassis_key: chassis.key.into(),
            tonnage: d.tons(),
            era_year: 0,
            value: 0,
            repair_cost: 0,
            damaged: false,
            pilot: None,
            sections: Vec::new(),
        },
        loadout: Default::default(),
        price: 0,
        affordable: true,
    };
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(w, (height - 56.).max(122.)),
        egui::Sense::hover(),
    );
    if !super::bay_detail::turn_lane(ui, Some(archive), Some(&entry), rect) {
        note(ui, "Preview unavailable");
    }
    if let Ok(draft) = d.working(archive) {
        let guns = &draft.preview().mech.config.weapons;
        if ui::touch::kit::fitted(ui.ctx()) {
            ui.painter().text(
                rect.left_bottom() - egui::vec2(0., 6.),
                egui::Align2::LEFT_BOTTOM,
                format!("{} FITTED", guns.len()),
                egui::FontId::new(14., egui::FontFamily::Name("condensed-700".into())),
                colour(palette::AMBER),
            );
            return;
        }
        let mut rows = Vec::<(u32, usize, usize)>::new();
        for gun in guns {
            let group = gun.constructor_selector() as usize;
            if let Some(r) = rows
                .iter_mut()
                .find(|r| r.0 == gun.weapon_class && r.1 == group)
            {
                r.2 += 1;
            } else {
                rows.push((gun.weapon_class, group, 1));
            }
        }
        let p = ui.painter().with_clip_rect(rect);
        let step = (rect.height() / (rows.len() + 2) as f32).clamp(13., 31.);
        let text = |x, y, label: String, tone| {
            p.text(
                rect.min + egui::vec2(x, y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::new(
                    (step - 4.).min(21.),
                    egui::FontFamily::Name("condensed-700".into()),
                ),
                colour(tone),
            )
        };
        let box_width = (w * 0.42).min(210.);
        p.rect_filled(
            egui::Rect::from_min_size(
                rect.min,
                egui::vec2(box_width, step * (rows.len() + 1) as f32),
            ),
            3.,
            egui::Color32::from_black_alpha(135),
        );
        for (i, (class, group, count)) in rows.iter().enumerate() {
            let y = step * (i as f32 + 0.5);
            let badge = egui::Rect::from_center_size(
                rect.min + egui::vec2(13., y),
                egui::Vec2::splat(step - 3.),
            );
            let filled = draft.modes[*group];
            if filled {
                p.rect_filled(badge, 1., colour(palette::AMBER));
            }
            p.rect_stroke(
                badge,
                1.,
                egui::Stroke::new(1., colour(palette::AMBER)),
                egui::StrokeKind::Inside,
            );
            text(
                10.,
                y,
                (group + 1).to_string(),
                if filled {
                    palette::FIELD_BLACK
                } else {
                    palette::AMBER
                },
            );
            text(34., y, weapon(*class), palette::TEXT);
            text(box_width - 30., y, format!("×{count}"), palette::TEXT_TITLE);
        }
        text(
            6.,
            (rows.len() as f32 + 0.5) * step,
            format!("{} FITTED", guns.len()),
            palette::AMBER_DIM,
        );
    }
}
#[derive(Default, PartialEq)]
enum Dialog {
    #[default]
    None,
    Discard,
    Save,
    Replace(PathBuf),
    Import,
}
struct Editor {
    draft: Draft,
    title: String,
    log: Vec<String>,
    section: usize,
    tab: usize,
    dirty: bool,
    message: String,
    dialog: Dialog,
    import: String,
    undo: Vec<Draft>,
}
impl Editor {
    fn change(&mut self, label: String, update: impl FnOnce(&mut Draft) -> Result<(), String>) {
        let before = self.draft.clone();
        match update(&mut self.draft) {
            Ok(()) => {
                self.undo.push(before);
                self.dirty = true;
                self.log.push(label);
                self.message.clear();
            }
            Err(e) => self.message = e,
        }
    }
    fn edit(&mut self, label: String, edit: LabEdit) {
        self.change(label, |d| d.edit(edit));
    }
    fn save(&mut self, archive: &Archive, overwrite: Option<PathBuf>) -> Result<(), String> {
        let title = self.title.trim().to_owned();
        if title.is_empty() {
            return Err("Give the design a name.".into());
        }
        let root = folder()?;
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let replace = overwrite.is_some();
        let path = if let Some(path) = overwrite {
            path
        } else {
            if let Some((path, _)) = saved(archive)?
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
        self.draft.save(&path, &title, replace)?;
        self.dirty = false;
        self.title = title;
        self.dialog = Dialog::None;
        self.message = format!("Saved {}", path.display());
        Ok(())
    }
    fn draw(&mut self, ui: &mut Ui, archive: &Archive) -> bool {
        let mut discard = false;
        let result = match &self.dialog {
            Dialog::None => {
                let m = &self.draft.preview().mech;
                let free = lab::remaining_tonnage(&m.config, m.technology_base) as f32 / 100.;
                section(
                    ui,
                    &format!(
                        "MECHLAB   /   {}    {free:.2} t free",
                        m.designation.to_uppercase()
                    ),
                );
                note(
                    ui,
                    if self.dirty {
                        "Working copy   /   Unsaved edits"
                    } else {
                        "Working copy   /   No cost"
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in ["REFIT", "GROUPS", "CHANGES"].into_iter().enumerate() {
                        if chip(ui, label, self.tab == i) {
                            self.tab = i;
                        }
                    }
                    if chip(ui, "SAVE AS", false) {
                        self.dialog = Dialog::Save;
                        self.message.clear();
                    }
                    if chip(ui, "IMPORT", false) {
                        self.dialog = Dialog::Import;
                        self.message.clear();
                    }
                    if !self.undo.is_empty() && chip(ui, "UNDO", false) {
                        self.draft = self.undo.pop().unwrap();
                        self.log.pop();
                        self.dirty = true;
                        self.message.clear();
                    }
                });
                if let Err(why) = self.draft.validate() {
                    ui.colored_label(colour(palette::DANGER), why);
                }
                if !self.message.is_empty() {
                    note(ui, &self.message);
                }
                ui.separator();
                match self.tab {
                    0 => self.refit(ui),
                    1 => self.groups(ui),
                    _ => {
                        if self.log.is_empty() {
                            note(ui, "No changes in this session.");
                        }
                        for line in &self.log {
                            note(ui, line);
                        }
                    }
                }
                return false;
            }
            Dialog::Save => {
                super::menu_pages::field(ui, "Design name", &mut self.title, "Name this copy");
                if action(ui, "SAVE", Kind::Primary) {
                    self.save(archive, None)
                } else {
                    Ok(())
                }
            }
            Dialog::Replace(path) => {
                note(ui, &format!("Replace the saved design “{}”?", self.title));
                if action(ui, "OVERWRITE", Kind::Danger) {
                    self.save(archive, Some(path.clone()))
                } else {
                    Ok(())
                }
            }
            Dialog::Import => {
                super::menu_pages::field(
                    ui,
                    "Design file",
                    &mut self.import,
                    "Path to an .omd file",
                );
                note(
                    ui,
                    "Load a local file into this working copy. Undo returns to the previous copy.",
                );
                if action(ui, "IMPORT", Kind::Primary) {
                    read_design(archive, std::path::Path::new(self.import.trim())).map(|d| {
                        self.title = d.title;
                        self.change("Imported design".into(), |draft| {
                            *draft = d.draft.unwrap();
                            Ok(())
                        });
                        self.dialog = Dialog::None;
                    })
                } else {
                    Ok(())
                }
            }
            Dialog::Discard => {
                note(
                    ui,
                    "Discard this working copy? Saved files will stay in your library.",
                );
                if action(ui, "DISCARD CHANGES", Kind::Danger) {
                    discard = true;
                }
                Ok(())
            }
        };
        if let Err(e) = result {
            self.message = e;
        }
        if !self.message.is_empty() {
            note(ui, &self.message);
        }
        if action(ui, "KEEP EDITING", Kind::Secondary) {
            self.dialog = Dialog::None;
        }
        discard
    }
    fn refit(&mut self, ui: &mut Ui) {
        let m = self.draft.preview().mech.clone();
        let config = &m.config;
        let xl = lab::has_alternate_engine(config);
        ui.horizontal_wrapped(|ui| {
            if chip(ui, if xl { "FIT STANDARD" } else { "FIT XL" }, false) {
                self.edit(
                    if xl { "Standard engine" } else { "XL engine" }.into(),
                    LabEdit::AlternateEngine { alternate: !xl },
                );
            }
            for by in [-1, 1] {
                let n = config.movement + by;
                if chip(ui, &format!("WALK {by:+}"), false) {
                    self.edit(format!("Walk {n}"), LabEdit::Movement { movement: n });
                }
            }
            note(
                ui,
                &format!(
                    "Walk {}   /   {} armour points free",
                    config.movement,
                    self.draft.preview().armour_points_allowed()
                        - self.draft.preview().armour_points()
                ),
            );
        });
        let names = mercs_shell::shell::SECTION_NAMES;
        ui.horizontal_wrapped(|ui| {
            for (i, label) in names.iter().enumerate() {
                let short = match *label {
                    "Head" => "HD",
                    "Left arm" => "LA",
                    "Right arm" => "RA",
                    "Left torso" => "LT",
                    "Centre torso" => "CT",
                    "Right torso" => "RT",
                    "Left leg" => "LL",
                    "Right leg" => "RL",
                    other => other,
                };
                if chip(ui, short, self.section == i) {
                    self.section = i;
                }
            }
        });
        let s = self.section;
        let piece = &config.pieces[s];
        let free = piece
            .active_critical_slots()
            .iter()
            .filter(|&&v| v == 0)
            .count();
        note(
            ui,
            &format!("{}   /   {free} free critical slots", names[s]),
        );
        for (side, label, points) in [
            (lab::ArmourSide::Front, "Front", piece.armor),
            (lab::ArmourSide::Rear, "Rear", piece.rear_armor),
        ] {
            if points < 0 {
                continue;
            }
            ui.horizontal(|ui| {
                for delta in [-1, 1] {
                    if chip(ui, if delta < 0 { "−" } else { "+" }, false) {
                        self.edit(
                            format!("{} {label} {delta:+}", names[s]),
                            LabEdit::Armour {
                                section: s,
                                side,
                                delta,
                            },
                        );
                    }
                }
                note(ui, &format!("{label} armour    {points}"));
            });
        }
        let mut seen = std::collections::BTreeSet::new();
        for (slot, &v) in piece.active_critical_slots().iter().enumerate() {
            if v == 0 || v == u16::MAX || !seen.insert(v) {
                continue;
            }
            let name = config
                .weapons
                .iter()
                .find(|gun| gun.equipment_code == u32::from(v))
                .map_or_else(|| format!("Critical {v}"), |gun| weapon(gun.weapon_class));
            if chip(ui, &format!("REMOVE   {name}"), false) {
                self.edit(
                    format!("Removed {name} from {}", names[s]),
                    LabEdit::Remove { section: s, slot },
                );
            }
        }
        for (inventory_index, item) in self.draft.preview().inventory.clone().iter().enumerate() {
            let name = if item.class == mercs_campaign::career::ItemClass::Weapon {
                weapon(item.catalog_index as u32)
            } else {
                format!("{:?} {}", item.class, item.catalog_index)
            };
            if chip(ui, &format!("REFIT   {name}"), false) {
                self.edit(
                    format!("Fitted {name} to {}", names[s]),
                    LabEdit::Place {
                        inventory_index,
                        section: s,
                    },
                );
            }
        }
    }
    fn groups(&mut self, ui: &mut Ui) {
        note(
            ui,
            "Select a group per entry. Modes apply to your Enhanced pilot.",
        );
        let guns = self.draft.preview().mech.config.weapons.clone();
        let cell = ((ui.available_width() - 152.) / 5. - 16.).clamp(52., 100.);
        egui::ScrollArea::horizontal()
            .id_salt("group-grid")
            .show(ui, |ui| {
                egui::Grid::new("weapon-groups")
                    .spacing(egui::vec2(5., 5.))
                    .show(ui, |ui| {
                        note(ui, "MODE");
                        for i in 0..5 {
                            let mode = self.draft.modes[i];
                            if row(ui, if mode { "ALL" } else { "CHAIN" }, mode, cell + 10.)
                                .clicked()
                            {
                                self.change(
                                    format!(
                                        "G{} mode: {}",
                                        i + 1,
                                        if mode { "chain" } else { "group" }
                                    ),
                                    |d| {
                                        d.modes[i] = !mode;
                                        Ok(())
                                    },
                                );
                            }
                        }
                        ui.end_row();
                        note(ui, "FITTED");
                        for i in 0..5 {
                            let n = guns
                                .iter()
                                .filter(|w| w.constructor_selector() == i)
                                .count();
                            note(ui, &format!("G{} ({n})", i + 1));
                        }
                        ui.end_row();
                        for gun in guns {
                            let name = weapon(gun.weapon_class);
                            note(ui, &format!("{} #{}", name, gun.instance));
                            for i in 0..5 {
                                let active = gun.constructor_selector() == i;
                                if row(
                                    ui,
                                    &format!("{}{}", if active { "G" } else { "" }, i + 1),
                                    active,
                                    cell + 10.,
                                )
                                .clicked()
                                    && !active
                                {
                                    self.change(
                                        format!("{name} #{} to G{}", gun.instance, i + 1),
                                        |d| d.assign(gun.equipment_code, i as u8 + 1),
                                    );
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
    }
}

pub(crate) fn edit(slot: usize, code: &str, archive: &Archive) {
    BAY.with_borrow_mut(|b| {
        let current = b.current(slot, code);
        b.slot = slot;
        match current.working(archive) {
            Ok(draft) => {
                b.screen = ViewMode::Lab(Box::new(Editor {
                    draft,
                    title: current.title,
                    section: 1,
                    tab: 0,
                    dirty: false,
                    dialog: Dialog::None,
                    log: Vec::new(),
                    import: String::new(),
                    message: String::new(),
                    undo: Vec::new(),
                }))
            }
            Err(e) => b.status = e,
        }
    });
}
pub(super) fn message(ui: &mut Ui) {
    BAY.with_borrow(|b| {
        if !b.status.is_empty() {
            note(ui, &b.status);
        }
    });
}
pub(super) fn overlay(ui: &mut Ui, part: Part, source: &Archive, current_code: &str) -> bool {
    BAY.with_borrow_mut(|b| {
        let slot = b.slot;
        let current = b.current(slot, current_code);
        let mut accepted = None;
        let mut exit = false;
        match &mut b.screen {
            ViewMode::Roster | ViewMode::Mission => return false,
            ViewMode::Picker(picker) => match part {
                Part::Body => {
                    let height = ui.clip_rect().height().clamp(220., 650.) - 12.;
                    ui.columns(2, |cols| {
                        let preview = picker.selected().unwrap_or(&current);
                        draw_preview(&mut cols[0], source, preview, height, true);
                        if picker.draw(&mut cols[1], height, &current) {
                            accepted = picker.selected().filter(|d| d.error.is_none()).cloned();
                        }
                    });
                }
                Part::Footer => {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(d) = picker.selected().filter(|d| d.error.is_none())
                            && action(ui, &format!("USE FOR {}", LABELS[slot]), Kind::Primary)
                        {
                            accepted = Some(d.clone());
                        }
                        if action(ui, "CANCEL", Kind::Secondary) {
                            exit = true;
                        }
                    });
                }
            },
            ViewMode::Lab(lab) => match part {
                Part::Body => {
                    let height = ui.clip_rect().height().clamp(220., 650.) - 12.;
                    let width = ui.available_width();
                    ui.horizontal_top(|ui| {
                        let left = (width * 0.38).min((width - 470.).max(170.));
                        let d = Design {
                            title: lab.title.clone(),
                            code: lab.draft.preview().mech.designation.clone(),
                            draft: Some(lab.draft.clone()),
                            ..Default::default()
                        };
                        ui.allocate_ui_with_layout(
                            egui::vec2(left, height),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(left);
                                draw_preview(ui, source, &d, height, false);
                            },
                        );
                        ui.vertical(|ui| {
                            ui.set_width((width - left - 16.).max(220.));
                            egui::ScrollArea::vertical()
                                .id_salt(("lab", lab.tab))
                                .max_height(height)
                                .show(ui, |ui| exit = lab.draw(ui, source));
                        });
                    });
                }
                Part::Footer => {
                    if lab.dialog == Dialog::None {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if action(ui, "APPLY", Kind::Primary) {
                                match lab.draft.validate() {
                                    Ok(()) => {
                                        accepted = Some(Design {
                                            code: lab.draft.preview().mech.designation.clone(),
                                            title: lab.title.clone(),
                                            draft: Some(lab.draft.clone()),
                                            saved: !lab.dirty && !lab.title.is_empty(),
                                            error: None,
                                        })
                                    }
                                    Err(e) => lab.message = e,
                                }
                            }
                            if action(ui, "CANCEL", Kind::Secondary) {
                                if lab.dirty {
                                    lab.dialog = Dialog::Discard;
                                } else {
                                    exit = true;
                                }
                            }
                        });
                    }
                }
            },
        }
        if let Some(choice) = accepted {
            b.pending = Some((slot, choice));
            exit = true;
        }
        if exit {
            b.screen = ViewMode::Roster;
            b.status.clear();
            ui.ctx().request_repaint();
        }
        true
    })
}

pub(crate) fn launch(shell: &mut Shell, archive: &Archive) -> Effect {
    if busy() {
        return Effect::None;
    }
    let mut effect = shell.launch_instant_action(archive);
    if let Effect::InstantActionMission(launch) = &mut effect
        && let Some(page) = &mut shell.instant_action
    {
        let result = BAY.with_borrow(|b| -> Result<(), String> {
            let mut seat = 0;
            for i in 0..6 {
                let Some(code) = page.configuration(page.point(i)) else {
                    continue;
                };
                if let Some(draft) = b.current(i, code).draft {
                    if i < 3 {
                        draft.apply_to(launch, seat)?;
                    } else {
                        draft.apply_enemy(launch, i - 3, code)?;
                    }
                }
                if i < 3 {
                    seat += 1;
                }
            }
            Ok(())
        });
        if let Err(e) = result {
            page.refusal = Some(e);
            return Effect::None;
        }
    }
    effect
}

pub(super) fn custom_seat() -> bool {
    BAY.with_borrow(|b| b.slots[NETWORK].is_some())
}

/// Deterministic states for the shell screenshot harness, by the still's
/// name; `false` for a name it does not know. Each starts from the roster.
pub(crate) fn review(
    page: &mercs_shell::instant_action::SetupPage,
    source: &Archive,
    state: &str,
) -> bool {
    review_close();
    let slot = page.selected;
    let point = page.point(slot);
    let code = page.configuration(point).unwrap_or(
        if point == mercs_shell::instant_action::Point::Random {
            SPECIAL_RANDOM
        } else {
            SPECIAL_EMPTY
        },
    );
    let picker = |edit: &dyn Fn(&mut Picker)| {
        open(
            slot,
            code,
            page.roster.iter().flat_map(|c| c.variants.iter().cloned()),
            source,
        );
        BAY.with_borrow_mut(|b| {
            if let ViewMode::Picker(p) = &mut b.screen {
                edit(p);
            }
        });
    };
    let lab = |change: &dyn Fn(&mut Editor)| {
        edit(slot, code, source);
        BAY.with_borrow_mut(|b| {
            if let ViewMode::Lab(lab) = &mut b.screen {
                change(lab);
            }
        });
    };
    let mode = |lab: &mut Editor| {
        lab.change("G2 mode: group".into(), |d| {
            d.modes[1] = true;
            Ok(())
        });
    };
    match state {
        "picker" => picker(&|p| p.query = "mad cat".into()),
        "picker-open" => picker(&|_| {}),
        "picker-keyboard" => picker(&|p| p.query = "hat".into()),
        "picker-filters" => picker(&|p| {
            p.class = 3;
            p.tech = 2;
        }),
        "picker-none" => picker(&|p| p.query = "zeuss".into()),
        "lab" => lab(&|_| {}),
        "groups" => lab(&|lab| lab.tab = 1),
        "changes" => lab(&|lab| {
            mode(lab);
            lab.tab = 2;
        }),
        "lab-refused" => lab(&|lab| {
            for _ in 0..4 {
                let movement = lab.draft.preview().mech.config.movement + 1;
                lab.edit(format!("Walk {movement}"), LabEdit::Movement { movement });
            }
        }),
        "lab-discard" => lab(&|lab| {
            mode(lab);
            lab.dialog = Dialog::Discard;
        }),
        "lab-save" => lab(&|lab| {
            mode(lab);
            lab.title = "Ridge Runner II".into();
            lab.dialog = Dialog::Save;
        }),
        "lab-replace" => lab(&|lab| {
            mode(lab);
            lab.title = "Brawler".into();
            lab.dialog = Dialog::Replace(PathBuf::from("brawler.omd"));
        }),
        "lab-import" => lab(&|lab| {
            lab.import = "night-raider.omd".into();
            lab.dialog = Dialog::Import;
            if let Err(why) = read_design(source, std::path::Path::new("night-raider.omd")) {
                lab.message = why;
            }
        }),
        // The roster after APPLY: this slot flies an edited, unsaved copy.
        "applied" => BAY.with_borrow_mut(|b| {
            if let Ok(mut draft) = Draft::new(source, code) {
                draft.modes[1] = true;
                b.slots[slot] = Some(Design {
                    code: code.to_ascii_lowercase(),
                    draft: Some(draft),
                    ..Default::default()
                });
            }
        }),
        _ => return false,
    }
    true
}
/// Back to the roster for the harness's next still: no question asked, and
/// nothing applied.
pub(crate) fn review_close() {
    BAY.with_borrow_mut(|b| {
        b.screen = ViewMode::Roster;
        b.pending = None;
        b.status.clear();
    });
}
/// The multiplayer page's preferred seat as an edited local copy of `code`
/// (or stock again, with `None`), for the net-shell harness's still.
pub(crate) fn review_network(source: &Archive, code: Option<&str>) {
    BAY.with_borrow_mut(|b| {
        b.slots[NETWORK] = code.and_then(|code| {
            let mut draft = Draft::new(source, code).ok()?;
            draft.modes[1] = true;
            Some(Design {
                code: code.to_ascii_lowercase(),
                draft: Some(draft),
                ..Default::default()
            })
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_require_every_word_and_combine_with_tonnage_and_tech() {
        let row = ResultRow {
            design: Design {
                code: "tbr00std".into(),
                title: "Blue Bay".into(),
                saved: true,
                ..Default::default()
            },
            search: "timber wolf mad cat prime".into(),
        };
        let mut p = Picker {
            query: "MAD blue tbr".into(),
            source: 2,
            class: 3,
            tech: 2,
            ..Default::default()
        };
        assert!(p.accepts(&row));
        p.tech = 1;
        assert!(!p.accepts(&row));
        p.tech = 0;
        p.class = 4;
        assert!(!p.accepts(&row));
        p.class = 0;
        p.source = 1;
        assert!(!p.accepts(&row));
        p.source = 0;
        p.query.push_str(" impossible");
        assert!(!p.accepts(&row));
    }

    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn picker_draft_cancel_and_isolated_apply() {
        let path = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let archive = Archive::open(std::fs::read(&path).unwrap())
            .unwrap()
            .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join("bay-test"),
        ));
        shell.open_instant_action_setup(&archive, 32202);
        let original = shell.instant_action.clone().unwrap();
        let code = original.configuration(original.player[0]).unwrap();
        edit(0, code, &archive);
        BAY.with_borrow_mut(|b| {
            let ViewMode::Lab(editor) = &mut b.screen else {
                panic!("no editor")
            };
            editor.change("Mode".into(), |d| {
                d.modes[1] = true;
                Ok(())
            });
        });
        assert!(back() && busy());
        assert!(back() && busy());
        assert_eq!(shell.instant_action.as_ref(), Some(&original));
        assert!(matches!(launch(&mut shell, &archive), Effect::None));
        BAY.with_borrow_mut(|b| {
            let ViewMode::Lab(editor) = &b.screen else {
                panic!()
            };
            b.slots[0] = Some(Design {
                code: code.into(),
                draft: Some(editor.draft.clone()),
                ..Default::default()
            });
            b.screen = ViewMode::Roster;
        });
        let Effect::InstantActionMission(flight) = launch(&mut shell, &archive) else {
            panic!("no launch")
        };
        assert!(
            flight
                .generated
                .unwrap()
                .resources
                .contains_key("@openmercs/player-modes")
        );
        assert!(shell.career.is_none());
        let after = shell.instant_action.as_ref().unwrap();
        assert_eq!(after.setup(), original.setup());
        assert_eq!(after.selected, original.selected);
        reset_ia();
    }
}
