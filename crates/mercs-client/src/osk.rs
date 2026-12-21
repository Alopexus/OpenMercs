//! **The on-screen keyboard**: typing into the shell's text fields with a pad
//! (ADR 0034), for a unit, a pilot and a save slot's names and the searches.
//!
//! Opened by the pad's A on the text field it rests on, and shown while
//! that field keeps the focus and the pad was the last thing used; until
//! then the pad's steps move on from a field as from any control (the
//! touch shell's rule, and the desktop's since the controller's traps).
//! The D-pad or left stick moves over the keys, A types the one chosen, B
//! deletes, B on an empty field puts the keys away, and Menu, or the DONE
//! key, moves on to the next control. What it
//! types goes to the focused field as the toolkit's own text and key events,
//! so a field cannot tell it from a keyboard.
//!
//! **On the touch shell** (`ui::touch::kit::fitted`; boards 1b and 5,
//! `docs/design/touch-shell/touch-board-5.md`) the same keyboard is pressed
//! by a finger and takes the screen ([`Keyboard::show_touch`]): the field
//! line with its label and CLOSE at the top, the context line, the
//! variant's strip, and the keys, 84 x 48 on a 92 x 56 pitch, flush to the
//! bottom. It has the board's layers (letters, and symbols behind `?123`),
//! SHIFT off / once / CAPS, and the field's own last key (NEXT, DONE or
//! SEND, [`Action`]); the ADDRESS variant puts `:` where the letters' `'`
//! is. A field offers itself each pass ([`offer`]) with its label (which
//! names its [`FieldKind`], board 5's table) and its text; **a tap on the
//! field opens the keys**, not the focus alone (a change: New career's
//! name field opened them on arrival). A key takes no focus: a press
//! anywhere drops a field's focus in the toolkit, so the keyboard hands it
//! back in the same pass. The pad drives it as on the desktop.
//!
//! **On Android a finger's tap opens the phone's own keyboard instead**
//! ([`crate::osk_system`], ADR 0316); these keys stay for the pad's A, for
//! an entry that cannot be had, and for a player who chooses them.

use crate::pad_bindings::MenuNav;
use crate::ui::touch::kit;

/// One key: a character, or one of the bottom row's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Shift,
    Space,
    Delete,
    /// The field's last key: DONE on the desktop; NEXT, DONE or SEND on
    /// the touch shell ([`Action`]).
    Done,
    /// `?123` on the letters, `ABC` on the symbols (the touch shell's).
    Layer,
}

/// The touch keyboard's two layers (board 1b, decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layer {
    #[default]
    Letters,
    Symbols,
}

/// SHIFT: off, for one letter, or held (CAPS). The desktop keyboard's is
/// off or once; the touch one's cycles all three on each press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shift {
    #[default]
    Off,
    Once,
    Caps,
}

/// What a field's keyboard shows in its strip (board 5, *Four variants*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// The strip empty.
    Field,
    /// A list's search: the strip's count and top matches (not built yet:
    /// it shows as a field).
    Search,
    /// A network address: `:` in place of the letters' `'`.
    Address,
    /// A chat line: the chat's last two lines in the strip.
    Chat,
}

/// The field's last key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Action {
    /// On to the field that follows, the keys kept up.
    Next,
    /// The keys down, the text kept.
    #[default]
    Done,
    /// The line sent (Enter to the field), the keys kept up.
    Send,
}

impl Action {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Next => "NEXT",
            Self::Done => "DONE",
            Self::Send => "SEND",
        }
    }
}

/// **A text field's typing context** (board 5, *Every text field in the
/// shell*): matched by the label the page gives its field, the label the
/// field line shows, the context line, the variant, the last key, and the
/// field NEXT goes to (by its label).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldKind {
    pub label: &'static str,
    pub shown: &'static str,
    pub context: &'static str,
    pub variant: Variant,
    pub action: Action,
    pub next: Option<&'static str>,
    /// **A name: its first letter a capital** (the owner, 2026-12-05: "For
    /// name entries, lets capitalize the start of a field ... Any other
    /// non-name fields, do not capitalize the first letter"): SHIFT is set
    /// for one letter when the keys open on it empty, and again when it is
    /// emptied. Company name, Commander and Callsign.
    pub capital: bool,
}

impl FieldKind {
    const fn new(
        label: &'static str,
        shown: &'static str,
        context: &'static str,
        variant: Variant,
        action: Action,
        next: Option<&'static str>,
    ) -> Self {
        Self {
            label,
            shown,
            context,
            variant,
            action,
            next,
            capital: false,
        }
    }

    /// The same field, its first letter a capital ([`Self::capital`]).
    const fn named(self) -> Self {
        Self {
            capital: true,
            ..self
        }
    }
}

/// Board 5's fields, as the pages label them. The searches' labels are
/// the pages' own (`store_screen`, `roster_screen`, `mechlab_screen`); the
/// insignia path and the music folder are not here (board 5: gone on the
/// phone, the platform's pickers instead).
pub const FIELDS: [FieldKind; 14] = [
    FieldKind::new(
        "Find Mech",
        "FIND MECH",
        "Chassis, variant or saved design",
        Variant::Search,
        Action::Done,
        None,
    ),
    FieldKind::new(
        "Company name",
        "COMPANY NAME",
        "New career · 1 of 2 · next: Commander",
        Variant::Field,
        Action::Next,
        Some("Commander"),
    )
    .named(),
    FieldKind::new(
        "Commander",
        "COMMANDER",
        "New career · 2 of 2",
        Variant::Field,
        Action::Done,
        None,
    )
    .named(),
    FieldKind::new(
        "Slot name",
        "SLOT NAME · SAVE THIS CAREER",
        "Saves · DONE keeps the name, then SAVE HERE saves",
        Variant::Field,
        Action::Done,
        None,
    ),
    FieldKind::new(
        "Search personnel",
        "SEARCH · PERSONNEL",
        "Personnel · the list filters as you type",
        Variant::Search,
        Action::Done,
        None,
    ),
    FieldKind::new(
        "Search stock",
        "SEARCH · STORE STOCK",
        "Store · the list filters as you type",
        Variant::Search,
        Action::Done,
        None,
    ),
    FieldKind::new(
        "Search equipment",
        "SEARCH · MECHLAB STOCK",
        "MechLab · the list filters as you type",
        Variant::Search,
        Action::Done,
        None,
    ),
    FieldKind::new(
        "Callsign",
        "CALLSIGN",
        "Multiplayer · your name in the game · next: Password",
        Variant::Field,
        Action::Next,
        Some("Password"),
    )
    .named(),
    FieldKind::new(
        "Direct connect",
        "DIRECT CONNECT",
        "Multiplayer · host, or host:port (47100 unless the host says) · next: Password",
        Variant::Address,
        Action::Next,
        Some("Password"),
    ),
    FieldKind::new(
        "Password",
        "PASSWORD",
        "Multiplayer · goes with the join, kept until you quit, never saved",
        Variant::Field,
        Action::Done,
        None,
    ),
    FieldKind::new(
        "Say to the lance",
        "SAY TO THE LANCE",
        "Co-op lobby · SEND sends and keeps the keys up",
        Variant::Chat,
        Action::Send,
        None,
    ),
    FieldKind::new(
        "Say",
        "SAY TO THE LANCE · HOSTING",
        "Co-op, hosting · SEND sends and keeps the keys up",
        Variant::Chat,
        Action::Send,
        None,
    ),
    FieldKind::new(
        MECH_NAME,
        "MECH NAME",
        "Mech bay · up to 24 characters · empty gives the designation back",
        Variant::Field,
        Action::Done,
        None,
    )
    .named(),
    FieldKind::new(
        "Profile name",
        "PROFILE NAME",
        "Options · Flight devices · the bindings are saved under this name",
        Variant::Field,
        Action::Done,
        None,
    ),
];

/// The Mech bay's RENAME field (ADR 0290): a Mech's given name.
pub const MECH_NAME: &str = "Mech name";

/// The typing context of the field labelled `label`: board 5's, or for a
/// field the board does not list, its label and DONE.
#[must_use]
pub fn kind_of(label: &str) -> FieldKind {
    FIELDS
        .iter()
        .find(|kind| kind.label.eq_ignore_ascii_case(label))
        .copied()
        .unwrap_or(FieldKind {
            label: "",
            shown: "",
            context: "",
            variant: Variant::Field,
            action: Action::Done,
            next: None,
            capital: false,
        })
}

