//! **The pause menu's CONTROLS page**: what each button and key does now,
//! to read and not to change (ADR 0031's amendment). A tab for each way of
//! flying the player has: the controller, the keyboard and mouse in three,
//! flight devices where one is connected or bound, the headset's
//! controllers in a headset and the screen's own controls on a touch
//! screen. It opens on the tab of whatever was used last.
//!
//! **Nothing here names a binding of its own.** The controller's words are
//! the Options page's (`controls_page::Page::callout_text`, `pad_art`'s
//! drawings), the keyboard's are its catalogue with the player's inputs
//! (`keyboard_mouse::Flight::bindings`), a device's are its bindings' own
//! labels, a VR controller's are its scheme's tables and the touch deck's
//! are the deck's buttons. Changing them stays in the main menu's Options.
//!
//! No tab scrolls. Both of the controller's layers show at once, so nothing
//! has to be held to read the second.

use super::*;
use crate::controls_page;
use crate::devices::DeviceSnapshot;
use crate::devices::bindings::Binding;
use crate::pad::{PadButton, PadKind, PadState};
use crate::pad_art::{self, Side as At, Spot};
use crate::pad_bindings::{ButtonPictures, Controls, Layer, MODIFIER, PadAction};
use crate::ui::touch::kit;
use mercs_xr::input::{Action as Hand, GamepadButton, PROFILES, Scheme, scheme};

/// What the player last flew or chose with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    KeyboardMouse,
    Controller,
    /// The headset's controllers, read as a pad.
    Hands,
    Devices,
    Touch,
}

/// Which of the tabs that are not always there this flight has, and the one
/// to open on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Offered {
    /// A flight device is connected or bound.
    pub devices: bool,
    /// The flight is flown by the screen.
    pub touch: bool,
    pub last: Source,
}

/// A tab of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlsTab {
    Touch,
    Hands,
    Controller,
    Movement,
    Weapons,
    Displays,
    Devices,
}

impl ControlsTab {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Touch => "TOUCH",
            Self::Hands => "VR CONTROLLERS",
            Self::Controller => "CONTROLLER",
            Self::Movement => "KEYS: MOVEMENT",
            Self::Weapons => "KEYS: WEAPONS",
            Self::Displays => "KEYS: DISPLAYS",
            Self::Devices => "FLIGHT DEVICES",
        }
    }

    /// The tab a category of the keyboard's catalogue stands on; one the
    /// page does not know stands with the displays, so none is lost.
    fn of_category(category: &str) -> Self {
        match category {
            "Movement and look" | "Systems and view" => Self::Movement,
            "Weapon controls" => Self::Weapons,
            _ => Self::Displays,
        }
    }
}

/// **The page's tabs in a flight**, in order.
#[must_use]
pub fn tabs(situation: Situation) -> Vec<ControlsTab> {
    let offered = situation.controls;
    let mut tabs = Vec::new();
    if offered.touch {
        tabs.push(ControlsTab::Touch);
    }
    if situation.vr {
        tabs.push(ControlsTab::Hands);
    }
    tabs.extend([
        ControlsTab::Controller,
        ControlsTab::Movement,
        ControlsTab::Weapons,
        ControlsTab::Displays,
    ]);
    if offered.devices {
        tabs.push(ControlsTab::Devices);
    }
    tabs
}

/// The place of the tab the page opens on: the last input's.
#[must_use]
pub fn opens_on(situation: Situation) -> usize {
    let wanted = match situation.controls.last {
        Source::KeyboardMouse => ControlsTab::Movement,
        Source::Controller => ControlsTab::Controller,
        Source::Hands => ControlsTab::Hands,
        Source::Devices => ControlsTab::Devices,
        Source::Touch => ControlsTab::Touch,
    };
    tabs(situation)
        .iter()
        .position(|tab| *tab == wanted)
        .unwrap_or(0)
}

/// A heading over rows of a control and what it does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Group {
    pub heading: String,
    pub rows: Vec<[String; 2]>,
}

/// What the flight's own devices and bindings are, as the page reads them.
pub struct Live<'a> {
    pub controls: &'a Controls,
    pub pad: &'a PadState,
    pub keyboard: &'a crate::keyboard_mouse::Flight,
    /// The flight devices' bindings being flown, and the devices connected.
    pub bindings: &'a [Binding],
    pub devices: &'a [DeviceSnapshot],
    pub scheme: Scheme,
    /// The touch deck's controls (`flight_touch::Deck::glance`).
    pub touch: Vec<Group>,
}

/// **The page's words**: every binding as it is flown now.
pub struct Sheet {
    /// The Options page's own state on each layer, the pad at rest.
    layers: [controls_page::Page; 2],
    /// What the headset's controllers press for each pad button.
    hands: Vec<(PadButton, String)>,
    /// The headset's controllers by name.
    hands_name: String,
    keys: Vec<Group>,
    devices: Vec<Group>,
    touch: Vec<Group>,
}

impl Sheet {
    #[must_use]
    pub fn of(live: Live<'_>) -> Self {
        let layer = |layer| {
            let mut page = controls_page::Page::default();
            page.controls = live.controls.clone();
            page.layer = layer;
            // The drawing and the names: the pad in hand's, or the pictures
            // the player chose.
            page.shown = match live.controls.settings.button_pictures {
                ButtonPictures::Xbox => Some(PadKind::Xbox),
                ButtonPictures::PlayStation => Some(PadKind::PlayStation),
                ButtonPictures::Automatic | ButtonPictures::Off => {
                    live.pad.connected.then_some(live.pad.kind)
                }
            };
            page
        };
        let family = PROFILES
            .iter()
            .find(|profile| live.pad.hands && profile.name == live.pad.name)
            .map(|profile| profile.family);
        let layout = live.scheme.layout(family);
        let mut keys: Vec<Group> = Vec::new();
        for (category, action, inputs) in live.keyboard.bindings() {
            if keys.last().is_none_or(|group| group.heading != category) {
                keys.push(Group {
                    heading: category.to_owned(),
                    rows: Vec::new(),
                });
            }
            if let Some(group) = keys.last_mut() {
                group.rows.push([action.to_owned(), inputs]);
            }
        }
        Self {
            layers: [layer(Layer::First), layer(Layer::Second)],
            hands: GamepadButton::ALL
                .into_iter()
                .map(|button| {
                    (
                        crate::pad::from_xr_button(button),
                        pressed_by(layout, button),
                    )
                })
                .collect(),
            hands_name: if live.pad.hands {
                live.pad.name.clone()
            } else {
                String::new()
            },
            keys,
            devices: device_groups(live.controls, live.bindings, live.devices),
            touch: live.touch,
        }
    }

