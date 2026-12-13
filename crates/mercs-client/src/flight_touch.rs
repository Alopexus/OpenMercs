//! Flight receives raw contacts in render-frame coordinates. The HUD and hit
//! tests share the same inset layout. A finger keeps its original control
//! until lift, including outside the window. No simulated keyboard releases.
use crate::{FlightCommand as Cmd, instrument::Canvas, pad_bindings::PadFrame};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use winit::{event::TouchPhase, keyboard::KeyCode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Drive,
    Look,
    Group(usize),
    Jump,
    Command(Cmd),
    Orders,
    Address(i32),
    Order(usize),
    Scale,
    Chat(KeyCode),
    Letter(char),
    Shift,
}
#[derive(Clone, Copy)]
struct Contact {
    id: u64,
    key: Key,
    axis: Vec2,
}

#[derive(Default)]
pub(super) struct Deck {
    held: Vec<Contact>,
    // Preserve a short group or jump tap delivered entirely between steps.
    pending: Vec<Key>,
    orders: bool,
    shift: bool,
    scale: usize,
}
#[derive(Default, Clone, Copy)]
struct Mode {
    chat: bool,
    typing: bool,
    team: bool,
    over: bool,
    address: i32,
}

struct Button {
    key: Key,
    label: &'static str,
    rect: Rect,
}