/// Columns a row spans.
const WIDTH: usize = 10;

/// The desktop's character rows, ten keys each.
const CHARACTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm,.-"];

/// The desktop's bottom row: each key and the columns it spans.
const BOTTOM: [(Key, usize); 4] = [
    (Key::Shift, 2),
    (Key::Space, 4),
    (Key::Delete, 2),
    (Key::Done, 2),
];

/// **The touch keyboard's rows** (board 1b, decision 4): the letters, and
/// the symbols, which carry `. , - ' _ @ : /` and a password's.
const LETTERS: [&str; 4] = CHARACTERS;
const SYMBOLS: [&str; 4] = ["1234567890", "@#&_-+()/:", "!?;\"'*%=$~", ",.<>[]^`\\|"];
/// The letters' bottom row: `?123` (1), SHIFT (2), SPACE (4), DELETE (2),
/// the last key (1); the symbols': `ABC` (1), SPACE (6), DELETE (2), the
/// last key (1).
const LETTERS_BOTTOM: [(Key, usize); 5] = [
    (Key::Layer, 1),
    (Key::Shift, 2),
    (Key::Space, 4),
    (Key::Delete, 2),
    (Key::Done, 1),
];
const SYMBOLS_BOTTOM: [(Key, usize); 4] = [
    (Key::Layer, 1),
    (Key::Space, 6),
    (Key::Delete, 2),
    (Key::Done, 1),
];

const ROWS: usize = CHARACTERS.len() + 1;

/// The ADDRESS variant's swap on the letters: `'` becomes `:`.
const ADDRESS_SWAP: (char, char) = ('\'', ':');

/// What a step typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    Text(String),
    Delete,
    /// Finished with the field: the last key.
    Done,
}

/// What the touch keyboard hands the host for the next run: text for the
/// focused field, or a key (Backspace, Enter).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Text(String),
    Key(egui::Key),
    /// The field's whole text, from the phone's own keyboard
    /// ([`crate::osk_system::replacement`]'s events).
    Replace(String),
}

/// The keyboard's state: the chosen key, by row and column; shift; and on
/// the touch shell its layer, the ADDRESS swap, and the field's last key.
#[derive(Debug, Clone, Copy, Default)]
pub struct Keyboard {
    row: usize,
    column: usize,
    shift: Shift,
    layer: Layer,
    /// The touch shell's keyboard (the board's rows and bottom row).
    board: bool,
    address: bool,
    action: Action,
    /// The pad's Menu, for the touch keyboard's next pass.
    menu_due: bool,
    /// The pad's A on a field it rests on, for the touch keyboard's next
    /// pass: the keys open on it ([`Self::press_accept`]).
    accept_due: bool,
    /// The open field's text length at the last pass: a name emptied takes
    /// its capital again ([`FieldKind::capital`]).
    last_len: Option<usize>,
}

impl Keyboard {
    /// **The touch shell's keyboard** when `on`: the board's rows, the
    /// pad starting on G (board 1b, *Pad order*). Off, the desktop's.
    pub fn set_board(&mut self, on: bool) {
        if on != self.board {
            *self = Self {
                board: on,
                ..Self::default()
            };
            if on {
                (self.row, self.column) = (2, 4);
            }
        }
    }

    /// Whether this is the touch shell's keyboard.
    #[must_use]
    pub fn board(&self) -> bool {
        self.board
    }

    #[cfg(test)]
    #[must_use]
    pub fn layer(&self) -> Layer {
        self.layer
    }

    #[cfg(test)]
    #[must_use]
    pub fn shift(&self) -> Shift {
        self.shift
    }

    /// Set the layer, shift and the ADDRESS swap: a still's lever, and a
    /// test's (the swap is the field's on the touch shell).
    pub fn set_state(&mut self, layer: Layer, shift: Shift, address: bool) {
        self.layer = layer;
        self.shift = shift;
        self.address = address;
    }

    /// The pad's Menu on the touch keyboard: the last key, pressed in its
    /// next pass ([`Self::show_touch`]).
    pub fn press_menu(&mut self) {
        self.menu_due = true;
    }

    /// **The pad's A on a field it rests on** (the touch shell): the keys
    /// open on that field in the next pass ([`Self::show_touch`]). The
    /// pad's focus on a field opens nothing by itself (the owner,
    /// 2026-12-05: "Lets make it on A").
    pub fn press_accept(&mut self) {
        self.accept_due = true;
    }

    /// A row's keys, each with the column it starts at and how many it
    /// spans.
    fn row(&self, index: usize) -> Vec<(Key, usize, usize)> {
        let characters = if !self.board {
            CHARACTERS
        } else if self.layer == Layer::Symbols {
            SYMBOLS
        } else {
            LETTERS
        };
        let swap = |c: char| {
            if self.board && self.address && self.layer == Layer::Letters && c == ADDRESS_SWAP.0 {
                ADDRESS_SWAP.1
            } else {
                c
            }
        };
        match characters.get(index) {
            Some(characters) => characters
                .chars()
                .enumerate()
                .map(|(column, c)| (Key::Char(swap(c)), column, 1))
                .collect(),
            None => {
                let bottom: &[(Key, usize)] = if !self.board {
                    &BOTTOM
                } else if self.layer == Layer::Symbols {
                    &SYMBOLS_BOTTOM
                } else {
                    &LETTERS_BOTTOM
                };
                let mut start = 0;
                bottom
                    .iter()
                    .map(|&(key, span)| {
                        let at = start;
                        start += span;
                        (key, at, span)
                    })
                    .collect()
            }
        }
    }

    /// The chosen key.
    #[must_use]
    pub fn key(&self) -> Key {
        self.row(self.row)
            .into_iter()
            .find(|(_, start, span)| (*start..start + span).contains(&self.column))
            .map_or(Key::Done, |(key, _, _)| key)
    }

    /// A key's label: a letter in the case it types, the bottom row's
    /// words, the last key the field's.
    #[must_use]
    pub fn label(&self, key: Key) -> String {
        match key {
            Key::Char(c) if self.shift != Shift::Off => c.to_uppercase().collect(),
            Key::Char(c) => c.to_string(),
            Key::Shift if self.shift == Shift::Caps => "CAPS".to_owned(),
            Key::Shift => "SHIFT".to_owned(),
            Key::Space => "SPACE".to_owned(),
            Key::Delete => "DELETE".to_owned(),
            Key::Done if self.board => self.action.label().to_owned(),
            Key::Done => "DONE".to_owned(),
            Key::Layer if self.layer == Layer::Symbols => "ABC".to_owned(),
            Key::Layer => "?123".to_owned(),
        }
    }

    /// One pad step. Up and down keep the column, so a column of keys lines
    /// up; left and right step key by key and wrap. **Shift is for one
    /// letter**, as a phone's is (the touch keyboard's also holds: CAPS).
    pub fn step(&mut self, step: MenuNav) -> Option<Typed> {
        match step {
            MenuNav::Up => self.row = (self.row + ROWS - 1) % ROWS,
            MenuNav::Down => self.row = (self.row + 1) % ROWS,
            MenuNav::Left | MenuNav::Right => {
                let keys = self.row(self.row);
                let at = keys
                    .iter()
                    .position(|(_, start, span)| (*start..start + span).contains(&self.column))
                    .unwrap_or(0);
                let next = if step == MenuNav::Left {
                    (at + keys.len() - 1) % keys.len()
                } else {
                    (at + 1) % keys.len()
                };
                self.column = keys[next].1;
            }
            MenuNav::Back => return Some(Typed::Delete),
            MenuNav::Menu => return Some(Typed::Done),
            MenuNav::Accept => return self.press(self.key()),
            // The keys up hold the pad: no jump between panels behind them.
            MenuNav::PreviousPanel | MenuNav::NextPanel => {}
            // Nor the Mechlab's buttons (ADR 0302).
            MenuNav::LeftBumper
            | MenuNav::RightBumper
            | MenuNav::West
            | MenuNav::North
            | MenuNav::View => {}
        }
        None
    }

