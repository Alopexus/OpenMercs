//! **Button pictures in the shell** (ADR 0303): a small badge on a control a
//! pad's button drives directly, showing which button, while the pad is the
//! last thing the player used.
//!
//! The pictures are **drawn by the program**, as shapes and letters in the
//! shell's own type: no image file and no maker's artwork. A face button is a
//! disc (Xbox: a filled disc in the pad's colour with its letter; PlayStation:
//! a dark disc with its shape outlined in the pad's colour, the cross two
//! strokes, the circle a ring, the square a box and the triangle a closed
//! line); the shoulders, the triggers and the small buttons are lettered
//! lozenges (LB, RB, LT, RT, View, Menu; L1, R1, L2, R2, Create, Options).
//!
//! **Which set**: the player's choice on the Controls page
//! ([`ButtonPictures`]): Automatic takes the pad in hand's kind
//! ([`crate::pad::PadKind::detect`]: Sony's maker number or its name, else
//! Xbox), or Xbox, PlayStation, or Off. The VR hand controllers have a set of
//! their own ([`Set::Hands`]).
//!
//! **When**: [`Gate`] says, from the shell's input: a pad step brings them,
//! a key, a click, a touch, the wheel or the mouse moved past
//! [`POINTER_SLOP`] puts them away. **Where**: each screen draws its own
//! with [`badge`] on the control a button presses, over space the control
//! already has, so nothing in a layout moves when they come and go; the
//! triggers' badges on the panels they jump to are drawn by the shell after
//! the screen ([`draw_panels`]).

use crate::pad::{PadButton, PadKind};
use crate::pad_bindings::ButtonPictures;

/// **A set of pictures.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    /// A B X Y in Xbox's colours; LB RB LT RT View Menu.
    Xbox,
    /// Cross, Circle, Square and Triangle as outlines; L1 R1 L2 R2 Create
    /// Options.
    PlayStation,
    /// **The VR hand controllers**: their face buttons' printed letters
    /// (A, B, X, Y) on plain discs, the grips (the shell's bumpers) as GRIP
    /// lozenges. Their Menu is the lasers' back and their triggers are the
    /// lasers' clicks, so they have no badge for those; their View is
    /// composed by the session's scheme, with no printed label, so none for
    /// it either.
    Hands,
}

/// **The set the pictures take**, from the player's setting and the pad
/// in hand (its kind, and whether it is the VR hands). `None`: no pictures.
#[must_use]
pub fn set_for(setting: ButtonPictures, kind: PadKind, hands: bool) -> Option<Set> {
    match setting {
        ButtonPictures::Off => None,
        _ if hands => Some(Set::Hands),
        ButtonPictures::Automatic => Some(match kind {
            PadKind::Xbox => Set::Xbox,
            PadKind::PlayStation => Set::PlayStation,
        }),
        ButtonPictures::Xbox => Some(Set::Xbox),
        ButtonPictures::PlayStation => Some(Set::PlayStation),
    }
}

/// Whether `set` has a picture for `button` at all.
#[must_use]
pub fn has(set: Set, button: PadButton) -> bool {
    !matches!(
        (set, button),
        (
            Set::Hands,
            PadButton::Menu | PadButton::LeftTrigger | PadButton::RightTrigger | PadButton::View
        )
    )
}

/// How far the mouse moves, in the window's pixels, before it counts as
/// the player's hand leaving the pad (the proposal's "a few pixels").
pub const POINTER_SLOP: f64 = 4.0;

/// **When the pictures show**: the pad was the last thing used. The shell
/// keeps one and tells it what arrived.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate {
    /// The pad last stepped, its kind and whether it was the VR hands,
    /// while nothing else has been used since.
    pad: Option<(PadKind, bool)>,
    /// Where the mouse stood when the pad stepped (or first moved after).
    anchor: Option<(f64, f64)>,
}

impl Gate {
    /// A pad's step (any button the shell takes).
    pub fn stepped(&mut self, kind: PadKind, hands: bool) {
        self.pad = Some((kind, hands));
        self.anchor = None;
    }

    /// A key, a click, a touch or the wheel: the pictures go. Whether they
    /// were up.
    pub fn other_input(&mut self) -> bool {
        self.pad.take().is_some()
    }

    /// The mouse at `at`: past [`POINTER_SLOP`] from where it stood when
    /// the pad stepped, the pictures go. Whether they went.
    pub fn pointer(&mut self, at: (f64, f64)) -> bool {
        if self.pad.is_none() {
            return false;
        }
        let Some(anchor) = self.anchor else {
            self.anchor = Some(at);
            return false;
        };
        if (at.0 - anchor.0).hypot(at.1 - anchor.1) > POINTER_SLOP {
            self.pad = None;
            return true;
        }
        false
    }

