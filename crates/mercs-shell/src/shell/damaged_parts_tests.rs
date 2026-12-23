//! A damaged part stays damaged until its repair is paid for, whichever way
//! round the player takes it (ADR 0336), under Classic and Enhanced alike;
//! and an intact one is worth what it was after a fitting and a removal.
use super::deployment_tests::fixture;
use super::recovery_tests::{Wrecks, returned, wreck};
use super::*;
use mercs_campaign::career::{Item, ItemClass};
use mercs_campaign::salvage::Recovery;

/// A medium laser in the shell's weapon table.
const LASER: i32 = 56;

fn item(class: ItemClass, catalog_index: i32, value: i32, damaged: bool) -> Item {
    Item {
        class,
        catalog_index,
        value,
        installed: None,
        damaged,
    }
}

fn laser(damaged: bool) -> Item {
    let value = mercs_campaign::catalog::SHELL_WEAPONS[LASER as usize].purchase_value;
    item(ItemClass::Weapon, LASER, value, damaged)
}

/// Two Mechs with twelve open slots a section, `stock` in the stores.
fn company(preset: Preset, stock: Vec<Item>) -> Shell {
    let mut shell = fixture();
    shell.set_rules_preset(preset);
    shell.buy_mech(0);
    let career = shell.career.as_mut().unwrap();
    assert_eq!(career.hangar.len(), 2);
    for mech in &mut career.hangar {
        mech.config = Wrecks.mek("").unwrap();
        mech.config.tonnage = 100;
        mech.config.jump = 0;
        mech.config.pieces[4].critical_slots = [0; 12];
        mech.config.weapons.clear();
        mech.config.ammunition.clear();
        (mech.config.weapon_count, mech.config.ammunition_count) = (0, 0);
        mech.repair_levels = Some(lab::repair_levels(&mech.config));
    }
    career.inventory = stock;
    shell
}

fn open_lab(shell: &mut Shell, index: usize) {
    shell.select_tab(Tab::MechLab);
    shell.choose_lab_mech(index);
    assert_eq!(shell.screen, Screen::MechLab, "{:?}", shell.notice);
}

fn stores(shell: &Shell) -> &[Item] {
    &shell.career.as_ref().unwrap().inventory
}

fn damaged_and_intact(items: &[Item]) -> (usize, usize) {
    let damaged = items.iter().filter(|i| i.damaged).count();
    (damaged, items.len() - damaged)
}

fn in_both(test: impl Fn(Preset)) {
    for preset in [Preset::Classic, Preset::Enhanced] {
        test(preset);
    }
}

/// **A damaged part is not fitted**, into either Mech, before a save and a
/// load or after; the lab names the repair. Paid for at the store it fits,
/// and comes off intact at the value it had.
#[test]
fn a_damaged_part_is_refused_until_its_repair_is_paid_for() {
    in_both(|preset| {
        let mut shell = company(preset, vec![laser(true)]);
        for round in 0..2 {
            for mech in 0..2 {
                open_lab(&mut shell, mech);
                let before = shell.career.clone();
                shell.lab_place(0, 1);
                let why = shell.notice.clone().unwrap_or_default();
                assert!(
                    why.contains("damaged") && why.contains("Store"),
                    "{preset:?}: {why:?}"
                );
                shell.accept_mechlab();
                assert_eq!(shell.career, before, "{preset:?}, round {round}");
            }
            let file = SaveFile::new(
                shell.career.clone().unwrap(),
                shell.ruleset,
                shell.contract.clone(),
            );
            let bytes = mercs_campaign::save::encode(&file);
            shell.install(mercs_campaign::save::decode(&bytes).unwrap());
            shell.screen = Screen::Bridge;
            assert_eq!(stores(&shell), [laser(true)], "{preset:?}");
        }
        let balance = shell.career.as_ref().unwrap().balance;
        let key = shell.store_view().owned[0].key.clone();
        shell.transact_stock(StockAction::Repair, &key);
        let paid = balance - shell.career.as_ref().unwrap().balance;
        assert_eq!(paid, (laser(true).value as f32 * 0.15).trunc() as i32);
        open_lab(&mut shell, 0);
        shell.lab_place(0, 1);
        shell.accept_mechlab();
        assert!(stores(&shell).is_empty(), "{:?}", shell.notice);
        open_lab(&mut shell, 0);
        shell.lab_remove(1, 0);
        shell.accept_mechlab();
        assert_eq!(stores(&shell), [laser(false)], "{preset:?}");
    });
}

