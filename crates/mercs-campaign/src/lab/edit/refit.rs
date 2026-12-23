//! The recovered conversion callbacks. See campaign-lab-transactions.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistributedRefit {
    pub code: u16,
    pub remaining: usize,
    pub total: usize,
}

impl DistributedRefit {
    #[must_use]
    pub fn name(self) -> &'static str {
        if self.code == 9000 {
            "Endo steel"
        } else {
            "Ferro-fibrous armour"
        }
    }
}

/// The criticals a ferro-fibrous or endo steel kit asks for: seven on the
/// Clan technology base (0), fourteen on the Inner Sphere's.
fn refit_criticals(technology_base: i32) -> usize {
    if technology_base == 0 { 7 } else { 14 }
}

/// **Where a design's reserved slots go** (tester feedback item 62, the
/// owner's order): the centre torso, then the two side torsos, then the
/// legs, then the arms; never the head. Within a rank the section with more
/// free slots takes the next, the left of equals first, so a rank's two
/// sections fill evenly.
const RESERVED_RANKS: [&[usize]; 4] = [&[2], &[1, 3], &[6, 7], &[4, 5]];

type Held = [[Option<u16>; 12]; 8];

/// A section's first free slot: empty, and not held for a repair.
fn first_free(config: &MekConfig, held: &Held, section: usize) -> Option<usize> {
    config
        .pieces
        .get(section)?
        .active_critical_slots()
        .iter()
        .zip(&held[section])
        .position(|(code, held)| *code == 0 && held.is_none())
}

/// A section's free slots.
fn free_in(config: &MekConfig, held: &Held, section: usize) -> usize {
    config.pieces.get(section).map_or(0, |piece| {
        piece
            .active_critical_slots()
            .iter()
            .zip(&held[section])
            .filter(|(code, held)| **code == 0 && held.is_none())
            .count()
    })
}

/// The free slots a reserved slot can take: every section's but the head's.
fn free_for_reserved(config: &MekConfig, held: &Held) -> usize {
    (1..8).map(|section| free_in(config, held, section)).sum()
}

/// **The kit of `action` the stock gives up**: the first intact one. The
/// original takes the first whatever its condition (`0x10018D78`), so with a
/// damaged one ahead of it the intact kit stayed in the stock and the
/// damaged one came back whole with RETURN KIT (ADR 0336).
fn intact_kit(inventory: &[Item], action: i32) -> Option<usize> {
    inventory
        .iter()
        .position(|i| i.class == ItemClass::Equipment && i.catalog_index == action && !i.damaged)
}

/// The next slot a reserved slot takes, by [`RESERVED_RANKS`].
fn next_reserved_slot(config: &MekConfig, held: &Held) -> Option<(usize, usize)> {
    RESERVED_RANKS.iter().find_map(|rank| {
        let section = rank
            .iter()
            .copied()
            .filter(|&section| free_in(config, held, section) > 0)
            .max_by_key(|&section| (free_in(config, held, section), std::cmp::Reverse(section)))?;
        Some((section, first_free(config, held, section)?))
    })
}

/// The reserved slots of each kind: ferro-fibrous armour's, endo steel's.
fn reserved_counts(config: &MekConfig) -> (usize, usize) {
    let cells = config
        .pieces
        .iter()
        .take(8)
        .flat_map(|p| p.active_critical_slots())
        .filter(|code| switch_reserved(**code));
    cells.fold((0, 0), |(ferro, endo), code| {
        if i32::from(*code) / 50 == ALTERNATE_STRUCTURE_FAMILY / 50 {
            (ferro, endo + 1)
        } else {
            (ferro + 1, endo)
        }
    })
}

