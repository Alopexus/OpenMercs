//! Display summaries of the selected configuration; no inventory transactions.
use super::mechlab_equipment::{weapon_category, weapon_label};
use super::*;
use mercs_formats::mek::{
    CriticalSlotCode, InstalledEquipmentFamily as Family, decode_critical_slot,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadoutLine {
    pub label: String,
    pub count: usize,
    pub category: LabCategory,
    pub technology: &'static str,
    /// Known destroyed mount or missing/exhausted ammunition bin.
    pub destroyed: bool,
    /// Fitted and damaged (ADR 0336): it does nothing until it is repaired.
    pub damaged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HangarLoadout {
    pub weapons: Vec<LoadoutLine>,
    /// Counts are bins, not remaining rounds (which this record does not carry).
    pub ammunition: Vec<LoadoutLine>,
    pub equipment: Vec<LoadoutLine>,
    /// Cooling already includes the chassis's integral sinks.
    pub heat_sinks: i32,
    pub double_heat_sinks: bool,
    pub jump_jets: i32,
    pub movement: i32,
    pub engine_rating: i32,
    pub alternate_engine: bool,
}

impl HangarLoadout {
    pub(super) fn from_mech(mech: &Mech) -> Self {
        let config = &mech.config;
        // Old section-only saves retain their original critical tables.
        // New saves also compare live mount/bin records with the repair target.
        let destroyed = |code: u32| {
            config.pieces.iter().any(|piece| {
                piece.internal <= 0
                    && piece
                        .active_critical_slots()
                        .iter()
                        .any(|&slot| u32::from(slot) == code)
            })
        };
        let hurt = |code: u32| {
            u16::try_from(code).is_ok_and(|code| mech.fitted_damaged().any(|c| c == code))
        };
        let group = |classes: Vec<(usize, bool, bool)>| {
            let mut counts = BTreeMap::new();
            for index in classes {
                *counts.entry(index).or_insert(0) += 1;
            }
            counts
                .into_iter()
                .map(|((index, destroyed, damaged), count)| LoadoutLine {
                    destroyed,
                    damaged,
                    label: weapon_label(index),
                    count,
                    category: weapon_category(index),
                    technology: mercs_campaign::catalog::SHELL_WEAPONS.get(index).map_or(
                        "",
                        |row| {
                            if row.technology_base == 0 {
                                "Clan"
                            } else {
                                "IS"
                            }
                        },
                    ),
                })
                .collect()
        };
        let display_config = mech.repair_config.as_ref().unwrap_or(config);
        let double = lab::has_double_heat_sinks(display_config);
        let mut view = Self {
            weapons: group(
                display_config
                    .weapons
                    .iter()
                    .map(|w| {
                        (
                            w.weapon_class as usize,
                            destroyed(w.equipment_code)
                                || !config
                                    .weapons
                                    .iter()
                                    .any(|live| live.equipment_code == w.equipment_code),
                            hurt(w.equipment_code),
                        )
                    })
                    .collect(),
            ),
            ammunition: group(
                display_config
                    .ammunition
                    .iter()
                    .map(|a| {
                        (
                            (a.weapon_code / 100) as usize,
                            destroyed(a.ammunition_code)
                                || !config
                                    .ammunition
                                    .iter()
                                    .any(|live| live.ammunition_code == a.ammunition_code),
                            false,
                        )
                    })
                    .collect(),
            ),
            heat_sinks: config.base_cooling.max(0) / if double { 2 } else { 1 },
            double_heat_sinks: double,
            jump_jets: config.jump.max(0),
            movement: config.movement,
            engine_rating: lab::engine_rating(config),
            alternate_engine: lab::has_alternate_engine(config),
            ..Self::default()
        };
        let mut families: BTreeMap<u16, (Family, BTreeSet<(usize, u16)>)> = BTreeMap::new();
        for (section, piece) in config.pieces.iter().enumerate() {
            for &code in piece.active_critical_slots() {
                let CriticalSlotCode::InstalledEquipment {
                    family: Some(family),
                    ..
                } = decode_critical_slot(code)
                else {
                    continue;
                };
                if !matches!(
                    family,
                    Family::Masc
                        | Family::TargetingComputer
                        | Family::Ecm
                        | Family::ArtemisIv
                        | Family::ActiveProbe
                        | Family::Tag
                        | Family::EndoSteel
                        | Family::FerroFibrousArmor
                        | Family::Case
                ) {
                    continue;
                }
                // Distributed upgrades are one whole-Mech system. CASE is per
                // section; other equipment instances may occupy several cells.
                let identity = if matches!(
                    family,
                    Family::EndoSteel | Family::FerroFibrousArmor | Family::Masc
                ) {
                    (0, family.family_code())
                } else if family == Family::Case {
                    (section, family.family_code())
                } else {
                    (0, code)
                };
                families
                    .entry(family.family_code())
                    .or_insert_with(|| (family, BTreeSet::new()))
                    .1
                    .insert(identity);
            }
        }
        let endo = families.contains_key(&9000);
        let ferro = families.contains_key(&9500);
        for (_, (family, instances)) in families {
            view.equipment.push(LoadoutLine {
                label: match family {
                    Family::Masc => "MASC",
                    Family::TargetingComputer => "Targeting computer",
                    Family::Ecm => "ECM",
                    Family::ArtemisIv => "Artemis IV",
                    Family::ActiveProbe => "Active probe",
                    Family::Tag => "TAG",
                    Family::EndoSteel => "Endo-steel structure",
                    Family::FerroFibrousArmor => "Ferro-fibrous armour",
                    Family::Case => "CASE",
                    _ => unreachable!(),
                }
                .into(),
                count: instances.len(),
                category: if family == Family::Tag {
                    LabCategory::Energy
                } else {
                    LabCategory::Equipment
                },
                technology: "",
                destroyed: false,
                damaged: false,
            });
        }
        for (present, label) in [(endo, "Standard structure"), (ferro, "Standard armour")] {
            if !present {
                view.equipment.push(LoadoutLine {
                    label: label.into(),
                    count: 1,
                    category: LabCategory::Equipment,
                    technology: "",
                    destroyed: false,
                    damaged: false,
                });
            }
        }
        // The counts above are of what is fitted; the damaged of them again,
        // by kind.
        for (family, label) in [
            (
                8000,
                if double {
                    "Double heat sink"
                } else {
                    "Single heat sink"
                },
            ),
            (8500, "Jump jet"),
            (9550, "CASE"),
        ] {
            let count = mech
                .fitted_damaged()
                .filter(|code| code / 50 * 50 == family)
                .count();
            if count > 0 {
                view.equipment.push(LoadoutLine {
                    label: format!("{label}, damaged"),
                    count,
                    category: LabCategory::Equipment,
                    technology: "",
                    destroyed: false,
                    damaged: true,
                });
            }
        }
        if mech.technology_base == 0 {
            view.equipment.retain(|e| e.label != "CASE");
            view.equipment.push(LoadoutLine {
                label: "CASE (integral)".into(),
                count: 1,
                category: LabCategory::Equipment,
                technology: "",
                destroyed: false,
                damaged: false,
            });
        }
        view
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionCondition {
    Intact,
    Damaged,
    Critical,
    Destroyed,
}

/// **How worn a section looks on the shell's Mech models**, from 0 (as
/// authored) to 255 (destroyed): the armour and structure it has lost, as a
/// share of what its reference carries, all three facings summed. A destroyed
/// section is 255 whatever its numbers say. A facing with no reference
/// (an arm's absent rear armour) adds nothing to either side.
///
/// This is presentation, not a recovered rule. Until 2026-09-23 the models
/// tinted any damaged section a flat red, whatever the damage; the owner asked
/// for a darkening and battle-worn look in proportion to the damage instead.
#[must_use]
pub fn section_wear(current: [i32; 3], reference: [i32; 3], destroyed: bool) -> u8 {
    if destroyed {
        return 255;
    }
    let (mut lost, mut total) = (0i64, 0i64);
    for (now, full) in current.into_iter().zip(reference) {
        if full <= 0 {
            continue;
        }
        let full = i64::from(full);
        lost += full - i64::from(now).clamp(0, full);
        total += full;
    }
    if total == 0 || lost == 0 {
        return 0;
    }
    // Any loss shows: one point off a large section still reads as touched.
    u8::try_from((lost * 255 / total).clamp(1, 255)).unwrap_or(255)
}

impl SectionLine {
    /// [`section_wear`] of this line against its maxima.
    #[must_use]
    pub fn wear(&self) -> u8 {
        section_wear(
            [self.front_armor, self.rear_armor, self.internal],
            [self.front_armor_max, self.rear_armor_max, self.internal_max],
            self.destroyed,
        )
    }

    /// The worst remaining armour facing or structure. Zero-reference facings
    /// (e.g. an arm's absent rear armour) do not indicate damage.
    pub fn condition(&self) -> SectionCondition {
        if self.destroyed {
            return SectionCondition::Destroyed;
        }
        let levels = [
            (self.front_armor, self.front_armor_max),
            (self.rear_armor, self.rear_armor_max),
            (self.internal, self.internal_max),
        ];
        if levels
            .iter()
            .any(|&(current, max)| max > 0 && i64::from(current) * 4 <= i64::from(max))
        {
            SectionCondition::Critical
        } else if levels
            .iter()
            .any(|&(current, max)| max > 0 && current < max)
        {
            SectionCondition::Damaged
        } else {
            SectionCondition::Intact
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_formats::mek::{MekAmmunition, MekPiece, MekWeapon};

    #[test]
    fn summary_counts_instances_and_bins_instead_of_critical_cells() {
        let mut shell = super::super::tests::bay(0, 1);
        let mut mech = shell.contract.take().unwrap().offered.mechs.remove(0);
        mech.technology_base = 1;
        mech.config.pieces = vec![
            MekPiece {
                armor: 10,
                rear_armor: 0,
                internal: 5,
                critical_slots: [0; 12],
                critical_slot_count: 12,
                location_metadata: 0
            };
            8
        ];
        mech.config.weapons = vec![1, 2]
            .into_iter()
            .map(|i| MekWeapon {
                equipment_code: 3500 + i,
                weapon_class: 35,
                instance: i,
                mount_metadata: 0,
            })
            .collect();
        mech.config.ammunition = vec![1, 2]
            .into_iter()
            .map(|i| MekAmmunition {
                ammunition_code: 13500 + i,
                weapon_code: 3500 + i,
            })
            .collect();
        mech.config.pieces[0].critical_slots[..5].fill(3501);
        mech.config.pieces[0].critical_slots[5..10].fill(3502);
        mech.config.pieces[1].critical_slots.fill(9000);
        mech.config.pieces[2].critical_slots[..2].fill(9000);
        mech.config.pieces[3].critical_slots[0] = 9550;
        mech.config.pieces[4].critical_slots[0] = 9550;
        mech.config.pieces[7].critical_slot_count = 6;
        mech.config.pieces[7].critical_slots[10] = 7000; // inactive scratch cell
        mech.config.base_cooling = 36;
        mech.config.trailer_unknown[1] = 1;
        mech.config.jump = 3;
        let before = mech.clone();
        let view = HangarLoadout::from_mech(&mech);
        assert_eq!(view.weapons.len(), 1);
        assert_eq!(
            (view.weapons[0].label.as_str(), view.weapons[0].count),
            ("LRM 20", 2)
        );
        assert_eq!(
            (view.ammunition[0].count, view.heat_sinks, view.jump_jets),
            (2, 18, 3)
        );
        assert_eq!(
            view.equipment
                .iter()
                .find(|e| e.label == "Endo-steel structure")
                .unwrap()
                .count,
            1
        );
        assert_eq!(
            view.equipment
                .iter()
                .find(|e| e.label == "CASE")
                .unwrap()
                .count,
            2
        );
        assert!(
            !view
                .equipment
                .iter()
                .any(|e| e.label == "MASC" || e.label == "Standard structure")
        );
        assert_eq!(mech, before);
        mech.technology_base = 0;
        assert!(
            HangarLoadout::from_mech(&mech)
                .equipment
                .iter()
                .any(|e| e.label == "CASE (integral)")
        );
    }

    #[test]
    fn loadout_separates_destroyed_instances_without_treating_armour_damage_as_weapon_damage() {
        let mut shell = super::super::tests::bay(0, 1);
        let mut mech = shell.contract.take().unwrap().offered.mechs.remove(0);
        mech.config.pieces = vec![
            MekPiece {
                armor: 0,
                rear_armor: 0,
                internal: 1,
                critical_slots: [0; 12],
                critical_slot_count: 12,
                location_metadata: 0,
            };
            8
        ];
        mech.config.weapons = (1..=3)
            .map(|instance| MekWeapon {
                equipment_code: 3500 + instance,
                weapon_class: 35,
                instance,
                mount_metadata: 0,
            })
            .collect();
        mech.config.ammunition = (1..=2)
            .map(|instance| MekAmmunition {
                ammunition_code: 13500 + instance,
                weapon_code: 3500 + instance,
            })
            .collect();
        mech.config.pieces[4].critical_slots[..5].fill(3501);
        mech.config.pieces[4].critical_slots[5] = 13501;
        mech.config.pieces[5].critical_slots[..5].fill(3502);
        mech.config.pieces[5].critical_slots[5] = 13502;
        // Destroying either section of a multi-section weapon loses the instance.
        mech.config.pieces[1].critical_slots[0] = 3503;
        mech.config.pieces[4].critical_slots[6] = 3503;
        // Stale cells outside the active count cannot destroy a healthy weapon.
        mech.config.pieces[0].internal = 0;
        mech.config.pieces[0].critical_slot_count = 0;
        mech.config.pieces[0].critical_slots[0] = 3502;
        let view = HangarLoadout::from_mech(&mech);
        assert_eq!(view.weapons.len(), 1);
        assert!(
            !view.weapons[0].destroyed,
            "armour loss is not weapon damage"
        );
        mech.config.pieces[4].internal = 0;
        let view = HangarLoadout::from_mech(&mech);
        assert_eq!(
            view.weapons
                .iter()
                .map(|w| (w.count, w.destroyed))
                .collect::<Vec<_>>(),
            vec![(1, false), (2, true)]
        );
        assert_eq!(
            view.ammunition
                .iter()
                .map(|w| (w.count, w.destroyed))
                .collect::<Vec<_>>(),
            vec![(1, false), (1, true)]
        );
        mech.config.pieces[4].internal = 5;
        assert!(
            HangarLoadout::from_mech(&mech)
                .weapons
                .iter()
                .all(|w| !w.destroyed)
        );
    }

    #[test]
    fn paper_doll_condition_includes_rear_armour_and_internal_damage() {
        let mut section = SectionLine {
            name: "Torso",
            front_armor: 10,
            front_armor_max: 10,
            rear_armor: 4,
            rear_armor_max: 4,
            internal: 5,
            internal_max: 5,
            destroyed: false,
        };
        assert_eq!(section.condition(), SectionCondition::Intact);
        section.rear_armor = 3;
        assert_eq!(section.condition(), SectionCondition::Damaged);
        section.rear_armor = 4;
        section.internal = 1;
        assert_eq!(section.condition(), SectionCondition::Critical);
        section.destroyed = true;
        assert_eq!(section.condition(), SectionCondition::Destroyed);
    }

    /// Wear is the share of armour and structure lost, in proportion, with
    /// a destroyed section at the top and an absent facing counting for
    /// nothing.
    #[test]
    fn wear_is_the_share_of_armour_and_structure_lost() {
        assert_eq!(section_wear([10, 4, 6], [10, 4, 6], false), 0);
        assert_eq!(section_wear([5, 4, 6], [10, 4, 6], false), 63);
        assert_eq!(section_wear([0, 0, 3], [10, 4, 6], false), 216);
        assert_eq!(section_wear([0, 0, 0], [10, 4, 6], false), 255);
        assert_eq!(section_wear([10, 4, 6], [10, 4, 6], true), 255);
        // Negative values count as nothing left, not as more than all of it.
        assert_eq!(section_wear([-3, 0, 0], [10, 0, 6], false), 255);
        // An arm's absent rear armour neither adds nor hides damage.
        assert_eq!(section_wear([5, 0, 6], [10, 0, 6], false), 79);
        // One point off still shows.
        assert_eq!(section_wear([399, 0, 0], [400, 0, 0], false), 1);
        let line = SectionLine {
            name: "Torso",
            front_armor: 5,
            front_armor_max: 10,
            rear_armor: 4,
            rear_armor_max: 4,
            internal: 6,
            internal_max: 6,
            destroyed: false,
        };
        assert_eq!(line.wear(), 63);
    }

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn offered_loadouts_are_counted_across_the_archive() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let group = mercs_formats::prj_directory::parse_group(&bytes, "BWD").unwrap();
        let archive = crate::Archive::open(bytes).unwrap();
        let mut seen = BTreeSet::new();
        let (mut doubles, mut jumpers, mut weapon_groups, mut ammo_bins) = (0, 0, 0, 0);
        for symbol in group.symbols {
            let Some(definition) = archive.definition(&symbol.name) else {
                continue;
            };
            let Ok((contract, _)) = mercs_campaign::progression::contract_from_definition(
                &symbol.name,
                &definition,
                &archive,
            ) else {
                continue;
            };
            for mech in contract.offered.mechs {
                if !seen.insert(mech.designation.clone()) {
                    continue;
                }
                let view = HangarLoadout::from_mech(&mech);
                assert_eq!(
                    view.weapons.iter().map(|w| w.count).sum::<usize>(),
                    mech.config.weapons.len()
                );
                assert_eq!(
                    view.ammunition.iter().map(|w| w.count).sum::<usize>(),
                    mech.config.ammunition.len()
                );
                assert_eq!(
                    view.heat_sinks * if view.double_heat_sinks { 2 } else { 1 },
                    mech.config.base_cooling,
                    "{} cooling",
                    mech.designation
                );
                doubles += usize::from(view.double_heat_sinks);
                jumpers += usize::from(view.jump_jets > 0);
                weapon_groups += view.weapons.len();
                ammo_bins += view.ammunition.iter().map(|w| w.count).sum::<usize>();
            }
        }
        println!(
            "Hangar loadouts: {} configurations, {doubles} double-sink, {jumpers} jumping, {weapon_groups} weapon groups, {ammo_bins} ammo bins",
            seen.len()
        );
        assert_eq!((seen.len(), doubles, jumpers), (59, 11, 17));
    }
}
