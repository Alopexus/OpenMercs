//! The frozen MechLab display contract. No toolkit, drawing, or durable writes.

use super::mechlab_equipment::{critical_weapon, technology_at, weapon_category, weapon_label};
use super::*;
use mercs_campaign::career::one_group_set;
use mercs_campaign::coop::LabEdit;
use mercs_formats::mek::{CriticalSlotCode, decode_critical_slot};

pub const COST_NOTE: &str = "Front/rear transfers within a section are free. Clearing an occupied critical within its count costs 50,000; clearing beyond the count is free.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriticalLine {
    pub slot: usize,
    pub code: u16,
    pub label: String,
    /// **A weapon's technology, or its ammunition's**, in the words the
    /// inventory's rows use: `Clan` or `Inner Sphere`. None for equipment,
    /// whose records name no technology (one heat sink, jump jet or CASE
    /// fits either).
    pub technology: Option<&'static str>,
    pub category: LabCategory,
    pub active: bool,
    pub changed: bool,
    /// **The part is damaged** (ADR 0336): it does nothing in flight, the
    /// repair bay mends it here, and it comes off damaged.
    pub damaged: bool,
    pub remove_refusal: Option<&'static str>,
    /// **A reserved slot** of ferro-fibrous armour or endo steel (tester
    /// feedback item 62 in a design's lab, ADR 0295 in a career's): it reads
    /// as its kind, makes way for a part fitted into it, and comes out only
    /// by its design's switch or its career's RETURN KIT.
    pub reserved: bool,
}

/// The wear a section shows when only its equipment was hit: enough to
/// read as damaged, well short of a section that has lost its armour.
const CRITICALS_ONLY_WEAR: u8 = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabSection {
    pub index: usize,
    pub name: &'static str,
    pub front: i32,
    pub rear: i32,
    pub internal: i32,
    pub baseline_front: i32,
    pub baseline_rear: i32,
    /// The owned section's condition on entry, using the repair screen's
    /// authored reference. Moving armour in this draft is not battle damage.
    pub damaged: bool,
    pub destroyed: bool,
    /// How worn the owned section looks on the model, against the same
    /// reference ([`super::section_wear`]). A section damaged only in its
    /// criticals shows a light wear rather than none.
    pub wear: u8,
    pub criticals: Vec<CriticalLine>,
    pub armour_max: i32,
    pub armour_refusals: [Option<&'static str>; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabInventoryLine {
    /// The copy an action on the row takes ([`Shell::lab_place`]): the last
    /// of them, so the row keeps its place while any is left.
    pub index: usize,
    /// How many copies the row stands for ([`super::stock::same_copy`]); one
    /// where fitting a part does not use it up, the list a catalogue.
    pub quantity: usize,
    pub label: String,
    /// Its figures; a damaged copy says so first, and one whose twin has
    /// another value what it is worth.
    pub detail: String,
    /// Its own, or for ammunition that of the weapon it feeds.
    pub category: LabCategory,
    pub ammunition: bool,
    pub damaged: bool,
    pub draggable: bool,
    /// Trial edits supply the same refusal and allocation as the real action.
    pub section_refusals: [Option<&'static str>; 8],
    pub destinations: Vec<(usize, usize)>,
    pub slots: i32,
    pub place_refusal: Option<&'static str>,
    /// Why it cannot go in the selected section, with its figures where the
    /// refusal has some (a design's reserved slots, item 62: "Need 3
    /// slots. The Mech has 2 free besides ...").
    pub place_detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabRefitOffer {
    /// The copy BUY takes, the last on offer.
    pub index: usize,
    /// How many of it are on offer.
    pub quantity: usize,
    pub label: &'static str,
    pub price: i32,
    pub refusal: Option<&'static str>,
}

/// **One fitted weapon in the lab's weapon groups** (tester feedback item
/// 23): its place in the configuration's weapons, which is what
/// [`Shell::lab_weapon_group`] takes, and the group it is in, from zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabWeaponLine {
    pub index: usize,
    pub label: String,
    /// As [`CriticalLine::technology`].
    pub technology: Option<&'static str>,
    pub category: LabCategory,
    /// As [`CriticalLine::damaged`]: it will not fire.
    pub damaged: bool,
    pub group: usize,
    /// **Its groups, a bit a group** (tester feedback item 29): several or
    /// none where the rules give a weapon several
    /// ([`MechLabView::shared_groups`]), else its one group's.
    pub groups: u8,
}

impl LabWeaponLine {
    /// Whether the weapon is in `group` (from zero): its set's bit.
    #[must_use]
    pub fn in_group(&self, group: usize) -> bool {
        group < 8 && self.groups & (1 << group) != 0
    }
}

/// What the lab says where a weapon takes one group (item 29): the rules
/// without shared groups.
pub const ONE_GROUP_NOTE: &str = "This career's rules put a weapon in one group, as the original. What you change in flight stays with the Mech. A weapon in several groups, or in none, needs Enhanced weapon groups.";

/// **Whether the fire modes set here are flown** (item 23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LabFireModes {
    /// The career's rules give each weapon group its own mode (`RULE` 135
    /// on, Enhanced's column): the Mech launches with these.
    #[default]
    Flown,
    /// The career's rules have one toggle for the whole Mech (Classic's
    /// column, and the walk): the modes are kept with the Mech and unread
    /// in flight until the rules give a mode a group.
    OneToggle,
    /// A co-op player's lab (tester feedback item 32): the lobby's record
    /// carries the modes saved on his Mech and the lab offers them; they go
    /// to the commander with the refit and fly under the commander's rules,
    /// a mode a group under Enhanced's.
    CoOp,
}

impl LabFireModes {
    /// What the lab says under the modes; nothing where they are flown.
    #[must_use]
    pub fn note(self) -> Option<&'static str> {
        match self {
            Self::Flown => None,
            Self::OneToggle => Some(
                "This career's rules use one fire-mode toggle for the whole Mech, set in flight. These modes are kept and apply under Enhanced weapon groups.",
            ),
            Self::CoOp => Some(
                "These modes go to the commander with your refit. A co-op mission flies them under Enhanced weapon groups.",
            ),
        }
    }
}

fn refit_name(index: i32) -> Option<&'static str> {
    match index {
        3 => Some("Upgrade heat sinks"),
        4 => Some("Downgrade heat sinks"),
        7 => Some("Ferro-fibrous armour"),
        8 => Some("Endo steel"),
        _ => None,
    }
}

fn kit_refusal(why: lab::Refusal) -> &'static str {
    match why {
        lab::Refusal::Unaffordable { .. } => "The balance will not cover this kit.",
        lab::Refusal::OverCapacity { .. } => "The dropship cannot hold this kit.",
        _ => "This kit is no longer offered.",
    }
}