    /// **A key pressed**, by the pad's A or a finger: what it types, or
    /// the change it makes to the keyboard.
    pub fn press(&mut self, key: Key) -> Option<Typed> {
        match key {
            Key::Char(c) => {
                let text = match self.shift {
                    Shift::Off => c.to_string(),
                    Shift::Once => {
                        self.shift = Shift::Off;
                        c.to_uppercase().collect()
                    }
                    Shift::Caps => c.to_uppercase().collect(),
                };
                Some(Typed::Text(text))
            }
            Key::Shift => {
                self.shift = match (self.shift, self.board) {
                    (Shift::Off, _) => Shift::Once,
                    (Shift::Once, true) => Shift::Caps,
                    _ => Shift::Off,
                };
                None
            }
            Key::Layer => {
                self.layer = match self.layer {
                    Layer::Letters => Layer::Symbols,
                    Layer::Symbols => Layer::Letters,
                };
                None
            }
            Key::Space => Some(Typed::Text(" ".to_owned())),
            Key::Delete => Some(Typed::Delete),
            Key::Done => Some(Typed::Done),
        }
    }

    /// Draw the keyboard over everything, along the foot of the screen, or
    /// along its head when `field`, the field it types into, is in the lower
    /// half. It takes no pointer input: a click on it must not take the focus
    /// from the field.
    pub fn draw(&self, context: &egui::Context, field: egui::Rect) {
        self.draw_keys(context, field, None);
    }
    pub fn draw_keys(
        &self,
        context: &egui::Context,
        field: egui::Rect,
        mut keys: Option<&mut Vec<(egui::Rect, Key)>>,
    ) {
        use mercs_shell::theme::{palette, type_ramp};
        let colour = |c: mercs_shell::theme::Colour| {
            egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
        };
        let font = crate::ui::font_id(&type_ramp::BUTTON);
        let small = crate::ui::font_id(&type_ramp::LIST_SUB);
        let unit = 64.0;
        let gap = 6.0;
        let size = egui::vec2(
            unit * WIDTH as f32 + gap * (WIDTH - 1) as f32,
            unit * ROWS as f32 + gap * (ROWS - 1) as f32 + 28.0,
        );
        let low = field.center().y > context.screen_rect().center().y;
        let (align, offset) = if low {
            (egui::Align2::CENTER_TOP, 24.0)
        } else {
            (egui::Align2::CENTER_BOTTOM, -24.0)
        };
        egui::Area::new(egui::Id::new("on-screen-keyboard"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .anchor(align, egui::vec2(0.0, offset))
            .show(context, |ui| {
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect.expand(12.0), 0.0, colour(palette::PANEL_READ));
                painter.rect_stroke(
                    rect.expand(12.0),
                    0.0,
                    egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)),
                    egui::StrokeKind::Inside,
                );
                let chosen = (self.row, self.key());
                for index in 0..ROWS {
                    for (key, start, span) in self.row(index) {
                        let min = rect.min
                            + egui::vec2(start as f32 * (unit + gap), index as f32 * (unit + gap));
                        let width = span as f32 * unit + (span - 1) as f32 * gap;
                        let cell = egui::Rect::from_min_size(min, egui::vec2(width, unit));
                        if let Some(keys) = keys.as_mut() {
                            keys.push((cell, key));
                        }
                        let on = chosen == (index, key);
                        let lit = on || (key == Key::Shift && self.shift != Shift::Off);
                        let (fill, ink, stroke) = if on {
                            (palette::AMBER, palette::ON_AMBER, palette::AMBER)
                        } else if lit {
                            (palette::ROW_SELECTED, palette::AMBER, palette::AMBER)
                        } else {
                            (palette::ROW, palette::TEXT, palette::STROKE_CONTROL)
                        };
                        painter.rect_filled(cell, 0.0, colour(fill));
                        painter.rect_stroke(
                            cell,
                            0.0,
                            egui::Stroke::new(if on { 2.0 } else { 1.0 }, colour(stroke)),
                            egui::StrokeKind::Inside,
                        );
                        painter.text(
                            cell.center(),
                            egui::Align2::CENTER_CENTER,
                            self.label(key),
                            font.clone(),
                            colour(ink),
                        );
                    }
                }
                painter.text(
                    egui::pos2(rect.center().x, rect.max.y - 10.0),
                    egui::Align2::CENTER_CENTER,
                    if keys.is_some() {
                        "Point and press trigger to type"
                    } else {
                        "A types   B deletes, and closes an empty field   Menu: done"
                    },
                    small,
                    colour(palette::TEXT_MUTED),
                );
            });
    }
}

// ------------------------------------------------------ the touch keyboard

/// A field offered to the touch keyboard this pass ([`offer`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    pub id: egui::Id,
    pub label: String,
    pub text: String,
    pub secret: bool,
    /// The variant's strip: a chat's last lines.
    pub strip: Vec<String>,
}

/// The fields offered, by pass.
const OFFERED: &str = "osk-offered";
/// The field the touch keyboard is open on.
const TARGET: &str = "osk-target";

/// The field the keys are open on, and whether its cursor still goes to
/// the text's end (a field just opened).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Target {
    id: egui::Id,
    fresh: bool,
}

/// **A text field offers itself to the touch keyboard**, each pass it is
/// drawn: its widget (`response`, the text edit's), its label (which names
/// its [`FieldKind`]), its text and whether that is masked. A tap on it
/// opens the keys. Nothing off the touch shell.
pub fn offer(
    context: &egui::Context,
    response: &egui::Response,
    label: &str,
    text: &str,
    secret: bool,
) {
    offer_with(context, response, label, text, secret, Vec::new());
}

/// [`offer`], with the variant's strip (a chat's last lines).
pub fn offer_with(
    context: &egui::Context,
    response: &egui::Response,
    label: &str,
    text: &str,
    secret: bool,
    strip: Vec<String>,
) {
    // Whether the field is empty, kept on every host: the pad's B on an
    // empty field puts the keys away ([`field_empty`]).
    let empty = text.is_empty();
    context.data_mut(|d| {
        d.get_temp_mut_or_default::<std::collections::HashMap<egui::Id, bool>>(egui::Id::new(
            EMPTY,
        ))
        .insert(response.id, empty);
    });
    if !kit::fitted(context) {
        return;
    }
    let pass = context.cumulative_pass_nr();
    let offered = Offered {
        id: response.id,
        label: label.to_owned(),
        text: text.to_owned(),
        secret,
        strip,
    };
    context.data_mut(|d| {
        let list = d.get_temp_mut_or_default::<(u64, Vec<Offered>)>(egui::Id::new(OFFERED));
        if list.0 != pass {
            *list = (pass, Vec::new());
        }
        list.1.retain(|o| o.id != offered.id);
        list.1.push(offered);
    });
    if response.clicked() {
        // **A finger's tap: the phone's own keyboard** where there is one
        // (ADR 0316); otherwise, and for a click that is not a pointer's,
        // the game's own keys. The pad's A never clicks a field: it opens
        // these keys by `Keyboard::press_accept`.
        let finger = response.clicked_by(egui::PointerButton::Primary);
        if !(finger && crate::osk_system::ask(context, response.id, false)) {
            open(context, response.id);
        }
    }
}

/// The fields' emptiness, by id, as each was last drawn ([`offer_with`]).
const EMPTY: &str = "osk-empty";

/// **Whether the field `id` was empty** when it was last drawn; `None` for
/// a field that does not offer itself.
#[must_use]
pub fn field_empty(context: &egui::Context, id: egui::Id) -> Option<bool> {
    context.data(|d| {
        d.get_temp::<std::collections::HashMap<egui::Id, bool>>(egui::Id::new(EMPTY))
            .and_then(|fields| fields.get(&id).copied())
    })
}

/// The field the desktop's keys are open on.
const DESK: &str = "osk-desk";

/// **The desktop's keys are open on `id`** (the pad's A on a field it
/// rests on), or, with `None`, put away. Until then the pad's steps move
/// on from a field as from any control (the touch shell's rule, the owner,
/// 2026-12-05: "Lets make it on A").
pub fn set_desk(context: &egui::Context, id: Option<egui::Id>) {
    context.data_mut(|d| d.insert_temp(egui::Id::new(DESK), id));
}

