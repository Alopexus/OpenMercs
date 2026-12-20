// **Button pictures in the shell** (ADR 0303), on the shell's own screens
// over the Titanium archive's career: each badge on the control its button
// presses (read from the routing's own tables: the lab's bumper order, its
// ringed stops, the jump between panels), the hands' set without Menu, the
// triggers and View, and nothing laid out for them. Included beside
// `controller_traps_tests.rs`, whose rig it uses. Stills with
// `MERCS_TRAPS_STILLS` set.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release button_pictures -- --ignored --test-threads=1 --nocapture
// ```

use crate::pad_badges::Set;

/// Where the last look drew `button`'s badges.
fn badges_of(rig: &Rig, button: PadButton) -> Vec<egui::Rect> {
    rig.badges
        .iter()
        .filter(|(b, _)| *b == button)
        .map(|(_, r)| *r)
        .collect()
}

/// Whether a badge sits on `control`: its foot's right-hand corner within
/// the control (astride its top edge, or inside its top-right).
fn sits_on(badge: egui::Rect, control: egui::Rect) -> bool {
    control.contains(egui::pos2(badge.right() - 0.5, badge.bottom() - 0.5))
}

/// Every word drawn this pass, with its layer and place.
pub(super) fn layered_words(context: &egui::Context) -> Vec<(egui::LayerId, String, egui::Rect)> {
    fn walk(
        layer: egui::LayerId,
        shape: &egui::Shape,
        out: &mut Vec<(egui::LayerId, String, egui::Rect)>,
    ) {
        match shape {
            egui::Shape::Text(text) => out.push((
                layer,
                text.galley.text().to_owned(),
                egui::Rect::from_min_size(text.pos, text.galley.size()),
            )),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(layer, s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
    context.graphics(|graphics| {
        for layer in layers {
            if let Some(list) = graphics.get(layer) {
                for clipped in list.all_entries() {
                    walk(layer, &clipped.shape, &mut out);
                }
            }
        }
    });
    out
}

/// The words of the smallest control (a stop) under a badge's foot, drawn
/// on the control's own layer (not a screen's under a window).
fn words_under(rig: &Rig, _seen: &Look, badge: egui::Rect) -> String {
    let at = egui::pos2(badge.right() - 0.5, badge.bottom() - 0.5);
    let found = rig.host.context().viewport(|viewport| {
        let mut best: Option<(egui::Rect, egui::LayerId)> = None;
        for (_, widgets) in viewport.prev_pass.widgets.layers() {
            for w in widgets {
                if w.sense.is_focusable()
                    && w.rect.contains(at)
                    && best.is_none_or(|(b, _)| w.rect.area() < b.area())
                {
                    best = Some((w.rect, w.layer_id));
                }
            }
        }
        best
    });
    // The badges' own letters are not the control's words.
    found
        .map(|(r, layer)| {
            rig.words
                .iter()
                .filter(|(l, _, at)| *l == layer && r.contains(at.center()))
                .filter(|(_, _, at)| !rig.badges.iter().any(|(_, b)| b.contains(at.center())))
                .map(|(_, text, _)| text.clone())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

/// Whether no two of the last look's badges overlap.
fn apart(rig: &Rig) -> bool {
    rig.badges.iter().enumerate().all(|(i, (_, a))| {
        rig.badges[i + 1..]
            .iter()
            .all(|(_, b)| !a.shrink(0.5).intersects(b.shrink(0.5)))
    })
}

/// A section's card on the frame: the desktop's drawn card, the touch
/// grid's cell.
fn card_rect(rig: &Rig, index: usize) -> Option<egui::Rect> {
    if rig.touch() {
        let id = egui::Id::new(("touch-lab-section", index));
        rig.widgets.iter().find(|(w, _)| *w == id).map(|(_, r)| *r)
    } else {
        rig.host
            .context()
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-card-rect", index))))
    }
}

/// A look with the set `set`, and the same look with none: whether every
/// widget stood in the same place (nothing laid out for the badges).
fn same_layout(rig: &mut Rig, set: Set) -> Result<usize, String> {
    rig.pictures = None;
    rig.look();
    let bare = rig.widgets.clone();
    rig.pictures = Some(set);
    rig.look();
    let drawn = rig.badges.len();
    if rig.widgets == bare {
        Ok(drawn)
    } else {
        let moved: Vec<_> = rig
            .widgets
            .iter()
            .filter(|w| !bare.contains(w))
            .take(4)
            .collect();
        Err(format!("{} widgets, moved {moved:?}", rig.widgets.len()))
    }
}

#[test]
#[ignore = "needs original MW2.PRJ"]
fn button_pictures_sit_on_the_controls_they_press() {
    let archive = archive();
    let mut failures = Vec::new();
    let mut check = |ok: bool, line: String| {
        println!("button-pictures: {}{line}", if ok { "" } else { "FAIL " });
        if !ok {
            failures.push(line);
        }
    };
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        for set in [Set::Xbox, Set::PlayStation, Set::Hands] {
            let tag = format!("{set:?}").to_lowercase();
            let hands = set == Set::Hands;

            // ---- The Mechlab: LB, RB, Menu, View, LT, RT; X on a part.
            let mut rig = Rig::new(&archive, display, &format!("pictures-lab-{tag}"));
            let name = format!("{} {set:?}", rig.name);
            let touch = rig.touch();
            let order = if touch { TOUCH_SECTIONS } else { DESK_SECTIONS };
            rig.lab();
            rig.shell.select_lab_section(0);
            rig.settled();
            rig.pictures = Some(set);
            let Some(head) = rig.card(0) else {
                check(false, format!("{name}: no HEAD card"));
                continue;
            };
            rig.put_focus(head);
            let seen = rig.look();
            // LB on the section LB selects, RB on RB's.
            for (button, index) in [
                (PadButton::LeftBumper, order[7]),
                (PadButton::RightBumper, order[1]),
            ] {
                let on = badges_of(&rig, button);
                let card = card_rect(&rig, index);
                check(
                    on.len() == 1 && card.is_some_and(|c| sits_on(on[0], c)),
                    format!("{name}: {button:?} on section {index}'s card {card:?}: {on:?}"),
                );
            }
            // Menu on ACCEPT, View on DISCARD & RETURN (OWNED MECHS on the
            // touch bar with nothing pending); none of either for the hands.
            for (button, words) in [
                (PadButton::Menu, "ACCEPT"),
                (
                    PadButton::View,
                    if touch {
                        "OWNED MECHS"
                    } else {
                        "DISCARD & RETURN"
                    },
                ),
            ] {
                let on = badges_of(&rig, button);
                if hands {
                    check(
                        on.is_empty(),
                        format!("{name}: no {button:?} badge: {on:?}"),
                    );
                } else {
                    let under = on.first().map(|b| words_under(&rig, &seen, *b));
                    check(
                        on.len() == 1 && under.as_deref().is_some_and(|u| u.starts_with(words)),
                        format!("{name}: {button:?} on {words:?}: {on:?} over {under:?}"),
                    );
                }
            }
            check(
                badges_of(&rig, PadButton::West).is_empty()
                    && badges_of(&rig, PadButton::North).is_empty(),
                format!("{name}: X and Y show nothing with the ring on a card"),
            );
            // LT and RT on the panels the jumps go to, and RT lands there.
            let jumps = rig.host.panel_jumps();
            let (lt, rt) = (
                badges_of(&rig, PadButton::LeftTrigger),
                badges_of(&rig, PadButton::RightTrigger),
            );
            if hands {
                check(
                    lt.is_empty() && rt.is_empty(),
                    format!("{name}: no trigger badges: {lt:?} {rt:?}"),
                );
            } else if jumps[1].is_none() {
                // RT would move nothing (the touch LOADOUT's slots hold no
                // stop under HEAD's fixed parts): no badge, and it does not.
                let was = rig.focus();
                rig.pad(&[MenuNav::NextPanel]);
                check(
                    rt.is_empty() && rig.focus() == was,
                    format!(
                        "{name}: no jump: RT's badges {rt:?}, the ring {was:?} -> {:?}",
                        rig.focus()
                    ),
                );
            } else {
                check(
                    jumps[1].is_some()
                        && rt.len() == 1
                        && lt.len() == 1
                        && jumps[1].is_some_and(|p| p.contains_rect(rt[0]))
                        && jumps[0].is_some_and(|p| p.contains_rect(lt[0])),
                    format!(
                        "{name}: LT {lt:?} in {:?}, RT {rt:?} in {:?}",
                        jumps[0], jumps[1]
                    ),
                );
                let seen = rig.look();
                check(
                    apart(&rig),
                    format!("{name}: card: badges apart {:?}", rig.badges),
                );
                rig.still(&seen, &format!("lab-card-{}-{tag}", display.name()));
                rig.pad(&[MenuNav::NextPanel]);
                let landed = rig
                    .focus()
                    .and_then(|id| rig.widgets.iter().find(|(w, _)| *w == id))
                    .map(|(_, r)| *r);
                check(
                    landed
                        .zip(jumps[1])
                        .is_some_and(|(w, p)| p.contains(w.center())),
                    format!(
                        "{name}: RT landed at {landed:?}, its badge's panel {:?}",
                        jumps[1]
                    ),
                );
            }
            // X on the ringed part's `-`.
            let Some((section, slot)) = rig.removable(&order) else {
                check(false, format!("{name}: no part that comes off"));
                continue;
            };
            rig.shell.select_lab_section(section);
            rig.settled();
            let Some(stop) = rig.slot_stop(section, slot) else {
                check(false, format!("{name}: no stop on {section}/{slot}"));
                continue;
            };
            rig.put_focus(stop);
            let seen = rig.look();
            let x = badges_of(&rig, PadButton::West);
            let part = if touch {
                let id = egui::Id::new(("touch-lab-remove", section, slot));
                rig.widgets.iter().find(|(w, _)| *w == id).map(|(_, r)| *r)
            } else {
                rig.host.context().data(|d| {
                    d.get_temp::<egui::Rect>(egui::Id::new(("lab-slot-rect", section, slot)))
                })
            };
            check(
                x.len() == 1 && part.is_some_and(|p| sits_on(x[0], p)),
                format!("{name}: X on part {section}/{slot} {part:?}: {x:?}"),
            );
            check(
                apart(&rig) && badges_of(&rig, PadButton::LeftBumper).len() == 1,
                format!("{name}: part: badges apart, LB shown: {:?}", rig.badges),
            );
            rig.still(&seen, &format!("lab-part-{}-{tag}", display.name()));
            match same_layout(&mut rig, set) {
                Ok(drawn) => check(
                    drawn >= 3,
                    format!("{name}: lab: {drawn} badges, no widget moved"),
                ),
                Err(why) => check(false, format!("{name}: lab: the layout moved: {why}")),
            }

            // Y on the ringed inventory row's FIT.
            let view = rig.view();
            let fits = order.iter().find_map(|&s| {
                view.inventory
                    .iter()
                    .find(|i| i.section_refusals.get(s).is_some_and(Option::is_none))
                    .map(|i| (i.clone(), s))
            });
            if let Some((item, into)) = fits {
                rig.shell.select_lab_section(into);
                rig.settled();
                if touch {
                    rig.touch_step(1);
                }
                if let Some(stop) = rig.fit_stop(&item) {
                    rig.put_focus(stop);
                    let seen = rig.look();
                    let y = badges_of(&rig, PadButton::North);
                    let under = y.first().map(|b| words_under(&rig, &seen, *b));
                    check(
                        y.len() == 1 && under.as_deref().is_some_and(|u| u.contains("FIT")),
                        format!("{name}: Y on {:?}'s FIT: {y:?} over {under:?}", item.label),
                    );
                    rig.still(&seen, &format!("lab-stock-{}-{tag}", display.name()));
                } else {
                    check(false, format!("{name}: no FIT on {:?}", item.label));
                }
                if touch {
                    rig.touch_step(0);
                }
            } else {
                check(false, format!("{name}: no inventory row fits a section"));
            }

            // DISCARD's question: B (and A, the ring's) on KEEP EDITING.
            if let Some((section, slot)) = rig.removable(&order) {
                rig.shell.select_lab_section(section);
                rig.settled();
                if let Some(stop) = rig.slot_stop(section, slot) {
                    rig.put_focus(stop);
                    rig.pad(&[MenuNav::West]);
                    rig.settled();
                    rig.pad(&[MenuNav::View]);
                    let seen = rig.settled();
                    let (a, b) = (
                        badges_of(&rig, PadButton::South),
                        badges_of(&rig, PadButton::East),
                    );
                    let under = |r: &[egui::Rect]| r.first().map(|r| words_under(&rig, &seen, *r));
                    check(
                        a.len() == 1
                            && b.len() == 1
                            && under(&a).as_deref() == Some("KEEP EDITING")
                            && under(&b).as_deref() == Some("KEEP EDITING")
                            && badges_of(&rig, PadButton::Menu).is_empty()
                            && badges_of(&rig, PadButton::LeftBumper).is_empty(),
                        format!(
                            "{name}: the question: A {a:?} over {:?}, B {b:?} over {:?}, others {:?}",
                            under(&a),
                            under(&b),
                            rig.badges
                        ),
                    );
                    rig.still(&seen, &format!("lab-question-{}-{tag}", display.name()));
                    rig.pad(&[MenuNav::Back]);
                }
            }

            // ---- The store's quantity window: A on the commit, B on CANCEL.
            let mut rig = Rig::new(&archive, display, &format!("pictures-store-{tag}"));
            rig.settled();
            let view = rig.shell.store_view();
            let Some(line) = view
                .offered
                .iter()
                .take(3)
                .find(|l| l.condition != "DAMAGED")
                .cloned()
            else {
                check(false, format!("{name}: no market row"));
                continue;
            };
            let Some(row) = row_stop(&mut rig, &title(&line), false) else {
                check(false, format!("{name}: no stop on the market's row"));
                continue;
            };
            rig.put_focus(row);
            rig.settled();
            rig.pictures = Some(set);
            rig.pad(&[MenuNav::Accept]);
            let seen = rig.settled();
            let (a, b) = (
                badges_of(&rig, PadButton::South),
                badges_of(&rig, PadButton::East),
            );
            let under = |r: &[egui::Rect]| r.first().map(|r| words_under(&rig, &seen, *r));
            check(
                a.len() == 1
                    && b.len() == 1
                    && under(&a).as_deref().is_some_and(|u| u.starts_with("BUY "))
                    && under(&b).as_deref() == Some("CANCEL"),
                format!(
                    "{name}: the quantity window: A {a:?} over {:?}, B {b:?} over {:?}",
                    under(&a),
                    under(&b)
                ),
            );
            rig.still(&seen, &format!("store-quantity-{}-{tag}", display.name()));
            match same_layout(&mut rig, set) {
                Ok(drawn) => check(
                    drawn >= 2,
                    format!("{name}: store: {drawn} badges, no widget moved"),
                ),
                Err(why) => check(false, format!("{name}: store: the layout moved: {why}")),
            }
            rig.pad(&[MenuNav::Back]);

            // ---- Instant Action's page: Menu on LAUNCH.
            let mut rig = Rig::new(&archive, display, &format!("pictures-ia-{tag}"));
            let _ = rig.shell.open_instant_action_setup(&archive, 1);
            rig.settled();
            rig.pictures = Some(set);
            let seen = rig.look();
            let menu = badges_of(&rig, PadButton::Menu);
            if hands {
                check(
                    menu.is_empty(),
                    format!("{name}: no Menu badge on LAUNCH: {menu:?}"),
                );
            } else {
                let under = menu.first().map(|b| words_under(&rig, &seen, *b));
                check(
                    menu.len() == 1 && under.as_deref() == Some("LAUNCH"),
                    format!("{name}: Menu on LAUNCH: {menu:?} over {under:?}"),
                );
            }
            rig.still(&seen, &format!("instant-action-{}-{tag}", display.name()));
            match same_layout(&mut rig, set) {
                Ok(drawn) => check(
                    true,
                    format!("{name}: Instant Action: {drawn} badges, no widget moved"),
                ),
                Err(why) => check(
                    false,
                    format!("{name}: Instant Action: the layout moved: {why}"),
                ),
            }
        }
    }
    // ---- The setting's row on the Controls page, each frame.
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        let mut rig = Rig::new(&archive, display, "pictures-options");
        let _ = rig.shell.open_options();
        crate::controls_page::with(crate::controls_page::Page::open);
        let mut seen = rig.settled();
        // The row's own label, and its last cell, whole on screen (the
        // pad drawing's kind is an Xbox / PlayStation choice too).
        let shown = |seen: &Look| {
            let whole = |words: &[&str]| {
                seen.texts.iter().any(|t| {
                    words.contains(&t.text.as_str())
                        && seen.screen.contains_rect(t.rect)
                        && t.clip.contains_rect(t.rect)
                })
            };
            whole(&[
                "Button pictures in the shell",
                "BUTTON PICTURES IN THE SHELL",
            ]) && whole(&["Off", "OFF"])
        };
        // The desktop's column is longer than 720 lines and its checkboxes
        // do not bring themselves into view for the pad (a trap older than
        // this row): the wheel over the column scrolls to the row.
        if !rig.touch() {
            for _ in 0..4 {
                rig.host
                    .push_event(egui::Event::PointerMoved(egui::pos2(450.0, 900.0)));
                rig.host.push_event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -400.0),
                    modifiers: egui::Modifiers::default(),
                });
                seen = rig.settled();
            }
        }
        for _ in 0..40 {
            if shown(&seen) {
                break;
            }
            seen = rig.pad(&[MenuNav::Down]);
        }
        check(
            shown(&seen),
            format!("{}: the setting's row in view", display.name()),
        );
        rig.still(&seen, &format!("options-controls-{}", display.name()));
        crate::controls_page::with(crate::controls_page::Page::close);
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
