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

/// The company with [`battered`] stored as its last Mech, still at the
/// salvage's end; the Mech's place in the hangar.
fn with_battered(preset: Preset) -> (Shell, usize) {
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
    assert_eq!(
        told, "Mech stored. 3 parts are damaged: repair them in the bay.",
        "{preset:?}"
    );
    shell.accept_salvage_leaving_the_rest();
    let career = shell.career.as_ref().unwrap();
    assert_eq!(career.hangar.len(), mechs + 1, "{:?}", shell.notice);
    (shell, mechs)
}

fn owned(shell: &Shell, index: usize) -> &Mech {
    &shell.career.as_ref().unwrap().hangar[index]
}

/// The laser, the sink and the jet of [`battered`], as the store prices them.
fn battered_parts() -> [Item; 3] {
    let value = |index| mercs_campaign::catalog::market_equipment_value(index).unwrap();
    let laser = mercs_campaign::catalog::SHELL_WEAPONS[21].purchase_value;
    [
        item(ItemClass::Weapon, 21, laser, true),
        item(ItemClass::Equipment, 1, value(1), true),
        item(ItemClass::Equipment, 6, value(6), true),
    ]
}

/// Every part of the Mech at `index` that comes off, taken off.
fn strip(shell: &mut Shell, index: usize) {
    open_lab(shell, index);
    for slot in 0..12 {
        shell.lab_remove(4, slot);
    }
    shell.accept_mechlab();
}

/// **A wreck stored as a Mech keeps its damaged parts, fitted and damaged**:
/// nothing goes to the stores, the lab, the bay and the loadout mark them,
/// and in flight they do nothing. A save and a load keep them so.
#[test]
fn a_wreck_stored_whole_keeps_its_damaged_parts_damaged() {
    in_both(|preset| {
        let (mut shell, at) = with_battered(preset);
        for round in ["stored", "saved and loaded"] {
            assert!(stores(&shell).is_empty(), "{preset:?} {round}");
            let mech = owned(&shell, at);
            assert_eq!(
                mech.fitted_damaged().collect::<Vec<_>>(),
                [2101, 8001, 8501],
                "{preset:?} {round}"
            );
            assert_eq!(mech.config.weapons.len(), 1);
            assert_eq!(mech.config.ammunition.len(), 1, "a whole bin stays whole");
            let flown = mech.flown_config();
            assert_eq!(flown.jump, mech.config.jump - 1);
            assert_eq!(flown.base_cooling, mech.config.base_cooling - 1);
            assert_eq!(flown.weapons.len(), 1, "it keeps its place in the list");
            let view = shell.repair_view(&Wrecks);
            assert_eq!(mech.damaged_weapons(), 1);
            assert!(view.mechs[at].damaged);
            open_lab(&mut shell, at);
            let lab = shell.mechlab_view(&Wrecks);
            let marked: Vec<usize> = lab.sections[4]
                .criticals
                .iter()
                .filter(|c| c.damaged)
                .map(|c| c.slot)
                .collect();
            assert_eq!(marked, [0, 1, 3, 4], "{preset:?} {round}");
            assert!(lab.weapons[0].damaged && lab.sections[4].damaged);
            let file = SaveFile::new(
                shell.career.clone().unwrap(),
                shell.ruleset,
                shell.contract.clone(),
            );
            let bytes = mercs_campaign::save::encode(&file);
            shell.install(mercs_campaign::save::decode(&bytes).unwrap());
            shell.screen = Screen::Bridge;
        }
    });
}

