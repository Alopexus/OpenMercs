// **BUY FIVE, SELL FIVE and the details, as drawn**, and the store's
// stills; included beside `store_screen_tests.rs`, whose helpers they use.

/// The pointer's press on the control showing `label`, or the pad's: from
/// the stop it stands on, every stop its steps reach is tried (up, down,
/// left and right from each) until one shows `label`, and A presses it.
/// The look after the press.
fn press_control(
    host: &mut crate::ui::UiHost,
    size: (u32, u32),
    shell: &mut Shell,
    archive: &Archive,
    input: Input,
    label: &str,
) -> Result<Look, String> {
    let seen = look(host, size, shell, archive);
    if input == Input::Pointer {
        let at = seen
            .lowest(label)
            .ok_or_else(|| format!("no {label} drawn"))?;
        return Ok(click(host, size, shell, archive, at.center()));
    }
    let focused = |host: &crate::ui::UiHost| host.context().memory(egui::Memory::focused);
    if focused(host).is_none() {
        host.push_pad_step(MenuNav::Down);
        look(host, size, shell, archive);
    }
    let mut waiting: std::collections::VecDeque<egui::Id> = focused(host).into_iter().collect();
    let mut tried = Vec::new();
    while let Some(id) = waiting.pop_front() {
        if tried.contains(&id) {
            continue;
        }
        tried.push(id);
        for nav in [MenuNav::Right, MenuNav::Down, MenuNav::Left, MenuNav::Up] {
            host.context().memory_mut(|m| m.request_focus(id));
            look(host, size, shell, archive);
            host.push_pad_step(nav);
            let seen = look(host, size, shell, archive);
            if on(&seen.focus, label) {
                host.push_pad_step(MenuNav::Accept);
                return Ok(look(host, size, shell, archive));
            }
            if let Some(next) = focused(host)
                && !tried.contains(&next)
            {
                waiting.push_back(next);
            }
        }
    }
    Err(format!(
        "the pad never reached {label} among its {} stops",
        tried.len()
    ))
}

/// How many of `item` the career owns.
fn owned_count(shell: &Shell, item: &mercs_campaign::career::Item) -> usize {
    shell
        .career
        .as_ref()
        .unwrap()
        .inventory
        .iter()
        .filter(|i| *i == item)
        .count()
}

/// Four more medium lasers on the review market's four, so BUY FIVE leaves
/// some of its row.
fn more_lasers(shell: &mut Shell) {
    let items = &mut shell.contract.as_mut().unwrap().offered.items;
    let laser = items
        .iter()
        .find(|i| i.class == mercs_campaign::career::ItemClass::Weapon && i.catalog_index == 56)
        .expect("a medium laser on offer")
        .clone();
    items.extend(std::iter::repeat_n(laser, 4));
}

/// The market's most plentiful weapon whose name no other row shares.
fn plentiful_weapon(view: &StoreView) -> StockLine {
    view.offered
        .iter()
        .filter(|l| l.key.item.class == mercs_campaign::career::ItemClass::Weapon)
        .filter(|l| view.offered.iter().filter(|o| o.label == l.label).count() == 1)
        .max_by_key(|l| l.quantity)
        .cloned()
        .expect("a weapon on offer")
}