/// All figures use the engine's units: hundredths of a ton and signed C-bills.
/// The acceptance outcome is the single authority for the button and its reason.
#[derive(Debug, Clone, PartialEq)]
pub struct MechLabView {
    pub edit_refusal: Option<&'static str>,
    /// **The weapon groups and fire modes are open though the refit is
    /// shut** ([`Self::edit_refusal`]): a Commander's lab aboard the
    /// DropShip ([`Shell::groups_only`]). See [`Self::groups_refusal`].
    pub groups_only: bool,
    /// The owned-Mech list is showing; the lab opens once one is chosen.
    pub choosing: bool,
    pub mechs: Vec<MechLine>,
    pub selected: usize,
    pub focus: Option<MechLine>,
    pub sections: Vec<LabSection>,
    pub selected_section: usize,
    pub tonnage_terms: Vec<(&'static str, i32)>,
    pub consumed: i32,
    pub capacity: i32,
    pub remaining: i32,
    pub engine_rating: i32,
    pub movement: i32,
    pub alternate_engine: bool,
    pub balance: i32,
    pub shows_balance: bool,
    /// The expression's figure, even in linear mode, whose actual charge is zero.
    pub preview_cost: i32,
    pub charge: i32,
    pub balance_after: i32,
    pub pending: bool,
    pub accept: lab::Accept,
    pub accept_refusal: Option<&'static str>,
    pub cost_note: &'static str,
    pub inventory: Vec<LabInventoryLine>,
    pub armour_allowance: i32,
    pub armour_points: i32,
    pub armour_points_allowed: i32,
    pub allowance_refusals: [Option<&'static str>; 2],
    /// Why ALLOCATE REMAINING has nothing to do ([`Shell::lab_fill_armour`]).
    pub fill_refusal: Option<&'static str>,
    pub movement_refusals: [Option<&'static str>; 2],
    pub engine_refusal: Option<String>,
    pub double_heat_sinks: bool,
    /// **This lab sets the heat sinks' kind by a switch** (a design's
    /// working copy, ADR 0285; a career's lab fits a kit): the Whole Mech
    /// panel offers it, [`Shell::lab_heat_sinks`], and the armour's and the
    /// structure's beside it (ADR 0286).
    pub sink_switch: bool,
    /// Why the switch cannot be thrown just now.
    pub sink_refusal: Option<&'static str>,
    /// The armour is ferro-fibrous (a slot of family 9500), else standard.
    pub ferro_fibrous: bool,
    /// The internal structure is endo steel (family 9000), else standard.
    pub endo_steel: bool,
    /// Why the armour's switch cannot be thrown just now
    /// ([`Shell::lab_ferro_fibrous`]), the slots it lacks named.
    pub armour_refusal: Option<String>,
    /// Why the structure's cannot ([`Shell::lab_endo_steel`]).
    pub structure_refusal: Option<String>,
    pub distribution: Option<lab::DistributedRefit>,
    pub assignment_refusal: Option<&'static str>,
    pub refit_offers: Vec<LabRefitOffer>,
    /// **The fitted weapons and their groups** (item 23), in the
    /// configuration's order: the order a mission seats them in.
    pub weapons: Vec<LabWeaponLine>,
    /// Each weapon group's fire mode: group fire, else chain fire.
    pub group_fire: [bool; mercs_campaign::career::WEAPON_GROUPS],
    pub fire_modes: LabFireModes,
    /// **A weapon may be in several groups or none** (tester feedback item
    /// 29): the rules that fly it (`RULE` 142, Enhanced's column), a co-op
    /// player's lab (the commander's Enhanced flies it) and a working copy's.
    /// The grid is then one of toggles ([`Shell::lab_weapon_groups`]);
    /// otherwise one group a weapon and [`ONE_GROUP_NOTE`].
    pub shared_groups: bool,
}

impl Default for MechLabView {
    fn default() -> Self {
        Self {
            edit_refusal: None,
            groups_only: false,
            choosing: false,
            mechs: Vec::new(),
            selected: 0,
            focus: None,
            sections: Vec::new(),
            selected_section: 0,
            tonnage_terms: Vec::new(),
            consumed: 0,
            capacity: 0,
            remaining: 0,
            engine_rating: 0,
            movement: 0,
            alternate_engine: false,
            balance: 0,
            shows_balance: false,
            preview_cost: 0,
            charge: 0,
            balance_after: 0,
            pending: false,
            accept: lab::Accept::NothingPending,
            accept_refusal: Some("There is no owned Mech to customise."),
            cost_note: COST_NOTE,
            inventory: Vec::new(),
            armour_allowance: 0,
            armour_points: 0,
            armour_points_allowed: 0,
            allowance_refusals: [None; 2],
            fill_refusal: None,
            movement_refusals: [None; 2],
            engine_refusal: None,
            sink_switch: false,
            sink_refusal: None,
            ferro_fibrous: false,
            endo_steel: false,
            armour_refusal: None,
            structure_refusal: None,
            double_heat_sinks: false,
            distribution: None,
            assignment_refusal: None,
            refit_offers: Vec::new(),
            weapons: Vec::new(),
            group_fire: Default::default(),
            fire_modes: LabFireModes::default(),
            shared_groups: false,
        }
    }
}

impl MechLabView {
    /// Why a weapon's groups and a group's fire mode cannot be set just
    /// now; `None` while they can, the refit shut or not.
    #[must_use]
    pub fn groups_refusal(&self) -> Option<&'static str> {
        self.edit_refusal.filter(|_| !self.groups_only).or(self
            .distribution
            .is_some()
            .then_some("Finish assigning this refit first."))
    }
}

pub(super) fn critical_label(code: u16, config: &MekConfig) -> String {
    match decode_critical_slot(code) {
        CriticalSlotCode::Empty => "Empty".into(),
        CriticalSlotCode::InstalledEquipment {
            family: Some(family),
            ..
        } => family.label().replace('_', " "),
        CriticalSlotCode::Weapon { weapon_class, .. } => weapon_label(usize::from(weapon_class)),
        CriticalSlotCode::Ammunition { .. } => critical_weapon(code, config).map_or_else(
            || format!("Ammo {code}"),
            |i| format!("{} ammo", weapon_label(i)),
        ),
        _ => format!("Equipment {code}"),
    }
}

/// Where one inventory item fits on the lab's Mech.
#[derive(Clone)]
struct Placement {
    /// Each section's refusal, `None` where the item goes.
    section_refusals: [Option<&'static str>; 8],
    /// The open section's refusal in full.
    place_detail: Option<String>,
    /// The open section's slots the item would take.
    destinations: Vec<(usize, usize)>,
}

/// `item` tried in every section of `bare`, a lab with no inventory.
fn place_everywhere(
    bare: &lab::WorkingCopy,
    item: &mercs_campaign::career::Item,
    open: usize,
) -> Placement {
    let mut destinations = Vec::new();
    let mut place_detail = None;
    let section_refusals = std::array::from_fn(|section| {
        let mut preview = bare.clone();
        preview.inventory.push(item.clone());
        let result = preview.place_critical(0, section);
        if section == open {
            place_detail = result.err().map(lab::EditRefusal::detail);
        }
        if section == open && result.is_ok() {
            for (section, (after, before)) in preview
                .mech
                .config
                .pieces
                .iter()
                .zip(&bare.mech.config.pieces)
                .enumerate()
            {
                for (slot, (&a, &b)) in after
                    .active_critical_slots()
                    .iter()
                    .zip(before.active_critical_slots())
                    .enumerate()
                {
                    // A reserved slot that made way is not where the part
                    // goes.
                    if a != 0 && a != b && !lab::switch_reserved(a) {
                        destinations.push((section, slot));
                    }
                }
            }
        }
        result.err().map(lab::EditRefusal::message)
    });
    Placement {
        section_refusals,
        place_detail,
        destinations,
    }
}

impl Shell {
    /// Build the lab before any screen is drawn. The working record is a session
    /// value; until editing starts this is the owned configuration itself.
    #[must_use]
    pub fn mechlab_view(&self, source: &impl ResourceSource) -> MechLabView {
        let mut view = self.build_mechlab_view(
            source,
            self.lab_working.as_ref().map(|d| &d.mech),
            self.lab_section,
        );
        view.choosing = self.lab_choosing;
        if let Some(draft) = &self.lab_working {
            view.double_heat_sinks = lab::has_double_heat_sinks(&draft.mech.config);
            view.sink_switch = self.design_lab.is_some();
            view.sink_refusal = draft
                .clone()
                .set_heat_sink_kind(!view.double_heat_sinks)
                .err()
                .map(lab::EditRefusal::message);
            view.ferro_fibrous = lab::has_ferro_fibrous(&draft.mech.config);
            view.endo_steel = lab::has_endo_steel(&draft.mech.config);
            // A kit returned needs room in the hold as a part does.
            let words = |why: lab::EditRefusal| {
                self.players_words(why)
                    .map_or_else(|| why.detail(), str::to_owned)
            };
            view.armour_refusal = draft
                .clone()
                .set_ferro_fibrous(!view.ferro_fibrous)
                .err()
                .map(words);
            view.structure_refusal = draft
                .clone()
                .set_endo_steel(!view.endo_steel)
                .err()
                .map(words);
            view.engine_refusal = draft
                .clone()
                .set_alternate_engine(!view.alternate_engine)
                .err()
                .map(lab::EditRefusal::detail);
            view.distribution = draft.distribution;
            if draft.distribution.is_some() {
                view.accept_refusal = Some(lab::EditRefusal::IncompleteRefit.message());
                view.assignment_refusal = draft
                    .clone()
                    .assign_refit(view.selected_section)
                    .err()
                    .map(lab::EditRefusal::message);
            }
            view.armour_allowance = draft.armour_allowance;
            view.armour_points = draft.armour_points();
            view.armour_points_allowed = draft.armour_points_allowed();
            view.fill_refusal = draft.fill_armour().err().map(lab::EditRefusal::message);
            for (index, delta) in [-1, 1].into_iter().enumerate() {
                view.allowance_refusals[index] = draft
                    .clone()
                    .adjust_armour_allowance(delta)
                    .err()
                    .map(lab::EditRefusal::message);
                view.movement_refusals[index] = draft
                    .clone()
                    .set_movement(draft.mech.config.movement + delta)
                    .err()
                    .map(lab::EditRefusal::message);
            }
            let held = lab::held_for_repair(&draft.mech);
            for section in &mut view.sections {
                for (index, (side, delta)) in [
                    (lab::ArmourSide::Front, -1),
                    (lab::ArmourSide::Front, 1),
                    (lab::ArmourSide::Rear, -1),
                    (lab::ArmourSide::Rear, 1),
                ]
                .into_iter()
                .enumerate()
                {
                    section.armour_refusals[index] = draft
                        .clone()
                        .adjust_armour(section.index, side, delta)
                        .err()
                        .map(lab::EditRefusal::message);
                }
                for critical in &mut section.criticals {
                    critical.remove_refusal = if held[section.index][critical.slot].is_some() {
                        Some(lab::EditRefusal::FixedCritical.message())
                    } else {
                        draft
                            .clone()
                            .remove_critical(section.index, critical.slot)
                            .err()
                            .map(|why| self.players_words(why).unwrap_or(why.message()))
                    };
                }
            }
            // **Copies are one row.** A career's lab uses a part up; the
            // others' lists are catalogues, where neither a count nor a value
            // says anything.
            let used_up = self
                .career
                .as_ref()
                .is_some_and(|career| career.mode == Mode::MercenaryCommander);
            let rows = super::stock::copies(&draft.inventory, |a, b| {
                if used_up {
                    super::stock::same_copy(a, b)
                } else {
                    let b = mercs_campaign::career::Item {
                        value: a.value,
                        ..b.clone()
                    };
                    super::stock::same_copy(a, &b)
                }
            });
            // Each row's item is tried on a copy of the lab that holds nothing
            // else: with the hold's thousands of records, a copy of them all
            // for every row and section would be the page's whole time.
            let mut bare = draft.clone();
            bare.inventory.clear();
            view.inventory = rows
                .into_iter()
                .map(|row| {
                    let index = row.last;
                    let item = &draft.inventory[index];
                    let ammunition = item.class == mercs_campaign::career::ItemClass::Ammunition;
                    let damaged = item.damaged && !ammunition;
                    let label = match item.class {
                        mercs_campaign::career::ItemClass::Weapon
                        | mercs_campaign::career::ItemClass::Ammunition => {
                            let name = weapon_label(item.catalog_index as usize);
                            format!(
                                "{name}{}",
                                if item.class == mercs_campaign::career::ItemClass::Ammunition {
                                    " ammo"
                                } else {
                                    ""
                                }
                            )
                        }
                        mercs_campaign::career::ItemClass::Equipment => match item.catalog_index {
                            1 => "Single heat sink",
                            2 => "Double heat sink",
                            3 => "Upgrade heat sinks",
                            4 => "Downgrade heat sinks",
                            5 => "CASE",
                            6 => "Jump jet",
                            7 => "Ferro-fibrous armour",
                            8 => "Endo steel",
                            10 => "MASC",
                            _ => "Refit action",
                        }
                        .into(),
                    };
                    let figures = match item.class {
                        mercs_campaign::career::ItemClass::Weapon
                        | mercs_campaign::career::ItemClass::Ammunition => {
                            mercs_campaign::catalog::SHELL_WEAPONS
                                .get(item.catalog_index as usize)
                                .map_or_else(String::new, |row| {
                                    let ammo =
                                        item.class == mercs_campaign::career::ItemClass::Ammunition;
                                    format!(
                                        "{} · {} crit · {}",
                                        super::mechlab_equipment::technology(row),
                                        if ammo { 1 } else { row.critical_slots },
                                        super::mechlab_equipment::tons(if ammo {
                                            100
                                        } else {
                                            row.mass
                                        })
                                    )
                                })
                        }
                        mercs_campaign::career::ItemClass::Equipment => String::new(),
                    };
                    let worth = (used_up && super::stock::worth_tells(&draft.inventory, item))
                        .then(|| format!("worth {}", mercs_campaign::debrief::grouped(item.value)));
                    let detail = [
                        damaged.then(|| "Damaged".to_owned()),
                        Some(figures).filter(|figures| !figures.is_empty()),
                        worth,
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");
                    let Placement {
                        section_refusals,
                        place_detail,
                        destinations,
                    } = place_everywhere(&bare, item, view.selected_section);
                    LabInventoryLine {
                        index,
                        quantity: if used_up { row.count } else { 1 },
                        label,
                        detail,
                        ammunition,
                        damaged,
                        category: if item.class == mercs_campaign::career::ItemClass::Equipment {
                            LabCategory::Equipment
                        } else {
                            weapon_category(item.catalog_index as usize)
                        },
                        draggable: item.class != mercs_campaign::career::ItemClass::Equipment
                            || matches!(item.catalog_index, 1 | 2 | 5 | 6 | 10),
                        section_refusals,
                        destinations,
                        slots: lab::slot_cost(item),
                        place_refusal: section_refusals[view.selected_section],
                        place_detail,
                    }
                })
                .collect();
        }
        if let (Some(career), Some(contract)) = (&self.career, &self.contract) {
            if career.mode == Mode::MercenaryCommander {
                let offered = &contract.offered.items;
                for row in super::stock::copies(offered, super::stock::same_copy) {
                    let (index, item) = (row.last, &offered[row.last]);
                    if item.class != mercs_campaign::career::ItemClass::Equipment {
                        continue;
                    }
                    let Some(label) = refit_name(item.catalog_index) else {
                        continue;
                    };
                    let refusal = if view.pending {
                        Some("Accept or discard the current work before buying a kit.")
                    } else {
                        lab::store_buy(&mut career.clone(), &mut contract.offered.clone(), index)
                            .err()
                            .map(kit_refusal)
                    };
                    view.refit_offers.push(LabRefitOffer {
                        index,
                        quantity: row.count,
                        label,
                        price: item.value,
                        refusal,
                    });
                }
            }
        }
        if let Some(reason) = self.customise_refusal() {
            view.edit_refusal = Some(reason);
            view.groups_only = self.groups_only();
            // Groups alone are pending: their ACCEPT is open, and free.
            view.accept_refusal = if view.groups_only && view.pending {
                view.accept = lab::Accept::Committed { cost: 0 };
                view.charge = 0;
                view.balance_after = view.balance;
                None
            } else {
                Some(reason)
            };
            view.allowance_refusals = [Some(reason); 2];
            view.fill_refusal = Some(reason);
            view.movement_refusals = [Some(reason); 2];
            view.engine_refusal = Some(reason.into());
            view.sink_refusal = Some(reason);
            view.armour_refusal = Some(reason.into());
            view.structure_refusal = Some(reason.into());
            view.assignment_refusal = Some(reason);
            for section in &mut view.sections {
                section.armour_refusals = [Some(reason); 4];
                for critical in &mut section.criticals {
                    critical.remove_refusal = Some(reason);
                }
            }
            for item in &mut view.inventory {
                item.draggable = false;
                item.section_refusals = [Some(reason); 8];
                item.place_refusal = Some(reason);
                item.place_detail = Some(reason.into());
                item.destinations.clear();
            }
        }
        if self.service_refusal(Service::EquipmentMarket).is_some() {
            view.refit_offers.clear();
        }
        view
    }

    fn build_mechlab_view(
        &self,
        source: &impl ResourceSource,
        working: Option<&Mech>,
        section: usize,
    ) -> MechLabView {
        let Some(career) = &self.career else {
            return MechLabView::default();
        };
        let mut view = MechLabView {
            mechs: career
                .hangar
                .iter()
                .map(|m| self.mech_line(m, source))
                .collect(),
            selected: self
                .selection
                .mech
                .min(career.hangar.len().saturating_sub(1)),
            balance: career.balance,
            shows_balance: career.mode == Mode::MercenaryCommander,
            balance_after: career.balance,
            ..MechLabView::default()
        };
        let Some(baseline) = career.hangar.get(view.selected) else {
            return view;
        };
        let working = working.unwrap_or(baseline);
        let config = &working.config;
        let reference = super::repair::reference(baseline, source);
        view.focus = Some(self.mech_line(working, source));
        let shared_groups = self.coop_lab.is_some()
            || self.design_lab.is_some()
            || self.ruleset.rules.group_keys == mercs_campaign::ruleset::GroupKeys::Shared;
        view.weapons = config
            .weapons
            .iter()
            .enumerate()
            .map(|(index, weapon)| LabWeaponLine {
                index,
                label: format!(
                    "{} #{}",
                    weapon_label(weapon.weapon_class as usize),
                    weapon.instance
                ),
                technology: technology_at(weapon.weapon_class as usize),
                category: weapon_category(weapon.weapon_class as usize),
                damaged: u16::try_from(weapon.equipment_code)
                    .is_ok_and(|code| working.damaged_parts.contains(&code)),
                group: weapon.constructor_selector() as usize,
                // Where the rules read one group a weapon, that one: a set
                // an Enhanced flight left is kept, and not shown as flown.
                groups: if shared_groups {
                    working.weapon_set(index)
                } else {
                    one_group_set(weapon.constructor_selector())
                },
            })
            .collect();
        view.group_fire = working.group_fire;
        view.shared_groups = shared_groups;
        view.fire_modes = if self.coop_lab.is_some() {
            LabFireModes::CoOp
        } else if matches!(
            self.ruleset.rules.group_keys,
            mercs_campaign::ruleset::GroupKeys::Groups
                | mercs_campaign::ruleset::GroupKeys::Together
                | mercs_campaign::ruleset::GroupKeys::Shared
        ) {
            LabFireModes::Flown
        } else {
            LabFireModes::OneToggle
        };
        if career.mode == Mode::Mercenary {
            view.cost_note = "Mercenary mode: customisation is free. Tonnage limits still apply.";
        }
        if self.design_lab.is_some() {
            view.cost_note = "Working copy: customisation is free. Tonnage limits still apply.";
        }
        // A destroyed fixed component holds its slot (item 55): its line
        // carries the component, lost, so no count reads the slot free.
        let held = lab::held_for_repair(working);
        view.sections = config
            .pieces
            .iter()
            .take(8)
            .enumerate()
            .map(|(index, piece)| {
                let held = held[index];
                let before = baseline.config.pieces.get(index);
                let authored = reference.as_ref().and_then(|m| m.pieces.get(index));
                let hurt = super::repair::damaged_part_in(baseline, index);
                LabSection {
                    index,
                    name: SECTION_NAMES[index],
                    front: piece.armor,
                    rear: piece.rear_armor,
                    internal: piece.internal,
                    baseline_front: before.map_or(0, |p| p.armor),
                    baseline_rear: before.map_or(0, |p| p.rear_armor),
                    damaged: hurt
                        || before.zip(authored).is_some_and(|(p, r)| {
                            p.armor < r.armor
                                || p.rear_armor < r.rear_armor
                                || p.internal < r.internal
                                || p.active_critical_slots()
                                    .iter()
                                    .zip(r.active_critical_slots().iter().copied())
                                    .any(|(&live, wanted)| wanted != 0 && live != wanted)
                        }),
                    destroyed: before
                        .is_some_and(|p| p.internal <= 0 && p.armor <= 0 && p.rear_armor <= 0),
                    wear: before.zip(authored).map_or(0, |(p, r)| {
                        let destroyed = p.internal <= 0 && p.armor <= 0 && p.rear_armor <= 0;
                        let wear = super::section_wear(
                            [p.armor, p.rear_armor, p.internal],
                            [r.armor, r.rear_armor, r.internal],
                            destroyed,
                        );
                        let lost_equipment = p
                            .active_critical_slots()
                            .iter()
                            .zip(r.active_critical_slots().iter().copied())
                            .any(|(&live, wanted)| wanted != 0 && live != wanted);
                        if lost_equipment || hurt {
                            wear.max(CRITICALS_ONLY_WEAR)
                        } else {
                            wear
                        }
                    }),
                    criticals: piece
                        .critical_slots
                        .iter()
                        .enumerate()
                        .map(|(slot, &code)| {
                            // What stood here and is lost, with the
                            // configuration its code is read in.
                            let lost = held[slot].map(|lost| (lost, config)).or_else(|| {
                                authored
                                    .map(|p| p.critical_slots[slot])
                                    .filter(|&lost| {
                                        lost != 0
                                            && code == 0
                                            && before.is_some_and(|p| p.critical_slots[slot] == 0)
                                    })
                                    .zip(reference.as_ref())
                            });
                            let (shown, read_in) = lost.unwrap_or((code, config));
                            CriticalLine {
                                slot,
                                code: held[slot].unwrap_or(code),
                                technology: critical_weapon(shown, read_in).and_then(technology_at),
                                label: if lost.is_some() {
                                    format!("Lost {} (repair)", critical_label(shown, read_in))
                                } else if lab::switch_reserved(code) {
                                    if i32::from(code) / 50 == lab::ALTERNATE_STRUCTURE_FAMILY / 50
                                    {
                                        "Endo steel".into()
                                    } else {
                                        "Ferro-fibrous armour".into()
                                    }
                                } else {
                                    critical_label(code, config)
                                },
                                category: critical_weapon(code, config)
                                    .map_or(LabCategory::Equipment, weapon_category),
                                active: slot < piece.active_critical_slots().len(),
                                changed: before.is_none_or(|p| p.critical_slots[slot] != code),
                                damaged: code != 0 && working.damaged_parts.contains(&code),
                                remove_refusal: None,
                                reserved: held[slot].is_none() && lab::switch_reserved(code),
                            }
                        })
                        .collect(),
                    armour_max: lab::armour_ceiling(config.tonnage, index).unwrap_or(0),
                    armour_refusals: [None; 4],
                }
            })
            .collect();
        view.selected_section = section.min(view.sections.len().saturating_sub(1));
        let tonnage = lab::tonnage(config, working.technology_base);
        view.tonnage_terms = tonnage.terms().to_vec();
        view.consumed = tonnage.consumed();
        view.capacity = config.tonnage.wrapping_mul(100);
        view.remaining = view.capacity.wrapping_sub(view.consumed);
        view.engine_rating = lab::engine_rating(config);
        view.movement = config.movement;
        view.alternate_engine = lab::has_alternate_engine(config);
        view.pending = working.pending_change;
        view.preview_cost = lab::customisation_cost(config, &baseline.config);
        view.accept = lab::accept(
            config,
            &baseline.config,
            view.pending,
            view.consumed,
            career.balance,
            career.mode,
        );
        view.charge = match view.accept {
            lab::Accept::Committed { cost } | lab::Accept::Unaffordable { cost } => cost,
            _ if career.mode == Mode::MercenaryCommander => view.preview_cost,
            _ => 0,
        };
        view.balance_after = view.balance.wrapping_sub(view.charge);
        view.accept_refusal = match view.accept {
            lab::Accept::OverTonnage => {
                Some("Over chassis tonnage. Remove weight before accepting.")
            }
            lab::Accept::Unaffordable { .. } => {
                Some("The balance will not cover this work. Undo or keep editing.")
            }
            _ => None,
        };
        view
    }
}

/// The most edits one co-op refit or stored design carries
/// (`mercs_net::coop::MAX_EDITS`).
const SENT_EDITS: usize = 512;

impl Shell {
    pub(super) fn begin_mechlab(&mut self) {
        if self.lab_working.is_some() {
            return;
        }
        if let Some(career) = &self.career {
            self.selection.mech = self
                .selection
                .mech
                .min(career.hangar.len().saturating_sub(1));
            if let Some(mech) = career.hangar.get(self.selection.mech) {
                self.lab_edits.clear();
                let working = lab::WorkingCopy::new(mech, &career.inventory, career.mode);
                // A design's working copy: its heat sinks' kind is the
                // lab's switch (ADR 0285).
                self.lab_working = Some(if self.design_lab.is_some() {
                    working.for_a_design()
                } else {
                    working
                });
                self.lab_working.as_mut().unwrap().trim_cursor = self.lab_trim_cursor;
            }
        }
    }

    pub(super) fn lab_blocks_navigation(&mut self) -> bool {
        if self.repair_blocks_navigation() {
            return true;
        }
        if self
            .lab_working
            .as_ref()
            .is_some_and(|d| d.mech.pending_change)
        {
            self.notice = Some(
                "Accept the MechLab work or discard it before leaving. Your edits are still here."
                    .into(),
            );
            true
        } else {
            self.lab_working = None;
            false
        }
    }

    pub fn select_lab_section(&mut self, section: usize) -> Effect {
        self.lab_section = section.min(7);
        Effect::None
    }

    /// Why a refit cannot be made now: the deployment's rule, or in a co-op
    /// player's lab the commander's ([`super::coop::CoopLab::groups_only`]).
    #[must_use]
    pub fn customise_refusal(&self) -> Option<&'static str> {
        if self.coop_lab.as_ref().is_some_and(|lab| lab.groups_only) {
            return Some(super::coop::REFITS_SHUT);
        }
        self.service_refusal(Service::Customise)
    }

    /// **The refit is shut and the weapon groups are not**: a Commander's
    /// lab between the missions of a contract. The two edits cost and weigh
    /// nothing. Classic's careers too (the owner, 23 December 2026): the
    /// groups are OpenMercs's own panel, the shut refit the original's.
    #[must_use]
    pub fn groups_only(&self) -> bool {
        self.customise_refusal().is_some()
    }

    /// **An edit on the working copy**, recorded when it is made (the
    /// record a co-op Mechlab sends: C12f).
    pub(super) fn mutate_lab(&mut self, edit: mercs_campaign::coop::LabEdit) -> Effect {
        if let Some(reason) = self.customise_refusal()
            && !(edit.sets_groups() && self.groups_only())
        {
            return self.refuse(reason);
        }
        if self.screen != Screen::MechLab {
            return self.refuse("Open the MechLab first.");
        }
        self.begin_mechlab();
        let Some(working) = &mut self.lab_working else {
            return self.refuse("There is no owned Mech to customise.");
        };
        match edit.apply(working) {
            Ok(()) => {
                self.lab_edits.push(edit);
                self.lab_trim_cursor = working.trim_cursor;
                self.notice = None;
                Effect::None
            }
            Err(why) => {
                let words = self.players_words(why).map(str::to_owned);
                self.refuse(words.unwrap_or_else(|| why.detail()))
            }
        }
    }

    /// What a co-op player's lab says of a refusal in place of the
    /// commander's words: a full hold is one he can neither see nor empty.
    fn players_words(&self, why: lab::EditRefusal) -> Option<&'static str> {
        (self.coop_lab.is_some() && why == lab::EditRefusal::Capacity)
            .then_some(super::coop::HOLD_FULL)
    }

    pub fn lab_armour(&mut self, section: usize, side: lab::ArmourSide, delta: i32) -> Effect {
        self.mutate_lab(LabEdit::Armour {
            section,
            side,
            delta,
        })
    }
    pub fn lab_armour_allowance(&mut self, delta: i32) -> Effect {
        self.mutate_lab(LabEdit::ArmourAllowance { delta })
    }

    /// **ALLOCATE REMAINING**: all the armour the Mech can still take, on
    /// its front, in one press ([`lab::WorkingCopy::fill_armour`]). All of
    /// it or none, and recorded as the armour edits it is made of, which a
    /// co-op refit and a design hold already.
    pub fn lab_fill_armour(&mut self) -> Effect {
        if let Some(reason) = self.customise_refusal() {
            return self.refuse(reason);
        }
        if self.screen != Screen::MechLab {
            return self.refuse("Open the MechLab first.");
        }
        self.begin_mechlab();
        let Some(working) = &self.lab_working else {
            return self.refuse("There is no owned Mech to customise.");
        };
        let edits = match working.fill_armour() {
            Ok(edits) => edits,
            Err(why) => return self.refuse(why.message()),
        };
        // What a refit sent to a commander, or a stored design, may hold.
        let sent = self.coop_lab.is_some() || self.design_lab.is_some();
        if sent && self.lab_edits.len() + edits.len() > SENT_EDITS {
            return self.refuse("This refit holds too many changes. Accept or discard it first.");
        }
        let mut next = working.clone();
        for edit in &edits {
            if let Err(why) = edit.apply(&mut next) {
                return self.refuse(why.detail());
            }
        }
        self.lab_trim_cursor = next.trim_cursor;
        self.lab_working = Some(next);
        self.lab_edits.extend(edits);
        self.notice = None;
        Effect::None
    }

    pub fn lab_movement(&mut self, movement: i32) -> Effect {
        self.mutate_lab(LabEdit::Movement { movement })
    }
    pub fn lab_remove(&mut self, section: usize, slot: usize) -> Effect {
        self.mutate_lab(LabEdit::Remove { section, slot })
    }
    pub fn lab_place(&mut self, inventory: usize, section: usize) -> Effect {
        self.mutate_lab(LabEdit::Place {
            inventory_index: inventory,
            section,
        })
    }
    pub fn lab_assign_refit(&mut self, section: usize) -> Effect {
        self.mutate_lab(LabEdit::AssignRefit { section })
    }
    pub fn lab_engine_type(&mut self, alternate: bool) -> Effect {
        self.mutate_lab(LabEdit::AlternateEngine { alternate })
    }

    /// **The heat sinks' kind set by the switch of a design's lab** (ADR
    /// 0285): every fitted sink comes off, back to the lab's stock. A
    /// career's lab refuses it and names the kit.
    pub fn lab_heat_sinks(&mut self, double: bool) -> Effect {
        self.mutate_lab(LabEdit::HeatSinks { double })
    }

    /// **The armour set by the switch of a design's lab** (ADR 0286):
    /// ferro-fibrous (`true`) or standard, its criticals placed or cleared
    /// in one edit. A career's lab refuses it and names the kit.
    pub fn lab_ferro_fibrous(&mut self, on: bool) -> Effect {
        self.mutate_lab(LabEdit::FerroFibrous { on })
    }

    /// **The internal structure set by the switch of a design's lab** (ADR
    /// 0286): endo steel (`true`) or standard.
    pub fn lab_endo_steel(&mut self, on: bool) -> Effect {
        self.mutate_lab(LabEdit::EndoSteel { on })
    }

    /// **A fitted weapon put in a weapon group** (tester feedback item
    /// 23): `weapon` as [`LabWeaponLine::index`] names it, `group` from
    /// zero. Part of the working copy: ACCEPT keeps it with the Mech,
    /// DISCARD drops it. It costs nothing.
    pub fn lab_weapon_group(&mut self, weapon: usize, group: usize) -> Effect {
        self.mutate_lab(LabEdit::WeaponGroup { weapon, group })
    }

    /// **A weapon group's fire mode** (item 23): group fire or chain fire,
    /// as the Mech will launch. A co-op player's lab offers it too (item
    /// 32): the edit goes to the commander with the refit (wire kind 8).
    pub fn lab_group_fire(&mut self, group: usize, group_fire: bool) -> Effect {
        self.mutate_lab(LabEdit::GroupFire { group, group_fire })
    }

    /// **A fitted weapon's groups, several or none** (tester feedback item
    /// 29): `weapon` as [`LabWeaponLine::index`] names it, `set` a bit a
    /// group. A co-op player's lab sends it with the refit (wire kind 9).
    pub fn lab_weapon_groups(&mut self, weapon: usize, set: u8) -> Effect {
        self.mutate_lab(LabEdit::WeaponGroups { weapon, set })
    }

    /// A kit purchase is a store transaction, completed before starting a refit.
    /// It cannot spend funds or change stock underneath an existing draft.
    pub fn buy_lab_refit(&mut self, index: usize) -> Effect {
        if !self.require_service(Service::EquipmentMarket) {
            return Effect::None;
        }
        if self.screen != Screen::MechLab {
            return self.refuse("Open the MechLab first.");
        }
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return self.refuse("No contract is open.");
        };
        if career.mode != Mode::MercenaryCommander {
            return self.refuse("Kit purchases are unavailable in Mercenary mode.");
        }
        if !contract.offered.items.get(index).is_some_and(|i| {
            i.class == mercs_campaign::career::ItemClass::Equipment
                && refit_name(i.catalog_index).is_some()
        }) {
            return self.refuse("This refit kit is not offered.");
        }
        match lab::store_buy(career, &mut contract.offered, index) {
            Ok(receipt) => {
                self.lab_working = None;
                self.begin_mechlab();
                self.notice = Some(format!(
                    "Refit kit purchased: {} C-bills. Fitting is charged separately on accept.",
                    -receipt.balance_delta
                ));
                Effect::None
            }
            Err(why) => self.refuse(kit_refusal(why)),
        }
    }

    /// Back to the lab's owned-Mech list. Pending work refuses, as leaving
    /// the lab does; otherwise the untouched working copy is rebuilt.
    pub fn return_to_lab_list(&mut self) -> Effect {
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        self.lab_choosing = true;
        self.begin_mechlab();
        Effect::None
    }

    /// Choose a Mech from the lab's list and open it for refit.
    /// **Mend a career saved before salvaged Mechs kept their fixed
    /// components** (tester feedback item 55), once for each career loaded:
    /// each hangar Mech is matched to its chassis's archive configuration
    /// (its own name first, then the chassis's `00` to `09`, the first
    /// whose fixed components agree with the ones it holds) and given back
    /// the life support, sensors, cockpit and actuators it lost track of; a
    /// part fitted into their slots returns to the inventory
    /// ([`lab::restore_fixed_components`]). Returns the slots restored.
    pub fn mend_fixed_components(&mut self, source: &impl ResourceSource) -> usize {
        if !std::mem::take(&mut self.fixed_components_due) {
            return 0;
        }
        let Some(career) = &mut self.career else {
            return 0;
        };
        let mut restored = 0;
        let mut returned = Vec::new();
        for mech in &mut career.hangar {
            let key = mech.chassis_key.clone();
            let names = std::iter::once(mech.designation.clone())
                .chain((0..10).map(move |n| format!("{key}{n:02}STD")));
            for name in names {
                let Some(stock) = source.mek(&name) else {
                    continue;
                };
                if let Some((slots, parts)) = lab::restore_fixed_components(mech, &stock) {
                    if slots > 0 {
                        eprintln!(
                            "career: {} had {slots} fixed slots restored from {name}, {} parts returned",
                            mech.config.display_name,
                            parts.len()
                        );
                    }
                    restored += slots;
                    returned.extend(parts);
                    break;
                }
            }
        }
        career.inventory.extend(returned);
        restored
    }

    pub fn choose_lab_mech(&mut self, index: usize) -> Effect {
        let effect = self.select_mech(index);
        if self.screen == Screen::MechLab && self.selection.mech == index {
            self.lab_choosing = false;
        }
        effect
    }

    /// The hangar's VIEW IN MECHLAB: the selected owned Mech's lab, without
    /// the list. The tab's own gates and refusals apply.
    pub fn view_in_mechlab(&mut self, index: usize) -> Effect {
        let effect = self.select_mech(index);
        if self.selection.mech != index {
            return effect;
        }
        let effect = self.select_tab(Tab::MechLab);
        if self.screen == Screen::MechLab {
            self.lab_choosing = false;
        }
        effect
    }

    /// DISCARD & RETURN: the working copy goes, pending edits and all, and
    /// the lab returns to its owned-Mech list, the tab's own top level, with
    /// an untouched copy rebuilt as [`Self::return_to_lab_list`] leaves it.
    /// That list is the owner's call (2026-09-24); it used to leave for the
    /// Starport. Called from anywhere but the lab, it still does.
    pub fn discard_mechlab(&mut self) -> Effect {
        self.lab_working = None;
        self.notice = None;
        if self.screen == Screen::MechLab {
            self.lab_choosing = true;
            self.begin_mechlab();
        } else {
            self.screen = Screen::Bridge;
        }
        Effect::None
    }

    /// The ACCEPT button is the confirmation. On either veto the draft stays
    /// intact; DISCARD supplies the unaffordable gate's undo-and-leave choice.
    pub fn accept_mechlab(&mut self) -> Effect {
        let shut = self.customise_refusal();
        let groups_only = self.groups_only();
        if let Some(reason) = shut
            && !(groups_only
                && self
                    .lab_working
                    .as_ref()
                    .is_some_and(|d| d.mech.pending_change))
        {
            return self.refuse(reason);
        }
        if self.coop_lab.is_some() {
            return self.accept_coop_lab();
        }
        // A design's working copy: the frame's APPLY, taken by the client.
        if self.design_lab.is_some() {
            if self
                .lab_working
                .as_ref()
                .is_some_and(|d| d.distribution.is_some())
            {
                return self.refuse(lab::EditRefusal::IncompleteRefit.message());
            }
            self.ask_design_lab(super::design_lab::DesignAsk::Apply);
            return Effect::None;
        }
        let (Some(career), Some(draft)) = (&mut self.career, &self.lab_working) else {
            return self.refuse("There is no working Mech.");
        };
        if draft.distribution.is_some() {
            return self.refuse(lab::EditRefusal::IncompleteRefit.message());
        }
        let Some(owned) = career.hangar.get_mut(self.selection.mech) else {
            return self.refuse("The working Mech is no longer owned.");
        };
        if owned.identity != draft.mech.identity {
            return self.refuse("The selected Mech changed. Discard this working copy.");
        }
        if groups_only {
            // The draft holds groups alone: no other edit was taken.
            lab::commit_groups(owned, &draft.mech);
            self.lab_working = None;
            self.screen = Screen::Bridge;
            self.notice = Some("Weapon groups accepted.".into());
            return Effect::None;
        }
        let decision = lab::commit(owned, &draft.mech, &mut career.balance, career.mode);
        match decision {
            lab::Accept::Committed { cost } => {
                career.inventory.clone_from(&draft.inventory);
                self.lab_working = None;
                self.screen = Screen::Bridge;
                if career.mode == Mode::MercenaryCommander {
                    self.notice = Some(format!(
                        "Customisation accepted: {} C-bills.",
                        mercs_campaign::debrief::grouped(cost)
                    ));
                }
                Effect::None
            }
            // Nothing to take: leave as a committed accept does.
            lab::Accept::NothingPending => {
                self.lab_working = None;
                self.notice = None;
                self.screen = Screen::Bridge;
                Effect::None
            }
            lab::Accept::OverTonnage => {
                self.refuse("Over chassis tonnage. Remove weight before accepting.")
            }
            lab::Accept::Unaffordable { .. } => self.refuse(
                "The balance will not cover this work. Discard to undo and leave, or keep editing.",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{NoSource, bay};
    use super::*;

    #[test]
    fn the_tab_opens_the_owned_list_and_the_hangar_opens_the_lab_directly() {
        let mut shell = bay(20_000_000, 2);
        shell.buy_mech(0);
        shell.buy_mech(0);
        assert_eq!(shell.career.as_ref().unwrap().hangar.len(), 2);
        let before = shell.career.clone();

        shell.select_tab(Tab::MechLab);
        assert_eq!(shell.screen, Screen::MechLab);
        assert!(shell.mechlab_view(&NoSource).choosing);
        shell.choose_lab_mech(1);
        let view = shell.mechlab_view(&NoSource);
        assert!(!view.choosing);
        assert_eq!(view.selected, 1);

        // Pending work keeps the lab open, from its button and from the tab.
        shell.lab_working.as_mut().unwrap().mech.pending_change = true;
        shell.return_to_lab_list();
        assert!(!shell.mechlab_view(&NoSource).choosing);
        assert!(shell.notice.is_some());
        shell.select_tab(Tab::MechLab);
        assert!(!shell.mechlab_view(&NoSource).choosing);
        shell.lab_working.as_mut().unwrap().mech.pending_change = false;
        shell.select_tab(Tab::MechLab);
        assert!(shell.mechlab_view(&NoSource).choosing);
        assert!(shell.lab_working.is_some(), "the list keeps a working copy");

        shell.select_tab(Tab::Hangar);
        shell.view_in_mechlab(0);
        assert_eq!(shell.screen, Screen::MechLab);
        let view = shell.mechlab_view(&NoSource);
        assert!(!view.choosing);
        assert_eq!(view.selected, 0);
        assert_eq!(shell.career, before, "choosing never transacts");
    }

    /// **DISCARD & RETURN goes back to the lab's owned list**, not the
    /// Starport (the owner, 2026-09-24), with the edits gone and nothing
    /// transacted, from a Mech chosen in the lab or opened from the hangar.
    #[test]
    fn discard_returns_to_the_owned_list_with_the_edits_gone() {
        let mut shell = bay(20_000_000, 2);
        shell.buy_mech(0);
        shell.buy_mech(0);
        let before = shell.career.clone();

        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(1);
        shell.lab_working.as_mut().unwrap().mech.pending_change = true;
        shell.discard_mechlab();
        assert_eq!(shell.screen, Screen::MechLab);
        let view = shell.mechlab_view(&NoSource);
        assert!(view.choosing, "the owned list");
        assert!(
            !shell.lab_working.as_ref().unwrap().mech.pending_change,
            "an untouched copy"
        );
        assert_eq!(shell.career, before);

        shell.select_tab(Tab::Hangar);
        shell.view_in_mechlab(0);
        shell.discard_mechlab();
        assert_eq!(shell.screen, Screen::MechLab);
        assert!(shell.mechlab_view(&NoSource).choosing);
        assert_eq!(shell.career, before);
    }

    /// Each section's count of `code` on the career's first Mech.
    fn kind_per_section(shell: &Shell, code: u16) -> Vec<usize> {
        shell.career.as_ref().unwrap().hangar[0]
            .config
            .pieces
            .iter()
            .map(|p| {
                p.active_critical_slots()
                    .iter()
                    .filter(|c| **c == code)
                    .count()
            })
            .collect()
    }

    /// A career saved by the build before ADR 0295, installed as a load.
    fn loaded(bytes: &[u8]) -> Shell {
        let mut shell = Shell::new(SaveStore::new(
            std::env::temp_dir().join(format!("mercs-0295-{}", std::process::id())),
        ));
        shell.install(mercs_campaign::save::decode(bytes).unwrap());
        shell
    }

    /// **A career saved with endo steel placed by hand** (by the build
    /// before ADR 0295: eleven criticals in the left torso and three in
    /// the right, where that lab refused the XL engine, "Left 0 free")
    /// loads with them where they were; in its lab they are reserved slots
    /// that make way, so the XL engine fits.
    #[test]
    fn a_career_saved_with_slots_placed_by_hand_keeps_them_and_they_make_way() {
        let mut shell = loaded(include_bytes!(
            "../../tests/fixtures/endo-placed-by-hand.mercs"
        ));
        assert_eq!(kind_per_section(&shell, 9000), [0, 11, 0, 3, 0, 0, 0, 0]);
        let saved = shell.career.clone();
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(0);
        let view = shell.mechlab_view(&NoSource);
        assert!(
            view.sections[1]
                .criticals
                .iter()
                .filter(|c| c.reserved)
                .count()
                == 11,
            "shown as reserved slots"
        );
        assert_eq!(view.engine_refusal, None, "the XL engine fits");
        shell.lab_engine_type(true);
        let working = &shell.lab_working.as_ref().unwrap().mech;
        assert!(
            lab::has_alternate_engine(&working.config),
            "{:?}",
            shell.notice
        );
        let endo: usize = working
            .config
            .pieces
            .iter()
            .map(|p| {
                p.active_critical_slots()
                    .iter()
                    .filter(|c| **c == 9000)
                    .count()
            })
            .sum();
        assert_eq!(endo, 14, "every slot kept");
        shell.discard_mechlab();
        assert_eq!(shell.career, saved, "the save itself untouched");
    }

    /// **A career saved with a kit caught mid-assignment** (five of
    /// ferro-fibrous armour's fourteen criticals placed, the kit still in
    /// the stock, as the original's live record holds one) loads with the
    /// reservation finished by the order and the kit taken, as the last
    /// assignment took it: nothing lost, and its lab opens sound.
    #[test]
    fn a_career_saved_mid_assignment_loads_with_the_reservation_finished() {
        let file = mercs_campaign::save::decode(include_bytes!(
            "../../tests/fixtures/ferro-mid-assignment.mercs"
        ))
        .unwrap();
        let kits = |career: &mercs_campaign::career::Career| {
            career
                .inventory
                .iter()
                .filter(|i| {
                    i.class == mercs_campaign::career::ItemClass::Equipment && i.catalog_index == 7
                })
                .count()
        };
        let partial: Vec<usize> = file.career.hangar[0]
            .config
            .pieces
            .iter()
            .map(|p| {
                p.active_critical_slots()
                    .iter()
                    .filter(|c| **c == 9500)
                    .count()
            })
            .collect();
        assert_eq!(partial.iter().sum::<usize>(), 5);
        assert_eq!(kits(&file.career), 1);
        let mut shell = loaded(include_bytes!(
            "../../tests/fixtures/ferro-mid-assignment.mercs"
        ));
        let finished = kind_per_section(&shell, 9500);
        assert_eq!(finished.iter().sum::<usize>(), 14, "{finished:?}");
        assert_eq!(finished[0], 0, "never the head");
        for (now, then) in finished.iter().zip(&partial) {
            assert!(
                now >= then,
                "the placed ones stay: {finished:?} from {partial:?}"
            );
        }
        assert_eq!(kits(shell.career.as_ref().unwrap()), 0, "the kit taken");
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(0);
        let view = shell.mechlab_view(&NoSource);
        assert!(view.distribution.is_none());
        assert!(view.ferro_fibrous);
    }

    /// **A salvaged Clan Mech strips in a career, and its part fits an Inner
    /// Sphere Mech** (the owner, 19 December 2026: "We should be able to
    /// strip clan equipment from salvaged clan mechs and then add it to any
    /// other mech that the player owns"). A Timber Wolf recovered from a
    /// battle, worn and its left arm lost, owned beside the founding
    /// company's Mech in a Commander career: every fitted part but the
    /// structure comes off it, with an Inner Sphere part fitted and not
    /// accepted as well; a Clan weapon goes to the inventory as
    /// itself, named and marked Clan; it fits the Inner Sphere Mech, is
    /// accepted there, and is saved and loaded with it. A save written
    /// before this change (`MERCS_CLAN_SAVE`, optional) loads and its Clan
    /// Mech strips the same way.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn a_salvaged_clan_mech_strips_and_its_part_fits_an_inner_sphere_mech() {
        use mercs_campaign::career::{Item, ItemClass};
        use mercs_campaign::salvage::{Candidate, Recovery};
        let source =
            crate::Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let store = crate::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-clan-strip-{}", std::process::id())),
        );
        let mut shell = Shell::new(store.clone());
        shell.form.unit_name = "Clan strip".into();
        shell.form.player_name = "Kell".into();
        shell.form.mode = Mode::MercenaryCommander;
        let _ = shell.found_company(&source);
        shell.finish_cinematic();
        let stock = source.mek("tbr00std").unwrap();
        let mut sections = [[0; 3]; 8];
        for (i, (s, p)) in sections.iter_mut().zip(&stock.pieces).enumerate() {
            *s = if i == 4 {
                [0, 0, 0]
            } else {
                [p.armor / 2, p.rear_armor / 2, p.internal.max(1)]
            };
        }
        let recovered = Candidate::from_record(
            &Recovery {
                chassis: "tbr00std".into(),
                label: String::new(),
                sections,
                rolls: std::array::from_fn(|i| ((i * 37 + 11) % 100) as u16),
                gift: false,
                company: None,
                name: None,
            },
            0,
            &source,
        )
        .unwrap()
        .mech;
        assert_eq!(recovered.technology_base, 0);
        shell.career.as_mut().unwrap().balance += 100_000_000;
        let offered = &mut shell.contract.as_mut().unwrap().offered.mechs;
        offered.push(recovered);
        let at = offered.len() - 1;
        shell.screen = Screen::Hangar;
        let _ = shell.buy_mech(at);
        let hangar = &shell.career.as_ref().unwrap().hangar;
        let (inner, clan) = (
            hangar.iter().position(|m| m.technology_base == 1).unwrap(),
            hangar.iter().position(|m| m.technology_base == 0).unwrap(),
        );
        let laser = mercs_campaign::catalog::SHELL_WEAPONS
            .iter()
            .position(|w| w.name == "aimlas")
            .unwrap() as i32;
        shell.career.as_mut().unwrap().inventory.push(Item {
            class: ItemClass::Weapon,
            catalog_index: laser,
            value: 10_000,
            installed: None,
            damaged: false,
        });
        let strips = |shell: &mut Shell, index: usize, must_fit: bool| {
            shell.screen = Screen::Bridge;
            let _ = shell.select_tab(Tab::MechLab);
            let _ = shell.choose_lab_mech(index);
            // An Inner Sphere laser fitted first, and left pending.
            let inventory = &shell.lab_working.as_ref().unwrap().inventory;
            if let Some(at) = inventory
                .iter()
                .position(|i| i.class == ItemClass::Weapon && i.catalog_index == laser)
            {
                for section in 0..8 {
                    let _ = shell.lab_place(at, section);
                    if !shell.lab_edits.is_empty() {
                        break;
                    }
                }
                assert!(!must_fit || shell.lab_edits.len() == 1, "the laser fits");
            }
            let view = shell.mechlab_view(&source);
            let mut refused = Vec::new();
            for section in &view.sections {
                for critical in section.criticals.iter().filter(|c| c.active && c.code != 0) {
                    if let Some(why) = critical.remove_refusal {
                        refused.push((critical.code, why));
                    }
                }
            }
            // A kit's reserved slots come off by their row's RETURN KIT,
            // not by hand (ADR 0295): they are no part held on the Mech.
            assert!(
                refused.iter().all(|&(code, why)| {
                    ((7300..8000).contains(&code)
                        && why == "This structural critical cannot be removed.")
                        || (matches!(code / 50, 180 | 190) && why.contains("RETURN KIT"))
                }),
                "only the structure and a kit's reserved slots stay: {refused:?}"
            );
            let _ = shell.discard_mechlab();
        };
        strips(&mut shell, clan, true);
        // A Clan weapon off (the first that survived), into the inventory
        // as itself.
        let _ = shell.select_tab(Tab::MechLab);
        let _ = shell.choose_lab_mech(clan);
        let (section, slot, clan_weapon) = shell
            .mechlab_view(&source)
            .sections
            .iter()
            .find_map(|s| {
                s.criticals
                    .iter()
                    .find(|c| c.active && c.code != 0 && c.code < 7000)
                    .map(|c| (s.index, c.slot, usize::from(c.code / 100)))
            })
            .expect("a weapon survived the salvage");
        assert_eq!(
            mercs_campaign::catalog::SHELL_WEAPONS[clan_weapon].technology_base,
            0
        );
        let name = weapon_label(clan_weapon);
        let _ = shell.lab_remove(section, slot);
        let line = shell
            .mechlab_view(&source)
            .inventory
            .last()
            .cloned()
            .unwrap();
        assert_eq!(line.label, name);
        assert!(line.detail.starts_with("Clan · "), "{}", line.detail);
        let _ = shell.accept_mechlab();
        let career = shell.career.as_ref().unwrap();
        assert!(
            career
                .inventory
                .iter()
                .any(|i| i.class == ItemClass::Weapon && i.catalog_index == clan_weapon as i32),
            "stored as the Clan weapon it was"
        );
        // Fitted to the Inner Sphere Mech and accepted.
        let _ = shell.select_tab(Tab::MechLab);
        let _ = shell.choose_lab_mech(inner);
        let view = shell.mechlab_view(&source);
        let stocked = view
            .inventory
            .iter()
            .find(|l| l.label == name && l.detail.starts_with("Clan"))
            .unwrap();
        // Room first: the Inner Sphere Mech's own weapons off.
        let mut freed = 0;
        while stocked.section_refusals.iter().all(Option::is_some) || freed == 0 {
            let bench = &shell.lab_working.as_ref().unwrap().mech.config;
            let Some((s, c)) = bench.pieces.iter().enumerate().take(8).find_map(|(s, p)| {
                p.active_critical_slots()
                    .iter()
                    .position(|&c| c != 0 && c < 7000)
                    .map(|c| (s, c))
            }) else {
                break;
            };
            let _ = shell.lab_remove(s, c);
            freed += 1;
            let view = shell.mechlab_view(&source);
            let line = view
                .inventory
                .iter()
                .find(|l| l.label == name && l.detail.starts_with("Clan"))
                .unwrap();
            if let Some(section) = line.section_refusals.iter().position(Option::is_none) {
                let _ = shell.lab_place(line.index, section);
                break;
            }
        }
        assert!(
            shell
                .lab_working
                .as_ref()
                .unwrap()
                .mech
                .config
                .weapons
                .iter()
                .any(|w| w.weapon_class == clan_weapon as u32),
            "the Clan weapon is fitted to the Inner Sphere Mech"
        );
        let _ = shell.accept_mechlab();
        assert!(
            shell
                .notice
                .as_deref()
                .is_some_and(|n| n.starts_with("Customisation accepted")),
            "{:?}",
            shell.notice
        );
        let owned = &shell.career.as_ref().unwrap().hangar[inner];
        assert!(
            owned
                .config
                .weapons
                .iter()
                .any(|w| w.weapon_class == clan_weapon as u32)
        );
        // Saved and loaded with it.
        shell.set_slot_name("Clan strip");
        assert!(
            matches!(shell.save_here(), Effect::Saved(_)),
            "{:?}",
            shell.notice
        );
        let file = store.load("Clan strip").unwrap();
        assert!(
            file.career.hangar[inner]
                .config
                .weapons
                .iter()
                .any(|w| w.weapon_class == clan_weapon as u32)
        );
        // A save from before this change, if one is named.
        if let Some(path) = std::env::var_os("MERCS_CLAN_SAVE") {
            let path = std::path::PathBuf::from(path);
            let old = crate::saves::SaveStore::new(path.parent().unwrap().to_path_buf());
            let slot = path.file_stem().unwrap().to_string_lossy().into_owned();
            let file = old.load(&slot).unwrap();
            let mut loaded = Shell::new(store.clone());
            loaded.install(file);
            let hangar = &loaded.career.as_ref().unwrap().hangar;
            let clans: Vec<usize> = (0..hangar.len())
                .filter(|&i| hangar[i].technology_base == 0)
                .collect();
            assert!(!clans.is_empty(), "the old save holds a Clan Mech");
            eprintln!("old save {slot}: Clan Mechs at {clans:?}");
            // Aboard the DropShip a Commander's lab is shut, and says so on
            // every part; at a Starport the Clan Mechs strip.
            if loaded.career.as_ref().unwrap().deployment.is_deployed() {
                loaded.screen = Screen::Bridge;
                let _ = loaded.select_tab(Tab::MechLab);
                let _ = loaded.choose_lab_mech(clans[0]);
                let view = loaded.mechlab_view(&source);
                assert!(view.sections.iter().all(|s| {
                    s.criticals
                        .iter()
                        .filter(|c| c.active && c.code != 0)
                        .all(|c| c.remove_refusal.is_some_and(|why| why.contains("Starport")))
                }));
                loaded.career.as_mut().unwrap().deployment.dock();
            }
            for index in clans {
                strips(&mut loaded, index, false);
            }
        }
    }

    /// A bay with one owned Mech carrying three weapons, the last with the
    /// default selector a weapon fitted in the lab holds; its lab open.
    fn armed_lab() -> Shell {
        let mut shell = bay(20_000_000, 1);
        shell.buy_mech(0);
        shell.career.as_mut().unwrap().hangar[0].config.weapons = (1..=3)
            .map(|n| mercs_formats::mek::MekWeapon {
                equipment_code: 5600 + n,
                weapon_class: 56,
                instance: n,
                mount_metadata: if n == 3 { u32::MAX } else { 0 },
            })
            .collect();
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(0);
        shell
    }

    fn groups(view: &MechLabView) -> Vec<usize> {
        view.weapons.iter().map(|w| w.group).collect()
    }

    /// **The lab sets a Mech's weapon groups and each group's fire mode**
    /// (tester feedback item 23): each is pending work at no charge;
    /// DISCARD drops it; ACCEPT keeps it with the Mech at an unchanged
    /// balance; a weapon or a group that is not there is refused with the
    /// draft as it was.
    #[test]
    fn the_lab_sets_weapon_groups_and_fire_modes() {
        let mut shell = armed_lab();
        let before = shell.career.clone().unwrap();
        let view = shell.mechlab_view(&NoSource);
        assert_eq!(groups(&view), [0, 0, 0]);
        assert_eq!(
            view.weapons.iter().map(|w| w.index).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        assert!(view.weapons[2].label.ends_with("#3"), "{:?}", view.weapons);
        assert_eq!(view.group_fire, [false; 5]);
        assert_eq!(view.fire_modes, LabFireModes::Flown, "Enhanced's rules");
        assert_eq!(view.fire_modes.note(), None);
        assert!(!view.pending);

        shell.lab_weapon_group(2, 1);
        shell.lab_weapon_group(0, 4);
        shell.lab_group_fire(1, true);
        assert_eq!(shell.take_notice(), None);
        let view = shell.mechlab_view(&NoSource);
        assert_eq!(groups(&view), [4, 0, 1]);
        assert_eq!(view.group_fire, [false, true, false, false, false]);
        assert!(view.pending, "it is the draft's until accepted");
        assert_eq!((view.preview_cost, view.charge), (0, 0), "free");
        assert_eq!(view.accept, lab::Accept::Committed { cost: 0 });
        assert_eq!(view.accept_refusal, None);
        assert_eq!(shell.career.as_ref(), Some(&before), "nothing owned moved");

        for (weapon, group, why) in [
            (3, 0, "This weapon is no longer fitted."),
            (0, 5, "Choose a group between 1 and 5."),
        ] {
            shell.lab_weapon_group(weapon, group);
            assert_eq!(shell.take_notice().as_deref(), Some(why));
        }
        shell.lab_group_fire(5, true);
        assert_eq!(
            shell.take_notice().as_deref(),
            Some("Choose a group between 1 and 5.")
        );
        assert_eq!(
            shell.mechlab_view(&NoSource),
            view,
            "a refusal changes nothing"
        );

        // DISCARD & RETURN: the groups and the mode go with the draft.
        shell.discard_mechlab();
        assert_eq!(shell.career.as_ref(), Some(&before));
        shell.choose_lab_mech(0);
        let view = shell.mechlab_view(&NoSource);
        assert_eq!(
            (groups(&view), view.group_fire),
            (vec![0, 0, 0], [false; 5])
        );

        // ACCEPT: kept with the Mech, nothing charged.
        shell.lab_weapon_group(2, 1);
        shell.lab_group_fire(1, true);
        shell.lab_group_fire(3, true);
        shell.lab_group_fire(3, false);
        shell.accept_mechlab();
        assert_eq!(shell.screen, Screen::Bridge);
        assert_eq!(
            shell.take_notice().as_deref(),
            Some("Customisation accepted: 0 C-bills.")
        );
        let career = shell.career.as_ref().unwrap();
        assert_eq!(career.balance, before.balance);
        let owned = &career.hangar[0];
        assert_eq!(owned.config.weapons[2].constructor_selector(), 1);
        assert_eq!(owned.config.weapons[2].mount_metadata, 0xffff_f1ff);
        assert_eq!(owned.group_fire, [false, true, false, false, false]);
        assert!(!owned.pending_change);
        // Opened again, the lab shows what was accepted, nothing pending.
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(0);
        let view = shell.mechlab_view(&NoSource);
        assert_eq!(groups(&view), [0, 0, 1]);
        assert_eq!(view.group_fire, [false, true, false, false, false]);
        assert!(!view.pending);
    }

    /// **A weapon in several groups or none, set in the lab** (tester
    /// feedback item 29): under Enhanced's rules the grid is one of toggles
    /// (`lab_weapon_groups`), each a free pending edit; ACCEPT keeps the sets
    /// with the Mech, the save reads them back and the launch carries them.
    /// Under Classic's the grid takes one group a weapon and says why.
    #[test]
    fn the_lab_sets_a_weapon_in_several_groups_or_none() {
        let mut shell = armed_lab();
        let view = shell.mechlab_view(&NoSource);
        assert!(view.shared_groups, "Enhanced's rules");
        assert_eq!(
            view.weapons.iter().map(|w| w.groups).collect::<Vec<_>>(),
            [0b1, 0b1, 0b1]
        );
        shell.lab_weapon_groups(0, 0b101);
        shell.lab_weapon_groups(1, 0);
        assert_eq!(shell.take_notice(), None);
        let view = shell.mechlab_view(&NoSource);
        assert_eq!(
            view.weapons.iter().map(|w| w.groups).collect::<Vec<_>>(),
            [0b101, 0, 0b1]
        );
        assert!(view.weapons[0].in_group(2) && !view.weapons[1].in_group(0));
        assert!(view.pending);
        assert_eq!((view.preview_cost, view.charge), (0, 0), "free");
        shell.lab_weapon_groups(0, 0b10_0000);
        assert_eq!(
            shell.take_notice().as_deref(),
            Some("Choose a group between 1 and 5.")
        );
        shell.accept_mechlab();
        let owned = shell.career.as_ref().unwrap().hangar[0].clone();
        assert_eq!(
            (
                owned.weapon_set(0),
                owned.weapon_set(1),
                owned.weapon_set(2)
            ),
            (0b101, 0, 0b1)
        );
        let file = mercs_campaign::save::SaveFile::new(
            shell.career.clone().unwrap(),
            shell.ruleset,
            shell.contract.clone(),
        );
        let loaded =
            mercs_campaign::save::decode(&mercs_campaign::save::encode(&file)).expect("it loads");
        assert_eq!(loaded.career.hangar[0].weapon_sets, owned.weapon_sets);

        // Classic: one group a weapon, and the lab says why.
        let mut classic = armed_lab();
        classic.ruleset = Ruleset::CLASSIC;
        let view = classic.mechlab_view(&NoSource);
        assert!(!view.shared_groups);
        assert!(ONE_GROUP_NOTE.contains("one group"));
    }

    /// **Aboard, a Commander's lab sets weapon groups and nothing else**:
    /// between the missions of a contract the refit is shut, as the
    /// original's, but a weapon's groups and a group's fire mode cost and
    /// weigh nothing, so both edits and their ACCEPT are taken. The accept
    /// moves the groups alone: no charge, no mark of a refit, no repair
    /// target, and no tonnage gate.
    #[test]
    fn aboard_the_lab_sets_groups_and_modes_and_nothing_else() {
        let mut shell = armed_lab();
        shell.discard_mechlab();
        {
            let career = shell.career.as_mut().unwrap();
            // Over its tonnage, as an archive's Mech may be: groups weigh
            // nothing, so the gate is not theirs.
            career.hangar[0].config.tonnage = 1;
            career.deployment.depart("ROOT".into()).unwrap();
            assert!(career.deployment.is_deployed());
        }
        let before = shell.career.clone().unwrap();
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(0);
        let view = shell.mechlab_view(&NoSource);
        assert!(
            view.edit_refusal
                .is_some_and(|why| why.contains("Starport"))
        );
        assert!(view.groups_only && view.groups_refusal().is_none());
        assert_eq!(view.accept_refusal, view.edit_refusal, "nothing to accept");
        shell.accept_mechlab();
        assert_eq!(shell.screen, Screen::MechLab, "nor taken");
        let _ = shell.take_notice();

        // What costs, weighs or takes time stays shut.
        shell.lab_armour(1, lab::ArmourSide::Front, -1);
        assert!(shell.take_notice().unwrap().contains("Starport"));
        shell.lab_movement(3);
        assert!(shell.take_notice().unwrap().contains("Starport"));
        assert!(!shell.mechlab_view(&NoSource).pending);

        shell.lab_weapon_groups(0, 0b110);
        shell.lab_weapon_group(2, 3);
        shell.lab_group_fire(1, true);
        assert_eq!(shell.take_notice(), None, "the groups are open aboard");
        let view = shell.mechlab_view(&NoSource);
        assert!(view.pending);
        assert_eq!(view.accept_refusal, None, "and so is their ACCEPT");
        assert_eq!((view.charge, view.balance_after), (0, before.balance));
        assert!(
            view.sections
                .iter()
                .all(|s| s.armour_refusals.iter().all(Option::is_some)),
            "the refit still looks shut"
        );
        shell.accept_mechlab();
        assert_eq!(shell.screen, Screen::Bridge);

        let after = shell.career.clone().unwrap();
        let owned = &after.hangar[0];
        assert_eq!(owned.weapon_set(0), 0b110);
        assert_eq!(owned.weapon_set(2), 0b1000);
        assert_eq!(owned.group_fire, [false, true, false, false, false]);
        // Nothing else in the career moved.
        let mut expected = before.clone();
        let mech = &mut expected.hangar[0];
        mech.config.weapons.clone_from(&owned.config.weapons);
        mech.weapon_sets.clone_from(&owned.weapon_sets);
        mech.group_fire = owned.group_fire;
        assert_eq!(after, expected);
        assert!(!owned.lab_committed, "no refit was accepted");

        // Classic's lab the same, one group a weapon.
        let mut classic = armed_lab();
        classic.discard_mechlab();
        classic.ruleset = Ruleset::CLASSIC;
        let career = classic.career.as_mut().unwrap();
        career.deployment.depart("ROOT".into()).unwrap();
        classic.select_tab(Tab::MechLab);
        classic.choose_lab_mech(0);
        classic.lab_movement(3);
        assert!(classic.take_notice().unwrap().contains("Starport"));
        let view = classic.mechlab_view(&NoSource);
        assert!(view.groups_only && view.groups_refusal().is_none() && !view.pending);
        classic.lab_weapon_group(1, 2);
        classic.lab_group_fire(1, true);
        assert_eq!(classic.take_notice(), None);
        classic.accept_mechlab();
        let owned = &classic.career.as_ref().unwrap().hangar[0];
        assert_eq!(owned.config.weapons[1].constructor_selector(), 2);
        assert!(owned.group_fire[1] && !owned.lab_committed);
    }

    /// **What the lab set is saved with the career and flown** (item 23):
    /// the career's save reads back with the groups and the modes, a save
    /// from before them loads with none and takes them at the next accept,
    /// and the launch built from the career carries both to the mission.
    #[test]
    fn accepted_groups_and_modes_are_saved_and_launched() {
        use mercs_campaign::save::{SaveFile, decode, encode};
        let mut shell = armed_lab();
        // The career as a build from before the modes saved it.
        let old_save = encode(&SaveFile::new(
            shell.career.clone().unwrap(),
            shell.ruleset,
            shell.contract.clone(),
        ));
        shell.lab_weapon_group(1, 2);
        shell.lab_group_fire(2, true);
        shell.accept_mechlab();
        let career = shell.career.clone().unwrap();
        let saved = encode(&SaveFile::new(
            career.clone(),
            shell.ruleset,
            shell.contract.clone(),
        ));
        let loaded = decode(&saved).expect("the save loads");
        assert_eq!(loaded.career.hangar[0], career.hangar[0]);
        assert_eq!(
            loaded.career.hangar[0].group_fire,
            [false, false, true, false, false]
        );
        assert_eq!(
            loaded.career.hangar[0].config.weapons[1].constructor_selector(),
            2
        );
        assert!(loaded.unknown.is_empty());

        // Migration: the old save loads as it was, every group in chain
        // fire, and the lab then sets and saves it like any other.
        let old = decode(&old_save).expect("a save from before the modes");
        assert_eq!(old.career.hangar[0].group_fire, [false; 5]);
        assert_eq!(encode(&old), old_save, "and is written back unchanged");
        let mut migrated = armed_lab();
        migrated.career = Some(old.career);
        migrated.contract = old.contract;
        migrated.lab_working = None;
        migrated.select_tab(Tab::MechLab);
        migrated.choose_lab_mech(0);
        migrated.lab_group_fire(0, true);
        migrated.accept_mechlab();
        let again = decode(&encode(&SaveFile::new(
            migrated.career.clone().unwrap(),
            migrated.ruleset,
            migrated.contract.clone(),
        )))
        .expect("the migrated save loads");
        assert_eq!(
            again.career.hangar[0].group_fire,
            [true, false, false, false, false]
        );

        // The launch: the commander seated in the Mech, the launch built
        // as LAUNCH builds it.
        let mut career = career;
        let player = career.player().and_then(|p| p.identity).unwrap();
        let mech = career.hangar[0].identity.unwrap();
        personnel::assign(&mut career, player, mech).expect("the seat");
        let launch = super::super::build_launch(
            &career,
            shell.contract.as_ref().unwrap(),
            shell.ruleset,
            mercs_campaign::lance_limit::LANCE,
        )
        .expect("the launch");
        assert_eq!(
            launch.player.mech.group_fire,
            [false, false, true, false, false]
        );
        assert_eq!(
            launch.player.mech.config.weapons[1].constructor_selector(),
            2
        );
        let flown =
            mercs_campaign::save::decode_launch(&mercs_campaign::save::encode_launch(&launch))
                .expect("the launch's codec");
        assert_eq!(flown.player.mech.group_fire, launch.player.mech.group_fire);
    }

    /// **The groups a flight ends with are the career's Mech's**: found by
    /// identity beside a twin of the same design, in the autosave, in the
    /// lab, and in the next launch; a weapon lost in the flight keeps its
    /// groups through a save and comes back in them when repaired. Under
    /// either preset: what a Classic flight may change is
    /// `combat::flown_grouping`'s, and its lab shows the one group a weapon.
    #[test]
    fn a_flights_weapon_groups_are_kept_with_the_mech_that_flew() {
        use crate::shell::{MechDamage, MissionReturn, PILOT_ALIVE};
        use mercs_campaign::career::{GroupedWeapon, WeaponGrouping};
        use mercs_sim::result::{CareerHandoff, MissionResult};
        let flown = WeaponGrouping {
            group_fire: [false, true, false, false, true],
            weapons: vec![
                GroupedWeapon {
                    code: 5601,
                    group: 0,
                    set: 0b1_0001,
                },
                GroupedWeapon {
                    code: 5602,
                    group: 3,
                    set: 0b1100,
                },
                GroupedWeapon {
                    code: 5603,
                    group: 2,
                    set: 0b100,
                },
            ],
        };
        for (ruleset, shared) in [(Ruleset::ENHANCED, true), (Ruleset::CLASSIC, false)] {
            for outcome_code in [0, 2] {
                let mut shell = armed_lab();
                shell.discard_mechlab();
                shell.ruleset = ruleset;
                let root = std::env::temp_dir().join(format!(
                    "mercs-flown-groups-{}-{shared}-{outcome_code}",
                    std::process::id()
                ));
                shell.store = SaveStore::new(root);
                let career = shell.career.as_mut().unwrap();
                // The second weapon sits in the left arm.
                career.hangar[0].config.pieces = (0..8)
                    .map(|index| mercs_formats::mek::MekPiece {
                        armor: 20,
                        rear_armor: 0,
                        internal: 10,
                        critical_slots: [0; 12],
                        critical_slot_count: 12,
                        location_metadata: index,
                    })
                    .collect();
                career.hangar[0].config.pieces[4].critical_slots[3] = 5602;
                let mut twin = career.hangar[0].clone();
                twin.identity = Some(career.allocate_identity());
                // The twin first, so its place is the flown Mech's old one.
                career.hangar.insert(0, twin.clone());
                let mine = career.hangar[1].identity.unwrap();
                let before = career.hangar[1].clone();
                career.deployment.depart("ROOT".into()).unwrap();
                shell.contract.as_mut().unwrap().mission_pending = true;
                // As LAUNCH leaves it.
                assert!(!shell.lab_blocks_navigation());
                // It comes home without its second weapon.
                let mut home = before.config.clone();
                home.weapons.remove(1);
                home.pieces[4].critical_slots[3] = 0;
                let effect = shell.mission_returned(MissionReturn {
                    aerotech_lost: None,
                    launched_under: ruleset,
                    pilots: Vec::new(),
                    result: MissionResult {
                        tag: *b"MRES",
                        outcome_code,
                        unknown_08: -1,
                        unknown_0c: -1,
                        objectives: vec![],
                    },
                    handoff: CareerHandoff {
                        status: PILOT_ALIVE,
                        kills_first: 0,
                        kills_second: 0,
                    },
                    damage: vec![MechDamage {
                        identity: mine,
                        sections: Default::default(),
                        configuration: Some(home),
                        grouping: Some(flown.clone()),
                    }],
                    recovery: vec![],
                });
                assert!(matches!(effect, Effect::Saved(_)), "{:?}", shell.notice);
                let saved = shell.store.load(AUTOSAVE).unwrap().career;
                assert_eq!(Some(&saved), shell.career.as_ref(), "the autosave");
                let find = |career: &Career, id| {
                    let mut hangar = career.hangar.iter();
                    hangar.find(|m| m.identity == Some(id)).unwrap().clone()
                };
                assert_eq!(find(&saved, twin.identity.unwrap()), twin, "the twin");
                let mut mech = find(&saved, mine);
                assert_eq!(mech.config.weapons.len(), 2, "the loss came home too");
                let sets = |mech: &Mech| {
                    let count = mech.config.weapons.len();
                    (0..count).map(|w| mech.weapon_set(w)).collect::<Vec<_>>()
                };
                assert_eq!(sets(&mech), [0b1_0001, 0b100]);
                assert_eq!(mech.group_fire, flown.group_fire);
                // The lab, aboard, shows them.
                shell.selection.mech = 1;
                let view = shell.mechlab_view(&NoSource);
                assert_eq!(
                    view.weapons.iter().map(|w| w.groups).collect::<Vec<_>>(),
                    [if shared { 0b1_0001 } else { 0b1 }, 0b100]
                );
                // Repaired after the save: the lost weapon in its groups.
                let reference = mech.repair_config.clone().unwrap();
                let mut linear = saved.clone();
                linear.mode = Mode::Mercenary;
                let plan = lab::repair_plan(&linear, &mech, &reference, [true; 8]);
                mech.config = plan.working;
                assert_eq!(sets(&mech), [0b1_0001, 0b1100, 0b100]);
                assert_eq!(mech.config.weapons[1].constructor_selector(), 3);
            }
        }
    }

    /// **Where the modes are not flown the lab says so** (item 23): under
    /// rules with one toggle for the whole Mech (Classic's) they are kept
    /// and editable, with a note; a co-op player's lab sets groups and
    /// modes (item 32), each an edit the lobby sends the commander, and
    /// says where the modes fly.
    #[test]
    fn the_lab_says_where_fire_modes_are_not_flown() {
        let mut shell = armed_lab();
        shell.ruleset = Ruleset::CLASSIC;
        let view = shell.mechlab_view(&NoSource);
        assert_eq!(view.fire_modes, LabFireModes::OneToggle);
        assert!(
            view.fire_modes
                .note()
                .unwrap()
                .contains("one fire-mode toggle")
        );
        shell.lab_group_fire(0, true);
        assert_eq!(shell.take_notice(), None, "kept for when they apply");
        assert!(shell.mechlab_view(&NoSource).group_fire[0]);
        shell.discard_mechlab();

        let mut coop = armed_lab();
        coop.coop_lab = Some(super::super::coop::CoopLab::default());
        let view = coop.mechlab_view(&NoSource);
        assert_eq!(view.fire_modes, LabFireModes::CoOp);
        assert!(
            view.fire_modes
                .note()
                .unwrap()
                .contains("go to the commander")
        );
        coop.lab_group_fire(0, true);
        assert_eq!(coop.take_notice(), None, "offered");
        assert_eq!(
            coop.mechlab_view(&NoSource).group_fire,
            [true, false, false, false, false]
        );
        coop.lab_weapon_group(1, 3);
        assert_eq!(coop.take_notice(), None);
        assert_eq!(groups(&coop.mechlab_view(&NoSource)), [0, 3, 0]);
        assert_eq!(
            coop.lab_edits,
            [
                LabEdit::GroupFire {
                    group: 0,
                    group_fire: true
                },
                LabEdit::WeaponGroup {
                    weapon: 1,
                    group: 3
                }
            ],
            "the edits the lobby sends the commander"
        );
    }

    #[test]
    fn empty_lab_is_display_ready_and_never_offers_accept() {
        let shell = bay(123, 0);
        let view = shell.mechlab_view(&NoSource);
        assert!(view.focus.is_none() && view.accept_refusal.is_some());
        assert_eq!((view.balance, view.balance_after), (123, 123));
    }

    #[test]
    fn lab_view_is_pure_and_shows_the_gate_in_its_recovered_order() {
        let mut shell = bay(20_000_000, 1);
        shell.buy_mech(0);
        shell.career.as_mut().unwrap().hangar[0].config.pieces = vec![
            mercs_formats::mek::MekPiece {
                armor: 10,
                rear_armor: 0,
                internal: 5,
                critical_slots: [0; 12],
                critical_slot_count: 12,
                location_metadata: 0,
            };
            8
        ];
        let baseline = shell.career.as_ref().unwrap().hangar[0].clone();
        let mut working = baseline.clone();
        working.pending_change = true;
        working.config.pieces[0].armor += 2;
        let view = shell.build_mechlab_view(&NoSource, Some(&working), 999);
        assert_eq!(view.preview_cost, 1250);
        assert_eq!(view.tonnage_terms.len(), 11);
        assert_eq!(
            view.tonnage_terms.iter().map(|t| t.1).sum::<i32>(),
            view.consumed
        );
        assert_eq!(view.selected_section, 7);
        assert_eq!(shell.career.as_ref().unwrap().hangar[0], baseline);
        shell.career.as_mut().unwrap().balance = 0;
        working.config.pieces[0].armor = 10000;
        assert_eq!(
            shell
                .build_mechlab_view(&NoSource, Some(&working), 0)
                .accept,
            lab::Accept::OverTonnage
        );
        working.config.pieces[0].armor = baseline.config.pieces[0].armor + 2;
        assert_eq!(
            shell
                .build_mechlab_view(&NoSource, Some(&working), 0)
                .accept,
            lab::Accept::Unaffordable { cost: 1250 }
        );
        shell.career.as_mut().unwrap().mode = Mode::Mercenary;
        let view = shell.build_mechlab_view(&NoSource, Some(&working), 0);
        assert_eq!(view.preview_cost, 1250);
        assert_eq!((view.charge, view.balance_after), (0, 0));
        assert!(!view.shows_balance);
    }

    /// A head of six slots: life support, sensors, cockpit, one open,
    /// sensors, life support.
    const FIXED_HEAD: [u16; 6] = [7900, 7700, 7750, 0, 7700, 7900];

    /// A six-section-slot Mech whose legs hold their actuators and whose
    /// head holds `head`, standing or destroyed.
    fn mech_with_head(head: [u16; 6], internal: i32) -> Mech {
        let mut mech = super::super::tests::mech("tbr00std");
        mech.chassis_key = "tbr".into();
        mech.config.pieces = (0..8)
            .map(|_| mercs_formats::mek::MekPiece {
                armor: 4,
                rear_armor: -1,
                internal: 4,
                critical_slots: [0; 12],
                critical_slot_count: 6,
                location_metadata: 0,
            })
            .collect();
        for leg in 6..8 {
            mech.config.pieces[leg].critical_slots[..4].copy_from_slice(&[7500, 7550, 7600, 7650]);
        }
        let piece = &mut mech.config.pieces[0];
        piece.critical_slots[..6].copy_from_slice(&head);
        if internal <= 0 {
            (piece.armor, piece.internal) = (0, 0);
        }
        for code in head.iter().filter(|c| (5600..5700).contains(*c)) {
            mech.config.weapons.push(mercs_formats::mek::MekWeapon {
                equipment_code: u32::from(*code),
                weapon_class: 56,
                instance: u32::from(code % 100),
                mount_metadata: u32::MAX,
            });
        }
        mech.config.weapon_count = mech.config.weapons.len() as u32;
        mech
    }

    /// The lab's head as the client counts it: free slots and the lines.
    fn lab_head(shell: &mut Shell, index: usize) -> (usize, Vec<(u16, String)>) {
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(index);
        let view = shell.mechlab_view(&NoSource);
        let head = &view.sections[0];
        let active: Vec<_> = head.criticals.iter().filter(|c| c.active).collect();
        (
            active.iter().filter(|c| c.code == 0).count(),
            active.iter().map(|c| (c.code, c.label.clone())).collect(),
        )
    }

    /// **A destroyed head's components show lost and hold their slots**
    /// (tester feedback item 55). A company Mech whose life support,
    /// sensors and cockpit were destroyed keeps them in its repair
    /// reference; the lab shows them lost, to repair, counts one free slot
    /// as the chassis has, and puts a part there and nowhere else.
    #[test]
    fn a_destroyed_heads_components_show_lost_and_hold_their_slots() {
        let mut mech = mech_with_head([0; 6], 0);
        let reference = mech_with_head(FIXED_HEAD, 4).config;
        mech.repair_levels = Some(lab::repair_levels(&reference));
        mech.repair_config = Some(reference);
        let mut shell = bay(20_000_000, 0);
        let career = shell.career.as_mut().unwrap();
        mech.identity = Some(career.allocate_identity());
        career.hangar.push(mech);
        career.inventory = vec![mercs_campaign::career::Item {
            class: mercs_campaign::career::ItemClass::Weapon,
            catalog_index: 56,
            value: 1,
            installed: None,
            damaged: false,
        }];
        let (free, lines) = lab_head(&mut shell, 0);
        assert_eq!(free, 1, "{lines:?}");
        assert_eq!(
            lines.iter().filter(|(_, l)| l.starts_with("Lost")).count(),
            5,
            "{lines:?}"
        );
        let view = shell.mechlab_view(&NoSource);
        assert!(
            view.sections[0]
                .criticals
                .iter()
                .filter(|c| c.active && c.code != 0)
                .all(|c| c.remove_refusal.is_some() && !c.changed)
        );
        shell.lab_place(0, 0);
        let placed = shell.lab_working.as_ref().unwrap().mech.config.pieces[0].critical_slots;
        assert_eq!(placed[..6].iter().filter(|c| **c != 0).count(), 1);
        assert_ne!(placed[3], 0, "{placed:?}");
    }

    /// **The lab's copies are one row, and FIT takes the last of them.**
    /// Two ammunition bins apart in the stock, a laser and its damaged twin:
    /// three rows. A bin fitted leaves the row where it stood with one less,
    /// and the discard gives it back. Where fitting uses nothing up the same
    /// stock is a catalogue: one row an item, without a count or a worth.
    #[test]
    fn the_labs_copies_are_one_row_and_a_catalogue_has_no_count() {
        use mercs_campaign::career::{Item, ItemClass};
        let item = |class, catalog_index, value, damaged| Item {
            class,
            catalog_index,
            value,
            installed: None,
            damaged,
        };
        let stock = vec![
            item(ItemClass::Ammunition, 47, 1_000, false),
            item(ItemClass::Weapon, 56, 40_000, false),
            item(ItemClass::Weapon, 56, 40_000, true),
            item(ItemClass::Weapon, 56, 9_000, false),
            item(ItemClass::Ammunition, 47, 1_000, false),
        ];
        let rows = |shell: &Shell| -> Vec<(usize, usize, bool, bool)> {
            shell
                .mechlab_view(&NoSource)
                .inventory
                .iter()
                .map(|i| {
                    (
                        i.index,
                        i.quantity,
                        i.ammunition,
                        i.detail.contains("worth"),
                    )
                })
                .collect()
        };
        let mut shell = bay(20_000_000, 0);
        let career = shell.career.as_mut().unwrap();
        let mut mech = mech_with_head(FIXED_HEAD, 4);
        mech.identity = Some(career.allocate_identity());
        career.hangar.push(mech);
        career.inventory = stock.clone();
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(0);
        let before = [
            (4, 2, true, false),
            (1, 1, false, true),
            (2, 1, false, false),
            (3, 1, false, true),
        ];
        assert_eq!(rows(&shell), before);
        let view = shell.mechlab_view(&NoSource);
        assert!(view.inventory[2].damaged && view.inventory[2].detail.starts_with("Damaged"));
        shell.lab_place(4, 0);
        assert_eq!(rows(&shell)[0], (0, 1, true, false), "{:?}", shell.notice);
        shell.discard_mechlab();
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(0);
        assert_eq!(rows(&shell), before, "the discard gives it back");

        shell.discard_mechlab();
        shell.career.as_mut().unwrap().mode = Mode::Mercenary;
        shell.select_tab(Tab::MechLab);
        shell.choose_lab_mech(0);
        let catalogue: Vec<_> = rows(&shell).iter().map(|r| (r.1, r.2, r.3)).collect();
        assert_eq!(
            catalogue,
            [(1, true, false), (1, false, false), (1, false, false)]
        );
    }

    /// A source holding one chassis's stock configuration.
    struct Stock(mercs_formats::mek::MekConfig);
    impl ResourceSource for Stock {
        fn mek(&self, name: &str) -> Option<mercs_formats::mek::MekConfig> {
            name.eq_ignore_ascii_case("tbr00std")
                .then(|| self.0.clone())
        }
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            None
        }
        fn person(&self, _: &str) -> Option<mercs_campaign::progression::AuthoredPerson> {
            None
        }
    }

    /// **A career saved before the fix loads mended** (tester feedback item
    /// 55, a migration on load). One salvaged Mech still has its head shot
    /// off, a laser fitted where its cockpit was; another had its head
    /// repaired with nothing to put back and two lasers fitted, one in a
    /// cockpit's slot and one in the head's open slot. On load each head's
    /// fixed components come back: to repair with the destroyed head, in
    /// place in the standing one. The laser in the cockpit's slot comes off
    /// into the inventory, the one in the open slot stays, and nothing else
    /// changes. A second look finds nothing to do.
    #[test]
    fn a_career_saved_before_the_fix_loads_with_its_heads_mended() {
        use mercs_campaign::save::{SaveFile, decode, encode};
        let mut shell = bay(20_000_000, 0);
        let career = shell.career.as_mut().unwrap();
        for mut mech in [
            mech_with_head([5601, 0, 0, 0, 0, 0], 0),
            mech_with_head([0, 0, 5602, 5603, 0, 0], 4),
        ] {
            mech.identity = Some(career.allocate_identity());
            mech.repair_levels = Some(lab::repair_levels(&mech.config));
            career.hangar.push(mech);
        }
        let file = SaveFile::new(career.clone(), shell.ruleset, shell.contract.clone());
        let loaded = decode(&encode(&file)).expect("it loads");
        let before = loaded.career.clone();
        shell.install(loaded);
        let stock = Stock(mech_with_head(FIXED_HEAD, 4).config);
        assert_eq!(shell.mend_fixed_components(&stock), 10);
        let career = shell.career.as_ref().unwrap();
        let [shot, repaired] = &career.hangar[..] else {
            panic!("two Mechs")
        };
        assert_eq!(shot.config.pieces[0].critical_slots[..6], [0; 6]);
        let reference = shot.repair_config.as_ref().unwrap();
        assert_eq!(reference.pieces[0].critical_slots[..6], FIXED_HEAD);
        assert!(shot.config.weapons.is_empty() && reference.weapons.is_empty());
        assert_eq!(
            repaired.config.pieces[0].critical_slots[..6],
            [7900, 7700, 7750, 5603, 7700, 7900]
        );
        assert_eq!(
            repaired
                .config
                .weapons
                .iter()
                .map(|w| w.equipment_code)
                .collect::<Vec<_>>(),
            [5603]
        );
        let lasers = career
            .inventory
            .iter()
            .filter(|i| {
                i.class == mercs_campaign::career::ItemClass::Weapon && i.catalog_index == 56
            })
            .count();
        assert_eq!(lasers, before.inventory.len() + 2);
        for (now, then) in career.hangar.iter().zip(&before.hangar) {
            assert_eq!(now.config.pieces[1..], then.config.pieces[1..]);
            assert_eq!(now.repair_levels, then.repair_levels);
        }
        assert_eq!(career.balance, before.balance);
        assert_eq!(lab_head(&mut shell, 0).0, 1);
        assert_eq!(lab_head(&mut shell, 1).0, 0);
        assert_eq!(shell.mend_fixed_components(&stock), 0, "once, on load");
    }
}