    /// The set to draw now, under the player's setting.
    #[must_use]
    pub fn set(&self, setting: ButtonPictures) -> Option<Set> {
        let (kind, hands) = self.pad?;
        set_for(setting, kind, hands)
    }
}

/// **What the pass draws**, published by the shell before the screen
/// ([`publish`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    pub set: Option<Set>,
    /// Whether the Mechlab's buttons act now (no window, question or
    /// chooser holds the pad): their badges show only then.
    pub lab: bool,
    /// The panels LT and RT would jump to, from the host's last pass
    /// (`UiHost::panel_jumps`).
    pub panels: [Option<egui::Rect>; 2],
}

const SHOWN: &str = "pad-badges-shown";
const DRAWN: &str = "pad-badges-drawn";

/// This pass's pictures, for the screens to read.
pub fn publish(context: &egui::Context, shown: Shown) {
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| {
        d.insert_temp(egui::Id::new(SHOWN), (pass, shown));
        d.insert_temp(
            egui::Id::new(DRAWN),
            (pass, Vec::<(PadButton, egui::Rect)>::new()),
        );
    });
}

fn published(context: &egui::Context) -> Shown {
    let pass = context.cumulative_pass_nr();
    context
        .data(|d| d.get_temp::<(u64, Shown)>(egui::Id::new(SHOWN)))
        .filter(|(at, _)| *at == pass)
        .map(|(_, shown)| shown)
        .unwrap_or_default()
}

/// The set this pass draws, if any.
#[must_use]
pub fn shown(context: &egui::Context) -> Option<Set> {
    published(context).set
}

/// Whether the Mechlab's six buttons' badges show this pass.
#[must_use]
pub fn lab(context: &egui::Context) -> bool {
    let shown = published(context);
    shown.set.is_some() && shown.lab
}

/// The badges drawn so far this pass: each button and where.
#[must_use]
pub fn drawn(context: &egui::Context) -> Vec<(PadButton, egui::Rect)> {
    let pass = context.cumulative_pass_nr();
    context
        .data(|d| d.get_temp::<(u64, Vec<(PadButton, egui::Rect)>)>(egui::Id::new(DRAWN)))
        .filter(|(at, _)| *at == pass)
        .map(|(_, drawn)| drawn)
        .unwrap_or_default()
}

/// A badge's height: 26 points on the desktop (its 1080 sheet; 17 pixels
/// at 720 lines), 18 units on the touch frame.
#[must_use]
pub fn height(context: &egui::Context) -> f32 {
    if crate::ui::touch::kit::fitted(context) {
        18.0
    } else {
        26.0
    }
}

/// What a badge shows.
enum Face {
    /// A disc: its fill, and a letter in `ink`.
    Letter(&'static str, egui::Color32, egui::Color32),
    /// A dark disc with a shape outlined in a colour.
    Shape(Shape, egui::Color32),
    /// A lettered lozenge.
    Lozenge(&'static str),
}

#[derive(Clone, Copy)]
enum Shape {
    Cross,
    Circle,
    Square,
    Triangle,
}

const fn rgb(r: u8, g: u8, b: u8) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}

const LIGHT: egui::Color32 = rgb(250, 250, 250);
const DARK: egui::Color32 = rgb(16, 16, 20);
const DISC: egui::Color32 = rgb(30, 30, 36);
const LOZENGE: egui::Color32 = rgb(74, 74, 82);
const EDGE: egui::Color32 = rgb(140, 140, 150);

fn face(set: Set, button: PadButton) -> Face {
    use PadButton as B;
    match set {
        Set::Xbox => match button {
            B::South => Face::Letter("A", rgb(76, 170, 60), LIGHT),
            B::East => Face::Letter("B", rgb(214, 56, 50), LIGHT),
            B::West => Face::Letter("X", rgb(48, 120, 214), LIGHT),
            B::North => Face::Letter("Y", rgb(238, 190, 40), DARK),
            other => Face::Lozenge(other.name(PadKind::Xbox)),
        },
        Set::PlayStation => match button {
            B::South => Face::Shape(Shape::Cross, rgb(124, 166, 232)),
            B::East => Face::Shape(Shape::Circle, rgb(232, 96, 106)),
            B::West => Face::Shape(Shape::Square, rgb(224, 127, 192)),
            B::North => Face::Shape(Shape::Triangle, rgb(64, 192, 160)),
            other => Face::Lozenge(other.name(PadKind::PlayStation)),
        },
        Set::Hands => match button {
            B::South => Face::Letter("A", LOZENGE, LIGHT),
            B::East => Face::Letter("B", LOZENGE, LIGHT),
            B::West => Face::Letter("X", LOZENGE, LIGHT),
            B::North => Face::Letter("Y", LOZENGE, LIGHT),
            B::LeftBumper => Face::Lozenge("L GRIP"),
            B::RightBumper => Face::Lozenge("R GRIP"),
            other => Face::Lozenge(other.name(PadKind::Xbox)),
        },
    }
}

/// A lozenge's letters, as a share of its height.
const LOZENGE_TYPE: f32 = 0.64;

fn font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("condensed-700".into()))
}

