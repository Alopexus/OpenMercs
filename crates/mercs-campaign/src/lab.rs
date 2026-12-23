//! The MechLab, the store, the bay and the repair screen: every path that
//! moves money or moves a record between owned and offered.
//!
//! [The lab transactions specification](../../../docs/behavior/campaign-lab-transactions.md),
//! whose deferred-implementation section this module is the shape of: a
//! pure valuation with the catalogs injected as constants, a pure
//! customisation cost in the recovered operation order, a pure deficiency
//! with the clamp in its caller, one shared affordability predicate, and
//! transactions that describe their writes in a receipt while applying
//! them in the same function the preview reads from, so preview and commit
//! cannot disagree.
//!
//! **Two deliberate divergences**, each recorded at its site: the store's
//! 150 ms busy-wait with its wrap-unsafe comparison is not reproduced, and
//! the repair screen's zero-cost stall (the prompt recurring for ever on a
//! selection that nets to nothing) is not reproduced, by the owner's
//! decision of 2026-09-11.
//!
//! **The record's critical table is derived from the `MEK`** the way the
//! builder at `0x10047700` derives it, so the counting rules run over what
//! the original counted: weapon and equipment codes unchanged, ammunition
//! slots rewritten to bin codes.

use mercs_formats::mek::MekConfig;

use crate::career::{
    Career, DROPSHIP_CAPACITY_SLOTS, HANGAR_CAPACITY, Identity, Item, ItemClass, Mech, Mode,
    Offered,
};
use crate::catalog::{self, CodeClass};

mod edit;
mod repair;
pub use edit::{
    ArmourSide, DistributedRefit, EditRefusal, WorkingCopy, armour_ceiling, damaged_part_value,
    finish_partial_refits, restore_fixed_components,
};
pub use repair::{RepairNeed, RepairPlan, part_of, repair_commit, repair_levels, repair_plan};

pub const ARMOUR_POINT_VALUE: i32 = 625;
pub const INTERNAL_POINT_VALUE: i32 = 200;
pub const CRITICAL_CHANGE_COST: i32 = 50_000;
pub const ENGINE_NUMERATOR_NORMAL: i32 = 5_000;
pub const ENGINE_NUMERATOR_ALTERNATE: i32 = 20_000;
pub const ENGINE_DIVISOR: i32 = 75;
pub const ENGINE_ALTERNATE_THRESHOLD: i32 = 10_000;
pub const VALUATION_FALLBACK_BASE: i32 = 2_000_000;
/// `0.6f`, bit pattern `3F19999A`.
pub const SALE_FACTOR: f32 = f32::from_bits(0x3F19_999A);
/// `0.15f`, bit pattern `3E19999A`.
pub const DAMAGED_FACTOR: f32 = f32::from_bits(0x3E19_999A);
/// The `MEK` code at or above which a critical slot holds ammunition.
pub const AMMUNITION_CODE_FLOOR: u16 = 10_000;
/// The base of a bin code: `weapon_code * 100 + 10001`.
pub const BIN_CODE_BASE: i32 = 10_001;

/// The one affordability predicate every reachable gate shares: refuse
/// only when the balance is strictly below the cost, so an exactly
/// affordable action succeeds everywhere.
#[must_use]
pub fn affordable(balance: i32, cost: i32) -> bool {
    balance >= cost
}

/// The cockpit's mass, three tons on every chassis with no test.
pub const COCKPIT_MASS: i32 = 300;
/// The critical-slot family the engine occupies. Six criticals in the
/// centre torso for a standard engine; the alternate spreads into the side
/// torsos, which is how [`has_alternate_engine`] tells them apart.
pub const ENGINE_FAMILY: i32 = 7_850;
/// The critical-slot family a heat sink occupies: `code / 50 == 160`.
pub const HEAT_SINK_FAMILY: i32 = 8_000;
/// The family a supercharger occupies. Its mass is the only term in the
/// consumed sum the recompute chain does not write itself.
pub const SUPERCHARGER_FAMILY: i32 = 7_000;
/// The family ammunition protection occupies, charged on the Inner Sphere
/// technology base alone.
pub const PROTECTION_FAMILY: i32 = 9_550;
/// Half a ton, the mass of one ammunition-protection slot.
pub const PROTECTION_MASS: i32 = 50;
/// The family whose presence makes the internal structure a twentieth of
/// the chassis rather than a tenth: the record builder sets `+0x0240` for
/// a slot of family 9000 or 9001.
pub const ALTERNATE_STRUCTURE_FAMILY: i32 = 9_000;
/// The family whose presence selects the heavier armour, `+0x024C`: a slot
/// of family 9500 or 9501.
pub const ALTERNATE_ARMOUR_FAMILY: i32 = 9_500;
/// Armour points per ton with the standard armour the shipped `MEK`
/// corpus carries. See [`ArmourKind`].
pub const ARMOUR_POINTS_PER_TON: f64 = 16.0;

/// Round **up** to a whole ton, `0x100462C2`.
fn ceil_ton(hundredths: i32) -> i32 {
    if hundredths % 100 == 0 {
        hundredths
    } else {
        hundredths + 100 - hundredths % 100
    }
}

/// Round **down** to a whole ton, `0x100462F7`.
fn floor_ton(hundredths: i32) -> i32 {
    hundredths - hundredths % 100
}

/// Round to the **nearest** whole ton, halves up: `0x1004630C`, which is
/// [`floor_ton`] of the figure plus fifty.
fn nearest_ton(hundredths: i32) -> i32 {
    floor_ton(hundredths.wrapping_add(50))
}

/// The engine's own quantisation, `0x10046C10`, which is not one of the
/// three helpers: the mass is snapped by its own low two digits, so an
/// engine always weighs a whole or a half ton.
fn snap_engine_mass(mass: i32) -> i32 {
    let low = ((mass / 10) % 10) * 10 + mass % 10;
    if low < 25 {
        mass - low
    } else if low < 75 {
        mass + (50 - low)
    } else {
        mass + (100 - low)
    }
}

/// Whether a configuration's heat sinks are double, the primary record's
/// `+0x0228`.
///
/// The record builder settles it from the `MEK`'s own trailer: `+0x0228`
/// takes the second trailer word plus one, and anything that is not then
/// `1` or `2` is forced to `2`. So the word is `0` for single sinks and
/// `1` for double.
///
/// **Checked against the corpus rather than assumed.** A Commando carries
/// the word `0`, no sink slots and a cooling of ten — the free allowance,
/// single. A Dire Wolf carries `1`, fourteen sink slots and a cooling of
/// thirty-four: fourteen slots over the Clan's two a sink is seven sinks,
/// plus the free ten, at two cooling each. An Awesome carries `1`,
/// twenty-four slots and thirty-six: twenty-four over the Inner Sphere's
/// three is eight, plus ten, at two each. All three reconcile exactly, and
/// nothing in this project produced the cooling figure they are checked
/// against.
#[must_use]
pub fn has_double_heat_sinks(config: &MekConfig) -> bool {
    config.trailer_unknown.get(1).copied().unwrap_or(0) != 0
}

/// Whether any of the eight sections holds a critical of `family`.
fn carries_family(config: &MekConfig, family: i32) -> bool {
    config
        .pieces
        .iter()
        .take(8)
        .flat_map(|p| p.active_critical_slots())
        .any(|code| i32::from(*code) / 50 == family / 50)
}

/// Whether the armour is ferro-fibrous: a critical of
/// [`ALTERNATE_ARMOUR_FAMILY`], the test [`tonnage`] makes.
#[must_use]
pub fn has_ferro_fibrous(config: &MekConfig) -> bool {
    carries_family(config, ALTERNATE_ARMOUR_FAMILY)
}

/// Whether the internal structure is endo steel: a critical of
/// [`ALTERNATE_STRUCTURE_FAMILY`], the test [`tonnage`] makes.
#[must_use]
pub fn has_endo_steel(config: &MekConfig) -> bool {
    carries_family(config, ALTERNATE_STRUCTURE_FAMILY)
}

/// **A slot a design's lab reserves** (tester feedback item 62): a critical
/// of ferro-fibrous armour or endo steel, the families [`tonnage`] tests.
/// In a design's working copy these make way for what the player fits
/// ([`WorkingCopy::set_ferro_fibrous`]); in a career's lab they are the
/// kit's, where the player assigned them.
#[must_use]
pub fn switch_reserved(code: u16) -> bool {
    let family = i32::from(code) / 50;
    family == ALTERNATE_ARMOUR_FAMILY / 50 || family == ALTERNATE_STRUCTURE_FAMILY / 50
}

