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
            self.inventory.push(Item {
                class: ItemClass::Equipment,
                catalog_index: kind,
                value: catalog::CRITICAL_EQUIPMENT[kind as usize].value_per_critical,
                installed: None,
                damaged: false,
            });
        }
        self.mech.config.trailer_unknown[1] = i32::from(double);
        self.refresh_cooling();
        Ok(())
    }

    /// **A design's armour or structure switch** (ADR 0286): what the
    /// campaign's kit and its distribution leave, in one edit. `code` is the
    /// kit's critical, 9500 ferro-fibrous armour or 9000 endo steel.
    ///
    /// On: the kit's criticals, as many as a career's kit asks for (seven on
    /// the Clan base, fourteen on the Inner Sphere's), each put in the first
    /// empty slot of the section with the most empty slots, the first of
    /// equals, as the career's player assigns them one section at a time
    /// ([`Self::assign_refit`]). Refused, with the counts, when the eight
    /// sections hold fewer empty slots than that ([`Self::start_distributed`]'s
    /// test). Off: every one of them cleared, as removing one does in a
    /// career ([`Self::remove_distributed`]), and no kit comes back: this lab
    /// holds none. The armour's points stay and its allowance follows, as in
    /// a career.
    pub(super) fn switch_distributed(&mut self, code: u16, on: bool) -> Result<(), EditRefusal> {
        let family = i32::from(code) / 50;
        if carries_family(&self.mech.config, i32::from(code)) == on {
            return Err(EditRefusal::AlreadyInstalled);
        }
        let held = held_for_repair(&self.baseline);
        let pieces = &mut self.mech.config.pieces;
        if on {
            let required = refit_criticals(self.mech.technology_base);
            let mut free: Vec<usize> = pieces
                .iter()
                .zip(&held)
                .map(|(p, held)| {
                    p.active_critical_slots()
                        .iter()
                        .zip(held)
                        .filter(|(c, held)| **c == 0 && held.is_none())
                        .count()
                })
                .collect();
            let total = free.iter().sum::<usize>();
            if total < required {
                return Err(EditRefusal::RefitSpace {
                    structure: code == 9000,
                    required,
                    free: total,
                });
            }
            for _ in 0..required {
                let section = (0..free.len())
                    .max_by_key(|&s| (free[s], std::cmp::Reverse(s)))
                    .expect("eight sections");
                let piece = &mut pieces[section];
                let active = piece.active_critical_slots().len();
                if let Some((slot, _)) = piece.critical_slots[..active]
                    .iter_mut()
                    .zip(&held[section])
                    .find(|(c, held)| **c == 0 && held.is_none())
                {
                    *slot = code;
                }
                free[section] -= 1;
            }
            if code == 9500 {
                self.armour_point_allowance = self.allowance_from_mass();
            }
        } else {
            for piece in pieces.iter_mut() {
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
                    let index = draft
                        .inventory
                        .iter()
                        .position(|i| i.class == ItemClass::Equipment && i.catalog_index == action)
                        .ok_or(EditRefusal::NoSuchItem)?;
                    draft.inventory.remove(index);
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
        let item = Item {
            class: ItemClass::Equipment,
            catalog_index: if code == 9000 { 8 } else { 7 },
            value: 10_000,
            installed: None,
            damaged: false,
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
        self.inventory.push(item);
        if code == 9500 {
            // Removing the type changes the points-per-ton control, not the
            // already allocated armour. Accept still checks the resulting mass.
            self.armour_allowance = tonnage(&self.mech.config, self.mech.technology_base).armour;
            self.armour_point_allowance = self.armour_points();
        }
        Ok(())
    }

    /// Reserve only usable empty slots. A conversion does not move equipment
    /// or change cooling, inventory, or the order of the weapon records.
    pub fn set_alternate_engine(&mut self, alternate: bool) -> Result<(), EditRefusal> {
        self.edit(|draft| {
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
        })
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
            200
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
        assert_eq!(full.remove_critical(1, 0), Err(EditRefusal::Capacity));
        assert_eq!(
            full, before,
            "a zero-capacity kit still takes the manual removal gate's one-slot fallback"
        );
    }
}
