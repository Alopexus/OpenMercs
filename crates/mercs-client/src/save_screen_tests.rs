// **The saves screens with many saves**: the list scrolls in its own area
// and SAVE HERE, LOAD, DELETE and BACK stay on screen, at every count of
// saves, on the desktop and on the touch frame, wherever the saves are
// listed (LOAD CAREER from the title, SAVE AND LOAD from the title with a
// career open, and the career's own page from the Bridge). Drawn through
// `screens::draw` with the Titanium archive; the saves are written into
// `MERCS_SAVES` when it is set (a scratch folder), else the system's
// temporary folder, and removed after.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release save_screen_tests -- --ignored --test-threads=1
// ```

use super::*;
use crate::pad_bindings::MenuNav;
use mercs_shell::shell::View;

fn archive() -> Archive {
    Archive::open(std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap()).unwrap()
}

/// A fresh folder for `count` saves made under `tag`.
fn saves_root(tag: &str, count: usize) -> std::path::PathBuf {
    let base = std::env::var_os("MERCS_SAVES").map_or_else(std::env::temp_dir, Into::into);
    let root = base.join(format!(
        "mercs-save-screens-{tag}-{count}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    root
}

/// `count` saves of one company in `root`: the company's own slot and
/// `count - 1` more, each named for its number.
fn fill(archive: &Archive, root: &std::path::Path, count: usize) {
    let mut shell = Shell::new(SaveStore::new(root.to_owned()));
    shell.new_career();
    shell.form.mode = mercs_campaign::career::Mode::MercenaryCommander;
    shell.form.preset = mercs_campaign::ruleset::Preset::Enhanced;
    shell.form.unit_name = "Long List".into();
    shell.form.player_name = "Pilot".into();
    assert!(matches!(shell.found_company(archive), Effect::Saved(_)));
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    for number in 2..=count {
        shell.set_slot_name(&format!("Save {number:02}"));
        assert!(
            matches!(shell.save_here(), Effect::Saved(_)),
            "{:?}",
            shell.notice
        );
    }
}

/// Where the saves are listed.
#[derive(Clone, Copy, Debug)]
enum Host {
    /// LOAD CAREER, from the title with no career open.
    Title,
    /// SAVE AND LOAD, from the title with a career open.
    TitleWithCareer,
    /// The career's own page, from the Bridge's SAVE.
    Bridge,
}

const HOSTS: [Host; 3] = [Host::Title, Host::TitleWithCareer, Host::Bridge];

/// A shell over the saves in `root`, on the saves screen as `host` opens it.
fn open(root: &std::path::Path, host: Host) -> Shell {
    let mut shell = Shell::new(SaveStore::new(root.to_owned()));
    if !matches!(host, Host::Title) {
        shell.open_saves();
        assert!(matches!(shell.load_selected(), Effect::Loaded(_)));
        assert_eq!(shell.screen, mercs_shell::Screen::Bridge);
        if matches!(host, Host::TitleWithCareer) {
            shell.main_menu();
        }
    }
    shell.open_saves();
    assert_eq!(shell.in_main_menu(), !matches!(host, Host::Bridge));
    shell
}

/// The sizes the screens are drawn at.
#[derive(Clone, Copy, Debug)]
enum Display {
    Desktop(u32, u32),
    /// The touch frame of the owner's phone.
    Touch,
}

const DISPLAYS: [Display; 3] = [
    Display::Desktop(1280, 720),
    Display::Desktop(1920, 1080),
    Display::Touch,
];

impl Display {
    fn host(self) -> (crate::ui::UiHost, (u32, u32)) {
        match self {
            Self::Desktop(width, height) => {
                let mut host = crate::ui::UiHost::new();
                host.set_reference_height(theme::frame::HEIGHT);
                (host, (width, height))
            }
            Self::Touch => {
                let (size, density) = crate::ui::touch::kit::DISPLAYS[0];
                (crate::ui::touch::kit::test_host(720.0, density), size)
            }
        }
    }

    fn name(self) -> String {
        match self {
            Self::Desktop(width, height) => format!("{width}x{height}"),
            Self::Touch => "touch".to_owned(),
        }
    }
}

/// A text drawn, its rect and the clip it was drawn in.
struct Shown {
    text: String,
    rect: egui::Rect,
    clip: egui::Rect,
}

/// One settled look at the screen (two passes of `screens::draw`): what it
/// showed and where, the label of a control that took the focus, an effect a
/// press produced, and the last pass's paint.
struct Look {
    texts: Vec<Shown>,
    screen: egui::Rect,
    focus: Option<String>,
    effect: Option<Effect>,
    paint: Option<crate::ui::UiPaint>,
}

impl Look {
    /// Whether `text` is drawn whole on screen, nothing of it clipped.
    fn whole(&self, text: &str) -> bool {
        self.texts.iter().any(|shown| {
            shown.text == text
                && shown.clip.contains_rect(shown.rect)
                && self.screen.contains_rect(shown.rect)
        })
    }

    /// Where `text` is drawn, for a failure's message.
    fn places(&self, text: &str) -> Vec<(egui::Rect, egui::Rect)> {
        self.texts
            .iter()
            .filter(|shown| shown.text == text)
            .map(|shown| (shown.rect, shown.clip))
            .collect()
    }
}

fn texts(context: &egui::Context) -> Vec<Shown> {
    fn walk(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Shown>) {
        match shape {
            egui::Shape::Text(text) => out.push(Shown {
                text: text.galley.text().to_owned(),
                rect: egui::Rect::from_min_size(text.pos, text.galley.size()),
                clip,
            }),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
    if !layers.contains(&egui::LayerId::background()) {
        layers.push(egui::LayerId::background());
    }
    context.graphics(|graphics| {
        for layer in layers {
            if let Some(list) = graphics.get(layer) {
                for clipped in list.all_entries() {
                    walk(&clipped.shape, clipped.clip_rect, &mut out);
                }
            }
        }
    });
    out
}

fn look(
    host: &mut crate::ui::UiHost,
    size: (u32, u32),
    shell: &mut Shell,
    archive: &Archive,
) -> Look {
    let mut out = Look {
        texts: Vec::new(),
        screen: egui::Rect::NOTHING,
        focus: None,
        effect: None,
        paint: None,
    };
    for _ in 0..2 {
        let mut effect = None;
        let mut notice = None;
        let (paint, _) = host.run(size, |context| {
            // The title's animations at their ends, as the self-test holds
            // them.
            context.data_mut(|d| d.insert_temp(egui::Id::new(screens::TITLE_STILL), true));
            screens::draw(context, shell, archive, &mut notice, &mut effect);
            out.texts = texts(context);
            out.screen = context.screen_rect();
            // The focused control, named by the first text drawn in it (a
            // pad's step moves the focus between passes, which egui does
            // not report as gained).
            let held = context
                .memory(egui::Memory::focused)
                .and_then(|id| context.read_response(id))
                .map(|r| r.rect);
            out.focus = held.map(|rect| {
                out.texts
                    .iter()
                    .filter(|t| rect.contains(t.rect.center()))
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" | ")
            });
        });
        out.paint = Some(paint);
        if effect.is_some() {
            out.effect = effect;
        }
    }
    out
}

/// Whether the focused control `focus` (the texts drawn in it) shows
/// `label`.
fn on(focus: &Option<String>, label: &str) -> bool {
    focus
        .as_deref()
        .is_some_and(|f| f.split(" | ").any(|part| part == label))
}

/// A pad's step and the settled look after it; `focus` follows the control
/// the step gave the focus to.
fn step(
    host: &mut crate::ui::UiHost,
    size: (u32, u32),
    shell: &mut Shell,
    archive: &Archive,
    focus: &mut Option<String>,
    nav: MenuNav,
) -> Look {
    host.push_pad_step(nav);
    let seen = look(host, size, shell, archive);
    if seen.focus.is_some() {
        focus.clone_from(&seen.focus);
    }
    let held = host.context().memory(egui::Memory::focused);
    let rect = held.and_then(|id| host.context().read_response(id).map(|r| r.rect));
    TRAIL.with_borrow_mut(|t| t.push(format!("{nav:?} -> {focus:?} {rect:?}")));
    seen
}

thread_local! {
    /// The steps taken and where each left the focus, for a failure's
    /// message.
    static TRAIL: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The trail of steps since the last call, emptied.
fn trail() -> String {
    TRAIL.with_borrow_mut(|t| std::mem::take(t).join("; "))
}

/// **With 60 saves, every button is on screen, and a pad alone picks the
/// last save and loads it**: on each screen that lists the saves, at
/// 1280 x 720, 1920 x 1080 and on the touch frame.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn sixty_saves_keep_the_buttons_on_screen_and_the_last_loads_by_pad() {
    let archive = archive();
    let count = 60;
    let root = saves_root("pad", count);
    fill(&archive, &root, count);
    let mut failures = Vec::new();
    for host_kind in HOSTS {
        for display in DISPLAYS {
            let name = format!("{host_kind:?} at {}", display.name());
            let mut shell = open(&root, host_kind);
            let View::SaveLoad(view) = shell.view(&archive) else {
                panic!("{name}: not the saves screen: {:?}", shell.screen);
            };
            assert_eq!(view.slots.len(), count, "{name}");
            let rows: Vec<String> = view
                .slots
                .iter()
                .map(|s| format!("{} · {}", s.slot, s.unit_name).to_uppercase())
                .collect();
            let last = view.slots.last().unwrap().slot.clone();
            let (mut host, size) = display.host();
            let first = look(&mut host, size, &mut shell, &archive);
            let mut buttons = vec!["LOAD", "DELETE", "BACK"];
            if view.can_save {
                buttons.push("SAVE HERE");
            }
            for button in buttons {
                if !first.whole(button) {
                    failures.push(format!(
                        "{name}: {button} is not wholly on screen {:?}: {:?}",
                        first.screen,
                        first.places(button)
                    ));
                }
            }
            // The pad's first step (the title's column or the career's
            // tabs), right into the title's pane, down into the career's
            // page, then up to a save's row if that landed under the list.
            let mut focus = None;
            trail();
            let into = [MenuNav::Down, MenuNav::Right, MenuNav::Down];
            for nav in into.into_iter().chain([MenuNav::Up; 12]) {
                if rows.iter().any(|r| on(&focus, r)) {
                    break;
                }
                step(&mut host, size, &mut shell, &archive, &mut focus, nav);
            }
            if !rows.iter().any(|r| on(&focus, r)) {
                failures.push(format!(
                    "{name}: the pad never reached a save's row: {focus:?} ({})",
                    trail()
                ));
                continue;
            }
            // Down the list to its last row.
            let mut steps = 0;
            while !on(&focus, rows.last().unwrap()) && steps < count + 20 {
                step(
                    &mut host,
                    size,
                    &mut shell,
                    &archive,
                    &mut focus,
                    MenuNav::Down,
                );
                steps += 1;
            }
            if !on(&focus, rows.last().unwrap()) {
                failures.push(format!(
                    "{name}: the pad never reached the last save; at {focus:?} after {steps} steps down ({})",
                    trail()
                ));
                continue;
            }
            // A picks it, and it is the selected row.
            step(
                &mut host,
                size,
                &mut shell,
                &archive,
                &mut focus,
                MenuNav::Accept,
            );
            let View::SaveLoad(view) = shell.view(&archive) else {
                panic!("{name}: A on a row left the screen");
            };
            assert_eq!(
                view.selected,
                Some(count - 1),
                "{name}: A picks the last save"
            );
            // On to LOAD, by right and then down (up from under the
            // footer), pressing nothing else.
            let mut moves = 0;
            while !on(&focus, "LOAD") && moves < 12 {
                for nav in [MenuNav::Right, MenuNav::Down, MenuNav::Up] {
                    let before = focus.clone();
                    step(&mut host, size, &mut shell, &archive, &mut focus, nav);
                    if focus != before {
                        break;
                    }
                }
                moves += 1;
            }
            if !on(&focus, "LOAD") {
                failures.push(format!(
                    "{name}: the pad never reached LOAD from the last save: {focus:?} ({})",
                    trail()
                ));
                continue;
            }
            let pressed = step(
                &mut host,
                size,
                &mut shell,
                &archive,
                &mut focus,
                MenuNav::Accept,
            );
            match pressed.effect {
                Some(Effect::Loaded(slot)) if slot == last => {}
                other => failures.push(format!(
                    "{name}: LOAD by the pad gave {other:?}, not {last}"
                )),
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// **The wheel, the bar and the keyboard each reach the list's end**, with
/// 60 saves, on each screen that lists them, on the desktop and on touch:
/// the last save's row is out of view as the page opens, and in view after
/// the wheel turns over the list, after a press at the foot of the bar, and
/// after the keyboard's arrows walk the focus down the rows.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn the_wheel_the_bar_and_the_keys_reach_the_last_save() {
    let archive = archive();
    let count = 60;
    let root = saves_root("scroll", count);
    fill(&archive, &root, count);
    let mut failures = Vec::new();
    for host_kind in HOSTS {
        for display in [Display::Desktop(1280, 720), Display::Touch] {
            let name = format!("{host_kind:?} at {}", display.name());
            let View::SaveLoad(view) = open(&root, host_kind).view(&archive) else {
                panic!("{name}: not the saves screen");
            };
            let first = view.slots[0].slot.clone();
            let last = format!(
                "{} · {}",
                view.slots[count - 1].slot,
                view.slots[count - 1].unit_name
            );
            let shown_last = last.to_uppercase();
            let first_row = format!("{} · {}", first, view.slots[0].unit_name).to_uppercase();
            for how in ["wheel", "bar", "keys"] {
                let mut shell = open(&root, host_kind);
                let (mut host, size) = display.host();
                let opened = look(&mut host, size, &mut shell, &archive);
                if opened.whole(&shown_last) {
                    failures.push(format!("{name}: the last save shows as the page opens"));
                    continue;
                }
                let over = opened
                    .texts
                    .iter()
                    .find(|t| t.text == first_row)
                    .map(|t| t.rect.center())
                    .expect("the first row is drawn");
                match how {
                    "wheel" => {
                        for _ in 0..40 {
                            host.push_events(vec![
                                egui::Event::PointerMoved(over),
                                egui::Event::MouseWheel {
                                    unit: egui::MouseWheelUnit::Point,
                                    delta: egui::vec2(0.0, -400.0),
                                    modifiers: egui::Modifiers::default(),
                                },
                            ]);
                            look(&mut host, size, &mut shell, &archive);
                        }
                        // The wheel's turn is eased over the passes after it.
                        for _ in 0..40 {
                            look(&mut host, size, &mut shell, &archive);
                        }
                    }
                    "bar" => {
                        look(&mut host, size, &mut shell, &archive);
                        let Some(bar) = host
                            .context()
                            .read_response(egui::Id::new("saves-list").with("bar"))
                        else {
                            failures.push(format!("{name}: no scroll bar"));
                            continue;
                        };
                        let foot = egui::pos2(bar.rect.center().x, bar.rect.bottom() - 2.0);
                        let button = |pressed| egui::Event::PointerButton {
                            pos: foot,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::default(),
                        };
                        for events in [
                            vec![egui::Event::PointerMoved(foot)],
                            vec![button(true)],
                            vec![button(false)],
                            vec![egui::Event::PointerGone],
                        ] {
                            host.push_events(events);
                            look(&mut host, size, &mut shell, &archive);
                        }
                    }
                    _ => {
                        // Tab to the first row, then the arrows down.
                        let mut focus = None;
                        for _ in 0..20 {
                            host.push_key(egui::Key::Tab);
                            let seen = look(&mut host, size, &mut shell, &archive);
                            focus = seen.focus.or(focus);
                            if on(&focus, &first_row) {
                                break;
                            }
                        }
                        for _ in 0..count + 10 {
                            if on(&focus, &shown_last) {
                                break;
                            }
                            host.push_key(egui::Key::ArrowDown);
                            let seen = look(&mut host, size, &mut shell, &archive);
                            focus = seen.focus.or(focus);
                        }
                        if !on(&focus, &shown_last) {
                            failures.push(format!(
                                "{name}: the keys never reached the last save: {focus:?}"
                            ));
                            continue;
                        }
                    }
                }
                let after = look(&mut host, size, &mut shell, &archive);
                if !after.whole(&shown_last) {
                    failures.push(format!(
                        "{name}: by the {how}, the last save is not in view: {:?}",
                        after.places(&shown_last)
                    ));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// **The pictures**: each screen that lists the saves with 5, 20 and 60
/// saves, at each size, into `MERCS_RENDER_OUT/save-screens/<label>/`
/// (`MERCS_SAVE_STILLS_LABEL`, else `now`).
#[test]
#[ignore = "needs original MW2.PRJ and MERCS_RENDER_OUT"]
fn save_screen_stills() {
    let archive = archive();
    let label = std::env::var("MERCS_SAVE_STILLS_LABEL").unwrap_or_else(|_| "now".to_owned());
    let out =
        std::path::PathBuf::from(std::env::var_os("MERCS_RENDER_OUT").expect("MERCS_RENDER_OUT"))
            .join("save-screens")
            .join(label);
    std::fs::create_dir_all(&out).unwrap();
    for count in [5, 20, 60] {
        let root = saves_root("stills", count);
        fill(&archive, &root, count);
        for host_kind in HOSTS {
            for display in DISPLAYS {
                let mut shell = open(&root, host_kind);
                let (mut host, size) = display.host();
                let seen = look(&mut host, size, &mut shell, &archive);
                let mut frame = Framebuffer::new(size.0, size.1);
                for texel in &mut frame.colour {
                    *texel = palette::FIELD_BLACK.array();
                }
                seen.paint.unwrap().paint(&mut frame);
                let path = out.join(format!(
                    "{}-{}-{count}.png",
                    format!("{host_kind:?}").to_lowercase(),
                    display.name()
                ));
                std::fs::write(
                    &path,
                    mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
                )
                .unwrap();
                println!("save-screens: wrote {}", path.display());
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