/// **A fixed component**: shoulder to life support, 7300 to 7999, the
/// criticals the lab never removes (`0x1001AA50`).
#[must_use]
pub fn fixed_component(code: u16) -> bool {
    (7300..8000).contains(&code)
}

/// **The slots held for fixed components that were destroyed** (tester
/// feedback item 55): empty in the Mech's configuration, the component in
/// its repair reference. A destroyed cockpit is a cockpit to repair, not a
/// free slot, so nothing is fitted there and the lab does not count it
/// free. The original's placement (`0x10015485`) skips only actuator
/// positions its baseline still holds; this holds the destroyed ones too,
/// in both rulesets.
#[must_use]
pub fn held_for_repair(mech: &Mech) -> [[Option<u16>; 12]; 8] {
    let mut held = [[None; 12]; 8];
    let Some(reference) = &mech.repair_config else {
        return held;
    };
    for ((row, live), wanted) in held
        .iter_mut()
        .zip(&mech.config.pieces)
        .zip(&reference.pieces)
    {
        let active = live.active_critical_slots().len();
        for ((cell, &live), &wanted) in row
            .iter_mut()
            .zip(&live.critical_slots)
            .zip(&wanted.critical_slots)
            .take(active)
        {
            if live == 0 && fixed_component(wanted) {
                *cell = Some(wanted);
            }
        }
    }
    held
}

/// How many critical slots one heat sink occupies, `0x10046AFB`: one when
/// the sinks are single, two when they are double on the Clan technology
/// base, three when they are double on the Inner Sphere base.
fn heat_sink_slots_each(config: &MekConfig, technology_base: i32) -> i32 {
    if !has_double_heat_sinks(config) {
        1
    } else if technology_base == 0 {
        2
    } else {
        3
    }
}

/// Which points-per-ton constant the armour mass divides by, `0x1004B147`.
///
/// The record builder sets the primary record's `+0x024C` when the
/// configuration carries a critical slot of family 9500 or 9501, and the
/// technology base at `+0x09CF` then chooses between the two heavier
/// figures. Both are read from the image rather than assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmourKind {
    /// `16.0` points per ton, `0x10093B50`.
    Standard,
    /// `19.2` points per ton on the Clan base, `0x10093B60`.
    AlternateClan,
    /// `17.92` points per ton on the Inner Sphere base, `0x10093B70`.
    AlternateInnerSphere,
}

impl ArmourKind {
    #[must_use]
    fn points_per_ton(self) -> f64 {
        match self {
            ArmourKind::Standard => ARMOUR_POINTS_PER_TON,
            ArmourKind::AlternateClan => 19.2,
            ArmourKind::AlternateInnerSphere => 17.92,
        }
    }
}

/// The eleven terms of the consumed tonnage, each in hundredths, kept
/// apart so a screen can show where a chassis's mass went and so a corpus
/// census can name the term that disagrees rather than a total that does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tonnage {
    pub engine: i32,
    pub gyro: i32,
    pub cockpit: i32,
    pub heat_sinks: i32,
    pub jump_jets: i32,
    pub structure: i32,
    pub armour: i32,
    pub weapons: i32,
    pub ammunition: i32,
    pub supercharger: i32,
    pub protection: i32,
}

impl Tonnage {
    /// The chain's `+0x0204`, summed in the original's own order.
    #[must_use]
    pub fn consumed(&self) -> i32 {
        self.engine
            .wrapping_add(self.gyro)
            .wrapping_add(self.cockpit)
            .wrapping_add(self.heat_sinks)
            .wrapping_add(self.jump_jets)
            .wrapping_add(self.structure)
            .wrapping_add(self.armour)
            .wrapping_add(self.weapons)
            .wrapping_add(self.ammunition)
            .wrapping_add(self.supercharger)
            .wrapping_add(self.protection)
    }