/// **A kit caught mid-assignment in a saved career** (ADR 0295): a Mech
/// holding fewer of a kind's criticals than its kit gives, as the original's
/// live record does while the player assigns them one at a time (the kit
/// still in the stock until the last). Every shipped Mech that carries a
/// kind carries the kit's whole count, so no other Mech has one.
///
/// The reservation is finished, the missing criticals put in the next free
/// slots by [`RESERVED_RANKS`] and the kit taken as the last assignment takes
/// it (Commander mode, if the stock holds one): the Mech is the one the
/// player was making and nothing he had is lost. With too little room the
/// kind is cleared instead and the kit is in the stock, handed back if it
/// was not there. Returns whether the Mech changed.
pub fn finish_partial_refits(mech: &mut Mech, inventory: &mut Vec<Item>, mode: Mode) -> bool {
    let total = refit_criticals(mech.technology_base);
    let mut changed = false;
    for (code, action) in [(9500u16, 7), (9000u16, 8)] {
        let family = i32::from(code) / 50;
        let count = mech
            .config
            .pieces
            .iter()
            .take(8)
            .flat_map(|p| p.active_critical_slots())
            .filter(|c| i32::from(**c) / 50 == family)
            .count();
        if count == 0 || count >= total {
            continue;
        }
        let kit = intact_kit(inventory, action);
        let held = held_for_repair(mech);
        if free_for_reserved(&mech.config, &held) >= total - count {
            for _ in count..total {
                let (section, slot) =
                    next_reserved_slot(&mech.config, &held).expect("counted free");
                mech.config.pieces[section].critical_slots[slot] = code;
            }
            if mode == Mode::MercenaryCommander
                && let Some(index) = kit
            {
                inventory.remove(index);
            }
        } else {
            for piece in mech.config.pieces.iter_mut().take(8) {
                let active = piece.active_critical_slots().len();
                for slot in &mut piece.critical_slots[..active] {
                    if i32::from(*slot) / 50 == family {
                        *slot = 0;
                    }
                }
            }
            if kit.is_none() {
                inventory.push(Item {
                    class: ItemClass::Equipment,
                    catalog_index: action,
                    value: returned_value(action),
                    installed: None,
                    damaged: false,
                });
            }
        }
        changed = true;
    }
    changed
}

impl WorkingCopy {
    pub(super) fn refresh_cooling(&mut self) {
        let config = &mut self.mech.config;
        let count = config
            .pieces
            .iter()
            .flat_map(|p| p.active_critical_slots())
            .filter(|c| **c / 50 == 160)
            .count() as i32;
        config.base_cooling = (10
            + count / heat_sink_slots_each(config, self.mech.technology_base))
            * if has_double_heat_sinks(config) { 2 } else { 1 };
    }

    /// **A conversion kit takes every fitted sink off and hands each back as
    /// what it was** (ADR 0285, a departure in both rulesets): the upgrade
    /// returns the singles as singles, the downgrade the doubles as doubles,
    /// and the Mech is left of the new kind with none fitted. The sinks of
    /// the new kind are the player's to own and fit.
    ///
    /// The original converts instead. `0x10015CBE` clears every sink cell
    /// and adds a loose *double* for each cell, so a kit turned every
    /// single into a double for its own price. `0x10015EE3` keeps the first
    /// cell of each double as a fitted single. As there, neither kit is used
    /// up and neither checks the stock's capacity.
    pub(super) fn convert_heat_sinks(&mut self, double: bool) -> Result<(), EditRefusal> {
        let was_double = has_double_heat_sinks(&self.mech.config);
        if was_double == double {
            return Err(EditRefusal::AlreadyInstalled);
        }
        let each = heat_sink_slots_each(&self.mech.config, self.mech.technology_base);
        let mut cells = 0;
        let sinks = |code: &u16| *code / 100 == 80;
        let mut damaged = self.mech.fitted_damaged().filter(sinks).count();
        for piece in &mut self.mech.config.pieces {
            let active = piece.active_critical_slots().len();
            for code in &mut piece.critical_slots[..active] {
                if *code / 100 == 80 {
                    *code = 0;
                    cells += 1;
                }
            }
        }
        // A sink is as many cells as its kind takes, as the cooling counts.
        let kind = if was_double { 2 } else { 1 };
        for _ in 0..cells / each {
            self.take_off(Item {
                class: ItemClass::Equipment,
                catalog_index: kind,
                value: catalog::CRITICAL_EQUIPMENT[kind as usize].value_per_critical,
                installed: None,
                damaged: damaged > 0,
            });
            damaged = damaged.saturating_sub(1);
        }
        self.mech.config.trailer_unknown[1] = i32::from(double);
        self.refresh_cooling();
        Ok(())
    }