    fn kind(&self) -> PadKind {
        self.layers[0].kind()
    }

    fn keys_of(&self, tab: ControlsTab) -> Vec<&Group> {
        self.keys
            .iter()
            .filter(|group| ControlsTab::of_category(&group.heading) == tab)
            .collect()
    }

    /// **The controller as rows**: a control, what it does alone and with
    /// the modifier held.
    fn pad_rows(&self) -> Vec<(Option<PadButton>, [String; 3])> {
        let kind = self.kind();
        let controls = &self.layers[0].controls;
        let label = |layer, button| {
            controls.action(layer, button).map_or_else(
                || "\u{2014}".to_owned(),
                |a: PadAction| a.label().to_owned(),
            )
        };
        let mut rows = Vec::new();
        for spot in [Spot::LeftStick, Spot::RightStick] {
            let (name, lines) = self.layers[0].callout_text(spot);
            let role = lines.into_iter().next().unwrap_or_default();
            rows.push((None, [name, role.clone(), role]));
        }
        for button in PadButton::ALL {
            let name = button.name(kind).to_owned();
            rows.push((
                Some(button),
                if button == MODIFIER {
                    let tap = controls
                        .action(Layer::First, MODIFIER)
                        .map_or_else(String::new, |a| format!("Tap: {}", a.label()));
                    [name, tap, "Hold: second layer".to_owned()]
                } else {
                    [
                        name,
                        label(Layer::First, button),
                        label(Layer::Second, button),
                    ]
                },
            ));
        }
        rows
    }
}

/// A hand's control in a few letters: `A` for *South (A)*, `Menu` for
/// *Menu (Start)*.
fn hand_name(action: Hand) -> &'static str {
    let name = action.localized_name();
    match action {
        Hand::South | Hand::East | Hand::West | Hand::North => name
            .split_once('(')
            .map_or(name, |(_, rest)| rest.trim_end_matches(')')),
        _ => name.split_once(" (").map_or(name, |(first, _)| first),
    }
}

/// **What the hands press for a pad button** under a scheme's layout, every
/// way there is.
fn pressed_by(layout: &scheme::Layout, button: GamepadButton) -> String {
    let mut ways: Vec<String> = Vec::new();
    match button {
        GamepadButton::LeftTrigger => ways.push(hand_name(Hand::LeftTrigger).to_owned()),
        GamepadButton::RightTrigger => ways.push(hand_name(Hand::RightTrigger).to_owned()),
        _ => {}
    }
    ways.extend(
        layout
            .binds
            .iter()
            .filter(|(_, gives)| *gives == button)
            .map(|(action, _)| hand_name(*action).to_owned()),
    );
    ways.extend(
        layout
            .chords
            .iter()
            .filter(|chord| chord.gives == button)
            .map(|chord| chord.keys.map(hand_name).join(" + ")),
    );
    if let Some(overlay) = &layout.overlay {
        let raised = hand_name(overlay.raised_by);
        ways.extend(
            overlay
                .binds
                .iter()
                .filter(|(_, gives)| *gives == button)
                .map(|(action, _)| format!("{raised} + {}", hand_name(*action).to_lowercase())),
        );
        let stick = match overlay.stick {
            scheme::Stick::Left => "left stick",
            scheme::Stick::Right => "right stick",
        };
        let direction = match button {
            GamepadButton::DPadUp => Some("up"),
            GamepadButton::DPadDown => Some("down"),
            GamepadButton::DPadLeft => Some("left"),
            GamepadButton::DPadRight => Some("right"),
            _ => None,
        };
        if let Some(direction) = direction {
            ways.push(format!("{raised} held, {stick} {direction}"));
        }
        if overlay.tap == Some(button) {
            ways.push(format!("{raised}, tapped"));
        }
    }
    if ways.is_empty() {
        "\u{2014}".to_owned()
    } else {
        ways.join(" or ")
    }
}