    /// Every term with the name the specification gives it, heaviest
    /// first, for a census or a screen that lists them.
    #[must_use]
    pub fn terms(&self) -> [(&'static str, i32); 11] {
        [
            ("engine", self.engine),
            ("gyro", self.gyro),
            ("cockpit", self.cockpit),
            ("heat sinks", self.heat_sinks),
            ("jump jets", self.jump_jets),
            ("structure", self.structure),
            ("armour", self.armour),
            ("weapons", self.weapons),
            ("ammunition", self.ammunition),
            ("supercharger", self.supercharger),
            ("protection", self.protection),
        ]
    }
}

/// The derived-value recompute chain's eleven masses, in hundredths.
///
/// [The specification](../../../docs/behavior/campaign-lab-transactions.md),
/// *The derived-value recompute chain*, recovered 2026-09-13. The chain
/// writes these across eight routines and sums them in `0x10046928`; this
/// is pure, so it sums directly.
///
/// `technology_base` is the chassis catalog's `+0x20`, which the record
/// builder copies; it decides the ammunition protection's charge and the
/// armour's points per ton.
///
/// # Reconciled against the corpus
///
/// `every_shipped_mech_fits_inside_its_own_chassis` runs this over every
/// shipped configuration the record builder would accept — 212 of them,
/// after its own chassis-key gate and the battle-armour rows a one-ton
/// chassis rules out. **74 land on exactly 100% of their chassis and 207
/// of 212 fit**, which is the shape an authored design has: it spends its
/// tonnage almost exactly.
///
/// That is an independent claim. Nothing in this crate produced the
/// invariant, and the first version of this function — which passed all
/// six of its unit tests — put 143 of 291 over. Two faults did it, and
/// both were found by the census rather than by a test:
///
/// - the alternate engine was tested by a critical **code** no shipped
///   configuration carries, so it never fired. See
///   [`has_alternate_engine`].
/// - every heat sink was charged a ton, because the slots-per-sink divisor
///   was fixed at one. See [`has_double_heat_sinks`].
///
/// Five configurations remain over, by two to eleven per cent: three
/// training variants, `senfastd`, and one whose `MEK` tonnage disagrees
/// with its chassis row. They are named in the census output.
#[must_use]
pub fn tonnage(config: &MekConfig, technology_base: i32) -> Tonnage {
    let table = record_criticals(config);
    let slots = || table.iter().flatten().copied().filter(|code| *code >= 0);

    // Engine: the catalog row for the selector, halved in the alternate
    // mode, then snapped to a whole or half ton.
    let rating = engine_rating(config);
    let alternate = has_alternate_engine(config);
    let engine = catalog::engine_index(rating)
        .and_then(|index| catalog::ENGINES.get(index))
        .map_or(0, |row| row.mass);
    let engine = snap_engine_mass(if alternate { engine / 2 } else { engine });

    // Gyro: the rating as tons, rounded up.
    let gyro = ceil_ton(rating);

    // Heat sinks: the family's slots, divided by the slots one sink takes,
    // at a ton each. **The free ten are not among these slots** — the
    // builder's own `(cooling - 10)` agrees with this count once the
    // divisor is right, which is what checked the divisor.
    let sink_slots = slots()
        .filter(|code| code / 50 == HEAT_SINK_FAMILY / 50)
        .count();
    let heat_sinks = i32::try_from(sink_slots).unwrap_or(0)
        / heat_sink_slots_each(config, technology_base)
        * 100;

    // Jump jets: a mass band on the chassis tonnage, times the jets
    // installed, which the chain first trims down to the walking movement.
    let jet_mass = if config.tonnage * 100 < 5_501 {
        50
    } else if config.tonnage * 100 < 8_501 {
        100
    } else {
        200
    };
    let walk = if config.tonnage == 0 {
        rating * 100
    } else {
        rating * 100 / (config.tonnage * 100)
    };
    let jump_jets = config.jump.clamp(0, walk).wrapping_mul(jet_mass);

    // Internal structure: a tenth of the chassis tonnage, or a twentieth
    // when the record builder set `+0x0240` — which it does for a critical
    // slot of family 9000 or 9001.
    let alternate_structure = slots().any(|code| code / 50 == ALTERNATE_STRUCTURE_FAMILY / 50);
    let structure = config.tonnage * 100 / if alternate_structure { 20 } else { 10 };

    // Armour: the points, over the points-per-ton, as hundredths, then
    // rounded to the nearest half ton. The builder sets `+0x024C` for a
    // critical slot of family 9500 or 9501, which is what selects the two
    // heavier points-per-ton figures.
    let kind = if slots().any(|code| code / 50 == ALTERNATE_ARMOUR_FAMILY / 50) {
        if technology_base == 0 {
            ArmourKind::AlternateClan
        } else {
            ArmourKind::AlternateInnerSphere
        }
    } else {
        ArmourKind::Standard
    };
    let points: i32 = config
        .pieces
        .iter()
        .take(8)
        .map(|piece| piece.armor.max(0).wrapping_add(piece.rear_armor.max(0)))
        .fold(0, i32::wrapping_add);
    let armour = (f64::from(points) / kind.points_per_ton() * 100.0) as i32;
    let armour = nearest_ton(armour.wrapping_mul(2)) / 2;

    // Weapons: the shell weapon row named by the code's hundreds.
    let weapons = config
        .weapons
        .iter()
        .map(|weapon| {
            usize::try_from(weapon.equipment_code / 100)
                .ok()
                .and_then(|index| catalog::SHELL_WEAPONS.get(index))
                .map_or(0, |row| row.mass)
        })
        .fold(0, i32::wrapping_add);

    // Ammunition: one ton for every occupied bin, whatever it holds.
    let ammunition = i32::try_from(config.ammunition.len()).unwrap_or(0) * 100;

    // Supercharger: present or absent, and its mass is the chassis
    // tonnage over twenty-five on the Clan base and twenty on the Inner
    // Sphere's, kept as whole tons.
    let supercharger = if slots().any(|code| code / 50 == SUPERCHARGER_FAMILY / 50) {
        let divisor = if technology_base == 0 { 25 } else { 20 };
        (config.tonnage * 100 / divisor + 50) / 100 * 100
    } else {
        0
    };

    // Ammunition protection: half a ton a slot, and free on the Clan base.
    let protection = if technology_base == 0 {
        0
    } else {
        let count = slots()
            .filter(|code| code / 10 == PROTECTION_FAMILY / 10)
            .count();
        i32::try_from(count).unwrap_or(0) * PROTECTION_MASS
    };

    Tonnage {
        engine,
        gyro,
        cockpit: COCKPIT_MASS,
        heat_sinks,
        jump_jets,
        structure,
        armour,
        weapons,
        ammunition,
        supercharger,
        protection,
    }
}

/// **The consumed tonnage in hundredths**, the chain's `+0x0204` and the
/// operand of [`accept`]'s first veto. See [`tonnage`] for the terms.
#[must_use]
pub fn consumed_tonnage(config: &MekConfig, technology_base: i32) -> i32 {
    tonnage(config, technology_base).consumed()
}

/// The tonnage a configuration has left, the chain's `+0x0208`.
///
/// **Not `+0x021C`**, which the engine routine writes as the chassis
/// tonnage less the engine alone, before nine other masses exist. That
/// field read as *remaining* over-reports free tonnage on every Mech.
#[must_use]
pub fn remaining_tonnage(config: &MekConfig, technology_base: i32) -> i32 {
    config
        .tonnage
        .wrapping_mul(100)
        .wrapping_sub(consumed_tonnage(config, technology_base))
}

/// The engine rating the record builder derives: `tonnage * movement`
/// clamped to 10 through 400.
#[must_use]
pub fn engine_rating(config: &MekConfig) -> i32 {
    (config.tonnage.wrapping_mul(config.movement)).clamp(10, 400)
}

/// Whether the configuration installs the alternate engine, which the
/// builder marks by adding 10,000 to the engine selector and which halves
/// the engine's mass.
///
/// **The test is an engine critical in a side torso, not a code.** The
/// record builder asks `0x10048452(record, 7850, 1, 0)` — the engine
/// family, in location `1`, the left torso. A standard engine occupies six
/// criticals and all six are in the centre torso; the alternate spreads
/// into the sides, two a side on the Clan technology base and three on the
/// Inner Sphere's.
///
/// This read as `contains(&7851)` until 2026-09-13, family 7850 instance
/// 1, and **no shipped configuration carries that code**, so the predicate
/// was false for every Mech in the game and the customisation cost's
/// alternate numerator never fired. Measured: a Commando has six engine
/// criticals, all centre; a Dire Wolf has ten, two in each side torso; an
/// Awesome has twelve, three a side.
#[must_use]
pub fn has_alternate_engine(config: &MekConfig) -> bool {
    const LEFT_TORSO: usize = 1;
    config.pieces.get(LEFT_TORSO).is_some_and(|piece| {
        piece
            .active_critical_slots()
            .iter()
            .any(|code| i32::from(*code) / 50 == ENGINE_FAMILY / 50)
    })
}

/// The encoded engine selector, `(rating - 10) / 5`, plus 10,000 in the
/// alternate mode.
#[must_use]
pub fn engine_selector(config: &MekConfig) -> i32 {
    (engine_rating(config) - 10) / 5
        + if has_alternate_engine(config) {
            10_000
        } else {
            0
        }
}

/// The record's `+0x368` table from the `MEK`, as `0x10047700` fills it:
/// each location's active slots copied, the rest `-1`, and an ammunition
/// slot (a code of 10,000 or more) rewritten to the bin code of the
/// ammunition record whose code matches, bins numbered
/// `weapon_code * 100 + 10001` and advanced past any bin already holding
/// that number. A slot naming ammunition with no matching record keeps its
/// code, which is what the original does when the bin search finds nothing.
#[must_use]
pub fn record_criticals(config: &MekConfig) -> [[i32; 12]; 8] {
    let mut bins: Vec<(u32, i32)> = Vec::new();
    for record in &config.ammunition {
        let mut code = i32::try_from(record.weapon_code)
            .unwrap_or(0)
            .wrapping_mul(100)
            .wrapping_add(BIN_CODE_BASE);
        while bins.iter().any(|(_, existing)| *existing == code) {
            code += 1;
        }
        if code % 100 < 0x15 {
            bins.push((record.ammunition_code, code));
        }
    }
    let mut table = [[-1i32; 12]; 8];
    for (location, piece) in config.pieces.iter().take(8).enumerate() {
        for (slot, code) in piece.active_critical_slots().iter().enumerate().take(12) {
            let mut value = i32::from(*code);
            if *code >= AMMUNITION_CODE_FLOOR
                && let Some((_, bin)) = bins.iter().find(|(ammo, _)| *ammo == u32::from(*code))
            {
                value = *bin;
            }
            table[location][slot] = value;
        }
    }
    table
}

/// The era modifier at `0x10026A1B`: `ftol(base + base * factor)`, the
/// factor from a two-level table over the career year and the unit's year,
/// each offset by 3025 and range-checked, the 3039 row admitting a unit
/// year up to 30 past 3025 where every other row admits 33. The `3058/3025`
/// cell is empty in the compiled table and stays zero.
#[must_use]
pub fn era_modifier(career_year: i32, unit_year: i32, base: i32) -> i32 {
    let factor = era_factor(career_year, unit_year);
    let value = f64::from(base) + f64::from(base) * factor;
    // ftol truncates toward zero.
    value.trunc() as i32
}

fn era_factor(career_year: i32, unit_year: i32) -> f64 {
    let plus_half = f64::from_bits(0x3FE0_0000_0000_0000);
    let plus_three_quarters = f64::from_bits(0x3FE8_0000_0000_0000);
    let minus_tenth = f64::from_bits(0xBFB9_9999_9999_999A);
    let minus_quarter = f64::from_bits(0xBFD0_0000_0000_0000);
    let minus_half = f64::from_bits(0xBFE0_0000_0000_0000);
    let unit_offset = unit_year - 3025;
    let limit = if career_year == 3039 { 30 } else { 33 };
    if !(0..=limit).contains(&unit_offset) {
        return 0.0;
    }
    match (career_year, unit_year) {
        (3025, 3039) => plus_half,
        (3025, 3050) => plus_three_quarters,
        (3039, 3025) => minus_tenth,
        (3039, 3050) => plus_half,
        (3039, 3055) => plus_three_quarters,
        (3050, 3025) => minus_quarter,
        (3050, 3039) => minus_tenth,
        (3050, 3055) => plus_half,
        (3050, 3058) => plus_three_quarters,
        (3055, 3025) => minus_half,
        (3055, 3039) => minus_quarter,
        (3055, 3050) => minus_tenth,
        (3055, 3058) => plus_half,
        // The 3058/3025 cell's body is empty; the initialiser's 0.0 stands.
        (3058, 3039) => minus_half,
        (3058, 3050) => minus_quarter,
        (3058, 3055) => minus_tenth,
        _ => 0.0,
    }
}

/// The primary configuration valuation at `0x10026DB4`: the chassis
/// table's base for the record's key (2,000,000 when no row matches)
/// through the era modifier; armour at 625 a point where the stored value
/// is at or above zero, internal structure at 200 a point where it is
/// strictly above; installed equipment per critical slot at the table's
/// rate; and weapons and ammunition once per distinct code, the counting
/// asymmetry the specification names as the largest source of divergence.
#[must_use]
pub fn valuation(mech: &Mech, career_year: i32) -> i32 {
    let base = catalog::chassis_by_key(&mech.chassis_key)
        .map_or(VALUATION_FALLBACK_BASE, |row| row.base_value);
    let mut value = era_modifier(career_year, mech.era_year, base);
    for piece in mech.config.pieces.iter().take(8) {
        if piece.armor >= 0 {
            value = value.wrapping_add(piece.armor.wrapping_mul(ARMOUR_POINT_VALUE));
        }
        if piece.rear_armor >= 0 {
            value = value.wrapping_add(piece.rear_armor.wrapping_mul(ARMOUR_POINT_VALUE));
        }
        if piece.internal > 0 {
            value = value.wrapping_add(piece.internal.wrapping_mul(INTERNAL_POINT_VALUE));
        }
    }
    let table = record_criticals(&mech.config);
    // A damaged part counts for what the store pays for one (ADR 0336).
    let worth = |section: usize, slot: usize, intact: i32| {
        let raw = mech
            .config
            .pieces
            .get(section)
            .map(|p| p.critical_slots[slot]);
        if raw.is_some_and(|raw| mech.damaged_parts.contains(&raw)) {
            damaged_price(intact)
        } else {
            intact
        }
    };
    for (section, location) in table.iter().enumerate() {
        for (slot, &code) in location.iter().enumerate() {
            if catalog::classify(code) == CodeClass::Equipment
                && let Some(index) = catalog::resolve(code)
            {
                let intact = catalog::CRITICAL_EQUIPMENT[index].value_per_critical;
                value = value.wrapping_add(worth(section, slot, intact));
            }
        }
    }
    let mut counted: Vec<i32> = Vec::new();
    for (section, location) in table.iter().enumerate() {
        for (slot, &code) in location.iter().enumerate() {
            if code < 0 || counted.contains(&code) {
                continue;
            }
            let class = catalog::classify(code);
            if class == CodeClass::Empty || class == CodeClass::Equipment {
                continue;
            }
            counted.push(code);
            let Some(index) = catalog::resolve(code) else {
                continue;
            };
            let Some(row) = catalog::SHELL_WEAPONS.get(index) else {
                continue;
            };
            value = value.wrapping_add(match class {
                CodeClass::Weapon => worth(section, slot, row.purchase_value),
                _ => row.ammunition_value,
            });
        }
    }
    value
}

/// The customisation cost at `0x10011862`, in the recovered order: the
/// absolute value of each location's **summed** front and rear armour
/// delta, so a trade within a location is free; a changed critical
/// counted unless the change is exactly working `0` over baseline `-1`;
/// and the engine term only when the selector changed, with the multiply
/// before the two truncating divides.
#[must_use]
pub fn customisation_cost(working: &MekConfig, baseline: &MekConfig) -> i32 {
    let working_table = record_criticals(working);
    let baseline_table = record_criticals(baseline);
    let mut critical_changes: i32 = 0;
    let mut armour_delta: i32 = 0;
    for location in 0..8 {
        let (w, b) = (working.pieces.get(location), baseline.pieces.get(location));
        let (wf, wr) = w.map_or((0, 0), |p| (p.armor, p.rear_armor));
        let (bf, br) = b.map_or((0, 0), |p| (p.armor, p.rear_armor));
        armour_delta = armour_delta.wrapping_add(
            (wf.wrapping_sub(bf))
                .wrapping_add(wr.wrapping_sub(br))
                .wrapping_abs(),
        );
        for slot in 0..12 {
            let na = working_table[location][slot];
            let nb = baseline_table[location][slot];
            if na != nb && !(na == 0 && nb == -1) {
                critical_changes += 1;
            }
        }
    }
    let mut engine_term = 0;
    if engine_selector(working) != engine_selector(baseline) {
        let k = if engine_selector(working) >= ENGINE_ALTERNATE_THRESHOLD {
            ENGINE_NUMERATOR_ALTERNATE
        } else {
            ENGINE_NUMERATOR_NORMAL
        };
        let t = engine_rating(working).wrapping_mul(k);
        let u = (working.tonnage.wrapping_mul(100)) / 100;
        engine_term = u.wrapping_mul(t) / ENGINE_DIVISOR;
    }
    engine_term
        .wrapping_add(critical_changes.wrapping_mul(CRITICAL_CHANGE_COST))
        .wrapping_add(armour_delta.wrapping_mul(ARMOUR_POINT_VALUE))
}

/// What the accept-and-exit gate at `0x10011CE9` decided, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accept {
    /// The pending-change flag was not set: leave, charge nothing.
    NothingPending,
    /// The chassis tonnage is below the consumed tonnage: stay, with the
    /// edit intact and nothing charged.
    OverTonnage,
    /// Career mode and the balance is short: the player is offered an undo.
    Unaffordable { cost: i32 },
    /// Committed and charged (free and silent in novice mode).
    Committed { cost: i32 },
}