/// **The badge's size** for `button` in `set` at height `h`: a disc is
/// square, a lozenge as wide as its letters.
#[must_use]
pub fn size(context: &egui::Context, set: Set, button: PadButton, h: f32) -> egui::Vec2 {
    match face(set, button) {
        Face::Letter(..) | Face::Shape(..) => egui::vec2(h, h),
        Face::Lozenge(words) => {
            let width = context.fonts(|f| {
                f.layout_no_wrap(words.to_owned(), font(h * LOZENGE_TYPE), LIGHT)
                    .size()
                    .x
            });
            egui::vec2(width + h * 0.6, h)
        }
    }
}

/// **Where a badge on `control` goes**: at its top-right corner, its middle
/// on the control's top edge and its right edge `inset` in from the
/// control's, so that its lower half lies over the control's top margin,
/// above the words a control centres, and nothing is laid out for it.
#[must_use]
pub fn place(control: egui::Rect, size: egui::Vec2, inset: f32) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(
            control.right() - inset - size.x,
            control.top() - size.y * 0.5,
        ),
        size,
    )
}

/// **`rect` lowered by half a badge and a little**, so that a badge
/// [`place`]d on it sits wholly inside `rect`'s top-right corner: for a
/// card or a panel whose top-right is empty, where a badge astride its top
/// edge would reach the next card's foot.
#[must_use]
pub fn inside(context: &egui::Context, rect: egui::Rect) -> egui::Rect {
    let h = height(context);
    egui::Rect::from_min_max(rect.min + egui::vec2(0.0, h * 0.5 + 4.0), rect.max)
}

/// **A badge drawn at `at`**, recorded for the pass.
pub fn paint(painter: &egui::Painter, set: Set, button: PadButton, at: egui::Rect) {
    let h = at.height();
    let centre = at.center();
    match face(set, button) {
        Face::Letter(letter, fill, ink) => {
            painter.circle_filled(centre, h * 0.5, fill);
            painter.circle_stroke(centre, h * 0.5, egui::Stroke::new(1.0, DARK));
            painter.text(
                centre,
                egui::Align2::CENTER_CENTER,
                letter,
                font(h * 0.68),
                ink,
            );
        }
        Face::Shape(shape, ink) => {
            painter.circle_filled(centre, h * 0.5, DISC);
            painter.circle_stroke(centre, h * 0.5, egui::Stroke::new(1.0, EDGE));
            let r = h * 0.24;
            let stroke = egui::Stroke::new((h * 0.09).max(1.5), ink);
            match shape {
                Shape::Cross => {
                    for (a, b) in [
                        (egui::vec2(-r, -r), egui::vec2(r, r)),
                        (egui::vec2(-r, r), egui::vec2(r, -r)),
                    ] {
                        painter.line_segment([centre + a, centre + b], stroke);
                    }
                }
                Shape::Circle => {
                    painter.circle_stroke(centre, r * 1.05, stroke);
                }
                Shape::Square => {
                    painter.rect_stroke(
                        egui::Rect::from_center_size(centre, egui::vec2(r * 1.8, r * 1.8)),
                        0.0,
                        stroke,
                        egui::StrokeKind::Middle,
                    );
                }
                Shape::Triangle => {
                    let lift = egui::vec2(0.0, r * 0.15);
                    painter.add(egui::Shape::closed_line(
                        vec![
                            centre + egui::vec2(0.0, -r * 1.05) + lift,
                            centre + egui::vec2(r * 1.1, r * 0.8) + lift,
                            centre + egui::vec2(-r * 1.1, r * 0.8) + lift,
                        ],
                        stroke,
                    ));
                }
            }
        }
        Face::Lozenge(words) => {
            painter.rect_filled(at, h * 0.28, LOZENGE);
            painter.rect_stroke(
                at,
                h * 0.28,
                egui::Stroke::new(1.0, EDGE),
                egui::StrokeKind::Inside,
            );
            painter.text(
                centre,
                egui::Align2::CENTER_CENTER,
                words,
                font(h * LOZENGE_TYPE),
                LIGHT,
            );
        }
    }
    let context = painter.ctx();
    let pass = context.cumulative_pass_nr();
    context.data_mut(|d| {
        let drawn =
            d.get_temp_mut_or_default::<(u64, Vec<(PadButton, egui::Rect)>)>(egui::Id::new(DRAWN));
        if drawn.0 != pass {
            *drawn = (pass, Vec::new());
        }
        drawn.1.push((button, at));
    });
}

