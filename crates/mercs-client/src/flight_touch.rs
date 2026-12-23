//! Layout B. All hit targets and drawing use the same landscape dp space.
//! Contacts capture on down. No motion event is allowed to acquire a button.
use crate::{FlightCommand as Cmd, instrument::Canvas, pad_bindings::PadFrame};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use mercs_sim::command_computer::LEADER_SLOT;
use std::time::{Duration, Instant};
use winit::{event::TouchPhase, keyboard::KeyCode};

fn limited(v: Vec2, max: f32) -> Vec2 {
    v.normalized() * v.length().min(max)
}

/// The third wingman's formation slot, *Point 4* of the lance's menu.
const THIRD_WINGMAN: i32 = 3;

/// The least height MASC's button keeps beside PAUSE, in points: enough for
/// its word and its gauge, and for a finger.
const MASC_LEAST: f32 = 36.;

const HOLD: Duration = Duration::from_millis(300);
/// How long a tap of OPTICS waits for the palette's step to take it before
/// the line says the thermal view is unavailable.
const THERMAL_WAIT: Duration = Duration::from_secs(1);
const SPEED: [f32; 5] = [0.5, 0.75, 1., 1.5, 2.];
const OPACITY: [u8; 4] = [55, 70, 85, 100];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Drive,
    Look,
    Fire,
    Chip,
    Group(usize),
    Jump,
    Command(Cmd),
    Tray,
    Orders,
    Back,
    Address(i32),
    Order(usize),
    Settings,
    Setting(usize, usize),
    Defaults,
    Done,
    Chat(KeyCode),
    Letter(char),
    Shift,
    Disabled,
}
#[derive(Clone, Copy)]
struct Contact {
    id: u64,
    key: Key,
    origin: Pos2,
    last: Pos2,
    since: Instant,
    long: bool,
    dragged: bool,
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Panel {
    #[default]
    Closed,
    Tray,
    Orders,
    Settings,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Preferences {
    left: bool,
    scale: usize,
    opacity: usize,
    speed: usize,
    invert: bool,
    haptics: bool,
    /// **The look area's marker** (its corner marks and "DRAG TO LOOK"),
    /// shown until the area is first dragged and never again on this
    /// device (item 33). A settings file from before the field reads as
    /// not yet used, and keeps its other settings.
    #[serde(default = "shown")]
    look_hint: bool,
}
fn shown() -> bool {
    true
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            left: false,
            scale: 1,
            opacity: 2,
            speed: 2,
            invert: false,
            haptics: true,
            look_hint: true,
        }
    }
}
impl Preferences {
    /// The deck's own settings file, beside the pad's bindings: the
    /// device's, not a career's, so a new career does not bring the look
    /// area's marker back.
    fn file() -> Option<std::path::PathBuf> {
        #[cfg(test)]
        if let Some(file) = tests::FILE.with_borrow(Clone::clone) {
            return Some(file);
        }
        if cfg!(test) {
            return None;
        }
        crate::pad_bindings::path().map(|p| p.with_file_name("flight-touch.json"))
    }
    fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(bytes)
            .ok()
            .filter(|p| p.scale < 3 && p.opacity < OPACITY.len() && p.speed < SPEED.len())
    }
    fn load() -> Self {
        Self::file()
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|b| Self::read(&b))
            .unwrap_or_default()
    }
    fn save(self) {
        if let Some(file) = Self::file()
            && let Some(folder) = file.parent()
            && let Err(e) = std::fs::create_dir_all(folder)
                .and_then(|_| std::fs::write(&file, serde_json::to_vec(&self)?))
        {
            eprintln!("touch settings: {e}");
        }
    }
}
#[derive(Default)]
pub(super) struct Deck {
    held: Vec<Contact>,
    pending: Vec<Key>,
    panel: Panel,
    hidden: bool,
    shift: bool,
    cruise: bool,
    prefs: Preferences,
    density: f32,
    look: Vec2,
    group: usize,
    hover: Option<usize>,
    note: Option<(String, Instant)>,
    /// **A tap of OPTICS waiting to be told**: whether light amplification
    /// was engaged before it, and when it was sent. The palette's step takes
    /// the press on the next frame; [`Self::thermal_said`] reads the result.
    thermal: Option<(bool, Instant)>,
}
#[derive(Default, Clone, Copy)]
struct Mode {
    chat: bool,
    typing: bool,
    team: bool,
    over: bool,
    address: i32,
    hot: bool,
    /// The Mech's MASC (`RULE` 147): `None` without one that works, and then
    /// no control for it.
    masc: Option<Masc>,
    /// Whether a hired aerotech flies (`RULE` 149): the orders' panel has a
    /// button for him then, and his two orders.
    aerotech: bool,
    /// Whether a third wingman flies: the orders' panel has PT 4 for him
    /// then. The original's lance ends at PT 3.
    third_wingman: bool,
    groups: [bool; 5],
}
/// What the MASC's button shows: whether it is engaged, its gauge (`0..=1`,
/// `RULE` 148) and whether that is at the threshold.
#[derive(Clone, Copy, Default)]
struct Masc {
    engaged: bool,
    charge: f32,
    over: bool,
}
#[derive(Clone, Copy)]
struct Button {
    key: Key,
    label: &'static str,
    rect: Rect,
}
/// What a control of the deck does: a command by the pad action's own name
/// and an order by the lance's menu's; `None` for a key that is no control
/// of its own.
fn does(key: Key) -> Option<&'static str> {
    use crate::pad_bindings::PadAction;
    Some(match key {
        Key::Drive => "Drag: legs and throttle",
        Key::Look => "Drag: aim the torso",
        Key::Fire => "Fire the group shown",
        Key::Chip => "Tap: next group. Hold: choose one",
        Key::Jump => PadAction::Jump.label(),
        Key::Command(Cmd::LightAmplification) => "Tap: thermal view. Hold: searchlight",
        Key::Command(command) => PadAction::ALL
            .into_iter()
            .find(|action| Cmd::from_pad(*action) == Some(command))?
            .label(),
        Key::Tray => "More controls",
        Key::Orders => "Orders to the lance",
        Key::Back => "Back to the tray",
        Key::Address(0) => "The order is for all of them",
        Key::Address(LEADER_SLOT) => "The order is for the aerotech",
        Key::Address(_) => "The order is for that wingman",
        Key::Order(command) => *mercs_sim::command_computer::COMMANDS.get(command)?,
        Key::Settings => "Size, side, look speed, haptics",
        Key::Chat(_) => "Message the other players",
        Key::Group(_)
        | Key::Setting(..)
        | Key::Defaults
        | Key::Done
        | Key::Letter(_)
        | Key::Shift
        | Key::Disabled => return None,
    })
}
impl Button {
    fn contains(&self, p: Pos2) -> bool {
        if matches!(self.key, Key::Fire | Key::Jump) {
            self.rect.center().distance(p) <= self.rect.width() / 2.
        } else {
            self.rect.contains(p)
        }
    }
}
/// **The controls a flight's deck lays out and what each does**: on the
/// screen, in the tray and in the orders, each once.
fn glance(mode: Mode) -> Vec<crate::mission_menu::controls::Group> {
    let mode = Mode {
        typing: false,
        over: false,
        hot: true,
        address: 0,
        ..mode
    };
    let mut seen: Vec<Key> = Vec::new();
    let mut groups = Vec::new();
    for (panel, heading) in [
        (Panel::Closed, "On the screen"),
        (Panel::Tray, "In the tray"),
        (Panel::Orders, "The lance's orders"),
    ] {
        let deck = Deck {
            panel,
            ..Deck::default()
        };
        let mut rows = Vec::new();
        deck.layout((960, 440), mode, |button| {
            if let Some(does) = does(button.key)
                && !seen.contains(&button.key)
            {
                seen.push(button.key);
                let label = match button.key {
                    Key::Chip => "G1 to G5",
                    _ => button.label,
                };
                rows.push([does.to_owned(), label.to_owned()]);
            }
        });
        groups.push(crate::mission_menu::controls::Group {
            heading: heading.to_owned(),
            rows,
        });
    }
    groups
}
impl Deck {
    pub fn new(groups: impl Iterator<Item = u8>) -> Self {
        let group = usize::from(groups.filter(|&g| g < 5).min().unwrap_or(0));
        Self {
            group,
            prefs: Preferences::load(),
            ..Default::default()
        }
    }
    pub fn density(&mut self, d: f32) {
        self.density = d;
    }
    pub fn clear(&mut self) {
        self.held.clear();
        self.pending.clear();
        self.panel = Panel::Closed;
        self.shift = false;
        self.cruise = false;
        self.look = Vec2::ZERO;
        self.hover = None;
    }
    fn scale(&self) -> f32 {
        [0.9, 1., 1.12][self.prefs.scale]
    }
    fn unit(&self, size: (u32, u32)) -> f32 {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let density = if self.density > 0. {
            self.density
        } else {
            (h / 440.).min(w / 960.)
        };
        density.min(w / 660.).min(h / 404.).max(0.01)
    }
    fn message(&mut self, text: impl Into<String>) {
        self.note = Some((text.into(), Instant::now() + Duration::from_secs(2)));
    }
    /// **What a hold of OPTICS did**, from the searchlight's switch read
    /// after the command. Every Enhanced flight has it (ADR 0314) on a
    /// device that draws the shadow map it rides on; elsewhere (Classic, the
    /// Low level, `MERCS_SEARCHLIGHT=off`) the command changes nothing, as
    /// the key and the pad's binding do, and the line says so.
    fn searchlight_said(&mut self, available: bool, lit: bool) {
        self.message(match (available, lit) {
            (false, _) => "SEARCHLIGHT UNAVAILABLE",
            (true, true) => "SEARCHLIGHT ON",
            (true, false) => "SEARCHLIGHT OFF",
        });
    }
    /// **What a tap of OPTICS did**, once the palette's step has taken the
    /// press (`pending` false): engaged, or switched off, or refused, which
    /// the sensors' damage does silently; and refused too when no palette
    /// took it within [`THERMAL_WAIT`]. `on` is light amplification's state
    /// now, `None` with no palette. Switching off leaves the flag set until
    /// the fade back clears it, so a press from on is told as off.
    fn thermal_said(&mut self, pending: bool, on: Option<bool>, now: Instant) {
        let Some((before, since)) = self.thermal else {
            return;
        };
        if pending && on.is_some() && now.saturating_duration_since(since) < THERMAL_WAIT {
            return;
        }
        self.thermal = None;
        self.message(match (pending, before, on) {
            (false, true, Some(_)) => "THERMAL OFF",
            (false, false, Some(true)) => "THERMAL ON",
            _ => "THERMAL UNAVAILABLE",
        });
    }
    fn tick(&self) {
        #[cfg(target_os = "android")]
        if self.prefs.haptics {
            crate::android::touch_tick();
        }
    }
    fn layout(&self, size: (u32, u32), mode: Mode, mut add: impl FnMut(Button)) {
        use Key::*;
        if self.hidden && !mode.typing {
            return;
        }
        let unit = self.unit(size);
        let (w, h) = (size.0 as f32 / unit, size.1 as f32 / unit);
        let k = self.scale();
        // Leave cutout room at either end, including after a landscape rotation.
        let (l, r, b) = (44., w - 44., h - 28.);
        let z = b - 236.;
        let fx = (r - 250.).max(w * 0.4 + 56.);
        let fy = b - 10. - 46. * k;
        let chip = fy - 46. * k - 14. - 48.;
        let mut button =
            |key: Key, label: &'static str, x: f32, y: f32, width: f32, height: f32| {
                let mirror = self.prefs.left && !mode.typing && self.panel != Panel::Settings;
                let x = if mirror { w - x - width } else { x };
                add(Button {
                    key,
                    label,
                    rect: Rect::from_min_size(pos2(x * unit, y * unit), vec2(width, height) * unit),
                });
            };
        if mode.typing {
            let key_w = (r - l - 72.) / 10.;
            for (row, letters) in ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm,.?"]
                .iter()
                .enumerate()
            {
                for (i, ch) in letters.chars().enumerate() {
                    button(
                        Letter(if self.shift {
                            ch.to_ascii_uppercase()
                        } else {
                            ch
                        }),
                        "",
                        l + (i as f32 + (10 - letters.len()) as f32 * 0.5) * (key_w + 8.),
                        b - 272. + row as f32 * 56.,
                        key_w,
                        48.,
                    );
                }
            }
            let mut keys = vec![
                (Chat(KeyCode::Escape), "CANCEL"),
                (Shift, "SHIFT"),
                (Letter(' '), "SPACE"),
                (Chat(KeyCode::Backspace), "DEL"),
            ];
            if mode.team {
                keys.push((Chat(KeyCode::Tab), "TEAM/ALL"));
            }
            keys.push((Chat(KeyCode::Enter), "SEND"));
            let dx = (r - l + 8.) / keys.len() as f32;
            for (i, (key, label)) in keys.into_iter().enumerate() {
                button(key, label, l + i as f32 * dx, b - 48., dx - 8., 48.);
            }
            return;
        }
        if self.panel == Panel::Settings {
            let x = w / 2. - 206.;
            let top = (h - 328.) / 2.;
            for (row, labels) in [
                &["LEFT", "RIGHT"][..],
                &["SMALL", "STANDARD", "LARGE"],
                &["55%", "70%", "85%", "100%"],
                &["0.5x", "0.75x", "1x", "1.5x", "2x"],
                &["INVERT Y", "HAPTICS"],
            ]
            .iter()
            .enumerate()
            {
                let dx = 328. / labels.len() as f32;
                for (i, label) in labels.iter().enumerate() {
                    button(
                        Setting(row, i),
                        label,
                        x + 92. + i as f32 * dx,
                        top + row as f32 * 56.,
                        dx - 8.,
                        48.,
                    );
                }
            }
            button(Defaults, "RESTORE DEFAULTS", x, top + 280., 234., 48.);
            button(Done, "DONE", x + 242., top + 280., 170., 48.);
            return;
        }
        button(Drive, "DRIVE", l, z, w * 0.4 - l, 236.);
        button(Look, "DRAG TO LOOK", w * 0.52, z, r - w * 0.52, 236.);
        button(Command(Cmd::MissionMenu), "PAUSE", l, 12., 56., 48.);
        let jump_x = if z - 12. - 80. * k < 68. {
            l + 64.
        } else {
            l + 64. - 40. * k
        };
        button(Jump, "JUMP", jump_x, z - 12. - 80. * k, 80. * k, 80. * k);
        // **MASC** (`RULE` 147), on a Mech that has one: in PAUSE's row, its
        // size and the row's gap (the owner, 2026-12-23: "up beside the pause
        // button as it's not a toggle that needs to be reached often and clear
        // access to the jump control is more important"). Where JUMP reaches up
        // into the row it is a little shorter and higher, not at JUMP's side;
        // only where too little is left of it, the largest size on a short
        // screen, does it stand past JUMP, or where it would then meet the
        // compass, under PAUSE.
        if mode.masc.is_some() {
            let (wide, tall, gap) = (56., 48., 8.);
            let compass = w / 2. - crate::enhanced_hud::compass_half(size) / unit;
            let jump = [jump_x, z - 12. - 80. * k, jump_x + 80. * k];
            let beside = l + wide + gap;
            let over_jump = beside < jump[2] && beside + wide > jump[0];
            // Its foot 4 clear of JUMP, and up to 8 higher than PAUSE for it.
            let foot = if over_jump {
                (jump[1] - 4.).min(12. + tall)
            } else {
                12. + tall
            };
            let top = (foot - 40.).clamp(4., 12.);
            let (x, y, tall) = if foot - top >= MASC_LEAST && beside + wide <= compass {
                (beside, top, foot - top)
            } else if jump[2] + gap + wide <= compass {
                (jump[2] + gap, 12., tall)
            } else {
                (l, 12. + tall + gap, tall)
            };
            button(Command(Cmd::ToggleMasc), "MASC", x, y, wide, tall);
        }
        button(Command(Cmd::TargetNext), "NEXT", r - 64., z - 60., 64., 48.);
        button(
            Tray,
            if self.panel == Panel::Closed {
                "..."
            } else {
                "X"
            },
            r - 120.,
            z - 60.,
            48.,
            48.,
        );
        if mode.hot && self.panel == Panel::Closed {
            button(
                Command(Cmd::ShutdownOverride),
                "OVERRIDE",
                r - 268.,
                z - 60.,
                136.,
                48.,
            );
        }
        if mode.over {
            button(
                Command(Cmd::LeaveMission),
                "EXIT MISSION",
                w / 2. - 90.,
                16.,
                180.,
                56.,
            );
        }
        if self.panel != Panel::Orders {
            button(Fire, "FIRE", fx - 46. * k, fy - 46. * k, 92. * k, 92. * k);
        }
        let x = r - 352.;
        match self.panel {
            Panel::Closed => {
                button(Chip, "", fx - 36., chip, 72., 48.);
                if self.held.iter().any(|c| c.key == Chip && c.long) {
                    let dx = (r - fx + 44.) / 5.;
                    for i in 0..5 {
                        button(
                            Group(i),
                            "",
                            fx - 36. + dx * i as f32,
                            chip - 56.,
                            dx - 8.,
                            48.,
                        );
                    }
                }
            }
            Panel::Tray => {
                for (i, (key, label)) in [
                    (Command(Cmd::Objectives), "GOALS"),
                    (Command(Cmd::NextNavPoint), "NAV"),
                    (Command(Cmd::ToggleView), "VIEW"),
                    (Command(Cmd::RecentreTorso), "CENTER"),
                    (Settings, "CONTROLS"),
                    if mode.chat {
                        (Chat(KeyCode::Enter), "CHAT")
                    } else {
                        (Disabled, "MP ONLY")
                    },
                    (Orders, "ORDERS"),
                    (Command(Cmd::Inspect), "INSPECT"),
                ]
                .into_iter()
                .enumerate()
                {
                    button(
                        key,
                        label,
                        x + (i % 4) as f32 * 88.,
                        z + 4. + (i / 4) as f32 * 56.,
                        80.,
                        48.,
                    );
                }
                // **OPTICS**, the ninth: a tap the thermal view (`L`), a hold
                // the searchlight. Under the second row's third slot, where
                // it moves none of the eight, keeps clear of FIRE (22.5 dp
                // at the largest size), of the drive disc's reach and of the
                // HUD's readouts beside it; under the first slot it would
                // cover FIRE, and a fifth column meets the drive disc.
                button(
                    Command(Cmd::LightAmplification),
                    "OPTICS",
                    x + 2. * 88.,
                    z + 4. + 2. * 56.,
                    80.,
                    48.,
                );
            }
            Panel::Orders => {
                let mut row = vec![
                    (Back, "BACK"),
                    (Address(0), "ALL"),
                    (Address(1), "PT 2"),
                    (Address(2), "PT 3"),
                ];
                if mode.third_wingman {
                    row.push((Address(THIRD_WINGMAN), "PT 4"));
                }
                if mode.aerotech {
                    row.push((Address(LEADER_SLOT), "AERO"));
                }
                // Four of 80, five of 62 or six of 50 in the same width.
                let dx = 352. / row.len() as f32;
                for (i, (key, label)) in row.into_iter().enumerate() {
                    button(key, label, x + i as f32 * dx, z + 18., dx - 8., 48.);
                }
                // The aerotech takes his two orders and no other.
                if mode.aerotech && mode.address == LEADER_SLOT {
                    for (i, label) in [(1, "STRIKE"), (2, "RECALL")] {
                        button(Order(i + 1), label, x + i as f32 * 117., z + 74., 109., 48.);
                    }
                    return;
                }
                for (i, label) in ["AT WILL", "ATTACK", "JOIN", "DEFEND", "BREAK", "SHUT DOWN"]
                    .into_iter()
                    .enumerate()
                {
                    button(
                        Order(i + 1),
                        label,
                        x + (i % 3) as f32 * 117.,
                        z + 74. + (i / 3) as f32 * 56.,
                        109.,
                        48.,
                    );
                }
            }
            Panel::Settings => unreachable!(),
        }
    }
    fn hit(&self, size: (u32, u32), mode: Mode, p: Pos2) -> Option<Key> {
        let mut key = None;
        self.layout(size, mode, |b| {
            if b.contains(p) {
                key = Some(b.key)
            }
        });
        key
    }
    fn holds(&mut self, now: Instant) -> Option<Cmd> {
        let mut command = None;
        let mut hide = false;
        let mut buzz = false;
        for c in &mut self.held {
            if c.long || c.dragged || now.saturating_duration_since(c.since) < HOLD {
                continue;
            }
            match c.key {
                Key::Command(Cmd::MissionMenu) => hide = true,
                // One command a call: a second hold that matured with it
                // acts on the next frame's call.
                Key::Command(Cmd::TargetNext | Cmd::LightAmplification) if command.is_some() => {
                    continue;
                }
                Key::Command(Cmd::TargetNext) => command = Some(Cmd::TargetAtReticle),
                Key::Command(Cmd::LightAmplification) => command = Some(Cmd::Searchlight),
                Key::Chip => {}
                _ => continue,
            }
            c.long = true;
            buzz = true;
        }
        if buzz {
            self.tick();
        }
        if hide {
            self.clear();
            self.hidden = true;
            self.message("CONTROLS HIDDEN  /  TAP TO SHOW");
            return None;
        }
        command
    }
    fn notch(&self, c: Contact, unit: f32) -> bool {
        let v = (c.last - c.origin) / (unit * 67.2 * self.scale());
        v.y < -1.3 && v.x.abs() < 0.5
    }
    fn event(
        &mut self,
        size: (u32, u32),
        mode: Mode,
        id: u64,
        phase: TouchPhase,
        p: Pos2,
    ) -> Option<Key> {
        use Key::*;
        use TouchPhase::*;
        if phase == Cancelled || !p.is_finite() {
            self.clear();
            return None;
        }
        if self.hidden && !mode.typing {
            if phase == Started {
                self.hidden = false;
                self.message("CONTROLS ON");
            }
            return None;
        }
        let unit = self.unit(size);
        if phase == Started {
            if self.held.iter().any(|c| c.id == id) {
                return None;
            }
            let mut hit = self.hit(size, mode, p);
            if matches!(self.panel, Panel::Tray | Panel::Orders)
                && !matches!(
                    hit,
                    Some(
                        Tray | Settings
                            | Disabled
                            | Orders
                            | Back
                            | Address(_)
                            | Order(_)
                            | Chat(_)
                            | Command(
                                Cmd::Inspect
                                    | Cmd::LightAmplification
                                    | Cmd::Objectives
                                    | Cmd::NextNavPoint
                                    | Cmd::ToggleView
                                    | Cmd::RecentreTorso
                            )
                    )
                )
            {
                self.panel = Panel::Closed;
                hit = self.hit(size, mode, p);
            }
            let key = hit?;
            if self.held.iter().any(|c| c.key == key) || matches!(key, Disabled | Group(_)) {
                return None;
            }
            if key == Drive {
                self.cruise = false;
            }
            if matches!(key, Jump | Fire) {
                let pulse = if key == Fire { Group(self.group) } else { Jump };
                if !self.pending.contains(&pulse) {
                    self.pending.push(pulse);
                }
            }
            self.held.push(Contact {
                id,
                key,
                origin: p,
                last: p,
                since: Instant::now(),
                long: false,
                dragged: false,
            });
            return None;
        }
        let index = self.held.iter().position(|c| c.id == id)?;
        let mut c = self.held[index];
        let previous = c;
        c.last = p;
        c.dragged |= p.distance(c.origin) > 8. * unit;
        if matches!(c.key, Look | Fire) && c.dragged {
            self.look += (p - if previous.dragged {
                previous.last
            } else {
                c.origin
            }) / unit;
        }
        if c.key == Look && c.dragged && self.prefs.look_hint {
            self.prefs.look_hint = false;
            self.prefs.save();
        }
        if c.key == Drive && self.notch(c, unit) && !self.notch(previous, unit) {
            self.tick();
        }
        let hit = self.hit(size, mode, p);
        if c.key == Chip && c.long {
            let hover = match hit {
                Some(Group(i)) => Some(i),
                _ => None,
            };
            if hover != self.hover && hover.is_some() {
                self.tick();
            }
            self.hover = hover;
        }
        if phase != Ended {
            self.held[index] = c;
            return None;
        }
        self.held.swap_remove(index);
        if c.key == Drive {
            self.cruise = self.notch(c, unit);
            return None;
        }
        if c.key == Chip && c.long {
            self.group = self.hover.take().unwrap_or(self.group);
            return None;
        }
        if hit != Some(c.key) || c.long || matches!(c.key, Jump | Fire | Look) {
            return None;
        }
        match c.key {
            Chip => {
                if let Some(next) = crate::next_group(mode.groups, Some(self.group as u8)) {
                    self.group = usize::from(next);
                    self.tick();
                }
            }
            Tray => {
                self.panel = if self.panel == Panel::Closed {
                    Panel::Tray
                } else {
                    Panel::Closed
                }
            }
            Back => self.panel = Panel::Tray,
            Orders => self.panel = Panel::Orders,
            Settings => {
                self.clear();
                self.panel = Panel::Settings;
            }
            Done => self.clear(),
            Setting(..) | Defaults => {
                let prefs = &mut self.prefs;
                match c.key {
                    Setting(0, n) => prefs.left = n == 0,
                    Setting(1, n) => prefs.scale = n,
                    Setting(2, n) => prefs.opacity = n,
                    Setting(3, n) => prefs.speed = n,
                    Setting(4, 0) => prefs.invert ^= true,
                    Setting(4, 1) => prefs.haptics ^= true,
                    _ => {
                        *prefs = Preferences {
                            look_hint: prefs.look_hint,
                            ..Preferences::default()
                        }
                    }
                }
                prefs.save();
            }
            Shift => self.shift ^= true,
            key => {
                if !matches!(key, Address(_)) {
                    self.panel = Panel::Closed;
                }
                if matches!(key, Command(Cmd::MissionMenu) | Chat(KeyCode::Enter)) {
                    self.clear();
                }
                return Some(key);
            }
        }
        None
    }
    pub fn stepped(&mut self) {
        self.pending.clear();
    }
    /// Whether the look area's marker is drawn: only until the area's
    /// first drag (item 33), and as before not under a panel or the
    /// group slide. The area itself, its size and its input do not change.
    fn look_hint(&self) -> bool {
        self.prefs.look_hint && self.panel == Panel::Closed && self.hover.is_none()
    }
    pub fn take_look(&mut self) -> (f32, f32) {
        let delta = std::mem::take(&mut self.look) * SPEED[self.prefs.speed];
        (
            -0.6 * delta.x,
            if self.prefs.invert { 0.4 } else { -0.4 } * delta.y,
        )
    }
    pub fn frame(&self, size: (u32, u32)) -> (PadFrame, bool) {
        let mut f = PadFrame::default();
        let mut reverse = false;
        if self.cruise {
            f.connected = true;
            f.throttle_level = Some(1.);
        }
        for &key in &self.pending {
            f.connected = true;
            match key {
                Key::Group(n) => f.groups[n] = true,
                Key::Jump => f.jump = true,
                _ => {}
            }
        }
        for c in &self.held {
            let delta = (c.last - c.origin) / (self.unit(size) * self.scale());
            f.connected = true;
            match c.key {
                Key::Fire => f.groups[self.group] = true,
                Key::Drive => {
                    let axis = |x: f32| x.signum() * ((x.abs() / 67.2 - 0.12) / 0.88).clamp(0., 1.);
                    f.turn = -axis(delta.x);
                    f.throttle_level = Some(axis(delta.y).abs());
                    reverse = delta.y > 8.;
                }
                Key::Jump => {
                    f.jump = true;
                    if delta.length() > 8. {
                        if delta.x.abs() > delta.y.abs() {
                            f.jet_left = delta.x < 0.;
                            f.jet_right = !f.jet_left;
                        } else {
                            f.jet_forward = delta.y < 0.;
                            f.jet_back = !f.jet_forward;
                        }
                    }
                }
                _ => {}
            }
        }
        (f, reverse)
    }

    fn paint(&self, c: &mut Canvas<'_>, mode: Mode) {
        use Key::*;
        let size = c.size;
        let u = self.unit(size);
        let width = size.0 as f32;
        let mid = pos2(width * 0.5, size.1 as f32 * 0.5);
        let opacity = OPACITY[self.prefs.opacity] as u16;
        let tone = |r, g, b, a: u16| [r, g, b, (a * opacity / 100) as u8];
        let gold = tone(242, 178, 51, 255);
        let white = tone(246, 241, 225, 255);
        let muted = tone(197, 205, 211, 170);
        let dark = tone(9, 14, 18, 212);
        let bounds = |r: Rect| [r.left(), r.top(), r.right(), r.bottom()];
        let point = |p: Pos2| [p.x, p.y];
        if self.panel == Panel::Settings {
            c.fill_rect(
                bounds(Rect::from_center_size(mid, vec2(440., 378.) * u)),
                12. * u,
                [7, 12, 16, 244],
            );
            c.text_centred(
                point(mid - vec2(0., 177.) * u),
                12. * u,
                "TOUCH CONTROLS   /   HOLD PAUSE TO HIDE",
                gold,
            );
            for (i, label) in ["HAND", "SIZE", "OPACITY", "LOOK SPEED", "TOGGLES"]
                .iter()
                .enumerate()
            {
                c.text_centred(
                    point(mid + vec2(-164., -140. + 56. * i as f32) * u),
                    11. * u,
                    label,
                    muted,
                );
            }
        }
        if self.panel == Panel::Orders {
            let x = if self.prefs.left {
                224. * u
            } else {
                width - 224. * u
            };
            c.text_centred(
                [x, size.1 as f32 - 256. * u],
                12. * u,
                "ORDERS  /  RECIPIENT",
                gold,
            );
        }
        self.layout(size, mode, |b| {
            let held = self.held.iter().find(|a| a.key == b.key);
            let center = b.rect.center();
            let p = self.prefs;
            let selected = match b.key {
                Address(n) => mode.address == n,
                Shift => self.shift,
                Group(n) => self.hover == Some(n) || self.group == n,
                Setting(0, n) => n == usize::from(!p.left),
                Setting(1, n) => n == p.scale,
                Setting(2, n) => n == p.opacity,
                Setting(3, n) => n == p.speed,
                Setting(4, 0) => p.invert,
                Setting(4, _) => p.haptics,
                Tray => self.panel != Panel::Closed,
                Command(Cmd::ToggleMasc) => mode.masc.is_some_and(|masc| masc.engaged),
                _ => false,
            };
            let lit = held.is_some() || selected;
            let ink = if b.key == Disabled || matches!(b.key,Group(n) if !mode.groups[n]) {
                muted
            } else if lit || matches!(b.key, Fire | Chip) {
                gold
            } else {
                white
            };
            if matches!(b.key, Drive | Look) {
                if b.key == Drive {
                    // The drive area still captures a press anywhere in it.
                    // Only the driving thumb supplies a centre for the stick.
                    if let Some(a) = held {
                        let at = a.origin;
                        let radius = 84. * u * self.scale();
                        c.disc(point(at), radius, tone(10, 15, 19, 65));
                        c.circle(point(at), radius, 1.5 * u, gold);
                        c.circle(point(at), radius * 0.12, u, muted);
                        let displacement = limited(a.last - at, radius * 0.8);
                        c.disc(point(at + displacement), 19. * u, tone(247, 178, 55, 196));
                        c.text_centred(
                            [at.x, at.y - radius - 9. * u],
                            12. * u,
                            "CRUISE",
                            if self.notch(*a, u) { gold } else { muted },
                        );
                    } else if self.cruise {
                        c.text_centred(
                            [center.x, center.y + 32. * u],
                            13. * u,
                            "CRUISE  /  TAP TO END",
                            gold,
                        );
                    }
                } else if self.look_hint() {
                    let x = if p.left {
                        b.rect.left() + 96. * u
                    } else {
                        b.rect.right() - 96. * u
                    };
                    for sign in [-1., 1.] {
                        for sy in [-1., 1.] {
                            let q = pos2(x + sign * 84. * u, center.y + sy * 64. * u);
                            c.line(point(q), point(q - vec2(sign * 14. * u, 0.)), u, muted);
                            c.line(point(q), point(q - vec2(0., sy * 14. * u)), u, muted);
                        }
                    }
                    c.text_centred([x, center.y + 47. * u], 11. * u, b.label, muted);
                }
                return;
            }
            let round = matches!(b.key, Jump | Fire);
            let r = if round {
                b.rect.shrink(8. * u * self.scale())
            } else {
                b.rect
            };
            let radius = if round { r.width() / 2. } else { 7. * u };
            let alert = b.key == Command(Cmd::ShutdownOverride);
            c.fill_rect(
                bounds(r),
                radius,
                if alert {
                    tone(185, 39, 38, 255)
                } else if lit {
                    tone(102, 66, 15, 230)
                } else {
                    dark
                },
            );
            // The MASC's gauge along its button's foot, its threshold ticked.
            if b.key == Command(Cmd::ToggleMasc)
                && let Some(masc) = mode.masc.filter(|masc| masc.charge > 0.0)
            {
                let (left, right) = (r.left() + 8. * u, r.right() - 8. * u);
                let (top, foot) = (r.bottom() - 11. * u, r.bottom() - 6. * u);
                let at = |share: f32| left + (right - left) * share;
                c.fill_rect([left, top, right, foot], 0., tone(40, 46, 50, 255));
                let fill = if masc.over {
                    tone(225, 52, 44, 255)
                } else {
                    gold
                };
                c.fill_rect([left, top, at(masc.charge.min(1.)), foot], 0., fill);
                c.line(
                    [at(0.75), top - 2. * u],
                    [at(0.75), foot + 2. * u],
                    1.5 * u,
                    white,
                );
            }
            c.stroke_rect(
                bounds(r),
                if lit { 2.5 * u } else { u },
                radius,
                if alert { white } else { ink },
            );
            if matches!(
                b.key,
                Chip | Command(Cmd::MissionMenu | Cmd::TargetNext | Cmd::LightAmplification)
            ) {
                c.line(
                    [r.right() - 12. * u, r.top() + 5. * u],
                    [r.right() - 5. * u, r.top() + 12. * u],
                    2. * u,
                    gold,
                );
            }
            let text = match b.key {
                Letter(ch) if ch != ' ' => ch.to_string(),
                Chip => format!("G{}", self.group + 1),
                Group(i) => format!("G{}", i + 1),
                _ => b.label.to_owned(),
            };
            let px = if matches!(b.key, Chip | Fire | Group(_)) {
                19.
            } else {
                13.
            } * u;
            let fit = (r.width() - 6. * u) / c.atlas.width(px, &text).max(1.);
            let sub = match b.key {
                Fire => Some(format!("G{}", self.group + 1)),
                Jump => Some("STEER".into()),
                Command(Cmd::TargetNext) => Some("TARGET".into()),
                Command(Cmd::LightAmplification) => Some("SEARCHLIGHT".into()),
                Command(Cmd::ShutdownOverride) => Some("SHUTDOWN COMING".into()),
                _ => None,
            };
            let y = if sub.is_some() || b.key == Chip {
                center.y - 6. * u
            } else {
                center.y
            };
            c.text_centred([center.x, y], px * fit.min(1.), &text, ink);
            if let Some(sub) = sub {
                let fit = (r.width() - 6. * u) / c.atlas.width(10. * u, &sub).max(1.);
                c.text_centred(
                    [center.x, center.y + 11. * u],
                    10. * u * fit.min(1.),
                    &sub,
                    white,
                );
            }
            if b.key == Chip {
                for (i, used) in mode.groups.iter().enumerate() {
                    let at = [center.x + (i as f32 - 2.) * 10. * u, center.y + 12. * u];
                    let col = if i == self.group { gold } else { muted };
                    if *used {
                        c.disc(at, 3. * u, col);
                    } else {
                        c.circle(at, 3. * u, u, col);
                    }
                }
            }
            if b.key == Jump
                && let Some(a) = held
            {
                c.circle(point(a.origin), 64. * u, u, gold);
                c.disc(
                    point(a.origin + limited(a.last - a.origin, 51. * u)),
                    10. * u,
                    gold,
                );
            }
            if b.key == Group(0)
                && let Some(n) = self.hover
            {
                let readout = center + vec2(if p.left { 64. } else { -64. }, 0.) * u;
                c.disc(point(readout), 30. * u, dark);
                c.text_centred(point(readout), 24. * u, &format!("G{}", n + 1), gold);
            }
        });
        if let Some((text, until)) = &self.note
            && Instant::now() < *until
        {
            c.text_centred([mid.x, 40. * u], 14. * u, text, gold);
        }
    }
}

