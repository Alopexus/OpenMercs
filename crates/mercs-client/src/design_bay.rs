// **The shared selection of Layout B** (items 09 and 31): the Mech shown on
// the Instant Action and multiplayer pages, the selector that chooses it, and
// the MechLab working copy that edits it. Working copies stay outside the
// career, and both pages read the same validated `.omd` files.
//
// Drawn to the approved boards with `layout_b`'s parts: this file holds the
// state, the Mech block both pages share (`mech_block`) and the selector
// (`selector`). `design_lab.rs`, included at its end, is the working copy,
// which is the campaign's own Mechlab swapped in over the page.
use super::layout_b::{self as lb, B, Face, Look, Tag, tone};
use super::*;
use mercs_campaign::{coop::LabEdit, lab, progression::ResourceSource};
use mercs_coop::loadout::{self, Draft};
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf};

pub(super) const NETWORK: usize = 6;
const LABELS: [&str; 7] = [
    "YOU",
    "FRIEND 1",
    "FRIEND 2",
    "ENEMY 1",
    "ENEMY 2",
    "ENEMY 3",
    "YOUR PREFERENCE",
];
const SPECIAL_EMPTY: &str = "-";
const SPECIAL_RANDOM: &str = "?";

/// A slot's caption: YOU, FRIEND 1 and so on.
pub(super) fn caption(slot: usize) -> &'static str {
    LABELS[slot.min(NETWORK)]
}

/// What a chassis and configuration are called: the chassis as its own pilot
/// names it, the configuration's designation, and the other side's name for
/// the chassis where it has one.
#[derive(Clone, Default)]
struct Names {
    chassis: String,
    designation: String,
    reporting: String,
}

/// Capitals to a name's case, a word at a time: "MAD CAT" to "Mad Cat". A
/// designation with a digit or a hyphen (AS7-D) stays as it is.
fn name_case(words: &str) -> String {
    words
        .split(' ')
        .map(|word| {
            if word.len() < 2 || word.chars().any(|c| c.is_ascii_digit() || c == '-') {
                return word.to_owned();
            }
            let mut letters = word.chars();
            let first = letters.next().unwrap_or_default();
            first
                .to_uppercase()
                .chain(letters.flat_map(char::to_lowercase))
                .collect()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

thread_local! {
    static NAMES: RefCell<BTreeMap<String, Names>> = const { RefCell::new(BTreeMap::new()) };
    static STOCK: RefCell<BTreeMap<String, Option<Loadout>>> = const { RefCell::new(BTreeMap::new()) };
}

fn names(code: &str, archive: &Archive) -> Names {
    let key = code.to_ascii_lowercase();
    if let Some(known) = NAMES.with_borrow(|n| n.get(&key).cloned()) {
        return known;
    }
    // A chassis the designations table has no name for (battle armour) is
    // called what its own configuration is called.
    let chassis = crate::designations::chassis_name(&key)
        .map(str::to_owned)
        .or_else(|| archive.mek(&key).map(|m| name_case(m.display_name.trim())))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| key.to_uppercase());
    let mut found = Names {
        chassis,
        ..Default::default()
    };
    if let Some(mek) = archive.mek(&key) {
        let weapons: Vec<_> = mek
            .weapons
            .iter()
            .filter_map(|w| mercs_sim::weapon_catalog::entry_at(w.weapon_class).map(|e| e.name))
            .collect();
        let own = crate::designations::side_of(&key);
        if let Some((_, Some(designation))) = crate::designations::of(&key, &weapons, own) {
            found.designation = name_case(&designation);
        }
        if own == crate::designations::Side::Clan
            && let Some((reporting, _)) =
                crate::designations::of(&key, &weapons, crate::designations::Side::InnerSphere)
        {
            let reporting = name_case(&reporting);
            if !reporting.eq_ignore_ascii_case(&found.chassis) {
                found.reporting = reporting;
            }
        }
    }
    NAMES.with_borrow_mut(|n| n.insert(key, found.clone()));
    found
}

/// One line of the weapons list: a kind of weapon in one group, or in none.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fitted {
    pub name: String,
    pub count: usize,
    /// The group from zero; `None` for a weapon in no group (tester feedback
    /// item 29), drawn as a dashed square. A weapon in several groups has a
    /// line in each.
    pub group: Option<usize>,
    /// The group fires all at once (a filled square) rather than in turn.
    pub group_fire: bool,
}

/// A design's weapons as the page lists them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Loadout {
    pub rows: Vec<Fitted>,
    pub fitted: usize,
    /// Whether the groups and modes are as a stock design ships them.
    pub stock_groups: bool,
}

impl Loadout {
    fn of(draft: &Draft) -> Self {
        let mech = &draft.preview().mech;
        let guns = &mech.config.weapons;
        let mut rows = Vec::<Fitted>::new();
        for (index, gun) in guns.iter().enumerate() {
            let name = mercs_shell::shell::weapon_name(gun.weapon_class);
            // Its groups (item 29): each a line, or none at all.
            let set = mech.weapon_set(index);
            let groups: Vec<Option<usize>> = if set == 0 {
                vec![None]
            } else {
                (0..5).filter(|g| set & (1 << g) != 0).map(Some).collect()
            };
            for group in groups {
                match rows.iter_mut().find(|r| r.name == name && r.group == group) {
                    Some(row) => row.count += 1,
                    None => rows.push(Fitted {
                        name: name.clone(),
                        count: 1,
                        group,
                        group_fire: group.is_some_and(|g| draft.modes[g]),
                    }),
                }
            }
        }
        Self {
            stock_groups: rows.iter().all(|r| r.group == Some(0) && !r.group_fire),
            fitted: guns.len(),
            rows,
        }
    }
    /// How the groups stand, in a sentence.
    pub fn groups_line(&self) -> String {
        if self.rows.is_empty() {
            return "No weapons fitted".into();
        }
        if self.stock_groups {
            return "Every weapon in group 1, chain fire, as the stock design ships".into();
        }
        (0..5)
            .filter_map(|group| {
                let count: usize = self
                    .rows
                    .iter()
                    .filter(|r| r.group == Some(group))
                    .map(|r| r.count)
                    .sum();
                let fire = self
                    .rows
                    .iter()
                    .any(|r| r.group == Some(group) && r.group_fire);
                (count > 0).then(|| {
                    format!(
                        "G{} \u{00d7}{count} {}",
                        group + 1,
                        if fire { "fires as a GROUP" } else { "chain" }
                    )
                })
            })
            .collect::<Vec<_>>()
            .join(" \u{00b7} ")
    }
    /// The touch page's one line.
    pub fn summary(&self) -> String {
        let weapons = match self.fitted {
            1 => "1 weapon".to_owned(),
            n => format!("{n} weapons"),
        };
        if self.stock_groups {
            return format!("{weapons} \u{00b7} every group chain fire");
        }
        let fire: Vec<_> = (0..5)
            .filter(|&g| self.rows.iter().any(|r| r.group == Some(g) && r.group_fire))
            .map(|g| format!("G{}", g + 1))
            .collect();
        if fire.is_empty() {
            format!("{weapons} \u{00b7} grouped, chain fire")
        } else {
            format!("{weapons} \u{00b7} {} fires as a GROUP", fire.join(", "))
        }
    }
    fn counts(&self) -> BTreeMap<&str, usize> {
        let mut counts = BTreeMap::new();
        for row in &self.rows {
            *counts.entry(row.name.as_str()).or_default() += row.count;
        }
        counts
    }
}

/// Where a design comes from, as the boards tag it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    Stock,
    Saved,
    /// A working copy applied to a slot and not saved.
    Edited,
    AddOn,
    Unavailable,
    /// RANDOM, EMPTY or the server's choice: no Mech.
    Special,
}