/// The gate's order after the player confirms: tonnage, then affordability
/// in career mode, then the commit. `consumed_tonnage_hundredths` is the
/// recompute chain's figure, supplied by [`consumed_tonnage`].
#[must_use]
pub fn accept(
    working: &MekConfig,
    baseline: &MekConfig,
    pending_change: bool,
    consumed_tonnage_hundredths: i32,
    balance: i32,
    mode: Mode,
) -> Accept {
    if !pending_change {
        return Accept::NothingPending;
    }
    if working.tonnage.wrapping_mul(100) < consumed_tonnage_hundredths {
        return Accept::OverTonnage;
    }
    match mode {
        Mode::Mercenary => Accept::Committed { cost: 0 },
        Mode::MercenaryCommander => {
            let cost = customisation_cost(working, baseline);
            if affordable(balance, cost) {
                Accept::Committed { cost }
            } else {
                Accept::Unaffordable { cost }
            }
        }
    }
}

/// Accept and settle a working copy. A refusal writes nothing. The project has
/// no B mirror: commit writes the configuration, clears pending, sets the
/// `+0x994` gate, and debits the decision's cost. In particular, linear mode
/// must never debit the preview.
pub fn commit(mech: &mut Mech, working: &Mech, balance: &mut i32, mode: Mode) -> Accept {
    let decision = accept(
        &working.config,
        &mech.config,
        working.pending_change,
        consumed_tonnage(&working.config, mech.technology_base),
        *balance,
        mode,
    );
    if let Accept::Committed { cost } = decision {
        let mut levels = mech
            .repair_levels
            .unwrap_or_else(|| repair_levels(&mech.config));
        for (i, (before, after)) in mech
            .config
            .pieces
            .iter()
            .zip(&working.config.pieces)
            .take(8)
            .enumerate()
        {
            if before.armor != after.armor {
                levels[i][0] = after.armor;
            }
            if before.rear_armor != after.rear_armor {
                levels[i][1] = after.rear_armor;
            }
        }
        mech.repair_levels = Some(levels);
        if let Some(reference) = &mut mech.repair_config {
            crate::combat::refit_reference(&mech.config, &working.config, reference);
        }
        mech.config = working.config.clone();
        // The fire modes set in the lab go with the configuration (item 23).
        mech.group_fire = working.group_fire;
        // And its weapons' groups, several or none (item 29).
        mech.weapon_sets.clone_from(&working.weapon_sets);
        // And which of its parts are damaged (ADR 0336).
        mech.damaged_parts.clone_from(&working.damaged_parts);
        mech.pending_change = false;
        mech.lab_committed = true;
        *balance = balance.wrapping_sub(cost);
    }
    decision
}

/// **Accept a working copy's weapon groups and fire modes alone**, where
/// the refit itself is shut (a Commander's lab aboard the DropShip). They
/// cost and weigh nothing, so neither gate is asked, and nothing else of the
/// Mech is written: not the lab's `+0x994` mark, which keeps a Mech across
/// the linear reset, nor its repair targets. [`commit`] is a refit's.
pub fn commit_groups(mech: &mut Mech, working: &Mech) -> Accept {
    if !working.pending_change {
        return Accept::NothingPending;
    }
    mech.regroup(&working.grouping());
    Accept::Committed { cost: 0 }
}

/// Why a store or bay transaction was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NoSuchRecord,
    /// The dropship's slots would be exceeded.
    OverCapacity {
        used: i32,
        cost: i32,
    },
    Unaffordable {
        price: i32,
        balance: i32,
    },
    /// The hangar count equals twelve.
    HangarFull,
    /// Ammunition cannot be repaired.
    NotRepairable,
    /// No damaged copy of the selection is owned.
    NothingToRepair,
    /// The copy picked is intact ([`store_repair_picked`]).
    AlreadyIntact,
}