impl crate::Client {
    fn touch_mode(&self) -> Mode {
        let chat = self.net.as_ref().and_then(|n| n.chat.as_ref());
        let mech = &self.runtime.pilots[0].mech;
        let mut groups = [false; 5];
        for slot in &mech.slots {
            if !slot.destroyed
                && slot.mount.class.player_selectable
                && let Some(group) = groups.get_mut(usize::from(slot.mount.group))
            {
                *group = true;
            }
        }
        Mode {
            chat: chat.is_some(),
            team: chat.is_some_and(crate::match_chat::Chat::team_enabled),
            typing: self.typing(),
            over: self.runtime.mission_over(),
            address: self.addressed.0,
            hot: mech.heat.overheat_since.is_some()
                && !mech.heat.shut_down
                && !mech.heat.shutdown_inhibited,
            masc: mech.masc.map(|masc| Masc {
                engaged: masc.engaged,
                charge: masc.charge_share(),
                over: masc.over_threshold(),
            }),
            aerotech: self.runtime.hired_fighter.is_some(),
            third_wingman: self.runtime.ai.iter().any(|mate| {
                mate.group == self.runtime.pilots[0].group && mate.formation_slot == THIRD_WINGMAN
            }),
            groups,
        }
    }
    /// **The deck's controls and what each does**, for the pause menu's
    /// CONTROLS page ([`glance`]).
    pub fn touch_glance(&self) -> Vec<crate::mission_menu::controls::Group> {
        glance(self.touch_mode())
    }
    pub fn paint_touch(&self, c: &mut Canvas<'_>) {
        self.deck.paint(c, self.touch_mode());
    }
    /// Light amplification's state (the thermal view), `None` with no
    /// palette to hold it.
    fn thermal_engaged(&self) -> Option<bool> {
        self.palette
            .as_ref()
            .map(mercs_app::palette_flash::PaletteState::light_amplification)
    }
    /// **`MERCS_SELFTEST_TOUCH=<press>,...`**: a self-test's presses on the
    /// overlay before its frames, through the deck's own input path, for
    /// stills: `tray` taps the tray's button, `optics` taps OPTICS and
    /// `optics-hold` holds it, `orders` opens the orders from the tray and
    /// `aero` addresses the aerotech there. The two commands they can send
    /// are carried out as `App::command` carries them out.
    pub fn selftest_touch(&mut self, size: (u32, u32)) {
        let Ok(words) = std::env::var("MERCS_SELFTEST_TOUCH") else {
            return;
        };
        for (id, word) in (1000..).zip(words.split(',').map(str::trim)) {
            let optics = Key::Command(Cmd::LightAmplification);
            let (key, hold) = match word {
                "tray" => (Key::Tray, false),
                "optics" => (optics, false),
                "optics-hold" => (optics, true),
                "orders" => (Key::Orders, false),
                "aero" => (Key::Address(LEADER_SLOT), false),
                _ => {
                    println!(
                        "selftest: touch: {word:?} is not tray, optics, optics-hold, orders or aero"
                    );
                    continue;
                }
            };
            let mode = self.touch_mode();
            let mut at = None;
            self.deck.layout(size, mode, |b| {
                if b.key == key {
                    at = Some(b.rect.center());
                }
            });
            let Some(at) = at else {
                println!("selftest: touch: {word}: its button is not on the screen");
                continue;
            };
            self.deck.event(size, mode, id, TouchPhase::Started, at);
            let held = if hold {
                self.deck.holds(Instant::now() + HOLD)
            } else {
                None
            };
            let tapped = match self.deck.event(size, mode, id, TouchPhase::Ended, at) {
                Some(Key::Command(cmd)) => Some(cmd),
                Some(Key::Address(slot)) => {
                    self.addressed = crate::AddressedPoint(slot);
                    None
                }
                _ => None,
            };
            for cmd in held.into_iter().chain(tapped) {
                match cmd {
                    Cmd::LightAmplification => {
                        self.image_enhancement = false;
                        self.light_amplification_pressed = true;
                    }
                    Cmd::Searchlight => self.searchlight.toggle(),
                    _ => {}
                }
                println!(
                    "selftest: touch: {word} sent {cmd:?} (searchlight available {}, lit {})",
                    self.searchlight.available(),
                    self.searchlight.lit()
                );
            }
        }
    }
}