/// **Fitting an intact copy uses that copy**, whichever of the two the
/// stores list first: a weapon, a heat sink and both whole-Mech kits. The
/// damaged one is still there, damaged, after the fitted one comes off.
#[test]
fn fitting_an_intact_copy_never_uses_up_the_damaged_one() {
    in_both(|preset| {
        for (class, index) in [
            (ItemClass::Weapon, LASER),
            (ItemClass::Equipment, 1),
            (ItemClass::Equipment, 7),
            (ItemClass::Equipment, 8),
        ] {
            for damaged_first in [true, false] {
                let stock = [damaged_first, !damaged_first]
                    .map(|damaged| item(class, index, 10_000, damaged))
                    .to_vec();
                let mut shell = company(preset, stock);
                open_lab(&mut shell, 0);
                shell.lab_place(usize::from(damaged_first), 1);
                shell.accept_mechlab();
                assert_eq!(
                    damaged_and_intact(stores(&shell)),
                    (1, 0),
                    "{preset:?} {class:?} {index}: {:?}",
                    shell.notice
                );
                open_lab(&mut shell, 0);
                match index {
                    7 => shell.lab_ferro_fibrous(false),
                    8 => shell.lab_endo_steel(false),
                    _ => shell.lab_remove(1, 0),
                };
                shell.accept_mechlab();
                assert_eq!(
                    damaged_and_intact(stores(&shell)),
                    (1, 1),
                    "{preset:?} {class:?} {index}: {:?}",
                    shell.notice
                );
            }
        }
    });
}

/// A wreck whose laser, heat sink and jump jet are damaged and whose bin is
/// whole: every roll is 40, sections untouched.
fn battered() -> Recovery {
    Recovery {
        rolls: [40; 96],
        ..wreck("Battered")
    }
}

/// **A wreck stored as a Mech brings its damaged parts as damaged parts.**
/// They used to stay on it as if whole: the lab then took each off intact,
/// at the catalogue's value, for nothing. They go to the stores as TAKE
/// takes them, their slots are free, and the salvage screen says so.
#[test]
fn a_wreck_stored_whole_leaves_its_damaged_parts_damaged() {
    in_both(|preset| {
        let mut shell = returned(vec![battered()]);
        shell.set_rules_preset(preset);
        let mechs = shell.career.as_ref().unwrap().hangar.len();
        shell.open_salvage(&Wrecks);
        let View::Salvage(view) = shell.view(&Wrecks) else {
            panic!("not salvage")
        };
        assert_eq!((view.wrecks[0].parts, view.wrecks[0].damaged), (4, 3));
        shell.store_salvage();
        let told = shell.notice.clone().unwrap_or_default();
        assert!(told.contains("3 damaged parts"), "{preset:?}: {told:?}");
        shell.accept_salvage_leaving_the_rest();
        let career = shell.career.as_ref().unwrap();
        assert_eq!(career.hangar.len(), mechs + 1, "{:?}", shell.notice);
        assert_eq!(
            damaged_and_intact(&career.inventory),
            (3, 0),
            "{preset:?}: the parts it called damaged"
        );
        let mech = &career.hangar[mechs].config;
        assert!(mech.weapons.is_empty() && mech.jump == 0);
        assert_eq!(mech.base_cooling, 10);
        assert_eq!(mech.ammunition.len(), 1, "a whole bin stays on it");
        // Everything that still comes off the Mech was whole on the wreck.
        open_lab(&mut shell, mechs);
        for slot in 0..12 {
            shell.lab_remove(4, slot);
        }
        shell.accept_mechlab();
        assert_eq!(damaged_and_intact(stores(&shell)), (3, 1), "{preset:?}");
    });
}