/// The flight devices' bindings by device, each device connected but not
/// bound with them.
fn device_groups(
    controls: &Controls,
    bindings: &[Binding],
    devices: &[DeviceSnapshot],
) -> Vec<Group> {
    let mut groups: Vec<(&str, Group)> = Vec::new();
    for binding in bindings {
        let at = groups
            .iter()
            .position(|(device, _)| *device == binding.device)
            .unwrap_or_else(|| {
                let name = devices
                    .iter()
                    .find(|device| binding.names(&device.identity))
                    .map(|device| device.name.clone())
                    .or_else(|| {
                        controls
                            .devices
                            .iter()
                            .find(|known| binding.names(&known.identity))
                            .map(|known| format!("{} (not connected)", known.name))
                    })
                    .unwrap_or_else(|| binding.device.clone());
                groups.push((
                    &binding.device,
                    Group {
                        heading: name,
                        rows: Vec::new(),
                    },
                ));
                groups.len() - 1
            });
        groups[at].1.rows.push([
            format!(
                "{}{}",
                binding.action.label(),
                crate::controls_page::mode_word(binding)
            ),
            binding.control.label(),
        ]);
    }
    for device in devices {
        if !bindings
            .iter()
            .any(|binding| binding.names(&device.identity))
        {
            groups.push((
                &device.identity,
                Group {
                    heading: device.name.clone(),
                    rows: vec![["Nothing bound".to_owned(), String::new()]],
                },
            ));
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

/// What the foot of a tab says.
fn about(tab: ControlsTab, sheet: &Sheet, touch: bool) -> String {
    let modifier = MODIFIER.name(sheet.kind());
    let first = match tab {
        // The touch frame's is a table, whose heads say it.
        ControlsTab::Controller if touch => String::new(),
        ControlsTab::Controller => {
            format!("Under each action, in amber: the action with {modifier} held.")
        }
        ControlsTab::Hands if sheet.hands_name.is_empty() => {
            "No VR controllers are connected.".to_owned()
        }
        ControlsTab::Hands => format!("{}.", sheet.hands_name),
        ControlsTab::Movement => "Moving the mouse aims the torso.".to_owned(),
        ControlsTab::Weapons | ControlsTab::Displays | ControlsTab::Devices => String::new(),
        ControlsTab::Touch => "CONTROLS in the tray sets their size and side.".to_owned(),
    };
    let change = match tab {
        ControlsTab::Touch => "",
        _ => "To change a binding: main menu, Options, Controls.",
    };
    [first.as_str(), change]
        .into_iter()
        .filter(|words| !words.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

// ------------------------------------------------------------- the drawing

/// The smallest type the page shrinks to, points.
const LEAST_TYPE: f32 = 10.0;
/// A row's height at the most and the least.
const ROW: [f32; 2] = [26.0, 15.0];
/// The space between two columns.
const COLUMN_GAP: f32 = 28.0;

/// The panel at its widest and tallest, points: a 720-line frame's.
const PANEL: egui::Vec2 = egui::vec2(1240.0, 700.0);

/// Words laid out at `size` or as near under it as fits in `room`.
fn fit(
    painter: &egui::Painter,
    words: &str,
    style: &theme::TypeStyle,
    size: f32,
    room: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut font = crate::ui::font_id(style);
    font.size = size;
    loop {
        let galley =
            painter.layout_no_wrap(words.to_owned(), font.clone(), egui::Color32::PLACEHOLDER);
        if galley.size().x <= room || font.size <= LEAST_TYPE {
            return galley;
        }
        font.size = (font.size * room / galley.size().x - 0.05).max(LEAST_TYPE);
    }
}

/// Paint words, and keep where they went for the tests.
fn put(
    painter: &egui::Painter,
    at: egui::Pos2,
    galley: std::sync::Arc<egui::Galley>,
    ink: theme::Colour,
) {
    #[cfg(test)]
    painter.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(String, egui::Rect)>>(egui::Id::new(PLACED))
            .push((
                galley.text().to_owned(),
                egui::Rect::from_min_size(at, galley.size()),
            ));
    });
    painter.galley(at, galley, colour(ink));
}

/// Where [`put`] keeps the pass's words (the tests).
#[cfg(test)]
const PLACED: &str = "mission-menu-controls-placed";

/// **Paint the page**, over the dimmed flight as the menu's other pages
/// are.
pub fn draw(
    context: &egui::Context,
    menu: MissionMenu,
    situation: Situation,
    sheet: &Sheet,
) -> Pointer {
    #[cfg(test)]
    context.data_mut(|d| d.remove::<Vec<(String, egui::Rect)>>(egui::Id::new(PLACED)));
    let mut pointer = Pointer::default();
    let tabs = tabs(situation);
    let open = menu.tab.min(tabs.len() - 1);
    let names: Vec<&str> = tabs.iter().map(|tab| tab.name()).collect();
    if kit::fitted(context) {
        touch::note_pad(context, menu);
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(context, |ui| {
            let screen = ui.max_rect();
            let painter = ui.painter().clone();
            painter.rect_filled(screen, 0.0, colour(palette::FIELD_BLACK.with_alpha(170)));
            let area = if kit::fitted(context) {
                let frame = kit::Frame::of(context);
                touch::tab_strip(ui, frame, &names, open, menu, &mut pointer);
                let [x, y] = [kit::MARGIN, 72.0];
                let area = frame.rect(
                    x,
                    y,
                    960.0 - 2.0 * kit::MARGIN,
                    touch::ROWS_BOTTOM - y + frame.extra(),
                );
                painter.rect_filled(
                    area.expand2(egui::vec2(8.0, 4.0)),
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(6, 6, 8, 235),
                );
                let bar = kit::bottom_bar(ui, frame, Some("BACK"));
                if bar.back.as_ref().is_some_and(egui::Response::clicked) {
                    pointer.clicked = Some(Click::Back);
                }
                let foot = frame.bottom_rect(168.0, 372.0, 768.0, 48.0);
                let words = fit(
                    &painter,
                    &about(tabs[open], sheet, true),
                    &type_ramp::BODY_SMALL,
                    kit::size::BODY,
                    foot.width(),
                );
                let at = egui::pos2(foot.min.x, foot.center().y - words.size().y * 0.5);
                put(&painter, at, words, palette::TEXT_BODY);
                area
            } else {
                panel(
                    ui,
                    &names,
                    open,
                    &about(tabs[open], sheet, false),
                    &mut pointer,
                )
            };
            body(&painter, area, tabs[open], sheet, kit::fitted(context));
        });
    pointer
}

/// The desktop's panel with its title, BACK, tabs and foot: where the tab's
/// own words go.
fn panel(
    ui: &egui::Ui,
    names: &[&str],
    open: usize,
    about: &str,
    pointer: &mut Pointer,
) -> egui::Rect {
    use measure::{GAP, HINT, MARGIN, PAD};
    let screen = ui.max_rect();
    let painter = ui.painter().clone();
    let size = PANEL.min(screen.size() - egui::Vec2::splat(2.0 * MARGIN));
    let panel = egui::Rect::from_center_size(screen.center(), size);
    let top = head(ui, panel, "CONTROLS", names, open, true, pointer);
    let inner = panel.shrink2(egui::vec2(PAD, 0.0));
    let foot = panel.max.y - PAD - HINT;
    let hint = line(
        &painter,
        "LEFT RIGHT TAB   ESC BACK",
        &type_ramp::FOOTNOTE,
        palette::TEXT_MUTED,
    );
    let hint_wide = hint.size().x;
    put(
        &painter,
        egui::pos2(inner.max.x - hint_wide, foot),
        hint,
        palette::TEXT_MUTED,
    );
    let words = fit(
        &painter,
        about,
        &type_ramp::BODY_SMALL,
        type_ramp::BODY_SMALL.size,
        inner.width() - hint_wide - COLUMN_GAP,
    );
    put(
        &painter,
        egui::pos2(inner.min.x, foot),
        words,
        palette::TEXT_BODY,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(inner.min.x, foot - GAP),
            egui::vec2(inner.width(), 1.0),
        ),
        0.0,
        colour(palette::DIVIDER),
    );
    egui::Rect::from_min_max(
        egui::pos2(inner.min.x, top),
        egui::pos2(inner.max.x, foot - 2.0 * GAP),
    )
}

/// The tab's words in `area`.
fn body(painter: &egui::Painter, area: egui::Rect, tab: ControlsTab, sheet: &Sheet, touch: bool) {
    let held = format!("WITH {} HELD", MODIFIER.name(sheet.kind()).to_uppercase());
    match tab {
        ControlsTab::Controller if !touch => diagram(painter, area, sheet),
        ControlsTab::Controller => {
            let rows: Vec<Vec<String>> = sheet
                .pad_rows()
                .into_iter()
                .map(|(_, row)| row.to_vec())
                .collect();
            table(
                painter,
                area,
                &["BUTTON", "ALONE", &held],
                &[0.24, 0.38, 0.38],
                &rows,
                2,
            );
        }
        ControlsTab::Hands => {
            let rows: Vec<Vec<String>> = sheet
                .pad_rows()
                .into_iter()
                .map(|(button, [name, alone, second])| {
                    let press = button
                        .and_then(|b| sheet.hands.iter().find(|(of, _)| *of == b))
                        .map_or_else(|| name.clone(), |(_, press)| press.clone());
                    vec![press, name, alone, second]
                })
                .collect();
            table(
                painter,
                area,
                &["YOU PRESS", "GIVES", "ALONE", &held],
                &[0.34, 0.14, 0.26, 0.26],
                &rows,
                1,
            );
        }
        ControlsTab::Movement | ControlsTab::Weapons | ControlsTab::Displays => {
            let columns = if touch { 4 } else { 3 };
            flow(painter, area, &sheet.keys_of(tab), columns);
        }
        ControlsTab::Devices => {
            flow(painter, area, &sheet.devices.iter().collect::<Vec<_>>(), 3);
        }
        ControlsTab::Touch => {
            flow(painter, area, &sheet.touch.iter().collect::<Vec<_>>(), 3);
        }
    }
}

/// A line of [`flow`]'s columns.
#[derive(Clone, Copy)]
enum Line<'a> {
    Heading(&'a str),
    Row(&'a [String; 2]),
    /// This many rows had no room.
    More(usize),
}

/// The lines in columns of `long`: a heading is never the last of its
/// column.
fn columns_of<'a>(lines: &[Line<'a>], long: usize) -> Vec<Vec<Line<'a>>> {
    let mut columns: Vec<Vec<Line<'a>>> = vec![Vec::new()];
    for line in lines {
        let last = columns.len() - 1;
        let used = columns[last].len();
        let needs = if matches!(line, Line::Heading(_)) {
            2
        } else {
            1
        };
        if used + needs > long {
            columns.push(Vec::new());
        }
        let last = columns.len() - 1;
        columns[last].push(*line);
    }
    columns
}

/// **Groups of rows down a tab's columns**, the type as large as lets them
/// all stand; what does not fit at the least is counted.
fn flow(painter: &egui::Painter, area: egui::Rect, groups: &[&Group], columns: usize) {
    let mut lines: Vec<Line<'_>> = Vec::new();
    for group in groups {
        lines.push(Line::Heading(&group.heading));
        lines.extend(group.rows.iter().map(Line::Row));
    }
    let most = ((area.height() / ROW[1]).floor() as usize).max(2);
    let least = lines.len().div_ceil(columns).max(2);
    let mut left_out = 0;
    let long = (least..=most)
        .find(|long| columns_of(&lines, *long).len() <= columns)
        .unwrap_or(most);
    while columns_of(&lines, long).len() > columns {
        if left_out > 0 {
            lines.pop();
        }
        if matches!(lines.pop(), Some(Line::Row(_))) {
            left_out += 1;
        }
        lines.push(Line::More(left_out));
    }
    let row = (area.height() / long as f32).min(ROW[0]);
    let size = (row * 0.6).clamp(LEAST_TYPE, 15.0);
    let wide = (area.width() - COLUMN_GAP * (columns - 1) as f32) / columns as f32;
    for (index, column) in columns_of(&lines, long).into_iter().enumerate() {
        let left = area.min.x + index as f32 * (wide + COLUMN_GAP);
        for (down, line) in column.into_iter().enumerate() {
            let rect = egui::Rect::from_min_size(
                egui::pos2(left, area.min.y + down as f32 * row),
                egui::vec2(wide, row),
            );
            let words = |words: &str, style, room| fit(painter, words, style, size, room);
            let middle = |galley: &egui::Galley| rect.center().y - galley.size().y * 0.5;
            match line {
                Line::Heading(heading) => {
                    let galley = words(&heading.to_uppercase(), &type_ramp::COLUMN_HEADER, wide);
                    let y = middle(&galley);
                    put(painter, egui::pos2(left, y), galley, palette::AMBER_DIM);
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(left, rect.max.y - 1.0),
                            egui::vec2(wide, 1.0),
                        ),
                        0.0,
                        colour(palette::DIVIDER),
                    );
                }
                Line::Row([action, inputs]) => {
                    // A faint rule leads the eye across to the inputs.
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(left, rect.max.y - 1.0),
                            egui::vec2(wide, 1.0),
                        ),
                        0.0,
                        colour(palette::DIVIDER.with_alpha(palette::DIVIDER.a / 2)),
                    );
                    // The two share the column as their words need it.
                    let long = |text: &str| words(text, &type_ramp::BODY_SMALL, f32::MAX).size().x;
                    let room = wide - 10.0;
                    let share = (room / (long(action) + long(inputs)).max(1.0)).min(1.0);
                    let label = words(action, &type_ramp::BODY_SMALL, long(action) * share);
                    let value = words(inputs, &type_ramp::BODY_SMALL, long(inputs) * share);
                    let y = middle(&label);
                    put(painter, egui::pos2(left, y), label, palette::TEXT);
                    let at = egui::pos2(rect.max.x - value.size().x, middle(&value));
                    put(painter, at, value, palette::AMBER);
                }
                Line::More(count) => {
                    let said = format!("and {count} more in the main menu's Options");
                    let galley = words(&said, &type_ramp::BODY_SMALL, wide);
                    let y = middle(&galley);
                    put(painter, egui::pos2(left, y), galley, palette::TEXT_MUTED);
                }
            }
        }
    }
}

