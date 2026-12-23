use super::*;
use mercs_campaign::career::Item;
use mercs_campaign::salvage::{SalvageCategory, SalvageSession};

/// The five part categories, in the screen's order. The session's sixth,
/// Mechs, is not a part: wrecks and the company's Mechs have lists of their
/// own.
pub const SALVAGE_PART_CATEGORIES: [SalvageCategory; 5] = [
    SalvageCategory::Energy,
    SalvageCategory::Ballistic,
    SalvageCategory::Missile,
    SalvageCategory::Equipment,
    SalvageCategory::Ammunition,
];

#[derive(Debug, Default)]
pub(super) struct RecoveryState {
    pub session: Option<SalvageSession>,
    /// The parts list's filter: `None` shows every category.
    pub filter: Option<SalvageCategory>,
    /// The wreck STORE MECH acts on.
    pub candidate: usize,
    /// The part the detail panel shows: its wreck and its code.
    pub part: Option<(usize, i32)>,
    /// ACCEPT has been pressed with something left on the field and waits
    /// for the player's word ([`Shell::confirm_leaving_salvage`]).
    pub confirm: bool,
}

/// What the confirmation shows before salvage is left behind (item 20).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SalvageLeaveView {
    /// Nothing was taken from the recovery at all.
    pub everything: bool,
    /// What the company keeps, one line each.
    pub kept: Vec<String>,
    /// What stays on the field, one line each.
    pub lost: Vec<String>,
}

fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

fn leave_view(left: &salvage::LeftBehind) -> SalvageLeaveView {
    let mut view = SalvageLeaveView {
        everything: left.everything(),
        ..SalvageLeaveView::default()
    };
    if left.parts_taken > 0 {
        view.kept.push(format!(
            "{} taken into stores",
            counted(left.parts_taken, "part", "parts")
        ));
    }
    for name in &left.mechs_stored {
        view.kept.push(format!("{name}, stored as a Mech"));
    }
    if view.kept.is_empty() {
        view.kept.push("Nothing from this recovery".into());
    }
    for (name, parts) in &left.wrecks {
        view.lost.push(if *parts == 0 {
            format!("{name}, a wreck that could be stored")
        } else {
            format!(
                "{name}, a wreck that could be stored, with {} on it",
                counted(*parts, "part", "parts")
            )
        });
    }
    for (name, parts) in &left.parts {
        view.lost.push(format!(
            "{} on {name}",
            counted(*parts, "recoverable part", "recoverable parts")
        ));
    }
    for name in &left.company_mechs {
        view.lost.push(format!(
            "{name}, the company's own Mech, with everything on it"
        ));
    }
    if left.discarded > 0 {
        view.lost.push(format!(
            "{} from the company's stores",
            counted(left.discarded, "item", "items")
        ));
    }
    view
}

/// One recoverable part, from whichever wreck holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct SalvagePartLine {
    /// The wreck, an index into [`SalvageView::wrecks`].
    pub candidate: usize,
    pub wreck: String,
    pub code: i32,
    pub category: SalvageCategory,
    pub label: String,
    pub condition: &'static str,
    /// The sections it is mounted in, in the wreck's order.
    pub sections: String,
    /// The critical slots it fills on the wreck.
    pub slots: usize,
    /// The hold slots taking it would use.
    pub hold: i32,
    pub value: i32,
}

/// A part category's chip: what is left to take in it, and what this visit
/// has taken against the limit.
#[derive(Debug, Clone, PartialEq)]
pub struct SalvageCategoryLine {
    pub category: SalvageCategory,
    pub available: usize,
    pub taken: usize,
}

/// **An item of the company's stores, or of what is left behind**, its
/// copies one line with their count. LEAVE and TAKE BACK choose the copy by
/// the item alone (`salvage::leave_item`), so its stored value, which this
/// screen does not show, makes no line of its own here.
#[derive(Debug, Clone, PartialEq)]
pub struct SalvageStoreLine {
    /// A copy's index in its list, which names the item to the action.
    pub index: usize,
    pub name: String,
    pub quantity: usize,
}
impl SalvageStoreLine {
    /// The name, with the count of copies where there are more than one.
    #[must_use]
    pub fn title(&self) -> String {
        if self.quantity > 1 {
            format!("{}  × {}", self.name, self.quantity)
        } else {
            self.name.clone()
        }
    }