/// What a transaction did to the balance and the records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub balance_delta: i32,
    /// A record destroyed rather than returned: the damaged non-ammunition
    /// item a sale disposes of.
    pub destroyed: bool,
    /// The identity a bought Mech was given.
    pub identity: Option<Identity>,
}

/// An item's slot cost against the dropship's capacity: one for
/// ammunition, the weapon table's critical count for a weapon, the refit
/// action's for equipment.
#[must_use]
pub fn slot_cost(item: &Item) -> i32 {
    match item.class {
        ItemClass::Ammunition => 1,
        ItemClass::Weapon => usize::try_from(item.catalog_index)
            .ok()
            .and_then(|i| catalog::SHELL_WEAPONS.get(i))
            .map_or(0, |w| w.critical_slots),
        ItemClass::Equipment => usize::try_from(item.catalog_index)
            .ok()
            .and_then(|i| catalog::REFIT_ACTIONS.get(i))
            .map_or(0, |r| r.critical_slots.max(0)),
    }
}

/// The capacity the owned inventory uses.
#[must_use]
pub fn used_capacity(career: &Career) -> i32 {
    career.inventory.iter().map(slot_cost).sum()
}

/// The store buy at `0x10004455`: capacity first, then affordability, then
/// the price `trunc(value * 1.0)` and the move.
pub fn store_buy(
    career: &mut Career,
    offered: &mut Offered,
    index: usize,
) -> Result<Receipt, Refusal> {
    let item = offered.items.get(index).ok_or(Refusal::NoSuchRecord)?;
    let used = used_capacity(career);
    let cost = slot_cost(item);
    if used + cost > DROPSHIP_CAPACITY_SLOTS {
        return Err(Refusal::OverCapacity { used, cost });
    }
    let price = (f64::from(item.value) * 1.0).trunc() as i32;
    if !affordable(career.balance, price) {
        return Err(Refusal::Unaffordable {
            price,
            balance: career.balance,
        });
    }
    career.balance = career.balance.wrapping_sub(price);
    let mut item = offered.items.remove(index);
    // Offered-to-owned initialisation clears the overloaded condition field.
    item.damaged = false;
    career.inventory.push(item);
    Ok(Receipt {
        balance_delta: -price,
        destroyed: false,
        identity: None,
    })
}

/// The store sale: an intact non-ammunition selection sells a damaged
/// duplicate instead when one is owned; the credit is 60% intact and 15%
/// damaged, truncated; a damaged non-ammunition item is destroyed rather
/// than returned; a sold weapon's installed handle is cleared.
pub fn store_sell(
    career: &mut Career,
    offered: &mut Offered,
    index: usize,
) -> Result<Receipt, Refusal> {
    let selected = career
        .inventory
        .get(index)
        .ok_or(Refusal::NoSuchRecord)?
        .clone();
    let mut which = index;
    if selected.class != ItemClass::Ammunition && !selected.damaged {
        if let Some(damaged) = career.inventory.iter().position(|i| {
            i.class == selected.class && i.catalog_index == selected.catalog_index && i.damaged
        }) {
            which = damaged;
        }
    }
    Ok(sell_record(career, offered, which))
}

/// **The sale of the copy picked** (Enhanced, ADR 0336): the record at
/// `index` and no other. Everything else is [`store_sell`]'s: the credit,
/// the disposal of a damaged one, the return of the rest to the market.
pub fn store_sell_picked(
    career: &mut Career,
    offered: &mut Offered,
    index: usize,
) -> Result<Receipt, Refusal> {
    if index >= career.inventory.len() {
        return Err(Refusal::NoSuchRecord);
    }
    Ok(sell_record(career, offered, index))
}

fn sell_record(career: &mut Career, offered: &mut Offered, which: usize) -> Receipt {
    let mut item = career.inventory.remove(which);
    let factor = if item.damaged {
        DAMAGED_FACTOR
    } else {
        SALE_FACTOR
    };
    let credit = (item.value as f32 * factor).trunc() as i32;
    career.balance = career.balance.wrapping_add(credit);
    let destroyed = item.class != ItemClass::Ammunition && item.damaged;
    if item.class == ItemClass::Weapon {
        item.installed = None;
    }
    if !destroyed {
        offered.items.push(item);
    }
    Receipt {
        balance_delta: credit,
        destroyed,
        identity: None,
    }
}

/// The store repair: ammunition refused, the **last** damaged copy of the
/// selection repaired at 15% of its stored value, the value itself
/// unchanged. The busy-wait is omitted.
pub fn store_repair(career: &mut Career, index: usize) -> Result<Receipt, Refusal> {
    let selected = career
        .inventory
        .get(index)
        .ok_or(Refusal::NoSuchRecord)?
        .clone();
    if selected.class == ItemClass::Ammunition {
        return Err(Refusal::NotRepairable);
    }
    let which = career
        .inventory
        .iter()
        .rposition(|i| {
            i.class == selected.class && i.catalog_index == selected.catalog_index && i.damaged
        })
        .ok_or(Refusal::NothingToRepair)?;
    // 0x10005027 reads the LAST MATCH's value, not the selected copy's.
    repair_record(career, which)
}

/// **The repair of the copy picked** (Enhanced, ADR 0336): the record at
/// `index`, at 15% of its own value, and no other.
pub fn store_repair_picked(career: &mut Career, index: usize) -> Result<Receipt, Refusal> {
    let picked = career.inventory.get(index).ok_or(Refusal::NoSuchRecord)?;
    if picked.class == ItemClass::Ammunition {
        return Err(Refusal::NotRepairable);
    }
    if !picked.damaged {
        return Err(Refusal::AlreadyIntact);
    }
    repair_record(career, index)
}

/// 15% of a part's value: what the store asks to repair a damaged one, and
/// what it pays for it.
#[must_use]
pub fn damaged_price(value: i32) -> i32 {
    (value as f32 * DAMAGED_FACTOR).trunc() as i32
}

fn repair_record(career: &mut Career, which: usize) -> Result<Receipt, Refusal> {
    let cost = damaged_price(career.inventory[which].value);
    // 0x10005058 CMP balance,cost; 0x1000505B JGE commits (equality allowed).
    if !affordable(career.balance, cost) {
        return Err(Refusal::Unaffordable {
            price: cost,
            balance: career.balance,
        });
    }
    career.balance = career.balance.wrapping_sub(cost);
    career.inventory[which].damaged = false;
    Ok(Receipt {
        balance_delta: -cost,
        destroyed: false,
        identity: None,
    })
}

/// The bay's price preview, which is the valuation and agrees with the
/// commit by construction.
#[must_use]
pub fn bay_price(mech: &Mech, career_year: i32) -> i32 {
    valuation(mech, career_year)
}

/// The bay buy at `0x10038EB7`: refused when the hangar count **equals**
/// twelve, then the FPU compare `price <= balance`, then the debit, a
/// fresh identity, and the crew handle cleared.
pub fn bay_buy(
    career: &mut Career,
    offered: &mut Offered,
    index: usize,
    career_year: i32,
) -> Result<Receipt, Refusal> {
    let mech = offered.mechs.get(index).ok_or(Refusal::NoSuchRecord)?;
    if career.hangar.len() == HANGAR_CAPACITY {
        return Err(Refusal::HangarFull);
    }
    let price = valuation(mech, career_year);
    // The FPU compare proceeds when `price <= balance`; refused otherwise.
    if f64::from(price) > f64::from(career.balance) {
        return Err(Refusal::Unaffordable {
            price,
            balance: career.balance,
        });
    }
    career.balance = career
        .balance
        .wrapping_sub((f64::from(price) * 1.0).trunc() as i32);
    let mut mech = offered.mechs.remove(index);
    let identity = career.allocate_identity();
    mech.identity = Some(identity);
    mech.assigned_crew = None;
    career.hangar.push(mech);
    Ok(Receipt {
        balance_delta: -price,
        destroyed: false,
        identity: Some(identity),
    })
}

/// The bay sale: 60% of the live configuration's valuation, truncated, the
/// Mech back to the offered half, and its crew's assignment cleared.
pub fn bay_sell(
    career: &mut Career,
    offered: &mut Offered,
    identity: Identity,
    career_year: i32,
) -> Result<Receipt, Refusal> {
    let index = career
        .hangar
        .iter()
        .position(|m| m.identity == Some(identity))
        .ok_or(Refusal::NoSuchRecord)?;
    let mech = career.hangar.remove(index);
    let credit = (valuation(&mech, career_year) as f32 * SALE_FACTOR).trunc() as i32;
    career.balance = career.balance.wrapping_add(credit);
    for person in &mut career.crew {
        if person.assigned_mech == Some(identity) {
            person.assigned_mech = None;
        }
    }
    offered.mechs.push(mech);
    Ok(Receipt {
        balance_delta: credit,
        destroyed: false,
        identity: None,
    })
}