#[derive(Clone, Default)]
pub(super) struct Design {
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
    /// The configuration it is built on (`tbr00std`), or RANDOM's and
    /// EMPTY's marks.
    pub(super) fn code(&self) -> &str {
        &self.code
    }
    /// A saved design's own name; empty for any other.
    #[cfg(test)]
    pub(super) fn title(&self) -> &str {
        &self.title
    }
    /// Whether it is one of the player's saved designs.
    pub(super) fn is_saved(&self) -> bool {
        self.saved
    }
    /// **A saved design a seat can fly**: read (the lab's rules done again
    /// on its edits as it loaded), and within its tonnage with no refit
    /// unfinished, as APPLY and LAUNCH require.
    fn flies(&self) -> bool {
        self.saved
            && self.error.is_none()
            && self.draft.as_ref().is_some_and(|d| d.validate().is_ok())
    }
    /// The same entry: the same configuration under the same saved name.
    pub(super) fn same(&self, other: &Self) -> bool {
        self.code == other.code
            && self.title == other.title
            && self.saved == other.saved
            && self.draft.is_some() == other.draft.is_some()
    }
    pub fn origin(&self) -> Origin {
        if self.error.is_some() {
            Origin::Unavailable
        } else if self.row().is_none() {
            Origin::Special
        } else if self.saved {
            Origin::Saved
        } else if self.draft.is_some() {
            Origin::Edited
        } else if mercs_addons::active()
            .ok()
            .and_then(|a| a.variant(&self.code))
            .is_some()
        {
            Origin::AddOn
        } else {
            Origin::Stock
        }
    }
    /// RANDOM, EMPTY or the server's choice, in the boards' capitals.
    fn special(&self) -> Option<&'static str> {
        match self.code.as_str() {
            "" => Some("SERVER'S CHOICE"),
            SPECIAL_EMPTY => Some("EMPTY"),
            SPECIAL_RANDOM => Some("RANDOM"),
            _ => None,
        }
    }
    /// The chassis and its designation: "Timber Wolf Prime", "Atlas AS7-D".
    fn base_label(&self, archive: &Archive) -> String {
        let names = names(&self.code, archive);
        if names.designation.is_empty() {
            names.chassis
        } else {
            format!("{} {}", names.chassis, names.designation)
        }
    }
    /// What the design is called: a saved design by its own name, a working
    /// copy by its base and "edited", a stock one by chassis and designation.
    pub fn label(&self, archive: &Archive) -> String {
        if let Some(special) = self.special() {
            return special.to_owned();
        }
        if !self.title.is_empty() {
            return self.title.clone();
        }
        if self.row().is_none() {
            return self.code.to_uppercase();
        }
        let base = self.base_label(archive);
        if self.origin() == Origin::Edited {
            format!("{base} \u{00b7} edited")
        } else {
            base
        }
    }
    pub fn tons(&self) -> i32 {
        self.row().map_or(0, |c| c.tonnage)
    }
    fn clan(&self) -> bool {
        self.row().is_some_and(|c| c.technology_base == 0)
    }
    fn side(&self) -> &'static str {
        if self.clan() { "Clan" } else { "Inner Sphere" }
    }
    /// The line under the name: code, tonnage, technology and source, or
    /// what a slot without a Mech means.
    pub fn sub(&self, archive: &Archive) -> String {
        match self.code.as_str() {
            "" => return "The server seats you in the Mech of its first free seat.".into(),
            SPECIAL_EMPTY => return "No Mech at this point.".into(),
            SPECIAL_RANDOM => {
                return "A random Mech from the first group. This slot may be empty.".into();
            }
            _ => {}
        }
        if self.row().is_none() {
            return self
                .error
                .clone()
                .unwrap_or_else(|| "This design cannot be read.".into());
        }
        let facts = format!(
            "{} \u{00b7} {} t \u{00b7} {}",
            self.code.to_uppercase(),
            self.tons(),
            self.side()
        );
        match self.origin() {
            Origin::Saved => format!(
                "saved design \u{00b7} from {} \u{00b7} {facts}",
                self.base_label(archive)
            ),
            Origin::Edited => format!(
                "{facts} \u{00b7} working copy of {}, not saved",
                self.base_label(archive)
            ),
            Origin::AddOn => format!("{facts} \u{00b7} add-on variant"),
            Origin::Unavailable => format!("{facts} \u{00b7} unavailable"),
            _ => format!("{facts} \u{00b7} stock"),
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
    /// The weapons as fitted: a copy's own, a stock design's from its
    /// configuration (read once a configuration).
    pub fn loadout(&self, archive: &Archive) -> Option<Loadout> {
        if self.error.is_some() || self.row().is_none() {
            return None;
        }
        if let Some(draft) = &self.draft {
            return Some(Loadout::of(draft));
        }
        if let Some(known) = STOCK.with_borrow(|s| s.get(&self.code).cloned()) {
            return known;
        }
        let read = Draft::new(archive, &self.code)
            .ok()
            .map(|d| Loadout::of(&d));
        STOCK.with_borrow_mut(|s| s.insert(self.code.clone(), read.clone()));
        read
    }
    /// How this design differs from `current`, the slot's own: tonnage,
    /// technology, and the weapon counts that differ.
    fn against(&self, current: &Self, archive: &Archive) -> Option<String> {
        if self.same(current) || self.row().is_none() || current.row().is_none() {
            return None;
        }
        let mut parts = Vec::new();
        let tons = self.tons() - current.tons();
        if tons != 0 {
            parts.push(format!(
                "{}{} t",
                if tons > 0 { '+' } else { '\u{2212}' },
                tons.abs()
            ));
        }
        if self.clan() != current.clan() {
            parts.push(format!("{} instead of {}", self.side(), current.side()));
        }
        if let (Some(a), Some(b)) = (self.loadout(archive), current.loadout(archive)) {
            let (a, b) = (a.counts(), b.counts());
            let mut names: Vec<&str> = a.keys().chain(b.keys()).copied().collect();
            names.sort_unstable();
            names.dedup();
            for name in names {
                let (new, now) = (
                    a.get(name).copied().unwrap_or(0),
                    b.get(name).copied().unwrap_or(0),
                );
                if new != now {
                    parts.push(format!("{name} \u{00d7}{new} (now \u{00d7}{now})"));
                }
            }
        }
        if parts.is_empty() {
            parts.push("the same tonnage, technology and weapons".into());
        }
        Some(format!(
            "Against {}: {}",
            current.label(archive),
            parts.join(" \u{00b7} ")
        ))
    }
}
fn folder() -> Result<PathBuf, String> {
    folder_in(&crate::campaign::env_path)
}
/// **The designs folder**, beside the controls file, from the variables
/// `var` gives (a test's own, not the process's): `designs` in the folder
/// of `MERCS_CONTROLS`, else in the data folder's `Mercs` (`APPDATA`,
/// `XDG_DATA_HOME`, `HOME/.local/share`). On Android that is the app's
/// private `files/data/Mercs/designs` (`machine::paths::android_defaults`).
fn folder_in(var: &dyn Fn(&str) -> Option<PathBuf>) -> Result<PathBuf, String> {
    crate::pad_bindings::path_in(var)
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
    saved_in(source, &folder()?)
}
/// **The player's saved designs a seat's previous and next reach**, read
/// from the designs folder at each press: every one that flies
/// ([`Design::flies`]), in the selector's order (by name). One that does not
/// stays in the selector, marked why.
pub(super) fn cycled(source: &Archive) -> Vec<Design> {
    folder().map_or_else(|_| Vec::new(), |root| cycled_in(source, &root))
}
/// [`cycled`] from the designs folder `root`.
pub(super) fn cycled_in(source: &Archive, root: &std::path::Path) -> Vec<Design> {
    saved_in(source, root)
        .unwrap_or_default()
        .into_iter()
        .map(|(_, d)| d)
        .filter(Design::flies)
        .collect()
}
/// A saved design as the cycle holds it, with no copy behind it, for the
/// page's tests.
#[cfg(test)]
pub(super) fn saved_for_test(code: &str, title: &str) -> Design {
    Design {
        code: code.into(),
        title: title.into(),
        saved: true,
        ..Default::default()
    }
}
fn saved_in(source: &Archive, root: &std::path::Path) -> Result<Vec<(PathBuf, Design)>, String> {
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

/// One entry of the selector: the design, what a search matches, and the
/// row's two lines.
struct ResultRow {
    design: Design,
    search: String,
    title: String,
    variant: String,
    sub: String,
}
impl ResultRow {
    fn new(d: Design, archive: &Archive) -> Self {
        let mut search = format!("{} {} {}", d.label(archive), d.code, d.tons());
        let (mut title, mut variant) = (d.label(archive), String::new());
        let mut sub = d.sub(archive);
        if let Some(row) = d.row() {
            let names = names(&d.code, archive);
            search.push_str(&format!(
                " {} {} {} {} {}",
                row.key, row.stem, names.chassis, names.designation, names.reporting
            ));
            if let Some(m) = archive.mek(&d.code) {
                search.push_str(&format!(" {}", m.display_name));
            }
            let facts = format!(
                "{} \u{00b7} {} t \u{00b7} {}",
                d.code.to_uppercase(),
                d.tons(),
                d.side()
            );
            if d.title.is_empty() && d.origin() != Origin::Edited {
                title = names.chassis.clone();
                variant = names.designation.clone();
                sub = if names.reporting.is_empty() {
                    facts
                } else {
                    format!("{facts} \u{00b7} IS name {}", names.reporting)
                };
            } else {
                sub = format!("{} \u{00b7} {facts}", d.base_label(archive));
            }
        }
        if let Some(why) = &d.error {
            sub = why.clone();
        }
        Self {
            design: d,
            search: search.to_lowercase(),
            title,
            variant,
            sub,
        }
    }
}

const SOURCES: [&str; 3] = ["ALL", "STOCK", "SAVED"];
const CLASSES: [&str; 4] = ["LIGHT", "MEDIUM", "HEAVY", "ASSAULT"];
const TECHS: [&str; 2] = ["IS", "CLAN"];

#[derive(Default)]
struct Picker {
    rows: Vec<ResultRow>,
    query: String,
    /// ALL, STOCK or SAVED.
    source: usize,
    /// No class, or LIGHT, MEDIUM, HEAVY, ASSAULT from one.
    class: usize,
    /// Either technology, or IS (1) or CLAN (2).
    tech: usize,
    focus: usize,
    reveal: bool,
    error: String,
    /// Touch: the tabs and chips popped out from their one FILTERS button.
    filters_open: bool,
}
impl Picker {
    fn accepts_in(&self, row: &ResultRow, source: usize) -> bool {
        let d = &row.design;
        // The Enhanced HUD's classes: to 35 t light, 55 medium, 75 heavy.
        let class = match d.tons() {
            0 => 0,
            1..=35 => 1,
            36..=55 => 2,
            56..=75 => 3,
            _ => 4,
        };
        (source == 0 || (source == 2) == d.saved)
            && (self.class == 0 || self.class == class)
            && (self.tech == 0 || (class != 0 && (self.tech == 2) == d.clan()))
            && loadout::matches(&self.query, &row.search, &d.code, &d.title)
    }
    fn accepts(&self, row: &ResultRow) -> bool {
        self.accepts_in(row, self.source)
    }
    fn matches(&self) -> Vec<usize> {
        (0..self.rows.len())
            .filter(|&i| self.accepts(&self.rows[i]))
            .collect()
    }
    fn selected(&self) -> Option<&Design> {
        self.rows
            .get(self.focus)
            .filter(|r| self.accepts(r))
            .map(|r| &r.design)
    }
    /// Move the highlight by `step` rows of the list as filtered.
    fn step(&mut self, step: isize) {
        let matches = self.matches();
        let at = matches.iter().position(|&i| i == self.focus);
        let next = match at {
            Some(at) => at
                .saturating_add_signed(step)
                .min(matches.len().saturating_sub(1)),
            None => 0,
        };
        if let Some(&row) = matches.get(next) {
            self.focus = row;
            self.reveal = true;
        }
    }
}

/// What the selector asked for this pass.
enum Asked {
    Nothing,
    Cancel,
    Use,
}

impl Picker {
    /// **The selector's panel** (the `IAB` board, picking): its heading and
    /// count, the search, the tabs with their counts, the class and
    /// technology chips, the results between them and the pinned footer,
    /// and the footer's SELECTED line, CANCEL and USE FOR.
    fn draw(
        &mut self,
        ui: &mut Ui,
        b: B,
        rect: egui::Rect,
        slot: usize,
        current: &Design,
    ) -> Asked {
        let mut asked = Asked::Nothing;
        let painter = ui.painter().clone();
        // The panel takes the pointer over everything under it.
        ui.interact(rect, ui.id().with("selector-ground"), egui::Sense::click());
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.left() - b.px(28.0), rect.top()),
                rect.left_bottom(),
            ),
            0.0,
            tone::black(0.35),
        );
        painter.rect_filled(
            rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(10, 10, 12, 247),
        );
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(1.0, rect.height())),
            0.0,
            colour(palette::AMBER),
        );
        let pad = b.pick(16.0, 12.0);
        let inner = rect.shrink(pad);
        let gap = b.px(10.0);
        let id = ui.id().with("selector");
        let mut y = inner.top();

        // Heading, count and (on touch) the close button.
        let head = b.pick(12.0, 48.0);
        let matches = self.matches();
        let mut right = inner.right();
        if b.touch {
            let close =
                egui::Rect::from_min_size(egui::pos2(right - head, y), egui::Vec2::splat(head));
            let response = lb::button(ui, b, close, id.with("close"), "", Look::Outline, true);
            let (c, k) = (close.center(), b.px(7.0));
            let stroke = egui::Stroke::new(b.px(2.0), colour(palette::TEXT));
            painter.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], stroke);
            painter.line_segment([c + egui::vec2(-k, k), c + egui::vec2(k, -k)], stroke);
            if response.clicked() {
                asked = Asked::Cancel;
            }
            right = close.left() - b.px(10.0);
        }
        let heading = if slot == NETWORK {
            "CHOOSE YOUR PREFERENCE".to_owned()
        } else {
            format!("CHOOSE FOR {}", caption(slot))
        };
        let cy = y + head * 0.5;
        lb::left(
            &painter,
            inner.left(),
            cy,
            lb::text(&painter, b, &heading, Face::C7, 12.0, 0.12, None),
            colour(palette::TEXT_TITLE),
        );
        lb::right(
            &painter,
            right,
            cy,
            lb::text(
                &painter,
                b,
                &format!("{} of {}", matches.len(), self.rows.len()),
                Face::M4,
                9.5,
                0.0,
                None,
            ),
            colour(palette::TEXT_MUTED),
        );
        y += head + gap;

        // The search. **On touch the tabs and chips are one FILTERS button
        // at its right** (the owner, 2026-12-17, of the multiplayer page's
        // filters: "behind a single filter button instead that pops them
        // out when tapped", and the same wherever buttons crowd a list):
        // the row they took goes to the results.
        let narrowed =
            (self.source != 0) as usize + (self.class != 0) as usize + (self.tech != 0) as usize;
        let filters_words = if narrowed == 0 {
            "FILTERS".to_owned()
        } else {
            format!("FILTERS \u{00b7} {narrowed}")
        };
        let filters_w = if b.touch {
            lb::tab_width(&painter, b, &filters_words, 12.0, 14.0) + b.px(8.0)
        } else {
            0.0
        };
        let field = egui::Rect::from_min_size(
            egui::pos2(inner.left(), y),
            egui::vec2(inner.width() - filters_w, b.pick(34.0, 48.0)),
        );
        if b.touch {
            let at = egui::Rect::from_min_max(
                egui::pos2(field.right() + b.px(8.0), field.top()),
                egui::pos2(inner.right(), field.bottom()),
            );
            if lb::tab(
                ui,
                b,
                at,
                id.with("filters-open"),
                &filters_words,
                self.filters_open || narrowed > 0,
                self.filters_open,
                12.0,
            )
            .clicked()
            {
                self.filters_open = !self.filters_open;
            }
        }
        let hint = if b.touch { "TAP TO TYPE" } else { "ESC KEEPS" };
        let hint_galley = lb::text(&painter, b, hint, Face::M4, 9.5, 0.0, None);
        let hint_width = hint_galley.size().x + b.px(10.0);
        let search = lb::field(
            ui,
            b,
            field,
            id.with("search"),
            &mut self.query,
            // Shorter beside FILTERS on touch, where the long one was cut.
            if b.touch {
                "Mech, code or saved name"
            } else {
                "Chassis, variant, code or saved name"
            },
            if b.touch { 16.0 } else { 14.0 },
            31.0,
            hint_width / b.u,
            true,
            false,
        );
        lb::magnifier(
            &painter,
            b,
            egui::pos2(field.left() + b.px(17.0), field.center().y),
            13.0,
            tone::AMBER_MID,
        );
        lb::right(
            &painter,
            field.right() - b.px(10.0),
            field.center().y,
            hint_galley,
            colour(palette::TEXT_DISABLED),
        );
        if self.reveal && !b.touch && self.query.is_empty() {
            search.request_focus();
        }
        let enter = search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut changed = search.changed();
        y = field.bottom() + gap;

        // The tabs with their counts, then the class and technology chips:
        // two rows on the desktop; on touch three, popped out from FILTERS
        // over the results and ended with DONE.
        let counts: Vec<usize> = (0..3)
            .map(|s| self.rows.iter().filter(|r| self.accepts_in(r, s)).count())
            .collect();
        let tab_h = b.pick(26.0, 48.0);
        let chip_h = b.pick(24.0, 48.0);
        let strip_h = if b.touch {
            0.0
        } else {
            tab_h + b.px(6.0) + chip_h
        };
        let popped = self.filters_open;
        let mut done = false;
        let strip = egui::Rect::from_min_size(
            egui::pos2(inner.left(), y),
            egui::vec2(inner.width(), strip_h),
        );
        let mut strip_ui = ui.new_child(egui::UiBuilder::new().max_rect(strip).id_salt("chips"));
        strip_ui.set_clip_rect(strip.intersect(ui.clip_rect()));
        let mut chips = |ui: &mut Ui, origin: egui::Pos2| {
            let p = ui.painter().clone();
            let (mut x, mut y) = (origin.x, origin.y);
            for (i, name) in SOURCES.iter().enumerate() {
                let label = format!("{name} {}", counts[i]);
                let w = lb::tab_width(
                    &p,
                    b,
                    &label,
                    if b.touch { 13.0 } else { 11.0 },
                    if b.touch { 16.0 } else { 10.0 },
                );
                let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, tab_h));
                if lb::tab(
                    ui,
                    b,
                    r,
                    id.with(("source", i)),
                    &label,
                    self.source == i,
                    false,
                    if b.touch { 13.0 } else { 11.0 },
                )
                .clicked()
                {
                    self.source = i;
                    changed = true;
                }
                x += w + b.px(6.0);
            }
            x = origin.x;
            y += tab_h + b.px(6.0);
            let size = if b.touch { 12.0 } else { 10.0 };
            let pad = if b.touch { 14.0 } else { 8.0 };
            for (i, name) in CLASSES.iter().enumerate() {
                let w = lb::tab_width(&p, b, name, size, pad);
                let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, chip_h));
                if lb::tab(
                    ui,
                    b,
                    r,
                    id.with(("class", i)),
                    name,
                    self.class == i + 1,
                    true,
                    size,
                )
                .clicked()
                {
                    self.class = if self.class == i + 1 { 0 } else { i + 1 };
                    changed = true;
                }
                x += w + b.px(6.0);
            }
            if b.touch {
                x = origin.x;
                y += chip_h + b.px(6.0);
            } else {
                p.rect_filled(
                    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(1.0, chip_h)),
                    0.0,
                    tone::white(0.18),
                );
                x += 1.0 + b.px(6.0);
            }
            for (i, name) in TECHS.iter().enumerate() {
                let w = lb::tab_width(&p, b, name, size, pad);
                let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, chip_h));
                if lb::tab(
                    ui,
                    b,
                    r,
                    id.with(("tech", i)),
                    name,
                    self.tech == i + 1,
                    true,
                    size,
                )
                .clicked()
                {
                    self.tech = if self.tech == i + 1 { 0 } else { i + 1 };
                    changed = true;
                }
                x += w + b.px(6.0);
            }
            if b.touch {
                let r = egui::Rect::from_min_size(
                    egui::pos2(x, y),
                    egui::vec2(lb::tab_width(&p, b, "DONE", size, pad), chip_h),
                );
                if lb::tab(ui, b, r, id.with("filters-done"), "DONE", true, true, size).clicked() {
                    done = true;
                }
            }
        };
        if !b.touch {
            chips(&mut strip_ui, strip.min);
            y = strip.bottom() + gap;
        } else if popped {
            let context = ui.ctx().clone();
            let margin = b.px(8.0);
            let size = egui::vec2(
                inner.width() - 2.0 * margin,
                tab_h + 2.0 * (chip_h + b.px(6.0)),
            );
            egui::Area::new(id.with("filters"))
                .order(egui::Order::Foreground)
                .fixed_pos(strip.min)
                .constrain(false)
                .show(&context, |ui| {
                    egui::Frame::new()
                        .fill(colour(palette::FIELD_BLACK))
                        .stroke(egui::Stroke::new(1.0, colour(palette::AMBER)))
                        .inner_margin(margin)
                        .show(ui, |ui| {
                            let (at, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                            chips(ui, at.min);
                        });
                });
        }
        if done {
            self.filters_open = false;
        }

        // The highlight follows a changed search or filter to its first row.
        let matches = self.matches();
        if changed || !matches.contains(&self.focus) {
            self.focus = matches.first().copied().unwrap_or(usize::MAX);
            self.reveal = true;
        }
        if search.has_focus() {
            let step = ui.input(|i| {
                i.key_pressed(egui::Key::ArrowDown) as isize
                    - i.key_pressed(egui::Key::ArrowUp) as isize
            });
            if step != 0 {
                self.step(step);
            }
        }
        if let Some(index) = ui
            .ctx()
            .data_mut(|d| d.remove_temp::<usize>(search.id.with("suggestion")))
            && let Some(&row) = matches.get(index)
        {
            self.focus = row;
            self.reveal = true;
        }
        let best = matches
            .iter()
            .take(3)
            .map(|&i| {
                let row = &self.rows[i];
                if row.variant.is_empty() {
                    row.title.clone()
                } else {
                    format!("{} {}", row.title, row.variant)
                }
            })
            .collect();
        crate::osk::offer_with(ui.ctx(), &search, "Find Mech", &self.query, false, best);

        // The footer, pinned: SELECTED, CANCEL and USE FOR.
        let foot_h = b.pick(34.0, 56.0);
        let foot =
            egui::Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - foot_h), inner.max);
        lb::rule(
            &painter,
            inner.left(),
            inner.right(),
            foot.top() - b.px(10.0),
        );
        let chosen = self.selected().cloned();
        let usable = chosen.as_ref().is_some_and(|d| d.error.is_none());
        let use_label = if slot == NETWORK {
            "USE AS PREFERENCE".to_owned()
        } else {
            format!("USE FOR {}", caption(slot))
        };
        let use_w = lb::button_width(&painter, b, &use_label, Look::Primary, 14.0);
        let use_rect =
            egui::Rect::from_min_max(egui::pos2(foot.right() - use_w, foot.top()), foot.max);
        let cancel_h = b.pick(32.0, 48.0);
        let cancel_w = lb::button_width(&painter, b, "CANCEL", Look::Outline, 12.0);
        let cancel_rect = egui::Rect::from_center_size(
            egui::pos2(
                use_rect.left() - b.px(8.0) - cancel_w * 0.5,
                foot.center().y,
            ),
            egui::vec2(cancel_w, cancel_h),
        );

        // The results, between the chips and the footer.
        let list = egui::Rect::from_min_max(
            egui::pos2(inner.left(), y),
            egui::pos2(inner.right(), foot.top() - b.px(20.0)),
        );
        let reveal = std::mem::take(&mut self.reveal);
        let row_h = b.pick(40.0, 56.0);
        let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list).id_salt("results"));
        list_ui.set_clip_rect(list.intersect(ui.clip_rect()));
        let mut double = false;
        egui::ScrollArea::vertical()
            .id_salt("selector-results")
            .auto_shrink([false, false])
            .max_height(list.height())
            .show(&mut list_ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(0.0, b.px(4.0));
                if matches.is_empty() {
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), b.px(74.0)),
                        egui::Sense::hover(),
                    );
                    lb::dashed(ui.painter(), b, r, tone::white(0.2));
                    let x = r.left() + b.px(10.0);
                    let title = if self.query.trim().is_empty() {
                        "NO MECH MATCHES THESE FILTERS".to_owned()
                    } else {
                        format!("NO MECH MATCHES \u{201c}{}\u{201d}", self.query.trim())
                    };
                    lb::left(
                        ui.painter(),
                        x,
                        r.top() + b.px(23.0),
                        lb::text(ui.painter(), b, &title, Face::C7, 13.0, 0.06, Some(r.width() - b.px(20.0))),
                        colour(palette::TEXT),
                    );
                    ui.painter().galley(
                        egui::pos2(x, r.top() + b.px(36.0)),
                        lb::paragraph(
                            ui.painter(),
                            b,
                            &format!(
                                "Try fewer letters or clear a filter, or clear the search to see all {}.",
                                self.rows.len()
                            ),
                            Face::B4,
                            11.0,
                            1.4,
                            r.width() - b.px(20.0),
                            2,
                        ),
                        colour(palette::TEXT_BODY),
                    );
                }
                for &i in &matches {
                    let on = i == self.focus;
                    let is_current = self.rows[i].design.same(current);
                    let r = result_row(ui, b, id.with(("row", i)), &self.rows[i], on, is_current, row_h);
                    if r.clicked() || r.gained_focus() {
                        self.focus = i;
                    }
                    double |= r.double_clicked();
                    if reveal && on {
                        r.scroll_to_me_animation(
                            Some(Align::Center),
                            egui::style::ScrollAnimation::none(),
                        );
                    }
                }
            });
        // **The pad's panels** (LT and RT): the results, back to the last
        // row, and the footer, from USE FOR while it can be used.
        ui::pad_panel(ui, "selector-results", list);
        ui::pad_panel_from(ui, "selector-foot", foot, id.with("use"));

        // SELECTED and its reason.
        let text_right = cancel_rect.left() - b.px(8.0);
        let width = text_right - foot.left();
        lb::left(
            &painter,
            foot.left(),
            foot.center().y - b.px(8.0),
            lb::text(&painter, b, "SELECTED", Face::C6, 9.5, 0.14, None),
            colour(palette::TEXT_MUTED),
        );
        let (name, reason) = match &chosen {
            Some(d) if d.row().is_some() => (
                format!("{} \u{00b7} {}", self.row_name(d), d.code.to_uppercase()),
                d.error.clone(),
            ),
            Some(d) => (self.row_name(d), d.error.clone()),
            None => ("Nothing matches".to_owned(), None),
        };
        lb::left(
            &painter,
            foot.left(),
            foot.center().y + b.px(6.0),
            lb::text(&painter, b, &name, Face::C7, 13.0, 0.05, Some(width)),
            colour(palette::AMBER_BRIGHT),
        );
        let reason = reason.or_else(|| (!self.error.is_empty()).then(|| self.error.clone()));
        if let Some(reason) = reason {
            lb::left(
                &painter,
                foot.left(),
                foot.bottom() + b.px(1.0),
                lb::text(
                    &painter,
                    b,
                    &reason,
                    Face::B4,
                    10.0,
                    0.0,
                    Some(inner.width()),
                ),
                tone::RED_INK,
            );
        }
        if lb::button(
            ui,
            b,
            cancel_rect,
            id.with("cancel"),
            "CANCEL",
            Look::Outline,
            true,
        )
        .clicked()
        {
            asked = Asked::Cancel;
        }
        if lb::button(
            ui,
            b,
            use_rect,
            id.with("use"),
            &use_label,
            Look::Primary,
            usable,
        )
        .clicked()
            || (usable && (enter || double))
        {
            asked = Asked::Use;
        }
        asked
    }
    /// A design's name as its row gives it.
    fn row_name(&self, d: &Design) -> String {
        self.rows
            .iter()
            .find(|r| r.design.same(d))
            .map_or_else(String::new, |r| {
                if r.variant.is_empty() {
                    r.title.clone()
                } else {
                    format!("{} {}", r.title, r.variant)
                }
            })
    }
}