/// Rows under headings, in `halves` side by side; the columns share the
/// width as `shares` says.
fn table(
    painter: &egui::Painter,
    area: egui::Rect,
    heads: &[&str],
    shares: &[f32],
    rows: &[Vec<String>],
    halves: usize,
) {
    let long = rows.len().div_ceil(halves);
    let row = (area.height() / (long + 1) as f32).min(ROW[0] + 4.0);
    let size = (row * 0.58).clamp(LEAST_TYPE, 16.0);
    let wide = (area.width() - COLUMN_GAP * (halves - 1) as f32) / halves as f32;
    for half in 0..halves {
        let left = area.min.x + half as f32 * (wide + COLUMN_GAP);
        let cells = |down: usize, words: &[&str], head: bool| {
            let cy = area.min.y + (down as f32 + 0.5) * row;
            let mut x = left;
            for (index, (words, share)) in words.iter().zip(shares).enumerate() {
                let room = wide * share;
                let (style, ink) = match (head, index) {
                    (true, _) => (&type_ramp::COLUMN_HEADER, palette::AMBER_DIM),
                    (false, 0) => (&type_ramp::BODY_SMALL, palette::AMBER),
                    (false, _) => (&type_ramp::BODY_SMALL, palette::TEXT),
                };
                let galley = fit(painter, words, style, size, room - 10.0);
                let at = egui::pos2(x, cy - galley.size().y * 0.5);
                put(painter, at, galley, ink);
                x += room;
            }
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(left, cy + row * 0.5 - 1.0),
                    egui::vec2(wide, 1.0),
                ),
                0.0,
                colour(palette::DIVIDER),
            );
        };
        cells(0, heads, true);
        for (down, row) in rows.iter().skip(half * long).take(long).enumerate() {
            let words: Vec<&str> = row.iter().map(String::as_str).collect();
            cells(down + 1, &words, false);
        }
    }
}