    /// [`Self::title`] in three: what stands before a damaged item's word,
    /// the word, and what follows it. An intact item is all in the first.
    #[must_use]
    pub fn title_words(&self) -> [String; 3] {
        let title = self.title();
        match self.name.strip_suffix(DAMAGED) {
            Some(before) => [
                before.to_owned(),
                DAMAGED.to_owned(),
                title[self.name.len()..].to_owned(),
            ],
            None => [title, String::new(), String::new()],
        }
    }
}

/// A damaged item's word in the stores' names.
const DAMAGED: &str = "DAMAGED";

#[derive(Debug, Clone, PartialEq)]
pub struct SalvageWreckLine {
    pub name: String,
    pub tonnage: i32,
    pub storable: bool,
    /// Parts still on it, in every category.
    pub parts: usize,
    /// How many of them are damaged, which a Mech stored from it keeps so
    /// (ADR 0336).
    pub damaged: usize,
    /// Its destroyed sections.
    pub lost: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SalvageView {
    pub filter: Option<SalvageCategory>,
    pub categories: Vec<SalvageCategoryLine>,
    /// Every recoverable part the filter shows, from every wreck, grouped by
    /// category and then by name, so duplicates sit together.
    pub parts: Vec<SalvagePartLine>,
    /// Parts left in every category, whatever the filter.
    pub available: usize,
    /// The selected part, an index into `parts`.
    pub selected: Option<usize>,
    /// The company's working stores of the selected part: intact, damaged.
    pub held: [usize; 2],
    pub wrecks: Vec<SalvageWreckLine>,
    /// The working hangar.
    pub mechs: Vec<(usize, String)>,
    /// The working inventory the filter shows, by category and then by
    /// name as the parts are, an item's damaged copies after its intact
    /// ones; the discards likewise, damaged before intact. The copy the
    /// action prefers is then on the line under the other's, so pressing
    /// one line again and again never moves it.
    pub inventory: Vec<SalvageStoreLine>,
    pub discarded: Vec<SalvageStoreLine>,
    pub hangar_count: usize,
    pub capacity: i32,
    /// The confirmation, while ACCEPT waits on it. The lists behind it are
    /// as they were: the draft, the selection and the filter are untouched.
    pub confirm: Option<SalvageLeaveView>,
}

fn condition_label(state: i8) -> &'static str {
    match state {
        -1 => "UNASSESSED",
        1 => "DAMAGED",
        _ => "INTACT",
    }
}

fn condition_rank(condition: &str) -> u8 {
    match condition {
        "INTACT" => 0,
        "UNASSESSED" => 1,
        _ => 2,
    }
}

fn shown(filter: Option<SalvageCategory>, category: Option<SalvageCategory>) -> bool {
    filter.is_none() || filter == category
}

fn same_item(a: &Item, b: &Item) -> bool {
    a.class == b.class && a.catalog_index == b.catalog_index
}