/// **The badges of `buttons` on `control`**, side by side from its top-right
/// corner leftwards ([`place`]), when this pass shows pictures and the set
/// has each; drawn with `painter` (the control's own layer). Where each went.
pub fn badges(
    painter: &egui::Painter,
    control: egui::Rect,
    buttons: &[PadButton],
) -> Vec<egui::Rect> {
    let context = painter.ctx();
    let Some(set) = shown(context) else {
        return Vec::new();
    };
    if !control.is_positive() {
        return Vec::new();
    }
    let h = height(context);
    let mut inset = h * 0.25;
    let mut out = Vec::new();
    for &button in buttons {
        if !has(set, button) {
            continue;
        }
        let at = place(control, size(context, set, button, h), inset);
        paint(painter, set, button, at);
        inset += at.width() + h * 0.2;
        out.push(at);
    }
    out
}

/// [`badges`] for one button.
pub fn badge(
    painter: &egui::Painter,
    control: egui::Rect,
    button: PadButton,
) -> Option<egui::Rect> {
    badges(painter, control, &[button]).pop()
}

/// [`badge`], for one of the Mechlab's six buttons: only while they act
/// ([`lab`]).
pub fn lab_badge(
    painter: &egui::Painter,
    control: egui::Rect,
    button: PadButton,
) -> Option<egui::Rect> {
    if lab(painter.ctx()) {
        badge(painter, control, button)
    } else {
        None
    }
}