/// **Whether the desktop's keys are open** on the field that has the
/// focus.
#[must_use]
pub fn desk_open(context: &egui::Context) -> bool {
    let open = context
        .data(|d| d.get_temp::<Option<egui::Id>>(egui::Id::new(DESK)))
        .flatten();
    open.is_some() && open == context.memory(egui::Memory::focused)
}

/// Open the keys on the field `id` (a tap on it, a still's lever).
pub fn open(context: &egui::Context, id: egui::Id) {
    context.memory_mut(|m| m.request_focus(id));
    set_target(context, Some(Target { id, fresh: true }));
}

/// **Open the keys on the field `id` on their figures** (board 4, decision
/// 8: a stepper's value typed): the symbols layer, whose top row is the
/// figures and whose last has the point.
pub fn open_numbers(context: &egui::Context, id: egui::Id) {
    // A finger's tap on a stepper's value: the phone's own keyboard, on
    // its figures, where there is one (ADR 0316).
    if crate::osk_system::ask(context, id, true) {
        return;
    }
    open(context, id);
    context.data_mut(|d| d.insert_temp(egui::Id::new(NUMBERS), Some(id)));
}

/// The context key of a field opened on the figures ([`open_numbers`]).
const NUMBERS: &str = "osk-numbers";

/// Open the keys on the field labelled `label` offered this pass: a
/// still's lever. Whether there was one.
pub fn open_labelled(context: &egui::Context, label: &str) -> bool {
    let found = offered(context)
        .into_iter()
        .find(|o| o.label.eq_ignore_ascii_case(label));
    if let Some(field) = &found {
        open(context, field.id);
    }
    found.is_some()
}

/// Close the touch keyboard (a still's lever): the field keeps its text.
pub fn close(context: &egui::Context) {
    if is_open(context) {
        set_target(context, None);
    }
}

/// Whether the touch keyboard is open.
#[must_use]
pub fn is_open(context: &egui::Context) -> bool {
    target(context).is_some()
}

fn target(context: &egui::Context) -> Option<Target> {
    context
        .data(|d| d.get_temp::<Option<Target>>(egui::Id::new(TARGET)))
        .flatten()
}

fn set_target(context: &egui::Context, target: Option<Target>) {
    context.data_mut(|d| d.insert_temp(egui::Id::new(TARGET), target));
}

/// The fields offered this pass.
fn offered(context: &egui::Context) -> Vec<Offered> {
    let pass = context.cumulative_pass_nr();
    context
        .data(|d| d.get_temp::<(u64, Vec<Offered>)>(egui::Id::new(OFFERED)))
        .filter(|(at, _)| *at == pass)
        .map(|(_, list)| list)
        .unwrap_or_default()
}

/// The board's measures (units of the fit frame).
mod board {
    /// The field line and CLOSE.
    pub const FIELD: [f32; 4] = [24.0, 16.0, 788.0, 48.0];
    pub const CLOSE: [f32; 4] = [820.0, 16.0, 116.0, 48.0];
    /// The context line's top, and the strip's.
    pub const CONTEXT_TOP: f32 = 70.0;
    pub const STRIP_TOP: f32 = 96.0;
    /// The keys' panel's top, the first row's, the keys' size and pitch.
    pub const PANEL_TOP: f32 = 148.0;
    pub const KEYS_TOP: f32 = 152.0;
    pub const KEY: [f32; 2] = [84.0, 48.0];
    pub const PITCH: [f32; 2] = [92.0, 56.0];
    pub const LEFT: f32 = 24.0;
}

/// A key's look (the board's canvas): its fill, stroke and ink.
fn key_look(key: Key, keyboard: &Keyboard, pressed: bool) -> kit::Look {
    use mercs_shell::theme::palette;
    let white = |a: f32| egui::Color32::from_white_alpha((a * 255.0).round() as u8);
    if pressed {
        return kit::Look {
            fill: kit::colour(palette::AMBER_DIM),
            stroke: kit::colour(palette::AMBER_DIM),
            ink: kit::colour(palette::ON_AMBER),
        };
    }
    match key {
        Key::Char(_) => kit::Look {
            fill: white(0.08),
            stroke: white(0.20),
            ink: kit::colour(palette::TEXT),
        },
        Key::Done => kit::Look {
            fill: kit::colour(palette::AMBER),
            stroke: kit::colour(palette::AMBER),
            ink: kit::colour(palette::ON_AMBER),
        },
        Key::Shift if keyboard.shift != Shift::Off => kit::Look {
            fill: kit::colour(palette::ROW_SELECTED),
            stroke: kit::colour(palette::AMBER),
            ink: kit::colour(palette::AMBER),
        },
        _ => kit::Look {
            fill: white(0.04),
            stroke: white(0.20),
            ink: kit::colour(palette::TEXT_BODY),
        },
    }
}