    /// **A design's armour or structure switch** (ADR 0286): the kind in
    /// one edit. `code` is the kit's critical, 9500 ferro-fibrous armour or
    /// 9000 endo steel.
    ///
    /// On: as many criticals as a career's kit asks for (seven on the Clan
    /// base, fourteen on the Inner Sphere's), reserved slots that make way
    /// for what the player fits later ([`Self::making_way`], tester
    /// feedback item 62), each put in the next free slot by
    /// [`RESERVED_RANKS`]: the centre torso, the side torsos, the legs, the
    /// arms, never the head. Refused, with the counts, when the sections
    /// but the head hold fewer free slots than that. Off: every one of them
    /// cleared, as removing one does in a career
    /// ([`Self::remove_distributed`]), and no kit comes back: this lab holds
    /// none. The armour's points stay and its allowance follows, as in a
    /// career.
    pub(super) fn switch_distributed(&mut self, code: u16, on: bool) -> Result<(), EditRefusal> {
        let family = i32::from(code) / 50;
        if carries_family(&self.mech.config, i32::from(code)) == on {
            return Err(EditRefusal::AlreadyInstalled);
        }
        if on {
            self.reserve(code)?;
        } else {
            for piece in &mut self.mech.config.pieces {
                let active = piece.active_critical_slots().len();
                for slot in &mut piece.critical_slots[..active] {
                    if i32::from(*slot) / 50 == family {
                        *slot = 0;
                    }
                }
            }
            if code == 9500 {
                self.armour_allowance =
                    tonnage(&self.mech.config, self.mech.technology_base).armour;
                self.armour_point_allowance = self.armour_points();
            }
        }
        Ok(())
    }

    /// The kit's 7 or 14 criticals put in the next free slots by
    /// [`RESERVED_RANKS`], never the head, a slot held for a repair never;
    /// refused with the counts when there are too few. Ferro-fibrous
    /// armour's points allowance then follows its mass, as the original's
    /// last assignment sets it.
    fn reserve(&mut self, code: u16) -> Result<(), EditRefusal> {
        let held = held_for_repair(&self.baseline);
        let required = refit_criticals(self.mech.technology_base);
        let free = free_for_reserved(&self.mech.config, &held);
        if free < required {
            return Err(EditRefusal::RefitSpace {
                structure: code == 9000,
                required,
                free,
            });
        }
        for _ in 0..required {
            let (section, slot) =
                next_reserved_slot(&self.mech.config, &held).expect("counted free");
            self.mech.config.pieces[section].critical_slots[slot] = code;
        }
        if code == 9500 {
            self.armour_point_allowance = self.allowance_from_mass();
        }
        Ok(())
    }

    /// **A career's ferro-fibrous or endo steel kit fitted** (ADR 0295, a
    /// departure in both rulesets): its criticals are reserved slots in the
    /// one edit, placed as a design's switch places them, and they make
    /// way for what the player fits later ([`Self::making_way`]). The kit
    /// leaves the stock in Commander mode, as the original's last
    /// assignment takes it (`0x10018C56`). A kind the Mech already has is
    /// refused. The original instead opens an assignment, each critical
    /// placed by hand in a section of the player's choice
    /// ([`Self::start_distributed`]), still done for edits recorded so.
    /// The copy that leaves is the one picked, at `inventory_index`.
    pub(super) fn fit_kit(&mut self, inventory_index: usize) -> Result<(), EditRefusal> {
        let action = self
            .inventory
            .get(inventory_index)
            .ok_or(EditRefusal::NoSuchItem)?
            .catalog_index;
        let code = if action == 8 { 9000 } else { 9500 };
        if carries_family(&self.mech.config, i32::from(code)) {
            return Err(EditRefusal::AlreadyInstalled);
        }
        self.reserve(code)?;
        self.use_up(inventory_index);
        Ok(())
    }

