//! Session mutations recovered in campaign-lab-transactions, The editing boundary.
use super::*;
use mercs_formats::mek::{MekAmmunition, MekWeapon};

mod armour;
mod refit;
pub use refit::{DistributedRefit, finish_partial_refits};

/// 0x100139A2 passes the full critical code to 0x10061C29, which expects a
/// catalog index. Preserve that namespace mismatch: almost all installed
/// codes take its fallback of one, including zero-capacity conversion kits.
fn removal_space(code: u16) -> i32 {
    if (1..=65).contains(&code) {
        let family = if code > 34 { code - 35 } else { code };
        if matches!(family, 0..=27 | 31..=34) {
            return catalog::SHELL_WEAPONS[usize::from(code)].critical_slots;
        }
    }
    1
}

/// Chassis internals at 0x100AB998, rows 10..100 tons in fives:
/// centre torso, side torso, arm, leg. The builder uses these for armour caps.
const INTERNALS: [[i32; 4]; 19] = [
    [4, 3, 1, 2],
    [5, 4, 2, 3],
    [6, 5, 3, 4],
    [8, 6, 4, 6],
    [10, 7, 5, 7],
    [11, 8, 6, 8],
    [12, 10, 6, 10],
    [14, 11, 7, 11],
    [16, 12, 8, 12],
    [18, 13, 9, 13],
    [20, 14, 10, 14],
    [21, 15, 10, 15],
    [22, 15, 11, 15],
    [23, 16, 12, 16],
    [25, 17, 13, 17],
    [27, 18, 14, 18],
    [29, 19, 15, 19],
    [30, 20, 16, 20],
    [31, 21, 17, 21],
];