/// **LT and RT on the panels they jump to** ([`Shown::panels`]), inside each
/// panel's top-right corner, on a layer over the screen; drawn after the
/// screen's own badges, each moves left past any already there (the
/// Mechlab's section panel shares its corner with the top card's LB or RB),
/// and so LT sits left of RT on a panel both jump to.
pub fn draw_panels(context: &egui::Context) {
    let shown = published(context);
    let Some(set) = shown.set else {
        return;
    };
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("pad-badges-panels"),
    ));
    let h = height(context);
    for (rect, button) in [
        (shown.panels[1], PadButton::RightTrigger),
        (shown.panels[0], PadButton::LeftTrigger),
    ] {
        let Some(rect) = rect.map(|r| inside(context, r)) else {
            continue;
        };
        if !has(set, button) || !rect.is_positive() {
            continue;
        }
        let taken = drawn(context);
        let mut at = place(rect, size(context, set, button, h), h * 0.25);
        while taken.iter().any(|(_, other)| other.intersects(at)) && at.left() > rect.left() {
            at = at.translate(egui::vec2(-(at.width() + h * 0.2), 0.0));
        }
        paint(&painter, set, button, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The set follows the pad in hand and the setting** (ADR 0303): a
    /// Sony pad by its maker number or its name is drawn in PlayStation's
    /// shapes, anything else in Xbox's letters; the setting overrides that
    /// either way or turns them off; the VR hands have their own set, and
    /// no badge for Menu, the triggers or View.
    #[test]
    fn the_set_follows_the_pad_and_the_setting() {
        use ButtonPictures as P;
        let detect = PadKind::detect;
        for (name, vendor, setting, wanted) in [
            (
                "Xbox Wireless Controller",
                Some(0x045E),
                P::Automatic,
                Some(Set::Xbox),
            ),
            (
                "DualSense Wireless Controller",
                None,
                P::Automatic,
                Some(Set::PlayStation),
            ),
            (
                "Wireless Controller",
                Some(0x054C),
                P::Automatic,
                Some(Set::PlayStation),
            ),
            ("8BitDo Pro 2", None, P::Automatic, Some(Set::Xbox)),
            (
                "DualSense Wireless Controller",
                None,
                P::Xbox,
                Some(Set::Xbox),
            ),
            (
                "Xbox Wireless Controller",
                None,
                P::PlayStation,
                Some(Set::PlayStation),
            ),
            ("DualSense Wireless Controller", None, P::Off, None),
            ("Xbox Wireless Controller", None, P::Off, None),
        ] {
            assert_eq!(
                set_for(setting, detect(name, vendor), false),
                wanted,
                "{name} under {setting:?}"
            );
        }
        for setting in [P::Automatic, P::Xbox, P::PlayStation] {
            assert_eq!(set_for(setting, PadKind::Xbox, true), Some(Set::Hands));
        }
        assert_eq!(set_for(P::Off, PadKind::Xbox, true), None);
        for button in [
            PadButton::Menu,
            PadButton::LeftTrigger,
            PadButton::RightTrigger,
            PadButton::View,
        ] {
            assert!(!has(Set::Hands, button), "the hands' {button:?}");
            assert!(has(Set::Xbox, button) && has(Set::PlayStation, button));
        }
        for button in [
            PadButton::South,
            PadButton::East,
            PadButton::West,
            PadButton::North,
            PadButton::LeftBumper,
            PadButton::RightBumper,
        ] {
            assert!(has(Set::Hands, button), "the hands' {button:?}");
        }
    }

    /// **Only while the pad is the last thing used**: a pad step brings
    /// the pictures, a key, a click, a touch or the wheel puts them away, and
    /// so does the mouse moved past a few pixels (not a jitter of one or
    /// two); the next pad step brings them back.
    #[test]
    fn the_pictures_show_only_while_the_pad_was_last_used() {
        let setting = ButtonPictures::Automatic;
        let mut gate = Gate::default();
        assert_eq!(gate.set(setting), None, "nothing used yet");
        gate.stepped(PadKind::PlayStation, false);
        assert_eq!(gate.set(setting), Some(Set::PlayStation));
        assert!(gate.other_input(), "a key or a click");
        assert_eq!(gate.set(setting), None);
        gate.stepped(PadKind::Xbox, false);
        assert!(
            !gate.pointer((100.0, 100.0)),
            "the mouse's first place is its anchor"
        );
        assert!(!gate.pointer((102.0, 101.0)), "a jitter keeps them");
        assert_eq!(gate.set(setting), Some(Set::Xbox));
        assert!(gate.pointer((110.0, 100.0)), "a move puts them away");
        assert_eq!(gate.set(setting), None);
        assert!(!gate.pointer((300.0, 300.0)), "already away");
        gate.stepped(PadKind::Xbox, false);
        assert_eq!(gate.set(setting), Some(Set::Xbox), "the next step");
        assert!(!gate.pointer((300.0, 300.0)), "a new anchor after the step");
        assert_eq!(gate.set(ButtonPictures::Off), None, "the setting Off");
    }

    /// **A badge is drawn only while pictures show**, on the control it is
    /// given, over the control's top-right corner and inside its width, and
    /// it allocates nothing: the layout's rects are the same with them on
    /// and off.
    #[test]
    fn a_badge_sits_on_its_control_and_lays_out_nothing() {
        let run = |set: Option<Set>| {
            let context = egui::Context::default();
            crate::ui::install_theme(&context);
            let mut rects = Vec::new();
            let mut drawn = Vec::new();
            for _ in 0..2 {
                let _ = context.run(egui::RawInput::default(), |context| {
                    publish(
                        context,
                        Shown {
                            set,
                            lab: true,
                            panels: [None, None],
                        },
                    );
                    egui::CentralPanel::default().show(context, |ui| {
                        rects.clear();
                        for words in ["ACCEPT", "DISCARD & RETURN", "-"] {
                            let button = ui.button(words);
                            badge(ui.painter(), button.rect, PadButton::Menu);
                            rects.push(button.rect);
                        }
                        let after = ui.label("after");
                        rects.push(after.rect);
                    });
                    drawn = super::drawn(context);
                });
            }
            (rects, drawn)
        };
        let (bare, none) = run(None);
        assert!(none.is_empty(), "no pictures, no badges");
        for set in [Set::Xbox, Set::PlayStation] {
            let (rects, drawn) = run(Some(set));
            assert_eq!(rects, bare, "{set:?}: the layout moved");
            assert_eq!(drawn.len(), 3, "{set:?}: a badge a button");
            for ((button, at), control) in drawn.iter().zip(&bare) {
                assert_eq!(*button, PadButton::Menu);
                assert!(
                    at.right() <= control.right() && at.left() >= control.left() - at.width(),
                    "{set:?}: {at:?} on {control:?}"
                );
                assert!(
                    (at.center().y - control.top()).abs() < 0.5,
                    "{set:?}: astride the top edge"
                );
            }
        }
        let (_, hands) = run(Some(Set::Hands));
        assert!(hands.is_empty(), "the hands have no Menu badge");
    }
}
