//! Mission-end configuration export (mercsw 0x10058F90), kept separate from salvage.
use crate::career::{GroupedWeapon, Mech, WEAPON_GROUPS, WeaponGrouping, one_group_set};
use mercs_formats::mek::MekConfig;
use mercs_sim::mech::MechState;

/// **What a flight brings home of `mech`**: [`returned_config`] of what flew
/// ([`Mech::flown_config`]), and with it the damaged parts that did not: the
/// sinks, jets and CASE whose sections came home, in their cells.
#[must_use]
pub fn returned_mech(mech: &Mech, state: &MechState) -> MekConfig {
    let flown = mech.flown_config();
    let mut config = returned_config(&flown, state);
    let mut jets = std::collections::BTreeSet::new();
    let cells = config.pieces.iter_mut().zip(&mech.config.pieces);
    for ((piece, before), flown) in cells.zip(&flown.pieces) {
        piece.location_metadata = before.location_metadata;
        if piece.internal <= 0 {
            continue;
        }
        let active = before.active_critical_slots().len();
        for slot in 0..active {
            let code = before.critical_slots[slot];
            if code != 0 && flown.critical_slots[slot] == 0 {
                piece.critical_slots[slot] = code;
                if code / 50 * 50 == 8500 {
                    jets.insert(code);
                }
            }
        }
    }
    config.jump += jets.len() as i32;
    config.base_cooling = mech.config.base_cooling;
    config
}

pub fn returned_config(before: &MekConfig, state: &MechState) -> MekConfig {
    let mut config = before.clone();
    // **Armour divided by the difficulty's multiplier** as the original's
    // export does (`0x10058FBA`, the actor's own factor), and by the
    // durability lever, which scales structure too; undo both on return.
    let armour_scale = state.spec.armour_scale();
    let structure_scale = state.spec.structure_scale();
    for (index, piece) in config.pieces.iter_mut().enumerate().take(8) {
        let damage = state.sections[index];
        if damage.internal <= 0.0 {
            piece.armor = 0;
            piece.rear_armor = 0;
            piece.internal = 0;
        } else {
            piece.armor = (damage.front_armor / armour_scale) as i32;
            piece.rear_armor = if before.pieces[index].rear_armor < 0 {
                -1
            } else {
                (damage.rear_armor / armour_scale) as i32
            };
            piece.internal = (damage.internal / structure_scale) as i32;
        }
        let mut surviving = state.critical_slots[index].clone();
        for code in piece
            .critical_slots
            .iter_mut()
            .take(piece.critical_slot_count as usize)
        {
            let original = *code;
            let slot = surviving.iter().position(|c| *c == original);
            let live = piece.internal > 0
                && slot.is_some()
                && (original < 10000
                    || (state.ammunition_in(original) > 0
                        && !state
                            .ammunition_loads
                            .iter()
                            .any(|l| l.code == original && l.rounds <= 0)));
            if live {
                surviving.remove(slot.unwrap());
            } else {
                *code = 0;
            }
        }
    }
    config.weapons.retain(|w| {
        let code = w.equipment_code as u16;
        let authored = before
            .pieces
            .iter()
            .any(|p| p.active_critical_slots().contains(&code));
        !authored
            || config
                .pieces
                .iter()
                .any(|p| p.active_critical_slots().contains(&code))
    });
    config.ammunition = before
        .ammunition
        .iter()
        .enumerate()
        .filter(|(index, a)| {
            state
                .ammunition_loads
                .get(*index)
                .filter(|l| u32::from(l.code) == a.ammunition_code)
                .map_or_else(
                    || state.ammunition_in(a.ammunition_code as u16) > 0,
                    |l| l.rounds > 0,
                )
        })
        .map(|(_, a)| a.clone())
        .collect();
    config.weapon_count = config.weapons.len() as u32;
    config.ammunition_count = config.ammunition.len() as u32;
    // The original computes a sink census but never stores it to header +0x0C.
    // Cooling and transient drive impairment reset on relaunch; lost cells do not.
    config.jump = state.jump_jets.max(0);
    config
}

