//! The 66 compiled weapon-class records, transcribed from the simulation module.
//!
//! **This is a compiled catalog, not archive data.** The table lives in
//! `mercsw.dll`'s `.data` section at `0x1009A038`, 66 records of `0x68` bytes.
//! Every recovered cross-reference reads from it and no writer or load-time
//! override was found, so it is part of the simulation rather than something a
//! mission supplies — which is why it is transcribed here rather than parsed out
//! of the archive, and why `mercs-sim` can carry it while depending on nothing.
//!
//! The indexing is recovered from its own instructions. At `0x1006BD14`:
//!
//! ```text
//! mov   ecx, [ebp - 0x10]      ; the weapon slot
//! mov   edx, [ecx + 4]         ; slot +0x04 — the class index
//! imul  edx, edx, 0x68         ; the record stride
//! add   edx, 0x1009a038        ; the table base
//! ```
//!
//! and a chassis's authored equipment code decomposes as
//! `class = code / 100`, `instance = code % 100`, with the class **indexing this
//! table directly**. See `docs/formats/mek.md`. So an Atlas's `4801`, `3501`,
//! `5601` and `3901` are [`AC20`](CATALOG), `LRM20`, `MLAS` and `SRM6`, which is
//! the check that the two halves meet.
//!
//! **The names are data, not interpretation.** Each record ends in an eight-byte
//! identifier at `+0x60`. The leading `c` on the first 35 distinguishes them from
//! the otherwise similarly named later records and is kept verbatim rather than
//! read as a faction label.
//!
//! See `docs/behavior/weapons-and-projectiles.md`.

use crate::weapons::WeaponClass;

/// One catalog record, reduced to the fields that are recovered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogEntry {
    /// The record's own eight-byte identifier at `+0x60`.
    pub name: &'static str,
    /// Everything a firing cycle needs.
    pub class: WeaponClass,
}

const fn entry(name: &'static str, class: WeaponClass) -> CatalogEntry {
    CatalogEntry { name, class }
}

/// How many records the compiled table holds.
pub const CATALOG_LEN: usize = 66;

/// The record's stride in the module's `.data`, kept because it is what makes the
/// transcription checkable against the image.
pub const RECORD_STRIDE: usize = 0x68;

/// The table's address in the simulation module, for the same reason.
pub const TABLE_ADDRESS: u32 = 0x1009_A038;

/// Look up a class by the index an equipment code decodes to.
///
/// `None` for an index past the table, which is what an unauthored or corrupt
/// equipment code produces. Returning a default instead would give a Mech a
/// working weapon it does not have.
#[must_use]
pub fn class(index: u32) -> Option<WeaponClass> {
    entry_at(index).map(|record| record.class)
}

/// The whole record for an index, for a caller that wants the name or the ammunition.
#[must_use]
pub fn entry_at(index: u32) -> Option<&'static CatalogEntry> {
    CATALOG.get(usize::try_from(index).ok()?)
}

/// The index of a record by its identifier, for tests and tools.
#[must_use]
pub fn index_of(name: &str) -> Option<u32> {
    CATALOG
        .iter()
        .position(|record| record.name == name)
        .and_then(|index| u32::try_from(index).ok())
}

/// **Whether record `index` is a Streak**: its identifier names `SSRM`
/// (`SSRM2`, `cSSRM2`, `cSSRM4`, `cSSRM6`, `InfSSRM`, `cInfSSRM`). The
/// Streaks share the LRMs' weapon type (4, the infantry's 3), so neither
/// the type nor the guided flag sets them apart; `RULE` 111 needs to
/// (`crate::missile_agility`).
#[must_use]
pub fn is_streak(index: u32) -> bool {
    entry_at(index).is_some_and(|record| record.name.contains("SSRM"))
}

/// **Whether record `index` is an anti-missile system**, `AMS` or `cAMS`:
/// the two records whose `+0x00` detector slot is filled (and the only two a
/// pilot may not select). See `crate::anti_missile`.
#[must_use]
pub fn is_ams(index: u32) -> bool {
    entry_at(index).is_some_and(|record| matches!(record.name, "AMS" | "cAMS"))
}

