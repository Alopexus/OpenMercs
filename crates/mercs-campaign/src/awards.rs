//! **What a won contract's definition hands over**: its `SWNL` items and its
//! `SMHL` Mechs, each at its own chance.
//!
//! [The contract progression specification](../../../docs/behavior/campaign-contract-progression.md),
//! *What a won contract hands over*, and
//! [ADR 0326](../../../docs/decisions/0326-a-won-contract-hands-over-its-list.md).
//!
//! **The DOS release does this and Titanium does not.** The DOS shell
//! (`MW2SHELL.EXE`) rolls both lists when a commander's debrief is written
//! after a win (`0x3BD9C`), lists what came up under *Salvaged weapons* and
//! *Salvaged Mechs* (`0x3C3A4`, `0x3C668`), and moves it into the company as
//! the debrief is left (`0x3BE9C`, called by the selector's cases 1, 2 and 3).
//! Titanium's shell still rolls (`0x1001CE81`) and still calls the other
//! three, but each opens with a jump to its own end (`0x1001CF9A`,
//! `0x1001D5B8`, `0x1001D93D`): the salvage screen took their place. This
//! project pays in both presets (decided 2026-12-23).

use crate::career::{Career, Contract, HANGAR_CAPACITY, Item, Mech, Mode};
use crate::progression::{self, ResourceSource};
use crate::random_contract::Rng;
use crate::salvage;

/// What one won contract hands over: what the rolls let through.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Awards {
    pub items: Vec<Item>,
    pub mechs: Vec<Mech>,
}

impl Awards {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.mechs.is_empty()
    }
}

/// The selector's cases that hand the lists over on a win: 1, 2 and 3. Case
/// 0 loads the next definition and case 4 ends the story without the call.
const fn hands_over(selector: i32) -> bool {
    matches!(selector, 1..=3)
}