#[must_use]
pub fn armour_ceiling(tonnage: i32, section: usize) -> Option<i32> {
    if !(10..=100).contains(&tonnage) || section >= 8 {
        return None;
    }
    let row = INTERNALS[((tonnage - 10) / 5) as usize];
    Some(match section {
        0 => 9,
        1 | 3 => row[1] * 2,
        2 => row[0] * 2,
        4 | 5 => row[2] * 2,
        _ => row[3] * 2,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmourSide {
    Front,
    Rear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditRefusal {
    NoSuchSection,
    NoSuchItem,
    FixedCritical,
    NoSpace,
    EngineSpace {
        required: usize,
        left: usize,
        right: usize,
    },
    DamagedStock,
    Capacity,
    WeaponLimit,
    AmmoLimit,
    WrongSection,
    /// A double heat sink for a Mech whose sinks are single: the upgrade
    /// kit comes first (ADR 0285).
    NeedsUpgradeKit,
    /// A single heat sink for a Mech whose sinks are double: the downgrade
    /// kit comes first (ADR 0285).
    NeedsDowngradeKit,
    /// A double heat sink for a design whose sinks are set to single: the
    /// lab's switch comes first.
    SetToSingles,
    /// A single heat sink for a design whose sinks are set to double.
    SetToDoubles,
    /// Too few empty slots for a design's armour or structure switch
    /// (ADR 0286): the kit's criticals, `required`, against the eight
    /// sections' empty slots, `free`.
    RefitSpace {
        structure: bool,
        required: usize,
        free: usize,
    },
    /// A part a design's lab has no room for (tester feedback item 62):
    /// the slots it takes, `required`, against the slots free outside the
    /// head besides the reserved ones, `free`; `ferro` and `endo` are the
    /// reserved slots of each kind, which make way but go nowhere else.
    ReservedSpace {
        required: usize,
        free: usize,
        ferro: usize,
        endo: usize,
    },
    /// A reserved slot taken out by hand in a design's lab (item 62): its
    /// switch removes the kind.
    ReservedBySwitch {
        structure: bool,
    },
    /// A reserved slot taken out by hand in a career's lab (ADR 0295): the
    /// ARMOUR or STRUCTURE row's RETURN KIT removes the kind.
    ReservedByKit {
        structure: bool,
    },
    /// A career's lab changes the armour by the ferro-fibrous kit, not a
    /// switch (ADR 0286).
    NeedsArmourKit,
    /// A career's lab changes the structure by the endo steel kit.
    NeedsStructureKit,
    IntrinsicCase,
    AlreadyInstalled,
    MovementLimit,
    ArmourLimit,
    /// ALLOCATE REMAINING: every front location is at its maximum.
    ArmourFull,
    /// ALLOCATE REMAINING: no half ton is free for more armour.
    NoArmourTonnage,
    /// ALLOCATE REMAINING: one point is left, and only a pair could take it.
    OddArmourPoint,
    IncompleteRefit,
    NotARefit,
    /// No fitted weapon at that place in the configuration's list.
    NoSuchWeapon,
    /// A weapon group other than the five.
    NoSuchGroup,
}

impl EditRefusal {
    #[must_use]
    pub fn detail(self) -> String {
        match self {
            Self::EngineSpace {
                required,
                left,
                right,
            } => format!(
                "Cannot fit XL. Need {required} free slots per torso. Left {left} free, right {right} free."
            ),
            Self::RefitSpace {
                structure,
                required,
                free,
            } => format!(
                "Cannot fit {}. Need {required} free slots. {free} free.",
                if structure {
                    "endo steel"
                } else {
                    "ferro-fibrous armour"
                }
            ),
            Self::ReservedSpace {
                required,
                free,
                ferro,
                endo,
            } => {
                let kinds = [(ferro, "ferro-fibrous armour"), (endo, "endo steel")]
                    .into_iter()
                    .filter(|(count, _)| *count > 0)
                    .map(|(count, name)| format!("{name}'s {count}"))
                    .collect::<Vec<_>>()
                    .join(" and ");
                format!(
                    "Need {required} slot{}. The Mech has {free} free besides {kinds}.",
                    if required == 1 { "" } else { "s" }
                )
            }
            _ => self.message().to_owned(),
        }
    }

    #[must_use]
    pub fn message(self) -> &'static str {
        match self {
            Self::NoSuchSection => "No such section.",
            Self::NoSuchItem => "No such item.",
            Self::FixedCritical => "This structural critical cannot be removed.",
            Self::EngineSpace { .. } => "Cannot fit XL engine. Free slots in both side torsos.",
            Self::NoSpace => "Insufficient critical slots for this item.",
            Self::DamagedStock => "This part is damaged. Repair it in the Store first.",
            Self::Capacity => "Removing this item would exceed dropship capacity.",
            Self::WeaponLimit => "Only fourteen weapons may be fitted.",
            Self::AmmoLimit => "No more ammunition bins may be fitted.",
            Self::WrongSection => "This item cannot be fitted in that section.",
            Self::NeedsUpgradeKit => {
                "This Mech has single heat sinks. Fit the Upgrade heat sinks kit before a double."
            }
            Self::NeedsDowngradeKit => {
                "This Mech has double heat sinks. Fit the Downgrade heat sinks kit before a single."
            }
            Self::SetToSingles => {
                "This Mech is set to single heat sinks. Switch it to doubles in Whole Mech first."
            }
            Self::SetToDoubles => {
                "This Mech is set to double heat sinks. Switch it to singles in Whole Mech first."
            }
            Self::RefitSpace {
                structure: true, ..
            } => "Not enough free slots for endo steel.",
            Self::RefitSpace {
                structure: false, ..
            } => "Not enough free slots for ferro-fibrous armour.",
            Self::ReservedSpace { .. } => {
                "Not enough free slots besides the ferro-fibrous and endo steel ones."
            }
            Self::ReservedBySwitch { structure: true } => {
                "Endo steel's slots move aside for parts. To remove them, set STRUCTURE to standard."
            }
            Self::ReservedBySwitch { structure: false } => {
                "Ferro-fibrous armour's slots move aside for parts. To remove them, set ARMOUR to standard."
            }
            Self::ReservedByKit { structure: true } => {
                "Endo steel's slots move aside for parts. To remove them, RETURN KIT on the STRUCTURE row."
            }
            Self::ReservedByKit { structure: false } => {
                "Ferro-fibrous armour's slots move aside for parts. To remove them, RETURN KIT on the ARMOUR row."
            }
            Self::NeedsArmourKit => {
                "Fit the Ferro-fibrous armour kit to change this Mech's armour."
            }
            Self::NeedsStructureKit => "Fit the Endo steel kit to change this Mech's structure.",
            Self::IntrinsicCase => "Clan chassis already contain CASE.",
            Self::AlreadyInstalled => "This equipment is already installed.",
            Self::MovementLimit => "The engine rating must remain within 10 to 400.",
            Self::ArmourLimit => "This armour allocation is at its limit.",
            Self::ArmourFull => "Every front location is at its maximum.",
            Self::NoArmourTonnage => "No tonnage is free for more armour.",
            Self::OddArmourPoint => "One point is left, too few for both sides.",
            Self::IncompleteRefit => "Finish assigning this refit, or discard the lab work.",
            Self::NotARefit => "Use the whole-Mech controls for this action.",
            Self::NoSuchWeapon => "This weapon is no longer fitted.",
            Self::NoSuchGroup => "Choose a group between 1 and 5.",
        }
    }
}

/// **The value of a piece of equipment that comes off a Mech.** The
/// original's (`0x1002694A`) is 10,000, or for indices 1, 2, 5 and 6 the
/// critical table's value at the inventory index itself, not the
/// refit-action table's and not the fitted family's: a single sink 50,000,
/// the rest 10,000. So a ferro-fibrous kit bought for 500,000 came back
/// worth 10,000. It is worth no less than the markets ask for it (ADR 0336,
/// both rulesets); the original's figure stands where it is the higher.
fn returned_value(index: i32) -> i32 {
    let original = if matches!(index, 1 | 2 | 5 | 6) {
        catalog::CRITICAL_EQUIPMENT[index as usize].value_per_critical
    } else {
        10_000
    };
    original.max(catalog::market_equipment_value(index).unwrap_or(0))
}

/// One item of the catalogue, whatever a record of it is worth.
fn same_kind(a: &Item, b: &Item) -> bool {
    (a.class, a.catalog_index) == (b.class, b.catalog_index)
}

/// **What a damaged part is worth off its Mech, or fitted**: the market's
/// price, which TAKE gives the same part of the wreck. The original's higher
/// figure for a sink ([`returned_value`]) is an intact one's.
#[must_use]
pub fn damaged_part_value(class: ItemClass, index: i32) -> i32 {
    match class {
        ItemClass::Equipment => {
            catalog::market_equipment_value(index).unwrap_or_else(|| returned_value(index))
        }
        _ => usize::try_from(index)
            .ok()
            .and_then(|i| catalog::SHELL_WEAPONS.get(i))
            .map_or(0, |row| row.purchase_value),
    }
}

/// Both halves of the working copy roll back together. No mutation here reaches
/// an owned record, moves money, or changes time.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkingCopy {
    pub mech: Mech,
    pub inventory: Vec<Item>,
    baseline: Mech,
    mode: Mode,
    /// The whole-Mech allocation control's allowance, in hundredths of a ton.
    pub armour_allowance: i32,
    armour_point_allowance: i32,
    /// Session-global in the original, retained across Mechs by the shell.
    pub trim_cursor: usize,
    pub distribution: Option<DistributedRefit>,
    /// A design's working copy: its heat sinks' kind is a switch of the
    /// lab's own, since it holds no conversion kits. See
    /// [`Self::for_a_design`].
    design: bool,
    /// The original's placement rule, for doing a stored design's edits
    /// again. See [`Self::first_sink_deciding`].
    first_sink_decides: bool,
    /// A reserved slot taken out by hand clears its kind, as before tester
    /// feedback item 62, for doing a stored design's edits again. See
    /// [`Self::kind_cleared_by_hand`].
    clears_kind_by_hand: bool,
    /// A career's kit starts the original's assignment by hand, as before
    /// ADR 0295, for doing a crew member's recorded edits again. See
    /// [`Self::refits_assigned_by_hand`].
    assigns_refits_by_hand: bool,
    /// **What this sitting put on the Mech and what it took off**, kind by
    /// kind ([`Self::take_off`], [`Self::use_up`]).
    put_on: Vec<Item>,
    taken_off: Vec<Item>,
}

impl WorkingCopy {
    #[must_use]
    pub fn new(mech: &Mech, inventory: &[Item], mode: Mode) -> Self {
        let mut working = mech.clone();
        working.pending_change = false;
        Self {
            mech: working,
            baseline: mech.clone(),
            inventory: inventory.to_vec(),
            mode,
            armour_allowance: tonnage(&mech.config, mech.technology_base).armour,
            armour_point_allowance: mech
                .config
                .pieces
                .iter()
                .map(|p| p.armor.max(0) + p.rear_armor.max(0))
                .sum(),
            trim_cursor: 0,
            distribution: None,
            design: false,
            first_sink_decides: false,
            clears_kind_by_hand: false,
            assigns_refits_by_hand: false,
            put_on: Vec::new(),
            taken_off: Vec::new(),
        }
    }

    /// **A part off the Mech, into the stock.** A fitted part has no value
    /// of its own, and one taken off gets [`returned_value`]; so a part put
    /// on in this sitting comes off as the record it was. A single heat sink
    /// bought for 2,000, fitted and taken off again, was worth 50,000, and no
    /// slot had changed for the lab to charge (ADR 0336).
    ///
    /// A damaged one stays damaged (ADR 0336): it is no part put on in this
    /// sitting, which takes intact ones alone, and gives none its value.
    fn take_off(&mut self, part: Item) {
        if part.damaged {
            self.inventory.push(Item {
                value: damaged_part_value(part.class, part.catalog_index),
                ..part
            });
            return;
        }
        let part = match self.put_on.iter().rposition(|i| same_kind(i, &part)) {
            Some(at) => self.put_on.remove(at),
            None => {
                self.taken_off.push(part.clone());
                part
            }
        };
        self.inventory.push(part);
    }

    /// **The stock's record at `index` goes on the Mech.** In place of a part
    /// of its kind taken off in this sitting it is that part put back, so
    /// the record that goes is the one that part became, and the picked one
    /// stays (ADR 0336). The free modes use nothing up.
    fn use_up(&mut self, index: usize) {
        if self.mode != Mode::MercenaryCommander {
            return;
        }
        let mut part = self.inventory.remove(index);
        let Some(at) = self.taken_off.iter().rposition(|i| same_kind(i, &part)) else {
            self.put_on.push(part);
            return;
        };
        let back = self.taken_off.remove(at);
        if back.value > part.value
            && let Some(kept) = self
                .inventory
                .iter_mut()
                .rfind(|i| same_kind(i, &back) && !i.damaged && i.value == back.value)
        {
            std::mem::swap(kept, &mut part);
        }
    }

    /// **A design's working copy** (ADR 0285): a lab that charges nothing
    /// and holds no conversion kits, so the Mech's heat-sink kind is set by
    /// a switch of the lab's own, [`Self::set_heat_sink_kind`]. Placing a
    /// sink never changes the kind here either.
    #[must_use]
    pub fn for_a_design(mut self) -> Self {
        self.design = true;
        self
    }

    /// **The original's placement rule, for a stored design's edits done
    /// again.** A design saved before ADR 0285 may have changed its kind
    /// the original's way: with no sink fitted, the first one placed
    /// decided it. Under that rule every edit a lab accepts today gives
    /// the same Mech, so a stored design is always replayed under it, and
    /// a player's own edits never are.
    #[must_use]
    pub fn first_sink_deciding(mut self) -> Self {
        self.first_sink_decides = true;
        self
    }

    /// [`Self::first_sink_deciding`] for the length of a replay.
    pub fn set_first_sink_deciding(&mut self, on: bool) {
        self.first_sink_decides = on;
    }

    /// **A design's reserved slot taken out by hand clears its kind, for a
    /// stored design's edits done again** (tester feedback item 62). A
    /// design saved before its ferro-fibrous and endo steel slots made way
    /// may have taken one out by hand, which cleared every slot of the kind
    /// and put the kit in the lab's stock, as a career's lab does. Today a
    /// design's lab refuses that edit, so no stored design made since holds
    /// one, and a stored design is always replayed under this; a player's
    /// own edits never are.
    #[must_use]
    pub fn kind_cleared_by_hand(mut self) -> Self {
        self.clears_kind_by_hand = true;
        self
    }

    /// [`Self::kind_cleared_by_hand`] for the length of a replay.
    pub fn set_kind_cleared_by_hand(&mut self, on: bool) {
        self.clears_kind_by_hand = on;
    }

    /// **A career's kit assigned by hand, for edits recorded before ADR
    /// 0295 done again.** Before it, fitting a ferro-fibrous or endo steel
    /// kit in a career opened the original's assignment, and each critical
    /// was then put in a section of the player's choice
    /// ([`Self::assign_refit`]). A crew member's refit recorded so holds
    /// those assignments; one recorded since holds none, since a career's
    /// kit now reserves its slots in the one edit and the assignment is
    /// refused. So a refit is done again under this exactly when it holds
    /// an assignment ([`crate::coop::judge_refit`]); a player's own edits
    /// never are.
    #[must_use]
    pub fn refits_assigned_by_hand(mut self) -> Self {
        self.assigns_refits_by_hand = true;
        self
    }

    /// [`Self::refits_assigned_by_hand`] for the length of a replay.
    pub fn set_refits_assigned_by_hand(&mut self, on: bool) {
        self.assigns_refits_by_hand = on;
    }

    /// **The heat sinks' kind set by the lab's switch** (ADR 0285): a
    /// design's working copy only, where it stands in for the two kits and
    /// does what they do. Every fitted sink comes off and goes back to the
    /// lab's stock as what it was, and the Mech is of the new kind with
    /// none fitted. A career's lab refuses and names the kit.
    pub fn set_heat_sink_kind(&mut self, double: bool) -> Result<(), EditRefusal> {
        self.edit(|draft| {
            if !draft.design {
                return Err(if double {
                    EditRefusal::NeedsUpgradeKit
                } else {
                    EditRefusal::NeedsDowngradeKit
                });
            }
            draft.convert_heat_sinks(double)
        })
    }

    /// **The armour set by a design's switch** (ADR 0286): ferro-fibrous
    /// (`true`) or standard. A design's working copy, where it does what
    /// the career's kit does, in one edit ([`Self::switch_distributed`]).
    ///
    /// **In a career's lab the kit changes it** (ADR 0295): to
    /// ferro-fibrous is refused and names the kit; to standard is the
    /// ARMOUR row's RETURN KIT, which clears every slot of the kind and
    /// hands the kit back to the stock, as taking one slot out did before
    /// ([`Self::remove_distributed`]).
    pub fn set_ferro_fibrous(&mut self, on: bool) -> Result<(), EditRefusal> {
        self.edit(|draft| draft.set_kind(9500, on))
    }

    /// **The internal structure set by a design's switch** (ADR 0286): endo
    /// steel (`true`) or standard, as [`Self::set_ferro_fibrous`] does the
    /// armour; in a career's lab, the STRUCTURE row's RETURN KIT.
    pub fn set_endo_steel(&mut self, on: bool) -> Result<(), EditRefusal> {
        self.edit(|draft| draft.set_kind(9000, on))
    }

    fn set_kind(&mut self, code: u16, on: bool) -> Result<(), EditRefusal> {
        if self.design {
            return self.switch_distributed(code, on);
        }
        if carries_family(&self.mech.config, i32::from(code)) == on {
            return Err(EditRefusal::AlreadyInstalled);
        }
        if on {
            return Err(if code == 9000 {
                EditRefusal::NeedsStructureKit
            } else {
                EditRefusal::NeedsArmourKit
            });
        }
        self.remove_distributed(code)
    }

    fn transaction(
        &mut self,
        action: impl FnOnce(&mut Self) -> Result<(), EditRefusal>,
    ) -> Result<(), EditRefusal> {
        let mut next = self.clone();
        action(&mut next)?;
        next.mech.forget_lost_damage();
        if next.mech.config != self.mech.config
            || next.mech.damaged_parts != self.mech.damaged_parts
            || next.mech.group_fire != self.mech.group_fire
            || next.mech.weapon_sets != self.mech.weapon_sets
            || next.inventory != self.inventory
            || next.distribution != self.distribution
        {
            next.mech.pending_change = true;
        }
        *self = next;
        Ok(())
    }

    fn edit(
        &mut self,
        action: impl FnOnce(&mut Self) -> Result<(), EditRefusal>,
    ) -> Result<(), EditRefusal> {
        if self.distribution.is_some() {
            return Err(EditRefusal::IncompleteRefit);
        }
        self.transaction(action)
    }

    /// **A fitted weapon put in a weapon group** (tester feedback item 23;
    /// OpenMercs's own, the original sets groups in the cockpit and keeps
    /// none): `weapon` is its place in the configuration's weapons, `group`
    /// one of the five from zero. The group is the configuration's own
    /// field, the one a mission seats the weapon by
    /// (`MekWeapon::constructor_selector`), so it is saved with the Mech
    /// as its configuration is. It costs nothing and weighs nothing: the
    /// customisation cost reads armour, criticals and the engine.
    pub fn set_weapon_group(&mut self, weapon: usize, group: usize) -> Result<(), EditRefusal> {
        self.edit(|draft| {
            if group >= crate::career::WEAPON_GROUPS {
                return Err(EditRefusal::NoSuchGroup);
            }
            let fitted = draft
                .mech
                .config
                .weapons
                .get_mut(weapon)
                .ok_or(EditRefusal::NoSuchWeapon)?;
            // One group: any set the weapon had goes (item 29).
            draft.mech.weapon_sets.remove(&fitted.equipment_code);
            // A weapon fitted here, and some of the archive's, hold the
            // default selector, which reads as the first group: left as it
            // is where the group asked for is the one it already reads as.
            if fitted.constructor_selector() as usize != group {
                fitted.mount_metadata = (fitted.mount_metadata & !0x0f00) | ((group as u32) << 8);
            }
            Ok(())
        })
    }

    /// **A fitted weapon's groups, several or none** (tester feedback item
    /// 29, `RULE` 142): `weapon` its place in the configuration's weapons,
    /// `set` a bit a group (bit 0 group 1). The configuration's one group
    /// stays a member while the weapon has one (the lowest when the set
    /// leaves it), because every rule without sets reads it; the set is kept
    /// with the Mech ([`crate::career::Mech::weapon_sets`]) only where it is
    /// not that one group. Free, as a group is.
    pub fn set_weapon_groups(&mut self, weapon: usize, set: u8) -> Result<(), EditRefusal> {
        self.edit(|draft| {
            if set >> crate::career::WEAPON_GROUPS != 0 {
                return Err(EditRefusal::NoSuchGroup);
            }
            let fitted = draft
                .mech
                .config
                .weapons
                .get_mut(weapon)
                .ok_or(EditRefusal::NoSuchWeapon)?;
            let selector = fitted.constructor_selector();
            if set != 0 && set & crate::career::one_group_set(selector) == 0 {
                let lowest = set.trailing_zeros();
                fitted.mount_metadata = (fitted.mount_metadata & !0x0f00) | (lowest << 8);
            }
            let code = fitted.equipment_code;
            if set == crate::career::one_group_set(fitted.constructor_selector()) {
                draft.mech.weapon_sets.remove(&code);
            } else {
                draft.mech.weapon_sets.insert(code, set);
            }
            Ok(())
        })
    }

    /// **A weapon group's fire mode** (item 23): group fire (`true`) or
    /// chain fire, as the pilot will find it at launch. Free.
    pub fn set_group_fire(&mut self, group: usize, group_fire: bool) -> Result<(), EditRefusal> {
        self.edit(|draft| {
            *draft
                .mech
                .group_fire
                .get_mut(group)
                .ok_or(EditRefusal::NoSuchGroup)? = group_fire;
            Ok(())
        })
    }

    #[must_use]
    pub fn armour_points_allowed(&self) -> i32 {
        self.armour_point_allowance
    }

    fn allowance_from_mass(&self) -> i32 {
        self.points_in(self.armour_allowance)
    }

    /// The points `mass` of this Mech's kind of armour gives.
    fn points_in(&self, mass: i32) -> i32 {
        let alternate = self
            .mech
            .config
            .pieces
            .iter()
            .flat_map(|p| p.active_critical_slots())
            .any(|c| c / 50 == 190);
        let points = if alternate {
            if self.mech.technology_base == 0 {
                19.2
            } else {
                17.92
            }
        } else {
            16.0
        };
        (f64::from(mass) * points / 100.0) as i32
    }

    #[must_use]
    pub fn armour_points(&self) -> i32 {
        self.mech
            .config
            .pieces
            .iter()
            .map(|p| p.armor.max(0) + p.rear_armor.max(0))
            .sum()
    }

    /// The half-ton control and its global-cursor trim, 0x10046EC7. The cursor
    /// stops on the same location if the final point was taken from its front.
    pub fn adjust_armour_allowance(&mut self, delta: i32) -> Result<(), EditRefusal> {
        self.edit(|draft| {
            let allowance = draft.armour_allowance.saturating_add(delta.signum() * 50);
            if allowance < 0 {
                return Err(EditRefusal::ArmourLimit);
            }
            draft.armour_allowance = allowance;
            draft.armour_point_allowance = draft.allowance_from_mass();
            let mut points = draft.armour_points();
            while points > draft.armour_point_allowance {
                let piece = draft
                    .mech
                    .config
                    .pieces
                    .get_mut(draft.trim_cursor)
                    .ok_or(EditRefusal::NoSuchSection)?;
                if piece.armor > 0 {
                    piece.armor -= 1;
                    points -= 1;
                }
                if points <= draft.armour_point_allowance {
                    break;
                }
                if piece.rear_armor > 0 {
                    piece.rear_armor -= 1;
                    points -= 1;
                }
                draft.trim_cursor = (draft.trim_cursor + 1) % 8;
            }
            Ok(())
        })
    }

    pub fn adjust_armour(
        &mut self,
        section: usize,
        side: ArmourSide,
        delta: i32,
    ) -> Result<(), EditRefusal> {
        self.edit(|draft| {
            let max = armour_ceiling(draft.mech.config.tonnage, section)
                .ok_or(EditRefusal::NoSuchSection)?;
            let at_allowance = draft.armour_points() >= draft.armour_points_allowed();
            let piece = draft
                .mech
                .config
                .pieces
                .get_mut(section)
                .ok_or(EditRefusal::NoSuchSection)?;
            if side == ArmourSide::Rear && (piece.rear_armor < 0 || !matches!(section, 1..=3)) {
                return Err(EditRefusal::WrongSection);
            }
            let at_cap = piece.armor.max(0) + piece.rear_armor.max(0) >= max;
            let (value, other) = match side {
                ArmourSide::Front => (&mut piece.armor, &mut piece.rear_armor),
                ArmourSide::Rear => (&mut piece.rear_armor, &mut piece.armor),
            };
            if delta < 0 {
                if *value <= 0 {
                    return Err(EditRefusal::ArmourLimit);
                }
                *value -= 1;
            } else if delta > 0 {
                if at_cap || at_allowance {
                    if *other <= 0 {
                        return Err(EditRefusal::ArmourLimit);
                    }
                    *other -= 1;
                }
                *value += 1;
            }
            Ok(())
        })
    }

    pub fn set_movement(&mut self, movement: i32) -> Result<(), EditRefusal> {
        self.edit(|draft| {
            if !(10..=400).contains(&draft.mech.config.tonnage.saturating_mul(movement)) {
                return Err(EditRefusal::MovementLimit);
            }
            // 0x10046D82 trims 8500 + the current count, then decrements it.
            // Its 0x10046320 helper does not return stock: manual unfit is a
            // different transaction and would invent a capacity veto here.
            while draft.mech.config.jump > movement {
                let code = 8500_i32.wrapping_add(draft.mech.config.jump);
                for piece in &mut draft.mech.config.pieces {
                    for slot in &mut piece.critical_slots {
                        if i32::from(*slot) == code {
                            *slot = 0;
                        }
                    }
                }
                draft.mech.config.jump -= 1;
            }
            draft.mech.config.movement = movement;
            Ok(())
        })
    }

    pub fn remove_critical(&mut self, section: usize, slot: usize) -> Result<(), EditRefusal> {
        let code = self
            .mech
            .config
            .pieces
            .get(section)
            .and_then(|p| p.active_critical_slots().get(slot))
            .copied()
            .ok_or(EditRefusal::NoSuchItem)?;
        if self.distribution.is_some() {
            return self.unassign_refit(section, code);
        }
        self.edit(|draft| draft.remove_inner(code))
    }

    fn remove_inner(&mut self, code: u16) -> Result<(), EditRefusal> {
        if code == 0 || code == u16::MAX {
            return Err(EditRefusal::NoSuchItem);
        }
        if (7300..8000).contains(&code) {
            return Err(EditRefusal::FixedCritical);
        }
        // Ferro-fibrous and endo steel slots come out only by a design's
        // switch (item 62) or a career's RETURN KIT (ADR 0295).
        if !self.clears_kind_by_hand && switch_reserved(code) {
            let structure = i32::from(code) / 50 == ALTERNATE_STRUCTURE_FAMILY / 50;
            return Err(if self.design {
                EditRefusal::ReservedBySwitch { structure }
            } else {
                EditRefusal::ReservedByKit { structure }
            });
        }
        if matches!(code / 10, 900 | 950) {
            return self.remove_distributed(code / 10 * 10);
        }
        if matches!(code / 50 * 50, 7050 | 7100 | 7150 | 7200 | 7250) {
            if self.mode == Mode::MercenaryCommander
                && self.inventory.iter().map(slot_cost).sum::<i32>() + removal_space(code)
                    > DROPSHIP_CAPACITY_SLOTS
            {
                return Err(EditRefusal::Capacity);
            }
            // 0x100139A2 clears these codes through 0x10013E40, then returns
            // from its unhandled equipment branch without an inventory item.
            for piece in &mut self.mech.config.pieces {
                let active = piece.active_critical_slots().len();
                for slot in &mut piece.critical_slots[..active] {
                    if *slot == code {
                        *slot = 0;
                    }
                }
            }
            return Ok(());
        }
        let config = &mut self.mech.config;
        let (class, index, value) = if code < 7000 {
            let index = usize::from(code / 100);
            let row = catalog::SHELL_WEAPONS
                .get(index)
                .ok_or(EditRefusal::NoSuchItem)?;
            (ItemClass::Weapon, index as i32, row.purchase_value)
        } else if code >= 10000 {
            let ammo = config
                .ammunition
                .iter()
                .find(|a| a.ammunition_code == u32::from(code))
                .ok_or(EditRefusal::NoSuchItem)?;
            let index = (ammo.weapon_code / 100) as usize;
            let row = catalog::SHELL_WEAPONS
                .get(index)
                .ok_or(EditRefusal::NoSuchItem)?;
            (ItemClass::Ammunition, index as i32, row.ammunition_value)
        } else {
            let index = match code / 50 * 50 {
                8000 => {
                    if has_double_heat_sinks(config) {
                        2
                    } else {
                        1
                    }
                }
                8500 => 6,
                9550 => 5,
                7000 => 10,
                _ => return Err(EditRefusal::NoSuchItem),
            };
            (ItemClass::Equipment, index, returned_value(index))
        };
        let item = Item {
            class,
            catalog_index: index,
            value,
            installed: None,
            damaged: self.mech.damaged_parts.contains(&code),
        };
        if self.mode == Mode::MercenaryCommander
            && self.inventory.iter().map(slot_cost).sum::<i32>() + removal_space(code)
                > DROPSHIP_CAPACITY_SLOTS
        {
            return Err(EditRefusal::Capacity);
        }
        for piece in &mut config.pieces {
            for slot in &mut piece.critical_slots {
                if *slot == code {
                    *slot = 0;
                }
            }
        }
        match class {
            ItemClass::Weapon => {
                if let Some(index) = config
                    .weapons
                    .iter()
                    .position(|w| w.equipment_code == u32::from(code))
                {
                    config.weapons.remove(index);
                }
                config.weapon_count = config.weapons.len() as u32;
            }
            ItemClass::Ammunition => {
                config
                    .ammunition
                    .retain(|a| a.ammunition_code != u32::from(code));
                config.ammunition_count = config.ammunition.len() as u32;
            }
            ItemClass::Equipment => match index {
                1 | 2 => config.base_cooling -= if has_double_heat_sinks(config) { 2 } else { 1 },
                6 => config.jump = (config.jump - 1).max(0),
                5 => {
                    for piece in &mut config.pieces {
                        if !piece.critical_slots.iter().any(|c| c / 50 == 191) {
                            piece.location_metadata &= !0x100;
                        }
                    }
                }
                _ => {}
            },
        }
        self.take_off(item);
        if class == ItemClass::Equipment && matches!(index, 1 | 2) {
            self.refresh_cooling();
        }
        Ok(())
    }

    pub fn place_critical(
        &mut self,
        inventory_index: usize,
        section: usize,
    ) -> Result<(), EditRefusal> {
        self.edit(|draft| draft.making_way(|draft| draft.place_inner(inventory_index, section)))
    }

    fn place_inner(&mut self, inventory_index: usize, section: usize) -> Result<(), EditRefusal> {
        let item = self
            .inventory
            .get(inventory_index)
            .cloned()
            .ok_or(EditRefusal::NoSuchItem)?;
        if item.damaged {
            return Err(EditRefusal::DamagedStock);
        }
        if section >= self.mech.config.pieces.len() || section >= 8 {
            return Err(EditRefusal::NoSuchSection);
        }
        if item.class == ItemClass::Equipment {
            match item.catalog_index {
                3 => return self.convert_heat_sinks(true),
                4 => return self.convert_heat_sinks(false),
                // A career's kit reserves its slots in the one edit (ADR
                // 0295); a design's stored edits, and a career's recorded
                // before it, assign them by hand as the original does.
                7 | 8 if self.design || self.assigns_refits_by_hand => {
                    return self.start_distributed(item.catalog_index);
                }
                7 | 8 => return self.fit_kit(inventory_index),
                _ => {}
            }
        }
        let held = held_for_repair(&self.baseline);
        let config = &mut self.mech.config;
        let (base, slots) = match item.class {
            ItemClass::Weapon => {
                if config.weapons.len() >= 14 {
                    return Err(EditRefusal::WeaponLimit);
                }
                let row = usize::try_from(item.catalog_index)
                    .ok()
                    .and_then(|i| catalog::SHELL_WEAPONS.get(i))
                    .ok_or(EditRefusal::NoSuchItem)?;
                if matches!(item.catalog_index, 34 | 65) && !matches!(section, 1 | 3 | 4 | 5) {
                    return Err(EditRefusal::WrongSection);
                }
                (item.catalog_index * 100, row.critical_slots)
            }
            ItemClass::Ammunition => {
                if config.ammunition.len() >= 25 {
                    return Err(EditRefusal::AmmoLimit);
                }
                if !(0..66).contains(&item.catalog_index) {
                    return Err(EditRefusal::NoSuchItem);
                }
                (10000 + item.catalog_index * 100, 1)
            }
            ItemClass::Equipment => match item.catalog_index {
                1 | 2 => {
                    // **A Mech's heat-sink kind is its own (ADR 0285, a
                    // departure in both rulesets).** It covers the ten sinks
                    // in the engine, so a Mech with none fitted has one all
                    // the same, and the lab shows it. Only a kit changes it,
                    // or the switch of a design's lab. A sink of the other
                    // kind is refused whether or not one is fitted, with
                    // what to do named.
                    //
                    // The original, 0x10014703: with no external sink fitted
                    // the sink being placed decides the kind, in either
                    // direction, with no kit and nothing said; with one
                    // fitted, 0x100147EF refuses the other kind. That rule
                    // is kept for doing a stored design's edits again
                    // (`first_sink_deciding`) and for nothing else.
                    let double = item.catalog_index == 2;
                    let strict = !self.first_sink_decides;
                    if !strict
                        && !config
                            .pieces
                            .iter()
                            .flat_map(|p| p.active_critical_slots())
                            .any(|c| *c / 100 == 80)
                    {
                        config.trailer_unknown[1] = i32::from(double);
                        config.base_cooling = if double { 20 } else { 10 };
                    }
                    if double != has_double_heat_sinks(config) {
                        return Err(match (self.design, double) {
                            (false, true) => EditRefusal::NeedsUpgradeKit,
                            (false, false) => EditRefusal::NeedsDowngradeKit,
                            (true, true) => EditRefusal::SetToSingles,
                            (true, false) => EditRefusal::SetToDoubles,
                        });
                    }
                    (
                        8000,
                        heat_sink_slots_each(config, self.mech.technology_base),
                    )
                }
                6 => {
                    if matches!(section, 0 | 4 | 5) {
                        return Err(EditRefusal::WrongSection);
                    }
                    if config.jump >= config.movement {
                        return Err(EditRefusal::MovementLimit);
                    }
                    (8500, 1)
                }
                5 => {
                    if self.mech.technology_base == 0 {
                        return Err(EditRefusal::IntrinsicCase);
                    }
                    if config.pieces[section]
                        .active_critical_slots()
                        .iter()
                        .any(|c| c / 50 == 191)
                    {
                        return Err(EditRefusal::AlreadyInstalled);
                    }
                    (9550, 1)
                }
                10 => {
                    if config
                        .pieces
                        .iter()
                        .flat_map(|p| p.active_critical_slots())
                        .any(|c| c / 50 == 140)
                    {
                        return Err(EditRefusal::AlreadyInstalled);
                    }
                    (
                        7000,
                        (config.tonnage * 100
                            / if self.mech.technology_base == 0 {
                                25
                            } else {
                                20
                            }
                            + 50)
                            / 100,
                    )
                }
                0 | 9 => return Err(EditRefusal::NotARefit),
                _ => return Err(EditRefusal::NoSuchItem),
            },
        };
        let instance_limit = if item.class == ItemClass::Ammunition {
            20
        } else {
            49
        };
        let code = (1..=instance_limit)
            // MASC stays at literal 7000 in 0x100147EF; the other families
            // pass through their instance allocator.
            .map(|i| {
                if base == 7000 {
                    7000
                } else {
                    (base + i) as u16
                }
            })
            .find(|code| {
                !config
                    .pieces
                    .iter()
                    .flat_map(|p| p.active_critical_slots())
                    .any(|c| c == code)
                    && !config
                        .ammunition
                        .iter()
                        .any(|a| a.ammunition_code == u32::from(*code))
            })
            .ok_or(EditRefusal::NoSpace)?;
        let mut destinations = vec![section];
        if item.class == ItemClass::Weapon && matches!(item.catalog_index, 34 | 65) {
            destinations.push(match section {
                1 => 4,
                4 => 1,
                3 => 5,
                _ => 3,
            });
        }
        let mut remaining = slots;
        for (destination_index, destination) in destinations.into_iter().enumerate() {
            // The paired section of a two-section weapon, which a
            // configuration short of its eight pieces may not have.
            let Some(piece) = config.pieces.get_mut(destination) else {
                return Err(EditRefusal::NoSuchSection);
            };
            for slot in 0..piece.active_critical_slots().len() {
                let protected = (destination_index == 0
                    && self
                        .baseline
                        .config
                        .pieces
                        .get(destination)
                        .is_some_and(|p| (7251..=7699).contains(&p.critical_slots[slot])))
                    || held.get(destination).is_some_and(|row| row[slot].is_some());
                if remaining > 0 && piece.critical_slots[slot] == 0 && !protected {
                    piece.critical_slots[slot] = code;
                    remaining -= 1;
                }
            }
        }
        if remaining != 0 || slots <= 0 {
            return Err(EditRefusal::NoSpace);
        }
        match item.class {
            ItemClass::Weapon => {
                config.weapons.push(MekWeapon {
                    equipment_code: code.into(),
                    weapon_class: item.catalog_index as u32,
                    instance: u32::from(code % 100),
                    mount_metadata: u32::MAX,
                });
                config.weapon_count = config.weapons.len() as u32;
            }
            ItemClass::Ammunition => {
                config.ammunition.push(MekAmmunition {
                    ammunition_code: code.into(),
                    weapon_code: (item.catalog_index * 100 + 1) as u32,
                });
                config.ammunition_count = config.ammunition.len() as u32;
            }
            ItemClass::Equipment => match item.catalog_index {
                1 | 2 => config.base_cooling += if has_double_heat_sinks(config) { 2 } else { 1 },
                6 => config.jump += 1,
                5 => config.pieces[section].location_metadata |= 0x100,
                _ => {}
            },
        }
        self.use_up(inventory_index);
        if item.class == ItemClass::Equipment && matches!(item.catalog_index, 1 | 2) {
            self.refresh_cooling();
        }
        Ok(())
    }
}

/// **A Mech saved without fixed components it should hold, mended**
/// (tester feedback item 55, careers saved before the fix). A salvaged
/// Mech whose section had been destroyed came into the hangar with that
/// section's cockpit, sensors, life support or actuators gone from both its
/// configuration and its repair reference, so the lab counted their slots
/// free and let parts be fitted there.
///
/// `stock` is an archive configuration of the Mech's chassis. `None` when
/// its fixed components disagree with the ones the Mech still holds (another
/// variant; nothing is changed). Otherwise every slot where the stock holds
/// a fixed component that neither the configuration nor the reference does
/// gets it back: in the repair reference always, and in the configuration
/// too where the section stands; a destroyed section's are repaired with it.
/// A part fitted there comes off whole as the lab removes it and is
/// returned with the slots restored. The engine is left alone, since a
/// refit moves it. Returns the slots restored and the parts.
#[must_use]
pub fn restore_fixed_components(mech: &mut Mech, stock: &MekConfig) -> Option<(usize, Vec<Item>)> {
    let mended = |code: u16| fixed_component(code) && code / 50 * 50 != 7850;
    let reference = mech.repair_config.as_ref();
    let mut missing = Vec::new();
    for (section, live) in mech.config.pieces.iter().enumerate().take(8) {
        let wanted = stock.pieces.get(section)?;
        let kept = reference.and_then(|r| r.pieces.get(section));
        for slot in 0..live.active_critical_slots().len() {
            let held = [Some(live), kept]
                .into_iter()
                .flatten()
                .map(|p| p.critical_slots[slot])
                .find(|&c| mended(c));
            let want = wanted.critical_slots[slot];
            match held {
                Some(code) if code / 50 != want / 50 => return None,
                Some(_) => {}
                None if mended(want) => missing.push((section, slot, want)),
                None => {}
            }
        }
    }
    if missing.is_empty() {
        return Some((0, Vec::new()));
    }
    // A slot of ferro-fibrous armour or endo steel in a component's place
    // clears its kind and returns the kit, as this mend always did (ADR
    // 0295 refuses that by hand in a career's lab).
    let mut copy = WorkingCopy::new(mech, &[], Mode::Mercenary).kind_cleared_by_hand();
    let mut removed = Vec::new();
    let mut restored = Vec::new();
    for &(section, slot, code) in &missing {
        let fitted = copy.mech.config.pieces[section].critical_slots[slot];
        if fitted != 0 {
            // Never destroy what cannot be returned: the slot keeps it.
            if copy.remove_inner(fitted).is_err() {
                continue;
            }
            removed.push(fitted);
        }
        restored.push((section, slot, code));
    }
    let returned = std::mem::take(&mut copy.inventory);
    mech.config = copy.mech.config;
    mech.forget_lost_damage();
    let reference = mech
        .repair_config
        .get_or_insert_with(|| mech.config.clone());
    for piece in &mut reference.pieces {
        for cell in &mut piece.critical_slots {
            if removed.contains(cell) {
                *cell = 0;
            }
        }
    }
    reference
        .weapons
        .retain(|w| !removed.contains(&(w.equipment_code as u16)));
    reference
        .ammunition
        .retain(|a| !removed.contains(&(a.ammunition_code as u16)));
    reference.weapon_count = reference.weapons.len() as u32;
    reference.ammunition_count = reference.ammunition.len() as u32;
    for &(section, slot, code) in &restored {
        reference.pieces[section].critical_slots[slot] = code;
        let piece = &mut mech.config.pieces[section];
        if piece.internal > 0 {
            piece.critical_slots[slot] = code;
        }
    }
    Some((restored.len(), returned))
}

#[cfg(test)]
mod tests {
    use super::super::tests::mech;
    use super::*;

    /// A Commando whose head was destroyed: its life support, sensors and
    /// cockpit gone from the configuration and kept in the repair
    /// reference, and three empty six-slot sections for room.
    fn head_kept_for_repair() -> Mech {
        let mut lost = mech("cmd", 3025);
        for piece in &mut lost.config.pieces[5..] {
            piece.critical_slot_count = 6;
        }
        lost.config.pieces[0].critical_slots = [0; 12];
        lost.config.pieces[0].critical_slot_count = 6;
        let mut reference = lost.config.clone();
        reference.pieces[0].critical_slots[..6].copy_from_slice(&[7900, 7700, 7750, 0, 7700, 7900]);
        lost.repair_config = Some(reference);
        lost
    }

    /// **A destroyed fixed component holds its slot** (tester feedback
    /// item 55): the head takes a part in its one open slot and refuses
    /// the next; ferro-fibrous armour's criticals do the same.
    #[test]
    fn slots_held_for_repair_take_no_part() {
        let lost = head_kept_for_repair();
        let laser = Item {
            class: ItemClass::Weapon,
            catalog_index: 56,
            value: 1,
            installed: None,
            damaged: false,
        };
        let mut draft = WorkingCopy::new(&lost, &[laser.clone(), laser], Mode::MercenaryCommander);
        draft.place_critical(0, 0).unwrap();
        let head = draft.mech.config.pieces[0].critical_slots;
        assert_eq!(
            head[..6].iter().map(|c| *c != 0).collect::<Vec<_>>(),
            [false, false, false, true, false, false],
            "{head:?}"
        );
        assert_eq!(draft.place_critical(0, 0), Err(EditRefusal::NoSpace));

        let kit = Item {
            class: ItemClass::Equipment,
            catalog_index: 7,
            value: 1,
            installed: None,
            damaged: false,
        };
        // Assigned by hand, as edits recorded before ADR 0295 are done.
        let mut draft =
            WorkingCopy::new(&lost, std::slice::from_ref(&kit), Mode::MercenaryCommander)
                .refits_assigned_by_hand();
        draft.place_critical(0, 5).unwrap();
        draft.assign_refit(0).unwrap();
        assert_eq!(draft.assign_refit(0), Err(EditRefusal::NoSpace));
        // Reserved (ADR 0295): never a held slot, nor the head.
        let mut lost = lost;
        lost.config.pieces[2].critical_slots[..3].fill(0);
        lost.config.pieces[2].critical_slot_count = 3;
        let mut reference = lost.repair_config.clone().unwrap();
        reference.pieces[2] = lost.config.pieces[2].clone();
        reference.pieces[2].critical_slots[0] = 7700;
        lost.repair_config = Some(reference);
        let mut draft = WorkingCopy::new(&lost, &[kit], Mode::MercenaryCommander);
        draft.place_critical(0, 5).unwrap();
        let ferro = |section: usize| {
            draft.mech.config.pieces[section].critical_slots[..3]
                .iter()
                .map(|c| *c == 9500)
                .collect::<Vec<_>>()
        };
        assert_eq!(ferro(2), [false, true, true], "the held slot kept");
        assert!(!draft.mech.config.pieces[0].critical_slots.contains(&9500));
    }

    #[test]
    fn a_front_rear_transfer_sets_pending_but_costs_nothing() {
        let baseline = mech("cmd", 3025);
        let mut draft = WorkingCopy::new(&baseline, &[], Mode::MercenaryCommander);
        draft.adjust_armour(1, ArmourSide::Front, 1).unwrap();
        assert_eq!(
            (
                draft.mech.config.pieces[1].armor,
                draft.mech.config.pieces[1].rear_armor
            ),
            (9, 3)
        );
        assert!(draft.mech.pending_change);
        assert_eq!(customisation_cost(&draft.mech.config, &baseline.config), 0);
        let unchanged = draft.clone();
        assert_eq!(
            draft.adjust_armour(0, ArmourSide::Rear, 1),
            Err(EditRefusal::WrongSection)
        );
        assert_eq!(draft, unchanged);
    }

    /// **A kit hands the sinks back as what they were, and only a kit
    /// changes the kind** (ADR 0285), in the career's lab and the novice's: the upgrade returns the singles as
    /// singles and makes no double; a single is then refused, so the kit
    /// cannot be undone unseen; a double the player owns fits; the downgrade
    /// returns that double as one double, whatever cells it took. A sink
    /// with no room changes nothing.
    #[test]
    fn a_kit_returns_the_sinks_as_they_were_and_alone_changes_the_kind() {
        // A Mech with no sink fitted has a kind too, in either career.
        for mode in [Mode::Mercenary, Mode::MercenaryCommander] {
            let bare = mech("cmd", 3025);
            let mut draft = WorkingCopy::new(&bare, &[sink(2), sink(1)], mode);
            let before = draft.clone();
            assert_eq!(
                draft.place_critical(0, 3),
                Err(EditRefusal::NeedsUpgradeKit)
            );
            assert_eq!(draft, before);
        }
        // **MASC's tonnes and slots** (ADR 0320 leaves them as the original's
        // lab has them): a twentieth of an Inner Sphere Mech and a
        // twenty-fifth of a Clan one, rounded, which is the mark the
        // simulation gives it.
        for tonnage in (20..=100).step_by(5) {
            for technology_base in [0, 1] {
                let mut baseline = mech("cmd", 3025);
                baseline.technology_base = technology_base;
                baseline.config.tonnage = tonnage;
                baseline.config.pieces[3].critical_slot_count = 12;
                baseline.config.pieces[3].critical_slots = [0; 12];
                let mut draft = WorkingCopy::new(&baseline, &[sink(10)], Mode::MercenaryCommander);
                let masc = at(&draft, 10);
                draft.place_critical(masc, 3).unwrap();
                let slots = draft.mech.config.pieces[3]
                    .active_critical_slots()
                    .iter()
                    .filter(|code| **code == 7000)
                    .count();
                let mark = mercs_sim::masc::tier(tonnage, technology_base == 0).mark;
                assert_eq!(
                    slots,
                    usize::from(mark),
                    "{tonnage} t, base {technology_base}"
                );
                assert_eq!(
                    crate::lab::tonnage(&draft.mech.config, technology_base).supercharger,
                    i32::from(mark) * 100,
                    "{tonnage} t, base {technology_base}"
                );
            }
        }
        for (technology_base, cells) in [(1, 3), (0, 2)] {
            let mut baseline = mech("cmd", 3025);
            baseline.technology_base = technology_base;
            // Two single sinks in the right torso, and room for more.
            baseline.config.pieces[3].critical_slot_count = 9;
            baseline.config.pieces[3].critical_slots[1] = 8001;
            baseline.config.pieces[3].critical_slots[2] = 8002;
            baseline.config.base_cooling = 12;
            let stock = [sink(3), sink(4), sink(2)];
            let mut draft = WorkingCopy::new(&baseline, &stock, Mode::MercenaryCommander);
            let count = |draft: &WorkingCopy, index| {
                draft
                    .inventory
                    .iter()
                    .filter(|i| i.catalog_index == index)
                    .count()
            };

            let kit = at(&draft, 3);
            draft.place_critical(kit, 3).unwrap();
            assert!(has_double_heat_sinks(&draft.mech.config));
            assert_eq!(draft.mech.config.base_cooling, 20, "the sinks came off");
            assert_eq!(
                count(&draft, 1),
                2,
                "and came back as the singles they were"
            );
            assert_eq!(count(&draft, 2), 1, "no double was made");
            assert_eq!(
                draft.inventory[at(&draft, 1)].value,
                catalog::CRITICAL_EQUIPMENT[1].value_per_critical
            );
            assert_eq!(
                draft.place_critical(kit, 3),
                Err(EditRefusal::AlreadyInstalled)
            );

            // The singles do not go back on: the kit is not undone unseen.
            let before = draft.clone();
            let single = at(&draft, 1);
            for section in 0..8 {
                assert_eq!(
                    draft.place_critical(single, section),
                    Err(EditRefusal::NeedsDowngradeKit)
                );
            }
            // No room in the head for a double: nothing changes either.
            let double = at(&draft, 2);
            assert_eq!(draft.place_critical(double, 0), Err(EditRefusal::NoSpace));
            assert_eq!(draft, before);

            draft.place_critical(double, 3).unwrap();
            assert_eq!(draft.mech.config.base_cooling, 22);
            assert_eq!(
                draft.mech.config.pieces[3]
                    .active_critical_slots()
                    .iter()
                    .filter(|c| **c / 100 == 80)
                    .count(),
                cells
            );
            assert_eq!(count(&draft, 2), 0, "a career's part is used up");

            let kit = at(&draft, 4);
            draft.place_critical(kit, 3).unwrap();
            assert!(!has_double_heat_sinks(&draft.mech.config));
            assert_eq!(draft.mech.config.base_cooling, 10);
            assert_eq!(count(&draft, 2), 1, "one double back, not one a cell");
            assert_eq!(count(&draft, 1), 2);
            let double = at(&draft, 2);
            assert_eq!(
                draft.place_critical(double, 3),
                Err(EditRefusal::NeedsUpgradeKit),
                "refused with none fitted too"
            );
            let single = at(&draft, 1);
            draft.place_critical(single, 3).unwrap();
            assert_eq!(draft.mech.config.base_cooling, 11);
            assert!(EditRefusal::NeedsUpgradeKit.message().contains("Upgrade"));
            assert!(
                EditRefusal::NeedsDowngradeKit
                    .message()
                    .contains("Downgrade")
            );
        }
    }

    /// **A design's lab sets the kind by its switch** (ADR 0285): placing
    /// a sink never changes it; the switch takes the fitted sinks off, back
    /// to the lab's stock as what they were; a career's lab refuses the
    /// switch and names the kit.
    #[test]
    fn a_designs_lab_sets_the_kind_by_its_switch_and_a_careers_refuses_it() {
        let mut baseline = mech("cmd", 3025);
        baseline.config.pieces[3].critical_slot_count = 9;
        baseline.config.pieces[3].critical_slots[1] = 8001;
        baseline.config.base_cooling = 11;
        let parts = [sink(1), sink(2)];
        let mut draft = WorkingCopy::new(&baseline, &parts, Mode::Mercenary).for_a_design();
        let before = draft.clone();
        assert_eq!(draft.place_critical(1, 3), Err(EditRefusal::SetToSingles));
        assert_eq!(
            draft.set_heat_sink_kind(false),
            Err(EditRefusal::AlreadyInstalled)
        );
        assert_eq!(draft, before);
        assert!(EditRefusal::SetToSingles.message().contains("Whole Mech"));

        draft.set_heat_sink_kind(true).unwrap();
        assert!(has_double_heat_sinks(&draft.mech.config));
        assert!(draft.mech.pending_change);
        assert_eq!(draft.mech.config.base_cooling, 20);
        assert_eq!(draft.inventory.len(), 3, "the single is back in stock");
        assert_eq!(draft.inventory[2].catalog_index, 1);
        assert_eq!(
            draft.place_critical(0, 3),
            Err(EditRefusal::SetToDoubles),
            "with none fitted too"
        );
        draft.place_critical(1, 3).unwrap();
        assert_eq!(draft.mech.config.base_cooling, 22);
        assert_eq!(draft.inventory.len(), 3, "a design's part is not used up");
        draft.set_heat_sink_kind(false).unwrap();
        assert_eq!(draft.mech.config.base_cooling, 10);
        assert_eq!(draft.inventory[3].catalog_index, 2, "one double back");

        for mode in [Mode::Mercenary, Mode::MercenaryCommander] {
            let mut career = WorkingCopy::new(&baseline, &parts, mode);
            let before = career.clone();
            assert_eq!(
                career.set_heat_sink_kind(true),
                Err(EditRefusal::NeedsUpgradeKit)
            );
            assert_eq!(career, before);
        }
    }

    /// **A stored design's edits are done again under the original's
    /// rule**: a design saved before ADR 0285 that took its sinks off and
    /// fitted the other kind still makes the Mech it made, and every edit
    /// today's lab accepts gives the same Mech under it.
    #[test]
    fn a_stored_designs_edits_replay_under_the_first_sink_rule() {
        let mut baseline = mech("cmd", 3025);
        baseline.config.pieces[3].critical_slot_count = 9;
        baseline.config.pieces[3].critical_slots[1] = 8001;
        baseline.config.base_cooling = 11;
        let parts = [sink(1), sink(2)];
        let mut old = WorkingCopy::new(&baseline, &parts, Mode::Mercenary)
            .for_a_design()
            .first_sink_deciding();
        // As a designer did it before: the single off, a double on.
        assert_eq!(
            old.place_critical(1, 3),
            Err(EditRefusal::SetToSingles),
            "refused while one of the other kind is fitted, as it was"
        );
        old.remove_critical(3, 1).unwrap();
        old.place_critical(1, 3).unwrap();
        assert!(has_double_heat_sinks(&old.mech.config));
        assert_eq!(old.mech.config.base_cooling, 22);

        // Today's way to the same Mech, played under both rules.
        let today = |mut draft: WorkingCopy| {
            draft.set_heat_sink_kind(true).unwrap();
            draft.place_critical(1, 3).unwrap();
            draft.mech.config
        };
        let strict = today(WorkingCopy::new(&baseline, &parts, Mode::Mercenary).for_a_design());
        let replayed = today(
            WorkingCopy::new(&baseline, &parts, Mode::Mercenary)
                .for_a_design()
                .first_sink_deciding(),
        );
        assert_eq!(strict, replayed);
        assert_eq!(strict, old.mech.config);
    }

    /// The slots of one critical code in each of the eight sections.
    fn per_section(draft: &WorkingCopy, code: u16) -> Vec<usize> {
        draft
            .mech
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

    /// **A design's armour and structure switches do what a career's kits
    /// do, in one edit** (ADR 0286): fourteen criticals on the Inner
    /// Sphere base, by the reserved slots' order (item 62); the structure's mass
    /// halved, the armour's points per ton raised and its allowance with
    /// them; thrown back, the Mech it was. No kit comes into the lab's
    /// stock either way, and a career's lab refuses both and names the kit.
    #[test]
    fn a_designs_lab_switches_armour_and_structure_as_the_kits_do() {
        let mut baseline = mech("cmd", 3025);
        for piece in &mut baseline.config.pieces {
            piece.critical_slot_count = 12;
        }
        let parts = [sink(1)];
        for mode in [Mode::Mercenary, Mode::MercenaryCommander] {
            let mut career = WorkingCopy::new(&baseline, &parts, mode);
            let before = career.clone();
            assert_eq!(
                career.set_endo_steel(true),
                Err(EditRefusal::NeedsStructureKit)
            );
            assert_eq!(
                career.set_ferro_fibrous(true),
                Err(EditRefusal::NeedsArmourKit)
            );
            assert_eq!(career, before);
        }
        assert!(
            EditRefusal::NeedsStructureKit
                .message()
                .contains("Endo steel kit")
        );

        let mut draft = WorkingCopy::new(&baseline, &parts, Mode::Mercenary).for_a_design();
        let tons = |draft: &WorkingCopy| tonnage(&draft.mech.config, draft.mech.technology_base);
        assert_eq!(tons(&draft).structure, 250);
        draft.set_endo_steel(true).unwrap();
        assert!(draft.mech.pending_change);
        assert_eq!(tons(&draft).structure, 125, "a twentieth of 25 t");
        assert_eq!(
            per_section(&draft, 9000),
            [0, 3, 8, 3, 0, 0, 0, 0],
            "14 criticals: the centre torso, then the side torsos, the fuller last (item 62)"
        );
        assert_eq!(draft.inventory.len(), 1, "no kit in the stock");
        assert_eq!(
            draft.set_endo_steel(true),
            Err(EditRefusal::AlreadyInstalled)
        );

        let points = draft.armour_points();
        let standard = tons(&draft).armour;
        draft.set_ferro_fibrous(true).unwrap();
        assert_eq!(draft.armour_points(), points, "the points stay");
        assert!(tons(&draft).armour < standard, "at 17.92 points a ton");
        assert_eq!(
            draft.armour_points_allowed(),
            (f64::from(draft.armour_allowance) * 17.92 / 100.0) as i32
        );
        assert_eq!(per_section(&draft, 9500).iter().sum::<usize>(), 14);

        draft.set_ferro_fibrous(false).unwrap();
        assert_eq!(tons(&draft).armour, standard);
        assert_eq!(draft.armour_allowance, standard);
        assert_eq!(draft.armour_points_allowed(), points);
        draft.set_endo_steel(false).unwrap();
        assert_eq!(draft.mech.config, baseline.config, "thrown back, as it was");
        assert_eq!(draft.inventory.len(), 1);
    }

    /// **A switch the Mech has no room for is refused with the counts**
    /// and changes nothing (ADR 0286), as the XL engine is: seven criticals
    /// on the Clan base, fourteen on the Inner Sphere's, against every
    /// empty slot of the eight sections. A switch waits for a refit in
    /// progress, and a Mech that ships with the structure switches it off.
    #[test]
    fn a_switch_without_room_is_refused_with_the_counts() {
        let mut baseline = mech("cmd", 3025);
        baseline.config.pieces[7].critical_slot_count = 12;
        let mut draft = WorkingCopy::new(&baseline, &[], Mode::Mercenary).for_a_design();
        let before = draft.clone();
        let refusal = EditRefusal::RefitSpace {
            structure: true,
            required: 14,
            free: 12,
        };
        assert_eq!(draft.set_endo_steel(true), Err(refusal));
        assert_eq!(draft, before);
        assert_eq!(
            refusal.detail(),
            "Cannot fit endo steel. Need 14 free slots. 12 free."
        );
        assert_eq!(
            draft.set_ferro_fibrous(true),
            Err(EditRefusal::RefitSpace {
                structure: false,
                required: 14,
                free: 12,
            })
        );

        baseline.technology_base = 0;
        let mut clan = WorkingCopy::new(&baseline, &[], Mode::Mercenary).for_a_design();
        clan.set_endo_steel(true).unwrap();
        assert_eq!(per_section(&clan, 9000), [0, 0, 0, 0, 0, 0, 0, 7]);

        clan.distribution = Some(DistributedRefit {
            code: 9500,
            remaining: 7,
            total: 7,
        });
        assert_eq!(
            clan.set_endo_steel(false),
            Err(EditRefusal::IncompleteRefit)
        );
        clan.distribution = None;

        let mut shipped = baseline.clone();
        shipped.config.pieces[7].critical_slots[..7].fill(9000);
        let mut draft = WorkingCopy::new(&shipped, &[], Mode::Mercenary).for_a_design();
        draft.set_endo_steel(false).unwrap();
        assert_eq!(per_section(&draft, 9000), [0; 8]);
        assert_eq!(draft.mech.config.pieces[7].critical_slots[..7], [0; 7]);
    }

    /// A Commando-keyed Mech whose eight sections have `free` empty slots
    /// each (the head and the legs six slots, the rest twelve), the others
    /// holding a fixed component; no weapons or ammunition.
    fn with_room(free: [usize; 8]) -> Mech {
        let mut mech = mech("cmd", 3025);
        for (section, (piece, free)) in mech.config.pieces.iter_mut().zip(free).enumerate() {
            let count = if matches!(section, 0 | 6 | 7) { 6 } else { 12 };
            piece.critical_slot_count = count as i16;
            piece.critical_slots = [0; 12];
            piece.critical_slots[..count - free].fill(7400);
        }
        let config = &mut mech.config;
        config.weapons.clear();
        config.weapon_count = 0;
        config.ammunition.clear();
        config.ammunition_count = 0;
        mech
    }

    /// The lab's weapon of `slots` criticals that fits one section.
    fn weapon_of(slots: i32) -> Item {
        let index = catalog::SHELL_WEAPONS
            .iter()
            .enumerate()
            .position(|(i, w)| w.critical_slots == slots && !matches!(i, 30 | 32 | 34 | 65))
            .unwrap();
        Item {
            class: ItemClass::Weapon,
            catalog_index: index as i32,
            value: 0,
            installed: None,
            damaged: false,
        }
    }

    /// The criticals of `section` that hold a weapon.
    fn weapon_cells(draft: &WorkingCopy, section: usize) -> usize {
        draft.mech.config.pieces[section]
            .active_critical_slots()
            .iter()
            .filter(|c| (1..7000).contains(*c))
            .count()
    }

    /// **A design's ferro-fibrous and endo steel slots are a reservation
    /// that makes way** (tester feedback item 62): placed centre torso, the
    /// side torsos, the legs, then the arms, never the head; a part fitted
    /// into a section they fill moves as many as it needs to the next free
    /// slot by the same order, and a section with no reservation left
    /// refuses as before.
    #[test]
    fn a_part_fitted_where_reserved_slots_sit_moves_them() {
        let roomy = with_room([1, 3, 2, 3, 2, 2, 2, 2]);
        let parts = [weapon_of(1), weapon_of(2)];
        let mut draft = WorkingCopy::new(&roomy, &parts, Mode::Mercenary).for_a_design();
        draft.set_ferro_fibrous(true).unwrap();
        assert_eq!(
            per_section(&draft, 9500),
            [0, 3, 2, 3, 1, 1, 2, 2],
            "centre, side torsos, legs, arms; the left of equals first"
        );
        draft.place_critical(0, 2).unwrap();
        assert_eq!(weapon_cells(&draft, 2), 1);
        assert_eq!(per_section(&draft, 9500), [0, 3, 1, 3, 2, 1, 2, 2]);
        draft.place_critical(0, 2).unwrap();
        assert_eq!(per_section(&draft, 9500), [0, 3, 0, 3, 2, 2, 2, 2]);
        assert_eq!(
            draft.place_critical(0, 2),
            Err(EditRefusal::NoSpace),
            "nothing reserved left there"
        );
        // A weapon of two slots in the right torso moves two.
        let mut draft = WorkingCopy::new(&roomy, &parts, Mode::Mercenary).for_a_design();
        draft.set_ferro_fibrous(true).unwrap();
        draft.place_critical(1, 3).unwrap();
        assert_eq!(weapon_cells(&draft, 3), 2);
        assert_eq!(per_section(&draft, 9500), [0, 3, 2, 1, 2, 2, 2, 2]);
        // Taken off again, it leaves the reservation where it is.
        let slot = draft.mech.config.pieces[3]
            .active_critical_slots()
            .iter()
            .position(|c| (1..7000).contains(c))
            .unwrap();
        draft.remove_critical(3, slot).unwrap();
        assert_eq!(per_section(&draft, 9500), [0, 3, 2, 1, 2, 2, 2, 2]);
        assert_eq!(weapon_cells(&draft, 3), 0);
    }

    /// **The edit is refused only at the whole Mech's limit, with the
    /// numbers** (item 62), and changes nothing.
    #[test]
    fn a_part_beyond_the_whole_mechs_room_is_refused_with_the_numbers() {
        let roomy = with_room([1, 3, 2, 3, 2, 2, 2, 2]);
        let mut draft = WorkingCopy::new(&roomy, &[weapon_of(3)], Mode::Mercenary).for_a_design();
        draft.set_ferro_fibrous(true).unwrap();
        let before = draft.clone();
        let refusal = draft.place_critical(0, 3).unwrap_err();
        assert_eq!(
            refusal.detail(),
            "Need 3 slots. The Mech has 2 free besides ferro-fibrous armour's 14."
        );
        assert_eq!(draft, before);
    }

    /// **A Commando with both switches thrown takes an XL engine** (item
    /// 62): the side torsos' reserved slots make way for the engine's.
    #[test]
    fn an_xl_engine_fits_after_both_switches() {
        let roomy = with_room([1, 6, 2, 6, 8, 8, 2, 2]);
        let mut draft = WorkingCopy::new(&roomy, &[], Mode::Mercenary).for_a_design();
        draft.set_endo_steel(true).unwrap();
        draft.set_ferro_fibrous(true).unwrap();
        draft.set_alternate_engine(true).unwrap();
        assert!(has_alternate_engine(&draft.mech.config));
        for side in [1, 3] {
            let engine = draft.mech.config.pieces[side]
                .active_critical_slots()
                .iter()
                .filter(|c| **c == 7850)
                .count();
            assert_eq!(engine, 3);
        }
        let reserved = |draft: &WorkingCopy| {
            per_section(draft, 9000)
                .iter()
                .zip(per_section(draft, 9500))
                .map(|(a, b)| a + b)
                .collect::<Vec<_>>()
        };
        assert_eq!(reserved(&draft), [0, 3, 2, 3, 8, 8, 2, 2]);
        assert_eq!(draft.set_alternate_engine(false), Ok(()), "and comes out");
        assert_eq!(
            reserved(&draft),
            [0, 3, 2, 3, 8, 8, 2, 2],
            "nothing moves back"
        );
    }

    /// **A reserved slot cannot be removed by hand in a design's lab**
    /// (item 62): the switch removes the kind, and the refusal names it.
    /// A career's lab removes the kit as before.
    #[test]
    fn a_reserved_slot_is_not_removed_by_hand() {
        let roomy = with_room([1, 3, 2, 3, 2, 2, 2, 2]);
        let mut draft = WorkingCopy::new(&roomy, &[], Mode::Mercenary).for_a_design();
        draft.set_endo_steel(true).unwrap();
        let before = draft.clone();
        let slot = draft.mech.config.pieces[2]
            .active_critical_slots()
            .iter()
            .position(|c| *c == 9000)
            .unwrap();
        let refusal = draft.remove_critical(2, slot).unwrap_err();
        assert!(refusal.message().contains("STRUCTURE"), "{refusal:?}");
        assert_eq!(draft, before);

        // A career's lab refuses it too, and names its row (ADR 0295);
        // edits recorded before that are done again as they were made.
        let mut career = WorkingCopy::new(&before.mech, &[], Mode::Mercenary);
        assert_eq!(
            career.remove_critical(2, slot),
            Err(EditRefusal::ReservedByKit { structure: true })
        );
        let mut career = career.kind_cleared_by_hand();
        career.remove_critical(2, slot).unwrap();
        assert_eq!(per_section(&career, 9000), [0; 8]);
        assert_eq!(career.inventory.len(), 1, "the kit back");

        // A stored design's edits done again: the removal as it was made.
        let mut replay = before.clone().kind_cleared_by_hand();
        replay.remove_critical(2, slot).unwrap();
        assert_eq!(replay.mech.config, career.mech.config);
        assert_eq!(replay.inventory, career.inventory);
    }

    /// **A career's ferro-fibrous or endo steel kit reserves its slots
    /// when it is fitted** (ADR 0295): no assignment by hand, the slots
    /// placed by the design's order (centre torso, side torsos, legs,
    /// arms), the kit taken from the stock as the last assignment took it.
    /// With both kits fitted, the XL engine fits: the reserved slots make
    /// way in a career's lab as in a design's.
    #[test]
    fn a_careers_kits_reserve_their_slots_and_an_xl_engine_fits() {
        let roomy = with_room([1, 6, 2, 6, 8, 8, 2, 2]);
        let mut draft = WorkingCopy::new(&roomy, &[sink(8), sink(7)], Mode::MercenaryCommander);
        draft.place_critical(0, 0).unwrap();
        assert_eq!(draft.distribution, None, "nothing to assign by hand");
        assert_eq!(per_section(&draft, 9000), [0, 6, 2, 6, 0, 0, 0, 0]);
        assert_eq!(draft.inventory, [sink(7)], "the endo steel kit used");
        assert_eq!(tonnage(&draft.mech.config, 1).structure, 125, "a twentieth");
        draft.place_critical(0, 0).unwrap();
        assert_eq!(per_section(&draft, 9500), [0, 0, 0, 0, 5, 5, 2, 2]);
        assert!(draft.inventory.is_empty(), "the ferro-fibrous kit used");
        assert!(draft.mech.pending_change);
        draft.set_alternate_engine(true).unwrap();
        assert!(has_alternate_engine(&draft.mech.config));
        let reserved: usize = per_section(&draft, 9000)
            .iter()
            .chain(&per_section(&draft, 9500))
            .sum();
        assert_eq!(reserved, 28, "every reserved slot kept");
        assert_eq!(
            per_section(&draft, 9000)[0] + per_section(&draft, 9500)[0],
            0
        );
        // A second kit of a kind the Mech has is refused.
        let mut again = WorkingCopy::new(&draft.mech, &[sink(8)], Mode::MercenaryCommander);
        assert_eq!(
            again.place_critical(0, 0),
            Err(EditRefusal::AlreadyInstalled)
        );
    }

    /// **A part fits where a career's reserved slots sit** (ADR 0295): they
    /// make way, and the refusal at the whole Mech's limit names the
    /// numbers, as in a design's lab.
    #[test]
    fn a_weapon_fits_where_a_careers_reserved_slots_sit() {
        let roomy = with_room([1, 3, 2, 3, 2, 2, 2, 2]);
        let mut draft = WorkingCopy::new(
            &roomy,
            &[sink(7), weapon_of(1), weapon_of(3)],
            Mode::MercenaryCommander,
        );
        draft.place_critical(0, 0).unwrap();
        assert_eq!(per_section(&draft, 9500), [0, 3, 2, 3, 1, 1, 2, 2]);
        draft.place_critical(0, 2).unwrap();
        assert_eq!(weapon_cells(&draft, 2), 1);
        assert_eq!(per_section(&draft, 9500), [0, 3, 1, 3, 2, 1, 2, 2]);
        let before = draft.clone();
        let refusal = draft.place_critical(0, 3).unwrap_err();
        assert_eq!(
            refusal.detail(),
            "Need 3 slots. The Mech has 1 free besides ferro-fibrous armour's 14."
        );
        assert_eq!(draft, before);
    }

    /// **A career's reserved slot is not taken out by hand; its row hands
    /// the kit back** (ADR 0295): the refusal names the control, and the
    /// armour's or the structure's edit to standard clears every slot of
    /// the kind and returns the kit to the stock, as removing one did. The
    /// edit to the kind itself stays the kit's.
    #[test]
    fn a_careers_kit_comes_back_by_its_row_and_not_a_slot() {
        let roomy = with_room([1, 3, 2, 3, 2, 2, 2, 2]);
        let mut draft = WorkingCopy::new(&roomy, &[sink(8)], Mode::MercenaryCommander);
        draft.place_critical(0, 0).unwrap();
        let fitted = draft.clone();
        let slot = draft.mech.config.pieces[2]
            .active_critical_slots()
            .iter()
            .position(|c| *c == 9000)
            .unwrap();
        let refusal = draft.remove_critical(2, slot).unwrap_err();
        assert!(refusal.message().contains("RETURN KIT"), "{refusal:?}");
        assert_eq!(draft, fitted);
        assert_eq!(
            draft.set_endo_steel(true),
            Err(EditRefusal::AlreadyInstalled)
        );
        draft.set_endo_steel(false).unwrap();
        assert_eq!(per_section(&draft, 9000), [0; 8]);
        assert_eq!(draft.inventory, [sink(8)], "the kit back");
        assert_eq!(
            draft.set_endo_steel(true),
            Err(EditRefusal::NeedsStructureKit)
        );
        assert_eq!(
            draft.set_ferro_fibrous(false),
            Err(EditRefusal::AlreadyInstalled)
        );
    }

    /// **A kit assigned by hand is not helped by reserved slots** (edits
    /// recorded before ADR 0295 done again): with too few empty slots
    /// beside another kind's reserved ones, the kit is refused for room as
    /// the original refuses it, and no assignment opens that could not be
    /// finished.
    #[test]
    fn a_kit_assigned_by_hand_is_refused_where_only_reserved_slots_are_free() {
        let roomy = with_room([1, 3, 2, 3, 2, 2, 2, 2]);
        let mut fitted = WorkingCopy::new(&roomy, &[sink(8)], Mode::MercenaryCommander);
        fitted.place_critical(0, 0).unwrap();
        let mut by_hand = WorkingCopy::new(&fitted.mech, &[sink(7)], Mode::MercenaryCommander)
            .refits_assigned_by_hand();
        let before = by_hand.clone();
        assert_eq!(by_hand.place_critical(0, 0), Err(EditRefusal::NoSpace));
        assert_eq!(by_hand, before);
        assert!(by_hand.distribution.is_none());
    }

    fn sink(catalog_index: i32) -> Item {
        Item {
            class: ItemClass::Equipment,
            catalog_index,
            value: returned_value(catalog_index),
            installed: None,
            damaged: false,
        }
    }

    fn at(draft: &WorkingCopy, index: i32) -> usize {
        draft
            .inventory
            .iter()
            .position(|i| i.catalog_index == index)
            .unwrap()
    }

    /// **A weapon's groups, several or none** (tester feedback item 29):
    /// a free pending edit; the configuration's one group stays a member
    /// (the lowest when the set leaves it), a set equal to that one group
    /// keeps no entry, a weapon in none keeps its group's bits; one group
    /// asked for afterwards clears the set; a sixth group or a weapon not
    /// there is refused with the draft as it was.
    #[test]
    fn a_weapon_s_groups_are_a_free_pending_edit() {
        let baseline = mech("cmd", 3025);
        let weight = consumed_tonnage(&baseline.config, baseline.technology_base);
        let code = baseline.config.weapons[1].equipment_code;
        let mut draft = WorkingCopy::new(&baseline, &[], Mode::MercenaryCommander);
        draft.set_weapon_groups(1, 0b1).unwrap();
        assert_eq!(draft.mech, baseline, "its own group: nothing pending");
        // Its own group and another: the configuration unchanged, the set
        // alone is pending work.
        let mut alone = WorkingCopy::new(&baseline, &[], Mode::MercenaryCommander);
        alone.set_weapon_groups(1, 0b11).unwrap();
        assert_eq!(alone.mech.config, baseline.config);
        assert!(alone.mech.pending_change, "a set alone is pending");
        draft.set_weapon_groups(1, 0b1_0100).unwrap();
        assert!(draft.mech.pending_change);
        assert_eq!(draft.mech.weapon_set(1), 0b1_0100);
        assert_eq!(
            draft.mech.config.weapons[1].constructor_selector(),
            2,
            "its one group: the lowest of the set"
        );
        assert_eq!(draft.mech.weapon_sets.get(&code), Some(&0b1_0100));
        draft.set_weapon_groups(1, 0).unwrap();
        assert_eq!(draft.mech.weapon_set(1), 0, "in no group");
        assert_eq!(draft.mech.config.weapons[1].constructor_selector(), 2);
        draft.set_weapon_groups(1, 0b100).unwrap();
        assert!(draft.mech.weapon_sets.is_empty(), "its one group again");
        draft.set_weapon_groups(1, 0b110).unwrap();
        draft.set_weapon_group(1, 3).unwrap();
        assert!(
            draft.mech.weapon_sets.is_empty(),
            "one group clears the set"
        );
        assert_eq!(draft.mech.weapon_set(1), 0b1000);
        let before = draft.mech.clone();
        assert_eq!(
            draft.set_weapon_groups(1, 0b10_0000),
            Err(EditRefusal::NoSuchGroup)
        );
        assert_eq!(
            draft.set_weapon_groups(99, 1),
            Err(EditRefusal::NoSuchWeapon)
        );
        assert_eq!(draft.mech, before, "refused, as it was");
        assert_eq!(
            consumed_tonnage(&draft.mech.config, draft.mech.technology_base),
            weight
        );
    }

    /// **A weapon put in a group, and a group's fire mode** (tester
    /// feedback item 23): each is pending work that costs and weighs
    /// nothing; the group is the configuration's own field, its other mount
    /// bits kept; a group or a weapon that is not there is refused with the
    /// draft as it was; and a group asked for that the weapon already
    /// reads as changes nothing.
    #[test]
    fn a_weapon_group_and_a_fire_mode_are_free_pending_edits() {
        let mut baseline = mech("cmd", 3025);
        baseline.config.weapons[2].mount_metadata = 0xabcd_e0f1;
        baseline.config.weapons[3].mount_metadata = u32::MAX;
        let weight = consumed_tonnage(&baseline.config, baseline.technology_base);
        let mut draft = WorkingCopy::new(&baseline, &[], Mode::MercenaryCommander);
        // Already the first group, by a zero selector and by the default.
        draft.set_weapon_group(0, 0).unwrap();
        draft.set_weapon_group(3, 0).unwrap();
        assert_eq!(draft.mech, baseline, "nothing changed, nothing pending");
        draft.set_group_fire(1, false).unwrap();
        assert!(!draft.mech.pending_change, "chain fire is what it had");

        draft.set_weapon_group(2, 4).unwrap();
        assert!(draft.mech.pending_change);
        assert_eq!(draft.mech.config.weapons[2].constructor_selector(), 4);
        assert_eq!(
            draft.mech.config.weapons[2].mount_metadata, 0xabcd_e4f1,
            "only the group's own bits"
        );
        draft.set_weapon_group(3, 1).unwrap();
        assert_eq!(draft.mech.config.weapons[3].constructor_selector(), 1);
        assert_eq!(
            [0, 1].map(|w| draft.mech.config.weapons[w].mount_metadata),
            [0, 0],
            "the others as they were"
        );
        assert_eq!(customisation_cost(&draft.mech.config, &baseline.config), 0);
        assert_eq!(
            consumed_tonnage(&draft.mech.config, draft.mech.technology_base),
            weight
        );

        let mut modes = WorkingCopy::new(&baseline, &[], Mode::MercenaryCommander);
        modes.set_group_fire(1, true).unwrap();
        assert!(modes.mech.pending_change, "a mode alone is pending work");
        assert_eq!(modes.mech.group_fire, [false, true, false, false, false]);
        assert_eq!(modes.mech.config, baseline.config);

        let before = draft.clone();
        for (weapon, group, why) in [
            (4, 0, EditRefusal::NoSuchWeapon),
            (0, 5, EditRefusal::NoSuchGroup),
            (9, 9, EditRefusal::NoSuchGroup),
        ] {
            assert_eq!(draft.set_weapon_group(weapon, group), Err(why));
            assert_eq!(draft, before);
        }
        assert_eq!(draft.set_group_fire(5, true), Err(EditRefusal::NoSuchGroup));
        assert_eq!(draft, before);
    }

    /// **ACCEPT takes the groups and the modes, and charges nothing for
    /// them** (item 23), with an empty balance; a draft never accepted
    /// leaves the owned Mech as it was.
    #[test]
    fn accepting_takes_the_groups_and_modes_at_no_charge() {
        let baseline = mech("cmd", 3025);
        for mode in [Mode::Mercenary, Mode::MercenaryCommander] {
            let mut owned = baseline.clone();
            let mut draft = WorkingCopy::new(&owned, &[], mode);
            draft.set_weapon_group(1, 2).unwrap();
            draft.set_group_fire(2, true).unwrap();
            assert_eq!(owned, baseline, "a draft is not the Mech");
            let mut balance = 0;
            assert_eq!(
                commit(&mut owned, &draft.mech, &mut balance, mode),
                Accept::Committed { cost: 0 }
            );
            assert_eq!(balance, 0);
            assert_eq!(owned.config.weapons[1].constructor_selector(), 2);
            assert_eq!(owned.group_fire, [false, false, true, false, false]);
            assert!(!owned.pending_change && owned.lab_committed);
            // Opened again, the lab shows what was accepted, with nothing
            // pending.
            let again = WorkingCopy::new(&owned, &[], mode);
            assert_eq!(again.mech.group_fire, owned.group_fire);
            assert!(!again.mech.pending_change);
        }
        // Beside paid work the modes ride the same accept, the charge the
        // work's alone.
        let mut owned = baseline.clone();
        let mut draft = WorkingCopy::new(&owned, &[], Mode::MercenaryCommander);
        draft.adjust_armour(4, ArmourSide::Front, -1).unwrap();
        let cost = customisation_cost(&draft.mech.config, &owned.config);
        assert!(cost > 0);
        draft.set_group_fire(0, true).unwrap();
        assert_eq!(customisation_cost(&draft.mech.config, &owned.config), cost);
        let mut balance = cost - 1;
        assert_eq!(
            commit(
                &mut owned,
                &draft.mech,
                &mut balance,
                Mode::MercenaryCommander
            ),
            Accept::Unaffordable { cost }
        );
        assert_eq!(owned, baseline, "a refused accept takes no mode either");
    }

    #[test]
    fn a_failed_placement_rolls_back_slots_records_inventory_and_pending() {
        let mut baseline = mech("cmd", 3025);
        baseline.config.pieces[0].critical_slots.fill(7850);
        let stock = Item {
            class: ItemClass::Weapon,
            catalog_index: 56,
            value: 100,
            installed: None,
            damaged: false,
        };
        let mut draft = WorkingCopy::new(&baseline, &[stock], Mode::MercenaryCommander);
        let before = draft.clone();
        assert_eq!(draft.place_critical(0, 0), Err(EditRefusal::NoSpace));
        assert_eq!(draft, before);
        assert_eq!(draft.remove_critical(0, 0), Err(EditRefusal::FixedCritical));
        assert_eq!(draft, before);
    }

    #[test]
    fn reducing_allowance_trims_points_and_retains_the_cursor() {
        let baseline = mech("cmd", 3025);
        let mut draft = WorkingCopy::new(&baseline, &[], Mode::MercenaryCommander);
        draft.trim_cursor = 3;
        draft.adjust_armour_allowance(-1).unwrap();
        assert!(draft.mech.pending_change);
        assert_eq!(draft.armour_points(), draft.armour_points_allowed());
        assert!(draft.mech.config.pieces[3].armor < baseline.config.pieces[3].armor);
        assert_ne!(
            draft.trim_cursor, 0,
            "the cursor must not be reset per edit"
        );
    }

    /// **A part is worth no more for a visit to the lab that changed no
    /// slot** (ADR 0336). A single sink bought for 2,000 comes off worth
    /// 50,000: fitted and taken off again, or put in the place of one taken
    /// off, it did so for nothing, as often as wished. The two ways round,
    /// the conversion kit's and an old save's kit of 10,000.
    #[test]
    fn a_visit_that_changes_no_slot_changes_no_value() {
        let worth = |draft: &WorkingCopy| {
            let mut values: Vec<_> = draft.inventory.iter().map(|i| i.value).collect();
            values.sort_unstable();
            values
        };
        let cheap = |index, value| Item {
            value,
            ..sink(index)
        };
        let mut bare = mech("cmd", 3039);
        for piece in &mut bare.config.pieces {
            piece.critical_slot_count = 12;
        }
        let slot = |draft: &WorkingCopy, code: u16| {
            draft.mech.config.pieces[1]
                .critical_slots
                .iter()
                .position(|c| *c == code)
                .unwrap()
        };
        // On and off again.
        for (part, code) in [(cheap(1, 2_000), 8001), (cheap(5, 30_000), 9551)] {
            let stock = [part.clone(), part.clone()];
            let mut draft = WorkingCopy::new(&bare, &stock, Mode::MercenaryCommander);
            draft.place_critical(0, 1).unwrap();
            let at = slot(&draft, code);
            draft.remove_critical(1, at).unwrap();
            assert_eq!(draft.mech.config, bare.config);
            assert_eq!(draft.inventory, stock);
        }
        let mut draft = WorkingCopy::new(&bare, &[cheap(7, 10_000)], Mode::MercenaryCommander);
        draft.place_critical(0, 1).unwrap();
        draft.set_ferro_fibrous(false).unwrap();
        assert_eq!(worth(&draft), [10_000]);
        // Off and on again, by the copy picked and by the one that came off.
        let mut fitted = bare.clone();
        fitted.config.pieces[1].critical_slots[4] = 8001;
        for pick in [0, 2] {
            let stock = [cheap(1, 2_000), cheap(1, 2_000)];
            let mut draft = WorkingCopy::new(&fitted, &stock, Mode::MercenaryCommander);
            let at = slot(&draft, 8001);
            draft.remove_critical(1, at).unwrap();
            assert_eq!(worth(&draft), [2_000, 2_000, 50_000]);
            draft.place_critical(pick, 1).unwrap();
            assert_eq!(worth(&draft), [2_000, 2_000], "copy {pick}");
        }
        // A sink the kit takes off is the one put on.
        let stock = [cheap(1, 2_000), cheap(3, 50_000)];
        let mut draft = WorkingCopy::new(&bare, &stock, Mode::MercenaryCommander);
        draft.place_critical(0, 1).unwrap();
        draft.place_critical(0, 1).unwrap();
        assert_eq!(worth(&draft), [2_000, 50_000]);
    }

    #[test]
    fn removed_sink_values_use_the_recovered_inventory_index_asymmetry() {
        for (double, value) in [(false, 50_000), (true, 10_000)] {
            let mut baseline = mech("cmd", 3025);
            baseline.config.trailer_unknown[1] = i32::from(double);
            baseline.config.pieces[0].critical_slots[0] = 8001;
            let mut draft = WorkingCopy::new(&baseline, &[], Mode::MercenaryCommander);
            draft.remove_critical(0, 0).unwrap();
            assert_eq!(draft.inventory[0].value, value);
        }
    }

    #[test]
    fn engine_downsizing_trims_the_last_jet_without_returning_stock() {
        let mut baseline = mech("cmd", 3025);
        baseline.config.jump = 3;
        baseline.config.pieces[1].critical_slots[..3].copy_from_slice(&[8501, 8502, 8503]);
        baseline.config.pieces[1].critical_slot_count = 12;
        let inventory = vec![
            Item {
                class: ItemClass::Ammunition,
                catalog_index: 35,
                value: 100,
                installed: None,
                damaged: false
            };
            200
        ];
        let mut draft = WorkingCopy::new(&baseline, &inventory, Mode::MercenaryCommander);
        draft
            .set_movement(2)
            .expect("a full dropship cannot veto automatic trim");
        assert_eq!(
            &draft.mech.config.pieces[1].critical_slots[..3],
            &[8501, 8502, 0]
        );
        assert_eq!(draft.mech.config.jump, 2);
        assert_eq!(draft.inventory, inventory);
        assert!(draft.mech.pending_change);
    }
}
