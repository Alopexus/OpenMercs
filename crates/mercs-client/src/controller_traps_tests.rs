// **The controller's traps in the shell**, walked with a pad as the
// shell's window routes it (`shell_menu_steps`, `route_pad_steps`): a text
// box takes the pad's steps only once A opened its keys; a ringed value
// steps with Left and Right and repeats while they, or A, are held;
// DISCARD & RETURN asks before it throws the lab's work away; and B closes
// an open window or page before it leaves. Drawn through `screens::draw`
// over the Titanium
// archive's career (`prepare_store_review`); included beside
// `store_screen_tests.rs`, whose helpers it uses.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release controller_traps -- --ignored --test-threads=1 --nocapture
// ```

use crate::pad::{PadButton, PadState};

/// A shell on a screen, its host, and the pad's keyboard, as the window
/// holds them.
struct Rig<'a> {
    host: crate::ui::UiHost,
    size: (u32, u32),
    shell: Shell,
    root: std::path::PathBuf,
    archive: &'a Archive,
    keys: crate::osk::Keyboard,
    name: String,
    /// The button pictures' set the looks draw (ADR 0303); none unless a
    /// test sets one.
    pictures: Option<crate::pad_badges::Set>,
    /// The last look's badges, and every widget's place in it.
    badges: Vec<(PadButton, egui::Rect)>,
    widgets: Vec<(egui::Id, egui::Rect)>,
    /// The last look's words, each with its layer and place.
    words: Vec<(egui::LayerId, String, egui::Rect)>,
}

impl<'a> Rig<'a> {
    fn new(archive: &'a Archive, display: Display, tag: &str) -> Self {
        let (shell, root) = store_shell(archive, &format!("traps-{tag}-{}", display.name()));
        let (host, size) = display.host();
        let mut keys = crate::osk::Keyboard::default();
        keys.set_board(host.fits_touch());
        Self {
            host,
            size,
            shell,
            root,
            archive,
            keys,
            name: format!("{} {tag}", display.name()),
            pictures: None,
            badges: Vec::new(),
            widgets: Vec::new(),
            words: Vec::new(),
        }
    }

    fn touch(&self) -> bool {
        self.host.fits_touch()
    }

    /// A career's Mechlab on its first Mech.
    fn lab(&mut self) {
        self.shell.select_tab(mercs_shell::Tab::MechLab);
        self.shell.choose_lab_mech(self.shell.selection.mech);
    }

    fn view(&self) -> mercs_shell::shell::MechLabView {
        self.shell.mechlab_view(self.archive)
    }

    /// A settled look, the touch keyboard's pass after the page's as the
    /// window runs it, what it typed fed to the next pass.
    fn look(&mut self) -> Look {
        let mut out = Look {
            texts: Vec::new(),
            screen: egui::Rect::NOTHING,
            focus: None,
            paint: None,
            notice: None,
        };
        for _ in 0..2 {
            let mut effect = None;
            let mut notice = SHOWN.with_borrow(Clone::clone);
            let mut typed = Vec::new();
            let pictures =
                screens::pad_pictures(&self.host, &self.shell, self.archive, self.pictures);
            let (mut badges, mut widgets, mut words) = (Vec::new(), Vec::new(), Vec::new());
            let (shell, archive, keys) = (&mut self.shell, self.archive, &mut self.keys);
            let (paint, _) = self.host.run(self.size, |context| {
                crate::pad_badges::publish(context, pictures);
                screens::draw(context, shell, archive, &mut notice, &mut effect);
                crate::pad_badges::draw_panels(context);
                badges = crate::pad_badges::drawn(context);
                words = layered_words(context);
                typed = keys.show_touch(context, true);
                out.texts = texts(context);
                out.screen = context.screen_rect();
                let held = context
                    .memory(egui::Memory::focused)
                    .and_then(|id| context.read_response(id))
                    .map(|r| r.interact_rect);
                out.focus = held.map(|rect| {
                    out.texts
                        .iter()
                        .filter(|t| {
                            rect.contains(t.rect.center()) && t.clip.contains(t.rect.center())
                        })
                        .map(|t| t.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" | ")
                });
            });
            for typed in typed {
                match typed {
                    crate::osk::Out::Text(text) => self.host.push_text(&text),
                    crate::osk::Out::Key(key) => self.host.push_key(key),
                    crate::osk::Out::Replace(text) => {
                        for event in crate::osk_system::replacement(&text) {
                            self.host.push_event(event);
                        }
                    }
                }
            }
            out.paint = Some(paint);
            out.notice.clone_from(&notice);
            SHOWN.with_borrow_mut(|shown| *shown = notice);
            self.host.context().viewport(|viewport| {
                for (_, layer) in viewport.prev_pass.widgets.layers() {
                    widgets.extend(layer.iter().map(|w| (w.id, w.rect)));
                }
            });
            widgets.sort_by_key(|(id, _)| id.value());
            self.badges = badges;
            self.widgets = widgets;
            self.words = words;
        }
        out
    }

    /// The pad's steps, routed as the window routes them, and the look
    /// after.
    fn pad(&mut self, steps: &[MenuNav]) -> Look {
        let _ = route_pad_steps(
            &mut self.host,
            &mut self.keys,
            &mut self.shell,
            self.archive,
            false,
            steps.to_vec(),
        );
        self.look()
    }

    fn focus(&self) -> Option<egui::Id> {
        self.host.context().memory(egui::Memory::focused)
    }

    fn put_focus(&mut self, id: egui::Id) -> Look {
        self.host.context().memory_mut(|m| m.request_focus(id));
        self.look()
    }

    /// The pad's stop (an enabled control that takes the focus) under the
    /// text `words` drawn whole on the screen, the lowest of them, or the
    /// top-most when `top`.
    fn stop_of(&mut self, words: &str, top: bool) -> Option<egui::Id> {
        let seen = self.look();
        let mut places: Vec<egui::Rect> = seen
            .texts
            .iter()
            .filter(|t| t.text == words && seen.screen.contains_rect(t.rect))
            .filter(|t| t.clip.contains(t.rect.center()))
            .map(|t| t.rect)
            .collect();
        places.sort_by(|a, b| a.top().total_cmp(&b.top()));
        let at = if top { places.first() } else { places.last() }?.center();
        self.host.context().viewport(|viewport| {
            let mut found = None;
            for (_, widgets) in viewport.prev_pass.widgets.layers() {
                for widget in widgets {
                    if widget.enabled
                        && widget.sense.is_focusable()
                        && widget.interact_rect.contains(at)
                    {
                        found = Some(widget.id);
                    }
                }
            }
            found
        })
    }

    /// **The pad's walk** from where the focus rests (the first step's
    /// stop when nothing has it): every stop its steps reach, until one
    /// `wanted`; the stops in the order reached when none was.
    fn walk(&mut self, wanted: &dyn Fn(&Self, &Look) -> bool) -> Result<egui::Id, Vec<egui::Id>> {
        if self.focus().is_none() {
            let seen = self.pad(&[MenuNav::Down]);
            if let Some(id) = self.focus()
                && wanted(self, &seen)
            {
                return Ok(id);
            }
        }
        let mut waiting: std::collections::VecDeque<egui::Id> = self.focus().into_iter().collect();
        let mut tried = Vec::new();
        while let Some(id) = waiting.pop_front() {
            if tried.contains(&id) {
                continue;
            }
            tried.push(id);
            for nav in [MenuNav::Down, MenuNav::Right, MenuNav::Up, MenuNav::Left] {
                self.put_focus(id);
                let seen = self.pad(&[nav]);
                let Some(next) = self.focus() else {
                    continue;
                };
                if next != id && wanted(self, &seen) {
                    return Ok(next);
                }
                if !tried.contains(&next) {
                    waiting.push_back(next);
                }
            }
        }
        Err(tried)
    }

    /// **A pad button held** for `seconds` at `fps` frames a second and
    /// let go, each frame's steps routed as the window routes them: the
    /// steps it gave, and how many times the lab's figures changed.
    fn hold(&mut self, button: PadButton, seconds: f32, fps: f32) -> (usize, usize) {
        let mut repeat = crate::pad_bindings::MenuRepeat::default();
        let rest = PadState {
            connected: true,
            ..PadState::default()
        };
        let mut held = rest.clone();
        held.buttons[button.index()] = true;
        let frames = (seconds * fps).round() as usize;
        let (mut steps, mut changes) = (0, 0);
        let mut before = rest.clone();
        for frame in 0..=frames {
            let now = if frame == frames { &rest } else { &held };
            let these = shell_menu_steps(
                &mut repeat,
                &self.host,
                now,
                &before,
                1.0 / fps,
                &crate::devices::nav::MenuInput::default(),
            );
            if !these.is_empty() {
                steps += these.len();
                let was = figures(&self.view());
                self.pad(&these);
                if figures(&self.view()) != was {
                    changes += 1;
                }
            }
            before = now.clone();
        }
        (steps, changes)
    }