/// **How a flight left its pilot's weapon groups**, for the career's Mech to
/// keep ([`Mech::regroup`]): `launched` the Mech as it took off, `state` its
/// end, `group_fire` the pilot's mode a group. A weapon destroyed in flight
/// keeps its slot, so its groups come home too.
///
/// **Only what the flight's rules read is the flight's to change.** Under
/// Enhanced's (`RULE` 142) that is each weapon's set, its one group and the
/// modes. Under Classic's it is the one group a weapon: a set or a mode an
/// earlier Enhanced flight left is what the Mech launched with, unread, and
/// goes home as it was.
#[must_use]
pub fn flown_grouping(
    launched: &Mech,
    state: &MechState,
    group_fire: [bool; WEAPON_GROUPS],
    group_keys: mercs_sim::group_keys::GroupKeys,
) -> WeaponGrouping {
    WeaponGrouping {
        group_fire: if group_keys.per_group() {
            group_fire
        } else {
            launched.group_fire
        },
        weapons: state
            .slots
            .iter()
            .map(|slot| {
                let code = u32::from(slot.mount.equipment_code);
                let group = slot.mount.group;
                let set = if group_keys.shared() {
                    slot.groups
                } else {
                    launched
                        .weapon_sets
                        .get(&code)
                        .copied()
                        .unwrap_or_else(|| one_group_set(u32::from(group)))
                };
                GroupedWeapon { code, group, set }
            })
            .collect(),
    }
}

pub fn section_missing(current: &MekConfig, reference: &MekConfig, section: usize) -> bool {
    match (current.pieces.get(section), reference.pieces.get(section)) {
        (Some(a), Some(b)) => a
            .active_critical_slots()
            .iter()
            .zip(b.active_critical_slots().iter().copied())
            .any(|(&live, wanted)| wanted != 0 && live != wanted),
        _ => false,
    }
}

/// Adopt deliberate refit edits into repair targets, keeping unchanged losses.
pub fn refit_reference(before: &MekConfig, after: &MekConfig, reference: &mut MekConfig) {
    // A refit may reuse the code of a lost mount at a new location. Its old
    // footprint must not become a second copy when the Mech is repaired.
    let reused: Vec<u16> = after
        .weapons
        .iter()
        .filter(|w| {
            !before
                .weapons
                .iter()
                .any(|old| old.equipment_code == w.equipment_code)
        })
        .map(|w| w.equipment_code as u16)
        .chain(
            after
                .ammunition
                .iter()
                .filter(|a| {
                    !before
                        .ammunition
                        .iter()
                        .any(|old| old.ammunition_code == a.ammunition_code)
                })
                .map(|a| a.ammunition_code as u16),
        )
        .collect();
    for piece in &mut reference.pieces {
        for code in piece
            .critical_slots
            .iter_mut()
            .take(piece.critical_slot_count as usize)
        {
            if reused.contains(code) {
                *code = 0;
            }
        }
    }
    for ((old, new), target) in before
        .pieces
        .iter()
        .zip(&after.pieces)
        .zip(&mut reference.pieces)
    {
        for ((&old, &new), wanted) in old
            .critical_slots
            .iter()
            .zip(&new.critical_slots)
            .zip(&mut target.critical_slots)
        {
            if old != new {
                *wanted = new;
            }
        }
        if old.armor != new.armor {
            target.armor = new.armor;
        }
        if old.rear_armor != new.rear_armor {
            target.rear_armor = new.rear_armor;
        }
    }
    reference.movement = after.movement;
    reference.base_cooling += after.base_cooling - before.base_cooling;
    reference.jump += after.jump - before.jump;
    for w in &after.weapons {
        if let Some(old) = reference
            .weapons
            .iter_mut()
            .find(|old| old.equipment_code == w.equipment_code)
        {
            *old = w.clone();
        } else {
            reference.weapons.push(w.clone());
        }
    }
    for a in &after.ammunition {
        if let Some(old) = reference
            .ammunition
            .iter_mut()
            .find(|old| old.ammunition_code == a.ammunition_code)
        {
            *old = a.clone();
        } else {
            reference.ammunition.push(a.clone());
        }
    }
    let codes: Vec<u16> = reference
        .pieces
        .iter()
        .flat_map(|p| p.active_critical_slots().iter().copied())
        .collect();
    reference.weapons.retain(|w| {
        codes.contains(&(w.equipment_code as u16))
            || after
                .weapons
                .iter()
                .any(|a| a.equipment_code == w.equipment_code)
    });
    reference.ammunition.retain(|a| {
        codes.contains(&(a.ammunition_code as u16))
            || after
                .ammunition
                .iter()
                .any(|b| b.ammunition_code == a.ammunition_code)
    });
    reference.weapon_count = reference.weapons.len() as u32;
    reference.ammunition_count = reference.ammunition.len() as u32;
}
