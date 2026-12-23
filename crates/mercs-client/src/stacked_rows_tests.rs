// **Copies of an item as one row, and the AMMO tab, as drawn**: the
// Mechlab's inventory, the store and the salvage company's stores, on the
// desktop and on the touch frame; included beside `controller_traps_tests.rs`,
// whose `Rig` it uses.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release stacked_rows -- --ignored --test-threads=1 --nocapture
// ```

/// The weapon table's row of `name`, as an inventory's catalogue index.
fn catalogue_row(name: &str) -> i32 {
    mercs_campaign::catalog::SHELL_WEAPONS
        .iter()
        .position(|row| row.name == name)
        .unwrap_or_else(|| panic!("no {name} in the weapon table")) as i32
}

/// The store's review career with an inventory of copies: four tons of
/// Arrow IV, three double heat sinks (one bought, so carrying a market
/// record's handle; two taken off a Mech, without), two medium lasers and a
/// damaged one, and two tons each of LRM 20 and AC/10 ammunition with their
/// weapons.
fn stock_copies(shell: &mut Shell) {
    use mercs_campaign::career::{Item, ItemClass};
    let item = |class, catalog_index, value, installed, damaged| Item {
        class,
        catalog_index,
        value,
        installed,
        damaged,
    };
    let ammo = |name| {
        item(
            ItemClass::Ammunition,
            catalogue_row(name),
            20_000,
            None,
            false,
        )
    };
    let weapon = |name, damaged| {
        item(
            ItemClass::Weapon,
            catalogue_row(name),
            40_000,
            None,
            damaged,
        )
    };
    let sink = |handle| item(ItemClass::Equipment, 2, 10_000, handle, false);
    // The copies stand apart, as they come: bought, salvaged, taken off.
    shell.career.as_mut().unwrap().inventory = vec![
        ammo("aiarrow"),
        weapon("aimlas", false),
        sink(Some(80)),
        ammo("ailrm20"),
        ammo("aiarrow"),
        weapon("aiac10", false),
        weapon("aimlas", true),
        sink(None),
        ammo("aiac10"),
        weapon("ailrm20", false),
        ammo("aiarrow"),
        weapon("aimlas", false),
        ammo("ailrm20"),
        sink(None),
        ammo("aiac10"),
        ammo("aiarrow"),
    ];
}

