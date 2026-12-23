//! Section repair against accepted levels, with atomic stock/charge settlement.
//! Known destroyed sections imply losses in their surviving configuration table.
//! Persistent repair references also retain losses inside surviving sections.
use super::*;
use std::collections::BTreeSet;

pub fn repair_levels(config: &MekConfig) -> [[i32; 3]; 8] {
    std::array::from_fn(|i| {
        config
            .pieces
            .get(i)
            .map_or([0; 3], |p| [p.armor, p.rear_armor, p.internal])
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairNeed {
    pub section: usize,
    pub code: i32,
    pub class: ItemClass,
    pub catalog_index: i32,
    pub sourcing: Sourcing,
    pub charge: i32,
    pub stock_index: Option<usize>,
    pub missing: bool,
    /// A damaged part mended where it is fitted (ADR 0336), for the store's
    /// price for the same repair; nothing comes out of the stock.
    pub mended: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RepairPlan {
    pub working: MekConfig,
    pub needs: Vec<RepairNeed>,
    /// The damaged parts it mends or replaces, by critical code.
    pub mended: Vec<u16>,
    pub structure_charge: i32,
    pub charge: i32,
    pub pending: bool,
    pub refusal: Option<String>,
}

/// Copy-only preview. On deployment a section short of stock can still
/// receive its structural work, with replacements deferred until available.
pub fn repair_plan(
    career: &Career,
    mech: &Mech,
    reference: &MekConfig,
    selected: [bool; 8],
) -> RepairPlan {
    let full = plan_sections(career, mech, reference, selected, [false; 8]);
    if !career.deployment.is_deployed() || !full.needs.iter().any(|n| n.missing) {
        return full;
    }
    // Requote the other sections so stock reserved by a deferred section
    // remains available to them. Keep the shortages for the order summary.
    let mut deferred = [false; 8];
    for need in &full.needs {
        deferred[need.section] |= need.missing;
    }
    let mut plan = plan_sections(career, mech, reference, selected, deferred);
    for mut need in full
        .needs
        .into_iter()
        .filter(|n| deferred[n.section] && !n.mended)
    {
        need.stock_index = None;
        need.charge = 0;
        plan.needs.push(need);
    }
    plan
}

fn plan_sections(
    career: &Career,
    mech: &Mech,
    reference: &MekConfig,
    selected: [bool; 8],
    structure_only: [bool; 8],
) -> RepairPlan {
    let mut plan = RepairPlan {
        working: mech.config.clone(),
        needs: Vec::new(),
        mended: Vec::new(),
        structure_charge: 0,
        charge: 0,
        pending: false,
        refusal: None,
    };
    let mut consumed = BTreeSet::new();
    let mut restored_codes = BTreeSet::new();
    let component_reference = mech.repair_config.as_ref().unwrap_or(&mech.config);
    let table = record_criticals(component_reference);
    let mut restored_raw = BTreeSet::new();
    let mut lost = BTreeSet::new();
    let mut sinks = 0;
    let mut jets = 0;
    for (section, selected) in selected.into_iter().enumerate() {
        if !selected {
            continue;
        }
        let (Some(piece), Some(target)) = (
            mech.config.pieces.get(section),
            reference.pieces.get(section),
        ) else {
            continue;
        };
        let working = &mut plan.working.pieces[section];
        working.armor = target.armor;
        working.rear_armor = target.rear_armor;
        working.internal = target.internal;
        if target.internal <= 0 {
            continue;
        }
        if structure_only[section] {
            // Older career files can retain the original slot entries on
            // a destroyed section. Raising its internal value would bring
            // those entries back to life without paying for them.
            if piece.internal <= 0 {
                let active = piece.active_critical_slots().len();
                let cells = &mut working.critical_slots[..active];
                lost.extend(cells.iter().copied().filter(|&code| code != 0));
                cells.fill(0);
            }
            continue;
        }
        for (slot, &code) in table[section]
            .iter()
            .take(
                component_reference.pieces[section]
                    .active_critical_slots()
                    .len(),
            )
            .enumerate()
        {
            let raw = component_reference.pieces[section].critical_slots[slot];
            if raw == 0 || (piece.internal > 0 && piece.critical_slots[slot] == raw) {
                continue;
            }
            working.critical_slots[slot] = raw;
            restored_raw.insert(raw);
            sinks += i32::from(raw / 100 == 80);
            jets += i32::from(raw / 100 == 85);
            let class = catalog::classify(code);
            if class == CodeClass::Empty {
                continue;
            }
            let Some(index) = catalog::resolve(code) else {
                plan.refusal = Some(format!(
                    "Unknown critical {code} in section {section}; repair cannot price it."
                ));
                continue;
            };
            // Bulk restoration 0x1005C922 calls the all-code helper only for
            // weapons/bins. Equipment is sourced and charged per critical cell.
            let sourcing = sourcing(code);
            if class != CodeClass::Equipment && !restored_codes.insert(code) {
                continue;
            }
            let (item_class, stock_catalog) = match class {
                CodeClass::Weapon => (ItemClass::Weapon, index as i32),
                CodeClass::Ammunition => (ItemClass::Ammunition, index as i32),
                _ => (
                    ItemClass::Equipment,
                    match code / 50 * 50 {
                        8000 => {
                            if has_double_heat_sinks(&mech.config) {
                                2
                            } else {
                                1
                            }
                        }
                        8500 => 6,
                        9550 => 5,
                        _ => index as i32,
                    },
                ),
            };
            let consumes = sourcing != Sourcing::Charged && career.mode == Mode::MercenaryCommander;
            let stock_index = if consumes {
                career.inventory.iter().enumerate().position(|(i, item)| {
                    !consumed.contains(&i)
                        && item.class == item_class
                        && item.catalog_index == stock_catalog
                        && (item.class == ItemClass::Ammunition || !item.damaged)
                })
            } else {
                None
            };
            if let Some(index) = stock_index {
                consumed.insert(index);
            }
            let charge = if sourcing == Sourcing::FromStock {
                0
            } else {
                catalog::CRITICAL_EQUIPMENT[index].value_per_critical
            };
            plan.needs.push(RepairNeed {
                section,
                code,
                class: item_class,
                catalog_index: stock_catalog,
                sourcing,
                charge,
                stock_index,
                missing: consumes && stock_index.is_none(),
                mended: false,
            });
        }
    }
    mend_in_place(&mut plan, mech, selected, &restored_raw);
    if !lost.is_empty() {
        for piece in &plan.working.pieces {
            for code in piece.active_critical_slots() {
                lost.remove(code);
            }
        }
        plan.working
            .weapons
            .retain(|w| !lost.contains(&(w.equipment_code as u16)));
        plan.working
            .ammunition
            .retain(|a| !lost.contains(&(a.ammunition_code as u16)));
    }
    for weapon in &component_reference.weapons {
        if restored_raw.contains(&(weapon.equipment_code as u16))
            && !plan
                .working
                .weapons
                .iter()
                .any(|w| w.equipment_code == weapon.equipment_code)
        {
            plan.working.weapons.push(weapon.clone());
        }
    }
    for bin in &component_reference.ammunition {
        if restored_raw.contains(&(bin.ammunition_code as u16))
            && plan
                .working
                .ammunition
                .iter()
                .filter(|a| a.ammunition_code == bin.ammunition_code)
                .count()
                < component_reference
                    .ammunition
                    .iter()
                    .filter(|a| a.ammunition_code == bin.ammunition_code)
                    .count()
        {
            plan.working.ammunition.push(bin.clone());
        }
    }
    // A grouped weapon/bin restoration restores its complete original footprint.
    for (piece, target) in plan
        .working
        .pieces
        .iter_mut()
        .zip(&component_reference.pieces)
    {
        for (cell, &raw) in piece.critical_slots.iter_mut().zip(&target.critical_slots) {
            if restored_raw.contains(&raw) && !(7000..10000).contains(&raw) && *cell == 0 {
                *cell = raw;
            }
        }
    }
    plan.working.weapons.sort_by_key(|w| {
        component_reference
            .weapons
            .iter()
            .position(|r| r.equipment_code == w.equipment_code)
            .unwrap_or(usize::MAX)
    });
    plan.working.ammunition.sort_by_key(|a| {
        component_reference
            .ammunition
            .iter()
            .position(|r| r.ammunition_code == a.ammunition_code)
            .unwrap_or(usize::MAX)
    });
    plan.working.base_cooling = (plan.working.base_cooling + sinks).min(reference.base_cooling);
    plan.working.jump = (plan.working.jump + jets).min(reference.jump);
    if mech.repair_config.is_some() {
        let missing: Vec<_> = reference
            .pieces
            .iter()
            .zip(&plan.working.pieces)
            .flat_map(|(wanted, live)| {
                wanted
                    .active_critical_slots()
                    .iter()
                    .zip(live.active_critical_slots())
            })
            .filter_map(|(&wanted, &live)| (wanted != 0 && wanted != live).then_some(wanted))
            .collect();
        plan.working.jump = if missing.iter().any(|code| code / 10 == 780) {
            0
        } else {
            (reference.jump - missing.iter().filter(|code| **code / 100 == 85).count() as i32)
                .max(0)
        };
    }
    plan.working.weapon_count = plan.working.weapons.len() as u32;
    plan.working.ammunition_count = plan.working.ammunition.len() as u32;
    plan.pending = plan.working != mech.config || !plan.mended.is_empty();
    // Keep the signed armour/structure difference until equipment is added;
    // the recovered settlement clamps the complete cost, not each family.
    plan.structure_charge =
        deficiency(&mech.config, reference).wrapping_sub(deficiency(&plan.working, reference));
    plan.charge = if career.mode == Mode::Mercenary {
        0
    } else {
        plan.needs
            .iter()
            .fold(plan.structure_charge, |cost, part| {
                cost.wrapping_add(part.charge)
            })
            .max(0)
    };
    if plan.needs.iter().any(|n| n.missing) {
        plan.refusal = Some("Replacement stock is missing. Buy or repair the listed parts in Store, or remove that section from the queue.".into());
    }
    if plan.refusal.is_none()
        && career.mode == Mode::MercenaryCommander
        && !affordable(career.balance, plan.charge)
    {
        plan.refusal = Some(format!(
            "Repairs of {} exceed the balance of {}.",
            plan.charge, career.balance
        ));
    }
    plan
}

/// **The damaged parts of the selected sections, mended where they are
/// fitted** (ADR 0336): each once, however many slots it takes, for 15 % of
/// its value and no replacement. One in a destroyed section was replaced from
/// the stock with the rest of it, so its mark goes and nothing is charged.
fn mend_in_place(
    plan: &mut RepairPlan,
    mech: &Mech,
    selected: [bool; 8],
    replaced: &BTreeSet<u16>,
) {
    for code in mech.fitted_damaged() {
        let fitted_in = |section: usize| {
            mech.config
                .pieces
                .get(section)
                .is_some_and(|p| p.active_critical_slots().contains(&code))
        };
        let Some(section) = (0..8).find(|&s| selected[s] && fitted_in(s)) else {
            continue;
        };
        if replaced.contains(&code) {
            plan.mended.push(code);
            continue;
        }
        if mech.config.pieces[section].internal <= 0 {
            continue;
        }
        let Some((class, catalog_index)) = part_of(&mech.config, code) else {
            continue;
        };
        plan.mended.push(code);
        plan.needs.push(RepairNeed {
            section,
            code: i32::from(code),
            class,
            catalog_index,
            sourcing: Sourcing::Charged,
            charge: damaged_price(damaged_part_value(class, catalog_index)),
            stock_index: None,
            missing: false,
            mended: true,
        });
    }
}

/// The stores' name of the part of critical code `code` on `config`: its
/// class and index. `None` for what no store holds.
#[must_use]
pub fn part_of(config: &MekConfig, code: u16) -> Option<(ItemClass, i32)> {
    if code < 7000 {
        return Some((ItemClass::Weapon, i32::from(code / 100)));
    }
    let index = match code / 50 * 50 {
        8000 if has_double_heat_sinks(config) => 2,
        8000 => 1,
        8500 => 6,
        9550 => 5,
        7000 => 10,
        9000 => 8,
        9500 => 7,
        _ => return None,
    };
    Some((ItemClass::Equipment, index))
}

/// Recompute from current durable state at activation. No partial writes on
/// shortages/affordability refusal, and zero-cost work completes (ADR 0023).
pub fn repair_commit(
    career: &mut Career,
    index: usize,
    reference: &MekConfig,
    selected: [bool; 8],
) -> Result<Receipt, String> {
    let mech = career.hangar.get(index).ok_or("Choose a Mech.")?;
    let plan = repair_plan(career, mech, reference, selected);
    if let Some(reason) = plan.refusal {
        return Err(reason);
    }
    if !plan.pending && plan.needs.iter().any(|n| n.missing) {
        return Err("Armour and structure are intact. Replacements are still unavailable.".into());
    }
    if plan.needs.iter().any(|n| n.missing) && career.hangar[index].repair_config.is_none() {
        career.hangar[index].repair_config = Some(reference.clone());
    }
    let mut indices: Vec<_> = plan.needs.iter().filter_map(|n| n.stock_index).collect();
    indices.sort_unstable();
    indices.dedup();
    for index in indices.into_iter().rev() {
        career.inventory.remove(index);
    }
    career.hangar[index].config = plan.working;
    for code in plan.mended {
        career.hangar[index].damaged_parts.remove(&code);
    }
    career.hangar[index].pending_change = false;
    career.balance = career.balance.wrapping_sub(plan.charge);
    Ok(Receipt {
        balance_delta: -plan.charge,
        destroyed: false,
        identity: career.hangar[index].identity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Career, MekConfig) {
        let mut mech = super::super::tests::mech("cmd", 3050);
        // Three families in one destroyed section; a repeated laser cell is
        // still one weapon. A bin and a stock+charge sink are separate records.
        let p = &mut mech.config.pieces[2];
        p.critical_slots = [5602, 5602, 10000, 8001, 7800, 0, 0, 0, 0, 0, 0, 0];
        p.critical_slot_count = 5;
        let reference = mech.config.clone();
        mech.repair_levels = Some(repair_levels(&reference));
        mech.config.pieces[2].internal = 0;
        mech.config.pieces[2].armor = 0;
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 10_000_000);
        career.hangar.push(mech);
        for (class, index) in [
            (ItemClass::Weapon, 56),
            (ItemClass::Ammunition, 35),
            (ItemClass::Equipment, 1),
        ] {
            career.inventory.push(Item {
                class,
                catalog_index: index,
                value: 999,
                installed: None,
                damaged: false,
            });
        }
        (career, reference)
    }
    #[test]
    fn surviving_gyro_repairs_restore_jets_but_engine_loss_does_not_disable_them() {
        let (mut career, mut reference) = fixture();
        reference.jump = 4;
        reference.pieces[2].critical_slots = [7800, 7850, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        reference.pieces[2].critical_slot_count = 2;
        reference.pieces[4].critical_slots = [8500, 8501, 8502, 8503, 0, 0, 0, 0, 0, 0, 0, 0];
        reference.pieces[4].critical_slot_count = 4;
        let mech = &mut career.hangar[0];
        mech.config = reference.clone();
        mech.repair_config = Some(reference.clone());
        mech.config.pieces[2].critical_slots[0] = 0;
        mech.config.jump = 0;
        let mut selected = [false; 8];
        selected[2] = true;
        let quote = repair_plan(&career, &career.hangar[0], &reference, selected);
        assert_eq!(quote.working.jump, 4);
        assert_eq!(quote.needs.len(), 1);
        assert!(quote.refusal.is_none());
        repair_commit(&mut career, 0, &reference, selected).unwrap();
        assert_eq!(career.hangar[0].config, reference);
        career.hangar[0].config.pieces[2].critical_slots[1] = 0;
        let quote = repair_plan(&career, &career.hangar[0], &reference, [false; 8]);
        assert_eq!(
            quote.working.jump, 4,
            "engine impairment is distinct from the gyro jet loss"
        );
    }

    #[test]
    fn all_three_sources_preview_then_commit_once() {
        let (mut career, reference) = fixture();
        let before = career.clone();
        let selected = [false, false, true, false, false, false, false, false];
        let plan = repair_plan(&career, &career.hangar[0], &reference, selected);
        assert_eq!(career, before, "preview is pure");
        assert_eq!(plan.needs.len(), 4, "repeated weapon cells consume once");
        assert_eq!(
            plan.needs
                .iter()
                .filter(|n| n.sourcing == Sourcing::FromStock)
                .count(),
            2
        );
        assert_eq!(
            plan.needs
                .iter()
                .filter(|n| n.sourcing == Sourcing::FromStockAndCharged)
                .count(),
            1
        );
        assert_eq!(
            plan.needs
                .iter()
                .filter(|n| n.sourcing == Sourcing::Charged)
                .count(),
            1
        );
        assert!(plan.refusal.is_none());
        career.balance = plan.charge - 1;
        let refused = career.clone();
        assert!(repair_commit(&mut career, 0, &reference, selected).is_err());
        assert_eq!(career, refused);
        career.balance = plan.charge;
        repair_commit(&mut career, 0, &reference, selected).unwrap();
        assert_eq!(career.balance, 0);
        assert!(career.inventory.is_empty());
        assert_eq!(career.hangar[0].config, reference);
        let repaired = career.clone();
        repair_commit(&mut career, 0, &reference, selected).unwrap();
        assert_eq!(
            career, repaired,
            "repeat/zero-cost commit does not charge twice"
        );
    }
    #[test]
    fn deployment_defers_missing_parts_without_charging_or_restoring_them() {
        let (mut career, reference) = fixture();
        career.deployment.depart("test".into()).unwrap();
        let bin = career.inventory.remove(1);
        let mut selected = [false; 8];
        selected[2] = true;
        let before = career.clone();
        let plan = repair_plan(&career, &career.hangar[0], &reference, selected);
        assert!(plan.pending && plan.refusal.is_none());
        assert!(
            plan.needs
                .iter()
                .all(|n| n.charge == 0 && n.stock_index.is_none())
        );
        assert_eq!(plan.charge, plan.structure_charge);
        assert_eq!(career, before);
        career.balance = plan.charge - 1;
        let poor = career.clone();
        assert!(repair_commit(&mut career, 0, &reference, selected).is_err());
        assert_eq!(career, poor);
        career.balance = before.balance;
        repair_commit(&mut career, 0, &reference, selected).unwrap();
        assert_eq!(career.balance, before.balance - plan.charge);
        assert_eq!(career.inventory, before.inventory);
        assert_eq!(
            repair_levels(&career.hangar[0].config),
            repair_levels(&reference)
        );
        assert!(
            career.hangar[0].config.pieces[2]
                .active_critical_slots()
                .iter()
                .all(|&code| code == 0)
        );
        assert_eq!(career.hangar[0].repair_config.as_ref(), Some(&reference));
        let repaired = career.clone();
        assert!(repair_commit(&mut career, 0, &reference, selected).is_err());
        assert_eq!(career, repaired);
        career.inventory.push(bin);
        let rest = repair_plan(&career, &career.hangar[0], &reference, selected);
        assert_eq!(rest.structure_charge, 0);
        repair_commit(&mut career, 0, &reference, selected).unwrap();
        assert_eq!(career.hangar[0].config, reference);
        assert!(career.inventory.is_empty());
    }

    #[test]
    fn a_spent_bin_on_a_surviving_limb_stays_missing_across_save_and_reload() {
        use crate::{ruleset::Ruleset, save};
        let (mut career, mut reference) = fixture();
        career.deployment.depart("test".into()).unwrap();
        reference.pieces[4].critical_slots[0] = 10000;
        reference.pieces[4].critical_slot_count = 1;
        reference.pieces[2].critical_slots[2] = 0;
        career.hangar[0].config = reference.clone();
        career.hangar[0].repair_config = Some(reference.clone());
        career.hangar[0].config.ammunition.clear();
        career.hangar[0].config.ammunition_count = 0;
        let arm = &mut career.hangar[0].config.pieces[4];
        arm.critical_slots[0] = 0;
        arm.armor -= 1;
        career.inventory.clear();
        let mut selected = [false; 8];
        selected[4] = true;
        let mut before = career.hangar[0].config.clone();
        let receipt = repair_commit(&mut career, 0, &reference, selected).unwrap();
        assert_eq!(receipt.balance_delta, -ARMOUR_POINT_VALUE);
        before.pieces[4].armor += 1;
        assert_eq!(career.hangar[0].config, before);
        // The outstanding work must still be available on returning to port.
        career.deployment.dock();
        let saved = save::SaveFile::new(career, Ruleset::ENHANCED, None);
        let loaded = save::decode(&save::encode(&saved)).unwrap();
        let m = &loaded.career.hangar[0];
        assert!(crate::combat::section_missing(
            &m.config,
            m.repair_config.as_ref().unwrap(),
            4
        ));
        assert_eq!(m.config.pieces[4].armor, reference.pieces[4].armor);
    }

    #[test]
    fn shortage_damaged_stock_and_abandon_leave_every_record_unchanged() {
        let (mut career, reference) = fixture();
        career.inventory[0].damaged = true;
        let before = career.clone();
        let plan = repair_plan(&career, &career.hangar[0], &reference, [true; 8]);
        assert!(
            plan.needs
                .iter()
                .any(|n| n.class == ItemClass::Weapon && n.missing)
        );
        assert!(repair_commit(&mut career, 0, &reference, [true; 8]).is_err());
        assert_eq!(career, before);
        repair_commit(&mut career, 0, &reference, [false; 8]).unwrap();
        assert_eq!(career, before, "empty/abandoned queue consumes nothing");
    }
    #[test]
    fn partial_repair_preserves_custom_configuration_and_linear_mode_is_free() {
        let (mut career, reference) = fixture();
        career.mode = Mode::Mercenary;
        career.balance = 0;
        career.inventory.clear();
        career.hangar[0].config.movement = 7;
        career.hangar[0].config.pieces[1].armor = 1;
        let selected = [false, false, true, false, false, false, false, false];
        repair_commit(&mut career, 0, &reference, selected).unwrap();
        assert_eq!(career.balance, 0);
        assert_eq!(career.hangar[0].config.movement, 7);
        assert_eq!(career.hangar[0].config.pieces[1].armor, 1);
        assert_eq!(career.hangar[0].config.pieces[2], reference.pieces[2]);
    }

    #[test]
    fn bulk_equipment_is_per_cell_and_surplus_offsets_before_the_clamp() {
        let (mut career, reference) = fixture();
        career.hangar[0].config = reference.clone();
        career.hangar[0].config.pieces[0].armor += 4;
        career.hangar[0].config.pieces[1].armor -= 4;
        let plan = repair_plan(&career, &career.hangar[0], &reference, [true; 8]);
        assert_eq!(plan.charge, 0);
        assert_eq!(plan.working, reference);
        repair_commit(&mut career, 0, &reference, [true; 8]).unwrap();
        assert_eq!(career.hangar[0].config, reference);

        career.hangar[0].config.pieces[2].critical_slots[0] = 8001;
        career.hangar[0].config.pieces[2].critical_slots[1] = 8001;
        career.hangar[0].config.pieces[2].internal = 0;
        let plan = repair_plan(&career, &career.hangar[0], &reference, [true; 8]);
        assert_eq!(plan.needs.iter().filter(|n| n.code == 8001).count(), 3);
        assert_eq!(
            plan.needs
                .iter()
                .filter(|n| n.code == 8001 && n.missing)
                .count(),
            2
        );
    }
}