/// **BUY FIVE, SELL FIVE and the details, as drawn**: on each display, by
/// the pointer and by a pad, the selected weapon's details are on screen
/// (each name and figure of its line), BUY FIVE buys as many as its quote
/// says at the single price with the row still selected, and SELL FIVE
/// sells them back. In Mercenary mode both are refused and change nothing.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn buy_five_sell_five_and_the_details_on_the_drawn_store() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in DISPLAYS {
        for input in [Input::Pointer, Input::Pad] {
            let name = format!("{} {input:?}", display.name());
            let (mut shell, root) =
                store_shell(&archive, &format!("five-{}-{input:?}", display.name()));
            let (mut host, size) = display.host();
            more_lasers(&mut shell);
            let line = plentiful_weapon(&shell.store_view());
            shell.select_stock(true, line.key.clone());
            let seen = look(&mut host, size, &mut shell, &archive);
            // The desktop's panels end above its bottom bar (80 high), and
            // cover nothing of it.
            if display != Display::Touch {
                for panel in ["store-offered", "store-owned"] {
                    let area = host
                        .context()
                        .memory(|m| m.area_rect(egui::Id::new(panel)))
                        .expect("the panel's area");
                    println!("store: {name}: {panel} ends at {:.0}", area.bottom());
                    if area.bottom() > seen.screen.bottom() - 80.0 {
                        failures.push(format!("{name}: {panel} ends at {}", area.bottom()));
                    }
                }
                for words in ["BUY ONE", "BUY FIVE", "SELL ONE", "SELL FIVE", "REPAIR ONE"] {
                    let low = seen.lowest(words).map(|r| r.bottom());
                    if low.is_none_or(|low| low > seen.screen.bottom() - 80.0) {
                        failures.push(format!("{name}: {words} ends at {low:?}, under the bar"));
                    }
                }
            }
            if line.facts.is_empty() {
                failures.push(format!("{name}: {} has no details", line.label));
            }
            for (fact, figure) in &line.facts {
                for words in [*fact, figure.as_str()] {
                    let shown = seen.texts.iter().any(|t| {
                        t.text == words
                            && t.clip.contains_rect(t.rect)
                            && seen.screen.contains_rect(t.rect)
                    });
                    if !shown {
                        failures.push(format!(
                            "{name}: {}'s {fact} ({words}) is not on screen",
                            line.label
                        ));
                    }
                }
            }
            let quote = |shell: &Shell, action| {
                shell
                    .store_view()
                    .quotes
                    .into_iter()
                    .find(|q| q.action == action)
                    .expect("a quote")
            };
            let bought = mercs_campaign::career::Item {
                damaged: false,
                ..line.key.item.clone()
            };
            let buy = quote(&shell, StockAction::Buy);
            let (had, funds) = (
                owned_count(&shell, &bought),
                shell.career.as_ref().unwrap().balance,
            );
            if let Err(why) =
                press_control(&mut host, size, &mut shell, &archive, input, "BUY FIVE")
            {
                failures.push(format!("{name}: {why}"));
                continue;
            }
            let after = look(&mut host, size, &mut shell, &archive);
            let left = format!("{}  × {}", line.label, line.quantity - buy.many);
            if after.row(&left, false, display == Display::Touch).is_none() {
                failures.push(format!("{name}: after BUY FIVE {left} is not in view"));
            }
            let shown = after.notice.clone();
            let said = shown.as_deref().unwrap_or_default();
            if !after.texts.iter().any(|t| {
                !said.is_empty()
                    && t.text == said
                    && t.clip.contains_rect(t.rect)
                    && after.screen.contains_rect(t.rect)
            }) {
                failures.push(format!("{name}: the notice {said:?} is not on screen"));
            }
            let got = owned_count(&shell, &bought) - had;
            let paid = shell.career.as_ref().unwrap().balance - funds;
            println!(
                "store: {name}: BUY FIVE on {} (x {}): bought {got}, funds {paid:+}, quote {} for {:+}; notice {:?}",
                line.label, line.quantity, buy.many, buy.many_delta, shown
            );
            if got != buy.many.min(line.quantity) || got == 0 || paid != buy.many_delta {
                failures.push(format!(
                    "{name}: BUY FIVE bought {got} for {paid}, its quote {} for {}",
                    buy.many, buy.many_delta
                ));
            }
            if paid != -(got as i32) * line.value {
                failures.push(format!(
                    "{name}: BUY FIVE paid {paid}, not {got} at {}",
                    line.value
                ));
            }
            let kept = shell.store_view().offered_selection.map(|k| k.item);
            if got < line.quantity && kept.as_ref() != Some(&line.key.item) {
                failures.push(format!("{name}: after BUY FIVE {kept:?} is selected"));
            }
            // SELL FIVE sells them back.
            if display == Display::Touch {
                let Some(at) = look(&mut host, size, &mut shell, &archive).lowest("OWNED") else {
                    failures.push(format!("{name}: no OWNED"));
                    continue;
                };
                click(&mut host, size, &mut shell, &archive, at.center());
            }
            let row = shell
                .store_view()
                .owned
                .into_iter()
                .find(|l| l.key.item == bought)
                .expect("the bought row");
            shell.select_stock(false, row.key.clone());
            let sell = quote(&shell, StockAction::Sell);
            // Every copy, a damaged duplicate (sold first) with the rest.
            let copies = |shell: &Shell| {
                let damaged = mercs_campaign::career::Item {
                    damaged: true,
                    ..bought.clone()
                };
                owned_count(shell, &bought) + owned_count(shell, &damaged)
            };
            let before = copies(&shell);
            if let Err(why) =
                press_control(&mut host, size, &mut shell, &archive, input, "SELL FIVE")
            {
                failures.push(format!("{name}: {why}"));
                continue;
            }
            let shown = look(&mut host, size, &mut shell, &archive).notice;
            let sold = before - copies(&shell);
            println!(
                "store: {name}: SELL FIVE: sold {sold} of {before}, quote {} for {:+}; notice {:?}",
                sell.many, sell.many_delta, shown
            );
            if sold != sell.many || sold == 0 {
                failures.push(format!(
                    "{name}: SELL FIVE sold {sold}, its quote {}",
                    sell.many
                ));
            }
            // Mercenary mode: refused, nothing a transaction moves changes
            // (the funds, the inventory, the market).
            shell.career.as_mut().unwrap().mode = mercs_campaign::career::Mode::Mercenary;
            look(&mut host, size, &mut shell, &archive);
            let stock = |shell: &Shell| {
                let career = shell.career.as_ref().unwrap();
                (
                    career.balance,
                    career.inventory.clone(),
                    shell.contract.as_ref().map(|c| c.offered.items.clone()),
                )
            };
            let before = stock(&shell);
            for label in ["SELL FIVE", "BUY FIVE"] {
                if label == "BUY FIVE" && display == Display::Touch {
                    if let Some(at) =
                        look(&mut host, size, &mut shell, &archive).lowest("CONTRACT STOCK")
                    {
                        click(&mut host, size, &mut shell, &archive, at.center());
                    }
                }
                let _ = press_control(&mut host, size, &mut shell, &archive, Input::Pointer, label);
                if stock(&shell) != before {
                    failures.push(format!(
                        "{name}: {label} acted in Mercenary mode: funds {} to {}",
                        before.0,
                        stock(&shell).0
                    ));
                }
            }
            let _ = std::fs::remove_dir_all(&root);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// **The pictures**: the store with a weapon selected (its details shown)
/// and after BUY FIVE, at each size, into
/// `MERCS_RENDER_OUT/store-screens/<label>/` (`MERCS_STORE_STILLS_LABEL`,
/// else `now`); and the details of a missile launcher, an autocannon and its
/// ammunition where the market offers them.
#[test]
#[ignore = "needs original MW2.PRJ and MERCS_RENDER_OUT"]
fn store_screen_stills() {
    let archive = archive();
    let label = std::env::var("MERCS_STORE_STILLS_LABEL").unwrap_or_else(|_| "now".to_owned());
    let out =
        std::path::PathBuf::from(std::env::var_os("MERCS_RENDER_OUT").expect("MERCS_RENDER_OUT"))
            .join("store-screens")
            .join(label);
    std::fs::create_dir_all(&out).unwrap();
    let write = |seen: Look, size: (u32, u32), name: String| {
        let mut frame = Framebuffer::new(size.0, size.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        seen.paint.unwrap().paint(&mut frame);
        let path = out.join(format!("{name}.png"));
        std::fs::write(
            &path,
            mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
        )
        .unwrap();
        println!("store-screens: wrote {}", path.display());
    };
    for display in DISPLAYS {
        let (mut shell, root) = store_shell(&archive, &format!("stills-{}", display.name()));
        let (mut host, size) = display.host();
        more_lasers(&mut shell);
        let view = shell.store_view();
        for line in &view.offered {
            println!(
                "store-screens: {} offers {} x {} ({:?} {}) {:?}",
                display.name(),
                line.label,
                line.quantity,
                line.key.item.class,
                line.key.item.catalog_index,
                line.facts
            );
        }
        let laser = plentiful_weapon(&view);
        shell.select_stock(true, laser.key.clone());
        let seen = look(&mut host, size, &mut shell, &archive);
        write(seen, size, format!("{}-selected", display.name()));
        if press_control(
            &mut host,
            size,
            &mut shell,
            &archive,
            Input::Pointer,
            "BUY FIVE",
        )
        .is_ok()
        {
            let seen = look(&mut host, size, &mut shell, &archive);
            write(seen, size, format!("{}-after-buy-five", display.name()));
        }
        use mercs_campaign::career::ItemClass::{Ammunition, Weapon};
        use mercs_shell::shell::LabCategory::{Ballistic, Missile};
        for (family, class, category) in [
            ("missile", Weapon, Missile),
            ("ballistic", Weapon, Ballistic),
            ("ammunition", Ammunition, Ballistic),
        ] {
            // An autocannon for the ballistic two, where there is one.
            let offered = shell.store_view().offered;
            let fits = |l: &&StockLine| l.key.item.class == class && l.category == category;
            let Some(line) = offered
                .iter()
                .filter(fits)
                .find(|l| l.label.contains("AC/"))
                .or_else(|| offered.iter().find(fits))
            else {
                println!("store-screens: no {family} on offer");
                continue;
            };
            shell.select_stock(true, line.key.clone());
            let mut seen = look(&mut host, size, &mut shell, &archive);
            // The list scrolls to the selection over several passes.
            for _ in 0..40 {
                seen = look(&mut host, size, &mut shell, &archive);
            }
            write(seen, size, format!("{}-{family}", display.name()));
        }
        // BUY FIVE with fewer than five on offer: as many as there are.
        let few = shell.store_view().offered.into_iter().find(|l| {
            l.key.item.class == Weapon && l.category == Ballistic && (2..5).contains(&l.quantity)
        });
        shell.select_stock(true, few.expect("a weapon with a few on offer").key);
        if press_control(
            &mut host,
            size,
            &mut shell,
            &archive,
            Input::Pointer,
            "BUY FIVE",
        )
        .is_ok()
        {
            let seen = look(&mut host, size, &mut shell, &archive);
            write(seen, size, format!("{}-fewer-than-five", display.name()));
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