/// The rows of the list the lab shows whose words are `label`: how many,
/// and what else each one's line says.
fn lab_rows(rig: &Rig, seen: &Look, label: &str) -> Vec<String> {
    let right = if rig.touch() {
        seen.screen.right()
    } else {
        seen.screen.width() * 600.0 / 1920.0
    };
    seen.texts
        .iter()
        .filter(|t| t.text == label && t.rect.right() < right)
        .filter(|t| t.clip.intersects(t.rect))
        .map(|t| {
            seen.texts
                .iter()
                .filter(|o| o.rect.right() < right && o.text != label && o.text != "FIT")
                .filter(|o| (o.rect.center().y - t.rect.center().y).abs() < 9.0)
                .map(|o| o.text.trim().to_owned())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

/// The lab open on a section with free slots, its inventory in view.
fn lab_with_copies<'a>(archive: &'a Archive, display: Display, tag: &str) -> Rig<'a> {
    let mut rig = Rig::new(archive, display, tag);
    stock_copies(&mut rig.shell);
    rig.lab();
    let view = rig.view();
    let roomy = view
        .sections
        .iter()
        .max_by_key(|s| {
            s.criticals
                .iter()
                .filter(|c| c.active && c.code == 0)
                .count()
        })
        .unwrap()
        .index;
    rig.shell.select_lab_section(roomy);
    if rig.touch() {
        rig.touch_step(1);
    }
    rig.settled();
    rig
}

/// Whether a pad's steps from any of the tabs reach the one saying `words`.
fn tab_by_pad(rig: &mut Rig, from: &str, words: &str) -> bool {
    let Some(start) = rig.stop_of(from, true) else {
        return false;
    };
    rig.put_focus(start);
    (0..10).any(|_| {
        let seen = rig.pad(&[MenuNav::Right]);
        on(&seen.focus, words)
    })
}

/// **The Mechlab's copies are one row, and FIT takes one of them.** Four
/// tons of Arrow IV are one row with its count; A on its FIT fits one and
/// leaves the ring on it while any is left, then on the row that took its
/// place; discarding the work gives all four back. The damaged laser is a
/// row of its own and says so.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn stacked_rows_the_labs_copies_are_one_row() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in DISPLAYS {
        let mut rig = lab_with_copies(&archive, display, "stacked");
        let name = rig.name.clone();
        let mut check = |ok: bool, why: String| {
            println!("stacked: {} {why}", if ok { "ok  " } else { "FAIL" });
            if !ok {
                failures.push(why);
            }
        };
        let label = "Arrow IV ammo";
        for left in (1..=4).rev() {
            let seen = rig.settled();
            let rows = lab_rows(&rig, &seen, label);
            let count = if left > 1 {
                format!("× {left}")
            } else {
                String::new()
            };
            check(
                rows.len() == 1 && rows[0] == count,
                format!("{name}: {left} left: the {label} rows say {rows:?}"),
            );
            let Some(item) = rig
                .view()
                .inventory
                .iter()
                .find(|i| i.label == label)
                .cloned()
            else {
                check(
                    false,
                    format!("{name}: {left} left: no {label} in the inventory"),
                );
                break;
            };
            let Some(stop) = rig.fit_stop(&item) else {
                check(false, format!("{name}: {left} left: no FIT on it"));
                break;
            };
            if left == 4 {
                rig.put_focus(stop);
            } else {
                check(
                    rig.focus() == Some(stop),
                    format!("{name}: {left} left: the ring is on its FIT"),
                );
            }
            let before = rig.shell.lab_edits().len();
            rig.pad(&[MenuNav::Accept]);
            check(
                rig.shell.lab_edits().len() == before + 1,
                format!("{name}: A fits one: {:?}", rig.shell.notice),
            );
        }
        let seen = rig.settled();
        check(
            lab_rows(&rig, &seen, label).is_empty() && rig.focus().is_some(),
            format!("{name}: none left, and the ring is on {:?}", seen.focus),
        );
        rig.shell.discard_mechlab();
        rig.lab();
        let seen = rig.settled();
        let rows = lab_rows(&rig, &seen, label);
        check(rows == ["× 4"], format!("{name}: discarded: {rows:?}"));
        let sinks = lab_rows(&rig, &seen, "Double heat sink");
        let drawn: Vec<_> = rig
            .view()
            .inventory
            .iter()
            .filter(|i| i.label == "Double heat sink" || i.label == "Medium laser")
            .map(|i| (i.label.clone(), i.detail.clone()))
            .collect();
        check(
            drawn.len() == 3 && drawn.iter().filter(|d| d.1.contains("Damaged")).count() == 1,
            format!("{name}: the sinks' and the lasers' rows {drawn:?}; drawn {sinks:?}"),
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **AMMO has its tab in the Mechlab and the store**, a pad's steps along
/// the tabs reach it, it shows ammunition alone, and the weapons' tabs show
/// none. The tabs are whole on the screen at each size.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn stacked_rows_ammunition_has_its_tab() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in DISPLAYS {
        let mut rig = lab_with_copies(&archive, display, "ammo-tab");
        let name = rig.name.clone();
        let mut check = |ok: bool, why: String| {
            println!("ammo-tab: {} {why}", if ok { "ok  " } else { "FAIL" });
            if !ok {
                failures.push(why);
            }
        };
        let labels = [
            "Arrow IV ammo",
            "LRM 20 ammo",
            "AC/10 ammo",
            "LRM 20",
            "AC/10",
        ];
        let shown = |rig: &Rig, seen: &Look| -> Vec<&str> {
            labels
                .into_iter()
                .filter(|label| !lab_rows(rig, seen, label).is_empty())
                .collect()
        };
        // The lab: each tab pressed, and what it lists.
        let tabs: [(&str, &str, &[&str]); 3] = [
            ("Missiles", "CATEGORY: MISSILES", &["LRM 20"]),
            ("Ballistics", "CATEGORY: BALLISTICS", &["AC/10"]),
            ("Ammo", "CATEGORY: AMMO", &labels[..3]),
        ];
        for (tab, chip, wanted) in tabs {
            if rig.touch() {
                // The chip cycles: pressed until it says the category.
                let at = (0..8).find(|_| {
                    let seen = rig.settled();
                    if seen.lowest(chip).is_some() {
                        return true;
                    }
                    let on = seen
                        .texts
                        .iter()
                        .find(|t| t.text.starts_with("CATEGORY: "))
                        .map(|t| t.rect.center());
                    rig.click_at(on.expect("the category chip"));
                    false
                });
                check(
                    at.is_some(),
                    format!("{name}: the lab's chip never says {chip}"),
                );
            } else {
                check(
                    tab == "Missiles" || tab_by_pad(&mut rig, "Missiles", tab),
                    format!("{name}: a pad reaches the lab's {tab}"),
                );
                let seen = rig.settled();
                let at = seen
                    .texts
                    .iter()
                    .find(|t| t.text == tab && t.clip.contains_rect(t.rect))
                    .map(|t| t.rect);
                let Some(at) = at else {
                    check(false, format!("{name}: no {tab} tab whole in the lab"));
                    continue;
                };
                rig.click_at(at.center());
            }
            let seen = rig.settled();
            let rows = shown(&rig, &seen);
            check(
                rows == wanted,
                format!("{name}: the lab's {tab} lists {rows:?}"),
            );
        }
        // The store.
        let mut rig = Rig::new(&archive, display, "ammo-store");
        stock_copies(&mut rig.shell);
        rig.settled();
        if !rig.touch() {
            check(
                tab_by_pad(&mut rig, "ALL", "AMMO"),
                format!("{name}: a pad reaches the store's AMMO"),
            );
        }
        for filter in StockFilter::ALL {
            rig.shell.filter_stock(String::new(), filter);
            let view = rig.shell.store_view();
            let ammo = |lines: &[StockLine]| {
                lines
                    .iter()
                    .filter(|l| l.key.item.class == mercs_campaign::career::ItemClass::Ammunition)
                    .count()
            };
            let (all, rounds) = (
                view.owned.len() + view.offered.len(),
                ammo(&view.owned) + ammo(&view.offered),
            );
            let ok = match filter {
                StockFilter::All => rounds > 0 && rounds < all,
                StockFilter::Ammunition => rounds > 0 && rounds == all,
                _ => rounds == 0,
            };
            check(
                ok,
                format!(
                    "{name}: the store's {}: {rounds} of {all} rows are ammunition",
                    filter.label()
                ),
            );
        }
        // Copies that differ in nothing the player sees are one row there.
        rig.shell.filter_stock(String::new(), StockFilter::All);
        let sinks: Vec<_> = rig
            .shell
            .store_view()
            .owned
            .iter()
            .filter(|l| l.label == "Double heat sink")
            .map(|l| l.quantity)
            .collect();
        check(
            sinks == [3],
            format!("{name}: the store's double heat sinks {sinks:?}"),
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **The pictures**: the Mechlab's inventory and the store's with copies,
/// on ALL, on the missiles' tab and on AMMO, at each size, into
/// `MERCS_TRAPS_STILLS`.
#[test]
#[ignore = "needs original MW2.PRJ and MERCS_TRAPS_STILLS"]
fn stacked_rows_stills() {
    if std::env::var_os("MERCS_TRAPS_STILLS").is_none() {
        return;
    }
    let archive = archive();
    for display in DISPLAYS {
        for tab in ["All", "Missiles", "Ammo"] {
            let mut rig = lab_with_copies(&archive, display, "stacked-stills");
            for _ in 0..8 {
                let seen = rig.settled();
                let on = if rig.touch() {
                    let chip = format!("CATEGORY: {}", tab.to_uppercase());
                    if seen.lowest(&chip).is_some() {
                        break;
                    }
                    seen.texts.iter().find(|t| t.text.starts_with("CATEGORY: "))
                } else {
                    seen.texts.iter().find(|t| t.text == tab)
                };
                let Some(at) = on.map(|t| t.rect.center()) else {
                    break;
                };
                rig.click_at(at);
                if !rig.touch() {
                    break;
                }
            }
            let seen = rig.settled();
            rig.still(
                &seen,
                &format!("lab-{}-{}", tab.to_lowercase(), display.name()),
            );
        }
        for filter in [
            StockFilter::All,
            StockFilter::Missile,
            StockFilter::Ammunition,
        ] {
            let mut rig = Rig::new(&archive, display, "stacked-store-stills");
            stock_copies(&mut rig.shell);
            rig.shell.filter_stock(String::new(), filter);
            if rig.touch()
                && let Some(at) = rig.settled().lowest("OWNED").map(|r| r.center())
            {
                rig.click_at(at);
            }
            let seen = rig.settled();
            rig.still(
                &seen,
                &format!("store-{}-{}", filter.label().to_lowercase(), display.name()),
            );
        }
    }
}
