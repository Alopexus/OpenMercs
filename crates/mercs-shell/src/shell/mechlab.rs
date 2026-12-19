//! The frozen MechLab display contract. No toolkit, drawing, or durable writes.

use super::mechlab_equipment::{critical_weapon, weapon_category, weapon_label};
use super::*;
use mercs_campaign::coop::LabEdit;
use mercs_formats::mek::{CriticalSlotCode, decode_critical_slot};

pub const COST_NOTE: &str = "Front/rear transfers within a section are free. Clearing an occupied critical within its count costs 50,000; clearing beyond the count is free.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriticalLine {
    pub slot: usize,
    pub code: u16,
    pub label: String,
    pub category: LabCategory,
    pub active: bool,
    pub changed: bool,
    pub remove_refusal: Option<&'static str>,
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
    pub index: usize,
    pub label: String,
    pub detail: String,
    pub category: LabCategory,
    pub draggable: bool,
    /// Trial edits supply the same refusal and allocation as the real action.
    pub section_refusals: [Option<&'static str>; 8],
    pub destinations: Vec<(usize, usize)>,
    pub slots: i32,
    pub place_refusal: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabRefitOffer {
    pub index: usize,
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
    pub category: LabCategory,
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
pub const ONE_GROUP_NOTE: &str = "This career's rules put a weapon in one group, as the original. A weapon in several groups, or in none, needs Enhanced weapon groups.";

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
            view.armour_refusal = draft
                .clone()
                .set_ferro_fibrous(!view.ferro_fibrous)
                .err()
                .map(lab::EditRefusal::detail);
            view.structure_refusal = draft
                .clone()
                .set_endo_steel(!view.endo_steel)
                .err()
                .map(lab::EditRefusal::detail);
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
                    critical.remove_refusal = draft
                        .clone()
                        .remove_critical(section.index, critical.slot)
                        .err()
                        .map(lab::EditRefusal::message);
                }
            }
            view.inventory = draft
                .inventory
                .iter()
                .enumerate()
                .map(|(index, item)| {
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
                    let mut destinations = Vec::new();
                    let section_refusals = std::array::from_fn(|section| {
                        let mut preview = draft.clone();
                        let result = preview.place_critical(index, section);
                        if section == view.selected_section && result.is_ok() {
                            for (section, (after, before)) in preview
                                .mech
                                .config
                                .pieces
                                .iter()
                                .zip(&draft.mech.config.pieces)
                                .enumerate()
                            {
                                for (slot, (&a, &b)) in after
                                    .active_critical_slots()
                                    .iter()
                                    .zip(before.active_critical_slots())
                                    .enumerate()
                                {
                                    if a != 0 && a != b {
                                        destinations.push((section, slot));
                                    }
                                }
                            }
                        }
                        result.err().map(lab::EditRefusal::message)
                    });
                    LabInventoryLine {
                        index,
                        label,
                        detail: match item.class {
                            mercs_campaign::career::ItemClass::Weapon
                            | mercs_campaign::career::ItemClass::Ammunition => {
                                mercs_campaign::catalog::SHELL_WEAPONS
                                    .get(item.catalog_index as usize)
                                    .map_or_else(String::new, |row| {
                                        let ammo = item.class
                                            == mercs_campaign::career::ItemClass::Ammunition;
                                        format!(
                                            "{} · {} crit · {:.2} T",
                                            if row.technology_base == 0 {
                                                "Clan"
                                            } else {
                                                "Inner Sphere"
                                            },
                                            if ammo { 1 } else { row.critical_slots },
                                            if ammo { 1.0 } else { row.mass as f32 / 100.0 }
                                        )
                                    })
                            }
                            mercs_campaign::career::ItemClass::Equipment => String::new(),
                        },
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
                    }
                })
                .collect();
        }
        if let (Some(career), Some(contract)) = (&self.career, &self.contract) {
            if career.mode == Mode::MercenaryCommander {
                for (index, item) in contract.offered.items.iter().enumerate() {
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
                        label,
                        price: item.value,
                        refusal,
                    });
                }
            }
        }
        if let Some(reason) = self.service_refusal(Service::Customise) {
            view.edit_refusal = Some(reason);
            view.accept_refusal = Some(reason);
            view.allowance_refusals = [Some(reason); 2];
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
                category: weapon_category(weapon.weapon_class as usize),
                group: weapon.constructor_selector() as usize,
                groups: working.weapon_set(index),
            })
            .collect();
        view.group_fire = working.group_fire;
        view.shared_groups = self.coop_lab.is_some()
            || self.design_lab.is_some()
            || self.ruleset.rules.group_keys == mercs_campaign::ruleset::GroupKeys::Shared;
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
        view.sections = config
            .pieces
            .iter()
            .take(8)
            .enumerate()
            .map(|(index, piece)| {
                let before = baseline.config.pieces.get(index);
                let authored = reference.as_ref().and_then(|m| m.pieces.get(index));
                LabSection {
                    index,
                    name: SECTION_NAMES[index],
                    front: piece.armor,
                    rear: piece.rear_armor,
                    internal: piece.internal,
                    baseline_front: before.map_or(0, |p| p.armor),
                    baseline_rear: before.map_or(0, |p| p.rear_armor),
                    damaged: before.zip(authored).is_some_and(|(p, r)| {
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
                        if lost_equipment {
                            wear.max(CRITICALS_ONLY_WEAR)
                        } else {
                            wear
                        }
                    }),
                    criticals: piece
                        .critical_slots
                        .iter()
                        .enumerate()
                        .map(|(slot, &code)| CriticalLine {
                            slot,
                            code,
                            label: if code == 0
                                && before.is_some_and(|p| p.critical_slots[slot] == 0)
                                && authored.is_some_and(|p| p.critical_slots[slot] != 0)
                            {
                                format!(
                                    "Lost {} (repair)",
                                    critical_label(
                                        authored.unwrap().critical_slots[slot],
                                        reference.as_ref().unwrap()
                                    )
                                )
                            } else {
                                critical_label(code, config)
                            },
                            category: critical_weapon(code, config)
                                .map_or(LabCategory::Equipment, weapon_category),
                            active: slot < piece.active_critical_slots().len(),
                            changed: before.is_none_or(|p| p.critical_slots[slot] != code),
                            remove_refusal: None,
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

    /// **An edit on the working copy**, recorded when it is made (the
    /// record a co-op Mechlab sends: C12f).
    pub(super) fn mutate_lab(&mut self, edit: mercs_campaign::coop::LabEdit) -> Effect {
        if !self.require_service(Service::Customise) {
            return Effect::None;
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
            Err(why) => self.refuse(why.detail()),
        }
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
        if !self.require_service(Service::Customise) {
            return Effect::None;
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
        let decision = lab::commit(owned, &draft.mech, &mut career.balance, career.mode);
        match decision {
            lab::Accept::Committed { cost } => {
                career.inventory.clone_from(&draft.inventory);
                self.lab_working = None;
                self.screen = Screen::Bridge;
                if career.mode == Mode::MercenaryCommander {
                    self.notice = Some(format!("Customisation accepted: {cost} C-bills."));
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
        let launch =
            super::super::build_launch(&career, shell.contract.as_ref().unwrap(), shell.ruleset)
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
}