/// The deficiency sum at `0x1005C500`, with **no absolute value**: a
/// location above its reference offsets one below it.
#[must_use]
pub fn deficiency(current: &MekConfig, reference: &MekConfig) -> i32 {
    let mut d: i32 = 0;
    for location in 0..8 {
        let (c, r) = (current.pieces.get(location), reference.pieces.get(location));
        let (cf, cr, ci) = c.map_or((0, 0, 0), |p| (p.armor, p.rear_armor, p.internal));
        let (rf, rr, ri) = r.map_or((0, 0, 0), |p| (p.armor, p.rear_armor, p.internal));
        d = d.wrapping_add(((rf - cf) + (rr - cr)).wrapping_mul(ARMOUR_POINT_VALUE));
        d = d.wrapping_add((ri - ci).wrapping_mul(INTERNAL_POINT_VALUE));
    }
    d
}

/// The repair screen's cost: the deficiency the snapshot had minus the
/// deficiency the working configuration has, clamped to zero **here**, in
/// the caller, and not in the sum.
#[must_use]
pub fn repair_cost(snapshot: &MekConfig, working: &MekConfig, reference: &MekConfig) -> i32 {
    (deficiency(snapshot, reference) - deficiency(working, reference)).max(0)
}

/// How the repair screen sources a part, `0x1005CF8C`: three families,
/// three rules, not two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sourcing {
    /// Weapons and ammunition: consumed from inventory, priced at zero.
    FromStock,
    /// Heat sinks, jump jets and CASE: consumed **and** charged.
    FromStockAndCharged,
    /// Every other equipment family: charged, never consumed.
    Charged,
}