    /// **An edit that needs slots the reserved ones hold** (tester
    /// feedback item 62, a design's lab; ADR 0295, a career's too):
    /// `action`, a placement or the XL engine, is tried as it stands
    /// first, and only if it is refused for room, with reserved slots, is
    /// it tried again with them lifted.
    /// Each then goes back where it was if that slot is still free, or to a
    /// free slot of its own section, or to the next free slot by
    /// [`RESERVED_RANKS`]. With too few, the edit is refused with the
    /// numbers and nothing changes. Every edit that fits as it stands is
    /// untouched, so a stored design's edits, and a career's recorded
    /// before ADR 0295, do the same again. Removing a part leaves the
    /// reserved slots where they are.
    pub(super) fn making_way(
        &mut self,
        action: impl Fn(&mut Self) -> Result<(), EditRefusal>,
    ) -> Result<(), EditRefusal> {
        let mut plain = self.clone();
        let refusal = match action(&mut plain) {
            Ok(()) => {
                *self = plain;
                return Ok(());
            }
            Err(why) => why,
        };
        if !matches!(
            refusal,
            EditRefusal::NoSpace | EditRefusal::EngineSpace { .. }
        ) {
            return Err(refusal);
        }
        let held = held_for_repair(&self.baseline);
        let mut lifted = self.clone();
        let mut reserved = Vec::new();
        for (section, piece) in lifted.mech.config.pieces.iter_mut().enumerate().take(8) {
            let active = piece.active_critical_slots().len();
            for (slot, code) in piece.critical_slots[..active].iter_mut().enumerate() {
                if switch_reserved(*code) {
                    reserved.push((section, slot, *code));
                    *code = 0;
                }
            }
        }
        if reserved.is_empty() {
            return Err(refusal);
        }
        action(&mut lifted)?;
        // A kit's assignment by hand (edits recorded before ADR 0295) is
        // refused for room as the original refuses it: the slots it would
        // count are the reserved ones, which go back where they were.
        if lifted.distribution.is_some() {
            return Err(refusal);
        }
        // The slots the edit took that were free or reserved before.
        let required = lifted
            .mech
            .config
            .pieces
            .iter()
            .zip(&self.mech.config.pieces)
            .take(8)
            .flat_map(|(after, before)| {
                after
                    .active_critical_slots()
                    .iter()
                    .zip(before.active_critical_slots())
            })
            .filter(|&(&after, &before)| after != 0 && (before == 0 || switch_reserved(before)))
            .count();
        let (ferro, endo) = reserved_counts(&self.mech.config);
        let refused = EditRefusal::ReservedSpace {
            required,
            free: free_for_reserved(&self.mech.config, &held),
            ferro,
            endo,
        };
        let config = &mut lifted.mech.config;
        let mut displaced = Vec::new();
        for (section, slot, code) in reserved {
            let cell = &mut config.pieces[section].critical_slots[slot];
            if *cell == 0 {
                *cell = code;
            } else {
                displaced.push((section, code));
            }
        }
        // As many as their section still has room for stay in it: the part
        // took the slots the edit would have taken had they been free.
        let mut moving = Vec::new();
        for (section, code) in displaced {
            match first_free(config, &held, section) {
                Some(slot) => config.pieces[section].critical_slots[slot] = code,
                None => moving.push(code),
            }
        }
        for code in moving {
            let (section, slot) = next_reserved_slot(config, &held).ok_or(refused)?;
            config.pieces[section].critical_slots[slot] = code;
        }
        *self = lifted;
        Ok(())
    }

    pub(super) fn start_distributed(&mut self, action: i32) -> Result<(), EditRefusal> {
        let total = refit_criticals(self.mech.technology_base);
        let held = held_for_repair(&self.baseline);
        let free = self
            .mech
            .config
            .pieces
            .iter()
            .zip(&held)
            .flat_map(|(p, held)| p.active_critical_slots().iter().zip(held))
            .filter(|(code, held)| **code == 0 && held.is_none())
            .count();
        if free < total {
            return Err(EditRefusal::NoSpace);
        }
        self.distribution = Some(DistributedRefit {
            code: if action == 8 { 9000 } else { 9500 },
            remaining: total,
            total,
        });
        Ok(())
    }