impl Shell {
    pub fn has_salvage(&self) -> bool {
        self.career
            .as_ref()
            .is_some_and(|c| !c.pending_salvage.is_empty())
    }
    pub fn open_salvage(&mut self, source: &impl ResourceSource) -> Effect {
        let Some(career) = &self.career else {
            return self.refuse("No career is open.");
        };
        if !self.has_salvage() {
            return self.refuse("There is no pending salvage.");
        }
        self.recovery.session = Some(SalvageSession::new(career, &career.pending_salvage, source));
        self.recovery.candidate = 0;
        self.recovery.part = None;
        self.recovery.confirm = false;
        self.screen = Screen::Salvage;
        Effect::None
    }
    /// Show one category of parts, or every one.
    pub fn salvage_filter(&mut self, filter: Option<SalvageCategory>) {
        self.recovery.filter = filter;
    }
    /// Choose the wreck STORE MECH acts on.
    pub fn select_salvage(&mut self, index: usize) {
        self.recovery.candidate = index;
    }
    /// Choose the part the detail panel shows.
    pub fn select_salvage_part(&mut self, candidate: usize, code: i32) {
        self.recovery.part = Some((candidate, code));
    }
    /// Take one part from one wreck. The selection moves to the part listed
    /// after it, so a run of TAKE walks down the list.
    pub fn take_salvage(&mut self, candidate: usize, code: i32) -> Effect {
        let before = self.salvage_parts();
        let Some(session) = &mut self.recovery.session else {
            return self.refuse("Open salvage first.");
        };
        let result = session.take(candidate, code);
        if result.is_ok() {
            let at = before
                .iter()
                .position(|p| p.candidate == candidate && p.code == code);
            let after = self.salvage_parts();
            self.recovery.part = at
                .and_then(|at| after.get(at).or(after.last()))
                .map(|p| (p.candidate, p.code));
        }
        self.salvage_result(result)
    }
    /// Take every part the filter shows, each as TAKE would. A part a limit
    /// refuses is left and the rest are still tried; the notice says how many
    /// were taken and the first refusal.
    pub fn take_all_salvage(&mut self) -> Effect {
        let shown: Vec<(usize, i32)> = self
            .salvage_parts()
            .iter()
            .map(|p| (p.candidate, p.code))
            .collect();
        let Some(session) = &mut self.recovery.session else {
            return self.refuse("Open salvage first.");
        };
        let mut took = 0;
        let mut left = 0;
        let mut first = None;
        for (candidate, code) in shown {
            match session.take(candidate, code) {
                Ok(()) => took += 1,
                Err(e) => {
                    left += 1;
                    first.get_or_insert(e);
                }
            }
        }
        self.recovery.part = None;
        self.recovery.confirm = false;
        let parts = |n: usize| {
            if n == 1 {
                "1 part".to_owned()
            } else {
                format!("{n} parts")
            }
        };
        self.notice = Some(match (took, first) {
            (0, None) => "Nothing is listed to take.".into(),
            (0, Some(e)) => e.into(),
            (n, None) => format!("Took {}.", parts(n)),
            (n, Some(e)) => format!("Took {}; {} left. {e}", parts(n), parts(left)),
        });
        Effect::None
    }
    pub fn store_salvage(&mut self) -> Effect {
        let Some(session) = &mut self.recovery.session else {
            return self.refuse("Open salvage first.");
        };
        let result = session.store(self.recovery.candidate);
        self.recovery.candidate = self
            .recovery
            .candidate
            .min(session.candidates.len().saturating_sub(1));
        // The wrecks after it move up a place.
        self.recovery.part = None;
        let parts = *result.as_ref().unwrap_or(&0);
        let effect = self.salvage_result(result.map(|_| ()));
        if parts > 0 {
            self.notice = Some(if parts == 1 {
                "Mech stored. 1 part is damaged: repair it in the bay.".into()
            } else {
                format!("Mech stored. {parts} parts are damaged: repair them in the bay.")
            });
        }
        effect
    }
    /// Put a company Mech on the recovery pile.
    pub fn leave_salvage_mech(&mut self, index: usize) -> Effect {
        let Some(session) = &mut self.recovery.session else {
            return self.refuse("Open salvage first.");
        };
        let result = session.leave_mech(index);
        self.salvage_result(result)
    }
    /// Move an item from the company's stores to the discards.
    pub fn leave_salvage_item(&mut self, index: usize) -> Effect {
        let Some(session) = &mut self.recovery.session else {
            return self.refuse("Open salvage first.");
        };
        let result = session.leave_item(index);
        self.salvage_result(result)
    }
    pub fn return_salvage_item(&mut self, index: usize) -> Effect {
        let Some(session) = &mut self.recovery.session else {
            return self.refuse("Open salvage first.");
        };
        let result = session.return_item(index);
        self.salvage_result(result)
    }
    fn salvage_result(&mut self, result: Result<(), &'static str>) -> Effect {
        // The draft changed, so what a confirmation listed no longer holds.
        self.recovery.confirm = false;
        match result {
            Ok(()) => Effect::None,
            Err(e) => self.refuse(e),
        }
    }
    /// BACK: discard the draft picks and leave the recovery pending, to be
    /// reviewed again. While the confirmation is up, BACK answers it
    /// instead: back to the review with the draft as it was.
    pub fn cancel_salvage(&mut self) -> Effect {
        if self.recovery.confirm {
            return self.review_salvage();
        }
        self.recovery.session = None;
        self.screen = if self.debrief.is_some() {
            Screen::Debrief
        } else {
            Screen::Bridge
        };
        Effect::None
    }

    /// Whether ACCEPT is waiting on the confirmation.
    #[must_use]
    pub fn salvage_confirming(&self) -> bool {
        self.recovery.confirm && self.recovery.session.is_some()
    }

