// **The store through every action, as drawn**: a row picked from the
// middle or the end of the market's list, the last one of an item, a row
// under a filter, an owned row sold and a damaged one repaired, each by
// the pointer, the keyboard and a pad, on the desktop and on the touch
// frame; and the two that once lost it, a row whose copies stand apart in
// the market and a repaired copy that joins a row far up a long list. After each press the same item is selected (or, with the last
// one gone, the row that took its place) and it is still in view where
// it was: the list has not scrolled away from it. Drawn through
// `screens::draw` with the Titanium archive's market
// (`prepare_store_review`).
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release store_screen_tests -- --ignored --test-threads=1 --nocapture
// ```

use super::*;
use crate::pad_bindings::MenuNav;
use mercs_shell::shell::{StockAction, StockFilter, StockLine, StoreView};

fn archive() -> Archive {
    Archive::open(std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap()).unwrap()
}

/// The store over `prepare_store_review`'s market and inventory, its saves
/// under a folder of its own named for `tag`.
fn store_shell(archive: &Archive, tag: &str) -> (Shell, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("mercs-store-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root.clone()));
    prepare_store_review(&mut shell, archive);
    shell.select_tab(mercs_shell::Tab::Store);
    SHOWN.with_borrow_mut(|shown| *shown = None);
    (shell, root)
}

#[derive(Clone, Copy, Debug, PartialEq)]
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

/// A text drawn, its rect and the clip it was drawn in. (The store's own
/// pointer tests find their buttons by it too.)
pub(super) struct Shown {
    pub(super) text: String,
    pub(super) rect: egui::Rect,
    clip: egui::Rect,
    /// What of it is in the red of a damaged row.
    red: String,
}

/// One settled look at the store (two passes): the texts drawn, the
/// screen, the texts inside the focused control, and the last pass's paint.
struct Look {
    texts: Vec<Shown>,
    screen: egui::Rect,
    focus: Option<String>,
    paint: Option<crate::ui::UiPaint>,
    /// The notice the screen shows.
    notice: Option<String>,
}

impl Look {
    /// Where `text` is drawn whole (nothing of it clipped) on the side of
    /// the screen its list is on: the desktop's market at the left, its
    /// owned list at the right; the touch page shows one list.
    fn row(&self, text: &str, owned: bool, touch: bool) -> Option<egui::Rect> {
        self.texts
            .iter()
            .filter(|shown| shown.text == text)
            .filter(|shown| touch || (shown.rect.center().x > self.screen.center().x) == owned)
            .find(|shown| {
                shown.clip.contains_rect(shown.rect) && self.screen.contains_rect(shown.rect)
            })
            .map(|shown| shown.rect)
    }

    /// Where `text` is drawn within `rect`.
    fn lowest_near(&self, text: &str, rect: egui::Rect) -> Option<egui::Rect> {
        self.texts
            .iter()
            .find(|shown| shown.text == text && rect.contains(shown.rect.center()))
            .map(|shown| shown.rect)
    }

    /// The lowest place `text` is drawn: a commit button under its title.
    fn lowest(&self, text: &str) -> Option<egui::Rect> {
        self.texts
            .iter()
            .filter(|shown| shown.text == text && self.screen.contains_rect(shown.rect))
            .map(|shown| shown.rect)
            .max_by(|a, b| a.top().total_cmp(&b.top()))
    }
}

/// The words of `text` painted in [`palette::MONEY_NEG`].
fn in_red(text: &egui::epaint::TextShape) -> String {
    let c = palette::MONEY_NEG;
    let red = egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a);
    let job = &text.galley.job;
    job.sections
        .iter()
        .filter(|section| {
            let own = match section.format.color {
                egui::Color32::PLACEHOLDER => text.fallback_color,
                own => own,
            };
            text.override_text_color.unwrap_or(own) == red
        })
        .map(|section| &job.text[section.byte_range.clone()])
        .collect()
}