    fn still(&self, seen: &Look, name: &str) {
        let Some(out) = std::env::var_os("MERCS_TRAPS_STILLS") else {
            return;
        };
        let out = std::path::PathBuf::from(out);
        std::fs::create_dir_all(&out).unwrap();
        let mut frame = Framebuffer::new(self.size.0, self.size.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        if let Some(paint) = &seen.paint {
            paint.paint(&mut frame);
        }
        let path = out.join(format!("{name}.png"));
        std::fs::write(
            &path,
            mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
        )
        .unwrap();
        println!("controller-traps: wrote {}", path.display());
    }
}

impl Drop for Rig<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The lab's figures a ringed value steps: each section's armour, the
/// walking speed and the armour's tonnage.
fn figures(view: &mercs_shell::shell::MechLabView) -> (Vec<(i32, i32)>, i32, i32) {
    (
        view.sections.iter().map(|s| (s.front, s.rear)).collect(),
        view.movement,
        view.armour_allowance,
    )
}

/// The screens a text box stands on, opened on `rig`: the Mechlab (its
/// ADD EQUIPMENT page on the touch shell), the Store, Personnel and the
/// saved games with a career open.
fn open_screen(rig: &mut Rig, screen: &str) {
    match screen {
        "mechlab" => {
            rig.lab();
            rig.host
                .context()
                .data_mut(|d| d.insert_temp(egui::Id::new(screens::TOUCH_LAB_STEP), 1usize));
        }
        "store" => {}
        "personnel" => {
            rig.shell.select_tab(mercs_shell::Tab::Personnel);
        }
        "saves" => {
            rig.shell.open_saves();
        }
        _ => unreachable!(),
    }
}

/// **Trap one: a text box opens its keys only on A** (the desktop as the
/// touch shell). On each screen with a text box, on the desktop and the
/// touch frame: the pad's walk reaches the box, and a step from it moves
/// on, typing nothing; A opens the keys, and then A types and B deletes;
/// B on the emptied box puts the keys away, and the steps move on again.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_text_boxes_open_their_keys_only_on_a() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        for screen in ["mechlab", "store", "personnel", "saves"] {
            let mut rig = Rig::new(&archive, display, screen);
            open_screen(&mut rig, screen);
            rig.look();
            let name = rig.name.clone();
            let field = match rig.walk(&|rig, _| rig.host.text_field().is_some()) {
                Ok(id) => id,
                Err(tried) => {
                    failures.push(format!(
                        "{name}: the walk reached no text box in {} stops",
                        tried.len()
                    ));
                    continue;
                }
            };
            println!("controller-traps: {name}: the walk rests on a text box");
            let before = rig.put_focus(field).focus.clone();
            // A step from the box moves on, and types nothing.
            let mut moved = None;
            for nav in [MenuNav::Down, MenuNav::Up, MenuNav::Right, MenuNav::Left] {
                rig.put_focus(field);
                rig.pad(&[nav]);
                if rig.focus() != Some(field) {
                    moved = Some(nav);
                    break;
                }
            }
            let seen = rig.put_focus(field);
            if moved.is_none() {
                failures.push(format!(
                    "{name}: no step leaves the text box (it shows {:?})",
                    seen.focus
                ));
                continue;
            }
            if seen.focus != before {
                failures.push(format!(
                    "{name}: the steps typed: {:?} became {:?}",
                    before, seen.focus
                ));
            }
            // A opens the keys; A then types the key the pad is on, B
            // deletes it, and B on the empty box puts the keys away.
            let letter = if rig.touch() { "g" } else { "1" };
            rig.pad(&[MenuNav::Accept]);
            let typed = rig.pad(&[MenuNav::Accept]);
            if !typed.focus.as_deref().is_some_and(|f| f.contains(letter)) {
                failures.push(format!(
                    "{name}: A after A did not type {letter}: {:?}",
                    typed.focus
                ));
            }
            let deleted = rig.pad(&[MenuNav::Back]);
            if deleted.focus.as_deref().is_some_and(|f| f.contains(letter)) {
                failures.push(format!("{name}: B did not delete: {:?}", deleted.focus));
            }
            // A box that came with text (the save's slot name) keeps it,
            // and Menu (DONE) puts the keys away; B would delete it.
            let prefilled = screen == "saves";
            rig.pad(&[if prefilled {
                MenuNav::Menu
            } else {
                MenuNav::Back
            }]);
            let shell_screen = rig.shell.screen;
            rig.put_focus(field);
            let mut left = false;
            for nav in [MenuNav::Down, MenuNav::Up, MenuNav::Right, MenuNav::Left] {
                rig.put_focus(field);
                rig.pad(&[nav]);
                if rig.focus() != Some(field) {
                    left = true;
                    break;
                }
            }
            if !left {
                failures.push(format!("{name}: B on the empty box left the keys up"));
            }
            if rig.shell.screen != shell_screen {
                failures.push(format!("{name}: B left the screen"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **Trap two: a ringed value steps with Left and Right, and repeats**:
/// on the desktop Mechlab's armour, held Left on the FRONT row's − and
/// held Right step it down and up, the ring staying put; held A on it
/// repeats as well; a second's hold steps the same at 60 and at 144
/// frames a second (the repeat is timed, not counted in frames). The
/// keyboard's arrows on it step nothing, as before.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_ringed_value_steps_with_left_and_right() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in [Display::Desktop(1280, 720), Display::Desktop(1920, 1080)] {
        let mut rig = Rig::new(&archive, display, "value");
        rig.lab();
        let view = rig.view();
        let section = (0..view.sections.len())
            .max_by_key(|&i| view.sections[i].front)
            .unwrap();
        rig.shell.select_lab_section(section);
        let name = rig.name.clone();
        let Some(minus) = rig.stop_of("\u{2212}", true) else {
            failures.push(format!("{name}: no − drawn"));
            continue;
        };
        rig.put_focus(minus);
        let front = |rig: &Rig| rig.view().sections[section].front;
        let start = front(&rig);
        let (steps, changes) = rig.hold(PadButton::DPadLeft, 1.0, 60.0);
        println!(
            "controller-traps: {name}: Left held 1 s: {steps} steps, {changes} changes, front {start} to {}",
            front(&rig)
        );
        if rig.focus() != Some(minus) {
            failures.push(format!("{name}: Left moved the ring off the value"));
        }
        if changes < 5 || front(&rig) >= start {
            failures.push(format!(
                "{name}: Left held a second stepped {changes} times, front {start} to {}",
                front(&rig)
            ));
        }
        rig.put_focus(minus);
        let low = front(&rig);
        let (_, changes) = rig.hold(PadButton::DPadRight, 1.0, 60.0);
        if changes < 5 || front(&rig) <= low {
            failures.push(format!(
                "{name}: Right held a second stepped {changes} times, front {low} to {}",
                front(&rig)
            ));
        }
        rig.put_focus(minus);
        let was = front(&rig);
        let (steps, changes) = rig.hold(PadButton::South, 1.0, 60.0);
        println!("controller-traps: {name}: A held 1 s: {steps} steps, {changes} changes");
        if changes < 5 || front(&rig) >= was {
            failures.push(format!(
                "{name}: A held a second stepped {changes} times, front {was} to {}",
                front(&rig)
            ));
        }
        rig.put_focus(minus);
        let (fast, _) = rig.hold(PadButton::DPadRight, 1.0, 144.0);
        rig.put_focus(minus);
        let (slow, _) = rig.hold(PadButton::DPadRight, 1.0, 60.0);
        if fast.abs_diff(slow) > 1 {
            failures.push(format!(
                "{name}: a second's hold gave {slow} steps at 60 fps, {fast} at 144"
            ));
        }
        // The keyboard's arrows: as before, they step nothing.
        rig.put_focus(minus);
        let was = figures(&rig.view());
        for key in [egui::Key::ArrowLeft, egui::Key::ArrowRight] {
            rig.put_focus(minus);
            rig.host.push_key(key);
            rig.look();
        }
        if figures(&rig.view()) != was {
            failures.push(format!("{name}: the keyboard's arrows stepped the value"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **Trap three: DISCARD & RETURN asks first** in a career's Mechlab, on
/// the desktop and the touch frame: with an edit pending, the pad's A on
/// it keeps the edit and asks, the pad's focus on KEEP EDITING; A there
/// keeps editing; B on the question keeps editing; the question's
/// DISCARD AND RETURN discards and returns to the Mechs' list. With no
/// edit pending the desktop's DISCARD & RETURN returns at once.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_discard_asks_first() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        let mut rig = Rig::new(&archive, display, "discard");
        rig.lab();
        let name = rig.name.clone();
        let section = (0..rig.view().sections.len())
            .max_by_key(|&i| rig.view().sections[i].front)
            .unwrap();
        rig.shell
            .lab_armour(section, mercs_campaign::lab::ArmourSide::Front, -1);
        assert!(rig.view().pending, "{name}: an edit pending");
        let Some(discard) = rig.stop_of("DISCARD & RETURN", false) else {
            failures.push(format!("{name}: no DISCARD & RETURN"));
            continue;
        };
        rig.put_focus(discard);
        let asked = rig.pad(&[MenuNav::Accept]);
        if !rig.view().pending || rig.view().choosing {
            failures.push(format!("{name}: A on DISCARD & RETURN threw the edit away"));
            continue;
        }
        if !asked.texts.iter().any(|t| t.text == "KEEP EDITING") {
            failures.push(format!("{name}: nothing was asked"));
            continue;
        }
        if !on(&asked.focus, "KEEP EDITING") {
            failures.push(format!(
                "{name}: the pad's focus is on {:?}, not KEEP EDITING",
                asked.focus
            ));
        }
        rig.still(&asked, &format!("discard-question-{}", display.name()));
        // A on KEEP EDITING keeps the work and puts the question away.
        let kept = rig.pad(&[MenuNav::Accept]);
        if kept.texts.iter().any(|t| t.text == "KEEP EDITING") || !rig.view().pending {
            failures.push(format!("{name}: KEEP EDITING did not keep editing"));
        }
        // Asked again, by the pointer: B keeps editing.
        let Some(discard) = rig.stop_of("DISCARD & RETURN", false) else {
            failures.push(format!("{name}: DISCARD & RETURN went"));
            continue;
        };
        let at = rig
            .host
            .context()
            .read_response(discard)
            .unwrap()
            .rect
            .center();
        let asked = click(&mut rig.host, rig.size, &mut rig.shell, &archive, at);
        if !asked.texts.iter().any(|t| t.text == "KEEP EDITING") || !rig.view().pending {
            failures.push(format!("{name}: a click on DISCARD & RETURN did not ask"));
            continue;
        }
        let backed = rig.pad(&[MenuNav::Back]);
        if backed.texts.iter().any(|t| t.text == "KEEP EDITING")
            || !rig.view().pending
            || rig.shell.screen != mercs_shell::Screen::MechLab
        {
            failures.push(format!("{name}: B on the question did not keep editing"));
        }
        // Asked again: the question's own DISCARD AND RETURN.
        let at = rig
            .host
            .context()
            .read_response(discard)
            .unwrap()
            .rect
            .center();
        click(&mut rig.host, rig.size, &mut rig.shell, &archive, at);
        let Some(yes) = rig.stop_of("DISCARD AND RETURN", false) else {
            failures.push(format!("{name}: the question has no DISCARD AND RETURN"));
            continue;
        };
        rig.put_focus(yes);
        rig.pad(&[MenuNav::Accept]);
        if !rig.view().choosing {
            failures.push(format!("{name}: DISCARD AND RETURN kept the lab"));
        }
        // No edit pending: the desktop's returns at once.
        if !rig.touch() {
            rig.lab();
            let Some(discard) = rig.stop_of("DISCARD & RETURN", false) else {
                failures.push(format!("{name}: no DISCARD & RETURN on a fresh lab"));
                continue;
            };
            rig.put_focus(discard);
            let seen = rig.pad(&[MenuNav::Accept]);
            if seen.texts.iter().any(|t| t.text == "KEEP EDITING") || !rig.view().choosing {
                failures.push(format!("{name}: with nothing pending it asked or stayed"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **Trap four: B steps back before it leaves** the Mechlab. On the
/// desktop the pad's A on WEAPON GROUPS opens its window, whose controls
/// are then the only stops the walk reaches, and B closes it, the lab
/// kept; so for COST DETAILS. On the touch frame B on ADD EQUIPMENT goes
/// back to the slots, and on COST DETAILS closes them. With nothing open
/// B is the screen's back, as before.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_b_steps_back_before_it_leaves() {
    let archive = archive();
    let mut failures = Vec::new();
    let in_lab =
        |rig: &Rig| rig.shell.screen == mercs_shell::Screen::MechLab && !rig.view().choosing;
    // The desktop's two windows.
    for (button, window, inside) in [
        ("WEAPON GROUPS", "Weapon groups", "FIRE MODE"),
        ("COST DETAILS", "Fitting costs", "Fitting costs"),
    ] {
        let mut rig = Rig::new(&archive, Display::Desktop(1280, 720), "back");
        rig.lab();
        let name = format!("{} {window}", rig.name);
        let Some(stop) = rig.stop_of(button, false) else {
            failures.push(format!("{name}: no {button}"));
            continue;
        };
        rig.put_focus(stop);
        let opened = rig.pad(&[MenuNav::Accept]);
        if !opened.texts.iter().any(|t| t.text == inside) {
            failures.push(format!("{name}: A on {button} opened nothing"));
            continue;
        }
        let area = rig
            .host
            .context()
            .memory(|m| m.area_rect(egui::Id::new(window)))
            .expect("the window's area");
        // Every stop the walk reaches from here lies in the window.
        let reached = match rig.walk(&|_, _| false) {
            Ok(_) => unreachable!(),
            Err(tried) => tried,
        };
        let outside: Vec<_> = reached
            .iter()
            .skip(1)
            .filter_map(|id| rig.host.context().read_response(*id))
            .filter(|r| !area.contains_rect(r.interact_rect))
            .map(|r| r.interact_rect)
            .collect();
        println!(
            "controller-traps: {name}: {} stops reached, {} outside the window at {area:?}",
            reached.len(),
            outside.len()
        );
        if !outside.is_empty() || reached.len() < 2 {
            failures.push(format!(
                "{name}: of {} stops reached, these lie outside the window: {outside:?}",
                reached.len()
            ));
        }
        let closed = rig.pad(&[MenuNav::Back]);
        if closed.texts.iter().any(|t| t.text == inside) {
            failures.push(format!("{name}: B left the window open"));
        }
        if !in_lab(&rig) || closed.notice.is_some() {
            failures.push(format!(
                "{name}: B left the lab or was refused ({:?}, {:?})",
                rig.shell.screen, closed.notice
            ));
        }
        // With nothing open and an edit pending, B is refused as before.
        rig.shell
            .lab_armour(0, mercs_campaign::lab::ArmourSide::Front, -1);
        let refused = rig.pad(&[MenuNav::Back]);
        if !in_lab(&rig) || refused.notice.is_none() {
            failures.push(format!("{name}: B with work pending was not refused"));
        }
    }
    // The touch frame's ADD EQUIPMENT and COST DETAILS.
    for (key, value, closed) in [
        (screens::TOUCH_LAB_STEP, Some(1usize), "ADD EQUIPMENT"),
        ("touch-lab-costs", None, "COST DETAILS"),
    ] {
        let mut rig = Rig::new(&archive, Display::Touch, "back");
        rig.lab();
        let name = format!("{} {closed}", rig.name);
        rig.look();
        rig.host.context().data_mut(|d| match value {
            Some(step) => d.insert_temp(egui::Id::new(key), step),
            None => d.insert_temp(egui::Id::new(key), true),
        });
        rig.look();
        rig.pad(&[MenuNav::Back]);
        let step = rig
            .host
            .context()
            .data(|d| d.get_temp::<usize>(egui::Id::new(screens::TOUCH_LAB_STEP)))
            .unwrap_or(0);
        let costs = rig
            .host
            .context()
            .data(|d| d.get_temp::<bool>(egui::Id::new("touch-lab-costs")))
            .unwrap_or(false);
        if !in_lab(&rig) || step != 0 || costs {
            failures.push(format!(
                "{name}: B did not go back to the slots (screen {:?}, step {step}, costs {costs})",
                rig.shell.screen
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **A design's paint walks and steps with the pad** (ADR 0287): in a
/// working copy of a stock Mech (no identity, as Instant Action's EDIT A
/// COPY opens one), on the desktop at 1280 by 720 and 1920 by 1080 and on
/// the phone's frame's PAINT step, the pad's walk from its first stop
/// reaches the scheme's control in view, Right steps the scheme on and Left
/// back with the ring kept on it, and the number steps down from its
/// default 01. The copy's livery is what changed; the lab's edits are not.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_designs_paint_walks_and_steps() {
    let archive = archive();
    crate::remake::set_career_models(true);
    let mut failures = Vec::new();
    for display in DISPLAYS {
        let mut rig = Rig::new(&archive, display, "paint");
        let mut mech = rig.shell.career.as_ref().unwrap().hangar[0].clone();
        mech.identity = None;
        rig.shell = Shell::design_lab(
            SaveStore::new(rig.root.join("design-lab")),
            mech,
            mercs_server::design::catalogue(),
            "YOU",
            "Self-test",
        );
        let name = rig.name.clone();
        if rig.touch() {
            rig.look();
            rig.host
                .context()
                .data_mut(|d| d.insert_temp(egui::Id::new(screens::TOUCH_LAB_STEP), 5usize));
        }
        let seen = rig.look();
        rig.still(&seen, &format!("paint-{}", display.name()));
        // The scheme's control: the desktop's first `<`, the touch row's
        // stepper.
        let scheme_stop = if rig.touch() {
            Some(egui::Id::new(("touch-lab-paint", "SCHEME")))
        } else {
            rig.stop_of("<", true)
        };
        let Some(scheme_stop) = scheme_stop else {
            failures.push(format!("{name}: no paint drawn"));
            continue;
        };
        let reached = rig.walk(&|rig, seen| {
            rig.focus() == Some(scheme_stop)
                && rig
                    .host
                    .context()
                    .read_response(scheme_stop)
                    .is_some_and(|r| seen.screen.contains_rect(r.interact_rect))
        });
        if let Err(tried) = &reached {
            failures.push(format!(
                "{name}: the walk did not reach the scheme ({} stops)",
                tried.len()
            ));
            continue;
        }
        // The walk's own steps may step a value on its way (an armour
        // stepper is one too): the edits are counted from here.
        let edits = rig.shell.lab_edits().len();
        let scheme = |rig: &Rig| rig.shell.design_livery().scheme;
        let start = scheme(&rig);
        rig.put_focus(scheme_stop);
        rig.pad(&[MenuNav::Right]);
        let on = scheme(&rig);
        rig.put_focus(scheme_stop);
        rig.pad(&[MenuNav::Left]);
        let back = scheme(&rig);
        println!("controller-traps: {name}: scheme {start:?}, Right {on:?}, Left {back:?}");
        if on == start || back != start {
            failures.push(format!(
                "{name}: Right and Left gave {on:?} then {back:?} from {start:?}"
            ));
        }
        if rig.focus() != Some(scheme_stop) {
            failures.push(format!("{name}: a step moved the ring off the scheme"));
        }
        // The number, one down from where it stands (its default 01, or
        // what the walk's own Right on it left): the pad's Down from the
        // scheme comes to it (the touch row's stepper, the desktop's second
        // row's `<`).
        rig.put_focus(scheme_stop);
        let seen = rig.pad(&[MenuNav::Down]);
        println!(
            "controller-traps: {name}: Down from the scheme rests on {:?}",
            seen.focus
        );
        let number_stop = rig.focus().filter(|&id| {
            if rig.touch() {
                id == egui::Id::new(("touch-lab-paint", "NUMBER"))
            } else {
                seen.focus.as_deref() == Some("<")
            }
        });
        let Some(number_stop) = number_stop else {
            failures.push(format!("{name}: no number drawn"));
            continue;
        };
        let was = rig.shell.design_livery().number.unwrap_or(1);
        rig.put_focus(number_stop);
        rig.pad(&[MenuNav::Left]);
        let number = rig.shell.design_livery().number;
        println!("controller-traps: {name}: number {was:02}, Left {number:?}");
        if number != Some(was - 1) {
            failures.push(format!(
                "{name}: Left on the number gave {number:?}: {:?}, the ring on {:?}",
                rig.shell.design_livery(),
                rig.look().focus
            ));
        }
        if rig.shell.lab_edits().len() != edits {
            failures.push(format!("{name}: paint made an edit"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// One stop of a walk: the control, the row it stands on, its words.
type Stop = (egui::Id, Option<String>, String);

impl Rig<'_> {
    /// **A look once the list has followed the focus**: looks until the
    /// focused control stands whole inside its clip, top to bottom, or 600
    /// ms have passed. A scroll after the focus eases by the host's clock,
    /// not by passes (`settle`).
    fn settled(&mut self) -> Look {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(600);
        loop {
            let seen = self.look();
            let whole = self
                .focus()
                .and_then(|id| self.host.context().read_response(id))
                .is_some_and(|r| {
                    r.interact_rect.top() <= r.rect.top() + 0.5
                        && r.interact_rect.bottom() >= r.rect.bottom() - 0.5
                });
            if whole || std::time::Instant::now() >= until {
                return seen;
            }
        }
    }

    /// The pad's stop level with `rect` (a row's words): among the last
    /// pass's enabled controls that take the focus and show, the one whose
    /// height spans `rect`'s middle, nearest it across.
    fn stop_level_with(&self, rect: egui::Rect) -> Option<egui::Id> {
        let y = rect.center().y;
        self.host.context().viewport(|viewport| {
            let mut best: Option<(f32, egui::Id)> = None;
            for (_, widgets) in viewport.prev_pass.widgets.layers() {
                for w in widgets {
                    let r = w.interact_rect;
                    let drag_only = w.sense.senses_drag() && !w.sense.senses_click();
                    if !w.enabled
                        || !w.sense.is_focusable()
                        || drag_only
                        || !r.is_positive()
                        || r.width().min(r.height()) < 8.0
                        || !(r.top()..=r.bottom()).contains(&y)
                    {
                        continue;
                    }
                    let across = if r.x_range().contains(rect.center().x) {
                        0.0
                    } else {
                        (r.left() - rect.center().x)
                            .abs()
                            .min((r.right() - rect.center().x).abs())
                    };
                    if best.is_none_or(|(least, _)| across <= least) {
                        best = Some((across, w.id));
                    }
                }
            }
            best.map(|(_, id)| id)
        })
    }

    /// The row of `rows` the stop `id` stands on: those words drawn whole
    /// level with it (their middle within its height and 16 points), the
    /// nearest across.
    fn row_of(&self, seen: &Look, id: egui::Id, rows: &[String]) -> Option<String> {
        let at = self.host.context().read_response(id)?.interact_rect;
        if !at.is_positive() {
            return None;
        }
        seen.texts
            .iter()
            .filter(|t| rows.contains(&t.text))
            .filter(|t| t.clip.contains_rect(t.rect) && seen.screen.contains_rect(t.rect))
            .filter(|t| at.expand(16.0).y_range().contains(t.rect.center().y))
            .min_by(|a, b| {
                let across = |t: &&Shown| {
                    if at.x_range().contains(t.rect.center().x) {
                        0.0
                    } else {
                        (t.rect.left() - at.right())
                            .abs()
                            .min((at.left() - t.rect.right()).abs())
                    }
                };
                across(a).total_cmp(&across(b))
            })
            .map(|t| t.text.clone())
    }

    /// **The pad's walk down from `start`**: Down after Down, each stop
    /// with the row of `rows` it stands on once the list has followed it,
    /// until `done` says so, the walk stands still, or `limit` steps.
    fn walk_down(
        &mut self,
        start: egui::Id,
        rows: &[String],
        limit: usize,
        done: &dyn Fn(&Self, &[Stop]) -> bool,
    ) -> Vec<Stop> {
        self.put_focus(start);
        let mut seen = self.settled();
        let mut stops: Vec<Stop> = Vec::new();
        let mut at = start;
        loop {
            let row = self.row_of(&seen, at, rows);
            stops.push((at, row, seen.focus.clone().unwrap_or_default()));
            if done(self, &stops) || stops.len() > limit {
                return stops;
            }
            self.pad(&[MenuNav::Down]);
            seen = self.settled();
            match self.focus() {
                Some(next) if next != at => at = next,
                _ => return stops,
            }
        }
    }
}

/// **A walk down a list reached every row in order**: the rows its stops
/// stood on are `rows`, and the stop after the last row lies off the list.
/// The report's line, or the failure's.
fn judge_list(name: &str, stops: &[Stop], rows: &[String]) -> Result<String, String> {
    let reached: Vec<&String> = stops.iter().filter_map(|s| s.1.as_ref()).collect();
    let first_wrong = rows
        .iter()
        .zip(&reached)
        .position(|(want, got)| want != *got)
        .or((reached.len() != rows.len()).then_some(reached.len().min(rows.len())));
    let left = stops
        .iter()
        .skip_while(|s| s.1.is_none())
        .find(|s| s.1.is_none())
        .map_or("nothing", |s| s.2.as_str());
    let last: Vec<&str> = stops
        .iter()
        .rev()
        .take(5)
        .rev()
        .map(|s| s.1.as_deref().unwrap_or(s.2.as_str()))
        .collect();
    match first_wrong {
        None => Ok(format!(
            "{name}: the walk reached all {} rows in order, then {left:?}",
            rows.len()
        )),
        Some(at) => Err(format!(
            "{name}: the walk reached {} of {} rows in order (first wrong at row {at}), then \
             {left:?}; its last stops {last:?}",
            at,
            rows.len()
        )),
    }
}

/// The pad's stop on the first row of `rows` drawn whole, the leftmost
/// such words (the desktop store's market and the Mechlab's inventory
/// stand at the left).
fn first_row_stop(rig: &mut Rig, rows: &[String]) -> Option<egui::Id> {
    let seen = rig.look();
    let first = rows.first()?;
    let words = seen
        .texts
        .iter()
        .filter(|t| t.text == *first)
        .filter(|t| t.clip.contains_rect(t.rect) && seen.screen.contains_rect(t.rect))
        .min_by(|a, b| a.rect.left().total_cmp(&b.rect.left()))?
        .rect;
    rig.stop_level_with(words)
}

/// **The list's walk, one place on one display**: the pad's walk down
/// from the first row of `rows`, printed and judged.
fn walk_list(rig: &mut Rig, place: &str, rows: &[String], failures: &mut Vec<String>) {
    let name = format!("{} {place}", rig.name);
    let Some(start) = first_row_stop(rig, rows) else {
        failures.push(format!(
            "{name}: no stop on the first row {:?}",
            rows.first()
        ));
        return;
    };
    let stops = rig.walk_down(start, rows, rows.len() + 8, &|_, stops| {
        // Off the list after a row on it.
        stops.iter().any(|s| s.1.is_some()) && stops.last().is_some_and(|s| s.1.is_none())
    });
    match judge_list(&name, &stops, rows) {
        Ok(line) => println!("controller-traps: {line}"),
        Err(line) => {
            println!("controller-traps: FAIL {line}");
            failures.push(line);
        }
    }
}

/// **Trap five: a pad walks a long list past its fold.** Down from the
/// first row of the store's market (59 rows in the review's career) and of
/// the Mechlab's inventory (the touch frame's ADD EQUIPMENT), at 1280x720
/// and on the touch frame: every row is reached in order, each shown as
/// it is reached, and only the last row's step leaves the list. Before,
/// the walk left at the fold for the commit under the list.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_pad_walks_a_long_list() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        // The store's market.
        let mut rig = Rig::new(&archive, display, "long-list");
        let rows: Vec<String> = rig.shell.store_view().offered.iter().map(title).collect();
        walk_list(&mut rig, "store market", &rows, &mut failures);
        // The Mechlab's inventory.
        let mut rig = Rig::new(&archive, display, "long-list");
        // Rows enough to pass the fold: a ton for each of several weapons
        // (copies of one would be one row).
        for name in [
            "aiarrow", "ailrm20", "aiac10", "ailrm15", "aiac5", "ailrm10",
        ] {
            rig.shell
                .career
                .as_mut()
                .unwrap()
                .inventory
                .push(mercs_campaign::career::Item {
                    class: mercs_campaign::career::ItemClass::Ammunition,
                    catalog_index: catalogue_row(name),
                    value: 20_000,
                    installed: None,
                    damaged: false,
                });
        }
        open_screen(&mut rig, "mechlab");
        // A row the touch frame cannot fit shows its FIT dark, no stop
        // (the desktop's says why at its stop).
        let touch = rig.touch();
        let rows: Vec<String> = rig
            .view()
            .inventory
            .iter()
            .filter(|i| !touch || i.place_refusal.is_none())
            .map(|i| i.label.clone())
            .collect();
        if rows.len() < 5 {
            failures.push(format!(
                "{}: the inventory has {} rows, too few to pass a fold",
                rig.name,
                rows.len()
            ));
        }
        walk_list(&mut rig, "lab inventory", &rows, &mut failures);
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **Trap five, the Mechlab's right column**: at 1280x720 the column
/// scrolls above the bar (ADR 0295), COST DETAILS under its fold when the
/// section's rows are many. With each of the Mech's eight sections chosen,
/// the pad's walk down from the column's first stop reaches the line of
/// ALLOCATE REMAINING ARMOUR and COST DETAILS before it leaves the column,
/// and Right steps from the one, live or dark, to the other; which sections
/// had the line under the fold is printed. Before, the walk stopped on a greyed armour step's
/// tooltip text, and could not pass the fold.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_pad_walks_the_lab_column_to_cost_details() {
    let archive = archive();
    let mut failures = Vec::new();
    let mut folded = 0;
    for section in 0..8 {
        let mut rig = Rig::new(&archive, Display::Desktop(1280, 720), "column");
        rig.lab();
        rig.shell.select_lab_section(section);
        let seen = rig.look();
        let name = format!("{} section {section}", rig.name);
        // The column stands right of 1328 points, above the bar and under
        // the tabs (whose last can reach past 1320 when the top line is
        // short enough to leave them their full width).
        let (left, bottom) = (1320.0, seen.screen.bottom() - theme::frame::BOTTOM_BAR);
        let top = seen.screen.top() + theme::frame::TOP_BAR;
        let under_fold = !seen.texts.iter().any(|t| {
            t.text == "COST DETAILS"
                && t.clip.contains_rect(t.rect)
                && seen.screen.contains_rect(t.rect)
        });
        folded += usize::from(under_fold);
        let start = rig.host.context().viewport(|viewport| {
            let mut best: Option<(egui::Rect, egui::Id)> = None;
            for (_, widgets) in viewport.prev_pass.widgets.layers() {
                for w in widgets {
                    let r = w.interact_rect;
                    let drag_only = w.sense.senses_drag() && !w.sense.senses_click();
                    if !w.enabled
                        || !w.sense.is_focusable()
                        || drag_only
                        || !r.is_positive()
                        || r.width().min(r.height()) < 8.0
                        || r.left() < left
                        || r.top() < top
                        || r.top() >= bottom
                    {
                        continue;
                    }
                    if best.is_none_or(|(b, _)| {
                        r.top() < b.top() - 8.0 || (r.top() <= b.top() + 8.0 && r.left() < b.left())
                    }) {
                        best = Some((r, w.id));
                    }
                }
            }
            best.map(|(_, id)| id)
        });
        let Some(start) = start else {
            failures.push(format!("{name}: no stop in the right column"));
            continue;
        };
        let in_column = |rig: &Rig, id: egui::Id| {
            rig.host
                .context()
                .read_response(id)
                .is_some_and(|r| r.rect.left() >= left)
        };
        let fill = "ALLOCATE REMAINING ARMOUR";
        let mut stops = rig.walk_down(start, &[], 80, &|rig, stops| {
            stops.last().is_some_and(|s| {
                let here = Some(s.2.clone());
                on(&here, "COST DETAILS") || on(&here, fill) || !in_column(rig, s.0)
            })
        });
        if stops.last().is_some_and(|s| on(&Some(s.2.clone()), fill)) {
            rig.pad(&[MenuNav::Right]);
            let seen = rig.settled();
            if let Some(id) = rig.focus() {
                stops.push((id, None, seen.focus.unwrap_or_default()));
            }
        }
        let words: Vec<&str> = stops.iter().map(|s| s.2.as_str()).collect();
        let reached = stops
            .last()
            .is_some_and(|s| on(&Some(s.2.clone()), "COST DETAILS"));
        let line = format!(
            "{name} column (COST DETAILS {} the fold at the start): {} stops, COST DETAILS {}: \
             {words:?}",
            if under_fold { "under" } else { "above" },
            stops.len(),
            if reached { "reached" } else { "never reached" }
        );
        println!(
            "controller-traps: {}{line}",
            if reached { "" } else { "FAIL " }
        );
        if !reached {
            failures.push(line);
        }
    }
    println!("controller-traps: COST DETAILS started under the fold in {folded} of 8 sections");
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **The Mechlab's ARMOUR and STRUCTURE line**: the pad steps from the one's
/// button to the other's with Right and back with Left, in a career's lab
/// (RETURN KIT) and in a design's, at 1920x1080 and 1280x720.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_the_armour_and_structure_line_is_walked_across() {
    use mercs_campaign::career::{Item, ItemClass};
    let archive = archive();
    let mut failures = Vec::new();
    for (width, height) in [(1920, 1080), (1280, 720)] {
        for design in [false, true] {
            let mut rig = Rig::new(&archive, Display::Desktop(width, height), "kinds");
            for catalog_index in [8, 7] {
                rig.shell.career.as_mut().unwrap().inventory.push(Item {
                    class: ItemClass::Equipment,
                    catalog_index,
                    value: 10_000,
                    installed: None,
                    damaged: false,
                });
            }
            rig.lab();
            if design {
                rig.design();
            } else {
                for kit in ["Endo steel", "Ferro-fibrous armour"] {
                    let view = rig.view();
                    let at = view.inventory.iter().find(|i| i.label == kit).unwrap();
                    rig.shell.lab_place(at.index, 0);
                }
            }
            let name = format!("{} {}", rig.name, if design { "design" } else { "career" });
            let seen = rig.look();
            let title = |words: &str| {
                seen.texts
                    .iter()
                    .filter(|t| t.text == words && t.rect.left() > seen.screen.width() * 0.68)
                    .map(|t| t.rect)
                    .next_back()
            };
            let (Some(armour), Some(structure)) = (title("ARMOUR"), title("STRUCTURE")) else {
                failures.push(format!("{name}: no ARMOUR or no STRUCTURE"));
                continue;
            };
            // Each kind's button: the first right of its title on its line.
            let button = |rig: &Rig, from: egui::Rect| {
                (0..60).find_map(|step| {
                    let left = from.right() + step as f32 * 8.0;
                    let cell = egui::Rect::from_min_max(
                        egui::pos2(left, from.center().y - 14.0),
                        egui::pos2(left + 16.0, from.center().y + 14.0),
                    );
                    rig.stop_in(cell)
                })
            };
            let (Some(first), Some(second)) = (button(&rig, armour), button(&rig, structure))
            else {
                failures.push(format!("{name}: a kind has no button"));
                continue;
            };
            rig.put_focus(first);
            rig.pad(&[MenuNav::Right]);
            let over = rig.focus();
            rig.pad(&[MenuNav::Left]);
            let back = rig.focus();
            if first == second || over != Some(second) || back != Some(first) {
                failures.push(format!(
                    "{name}: Right from ARMOUR's button to {over:?} (STRUCTURE's {second:?}), Left back to {back:?} ({first:?})"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **Trap five on the shell's other lists**: Options, Personnel and the
/// saved games, at 1280x720 and on the touch frame. On each, the scroll
/// area that hides the most controls under its fold is walked down from
/// its first stop shown: the walk reaches a control that started under the
/// fold, its words shown when it does, before it leaves the area. A screen
/// whose lists all fit is printed and passes; at least two screens must
/// have had a fold to walk past.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_pad_walks_the_other_long_lists() {
    let archive = archive();
    let mut failures = Vec::new();
    let mut crossed_on = Vec::new();
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        for screen in ["options", "personnel", "saves"] {
            let mut rig = Rig::new(&archive, display, screen);
            match screen {
                "options" => {
                    rig.shell.open_options();
                }
                "personnel" => {
                    rig.shell.select_tab(mercs_shell::Tab::Personnel);
                }
                _ => {
                    rig.shell.open_saves();
                }
            }
            rig.look();
            let name = rig.name.clone();
            // The areas: egui's drag-only surface over a scroll area's view,
            // with the controls its clip hides under the fold.
            let (view, hidden, start) = rig.host.context().viewport(|viewport| {
                let widgets: Vec<_> = viewport
                    .prev_pass
                    .widgets
                    .layers()
                    .filter(|(layer, _)| layer.order != egui::Order::Tooltip)
                    .flat_map(|(layer, ws)| ws.iter().map(move |w| (*layer, *w)))
                    .collect();
                let stop = |w: &egui::WidgetRect| {
                    w.enabled
                        && w.sense.is_focusable()
                        && (w.sense.senses_click() || !w.sense.senses_drag())
                        && w.rect.width().min(w.rect.height()) >= 8.0
                };
                let mut best: Option<(egui::Rect, Vec<egui::Id>)> = None;
                for (layer, area) in &widgets {
                    let v = area.interact_rect;
                    if !(area.enabled
                        && area.sense.senses_drag()
                        && !area.sense.senses_click()
                        && v.is_positive())
                    {
                        continue;
                    }
                    let under: Vec<egui::Id> = widgets
                        .iter()
                        .filter(|(l, w)| {
                            let shown = w.interact_rect;
                            l == layer
                                && stop(w)
                                && (!shown.is_positive() || shown.height() < 8.0)
                                && (shown.max.y - v.max.y).abs() <= 4.0
                                && w.rect.min.y >= v.max.y - 4.0
                                && w.rect.max.x > v.min.x
                                && w.rect.min.x < v.max.x
                        })
                        .map(|(_, w)| w.id)
                        .collect();
                    if best.as_ref().is_none_or(|(_, b)| under.len() > b.len()) {
                        best = Some((v, under));
                    }
                }
                let (view, hidden) = best.unwrap_or((egui::Rect::NOTHING, Vec::new()));
                let start = widgets
                    .iter()
                    .filter(|(_, w)| {
                        stop(w)
                            && w.interact_rect.is_positive()
                            && w.interact_rect.height() >= 8.0
                            && view.contains(w.interact_rect.center())
                    })
                    .min_by(|(_, a), (_, b)| {
                        (a.interact_rect.top(), a.interact_rect.left())
                            .partial_cmp(&(b.interact_rect.top(), b.interact_rect.left()))
                            .unwrap()
                    })
                    .map(|(_, w)| w.id);
                (view, hidden, start)
            });
            if hidden.is_empty() {
                println!("controller-traps: {name}: no list passes its fold here");
                continue;
            }
            let Some(start) = start else {
                failures.push(format!("{name}: no stop shown in the list at {view:?}"));
                continue;
            };
            let stops = rig.walk_down(start, &[], 120, &|rig, stops| {
                stops.last().is_some_and(|s| {
                    !rig.host
                        .context()
                        .read_response(s.0)
                        .is_some_and(|r| view.expand(4.0).contains(r.interact_rect.center()))
                })
            });
            let crossed: Vec<&Stop> = stops.iter().filter(|s| hidden.contains(&s.0)).collect();
            let blank = crossed.iter().filter(|s| s.2.is_empty()).count();
            let last: Vec<&str> = stops
                .iter()
                .rev()
                .take(4)
                .rev()
                .map(|s| s.2.as_str())
                .collect();
            println!(
                "controller-traps: {name}: {} under the fold at the start, the walk's {} stops \
                 reached {} of them ({blank} not shown), then {last:?}",
                hidden.len(),
                stops.len(),
                crossed.len()
            );
            if crossed.is_empty() || blank > 0 {
                failures.push(format!(
                    "{name}: the walk crossed the fold to {} of {} hidden stops, {blank} not shown: \
                     {last:?}",
                    crossed.len(),
                    hidden.len()
                ));
            } else {
                crossed_on.push(name);
            }
        }
    }
    println!("controller-traps: the walk crossed a fold on {crossed_on:?}");
    if crossed_on.len() < 2 {
        failures.push(format!(
            "fewer than two lists with a fold were walked: {crossed_on:?}"
        ));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

impl Rig<'_> {
    /// **Presses of `nav`, one after another, until `wanted`**, each look
    /// settled: the count, or `None` when the focus stood still or `limit`
    /// passed; and the stops' words.
    fn presses_until(
        &mut self,
        nav: MenuNav,
        limit: usize,
        wanted: &dyn Fn(&Self, &Look) -> bool,
    ) -> (Option<usize>, Vec<String>) {
        let mut words = Vec::new();
        for count in 1..=limit {
            let was = self.focus();
            self.pad(&[nav]);
            let seen = self.settled();
            words.push(seen.focus.clone().unwrap_or_default());
            if wanted(self, &seen) {
                return (Some(count), words);
            }
            if self.focus() == was {
                break;
            }
        }
        (None, words)
    }

    /// Whether the focus rests on `id`, shown whole in its clip.
    fn on_whole(&self, id: egui::Id) -> bool {
        self.focus() == Some(id)
            && self.host.context().read_response(id).is_some_and(|r| {
                r.interact_rect.is_positive()
                    && r.interact_rect.top() <= r.rect.top() + 0.5
                    && r.interact_rect.bottom() >= r.rect.bottom() - 0.5
            })
    }

    /// The row of a list in the middle of `rows`: walked down to from the
    /// first, and pressed with A when `press`. The stop, and the presses of
    /// Down it took.
    fn pick_middle(&mut self, rows: &[String], press: bool) -> Option<(egui::Id, usize)> {
        let want = rows.get(rows.len() / 2)?.clone();
        let first = first_row_stop(self, rows)?;
        let stops = self.walk_down(first, rows, rows.len() + 8, &|_, stops| {
            stops
                .last()
                .is_some_and(|s| s.1.as_deref() == Some(want.as_str()))
        });
        let last = stops.last()?;
        if last.1.as_deref() != Some(want.as_str()) {
            let walked: Vec<_> = stops.iter().map(|s| (s.1.clone(), s.2.clone())).collect();
            println!(
                "panel-jump: {} no stop on {want:?}; the walk {walked:?}",
                self.name
            );
            return None;
        }
        let picked = last.0;
        if !press {
            return Some((picked, stops.len() - 1));
        }
        // A on a store row opens the quantity window; B puts it away and
        // the ring comes back to the row, picked.
        self.pad(&[MenuNav::Accept]);
        self.pad(&[MenuNav::Back]);
        self.settled();
        if self.focus() != Some(picked) {
            let now = self.look().focus;
            println!(
                "panel-jump: {} A on {want:?} moved the focus to {now:?}",
                self.name
            );
        }
        Some((self.focus()?, stops.len() - 1))
    }
}

/// **LT and RT jump between a screen's panels and come back to the same
/// row** (the controller's panels with a memory). From a row picked in the
/// middle of the store's market (59 rows), at 1280x720 and on the touch
/// frame: one RT reaches BUY ONE and one LT comes back to the picked row,
/// shown whole. On the desktop Mechlab, from an inventory row: RT to a
/// section's card, RT to the right column, two LT back to the row; and on
/// Personnel, RT from the crew list into the next column and LT back.
/// Before, the triggers did nothing in the shell, and the walk from the
/// market's middle to BUY ONE took 30 presses of Down (and never reached
/// it on the touch frame).
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_trigger_jumps_between_panels() {
    let archive = archive();
    let mut failures = Vec::new();
    let mut check = |ok: bool, line: String| {
        println!("panel-jump: {}{line}", if ok { "" } else { "FAIL " });
        if !ok {
            failures.push(line);
        }
    };
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        // The store's market.
        let mut rig = Rig::new(&archive, display, "panels-store");
        let name = rig.name.clone();
        let rows: Vec<String> = rig.shell.store_view().offered.iter().map(title).collect();
        let Some((pick, down)) = rig.pick_middle(&rows, true) else {
            check(false, format!("{name} store: no row picked in the middle"));
            continue;
        };
        println!(
            "panel-jump: {name} store: {} rows, row {} picked after {down} Down",
            rows.len(),
            rows.len() / 2
        );
        let (there, words) =
            rig.presses_until(MenuNav::NextPanel, 6, &|_, seen| on(&seen.focus, "BUY ONE"));
        check(
            there == Some(1),
            format!("{name} store: RT presses from the picked row to BUY ONE: {there:?} {words:?}"),
        );
        let (back, words) =
            rig.presses_until(MenuNav::PreviousPanel, 6, &|rig, _| rig.on_whole(pick));
        check(
            there.is_some() && back == Some(1),
            format!(
                "{name} store: LT presses from BUY ONE back to the picked row: {back:?} {words:?}"
            ),
        );
        // RT again comes back to BUY ONE, the panel's own memory.
        let (again, words) =
            rig.presses_until(MenuNav::NextPanel, 6, &|_, seen| on(&seen.focus, "BUY ONE"));
        check(
            again == Some(1),
            format!("{name} store: RT again to BUY ONE: {again:?} {words:?}"),
        );
        if rig.touch() {
            continue;
        }

        // The desktop Mechlab's inventory.
        let mut rig = Rig::new(&archive, display, "panels-lab");
        rig.lab();
        let rows: Vec<String> = rig
            .view()
            .inventory
            .iter()
            .map(|i| i.label.clone())
            .collect();
        let sections: Vec<String> = rig
            .view()
            .sections
            .iter()
            .map(|s| s.name.to_uppercase())
            .collect();
        let Some((row, down)) = rig.pick_middle(&rows, false) else {
            check(false, format!("{name} lab: no inventory row picked"));
            continue;
        };
        println!(
            "panel-jump: {name} lab: {} rows, row {} picked after {down} Down",
            rows.len(),
            rows.len() / 2
        );
        let card = |_: &Rig, seen: &Look| {
            seen.focus
                .as_deref()
                .is_some_and(|f| f.split(" | ").any(|p| sections.iter().any(|s| s == p)))
        };
        let (to_card, words) = rig.presses_until(MenuNav::NextPanel, 6, &card);
        check(
            to_card == Some(1),
            format!(
                "{name} lab: RT presses from the row to a section's card: {to_card:?} {words:?}"
            ),
        );
        let column = rig
            .host
            .context()
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("lab-right-column")))
            .unwrap_or(egui::Rect::NOTHING);
        let in_column = |rig: &Rig, _: &Look| {
            rig.focus()
                .and_then(|id| rig.host.context().read_response(id))
                .is_some_and(|r| column.contains(r.interact_rect.center()))
        };
        let (to_column, words) = rig.presses_until(MenuNav::NextPanel, 6, &in_column);
        check(
            to_column == Some(1),
            format!(
                "{name} lab: RT presses from the card to the right column: {to_column:?} {words:?}"
            ),
        );
        let (back, words) =
            rig.presses_until(MenuNav::PreviousPanel, 6, &|rig, _| rig.on_whole(row));
        check(
            to_column.is_some() && back == Some(2),
            format!(
                "{name} lab: LT presses from the right column back to the row: {back:?} {words:?}"
            ),
        );

        // Personnel: its three columns. RT from nothing focused goes to the
        // first, the company roster; RT again to the next; LT back.
        let mut rig = Rig::new(&archive, display, "panels-personnel");
        rig.shell.select_tab(mercs_shell::Tab::Personnel);
        rig.settled();
        let across = |rig: &Rig| {
            rig.focus()
                .and_then(|id| rig.host.context().read_response(id))
                .map_or(f32::NAN, |r| r.interact_rect.center().x)
        };
        rig.pad(&[MenuNav::NextPanel]);
        rig.settled();
        let (first, from) = (rig.focus(), across(&rig));
        check(
            first.is_some() && from < 624.0 * 1280.0 / 1920.0,
            format!("{name} personnel: RT from nothing focused to the roster column: at x {from}"),
        );
        let (over, words) =
            rig.presses_until(MenuNav::NextPanel, 3, &|rig, _| across(rig) > from + 200.0);
        check(
            over == Some(1),
            format!(
                "{name} personnel: RT presses from the roster to the next column: {over:?} {words:?}"
            ),
        );
        let (back, words) =
            rig.presses_until(MenuNav::PreviousPanel, 3, &|rig, _| rig.focus() == first);
        check(
            over.is_some() && back == Some(1),
            format!("{name} personnel: LT presses back to the roster's stop: {back:?} {words:?}"),
        );
    }
    // The saved games: a jump into the footer starts on LOAD, not on its
    // left-most DELETE (which acts at once).
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        let mut rig = Rig::new(&archive, display, "panels-saves");
        let name = rig.name.clone();
        rig.shell.open_saves();
        let seen = rig.settled();
        if !seen.texts.iter().any(|t| t.text == "LOAD") {
            println!("panel-jump: {name} saves: no LOAD (no saves in this fixture), not checked");
            continue;
        }
        let (load, words) =
            rig.presses_until(MenuNav::NextPanel, 3, &|_, seen| on(&seen.focus, "LOAD"));
        let deleted = words.iter().any(|w| w.split(" | ").any(|p| p == "DELETE"));
        check(
            load.is_some() && !deleted,
            format!("{name} saves: RT presses to LOAD: {load:?} {words:?}"),
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The pad's stop on the row `words` drawn whole, the left-most such words
/// or the right-most (the desktop's owned list stands right of the market).
fn row_stop(rig: &mut Rig, words: &str, rightmost: bool) -> Option<egui::Id> {
    let seen = rig.look();
    let mut shown: Vec<egui::Rect> = seen
        .texts
        .iter()
        .filter(|t| t.text == words)
        .filter(|t| t.clip.contains_rect(t.rect) && seen.screen.contains_rect(t.rect))
        .map(|t| t.rect)
        .collect();
    shown.sort_by(|a, b| a.left().total_cmp(&b.left()));
    let at = if rightmost {
        shown.last()
    } else {
        shown.first()
    }?;
    rig.stop_level_with(*at)
}

/// **A walk off a store's list settles on its commit first** (the touch
/// store's walk to BUY ONE). From a row picked with A in the middle of the
/// market (59 rows), in the middle of the owned list, and on its damaged
/// row, at 1280x720 and on the touch frame: Down after Down walks the rest
/// of the list, and the first stop off it is the list's commit, BUY ONE or
/// SELL ONE; its FIVE is one step on from there, and RT from the pick lands
/// on the commit too. Every stop from the list's last rows on is printed,
/// with the places of the last row and of the bar's buttons. Before, on the
/// touch frame the walk left the market for BUY FIVE and never reached BUY
/// ONE.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_walk_off_a_store_list_settles_on_its_commit() {
    let archive = archive();
    let mut failures = Vec::new();
    let mut check = |ok: bool, line: String| {
        println!("store-walk: {}{line}", if ok { "" } else { "FAIL " });
        if !ok {
            failures.push(line);
        }
    };
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        for (list, owned) in [("market", false), ("owned", true), ("owned damaged", true)] {
            let mut rig = Rig::new(
                &archive,
                display,
                &format!("store-walk-{}", list.replace(' ', "-")),
            );
            let name = format!("{} {list}", rig.name);
            let touch = rig.touch();
            if touch && owned {
                rig.host.context().data_mut(|d| {
                    d.insert_temp(egui::Id::new(screens::TOUCH_STORE_OWNED), 1usize);
                });
            }
            rig.settled();
            let view = rig.shell.store_view();
            let lines = if owned { &view.owned } else { &view.offered };
            let rows: Vec<String> = lines.iter().map(title).collect();
            let at = if list == "owned damaged" {
                lines.iter().position(|l| l.condition == "DAMAGED")
            } else {
                Some(rows.len() / 2)
            };
            let Some(at) = at else {
                check(
                    false,
                    format!("{name}: no row to pick among {}", rows.len()),
                );
                continue;
            };
            let want = rows[at].clone();
            let (commit, five) = if owned {
                ("SELL ONE", "SELL FIVE")
            } else {
                ("BUY ONE", "BUY FIVE")
            };
            // The row picked as a pad picks it: Down from the first row to
            // it, and A.
            let Some(first) = row_stop(&mut rig, &rows[0], owned && !touch) else {
                check(
                    false,
                    format!("{name}: no stop on the first row {:?}", rows[0]),
                );
                continue;
            };
            let stops = rig.walk_down(first, &rows, rows.len() + 8, &|_, stops| {
                stops
                    .last()
                    .is_some_and(|s| s.1.as_deref() == Some(want.as_str()))
            });
            if stops.last().and_then(|s| s.1.as_deref()) != Some(want.as_str()) {
                check(
                    false,
                    format!("{name}: the walk never stood on row {at} {want:?}"),
                );
                continue;
            }
            // A opens the quantity window, B puts it away, the row picked.
            rig.pad(&[MenuNav::Accept]);
            rig.pad(&[MenuNav::Back]);
            rig.settled();
            let Some(pick) = rig.focus() else {
                check(false, format!("{name}: A on row {at} left no focus"));
                continue;
            };
            // RT from the pick lands on the commit too (before the walk, so
            // the panel's memory is not the walk's).
            let (there, words) =
                rig.presses_until(MenuNav::NextPanel, 4, &|_, seen| on(&seen.focus, commit));
            check(
                there == Some(1),
                format!("{name}: RT presses from the pick to {commit}: {there:?} {words:?}"),
            );
            rig.put_focus(pick);
            rig.settled();
            // Down from the pick, every stop, until the first one off the
            // list.
            let on_list = |words: &str| words.split(" | ").any(|p| rows.iter().any(|r| r == p));
            let mut walked: Vec<String> = Vec::new();
            let mut last_row: Option<egui::Rect> = None;
            let mut off = None;
            for _ in 0..rows.len() + 4 {
                let was = rig.focus();
                if let Some(rect) = was
                    .and_then(|id| rig.host.context().read_response(id))
                    .map(|r| r.interact_rect)
                {
                    last_row = Some(rect);
                }
                rig.pad(&[MenuNav::Down]);
                let seen = rig.settled();
                let words = seen.focus.clone().unwrap_or_default();
                walked.push(words.clone());
                if !on_list(&words) {
                    off = Some(words);
                    break;
                }
                if rig.focus() == was {
                    break;
                }
            }
            // One more Down from there, to show where the bar's walk rests.
            let after = rig.pad(&[MenuNav::Down]).focus.unwrap_or_default();
            let tail = walked.len().saturating_sub(4);
            println!(
                "store-walk: {name}: {} rows, picked row {at} {want:?}; {} Down to leave the list; the stops \
                 from the last rows on {:?}, then Down again {after:?}",
                rows.len(),
                walked.len(),
                &walked[tail..]
            );
            let place = |rig: &mut Rig, words: &str| {
                rig.stop_of(words, false)
                    .and_then(|id| rig.host.context().read_response(id))
                    .map(|r| r.interact_rect)
            };
            let mut places = vec![format!("last row {last_row:?}")];
            for words in ["OPEN MECHLAB", "REPAIR ONE", five, commit] {
                places.push(format!("{words} {:?}", place(&mut rig, words)));
            }
            println!("store-walk: {name}: places {places:?}");
            let settled_on = off
                .as_deref()
                .is_some_and(|w| on(&Some(w.to_owned()), commit));
            check(
                settled_on,
                format!("{name}: the first stop off the list is {off:?}, wanted {commit}"),
            );
            // The FIVE one step on from the commit.
            let Some(commit_id) = rig.stop_of(commit, false) else {
                check(false, format!("{name}: no {commit} to stand on"));
                continue;
            };
            let mut beside = Vec::new();
            for nav in [MenuNav::Left, MenuNav::Right] {
                rig.put_focus(commit_id);
                rig.settled();
                let seen = rig.pad(&[nav]);
                beside.push((nav, seen.focus.unwrap_or_default()));
            }
            check(
                beside.iter().any(|(_, w)| on(&Some(w.clone()), five)),
                format!("{name}: one step from {commit}: {beside:?}"),
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **The VR hand controllers' triggers jump no panel** (their triggers are
/// each hand's laser click in the VR shell): a pull of RT from the hands'
/// pad gives the shell no step and moves no ring; the same pull from a
/// gamepad is the jump, and moves it into the other panel. LT the same.
#[test]
fn the_hands_triggers_jump_no_panel() {
    use crate::pad::PadKind;
    let mut host = crate::ui::UiHost::new();
    let draw = |host: &mut crate::ui::UiHost| {
        let mut ids = (egui::Id::NULL, egui::Id::NULL);
        host.run((1280, 720), |context| {
            for (at, name, id) in [(40.0, "left", &mut ids.0), (700.0, "right", &mut ids.1)] {
                egui::Area::new(egui::Id::new(("hands-panel", name)))
                    .sense(crate::ui::POINTER_ONLY)
                    .fixed_pos(egui::pos2(at, 100.0))
                    .show(context, |ui| {
                        *id = ui.add_sized([200.0, 40.0], egui::Button::new(name)).id;
                        crate::ui::pad_panel(ui, ("hands", name), ui.min_rect());
                    });
            }
        });
        ids
    };
    let (left, right) = draw(&mut host);
    host.context().memory_mut(|m| m.request_focus(left));
    draw(&mut host);
    draw(&mut host);
    let rest = |hands: bool| PadState {
        connected: true,
        hands,
        kind: PadKind::Xbox,
        ..PadState::default()
    };
    let pulled = |hands: bool, trigger: usize| {
        let mut state = rest(hands);
        state.triggers[trigger] = 0.9;
        state
    };
    let mut repeat = crate::pad_bindings::MenuRepeat::default();
    let steps = |repeat: &mut crate::pad_bindings::MenuRepeat,
                 host: &crate::ui::UiHost,
                 now: &PadState,
                 before: &PadState| {
        shell_menu_steps(
            repeat,
            host,
            now,
            before,
            1.0 / 60.0,
            &crate::devices::nav::MenuInput::default(),
        )
    };
    for trigger in [1, 0] {
        let before = host.context().memory(egui::Memory::focused);
        let hands = steps(&mut repeat, &host, &pulled(true, trigger), &rest(true));
        assert!(
            hands.is_empty(),
            "the hands' trigger {trigger} gave {hands:?}"
        );
        for step in hands {
            host.push_pad_step(step);
        }
        draw(&mut host);
        draw(&mut host);
        let was = host.context().memory(egui::Memory::focused);
        assert_eq!(was, before, "the hands' trigger {trigger} moved the ring");
        let pad = steps(&mut repeat, &host, &pulled(false, trigger), &rest(false));
        let want = if trigger == 1 {
            MenuNav::NextPanel
        } else {
            MenuNav::PreviousPanel
        };
        assert_eq!(pad, vec![want], "a gamepad's trigger {trigger}");
        for step in pad {
            host.push_pad_step(step);
        }
        draw(&mut host);
        draw(&mut host);
        let now = host.context().memory(egui::Memory::focused);
        let other = if was == Some(left) { right } else { left };
        assert_eq!(
            now,
            Some(other),
            "a gamepad's trigger {trigger} jumps to the other panel"
        );
    }
}

/// The hands' controllers as the VR session reads them, `held` pressing
/// `action` (a pull for a trigger, the stick pushed up for a stick).
fn hands_snapshot(action: mercs_xr::input::Action, held: bool) -> mercs_xr::input::ActionSnapshot {
    use mercs_xr::input::{Action, ActionSnapshot, ActionValue};
    let mut snapshot = ActionSnapshot::connected();
    snapshot.profile = Some("/interaction_profiles/oculus/touch_controller");
    if held {
        let value = match action {
            Action::LeftTrigger | Action::RightTrigger => ActionValue::Float(0.9),
            Action::LeftStick | Action::RightStick => ActionValue::Vector2([0.0, 1.0]),
            _ => ActionValue::Boolean(true),
        };
        snapshot.set(action, value).unwrap();
    }
    snapshot
}

/// **Each of the hands' buttons acts once in the VR shell.** The lasers
/// (`vr_shell::Pointers`) and the pad (the hands as its second source) read
/// the same controllers each frame, so a button both take acts twice. One
/// press of each, through both as the shell's window runs them: B goes back
/// once (the pad's Back, with its chain: the store's window, the keys, a
/// page, then the screen); the menu button goes back once (the lasers' back,
/// as it was in the VR shell before the hands were its pad on every route);
/// A is one Accept; the left stick walks the ring one step.
#[test]
fn the_hands_buttons_act_once_in_the_vr_shell() {
    use crate::pad::PadSource;
    use mercs_xr::input::{Action, Scheme, ScriptedReader};
    let host = crate::ui::UiHost::new();
    let mut pointer_host = crate::ui::UiHost::new();
    let mut keys = crate::osk::Keyboard::default();
    let mut counts = Vec::new();
    for (action, wanted) in [
        (Action::East, Some(MenuNav::Back)),
        (Action::Start, None),
        (Action::South, Some(MenuNav::Accept)),
        (Action::LeftStick, Some(MenuNav::Up)),
    ] {
        let frames = [false, true, true, true, false].map(|held| hands_snapshot(action, held));
        let mut pad =
            crate::pad::XrPad::with_scheme(ScriptedReader::new(frames.clone()), Scheme::Pad);
        let mut pointers = crate::vr_shell::Pointers::default();
        let mut repeat = crate::pad_bindings::MenuRepeat::default();
        let mut before = PadState::default();
        let (mut backs, mut steps) = (0, Vec::new());
        for snapshot in &frames {
            if pointers.update(
                &mut pointer_host,
                &mut keys,
                None,
                snapshot,
                crate::vr_shell::SHELL_SIZE,
                1.0 / 90.0,
            ) {
                backs += 1;
            }
            let now = pad.poll();
            assert!(now.hands, "{action:?}: the hands' pad is theirs");
            steps.extend(shell_menu_steps(
                &mut repeat,
                &host,
                &now,
                &before,
                1.0 / 90.0,
                &crate::devices::nav::MenuInput::default(),
            ));
            before = now;
        }
        let right = match wanted {
            Some(step) => backs == 0 && steps == [step],
            None => backs == 1 && steps.is_empty(),
        };
        counts.push((action, backs, steps, right));
    }
    // Each: the button, the lasers' backs, the pad's steps, and whether
    // that is the one act it should be.
    println!("the hands' buttons, one press each: {counts:?}");
    assert!(counts.iter().all(|(.., right)| *right), "{counts:?}");
}

/// **What the hands held as a VR flight ends presses nothing in the
/// shell**: the shell's pad starts by swallowing what its first frame has
/// held (`HandoverLatch::swallowing_first_frame`, as `ShellApp::new` makes
/// it), so A (the jets) and B held across the return give no step until
/// they are let go and pressed again.
#[test]
fn the_hands_held_across_a_return_press_nothing() {
    use crate::pad::PadSource;
    use mercs_xr::input::{Action, ActionValue, Scheme, ScriptedReader};
    let host = crate::ui::UiHost::new();
    let held = {
        let mut snapshot = hands_snapshot(Action::South, true);
        snapshot
            .set(Action::East, ActionValue::Boolean(true))
            .unwrap();
        snapshot
    };
    let rest = hands_snapshot(Action::South, false);
    let frames = [
        held.clone(),
        held,
        rest.clone(),
        hands_snapshot(Action::South, true),
        rest,
    ];
    let mut pad = crate::pad::XrPad::with_scheme(ScriptedReader::new(frames), Scheme::Pad);
    let mut latch = crate::pad_bindings::HandoverLatch::swallowing_first_frame();
    let mut repeat = crate::pad_bindings::MenuRepeat::default();
    let mut before = PadState::default();
    let mut each = Vec::new();
    for _ in 0..5 {
        let now = latch.filter(&pad.poll());
        each.push(shell_menu_steps(
            &mut repeat,
            &host,
            &now,
            &before,
            1.0 / 90.0,
            &crate::devices::nav::MenuInput::default(),
        ));
        before = now;
    }
    let none = Vec::<MenuNav>::new();
    let wanted = [
        none.clone(),
        none.clone(),
        none.clone(),
        vec![MenuNav::Accept],
        none,
    ];
    assert_eq!(each, wanted, "frame by frame");
}

/// The store's money as its windows print it (`screens::money`).
fn quantity_money(value: i32) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if value < 0 {
        format!("\u{2212} {out}")
    } else {
        out
    }
}

/// The quantity the store's window shows on its commit (`BUY 3`, `SELL 2`),
/// or `None` with no window up.
fn shown_quantity(seen: &Look, verb: &str) -> Option<usize> {
    seen.texts
        .iter()
        .filter(|t| seen.screen.contains_rect(t.rect))
        .find_map(|t| t.text.strip_prefix(verb)?.strip_prefix(' ')?.parse().ok())
}

/// Where the store's quantity window stands, while it is up.
fn quantity_window(rig: &Rig) -> Option<egui::Rect> {
    rig.host
        .context()
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("store-quantity-window")))
}

/// **What one after another of `item`'s row comes to**, by the store's own
/// single press on a shell of its own: each count's total, until a press
/// does nothing; and the notice `wanted` of them at once gives.
fn quantity_reference(
    archive: &Archive,
    tag: &str,
    action: StockAction,
    item: &mercs_campaign::career::Item,
    wanted: usize,
    funds: Option<i32>,
) -> (Vec<i32>, Option<String>) {
    let line = |shell: &Shell| {
        let view = shell.store_view();
        let lines = if action == StockAction::Buy {
            view.offered
        } else {
            view.owned
        };
        lines.into_iter().find(|l| l.key.item == *item)
    };
    let (mut shell, root) = store_shell(archive, tag);
    if let Some(funds) = funds {
        shell.career.as_mut().unwrap().balance = funds;
    }
    let start = shell.career.as_ref().unwrap().balance;
    let mut totals = Vec::new();
    while totals.len() < 400 {
        let Some(line) = line(&shell) else {
            break;
        };
        let before = shell.career.as_ref().unwrap().balance;
        shell.transact_stock(action, &line.key);
        let now = shell.career.as_ref().unwrap().balance;
        if now == before {
            break;
        }
        totals.push(now - start);
    }
    let _ = std::fs::remove_dir_all(&root);
    let (mut shell, root) = store_shell(archive, &format!("{tag}-notice"));
    if let Some(funds) = funds {
        shell.career.as_mut().unwrap().balance = funds;
    }
    let notice = line(&shell).and_then(|line| {
        shell.transact_stock_up_to(action, &line.key, wanted);
        shell.take_notice()
    });
    let _ = std::fs::remove_dir_all(&root);
    (totals, notice)
}

impl Rig<'_> {
    /// A press and release of the pointer at `at`, and the pointer gone.
    fn click_at(&mut self, at: egui::Pos2) -> Look {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
            vec![egui::Event::PointerGone],
        ] {
            self.host.push_events(events);
            self.look();
        }
        self.look()
    }

    fn balance(&self) -> i32 {
        self.shell.career.as_ref().unwrap().balance
    }
}

/// The words the quantity window gives a bound at its top.
const QUANTITY_MOST: [&str; 5] = [
    "That is all the market holds.",
    "That is every one you own.",
    "Your funds allow no more.",
    "Storage allows no more.",
    "No more can be had.",
];

/// **A on a store row opens the pad's quantity window** (the owner's
/// proposal: "a modal on-screen when an item from the list is selected that
/// allows the user to confirm quantity easily"). On a market row and on an
/// owned row, at 1280x720 and on the touch frame: a click on the row and
/// Enter on it open nothing; A opens the window on 1, the item named, beside
/// the row and not over it, the pad held to it (RT moves nothing); Up and
/// Down step one, Right and Left five, held between 1 and what the row, the
/// funds and the storage allow (each count's total and the balance after
/// that the store's own single presses give), each bound refused and named;
/// a held Up repeats; B puts it away with nothing spent and the ring on the
/// row again, shown whole, still selected; A, Up and A buy or sell that many
/// with BUY FIVE's notice, the ring back on the selected row; a click
/// outside it is B. And with no funds the window says why and offers only
/// BACK, which A presses.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_on_a_store_row_opens_its_quantity_window() {
    let archive = archive();
    let mut failures = Vec::new();
    let mut check = |ok: bool, line: String| {
        println!("store-quantity: {}{line}", if ok { "" } else { "FAIL " });
        if !ok {
            failures.push(line);
        }
    };
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        for owned in [false, true] {
            let (action, verb) = if owned {
                (StockAction::Sell, "SELL")
            } else {
                (StockAction::Buy, "BUY")
            };
            let tag = format!("quantity-{}", verb.to_lowercase());
            let mut rig = Rig::new(&archive, display, &tag);
            let name = format!("{} {verb}", rig.name);
            let touch = rig.touch();
            if touch && owned {
                rig.host.context().data_mut(|d| {
                    d.insert_temp(egui::Id::new(screens::TOUCH_STORE_OWNED), 1usize);
                });
            }
            rig.settled();
            let view = rig.shell.store_view();
            let lines = if owned { &view.owned } else { &view.offered };
            let intact = |l: &&StockLine| l.condition != "DAMAGED";
            let Some(line) = lines
                .iter()
                .take(3)
                .filter(intact)
                .find(|l| l.quantity >= 3)
                .or_else(|| lines.iter().take(3).find(intact))
                .cloned()
            else {
                check(false, format!("{name}: no row to open the window on"));
                continue;
            };
            let words = title(&line);
            let Some(row) = row_stop(&mut rig, &words, owned && !touch) else {
                check(false, format!("{name}: no stop on {words:?}"));
                continue;
            };
            let funds = rig.balance();
            let (totals, _) = quantity_reference(
                &archive,
                &format!("{tag}-ref-{}", display.name()),
                action,
                &line.key.item,
                1,
                None,
            );
            let most = totals.len();
            println!(
                "store-quantity: {name}: {words:?}, funds {funds}, the store's presses give {most}: {totals:?}"
            );
            if most == 0 {
                check(false, format!("{name}: the store sells none of {words:?}"));
                continue;
            }
            // The pointer and the keys never see it.
            let at = rig
                .host
                .context()
                .read_response(row)
                .map(|r| r.interact_rect.center());
            if let Some(at) = at {
                let seen = rig.click_at(at);
                check(
                    shown_quantity(&seen, verb).is_none(),
                    format!("{name}: a click on the row opens no window"),
                );
            }
            rig.put_focus(row);
            rig.settled();
            rig.host.push_key(egui::Key::Enter);
            let seen = rig.look();
            check(
                shown_quantity(&seen, verb).is_none(),
                format!("{name}: Enter on the row opens no window"),
            );
            rig.put_focus(row);
            rig.settled();
            let row_rect = rig
                .host
                .context()
                .read_response(row)
                .map(|r| r.interact_rect);
            // A opens it on one.
            let seen = rig.pad(&[MenuNav::Accept]);
            let opened = shown_quantity(&seen, verb);
            check(
                opened == Some(1),
                format!("{name}: A on {words:?} opens the window on 1: {opened:?}"),
            );
            if opened.is_none() {
                continue;
            }
            let window = quantity_window(&rig);
            let named = window.is_some_and(|w| {
                seen.texts
                    .iter()
                    .any(|t| t.text.contains(&line.label) && w.contains_rect(t.rect))
            });
            check(named, format!("{name}: the window names {:?}", line.label));
            check(
                matches!((window, row_rect), (Some(w), Some(r)) if !w.intersects(r)),
                format!("{name}: the window {window:?} stands clear of the row {row_rect:?}"),
            );
            check(
                on(&seen.focus, &format!("{verb} 1")),
                format!(
                    "{name}: the ring is on the window's {verb} 1: {:?}",
                    seen.focus
                ),
            );
            rig.still(
                &seen,
                &format!("quantity-{}-{}-open", display.name(), verb.to_lowercase()),
            );
            // The pad is held to it.
            let ring = rig.focus();
            let seen = rig.pad(&[MenuNav::NextPanel]);
            check(
                rig.focus() == ring && shown_quantity(&seen, verb) == Some(1),
                format!("{name}: RT leaves the ring in the window: {:?}", seen.focus),
            );
            // The steps, held between 1 and the most.
            let mut want = 1usize;
            for (nav, by) in [
                (MenuNav::Up, 1),
                (MenuNav::Up, 1),
                (MenuNav::Down, -1),
                (MenuNav::Right, 5),
                (MenuNav::Left, -5),
            ] {
                want = (want as i64 + by).clamp(1, most as i64) as usize;
                let seen = rig.pad(&[nav]);
                let shown = shown_quantity(&seen, verb);
                check(
                    shown == Some(want),
                    format!("{name}: {nav:?} to {want}: {shown:?}"),
                );
                want = shown.unwrap_or(want);
            }
            let seen = rig.pad(&[MenuNav::Down]);
            let least = seen.texts.iter().any(|t| t.text == "One is the least.");
            check(
                shown_quantity(&seen, verb) == Some(1) && least,
                format!(
                    "{name}: Down at 1 stays at 1 ({:?}) and says so: {least}",
                    shown_quantity(&seen, verb)
                ),
            );
            for _ in 0..most / 5 + 2 {
                rig.pad(&[MenuNav::Right]);
            }
            let seen = rig.pad(&[MenuNav::Up]);
            let shown = shown_quantity(&seen, verb);
            let bound = seen
                .texts
                .iter()
                .find(|t| QUANTITY_MOST.contains(&t.text.as_str()))
                .map(|t| t.text.clone());
            check(
                shown == Some(most) && bound.is_some(),
                format!(
                    "{name}: Right and Up stop at the most, {most}: {shown:?}, saying {bound:?}"
                ),
            );
            let total = totals[most - 1];
            let figures = [quantity_money(total), quantity_money(funds + total)];
            let printed = figures.iter().all(|f| {
                window.is_some_and(|w| {
                    seen.texts
                        .iter()
                        .any(|t| t.text == *f && w.contains_rect(t.rect))
                })
            });
            check(
                printed,
                format!(
                    "{name}: at {most} the window prints the total and the balance after {figures:?}"
                ),
            );
            rig.still(
                &seen,
                &format!("quantity-{}-{}-most", display.name(), verb.to_lowercase()),
            );
            // B puts it away, nothing spent, the ring on the row again.
            rig.pad(&[MenuNav::Back]);
            let seen = rig.settled();
            let selected = |rig: &Rig| {
                let view = rig.shell.store_view();
                let chosen = if owned {
                    view.owned_selection
                } else {
                    view.offered_selection
                };
                chosen.map(|k| k.item)
            };
            check(
                shown_quantity(&seen, verb).is_none()
                    && rig.balance() == funds
                    && rig.shell.screen == mercs_shell::Screen::Store,
                format!(
                    "{name}: B puts the window away, funds {} of {funds}, on {:?}",
                    rig.balance(),
                    rig.shell.screen
                ),
            );
            check(
                rig.on_whole(row) && selected(&rig).as_ref() == Some(&line.key.item),
                format!(
                    "{name}: after B the ring is on the row, whole: {:?}",
                    seen.focus
                ),
            );
            // Held, Up repeats.
            rig.pad(&[MenuNav::Accept]);
            let mut repeat = crate::pad_bindings::MenuRepeat::default();
            let rest = PadState {
                connected: true,
                ..PadState::default()
            };
            let mut held = rest.clone();
            held.buttons[PadButton::DPadUp.index()] = true;
            let (mut before, mut steps) = (rest.clone(), 0usize);
            for frame in 0..=42 {
                let now = if frame == 42 { &rest } else { &held };
                let these = shell_menu_steps(
                    &mut repeat,
                    &rig.host,
                    now,
                    &before,
                    1.0 / 60.0,
                    &crate::devices::nav::MenuInput::default(),
                );
                steps += these.len();
                if !these.is_empty() {
                    rig.pad(&these);
                }
                before = now.clone();
            }
            let seen = rig.look();
            let shown = shown_quantity(&seen, verb);
            check(
                steps >= 3 && shown == Some((1 + steps).min(most)),
                format!("{name}: Up held 0.7 s gave {steps} steps, the window on {shown:?}"),
            );
            rig.pad(&[MenuNav::Back]);
            rig.settled();
            // A, Up and A: that many bought or sold.
            let wanted = most.min(3);
            let (_, notice) = quantity_reference(
                &archive,
                &format!("{tag}-notice-{}", display.name()),
                action,
                &line.key.item,
                wanted,
                None,
            );
            let had = {
                let same = |i: &&mercs_campaign::career::Item| {
                    (i.class, i.catalog_index) == (line.key.item.class, line.key.item.catalog_index)
                };
                if owned {
                    rig.shell
                        .career
                        .as_ref()
                        .unwrap()
                        .inventory
                        .iter()
                        .filter(same)
                        .count()
                } else {
                    rig.shell
                        .contract
                        .as_ref()
                        .unwrap()
                        .offered
                        .items
                        .iter()
                        .filter(same)
                        .count()
                }
            };
            rig.pad(&[MenuNav::Accept]);
            for _ in 1..wanted {
                rig.pad(&[MenuNav::Up]);
            }
            rig.pad(&[MenuNav::Accept]);
            let seen = rig.settled();
            let view = rig.shell.store_view();
            let lines = if owned { &view.owned } else { &view.offered };
            // A sale may take a damaged copy of the item first (SELL ONE's
            // rule), so the count is of every copy of it.
            let copies = |rig: &Rig| {
                let same = |i: &&mercs_campaign::career::Item| {
                    (i.class, i.catalog_index) == (line.key.item.class, line.key.item.catalog_index)
                };
                if owned {
                    rig.shell
                        .career
                        .as_ref()
                        .unwrap()
                        .inventory
                        .iter()
                        .filter(same)
                        .count()
                } else {
                    rig.shell
                        .contract
                        .as_ref()
                        .unwrap()
                        .offered
                        .items
                        .iter()
                        .filter(same)
                        .count()
                }
            };
            let left = copies(&rig);
            check(
                shown_quantity(&seen, verb).is_none()
                    && rig.balance() == funds + totals[wanted - 1]
                    && left + wanted == had,
                format!(
                    "{name}: A at {wanted}: funds {} (wanted {}), {left} copies left of {had}",
                    rig.balance(),
                    funds + totals[wanted - 1]
                ),
            );
            check(
                seen.notice == notice,
                format!(
                    "{name}: the notice {:?}, BUY FIVE's {notice:?}",
                    seen.notice
                ),
            );
            let chosen = if owned {
                &view.owned_selection
            } else {
                &view.offered_selection
            };
            let chosen = chosen
                .as_ref()
                .and_then(|k| lines.iter().find(|l| l.key == *k))
                .map(title);
            check(
                chosen.as_ref().is_some_and(|c| on(&seen.focus, c))
                    && rig.focus().is_some_and(|id| rig.on_whole(id)),
                format!(
                    "{name}: after A the ring is on the selected row {chosen:?}, whole: {:?}",
                    seen.focus
                ),
            );
            // A click outside it is B.
            let funds = rig.balance();
            let seen = rig.pad(&[MenuNav::Accept]);
            if shown_quantity(&seen, verb).is_some() {
                let screen = seen.screen;
                let seen = rig.click_at(egui::pos2(screen.left() + 8.0, screen.center().y));
                check(
                    shown_quantity(&seen, verb).is_none() && rig.balance() == funds,
                    format!("{name}: a click outside puts the window away, nothing spent"),
                );
            } else {
                check(false, format!("{name}: A opens the window again"));
            }
        }
        // No funds: the window says why and offers only BACK.
        let mut rig = Rig::new(&archive, display, "quantity-broke");
        let name = format!("{} no funds", rig.name);
        rig.shell.career.as_mut().unwrap().balance = 0;
        rig.settled();
        let view = rig.shell.store_view();
        let Some(line) = view.offered.first().cloned() else {
            check(false, format!("{name}: no market row"));
            continue;
        };
        let Some(row) = row_stop(&mut rig, &title(&line), false) else {
            check(false, format!("{name}: no stop on the first row"));
            continue;
        };
        rig.put_focus(row);
        rig.settled();
        let seen = rig.pad(&[MenuNav::Accept]);
        let window = quantity_window(&rig);
        let inside = |words: &dyn Fn(&str) -> bool| {
            window.is_some_and(|w| {
                seen.texts
                    .iter()
                    .any(|t| words(&t.text) && w.contains_rect(t.rect))
            })
        };
        let why = inside(&|t| t.starts_with("Insufficient funds"));
        let back = inside(&|t| t == "BACK");
        check(
            why && back && shown_quantity(&seen, "BUY").is_none(),
            format!("{name}: the window says why ({why}) and offers only BACK ({back})"),
        );
        rig.still(&seen, &format!("quantity-{}-broke", display.name()));
        rig.pad(&[MenuNav::Accept]);
        let seen = rig.settled();
        check(
            quantity_window(&rig).is_none() && rig.on_whole(row) && rig.balance() == 0,
            format!(
                "{name}: A on BACK puts it away, the ring on the row: {:?}",
                seen.focus
            ),
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **The Mechlab's buttons give steps of their own** (ADR 0302): a press of
/// LB, RB, X, Y or View on a gamepad, and on the VR hand controllers (whose
/// grips are the bumpers and whose face buttons are named as a pad's), is
/// its step once, and holding it gives no more. Before, the shell read none
/// of them.
#[test]
fn the_labs_buttons_are_steps_of_their_own() {
    let host = crate::ui::UiHost::new();
    for hands in [false, true] {
        let rest = PadState {
            connected: true,
            hands,
            ..PadState::default()
        };
        for (button, want) in [
            (PadButton::LeftBumper, MenuNav::LeftBumper),
            (PadButton::RightBumper, MenuNav::RightBumper),
            (PadButton::West, MenuNav::West),
            (PadButton::North, MenuNav::North),
            (PadButton::View, MenuNav::View),
        ] {
            let mut repeat = crate::pad_bindings::MenuRepeat::default();
            let mut held = rest.clone();
            held.buttons[button.index()] = true;
            let steps = |repeat: &mut crate::pad_bindings::MenuRepeat,
                         now: &PadState,
                         before: &PadState| {
                shell_menu_steps(
                    repeat,
                    &host,
                    now,
                    before,
                    1.0 / 60.0,
                    &crate::devices::nav::MenuInput::default(),
                )
            };
            let pressed = steps(&mut repeat, &held, &rest);
            assert_eq!(pressed, vec![want], "{button:?}, hands {hands}");
            let mut kept = Vec::new();
            for _ in 0..120 {
                kept.extend(steps(&mut repeat, &held, &held));
            }
            assert!(kept.is_empty(), "{button:?} held two seconds gave {kept:?}");
        }
    }
}

/// The sections in the order LB and RB walk them, as each frame lays the
/// cards out: down the desktop's left column and then its right (the Mech
/// stands between them), and the touch grid's rows, left then right.
const DESK_SECTIONS: [usize; 8] = [0, 3, 5, 7, 2, 1, 4, 6];
const TOUCH_SECTIONS: [usize; 8] = [0, 2, 5, 4, 3, 1, 7, 6];

impl Rig<'_> {
    /// A design's working copy of the career's first Mech, as Instant
    /// Action's EDIT A COPY opens one (no identity, the catalogue its
    /// inventory).
    fn design(&mut self) {
        let mut mech = self.shell.career.as_ref().unwrap().hangar[0].clone();
        mech.identity = None;
        self.shell = Shell::design_lab(
            SaveStore::new(self.root.join("design-lab")),
            mech,
            mercs_server::design::catalogue(),
            "YOU",
            "Self-test",
        );
    }

    /// The touch lab's step (0 LOADOUT, 1 ADD EQUIPMENT).
    fn touch_step(&mut self, step: usize) {
        self.host
            .context()
            .data_mut(|d| d.insert_temp(egui::Id::new(screens::TOUCH_LAB_STEP), step));
        self.look();
    }

    /// The pad's stop that clicks inside `rect`, the last pass's.
    fn stop_in(&self, rect: egui::Rect) -> Option<egui::Id> {
        self.host.context().viewport(|viewport| {
            let mut found = None;
            for (_, widgets) in viewport.prev_pass.widgets.layers() {
                for w in widgets {
                    if w.sense.is_focusable()
                        && w.sense.senses_click()
                        && w.interact_rect.is_positive()
                        && rect.contains(w.interact_rect.center())
                    {
                        found = Some(w.id);
                    }
                }
            }
            found
        })
    }

    /// The pad's stop on section `index`'s card (the touch frame's
    /// LOADOUT).
    fn card(&mut self, index: usize) -> Option<egui::Id> {
        if self.touch() {
            return Some(egui::Id::new(("touch-lab-section", index)));
        }
        self.look();
        let rect = self
            .host
            .context()
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-card-rect", index))))?;
        self.stop_in(rect)
    }

    /// The pad's stop on the selected section's fitted part in `slot`: its
    /// `−` (the touch frame's `-`).
    fn slot_stop(&mut self, section: usize, slot: usize) -> Option<egui::Id> {
        if self.touch() {
            return Some(egui::Id::new(("touch-lab-remove", section, slot)));
        }
        self.look();
        let rect = self
            .host
            .context()
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-slot-rect", section, slot))))?;
        self.stop_in(rect)
    }

    /// The pad's stop on inventory row `item`: the touch frame's FIT (ADD
    /// EQUIPMENT), the desktop row's FIT level with its words in the
    /// inventory's column (a fitted part of that name stands at the right).
    fn fit_stop(&mut self, item: &mercs_shell::shell::LabInventoryLine) -> Option<egui::Id> {
        if self.touch() {
            return Some(egui::Id::new(("touch-lab-fit", item.index)));
        }
        let seen = self.look();
        let column = seen.screen.width() * 600.0 / 1920.0;
        let words = seen
            .texts
            .iter()
            .filter(|t| t.text == item.label && t.rect.right() < column)
            .filter(|t| t.clip.contains_rect(t.rect) && seen.screen.contains_rect(t.rect))
            .min_by(|a, b| a.rect.top().total_cmp(&b.rect.top()))?
            .rect;
        self.stop_level_with(words)
    }

    /// A fitted part the lab lets come off, in the first section of
    /// `order` that has one: the section and its slot.
    fn removable(&self, order: &[usize]) -> Option<(usize, usize)> {
        let view = self.view();
        order.iter().find_map(|&index| {
            let section = view.sections.get(index)?;
            section
                .criticals
                .iter()
                .find(|c| c.active && c.code != 0 && !c.reserved && c.remove_refusal.is_none())
                .map(|c| (index, c.slot))
        })
    }

    /// **The fewest presses from `from` to a stop `wanted`**, over the
    /// steps `moves` (a search over the walk, each step's look the shell's;
    /// Left and Right on a ringed value step it and are not counted as
    /// moves). The presses, or `None` within `limit`.
    fn fewest(
        &mut self,
        from: egui::Id,
        moves: &[MenuNav],
        limit: usize,
        wanted: &dyn Fn(&Self, &Look, egui::Id) -> bool,
    ) -> Option<Vec<MenuNav>> {
        let mut seen: Vec<egui::Id> = vec![from];
        let mut words: Vec<String> = Vec::new();
        let mut frontier: Vec<(egui::Id, Vec<MenuNav>)> = vec![(from, Vec::new())];
        for _ in 0..limit {
            let mut next_frontier = Vec::new();
            for (id, path) in &frontier {
                for &nav in moves {
                    self.put_focus(*id);
                    if matches!(nav, MenuNav::Left | MenuNav::Right) && self.host.focus_on_value() {
                        continue;
                    }
                    let look = self.pad(&[nav]);
                    let Some(next) = self.focus() else {
                        continue;
                    };
                    if next == *id || seen.contains(&next) {
                        continue;
                    }
                    let mut path = path.clone();
                    path.push(nav);
                    if wanted(self, &look, next) {
                        return Some(path);
                    }
                    seen.push(next);
                    words.push(look.focus.unwrap_or_default());
                    next_frontier.push((next, path));
                }
            }
            if next_frontier.is_empty() {
                break;
            }
            frontier = next_frontier;
        }
        println!(
            "lab-presses: {}: {} stops reached, none wanted: {words:?}",
            self.name,
            seen.len()
        );
        None
    }

    /// `path` pressed from `from`, each look settled: where it ends.
    fn replay(&mut self, from: egui::Id, path: &[MenuNav]) -> Option<egui::Id> {
        self.put_focus(from);
        self.settled();
        for &nav in path {
            self.pad(&[nav]);
            self.settled();
        }
        self.focus()
    }

    /// The presses of LB or RB, whichever is fewer, from the selected
    /// section to `to` in `order`, pressed.
    fn bumpers_to(&mut self, order: &[usize], to: usize) -> usize {
        let at = |s: usize| order.iter().position(|&o| o == s).unwrap_or(0);
        let (from, to_at) = (at(self.view().selected_section), at(to));
        let forward = (to_at + order.len() - from) % order.len();
        let (nav, presses) = if forward <= order.len() - forward {
            (MenuNav::RightBumper, forward)
        } else {
            (MenuNav::LeftBumper, order.len() - forward)
        };
        for _ in 0..presses {
            self.pad(&[nav]);
        }
        self.settled();
        presses
    }
}

/// Nothing said, on the screen or in the shell, before a press is judged.
fn quiet(rig: &mut Rig) {
    rig.shell.notice = None;
    SHOWN.with_borrow_mut(|shown| *shown = None);
}

/// What the screen said after a press: the notice it shows, else the
/// shell's.
fn said(rig: &Rig, seen: &Look) -> Option<String> {
    seen.notice.clone().or_else(|| rig.shell.notice.clone())
}

/// The lab's edits since `before`.
fn edits_since(rig: &Rig, before: usize) -> Vec<mercs_campaign::coop::LabEdit> {
    rig.shell.lab_edits()[before.min(rig.shell.lab_edits().len())..].to_vec()
}

/// **A walk found, then pressed again on a fresh lab**: from the stop
/// `from` names after `before`, the fewest presses of `moves` to a stop
/// `wanted`, kept only if the same presses reach it again from the start.
fn measured<'a, F, B, W>(
    fresh: &dyn Fn(&str) -> Rig<'a>,
    tag: &str,
    from: &F,
    before: &B,
    moves: &[MenuNav],
    wanted: &W,
) -> Option<Vec<MenuNav>>
where
    F: Fn(&mut Rig<'a>) -> Option<egui::Id>,
    B: Fn(&mut Rig<'a>),
    W: Fn(&Rig<'a>, &Look, egui::Id) -> bool,
{
    let mut rig = fresh(&format!("presses-{tag}"));
    before(&mut rig);
    let start = from(&mut rig)?;
    let path = rig.fewest(start, moves, 30, wanted);
    println!("lab-presses: {} {tag}: found {path:?}", rig.name);
    let path = path?;
    drop(rig);
    let mut again = fresh(&format!("presses-{tag}-again"));
    before(&mut again);
    let start = from(&mut again)?;
    let end = again.replay(start, &path)?;
    let seen = again.look();
    let kept = wanted(&again, &seen, end);
    if !kept {
        println!(
            "lab-presses: {} {tag}: {path:?} pressed again ended on {:?}",
            again.name, seen.focus
        );
    }
    kept.then_some(path)
}

/// **The Mechlab's buttons on a pad** (ADR 0302), on the desktop at 1280
/// by 720 and on the touch frame, in a career's lab and in a design's
/// working copy: LB and RB step the section in the cards' order and wrap; X
/// on a fitted part's control strips it as its `−` does, and Y on an
/// inventory row's fits it into the selected section as its FIT does, the
/// ring kept in the lab; neither does anything with the ring on a card.
/// Menu is ACCEPT (a working copy's APPLY); View is DISCARD & RETURN, which
/// asks first with work pending, and a second View keeps the work (a working
/// copy's CANCEL). An open window holds the pad: none of them acts behind it.
/// Before, none of the five did anything in the lab.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_the_labs_buttons() {
    use mercs_campaign::coop::LabEdit;
    let archive = archive();
    let mut failures = Vec::new();
    let mut check = |ok: bool, line: String| {
        println!("lab-buttons: {}{line}", if ok { "" } else { "FAIL " });
        if !ok {
            failures.push(line);
        }
    };
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        for design in [false, true] {
            let lab = if design { "design" } else { "career" };
            let mut rig = Rig::new(&archive, display, &format!("buttons-{lab}"));
            rig.lab();
            if design {
                rig.design();
            }
            let name = format!("{} {lab}", rig.name);
            let order = if rig.touch() {
                TOUCH_SECTIONS
            } else {
                DESK_SECTIONS
            };
            rig.shell.select_lab_section(0);
            rig.settled();

            // LB and RB: the section, in the cards' order, round.
            let mut walked = Vec::new();
            for nav in [
                MenuNav::RightBumper,
                MenuNav::RightBumper,
                MenuNav::LeftBumper,
                MenuNav::LeftBumper,
                MenuNav::LeftBumper,
                MenuNav::RightBumper,
            ] {
                rig.pad(&[nav]);
                walked.push(rig.view().selected_section);
            }
            let want = vec![order[1], order[2], order[1], order[0], order[7], order[0]];
            check(
                walked == want && rig.shell.notice.is_none(),
                format!(
                    "{name}: RB RB LB LB LB RB walked the sections {walked:?}, wanted {want:?}"
                ),
            );

            // X and Y with the ring on a card: nothing, and nothing said.
            let Some(head) = rig.card(0) else {
                check(false, format!("{name}: no HEAD card"));
                continue;
            };
            rig.put_focus(head);
            quiet(&mut rig);
            let before = rig.shell.lab_edits().len();
            rig.pad(&[MenuNav::West]);
            let seen = rig.pad(&[MenuNav::North]);
            check(
                rig.shell.lab_edits().len() == before && said(&rig, &seen).is_none(),
                format!(
                    "{name}: X and Y on a card: edits {:?}, said {:?}",
                    edits_since(&rig, before),
                    said(&rig, &seen)
                ),
            );

            // X on a fitted part strips it.
            let Some((section, slot)) = rig.removable(&order) else {
                check(false, format!("{name}: no part that comes off"));
                continue;
            };
            rig.shell.select_lab_section(section);
            rig.settled();
            let Some(stop) = rig.slot_stop(section, slot) else {
                check(
                    false,
                    format!("{name}: no stop on section {section} slot {slot}"),
                );
                continue;
            };
            rig.put_focus(stop);
            let before = rig.shell.lab_edits().len();
            rig.pad(&[MenuNav::West]);
            let seen = rig.settled();
            let edits = edits_since(&rig, before);
            check(
                matches!(edits.as_slice(), [LabEdit::Remove { section: s, slot: t }] if *s == section && *t == slot),
                format!("{name}: X on section {section} slot {slot}: edits {edits:?}"),
            );
            check(
                rig.focus().is_some(),
                format!("{name}: after X the ring rests on {:?}", seen.focus),
            );

            // Y on an inventory row fits it into the selected section (the
            // first in the cards' order that a row fits).
            let view = rig.view();
            let Some((item, into)) = order.iter().find_map(|&s| {
                view.inventory
                    .iter()
                    .find(|i| i.section_refusals.get(s).is_some_and(Option::is_none))
                    .map(|i| (i.clone(), s))
            }) else {
                check(false, format!("{name}: no inventory row fits a section"));
                continue;
            };
            rig.shell.select_lab_section(into);
            rig.settled();
            if rig.touch() {
                rig.touch_step(1);
            }
            let Some(stop) = rig.fit_stop(&item) else {
                check(false, format!("{name}: no FIT on {:?}", item.label));
                continue;
            };
            rig.put_focus(stop);
            let before = rig.shell.lab_edits().len();
            rig.pad(&[MenuNav::North]);
            let seen = rig.settled();
            let edits = edits_since(&rig, before);
            let selected = rig.view().selected_section;
            check(
                matches!(edits.as_slice(), [LabEdit::Place { inventory_index: i, section: s }] if *i == item.index && *s == selected),
                format!(
                    "{name}: Y on {:?} (row {}): edits {edits:?}",
                    item.label, item.index
                ),
            );
            check(
                rig.focus().is_some(),
                format!("{name}: after Y the ring rests on {:?}", seen.focus),
            );
            // Y on a row that cannot go in: the lab's refusal said, no edit
            // (the desktop's dark FIT is a stop; the touch lab's is none).
            let view = rig.view();
            if !rig.touch()
                && let Some(refused) = view
                    .inventory
                    .iter()
                    .find(|i| i.place_refusal.is_some())
                    .cloned()
                && let Some(stop) = rig.fit_stop(&refused)
            {
                rig.put_focus(stop);
                quiet(&mut rig);
                let before = rig.shell.lab_edits().len();
                let seen = rig.pad(&[MenuNav::North]);
                check(
                    rig.shell.lab_edits().len() == before && said(&rig, &seen).is_some(),
                    format!(
                        "{name}: Y on the refused {:?} ({:?}): said {:?}",
                        refused.label,
                        refused.place_refusal,
                        said(&rig, &seen)
                    ),
                );
            } else {
                println!("lab-buttons: {name}: no refused row shown, Y's refusal not checked");
            }
            if rig.touch() {
                rig.touch_step(0);
            }

            // View with work pending asks; a second View keeps the work.
            rig.shell.notice = None;
            let asked = rig.pad(&[MenuNav::View]);
            if design {
                let ask = rig.shell.take_design_ask();
                check(
                    ask == Some(mercs_shell::shell::DesignAsk::Cancel),
                    format!("{name}: View asked {ask:?}, wanted CANCEL"),
                );
            } else {
                check(
                    asked.texts.iter().any(|t| t.text == "KEEP EDITING")
                        && on(&asked.focus, "KEEP EDITING")
                        && rig.view().pending,
                    format!(
                        "{name}: View with work pending: the ring on {:?}",
                        asked.focus
                    ),
                );
                // The question holds the pad: LB, X, Y and Menu do nothing.
                let (at, edits) = (rig.view().selected_section, rig.shell.lab_edits().len());
                for nav in [
                    MenuNav::RightBumper,
                    MenuNav::West,
                    MenuNav::North,
                    MenuNav::Menu,
                ] {
                    rig.pad(&[nav]);
                }
                check(
                    rig.view().selected_section == at
                        && rig.shell.lab_edits().len() == edits
                        && rig.shell.screen == mercs_shell::Screen::MechLab,
                    format!("{name}: behind the question the buttons acted"),
                );
                let kept = rig.pad(&[MenuNav::View]);
                check(
                    !kept.texts.iter().any(|t| t.text == "KEEP EDITING")
                        && rig.view().pending
                        && !rig.view().choosing,
                    format!("{name}: a second View did not keep editing"),
                );
            }

            // Menu applies: ACCEPT leaves the lab, a working copy asks APPLY;
            // where the bar's button is dark, its reason is said instead.
            quiet(&mut rig);
            let accept = rig.view().accept_refusal;
            let seen = rig.pad(&[MenuNav::Menu]);
            if let Some(reason) = accept {
                let ask = rig.shell.take_design_ask();
                check(
                    rig.shell.screen == mercs_shell::Screen::MechLab
                        && ask.is_none()
                        && said(&rig, &seen).as_deref() == Some(reason),
                    format!(
                        "{name}: Menu with the bar's button dark ({reason}): said {:?}, asked {ask:?}",
                        said(&rig, &seen)
                    ),
                );
            } else if design {
                let ask = rig.shell.take_design_ask();
                check(
                    ask == Some(mercs_shell::shell::DesignAsk::Apply),
                    format!("{name}: Menu asked {ask:?}, wanted APPLY"),
                );
            } else {
                check(
                    rig.shell.screen != mercs_shell::Screen::MechLab,
                    format!("{name}: Menu did not accept ({:?})", rig.shell.notice),
                );
            }

            // View with nothing pending: back to the owned Mechs at once.
            if !design {
                let mut rig = Rig::new(&archive, display, "buttons-view");
                rig.lab();
                rig.settled();
                let seen = rig.pad(&[MenuNav::View]);
                check(
                    rig.view().choosing && !seen.texts.iter().any(|t| t.text == "KEEP EDITING"),
                    format!("{name}: View with nothing pending stayed or asked"),
                );
            }

            // An open window holds the pad (the desktop's Weapon groups).
            if !rig.touch() {
                let mut rig = Rig::new(&archive, display, &format!("buttons-window-{lab}"));
                rig.lab();
                if design {
                    rig.design();
                }
                rig.settled();
                let Some(groups) = rig.stop_of("WEAPON GROUPS", false) else {
                    check(false, format!("{name}: no WEAPON GROUPS"));
                    continue;
                };
                rig.put_focus(groups);
                rig.pad(&[MenuNav::Accept]);
                let (at, edits) = (rig.view().selected_section, rig.shell.lab_edits().len());
                for nav in [
                    MenuNav::RightBumper,
                    MenuNav::LeftBumper,
                    MenuNav::West,
                    MenuNav::North,
                    MenuNav::Menu,
                    MenuNav::View,
                ] {
                    rig.pad(&[nav]);
                }
                let seen = rig.look();
                let asked = rig.shell.take_design_ask();
                check(
                    seen.texts.iter().any(|t| t.text == "FIRE MODE")
                        && rig.view().selected_section == at
                        && rig.shell.lab_edits().len() == edits
                        && asked.is_none()
                        && rig.shell.screen == mercs_shell::Screen::MechLab
                        && !seen.texts.iter().any(|t| t.text == "KEEP EDITING"),
                    format!(
                        "{name}: behind the Weapon groups window the buttons acted ({asked:?})"
                    ),
                );
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **The presses to strip a weapon and to fit an item, before and after**
/// (ADR 0302), from the ring on the HEAD card of a career's lab, at 1280 by
/// 720 and on the touch frame. Before: the fewest D-pad presses to the
/// section's card, A, the fewest to the part's `−` (or the row's FIT), and
/// A; on the touch frame ADD EQUIPMENT and A on the way. After: LB or RB to
/// the section, the fewest presses (D-pad and triggers) to the part or the
/// row, and X or Y. Each path found is pressed again on a fresh lab. The
/// proposal asks for 3 to 5 after. Also said: where the ring rests after A
/// on a desktop inventory row's FIT.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_the_labs_buttons_press_counts() {
    use mercs_campaign::coop::LabEdit;
    const DPAD: [MenuNav; 4] = [MenuNav::Down, MenuNav::Right, MenuNav::Up, MenuNav::Left];
    const DPAD_AND_TRIGGERS: [MenuNav; 6] = [
        MenuNav::Down,
        MenuNav::Right,
        MenuNav::Up,
        MenuNav::Left,
        MenuNav::NextPanel,
        MenuNav::PreviousPanel,
    ];
    let archive = archive();
    let archive = &archive;
    let mut failures = Vec::new();
    let mut check = |ok: bool, line: String| {
        println!("lab-presses: {}{line}", if ok { "" } else { "FAIL " });
        if !ok {
            failures.push(line);
        }
    };
    for display in [Display::Desktop(1280, 720), Display::Touch] {
        let fresh = move |tag: &str| {
            let mut rig = Rig::new(archive, display, tag);
            rig.lab();
            rig.shell.select_lab_section(0);
            rig.settled();
            rig
        };
        let probe = fresh("presses-probe");
        let name = probe.name.clone();
        let order = if probe.touch() {
            TOUCH_SECTIONS
        } else {
            DESK_SECTIONS
        };
        // The part: the right arm's first that comes off, else the next
        // section's; the row: the middle of the inventory, into the first
        // section after HEAD it fits.
        let Some((section, slot)) = probe.removable(&[5, 4, 3, 1, 2, 6, 7]) else {
            check(false, format!("{name}: no part that comes off"));
            continue;
        };
        let view = probe.view();
        let fits: Vec<_> = view
            .inventory
            .iter()
            .filter_map(|i| {
                order[1..]
                    .iter()
                    .find(|&&s| i.section_refusals.get(s).is_some_and(Option::is_none))
                    .map(|&s| (i.clone(), s))
            })
            .collect();
        let Some((item, into)) = fits.get(fits.len() / 2).cloned() else {
            check(false, format!("{name}: no inventory row fits a section"));
            continue;
        };
        drop(probe);
        println!(
            "lab-presses: {name}: strip section {section} slot {slot}; fit {:?} (row {} of {}) into section {into}",
            item.label,
            item.index,
            view.inventory.len()
        );
        let card_is = |rig: &Rig, id: egui::Id, index: usize| {
            if rig.touch() {
                id == egui::Id::new(("touch-lab-section", index))
            } else {
                rig.host
                    .context()
                    .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("lab-card-rect", index))))
                    .zip(rig.host.context().read_response(id))
                    .is_some_and(|(card, r)| card.contains(r.interact_rect.center()))
            }
        };
        let slot_is = |rig: &Rig, id: egui::Id| {
            if rig.touch() {
                id == egui::Id::new(("touch-lab-remove", section, slot))
            } else {
                rig.host
                    .context()
                    .data(|d| {
                        d.get_temp::<egui::Rect>(egui::Id::new(("lab-slot-rect", section, slot)))
                    })
                    .zip(rig.host.context().read_response(id))
                    .is_some_and(|(cell, r)| {
                        r.sense.senses_click() && cell.contains(r.interact_rect.center())
                    })
            }
        };
        let label = item.label.clone();
        // The desktop row's FIT: a button whose nearest inventory row's
        // words, shown in the inventory's column, are the row's.
        let names: Vec<String> = view.inventory.iter().map(|i| i.label.clone()).collect();
        let fit_is = |rig: &Rig, seen: &Look, id: egui::Id| {
            if rig.touch() {
                return id == egui::Id::new(("touch-lab-fit", item.index));
            }
            let Some(at) = rig
                .host
                .context()
                .read_response(id)
                .filter(|r| r.sense.senses_click() && r.interact_rect.is_positive())
                .map(|r| r.interact_rect)
            else {
                return false;
            };
            // In the inventory's column: a stepper of the right one may
            // stand level with the row.
            let column = seen.screen.width() * 600.0 / 1920.0;
            if at.right() >= column {
                return false;
            }
            seen.texts
                .iter()
                .filter(|t| names.contains(&t.text) && t.rect.right() < column)
                .filter(|t| t.clip.contains_rect(t.rect))
                .filter(|t| at.expand(16.0).y_range().contains(t.rect.center().y))
                .min_by(|a, b| {
                    let off = |t: &&Shown| (t.rect.center().y - at.center().y).abs();
                    off(a).total_cmp(&off(b))
                })
                .is_some_and(|t| t.text == label)
        };
        let add_is = |_: &Rig, _: &Look, id: egui::Id| id == egui::Id::new("touch-lab-add");
        let head = |rig: &mut Rig| rig.card(0);
        let none = |_: &mut Rig| {};
        // Before: the card, A, the part's control, A.
        let to_card = measured(
            &fresh,
            "strip-card",
            &head,
            &none,
            &DPAD,
            &|rig: &Rig, _: &Look, id: egui::Id| card_is(rig, id, section),
        );
        let to_slot = measured(
            &fresh,
            "strip-slot",
            &|rig: &mut Rig| rig.card(section),
            &|rig: &mut Rig| {
                rig.shell.select_lab_section(section);
                rig.settled();
            },
            &DPAD,
            &|rig: &Rig, _: &Look, id: egui::Id| slot_is(rig, id),
        );
        let strip_before = to_card
            .as_ref()
            .zip(to_slot.as_ref())
            .map(|(a, b)| a.len() + 1 + b.len() + 1);
        // After: LB or RB to the section, the part's control, X.
        let bumpers = {
            let mut rig = fresh("presses-bumpers");
            rig.bumpers_to(&order, section)
        };
        let to_slot_after = measured(
            &fresh,
            "strip-after",
            &head,
            &|rig: &mut Rig| {
                rig.bumpers_to(&order, section);
            },
            &DPAD_AND_TRIGGERS,
            &|rig: &Rig, _: &Look, id: egui::Id| slot_is(rig, id),
        );
        let strip_after = to_slot_after.as_ref().map(|p| bumpers + p.len() + 1);
        // And X there strips it.
        let stripped = to_slot_after.as_ref().is_some_and(|path| {
            let mut rig = fresh("presses-strip-x");
            rig.bumpers_to(&order, section);
            let Some(start) = rig.card(0) else {
                return false;
            };
            rig.replay(start, path);
            let before = rig.shell.lab_edits().len();
            rig.pad(&[MenuNav::West]);
            matches!(edits_since(&rig, before).as_slice(), [LabEdit::Remove { section: s, slot: t }] if *s == section && *t == slot)
        });
        check(
            strip_after.is_some_and(|n| (3..=5).contains(&n)) && stripped,
            format!(
                "{name}: strip a part: before {strip_before:?} ({to_card:?}, A, {to_slot:?}, A); after {strip_after:?} \
                 ({bumpers} bumper, {to_slot_after:?}, X); X stripped it: {stripped}"
            ),
        );

        // Fit: before, the card, A, (touch: ADD EQUIPMENT, A,) the row's
        // FIT, A.
        let to_into = measured(
            &fresh,
            "fit-card",
            &head,
            &none,
            &DPAD,
            &|rig: &Rig, _: &Look, id: egui::Id| card_is(rig, id, into),
        );
        let chosen = |rig: &mut Rig| {
            rig.shell.select_lab_section(into);
            rig.settled();
        };
        let into_card = |rig: &mut Rig| rig.card(into);
        let touch = display == Display::Touch;
        let (to_add, to_row) = if touch {
            let to_add = measured(&fresh, "fit-add", &into_card, &chosen, &DPAD, &add_is);
            // On ADD EQUIPMENT the first step lands on the page's start.
            let paged = |rig: &mut Rig| {
                rig.shell.select_lab_section(into);
                rig.touch_step(1);
                rig.pad(&[MenuNav::Down]);
                rig.settled();
            };
            let here = |rig: &mut Rig| rig.focus();
            (
                to_add,
                measured(&fresh, "fit-row", &here, &paged, &DPAD, &fit_is).map(|p| p.len() + 1),
            )
        } else {
            (
                Some(Vec::new()),
                measured(&fresh, "fit-row", &into_card, &chosen, &DPAD, &fit_is).map(|p| p.len()),
            )
        };
        let page = usize::from(touch);
        let fit_before = match (&to_into, &to_add, to_row) {
            (Some(a), Some(b), Some(c)) => Some(a.len() + 1 + b.len() + page + c + 1),
            _ => None,
        };
        // After: LB or RB, (touch: ADD EQUIPMENT, A,) the row, Y.
        let bumpers_in = {
            let mut rig = fresh("presses-bumpers-in");
            rig.bumpers_to(&order, into)
        };
        let bumped_in = |rig: &mut Rig| {
            rig.bumpers_to(&order, into);
        };
        let mut desk_row = None;
        let (add_after, row_after) = if touch {
            let to_add = measured(
                &fresh,
                "fit-add-after",
                &head,
                &bumped_in,
                &DPAD_AND_TRIGGERS,
                &add_is,
            );
            let paged = |rig: &mut Rig| {
                rig.bumpers_to(&order, into);
                rig.touch_step(1);
                rig.pad(&[MenuNav::Down]);
                rig.settled();
            };
            let here = |rig: &mut Rig| rig.focus();
            (
                to_add,
                measured(
                    &fresh,
                    "fit-row-after",
                    &here,
                    &paged,
                    &DPAD_AND_TRIGGERS,
                    &fit_is,
                )
                .map(|p| p.len() + 1),
            )
        } else {
            desk_row = measured(
                &fresh,
                "fit-row-after",
                &head,
                &bumped_in,
                &DPAD_AND_TRIGGERS,
                &fit_is,
            );
            (Some(Vec::new()), desk_row.as_ref().map(Vec::len))
        };
        let fit_after = match (&add_after, row_after) {
            (Some(b), Some(c)) => Some(bumpers_in + b.len() + page + c + 1),
            _ => None,
        };
        // And Y there fits it.
        // (On the desktop the walk found is pressed: the row may lie past
        // the list's fold.)
        let fitted = {
            let mut rig = fresh("presses-fit-y");
            rig.bumpers_to(&order, into);
            if touch {
                rig.touch_step(1);
            }
            let stop = if touch {
                rig.fit_stop(&item)
            } else {
                rig.card(0)
                    .zip(desk_row.as_ref())
                    .and_then(|(head, path)| rig.replay(head, path))
            };
            // A row of the same name is the same item (the list has twins).
            let named = |index: usize| {
                view.inventory
                    .iter()
                    .find(|i| i.index == index)
                    .is_some_and(|i| i.label == item.label)
            };
            stop.is_some_and(|stop| {
                rig.put_focus(stop);
                let before = rig.shell.lab_edits().len();
                let seen = rig.pad(&[MenuNav::North]);
                let edits = edits_since(&rig, before);
                let ok = matches!(edits.as_slice(), [LabEdit::Place { inventory_index: i, section: s }] if named(*i) && *s == into);
                if !ok {
                    println!(
                        "lab-presses: {name}: Y on {:?} gave {edits:?}, said {:?}",
                        seen.focus,
                        said(&rig, &seen)
                    );
                }
                ok
            })
        };
        check(
            // The desktop's presses besides the walk down the list at most
            // five; the touch lab's pages keep their walk, and are no longer.
            fit_after.is_some_and(|n| {
                if touch {
                    fit_before.is_some_and(|b| n <= b)
                } else {
                    n <= 5 + row_after.unwrap_or(0)
                }
            }) && fitted,
            format!(
                "{name}: fit a row: before {fit_before:?} ({to_into:?}, A, {to_add:?}, A, {to_row:?} to the row, A); \
                 after {fit_after:?} ({bumpers_in} bumper, {add_after:?}, {row_after:?} to the row, Y); Y fitted it: {fitted}"
            ),
        );

        // Where the ring rests after A on an inventory row's FIT (on the
        // desktop it was lost: the existing fault) and after Y; after A on
        // a part's `−` and after X.
        for (button, tag) in [
            (MenuNav::Accept, "A on FIT"),
            (MenuNav::North, "Y on FIT"),
            (MenuNav::Accept, "A on −"),
            (MenuNav::West, "X on −"),
        ] {
            let mut rig = fresh(&format!("presses-ring-{}", tag.replace(' ', "-")));
            let stop = if tag.ends_with("FIT") {
                if touch {
                    rig.touch_step(1);
                }
                let view = rig.view();
                view.inventory
                    .iter()
                    .find(|i| i.place_refusal.is_none())
                    .cloned()
                    .and_then(|row| rig.fit_stop(&row))
            } else {
                rig.shell.select_lab_section(section);
                rig.settled();
                rig.slot_stop(section, slot)
            };
            let Some(stop) = stop else {
                check(false, format!("{name}: no stop for {tag}"));
                continue;
            };
            rig.put_focus(stop);
            rig.settled();
            let before = rig.shell.lab_edits().len();
            rig.pad(&[button]);
            let seen = rig.settled();
            let edits = edits_since(&rig, before);
            let after = rig.pad(&[MenuNav::Down]);
            check(
                edits.len() == 1 && seen.focus.is_some(),
                format!(
                    "{name}: {tag}: edits {edits:?}; the ring then on {:?}; a Down then on {:?}",
                    seen.focus, after.focus
                ),
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ---- **A pad on the Options screen's pages** (the desktop Controls page
// under its fold): each tab, each page of the Graphics tab and the Controls
// page's three halves, on both desktop sizes and the touch frame.

/// The Options screen's pages, by the names the census prints.
const OPTIONS_PAGES: [&str; 13] = [
    "gameplay",
    "presentation",
    "graphics:display",
    "graphics:quality",
    "graphics:cockpit",
    "graphics:hud",
    "graphics:vr",
    "graphics:advanced",
    "sound",
    "about",
    "controls:controller",
    "controls:keyboard",
    "controls:devices",
];

/// `page` of the Options screen opened on `rig`, from the Bridge or, with
/// `title`, from the main menu.
fn open_options_page(rig: &mut Rig, page: &str, title: bool) {
    use crate::controls_page::View;
    use crate::settings_rows::PageTab;
    if title {
        let _ = rig.shell.main_menu();
    }
    let _ = rig.shell.open_options();
    screens::reset_tab();
    crate::controls_page::with(crate::controls_page::Page::close);
    let graphics = |tab| {
        screens::show_tab(screens::Tab::Graphics);
        screens::show_graphics_tab(tab);
    };
    let controls = |view| {
        crate::controls_page::with(|p| {
            p.open();
            p.flight.view = view;
        });
    };
    match page {
        "gameplay" => screens::show_tab(screens::Tab::Gameplay),
        "presentation" => screens::show_tab(screens::Tab::Presentation),
        "graphics:display" => graphics(PageTab::Display),
        "graphics:quality" => graphics(PageTab::Quality),
        "graphics:cockpit" => graphics(PageTab::Cockpit),
        "graphics:hud" => graphics(PageTab::Hud),
        "graphics:vr" => graphics(PageTab::Vr),
        "graphics:advanced" => graphics(PageTab::Advanced),
        "sound" => screens::show_tab(screens::Tab::Sound),
        "about" => screens::show_tab(screens::Tab::About),
        "controls:controller" => controls(View::Controller),
        "controls:keyboard" => controls(View::KeyboardMouse),
        "controls:devices" => controls(View::FlightDevices),
        _ => unreachable!("{page}"),
    }
}

/// The Options screen closed again: its tab, the Controls page.
fn close_options_page() {
    crate::controls_page::with(|p| {
        p.close();
        p.flight.view = crate::controls_page::View::Controller;
    });
    screens::reset_tab();
}

/// One stop of a page's scroll area: the control and the words that name
/// it.
#[derive(Clone, Debug)]
struct PageStop {
    id: egui::Id,
    words: String,
}

/// What a walk saw at a stop: the control, its words, and whether it showed
/// whole (on screen, nothing of it clipped) once the list had followed it.
type WalkStop = (egui::Id, String, bool);

/// The words that name a stop at `rect`: those drawn whole inside it, and
/// in brackets those of its row within 480 points to its left.
fn stop_words(seen: &Look, rect: egui::Rect) -> String {
    let drawn =
        |t: &&Shown| t.clip.expand(0.5).contains_rect(t.rect) && seen.screen.contains_rect(t.rect);
    let short = |t: &Shown| t.text.chars().take(48).collect::<String>();
    let inside: Vec<String> = seen
        .texts
        .iter()
        .filter(drawn)
        .filter(|t| rect.contains(t.rect.center()))
        .map(short)
        .collect();
    let mut left: Vec<&Shown> = seen
        .texts
        .iter()
        .filter(drawn)
        .filter(|t| {
            rect.y_range().contains(t.rect.center().y)
                && t.rect.right() <= rect.left() + 1.0
                && t.rect.left() >= rect.left() - 480.0
        })
        .collect();
    left.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
    let mut words = inside.join(" | ");
    if !left.is_empty() {
        let row: Vec<String> = left.iter().map(|t| short(t)).collect();
        words.push_str(&format!(" [{}]", row.join(" / ")));
    }
    words
}

impl Rig<'_> {
    /// Looks for `ms` milliseconds of the host's clock: a wheel's scroll
    /// eases by it.
    fn rest(&mut self, ms: u64) -> Look {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        let mut seen = self.look();
        while std::time::Instant::now() < until {
            seen = self.look();
        }
        seen
    }

    /// **The page's scroll area**: the largest of the last pass's views
    /// (egui's surface over a scroll area, which drags and does not click).
    fn page_view(&self) -> Option<egui::Rect> {
        self.host.context().viewport(|viewport| {
            viewport
                .prev_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.order != egui::Order::Tooltip)
                .flat_map(|(_, widgets)| widgets.iter())
                .filter(|w| {
                    w.enabled
                        && w.sense.senses_drag()
                        && !w.sense.senses_click()
                        && w.interact_rect.is_positive()
                })
                .map(|w| w.interact_rect)
                .max_by(|a, b| a.area().total_cmp(&b.area()))
        })
    }

    /// Whether the last pass showed `id` whole: on screen, nothing of it
    /// clipped.
    fn shows_whole(&self, id: egui::Id) -> bool {
        let screen = self.host.context().screen_rect();
        self.host.context().viewport(|viewport| {
            viewport.prev_pass.widgets.get(id).is_some_and(|w| {
                let (r, i) = (w.rect, w.interact_rect);
                i.is_positive()
                    && i.min.x <= r.min.x + 0.5
                    && i.min.y <= r.min.y + 0.5
                    && i.max.x >= r.max.x - 0.5
                    && i.max.y >= r.max.y - 0.5
                    && screen.expand(0.5).contains_rect(r)
            })
        })
    }

    /// The stops the last pass showed whole in `view`, top to bottom, each
    /// with its words.
    fn stops_shown_in(&self, seen: &Look, view: egui::Rect) -> Vec<(egui::Id, egui::Rect, String)> {
        let mut shown: Vec<(egui::Id, egui::Rect)> = self.host.context().viewport(|viewport| {
            viewport
                .prev_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.order != egui::Order::Tooltip)
                .flat_map(|(_, widgets)| widgets.iter())
                .filter(|w| {
                    w.enabled
                        && w.sense.is_focusable()
                        && (w.sense.senses_click() || !w.sense.senses_drag())
                        && w.rect.width().min(w.rect.height()) >= 8.0
                        && view.expand(4.0).contains(w.rect.center())
                })
                .map(|w| (w.id, w.rect))
                .collect()
        });
        shown.retain(|(id, _)| self.shows_whole(*id));
        shown.sort_by(|a, b| {
            (a.1.top(), a.1.left())
                .partial_cmp(&(b.1.top(), b.1.left()))
                .unwrap()
        });
        shown
            .into_iter()
            .map(|(id, rect)| (id, rect, stop_words(seen, rect)))
            .collect()
    }

    /// Where `id` stood in the last pass.
    fn place(&self, id: egui::Id) -> egui::Rect {
        self.host
            .context()
            .read_response(id)
            .map_or(egui::Rect::NOTHING, |r| r.rect)
    }

    /// The wheel turned `by` points over `at` (down the page is negative),
    /// and the scroll come to rest.
    fn wheel(&mut self, at: egui::Pos2, by: f32) -> Look {
        self.host.push_event(egui::Event::PointerMoved(at));
        self.host.push_event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, by),
            modifiers: egui::Modifiers::default(),
        });
        self.rest(350)
    }

    /// **The census of a page's scroll area**: every stop that shows whole
    /// in `view` as the wheel turns the page down in steps of under half
    /// the view, over its left and its right half (a list of its own in
    /// either), in the order first seen. The host's memory (the scroll, the
    /// focus) is put back as it was after.
    fn census(&mut self, view: egui::Rect) -> Vec<PageStop> {
        let kept = self.host.context().memory(Clone::clone);
        let mut found: Vec<PageStop> = Vec::new();
        let turn = (view.height() * 0.4).max(40.0);
        for fraction in [0.25, 0.75] {
            let at = egui::pos2(view.left() + view.width() * fraction, view.center().y);
            let mut seen = self.rest(100);
            let mut last: Vec<egui::Id> = Vec::new();
            for _ in 0..80 {
                let shown = self.stops_shown_in(&seen, view);
                let ids: Vec<egui::Id> = shown.iter().map(|s| s.0).collect();
                for (id, _, words) in shown {
                    if !found.iter().any(|f| f.id == id) {
                        found.push(PageStop { id, words });
                    }
                }
                if ids == last {
                    break;
                }
                last = ids;
                seen = self.wheel(at, -turn);
            }
            self.host.context().memory_mut(|m| *m = kept.clone());
        }
        self.host.push_event(egui::Event::PointerGone);
        self.host.context().memory_mut(|m| *m = kept);
        self.rest(100);
        found
    }

    /// Where the last pass drew `id`, its whole place and what its clip
    /// left of it, for a stop a walk rests on unshown.
    fn place_of(&self, id: egui::Id) -> String {
        self.host.context().viewport(|viewport| {
            viewport.prev_pass.widgets.get(id).map_or_else(
                || "not drawn".to_owned(),
                |w| format!("rect {:?}, shown {:?}", w.rect, w.interact_rect),
            )
        })
    }

    /// The words the census gave `id`, else those of the focus as seen.
    fn words_of(stops: &[PageStop], id: egui::Id, seen: &Look) -> String {
        stops.iter().find(|s| s.id == id).map_or_else(
            || seen.focus.clone().unwrap_or_default(),
            |s| s.words.clone(),
        )
    }

    /// **The walk by one step over and over** from `start` while it stays
    /// among `stops`: each stop it rests on, until the step stands still,
    /// leaves `stops`, comes back to a stop, or after `limit`; and why it
    /// ended.
    fn walk_steps(
        &mut self,
        start: egui::Id,
        step: MenuNav,
        stops: &[PageStop],
        limit: usize,
    ) -> (Vec<WalkStop>, String) {
        self.put_focus(start);
        let mut seen = self.settled();
        let mut out: Vec<WalkStop> = Vec::new();
        let mut at = start;
        loop {
            let whole = self.shows_whole(at);
            let mut words = Self::words_of(stops, at, &seen);
            if !whole {
                words.push_str(&format!(" ({})", self.place_of(at)));
            }
            out.push((at, words, whole));
            if out.len() > limit {
                return (out, "the limit".to_owned());
            }
            self.pad(&[step]);
            seen = self.settled();
            match self.focus() {
                None => return (out, "lost the focus".to_owned()),
                Some(next) if next == at => return (out, "stood still".to_owned()),
                Some(next) if !stops.iter().any(|s| s.id == next) => {
                    return (out, format!("left the area for {:?}", seen.focus));
                }
                Some(next) if out.iter().any(|s| s.0 == next) => {
                    return (out, format!("came back to {:?}", seen.focus));
                }
                Some(next) => at = next,
            }
        }
    }

    /// **The stops of `stops` some walk reaches** from `start`: from each
    /// reached, a step each way taken as the pad left the page when it
    /// reached it (the host's memory, its scroll and focus, kept then and
    /// put back), and the stops of `stops` it lands on.
    fn reach(&mut self, start: egui::Id, stops: &[PageStop]) -> Vec<egui::Id> {
        self.put_focus(start);
        self.settled();
        let mut reached = vec![(start, self.host.context().memory(Clone::clone))];
        let mut next_one = 0;
        while next_one < reached.len() {
            let (id, kept) = reached[next_one].clone();
            next_one += 1;
            for nav in [MenuNav::Down, MenuNav::Right, MenuNav::Up, MenuNav::Left] {
                self.host.context().memory_mut(|m| *m = kept.clone());
                self.look();
                // A screen that sets the focus itself as it draws (the
                // main menu's) may take it from the restored memory.
                if self.focus() != Some(id) {
                    self.put_focus(id);
                    self.settled();
                }
                self.pad(&[nav]);
                self.settled();
                if let Some(next) = self.focus()
                    && stops.iter().any(|s| s.id == next)
                    && !reached.iter().any(|(r, _)| *r == next)
                {
                    reached.push((next, self.host.context().memory(Clone::clone)));
                }
            }
        }
        reached.into_iter().map(|(id, _)| id).collect()
    }
}

/// **One page's census and walks**, printed: its scroll area's stops, the
/// walk Down from the first and back Up from where it ended, each stop with
/// whether it showed whole, and the stops no walk reaches. The failures:
/// a stop no walk reaches, a stop the walk Down or Up rests on unshown.
fn walk_page(rig: &mut Rig, name: &str, failures: &mut Vec<String>) {
    let seen = rig.settled();
    let start = rig.host.context().memory(Clone::clone);
    let Some(view) = rig.page_view() else {
        println!("options-walk: {name}: no scroll area");
        return;
    };
    let stops = rig.census(view);
    let shown_at_start = rig.stops_shown_in(&seen, view).len();
    println!(
        "options-walk: {name}: scroll area {view:?}, {} stops, {shown_at_start} shown at the start",
        stops.len()
    );
    for (i, s) in stops.iter().enumerate() {
        println!("options-walk: {name}:   stop {i:>3} {:?}", s.words);
    }
    let Some(first) = stops.first().map(|s| s.id) else {
        return;
    };
    let line = |w: &[WalkStop]| -> Vec<String> {
        w.iter()
            .map(|(_, words, whole)| format!("{}{words}", if *whole { "" } else { "UNSHOWN " }))
            .collect()
    };
    let (down, why_down) = rig.walk_steps(first, MenuNav::Down, &stops, stops.len() + 4);
    println!(
        "options-walk: {name}: Down: {} stops, then {why_down}",
        down.len()
    );
    for (i, l) in line(&down).iter().enumerate() {
        println!("options-walk: {name}:   down {i:>3} {l}");
    }
    let last = down.last().map_or(first, |s| s.0);
    let (up, why_up) = rig.walk_steps(last, MenuNav::Up, &stops, stops.len() + 4);
    println!(
        "options-walk: {name}: Up: {} stops, then {why_up}",
        up.len()
    );
    for (i, l) in line(&up).iter().enumerate() {
        println!("options-walk: {name}:   up {i:>3} {l}");
    }
    let unshown: Vec<&String> = down
        .iter()
        .chain(&up)
        .filter(|s| !s.2)
        .map(|s| &s.1)
        .collect();
    if !unshown.is_empty() {
        failures.push(format!(
            "{name}: the walks rest on stops unshown: {unshown:?}"
        ));
    }
    let mut reached = rig.reach(first, &stops);
    reached.extend(down.iter().chain(&up).map(|s| s.0));
    reached.sort_by_key(|id| id.value());
    reached.dedup();
    let never: Vec<&String> = stops
        .iter()
        .filter(|s| !reached.contains(&s.id))
        .map(|s| &s.words)
        .collect();
    println!(
        "options-walk: {name}: some walk reaches {} of {} stops; never: {never:?}",
        reached.len(),
        stops.len()
    );
    if !never.is_empty() {
        // Where the first of them stand on the page as it opened.
        rig.host.context().memory_mut(|m| *m = start.clone());
        rig.look();
        for s in stops.iter().filter(|s| !reached.contains(&s.id)).take(3) {
            println!(
                "options-walk: {name}:   never {:?} at {}",
                s.words,
                rig.place_of(s.id)
            );
        }
        println!(
            "options-walk: {name}:   from {:?} at {}",
            down.last().map(|s| &s.1),
            down.last().map_or_else(String::new, |s| rig.place_of(s.0))
        );
    }
    if !never.is_empty() {
        failures.push(format!(
            "{name}: no walk reaches {} of {} stops: {never:?}",
            never.len(),
            stops.len()
        ));
    }
}

/// **Every page of the Options screen under a pad** (the desktop Controls
/// page's fold): on both desktop sizes and the touch frame, each tab, each
/// page of the Graphics tab and the Controls page's three halves (and the
/// Controls page opened from the main menu): the page's scroll area's
/// stops, the walk Down from its first and back Up, and the stops no walk
/// reaches, printed. Every stop is reached by some walk, and every stop a
/// walk rests on shows whole.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_every_options_page_walks_past_its_fold() {
    let archive = archive();
    let mut failures = Vec::new();
    let only = std::env::var("MERCS_OPTIONS_WALK").ok();
    for display in DISPLAYS {
        let mut pages: Vec<(&str, bool)> = OPTIONS_PAGES.iter().map(|p| (*p, false)).collect();
        if !matches!(display, Display::Touch) {
            pages.push(("controls:controller", true));
        }
        for (page, title) in pages {
            if only.as_deref().is_some_and(|o| !page.contains(o)) {
                continue;
            }
            let mut rig = Rig::new(&archive, display, "options-walk");
            open_options_page(&mut rig, page, title);
            let name = format!(
                "{} {page}{}",
                display.name(),
                if title { " (main menu)" } else { "" }
            );
            walk_page(&mut rig, &name, &mut failures);
            close_options_page();
        }
    }
    for f in &failures {
        println!("options-walk: FAIL {f}");
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The census's stop whose words begin with `words`, the first of them.
fn census_stop(stops: &[PageStop], words: &str) -> Option<egui::Id> {
    stops
        .iter()
        .find(|s| s.words.starts_with(words))
        .map(|s| s.id)
}

/// **The desktop Controls page reaches every row** (the controller's
/// traps; the rows under its fold): at 1280x720 and 1920x1080, opened from
/// the Bridge and from the main menu. The walk Down from the first stop
/// rests on each row of the left column in order, each shown whole, to
/// the head tracking's last control; the walk back Up rests on every
/// row below the layers and on every slider's value, each shown whole; every
/// stop of the page some walk reaches. At the bottom, walked to step by
/// step, Right and A choose another button picture, the ring shown (what
/// Right does on the rumble's value is printed: a slider's value box takes
/// no Left or Right, on this page as before). A REBIND's wait takes the
/// pad (Menu gives it up)
/// and leaves the ring on its row. Before, the walk Down rested on "Invert
/// the aim" and "Swap the sticks" clipped at the fold and left for BACK.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_the_controls_page_reaches_every_row() {
    use crate::pad_bindings::ButtonPictures;
    let archive = archive();
    let mut failures = Vec::new();
    let mut check = |ok: bool, line: String| {
        println!("controls-page: {}{line}", if ok { "" } else { "FAIL " });
        if !ok {
            failures.push(line);
        }
    };
    let column = [
        "Xbox",
        "First layer",
        "Invert the aim up and down",
        "Swap the sticks (aim on the left)",
        "Throttle follows the stick",
        "Automatic [Button pictures in the shell]",
        "Head tracking",
    ];
    let values = [
        "Aim sensitivity, left and right",
        "Aim sensitivity, up and down",
        "Left stick dead zone",
        "Right stick dead zone",
        "Trigger pull to fire",
        "Rumble (nought is off)",
    ];
    for display in [Display::Desktop(1280, 720), Display::Desktop(1920, 1080)] {
        for title in [false, true] {
            let name = format!(
                "{}{}",
                display.name(),
                if title { " from the main menu" } else { "" }
            );
            // The census on a rig of its own, the walks on a fresh one.
            let mut rig = Rig::new(&archive, display, "controls-census");
            open_options_page(&mut rig, "controls:controller", title);
            rig.settled();
            let Some(view) = rig.page_view() else {
                check(false, format!("{name}: no scroll area"));
                close_options_page();
                continue;
            };
            let stops = rig.census(view);
            drop(rig);
            let mut rig = Rig::new(&archive, display, "controls-walk");
            open_options_page(&mut rig, "controls:controller", title);
            rig.settled();
            // The page as it opened, put back before each check below.
            let opened = rig.host.context().memory(Clone::clone);
            let reopen = |rig: &mut Rig| {
                rig.host.context().memory_mut(|m| *m = opened.clone());
                rig.look();
            };
            let Some(first) = stops.first().map(|s| s.id) else {
                check(false, format!("{name}: no stops"));
                close_options_page();
                continue;
            };
            // Down, every row of the column in order, each shown.
            let (down, why) = rig.walk_steps(first, MenuNav::Down, &stops, stops.len() + 4);
            let words: Vec<&str> = down.iter().map(|s| s.1.as_str()).collect();
            let mut at = 0;
            let in_order = column.iter().all(|want| {
                match words[at..].iter().position(|w| w.starts_with(want)) {
                    Some(found) => {
                        at += found + 1;
                        true
                    }
                    None => false,
                }
            });
            let unshown: Vec<&str> = down.iter().filter(|s| !s.2).map(|s| s.1.as_str()).collect();
            check(
                in_order && unshown.is_empty(),
                format!(
                    "{name}: Down from {:?}: {} stops {words:?}, then {why}; every row in order: \
                     {in_order}; unshown: {unshown:?}",
                    column[0],
                    down.len()
                ),
            );
            // Up from where it ended, every value on the way, each shown.
            let last = down.last().map_or(first, |s| s.0);
            let (up, why) = rig.walk_steps(last, MenuNav::Up, &stops, stops.len() + 4);
            let words: Vec<&str> = up.iter().map(|s| s.1.as_str()).collect();
            // The layer row is no stop Up from the first slider's value: the
            // step keeps to the value's column, and the next row up there
            // is the drawing's (as before; Down and Left/Right reach it).
            let missed: Vec<&str> = values
                .iter()
                .chain(column.iter().filter(|w| **w != "First layer"))
                .filter(|want| !words.iter().any(|w| w.contains(*want)))
                .copied()
                .collect();
            let unshown: Vec<&str> = up.iter().filter(|s| !s.2).map(|s| s.1.as_str()).collect();
            check(
                missed.is_empty() && unshown.is_empty(),
                format!(
                    "{name}: Up: {} stops {words:?}, then {why}; missed {missed:?}; unshown \
                     {unshown:?}",
                    up.len()
                ),
            );
            // Every stop some walk reaches.
            let mut reached = rig.reach(first, &stops);
            reached.extend(down.iter().chain(&up).map(|s| s.0));
            reached.sort_by_key(|id| id.value());
            reached.dedup();
            reached.retain(|id| stops.iter().any(|s| s.id == *id));
            let never: Vec<&str> = stops
                .iter()
                .filter(|s| !reached.contains(&s.id))
                .map(|s| s.words.as_str())
                .collect();
            check(
                never.is_empty(),
                format!(
                    "{name}: some walk reaches {} of {} stops; never {never:?}",
                    reached.len(),
                    stops.len()
                ),
            );
            // At the bottom: Right and A on the button pictures, Right on
            // the rumble.
            let pictures =
                |_: &Rig| crate::controls_page::with(|p| p.controls.settings.button_pictures);
            let rumble = || crate::controls_page::with(|p| p.controls.settings.rumble);
            match census_stop(&stops, "Automatic [Button pictures in the shell]") {
                Some(automatic) => {
                    // Walked down to it from the top, step by step.
                    reopen(&mut rig);
                    rig.put_focus(first);
                    rig.settled();
                    let mut walked = false;
                    for _ in 0..stops.len() {
                        if rig.focus() == Some(automatic) {
                            walked = true;
                            break;
                        }
                        rig.pad(&[MenuNav::Down]);
                        rig.settled();
                    }
                    let before = pictures(&rig);
                    let seen = rig.pad(&[MenuNav::Right]);
                    let seen_after = rig.settled();
                    let on_xbox = on(&seen_after.focus, "Xbox");
                    rig.pad(&[MenuNav::Accept]);
                    rig.settled();
                    let after = pictures(&rig);
                    let shown = rig.focus().is_some_and(|id| rig.shows_whole(id));
                    check(
                        walked && on_xbox && after == ButtonPictures::Xbox && shown,
                        format!(
                            "{name}: the button pictures: the walk reached Automatic {walked}; \
                             Right to {:?}, then A: {before:?} to {after:?}, the ring shown {shown}",
                            seen.focus.or(seen_after.focus)
                        ),
                    );
                }
                None => check(false, format!("{name}: no stop on the button pictures")),
            }
            match stops
                .iter()
                .find(|s| s.words.contains("[Rumble (nought is off)]"))
                .map(|s| s.id)
            {
                Some(value) => {
                    // Measured, not required: a slider's value box takes
                    // no Left or Right (egui keeps them for its caret), so
                    // the pad has never stepped this page's sliders.
                    reopen(&mut rig);
                    rig.put_focus(value);
                    rig.settled();
                    let before = rumble();
                    rig.pad(&[MenuNav::Right]);
                    rig.settled();
                    let after = rumble();
                    let stayed = rig.focus() == Some(value) && rig.shows_whole(value);
                    println!(
                        "controls-page: {name}: Right on the rumble's value: {before} to {after}, \
                         the ring stayed and shown {stayed}"
                    );
                }
                None => check(false, format!("{name}: no stop on the rumble's value")),
            }
            // A REBIND's wait: A on the first row's, a pad press is the
            // page's (Menu gives up), the ring stays on the row.
            match census_stop(&stops, "REBIND [Fire selected weapon") {
                Some(rebind) => {
                    reopen(&mut rig);
                    rig.put_focus(rebind);
                    rig.settled();
                    rig.pad(&[MenuNav::Accept]);
                    let seen = rig.settled();
                    let waiting = crate::controls_page::with(|p| p.capturing.is_some());
                    let ring_waiting = rig.focus() == Some(rebind) && on(&seen.focus, "WAITING");
                    let rest = PadState {
                        connected: true,
                        ..PadState::default()
                    };
                    let mut down = rest.clone();
                    down.buttons[PadButton::DPadDown.index()] = true;
                    let mut menu = rest.clone();
                    menu.buttons[PadButton::Menu.index()] = true;
                    let (took_down, took_menu, after) = crate::controls_page::with(|p| {
                        // D-pad Down while it waits would bind it: only ask
                        // whether the page takes it, then put it back.
                        let kept = p.controls.clone();
                        let took_down = p.take_pad(&down, &rest);
                        p.controls = kept;
                        p.capture(crate::pad_bindings::PadAction::ALL[0]);
                        let took_menu = p.take_pad(&menu, &rest);
                        let after = p.capturing;
                        p.pad = PadState::default();
                        (took_down, took_menu, after)
                    });
                    let seen = rig.settled();
                    let ring_back = rig.focus() == Some(rebind) && on(&seen.focus, "REBIND");
                    let moved = rig.pad(&[MenuNav::Down]);
                    let moves_on = rig.focus().is_some_and(|id| id != rebind);
                    check(
                        waiting
                            && ring_waiting
                            && took_down
                            && took_menu
                            && after.is_none()
                            && ring_back
                            && moves_on,
                        format!(
                            "{name}: REBIND: A waits {waiting}, the ring on WAITING {ring_waiting}; \
                             the page takes D-pad Down {took_down} and Menu {took_menu} (then \
                             waiting {after:?}); the ring back on REBIND {ring_back}; a Down then \
                             to {:?}",
                            moved.focus
                        ),
                    );
                }
                None => check(false, format!("{name}: no REBIND stop")),
            }
            close_options_page();
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ---- **A pad on the shell's sliders** (a ringed value's rule on every
// slider): the census of every value a pad stands on in the Options screen,
// and the Controls page's sliders stepped one by one.

/// The settings files a value's step writes, each in a scratch folder of
/// its own, so a test's step never reaches the machine's own.
fn hold_settings_files(tag: &str) -> (crate::test_switches::Environment, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("mercs-sliders-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut held = crate::test_switches::Environment::hold();
    for (lever, file) in [
        ("MERCS_CONTROLS", "controls.json"),
        ("MERCS_GRAPHICS", "graphics.json"),
        ("MERCS_SOUND", "sound.json"),
        ("MERCS_INSTALL", "install.json"),
    ] {
        held.set(lever, dir.join(file));
    }
    (held, dir)
}

/// The Controls page's FLIGHT DEVICES with a stick and pedals, the stick
/// picked under the Classic SideWinder's profile, its lever's settings open
/// (the self-test's shot of the page).
fn devices_with_a_stick() {
    crate::controls_page::with(|page| {
        use crate::devices::{DeviceKind, DeviceSnapshot, Hat};
        let stick = |identity: &str, axes: Vec<f32>, buttons: usize, hats: usize| DeviceSnapshot {
            identity: identity.to_owned(),
            name: "vJoy Device".to_owned(),
            kind: DeviceKind::Unknown,
            vendor: Some(0x1234),
            product: Some(0xbead),
            axes,
            buttons: vec![false; buttons],
            hats: vec![Hat::Centre; hats],
        };
        let one = stick("stick-1", vec![0.35, -0.2, 0.1, -0.6], 12, 1);
        page.take_devices(vec![one.clone(), stick("pedals-1", vec![0.0; 3], 1, 0)]);
        page.controls.bindings =
            crate::devices::profiles::Profile::ClassicSideWinder.bindings(&one);
        page.flight.selected = Some("stick-1".to_owned());
        page.flight.row = page
            .controls
            .bindings
            .iter()
            .position(crate::devices::bindings::Binding::is_lever);
    });
}

/// The open lever binding's row, as [`devices_with_a_stick`] opened it.
fn lever_row() -> usize {
    crate::controls_page::with(|p| p.flight.row).expect("a lever's settings open")
}

impl Rig<'_> {
    /// Where the last pass drew `id`.
    fn rect_of(&self, id: egui::Id) -> Option<egui::Rect> {
        self.host
            .context()
            .viewport(|viewport| viewport.prev_pass.widgets.get(id).map(|w| w.rect))
    }

    /// **A slider's rail** level with `rect` and just left of it: a control
    /// that drags and does not click, as egui's slider lays its rail before
    /// its value.
    fn rail_left_of(&self, rect: egui::Rect) -> Option<egui::Rect> {
        self.host.context().viewport(|viewport| {
            viewport
                .prev_pass
                .widgets
                .layers()
                .flat_map(|(_, widgets)| widgets.iter())
                .find(|w| {
                    w.enabled
                        && w.sense.senses_drag()
                        && !w.sense.senses_click()
                        && w.rect.width() >= 16.0
                        && w.rect.y_range().contains(rect.center().y)
                        && w.rect.right() <= rect.left() + 1.0
                        && w.rect.right() >= rect.left() - 40.0
                })
                .map(|w| w.rect)
        })
    }

    /// **What the value the ring rests on is**, the ring put on it and
    /// settled: an egui slider's value box (a text field with a rail just
    /// left of it), a touch row's stepper (its `-` and `+` drawn in it) or a
    /// track of the desktop's Options pages (a stop that drags, a figure in
    /// it). `None` for any other stop: a text box, a button, the resolution's
    /// row (its arrows are stops of their own, which A presses).
    fn value_kind(&self, id: egui::Id, seen: &Look) -> Option<&'static str> {
        let response = self.host.context().read_response(id)?;
        let rect = response.rect;
        if egui::text_edit::TextEditState::load(self.host.context(), id).is_some()
            || self.host.text_field().is_some()
        {
            return self.rail_left_of(rect).map(|_| "slider");
        }
        let words = stop_words(seen, rect);
        let inside = inside_words(&words);
        if self.touch() {
            return (inside.contains(&"-") && inside.contains(&"+")).then_some("stepper");
        }
        let figure = inside.iter().any(|w| w.chars().any(|c| c.is_ascii_digit()));
        (response.sense.senses_drag() && figure).then_some("track")
    }

    /// Whether the stop could be a value ([`Self::value_kind`]), as the
    /// census saw it, before the ring is put on it: on the touch frame a
    /// row with its `-` and `+`, on the desktop a stop that drags.
    fn may_be_value(&self, stop: &PageStop) -> bool {
        if self.touch() {
            let inside = inside_words(&stop.words);
            return inside.contains(&"-") && inside.contains(&"+");
        }
        self.host.context().viewport(|viewport| {
            viewport
                .prev_pass
                .widgets
                .get(stop.id)
                .is_some_and(|w| w.sense.senses_drag())
        })
    }

    /// **The ring put on `id` and the stop brought whole into `view`** by
    /// the wheel over it, as the census found it (the census leaves the
    /// page scrolled as it opened).
    fn ring_in_view(&mut self, id: egui::Id, view: egui::Rect) {
        self.put_focus(id);
        self.settled();
        let turn = (view.height() * 0.4).max(40.0);
        for _ in 0..80 {
            if self.shows_whole(id) {
                break;
            }
            let Some(rect) = self.rect_of(id) else {
                break;
            };
            let x = rect.center().x.clamp(view.left() + 4.0, view.right() - 4.0);
            let by = if rect.center().y > view.center().y {
                -turn
            } else {
                turn
            };
            self.wheel(egui::pos2(x, view.center().y), by);
        }
        self.host.push_event(egui::Event::PointerGone);
        self.settled();
    }

    /// The words drawn inside the stop at `id` once the look has settled
    /// (not those of its row beside it, which a step elsewhere may change).
    fn value_words(&mut self, id: egui::Id) -> String {
        let seen = self.settled();
        self.rect_of(id)
            .map(|rect| inside_words(&stop_words(&seen, rect)).join(" | "))
            .unwrap_or_default()
    }

    /// **Left and Right on the value at `id`**, the ring put there first:
    /// what each did, and whether it stepped (the ring stayed, and Right or,
    /// at its top, Left changed its words, which a last step put back). The
    /// value is left as it was.
    fn try_value(&mut self, id: egui::Id) -> (String, bool) {
        self.put_focus(id);
        let before = self.value_words(id);
        self.pad(&[MenuNav::Right]);
        let right = self.value_words(id);
        if self.focus() != Some(id) {
            let to = self.settled().focus;
            self.put_focus(id);
            return (format!("{before:?}: Right moves the ring to {to:?}"), false);
        }
        self.pad(&[MenuNav::Left]);
        let left = self.value_words(id);
        if self.focus() != Some(id) {
            let to = self.settled().focus;
            return (
                format!("{before:?}: Right {right:?}; Left moves the ring to {to:?}"),
                false,
            );
        }
        let (by_right, by_left) = (right != before, left != right);
        if !by_right && by_left {
            // At its top: Right puts it back.
            self.pad(&[MenuNav::Right]);
        }
        let back = self.value_words(id) == before;
        (
            format!("{before:?}: Right {right:?}, Left {left:?}, put back {back}"),
            (by_right || by_left) && back,
        )
    }

    /// **A on the value at `id`**, the ring put there first: whether it
    /// opened the keys, and the ring's place and the words after. The keys
    /// put away again.
    fn press_value(&mut self, id: egui::Id) -> String {
        self.put_focus(id);
        let before = self.value_words(id);
        self.pad(&[MenuNav::Accept]);
        let after = self.value_words(id);
        let context = self.host.context().clone();
        let keys = crate::osk::desk_open(&context) || crate::osk::is_open(&context);
        let stayed = self.focus() == Some(id);
        if keys {
            crate::osk::set_desk(&context, None);
            crate::osk::close(&context);
            self.look();
        }
        format!(
            "A: the keys {}, the ring {}, the words {}",
            if keys { "opened" } else { "stayed shut" },
            if stayed { "stayed" } else { "moved" },
            if after == before {
                "as before".to_owned()
            } else {
                format!("now {after:?}")
            }
        )
    }
}

/// The words a stop's words name inside it ([`stop_words`]), without
/// those of its row beside it.
fn inside_words(words: &str) -> Vec<&str> {
    words
        .split(" [")
        .next()
        .unwrap_or_default()
        .split(" | ")
        .collect()
}

/// The pages whose values a test keeps (the Controls page's three halves
/// and Gameplay's rules, the rig's own): on every other page a step's
/// setting is the process's, which a test leaves at its defaults, so the
/// page goes on showing them.
fn keeps_its_values(page: &str) -> bool {
    page.starts_with("controls:") || page == "gameplay"
}

/// **The census of one page's values**: each stop of its scroll area the
/// ring can rest on that is a value ([`Rig::value_kind`]), its kind, what
/// A, Right and Left do on it (pressed only on a page that keeps its
/// values under test), printed. The failures: a value pressed that Right
/// or Left moves the ring off, or that neither steps.
fn census_values(
    rig: &mut Rig,
    name: &str,
    page: &str,
    rows: &mut Vec<String>,
    failures: &mut Vec<String>,
) {
    rig.settled();
    let Some(view) = rig.page_view() else {
        rows.push(format!("{name}: no scroll area"));
        return;
    };
    let mut stops = rig.census(view);
    // The keyboard's half folds three of its sliders away: opened by A on
    // their heading, as a player opens them.
    if page == "controls:keyboard"
        && let Some(heading) = census_stop(&stops, "Axis and zoom sensitivity")
    {
        rig.put_focus(heading);
        rig.pad(&[MenuNav::Accept]);
        rig.settled();
        stops = rig.census(view);
    }
    let mut found = 0;
    for stop in &stops {
        if !rig.may_be_value(stop) {
            continue;
        }
        rig.ring_in_view(stop.id, view);
        let seen = rig.settled();
        let Some(kind) = rig.value_kind(stop.id, &seen) else {
            continue;
        };
        found += 1;
        let (said, stepped) = if keeps_its_values(page) {
            rig.try_value(stop.id)
        } else {
            (
                "not pressed: the page shows the process's settings, a test's defaults".to_owned(),
                true,
            )
        };
        let a = if keeps_its_values(page) {
            rig.press_value(stop.id)
        } else {
            String::new()
        };
        let line = format!("{name} | {} | {kind} | {said} | {a}", stop.words);
        let failed = !stepped;
        rows.push(format!(
            "{}{line}",
            if failed { "DOES NOT STEP " } else { "" }
        ));
        if failed {
            failures.push(line);
        }
    }
    rows.push(format!(
        "{name}: {found} values among {} stops",
        stops.len()
    ));
}

/// **Every value a pad stands on in the Options screen steps** (a ringed
/// value's rule on every slider): on both desktop sizes and the touch
/// frame, each tab, each page of the Graphics tab and the Controls page's
/// three halves (FLIGHT DEVICES with a stick and its lever's settings open,
/// KEYBOARD & MOUSE with its axes unfolded), every stop that is a value:
/// its kind and what A, Right and Left do, printed as the census. With the
/// ring on a value Right and Left step it and the ring stays; where the page
/// keeps its values under test, Right or (at its top) Left changes it and
/// the other puts it back.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_every_value_in_the_options_steps() {
    let archive = archive();
    let (_held, dir) = hold_settings_files("census");
    let mut rows = Vec::new();
    let mut failures = Vec::new();
    let only = std::env::var("MERCS_OPTIONS_WALK").ok();
    for display in DISPLAYS {
        for page in OPTIONS_PAGES {
            if only.as_deref().is_some_and(|o| !page.contains(o)) {
                continue;
            }
            let mut rig = Rig::new(&archive, display, "values");
            open_options_page(&mut rig, page, false);
            if page == "controls:devices" {
                devices_with_a_stick();
            }
            let name = format!("{} {page}", display.name());
            census_values(&mut rig, &name, page, &mut rows, &mut failures);
            close_options_page();
            crate::controls_page::with(|p| *p = crate::controls_page::Page::default());
        }
    }
    for row in &rows {
        println!("values: {row}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **A on a value away from its default returns it there** (SOUND's levels,
/// on both desktop sizes and the touch frame): Left steps one down, A puts
/// it back and the ring stays; A's picture shows while it would act, on the
/// desktop over the DEFAULT key, and with a level where it belongs A does
/// nothing and has none. The key is the pointer's: it answers a click and is
/// no stop of the pad's.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_returns_a_moved_value_to_its_default() {
    use crate::sound_settings::Level;
    let archive = archive();
    let mut failures = Vec::new();
    for display in DISPLAYS {
        for level in [Level::Speech, Level::Music] {
            let mut rig = Rig::new(&archive, display, "value-default");
            open_options_page(&mut rig, "sound", false);
            level.set(level.default()).unwrap();
            rig.pictures = Some(crate::pad_badges::Set::Xbox);
            let name = format!("{} {level:?}", rig.name);
            let mut check = |ok: bool, what: &str| {
                println!(
                    "value-default: {}{name}: {what}",
                    if ok { "" } else { "FAIL " }
                );
                if !ok {
                    failures.push(format!("{name}: {what}"));
                }
            };
            let row = if rig.touch() {
                Some(egui::Id::new(("touch-option-row", level.name())))
            } else {
                rig.settled();
                let view = rig.page_view().expect("the page");
                census_stop(&rig.census(view), &format!("{} | ", level.name()))
            };
            let Some(row) = row else {
                check(false, "no row");
                continue;
            };
            rig.put_focus(row);
            rig.settled();
            check(
                badges_of(&rig, PadButton::South).is_empty(),
                "no picture at the default",
            );
            rig.pad(&[MenuNav::Accept]);
            check(
                level.now() == level.default(),
                "A at the default does nothing",
            );
            rig.pad(&[MenuNav::Left]);
            let seen = rig.settled();
            rig.still(
                &seen,
                &format!("value-default-{level:?}-{}", display.name()),
            );
            check(
                (level.now() - level.default() + 0.05).abs() < 1e-4,
                "Left steps it down",
            );
            let badges = badges_of(&rig, PadButton::South);
            check(badges.len() == 1, "A's picture shows");
            let key = seen.lowest_near("DEFAULT", rig.place(row));
            check(key.is_some(), "DEFAULT is on the row");
            if let (false, Some(key)) = (rig.touch(), key) {
                check(
                    badges.iter().all(|b| b.expand(12.0).intersects(key)),
                    "the picture is on the key",
                );
                let view = rig.page_view().expect("the page");
                let keys = rig
                    .census(view)
                    .into_iter()
                    .filter(|s| s.words.starts_with("DEFAULT"));
                check(keys.count() == 0, "the key is no stop");
                rig.click_at(key.center());
                check(
                    level.now() == level.default(),
                    "a click on the key returns it",
                );
                rig.put_focus(row);
                rig.pad(&[MenuNav::Left]);
            }
            rig.pad(&[MenuNav::Accept]);
            check(level.now() == level.default(), "A returns it");
            check(rig.focus() == Some(row), "the ring stays");
            rig.settled();
            check(
                badges_of(&rig, PadButton::South).is_empty(),
                "the picture goes",
            );
            level.set(level.default()).unwrap();
            close_options_page();
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// One of the Controls page's sliders as a test reads and sets it.
struct SliderUnderTest {
    /// The page's half, by [`OPTIONS_PAGES`]' name, and the slider's label.
    page: &'static str,
    label: &'static str,
    low: f64,
    high: f64,
    /// The step the pad takes: the slider's own, or a hundredth of its range.
    step: f64,
    get: Box<dyn Fn() -> f64>,
    set: Box<dyn Fn(f64)>,
    /// Whether the value was saved since the last ask, as the page saves.
    saved: Box<dyn Fn() -> bool>,
}

/// The pad's settings' six sliders (no step of their own: a hundredth of
/// each range).
fn controller_sliders() -> Vec<SliderUnderTest> {
    use crate::pad_bindings::PadSettings;
    type Field = fn(&mut PadSettings) -> &mut f32;
    let fields: [(&'static str, std::ops::RangeInclusive<f32>, Field); 6] = [
        (
            "Aim sensitivity, left and right",
            PadSettings::SENSITIVITY,
            |s| &mut s.pan_sensitivity,
        ),
        (
            "Aim sensitivity, up and down",
            PadSettings::SENSITIVITY,
            |s| &mut s.tilt_sensitivity,
        ),
        ("Left stick dead zone", PadSettings::DEAD_ZONE, |s| {
            &mut s.left_dead_zone
        }),
        ("Right stick dead zone", PadSettings::DEAD_ZONE, |s| {
            &mut s.right_dead_zone
        }),
        ("Trigger pull to fire", PadSettings::TRIGGER, |s| {
            &mut s.trigger_threshold
        }),
        ("Rumble (nought is off)", PadSettings::RUMBLE, |s| {
            &mut s.rumble
        }),
    ];
    let saves = || crate::controls_page::SAVES.with(std::cell::Cell::get);
    fields
        .into_iter()
        .map(|(label, range, field)| {
            let (low, high) = (f64::from(*range.start()), f64::from(*range.end()));
            let seen = std::rc::Rc::new(std::cell::Cell::new(saves()));
            SliderUnderTest {
                page: "controls:controller",
                label,
                low,
                high,
                step: (high - low) / 100.0,
                get: Box::new(move || {
                    crate::controls_page::with(|p| f64::from(*field(&mut p.controls.settings)))
                }),
                set: Box::new(move |v| {
                    crate::controls_page::with(|p| *field(&mut p.controls.settings) = v as f32);
                }),
                saved: Box::new(move || {
                    let now = saves();
                    now != seen.replace(now)
                }),
            }
        })
        .collect()
}

/// The keyboard and mouse half's four sliders (their own step, 0.05), read
/// from the file the page saves them to and set by writing it and loading
/// it again.
fn keyboard_sliders(dir: &std::path::Path) -> Vec<SliderUnderTest> {
    let file = dir.join("controls.keyboard.json");
    let read = {
        let file = file.clone();
        move || -> serde_json::Value {
            std::fs::read(&file)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default()
        }
    };
    [
        ("Sensitivity", "sensitivity"),
        ("Horizontal", "horizontal"),
        ("Vertical", "vertical"),
        ("Zoom multiplier", "zoom"),
    ]
    .into_iter()
    .map(|(label, key)| {
        let (get_read, set_read, set_file) = (read.clone(), read.clone(), file.clone());
        let modified = {
            let file = file.clone();
            move || std::fs::metadata(&file).and_then(|m| m.modified()).ok()
        };
        let seen = std::rc::Rc::new(std::cell::Cell::new(modified()));
        SliderUnderTest {
            page: "controls:keyboard",
            label,
            low: 0.05,
            high: 5.0,
            step: 0.05,
            get: Box::new(move || get_read()[key].as_f64().unwrap_or(1.0)),
            set: Box::new(move |v| {
                let mut profile = set_read();
                profile[key] = serde_json::json!(v);
                std::fs::write(&set_file, serde_json::to_vec_pretty(&profile).unwrap()).unwrap();
                crate::controls_page::with(|p| p.keyboard_mouse.reload());
            }),
            saved: Box::new(move || {
                let now = modified();
                now != seen.replace(now)
            }),
        }
    })
    .collect()
}

/// The flight devices' sliders on an open lever's settings (no step of
/// their own: a hundredth of each range), each saved by the page's
/// `save_change`, whose word under test is "Changed.".
fn device_sliders() -> Vec<SliderUnderTest> {
    use crate::devices::bindings::{AxisShape, CURVE, DEAD_ZONE, REVERSE_ZONE, SATURATION};
    type Field = fn(&mut AxisShape) -> &mut f32;
    let fields: [(&'static str, std::ops::RangeInclusive<f32>, Field); 4] = [
        ("Dead zone at idle", DEAD_ZONE, |s| &mut s.dead_zone),
        ("Saturation (the end reached at)", SATURATION, |s| {
            &mut s.saturation
        }),
        ("Curve (1 straight)", CURVE, |s| &mut s.curve),
        ("Reverse zone (of the lever's travel)", REVERSE_ZONE, |s| {
            s.reverse_below.get_or_insert(0.15)
        }),
    ];
    fields
        .into_iter()
        .map(|(label, range, field)| {
            let (low, high) = (f64::from(*range.start()), f64::from(*range.end()));
            SliderUnderTest {
                page: "controls:devices",
                label,
                low,
                high,
                step: (high - low) / 100.0,
                get: Box::new(move || {
                    let row = lever_row();
                    crate::controls_page::with(|p| {
                        f64::from(*field(&mut p.controls.bindings[row].shape))
                    })
                }),
                set: Box::new(move |v| {
                    let row = lever_row();
                    crate::controls_page::with(|p| {
                        *field(&mut p.controls.bindings[row].shape) = v as f32
                    });
                }),
                saved: Box::new(|| {
                    crate::controls_page::with(|p| p.status.take()).as_deref() == Some("Changed.")
                }),
            }
        })
        .collect()
}

impl Rig<'_> {
    /// **A pad button held** for `seconds` at `fps` frames a second and let
    /// go, each frame's steps routed as the window routes them: the steps
    /// it gave, and how many times `read` changed.
    fn hold_reading(
        &mut self,
        button: PadButton,
        seconds: f32,
        fps: f32,
        read: &dyn Fn() -> f64,
    ) -> (usize, usize) {
        let mut repeat = crate::pad_bindings::MenuRepeat::default();
        let rest = PadState {
            connected: true,
            ..PadState::default()
        };
        let mut held = rest.clone();
        held.buttons[button.index()] = true;
        let frames = (seconds * fps).round() as usize;
        let (mut steps, mut changes) = (0, 0);
        let mut before = rest.clone();
        for frame in 0..=frames {
            let now = if frame == frames { &rest } else { &held };
            let these = shell_menu_steps(
                &mut repeat,
                &self.host,
                now,
                &before,
                1.0 / fps,
                &crate::devices::nav::MenuInput::default(),
            );
            if !these.is_empty() {
                steps += these.len();
                let was = read();
                self.pad(&these);
                if read() != was {
                    changes += 1;
                }
            }
            before = now.clone();
        }
        (steps, changes)
    }
}

/// **One slider under the pad**, the ring on its value at `id`: Right steps
/// it up by its step and Left back, the ring staying, each step saved as
/// the page saves; Right held a second repeats (the same steps at 60 and at
/// 144 frames a second); at its top Right and at its bottom Left change
/// nothing; Up and Down walk on to another stop. A value near its top is
/// started from the middle of its range. The value put back.
fn check_slider(
    rig: &mut Rig,
    name: &str,
    id: egui::Id,
    slider: &SliderUnderTest,
    check: &mut dyn FnMut(bool, String),
) {
    let label = slider.label;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
    // A value within a second's steps of its top starts in the middle.
    let original = (slider.get)();
    if original + 8.0 * slider.step > slider.high {
        (slider.set)((slider.low + slider.high) / 2.0);
    }
    let start = (slider.get)();
    rig.put_focus(id);
    rig.settled();
    let _ = (slider.saved)();
    rig.pad(&[MenuNav::Right]);
    rig.settled();
    let up = (slider.get)();
    let saved_up = (slider.saved)();
    let stayed_up = rig.focus() == Some(id);
    rig.pad(&[MenuNav::Left]);
    rig.settled();
    let back = (slider.get)();
    let saved_back = (slider.saved)();
    let stayed_back = rig.focus() == Some(id);
    let want = (start + slider.step).min(slider.high);
    check(
        near(up, want) && near(back, start) && stayed_up && stayed_back && saved_up && saved_back,
        format!(
            "{name}: {label}: {start:.4}, Right {up:.4} (want {want:.4}), Left {back:.4}; the ring \
             stayed {stayed_up} {stayed_back}; saved {saved_up} {saved_back}"
        ),
    );
    // Held: a press, then after 0.4 s one every 0.12 s.
    let (steps, changes) = rig.hold_reading(PadButton::DPadRight, 1.0, 60.0, &*slider.get);
    let held_to = (slider.get)();
    (slider.set)(start);
    rig.put_focus(id);
    rig.settled();
    let (fast, _) = rig.hold_reading(PadButton::DPadRight, 1.0, 144.0, &*slider.get);
    (slider.set)(start);
    rig.put_focus(id);
    rig.settled();
    check(
        changes >= 5 && fast.abs_diff(steps) <= 1 && rig.focus() == Some(id),
        format!(
            "{name}: {label}: Right held 1 s: {steps} steps, {changes} changes, {start:.4} to \
             {held_to:.4}; at 144 fps {fast} steps"
        ),
    );
    // The ends hold.
    (slider.set)(slider.high);
    rig.put_focus(id);
    rig.settled();
    rig.pad(&[MenuNav::Right]);
    rig.settled();
    let top = (slider.get)();
    (slider.set)(slider.low);
    rig.put_focus(id);
    rig.settled();
    rig.pad(&[MenuNav::Left]);
    rig.settled();
    let bottom = (slider.get)();
    check(
        near(top, slider.high) && near(bottom, slider.low),
        format!(
            "{name}: {label}: Right at the top {top:.4} (of {:.4}), Left at the bottom {bottom:.4} \
             (of {:.4})",
            slider.high, slider.low
        ),
    );
    (slider.set)(original);
    // Up and Down walk on.
    let mut walks = Vec::new();
    for nav in [MenuNav::Up, MenuNav::Down] {
        rig.put_focus(id);
        rig.settled();
        let seen = rig.pad(&[nav]);
        let to = rig.settled().focus.or(seen.focus);
        let moved = rig.focus().is_some_and(|f| f != id);
        walks.push((nav, moved, to));
    }
    check(
        walks.iter().all(|(_, moved, _)| *moved) && near((slider.get)(), original),
        format!("{name}: {label}: Up and Down walk on: {walks:?}"),
    );
    rig.put_focus(id);
    rig.settled();
}

/// **A pad changes the Controls page's sliders** (a ringed value's rule):
/// at 1280x720 and 1920x1080, every slider of the page's three halves (the
/// pad's six settings; the keyboard and mouse's four, its axes unfolded;
/// FLIGHT DEVICES' on a stick's lever) checked by [`check_slider`]. And on
/// the rumble's value: A opens the keys on its figure and B there deletes
/// as in any field; B with the keys away closes the page, as from any of
/// its stops; a click on its rail is saved once, as a pad's step is.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_a_pad_steps_the_controls_pages_sliders() {
    let archive = archive();
    let (_held, dir) = hold_settings_files("sliders");
    let mut failures = Vec::new();
    let mut check = |ok: bool, line: String| {
        println!("sliders: {}{line}", if ok { "" } else { "FAIL " });
        if !ok {
            failures.push(line);
        }
    };
    for display in [Display::Desktop(1280, 720), Display::Desktop(1920, 1080)] {
        for (page, sliders) in [
            ("controls:controller", controller_sliders()),
            ("controls:keyboard", keyboard_sliders(&dir)),
            ("controls:devices", device_sliders()),
        ] {
            let name = format!("{} {page}", display.name());
            let mut rig = Rig::new(&archive, display, "sliders");
            open_options_page(&mut rig, page, false);
            if page == "controls:devices" {
                devices_with_a_stick();
                // The reverse zone's slider shows only with the zone on.
                crate::controls_page::with(|p| {
                    let row = p.flight.row.unwrap();
                    p.controls.bindings[row]
                        .shape
                        .reverse_below
                        .get_or_insert(0.15);
                });
            }
            rig.settled();
            let Some(view) = rig.page_view() else {
                check(false, format!("{name}: no scroll area"));
                close_options_page();
                continue;
            };
            let mut stops = rig.census(view);
            if let Some(heading) = census_stop(&stops, "Axis and zoom sensitivity") {
                rig.put_focus(heading);
                rig.pad(&[MenuNav::Accept]);
                rig.settled();
                stops = rig.census(view);
            }
            for slider in &sliders {
                debug_assert_eq!(slider.page, page);
                let Some(id) = stops
                    .iter()
                    .find(|s| s.words.contains(&format!("[{}]", slider.label)))
                    .map(|s| s.id)
                else {
                    check(
                        false,
                        format!("{name}: no stop on {}'s value", slider.label),
                    );
                    continue;
                };
                rig.ring_in_view(id, view);
                check_slider(&mut rig, &name, id, slider, &mut check);
            }
            if page == "controls:controller"
                && let Some(id) = stops
                    .iter()
                    .find(|s| s.words.contains("[Rumble (nought is off)]"))
                    .map(|s| s.id)
            {
                let rumble = || crate::controls_page::with(|p| p.controls.settings.rumble);
                let saves = || crate::controls_page::SAVES.with(std::cell::Cell::get);
                // A opens the keys on the figure; B there deletes.
                rig.put_focus(id);
                rig.settled();
                let before = rumble();
                rig.pad(&[MenuNav::Accept]);
                rig.settled();
                let context = rig.host.context().clone();
                let keys = crate::osk::desk_open(&context);
                rig.pad(&[MenuNav::Back]);
                let seen = rig.settled();
                let after_b = rumble();
                let keys_after_b = crate::osk::desk_open(&context);
                crate::osk::set_desk(&context, None);
                crate::controls_page::with(|p| p.controls.settings.rumble = before);
                rig.look();
                check(
                    keys,
                    format!(
                        "{name}: A on the rumble's value: the keys open {keys}; B then: the keys \
                         open {keys_after_b}, the rumble {before} to {after_b}, the figure {:?}",
                        seen.focus
                    ),
                );
                // The figure the ring comes back to is the value's: stepped,
                // left, changed meanwhile (as RESET TO DEFAULTS or a drag
                // changes it), and come back to.
                rig.put_focus(id);
                rig.settled();
                rig.pad(&[MenuNav::Right]);
                rig.pad(&[MenuNav::Up]);
                rig.settled();
                let left_for = rig.focus();
                crate::controls_page::with(|p| p.controls.settings.rumble = 0.5);
                rig.look();
                rig.pad(&[MenuNav::Down]);
                let shown = rig.value_words(id);
                let figure = shown.parse::<f32>().ok();
                check(
                    rig.focus() == Some(id)
                        && left_for != Some(id)
                        && figure.is_some_and(|f| (f - 0.5).abs() < 0.006),
                    format!(
                        "{name}: the rumble's value come back to after it changed to 0.5: the \
                         figure {shown:?}"
                    ),
                );
                crate::controls_page::with(|p| p.controls.settings.rumble = before);
                rig.look();
                // B with the keys away is the page's back.
                rig.put_focus(id);
                rig.settled();
                let _ = route_pad_steps(
                    &mut rig.host,
                    &mut rig.keys,
                    &mut rig.shell,
                    rig.archive,
                    true,
                    vec![MenuNav::Back],
                );
                let closed = !crate::controls_page::with(|p| p.open);
                check(
                    closed,
                    format!("{name}: B on the rumble's value closes the page: {closed}"),
                );
                open_options_page(&mut rig, page, false);
                rig.settled();
                rig.ring_in_view(id, view);
                // A click on the rail: saved once, as the pad's step is.
                if let Some(rail) = rig.rect_of(id).and_then(|value| rig.rail_left_of(value)) {
                    let was = (saves(), rumble());
                    rig.click_at(rail.left_center() + egui::vec2(rail.width() * 0.25, 0.0));
                    rig.settled();
                    let now = (saves(), rumble());
                    check(
                        now.0 == was.0 + 1 && now.1 != was.1,
                        format!(
                            "{name}: a click on the rumble's rail: {} to {}, saved {} time(s)",
                            was.1,
                            now.1,
                            now.0 - was.0
                        ),
                    );
                } else {
                    check(false, format!("{name}: no rail beside the rumble's value"));
                }
            }
            close_options_page();
            crate::controls_page::with(|p| *p = crate::controls_page::Page::default());
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **The shell's KEYBOARD & MOUSE list keeps its place while a key is
/// chosen**: on the page itself, from the main menu and from the Bridge, at
/// 1280x720 and 1920x1080, scrolled down to *Inspect* by the wheel and its
/// key pressed: the row stands where it stood while the page waits, while
/// it asks about a key another action has, and after each answer. Stills
/// with `MERCS_TRAPS_STILLS`.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn controller_traps_the_keyboard_list_keeps_its_place_while_a_key_is_chosen() {
    const ACTION: &str = "Inspect";
    let archive = archive();
    let (_held, dir) = hold_settings_files("keys");
    let mut failures = Vec::new();
    let row = |seen: &Look, words: &str| {
        seen.texts
            .iter()
            .find(|t| t.text == words && t.clip.contains(t.rect.center()))
            .map(|t| t.rect)
    };
    // The mouse's right button, which Fire group 2 has by default.
    let taken = |rig: &mut Rig| {
        crate::controls_page::with(|p| {
            assert!(
                p.keyboard_mouse
                    .event(&winit::event::WindowEvent::MouseInput {
                        device_id: winit::event::DeviceId::dummy(),
                        state: winit::event::ElementState::Pressed,
                        button: winit::event::MouseButton::Right,
                    })
            );
        });
        rig.rest(300)
    };
    for display in [Display::Desktop(1280, 720), Display::Desktop(1920, 1080)] {
        for title in [true, false] {
            for answer in ["Cancel", "Replace", "Keep both"] {
                // The keys an answer saved are not the next case's.
                let _ = std::fs::remove_file(dir.join("controls.keyboard.json"));
                let mut rig = Rig::new(&archive, display, "keys");
                let place = if title { "title" } else { "bridge" };
                let name = format!("{} {place} {answer}", display.name());
                open_options_page(&mut rig, "controls:keyboard", title);
                let mut seen = rig.rest(100);
                if answer == "Cancel" {
                    seen = rig.rest(900);
                    rig.still(&seen, &format!("{name} 0 top").replace(' ', "-"));
                }
                let middle = seen.screen.center();
                for _ in 0..60 {
                    let by = row(&seen, ACTION).map_or(-250.0, |r| middle.y - r.center().y);
                    if by.abs() < 40.0 {
                        break;
                    }
                    rig.host.push_events(vec![
                        egui::Event::PointerMoved(middle),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, by),
                            modifiers: egui::Modifiers::NONE,
                        },
                    ]);
                    seen = rig.rest(250);
                }
                // The wheel's scroll eases by the clock: wait until it is done,
                // however slow the machine.
                let mut was = None;
                while was != row(&seen, ACTION).map(|r| r.min.y) {
                    was = row(&seen, ACTION).map(|r| r.min.y);
                    seen = rig.rest(300);
                }
                let before = row(&seen, ACTION).unwrap_or_else(|| panic!("{name}: no row"));
                let key = seen
                    .texts
                    .iter()
                    .filter(|t| {
                        t.text == "I" && (t.rect.center().y - before.center().y).abs() < 14.0
                    })
                    .map(|t| t.rect.center())
                    .min_by(|a, b| a.x.total_cmp(&b.x))
                    .unwrap_or_else(|| panic!("{name}: no key"));
                rig.still(&seen, &format!("{name} 1 before").replace(' ', "-"));
                let mut places = vec![("before", Some(before.center().y))];
                rig.click_at(key);
                let seen = rig.rest(300);
                rig.still(&seen, &format!("{name} 2 waiting").replace(' ', "-"));
                places.push(("waiting", row(&seen, ACTION).map(|r| r.center().y)));
                let seen = taken(&mut rig);
                rig.still(&seen, &format!("{name} 3 asked").replace(' ', "-"));
                places.push(("asked", row(&seen, ACTION).map(|r| r.center().y)));
                let at = row(&seen, answer).unwrap_or_else(|| panic!("{name}: no answer"));
                rig.click_at(at.center());
                let seen = rig.rest(300);
                rig.still(&seen, &format!("{name} 4 after").replace(' ', "-"));
                places.push(("after", row(&seen, ACTION).map(|r| r.center().y)));
                println!("controller-traps: {name}: {places:?}");
                if places
                    .iter()
                    .any(|(_, y)| y.is_none_or(|y| (y - before.center().y).abs() > 1.0))
                {
                    failures.push(format!("{name}: {places:?}"));
                }
                close_options_page();
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