impl crate::App {
    pub fn touch_holds(&mut self) {
        if let Some(cmd) = self.client.deck.holds(Instant::now()) {
            self.command(cmd);
            if cmd == Cmd::Searchlight {
                let switch = &self.client.searchlight;
                let (available, lit) = (switch.available(), switch.lit());
                self.client.deck.searchlight_said(available, lit);
            }
        }
        let pending = self.client.light_amplification_pressed;
        let on = self.client.thermal_engaged();
        self.client.deck.thermal_said(pending, on, Instant::now());
    }
    pub fn touch_flight(&mut self, t: &winit::event::Touch) {
        self.touch_holds();
        let mode = self.client.touch_mode();
        let size = (self.frame.width, self.frame.height);
        let group = self.client.deck.group;
        let key = self.client.deck.event(
            size,
            mode,
            t.id,
            t.phase,
            pos2(t.location.x as f32, t.location.y as f32),
        );
        if group != self.client.deck.group {
            let selected = self.client.deck.group;
            let index = self.client.runtime.pilots[0]
                .mech
                .slots
                .iter()
                .position(|s| {
                    usize::from(s.mount.group) == selected
                        && !s.destroyed
                        && s.mount.class.player_selectable
                });
            if index.is_some() {
                self.client.select_weapon(index);
            }
        }
        match key {
            Some(Key::Command(cmd)) => {
                if cmd == Cmd::LightAmplification {
                    let before = self.client.thermal_engaged() == Some(true);
                    self.client.deck.thermal = Some((before, Instant::now()));
                }
                self.command(cmd);
            }
            Some(Key::Address(slot)) => {
                self.client.addressed = crate::AddressedPoint(slot);
                self.client.sim_input(crate::SimInput::AddressPoint(slot));
            }
            Some(Key::Order(command)) => {
                let addressee = self.client.addressed.0;
                self.client
                    .sim_input(crate::SimInput::IssueOrder { addressee, command });
            }
            Some(key @ (Key::Chat(_) | Key::Letter(_))) => {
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
                    self.keys = self.keys.released();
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
    thread_local! {
        /// A test's own settings file; without one a test saves nothing.
        pub(super) static FILE: std::cell::RefCell<Option<std::path::PathBuf>> =
            const { std::cell::RefCell::new(None) };
    }
    /// **Item 33**: a fresh device shows the look area's marker; the first
    /// drag in the area removes it and saves that at once; it stays gone in
    /// a new deck (a restart, a new mission, a new career) and through
    /// RESTORE DEFAULTS; and the area takes drags over its whole rectangle
    /// before and after.
    #[test]
    fn flight_touch_look_marker_shows_until_the_first_drag_and_is_remembered() {
        let folder = std::env::temp_dir().join(format!("mercs-item33-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let file = folder.join("flight-touch.json");
        FILE.set(Some(file.clone()));
        let m = Mode::default();
        let mut d = Deck::new(std::iter::empty());
        assert!(d.look_hint(), "a fresh device shows the marker");
        let area = |d: &Deck| {
            let mut r = None;
            d.layout(SIZE, m, |b| {
                if b.key == Key::Look {
                    r = Some(b.rect)
                }
            });
            r.unwrap()
        };
        let before = area(&d);
        // A point of the look area no other control covers.
        let inside = pos2(1690., 650.);
        assert!(before.contains(inside));
        assert_eq!(d.hit(SIZE, m, inside), Some(Key::Look));
        // A tap is not a drag: the marker stays, and nothing is written.
        d.event(SIZE, m, 1, Started, inside);
        d.event(SIZE, m, 1, Ended, inside);
        assert!(d.look_hint() && !file.exists());
        // The first drag: the view moves, the marker goes, the file says so.
        d.event(SIZE, m, 1, Started, inside);
        d.event(SIZE, m, 1, Moved, inside + vec2(-120., 0.));
        assert_ne!(d.take_look(), (0., 0.), "the drag turns the view");
        assert!(!d.look_hint(), "one look drag removes the marker");
        let saved = Preferences::read(&std::fs::read(&file).expect("saved at once")).unwrap();
        assert!(!saved.look_hint);
        d.event(SIZE, m, 1, Ended, inside);
        // A new deck on this device: a restart, the next mission, a new career.
        let mut again = Deck::new(std::iter::empty());
        assert!(!again.look_hint(), "it stays gone after a restart");
        // RESTORE DEFAULTS resets the listed settings and not the marker.
        again.prefs.speed = 4;
        again.panel = Panel::Settings;
        let defaults = center(&again, Key::Defaults);
        again.event(SIZE, m, 2, Started, defaults);
        again.event(SIZE, m, 2, Ended, defaults);
        assert_eq!(again.prefs.speed, Preferences::default().speed);
        assert!(!again.prefs.look_hint);
        again.clear();
        // The area is the same rectangle and still takes its drags.
        assert_eq!(area(&again), before);
        assert_eq!(again.hit(SIZE, m, inside), Some(Key::Look));
        let _ = again.take_look();
        again.event(SIZE, m, 3, Started, inside);
        again.event(SIZE, m, 3, Moved, inside + vec2(0., 90.));
        again.event(SIZE, m, 3, Ended, inside + vec2(0., 90.));
        assert_ne!(again.take_look(), (0., 0.), "the area still turns the view");
        FILE.set(None);
        let _ = std::fs::remove_dir_all(&folder);
    }
    /// A settings file written before the marker's field keeps its
    /// settings and reads as not yet used.
    #[test]
    fn flight_touch_settings_from_before_the_marker_keep_their_values() {
        let old = br#"{"left":true,"scale":2,"opacity":3,"speed":4,"invert":true,"haptics":false}"#;
        let p = Preferences::read(old).expect("an older file is read");
        assert_eq!(
            p,
            Preferences {
                left: true,
                scale: 2,
                opacity: 3,
                speed: 4,
                invert: true,
                haptics: false,
                look_hint: true,
            }
        );
        let written = serde_json::to_vec(&Preferences {
            look_hint: false,
            ..p
        })
        .unwrap();
        assert!(!Preferences::read(&written).unwrap().look_hint);
    }
    fn center(d: &Deck, k: Key) -> Pos2 {
        let mut p = None;
        d.layout(SIZE, Mode::default(), |b| {
            if b.key == k {
                p = Some(b.rect.center())
            }
        });
        p.unwrap()
    }

    /// **The CONTROLS page names every control the deck lays out**, each
    /// once, with what it does; MASC and the aerotech's only on a flight
    /// that has them.
    #[test]
    fn flight_touch_the_controls_page_names_every_control() {
        let labels = |mode| -> Vec<String> {
            super::glance(mode)
                .into_iter()
                .flat_map(|group| group.rows)
                .map(|[does, label]| {
                    assert!(!does.is_empty() && !label.is_empty(), "{does:?} {label:?}");
                    label
                })
                .collect()
        };
        let plain = labels(Mode::default());
        for label in ["DRIVE", "FIRE", "G1 to G5", "PAUSE", "OPTICS", "ATTACK"] {
            assert_eq!(plain.iter().filter(|l| *l == label).count(), 1, "{label}");
        }
        assert!(!plain.iter().any(|l| l == "MASC" || l == "AERO"));
        let full = labels(Mode {
            masc: Some(Masc::default()),
            aerotech: true,
            chat: true,
            ..Mode::default()
        });
        for label in ["MASC", "AERO", "CHAT"] {
            assert!(full.iter().any(|l| l == label), "{label}");
        }
    }

    #[test]
    fn flight_touch_drive_disc_needs_its_own_finger() {
        use crate::instrument::{DISC, GlyphAtlas};
        let mut atlas = GlyphAtlas::new();
        let mode = Mode::default();
        let mut visible = |deck: &Deck| {
            let mut canvas = Canvas::new(SIZE, &mut atlas);
            deck.paint(&mut canvas, mode);
            canvas.instances.iter().any(|i| {
                i.kind == DISC && (i.p[2] - 84.0 * deck.unit(SIZE) * deck.scale()).abs() < 0.01
            })
        };
        for left in [false, true] {
            let mut d = Deck::default();
            d.prefs.left = left;
            let at = center(&d, Key::Drive);
            assert_eq!(d.hit(SIZE, mode, at), Some(Key::Drive));
            assert!(!visible(&d), "no idle stick");
            d.event(SIZE, mode, 1, Started, center(&d, Key::Fire));
            assert!(!visible(&d), "another button cannot reveal it");
            for end in [Ended, Cancelled] {
                d.event(SIZE, mode, 2, Started, at);
                assert!(visible(&d));
                d.event(SIZE, mode, 2, Moved, at + vec2(50., 0.));
                assert!(visible(&d));
                d.event(SIZE, mode, 2, end, at);
                assert!(!visible(&d));
            }
            d.cruise = true;
            assert!(!visible(&d), "cruise keeps its label alone");
        }
    }

    #[test]
    fn flight_touch_captures_and_releases_independent_fingers() {
        let mut d = Deck::default();
        let m = Mode::default();
        let drive = center(&d, Key::Drive);
        let look = pos2(1690., 650.);
        let fire = center(&d, Key::Fire);
        for (id, p) in [(0, drive), (1, look)] {
            d.event(SIZE, m, id, Started, p);
        }
        assert_eq!(d.frame(SIZE).0.throttle_level, Some(0.));
        d.event(SIZE, m, 0, Moved, drive + vec2(-150., 150.));
        d.event(SIZE, m, 1, Moved, fire);
        let (frame, reverse) = d.frame(SIZE);
        assert!(frame.turn > 0.99 && reverse && frame.throttle_level == Some(1.));
        assert!(!frame.groups[0]);
        assert!(d.take_look().0 > 0.);
        assert_eq!(d.take_look(), (0., 0.));
        d.event(SIZE, m, 1, Ended, fire);
        d.event(SIZE, m, 2, Started, fire);
        d.event(SIZE, m, 2, Moved, look);
        assert!(d.take_look().0 < 0. && d.frame(SIZE).0.groups[0]);
        d.event(SIZE, m, 2, Cancelled, look);
        d.event(SIZE, m, 0, Moved, drive);
        assert!(!d.frame(SIZE).0.connected);
    }
    #[test]
    fn flight_touch_short_taps_survive_only_until_a_step() {
        let mut d = Deck::default();
        for key in [Key::Jump, Key::Fire] {
            let p = center(&d, key);
            d.event(SIZE, Mode::default(), 1, Started, p);
            d.event(SIZE, Mode::default(), 1, Ended, p);
        }
        assert!(d.frame(SIZE).0.jump && d.frame(SIZE).0.groups[0]);
        d.stepped();
        assert!(!d.frame(SIZE).0.connected);
    }
    #[test]
    fn flight_touch_cruise_steer_and_hide() {
        let mut d = Deck::default();
        let mode = Mode::default();
        let p = center(&d, Key::Drive);
        d.event(SIZE, mode, 1, Started, p);
        d.event(SIZE, mode, 1, Ended, p - vec2(0., 220.));
        assert!(d.cruise);
        let j = center(&d, Key::Jump);
        d.event(SIZE, mode, 2, Started, j);
        d.event(SIZE, mode, 2, Moved, j + vec2(50., 0.));
        assert!(d.frame(SIZE).0.jet_right);
        let pause = center(&d, Key::Command(Cmd::MissionMenu));
        d.event(SIZE, mode, 1, Started, pause);
        d.holds(Instant::now() + HOLD);
        assert!(d.hidden && !d.cruise && !d.frame(SIZE).0.connected);
        d.event(SIZE, mode, 3, Started, j);
        assert!(!d.hidden && !d.frame(SIZE).0.jump);
    }
    #[test]
    fn flight_touch_long_hold_slides_or_cancels() {
        let mut d = Deck::default();
        let m = Mode {
            groups: [true, false, true, false, false],
            ..Default::default()
        };
        let p = center(&d, Key::Chip);
        d.event(SIZE, m, 1, Started, p);
        d.event(SIZE, m, 1, Ended, p);
        assert_eq!(d.group, 2);
        for expected in [None, Some(4)] {
            d.event(SIZE, m, 1, Started, p);
            d.holds(Instant::now() + HOLD);
            let end = expected.map_or(Pos2::ZERO, |i| center(&d, Key::Group(i)));
            d.event(SIZE, m, 1, Moved, end);
            d.event(SIZE, m, 1, Ended, end);
            assert_eq!(d.group, expected.unwrap_or(2));
        }
        let next = center(&d, Key::Command(Cmd::TargetNext));
        d.event(SIZE, m, 1, Started, next);
        assert_eq!(d.holds(Instant::now() + HOLD), Some(Cmd::TargetAtReticle));
        assert_eq!(d.event(SIZE, m, 1, Ended, next), None);
    }
    /// **PT 4 is there only with a third wingman** (the owner, 23 December
    /// 2026), before the aerotech's, addresses him, and gives him all six
    /// orders; every button of the row stays wide enough for a finger.
    #[test]
    fn the_orders_have_a_fourth_point_only_with_a_third_wingman() {
        let deck = Deck {
            panel: Panel::Orders,
            ..Default::default()
        };
        let row = |third_wingman: bool, aerotech: bool| {
            let mode = Mode {
                third_wingman,
                aerotech,
                address: THIRD_WINGMAN,
                ..Default::default()
            };
            let (mut points, mut orders) = (Vec::new(), 0);
            deck.layout(SIZE, mode, |b| match b.key {
                Key::Address(slot) => {
                    assert!(b.rect.width() >= 47.9 * deck.unit(SIZE), "{}", b.label);
                    points.push((slot, b.label));
                }
                Key::Order(_) => orders += 1,
                _ => {}
            });
            assert_eq!(orders, 6, "all his orders");
            points
        };
        let plain = [(0, "ALL"), (1, "PT 2"), (2, "PT 3")];
        assert_eq!(row(false, false), plain);
        assert_eq!(row(true, false), [&plain[..], &[(3, "PT 4")]].concat());
        assert_eq!(
            row(true, true),
            [&plain[..], &[(3, "PT 4"), (LEADER_SLOT, "AERO")]].concat()
        );
        assert_eq!(
            mercs_sim::command_computer::point_number(THIRD_WINGMAN),
            4,
            "the number the lance's menu has for him"
        );
    }
    /// **The orders' panel has the hired aerotech's button only where he
    /// flies**, and his two orders once he is addressed (`RULE` 149).
    #[test]
    fn the_orders_have_the_aerotech_only_when_he_flies() {
        let deck = Deck {
            panel: Panel::Orders,
            ..Default::default()
        };
        let keys = |aerotech: bool, address: i32| {
            let mode = Mode {
                aerotech,
                address,
                ..Default::default()
            };
            let mut keys = Vec::new();
            deck.layout(SIZE, mode, |b| keys.push(b.key));
            keys
        };
        let orders = |keys: &[Key]| -> Vec<usize> {
            let orders = keys.iter().filter_map(|key| match key {
                Key::Order(order) => Some(*order),
                _ => None,
            });
            orders.collect()
        };
        let aero = Key::Address(LEADER_SLOT);
        assert!(!keys(false, 0).contains(&aero));
        assert_eq!(orders(&keys(false, LEADER_SLOT)), [1, 2, 3, 4, 5, 6]);
        assert!(keys(true, 0).contains(&aero));
        assert_eq!(orders(&keys(true, 0)), [1, 2, 3, 4, 5, 6]);
        assert_eq!(orders(&keys(true, LEADER_SLOT)), [2, 3]);
        let taken = [2, 3].map(|n| {
            mercs_sim::command_computer::order_for_command(n)
                .unwrap()
                .state
        });
        assert!(
            taken
                .into_iter()
                .all(mercs_sim::command_computer::leader_takes)
        );
    }
    #[test]
    fn flight_touch_buttons_need_the_same_press_and_release() {
        let mut d = Deck::default();
        let mode = Mode::default();
        for key in [
            Key::Command(Cmd::MissionMenu),
            Key::Command(Cmd::TargetNext),
        ] {
            let p = center(&d, key);
            d.event(SIZE, mode, 1, Started, p);
            assert_eq!(d.event(SIZE, mode, 1, Ended, Pos2::ZERO), None);
            d.event(SIZE, mode, 1, Started, p);
            assert_eq!(d.event(SIZE, mode, 1, Ended, p), Some(key));
        }
    }
    #[test]
    fn flight_touch_keeps_controls_separate_and_inset() {
        for size in [(960, 440), (1280, 720), (2400, 1080), (1024, 768)] {
            for scale in 0..3 {
                for left in [true, false] {
                    for panel in [Panel::Closed, Panel::Orders, Panel::Tray, Panel::Settings] {
                        let d = Deck {
                            panel,
                            prefs: Preferences {
                                scale,
                                left,
                                ..Default::default()
                            },
                            ..Default::default()
                        };
                        for typing in [true, false] {
                            let mut cells = Vec::<Button>::new();
                            let m = Mode {
                                typing,
                                chat: true,
                                team: true,
                                hot: true,
                                masc: Some(Masc::default()),
                                aerotech: true,
                                third_wingman: true,
                                over: true,
                                ..Default::default()
                            };
                            d.layout(size, m, |b| {
                                if matches!(b.key, Key::Drive | Key::Look) {
                                    return;
                                }
                                let r = b.rect;
                                let u = d.unit(size);
                                assert!(r.width().min(r.height()) >= 47.9 * u);
                                assert!(
                                    r.left() >= 24. * u
                                        && r.right() <= size.0 as f32 - 24. * u
                                        && r.bottom() <= size.1 as f32 - 20. * u
                                );
                                for other in &cells {
                                    assert!(
                                        !r.shrink(0.1).intersects(other.rect),
                                        "{:?} {:?} {size:?}",
                                        b.key,
                                        other.key
                                    );
                                }
                                cells.push(b);
                            });
                        }
                    }
                }
            }
        }
    }
    /// **The MASC's button** is there on a Mech that has one and on no
    /// other, moves nothing else, and a tap sends its command.
    #[test]
    fn flight_touch_shows_masc_only_on_a_mech_that_has_it() {
        const MASC: Key = Key::Command(Cmd::ToggleMasc);
        let size = (2400, 1080);
        let d = Deck::default();
        let buttons = |masc| {
            let mut all = Vec::new();
            let mode = Mode {
                masc,
                ..Default::default()
            };
            d.layout(size, mode, |b| all.push((b.key, b.rect)));
            all
        };
        let without = buttons(None);
        assert!(without.iter().all(|b| b.0 != MASC));
        for engaged in [false, true] {
            let masc = Some(Masc {
                engaged,
                ..Default::default()
            });
            let with = buttons(masc);
            let rest: Vec<_> = with.iter().copied().filter(|b| b.0 != MASC).collect();
            assert_eq!(rest, without, "nothing moved");
            let at = with.iter().find(|b| b.0 == MASC).expect("there").1.center();
            let mode = Mode {
                masc,
                ..Default::default()
            };
            assert_eq!(d.hit(size, mode, at), Some(MASC));
        }
    }

    /// **The MASC's button stands beside PAUSE** (the owner, 2026-12-23) on
    /// the screens the game is played on, in either hand and at every size:
    /// PAUSE's size, its row, the row's gap; clear of the compass and of every
    /// other control; every other control where a Mech without MASC has it.
    #[test]
    fn flight_touch_masc_stands_beside_pause() {
        const MASC: Key = Key::Command(Cmd::ToggleMasc);
        const PAUSE: Key = Key::Command(Cmd::MissionMenu);
        // The phone, by its own density and by the frame's; a 16:9 phone; a
        // 4:3 and a 16:10 tablet.
        for (size, density) in [
            ((2772, 1272), 0.),
            ((2772, 1272), 3.),
            ((2772, 1272), 3.5),
            ((1920, 1080), 0.),
            ((1920, 1080), 2.625),
            ((2048, 1536), 0.),
            ((2048, 1536), 2.),
            ((2560, 1600), 0.),
            ((2560, 1600), 2.),
        ] {
            for scale in 0..3 {
                for left in [false, true] {
                    let case = format!("{size:?} at {density}, size {scale}, left {left}");
                    let d = Deck {
                        density,
                        prefs: Preferences {
                            scale,
                            left,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    let layout = |masc: Option<Masc>| {
                        let mode = Mode {
                            masc,
                            hot: true,
                            over: true,
                            ..Default::default()
                        };
                        let mut all = Vec::<Button>::new();
                        d.layout(size, mode, |b| all.push(b));
                        all
                    };
                    let with = layout(Some(Masc::default()));
                    let without = layout(None);
                    let find = |key| with.iter().find(|b| b.key == key).unwrap().rect;
                    let (masc, pause, u) = (find(MASC), find(PAUSE), d.unit(size));
                    assert!((masc.width() - pause.width()).abs() < 0.1, "{case}");
                    let gap = if left {
                        pause.left() - masc.right()
                    } else {
                        masc.left() - pause.right()
                    };
                    let above = (pause.top() - masc.top()) / u;
                    let beside = (gap / u - 8.).abs() < 0.1 && (-0.1..8.1).contains(&above);
                    // Beside PAUSE at every size but the largest, whose JUMP can
                    // leave too little of the row.
                    assert!(beside || scale == 2, "{case}: {masc:?} by {pause:?}");
                    let tall = masc.height() / u;
                    assert!((36. ..=48.1).contains(&tall), "{case}: {tall} tall");
                    assert!(beside || (tall - 48.).abs() < 0.1, "{case}: {tall} tall");
                    println!("{case}: beside {beside}, {tall:.0} tall");
                    let half = crate::enhanced_hud::compass_half(size);
                    let middle = size.0 as f32 / 2.;
                    assert!(
                        masc.right() <= middle - half || masc.left() >= middle + half,
                        "{case}: {masc:?} on the compass, {half}"
                    );
                    for other in with.iter().filter(|b| b.key != MASC) {
                        assert!(
                            !masc.shrink(0.1).intersects(other.rect),
                            "{case}: meets {:?}",
                            other.key
                        );
                    }
                    let rest: Vec<_> = with
                        .iter()
                        .filter(|b| b.key != MASC)
                        .map(|b| (b.key, b.rect))
                        .collect();
                    let plain: Vec<_> = without.iter().map(|b| (b.key, b.rect)).collect();
                    assert_eq!(rest, plain, "{case}: the rest as without it");
                }
            }
        }
    }

    /// **OPTICS**, the tray's ninth button: a tap switches the thermal view
    /// (light amplification, the `L` key), a hold the searchlight.
    const OPTICS: Key = Key::Command(Cmd::LightAmplification);
    fn tray() -> Deck {
        Deck {
            panel: Panel::Tray,
            ..Default::default()
        }
    }
    fn tray_centre(d: &Deck, k: Key) -> Pos2 {
        assert!(d.panel == Panel::Tray);
        let mut p = None;
        d.layout(SIZE, Mode::default(), |b| {
            if b.key == k {
                p = Some(b.rect.center())
            }
        });
        p.unwrap_or_else(|| panic!("{k:?} is not in the open tray"))
    }
    /// A tap sends the thermal view's command once, on release, and closes
    /// the tray as its other entries do; nothing more follows it.
    #[test]
    fn flight_touch_optics_tap_switches_the_thermal_view_once() {
        let m = Mode::default();
        let mut d = tray();
        let p = tray_centre(&d, OPTICS);
        assert_eq!(d.event(SIZE, m, 1, Started, p), None);
        assert_eq!(d.holds(Instant::now()), None);
        assert_eq!(d.event(SIZE, m, 1, Ended, p), Some(OPTICS));
        assert!(d.panel == Panel::Closed && d.held.is_empty());
        assert_eq!(d.holds(Instant::now() + HOLD * 4), None);
    }
    /// A hold sends the searchlight's command once, at `HOLD`, and its
    /// release sends nothing (not the tap's command).
    #[test]
    fn flight_touch_optics_hold_switches_the_searchlight_once() {
        let m = Mode::default();
        let mut d = tray();
        let p = tray_centre(&d, OPTICS);
        d.event(SIZE, m, 1, Started, p);
        let now = Instant::now();
        assert_eq!(d.holds(now + HOLD - Duration::from_millis(20)), None);
        assert_eq!(d.holds(now + HOLD), Some(Cmd::Searchlight));
        assert_eq!(d.holds(now + HOLD * 3), None);
        assert_eq!(d.event(SIZE, m, 1, Ended, p), None);
        assert_eq!(d.holds(now + HOLD * 4), None);
        // Held with NEXT, both holds act, one a call: neither is lost.
        let mut d = tray();
        let next = tray_centre(&d, Key::Command(Cmd::TargetNext));
        d.event(SIZE, m, 1, Started, p);
        d.event(SIZE, m, 2, Started, next);
        let now = Instant::now() + HOLD;
        let mut sent = [d.holds(now), d.holds(now), d.holds(now)];
        sent.sort_by_key(|c| format!("{c:?}"));
        assert_eq!(
            sent,
            [None, Some(Cmd::Searchlight), Some(Cmd::TargetAtReticle)]
        );
        assert_eq!(d.event(SIZE, m, 1, Ended, p), None);
        assert_eq!(d.event(SIZE, m, 2, Ended, next), None);
    }
    /// **A hold of OPTICS turns the searchlight on with no variable set**
    /// (standard in Enhanced): the hold's command, through an Enhanced
    /// flight's switch as it starts, says `SEARCHLIGHT ON`, then `OFF`; a
    /// Classic flight's says `UNAVAILABLE`.
    #[test]
    fn flight_touch_optics_hold_lights_the_searchlight_with_no_variable() {
        let said = |d: &Deck| d.note.as_ref().map(|(text, _)| text.clone());
        let m = Mode::default();
        for (classic, words) in [
            (false, ["SEARCHLIGHT ON", "SEARCHLIGHT OFF"]),
            (true, ["SEARCHLIGHT UNAVAILABLE", "SEARCHLIGHT UNAVAILABLE"]),
        ] {
            let mut switch = crate::searchlight::Switch::new(classic, None);
            let mut d = tray();
            for word in words {
                let p = tray_centre(&d, OPTICS);
                d.event(SIZE, m, 1, Started, p);
                assert_eq!(d.holds(Instant::now() + HOLD), Some(Cmd::Searchlight));
                switch.toggle();
                d.searchlight_said(switch.available(), switch.lit());
                assert_eq!(said(&d).as_deref(), Some(word), "classic {classic}");
                d.event(SIZE, m, 1, Ended, p);
            }
        }
    }
    /// A touch that leaves the button sends neither command, wherever it
    /// is let go: on the look area or on another tray button.
    #[test]
    fn flight_touch_optics_drag_off_sends_nothing() {
        let m = Mode::default();
        for off in [vec2(0., -112.), vec2(-176., 0.), vec2(180., 60.)] {
            let mut d = tray();
            let p = tray_centre(&d, OPTICS);
            d.event(SIZE, m, 1, Started, p);
            d.event(SIZE, m, 1, Moved, p + off);
            assert_eq!(d.holds(Instant::now() + HOLD * 2), None, "{off:?}");
            assert_eq!(d.event(SIZE, m, 1, Ended, p + off), None, "{off:?}");
        }
    }
    /// The line says which of the two switched and to what, from the state
    /// read after the command; and says so when the mode is not there.
    #[test]
    fn flight_touch_optics_says_what_switched() {
        let said = |d: &Deck| d.note.as_ref().map(|(text, _)| text.clone());
        let mut d = Deck::default();
        d.searchlight_said(true, true);
        assert_eq!(said(&d).as_deref(), Some("SEARCHLIGHT ON"));
        d.searchlight_said(true, false);
        assert_eq!(said(&d).as_deref(), Some("SEARCHLIGHT OFF"));
        d.searchlight_said(false, false);
        assert_eq!(said(&d).as_deref(), Some("SEARCHLIGHT UNAVAILABLE"));
        let t = Instant::now();
        for (before, pending, on, at, expected) in [
            // The palette's step has not run yet: nothing is said.
            (false, true, Some(false), t, None),
            // It engaged.
            (false, false, Some(true), t, Some("THERMAL ON")),
            // Refused (the sensors are damaged): it stayed off.
            (false, false, Some(false), t, Some("THERMAL UNAVAILABLE")),
            // Switched off; the flag clears with the fade back.
            (true, false, Some(true), t, Some("THERMAL OFF")),
            // No palette to take it, or none took it in time.
            (false, true, None, t, Some("THERMAL UNAVAILABLE")),
            (
                false,
                true,
                Some(false),
                t + THERMAL_WAIT,
                Some("THERMAL UNAVAILABLE"),
            ),
        ] {
            let mut d = Deck {
                thermal: Some((before, t)),
                ..Default::default()
            };
            d.thermal_said(pending, on, at);
            assert_eq!(said(&d).as_deref(), expected, "{before} {pending} {on:?}");
            assert_eq!(d.thermal.is_some(), expected.is_none());
        }
        // Nothing sent, nothing said.
        let mut d = Deck::default();
        d.thermal_said(false, Some(true), t);
        assert_eq!(said(&d), None);
    }
    /// **Where the ninth goes** (measured at the overlay's smallest frame,
    /// 960 x 440 dp, and at 1280 x 720): under the second row's third slot.
    /// The tray's nine are each the approved 80 x 48 dp, inside the frame,
    /// apart from every other control and clear of the drive disc's reach;
    /// a tap at each one's centre is that button's; and the eight approved
    /// slots have not moved.
    #[test]
    fn flight_touch_tray_holds_nine_whole_buttons_and_moves_none() {
        let eight = [
            Key::Command(Cmd::Objectives),
            Key::Command(Cmd::NextNavPoint),
            Key::Command(Cmd::ToggleView),
            Key::Command(Cmd::RecentreTorso),
            Key::Settings,
            Key::Chat(KeyCode::Enter),
            Key::Orders,
            Key::Command(Cmd::Inspect),
        ];
        for size in [(960, 440), (1280, 720)] {
            for scale in 0..3 {
                for left in [false, true] {
                    let d = Deck {
                        panel: Panel::Tray,
                        prefs: Preferences {
                            scale,
                            left,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    let m = Mode {
                        chat: true,
                        ..Default::default()
                    };
                    let u = d.unit(size);
                    let (w, h) = (size.0 as f32 / u, size.1 as f32 / u);
                    let (r, z) = (w - 44., h - 28. - 236.);
                    let mut all = Vec::<Button>::new();
                    d.layout(size, m, |b| all.push(b));
                    let tray: Vec<Button> = all
                        .iter()
                        .copied()
                        .filter(|b| eight.contains(&b.key) || b.key == OPTICS)
                        .collect();
                    assert_eq!(tray.len(), 9, "{size:?} {scale} {left}");
                    let mirror = |x: f32, width: f32| if left { w - x - width } else { x };
                    let reach = 84. * d.scale();
                    for b in &tray {
                        let rect = b.rect;
                        let case = format!("{:?} {size:?} {scale} {left}", b.key);
                        assert!((rect.width() / u - 80.).abs() < 0.01, "{case}");
                        assert!((rect.height() / u - 48.).abs() < 0.01, "{case}");
                        assert!(
                            rect.left() >= 24. * u
                                && rect.right() <= size.0 as f32 - 24. * u
                                && rect.top() >= 0.
                                && rect.bottom() <= size.1 as f32 - 20. * u,
                            "{case}"
                        );
                        for other in &all {
                            if other.key == b.key {
                                continue;
                            }
                            let reach = if other.key == Key::Drive {
                                reach * u
                            } else if other.key == Key::Look {
                                continue;
                            } else {
                                0.
                            };
                            assert!(
                                !rect.shrink(0.1).intersects(other.rect.expand(reach)),
                                "{case} meets {:?}",
                                other.key
                            );
                        }
                        assert_eq!(d.hit(size, m, rect.center()), Some(b.key), "{case}");
                    }
                    for (i, key) in eight.iter().enumerate() {
                        let b = tray.iter().find(|b| b.key == *key).unwrap();
                        let x = mirror(r - 352. + (i % 4) as f32 * 88., 80.);
                        let y = z + 4. + (i / 4) as f32 * 56.;
                        assert!(
                            (b.rect.min - pos2(x, y) * u).length() < 0.01,
                            "{key:?} moved {size:?} {scale} {left}"
                        );
                    }
                    let optics = tray.iter().find(|b| b.key == OPTICS).unwrap();
                    let at = pos2(mirror(r - 176., 80.), z + 116.) * u;
                    assert!((optics.rect.min - at).length() < 0.01);
                }
            }
        }
    }
    #[test]
    fn flight_touch_and_pad_release_separately() {
        let mut d = Deck::default();
        let drive = center(&d, Key::Drive);
        d.event(SIZE, Mode::default(), 7, Started, drive);
        d.event(SIZE, Mode::default(), 7, Moved, drive + vec2(150., -150.));
        let pad = PadFrame {
            connected: true,
            turn: 0.4,
            jump: true,
            ..Default::default()
        };
        let sample = |deck: &Deck| {
            let mut actions = crate::Keys::default().actions(crate::Aim::default(), 90., 90.);
            crate::merge_pad(&mut actions, &pad, false);
            crate::merge_pad(&mut actions, &deck.frame(SIZE).0, false);
            actions
        };
        let both = sample(&d);
        assert!(both.jump && both.turn < -0.99 && both.throttle > 0.99);
        d.event(SIZE, Mode::default(), 7, Ended, drive);
        let after = sample(&d);
        assert!(after.jump && after.turn == 0.4 && after.throttle == 0.);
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
