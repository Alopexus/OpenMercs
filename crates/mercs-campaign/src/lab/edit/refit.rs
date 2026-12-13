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

    /// 0x10015CBE returns all external sinks as loose doubles. 0x10015EE3
    /// retains the first slot of each instance when converting back to singles.
    /// Neither callback consumes its action-kit record or checks stock capacity.
    pub(super) fn convert_heat_sinks(&mut self, double: bool) -> Result<(), EditRefusal> {
        if has_double_heat_sinks(&self.mech.config) == double {
            return Err(EditRefusal::AlreadyInstalled);
        }
        let mut returned = 0;
        let mut seen = std::collections::BTreeSet::new();
        for piece in &mut self.mech.config.pieces {
            let active = piece.active_critical_slots().len();
            for code in &mut piece.critical_slots[..active] {
                if *code / 100 == 80 && (double || !seen.insert(*code % 100)) {
                    *code = 0;
                    returned += 1;
                }
            }
        }
        if double {
            for _ in 0..returned {
                self.inventory.push(Item {
                    class: ItemClass::Equipment,
                    catalog_index: 2,
                    value: catalog::CRITICAL_EQUIPMENT[2].value_per_critical,
                    installed: None,
                    damaged: false,
                });
            }
        }
        self.mech.config.trailer_unknown[1] = i32::from(double);
        self.refresh_cooling();
        Ok(())
    }

    pub(super) fn start_distributed(&mut self, action: i32) -> Result<(), EditRefusal> {
        let total = if self.mech.technology_base == 0 {
            7
        } else {
            14
        };
        let free = self
            .mech
            .config
            .pieces
            .iter()
            .take(8)
            .flat_map(|p| p.active_critical_slots())
            .filter(|code| **code == 0)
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
            let piece = draft
                .mech
                .config
                .pieces
                .get_mut(section)
                .filter(|_| section < 8)
                .ok_or(EditRefusal::NoSuchSection)?;
            let active = piece.active_critical_slots().len();
            let slot = piece.critical_slots[..active]
                .iter_mut()
                .find(|c| **c == 0)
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

    /// 0x10012D5B. ADR 0025 keeps a refused return atomic by default; the
    /// explicit comparison policy restores the original overwrite on refusal.
    pub fn set_alternate_engine(&mut self, alternate: bool) -> Result<(), EditRefusal> {
        self.edit(|draft| {
            if has_alternate_engine(&draft.mech.config) == alternate {
                return Err(EditRefusal::AlreadyInstalled);
            }
            if draft.mech.config.pieces.len() < 4 {
                return Err(EditRefusal::NoSuchSection);
            }
            if alternate {
                let count = if draft.mech.technology_base == 1 {
                    3
                } else {
                    2
                };
                for section in [3, 1] {
                    for slot in 0..count {
                        let code = draft.mech.config.pieces[section].critical_slots[slot];
                        if code != 0 && code != u16::MAX {
                            if let Err(why) = draft.remove_inner(code) {
                                if !draft.classic_engine_overwrite {
                                    return Err(why);
                                }
                            }
                        }
                    }
                }
                for section in [3, 1] {
                    draft.mech.config.pieces[section].critical_slots[..count].fill(7850);
                }
            } else {
                for section in [3, 1] {
                    for code in &mut draft.mech.config.pieces[section].critical_slots {
                        if *code == 7850 {
                            *code = 0;
                        }
                    }
                }
            }
            draft.refresh_cooling();
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_conversion_rolls_back_the_first_return_when_the_second_is_refused() {
        let mut owned = super::super::super::tests::mech("cmd", 3025);
        owned.config.pieces[3].critical_slots[0] = 9551;
        owned.config.pieces[1].critical_slots[0] = 9552;
        let stock = vec![
            Item {
                class: ItemClass::Ammunition,
                catalog_index: 35,
                value: 100,
                installed: None,
                damaged: false
            };
            199
        ];
        let mut draft = WorkingCopy::new(&owned, &stock, Mode::MercenaryCommander);
        let before = draft.clone();
        assert_eq!(draft.set_alternate_engine(true), Err(EditRefusal::Capacity));
        assert_eq!(draft, before, "the first returned CASE must roll back too");
        draft.classic_engine_overwrite = true;
        draft.set_alternate_engine(true).unwrap();
        assert!(has_alternate_engine(&draft.mech.config));
        assert_eq!(
            draft.inventory.len(),
            200,
            "classic loses the second return after the inventory fills"
        );
        assert_eq!(
            draft
                .inventory
                .iter()
                .filter(|i| i.class == ItemClass::Equipment)
                .count(),
            1
        );
        let mut full = WorkingCopy::new(&owned, &draft.inventory, Mode::MercenaryCommander);
        full.mech.config.pieces[1].critical_slots[0] = 9000;
        let before = full.clone();
        assert_eq!(full.remove_critical(1, 0), Err(EditRefusal::Capacity));
        assert_eq!(
            full, before,
            "a zero-capacity kit still takes the manual removal gate's one-slot fallback"
        );
    }
}