/// The sourcing rule for a critical code.
#[must_use]
pub fn sourcing(code: i32) -> Sourcing {
    match catalog::classify(code) {
        CodeClass::Weapon | CodeClass::Ammunition => Sourcing::FromStock,
        CodeClass::Equipment => match code / 50 * 50 {
            8000 | 8500 | 9550 => Sourcing::FromStockAndCharged,
            _ => Sourcing::Charged,
        },
        CodeClass::Empty => Sourcing::Charged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::Mode;
    use mercs_formats::mek::{MekAmmunition, MekPiece, MekWeapon};

    fn piece(armor: i32, rear: i32, internal: i32, slots: &[u16]) -> MekPiece {
        let mut critical_slots = [0u16; 12];
        critical_slots[..slots.len()].copy_from_slice(slots);
        MekPiece {
            armor,
            rear_armor: rear,
            internal,
            critical_slots,
            critical_slot_count: slots.len() as i16,
            location_metadata: 0,
        }
    }

    /// A Commando-keyed Mech: four medium lasers, a three-slot gyro, an
    /// LRM bin, and 10/-1/8 on every section but the torsos.
    fn config() -> MekConfig {
        MekConfig {
            tonnage: 25,
            movement: 6,
            jump: 0,
            base_cooling: 10,
            weapon_count: 4,
            ammunition_count: 1,
            pieces: vec![
                piece(6, -1, 3, &[5601]),
                piece(8, 4, 6, &[5601, 3501]),
                piece(10, 5, 8, &[7800, 7800, 7800, 10000]),
                piece(8, 4, 6, &[5601]),
                piece(4, -1, 4, &[5601]),
                piece(4, -1, 4, &[]),
                piece(6, -1, 6, &[]),
                piece(6, -1, 6, &[]),
            ],
            weapons: vec![
                MekWeapon {
                    equipment_code: 5601,
                    weapon_class: 56,
                    instance: 1,
                    mount_metadata: 0
                };
                4
            ],
            ammunition: vec![MekAmmunition {
                ammunition_code: 10000,
                weapon_code: 3501,
            }],
            display_name: "Commando".into(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        }
    }

    pub(super) fn mech(key: &str, era: i32) -> Mech {
        Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(1),
            chassis_key: key.into(),
            designation: "cmd00std".into(),
            era_year: era,
            technology_base: 1,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: config(),
        }
    }

    #[test]
    fn commit_writes_only_on_accept_and_debits_the_decisions_cost() {
        let baseline = mech("cmd", 3025);
        let mut owned = baseline.clone();
        let mut working = baseline.clone();
        working.config.pieces[0].armor += 2;
        let mut balance = 1250;
        assert_eq!(
            commit(&mut owned, &working, &mut balance, Mode::MercenaryCommander),
            Accept::NothingPending
        );
        assert_eq!(owned, baseline);
        working.pending_change = true;
        balance = 1249;
        assert_eq!(
            commit(&mut owned, &working, &mut balance, Mode::MercenaryCommander),
            Accept::Unaffordable { cost: 1250 }
        );
        assert_eq!((owned.clone(), balance), (baseline.clone(), 1249));
        working.config.pieces[0].armor = 10000;
        assert_eq!(
            commit(&mut owned, &working, &mut balance, Mode::MercenaryCommander),
            Accept::OverTonnage
        );
        assert_eq!((owned.clone(), balance), (baseline.clone(), 1249));
        working.config.pieces[0].armor = baseline.config.pieces[0].armor + 2;
        balance = 1250;
        assert_eq!(
            commit(&mut owned, &working, &mut balance, Mode::MercenaryCommander),
            Accept::Committed { cost: 1250 }
        );
        assert_eq!(owned.config, working.config);
        assert!(!owned.pending_change);
        assert!(
            owned.lab_committed,
            "the accept sets +0x994; a refusal did not"
        );
        assert_eq!(balance, 0);
        assert_eq!(
            (
                owned.identity,
                owned.assigned_crew,
                owned.designation.as_str()
            ),
            (
                baseline.identity,
                baseline.assigned_crew,
                baseline.designation.as_str()
            )
        );
        owned = baseline;
        assert_eq!(
            commit(&mut owned, &working, &mut balance, Mode::Mercenary),
            Accept::Committed { cost: 0 }
        );
        assert_eq!(balance, 0, "linear mode must not debit the nonzero preview");
    }

    /// **The consumed tonnage, term by term**, against the fixture, so a
    /// change to any one term names itself instead of moving a total.
    ///
    /// A 25-ton Commando: a 150 engine at 5.5 tons, a 2-ton gyro, the flat
    /// 3-ton cockpit, 2.5 tons of structure, 65 armour points at sixteen a
    /// ton rounded to 4, four 1-ton lasers and one 1-ton bin. No heat
    /// sinks in its criticals, no jets, no supercharger, no protection.
    #[test]
    fn the_consumed_tonnage_is_the_chains_eleven_terms() {
        let config = config();
        // The terms, each from its own recovered rule.
        let engine = 550;
        let gyro = 200;
        let cockpit = 300;
        let structure = 250;
        let armour = 400;
        let weapons = 400;
        let ammunition = 100;
        let expected = engine + gyro + cockpit + structure + armour + weapons + ammunition;
        assert_eq!(expected, 2_200, "the fixture's own arithmetic");
        assert_eq!(consumed_tonnage(&config, 1), 2_200);
        // And the remainder is the chain's `+0x0208`, not `+0x021C`.
        assert_eq!(remaining_tonnage(&config, 1), 300);
        // `+0x021C` would have said the chassis less the engine alone,
        // over-reporting the free tonnage sevenfold.
        assert_eq!(config.tonnage * 100 - engine, 1_950);
    }

    /// **The alternate engine halves its mass**, and the halved figure is
    /// snapped rather than left at an arbitrary hundredth.
    #[test]
    fn the_alternate_engine_halves_the_engine_mass() {
        let mut config = config();
        let standard = consumed_tonnage(&config, 1);
        // Family 7850 instance 1 in any location marks it.
        config.pieces[1].critical_slots[2] = 7850;
        config.pieces[1].critical_slot_count = 3;
        assert!(has_alternate_engine(&config));
        // 550 halves to 275, which snaps up to 300: a quarter ton is not a
        // mass the original ever carries.
        assert_eq!(consumed_tonnage(&config, 1), standard - 550 + 300);
    }

    /// **The engine snap is by the low two digits, not by a helper.**
    /// Below 25 it falls to the ton, below 75 it takes the half, and
    /// otherwise it climbs to the next ton.
    #[test]
    fn an_engine_mass_is_always_a_whole_or_a_half_ton() {
        assert_eq!(snap_engine_mass(500), 500, "already a ton");
        assert_eq!(snap_engine_mass(524), 500, "under twenty-five falls");
        assert_eq!(snap_engine_mass(525), 550, "twenty-five takes the half");
        assert_eq!(snap_engine_mass(574), 550, "under seventy-five holds");
        assert_eq!(snap_engine_mass(575), 600, "seventy-five climbs");
        assert_eq!(snap_engine_mass(275), 300, "the halved 550");
    }

    /// **The three rounding helpers are three different rules**, which is
    /// the whole difference between a mass that agrees with the original
    /// and one that drifts by half a ton.
    #[test]
    fn the_three_rounding_helpers_round_three_ways() {
        assert_eq!(ceil_ton(100), 100, "an exact ton is unchanged");
        assert_eq!(ceil_ton(101), 200, "and anything over climbs");
        assert_eq!(floor_ton(199), 100);
        assert_eq!(nearest_ton(149), 100, "under the half falls");
        assert_eq!(nearest_ton(150), 200, "the half climbs");
    }

    /// **Ammunition protection is free on the Clan technology base** and
    /// half a ton a slot on the Inner Sphere's. The same configuration
    /// therefore weighs differently under the two, which is a rule and not
    /// a rounding.
    #[test]
    fn ammunition_protection_is_charged_on_one_technology_base_only() {
        let mut config = config();
        config.pieces[5].critical_slots[0] = 9550;
        config.pieces[5].critical_slots[1] = 9550;
        config.pieces[5].critical_slot_count = 2;
        let clan = consumed_tonnage(&config, 0);
        let inner_sphere = consumed_tonnage(&config, 1);
        assert_eq!(inner_sphere - clan, 100, "two slots at half a ton each");
    }

    /// **The veto the whole recovery exists to arm.** Before the recompute
    /// chain was read, `accept` had no caller that could supply the
    /// consumed tonnage, so every screen would have passed zero — and
    /// `tonnage * 100 < 0` is false for every Mech, which deletes the
    /// over-tonnage veto with no compile error and no failing test.
    #[test]
    fn the_over_tonnage_veto_fires_on_a_configuration_that_is_too_heavy() {
        let mut config = config();
        // Armour alone past the chassis: 25 tons is 2,500 hundredths, and
        // 500 points at sixteen a ton is over three thousand.
        for piece in &mut config.pieces {
            piece.armor = 200;
            piece.rear_armor = 200;
        }
        let consumed = consumed_tonnage(&config, 1);
        assert!(
            consumed > config.tonnage * 100,
            "the fixture must actually be over: {consumed} against 2500"
        );
        assert_eq!(
            accept(
                &config,
                &config,
                true,
                consumed,
                100_000_000,
                Mode::MercenaryCommander
            ),
            Accept::OverTonnage
        );
        // And the zero a screen would have passed lets it straight through.
        assert_ne!(
            accept(
                &config,
                &config,
                true,
                0,
                100_000_000,
                Mode::MercenaryCommander
            ),
            Accept::OverTonnage,
            "this is the failure the recovery removes"
        );
    }

    #[test]
    fn the_record_criticals_are_the_meks_with_ammunition_as_bins() {
        let table = record_criticals(&config());
        assert_eq!(table[0][0], 5601);
        assert_eq!(table[0][1], -1, "past the active count");
        assert_eq!(table[2][3], 3501 * 100 + 10_001, "the bin code");
        assert_eq!(catalog::resolve(table[2][3]), Some(35));
        let mut two_bins = config();
        two_bins.ammunition.push(MekAmmunition {
            ammunition_code: 10001,
            weapon_code: 3501,
        });
        two_bins.pieces[3].critical_slots[1] = 10001;
        two_bins.pieces[3].critical_slot_count = 2;
        let table = record_criticals(&two_bins);
        assert_eq!(
            table[3][1],
            3501 * 100 + 10_002,
            "advanced past the first bin"
        );
    }

    /// The era matrix from its bit patterns, the two range checks, and the
    /// empty 3058/3025 cell.
    #[test]
    fn the_era_modifier_is_the_compiled_table() {
        assert_eq!(era_modifier(3025, 3039, 100), 150);
        assert_eq!(era_modifier(3025, 3050, 100), 175);
        assert_eq!(era_modifier(3039, 3025, 100), 90);
        assert_eq!(era_modifier(3050, 3025, 100), 75);
        assert_eq!(era_modifier(3055, 3025, 100), 50);
        assert_eq!(era_modifier(3058, 3025, 100), 100, "the empty cell");
        assert_eq!(era_modifier(3058, 3039, 100), 50);
        assert_eq!(
            era_modifier(3039, 3058, 100),
            100,
            "3039 admits only 30 past 3025"
        );
        assert_eq!(era_modifier(3050, 3058, 100), 175);
        assert_eq!(era_modifier(3050, 3059, 100), 100, "past 33 is other");
        assert_eq!(
            era_modifier(3044, 3050, 100),
            100,
            "a career year off the table"
        );
        assert_eq!(
            era_modifier(3039, 3025, -7),
            -6,
            "ftol truncates toward zero"
        );
    }

    /// The valuation's counting asymmetry: four lasers count once, the
    /// three-slot gyro three times; armour at 625 where at or above zero,
    /// internal at 200 where strictly above; the unmatched key's fallback.
    #[test]
    fn the_valuation_counts_equipment_per_slot_and_weapons_once() {
        let commando = mech("cmd", 3039);
        let base = catalog::chassis_by_key("cmd").unwrap().base_value;
        let armour: i32 = [6, 8, 10, 8, 4, 4, 6, 6].iter().sum::<i32>() + 4 + 5 + 4;
        let internal: i32 = [3, 6, 8, 6, 4, 4, 6, 6].iter().sum();
        let gyro = 3 * catalog::CRITICAL_EQUIPMENT[16].value_per_critical;
        let lasers = catalog::SHELL_WEAPONS[56].purchase_value;
        let lrm = catalog::SHELL_WEAPONS[35].purchase_value;
        let lrm_ammo = catalog::SHELL_WEAPONS[35].ammunition_value;
        let expected = era_modifier(3050, 3039, base)
            + armour * 625
            + internal * 200
            + gyro
            + lasers
            + lrm
            + lrm_ammo;
        assert_eq!(valuation(&commando, 3050), expected);
        let unknown = mech("zzz", 3050);
        assert_eq!(
            valuation(&unknown, 3050) - valuation(&commando, 3050),
            VALUATION_FALLBACK_BASE - era_modifier(3050, 3039, base)
        );
    }

    /// The customisation cost: a within-location armour trade is free, the
    /// empty-slot exemption is one-directional, and the engine term runs
    /// multiply-first.
    #[test]
    fn the_customisation_cost_keeps_its_recovered_order() {
        let baseline = config();
        let mut traded = config();
        traded.pieces[2].armor -= 3;
        traded.pieces[2].rear_armor += 3;
        assert_eq!(customisation_cost(&traded, &baseline), 0);
        let mut armoured = config();
        armoured.pieces[0].armor += 2;
        assert_eq!(customisation_cost(&armoured, &baseline), 2 * 625);
        // A slot cleared to zero within the count versus one past the count.
        let mut cleared = config();
        cleared.pieces[0].critical_slots[0] = 0;
        assert_eq!(customisation_cost(&cleared, &baseline), 50_000);
        let mut filled = config();
        filled.pieces[5].critical_slots[0] = 5601;
        filled.pieces[5].critical_slot_count = 1;
        assert_eq!(
            customisation_cost(&filled, &baseline),
            50_000,
            "-1 to a code"
        );
        let mut zeroed_beyond = config();
        zeroed_beyond.pieces[5].critical_slot_count = 1;
        assert_eq!(
            customisation_cost(&zeroed_beyond, &baseline),
            0,
            "working 0 over baseline -1 is exempt"
        );
        // The engine: movement 6 to 7 on 25 tons, rating 150 to 175.
        let mut faster = config();
        faster.movement = 7;
        let t = 175 * 5_000;
        let expected = (25 * t) / 75;
        assert_eq!(customisation_cost(&faster, &baseline), expected);
        assert_eq!(engine_selector(&faster), (175 - 10) / 5);
    }

    #[test]
    fn the_accept_gate_runs_in_order() {
        let baseline = config();
        let mut working = config();
        working.pieces[0].armor += 2;
        assert_eq!(
            accept(&working, &baseline, false, 0, 0, Mode::MercenaryCommander),
            Accept::NothingPending
        );
        assert_eq!(
            accept(
                &working,
                &baseline,
                true,
                2_600,
                0,
                Mode::MercenaryCommander
            ),
            Accept::OverTonnage
        );
        assert_eq!(
            accept(
                &working,
                &baseline,
                true,
                2_500,
                1_249,
                Mode::MercenaryCommander
            ),
            Accept::Unaffordable { cost: 1_250 }
        );
        assert_eq!(
            accept(
                &working,
                &baseline,
                true,
                2_500,
                1_250,
                Mode::MercenaryCommander
            ),
            Accept::Committed { cost: 1_250 },
            "exactly affordable succeeds"
        );
        assert_eq!(
            accept(&working, &baseline, true, 2_500, 0, Mode::Mercenary),
            Accept::Committed { cost: 0 }
        );
    }

    fn item(class: ItemClass, index: i32, value: i32, damaged: bool) -> Item {
        Item {
            class,
            catalog_index: index,
            value,
            installed: Some(3),
            damaged,
        }
    }

    /// The store: capacity before affordability; exact affordability
    /// succeeds; the damaged-duplicate substitution; the damaged disposal;
    /// the last-match repair at 15% with the value unchanged.
    #[test]
    fn the_store_buys_sells_and_repairs_as_the_specification_says() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 40_000);
        let mut offered = Offered::default();
        offered
            .items
            .push(item(ItemClass::Weapon, 56, 40_000, false));
        offered
            .items
            .push(item(ItemClass::Ammunition, 56, 1_000, false));
        assert!(
            store_buy(&mut career, &mut offered, 0).is_ok(),
            "exactly affordable"
        );
        assert_eq!(career.balance, 0);
        assert!(matches!(
            store_buy(&mut career, &mut offered, 0),
            Err(Refusal::Unaffordable { .. })
        ));
        // Capacity: fill to the brim with ammunition, then refuse.
        for _ in 1..DROPSHIP_CAPACITY_SLOTS {
            career
                .inventory
                .push(item(ItemClass::Ammunition, 56, 0, false));
        }
        career.balance = 1_000_000;
        assert_eq!(
            used_capacity(&career),
            DROPSHIP_CAPACITY_SLOTS - 1 + catalog::SHELL_WEAPONS[56].critical_slots
        );
        assert!(matches!(
            store_buy(&mut career, &mut offered, 0),
            Err(Refusal::OverCapacity { .. })
        ));
        career.inventory.truncate(1);
        // Sell: an intact weapon with a damaged duplicate sells the damaged
        // one at 15% and destroys it.
        career
            .inventory
            .push(item(ItemClass::Weapon, 56, 40_000, true));
        let receipt = store_sell(&mut career, &mut offered, 0).unwrap();
        assert_eq!(receipt.balance_delta, 6_000);
        assert!(receipt.destroyed);
        assert_eq!(career.inventory.len(), 1, "the intact one stays");
        assert_eq!(offered.items.len(), 1);
        // Sell the intact one: 60%, back to the offered half, handle cleared.
        let receipt = store_sell(&mut career, &mut offered, 0).unwrap();
        assert_eq!(receipt.balance_delta, 24_000);
        assert!(!receipt.destroyed);
        assert_eq!(offered.items.last().unwrap().installed, None);
        // Repair: ammunition refused; the last damaged copy; value unchanged.
        career
            .inventory
            .push(item(ItemClass::Weapon, 56, 40_000, true));
        career
            .inventory
            .push(item(ItemClass::Weapon, 56, 40_000, true));
        career
            .inventory
            .push(item(ItemClass::Ammunition, 56, 1_000, true));
        assert_eq!(store_repair(&mut career, 2), Err(Refusal::NotRepairable));
        let before = career.balance;
        let receipt = store_repair(&mut career, 0).unwrap();
        assert_eq!(receipt.balance_delta, -6_000);
        assert_eq!(career.balance, before - 6_000);
        assert!(career.inventory[0].damaged && !career.inventory[1].damaged);
        assert_eq!(career.inventory[1].value, 40_000);
    }

    /// The bay: the equality gate at twelve, the FPU compare, the fresh
    /// identity and cleared handle, the sale at 60% of the live value with
    /// the crew unseated.
    #[test]
    fn the_bay_buys_and_sells_at_the_live_valuation() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        let mut offered = Offered::default();
        offered.mechs.push(mech("cmd", 3039));
        let price = bay_price(&offered.mechs[0], 3050);
        career.balance = price - 1;
        assert!(matches!(
            bay_buy(&mut career, &mut offered, 0, 3050),
            Err(Refusal::Unaffordable { .. })
        ));
        career.balance = price;
        let receipt = bay_buy(&mut career, &mut offered, 0, 3050).unwrap();
        assert_eq!(receipt.identity, Some(1));
        assert_eq!(career.balance, 0);
        assert_eq!(career.hangar[0].assigned_crew, None);
        for i in 0..11 {
            let mut m = mech("cmd", 3039);
            m.identity = Some(100 + i);
            career.hangar.push(m);
        }
        offered.mechs.push(mech("cmd", 3039));
        career.balance = i32::MAX;
        assert_eq!(
            bay_buy(&mut career, &mut offered, 0, 3050),
            Err(Refusal::HangarFull)
        );
        career.balance = 0;
        career.crew[0].assigned_mech = Some(1);
        let receipt = bay_sell(&mut career, &mut offered, 1, 3050).unwrap();
        assert_eq!(
            receipt.balance_delta,
            (price as f32 * SALE_FACTOR).trunc() as i32
        );
        assert_eq!(career.crew[0].assigned_mech, None);
        assert_eq!(offered.mechs.len(), 2);
    }

    /// No absolute value in the deficiency, and the clamp in the caller.
    #[test]
    fn the_repair_deficiency_offsets_and_the_caller_clamps() {
        let reference = config();
        let mut snapshot = config();
        snapshot.pieces[0].armor -= 4;
        snapshot.pieces[1].armor += 4;
        assert_eq!(
            deficiency(&snapshot, &reference),
            0,
            "a surplus offsets a deficit"
        );
        let mut working = config();
        working.pieces[0].armor -= 2;
        assert_eq!(
            repair_cost(&snapshot, &working, &reference),
            0,
            "clamped in the caller"
        );
        let mut hurt = config();
        hurt.pieces[2].internal -= 3;
        hurt.pieces[2].armor -= 5;
        assert_eq!(
            repair_cost(&hurt, &reference, &reference),
            3 * 200 + 5 * 625
        );
    }

    #[test]
    fn the_three_sourcing_families() {
        assert_eq!(sourcing(5601), Sourcing::FromStock);
        assert_eq!(sourcing(360_101), Sourcing::FromStock);
        assert_eq!(sourcing(8001), Sourcing::FromStockAndCharged);
        assert_eq!(sourcing(8500), Sourcing::FromStockAndCharged);
        assert_eq!(sourcing(9550), Sourcing::FromStockAndCharged);
        assert_eq!(sourcing(7800), Sourcing::Charged);
    }

    #[test]
    fn store_repair_prices_last_match_and_checks_its_exact_affordability() {
        let mut c = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        c.inventory = vec![
            item(ItemClass::Weapon, 56, 40_000, false),
            item(ItemClass::Weapon, 56, 60_000, true),
            item(ItemClass::Weapon, 56, 20_000, true),
        ];
        c.balance = 2_999;
        let before = c.clone();
        assert_eq!(
            store_repair(&mut c, 0),
            Err(Refusal::Unaffordable {
                price: 3_000,
                balance: 2_999
            })
        );
        assert_eq!(c, before);
        c.balance = 3_000;
        assert_eq!(store_repair(&mut c, 0).unwrap().balance_delta, -3_000);
        assert_eq!(c.balance, 0);
        assert!(c.inventory[1].damaged && !c.inventory[2].damaged);
        assert_eq!(c.inventory[2].value, 20_000);
        c.balance = 9_000;
        assert_eq!(store_repair(&mut c, 0).unwrap().balance_delta, -9_000);
    }

    #[test]
    fn store_capacity_precedes_money_and_ammo_sale_always_returns_to_market() {
        let mut c = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        c.inventory =
            vec![item(ItemClass::Ammunition, 35, 1_000, false); DROPSHIP_CAPACITY_SLOTS as usize];
        let mut market = Offered::default();
        market
            .items
            .push(item(ItemClass::Weapon, 56, 40_000, false));
        let before = (c.clone(), market.clone());
        assert_eq!(
            store_buy(&mut c, &mut market, 0),
            Err(Refusal::OverCapacity {
                used: DROPSHIP_CAPACITY_SLOTS,
                cost: 1
            })
        );
        assert_eq!((c.clone(), market.clone()), before);
        c.inventory[0].damaged = true;
        assert_eq!(store_repair(&mut c, 0), Err(Refusal::NotRepairable));
        assert!(!store_sell(&mut c, &mut market, 0).unwrap().destroyed);
        assert_eq!(market.items.last().unwrap().class, ItemClass::Ammunition);
    }
}