/// **The bay mends them where they are**, for the store's price of the same
/// repairs and nothing for the lab: each listed with its price, by its
/// section or with everything else; after it they come off intact.
#[test]
fn the_bay_repairs_a_damaged_part_on_the_mech() {
    in_both(|preset| {
        for all in [false, true] {
            let (mut shell, at) = with_battered(preset);
            shell.career.as_mut().unwrap().balance = 10_000_000;
            shell.screen = Screen::Bridge;
            shell.select_mech(at);
            shell.select_tab(Tab::Repair);
            let view = shell.repair_view(&Wrecks);
            let price: i32 = battered_parts().iter().map(|i| i.value * 15 / 100).sum();
            assert_eq!(view.this_mech.charge, price, "{preset:?}");
            assert_eq!(view.mechs[at].repair_cost, price);
            let listed = view.parts.iter().filter(|p| p.label.contains("Damaged"));
            assert_eq!(listed.map(|p| p.charge).sum::<i32>(), price);
            assert!(view.sections[4].damaged && view.sections[4].charge == price);
            let balance = shell.career.as_ref().unwrap().balance;
            if all {
                shell.repair_scope(RepairScope::All, &Wrecks);
            } else {
                shell.queue_repair_section(4, true);
                shell.commit_repairs(&Wrecks);
            }
            let paid = balance - shell.career.as_ref().unwrap().balance;
            assert_eq!(paid, price, "{preset:?}: {:?}", shell.notice);
            let mech = owned(&shell, at);
            assert!(mech.damaged_parts.is_empty());
            assert_eq!(mech.flown_config(), mech.config);
            assert!(!shell.repair_view(&Wrecks).this_mech.available());
            strip(&mut shell, at);
            assert_eq!(damaged_and_intact(stores(&shell)), (0, 4), "{preset:?}");
        }
    });
}

/// **Taken off, a damaged part is a damaged item**, with a store's repair
/// ahead of it: by the lab a part at a time, by a swap for an intact one,
/// and by a wreck pile it is left on and taken back or stripped from.
#[test]
fn a_damaged_part_comes_off_damaged_by_every_way() {
    in_both(|preset| {
        let (mut shell, at) = with_battered(preset);
        shell.career.as_mut().unwrap().balance = 10_000_000;
        strip(&mut shell, at);
        let off: Vec<Item> = stores(&shell)
            .iter()
            .filter(|i| i.damaged)
            .cloned()
            .collect();
        assert_eq!(off, battered_parts(), "{preset:?}: {:?}", shell.notice);
        assert!(owned(&shell, at).damaged_parts.is_empty());
        // And none goes back on.
        open_lab(&mut shell, at);
        let laser = stores(&shell).iter().position(|i| i.damaged).unwrap();
        shell.lab_place(laser, 4);
        assert!(shell.lab_edits().is_empty());

        // An intact one in its place, under the same code: that one is whole.
        let (mut shell, at) = with_battered(preset);
        let career = shell.career.as_mut().unwrap();
        career.balance = 10_000_000;
        career.inventory = vec![Item {
            damaged: false,
            ..battered_parts()[0].clone()
        }];
        open_lab(&mut shell, at);
        shell.lab_remove(4, 0);
        shell.lab_place(0, 4);
        shell.accept_mechlab();
        assert_eq!(stores(&shell), [battered_parts()[0].clone()], "{preset:?}");
        assert_eq!(owned(&shell, at).damaged_weapons(), 0);

        // Back on the pile: its parts are damaged there, and still are on
        // the Mech stored from it again.
        let (shell, at) = with_battered(preset);
        let mut session = mercs_campaign::salvage::SalvageSession::new(
            shell.career.as_ref().unwrap(),
            &[],
            &Wrecks,
        );
        session.leave_mech(at).unwrap();
        assert_eq!(session.candidates[0].damaged_parts().count(), 3);
        let mut taken = session.clone();
        taken.take(0, 2101).unwrap();
        assert_eq!(taken.working.inventory, [battered_parts()[0].clone()]);
        assert_eq!(taken.store(0), Ok(2), "the sink and the jet are left");
        assert_eq!(session.store(0), Ok(3), "{preset:?}");
        assert_eq!(session.working.hangar[at].damaged_parts.len(), 3);
    });
}