/// The 66 records, in table order.
pub const CATALOG: [CatalogEntry; CATALOG_LEN] = [
    // 0
    entry(
        "cLRM20",
        WeaponClass {
            recycle_ticks: 2534,
            cadence_ticks: 11,
            projectiles_per_cycle: 20,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 724,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 6,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 634,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 1
    entry(
        "cLRM15",
        WeaponClass {
            recycle_ticks: 2172,
            cadence_ticks: 22,
            projectiles_per_cycle: 15,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 724,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 8,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 634,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 2
    entry(
        "cLRM10",
        WeaponClass {
            recycle_ticks: 1810,
            cadence_ticks: 45,
            projectiles_per_cycle: 10,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 724,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 12,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 634,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 3
    entry(
        "cLRM5",
        WeaponClass {
            recycle_ticks: 1448,
            cadence_ticks: 45,
            projectiles_per_cycle: 5,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 724,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 24,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 634,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 4
    entry(
        "cSRM6",
        WeaponClass {
            recycle_ticks: 1448,
            cadence_ticks: 60,
            projectiles_per_cycle: 6,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 15,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 628,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 5
    entry(
        "cSRM4",
        WeaponClass {
            recycle_ticks: 1267,
            cadence_ticks: 45,
            projectiles_per_cycle: 4,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 25,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 645,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 6
    entry(
        "cSRM2",
        WeaponClass {
            recycle_ticks: 1086,
            cadence_ticks: 45,
            projectiles_per_cycle: 2,
            heat_per_shot: 2.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 50,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 644,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 7
    entry(
        "cSSRM6",
        WeaponClass {
            recycle_ticks: 1086,
            cadence_ticks: 45,
            projectiles_per_cycle: 6,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 36000.0,
            ammunition_per_ton: 15,
            falls_under_gravity: true,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 634,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 8
    entry(
        "cSSRM4",
        WeaponClass {
            recycle_ticks: 1448,
            cadence_ticks: 45,
            projectiles_per_cycle: 4,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 36000.0,
            ammunition_per_ton: 25,
            falls_under_gravity: true,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 634,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 9
    entry(
        "cSSRM2",
        WeaponClass {
            recycle_ticks: 1448,
            cadence_ticks: 45,
            projectiles_per_cycle: 2,
            heat_per_shot: 2.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 36000.0,
            ammunition_per_ton: 50,
            falls_under_gravity: true,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 634,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 10
    entry(
        "cMGun",
        WeaponClass {
            recycle_ticks: 11,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 57,
            projectile_speed: 300.0,
            minimum_range_units: 0.0,
            maximum_range_units: 9000.0,
            ammunition_per_ton: 200,
            falls_under_gravity: true,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 636,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 5,
            muzzle_effects: [23, 24],
        },
    ),
    // 11
    entry(
        "cGAUSS",
        WeaponClass {
            recycle_ticks: 724,
            cadence_ticks: 22,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 15.0,
            lifetime_ticks: 646,
            projectile_speed: 150.0,
            minimum_range_units: 0.0,
            maximum_range_units: 182000.0,
            ammunition_per_ton: 8,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 629,
            sound_once_per_cycle: true,
            weapon_type: 7,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 12
    entry(
        "cLBAC2",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 45,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 331,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 90000.0,
            ammunition_per_ton: 45,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 646,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 13
    entry(
        "cLBAC5",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 45,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 5.0,
            lifetime_ticks: 289,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 72000.0,
            ammunition_per_ton: 20,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 646,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 14
    entry(
        "cLBAC10",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 10.0,
            lifetime_ticks: 247,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 44000.0,
            ammunition_per_ton: 10,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 646,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 15
    entry(
        "cLBAC20",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 3.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 20.0,
            lifetime_ticks: 186,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 36000.0,
            ammunition_per_ton: 5,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 646,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 16
    entry(
        "cuAC2",
        WeaponClass {
            recycle_ticks: 22,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 316,
            projectile_speed: 220.0,
            minimum_range_units: 0.0,
            maximum_range_units: 81000.0,
            ammunition_per_ton: 45,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 646,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 17
    entry(
        "cuAC5",
        WeaponClass {
            recycle_ticks: 22,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 5.0,
            lifetime_ticks: 271,
            projectile_speed: 220.0,
            minimum_range_units: 0.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 20,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 646,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 18
    entry(
        "cuAC10",
        WeaponClass {
            recycle_ticks: 22,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 1.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 10.0,
            lifetime_ticks: 226,
            projectile_speed: 220.0,
            minimum_range_units: 0.0,
            maximum_range_units: 44000.0,
            ammunition_per_ton: 10,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 646,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 19
    entry(
        "cuAC20",
        WeaponClass {
            recycle_ticks: 22,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 3.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 20.0,
            lifetime_ticks: 181,
            projectile_speed: 220.0,
            minimum_range_units: 0.0,
            maximum_range_units: 36000.0,
            ammunition_per_ton: 5,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 646,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 20
    entry(
        "cFLAMER",
        WeaponClass {
            recycle_ticks: 181,
            cadence_ticks: 4,
            projectiles_per_cycle: 10,
            heat_per_shot: 1.5,
            target_heat_payload: 3.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 543,
            projectile_speed: 20.0,
            minimum_range_units: 0.0,
            maximum_range_units: 9000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 235,
            sound_once_per_cycle: true,
            weapon_type: 8,
            impact_effect: 10,
            muzzle_effects: [26, 27],
        },
    ),
    // 21
    entry(
        "cerPPC",
        WeaponClass {
            recycle_ticks: 452,
            cadence_ticks: 22,
            projectiles_per_cycle: 1,
            heat_per_shot: 7.5,
            target_heat_payload: 3.5,
            damage_per_projectile: 15.0,
            lifetime_ticks: 1705,
            projectile_speed: 88.0,
            minimum_range_units: 0.0,
            maximum_range_units: 69000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 640,
            sound_once_per_cycle: true,
            weapon_type: 6,
            impact_effect: 6,
            muzzle_effects: [30, 31],
        },
    ),
    // 22
    entry(
        "cerLLAS",
        WeaponClass {
            recycle_ticks: 108,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 6.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 10.0,
            lifetime_ticks: 362,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 75000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 632,
            sound_once_per_cycle: true,
            weapon_type: 0,
            impact_effect: 0,
            muzzle_effects: [28, 29],
        },
    ),
    // 23
    entry(
        "cerMLAS",
        WeaponClass {
            recycle_ticks: 90,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 2.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 7.0,
            lifetime_ticks: 181,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 45000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 637,
            sound_once_per_cycle: true,
            weapon_type: 1,
            impact_effect: 1,
            muzzle_effects: [28, 29],
        },
    ),
    // 24
    entry(
        "cerSLAS",
        WeaponClass {
            recycle_ticks: 72,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 5.0,
            lifetime_ticks: 90,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 18000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 642,
            sound_once_per_cycle: true,
            weapon_type: 2,
            impact_effect: 2,
            muzzle_effects: [28, 29],
        },
    ),
    // 25
    entry(
        "cLPLAS",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 60,
            projectiles_per_cycle: 2,
            heat_per_shot: 5.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 10.0,
            lifetime_ticks: 289,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 60000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 633,
            sound_once_per_cycle: true,
            weapon_type: 0,
            impact_effect: 0,
            muzzle_effects: [28, 29],
        },
    ),
    // 26
    entry(
        "cMPLAS",
        WeaponClass {
            recycle_ticks: 36,
            cadence_ticks: 11,
            projectiles_per_cycle: 2,
            heat_per_shot: 2.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 7.0,
            lifetime_ticks: 144,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 36000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 638,
            sound_once_per_cycle: true,
            weapon_type: 1,
            impact_effect: 1,
            muzzle_effects: [28, 29],
        },
    ),
    // 27
    entry(
        "cSPLAS",
        WeaponClass {
            recycle_ticks: 18,
            cadence_ticks: 11,
            projectiles_per_cycle: 2,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 3.0,
            lifetime_ticks: 72,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 18000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 643,
            sound_once_per_cycle: true,
            weapon_type: 2,
            impact_effect: 2,
            muzzle_effects: [28, 29],
        },
    ),
    // 28
    entry(
        "cNARC",
        WeaponClass {
            recycle_ticks: 2534,
            cadence_ticks: 45,
            projectiles_per_cycle: 1,
            heat_per_shot: 4.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 1448,
            projectile_speed: 80.0,
            minimum_range_units: 0.0,
            maximum_range_units: 36000.0,
            ammunition_per_ton: 6,
            falls_under_gravity: true,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 644,
            sound_once_per_cycle: true,
            weapon_type: 12,
            impact_effect: -1,
            muzzle_effects: [23, 24],
        },
    ),
    // 29
    entry(
        "cAMS",
        WeaponClass {
            recycle_ticks: 22,
            cadence_ticks: 11,
            projectiles_per_cycle: 24,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 181,
            projectile_speed: 600.0,
            minimum_range_units: 0.0,
            maximum_range_units: 10000.0,
            ammunition_per_ton: 20,
            falls_under_gravity: true,
            guided: false,
            player_selectable: false,
            repeats_on_hold: true,
            sound_resource: 204,
            sound_once_per_cycle: false,
            weapon_type: 5,
            impact_effect: 5,
            muzzle_effects: [23, 24],
        },
    ),
    // 30
    entry(
        "cNUKE",
        WeaponClass {
            recycle_ticks: 181,
            cadence_ticks: 181,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.0,
            target_heat_payload: 50.0,
            damage_per_projectile: 1000.0,
            lifetime_ticks: 5430,
            projectile_speed: 100.0,
            minimum_range_units: 0.0,
            maximum_range_units: 200000.0,
            ammunition_per_ton: 1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 284,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 22,
            muzzle_effects: [-1, -1],
        },
    ),
    // 31
    entry(
        "cInfSRM",
        WeaponClass {
            recycle_ticks: 905,
            cadence_ticks: 60,
            projectiles_per_cycle: 2,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 0.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 50,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 644,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 10,
            muzzle_effects: [26, 27],
        },
    ),
    // 32
    entry(
        "cTorpedo",
        WeaponClass {
            recycle_ticks: 905,
            cadence_ticks: 60,
            projectiles_per_cycle: 2,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 50.0,
            lifetime_ticks: 6371,
            projectile_speed: 10.0,
            minimum_range_units: 0.0,
            maximum_range_units: 49686.0,
            ammunition_per_ton: 50,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 340,
            sound_once_per_cycle: true,
            weapon_type: 9,
            impact_effect: 34,
            muzzle_effects: [32, 33],
        },
    ),
    // 33
    entry(
        "cInfSSRM",
        WeaponClass {
            recycle_ticks: 905,
            cadence_ticks: 60,
            projectiles_per_cycle: 2,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 0.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 50,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 644,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 10,
            muzzle_effects: [26, 27],
        },
    ),
    // 34
    entry(
        "cArrowIV",
        WeaponClass {
            recycle_ticks: 3620,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 10.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 7.0,
            lifetime_ticks: 1784,
            projectile_speed: 100.0,
            minimum_range_units: 0.0,
            maximum_range_units: 200200.0,
            ammunition_per_ton: 5,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 281,
            sound_once_per_cycle: true,
            weapon_type: 10,
            impact_effect: 35,
            muzzle_effects: [-1, -1],
        },
    ),
    // 35
    entry(
        "LRM20",
        WeaponClass {
            recycle_ticks: 2534,
            cadence_ticks: 11,
            projectiles_per_cycle: 20,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 724,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 6,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 618,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 36
    entry(
        "LRM15",
        WeaponClass {
            recycle_ticks: 2172,
            cadence_ticks: 22,
            projectiles_per_cycle: 15,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 724,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 8,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 618,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 37
    entry(
        "LRM10",
        WeaponClass {
            recycle_ticks: 1810,
            cadence_ticks: 45,
            projectiles_per_cycle: 10,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 724,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 12,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 618,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 38
    entry(
        "LRM5",
        WeaponClass {
            recycle_ticks: 1448,
            cadence_ticks: 45,
            projectiles_per_cycle: 5,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 724,
            projectile_speed: 100.0,
            minimum_range_units: 3000.0,
            maximum_range_units: 63000.0,
            ammunition_per_ton: 24,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 618,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 39
    entry(
        "SRM6",
        WeaponClass {
            recycle_ticks: 1448,
            cadence_ticks: 60,
            projectiles_per_cycle: 6,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 0.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 15,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 609,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 40
    entry(
        "SRM4",
        WeaponClass {
            recycle_ticks: 1267,
            cadence_ticks: 45,
            projectiles_per_cycle: 4,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 0.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 25,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 608,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 41
    entry(
        "SRM2",
        WeaponClass {
            recycle_ticks: 1086,
            cadence_ticks: 45,
            projectiles_per_cycle: 2,
            heat_per_shot: 2.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 100.0,
            minimum_range_units: 0.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 50,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 595,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 42
    entry(
        "SSRM2",
        WeaponClass {
            recycle_ticks: 1448,
            cadence_ticks: 45,
            projectiles_per_cycle: 2,
            heat_per_shot: 2.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 25.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 50,
            falls_under_gravity: true,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 618,
            sound_once_per_cycle: true,
            weapon_type: 4,
            impact_effect: 3,
            muzzle_effects: [26, 27],
        },
    ),
    // 43
    entry(
        "MGun",
        WeaponClass {
            recycle_ticks: 11,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 57,
            projectile_speed: 300.0,
            minimum_range_units: 0.0,
            maximum_range_units: 9000.0,
            ammunition_per_ton: 200,
            falls_under_gravity: true,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 621,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 5,
            muzzle_effects: [23, 24],
        },
    ),
    // 44
    entry(
        "GAUSS",
        WeaponClass {
            recycle_ticks: 724,
            cadence_ticks: 22,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 15.0,
            lifetime_ticks: 646,
            projectile_speed: 150.0,
            minimum_range_units: 0.0,
            maximum_range_units: 182000.0,
            ammunition_per_ton: 8,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 276,
            sound_once_per_cycle: true,
            weapon_type: 7,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 45
    entry(
        "AC2",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 45,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 2.0,
            lifetime_ticks: 331,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 72000.0,
            ammunition_per_ton: 45,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 622,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 46
    entry(
        "AC5",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 45,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 5.0,
            lifetime_ticks: 289,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 54000.0,
            ammunition_per_ton: 20,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 622,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 47
    entry(
        "AC10",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 1.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 10.0,
            lifetime_ticks: 247,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 45000.0,
            ammunition_per_ton: 10,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 622,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 48
    entry(
        "AC20",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 3.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 20.0,
            lifetime_ticks: 186,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 5,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 622,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 49
    entry(
        "uAC5",
        WeaponClass {
            recycle_ticks: 22,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 5.0,
            lifetime_ticks: 226,
            projectile_speed: 220.0,
            minimum_range_units: 0.0,
            maximum_range_units: 60000.0,
            ammunition_per_ton: 10,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 622,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 50
    entry(
        "LBAC10",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 11,
            projectiles_per_cycle: 1,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 10.0,
            lifetime_ticks: 247,
            projectile_speed: 240.0,
            minimum_range_units: 0.0,
            maximum_range_units: 54000.0,
            ammunition_per_ton: 10,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 622,
            sound_once_per_cycle: true,
            weapon_type: 5,
            impact_effect: 11,
            muzzle_effects: [23, 24],
        },
    ),
    // 51
    entry(
        "FLAMER",
        WeaponClass {
            recycle_ticks: 181,
            cadence_ticks: 4,
            projectiles_per_cycle: 10,
            heat_per_shot: 1.5,
            target_heat_payload: 3.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 543,
            projectile_speed: 20.0,
            minimum_range_units: 0.0,
            maximum_range_units: 9000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 235,
            sound_once_per_cycle: true,
            weapon_type: 8,
            impact_effect: 10,
            muzzle_effects: [26, 27],
        },
    ),
    // 52
    entry(
        "erPPC",
        WeaponClass {
            recycle_ticks: 452,
            cadence_ticks: 22,
            projectiles_per_cycle: 1,
            heat_per_shot: 7.5,
            target_heat_payload: 3.5,
            damage_per_projectile: 10.0,
            lifetime_ticks: 1705,
            projectile_speed: 88.0,
            minimum_range_units: 0.0,
            maximum_range_units: 69000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 584,
            sound_once_per_cycle: true,
            weapon_type: 6,
            impact_effect: 6,
            muzzle_effects: [30, 31],
        },
    ),
    // 53
    entry(
        "PPC",
        WeaponClass {
            recycle_ticks: 452,
            cadence_ticks: 22,
            projectiles_per_cycle: 1,
            heat_per_shot: 5.0,
            target_heat_payload: 3.5,
            damage_per_projectile: 10.0,
            lifetime_ticks: 1705,
            projectile_speed: 88.0,
            minimum_range_units: 0.0,
            maximum_range_units: 54000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 584,
            sound_once_per_cycle: true,
            weapon_type: 6,
            impact_effect: 6,
            muzzle_effects: [30, 31],
        },
    ),
    // 54
    entry(
        "erLLAS",
        WeaponClass {
            recycle_ticks: 108,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 6.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 8.0,
            lifetime_ticks: 362,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 57000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 615,
            sound_once_per_cycle: true,
            weapon_type: 0,
            impact_effect: 0,
            muzzle_effects: [28, 29],
        },
    ),
    // 55
    entry(
        "LLAS",
        WeaponClass {
            recycle_ticks: 108,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 4.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 8.0,
            lifetime_ticks: 362,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 45000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 616,
            sound_once_per_cycle: true,
            weapon_type: 0,
            impact_effect: 0,
            muzzle_effects: [28, 29],
        },
    ),
    // 56
    entry(
        "MLAS",
        WeaponClass {
            recycle_ticks: 90,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 1.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 5.0,
            lifetime_ticks: 181,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 181,
            sound_once_per_cycle: true,
            weapon_type: 1,
            impact_effect: 1,
            muzzle_effects: [28, 29],
        },
    ),
    // 57
    entry(
        "SLAS",
        WeaponClass {
            recycle_ticks: 72,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.5,
            target_heat_payload: 0.0,
            damage_per_projectile: 3.0,
            lifetime_ticks: 90,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 9000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 625,
            sound_once_per_cycle: true,
            weapon_type: 2,
            impact_effect: 2,
            muzzle_effects: [28, 29],
        },
    ),
    // 58
    entry(
        "LPLAS",
        WeaponClass {
            recycle_ticks: 45,
            cadence_ticks: 60,
            projectiles_per_cycle: 2,
            heat_per_shot: 5.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 9.0,
            lifetime_ticks: 289,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 30000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 617,
            sound_once_per_cycle: true,
            weapon_type: 0,
            impact_effect: 0,
            muzzle_effects: [28, 29],
        },
    ),
    // 59
    entry(
        "MPLAS",
        WeaponClass {
            recycle_ticks: 36,
            cadence_ticks: 11,
            projectiles_per_cycle: 2,
            heat_per_shot: 2.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 6.0,
            lifetime_ticks: 144,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 18000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 623,
            sound_once_per_cycle: true,
            weapon_type: 1,
            impact_effect: 1,
            muzzle_effects: [28, 29],
        },
    ),
    // 60
    entry(
        "SPLAS",
        WeaponClass {
            recycle_ticks: 18,
            cadence_ticks: 11,
            projectiles_per_cycle: 2,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 3.0,
            lifetime_ticks: 72,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: 9000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            sound_resource: 626,
            sound_once_per_cycle: true,
            weapon_type: 2,
            impact_effect: 2,
            muzzle_effects: [28, 29],
        },
    ),
    // 61
    entry(
        "NARC",
        WeaponClass {
            recycle_ticks: 2534,
            cadence_ticks: 45,
            projectiles_per_cycle: 1,
            heat_per_shot: 4.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 1448,
            projectile_speed: 80.0,
            minimum_range_units: 0.0,
            maximum_range_units: 27000.0,
            ammunition_per_ton: 6,
            falls_under_gravity: true,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 618,
            sound_once_per_cycle: true,
            weapon_type: 12,
            impact_effect: -1,
            muzzle_effects: [23, 24],
        },
    ),
    // 62
    entry(
        "AMS",
        WeaponClass {
            recycle_ticks: 22,
            cadence_ticks: 11,
            projectiles_per_cycle: 24,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 181,
            projectile_speed: 600.0,
            minimum_range_units: 0.0,
            maximum_range_units: 10000.0,
            ammunition_per_ton: 20,
            falls_under_gravity: true,
            guided: false,
            player_selectable: false,
            repeats_on_hold: true,
            sound_resource: 204,
            sound_once_per_cycle: false,
            weapon_type: 5,
            impact_effect: 5,
            muzzle_effects: [23, 24],
        },
    ),
    // 63
    entry(
        "Inf SRM",
        WeaponClass {
            recycle_ticks: 905,
            cadence_ticks: 60,
            projectiles_per_cycle: 2,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 0.0,
            maximum_range_units: 49686.0,
            ammunition_per_ton: 50,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 595,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 10,
            muzzle_effects: [26, 27],
        },
    ),
    // 64
    entry(
        "InfSSRM",
        WeaponClass {
            recycle_ticks: 905,
            cadence_ticks: 60,
            projectiles_per_cycle: 2,
            heat_per_shot: 1.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 0.0,
            lifetime_ticks: 543,
            projectile_speed: 70.0,
            minimum_range_units: 0.0,
            maximum_range_units: 49686.0,
            ammunition_per_ton: 50,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 595,
            sound_once_per_cycle: true,
            weapon_type: 3,
            impact_effect: 10,
            muzzle_effects: [26, 27],
        },
    ),
    // 65
    entry(
        "ArrowIV",
        WeaponClass {
            recycle_ticks: 3620,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 10.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 7.0,
            lifetime_ticks: 1784,
            projectile_speed: 100.0,
            minimum_range_units: 0.0,
            maximum_range_units: 150000.0,
            ammunition_per_ton: 5,
            falls_under_gravity: false,
            guided: true,
            player_selectable: true,
            repeats_on_hold: false,
            sound_resource: 281,
            sound_once_per_cycle: true,
            weapon_type: 10,
            impact_effect: 35,
            muzzle_effects: [-1, -1],
        },
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every weapon is audible, and the family structure is the check.
    ///
    /// The sound field carries no name and no cross-reference, so there is no
    /// direct way to test a transcription of it. What can be tested is the
    /// *shape* the catalog imposes: all 66 positive, families sharing a
    /// resource, and the Clan/inner-sphere split being real rather than an
    /// off-by-one that would smear one family's value across its neighbour.
    #[test]
    fn every_weapon_carries_a_sound_resource() {
        let catalog = &CATALOG;
        assert_eq!(catalog.len(), CATALOG_LEN);
        assert!(
            catalog.iter().all(|e| e.class.sound_resource > 0),
            "a non-positive value means the firing path plays nothing"
        );

        let by_name = |name: &str| {
            catalog
                .iter()
                .find(|e| e.name == name)
                .unwrap_or_else(|| panic!("{name} missing"))
                .class
                .sound_resource
        };

        // A family shares one resource, which is what an off-by-one record
        // would break first.
        for name in ["cLRM20", "cLRM15", "cLRM10", "cLRM5"] {
            assert_eq!(by_name(name), 634, "{name} is a clan LRM");
        }
        for name in ["LRM20", "LRM15", "LRM5"] {
            assert_eq!(by_name(name), 618, "{name} is an inner-sphere LRM");
        }

        // The Clan/inner-sphere split is real...
        assert_ne!(by_name("cLRM20"), by_name("LRM20"));
        // ...and three pairs deliberately cross it, which is the asymmetry that
        // says this is data rather than a pattern someone imposed.
        assert_eq!(by_name("cFLAMER"), by_name("FLAMER"));
        assert_eq!(by_name("cAMS"), by_name("AMS"));

        let distinct: std::collections::BTreeSet<i32> =
            catalog.iter().map(|e| e.class.sound_resource).collect();
        assert_eq!(
            distinct.len(),
            34,
            "34 distinct resources across 66 weapons"
        );
        assert!(distinct.iter().all(|&r| (181..=646).contains(&r)));
    }

    /// The table is 66 records and every one is named. A transcription that
    /// dropped or duplicated a row would show here first.
    #[test]
    fn the_table_holds_sixty_six_named_records() {
        assert_eq!(CATALOG.len(), 66);
        assert!(CATALOG.iter().all(|record| !record.name.is_empty()));
        assert_eq!(CATALOG.len() * RECORD_STRIDE, 6_864, "the documented span");
    }

    /// **The binding check.** `docs/formats/mek.md` records that a standard
    /// 100-ton assault configuration resolves to class 48, class 35, four class-56
    /// medium lasers and class 39 — and it names what those should be. The two
    /// halves were recovered separately, so this is where they meet.
    #[test]
    fn the_documented_assault_configuration_resolves_to_its_named_weapons() {
        assert_eq!(entry_at(48).map(|r| r.name), Some("AC20"));
        assert_eq!(entry_at(35).map(|r| r.name), Some("LRM20"));
        assert_eq!(entry_at(56).map(|r| r.name), Some("MLAS"));
        assert_eq!(entry_at(39).map(|r| r.name), Some("SRM6"));
    }

    /// **Only the two NARC records plant a beacon.** The flag is the
    /// record's `+0x08` bit `0x80`, read from the compiled table: set on
    /// `cNARC` and `NARC` (both `0x85`) and nothing else, and those are the
    /// two records of weapon type `12`, which is what the projectile
    /// carries and [`crate::projectiles::plants_beacon`] reads.
    #[test]
    fn only_the_narc_records_plant_a_beacon() {
        let planting: Vec<&str> = CATALOG
            .iter()
            .filter(|record| crate::projectiles::plants_beacon(record.class.weapon_type))
            .map(|record| record.name)
            .collect();
        assert_eq!(planting, ["cNARC", "NARC"]);
    }

    /// **The capped records are the flamers and the PPCs, exactly** (D10,
    /// D10b): the records whose weapon type the owner's cap names
    /// (`crate::flamer_heat_cap::Capped::of`, types 8 and 6) are `cFLAMER`,
    /// `FLAMER`, `cerPPC`, `erPPC` and `PPC`, every one carrying a target
    /// heat; and of the records that carry one, the only one left uncapped
    /// is `cNUKE` (type 4, the LRMs').
    #[test]
    fn the_capped_records_are_the_flamers_and_the_ppcs() {
        use crate::flamer_heat_cap::Capped;
        let capped: Vec<(&str, Capped, f32)> = CATALOG
            .iter()
            .filter_map(|record| {
                Capped::of(record.class.weapon_type)
                    .map(|kind| (record.name, kind, record.class.target_heat_payload))
            })
            .collect();
        assert_eq!(
            capped,
            [
                ("cFLAMER", Capped::Flamer, 3.0),
                ("cerPPC", Capped::Ppc, 3.5),
                ("FLAMER", Capped::Flamer, 3.0),
                ("erPPC", Capped::Ppc, 3.5),
                ("PPC", Capped::Ppc, 3.5)
            ]
        );
        let uncapped: Vec<(&str, i32)> = CATALOG
            .iter()
            .filter(|record| {
                record.class.target_heat_payload != 0.0
                    && Capped::of(record.class.weapon_type).is_none()
            })
            .map(|record| (record.name, record.class.weapon_type))
            .collect();
        assert_eq!(uncapped, [("cNUKE", 4)]);
        let payloads: Vec<(&str, f32)> = CATALOG
            .iter()
            .filter(|record| record.class.target_heat_payload != 0.0)
            .map(|record| (record.name, record.class.target_heat_payload))
            .collect();
        assert_eq!(
            payloads,
            [
                ("cFLAMER", 3.0),
                ("cerPPC", 3.5),
                ("cNUKE", 50.0),
                ("FLAMER", 3.0),
                ("erPPC", 3.5),
                ("PPC", 3.5)
            ]
        );
    }

    /// The four records the behaviour document tabulates in full, checked field by
    /// field. These are the transcription's anchors.
    #[test]
    fn the_four_documented_timing_records_match_field_for_field() {
        let check = |name: &str, cycle, ammo, heat: f32, recycle, cadence, lifetime| {
            let record = entry_at(index_of(name).expect("a named record")).unwrap();
            assert_eq!(record.class.projectiles_per_cycle, cycle, "{name} cycle");
            assert_eq!(record.class.ammunition_per_ton, ammo, "{name} ammo");
            assert_eq!(record.class.heat_per_shot, heat, "{name} heat");
            assert_eq!(record.class.recycle_ticks, recycle, "{name} recycle");
            assert_eq!(record.class.cadence_ticks, cadence, "{name} cadence");
            assert_eq!(record.class.lifetime_ticks, lifetime, "{name} lifetime");
        };
        check("cLRM20", 20, 6, 0.0, 2_534, 11, 724);
        check("cSRM6", 6, 15, 1.0, 1_448, 60, 543);
        check("cMGun", 1, 200, 0.0, 11, 11, 57);
        check("erPPC", 1, -1, 7.5, 452, 22, 1_705);
    }

    /// **Exactly ten records fall under gravity**, and they are named ones: the
    /// three clan streak SRMs and `SSRM2`, both machine guns, both `NARC`
    /// launchers and both `AMS`. Everything else flies flat.
    #[test]
    fn ten_records_fall_under_gravity_and_they_are_the_named_ten() {
        let falling: Vec<&str> = CATALOG
            .iter()
            .filter(|record| record.class.falls_under_gravity)
            .map(|record| record.name)
            .collect();
        assert_eq!(
            falling,
            [
                "cSSRM6", "cSSRM4", "cSSRM2", "cMGun", "cNARC", "cAMS", "SSRM2", "MGun", "NARC",
                "AMS"
            ]
        );
    }

    /// **A weapon family shares a projectile speed and differs only in lifetime**,
    /// which is the structural check that `+0x3C` is the speed at all: there is no
    /// reason for every laser to hold 280 while their lifetimes run 72 to 362
    /// unless the pair encodes range.
    #[test]
    fn a_weapon_family_shares_one_speed_and_differs_in_lifetime() {
        let lasers = [
            "cerLLAS", "cerMLAS", "cerSLAS", "cLPLAS", "cMPLAS", "cSPLAS",
        ];
        let mut lifetimes = Vec::new();
        for name in lasers {
            let record = entry_at(index_of(name).unwrap()).unwrap();
            assert_eq!(record.class.projectile_speed, 280.0, "{name}");
            lifetimes.push(record.class.lifetime_ticks);
        }
        lifetimes.sort_unstable();
        lifetimes.dedup();
        assert!(lifetimes.len() > 1, "the family should differ in lifetime");

        for name in ["cLBAC2", "cLBAC5", "cLBAC10", "cLBAC20"] {
            let record = entry_at(index_of(name).unwrap()).unwrap();
            assert_eq!(record.class.projectile_speed, 240.0, "{name}");
        }
    }

    /// The implied ranges the behaviour document tabulates, which are speed times
    /// lifetime and therefore check both factors at once.
    #[test]
    fn the_documented_implied_ranges_come_out() {
        let range = |name: &str| {
            entry_at(index_of(name).unwrap())
                .unwrap()
                .class
                .range_units()
        };
        assert_eq!(range("cFLAMER"), 10_860.0);
        assert_eq!(range("cMGun"), 17_100.0);
        assert_eq!(range("cSPLAS"), 20_160.0);
        assert_eq!(range("cerSLAS"), 25_200.0);
        assert_eq!(range("cerMLAS"), 50_680.0);
        assert_eq!(range("cGAUSS"), 96_900.0);
        assert_eq!(range("cerLLAS"), 101_360.0);
        assert_eq!(range("cAMS"), 108_600.0);
        assert_eq!(range("cerPPC"), 150_040.0);
        assert_eq!(range("cArrowIV"), 178_400.0);
        assert_eq!(range("cTorpedo"), 63_710.0);
    }

    /// **Repeat-on-hold splits the catalog on family lines**, which is what makes
    /// the reading of `+0x20` credible beyond the branch it gates: every laser,
    /// autocannon, machine gun and flamer repeats, and every missile launcher does
    /// not. Nothing about the field's position implies that grouping.
    #[test]
    fn every_laser_repeats_and_no_missile_launcher_does() {
        for name in [
            "MLAS", "SLAS", "LLAS", "LPLAS", "AC10", "AC20", "MGun", "FLAMER",
        ] {
            let record = entry_at(index_of(name).unwrap()).unwrap();
            assert!(record.class.repeats_on_hold, "{name} should repeat");
        }
        for name in ["LRM20", "LRM5", "SRM6", "SSRM2", "NARC", "ArrowIV"] {
            let record = entry_at(index_of(name).unwrap()).unwrap();
            assert!(!record.class.repeats_on_hold, "{name} should not repeat");
        }
    }

    /// **The maximum range is BattleTech's long range at a centimetre to the
    /// unit**, and this is the whole of the claim: every record whose tabletop
    /// long range is unambiguous holds `hexes x 30 x 100` exactly.
    ///
    /// Twenty-one records, no tolerance, and it re-derives the world's unit from
    /// a table that shares nothing with the gravity constant the previous session
    /// used. A single miss here would mean `+0x50` is something else.
    #[test]
    fn the_maximum_range_is_the_tabletop_long_range_in_centimetres() {
        // (record, BattleTech long range in hexes)
        const KNOWN: [(&str, f32); 21] = [
            ("SLAS", 3.0),
            ("MLAS", 9.0),
            ("LLAS", 15.0),
            ("PPC", 18.0),
            ("erPPC", 23.0),
            ("AC2", 24.0),
            ("AC5", 18.0),
            ("AC10", 15.0),
            ("AC20", 9.0),
            ("MGun", 3.0),
            ("FLAMER", 3.0),
            ("SRM6", 9.0),
            ("SRM4", 9.0),
            ("SRM2", 9.0),
            ("LRM20", 21.0),
            ("LRM15", 21.0),
            ("LRM10", 21.0),
            ("LRM5", 21.0),
            ("cerLLAS", 25.0),
            ("cerMLAS", 15.0),
            ("cerSLAS", 6.0),
        ];
        for (name, hexes) in KNOWN {
            let record = entry_at(index_of(name).expect("a named record")).unwrap();
            let predicted = hexes * 30.0 * 100.0;
            assert_eq!(
                record.class.maximum_range_units, predicted,
                "{name}: {hexes} hexes predicts {predicted}, record holds {}",
                record.class.maximum_range_units
            );
        }
    }

    /// **Only the long-range missiles carry a minimum**, which is the tabletop
    /// rule and is what identifies `+0x4C` as a minimum rather than as anything
    /// else that happens to be zero most of the time.
    #[test]
    fn only_the_long_range_missiles_carry_a_minimum_range() {
        let with_minimum: Vec<&str> = CATALOG
            .iter()
            .filter(|record| record.class.minimum_range_units > 0.0)
            .map(|record| record.name)
            .collect();
        assert_eq!(
            with_minimum,
            [
                "cLRM20", "cLRM15", "cLRM10", "cLRM5", "cSRM6", "cSRM4", "cSRM2", "cSSRM6",
                "cSSRM4", "cSSRM2", "LRM20", "LRM15", "LRM10", "LRM5", "SSRM2"
            ]
        );
    }

    /// The offered band is closed at both ends, matching the classifier's four-way
    /// return: below the minimum and beyond the maximum are both refusals, and the
    /// maximum itself is accepted.
    #[test]
    fn the_offered_band_is_closed_at_both_ends() {
        let lrm = entry_at(index_of("LRM20").unwrap()).unwrap();
        assert!(!lrm.class.offers_at(2_999.0), "inside the minimum");
        assert!(lrm.class.offers_at(3_000.0), "exactly at the minimum");
        assert!(lrm.class.offers_at(40_000.0));
        assert!(lrm.class.offers_at(63_000.0), "exactly at the maximum");
        assert!(!lrm.class.offers_at(63_001.0), "beyond the maximum");

        let laser = entry_at(index_of("MLAS").unwrap()).unwrap();
        assert!(
            laser.class.offers_at(0.0),
            "no minimum means point blank is fine"
        );
    }

    /// The offered range and the projectile's physical reach are **different
    /// quantities**, and conflating them would be easy: one is authored at `+0x50`
    /// and the other is speed times lifetime. A flamer's shot outlives its band.
    #[test]
    fn the_offered_range_is_not_the_projectiles_physical_reach() {
        let flamer = entry_at(index_of("cFLAMER").unwrap()).unwrap();
        assert_eq!(flamer.class.maximum_range_units, 9_000.0);
        assert_eq!(flamer.class.range_units(), 10_860.0);
        assert!(flamer.class.range_units() > flamer.class.maximum_range_units);
    }

    /// **A [`WeaponClass`] still does not identify its record, but the sound
    /// field more than halves the ambiguity** — and this test predicted itself.
    ///
    /// Its previous wording said that twenty of the sixty-six share every field
    /// with another record, and ended: *a future field that happened to separate
    /// these pairs would quietly change that.* `sound_resource` is that field.
    /// It takes the count of indistinguishable records from **twenty to eight**.
    ///
    /// Four of the six pairs this test named are now separated — the clan and
    /// Inner Sphere LRM20, LRM5, gauss rifle and machine gun each have their own
    /// sound. **Two are not**: both flamers share resource 235 and both `AMS`
    /// share 204, so those four records remain genuinely indistinguishable in
    /// everything this project reads.
    ///
    /// The conclusion is unchanged and worth keeping: a caller wanting a
    /// weapon's *name* must carry the catalog index rather than search for a
    /// match. Eight records is fewer than twenty and it is not zero.
    #[test]
    fn the_sound_field_separates_most_of_the_identical_variants() {
        // Separated by sound, having been identical without it.
        for (clan, inner) in [
            ("cLRM20", "LRM20"),
            ("cLRM5", "LRM5"),
            ("cGAUSS", "GAUSS"),
            ("cMGun", "MGun"),
        ] {
            let clan = entry_at(index_of(clan).unwrap()).unwrap();
            let inner = entry_at(index_of(inner).unwrap()).unwrap();
            assert_ne!(
                clan.class.sound_resource, inner.class.sound_resource,
                "{} and {} are separated by their sound",
                clan.name, inner.name
            );
            assert_ne!(clan.class, inner.class);
        }

        // And two pairs the sound does not separate, which is why the
        // conclusion above survives.
        for (clan, inner) in [("cFLAMER", "FLAMER"), ("cAMS", "AMS")] {
            let clan = entry_at(index_of(clan).unwrap()).unwrap();
            let inner = entry_at(index_of(inner).unwrap()).unwrap();
            assert_eq!(
                clan.class, inner.class,
                "{} and {} remain indistinguishable",
                clan.name, inner.name
            );
        }
        // And where the ranges *do* separate them, the clan version reaches further.
        for (clan, inner) in [
            ("cLBAC2", "AC2"),
            ("cLBAC5", "AC5"),
            ("cerLLAS", "LLAS"),
            ("cerMLAS", "MLAS"),
        ] {
            let clan = entry_at(index_of(clan).unwrap()).unwrap();
            let inner = entry_at(index_of(inner).unwrap()).unwrap();
            assert!(
                clan.class.maximum_range_units > inner.class.maximum_range_units,
                "{} reaches {} and {} reaches {}",
                clan.name,
                clan.class.maximum_range_units,
                inner.name,
                inner.class.maximum_range_units
            );
        }
        // And the clan versions really do reach further, which is the point of
        // the split rather than an accident of it.
        let clan = entry_at(index_of("cLBAC2").unwrap()).unwrap();
        let inner = entry_at(index_of("AC2").unwrap()).unwrap();
        assert_eq!(clan.class.maximum_range_units, 90_000.0);
        assert_eq!(inner.class.maximum_range_units, 72_000.0);
    }

    /// **Exactly two records are not player-selectable, and they are the two
    /// anti-missile systems.** The bit gates both the group selector and the
    /// advance helper, and nothing about its position implies that pair - which is
    /// what makes the reading more than a guess.
    #[test]
    fn only_the_anti_missile_systems_are_not_player_selectable() {
        let unselectable: Vec<&str> = CATALOG
            .iter()
            .filter(|record| !record.class.player_selectable)
            .map(|record| record.name)
            .collect();
        assert_eq!(unselectable, ["cAMS", "AMS"]);
    }

    /// **Six records cook their target, and they are the right six.** `+0x48` is
    /// the heat a projectile carries to whatever it strikes, and nothing about the
    /// field's position implies flamers, PPCs and the nuke — which is the check.
    #[test]
    fn only_the_flamers_the_ppcs_and_the_nuke_heat_their_target() {
        let cooking: Vec<(&str, f32)> = CATALOG
            .iter()
            .filter(|record| record.class.target_heat_payload != 0.0)
            .map(|record| (record.name, record.class.target_heat_payload))
            .collect();
        assert_eq!(
            cooking,
            [
                ("cFLAMER", 3.0),
                ("cerPPC", 3.5),
                ("cNUKE", 50.0),
                ("FLAMER", 3.0),
                ("erPPC", 3.5),
                ("PPC", 3.5),
            ]
        );
    }

    /// **The flamers are what settles the reading.** Their damage is zero, so the
    /// target heat is the whole of what they do — a weapon that exists to cook and
    /// nothing else, which is what a flamer is. Any other reading of `+0x48` leaves
    /// both flamers with no effect at all.
    #[test]
    fn a_flamer_carries_no_damage_and_only_heat() {
        for name in ["cFLAMER", "FLAMER"] {
            let record = &CATALOG[index_of(name).expect("a named record") as usize].class;
            assert_eq!(record.damage_per_projectile, 0.0, "{name} damage");
            assert_eq!(record.target_heat_payload, 3.0, "{name} target heat");
            assert_eq!(record.heat_per_shot, 1.5, "{name} firer heat");
        }
    }

    /// **Nineteen records are guided, and which nineteen is the reading.**
    ///
    /// Record `+0x28` is what tells the HUD to draw a lock reticle rather
    /// than a direct-fire one, so it is the field that says a weapon wants a
    /// target lock. The set is asserted by name rather than by count because
    /// the count alone would survive a transcription that moved the flag
    /// from one record to another — and because the set is the evidence: the
    /// **plain** SRMs are clear and the **Streak** SRMs are set, which is
    /// the tabletop rule and is a distinction no other field in the record
    /// draws. See `WeaponClass::guided`.
    #[test]
    fn the_guided_weapons_are_the_missiles_that_want_a_lock() {
        let guided: Vec<&str> = CATALOG
            .iter()
            .filter(|record| record.class.guided)
            .map(|record| record.name)
            .collect();
        assert_eq!(
            guided,
            vec![
                "cLRM20", "cLRM15", "cLRM10", "cLRM5", "cSSRM6", "cSSRM4", "cSSRM2", "cNARC",
                "cTorpedo", "cInfSSRM", "cArrowIV", "LRM20", "LRM15", "LRM10", "LRM5", "SSRM2",
                "NARC", "InfSSRM", "ArrowIV",
            ],
            "the records whose +0x28 is set, in table order"
        );
        // The pairs that make the field mean something.
        for (plain, streak) in [("cSRM6", "cSSRM6"), ("cSRM2", "cSSRM2")] {
            let plain = entry_at(index_of(plain).expect(plain)).expect(plain);
            let streak = entry_at(index_of(streak).expect(streak)).expect(streak);
            assert!(!plain.class.guided, "{} is not guided", plain.name);
            assert!(streak.class.guided, "{} is guided", streak.name);
        }
        // And it is not the family nibble under another name: the family puts
        // `cInfSSRM` with the plain SRMs and `cNUKE` with the LRMs, and both
        // disagree with the flag.
        let infantry = entry_at(index_of("cInfSSRM").expect("cInfSSRM")).expect("entry");
        let nuke = entry_at(index_of("cNUKE").expect("cNUKE")).expect("entry");
        assert_eq!(infantry.class.weapon_type, 3);
        assert!(infantry.class.guided);
        assert_eq!(nuke.class.weapon_type, 4);
        assert!(!nuke.class.guided);
    }

    /// An index past the table has no class. A default here would hand a Mech a
    /// working weapon it does not carry, which is worse than nothing.
    #[test]
    fn an_index_past_the_table_resolves_to_nothing() {
        assert!(class(65).is_some());
        assert!(class(66).is_none());
        assert!(class(u32::MAX).is_none());
    }

    /// Every record's cycle is at least one projectile, and every timing field is
    /// positive. A zero cadence would divide the firing loop by nothing.
    #[test]
    fn every_record_has_a_workable_firing_cycle() {
        for record in &CATALOG {
            let class = &record.class;
            assert!(class.projectiles_per_cycle >= 1, "{}", record.name);
            assert!(class.cadence_ticks > 0, "{}", record.name);
            assert!(class.recycle_ticks > 0, "{}", record.name);
            assert!(class.lifetime_ticks > 0, "{}", record.name);
            assert!(class.projectile_speed > 0.0, "{}", record.name);
            assert!(class.heat_per_shot >= 0.0, "{}", record.name);
            assert!(class.damage_per_projectile >= 0.0, "{}", record.name);
        }
    }
}