pub(super) fn texts(context: &egui::Context) -> Vec<Shown> {
    fn walk(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Shown>) {
        match shape {
            egui::Shape::Text(text) => out.push(Shown {
                text: text.galley.text().to_owned(),
                rect: egui::Rect::from_min_size(text.pos, text.galley.size()),
                clip,
                red: in_red(text),
            }),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
    // The touch notice's layer is painted on and never an area, so the
    // memory does not list it.
    let notice = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("touch-notice"));
    for layer in [egui::LayerId::background(), notice] {
        if !layers.contains(&layer) {
            layers.push(layer);
        }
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
        paint: None,
        notice: None,
    };
    for _ in 0..2 {
        let mut effect = None;
        // The notice stays shown from pass to pass, as the shell's own
        // window keeps it.
        let mut notice = SHOWN.with_borrow(Clone::clone);
        let (paint, _) = host.run(size, |context| {
            screens::draw(context, shell, archive, &mut notice, &mut effect);
            out.texts = texts(context);
            out.screen = context.screen_rect();
            // The part of the focused control its clip leaves showing: a
            // row scrolled out of its list keeps a rect over what lies
            // under the list, and names none of it.
            let held = context
                .memory(egui::Memory::focused)
                .and_then(|id| context.read_response(id))
                .map(|r| r.interact_rect);
            out.focus = held.map(|rect| {
                out.texts
                    .iter()
                    .filter(|t| rect.contains(t.rect.center()) && t.clip.contains(t.rect.center()))
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" | ")
            });
        });
        out.paint = Some(paint);
        out.notice.clone_from(&notice);
        SHOWN.with_borrow_mut(|shown| *shown = notice);
    }
    out
}

/// **Looks until the list has come to rest.** A wheel's scroll and a scroll
/// to the selected row ease by the host's clock, not by passes: a count of
/// passes that outlasts the easing on one machine ends before it on a
/// faster one, and the row is then read while it still moves.
fn settle(
    host: &mut crate::ui::UiHost,
    size: (u32, u32),
    shell: &mut Shell,
    archive: &Archive,
) -> Look {
    let until = std::time::Instant::now() + std::time::Duration::from_millis(450);
    let mut seen = look(host, size, shell, archive);
    while std::time::Instant::now() < until {
        seen = look(host, size, shell, archive);
    }
    seen
}

thread_local! {
    /// The notice on screen, kept between looks.
    static SHOWN: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Whether the focused control shows `label`.
fn on(focus: &Option<String>, label: &str) -> bool {
    focus
        .as_deref()
        .is_some_and(|f| f.split(" | ").any(|part| part == label))
}

/// A press and release of the pointer at `at`, and the pointer gone.
fn click(
    host: &mut crate::ui::UiHost,
    size: (u32, u32),
    shell: &mut Shell,
    archive: &Archive,
    at: egui::Pos2,
) -> Look {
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
        host.push_events(events);
        look(host, size, shell, archive);
    }
    look(host, size, shell, archive)
}

/// How the player works the store.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    /// The mouse, or a finger: the wheel over the list, a press on the row
    /// and on the commit.
    Pointer,
    /// The keyboard: Tab to the row and Enter, Tab to the commit and Enter.
    Keys,
    /// A pad: steps to the row and A, steps to the commit and A.
    Pad,
}

/// What is bought, sold or repaired.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    /// A row in the middle of the market's list, bought twice.
    Middle,
    /// The market's last row, bought twice.
    End,
    /// The only one of an item, from the middle of the list.
    LastOne,
    /// A row under the ENERGY filter, bought twice.
    Filtered,
    /// An owned row from the middle of the list, sold.
    Sell,
    /// A damaged owned row, repaired.
    Repair,
    /// A market row with one of its two copies at the market's end (bought
    /// and sold back), bought once.
    Split,
    /// A damaged copy at the end of a long owned list, repaired: it joins
    /// its intact row at the top.
    RepairFar,
}

impl Case {
    const ALL: [Self; 8] = [
        Self::Middle,
        Self::End,
        Self::LastOne,
        Self::Filtered,
        Self::Sell,
        Self::Repair,
        Self::Split,
        Self::RepairFar,
    ];

    fn action(self) -> StockAction {
        match self {
            Self::Sell => StockAction::Sell,
            Self::Repair | Self::RepairFar => StockAction::Repair,
            _ => StockAction::Buy,
        }
    }

    fn owned(self) -> bool {
        matches!(self, Self::Sell | Self::Repair | Self::RepairFar)
    }