impl Deck {
    pub fn clear(&mut self) {
        self.held.clear();
        self.pending.clear();
        self.orders = false;
        self.shift = false;
    }
    fn layout(&self, size: (u32, u32), mode: Mode, mut add: impl FnMut(Button)) {
        use Key::*;
        let (w, h) = (size.0 as f32, size.1 as f32);
        let unit = (w / 14.0).min(h / 7.8) * [1., 1.12, 0.9][self.scale];
        let (left, right, top, bottom) = (w * 0.055, w * 0.945, h * 0.055, h * 0.93);
        let mut button = |key, label, x, y, width, height| {
            add(Button {
                key,
                label,
                rect: Rect::from_center_size(pos2(x, y), vec2(width, height) * unit),
            });
        };
        if mode.typing {
            let mut row = |y: f32, items: &[(Key, &'static str)]| {
                let dx = unit * 10. / items.len() as f32;
                for (i, &(key, label)) in items.iter().enumerate() {
                    button(
                        key,
                        label,
                        w / 2. + (i as f32 + 0.5 - items.len() as f32 / 2.) * dx,
                        bottom - (y + 0.5) * unit,
                        dx / unit,
                        1.,
                    );
                }
            };
            for (y, letters) in [
                (4., "1234567890"),
                (3., "qwertyuiop"),
                (2., "asdfghjkl"),
                (1., "zxcvbnm,.?"),
            ] {
                row(
                    y,
                    &letters
                        .chars()
                        .map(|ch| {
                            (
                                Letter(if self.shift {
                                    ch.to_ascii_uppercase()
                                } else {
                                    ch
                                }),
                                "",
                            )
                        })
                        .collect::<Vec<_>>(),
                );
            }
            let mut last = vec![
                (Chat(KeyCode::Escape), "CANCEL"),
                (Shift, "SHIFT"),
                (Letter(' '), "SPACE"),
                (Chat(KeyCode::Backspace), "DEL"),
            ];
            if mode.team {
                last.push((Chat(KeyCode::Tab), "TEAM/ALL"));
            }
            last.push((Chat(KeyCode::Enter), "SEND"));
            row(0., &last);
            return;
        }
        let top_keys = [
            (Cmd::MissionMenu, "PAUSE"),
            (Cmd::Objectives, "GOALS"),
            (Cmd::ToggleView, "VIEW"),
            (Cmd::RecentreTorso, "CENTER"),
            (Cmd::NextNavPoint, "NAV"),
        ];
        if mode.over {
            button(
                Command(Cmd::LeaveMission),
                "EXIT",
                left + 5.5 * unit,
                top + unit * 0.5,
                1.,
                1.,
            );
        }
        for (i, (cmd, label)) in top_keys.into_iter().enumerate() {
            button(
                Command(cmd),
                label,
                left + (0.5 + i as f32) * unit,
                top + unit * 0.5,
                1.,
                1.,
            );
        }
        button(Scale, "SIZE", left + 6.5 * unit, top + unit * 0.5, 1., 1.);
        if mode.chat {
            button(
                Chat(KeyCode::Enter),
                "CHAT",
                left + 7.5 * unit,
                top + unit * 0.5,
                1.,
                1.,
            );
        }
        let y = bottom - 1.48 * unit;
        button(Drive, "DRIVE", left + 1.48 * unit, y, 2.96, 2.96);
        button(Look, "LOOK", right - 1.48 * unit, y, 2.96, 2.96);
        for (i, label) in ["G1", "G2", "G3", "G4", "G5"].into_iter().enumerate() {
            button(
                Group(i),
                label,
                w / 2. + (i as f32 - 2.) * unit,
                bottom - 0.5 * unit,
                1.,
                1.,
            );
        }
        button(Jump, "JUMP", left + 0.5 * unit, bottom - 3.5 * unit, 1., 1.);
        button(
            Orders,
            "ORDERS",
            left + 2. * unit,
            bottom - 3.5 * unit,
            2.,
            1.,
        );
        button(
            Command(Cmd::TargetPrevious),
            "PREV",
            right - 2.25 * unit,
            bottom - 3.5 * unit,
            1.5,
            1.,
        );
        button(
            Command(Cmd::TargetNext),
            "TARGET",
            right - 0.75 * unit,
            bottom - 3.5 * unit,
            1.5,
            1.,
        );
        if self.orders {
            for (i, label) in ["ALL", "PT 2", "PT 3"].into_iter().enumerate() {
                button(
                    Address(i as i32),
                    label,
                    w / 2. + (i as f32 - 1.) * 1.6 * unit,
                    bottom - 3.5 * unit,
                    1.6,
                    1.,
                );
            }
            for (i, label) in ["AT WILL", "ATTACK", "JOIN", "DEFEND", "BREAK", "SHUT"]
                .into_iter()
                .enumerate()
            {
                button(
                    Order(i + 1),
                    label,
                    w / 2. + ((i % 3) as f32 - 1.) * 1.6 * unit,
                    bottom - (2.5 - (i / 3) as f32) * unit,
                    1.6,
                    1.,
                );
            }
        }
    }
    fn event(
        &mut self,
        size: (u32, u32),
        mode: Mode,
        id: u64,
        phase: TouchPhase,
        p: Pos2,
    ) -> Option<Key> {
        let old = self
            .held
            .iter()
            .position(|c| c.id == id)
            .map(|i| self.held.swap_remove(i));
        if phase == TouchPhase::Cancelled {
            if let Some(contact) = old {
                self.pending.retain(|&key| key != contact.key);
            }
            return None;
        }
        let mut hit = None;
        self.layout(size, mode, |b| {
            let captured = if phase == TouchPhase::Started {
                b.rect.contains(p)
            } else {
                old.is_some_and(|c| c.key == b.key)
            };
            if captured {
                hit = Some(b);
            }
        });
        let b = hit?;
        let key = b.key;
        if phase == TouchPhase::Ended {
            return (!matches!(key, Key::Drive | Key::Look | Key::Group(_) | Key::Jump)
                && b.rect.contains(p))
            .then_some(key);
        }
        if !p.is_finite() || self.held.iter().any(|c| c.key == key) {
            return None;
        }
        let v = (p - b.rect.center()) / (b.rect.width() * 0.36);
        let axis = |x: f32| x.signum() * ((x.abs() - 0.12) / 0.88).clamp(0., 1.);
        if phase == TouchPhase::Started
            && matches!(key, Key::Jump | Key::Group(_))
            && !self.pending.contains(&key)
        {
            self.pending.push(key);
        }
        self.held.push(Contact {
            id,
            key,
            axis: vec2(axis(v.x), axis(v.y)),
        });
        None
    }
    pub fn stepped(&mut self) {
        self.pending.clear();
    }

    pub fn frame(&self) -> (PadFrame, bool) {
        let mut frame = PadFrame::default();
        let mut reverse = false;
        for key in &self.pending {
            frame.connected = true;
            match *key {
                Key::Group(n) => frame.groups[n] = true,
                Key::Jump => frame.jump = true,
                _ => {}
            }
        }
        for c in &self.held {
            frame.connected = true;
            match c.key {
                Key::Group(n) => frame.groups[n] = true,
                Key::Jump => frame.jump = true,
                Key::Drive => {
                    frame.turn = -c.axis.x;
                    frame.throttle_level = Some(c.axis.y.abs());
                    reverse = c.axis.y > 0.;
                }
                Key::Look => {
                    frame.pan_rate = -c.axis.x * crate::AIM_KEY_PAN_DEGREES_PER_SECOND;
                    frame.tilt_rate = -c.axis.y * crate::AIM_KEY_TILT_DEGREES_PER_SECOND;
                }
                _ => {}
            }
        }
        (frame, reverse)
    }
    fn paint(&self, c: &mut Canvas<'_>, mode: Mode) {
        self.layout(c.size, mode, |b| {
            let held = self.held.iter().find(|a| a.key == b.key);
            let lit = held.is_some()
                || b.key == Key::Address(mode.address)
                || (b.key == Key::Orders && self.orders)
                || (b.key == Key::Shift && self.shift);
            let ink = if lit {
                [255, 205, 106, 255]
            } else {
                [225, 235, 229, 220]
            };
            let stick = matches!(b.key, Key::Drive | Key::Look);
            let u = b.rect.height() / if stick { 2.96 } else { 1. };
            let r = b.rect.shrink(u * 0.04);
            let bounds = [r.left(), r.top(), r.right(), r.bottom()];
            let radius = if stick { u * 1.35 } else { u * 0.14 };
            c.fill_rect(
                bounds,
                radius,
                if lit {
                    [94, 58, 24, 180]
                } else {
                    [10, 19, 24, 135]
                },
            );
            c.stroke_rect(bounds, (u * 0.023).max(1.), radius, ink);
            let center = r.center();
            if stick {
                let thumb = center
                    + held.map_or(Vec2::ZERO, |a| {
                        a.axis.normalized() * a.axis.length().min(1.)
                    }) * u;
                c.disc([thumb.x, thumb.y], u * 0.39, [220, 169, 84, 110]);
            }
            let letter;
            let label = match b.key {
                Key::Letter(ch) if ch != ' ' => {
                    letter = ch.to_string();
                    &letter
                }
                _ => b.label,
            };
            let font = if label.len() == 1 {
                0.45
            } else if label.len() > 4 {
                0.225
            } else {
                0.28
            };
            let mut px = u * font;
            let width = c.atlas.width(px, label);
            if width > r.width() * 0.9 {
                px *= r.width() * 0.9 / width;
            }
            c.text_centred([center.x, center.y], px, label, ink);
        });
    }
}

impl crate::Client {
    fn touch_mode(&self) -> Mode {
        let chat = self.net.as_ref().and_then(|n| n.chat.as_ref());
        Mode {
            chat: chat.is_some(),
            team: chat.is_some_and(crate::match_chat::Chat::team_enabled),
            typing: self.typing(),
            over: self.runtime.mission_over(),
            address: self.addressed.0,
        }
    }
    pub fn paint_touch(&self, c: &mut Canvas<'_>) {
        self.deck.paint(c, self.touch_mode());
    }
}

impl crate::App {
    pub fn touch_flight(&mut self, t: &winit::event::Touch) {
        let mode = self.client.touch_mode();
        let size = (self.frame.width, self.frame.height);
        let Some(key) = self.client.deck.event(
            size,
            mode,
            t.id,
            t.phase,
            pos2(t.location.x as f32, t.location.y as f32),
        ) else {
            return;
        };
        match key {
            Key::Command(cmd) => self.command(cmd),
            Key::Orders => self.client.deck.orders ^= true,
            Key::Address(slot) => {
                self.client.addressed = crate::AddressedPoint(slot);
                self.client.sim_input(crate::SimInput::AddressPoint(slot));
            }
            Key::Order(command) => {
                let addressee = self.client.addressed.0;
                self.client
                    .sim_input(crate::SimInput::IssueOrder { addressee, command });
                self.client.deck.orders = false;
            }
            Key::Scale => {
                self.client.deck.scale = (self.client.deck.scale + 1) % 3;
                self.client.deck.clear();
            }
            Key::Shift => self.client.deck.shift ^= true,
            Key::Chat(_) | Key::Letter(_) => {
                if let Some(net) = self.client.net.as_mut() {
                    let (code, text) = match key {
                        Key::Chat(code) => (code, None),
                        Key::Letter(ch) => (KeyCode::Space, Some(ch.to_string())),
                        _ => unreachable!(),
                    };
                    net.touch_chat(code, text.as_deref());
                }
                if self.client.typing() != mode.typing {
                    self.client.deck.clear();
                    self.keys = crate::Keys {
                        reverse: self.keys.reverse,
                        ..Default::default()
                    };
                    self.mouse_delta = (0., 0.);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::event::TouchPhase::*;
    const SIZE: (u32, u32) = (1920, 900);
    fn center(d: &Deck, k: Key) -> Pos2 {
        let mut p = None;
        d.layout(SIZE, Mode::default(), |b| {
            if b.key == k {
                p = Some(b.rect.center())
            }
        });
        p.unwrap()
    }

    #[test]
    fn flight_touch_captures_and_releases_independent_fingers() {
        let mut d = Deck::default();
        let mode = Mode::default();
        let drive = center(&d, Key::Drive);
        let look = center(&d, Key::Look);
        for (i, key) in [
            Key::Drive,
            Key::Look,
            Key::Group(1),
            Key::Group(4),
            Key::Jump,
        ]
        .into_iter()
        .enumerate()
        {
            d.event(SIZE, mode, i as u64, Started, center(&d, key));
        }
        d.event(SIZE, mode, 0, Moved, drive + vec2(-140., 140.));
        d.event(SIZE, mode, 1, Moved, look + vec2(140., -140.));
        let (f, reverse) = d.frame();
        assert!(f.turn > 0.99 && f.throttle_level == Some(1.) && reverse);
        assert!(f.pan_rate < 0. && f.tilt_rate > 0. && f.jump);
        assert_eq!(f.groups, [false, true, false, false, true]);
        d.event(SIZE, mode, 0, Moved, look - vec2(0., 140.));
        let (f, reverse) = d.frame();
        assert!(f.turn < 0. && !reverse);
        d.event(SIZE, mode, 2, Cancelled, drive);
        d.event(SIZE, mode, 1, Ended, pos2(-30., -30.));
        let (f, _) = d.frame();
        assert_eq!(f.groups, [false, false, false, false, true]);
        assert_eq!((f.pan_rate, f.tilt_rate), (0., 0.));
        d.clear();
        d.event(SIZE, mode, 0, Moved, look);
        assert!(!d.frame().0.connected);
    }

    #[test]
    fn flight_touch_short_taps_survive_only_until_a_step() {
        let mut d = Deck::default();
        let mode = Mode::default();
        for key in [Key::Jump, Key::Group(2)] {
            let p = center(&d, key);
            d.event(SIZE, mode, 3, Started, p);
            d.event(SIZE, mode, 3, Ended, p);
        }
        assert!(d.frame().0.jump && d.frame().0.groups[2]);
        d.stepped();
        assert!(!d.frame().0.connected);
    }

    #[test]
    fn flight_touch_and_pad_release_separately() {
        let mut d = Deck::default();
        let drive = center(&d, Key::Drive);
        d.event(SIZE, Mode::default(), 7, Started, drive + vec2(140., -140.));
        let pad = PadFrame {
            connected: true,
            turn: 0.4,
            jump: true,
            ..Default::default()
        };
        let sample = |deck: &Deck| {
            let mut actions = crate::Keys::default().actions(crate::Aim::default(), 90., 90.);
            crate::merge_pad(&mut actions, &pad, false);
            crate::merge_pad(&mut actions, &deck.frame().0, false);
            actions
        };
        let both = sample(&d);
        assert!(both.jump && both.turn < -0.99 && both.throttle > 0.99);
        d.event(SIZE, Mode::default(), 7, Ended, drive);
        let after = sample(&d);
        assert!(after.jump && after.turn == 0.4 && after.throttle == 0.);
    }

    #[test]
    fn flight_touch_buttons_need_the_same_press_and_release() {
        let mut d = Deck::default();
        let mode = Mode::default();
        for key in [
            Key::Orders,
            Key::Command(Cmd::MissionMenu),
            Key::Command(Cmd::TargetNext),
            Key::Scale,
        ] {
            let p = center(&d, key);
            assert_eq!(d.event(SIZE, mode, 7, Started, p), None);
            assert_eq!(d.event(SIZE, mode, 7, Cancelled, p), None);
            assert_eq!(d.event(SIZE, mode, 7, Ended, p), None);
            d.event(SIZE, mode, 7, Started, p);
            assert_eq!(d.event(SIZE, mode, 7, Ended, Pos2::ZERO), None);
            d.event(SIZE, mode, 7, Started, p);
            assert_eq!(d.event(SIZE, mode, 7, Ended, p), Some(key));
        }
    }

    #[test]
    fn flight_touch_keeps_controls_separate_and_inset() {
        for size in [(960, 440), (1280, 720), (2400, 1080), (1024, 768)] {
            for scale in 0..3 {
                for typing in [false, true] {
                    let d = Deck {
                        orders: true,
                        scale,
                        ..Deck::default()
                    };
                    let mode = Mode {
                        chat: true,
                        typing,
                        team: true,
                        over: true,
                        address: 0,
                    };
                    let mut cells = Vec::<Button>::new();
                    d.layout(size, mode, |b| {
                        let rect = b.rect.shrink(0.1);
                        assert!(
                            rect.left() > size.0 as f32 * 0.05
                                && rect.right() < size.0 as f32 * 0.95
                                && rect.top() > size.1 as f32 * 0.05
                                && rect.bottom() < size.1 as f32 * 0.95
                        );
                        for other in &cells {
                            assert!(
                                !rect.intersects(other.rect),
                                "{:?} and {:?} overlap",
                                b.key,
                                other.key
                            );
                        }
                        cells.push(b);
                    });
                    assert!(cells.len() > 20);
                }
            }
        }
    }

    #[test]
    fn flight_touch_chat_preserves_draft_through_scope_switch() {
        use mercs_net::msg::ChatScope;
        for team in [false, true] {
            let mut chat = crate::match_chat::Chat::new(team);
            for (key, text) in [
                (KeyCode::Enter, None),
                (KeyCode::Space, Some("go!")),
                (KeyCode::Backspace, None),
                (KeyCode::Tab, None),
            ] {
                chat.touch(key, text, |_| panic!());
            }
            let mut sent = None;
            chat.touch(KeyCode::Enter, None, |msg| sent = Some(msg));
            let line = sent.unwrap();
            assert_eq!(line.text, "go");
            assert_eq!(
                line.scope,
                if team {
                    ChatScope::Team
                } else {
                    ChatScope::All
                }
            );
            assert!(!chat.typing());
        }
    }
}