/// **A Mech sold and bought back is as it was**: its worn section, its lost
/// part still to be repaired, and the damaged part in the stores.
#[test]
fn a_mech_sold_and_bought_back_is_not_repaired() {
    in_both(|preset| {
        let mut shell = company(preset, vec![laser(true)]);
        let career = shell.career.as_mut().unwrap();
        let worn = &mut career.hangar[1];
        let mut whole = worn.config.clone();
        whole.pieces[1].critical_slots[0] = 5601;
        worn.repair_config = Some(whole);
        worn.config.pieces[1].armor = 3;
        let before = worn.clone();
        shell.sell_mech(before.identity.unwrap());
        let market = &shell.contract.as_ref().unwrap().offered.mechs;
        let at = market.len() - 1;
        shell.buy_mech(at);
        let career = shell.career.as_ref().unwrap();
        let back = career.hangar.last().unwrap();
        assert_eq!(back.config, before.config, "{preset:?}");
        assert_eq!(back.repair_config, before.repair_config);
        assert_eq!(stores(&shell), [laser(true)]);
    });
}

/// **The bay's repair takes no damaged part from the stores** and hands
/// none back mended: with only a damaged laser to replace a lost one it is
/// refused, and the career is as it was.
#[test]
fn a_repair_neither_uses_nor_mends_a_damaged_part() {
    in_both(|preset| {
        let mut shell = company(preset, vec![laser(true)]);
        let career = shell.career.as_mut().unwrap();
        let mech = &mut career.hangar[0];
        let mut whole = mech.config.clone();
        whole.pieces[1].critical_slots[0] = 5601;
        whole.weapons.push(mercs_formats::mek::MekWeapon {
            equipment_code: 5601,
            weapon_class: LASER as u32,
            instance: 1,
            mount_metadata: u32::MAX,
        });
        mech.repair_config = Some(whole.clone());
        let before = shell.career.clone();
        let mut section = [false; 8];
        section[1] = true;
        assert!(lab::repair_commit(shell.career.as_mut().unwrap(), 0, &whole, section).is_err());
        assert_eq!(shell.career, before, "{preset:?}");
    });
}

/// **An intact part is worth what it cost after a fitting and a removal**:
/// a laser, and every piece of equipment a market sells
/// at the market's price. A ferro-fibrous kit came back worth 10,000 of its
/// 500,000. The original's figure stays where it is the higher (a single
/// sink's 50,000).
#[test]
fn an_intact_part_loses_no_value_by_being_fitted_and_taken_off() {
    let equipment = |index| {
        let value = mercs_campaign::catalog::market_equipment_value(index).unwrap();
        item(ItemClass::Equipment, index, value, false)
    };
    in_both(|preset| {
        for part in [laser(false)]
            .into_iter()
            .chain([1, 5, 6, 7, 8, 10].map(equipment))
        {
            let mut shell = company(preset, vec![part.clone()]);
            open_lab(&mut shell, 0);
            shell.lab_place(0, 1);
            shell.accept_mechlab();
            assert!(stores(&shell).is_empty(), "{part:?}: {:?}", shell.notice);
            open_lab(&mut shell, 0);
            match part.catalog_index {
                7 => shell.lab_ferro_fibrous(false),
                8 => shell.lab_endo_steel(false),
                _ => shell.lab_remove(1, 0),
            };
            shell.accept_mechlab();
            let [back] = stores(&shell) else {
                panic!("{part:?} did not come back: {:?}", shell.notice)
            };
            assert!(!back.damaged);
            assert!(back.value >= part.value, "{preset:?}: {part:?} is {back:?}");
            if part.catalog_index != 1 {
                assert_eq!(*back, part, "{preset:?}");
            }
        }
    });
}

/// **A wreck whose damaged parts the hold has no room for is not stored**,
/// and nothing changes; an undamaged one still is.
#[test]
fn a_wrecks_damaged_parts_need_room_in_the_hold() {
    let mut shell = returned(vec![battered(), wreck("Sound")]);
    const FULL: usize = mercs_campaign::career::DROPSHIP_CAPACITY_SLOTS as usize;
    let bin = item(ItemClass::Ammunition, 40, 100, false);
    shell.career.as_mut().unwrap().inventory = vec![bin; FULL];
    let mechs = shell.career.as_ref().unwrap().hangar.len();
    shell.open_salvage(&Wrecks);
    shell.store_salvage();
    let why = shell.notice.clone().unwrap_or_default();
    assert!(why.contains("damaged parts"), "{why:?}");
    shell.select_salvage(1);
    shell.store_salvage();
    shell.accept_salvage_leaving_the_rest();
    let career = shell.career.as_ref().unwrap();
    assert_eq!(
        (career.hangar.len(), career.inventory.len()),
        (mechs + 1, FULL)
    );
}