    fn presses(self) -> usize {
        match self {
            Self::Middle | Self::End | Self::Filtered => 2,
            _ => 1,
        }
    }

    /// The row this case acts on, by its place in the list it shows.
    fn target(self, view: &StoreView) -> Option<usize> {
        let lines = if self.owned() {
            &view.owned
        } else {
            &view.offered
        };
        let unique = |line: &StockLine| lines.iter().filter(|l| l.label == line.label).count() == 1;
        let middle = lines.len() / 2;
        let nearest = |want: &dyn Fn(usize, &StockLine) -> bool| {
            lines
                .iter()
                .enumerate()
                .filter(|(at, line)| *at > 0 && want(*at, line))
                .min_by_key(|(at, _)| at.abs_diff(middle))
                .map(|(at, _)| at)
        };
        match self {
            Self::Middle | Self::Filtered => nearest(&|_, l| unique(l) && l.quantity >= 3),
            Self::End => lines
                .iter()
                .enumerate()
                .rev()
                .find(|(_, l)| unique(l) && l.quantity >= 3)
                .map(|(at, _)| at),
            Self::LastOne => nearest(&|at, l| unique(l) && l.quantity == 1 && at + 1 < lines.len()),
            Self::Sell => {
                nearest(&|_, l| l.condition == "INTACT" && l.quantity >= 2).or_else(|| {
                    lines
                        .iter()
                        .position(|l| l.condition == "INTACT" && l.quantity >= 2)
                })
            }
            Self::Repair | Self::RepairFar => lines.iter().position(|l| l.condition == "DAMAGED"),
            Self::Split => nearest(&|at, l| unique(l) && l.quantity == 2 && at + 4 < lines.len()),
        }
    }
}

/// The store as a case needs it, before it is first drawn.
fn stage(case: Case, shell: &mut Shell) {
    match case {
        Case::Split => {
            let view = shell.store_view();
            let at = case.target(&view).expect("a row of two");
            let item = view.offered[at].key.item.clone();
            shell.transact_stock(StockAction::Buy, &view.offered[at].key.clone());
            let owned = shell.store_view().owned;
            let bought = owned.iter().find(|l| l.key.item == item).expect("bought");
            shell.transact_stock(StockAction::Sell, &bought.key.clone());
        }
        Case::RepairFar => {
            let inventory = &mut shell.career.as_mut().unwrap().inventory;
            let at = inventory.iter().position(|i| i.damaged).expect("damaged");
            let damaged = inventory.remove(at);
            inventory.extend((0..12).map(|catalog_index| mercs_campaign::career::Item {
                class: mercs_campaign::career::ItemClass::Ammunition,
                catalog_index,
                value: 10_000,
                installed: None,
                damaged: false,
            }));
            inventory.push(damaged);
        }
        _ => {}
    }
}

/// The words a row's title shows.
fn title(line: &StockLine) -> String {
    format!("{}  × {}", line.label, line.quantity)
}

/// The selected line of the list a case acts on.
fn selected_line(view: &StoreView, owned: bool) -> Option<StockLine> {
    let (lines, chosen) = if owned {
        (&view.owned, &view.owned_selection)
    } else {
        (&view.offered, &view.offered_selection)
    };
    let chosen = chosen.as_ref()?;
    lines.iter().find(|l| l.key == *chosen).cloned()
}