    /// Assign one of the modal's criticals to the first empty scratch slot in
    /// the chosen section. The kit leaves inventory only on final assignment.
    pub fn assign_refit(&mut self, section: usize) -> Result<(), EditRefusal> {
        self.transaction(|draft| {
            let mut refit = draft.distribution.ok_or(EditRefusal::NotARefit)?;
            let held = held_for_repair(&draft.baseline);
            let piece = draft
                .mech
                .config
                .pieces
                .get_mut(section)
                .filter(|_| section < 8)
                .ok_or(EditRefusal::NoSuchSection)?;
            let active = piece.active_critical_slots().len();
            let (slot, _) = piece.critical_slots[..active]
                .iter_mut()
                .zip(&held[section])
                .find(|(c, held)| **c == 0 && held.is_none())
                .ok_or(EditRefusal::NoSpace)?;
            *slot = refit.code;
            refit.remaining -= 1;
            if refit.remaining == 0 {
                if draft.mode == Mode::MercenaryCommander {
                    let action = if refit.code == 9000 { 8 } else { 7 };
                    let index =
                        intact_kit(&draft.inventory, action).ok_or(EditRefusal::NoSuchItem)?;
                    draft.use_up(index);
                }
                draft.distribution = None;
                if refit.code == 9500 {
                    draft.armour_point_allowance = draft.allowance_from_mass();
                }
            } else {
                draft.distribution = Some(refit);
            }
            Ok(())
        })
    }

    pub(super) fn unassign_refit(&mut self, section: usize, code: u16) -> Result<(), EditRefusal> {
        self.transaction(|draft| {
            let mut refit = draft.distribution.ok_or(EditRefusal::NotARefit)?;
            if refit.code != code {
                return Err(EditRefusal::IncompleteRefit);
            }
            let piece = draft
                .mech
                .config
                .pieces
                .get_mut(section)
                .ok_or(EditRefusal::NoSuchSection)?;
            let active = piece.active_critical_slots().len();
            let slot = piece.critical_slots[..active]
                .iter_mut()
                .find(|c| **c == code)
                .ok_or(EditRefusal::NoSuchItem)?;
            *slot = 0;
            refit.remaining += 1;
            draft.distribution = Some(refit);
            Ok(())
        })
    }

    pub(super) fn remove_distributed(&mut self, code: u16) -> Result<(), EditRefusal> {
        let kit = if code == 9000 { 8 } else { 7 };
        let damaged = self.mech.fitted_damaged().any(|c| c / 10 == code / 10);
        let item = Item {
            class: ItemClass::Equipment,
            catalog_index: kit,
            value: returned_value(kit),
            installed: None,
            damaged,
        };
        if self.mode == Mode::MercenaryCommander
            && self.inventory.iter().map(slot_cost).sum::<i32>() + removal_space(code)
                > DROPSHIP_CAPACITY_SLOTS
        {
            return Err(EditRefusal::Capacity);
        }
        for piece in &mut self.mech.config.pieces {
            let active = piece.active_critical_slots().len();
            for slot in &mut piece.critical_slots[..active] {
                if *slot / 10 == code / 10 {
                    *slot = 0;
                }
            }
        }
        self.take_off(item);
        if code == 9500 {
            // Removing the type changes the points-per-ton control, not the
            // already allocated armour. Accept still checks the resulting mass.
            self.armour_allowance = tonnage(&self.mech.config, self.mech.technology_base).armour;
            self.armour_point_allowance = self.armour_points();
        }
        Ok(())
    }

    /// Reserve only usable empty slots. A conversion does not move equipment
    /// or change cooling, inventory, or the order of the weapon records. In
    /// a design's lab the reserved slots make way ([`Self::making_way`]).
    pub fn set_alternate_engine(&mut self, alternate: bool) -> Result<(), EditRefusal> {
        self.edit(|draft| draft.making_way(|draft| draft.alternate_engine(alternate)))
    }