/// A seed the settled career gives and nothing done at the debrief moves
/// (salvage, repairs, the store), so what the debrief lists is what the
/// company gets, a debrief loaded again included. The original's stream is
/// the C runtime's, seeded by the clock.
fn seed(career: &Career, contract: &Contract) -> u32 {
    let kills = career
        .records
        .pilots
        .iter()
        .fold(0u32, |n, p| n.wrapping_add(p.stats.kills));
    let mut hash = 0x811C_9DC5_u32;
    for byte in contract
        .definition
        .bytes()
        .map(|b| b.to_ascii_lowercase())
        .chain(career.unit_name.bytes())
        .chain(career.records.missions_flown.to_le_bytes())
        .chain(kills.to_le_bytes())
    {
        hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
    hash
}

/// **What `contract`, just settled, hands over**: nothing
/// outside the career mode, for a loss, for a selector that never makes the
/// call, or for a definition the archive no longer has.
///
/// A record comes when `rand() % 100` is at most its chance, so a chance of
/// 0 still comes once in a hundred. **Ammunition always comes**: the loader
/// puts its year, not its chance, in the field the roll reads (`0x6DAEF`;
/// `0x1006C970` in Titanium).
///
/// The Kodiak `OUT3CAM1` lists is left out: Titanium's shell puts it on the
/// salvage pile instead ([`salvage::contract_awards_kodiak`]), and so does
/// this project.
#[must_use]
pub fn of(
    career: &Career,
    contract: &Contract,
    success: bool,
    source: &impl ResourceSource,
) -> Awards {
    if !success
        || career.mode != Mode::MercenaryCommander
        || !hands_over(contract.campaign_type_selector)
        || contract.generated.is_some()
    {
        return Awards::default();
    }
    let Some(definition) = source.definition(&contract.definition) else {
        return Awards::default();
    };
    let mut rng = Rng(seed(career, contract));
    let mut comes = |chance: i32| (rng.next() % 100) as i32 <= chance;
    let mut awards = Awards::default();
    for listed in &definition.starting_items {
        let Some(item) = progression::listed_item(listed) else {
            continue;
        };
        let rolled_against = if item.class == crate::career::ItemClass::Ammunition {
            listed.year
        } else {
            listed.chance
        };
        if comes(rolled_against) {
            awards.items.push(item);
        }
    }
    let on_the_pile = salvage::contract_awards_kodiak(contract, career.mode);
    for listed in &definition.starting_mechs {
        if !comes(listed.chance)
            || (on_the_pile && listed.mek_name.to_ascii_lowercase().starts_with("kdk"))
        {
            continue;
        }
        if let Some(mech) = salvaged_mech(&listed.mek_name, listed.era_year, source) {
            awards.mechs.push(mech);
        }
    }
    awards
}

/// **A listed Mech as the grant builds it**: the named configuration, which
/// for all but the stock ones is a wreck its authors made by hand (sections
/// gone, armour worn), over the chassis's stock configuration (`<key>00STD`,
/// `0x3BFE3`) as what a repair restores.
///
/// It takes the stock designation, as a wreck stored from the salvage pile
/// does, and the stock tonnage: `URB50STD` writes an UrbanMech's as 1.
fn salvaged_mech(name: &str, era_year: i32, source: &impl ResourceSource) -> Option<Mech> {
    let config = source.mek(name)?;
    let mut mech = progression::mech_from_mek(name, config, era_year);
    let stock_name = format!("{}00std", mech.chassis_key);
    if let Some(stock) = source.mek(&stock_name)
        && !name.eq_ignore_ascii_case(&stock_name)
    {
        mech.designation = stock_name;
        mech.config.tonnage = stock.tonnage;
        mech.repair_levels = Some(crate::lab::repair_levels(&stock));
        mech.repair_config = Some(stock);
    }
    Some(mech)
}

/// **Move `awards` into the company** (`0x3BE9C`): every item into the
/// inventory, every Mech into the bay with a fresh identity and no crew.
/// The original counts nothing; here a Mech past the bay's
/// [`HANGAR_CAPACITY`] has no berth and comes back to the caller.
pub fn hand_over(career: &mut Career, awards: Awards) -> Vec<Mech> {
    career.inventory.extend(awards.items);
    let mut left_behind = Vec::new();
    for mut mech in awards.mechs {
        if career.hangar.len() >= HANGAR_CAPACITY {
            left_behind.push(mech);
            continue;
        }
        mech.identity = Some(career.allocate_identity());
        career.hangar.push(mech);
    }
    left_behind
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::ItemClass;
    use mercs_formats::campaign::{Definition, Header, StartingItem, StartingMech};
    use mercs_formats::mek::{MekConfig, MekPiece};

    /// One definition, `gra5cam1`, listing `items` and `mechs`, and any
    /// `MEK` asked for: a wreck (no armour) unless it is a stock one.
    struct Source {
        items: Vec<StartingItem>,
        mechs: Vec<StartingMech>,
    }

    impl ResourceSource for Source {
        fn definition(&self, name: &str) -> Option<Definition> {
            name.eq_ignore_ascii_case("gra5cam1").then(|| Definition {
                header: Some(Header {
                    campaign_type_selector: 2,
                    campaign_year: 3048,
                    scalar_126: 0,
                    scenario: "gra5scn1".into(),
                    presentation_names: Default::default(),
                    award_a: 0,
                    award_b: 0,
                    expense_period_multiplier: 1,
                    objective_rates: [0; 3],
                }),
                success_successors: vec!["sol1cam1".into()],
                failure_successors: vec!["sol1cam1".into()],
                starting_items: self.items.clone(),
                starting_mechs: self.mechs.clone(),
                ..Definition::default()
            })
        }
        fn mek(&self, name: &str) -> Option<MekConfig> {
            let stock = name.to_ascii_lowercase().ends_with("00std");
            Some(MekConfig {
                tonnage: if stock { 50 } else { 1 },
                movement: 4,
                jump: 0,
                base_cooling: 10,
                weapon_count: 0,
                ammunition_count: 0,
                pieces: vec![
                    MekPiece {
                        armor: if stock { 12 } else { 0 },
                        rear_armor: 0,
                        internal: 6,
                        critical_slots: [0; 12],
                        critical_slot_count: 12,
                        location_metadata: 0,
                    };
                    8
                ],
                weapons: Vec::new(),
                ammunition: Vec::new(),
                display_name: name.into(),
                trailer_unknown: [0; 5],
                trailing_bytes: 0,
            })
        }
        fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
            None
        }
    }

    fn item(code: i32, chance: i32) -> StartingItem {
        StartingItem {
            code,
            chance,
            value: 1,
            year: 3039,
        }
    }

    fn mech(name: &str, chance: i32) -> StartingMech {
        StartingMech {
            mek_name: name.into(),
            chance,
            scalar_998: 0,
            era_year: 3048,
        }
    }

    fn settled(source: &Source) -> (Career, Contract) {
        let career = Career::new(Mode::MercenaryCommander, "s", "Unit", "Pilot", 0);
        let contract = progression::load_definition("gra5cam1", source).unwrap();
        (career, contract)
    }

    #[test]
    fn a_certain_record_comes_and_ammunition_comes_by_its_year() {
        let source = Source {
            items: vec![
                item(23, 100),
                item(23, 100),
                item(54, 100),
                item(400_000, 0),
            ],
            mechs: vec![mech("cen50std", 100)],
        };
        let (career, contract) = settled(&source);
        let awards = of(&career, &contract, true, &source);
        let rows: Vec<_> = awards
            .items
            .iter()
            .map(|i| (i.class, i.catalog_index))
            .collect();
        assert_eq!(
            rows,
            [
                (ItemClass::Weapon, 23),
                (ItemClass::Weapon, 23),
                (ItemClass::Weapon, 54),
                (ItemClass::Ammunition, 39),
            ],
            "a chance of 0 is no bar to ammunition: the roll reads its year"
        );
        // The wreck, over its chassis's stock configuration.
        let mech = &awards.mechs[0];
        assert_eq!(mech.designation, "cen00std");
        assert_eq!(mech.config.pieces[1].armor, 0, "it comes as it lies");
        assert_eq!(mech.config.tonnage, 50);
        assert_eq!(mech.repair_levels.unwrap()[1], [12, 0, 6]);
        assert_eq!(mech.repair_config.as_ref().unwrap().pieces[1].armor, 12);
    }

    #[test]
    fn a_chance_is_a_chance_and_the_same_career_rolls_the_same() {
        let source = Source {
            items: vec![item(56, 35); 100],
            mechs: Vec::new(),
        };
        let (mut career, contract) = settled(&source);
        let mut came = 0;
        for missions in 0..100 {
            career.records.missions_flown = missions;
            let awards = of(&career, &contract, true, &source);
            // Nothing the player does at the debrief moves the roll.
            let mut later = career.clone();
            later.balance = 7;
            later.allocate_identity();
            later.inventory.extend(awards.items.clone());
            assert_eq!(of(&later, &contract, true, &source), awards);
            came += awards.items.len();
        }
        // 36 of a hundred values are at most 35.
        assert!((3_300..=3_900).contains(&came), "{came} of 10,000");
    }

    #[test]
    fn nothing_for_a_loss_the_linear_mode_or_the_other_selectors() {
        let source = Source {
            items: vec![item(23, 100)],
            mechs: vec![mech("cen50std", 100)],
        };
        let (career, contract) = settled(&source);
        let given = |career: &Career, contract: &Contract, success| {
            !of(career, contract, success, &source).is_empty()
        };
        assert!(given(&career, &contract, true));
        assert!(!given(&career, &contract, false));
        for selector in 0..=4 {
            let mut other = contract.clone();
            other.campaign_type_selector = selector;
            assert_eq!(
                given(&career, &other, true),
                matches!(selector, 1..=3),
                "selector {selector}"
            );
        }
        let mut linear = career.clone();
        linear.mode = Mode::Mercenary;
        assert!(!given(&linear, &contract, true));
        let mut missing = contract.clone();
        missing.definition = "nowhere".into();
        assert!(!given(&career, &missing, true));
    }

    #[test]
    fn the_kodiak_stays_on_the_pile() {
        let source = Source {
            items: Vec::new(),
            mechs: vec![mech("kdk00std", 100), mech("cen50std", 100)],
        };
        let (career, mut contract) = settled(&source);
        let mechs = |contract: &Contract| of(&career, contract, true, &source).mechs.len();
        assert_eq!(mechs(&contract), 2);
        contract.scenario = "out3scn1".into();
        assert_eq!(mechs(&contract), 1, "the salvage screen gives the Kodiak");
    }

    #[test]
    fn a_mech_past_the_bays_twelve_is_left_behind() {
        let source = Source {
            items: vec![item(23, 100)],
            mechs: vec![mech("cen50std", 100); 3],
        };
        let (mut career, contract) = settled(&source);
        let awards = of(&career, &contract, true, &source);
        while career.hangar.len() < HANGAR_CAPACITY - 1 {
            let mut filler = awards.mechs[0].clone();
            filler.identity = Some(career.allocate_identity());
            career.hangar.push(filler);
        }
        let left = hand_over(&mut career, awards);
        assert_eq!((career.hangar.len(), left.len()), (HANGAR_CAPACITY, 2));
        assert_eq!(career.inventory.len(), 1);
        let ids: std::collections::BTreeSet<_> =
            career.hangar.iter().map(|m| m.identity.unwrap()).collect();
        assert_eq!(ids.len(), HANGAR_CAPACITY, "an identity each");
    }
}