/// **One case by one input on one display**: the report's lines, and the
/// failures among them.
fn run_case(
    archive: &Archive,
    display: Display,
    input: Input,
    case: Case,
) -> (Vec<String>, Vec<String>) {
    let name = format!("{} {input:?} {case:?}", display.name());
    let touch = display == Display::Touch;
    let owned = case.owned();
    let (mut shell, root) = store_shell(archive, &format!("{}-{input:?}-{case:?}", display.name()));
    stage(case, &mut shell);
    let (mut host, size) = display.host();
    let mut report = Vec::new();
    let mut failures = Vec::new();
    let mut first = look(&mut host, size, &mut shell, archive);
    if case == Case::Filtered {
        shell.filter_stock(String::new(), StockFilter::Energy);
        first = look(&mut host, size, &mut shell, archive);
    }
    if touch && owned {
        let Some(at) = first.lowest("OWNED") else {
            failures.push(format!("{name}: no OWNED on the touch page"));
            return (report, failures);
        };
        first = click(&mut host, size, &mut shell, archive, at.center());
    }
    let view = shell.store_view();
    let lines = if owned { &view.owned } else { &view.offered };
    let Some(at) = case.target(&view) else {
        failures.push(format!(
            "{name}: no row for the case among {} rows",
            lines.len()
        ));
        return (report, failures);
    };
    let target = lines[at].clone();
    let words = title(&target);
    // The row picked as the player picks it.
    let mut seen = first;
    // The wheel over the list until the row is in view: the pointer's way,
    // and the stand-in for the pad's right stick.
    let wheel = |host: &mut crate::ui::UiHost, shell: &mut Shell, mut seen: Look| {
        let over = seen
            .texts
            .iter()
            .find(|t| lines.iter().any(|l| t.text == title(l)))
            .map(|t| t.rect.center())
            .expect("a row is drawn");
        for _ in 0..240 {
            if seen.row(&words, owned, touch).is_some() {
                break;
            }
            // Up when the rows in view lie after it, else down.
            let after = lines
                .iter()
                .position(|l| seen.row(&title(l), owned, touch).is_some())
                .is_some_and(|first| first > at);
            host.push_events(vec![
                egui::Event::PointerMoved(over),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, if after { 40.0 } else { -40.0 }),
                    modifiers: egui::Modifiers::default(),
                },
            ]);
            seen = look(host, size, shell, archive);
        }
        host.push_events(vec![egui::Event::PointerGone]);
        settle(host, size, shell, archive)
    };
    match input {
        Input::Pointer => {
            seen = wheel(&mut host, &mut shell, seen);
            let Some(row) = seen.row(&words, owned, touch) else {
                failures.push(format!("{name}: the wheel never brought {words} into view"));
                return (report, failures);
            };
            click(&mut host, size, &mut shell, archive, row.center());
            // A row picked part out of view is eased into it.
            seen = settle(&mut host, size, &mut shell, archive);
        }
        Input::Keys | Input::Pad => {
            // The pad's steps down from its first stop. (The keyboard's Tab
            // walks every row, hidden ones too, and the list follows the
            // focus over several passes: the keys start on the row.)
            let mut focus = None;
            let mut trail = Vec::new();
            let steps = if input == Input::Pad { 200 } else { 0 };
            for _ in 0..steps {
                if on(&focus, &words) {
                    break;
                }
                host.push_pad_step(MenuNav::Down);
                seen = look(&mut host, size, &mut shell, archive);
                focus = seen.focus.clone().or(focus);
                trail.push(focus.clone().unwrap_or_default());
            }
            trail.dedup();
            if !on(&focus, &words) {
                // The pad steps only to controls on screen: from the list's
                // last row in view, down goes to the commit. The row is
                // brought into view by the wheel (the right stick's stand-in)
                // and given the focus.
                report.push(format!(
                    "{name}: the {input:?} never reached {words} (row {at} of {}): its stops {:?}",
                    lines.len(),
                    trail.iter().rev().take(6).rev().collect::<Vec<_>>()
                ));
                seen = wheel(&mut host, &mut shell, seen);
                let Some(row) = seen.row(&words, owned, touch) else {
                    failures.push(format!("{name}: the wheel never brought {words} into view"));
                    return (report, failures);
                };
                let id = host.context().viewport(|viewport| {
                    viewport
                        .prev_pass
                        .widgets
                        .layers()
                        .flat_map(|(_, widgets)| widgets.iter())
                        .filter(|w| {
                            w.sense.is_focusable() && w.interact_rect.contains(row.center())
                        })
                        .last()
                        .map(|w| w.id)
                });
                let Some(id) = id else {
                    failures.push(format!("{name}: no control under {words}"));
                    return (report, failures);
                };
                host.context().memory_mut(|m| m.request_focus(id));
                seen = look(&mut host, size, &mut shell, archive);
                if !on(&seen.focus, &words) {
                    failures.push(format!(
                        "{name}: the focus is not on {words}: {:?}",
                        seen.focus
                    ));
                    return (report, failures);
                }
            }
            if input == Input::Keys {
                host.push_key(egui::Key::Enter);
            } else {
                host.push_pad_step(MenuNav::Accept);
            }
            seen = look(&mut host, size, &mut shell, archive);
        }
    }
    let picked = selected_line(&shell.store_view(), owned);
    if picked.as_ref().map(|l| &l.key.item) != Some(&target.key.item) {
        failures.push(format!(
            "{name}: picking {words} selected {:?}",
            picked.map(|l| title(&l))
        ));
        return (report, failures);
    }
    let commit = match case.action() {
        StockAction::Buy => "BUY ONE",
        StockAction::Sell => "SELL ONE",
        StockAction::Repair => "REPAIR ONE",
    };
    // On to the commit.
    match input {
        Input::Pointer => {}
        Input::Keys | Input::Pad => {
            let mut focus = seen.focus.clone();
            for _ in 0..120 {
                if on(&focus, commit) {
                    break;
                }
                if input == Input::Keys {
                    host.push_key(egui::Key::Tab);
                    seen = look(&mut host, size, &mut shell, archive);
                    focus = seen.focus.clone().or(focus);
                    continue;
                }
                // The desktop's REPAIR stands right of SELL.
                let beside =
                    commit == "REPAIR ONE" && (on(&focus, "SELL ONE") || on(&focus, "SELL FIVE"));
                let steps = if beside {
                    [MenuNav::Right, MenuNav::Down]
                } else {
                    [MenuNav::Down, MenuNav::Right]
                };
                for nav in steps {
                    let before = focus.clone();
                    host.push_pad_step(nav);
                    seen = look(&mut host, size, &mut shell, archive);
                    focus = seen.focus.clone().or(focus);
                    if focus != before {
                        break;
                    }
                }
            }
            if !on(&focus, commit) {
                failures.push(format!(
                    "{name}: the {input:?} never reached {commit}: {focus:?}"
                ));
                return (report, failures);
            }
            // The list's scroll after the focus eases by the clock.
            seen = settle(&mut host, size, &mut shell, archive);
        }
    }
    // Tab to the commit walks the rows after the pick, and the list follows
    // the focus past it: the press is then judged by the rows in view.
    let placed = seen.row(&words, owned, touch);
    if placed.is_none() && input != Input::Keys {
        failures.push(format!("{name}: {words} is not in view before the press"));
        return (report, failures);
    }
    report.push(format!(
        "{name}: picked {words} (row {at} of {}), {}, focus {:?}",
        lines.len(),
        placed.map_or(
            "out of view after the Tabs to the commit".to_owned(),
            |r| format!("in view at y {:.1}", r.top())
        ),
        seen.focus
    ));
    let mut y = placed.map(|r| r.top());
    for press in 1..=case.presses() {
        let balance = shell.career.as_ref().unwrap().balance;
        // The rows in view above the acted-on one before the press, and
        // where: the list has not scrolled if they stand where they stood.
        // (Rows of its item change their words with their count, and rows
        // under it close up when one goes: the last one, a damaged
        // duplicate sold first, a repaired copy joining its intact row.)
        let before = shell.store_view();
        let listed = if owned {
            &before.owned
        } else {
            &before.offered
        };
        let acted = selected_line(&before, owned).map(|l| title(&l));
        let rows_before: Vec<(String, f32)> = listed
            .iter()
            .enumerate()
            .filter(|(index, l)| {
                *index < at
                    && (l.key.item.class, l.key.item.catalog_index)
                        != (target.key.item.class, target.key.item.catalog_index)
            })
            .map(|(_, l)| title(l))
            .filter(|words| Some(words) != acted.as_ref())
            .filter_map(|words| seen.row(&words, owned, touch).map(|r| (words, r.top())))
            .collect();
        match input {
            Input::Pointer => {
                let Some(button) = seen.lowest(commit) else {
                    failures.push(format!("{name}: no {commit} drawn"));
                    break;
                };
                click(&mut host, size, &mut shell, archive, button.center());
            }
            Input::Keys => {
                host.push_key(egui::Key::Enter);
                look(&mut host, size, &mut shell, archive);
            }
            Input::Pad => {
                host.push_pad_step(MenuNav::Accept);
                look(&mut host, size, &mut shell, archive);
            }
        }
        // A scroll to the selection eases by the clock.
        seen = if case == Case::RepairFar {
            settle(&mut host, size, &mut shell, archive)
        } else {
            look(&mut host, size, &mut shell, archive)
        };
        let view = shell.store_view();
        let moved = shell.career.as_ref().unwrap().balance - balance;
        let now = selected_line(&view, owned);
        let shown = now.as_ref().and_then(|l| seen.row(&title(l), owned, touch));
        report.push(format!(
            "  press {press}: funds {moved:+}, selected {:?}, in view {}, y {}, focus {:?}",
            now.as_ref().map(title),
            shown.is_some(),
            shown.map_or("-".to_owned(), |r| format!(
                "{:.1} (moved {:+.1})",
                r.top(),
                y.map_or(0.0, |y| r.top() - y)
            )),
            seen.focus
        ));
        if moved == 0 {
            failures.push(format!(
                "{name}: press {press} did nothing: {:?}",
                shell.notice
            ));
        }
        let expected = match case {
            // The last one gone: the row that took its place.
            Case::LastOne => lines.get(at + 1).map(|l| l.key.item.clone()),
            Case::Repair | Case::RepairFar => Some(mercs_campaign::career::Item {
                damaged: false,
                ..target.key.item.clone()
            }),
            _ => Some(target.key.item.clone()),
        };
        if now.as_ref().map(|l| &l.key.item) != expected.as_ref() {
            failures.push(format!(
                "{name}: after press {press} {:?} is selected, not {:?}",
                now.as_ref().map(title),
                expected.map(|i| (i.class, i.catalog_index, i.damaged))
            ));
        }
        let still = rows_before
            .iter()
            .filter(|(words, y)| {
                seen.row(words, owned, touch)
                    .is_some_and(|r| (r.top() - y).abs() <= 0.5)
            })
            .count();
        report.push(format!(
            "    rows in view before the press that stand where they stood: {still} of {}",
            rows_before.len()
        ));
        if still != rows_before.len() && case != Case::RepairFar {
            failures.push(format!(
                "{name}: after press {press} the list moved: {still} of {} rows in place",
                rows_before.len()
            ));
        }
        match (shown, y) {
            (None, Some(_)) => failures.push(format!(
                "{name}: after press {press} the selection {:?} is out of view",
                now.as_ref().map(title)
            )),
            // A repaired copy joins its intact row, wherever that stands.
            (Some(rect), Some(at_y))
                if !matches!(case, Case::Repair | Case::RepairFar)
                    && (rect.top() - at_y).abs() > 0.5 =>
            {
                failures.push(format!(
                    "{name}: after press {press} the selection moved from y {at_y:.1} to {:.1}",
                    rect.top()
                ));
            }
            (Some(rect), _) => y = Some(rect.top()),
            (None, None) => {}
        }
        // A commit with nothing left to do is disabled, and a disabled
        // control keeps no focus (REPAIR ONE after the last repair).
        let open = view
            .quotes
            .iter()
            .any(|q| q.action == case.action() && q.refusal.is_none());
        if input != Input::Pointer && !on(&seen.focus, commit) && !open {
            report.push(format!(
                "  the focus left {commit}, now refused: {:?}",
                seen.focus
            ));
        } else if input != Input::Pointer && !on(&seen.focus, commit) {
            failures.push(format!(
                "{name}: after press {press} the focus left {commit}: {:?}",
                seen.focus
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    (report, failures)
}

/// **After every store action the selection stays and stays in view**, by
/// each input on each display; the report is printed whole.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn every_store_action_keeps_the_selection_in_view() {
    let archive = archive();
    let mut failures = Vec::new();
    for display in DISPLAYS {
        for input in [Input::Pointer, Input::Keys, Input::Pad] {
            if input == Input::Keys && display == Display::Touch {
                continue;
            }
            for case in Case::ALL {
                let (report, failed) = run_case(&archive, display, input, case);
                for line in report {
                    println!("store: {line}");
                }
                for line in &failed {
                    println!("store: FAIL {line}");
                }
                failures.extend(failed);
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