impl Keyboard {
    /// **The touch keyboard's pass** (after the page's, so the fields have
    /// offered themselves): keep it on its field, draw it over the screen
    /// if open, and take the presses. `pad` is whether the pad drives (its
    /// ring and hints; A on a field the pad rests on opens the keys). What it
    /// typed goes to the host for the next run. Nothing off the touch
    /// shell.
    pub fn show_touch(&mut self, context: &egui::Context, pad: bool) -> Vec<Out> {
        let mut out = Vec::new();
        if !kit::fitted(context) {
            return out;
        }
        let offered = offered(context);
        // **The phone's own keyboard first** (ADR 0316): while it has a
        // field these keys stay down; where it could not be had they open
        // on the field instead, on the figures for a stepper's value.
        let system = crate::osk_system::pass(context, &offered);
        out.extend(system.out);
        if let Some((id, numbers)) = system.fallback {
            open(context, id);
            if numbers {
                context.data_mut(|d| d.insert_temp(egui::Id::new(NUMBERS), Some(id)));
            }
        } else if crate::osk_system::active(context) {
            self.menu_due = false;
            self.accept_due = false;
            self.last_len = None;
            set_target(context, None);
            return out;
        }
        let offered_id = |id: egui::Id| offered.iter().find(|o| o.id == id);
        let mut target = target(context);
        let focused = context.memory(egui::Memory::focused);
        let accept = std::mem::take(&mut self.accept_due);
        if context.input(|i| i.key_pressed(egui::Key::Escape)) {
            // BACK (Android's, or Escape): the keys go, the text kept.
            target = None;
        } else if let Some(field) = focused.filter(|id| offered_id(*id).is_some()) {
            // NEXT moved the focus to another field, or the pad's A asked
            // for the keys on the field it rests on.
            if (accept || target.is_some()) && target.map(|t| t.id) != Some(field) {
                target = Some(Target {
                    id: field,
                    fresh: true,
                });
            }
        } else if let Some(open) = target {
            let handed_back =
                context.input(|i| i.pointer.any_pressed() || i.key_pressed(egui::Key::Enter));
            if offered_id(open.id).is_none() {
                // The page went (BACK, another page): the keys with it.
                target = None;
            } else if handed_back {
                // A press on a key, or SEND's Enter, took the field's
                // focus in the toolkit: it goes back.
                context.memory_mut(|m| m.request_focus(open.id));
            } else {
                target = None;
            }
        }
        // A field just opened: its cursor at the text's end, where the
        // field line shows it.
        let opened = target.is_some_and(|t| t.fresh);
        let numbers = context
            .data_mut(|d| d.remove_temp::<Option<egui::Id>>(egui::Id::new(NUMBERS)))
            .flatten();
        if opened && numbers.is_some() && numbers == target.map(|t| t.id) {
            self.layer = Layer::Symbols;
            self.shift = Shift::Off;
        }
        if let Some(open) = target.as_mut().filter(|t| t.fresh) {
            open.fresh = false;
            if let (Some(field), Some(mut state)) = (
                offered_id(open.id),
                egui::TextEdit::load_state(context, open.id),
            ) {
                let end = egui::text::CCursor::new(field.text.chars().count());
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(end)));
                state.store(context, open.id);
            }
        }
        let Some(open) = target else {
            self.menu_due = false;
            self.last_len = None;
            set_target(context, None);
            return out;
        };
        let Some(field) = offered_id(open.id).cloned() else {
            set_target(context, None);
            return out;
        };
        let kind = kind_of(&field.label);
        let next = kind
            .next
            .and_then(|label| offered.iter().find(|o| o.label.eq_ignore_ascii_case(label)))
            .map(|o| o.id);
        self.address = kind.variant == Variant::Address;
        // **A name's first letter a capital**: SHIFT for one letter when the
        // keys open on it empty, or when it has just been emptied; turned
        // off, the player's small letter stands.
        let length = field.text.chars().count();
        let emptied = length == 0 && (opened || self.last_len.is_some_and(|before| before > 0));
        if kind.capital && emptied && self.layer == Layer::Letters {
            self.shift = Shift::Once;
        }
        self.last_len = Some(length);
        self.action = match kind.action {
            Action::Next if next.is_none() => Action::Done,
            action => action,
        };
        let mut target = Some(open);
        let mut last = std::mem::take(&mut self.menu_due);
        let mut close = false;
        let frame = kit::Frame::of(context);
        let screen = frame.screen;
        egui::Area::new(egui::Id::new("touch-keyboard"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .show(context, |ui| {
                ui.set_min_size(screen.size());
                // The page under it takes no press while the keys are up.
                let _ = ui.interact(
                    screen,
                    egui::Id::new("touch-keyboard-backdrop"),
                    egui::Sense::CLICK,
                );
                let painter = ui.painter().clone();
                paint_backdrop(&painter, screen);
                let label = if kind.shown.is_empty() {
                    field.label.to_uppercase()
                } else {
                    kind.shown.to_owned()
                };
                let place = |[x, y, w, h]: [f32; 4]| frame.rect(x, y, w, h);
                paint_field_line(
                    &painter,
                    place(board::FIELD),
                    &label,
                    &field.text,
                    field.secret,
                );
                let close_rect = place(board::CLOSE);
                let close_response = ui.interact(
                    close_rect,
                    egui::Id::new("touch-keyboard-close"),
                    egui::Sense::CLICK,
                );
                kit::paint_button(
                    &painter,
                    close_rect,
                    "CLOSE",
                    kit::Kind::Glass,
                    if close_response.is_pointer_button_down_on() {
                        kit::State::Pressed
                    } else {
                        kit::State::Rest
                    },
                );
                close |= close_response.clicked();
                paint_context_line(&painter, &frame, kind.context, pad.then_some(self.action));
                if kind.variant == Variant::Chat {
                    paint_chat_strip(&painter, &frame, &field.strip);
                } else if kind.variant == Variant::Search && kind.label == "Find Mech" {
                    for (i, line) in field.strip.iter().take(3).enumerate() {
                        let rect =
                            frame.rect(board::LEFT + i as f32 * 304., board::STRIP_TOP, 296., 48.);
                        let r = ui.interact(rect, field.id.with(("match", i)), egui::Sense::CLICK);
                        painter.rect_filled(rect, 2., egui::Color32::from_black_alpha(180));
                        let text = kit::text(
                            &painter,
                            line,
                            kit::size::BODY,
                            kit::Face::Body,
                            0.,
                            Some(280.),
                        );
                        painter.with_clip_rect(rect).galley(
                            rect.left_center() + egui::vec2(8., -text.size().y / 2.),
                            text,
                            kit::colour(mercs_shell::theme::palette::AMBER),
                        );
                        if r.clicked() {
                            context.data_mut(|d| d.insert_temp(field.id.with("suggestion"), i));
                            close = true;
                        }
                    }
                }
                // The keys' panel, flush to the bottom.
                let panel_top = frame.bottom_rect(0.0, board::PANEL_TOP, 0.0, 0.0).top();
                let panel = egui::Rect::from_min_max(
                    egui::pos2(screen.left(), panel_top),
                    screen.right_bottom(),
                );
                painter.rect_filled(panel, 0.0, egui::Color32::from_black_alpha(217));
                painter.rect_filled(
                    egui::Rect::from_min_size(panel.min, egui::vec2(panel.width(), 1.0)),
                    0.0,
                    egui::Color32::from_white_alpha(36),
                );
                let before = *self;
                let chosen = (before.row, before.key());
                let mut tapped = None;
                for index in 0..ROWS {
                    for (key, start, span) in before.row(index) {
                        let rect = key_rect(&frame, index, start, span);
                        let response = ui.interact(
                            rect,
                            egui::Id::new(("touch-key", index, start)),
                            egui::Sense::CLICK,
                        );
                        let look = key_look(key, &before, response.is_pointer_button_down_on());
                        painter.rect_filled(rect, 0.0, look.fill);
                        painter.rect_stroke(
                            rect,
                            0.0,
                            egui::Stroke::new(1.0, look.stroke),
                            egui::StrokeKind::Inside,
                        );
                        let (size, face, tracking) = match key {
                            Key::Char(_) => (20.0, kit::Face::CondensedLight, 0.0),
                            _ => (15.0, kit::Face::Condensed, 0.08),
                        };
                        let galley =
                            kit::text(&painter, &before.label(key), size, face, tracking, None);
                        painter.galley(rect.center() - galley.size() * 0.5, galley, look.ink);
                        if pad && chosen == (index, key) {
                            kit::ring(&painter, rect, kit::Ring::Outside);
                        }
                        if response.clicked() {
                            tapped = Some((key, index, start));
                        }
                    }
                }
                if let Some((key, index, start)) = tapped {
                    // The pad starts where the finger last typed.
                    (self.row, self.column) = (index, start);
                    match self.press(key) {
                        Some(Typed::Text(text)) => out.push(Out::Text(text)),
                        Some(Typed::Delete) => out.push(Out::Key(egui::Key::Backspace)),
                        Some(Typed::Done) => last = true,
                        None => {}
                    }
                    context.request_repaint();
                }
            });
        if last {
            match self.action {
                Action::Next => {
                    if let Some(id) = next {
                        context.memory_mut(|m| m.request_focus(id));
                        target = Some(Target { id, fresh: true });
                        self.shift = Shift::Off;
                        self.layer = Layer::Letters;
                    }
                }
                Action::Done => close = true,
                Action::Send => out.push(Out::Key(egui::Key::Enter)),
            }
            context.request_repaint();
        }
        if close {
            context.memory_mut(|m| m.surrender_focus(open.id));
            target = None;
            context.request_repaint();
        }
        set_target(context, target);
        out
    }
}

/// A key's rect: row `index`, from column `start`, `span` columns wide.
fn key_rect(frame: &kit::Frame, index: usize, start: usize, span: usize) -> egui::Rect {
    let [w, h] = board::KEY;
    let [across, down] = board::PITCH;
    let width = span as f32 * w + (span as f32 - 1.0) * (across - w);
    frame.bottom_rect(
        board::LEFT + start as f32 * across,
        board::KEYS_TOP + index as f32 * down,
        width,
        h,
    )
}

/// The screen behind the keys: the form gives way (board 1b, decision 4).
fn paint_backdrop(painter: &egui::Painter, screen: egui::Rect) {
    let top = egui::Color32::from_rgb(0x07, 0x06, 0x05);
    let bottom = egui::Color32::from_rgb(0x02, 0x02, 0x03);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(screen.left_top(), top);
    mesh.colored_vertex(screen.right_top(), top);
    mesh.colored_vertex(screen.right_bottom(), bottom);
    mesh.colored_vertex(screen.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// **The field line**: the label inside the box over the text (dots for a
/// masked field, .2em apart), the caret at the end; the text's end kept
/// in view.
fn paint_field_line(
    painter: &egui::Painter,
    rect: egui::Rect,
    label: &str,
    text: &str,
    secret: bool,
) {
    use mercs_shell::theme::palette;
    painter.rect_filled(rect, 0.0, kit::colour(palette::FIELD_BLACK));
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, kit::colour(palette::AMBER)),
        egui::StrokeKind::Inside,
    );
    let label = kit::text(
        painter,
        label,
        kit::size::LABEL,
        kit::Face::CondensedLight,
        0.12,
        None,
    );
    painter.galley(
        rect.min + egui::vec2(12.0, 4.0),
        label,
        kit::colour(palette::AMBER_DIM),
    );
    let (shown, tracking) = if secret {
        ("\u{2022}".repeat(text.chars().count()), 0.2)
    } else {
        (text.to_owned(), 0.0)
    };
    let value = kit::text(painter, &shown, 16.0, kit::Face::Body, tracking, None);
    let room = rect.width() - 24.0 - 4.0;
    let left = rect.left() + 12.0 - (value.size().x - room).max(0.0);
    let top = rect.top() + 4.0 + 15.0;
    let clip = painter.with_clip_rect(rect.shrink(1.0));
    let width = value.size().x;
    clip.galley(
        egui::pos2(left, top),
        value,
        kit::colour(palette::TEXT_TITLE),
    );
    clip.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(left + width + 2.0, top + 2.0),
            egui::vec2(2.0, 18.0),
        ),
        0.0,
        kit::colour(palette::AMBER),
    );
}