/// **A result row** (the component sheet's "result row"): two lines, a bar
/// at its left (green for a saved design, blue for an add-on's), and a tag at
/// its right (CURRENT, SAVED, ADD-ON, or why it cannot be used).
fn result_row(
    ui: &mut Ui,
    b: B,
    id: egui::Id,
    row: &ResultRow,
    on: bool,
    current: bool,
    height: f32,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let response = ui::follow_focus(ui.interact(rect, id, egui::Sense::click()));
    let d = &row.design;
    let label = format!("{} {}", row.title, row.variant);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, label.trim())
    });
    let hot = on || response.hovered() || response.has_focus();
    let painter = ui.painter().clone();
    let origin = d.origin();
    let dim = origin == Origin::Unavailable;
    painter.rect_filled(
        rect,
        0.0,
        if on {
            tone::amber(0.14)
        } else {
            tone::white(if hot { 0.06 } else { 0.03 })
        },
    );
    lb::outline(
        &painter,
        rect,
        1.0,
        if on {
            colour(palette::AMBER)
        } else {
            tone::white(if hot { 0.2 } else { 0.08 })
        },
    );
    let special = origin == Origin::Special;
    let mut x = rect.left() + b.px(11.0);
    if !special {
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(b.px(3.0), rect.height()))
                .shrink2(egui::vec2(0.0, 1.0)),
            0.0,
            match origin {
                Origin::Saved | Origin::Edited => tone::GREEN,
                Origin::AddOn => tone::BLUE,
                _ => tone::white(0.14),
            },
        );
    }
    // The tag, at the right.
    let tag = if dim {
        Some(("UNAVAILABLE", Tag::Red))
    } else if current {
        Some(("CURRENT", Tag::Amber))
    } else {
        match origin {
            Origin::Saved => Some(("SAVED", Tag::Line)),
            Origin::Edited => Some(("EDITED", Tag::Green)),
            Origin::AddOn => Some(("ADD-ON", Tag::Line)),
            _ => None,
        }
    };
    let mut right = rect.right() - b.px(8.0);
    if let Some((words, kind)) = tag {
        let w = lb::tag_width(&painter, b, words, kind, 9.5, 6.0);
        let h = b.px(9.5 + 6.0);
        lb::tag(
            &painter,
            b,
            egui::pos2(right - w, rect.center().y - h * 0.5),
            words,
            kind,
            9.5,
            (3.0, 6.0),
        );
        right -= w + b.px(8.0);
    }
    let width = right - x;
    let (title_size, top, bottom) = if b.touch {
        (
            15.0,
            rect.center().y - b.px(8.0),
            rect.center().y + b.px(10.0),
        )
    } else {
        (
            13.0,
            rect.center().y - b.px(7.0),
            rect.center().y + b.px(8.0),
        )
    };
    let title_ink = if dim {
        colour(palette::TEXT_DISABLED)
    } else if on {
        colour(palette::AMBER_BRIGHT)
    } else {
        colour(palette::TEXT_TITLE)
    };
    let tracking = if special { 0.08 } else { 0.04 };
    let end = lb::left(
        &painter,
        x,
        top,
        lb::text(
            &painter,
            b,
            &row.title,
            Face::C7,
            title_size,
            tracking,
            Some(width),
        ),
        title_ink,
    );
    if !row.variant.is_empty() && end + b.px(6.0) < right {
        x = end + b.px(6.0);
        lb::left(
            &painter,
            x,
            top + b.px(1.0),
            lb::text(
                &painter,
                b,
                &row.variant,
                Face::C6,
                10.0,
                0.08,
                Some(right - x),
            ),
            colour(palette::TEXT_BODY),
        );
    }
    lb::left(
        &painter,
        rect.left() + b.px(11.0),
        bottom,
        lb::text(&painter, b, &row.sub, Face::M4, 9.5, 0.0, Some(width)),
        if dim {
            tone::RED_INK
        } else {
            colour(palette::TEXT_MUTED)
        },
    );
    if b.touch && response.has_focus() {
        ui::touch::kit::ring(&painter, rect, ui::touch::kit::Ring::Inside);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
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
    /// The notice across the page's top after APPLY, until the next action.
    notice: String,
}
thread_local! {static BAY:RefCell<Bay>=RefCell::new(Bay::default());}
pub(super) fn reset_ia() {
    BAY.with_borrow_mut(|b| {
        b.slots[..6].fill(None);
        b.screen = ViewMode::Roster;
        b.pending = None;
        b.notice.clear();
    });
}
pub(super) fn busy() -> bool {
    BAY.with_borrow(|b| !matches!(b.screen, ViewMode::Roster))
}
pub(crate) fn back() -> bool {
    BAY.with_borrow_mut(|b| {
        match &mut b.screen {
            ViewMode::Roster => return false,
            ViewMode::Lab(lab) if lab.dialog != Dialog::None => {
                lab.dialog = Dialog::None;
                lab.message.clear();
                lab.import_error.clear();
            }
            // CANCEL, answered by the lab's frame: it asks first when
            // there are edits.
            ViewMode::Lab(lab) => lab.leave = true,
            _ => b.screen = ViewMode::Roster,
        }
        true
    })
}
/// **Whether the working copy's CANCEL is asking** (its DISCARD question
/// over the lab), which the pad's View answers as B does (ADR 0302).
pub(crate) fn asking_discard() -> bool {
    BAY.with_borrow(|b| matches!(&b.screen, ViewMode::Lab(lab) if lab.dialog == Dialog::Discard))
}
pub(crate) fn forget(slot: usize) {
    BAY.with_borrow_mut(|b| {
        b.slots[slot] = None;
        b.notice.clear();
    });
}
/// **A slot set to a saved design** by the page's previous and next, as
/// the selector's USE FOR leaves one ([`take`]): LAUNCH flies its copy and
/// the preview shows it.
pub(super) fn put(slot: usize, design: Design) {
    BAY.with_borrow_mut(|b| {
        b.slots[slot] = Some(design);
        b.notice.clear();
    });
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
/// The design a slot holds: its working copy if one was applied, else the
/// stock configuration `code` names (or RANDOM, EMPTY).
pub(super) fn design(slot: usize, code: &str) -> Design {
    BAY.with_borrow(|b| b.current(slot, code))
}
/// Which of the bay's screens is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Screen {
    Roster,
    Selector,
    Lab,
    Mission,
}
pub(super) fn screen() -> Screen {
    BAY.with_borrow(|b| match b.screen {
        ViewMode::Roster => Screen::Roster,
        ViewMode::Picker(_) => Screen::Selector,
        ViewMode::Lab(_) => Screen::Lab,
        ViewMode::Mission => Screen::Mission,
    })
}
/// The slot the selector or the working copy is open for.
pub(super) fn open_slot() -> usize {
    BAY.with_borrow(|b| b.slot)
}
/// The notice across the page's top (after APPLY), if one stands.
pub(super) fn notice() -> Option<String> {
    BAY.with_borrow(|b| (!b.notice.is_empty()).then(|| b.notice.clone()))
}
pub(super) fn clear_notice() {
    BAY.with_borrow_mut(|b| b.notice.clear());
}
pub(super) fn open(
    slot: usize,
    code: &str,
    codes: impl Iterator<Item = String>,
    archive: &Archive,
) {
    open_on(slot, code, codes, &[], archive);
}
/// [`open`], where a saved design may also be built on one of `bases`, the
/// configurations the page holds and does not list (Instant Action's
/// training, `fastd` and `50std`).
pub(super) fn open_on(
    slot: usize,
    code: &str,
    codes: impl Iterator<Item = String>,
    bases: &[String],
    archive: &Archive,
) {
    BAY.with_borrow_mut(|b| {
        let current = b.current(slot, code);
        b.slot = slot;
        b.notice.clear();
        let mut picker = Picker {
            reveal: true,
            ..Default::default()
        };
        // The slot's current Mech first, then what the slot may hold that
        // is no Mech, a working copy not yet saved, the saved designs, and
        // the roster in the order the page gives it (by tonnage, Inner
        // Sphere then Clan).
        let mut choices = Vec::new();
        if slot == NETWORK {
            choices.push(Design::stock(""));
        }
        if (3..6).contains(&slot) {
            choices.push(Design::stock(SPECIAL_RANDOM));
        }
        if matches!(slot, 1 | 2 | 4 | 5) {
            choices.push(Design::stock(SPECIAL_EMPTY));
        }
        let mut stock: Vec<_> = codes
            .filter(|s| !s.is_empty())
            .map(|s| Design::stock(&s))
            .collect();
        if current.draft.is_some() && !current.saved {
            choices.push(current.clone());
        }
        match saved(archive) {
            Ok(files) => {
                for (_, mut d) in files {
                    if !stock.iter().any(|s| s.code == d.code)
                        && !bases.contains(&d.code)
                        && d.error.is_none()
                    {
                        d.error = Some("Its base variant is not in this roster.".into());
                    }
                    choices.push(d);
                }
            }
            Err(why) => picker.error = why,
        }
        choices.append(&mut stock);
        if let Some(at) = choices.iter().position(|d| d.same(&current)) {
            let own = choices.remove(at);
            let after = choices
                .iter()
                .take_while(|d| d.row().is_none() && d.error.is_none())
                .count();
            choices.insert(if own.row().is_none() { at } else { after }, own);
        }
        picker.focus = choices.iter().position(|d| d.same(&current)).unwrap_or(0);
        picker.rows = choices
            .into_iter()
            .map(|d| ResultRow::new(d, archive))
            .collect();
        b.screen = ViewMode::Picker(picker);
    });
}
/// **The open selector for a server that bars Clan Mechs and technology**
/// (ADR 0296): every Mech the server would refuse, a Clan chassis or one
/// that mounts a Clan weapon or ammunition (a saved design by its own
/// parts), is shown unavailable with the server's own sentence, and cannot
/// be chosen; nothing is hidden, so a player sees why.
pub(super) fn bar_clan(archive: &Archive) {
    BAY.with_borrow_mut(|b| {
        let ViewMode::Picker(picker) = &mut b.screen else {
            return;
        };
        for row in &mut picker.rows {
            let d = &row.design;
            if d.error.is_some() || d.row().is_none() {
                continue;
            }
            let why = match &d.draft {
                Some(draft) => loadout::clan_refusal(&draft.mech()),
                None => loadout::stock_clan_refusal(archive, &d.code),
            };
            if let Some(why) = why {
                let mut barred = d.clone();
                barred.error = Some(why);
                *row = ResultRow::new(barred, archive);
            }
        }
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
    BAY.with_borrow_mut(|b| {
        b.screen = ViewMode::Mission;
        b.notice.clear();
    });
}

/// What the Mech block shows this pass: the slot's design, or the design
/// highlighted in the selector, with how it stands against the slot's.
pub(super) struct Shown {
    pub design: Design,
    /// Highlighted in the selector and not the slot's own: not chosen yet.
    pub previewing: bool,
    pub compare: Option<String>,
}
pub(super) fn shown(slot: usize, code: &str, archive: &Archive) -> Shown {
    BAY.with_borrow(|b| {
        let current = b.current(slot, code);
        if let ViewMode::Picker(picker) = &b.screen
            && b.slot == slot
            && let Some(highlit) = picker.selected()
            && !highlit.same(&current)
        {
            return Shown {
                compare: highlit.against(&current, archive),
                design: highlit.clone(),
                previewing: true,
            };
        }
        Shown {
            design: current,
            previewing: false,
            compare: None,
        }
    })
}

/// A stock configuration as the Mech block shows it: the seat a server
/// gave.
pub(super) fn stock_shown(code: &str) -> Shown {
    Shown {
        design: Design::stock(code),
        previewing: false,
        compare: None,
    }
}
/// A stock configuration by name: "Atlas AS7-D".
pub(super) fn stock_label(code: &str, archive: &Archive) -> String {
    Design::stock(code).base_label(archive)
}
/// A stock configuration's code and tonnage: "ATL00STD, 100 t".
pub(super) fn stock_facts(code: &str, _archive: &Archive) -> String {
    let d = Design::stock(code);
    if d.row().is_none() {
        return String::new();
    }
    format!("{} \u{00b7} {} t", d.code.to_uppercase(), d.tons())
}

/// Move the selector's highlight a row, as the page's own previous and next
/// buttons do while it is open.
pub(super) fn step_highlight(step: isize) {
    BAY.with_borrow_mut(|b| {
        if let ViewMode::Picker(picker) = &mut b.screen {
            picker.step(step);
        }
    });
}

/// **The selector, drawn in `rect`** for the slot it was opened on. A choice
/// is left for [`take`]; CANCEL and a choice both close it.
pub(super) fn selector(ui: &mut Ui, b: B, rect: egui::Rect, code: &str) {
    BAY.with_borrow_mut(|bay| {
        let slot = bay.slot;
        let current = bay.current(slot, code);
        let ViewMode::Picker(picker) = &mut bay.screen else {
            return;
        };
        match picker.draw(ui, b, rect, slot, &current) {
            Asked::Nothing => return,
            Asked::Cancel => {}
            Asked::Use => {
                if let Some(choice) = picker.selected().filter(|d| d.error.is_none()).cloned() {
                    bay.pending = Some((slot, choice));
                }
            }
        }
        bay.screen = ViewMode::Roster;
        bay.status.clear();
        ui.ctx().request_repaint();
    });
}

/// **The Mech block** both pages share (the boards' left column): the chips,
/// the name at 30, the line saying what it is, the compare line while another
/// Mech is highlighted, and the live preview, with the weapons as an overlay
/// on its left edge (`loadout`, the desktop's Instant Action page) or as one
/// summary line (touch).
///
/// **The Mech stands free and large** (the owner, 2026-12-17: "I don't want
/// to have a frame or background behind the 3D preview of the mech, and the
/// preview itself can be made larger, partly behind the CHANGE MECH row of
/// buttons and the [name, code and weapons] rows"): no panel and no border,
/// from the name's row down into the buttons' row (`under`, that row's
/// height below `rect`), and drawn first, so the words here and the
/// caller's buttons lie over it.
#[allow(clippy::too_many_arguments)]
pub(super) fn mech_block(
    ui: &mut Ui,
    b: B,
    rect: egui::Rect,
    archive: &Archive,
    shown: &Shown,
    chips: &[(&str, Tag)],
    loadout: bool,
    compare_width: f32,
    under: f32,
) {
    let painter = ui.painter().clone();
    let d = &shown.design;
    // The rows' places first: the preview is drawn before their words.
    let chip_h = b.px(16.0);
    let name_size = if b.touch { 24.0 } else { 30.0 };
    let name = d.label(archive).to_uppercase();
    let name_top = rect.top() + chip_h + b.px(6.0);
    let sub_top = name_top + b.px(name_size) + b.px(6.0);
    let sub = lb::paragraph(
        &painter,
        b,
        &d.sub(archive),
        Face::M4,
        11.0,
        1.3,
        rect.width(),
        2,
    );
    let line_top = sub_top + sub.size().y + b.px(6.0);
    let fitted = d.loadout(archive);
    let compare = shown.compare.as_ref().map(|line| {
        lb::paragraph(
            &painter,
            b,
            line,
            Face::M5,
            11.0,
            1.35,
            compare_width.min(rect.width()),
            2,
        )
    });
    // Touch has no overlay: the one summary line.
    let summary = fitted
        .as_ref()
        .filter(|_| compare.is_none() && b.touch)
        .map(Loadout::summary);
    let mut y = line_top;
    if let Some(galley) = &compare {
        y += galley.size().y + b.px(6.0);
    } else if summary.is_some() {
        y += b.px(12.0) + b.px(6.0);
    }
    // The room between the words and the buttons, which the weapons and a
    // slot with no Mech keep to.
    let area = egui::Rect::from_min_max(egui::pos2(rect.left(), y), rect.max);
    let room = area.height() >= b.px(40.0);
    let mut drawn = false;
    if room && let Some(chassis) = d.row() {
        let entry = mercs_shell::shell::HangarRow {
            list: mercs_shell::shell::BayList::ForSale,
            index: 0,
            mech: mercs_shell::shell::MechLine {
                identity: None,
                designation: d.code.clone(),
                display_name: name.clone(),
                model: name.clone(),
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
        // The preview's own camera leaves room all round the Mech for its
        // turn (it stands about 0.7 of a square's side), and only the
        // Mech's own pixels are drawn, so it is given a square that much
        // larger than the reach it is to fill, centred on it.
        let reach = egui::Rect::from_min_max(
            egui::pos2(rect.left(), name_top),
            egui::pos2(rect.right(), rect.bottom() + under * 0.75),
        );
        let side = (reach.height() * 1.42).min(rect.width() * 1.25);
        let lane = egui::Rect::from_center_size(reach.center(), egui::Vec2::splat(side));
        // **In the design's livery** (ADR 0287), where it wears one: the
        // company's scheme and the first place for what it leaves unset.
        let dressed = d
            .draft
            .as_ref()
            .map(Draft::livery)
            .filter(|livery| !livery.is_default())
            .map(|livery| {
                (
                    livery
                        .scheme
                        .clone()
                        .unwrap_or_else(|| mercs_campaign::livery::COMPANY_SCHEME.to_owned()),
                    livery.number.unwrap_or(1),
                    livery.visor.clone(),
                )
            });
        drawn = super::bay_detail::turn_lane_dressed(
            ui,
            Some(archive),
            Some(&entry),
            lane,
            dressed.as_ref(),
            true,
        );
    }
    // The chips.
    let mut x = rect.left();
    for (words, kind) in chips {
        let r = lb::tag(
            &painter,
            b,
            egui::pos2(x, rect.top()),
            words,
            *kind,
            10.0,
            (3.0, 7.0),
        );
        x = r.right() + b.px(8.0);
    }
    // The name, and each line under it, over the Mech where it reaches.
    let title = lb::text(
        &painter,
        b,
        &name,
        Face::C7,
        name_size,
        0.03,
        Some(rect.width()),
    );
    let title_at = egui::pos2(
        rect.left(),
        name_top + (b.px(name_size) - title.size().y) * 0.5,
    );
    lb::over(&painter, b, title_at, title, colour(palette::TEXT_TITLE));
    // What it is.
    lb::over(
        &painter,
        b,
        egui::pos2(rect.left(), sub_top),
        sub,
        colour(palette::TEXT_BODY),
    );
    if let Some(galley) = compare {
        lb::over(
            &painter,
            b,
            egui::pos2(rect.left(), line_top),
            galley,
            colour(palette::AMBER_BRIGHT),
        );
    } else if let Some(summary) = &summary {
        let galley = lb::text(
            &painter,
            b,
            summary,
            Face::M4,
            10.0,
            0.0,
            Some(rect.width()),
        );
        let at = egui::pos2(rect.left(), line_top + b.px(6.0) - galley.size().y * 0.5);
        lb::over(&painter, b, at, galley, colour(palette::TEXT_BODY));
    }
    if !room {
        return;
    }
    if !drawn {
        // A slot with no Mech to show (RANDOM, the server's choice): the
        // board's dashed place for one.
        let frame = if d.row().is_some() {
            let width = (area.height() * 0.845).min(area.width());
            egui::Rect::from_center_size(area.center(), egui::vec2(width, area.height()))
        } else {
            area
        };
        painter.rect_filled(frame, 0.0, tone::black(0.3));
        lb::dashed(&painter, b, frame, tone::white(0.18));
        lb::centred(
            &painter,
            frame.center() - egui::vec2(0.0, b.px(8.0)),
            lb::text(&painter, b, "LIVE 3D PREVIEW", Face::C6, 11.0, 0.14, None),
            colour(palette::TEXT_MUTED),
        );
        lb::centred(
            &painter,
            frame.center() + egui::vec2(0.0, b.px(8.0)),
            lb::text(
                &painter,
                b,
                &name,
                Face::M4,
                10.0,
                0.0,
                Some(frame.width() - b.px(16.0)),
            ),
            colour(palette::TEXT_DISABLED),
        );
    }
    let Some(fitted) = fitted.filter(|_| loadout && !b.touch) else {
        return;
    };
    // The weapons, over the preview's left edge and fading to clear.
    let over = egui::Rect::from_min_size(area.min, egui::vec2(b.px(168.0), area.height()));
    let fade = |a: f32| egui::Color32::from_rgba_unmultiplied(6, 6, 8, (a * 255.0) as u8);
    let mid = over.left() + over.width() * 0.55;
    for (from, to, left, right) in [
        (over.left(), mid, 0.72, 0.45),
        (mid, over.right(), 0.45, 0.0),
    ] {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(egui::pos2(from, over.top()), fade(left));
        mesh.colored_vertex(egui::pos2(to, over.top()), fade(right));
        mesh.colored_vertex(egui::pos2(to, over.bottom()), fade(right));
        mesh.colored_vertex(egui::pos2(from, over.bottom()), fade(left));
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
    }
    let p = painter.with_clip_rect(over.intersect(ui.clip_rect()));
    let mut y = over.top() + b.px(8.0);
    let heading = lb::heading(&p, b, egui::pos2(over.left(), y), "WEAPONS");
    lb::left(
        &p,
        heading.right() + b.px(6.0),
        heading.center().y,
        lb::text(
            &p,
            b,
            &format!("\u{00b7} {} fitted", fitted.fitted),
            Face::M4,
            9.0,
            0.0,
            None,
        ),
        colour(palette::TEXT_MUTED),
    );
    y += b.px(10.0) + b.px(5.0);
    let line = lb::paragraph(
        &p,
        b,
        &fitted.groups_line(),
        Face::M4,
        9.5,
        1.35,
        b.px(140.0),
        4,
    );
    let line_top = over.bottom() - b.px(8.0) - line.size().y;
    // Rows of 18, closed up when a long loadout would meet the sentence.
    let room = (line_top - b.px(6.0) - y).max(b.px(12.0));
    let step = (room / fitted.rows.len().max(1) as f32).min(b.px(23.0));
    let small = step < b.px(17.0);
    for row in &fitted.rows {
        let cy = y + step * 0.5;
        let square = egui::Rect::from_center_size(
            egui::pos2(over.left() + b.px(7.0), cy),
            egui::Vec2::splat(b.px(if small { 11.0 } else { 14.0 })),
        );
        let ink = if row.group_fire {
            p.rect_filled(square, 0.0, colour(palette::AMBER));
            colour(palette::ON_AMBER)
        } else {
            colour(palette::AMBER_BRIGHT)
        };
        if let Some(group) = row.group {
            lb::outline(&p, square, b.px(1.5).max(1.0), colour(palette::AMBER));
            lb::centred(
                &p,
                square.center(),
                lb::text(
                    &p,
                    b,
                    &(group + 1).to_string(),
                    Face::C7,
                    if small { 8.0 } else { 9.0 },
                    0.0,
                    None,
                ),
                ink,
            );
        } else {
            // **A weapon in no group** (item 29): a dashed square, no
            // numeral, as the board draws it.
            let corners = [
                square.left_top(),
                square.right_top(),
                square.right_bottom(),
                square.left_bottom(),
                square.left_top(),
            ];
            p.extend(egui::Shape::dashed_line(
                &corners,
                egui::Stroke::new(b.px(1.5).max(1.0), colour(palette::AMBER)),
                b.px(3.0),
                b.px(2.0),
            ));
        }
        let count = if row.count > 1 {
            format!("\u{00d7}{}", row.count)
        } else {
            String::new()
        };
        let count_galley = lb::text(&p, b, &count, Face::M4, 9.5, 0.0, None);
        let name_x = over.left() + b.px(20.0);
        let name_width = over.right() - b.px(28.0) - name_x - count_galley.size().x - b.px(6.0);
        let end = lb::left(
            &p,
            name_x,
            cy,
            lb::text(
                &p,
                b,
                &row.name,
                Face::C6,
                if small { 10.5 } else { 11.5 },
                0.03,
                Some(name_width),
            ),
            colour(palette::TEXT),
        );
        lb::left(
            &p,
            end + b.px(6.0),
            cy,
            count_galley,
            colour(palette::TEXT_MUTED),
        );
        y += step;
    }
    p.galley(
        egui::pos2(over.left(), line_top),
        line,
        colour(palette::TEXT_MUTED),
    );
}

include!("design_lab.rs");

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

/// **The multiplayer slot's design as a join carries it** (protocol 30,
/// `ClientHello::design`): its working copy's design file under its name (a
/// copy not yet saved under its base's code); `None` with no copy applied,
/// a stock Mech; the lab's words where the copy cannot be written (over its
/// tonnage, a refit unfinished).
pub(super) fn network_design() -> Option<Result<Vec<u8>, String>> {
    BAY.with_borrow(|b| {
        let design = b.slots[NETWORK].as_ref()?;
        let draft = design.draft.as_ref()?;
        let title = if design.title.trim().is_empty() {
            format!("Edited {}", design.code.to_uppercase())
        } else {
            design.title.clone()
        };
        Some(draft.to_bytes(&title))
    })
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
    let unlisted: Vec<String> = page
        .roster
        .iter()
        .flat_map(|c| c.unlisted.iter().cloned())
        .collect();
    let picker = |edit: &dyn Fn(&mut Picker)| {
        open_on(
            slot,
            code,
            page.roster.iter().flat_map(|c| c.variants.iter().cloned()),
            &unlisted,
            source,
        );
        BAY.with_borrow_mut(|b| {
            if let ViewMode::Picker(p) = &mut b.screen {
                edit(p);
            }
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
        // Touch: the same, with FILTERS popped out.
        "picker-filters-open" => picker(&|p| {
            p.class = 3;
            p.tech = 2;
            p.filters_open = true;
        }),
        "picker-compare" => picker(&|p| {
            p.query = "atlas".into();
        }),
        "picker-none" => picker(&|p| p.query = "zeuss".into()),
        // The working copy: the campaign's Mechlab, swapped in by the
        // caller ([`swap_lab`]) and put in its state by [`review_lab`].
        "lab" | "lab-refused" | "lab-discard" | "lab-save" | "lab-replace" | "lab-import"
        | "lab-paint" => {
            edit(slot, code, source);
        }
        // The roster after APPLY: this slot flies an edited, unsaved copy;
        // painted (ADR 0287), in two camouflages and two coatings.
        "applied" | "applied-paint-a" | "applied-paint-b" => BAY.with_borrow_mut(|b| {
            if let Ok(mut draft) = Draft::new(source, code) {
                draft.modes[1] = true;
                let paint = |scheme: &str, number, visor: &str| mercs_campaign::livery::Livery {
                    scheme: Some(scheme.into()),
                    number: Some(number),
                    visor: Some(visor.into()),
                };
                let _ = match state {
                    "applied-paint-a" => draft.set_livery(paint("tiger desert", 42, "gold")),
                    "applied-paint-b" => draft.set_livery(paint("night", 7, "cobalt")),
                    _ => Ok(()),
                };
                let d = Design {
                    code: code.to_ascii_lowercase(),
                    draft: Some(draft),
                    ..Default::default()
                };
                b.notice = applied_notice(slot, &d, source);
                b.slots[slot] = Some(d);
            }
        }),
        _ => return false,
    }
    true
}
/// **A working copy's lab put in a still's state**, once [`swap_lab`] has
/// swapped it in: an edit the lab refuses, or an edit and a dialog.
pub(crate) fn review_lab(shell: &mut Shell, source: &Archive, state: &str) {
    if shell.design_lab_state().is_none() {
        return;
    }
    // PAINT chosen (ADR 0287): the desktop's block and the touch PAINT step.
    if state == "lab-paint" {
        shell.set_design_livery(mercs_campaign::livery::Livery {
            scheme: Some("tiger desert".into()),
            number: Some(42),
            visor: Some("gold".into()),
        });
        return;
    }
    if state == "lab-refused" {
        for _ in 0..4 {
            let movement = shell.lab_bench().map_or(0, |m| m.config.movement) + 1;
            let _ = shell.lab_movement(movement);
        }
        return;
    }
    if state != "lab" && state != "lab-import" {
        let _ = shell.lab_group_fire(1, true);
    }
    BAY.with_borrow_mut(|b| {
        let ViewMode::Lab(lab) = &mut b.screen else {
            return;
        };
        match state {
            "lab-discard" => lab.dialog = Dialog::Discard,
            "lab-save" => {
                lab.title = "Ridge Runner II".into();
                lab.dialog = Dialog::Save;
            }
            "lab-replace" => {
                lab.title = "Brawler".into();
                lab.dialog = Dialog::Replace(PathBuf::from("brawler.omd"));
            }
            "lab-import" => {
                lab.import = "night-raider.omd".into();
                lab.dialog = Dialog::Import;
                if let Err(why) = read_design(source, std::path::Path::new("night-raider.omd")) {
                    lab.import_error = why;
                }
            }
            _ => {}
        }
    });
}
/// The harness's still taken: the player's shell back in its place if a
/// working copy's lab stood there, and the roster again.
pub(crate) fn review_leave(shell: &mut Shell) {
    BAY.with_borrow_mut(|b| {
        if let ViewMode::Lab(lab) = &mut b.screen
            && let Some(mut own) = lab.parked.take()
        {
            std::mem::swap(shell, &mut own);
        }
    });
    review_close();
}
/// Back to the roster for the harness's next still: no question asked, and
/// nothing applied.
pub(crate) fn review_close() {
    BAY.with_borrow_mut(|b| {
        b.screen = ViewMode::Roster;
        b.pending = None;
        b.status.clear();
        b.notice.clear();
    });
}
/// The multiplayer page's preferred seat as an edited local copy of `code`
/// (or stock again, with `None`), for the net-shell harness's still.
/// **The network slot holds `code` in a design's paint** (ADR 0287), for a
/// sheet's stills: [`review_network`]'s custom copy, painted as the
/// roster's `applied-paint-a` is.
pub(crate) fn review_network_painted(source: &Archive, code: &str) {
    review_network(source, Some(code));
    BAY.with_borrow_mut(|b| {
        if let Some(draft) = b.slots[NETWORK].as_mut().and_then(|d| d.draft.as_mut()) {
            let _ = draft.set_livery(mercs_campaign::livery::Livery {
                scheme: Some("tiger desert".into()),
                number: Some(42),
                visor: Some("gold".into()),
            });
        }
    });
}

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
            title: "Blue Bay".into(),
            variant: String::new(),
            sub: String::new(),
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
    fn names_keep_a_designation_and_soften_capitals() {
        assert_eq!(name_case("MAD CAT"), "Mad Cat");
        assert_eq!(name_case("PRIME"), "Prime");
        assert_eq!(name_case("AS7-D"), "AS7-D");
        assert_eq!(name_case("A"), "A");
        assert_eq!(name_case("MAN O' WAR"), "Man O' War");
    }

    /// **The working copy is the campaign's Mechlab, and commits nothing
    /// until APPLY.** EDIT A COPY swaps the lab's shell in; CANCEL with an
    /// edit asks first and leaves the player's shell untouched and parked;
    /// APPLY gives the shell back with the copy in the one slot, and the
    /// launch carries the copy's fire modes.
    /// **On a server that bars Clan technology the selector shows the
    /// Clan's Mechs unavailable, not hidden** (ADR 0296): the Timber Wolf
    /// and the one stock Inner Sphere Mech with a Clan part (URB50STD's Clan
    /// ER small laser) stay in the list, each with the server's sentence
    /// and no way to choose it; the Inner Sphere Mechs are as before. On
    /// any other server nothing is marked.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn a_server_barring_clan_technology_shows_the_clans_mechs_unavailable() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let codes = ["cat00std", "tbr00std", "urb50std", "jen00std"];
        let marks = || {
            BAY.with_borrow(|b| {
                let ViewMode::Picker(picker) = &b.screen else {
                    panic!("the selector is open");
                };
                codes
                    .iter()
                    .map(|code| {
                        let row = picker
                            .rows
                            .iter()
                            .find(|r| r.design.code == *code && r.design.draft.is_none())
                            .unwrap_or_else(|| panic!("{code} is listed"));
                        assert_eq!(
                            row.design.error.is_some(),
                            row.design.origin() == Origin::Unavailable
                        );
                        row.design.error.clone()
                    })
                    .collect::<Vec<_>>()
            })
        };
        open(
            NETWORK,
            "cat00std",
            codes.iter().map(|c| (*c).to_owned()),
            &archive,
        );
        assert_eq!(marks(), [None, None, None, None], "allowed: nothing marked");
        bar_clan(&archive);
        let barred = marks();
        println!("barred: {barred:?}");
        assert_eq!(
            barred,
            [
                None,
                Some("This server bars Clan Mechs and technology, and TBR00STD is a Clan Mech.".to_owned()),
                Some(
                    "This server bars Clan Mechs and technology, and URB50STD mounts Clan ER small laser."
                        .to_owned()
                ),
                None,
            ]
        );
        BAY.with_borrow_mut(|b| b.screen = ViewMode::Roster);
    }

    /// **The multiplayer page's selector lists Mechs alone** (ADR 0298):
    /// the page's roster opened in the selector, as `net_page` opens it,
    /// has the server's choice and 48 stock Mechs, and no row reads "This
    /// design cannot be read."; the server window's chips are the same 48.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn the_multiplayer_selector_and_the_server_window_list_mechs_alone() {
        let prj = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&prj).unwrap();
        let offered = crate::net_shell::offered(&bytes);
        let archive = Archive::open(bytes).unwrap();
        open(
            NETWORK,
            "",
            offered.iter().map(|m| m.configuration.clone()),
            &archive,
        );
        let (stock, unreadable) = BAY.with_borrow(|b| {
            let ViewMode::Picker(picker) = &b.screen else {
                panic!("the selector is open");
            };
            let stock: Vec<String> = picker
                .rows
                .iter()
                .filter(|r| !r.design.code.is_empty() && r.design.draft.is_none())
                .map(|r| r.design.code.clone())
                .collect();
            let unreadable: Vec<String> = picker
                .rows
                .iter()
                .filter(|r| r.design.sub(&archive) == "This design cannot be read.")
                .map(|r| r.design.code.clone())
                .collect();
            (stock, unreadable)
        });
        BAY.with_borrow_mut(|b| b.screen = ViewMode::Roster);
        println!(
            "selector: {} rows offered, {} stock in the selector; unreadable {unreadable:?}",
            offered.len(),
            stock.len()
        );
        assert_eq!(offered.len(), 1 + 48, "the server's choice and 48 Mechs");
        assert_eq!(stock.len(), 48, "{stock:?}");
        assert_eq!(unreadable, Vec::<String>::new());
        let chips = crate::server_window::Catalogue::read(&prj).mechs;
        println!("server window: {} chips", chips.len());
        assert_eq!(
            chips.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
            offered[1..]
                .iter()
                .map(|m| m.configuration.clone())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn picker_draft_cancel_and_isolated_apply() {
        use mercs_shell::shell::DesignAsk;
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
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let frame = |shell: &mut Shell| {
            let _ = context.run(egui::RawInput::default(), |context| {
                lab_frame(context, shell, &archive);
            });
        };
        edit(0, code, &archive);
        assert!(busy());
        assert!(
            swap_lab(&mut shell, &archive),
            "the lab's shell is swapped in"
        );
        assert!(shell.design_lab_state().is_some() && shell.instant_action.is_none());
        assert_eq!(
            shell.lab_edits().len(),
            0,
            "a stock copy starts with no edits"
        );
        // An edit, then CANCEL: asked first, nothing left yet.
        let _ = shell.lab_group_fire(1, true);
        assert_eq!(shell.lab_edits().len(), 1);
        assert!(back(), "BACK is the lab's CANCEL");
        frame(&mut shell);
        BAY.with_borrow(|b| {
            let ViewMode::Lab(lab) = &b.screen else {
                panic!("the lab is still open")
            };
            assert!(lab.dialog == Dialog::Discard && lab.want == Want::Running);
        });
        assert!(
            !swap_lab(&mut shell, &archive),
            "and the lab stays in place"
        );
        // KEEP EDITING (BACK closes the question), then APPLY.
        assert!(back() && busy());
        frame(&mut shell);
        let _ = shell.accept_mechlab();
        frame(&mut shell);
        assert!(
            swap_lab(&mut shell, &archive),
            "the player's shell comes back"
        );
        assert!(!busy() && shell.design_lab_state().is_none());
        assert_eq!(shell.instant_action.as_ref(), Some(&original));
        assert_eq!(take(0).as_deref(), Some(code));
        assert_eq!(design(0, code).origin(), Origin::Edited);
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
        // DISCARD AND RETURN leaves the slot as it was.
        forget(0);
        edit(0, code, &archive);
        assert!(swap_lab(&mut shell, &archive));
        let _ = shell.lab_group_fire(2, true);
        shell.ask_design_lab(DesignAsk::Cancel);
        frame(&mut shell);
        BAY.with_borrow_mut(|b| {
            let ViewMode::Lab(lab) = &mut b.screen else {
                panic!("the lab is still open")
            };
            assert!(lab.dialog == Dialog::Discard);
            lab.dialog = Dialog::None;
            lab.want = Want::Close;
        });
        assert!(swap_lab(&mut shell, &archive));
        assert!(take(0).is_none(), "nothing was applied");
        assert_eq!(design(0, code).origin(), Origin::Stock);
        // (The launch above left its briefing on the page: the choices are
        // what must be as they were.)
        let after = shell.instant_action.as_ref().unwrap();
        assert_eq!(after.setup(), original.setup());
        assert_eq!(after.selected, original.selected);
        reset_ia();
    }

    /// **The selector opens on the slot's Mech**: first in the list, marked
    /// current, highlighted, and neither "not chosen yet" nor compared with
    /// itself (item 31, C6). Another row highlighted is compared with it.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn the_selector_opens_on_the_current_mech_and_compares_only_others() {
        let path = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let archive = Archive::open(std::fs::read(&path).unwrap())
            .unwrap()
            .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join("bay-test-open"),
        ));
        shell.open_instant_action_setup(&archive, 32202);
        let page = shell.instant_action.clone().unwrap();
        let code = page.configuration(page.player[0]).unwrap();
        assert!(review(&page, &archive, "picker-open"));
        BAY.with_borrow(|b| {
            let ViewMode::Picker(p) = &b.screen else {
                panic!("no selector")
            };
            assert_eq!(p.focus, 0, "the highlight is on the first row");
            assert_eq!(p.rows[0].design.code, code, "which is the slot's Mech");
        });
        let at_rest = shown(0, code, &archive);
        assert!(!at_rest.previewing && at_rest.compare.is_none());
        step_highlight(1);
        let other = shown(0, code, &archive);
        assert!(other.previewing);
        let line = other.compare.expect("compared with the slot's Mech");
        assert!(line.starts_with("Against Timber Wolf Prime: "), "{line}");
        // RANDOM and EMPTY lead an enemy point's list, and are no Mech.
        let mut enemy = page.clone();
        enemy.select(4);
        assert!(review(&enemy, &archive, "picker-open"));
        BAY.with_borrow(|b| {
            let ViewMode::Picker(p) = &b.screen else {
                panic!("no selector")
            };
            let heads: Vec<_> = p.rows.iter().take(2).map(|r| r.title.as_str()).collect();
            assert_eq!(heads, ["RANDOM", "EMPTY"]);
            assert!(p.rows[0].sub.starts_with("A random Mech"));
        });
        review_close();
    }

    /// **On Android a design is kept in the app's private data**, for both
    /// identities: with only what Android's start-up sets
    /// (`machine::paths::android_defaults`; the launcher's game sets no
    /// `MERCS_CONTROLS`, `APPDATA` or `XDG_DATA_HOME`, and a managed game
    /// reads no `env.txt`), the designs folder is `files/data/Mercs/designs`,
    /// beside the saves and the controls, never the external files folder.
    /// The desktop's folders are as they were.
    #[test]
    fn on_android_a_design_is_kept_in_the_apps_private_data() {
        use std::path::Path;
        for package in ["com.openmercs.review.remade", "com.openmercs.game"] {
            let internal = Path::new("/data/user/0").join(package).join("files");
            let external = Path::new("/storage/emulated/0/Android/data")
                .join(package)
                .join("files");
            let set = crate::machine::paths::android_defaults(&internal);
            let var = |name: &str| set.iter().find(|(n, _)| *n == name).map(|(_, v)| v.clone());
            let designs = folder_in(&var).unwrap();
            assert_eq!(
                designs,
                internal.join("data").join("Mercs").join("designs"),
                "{package}"
            );
            assert!(designs.starts_with(&internal) && !designs.starts_with(&external));
            assert_eq!(
                crate::pad_bindings::path_in(&var).unwrap().parent(),
                designs.parent(),
                "beside the controls"
            );
            assert_eq!(
                mercs_shell::saves::SaveStore::root_from(
                    None,
                    crate::machine::paths::data_dir_in(&var)
                )
                .parent(),
                designs.parent(),
                "and the saves"
            );
        }
        // The desktop: unchanged.
        let only = |name: &'static str, value: &'static str| {
            move |n: &str| (n == name).then(|| PathBuf::from(value))
        };
        assert_eq!(
            folder_in(&only("APPDATA", r"C:\Users\p\AppData\Roaming")).unwrap(),
            Path::new(r"C:\Users\p\AppData\Roaming")
                .join("Mercs")
                .join("designs")
        );
        assert_eq!(
            folder_in(&only("XDG_DATA_HOME", "/home/p/.local/share")).unwrap(),
            Path::new("/home/p/.local/share/Mercs/designs")
        );
        assert_eq!(
            folder_in(&only("HOME", "/home/p")).unwrap(),
            Path::new("/home/p/.local/share/Mercs/designs")
        );
        assert_eq!(
            folder_in(&only("MERCS_CONTROLS", "/srv/p/controls.json")).unwrap(),
            Path::new("/srv/p/designs")
        );
        assert!(folder_in(&|_: &str| None).is_err());
    }

    /// **No writer of the game makes a hard link.** Android refuses an app
    /// the `link` call (its SELinux policy forbids every untrusted app to
    /// hard-link a file), so a write that ends in one fails there with
    /// "Permission denied (os error 13)" though the folder is the app's own:
    /// a design's SAVE AS did. Every crate's source is read.
    #[test]
    fn no_writer_of_the_game_makes_a_hard_link() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        let needle = concat!("hard", "_link(");
        let mut found = Vec::new();
        let mut read = 0;
        let mut stack: Vec<PathBuf> = std::fs::read_dir(crates)
            .unwrap()
            .map(|e| e.unwrap().path().join("src"))
            .filter(|p| p.is_dir())
            .collect();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    read += 1;
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    for (n, line) in text.lines().enumerate() {
                        // A call, not a name that ends in the words (this
                        // test's own).
                        let call = line.match_indices(needle).any(|(at, _)| {
                            !line[..at]
                                .chars()
                                .next_back()
                                .is_some_and(|c| c.is_alphanumeric() || c == '_')
                        });
                        if call {
                            found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                        }
                    }
                }
            }
        }
        println!("{read} source files read");
        assert!(read > 500, "the crates' sources are read ({read})");
        assert!(found.is_empty(), "{found:#?}");
    }

    fn lab_for_test(archive: &Archive, title: &str) -> (Editor, Shell) {
        let draft = Draft::new(archive, "tbr00std").unwrap();
        let editor = Editor::new(draft, title.into());
        let lab = editor
            .lab_shell(0, mercs_campaign::ruleset::Ruleset::default(), archive)
            .unwrap();
        (editor, lab)
    }

    fn archive_for_test() -> Archive {
        let path = PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        Archive::open(std::fs::read(&path).unwrap())
            .unwrap()
            .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap()
    }

    /// **SAVE AS into a designs folder not there yet** makes the folder and
    /// a design that reads back under its name, leaves no other file, and
    /// a second SAVE AS of the name asks before replacing it; the
    /// replacement keeps one file.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn save_as_makes_the_designs_folder_and_the_design_reads_back() {
        let archive = archive_for_test();
        let scratch = std::env::temp_dir().join(format!("mercs-save-as-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let root = scratch
            .join("files")
            .join("data")
            .join("Mercs")
            .join("designs");
        let (mut editor, lab) = lab_for_test(&archive, "Night Raider");
        editor.save_in(&lab, &archive, None, &root).unwrap();
        assert!(root.is_dir(), "the folder is made");
        let files = || {
            std::fs::read_dir(&root)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let first = files();
        assert_eq!(first.len(), 1, "{first:?}");
        assert!(first[0].ends_with(".omd"), "{first:?}");
        let saved = saved_in(&archive, &root).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].1.title, "Night Raider");
        assert!(saved[0].1.error.is_none() && saved[0].1.draft.is_some());
        assert_eq!(saved[0].1.code, "tbr00std");
        // The same name again asks first; the answer replaces the one file.
        editor.save_in(&lab, &archive, None, &root).unwrap();
        assert!(editor.dialog == Dialog::Replace(saved[0].0.clone()));
        editor
            .save_in(&lab, &archive, Some(saved[0].0.clone()), &root)
            .unwrap();
        assert!(editor.dialog == Dialog::None);
        assert_eq!(files(), first);
        assert_eq!(
            saved_in(&archive, &root).unwrap()[0].1.title,
            "Night Raider"
        );
        let _ = std::fs::remove_dir_all(&scratch);
    }

    /// **A design that cannot be written says which and where**, in one
    /// sentence of the game's, not the system's bare error.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn a_design_that_cannot_be_written_says_which_and_where() {
        let archive = archive_for_test();
        let scratch = std::env::temp_dir().join(format!("mercs-unwritten-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).unwrap();
        // A file where the folder's parent would be: no folder can be made.
        std::fs::write(scratch.join("Mercs"), b"in the way").unwrap();
        let root = scratch.join("Mercs").join("designs");
        let (mut editor, lab) = lab_for_test(&archive, "Night Raider");
        let why = editor.save_in(&lab, &archive, None, &root).unwrap_err();
        println!("{why}");
        let _ = std::fs::remove_dir_all(&scratch);
        assert!(
            why.starts_with(&format!(
                "The design \u{201c}Night Raider\u{201d} could not be saved in {}: ",
                root.display()
            )),
            "{why}"
        );
        assert!(
            why.ends_with('.') && why.matches(". ").count() == 0,
            "{why}"
        );
    }

    /// The reasons a player can act on are said in the game's words.
    #[test]
    fn a_full_disk_is_said_in_the_games_words() {
        use std::io::{Error, ErrorKind};
        let at = std::path::Path::new("/data/user/0/com.openmercs.game/files/data/Mercs/designs");
        assert_eq!(
            unwritten("Brawler", at, &Error::from(ErrorKind::StorageFull)),
            "The design \u{201c}Brawler\u{201d} could not be saved in \
             /data/user/0/com.openmercs.game/files/data/Mercs/designs: the storage is full."
        );
        assert_eq!(
            unwritten("Brawler", at, &Error::from(ErrorKind::PermissionDenied)),
            "The design \u{201c}Brawler\u{201d} could not be saved in \
             /data/user/0/com.openmercs.game/files/data/Mercs/designs: the game may not write there."
        );
    }
}