    /// **ACCEPT.** With nothing left on the field the recovery is settled
    /// at once. With anything left (a part that could be taken, a wreck
    /// that could be stored, a company Mech on the pile, stores marked to
    /// leave, or nothing taken at all) it asks first and changes nothing:
    /// [`Self::confirm_leaving_salvage`] settles it and
    /// [`Self::review_salvage`] goes back. Pressed again while the question
    /// is up, it is not an answer.
    pub fn accept_salvage(&mut self) -> Effect {
        let Some(session) = &self.recovery.session else {
            return self.refuse("Open salvage first.");
        };
        if self.recovery.confirm {
            return Effect::None;
        }
        if session.left_behind().any() {
            self.recovery.confirm = true;
            return Effect::None;
        }
        self.settle_salvage()
    }

    /// **Accept the recovery as drafted and leave the rest, in one call**:
    /// [`Self::accept_salvage`] and, where it asks, the answer. For a
    /// scripted career (the checklist saves, the headless walks) that has
    /// no player to ask. A screen never calls it: a screen asks.
    pub fn accept_salvage_leaving_the_rest(&mut self) -> Effect {
        let effect = self.accept_salvage();
        if self.salvage_confirming() {
            self.confirm_leaving_salvage()
        } else {
            effect
        }
    }

    /// REVIEW SALVAGE: close the confirmation. The draft, the selected
    /// part, the filter and the lists are exactly as they were.
    pub fn review_salvage(&mut self) -> Effect {
        self.recovery.confirm = false;
        Effect::None
    }

    /// LEAVE REMAINING SALVAGE: the player's word that what the
    /// confirmation listed stays on the field.
    pub fn confirm_leaving_salvage(&mut self) -> Effect {
        if !self.salvage_confirming() {
            return self.refuse("Review the salvage and accept it first.");
        }
        self.settle_salvage()
    }