/// **The context line** (14 body): the page, the field's purpose, the next
/// field; and with the pad, its three buttons at the right.
fn paint_context_line(
    painter: &egui::Painter,
    frame: &kit::Frame,
    context: &str,
    pad: Option<Action>,
) {
    use mercs_shell::theme::palette;
    let at = frame.at(board::LEFT, board::CONTEXT_TOP);
    let line = kit::text(
        painter,
        context,
        kit::size::BODY,
        kit::Face::Body,
        0.0,
        Some(700.0),
    );
    painter.galley(at, line, kit::colour(palette::TEXT_BODY));
    let Some(action) = pad else {
        return;
    };
    let mut right = frame.at(crate::ui::touch::FRAME.x - board::LEFT, 0.0).x;
    let y = at.y + 10.0;
    for (badge, colour, word) in [
        ("MENU", palette::TEXT_BODY, action.label()),
        ("B", palette::MONEY_NEG, "DELETE"),
        ("A", palette::MONEY_POS, "TYPE"),
    ] {
        let word = kit::text(painter, word, 14.0, kit::Face::CondensedLight, 0.1, None);
        right -= word.size().x;
        painter.galley(
            egui::pos2(right, y - word.size().y * 0.5),
            word,
            kit::colour(palette::TEXT_BODY),
        );
        let glyph = kit::text(painter, badge, 12.0, kit::Face::Condensed, 0.0, None);
        let width = (glyph.size().x + 12.0).max(20.0);
        right -= 6.0 + width;
        let pill = egui::Rect::from_min_size(egui::pos2(right, y - 10.0), egui::vec2(width, 20.0));
        painter.rect_filled(pill, 10.0, kit::colour(colour));
        painter.galley(
            pill.center() - glyph.size() * 0.5,
            glyph,
            egui::Color32::BLACK,
        );
        right -= 14.0;
    }
}