    fn alternate_engine(&mut self, alternate: bool) -> Result<(), EditRefusal> {
        let draft = self;
        if draft.mech.config.pieces.len() < 4 {
            return Err(EditRefusal::NoSuchSection);
        }
        if has_alternate_engine(&draft.mech.config) == alternate {
            return Err(EditRefusal::AlreadyInstalled);
        }
        let sides = [1, 3];
        let held = held_for_repair(&draft.baseline);
        let pieces = &mut draft.mech.config.pieces;
        if alternate {
            let required = if draft.mech.technology_base == 1 {
                3
            } else {
                2
            };
            let free = sides.map(|side| {
                pieces[side]
                    .active_critical_slots()
                    .iter()
                    .enumerate()
                    .filter_map(|(index, &code)| {
                        let original = draft.baseline.config.pieces[side].critical_slots[index];
                        (code == 0
                            && !(7251..=7699).contains(&original)
                            && held[side][index].is_none())
                        .then_some(index)
                    })
                    .collect::<Vec<_>>()
            });
            let [left, right] = free.each_ref().map(Vec::len);
            if left < required || right < required {
                return Err(EditRefusal::EngineSpace {
                    required,
                    left,
                    right,
                });
            }
            for (side, indices) in sides.into_iter().zip(free) {
                for index in indices.into_iter().take(required) {
                    pieces[side].critical_slots[index] = 7850;
                }
            }
        } else {
            for side in sides {
                let piece = &mut pieces[side];
                let active = piece.active_critical_slots().len();
                for code in &mut piece.critical_slots[..active] {
                    if *code == 7850 {
                        *code = 0;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packed(tech: i32, left: usize, right: usize) -> WorkingCopy {
        let mut owned = super::super::super::tests::mech("cmd", 3025);
        owned.technology_base = tech;
        owned.config.base_cooling = 17;
        for (side, count) in [(1, left), (3, right)] {
            let piece = &mut owned.config.pieces[side];
            piece.critical_slot_count = 9;
            piece.critical_slots[..9].copy_from_slice(&[
                5601,
                8001,
                3501,
                8002,
                u16::MAX,
                8003,
                9551,
                8004,
                7251,
            ]);
            for index in [1, 3, 5, 7].into_iter().take(count) {
                piece.critical_slots[index] = 0;
            }
            piece.critical_slots[11] = 7850; // inactive tail
        }
        let stock = vec![
            Item {
                class: ItemClass::Ammunition,
                catalog_index: 35,
                value: 100,
                installed: None,
                damaged: false
            };
            DROPSHIP_CAPACITY_SLOTS as usize
        ];
        let mut draft = WorkingCopy::new(&owned, &stock, Mode::MercenaryCommander);
        draft.mech.config.pieces[1].critical_slots[8] = 0; // protected baseline
        draft
    }

    #[test]
    fn xl_uses_scattered_slots_and_round_trips_with_full_stock() {
        for (tech, n) in [(1, 3), (0, 2)] {
            let mut draft = packed(tech, n, n + 1);
            let before = draft.clone();
            for _ in 0..3 {
                draft.set_alternate_engine(true).unwrap();
                assert!(has_alternate_engine(&draft.mech.config));
                for side in [1, 3] {
                    let mut expected = before.mech.config.pieces[side].critical_slots;
                    for index in [1, 3, 5].into_iter().take(n) {
                        expected[index] = 7850;
                    }
                    assert_eq!(draft.mech.config.pieces[side].critical_slots, expected);
                }
                draft.set_alternate_engine(false).unwrap();
                assert_eq!(draft.mech.config, before.mech.config);
                assert_eq!(draft.inventory, before.inventory);
            }
        }
    }

    #[test]
    fn xl_shortage_reports_both_sides_without_mutating_either() {
        for (tech, required) in [(1, 3), (0, 2)] {
            for (left, right) in [(required - 1, 4), (4, required - 1), (0, 0)] {
                let mut draft = packed(tech, left, right);
                let before = draft.clone();
                assert_eq!(
                    draft.set_alternate_engine(true),
                    Err(EditRefusal::EngineSpace {
                        required,
                        left,
                        right
                    })
                );
                assert_eq!(draft, before);
            }
        }
    }

    #[test]
    fn manual_removal_still_requires_capacity() {
        let mut full = packed(1, 3, 3);
        full.mech.config.pieces[1].critical_slots[0] = 9000;
        let before = full.clone();
        // RETURN KIT (ADR 0295) is the removal now; a recorded removal by
        // hand is done again as it was made. Both meet the gate.
        assert_eq!(full.set_endo_steel(false), Err(EditRefusal::Capacity));
        let mut by_hand = full.clone().kind_cleared_by_hand();
        assert_eq!(by_hand.remove_critical(1, 0), Err(EditRefusal::Capacity));
        assert_eq!(
            full, before,
            "a zero-capacity kit still takes the manual removal gate's one-slot fallback"
        );
        assert_eq!(by_hand, before.kind_cleared_by_hand());
    }
}