/// **Selling the Mech whole is no way round**: a damaged part counts for 15 %
/// of an intact one, and the Mech bought back has it damaged still, before a
/// save of the market and after.
#[test]
fn a_mech_sold_whole_is_paid_for_its_damaged_parts_as_damaged() {
    in_both(|preset| {
        let (mut shell, at) = with_battered(preset);
        let hurt = owned(&shell, at).clone();
        let whole = Mech {
            damaged_parts: Default::default(),
            ..hurt.clone()
        };
        let laser = battered_parts()[0].value;
        let less = lab::valuation(&whole, 3050) - lab::valuation(&hurt, 3050);
        assert!(less >= laser - laser * 15 / 100, "{preset:?}: {less}");
        shell.career.as_mut().unwrap().balance = 100_000_000;
        shell.sell_mech(hurt.identity.unwrap());
        let file = SaveFile::new(
            shell.career.clone().unwrap(),
            shell.ruleset,
            shell.contract.clone(),
        );
        let bytes = mercs_campaign::save::encode(&file);
        shell.install(mercs_campaign::save::decode(&bytes).unwrap());
        shell.screen = Screen::Bridge;
        let market = &shell.contract.as_ref().unwrap().offered.mechs;
        shell.buy_mech(market.len() - 1);
        let back = shell.career.as_ref().unwrap().hangar.last().unwrap();
        assert_eq!(back.damaged_parts, hurt.damaged_parts, "{preset:?}");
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

/// **A wreck is stored whatever its damaged parts**: they stay on it, so a
/// full hold is no reason to leave it.
#[test]
fn a_wrecks_damaged_parts_need_no_room_in_the_hold() {
    let mut shell = returned(vec![battered()]);
    let bin = item(ItemClass::Ammunition, 40, 100, false);
    let full = mercs_campaign::salvage::HOLD_CAPACITY as usize;
    shell.career.as_mut().unwrap().inventory = vec![bin; full];
    let mechs = shell.career.as_ref().unwrap().hangar.len();
    shell.open_salvage(&Wrecks);
    shell.store_salvage();
    shell.accept_salvage_leaving_the_rest();
    let career = shell.career.as_ref().unwrap();
    assert_eq!(
        (career.hangar.len(), career.inventory.len()),
        (mechs + 1, full)
    );
}

/// **The launch page warns of damaged weapons and launches all the same**:
/// the player's own Mech without its name, a lance mate's with it.
#[test]
fn the_launch_page_warns_of_damaged_weapons() {
    let mut shell = fixture();
    let career = shell.career.as_mut().unwrap();
    let mech = &mut career.hangar[0];
    mech.config = Wrecks.mek("").unwrap();
    mech.config.pieces[1].critical_slots[..2].copy_from_slice(&[5601, 5602]);
    let hurt = |shell: &mut Shell, codes: &[u16]| {
        let career = shell.career.as_mut().unwrap();
        career.hangar[0].damaged_parts = codes.iter().copied().collect();
        damaged_weapons_told(career)
    };
    assert!(hurt(&mut shell, &[]).is_empty());
    assert_eq!(
        hurt(&mut shell, &[5601]),
        ["1 weapon is damaged and will not fire."]
    );
    assert_eq!(
        hurt(&mut shell, &[5601, 5602, 8001]),
        ["2 weapons are damaged and will not fire."],
        "and no mark of a part that is not fitted"
    );
}

/// **A co-op player's record carries them**: his lab marks them, and what he
/// takes off is damaged in the company's stores.
#[test]
fn a_co_op_players_damaged_part_comes_off_damaged() {
    use mercs_campaign::coop as rules;
    in_both(|preset| {
        let (mut shell, at) = with_battered(preset);
        let career = shell.career.as_mut().unwrap();
        career.balance = 10_000_000;
        rules::admit(career, [1; 32], "Natasha").unwrap();
        let mech = career.hangar[at].identity.unwrap();
        rules::assign(career, &[1; 32], mech).unwrap();
        rules::set_allowance(career, &[1; 32], rules::Allowance::Unlimited).unwrap();
        let (m, i) = mercs_campaign::save::encode_coop_mech(&career.hangar[at], &[]);
        let (his, _) = mercs_campaign::save::decode_coop_mech(&m, &i).unwrap();
        assert_eq!(his, career.hangar[at], "{preset:?}");
        let store = SaveStore::new(std::env::temp_dir().join("mercs-coop-lab-damaged-test"));
        let mut lab_shell = Shell::coop_lab(store, "Company", 0, his, Vec::new(), None);
        lab_shell.career.as_mut().unwrap().balance = 10_000_000;
        assert!(lab_shell.mechlab_view(&Wrecks).weapons[0].damaged);
        lab_shell.lab_remove(4, 0);
        lab_shell.accept_mechlab();
        let sent = lab_shell.take_coop_refit().expect("sent");
        rules::judge_refit(shell.career.as_mut().unwrap(), &[1; 32], &sent).unwrap();
        assert_eq!(stores(&shell), [battered_parts()[0].clone()]);
        assert_eq!(owned(&shell, at).damaged_parts.len(), 2);
    });
}