/// The CHAT variant's strip: the chat's last two lines.
fn paint_chat_strip(painter: &egui::Painter, frame: &kit::Frame, lines: &[String]) {
    use mercs_shell::theme::palette;
    let mut at = frame.at(board::LEFT, board::STRIP_TOP);
    for line in lines.iter().rev().take(2).rev() {
        let galley = kit::text(
            painter,
            line,
            kit::size::BODY,
            kit::Face::Body,
            0.0,
            Some(912.0),
        );
        let height = galley.size().y.max(kit::size::BODY_LINE);
        painter.galley(at, galley, kit::colour(palette::TEXT_MUTED));
        at.y += height + 4.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(keyboard: &mut Keyboard, steps: &[MenuNav]) -> Vec<Typed> {
        steps
            .iter()
            .filter_map(|step| keyboard.step(*step))
            .collect()
    }

    #[test]
    fn it_opens_on_the_one_and_types_a_capital_then_small_letters() {
        use MenuNav::*;
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.key(), Key::Char('1'));
        // Down to the bottom row, shift; up to `z`'s row, right to `x`.
        let out = typed(&mut keyboard, &[Up, Accept, Up, Right, Accept, Accept]);
        assert_eq!(out, [Typed::Text("X".into()), Typed::Text("x".into())]);
    }

    #[test]
    fn the_columns_line_up_through_the_wide_keys_and_wrap() {
        use MenuNav::*;
        let mut keyboard = Keyboard::default();
        for _ in 0..4 {
            keyboard.step(Right);
        }
        assert_eq!(keyboard.key(), Key::Char('5'));
        keyboard.step(Up);
        assert_eq!(keyboard.key(), Key::Space, "column 4 is under the space");
        keyboard.step(Right);
        assert_eq!(keyboard.key(), Key::Delete);
        keyboard.step(Up);
        assert_eq!(keyboard.key(), Key::Char('m'), "column 6");
        keyboard.step(Left);
        keyboard.step(Down);
        keyboard.step(Right);
        keyboard.step(Right);
        keyboard.step(Right);
        assert_eq!(keyboard.key(), Key::Shift, "the row wraps");
    }

    #[test]
    fn b_deletes_menu_finishes_and_the_bottom_row_does_what_it_says() {
        use MenuNav::*;
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.step(Back), Some(Typed::Delete));
        assert_eq!(keyboard.step(Menu), Some(Typed::Done));
        keyboard.step(Up);
        keyboard.step(Right);
        assert_eq!(keyboard.step(Accept), Some(Typed::Text(" ".into())));
        keyboard.step(Right);
        assert_eq!(keyboard.step(Accept), Some(Typed::Delete));
        keyboard.step(Right);
        assert_eq!(keyboard.step(Accept), Some(Typed::Done));
    }

    /// The desktop keyboard's shift is for one letter and never holds:
    /// its second press puts it off (no CAPS off the touch shell).
    #[test]
    fn the_desktop_shift_has_no_caps() {
        let mut keyboard = Keyboard::default();
        keyboard.press(Key::Shift);
        assert_eq!(keyboard.shift(), Shift::Once);
        keyboard.press(Key::Shift);
        assert_eq!(keyboard.shift(), Shift::Off);
        assert_eq!(keyboard.label(Key::Done), "DONE");
    }

    fn board_keyboard() -> Keyboard {
        let mut keyboard = Keyboard::default();
        keyboard.set_board(true);
        keyboard
    }

    /// **The touch keyboard's rows are the board's**: the letters' bottom
    /// row `?123`, SHIFT, SPACE, DELETE and the last key spanning 1, 2, 4,
    /// 2, 1; the symbols' `ABC`, SPACE, DELETE, the last key at 1, 6, 2, 1;
    /// every row ten columns; the pad starts on G.
    #[test]
    fn the_touch_layers_are_the_boards() {
        let mut keyboard = board_keyboard();
        assert_eq!(keyboard.key(), Key::Char('g'), "the pad starts on G");
        let spans = |k: &Keyboard| -> Vec<(Key, usize)> {
            k.row(4)
                .into_iter()
                .map(|(key, _, span)| (key, span))
                .collect()
        };
        assert_eq!(
            spans(&keyboard),
            [
                (Key::Layer, 1),
                (Key::Shift, 2),
                (Key::Space, 4),
                (Key::Delete, 2),
                (Key::Done, 1)
            ]
        );
        assert_eq!(keyboard.label(Key::Layer), "?123");
        keyboard.press(Key::Layer);
        assert_eq!(keyboard.layer(), Layer::Symbols);
        assert_eq!(keyboard.label(Key::Layer), "ABC");
        assert_eq!(
            spans(&keyboard),
            [
                (Key::Layer, 1),
                (Key::Space, 6),
                (Key::Delete, 2),
                (Key::Done, 1)
            ]
        );
        for layer in [Layer::Letters, Layer::Symbols] {
            keyboard.set_state(layer, Shift::Off, false);
            for index in 0..ROWS {
                let row = keyboard.row(index);
                let columns: usize = row.iter().map(|(_, _, span)| span).sum();
                assert_eq!(columns, WIDTH, "{layer:?} row {index}");
            }
        }
        // The symbols carry what the fields need: an address's, a
        // callsign's and a password's.
        keyboard.set_state(Layer::Symbols, Shift::Off, false);
        let symbols: String = (0..4)
            .flat_map(|index| keyboard.row(index))
            .filter_map(|(key, _, _)| match key {
                Key::Char(c) => Some(c),
                _ => None,
            })
            .collect();
        for c in "@:/_.,-'#&+()!?;\"*%=$~<>[]^`\\|".chars() {
            assert!(symbols.contains(c), "{c} is on the symbols");
        }
    }

    /// **SHIFT cycles off, once, CAPS**: once types one capital and goes
    /// off; CAPS holds; a third press puts it off; the label says CAPS.
    #[test]
    fn the_touch_shift_cycles_off_once_caps() {
        let mut keyboard = board_keyboard();
        let a = Key::Char('a');
        assert_eq!(keyboard.press(a), Some(Typed::Text("a".into())));
        keyboard.press(Key::Shift);
        assert_eq!(keyboard.shift(), Shift::Once);
        assert_eq!(keyboard.label(a), "A");
        assert_eq!(keyboard.press(a), Some(Typed::Text("A".into())));
        assert_eq!(keyboard.press(a), Some(Typed::Text("a".into())));
        keyboard.press(Key::Shift);
        keyboard.press(Key::Shift);
        assert_eq!(keyboard.shift(), Shift::Caps);
        assert_eq!(keyboard.label(Key::Shift), "CAPS");
        assert_eq!(keyboard.press(a), Some(Typed::Text("A".into())));
        assert_eq!(keyboard.press(a), Some(Typed::Text("A".into())));
        keyboard.press(Key::Shift);
        assert_eq!(keyboard.shift(), Shift::Off);
        // A symbol is the same either way.
        keyboard.press(Key::Shift);
        assert_eq!(
            keyboard.press(Key::Char('-')),
            Some(Typed::Text("-".into()))
        );
    }

    /// **The ADDRESS variant**: `'` is `:` on the letters, so `host:port`
    /// needs no change of layer; elsewhere `'` stays.
    #[test]
    fn the_address_variant_puts_a_colon_on_the_letters() {
        let mut keyboard = board_keyboard();
        let row = |k: &Keyboard| k.row(2).into_iter().map(|(key, _, _)| key).next_back();
        assert_eq!(row(&keyboard), Some(Key::Char('\'')));
        keyboard.set_state(Layer::Letters, Shift::Off, true);
        assert_eq!(row(&keyboard), Some(Key::Char(':')));
        keyboard.press(Key::Layer);
        assert_eq!(
            row(&keyboard),
            Some(Key::Char('~')),
            "the symbols keep theirs"
        );
        // The desktop keyboard has no swap.
        let mut desktop = Keyboard::default();
        desktop.set_state(Layer::Letters, Shift::Off, true);
        assert_eq!(row(&desktop), Some(Key::Char('\'')));
    }

    /// **Board 5's fields**: the new career's two, the saves' slot name,
    /// the multiplayer callsign, address and password, the chat lines, the
    /// searches and the profile name, each with its last key; NEXT names a
    /// field that is in the table.
    #[test]
    fn every_field_has_its_context() {
        let company = kind_of("Company name");
        assert_eq!(
            (company.action, company.next),
            (Action::Next, Some("Commander"))
        );
        assert!(company.context.contains("1 of 2"));
        assert_eq!(kind_of("Commander").action, Action::Done);
        assert_eq!(kind_of("Slot name").action, Action::Done);
        assert_eq!(kind_of("Callsign").next, Some("Password"));
        assert_eq!(kind_of("Direct connect").variant, Variant::Address);
        assert_eq!(kind_of("Say to the lance").action, Action::Send);
        assert_eq!(kind_of("Search stock").variant, Variant::Search);
        assert_eq!(kind_of("Profile name").shown, "PROFILE NAME");
        let unknown = kind_of("File");
        assert_eq!(
            (unknown.action, unknown.variant),
            (Action::Done, Variant::Field)
        );
        for kind in FIELDS {
            assert!(
                !kind.shown.is_empty() && !kind.context.is_empty(),
                "{kind:?}"
            );
            if let Some(next) = kind.next {
                assert_eq!(kind.action, Action::Next);
                assert_eq!(kind_of(next).label, next, "{next}");
            }
        }
    }

    /// The two fields of a form, as the new career's: offered to the
    /// touch keyboard by their labels.
    struct Form {
        company: String,
        commander: String,
        company_rect: egui::Rect,
        company_id: egui::Id,
    }

    impl Default for Form {
        fn default() -> Self {
            Self {
                company: String::new(),
                commander: String::new(),
                company_rect: egui::Rect::NOTHING,
                company_id: egui::Id::NULL,
            }
        }
    }

    /// One pass of a page holding the form's two fields and the touch
    /// keyboard over it; what the keyboard typed goes to the host.
    fn pass(
        host: &mut crate::ui::UiHost,
        form: &mut Form,
        keys: &mut Keyboard,
        events: Vec<egui::Event>,
    ) -> Option<egui::Id> {
        host.push_events(events);
        let mut out = Vec::new();
        let _ = host.run((2772, 1272), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                ui.add_space(120.0);
                let company = ui.add(egui::TextEdit::singleline(&mut form.company).id_salt("co"));
                offer(context, &company, "Company name", &form.company, false);
                form.company_rect = company.rect;
                form.company_id = company.id;
                let commander =
                    ui.add(egui::TextEdit::singleline(&mut form.commander).id_salt("cmd"));
                offer(context, &commander, "Commander", &form.commander, false);
            });
            out = keys.show_touch(context, false);
        });
        for typed in out {
            match typed {
                Out::Text(text) => host.push_text(&text),
                Out::Key(key) => host.push_key(key),
                Out::Replace(text) => {
                    for event in crate::osk_system::replacement(&text) {
                        host.push_event(event);
                    }
                }
            }
        }
        host.context().memory(egui::Memory::focused)
    }

    /// A finger down at `at`, then up: two passes, and a third for what
    /// the keyboard typed to reach the field.
    fn tap(host: &mut crate::ui::UiHost, form: &mut Form, keys: &mut Keyboard, at: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        pass(
            host,
            form,
            keys,
            vec![egui::Event::PointerMoved(at), button(true)],
        );
        pass(
            host,
            form,
            keys,
            vec![button(false), egui::Event::PointerGone],
        );
        pass(host, form, keys, Vec::new());
    }

    /// Where a key of this keyboard is on the host's screen.
    fn key_at(host: &crate::ui::UiHost, keys: &Keyboard, wanted: Key) -> egui::Pos2 {
        let frame = kit::Frame::of(host.context());
        (0..ROWS)
            .flat_map(|index| keys.row(index).into_iter().map(move |k| (index, k)))
            .find(|(_, (key, _, _))| *key == wanted)
            .map(|(index, (_, start, span))| key_rect(&frame, index, start, span).center())
            .expect("the key is on the keyboard")
    }

    /// **A name typed by a finger reaches the field**: arriving focused
    /// opens nothing; a tap on COMPANY NAME opens the keys with SHIFT set
    /// for its first letter (a name's capital); letters type "Grey" into
    /// the field, the field keeping its focus through every press; NEXT
    /// moves to COMMANDER with the keys up and its capital; DONE puts them
    /// down, the text kept and the field let go.
    #[test]
    fn a_name_typed_by_a_finger_reaches_the_field() {
        let mut host = kit::test_host(1080.0, 3.0);
        let mut form = Form::default();
        let mut keys = Keyboard::default();
        keys.set_board(true);
        pass(&mut host, &mut form, &mut keys, Vec::new());
        pass(&mut host, &mut form, &mut keys, Vec::new());
        // Focused on arrival (as New career's name is): no keys.
        let company = form.company_id;
        host.context().memory_mut(|m| m.request_focus(company));
        pass(&mut host, &mut form, &mut keys, Vec::new());
        assert_eq!(host.context().memory(egui::Memory::focused), Some(company));
        assert!(!is_open(host.context()), "focus alone opens no keys");
        let at = form.company_rect.center();
        tap(&mut host, &mut form, &mut keys, at);
        assert!(is_open(host.context()), "a tap on the field opens the keys");
        let field = host.context().memory(egui::Memory::focused);
        assert_eq!(field, Some(company));
        assert_eq!(keys.shift(), Shift::Once, "a name opens on its capital");
        for c in ['g', 'r', 'e', 'y'] {
            let at = key_at(&host, &keys, Key::Char(c));
            tap(&mut host, &mut form, &mut keys, at);
            assert_eq!(
                host.context().memory(egui::Memory::focused),
                field,
                "the field keeps its focus through {c}"
            );
        }
        assert_eq!(form.company, "Grey");
        assert_eq!(keys.label(Key::Done), "NEXT");
        let at = key_at(&host, &keys, Key::Done);
        tap(&mut host, &mut form, &mut keys, at);
        let commander = host.context().memory(egui::Memory::focused);
        assert!(commander.is_some() && commander != field, "NEXT moves on");
        assert!(
            is_open(host.context()),
            "the keys stay up for the next field"
        );
        for c in ['k', 'e', 'l', 'l'] {
            let at = key_at(&host, &keys, Key::Char(c));
            tap(&mut host, &mut form, &mut keys, at);
        }
        let at = key_at(&host, &keys, Key::Delete);
        tap(&mut host, &mut form, &mut keys, at);
        assert_eq!(form.commander, "Kel");
        assert_eq!(keys.label(Key::Done), "DONE", "the last field's");
        let at = key_at(&host, &keys, Key::Done);
        tap(&mut host, &mut form, &mut keys, at);
        assert!(!is_open(host.context()), "DONE puts the keys down");
        assert_eq!(host.context().memory(egui::Memory::focused), None);
        assert_eq!(
            (form.company.as_str(), form.commander.as_str()),
            ("Grey", "Kel")
        );
    }

    /// **A name's capital, and no other field's** (the owner, 2026-12-05):
    /// Company name, Commander, Callsign and a Mech's name (ADR 0290) open
    /// on SHIFT for one letter when empty; a name emptied by DELETE takes it
    /// again; SHIFT pressed off lets a small first letter stand; a field
    /// with text, and any other field, opens with SHIFT off.
    #[test]
    fn a_name_starts_with_a_capital_and_nothing_else_does() {
        let names: Vec<_> = FIELDS
            .iter()
            .filter(|k| k.capital)
            .map(|k| k.label)
            .collect();
        assert_eq!(names, ["Company name", "Commander", "Callsign", MECH_NAME]);
        assert!(!kind_of("a field the board does not list").capital);
        let mut host = kit::test_host(1080.0, 3.0);
        let mut form = Form::default();
        let mut keys = Keyboard::default();
        keys.set_board(true);
        pass(&mut host, &mut form, &mut keys, Vec::new());
        let at = form.company_rect.center();
        tap(&mut host, &mut form, &mut keys, at);
        assert_eq!(keys.shift(), Shift::Once);
        // SHIFT pressed through CAPS to off: the small letter stands.
        for _ in 0..2 {
            let at = key_at(&host, &keys, Key::Shift);
            tap(&mut host, &mut form, &mut keys, at);
        }
        assert_eq!(keys.shift(), Shift::Off);
        let at = key_at(&host, &keys, Key::Char('v'));
        tap(&mut host, &mut form, &mut keys, at);
        assert_eq!(form.company, "v");
        assert_eq!(
            keys.shift(),
            Shift::Off,
            "no capital after the first letter"
        );
        // Emptied: the capital again.
        let at = key_at(&host, &keys, Key::Delete);
        tap(&mut host, &mut form, &mut keys, at);
        assert_eq!(form.company, "");
        assert_eq!(
            keys.shift(),
            Shift::Once,
            "an emptied name takes its capital again"
        );
        let at = key_at(&host, &keys, Key::Char('v'));
        tap(&mut host, &mut form, &mut keys, at);
        assert_eq!(form.company, "V");
        // Opened again on text: SHIFT off.
        host.push_key(egui::Key::Escape);
        pass(&mut host, &mut form, &mut keys, Vec::new());
        let at = form.company_rect.center();
        tap(&mut host, &mut form, &mut keys, at);
        assert!(is_open(host.context()));
        assert_eq!(
            keys.shift(),
            Shift::Off,
            "a name with text opens without one"
        );
    }

    /// **The pad opens the keys on A** (the owner, 2026-12-05): its focus
    /// resting on a field opens nothing; A (`press_accept`) opens them on
    /// that field; A with no field focused opens nothing.
    #[test]
    fn the_pad_opens_the_keys_on_a() {
        let mut host = kit::test_host(1080.0, 3.0);
        let mut form = Form::default();
        let mut keys = Keyboard::default();
        keys.set_board(true);
        pass(&mut host, &mut form, &mut keys, Vec::new());
        keys.press_accept();
        pass(&mut host, &mut form, &mut keys, Vec::new());
        assert!(!is_open(host.context()), "A on no field opens nothing");
        let company = form.company_id;
        host.context().memory_mut(|m| m.request_focus(company));
        pass_pad(&mut host, &mut form, &mut keys);
        pass_pad(&mut host, &mut form, &mut keys);
        assert_eq!(host.context().memory(egui::Memory::focused), Some(company));
        assert!(
            !is_open(host.context()),
            "the pad's focus alone opens no keys"
        );
        keys.press_accept();
        pass_pad(&mut host, &mut form, &mut keys);
        assert!(is_open(host.context()), "A opens them");
        assert_eq!(host.context().memory(egui::Memory::focused), Some(company));
        assert_eq!(keys.shift(), Shift::Once, "on the name's capital");
    }

    /// One pass with the pad driving.
    fn pass_pad(host: &mut crate::ui::UiHost, form: &mut Form, keys: &mut Keyboard) {
        host.push_events(Vec::new());
        let mut out = Vec::new();
        let _ = host.run((2772, 1272), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                ui.add_space(120.0);
                let company = ui.add(egui::TextEdit::singleline(&mut form.company).id_salt("co"));
                offer(context, &company, "Company name", &form.company, false);
                form.company_rect = company.rect;
                form.company_id = company.id;
                let commander =
                    ui.add(egui::TextEdit::singleline(&mut form.commander).id_salt("cmd"));
                offer(context, &commander, "Commander", &form.commander, false);
            });
            out = keys.show_touch(context, true);
        });
        assert!(out.is_empty());
    }

    /// **Symbols reach the field** from the `?123` layer (an address's
    /// `:` and `/`), and BACK (Escape) puts the keys down keeping the text.
    #[test]
    fn symbols_reach_the_field_and_back_closes() {
        let mut host = kit::test_host(1080.0, 3.0);
        let mut form = Form::default();
        let mut keys = Keyboard::default();
        keys.set_board(true);
        pass(&mut host, &mut form, &mut keys, Vec::new());
        let at = form.company_rect.center();
        tap(&mut host, &mut form, &mut keys, at);
        let at = key_at(&host, &keys, Key::Layer);
        tap(&mut host, &mut form, &mut keys, at);
        assert_eq!(keys.layer(), Layer::Symbols);
        for c in ['@', ':', '/'] {
            let at = key_at(&host, &keys, Key::Char(c));
            tap(&mut host, &mut form, &mut keys, at);
        }
        assert_eq!(form.company, "@:/");
        host.push_key(egui::Key::Escape);
        pass(&mut host, &mut form, &mut keys, Vec::new());
        assert!(!is_open(host.context()));
        assert_eq!(form.company, "@:/");
    }

    /// **Off the touch shell nothing changes**: a field offers nothing, a
    /// click opens no keys, and the keyboard draws nothing.
    #[test]
    fn the_desktop_has_no_touch_keyboard() {
        let mut host = crate::ui::UiHost::new();
        host.set_touch(false);
        let mut form = Form::default();
        let mut keys = Keyboard::default();
        pass(&mut host, &mut form, &mut keys, Vec::new());
        let at = form.company_rect.center();
        tap(&mut host, &mut form, &mut keys, at);
        assert!(!is_open(host.context()));
        assert!(!keys.board());
    }

    /// The touch keyboard's keys are the board's: 84 x 48 on a 92 x 56
    /// pitch from (24, 152), the last row ending at 424, all inside the
    /// no-press edge.
    #[test]
    fn the_keys_sit_where_the_board_puts_them() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 440.0));
        let frame = kit::Frame::place(screen);
        let g = key_rect(&frame, 2, 4, 1);
        assert_eq!(
            g,
            egui::Rect::from_min_size(egui::pos2(392.0, 264.0), egui::vec2(84.0, 48.0))
        );
        let space = key_rect(&frame, 4, 3, 4);
        assert_eq!(space.width(), 4.0 * 84.0 + 3.0 * 8.0);
        assert_eq!(space.bottom(), 424.0);
        let last = key_rect(&frame, 4, 9, 1);
        assert_eq!(last.right(), 936.0);
        assert!(frame.nopress().contains_rect(last));
    }
}
