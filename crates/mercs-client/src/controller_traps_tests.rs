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
            let (shell, archive, keys) = (&mut self.shell, self.archive, &mut self.keys);
            let (paint, _) = self.host.run(self.size, |context| {
                screens::draw(context, shell, archive, &mut notice, &mut effect);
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
                }
            }
            out.paint = Some(paint);
            out.notice.clone_from(&notice);
            SHOWN.with_borrow_mut(|shown| *shown = notice);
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