/// A callout's words: its heading, and its lines with whether each is the
/// second layer's.
struct Callout {
    spot: Spot,
    heading: String,
    lines: Vec<(String, bool)>,
}

/// **A callout with both layers**: what the Options page's callout says on
/// each, the second named with the modifier held.
fn callout(sheet: &Sheet, spot: Spot) -> Callout {
    let modifier = MODIFIER.name(sheet.kind());
    let (heading, first) = sheet.layers[0].callout_text(spot);
    let (_, second) = sheet.layers[1].callout_text(spot);
    let mut lines = Vec::new();
    for (index, line) in first.iter().enumerate() {
        lines.push((line.clone(), false));
        // The sticks' own work is one on both layers; the modifier's lines
        // are its own.
        let role = matches!(spot, Spot::LeftStick | Spot::RightStick) && index == 0;
        let Some(other) = second.get(index).filter(|_| !role && spot != Spot::View) else {
            continue;
        };
        if other.ends_with('\u{2014}') {
            continue;
        }
        lines.push((
            if other.contains(": ") {
                format!("{modifier} + {other}")
            } else {
                format!("{modifier} + {heading}: {other}")
            },
            true,
        ));
    }
    Callout {
        spot,
        heading,
        lines,
    }
}

/// **The pad's drawing with its callouts**, both layers in each: the
/// labels down either side of it and under it, each led to its control.
fn diagram(painter: &egui::Painter, area: egui::Rect, sheet: &Sheet) {
    const HEADING: f32 = 20.0;
    const LINE: f32 = 16.5;
    let kind = sheet.kind();
    let height = |callout: &Callout| HEADING + LINE * callout.lines.len() as f32;
    let mut sides: [Vec<(f32, Callout, [f32; 2])>; 3] = Default::default();
    for of in pad_art::callouts(kind) {
        let (side, order) = match of.side {
            At::Left(y) => (0, y),
            At::Right(y) => (1, y),
            At::Below(x, _) => (2, x),
        };
        sides[side].push((order, callout(sheet, of.spot), of.anchor));
    }
    for side in &mut sides {
        side.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let [left, right, below] = sides;
    let middle = area.width() * 0.38;
    let side = (area.width() - middle) * 0.5 - 18.0;
    let under = below.iter().map(|(_, c, _)| height(c)).fold(0.0, f32::max);

    // The drawing, in the middle over the labels below it.
    let art = pad_art::art(kind);
    let mut bounds = egui::Rect::NOTHING;
    for [x, y] in art.strokes.iter().flat_map(|stroke| &stroke.points) {
        bounds.extend_with(egui::pos2(*x, *y));
    }
    let room = egui::Rect::from_center_size(
        egui::pos2(area.center().x, area.min.y + (area.height() - under) * 0.5),
        egui::vec2(middle, area.height() - under - 24.0),
    );
    let scale = (room.width() / bounds.width()).min(room.height() / bounds.height());
    let at = |[x, y]: [f32; 2]| room.center() + (egui::pos2(x, y) - bounds.center()) * scale;
    for stroke in &art.strokes {
        let points: Vec<egui::Pos2> = stroke.points.iter().map(|point| at(*point)).collect();
        let pen = egui::Stroke::new((stroke.width * scale).max(1.0), colour(palette::TEXT));
        painter.add(if stroke.closed {
            egui::Shape::closed_line(points, pen)
        } else {
            egui::Shape::line(points, pen)
        });
    }

    let leader = egui::Stroke::new(1.0, colour(palette::AMBER_DIM));
    // One callout at `x`, `y`: `towards` is where its words lean, -1 right
    // edge on `x`, 1 left edge, 0 centred.
    let words = |callout: &Callout, x: f32, y: f32, room: f32, towards: i8| {
        let place = |galley: &egui::Galley| match towards {
            -1 => x - galley.size().x,
            0 => x - galley.size().x * 0.5,
            _ => x,
        };
        let heading = fit(
            painter,
            &callout.heading,
            &type_ramp::BUTTON_SMALL,
            16.0,
            room,
        );
        let at = egui::pos2(place(&heading), y);
        put(painter, at, heading, palette::AMBER);
        for (index, (line, second)) in callout.lines.iter().enumerate() {
            let galley = fit(painter, line, &type_ramp::BODY_SMALL, 13.0, room);
            let at = egui::pos2(place(&galley), y + HEADING + LINE * index as f32);
            put(
                painter,
                at,
                galley,
                if *second {
                    palette::AMBER
                } else {
                    palette::TEXT
                },
            );
        }
    };
    for (labels, x, towards) in [
        (&left, area.min.x + side, -1i8),
        (&right, area.max.x - side, 1),
    ] {
        let total: f32 = labels.iter().map(|(_, c, _)| height(c)).sum();
        let gaps = labels.len().saturating_sub(1).max(1) as f32;
        let gap = ((area.height() - total) / gaps).clamp(2.0, 40.0);
        let mut y = area.min.y + ((area.height() - total - gap * gaps) * 0.5).max(0.0);
        for (_, callout, anchor) in labels {
            let end = egui::pos2(x - 8.0 * f32::from(towards), y + HEADING * 0.5);
            painter.line_segment([at(*anchor), end], leader);
            painter.circle_stroke(at(*anchor), 3.0, leader);
            words(callout, x, y, side, towards);
            y += height(callout) + gap;
        }
    }
    let count = below.len().max(1) as f32;
    for (index, (_, callout, anchor)) in below.iter().enumerate() {
        let x = area.center().x + ((index as f32 + 0.5) / count - 0.5) * middle;
        let y = area.max.y - under;
        painter.line_segment([at(*anchor), egui::pos2(x, y - 4.0)], leader);
        painter.circle_stroke(at(*anchor), 3.0, leader);
        words(callout, x, y, middle / count - 8.0, 0);
        debug_assert!(matches!(callout.spot, Spot::View | Spot::Menu));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::DeviceKind;
    use crate::devices::bindings::{Action, Control};
    use crate::keyboard_mouse;

    /// A flight with every tab the desktop has.
    const FLIGHT: Situation = Situation {
        shell_behind: true,
        campaign: true,
        flies_again: false,
        coop: None,
        over: false,
        cockpit: Some(crate::cockpit_modes::Mode::Active),
        displays_in_view: true,
        vr: false,
        restart_as: Some(Side::Classic),
        remade_cockpit: true,
        classic_look: false,
        controls: Offered {
            devices: true,
            touch: false,
            last: Source::KeyboardMouse,
        },
    };

    fn stick() -> DeviceSnapshot {
        DeviceSnapshot {
            identity: "model:044f:b10a".to_owned(),
            name: "T.16000M".to_owned(),
            kind: DeviceKind::Stick,
            vendor: None,
            product: None,
            axes: vec![0.0; 4],
            buttons: vec![false; 16],
            hats: vec![crate::devices::Hat::Centre],
        }
    }

    fn sheet(controls: &Controls, pad: &PadState, keyboard: &keyboard_mouse::Flight) -> Sheet {
        let stick = stick();
        Sheet::of(Live {
            controls,
            pad,
            keyboard,
            bindings: &crate::devices::profiles::Profile::EnhancedStick.bindings(&stick),
            devices: &[stick],
            scheme: Scheme::Grip,
            touch: vec![Group {
                heading: "On the screen".to_owned(),
                rows: vec![["Pause the mission".to_owned(), "PAUSE".to_owned()]; 9],
            }],
        })
    }

    fn defaults() -> Sheet {
        sheet(
            &Controls::default(),
            &PadState::default(),
            &keyboard_mouse::Flight::default(),
        )
    }

    /// One pass of the page: what the pointer did, and the words painted.
    fn pass(
        host: &mut crate::ui::UiHost,
        size: (u32, u32),
        menu: MissionMenu,
        situation: Situation,
        sheet: &Sheet,
        events: Vec<egui::Event>,
    ) -> (Pointer, Vec<(String, egui::Rect)>, egui::Rect) {
        host.push_events(events);
        let mut out = (Pointer::default(), Vec::new(), egui::Rect::NOTHING);
        host.run(size, |context| {
            out.0 = draw(context, menu, situation, sheet);
            out.1 = context
                .data(|d| d.get_temp(egui::Id::new(PLACED)))
                .unwrap_or_default();
            out.2 = context.screen_rect();
        });
        out
    }

    fn at(tab: ControlsTab, situation: Situation) -> MissionMenu {
        let mut menu = MissionMenu::default();
        menu.show_controls(tab, situation);
        menu
    }

    fn click(at: egui::Pos2) -> [Vec<egui::Event>; 4] {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
            Vec::new(),
        ]
    }

    /// **The row stands after *Options***, opens the page with the keys or
    /// the pad's steps, and the way back is to the same row with the menu,
    /// and so the hold, still up.
    #[test]
    fn the_row_opens_the_page_and_back_returns_to_it() {
        assert_eq!(MissionMenu::rows(FLIGHT)[2], Row::Controls);
        let mut menu = MissionMenu::default();
        menu.open();
        menu.key(MenuKey::Down, FLIGHT);
        menu.key(MenuKey::Down, FLIGHT);
        assert_eq!(menu.key(MenuKey::Take, FLIGHT), Outcome::Stay);
        assert_eq!(menu.page(), Page::Controls);
        // Every key but Back changes the tab alone, or nothing.
        let count = tabs(FLIGHT).len();
        for (key, moved) in [
            (MenuKey::Up, 0),
            (MenuKey::Down, 0),
            (MenuKey::Right, 1),
            (MenuKey::Left, 0),
            (MenuKey::TabLeft, count - 1),
            (MenuKey::TabRight, 0),
            (MenuKey::Take, 1),
        ] {
            assert_eq!(menu.key(key, FLIGHT), Outcome::Stay);
            let opened = opens_on(FLIGHT);
            assert_eq!(menu.tab, (opened + moved) % count, "{key:?}");
        }
        assert_eq!(menu.key(MenuKey::Back, FLIGHT), Outcome::Stay);
        assert!(menu.is_open());
        assert_eq!((menu.page(), menu.chosen()), (Page::Rows, 2));
        // And by the pointer.
        assert_eq!(menu.click(Click::Item(2), FLIGHT), Outcome::Stay);
        assert_eq!(menu.click(Click::Tab(0), FLIGHT), Outcome::Stay);
        assert_eq!((menu.page(), menu.tab), (Page::Controls, 0));
        menu.click(Click::Tab(count), FLIGHT);
        assert_eq!(menu.tab, 0, "no such tab");
        assert_eq!(menu.click(Click::Back, FLIGHT), Outcome::Stay);
        assert_eq!((menu.page(), menu.chosen()), (Page::Rows, 2));
    }

    /// **It opens on what was used last**, and a tab is there only where it
    /// has something to say.
    #[test]
    fn it_opens_on_the_last_input() {
        let with = |vr, touch, devices, last| Situation {
            vr,
            controls: Offered {
                devices,
                touch,
                last,
            },
            ..FLIGHT
        };
        for (situation, tab) in [
            (
                with(false, false, false, Source::KeyboardMouse),
                ControlsTab::Movement,
            ),
            (
                with(false, false, false, Source::Controller),
                ControlsTab::Controller,
            ),
            (
                with(false, false, true, Source::Devices),
                ControlsTab::Devices,
            ),
            (with(true, false, false, Source::Hands), ControlsTab::Hands),
            (with(false, true, false, Source::Touch), ControlsTab::Touch),
        ] {
            assert_eq!(tabs(situation)[opens_on(situation)], tab);
        }
        let plain = tabs(with(false, false, false, Source::KeyboardMouse));
        for tab in [ControlsTab::Devices, ControlsTab::Hands, ControlsTab::Touch] {
            assert!(!plain.contains(&tab), "{tab:?}");
        }
    }

    fn said(words: &[(String, egui::Rect)], what: &str) -> bool {
        words.iter().any(|(text, _)| text.contains(what))
    }

    /// **The page shows the player's bindings, not the defaults**: a button,
    /// a key and a stick's button moved read as moved.
    #[test]
    fn a_rebind_shows() {
        let show = |sheet: &Sheet, tab| {
            let mut host = crate::ui::UiHost::new();
            pass(
                &mut host,
                (1920, 1080),
                at(tab, FLIGHT),
                FLIGHT,
                sheet,
                Vec::new(),
            )
            .1
        };
        let mut controls = Controls::default();
        assert!(controls.bind(Layer::Second, PadButton::North, PadAction::AlphaStrike));
        let keyboard = keyboard_mouse::Flight::bound(&[("Autopilot", 0, "KeyB")]);
        let stick = stick();
        let sheet = Sheet {
            devices: device_groups(
                &controls,
                &[Binding::new(
                    &stick.identity,
                    Control::Button(11),
                    Action::Pad(PadAction::AlphaStrike),
                )],
                &[stick],
            ),
            ..sheet(&controls, &PadState::default(), &keyboard)
        };
        let alpha = PadAction::AlphaStrike.label();
        let words = show(&sheet, ControlsTab::Controller);
        assert!(said(&words, &format!("View + Y: {alpha}")), "{words:?}");
        let words = show(&sheet, ControlsTab::Movement);
        let row = |words: &[(String, egui::Rect)], action: &str| {
            let (_, at) = words
                .iter()
                .find(|(text, _)| text == action)
                .expect("the action's row")
                .clone();
            words
                .iter()
                .filter(|(_, r)| (r.center().y - at.center().y).abs() < 4.0 && r.min.x > at.min.x)
                .min_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x))
                .map(|(text, _)| text.clone())
        };
        assert_eq!(row(&words, "Autopilot").as_deref(), Some("B"));
        let words = show(&defaults(), ControlsTab::Movement);
        assert_eq!(row(&words, "Autopilot").as_deref(), Some("H"));
        let words = show(&sheet, ControlsTab::Devices);
        assert_eq!(row(&words, alpha).as_deref(), Some("Button 12"));
        assert!(said(&words, "T.16000M"));
    }

    /// **Nothing bound is left out**: every action of the keyboard's page
    /// stands on one of its tabs, and every pad action bound on either
    /// layer is on the drawing and in the touch frame's table.
    #[test]
    fn nothing_bound_is_left_out() {
        let sheet = defaults();
        let mut host = crate::ui::UiHost::new();
        let mut show = |tab| {
            pass(
                &mut host,
                (1280, 720),
                at(tab, FLIGHT),
                FLIGHT,
                &sheet,
                Vec::new(),
            )
            .1
        };
        let mut words = Vec::new();
        for tab in [
            ControlsTab::Movement,
            ControlsTab::Weapons,
            ControlsTab::Displays,
        ] {
            words.extend(show(tab));
        }
        let all = keyboard_mouse::Flight::default().bindings();
        assert!(all.len() > 100, "{}", all.len());
        for (_, action, _) in &all {
            assert!(words.iter().any(|(text, _)| text == action), "{action}");
        }
        let drawn = show(ControlsTab::Controller);
        let controls = Controls::default();
        let mut bound = 0;
        for action in controls.buttons.iter().chain(&controls.second).flatten() {
            bound += 1;
            assert!(said(&drawn, action.label()), "{action:?}");
            assert!(
                sheet
                    .pad_rows()
                    .iter()
                    .any(|(_, row)| row.iter().any(|cell| cell.contains(action.label()))),
                "{action:?}"
            );
        }
        assert!(bound >= 28, "{bound}");
    }

    /// Whether the words stand inside `screen` and clear of one another.
    fn stands(name: &str, words: &[(String, egui::Rect)], screen: egui::Rect) {
        assert!(words.len() > 5, "{name}: {words:?}");
        for (index, (text, rect)) in words.iter().enumerate() {
            assert!(
                screen.contains_rect(*rect),
                "{name}: {text:?} at {rect:?} outside {screen:?}"
            );
            for (other, over) in &words[..index] {
                let shared = rect.intersect(*over);
                assert!(
                    shared.width() < 1.0 || shared.height() < 5.0,
                    "{name}: {text:?} at {rect:?} over {other:?} at {over:?}"
                );
            }
        }
        assert!(
            !said(words, "more in the main menu"),
            "{name}: rows left out"
        );
    }

    /// **Every tab stands whole on every screen**, without a scroll: the
    /// desktop's, a headset's canvas and the touch displays.
    #[test]
    fn every_tab_fits_every_screen() {
        let keyboard = keyboard_mouse::Flight::default();
        for kind in [PadKind::Xbox, PadKind::PlayStation] {
            let sheet = sheet(
                &Controls::default(),
                &PadState {
                    connected: true,
                    kind,
                    ..PadState::default()
                },
                &keyboard,
            );
            for (size, vr) in [
                ((960, 600), false),
                ((1280, 720), false),
                ((1920, 1080), false),
                ((3440, 1440), false),
                (crate::vr_hud::CANVAS, true),
            ] {
                let situation = Situation { vr, ..FLIGHT };
                for tab in tabs(situation) {
                    let mut host = crate::ui::UiHost::new();
                    let (_, words, screen) = pass(
                        &mut host,
                        size,
                        at(tab, situation),
                        situation,
                        &sheet,
                        Vec::new(),
                    );
                    stands(&format!("{size:?} {tab:?} {kind:?}"), &words, screen);
                }
            }
            let situation = Situation {
                controls: Offered {
                    touch: true,
                    ..FLIGHT.controls
                },
                ..FLIGHT
            };
            for (size, density) in kit::DISPLAYS {
                for tab in tabs(situation) {
                    let mut host = kit::test_host(720.0, density);
                    let menu = at(tab, situation);
                    pass(&mut host, size, menu, situation, &sheet, Vec::new());
                    let (_, words, screen) =
                        pass(&mut host, size, menu, situation, &sheet, Vec::new());
                    stands(&format!("touch {size:?} {tab:?} {kind:?}"), &words, screen);
                    let nopress = kit::Frame::of(host.context()).nopress();
                    let pressables = kit::pressables(host.context());
                    assert_eq!(pressables.len(), tabs(situation).len() + 1);
                    for (_, rect) in pressables {
                        assert!(nopress.contains_rect(rect), "{size:?}: {rect:?}");
                        assert!(rect.height() >= 47.9, "{rect:?}");
                    }
                }
            }
        }
    }

    /// **The mouse and a finger take a tab and BACK** where they are drawn.
    #[test]
    fn a_click_and_a_tap_take_a_tab_and_back() {
        let sheet = defaults();
        let touch = Situation {
            controls: Offered {
                touch: true,
                ..FLIGHT.controls
            },
            ..FLIGHT
        };
        let (phone, density) = kit::DISPLAYS[0];
        for (mut host, size, situation) in [
            (crate::ui::UiHost::new(), (1280, 720), FLIGHT),
            (kit::test_host(720.0, density), phone, touch),
        ] {
            let menu = at(ControlsTab::Controller, situation);
            for _ in 0..2 {
                pass(&mut host, size, menu, situation, &sheet, Vec::new());
            }
            let mut rects: Vec<egui::Rect> = kit::pressables(host.context())
                .into_iter()
                .map(|(_, rect)| rect)
                .collect();
            rects.sort_by(|a, b| {
                (a.top(), a.left())
                    .partial_cmp(&(b.top(), b.left()))
                    .unwrap()
            });
            let mut taken = Vec::new();
            for rect in rects {
                for events in click(rect.center()) {
                    let (pointer, ..) = pass(&mut host, size, menu, situation, &sheet, events);
                    taken.extend(pointer.clicked);
                }
            }
            let count = tabs(situation).len();
            assert_eq!(taken.len(), count + 1, "{size:?}: {taken:?}");
            assert!(taken.contains(&Click::Back));
            for index in 0..count {
                assert!(taken.contains(&Click::Tab(index)), "{size:?}: {index}");
            }
        }
    }

    /// **The headset's controllers say what to press**, by the scheme's own
    /// tables: Touch's View is a chord and its D-pad the grip's overlay.
    #[test]
    fn the_hands_name_their_chords_and_the_grips_overlay() {
        use mercs_xr::input::Family;
        let layout = Scheme::Grip.layout(Some(Family::Touch));
        assert_eq!(pressed_by(layout, GamepadButton::View), "A + B or X + Y");
        assert_eq!(
            pressed_by(layout, GamepadButton::DPadUp),
            "Left grip held, left stick up"
        );
        assert_eq!(
            pressed_by(layout, GamepadButton::LeftBumper),
            "Left grip + left trigger"
        );
        assert_eq!(
            pressed_by(layout, GamepadButton::RightTrigger),
            "Right trigger"
        );
        // Every pad button has a way under the default scheme.
        for family in [Family::Touch, Family::Index, Family::Frame] {
            for button in GamepadButton::ALL {
                let press = pressed_by(Scheme::Grip.layout(Some(family)), button);
                assert_ne!(press, "\u{2014}", "{family:?} {button:?}");
            }
        }
    }
}