    /// The one place a recovery is settled. The career it would make is
    /// **saved before it replaces the live one**: a write that fails leaves
    /// the draft, the pending recovery and the career as they were, to be
    /// accepted again.
    fn settle_salvage(&mut self) -> Effect {
        let (Some(session), Some(career)) = (&self.recovery.session, &self.career) else {
            return self.refuse("Open salvage first.");
        };
        if !self.can_save_but_for_salvage() {
            self.recovery.confirm = false;
            return self.refuse(
                "A save cannot be taken with a mission, MechLab changes or repairs pending.",
            );
        }
        let mut staged = match session.staged(career) {
            Ok(staged) => staged,
            Err(error) => {
                self.recovery.confirm = false;
                return self.refuse(error);
            }
        };
        staged.pending_salvage.clear();
        let mut file = SaveFile::new(staged, self.ruleset, self.contract.clone());
        file.unknown = self.unknown_save_chunks.clone();
        match self.store.save(AUTOSAVE, &file) {
            Ok(path) => {
                self.career = Some(file.career);
                self.recovery.session = None;
                self.recovery.confirm = false;
                self.screen = if self.debrief.is_some() {
                    Screen::Debrief
                } else {
                    Screen::Bridge
                };
                Effect::Saved(path)
            }
            Err(error) => {
                self.recovery.confirm = false;
                self.refuse(format!(
                    "Salvage was not saved: {error}. Your selection is kept; accept it again to retry."
                ))
            }
        }
    }
    /// Every part of every wreck, in the list's order, before the filter.
    fn every_salvage_part(&self) -> Vec<SalvagePartLine> {
        let Some(session) = &self.recovery.session else {
            return Vec::new();
        };
        let order = |category: SalvageCategory| {
            SALVAGE_PART_CATEGORIES
                .iter()
                .position(|c| *c == category)
                .unwrap_or(SALVAGE_PART_CATEGORIES.len())
        };
        let mut parts: Vec<SalvagePartLine> = session
            .candidates
            .iter()
            .enumerate()
            .flat_map(|(index, candidate)| {
                candidate.parts.iter().map(move |p| {
                    let mut sections: Vec<usize> = p.cells.iter().map(|(s, _)| *s).collect();
                    sections.dedup();
                    SalvagePartLine {
                        candidate: index,
                        wreck: session.wreck_title(candidate),
                        code: p.code,
                        category: p.category,
                        label: stock::item_label(&p.item),
                        condition: condition_label(p.state),
                        sections: sections
                            .iter()
                            .filter_map(|s| SECTION_NAMES.get(*s).copied())
                            .collect::<Vec<_>>()
                            .join(", "),
                        slots: p.cells.len(),
                        hold: salvage::hold_slots(&p.item).unwrap_or(1),
                        value: p.item.value,
                    }
                })
            })
            .collect();
        parts.sort_by(|a, b| {
            (
                order(a.category),
                &a.label,
                condition_rank(a.condition),
                a.candidate,
            )
                .cmp(&(
                    order(b.category),
                    &b.label,
                    condition_rank(b.condition),
                    b.candidate,
                ))
        });
        parts
    }
    /// The parts the filter shows.
    fn salvage_parts(&self) -> Vec<SalvagePartLine> {
        let filter = self.recovery.filter;
        self.every_salvage_part()
            .into_iter()
            .filter(|p| shown(filter, Some(p.category)))
            .collect()
    }
    pub(super) fn salvage_view(&self) -> SalvageView {
        let Some(session) = &self.recovery.session else {
            return SalvageView::default();
        };
        let filter = self.recovery.filter;
        let stored = |items: &[Item], damaged_first: bool| -> Vec<SalvageStoreLine> {
            let alike = |a: &Item, b: &Item| {
                let b = Item {
                    value: a.value,
                    ..b.clone()
                };
                stock::same_copy(a, &b)
            };
            let mut lines: Vec<_> = stock::copies(items, alike)
                .into_iter()
                .filter(|row| shown(filter, salvage::item_category(&items[row.first])))
                .map(|row| {
                    let item = &items[row.first];
                    let category = SALVAGE_PART_CATEGORIES
                        .iter()
                        .position(|c| Some(*c) == salvage::item_category(item));
                    let name = stock::item_label(item);
                    let state = if item.damaged { DAMAGED } else { "INTACT" };
                    let line = SalvageStoreLine {
                        index: row.first,
                        name: format!("{name} / {state}"),
                        quantity: row.count,
                    };
                    (
                        (
                            category.unwrap_or(usize::MAX),
                            name,
                            item.catalog_index,
                            item.damaged != damaged_first,
                        ),
                        line,
                    )
                })
                .collect();
            lines.sort_by(|a, b| a.0.cmp(&b.0));
            lines.into_iter().map(|(_, line)| line).collect()
        };
        let every = self.every_salvage_part();
        let parts: Vec<SalvagePartLine> = every
            .iter()
            .filter(|p| shown(filter, Some(p.category)))
            .cloned()
            .collect();
        let selected = self.recovery.part.and_then(|(candidate, code)| {
            parts
                .iter()
                .position(|p| p.candidate == candidate && p.code == code)
        });
        let held = selected
            .and_then(|i| {
                let part = &parts[i];
                session.candidates[part.candidate]
                    .parts
                    .iter()
                    .find(|p| p.code == part.code)
            })
            .map_or([0, 0], |part| {
                let same = session
                    .working
                    .inventory
                    .iter()
                    .filter(|i| same_item(i, &part.item));
                let damaged = same.clone().filter(|i| i.damaged).count();
                [same.count() - damaged, damaged]
            });
        SalvageView {
            filter,
            categories: SALVAGE_PART_CATEGORIES
                .iter()
                .map(|&category| SalvageCategoryLine {
                    category,
                    available: every.iter().filter(|p| p.category == category).count(),
                    taken: session.taken(category),
                })
                .collect(),
            available: every.len(),
            parts,
            selected,
            held,
            wrecks: session
                .candidates
                .iter()
                .map(|c| SalvageWreckLine {
                    name: session.wreck_title(c),
                    tonnage: c.mech.config.tonnage,
                    storable: c.storable,
                    parts: c.parts.len(),
                    damaged: c.damaged_parts().count(),
                    lost: c
                        .mech
                        .config
                        .pieces
                        .iter()
                        .enumerate()
                        .filter(|(_, piece)| salvage::condition(piece) == 3)
                        .filter_map(|(s, _)| SECTION_NAMES.get(s).copied())
                        .collect(),
                })
                .collect(),
            mechs: session
                .working
                .hangar
                .iter()
                .enumerate()
                .map(|(i, m)| (i, session.working.mech_name(m)))
                .collect(),
            inventory: stored(&session.working.inventory, false),
            discarded: stored(&session.discard, true),
            hangar_count: session.working.hangar.len(),
            capacity: salvage::used_capacity(&session.working),
            confirm: self
                .recovery
                .confirm
                .then(|| leave_view(&session.left_behind())),
        }
    }
}
