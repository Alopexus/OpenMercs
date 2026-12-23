//! **The mission menu**: this project's own in-mission main menu, on `Esc`.
//!
//! [ADR 0031](../../../docs/decisions/0031-the-mission-menu.md). It is a
//! host design and not a recovery: the original's menu 4 (`Esc`,
//! `0x1009C210[4]`) offers *Abort Mission*, *Audio Ctrl* and *Combat
//! Variables* submenus, *Flee to Windows* and *Accept (Esc to cancel)*, and
//! the owner asked for something modern and easy to use instead. What it
//! keeps of the original is the one thing the simulation reads: while it is
//! open the damaged satellite map draws undamaged (`0x1003D2DB(4)`).
//!
//! Five rows — **Resume**, **Options**, **Controls**, **Abort mission** and
//! **Quit game** — over a paused mission, and a sixth, **Restart as Classic** or
//! **Restart as Enhanced** (X1, `preset_restart`), where the flight's caller
//! can build the mission again. The rows that end something ask once, on a
//! page of their own that says what will happen and starts on *Cancel*; a
//! restart taken shows "please wait, switching..." until the flight ends.
//!
//! **Options** (the overhaul of 2026-11-11, `docs/PAUSE_MENU_DESIGN.md`,
//! layout A, the owner's choice): a wider panel with a tab for each group
//! of settings ([`Tab`]), each setting one line with its label on the left
//! and every choice shown on the right, the chosen row's explanation in a
//! strip under the rows, and the rows that wait for the next flight under a
//! heading of their own. Up and down choose a row (the tab strip is the
//! first), left and right change a value or the tab, `Enter` steps a value
//! forward, `Q` and `E` change the tab from anywhere, `Esc` steps back; the
//! mouse takes a choice by clicking it. It replaced a page of tall rows
//! that held five settings and ran off a headset's canvas with eleven. A
//! row of this machine's settings is the Graphics page's own
//! (`settings_rows`), so the two cannot disagree about a value.
//!
//! **Controls** ([`controls`]) shows what each button and key does now, on
//! tabs of its own, and changes nothing.
//!
//! [`MissionMenu`] is the model and has no toolkit in it; [`draw`] paints it
//! with the shell's token sheet and reports the pointer.

use crate::preset_restart::Side;
use crate::settings_rows::{self as rows, Change, Control, Id};
use crate::sound_settings::Level;
use mercs_shell::theme::{self, palette, type_ramp};

/// The menu on the touch frame (touch-1): the same model, laid out to fit.
#[path = "mission_menu_touch.rs"]
mod touch;

/// The CONTROLS page: what each button and key does now.
#[path = "mission_menu_controls.rs"]
pub mod controls;

/// Who the player is in a co-op mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coop {
    /// The commander, whose leaving ends the mission for everyone.
    Commander {
        /// It then goes back to before the mission (ADR 0327).
        flies_again: bool,
    },
    /// A guest, whose leaving ends nothing for the others.
    Guest,
}

/// What stands behind the mission, which decides what the rows can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Situation {
    /// A shell launched this mission and takes the window back when it ends:
    /// a campaign mission or the shell's instant action. A mission started
    /// from the command line has nothing to go back to.
    pub shell_behind: bool,
    /// The mission is a campaign contract's, so leaving it early is a result.
    pub campaign: bool,
    /// **Leaving it early is not a result but a return to before it** (ADR
    /// 0327): a contract whose failure would end the career, outside Classic.
    pub flies_again: bool,
    /// A co-op mission, and the player's part in it. A commander's is
    /// [`Self::campaign`] too.
    pub coop: Option<Coop>,
    /// The mission has already ended — the viewpoint hold — so leaving it
    /// loses nothing and is not a failure.
    pub over: bool,
    /// The cockpit's mode, under the Enhanced HUD; `None` without it, and
    /// no row.
    pub cockpit: Option<crate::cockpit_modes::Mode>,
    /// **The dash's displays are in view**: the cockpit camera on a
    /// chassis with an interior, not the chase camera. The Field of view
    /// row's hint at the narrow end (ADR 0153) wants it.
    pub displays_in_view: bool,
    /// **A headset shows the flight** (N06, N15): the status HUD's distance,
    /// width and hiding on a glance at the dash get a tab.
    pub vr: bool,
    /// **The row that restarts the mission under the other preset** (X1):
    /// the preset it restarts as, where the flight's caller builds the
    /// mission again and it is still being flown live; `None`, no row.
    pub restart_as: Option<Side>,
    /// **The flight draws the remade cockpit** (the player's Mech is a
    /// remade one with an interior): its displays' refresh and its lights'
    /// reach have something to change (ADRs 0188, 0190).
    pub remade_cockpit: bool,
    /// **The flight's look is Classic's**, which draws at the window's size
    /// and keeps the original's textures and shadows, so the rows that
    /// change those are greyed.
    pub classic_look: bool,
    /// What the CONTROLS page has to show, and what was used last.
    pub controls: controls::Offered,
}

/// A row of the menu's first page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Resume,
    Options,
    /// What each button and key does now.
    Controls,
    /// Restart the mission from its start under the other preset (X1).
    Restart,
    Abort,
    Quit,
}

/// A tab of the options page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Graphics,
    Cockpit,
    Sound,
    /// The status HUD's placement, in a headset only.
    Vr,
}

impl Tab {
    /// The tab's name on the strip.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Graphics => "GRAPHICS",
            Self::Cockpit => "COCKPIT AND HUD",
            Self::Sound => "SOUND",
            Self::Vr => "VR",
        }
    }
}

/// A setting of the options page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// One of this machine's settings, as the Graphics page has it
    /// (`settings_rows`).
    Row(Id),
    /// This flight's cockpit mode, Active or Quiet, as `End` switches it.
    Cockpit,
    /// One of the player's volumes (the original's *Audio Ctrl* sliders,
    /// zero off), kept for this machine (`sound_settings`).
    Volume(Level),
}

/// An entry of a tab: a heading over the settings that follow it, or a
/// setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Heading(&'static str),
    Setting(Setting),
}

/// The heading over the rows that wait for the next flight.
pub const NEXT_FLIGHT: &str = "From the next flight";

/// The options page's tabs, in order: the status HUD's placement only in a
/// headset.
#[must_use]
pub fn tabs(situation: Situation) -> Vec<Tab> {
    let mut tabs = vec![Tab::Graphics, Tab::Cockpit, Tab::Sound];
    if situation.vr {
        tabs.push(Tab::Vr);
    }
    tabs
}

/// **A tab's entries**, in order (`docs/PAUSE_MENU_DESIGN.md`): what takes
/// effect at once first, then what waits for the next flight under its own
/// heading. The field of view only on the desktop (a headset sets its
/// own), this flight's cockpit mode only under the Enhanced HUD. **No
/// renderer**: the owner's word of 2026-11-12 ("Remove option to change
/// renderer between hardware and software mid-flight"); the title's
/// Graphics page chooses it for the next start.
#[must_use]
pub fn entries(tab: Tab, situation: Situation) -> Vec<Entry> {
    use Entry::{Heading, Setting as S};
    let row = |id| S(Setting::Row(id));
    match tab {
        Tab::Graphics => {
            // The frame rate cap as the title's Display tab places it, before
            // the render scale (the owner, checklist 35: "Would be desirable
            // to have there as well"); it takes effect at once.
            let mut entries = vec![
                row(Id::Quality),
                row(Id::FrameCap),
                row(Id::RenderScale),
                row(Id::Upscaling),
                row(Id::AntiAliasing),
            ];
            if !situation.vr {
                entries.push(row(Id::FieldOfView));
            }
            entries.push(row(Id::FoliageDistance));
            entries.extend([
                Heading(NEXT_FLIGHT),
                row(Id::WorldTextures),
                row(Id::GroundDetail),
                row(Id::Shadows),
                row(Id::BlastShadows),
                row(Id::WindowGlass),
            ]);
            entries
        }
        Tab::Cockpit => {
            let mut entries = Vec::new();
            if situation.cockpit.is_some() {
                entries.push(S(Setting::Cockpit));
            }
            entries.extend([
                row(Id::DisplayRefresh),
                row(Id::DashModel),
                row(Id::CockpitBob),
                row(Id::ReduceFlashing),
                Heading(NEXT_FLIGHT),
                row(Id::CockpitLights),
            ]);
            entries
        }
        // Nothing in a mission is of the interface's kind.
        Tab::Sound => Level::ALL
            .into_iter()
            .filter(|level| *level != Level::Interface)
            .map(|level| S(Setting::Volume(level)))
            .collect(),
        Tab::Vr => {
            let mut entries = vec![
                row(Id::VrDistance),
                row(Id::VrSize),
                // Under the original's HUD the layout the headset draws is
                // Classic's lock (B9).
                row(if situation.cockpit.is_some() {
                    Id::VrLayout
                } else {
                    Id::VrClassic
                }),
                row(Id::VrCompassPitch),
                row(Id::VrCentreDrop),
                row(Id::VrDashHide),
            ];
            // The recoil is the Enhanced HUD's alone (`recoil`).
            if situation.cockpit.is_some() {
                entries.push(row(Id::VrRecoil));
            }
            entries
        }
    }
}

/// A tab's settings, in order, without its headings.
#[must_use]
pub fn settings(tab: Tab, situation: Situation) -> Vec<Setting> {
    entries(tab, situation)
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Setting(setting) => Some(setting),
            Entry::Heading(_) => None,
        })
        .collect()
}

/// Which page is up: the rows, the options, or the question a row asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Rows,
    Options,
    /// The bindings, to read ([`controls`]).
    Controls,
    Confirm(Row),
    /// **"Please wait, switching..."**: a restart under this preset was
    /// taken and the flight is ending for it. No items; every key waits.
    Switching(Side),
}

/// A key the menu answers to. The client maps the physical keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    Take,
    Back,
    /// Left and right on the options page: the tab on its strip, a
    /// setting's value on its row. Nothing elsewhere.
    Left,
    Right,
    /// The options' tab before or after, from any row.
    TabLeft,
    TabRight,
}

/// What the client must do after the menu handled something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing leaves the menu; it may need repainting.
    Stay,
    /// Close the menu and fly on.
    Resume,
    /// Leave the mission for the shell. Counted a failure only for a campaign
    /// mission not yet over, which is the client's to record.
    Abort,
    /// Close the game.
    Quit,
    /// **A setting changed** on the options page, which stays up: the
    /// client carries it out ([`Setting`], `settings_rows::Change`).
    Change(Setting, Change),
    /// Restart the mission under this preset (X1): the menu stays up on
    /// "please wait, switching..." while the flight ends for it.
    Restart(Side),
}

/// The menu's state: whether it is up, which page, which item has the
/// keyboard's choice, and the options' tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissionMenu {
    open: bool,
    page: Page,
    chosen: usize,
    tab: usize,
}

impl Default for MissionMenu {
    fn default() -> Self {
        Self {
            open: false,
            page: Page::Rows,
            chosen: 0,
            tab: 0,
        }
    }
}

/// The confirmation page's two items, in order.
const CONFIRM_ITEMS: usize = 2;
/// The item the confirmation page opens on: *Cancel*, so a second `Enter`
/// never ends a mission.
const CANCEL: usize = 1;
/// **The options page's first item is its tab strip**; the tab's settings
/// follow it. So a pad or a stick's hat, which have no `Q` and `E`, reach
/// the tabs with up and change them with left and right.
pub const STRIP: usize = 0;

/// What the pointer took on the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// An item of the page that is up: a row, a question's button, or on
    /// the options page a setting's line (which chooses it).
    Item(usize),
    /// A tab of the options or the controls page, by its place on the strip.
    Tab(usize),
    /// A value taken on an options item: a choice clicked, a track's
    /// number, an arrow's step.
    Value(usize, Change),
    /// The options or the controls page's BACK.
    Back,
}

impl MissionMenu {
    #[must_use]
    pub fn is_open(self) -> bool {
        self.open
    }

    #[must_use]
    pub fn page(self) -> Page {
        self.page
    }

    /// The index of the chosen item on the page that is up.
    #[must_use]
    pub fn chosen(self) -> usize {
        self.chosen
    }

    /// The options' tab that is up.
    #[must_use]
    pub fn tab(self, situation: Situation) -> Tab {
        let tabs = tabs(situation);
        tabs[self.tab.min(tabs.len() - 1)]
    }

    /// The setting the choice is on, on the options page; none on its tab
    /// strip or another page.
    #[must_use]
    pub fn chosen_setting(self, situation: Situation) -> Option<Setting> {
        if self.page != Page::Options || self.chosen == STRIP {
            return None;
        }
        settings(self.tab(situation), situation)
            .get(self.chosen - 1)
            .copied()
    }

    /// Open on the first page with *Resume* chosen, whatever was chosen last.
    pub fn open(&mut self) {
        *self = Self {
            open: true,
            ..Self::default()
        };
    }

    pub fn close(&mut self) {
        *self = Self::default();
    }

    /// **Up on "please wait, switching..."** for a restart under `side`
    /// taken without the rows (the evidence's test hook,
    /// `MERCS_PRESET_RESTART`).
    pub fn show_switching(&mut self, side: Side) {
        *self = Self {
            open: true,
            page: Page::Switching(side),
            chosen: 0,
            tab: 0,
        };
    }

    /// **Up on the options page at a tab**, its strip chosen: for the
    /// stills and the tests.
    pub fn show_options(&mut self, tab: Tab, situation: Situation) {
        *self = Self {
            open: true,
            page: Page::Options,
            chosen: STRIP,
            tab: tabs(situation).iter().position(|t| *t == tab).unwrap_or(0),
        };
    }

    /// **Up on the controls page at a tab**, for the stills and the tests.
    pub fn show_controls(&mut self, tab: controls::ControlsTab, situation: Situation) {
        *self = Self {
            open: true,
            page: Page::Controls,
            chosen: STRIP,
            tab: controls::tabs(situation)
                .iter()
                .position(|t| *t == tab)
                .unwrap_or(0),
        };
    }

    /// The first page's rows. *Abort mission* needs somewhere to go, so a
    /// mission with no shell behind it offers only *Resume*, *Options*,
    /// *Controls* and *Quit*; *Restart as ...* stands after *Controls* where
    /// the situation offers it (X1).
    #[must_use]
    pub fn rows(situation: Situation) -> Vec<Row> {
        let mut rows = vec![Row::Resume, Row::Options, Row::Controls];
        if situation.restart_as.is_some() {
            rows.push(Row::Restart);
        }
        if situation.shell_behind {
            rows.push(Row::Abort);
        }
        rows.push(Row::Quit);
        rows
    }

    fn items(self, situation: Situation) -> usize {
        match self.page {
            Page::Rows => Self::rows(situation).len(),
            Page::Options => 1 + settings(self.tab(situation), situation).len(),
            // The tab strip alone: there is nothing to choose under it.
            Page::Controls => 1,
            Page::Confirm(_) => CONFIRM_ITEMS,
            Page::Switching(_) => 0,
        }
    }

    /// How many tabs the page that is up has.
    fn tab_count(self, situation: Situation) -> usize {
        match self.page {
            Page::Controls => controls::tabs(situation).len(),
            _ => tabs(situation).len(),
        }
    }

    /// The tab `by` places along the strip, going round, with the choice
    /// kept on the strip or on a row the new tab has.
    fn turn_tab(&mut self, by: i32, situation: Situation) {
        let count = self.tab_count(situation) as i32;
        self.tab = (self.tab.min(count as usize - 1) as i32 + by).rem_euclid(count) as usize;
        self.chosen = self.chosen.min(self.items(situation) - 1);
    }

    /// A key, pressed.
    pub fn key(&mut self, key: MenuKey, situation: Situation) -> Outcome {
        // **Once a restart is taken, every key waits** for the flight to
        // end: there is nothing to choose and nothing to step back to.
        if !self.open || matches!(self.page, Page::Switching(_)) {
            return Outcome::Stay;
        }
        let items = self.items(situation);
        match key {
            // Wrapping, so the list is two presses from anywhere.
            MenuKey::Up => self.chosen = (self.chosen + items - 1) % items,
            MenuKey::Down => self.chosen = (self.chosen + 1) % items,
            MenuKey::Take => return self.take(self.chosen, situation),
            MenuKey::Left | MenuKey::Right
                if matches!(self.page, Page::Options | Page::Controls) =>
            {
                let by: i8 = if key == MenuKey::Left { -1 } else { 1 };
                return match self.chosen_setting(situation) {
                    Some(setting) => self.change(setting, Change::Step(by), situation),
                    None => {
                        self.turn_tab(i32::from(by), situation);
                        Outcome::Stay
                    }
                };
            }
            MenuKey::TabLeft | MenuKey::TabRight
                if matches!(self.page, Page::Options | Page::Controls) =>
            {
                self.turn_tab(if key == MenuKey::TabLeft { -1 } else { 1 }, situation);
            }
            MenuKey::Left | MenuKey::Right | MenuKey::TabLeft | MenuKey::TabRight => {}
            MenuKey::Back => match self.page {
                Page::Rows => {
                    self.close();
                    return Outcome::Resume;
                }
                Page::Options => self.back_to(Row::Options, situation),
                Page::Controls => self.back_to(Row::Controls, situation),
                Page::Confirm(row) => self.back_to(row, situation),
                Page::Switching(_) => {}
            },
        }
        Outcome::Stay
    }

    /// A setting's change, where the setting can change here: a row a
    /// lever decides, or one with nothing to change, stays as it is.
    fn change(self, setting: Setting, change: Change, situation: Situation) -> Outcome {
        if locked(setting, situation).is_some() {
            Outcome::Stay
        } else {
            Outcome::Change(setting, change)
        }
    }

    /// The pointer is over an item: it becomes the choice, so the keys and the
    /// mouse never disagree about which one `Enter` would take.
    pub fn hover(&mut self, item: usize, situation: Situation) {
        if self.open && item < self.items(situation) {
            self.chosen = item;
        }
    }

    /// Take an item on the page that is up, by the keys or a click.
    pub fn take(&mut self, item: usize, situation: Situation) -> Outcome {
        if !self.open || item >= self.items(situation) {
            return Outcome::Stay;
        }
        match self.page {
            Page::Rows => match Self::rows(situation)[item] {
                Row::Resume => {
                    self.close();
                    Outcome::Resume
                }
                Row::Options => {
                    self.page = Page::Options;
                    self.chosen = STRIP;
                    self.tab = 0;
                    Outcome::Stay
                }
                // It opens on what was used last.
                Row::Controls => {
                    self.page = Page::Controls;
                    self.chosen = STRIP;
                    self.tab = controls::opens_on(situation);
                    Outcome::Stay
                }
                // **Leaving a mission that is over costs nothing**, so it is
                // not asked about.
                Row::Abort if situation.over => {
                    self.close();
                    Outcome::Abort
                }
                row => {
                    self.page = Page::Confirm(row);
                    self.chosen = CANCEL;
                    Outcome::Stay
                }
            },
            // **Enter on the strip is the next tab; on a setting, its next
            // value**, the last going round to the first.
            Page::Options | Page::Controls if item == STRIP => {
                self.turn_tab(1, situation);
                Outcome::Stay
            }
            Page::Options => {
                self.chosen = item;
                let setting = settings(self.tab(situation), situation)[item - 1];
                self.change(setting, Change::Forward, situation)
            }
            Page::Confirm(row) if item == CANCEL => {
                self.back_to(row, situation);
                Outcome::Stay
            }
            // **A restart taken keeps the menu up**, on "please wait,
            // switching...", and the mission held, until the flight ends.
            Page::Confirm(Row::Restart) => match situation.restart_as {
                Some(side) => {
                    self.page = Page::Switching(side);
                    self.chosen = 0;
                    Outcome::Restart(side)
                }
                None => {
                    self.back_to(Row::Restart, situation);
                    Outcome::Stay
                }
            },
            Page::Switching(_) | Page::Controls => Outcome::Stay,
            Page::Confirm(row) => {
                self.close();
                match row {
                    Row::Quit => Outcome::Quit,
                    _ => Outcome::Abort,
                }
            }
        }
    }

    /// **What the pointer took**: an item as the keys take it, but on the
    /// options page a setting's line only chooses it (its choices are what
    /// is clicked), a tab is shown, a value is taken and BACK steps back.
    pub fn click(&mut self, click: Click, situation: Situation) -> Outcome {
        if !self.open || matches!(self.page, Page::Switching(_)) {
            return Outcome::Stay;
        }
        match (click, self.page) {
            (Click::Item(item), Page::Options | Page::Controls) => {
                self.hover(item, situation);
                Outcome::Stay
            }
            (Click::Item(item), _) => self.take(item, situation),
            (Click::Tab(tab), Page::Options | Page::Controls)
                if tab < self.tab_count(situation) =>
            {
                self.tab = tab;
                self.chosen = STRIP;
                Outcome::Stay
            }
            (Click::Value(item, change), Page::Options)
                if item > STRIP && item < self.items(situation) =>
            {
                self.chosen = item;
                let setting = settings(self.tab(situation), situation)[item - 1];
                self.change(setting, change, situation)
            }
            (Click::Back, Page::Options) => {
                self.back_to(Row::Options, situation);
                Outcome::Stay
            }
            (Click::Back, Page::Controls) => {
                self.back_to(Row::Controls, situation);
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }

    /// Back to the rows, with the row that asked still chosen.
    fn back_to(&mut self, row: Row, situation: Situation) {
        self.page = Page::Rows;
        self.chosen = Self::rows(situation)
            .iter()
            .position(|r| *r == row)
            .unwrap_or(0);
    }
}

/// A row's label on the first page.
#[must_use]
pub fn row_label(row: Row, situation: Situation) -> &'static str {
    match row {
        Row::Resume => "Resume",
        Row::Options => "Options",
        Row::Controls => "Controls",
        Row::Restart => match situation.restart_as {
            Some(Side::Enhanced) => "Restart as Enhanced",
            _ => "Restart as Classic",
        },
        Row::Abort if situation.over || situation.coop == Some(Coop::Guest) => "Leave mission",
        Row::Abort => "Abort mission",
        Row::Quit => "Quit game",
    }
}

/// A row's one line of consequence, under its label.
#[must_use]
pub fn row_note(row: Row, situation: Situation) -> &'static str {
    match row {
        Row::Resume => "Back to the cockpit",
        Row::Options => "Graphics, the cockpit, sound",
        Row::Controls => "What each button and key does",
        Row::Restart if situation.campaign => "From the start; this attempt is not recorded",
        Row::Restart => "The mission again from its start",
        Row::Abort if situation.over && situation.campaign => "On to the debrief",
        Row::Abort if situation.over && situation.coop.is_some() => "Back to the lobby",
        Row::Abort if situation.coop == Some(Coop::Guest) => "The others fly on",
        Row::Abort if situation.coop.is_some() && situation.flies_again => {
            "Everyone back before the mission"
        }
        Row::Abort if situation.coop.is_some() => "Ends it for everyone, as a failure",
        Row::Abort if situation.over => "Back to the main menu",
        Row::Abort if situation.flies_again => "Back before the mission; not recorded",
        Row::Abort if situation.campaign => "Counts as a failed mission",
        Row::Abort => "Back to the main menu",
        Row::Quit if situation.shell_behind => "Close the game",
        Row::Quit => "Close the client",
    }
}

/// What stands round this machine's rows in this flight.
#[must_use]
pub fn scene(situation: Situation) -> rows::Scene {
    rows::Scene {
        remade_cockpit: situation.remade_cockpit,
        classic_look: situation.classic_look,
        shipped: crate::hardware::compression::shipped_root().is_some(),
        frame: (crate::frame_width(), crate::frame_height()),
    }
}

/// A setting's label.
#[must_use]
pub const fn setting_label(setting: Setting) -> &'static str {
    match setting {
        Setting::Row(id) => rows::label(id),
        Setting::Cockpit => "Cockpit",
        Setting::Volume(level) => level.name(),
    }
}

/// The place of `level` among the levels a row steps through.
fn volume_stop(level: f32) -> usize {
    let levels = &crate::sound_settings::LEVELS;
    (0..levels.len())
        .min_by(|a, b| {
            (levels[*a] - level)
                .abs()
                .total_cmp(&(levels[*b] - level).abs())
        })
        .unwrap_or(0)
}

/// **What a change makes of a level**, none where it changes nothing.
#[must_use]
pub fn volume_after(level: Level, change: Change) -> Option<f32> {
    let levels = &crate::sound_settings::LEVELS;
    let last = levels.len() - 1;
    let now = volume_stop(level.now());
    let next = match change {
        Change::Step(by) => (now as i32 + i32::from(by)).clamp(0, last as i32) as usize,
        Change::Forward => volume_stop(crate::sound_settings::next_level(levels[now])),
        Change::Number(stop) => usize::from(stop).min(last),
        Change::Choose(_) => return None,
    };
    (next != now).then(|| levels[next])
}

/// **What a setting shows now.**
#[must_use]
pub fn control(setting: Setting, situation: Situation) -> Control {
    let two = |first: &str, second: &str, at: bool| Control::Choices {
        labels: vec![first.to_owned(), second.to_owned()],
        at: Some(usize::from(at)),
    };
    match setting {
        Setting::Row(id) => rows::control(id, &rows::shown(), &scene(situation)),
        Setting::Cockpit => two(
            "ACTIVE",
            "QUIET",
            situation.cockpit == Some(crate::cockpit_modes::Mode::Quiet),
        ),
        Setting::Volume(which) => {
            use crate::sound_settings as sound;
            let level = which.now();
            Control::Track {
                low: 0,
                high: (sound::LEVELS.len() - 1) as u8,
                mark: volume_stop(which.default()) as u8,
                value: volume_stop(level) as u8,
                words: sound::level_words(level),
            }
        }
    }
}

/// **Why a setting cannot change here**, where it cannot: the strip says
/// it and the row is greyed.
#[must_use]
pub fn locked(setting: Setting, situation: Situation) -> Option<String> {
    match setting {
        Setting::Row(id) => {
            let scene = scene(situation);
            if rows::greyed(id, &scene).is_some() || rows::lever(id).is_some() {
                Some(rows::strip(id, &scene))
            } else if !rows::changes_here(id) {
                Some("Settings are read-only for this session.".to_owned())
            } else {
                None
            }
        }
        Setting::Volume(Level::Music) if crate::sound_settings::music_lever().is_some() => {
            Some(format!(
                "Music volume is set by {}.",
                crate::sound_settings::MUSIC_LEVER
            ))
        }
        Setting::Cockpit | Setting::Volume(_) => None,
    }
}

/// **The Field of view row's hint** at the narrow end (ADR 0153): the
/// dash's displays are cut by the frame, and the Quiet cockpit puts every
/// instrument on the HUD. A suggestion; the row switches nothing.
pub const DASH_HINT: &str = "Displays cut off: Quiet (End) puts all on the HUD.";

/// **The strip's words for a setting**: why it cannot change, else what it
/// is and when a change applies.
#[must_use]
pub fn strip(setting: Setting, situation: Situation) -> String {
    if let Some(why) = locked(setting, situation) {
        return why;
    }
    match setting {
        // **The hint at the narrow end** (ADR 0153, the owner's) first.
        Setting::Row(Id::FieldOfView)
            if crate::graphics_settings::dash_hint(
                crate::graphics_settings::field_of_view_degrees(),
                situation.cockpit.is_some(),
                situation.cockpit.unwrap_or_default(),
                situation.displays_in_view,
            ) =>
        {
            format!(
                "{DASH_HINT} {}",
                rows::strip(Id::FieldOfView, &scene(situation))
            )
        }
        Setting::Row(id) => rows::strip(id, &scene(situation)),
        Setting::Cockpit => "Quiet moves instruments to the HUD. Press End to switch.".to_owned(),
        Setting::Volume(_) => "Slide left to mute. Applies at once.".to_owned(),
    }
}

/// What the strip says while the choice is on the tab strip.
#[must_use]
pub const fn tab_about(tab: Tab) -> &'static str {
    match tab {
        Tab::Graphics => "Display and quality. Left/right for tabs, down for settings.",
        Tab::Cockpit => "Cockpit displays. Left/right for tabs, down for settings.",
        Tab::Sound => "Volume. Left/right for tabs, down for settings.",
        Tab::Vr => "Headset HUD. Left/right for tabs, down for settings.",
    }
}

/// What the confirmation page asks, what it says will happen, and its
/// button's label.
#[must_use]
pub fn question(row: Row, situation: Situation) -> (&'static str, &'static str, &'static str) {
    if let Some(coop) = situation.coop
        && let Some(asked) = coop_question(row, coop, situation.over)
    {
        return asked;
    }
    match row {
        Row::Quit if situation.flies_again && !situation.over => (
            "Quit the game?",
            "This attempt is not recorded. The career is saved as it was before the mission, and the game closes.",
            "Quit game",
        ),
        Row::Quit if situation.campaign && !situation.over => (
            "Quit the game?",
            "The mission is recorded as a failure and the career is saved before the game closes.",
            "Quit game",
        ),
        Row::Quit if situation.campaign => (
            "Quit the game?",
            "The mission's result is recorded and the career is saved before the game closes.",
            "Quit game",
        ),
        Row::Quit => ("Quit the game?", "The mission ends here.", "Quit game"),
        Row::Restart => restart_question(
            situation.restart_as.unwrap_or(Side::Classic),
            situation.campaign,
        ),
        _ if situation.flies_again => (
            "Abort the mission?",
            "You go back to before the mission and can fly it again. This attempt is not recorded: no failure and no repair bill.",
            "Abort mission",
        ),
        _ if situation.campaign => (
            "Abort the mission?",
            "The contract records it as a failure, and you go on to the debrief.",
            "Abort mission",
        ),
        _ => (
            "Abort the mission?",
            "You return to the main menu.",
            "Abort mission",
        ),
    }
}

/// What leaving a co-op mission asks: a commander's ends it for everyone, a
/// guest's for himself. `None` where single player's words say it.
fn coop_question(
    row: Row,
    coop: Coop,
    over: bool,
) -> Option<(&'static str, &'static str, &'static str)> {
    let (words, quit) = match (row, coop, over) {
        (Row::Quit, Coop::Guest, false) => (
            "The others fly on without you. You leave the lobby too, and the game closes.",
            true,
        ),
        (Row::Quit, Coop::Guest, true) => ("You leave the lobby, and the game closes.", true),
        (Row::Abort, Coop::Guest, false) => (
            "The others fly on without you, and your Mech stands where you left it. You go back to the lobby.",
            false,
        ),
        (Row::Abort, Coop::Guest, true) => ("You go back to the lobby.", false),
        (Row::Quit, Coop::Commander { flies_again: true }, false) => (
            "The mission is called off for every player and not recorded. The career is saved as it was before it, and the lobby and the game close.",
            true,
        ),
        (Row::Quit, Coop::Commander { .. }, false) => (
            "The mission ends for every player and is recorded as a failure. The career is saved, and the lobby and the game close.",
            true,
        ),
        (Row::Abort, Coop::Commander { flies_again: true }, false) => (
            "The mission is called off for every player, and you can all fly it again. This attempt is not recorded: no failure and no repair bill.",
            false,
        ),
        (Row::Abort, Coop::Commander { .. }, false) => (
            "The mission ends for every player. The contract records it as a failure, and you go on to the debrief.",
            false,
        ),
        _ => return None,
    };
    Some(match (quit, coop) {
        (true, _) => ("Quit the game?", words, "Quit game"),
        (false, Coop::Guest) => ("Leave the mission?", words, "Leave mission"),
        (false, Coop::Commander { .. }) => ("Abort the mission?", words, "Abort mission"),
    })
}

/// **What a restart asks** (X1): the same mission from its start under the
/// other preset; in a campaign, the attempt flown so far is not recorded.
fn restart_question(side: Side, campaign: bool) -> (&'static str, &'static str, &'static str) {
    match (side, campaign) {
        (Side::Classic, true) => (
            "Restart as Classic?",
            "The mission starts again from its beginning under Classic's rules and look, with the same contract, lance and loadouts. This attempt is not recorded: no failure and no repair bill.",
            "Restart as Classic",
        ),
        (Side::Classic, false) => (
            "Restart as Classic?",
            "The mission starts again from its beginning under Classic's rules and look, with the same Mech and loadout.",
            "Restart as Classic",
        ),
        (Side::Enhanced, true) => (
            "Restart as Enhanced?",
            "The mission starts again from its beginning under Enhanced's rules and look, with the same contract, lance and loadouts. This attempt is not recorded: no failure and no repair bill.",
            "Restart as Enhanced",
        ),
        (Side::Enhanced, false) => (
            "Restart as Enhanced?",
            "The mission starts again from its beginning under Enhanced's rules and look, with the same Mech and loadout.",
            "Restart as Enhanced",
        ),
    }
}

/// What the pointer did to the menu this run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pointer {
    pub hovered: Option<usize>,
    pub clicked: Option<Click>,
}

fn colour(c: theme::Colour) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// The panel's width in points: under half a 960-pixel frame, and about two
/// fifths of a 1080p one at the host's scale.
const PANEL_WIDTH: f32 = 460.0;
/// A row's height: the primary button's, which is the sheet's largest hit.
const ROW_HEIGHT: f32 = theme::controls::PRIMARY_HEIGHT + 12.0;
/// The least a row is lowered to: its two lines and a little round them.
const ROW_LEAST: f32 = 48.0;
/// The accent bar along the panel's top.
const ACCENT: f32 = 4.0;

/// **The options panel's measures**, points. A frame of 720 lines or more
/// lays out 720 points high (`ui::UiHost::pixels_per_point`), a headset's
/// canvas among them at 853 by 720, and the panel with its tallest tab,
/// ten rows and a heading, stands inside that ([`options_height`]).
pub mod measure {
    /// The panel's width: inside a headset's canvas, 853 points across.
    pub const WIDTH: f32 = 760.0;
    /// The space kept between the panel and the screen's edge.
    pub const MARGIN: f32 = 8.0;
    /// The panel's padding.
    pub const PAD: f32 = 20.0;
    /// A setting's line, and the gap under it.
    pub const LINE: f32 = 36.0;
    pub const LINE_GAP: f32 = 2.0;
    /// A heading over the lines that follow it.
    pub const HEADING: f32 = 26.0;
    /// The title's line, the tab strip, and the gaps round them.
    pub const TITLE: f32 = 28.0;
    pub const TABS: f32 = 30.0;
    pub const GAP: f32 = 8.0;
    /// The explanation's strip: four lines of the small body text.
    pub const STRIP: f32 = 80.0;
    /// The keys' line at the bottom.
    pub const HINT: f32 = 19.0;
    /// Everything but the rows: the accent, the padding, the title, the
    /// tabs, a rule, the strip under a rule, and the keys' line.
    pub const CHROME: f32 = super::ACCENT
        + PAD
        + TITLE
        + GAP
        + TABS
        + 1.0
        + GAP
        + GAP
        + 1.0
        + GAP
        + STRIP
        + GAP
        + HINT
        + PAD;
}

/// The height a tab's entries take.
#[must_use]
pub fn entries_height(tab: Tab, situation: Situation) -> f32 {
    entries(tab, situation)
        .iter()
        .map(|entry| match entry {
            Entry::Heading(_) => measure::HEADING,
            Entry::Setting(_) => measure::LINE + measure::LINE_GAP,
        })
        .sum()
}

/// **The options panel's height and its rows' share of it** on a screen
/// `screen_height` points high: the tallest tab's rows where they fit, so
/// the panel keeps one size from tab to tab, and what the screen leaves
/// where they do not (a 960 by 600 window), the rows then scrolling to
/// keep the chosen one in view.
#[must_use]
pub fn options_height(screen_height: f32, situation: Situation) -> (f32, f32) {
    let tallest = tabs(situation)
        .into_iter()
        .map(|tab| entries_height(tab, situation))
        .fold(0.0, f32::max);
    let room = (screen_height - 2.0 * measure::MARGIN - measure::CHROME).max(measure::LINE);
    let rows = tallest.min(room);
    (measure::CHROME + rows, rows)
}

/// **Paint the menu**, over a dimmed frame: a glass panel in the frame's
/// middle, amber on the chosen item. `subtitle` is the line under the title.
pub fn draw(
    context: &egui::Context,
    menu: MissionMenu,
    situation: Situation,
    subtitle: &str,
) -> Pointer {
    // **On the touch frame** the menu lays out to fit it, and a row is
    // pressed rather than hovered (`touch`).
    if crate::ui::touch::kit::fitted(context) {
        return touch::draw(context, menu, situation, subtitle);
    }
    let mut pointer = Pointer::default();
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(context, |ui| {
            let screen = ui.max_rect();
            // The mission stays in view behind, dimmed hard enough that the
            // panel's text never competes with the HUD's.
            ui.painter()
                .rect_filled(screen, 0.0, colour(palette::FIELD_BLACK.with_alpha(170)));
            if menu.page() == Page::Options {
                pointer = draw_options(ui, menu, situation);
            } else {
                pointer = draw_list(ui, menu, situation, subtitle);
            }
        });
    pointer
}

/// The rows, a question or the wait: tall rows in a narrow panel.
fn draw_list(ui: &egui::Ui, menu: MissionMenu, situation: Situation, subtitle: &str) -> Pointer {
    let mut pointer = Pointer::default();
    let screen = ui.max_rect();
    let painter = ui.painter().clone();
    let pad = theme::frame::PANEL_PADDING;
    let items: Vec<(String, Option<String>, bool)> = match menu.page() {
        Page::Rows => MissionMenu::rows(situation)
            .into_iter()
            .map(|row| {
                (
                    row_label(row, situation).to_uppercase(),
                    Some(row_note(row, situation).to_owned()),
                    false,
                )
            })
            .collect(),
        Page::Confirm(row) => {
            let (_, _, confirm) = question(row, situation);
            vec![
                (confirm.to_uppercase(), None, true),
                ("CANCEL".to_owned(), None, false),
            ]
        }
        Page::Options | Page::Controls | Page::Switching(_) => Vec::new(),
    };
    let (title, body) = match menu.page() {
        Page::Rows | Page::Options | Page::Controls => ("PAUSED".to_owned(), subtitle.to_owned()),
        Page::Confirm(row) => {
            let (title, body, _) = question(row, situation);
            (title.to_uppercase(), body.to_owned())
        }
        // **The desktop's indicator while the mission loads again**
        // (the owner: "please wait, switching..."), held on screen
        // through the load. The whole line overran the panel's width
        // as a headline, so the title is its first two words.
        Page::Switching(side) => (
            "PLEASE WAIT".to_owned(),
            format!(
                "Switching... the mission restarts from its beginning under {}.",
                side.word()
            ),
        ),
    };

    let inner = PANEL_WIDTH - 2.0 * pad;
    let title_galley = painter.layout_no_wrap(
        title,
        crate::ui::font_id(&type_ramp::HEADLINE),
        colour(palette::TEXT_TITLE),
    );
    let body_galley = painter.layout(
        body,
        crate::ui::font_id(&type_ramp::BODY),
        colour(palette::TEXT_BODY),
        inner,
    );
    let hint_galley = painter.layout_no_wrap(
        match menu.page() {
            Page::Rows | Page::Options | Page::Controls => {
                "ARROWS CHOOSE   ENTER SELECT   ESC RESUME".to_owned()
            }
            Page::Confirm(_) => "ARROWS CHOOSE   ENTER SELECT   ESC BACK".to_owned(),
            Page::Switching(side) => {
                format!("LOADING THE MISSION UNDER {}", side.word().to_uppercase())
            }
        },
        crate::ui::font_id(&type_ramp::FOOTNOTE),
        colour(palette::TEXT_MUTED),
    );
    let gap = theme::frame::GUTTER;
    let rest = ACCENT
        + pad
        + title_galley.size().y
        + gap
        + body_galley.size().y
        + pad
        + pad * 0.5
        + hint_galley.size().y
        + pad;
    // A window under 720 lines (960 by 600) holds six rows a little lower.
    let count = items.len().max(1) as f32;
    let row_height = ((screen.height() - 2.0 * measure::MARGIN - rest) / count - gap)
        .clamp(ROW_LEAST, ROW_HEIGHT);
    let height = rest + items.len() as f32 * (row_height + gap);
    let panel = egui::Rect::from_center_size(screen.center(), egui::vec2(PANEL_WIDTH, height));
    painter.rect_filled(panel, 0.0, colour(palette::PANEL_READ));
    painter.rect_stroke(
        panel,
        0.0,
        egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)),
        egui::StrokeKind::Inside,
    );
    let danger_page = matches!(menu.page(), Page::Confirm(_));
    painter.rect_filled(
        egui::Rect::from_min_size(panel.min, egui::vec2(PANEL_WIDTH, ACCENT)),
        0.0,
        colour(if danger_page {
            palette::DANGER
        } else {
            palette::AMBER
        }),
    );

    let left = panel.min.x + pad;
    let mut y = panel.min.y + ACCENT + pad;
    painter.galley(
        egui::pos2(left, y),
        title_galley.clone(),
        colour(palette::TEXT_TITLE),
    );
    y += title_galley.size().y + gap;
    painter.galley(
        egui::pos2(left, y),
        body_galley.clone(),
        colour(palette::TEXT_BODY),
    );
    y += body_galley.size().y + pad;

    for (index, (label, note, danger)) in items.iter().enumerate() {
        let rect = egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(inner, row_height));
        let response = ui.interact(
            rect,
            ui.id().with(("mission-menu", index)),
            egui::Sense::click(),
        );
        if response.hovered() {
            pointer.hovered = Some(index);
        }
        if response.clicked() {
            pointer.clicked = Some(Click::Item(index));
        }
        let chosen = index == menu.chosen();
        let (fill, stroke, ink, sub) = match (chosen, danger) {
            (true, true) => (
                palette::DANGER,
                palette::DANGER,
                palette::TEXT_TITLE,
                palette::TEXT_TITLE,
            ),
            (true, false) => (
                palette::AMBER,
                palette::AMBER,
                palette::ON_AMBER,
                palette::ON_AMBER,
            ),
            (false, true) => (
                palette::DANGER.with_alpha(theme::controls::DANGER_FILL),
                palette::DANGER.with_alpha(theme::controls::DANGER_STROKE),
                palette::MONEY_NEG,
                palette::TEXT_MUTED,
            ),
            (false, false) => (
                palette::ROW,
                palette::STROKE_CONTROL,
                palette::TEXT,
                palette::TEXT_MUTED,
            ),
        };
        painter.rect_filled(rect, 0.0, colour(fill));
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, colour(stroke)),
            egui::StrokeKind::Inside,
        );
        // The chosen row's marker, so the choice reads without colour.
        if chosen {
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(ACCENT, row_height)),
                0.0,
                colour(palette::TEXT_TITLE),
            );
        }
        let label_galley = painter.layout_no_wrap(
            label.clone(),
            crate::ui::font_id(&type_ramp::BUTTON),
            colour(ink),
        );
        let text_left = rect.min.x + 20.0;
        match note {
            Some(note) => {
                let note_galley = painter.layout_no_wrap(
                    note.clone(),
                    crate::ui::font_id(&type_ramp::LIST_SUB),
                    colour(sub),
                );
                let block = label_galley.size().y + 4.0 + note_galley.size().y;
                let top = rect.center().y - block * 0.5;
                painter.galley(
                    egui::pos2(text_left, top),
                    label_galley.clone(),
                    colour(ink),
                );
                painter.galley(
                    egui::pos2(text_left, top + label_galley.size().y + 4.0),
                    note_galley,
                    colour(sub),
                );
            }
            None => {
                painter.galley(
                    egui::pos2(text_left, rect.center().y - label_galley.size().y * 0.5),
                    label_galley.clone(),
                    colour(ink),
                );
            }
        }
        y += row_height + gap;
    }
    y += pad * 0.5 - gap;
    painter.galley(
        egui::pos2(left, y),
        hint_galley.clone(),
        colour(palette::TEXT_MUTED),
    );
    pointer
}

/// A line of text in a style, laid out without wrapping.
fn line(
    painter: &egui::Painter,
    text: &str,
    style: &theme::TypeStyle,
    ink: theme::Colour,
) -> std::sync::Arc<egui::Galley> {
    painter.layout_no_wrap(text.to_owned(), crate::ui::font_id(style), colour(ink))
}

/// A choice's cell: its width for a label this wide.
fn cell_width(label: f32) -> f32 {
    (label + 22.0).max(48.0)
}

/// The height of a choice's cell, and the gap between two.
const CELL_HEIGHT: f32 = 26.0;
const CELL_GAP: f32 = 3.0;
/// A track's width, and the least it shrinks to.
const TRACK: f32 = 150.0;

/// **The top of a page with tabs**: the panel, its title with BACK at its
/// right, and the tab strip over a rule. Answers where the page's own words
/// start.
fn head(
    ui: &egui::Ui,
    panel: egui::Rect,
    title: &str,
    names: &[&str],
    open: usize,
    on_strip: bool,
    pointer: &mut Pointer,
) -> f32 {
    use measure::{GAP, PAD, TABS, TITLE};
    let painter = ui.painter().clone();
    painter.rect_filled(panel, 0.0, colour(palette::PANEL_READ));
    painter.rect_stroke(
        panel,
        0.0,
        egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(panel.min, egui::vec2(panel.width(), ACCENT)),
        0.0,
        colour(palette::AMBER),
    );
    let left = panel.min.x + PAD;
    let right = panel.max.x - PAD;
    let inner = right - left;
    let mut y = panel.min.y + ACCENT + PAD;

    // The title, and BACK at its right for the mouse.
    let title = line(
        &painter,
        title,
        &type_ramp::PANEL_TITLE,
        palette::TEXT_TITLE,
    );
    painter.galley(
        egui::pos2(left, y + (TITLE - title.size().y) * 0.5),
        title,
        colour(palette::TEXT_TITLE),
    );
    {
        let label = line(&painter, "BACK", &type_ramp::BUTTON_INLINE, palette::TEXT);
        let cell = egui::Rect::from_min_size(
            egui::pos2(
                right - cell_width(label.size().x),
                y + (TITLE - CELL_HEIGHT) * 0.5,
            ),
            egui::vec2(cell_width(label.size().x), CELL_HEIGHT),
        );
        let response = ui.interact(
            cell,
            ui.id().with("mission-menu-back"),
            egui::Sense::click(),
        );
        if response.clicked() {
            pointer.clicked = Some(Click::Back);
        }
        painter.rect_stroke(
            cell,
            0.0,
            egui::Stroke::new(
                1.0,
                colour(if response.hovered() {
                    palette::STROKE_HOVER
                } else {
                    palette::STROKE_CONTROL
                }),
            ),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            cell.center() - label.size() * 0.5,
            label,
            colour(palette::TEXT),
        );
    }
    y += TITLE + GAP;

    // The tab strip: the open tab bright over an amber rule, boxed while
    // the choice is on the strip.
    {
        let mut x = left;
        // A page of many tabs on a narrow panel closes them up.
        let words: f32 = names
            .iter()
            .map(|name| {
                line(&painter, name, &type_ramp::TAB, palette::TEXT)
                    .size()
                    .x
            })
            .sum();
        let count = names.len() as f32;
        let pad = ((inner - words - 6.0 * (count - 1.0)) / count).clamp(4.0, 24.0);
        for (index, name) in names.iter().enumerate() {
            let selected = index == open;
            let name = line(
                &painter,
                name,
                &type_ramp::TAB,
                if selected {
                    palette::TEXT_TITLE
                } else {
                    palette::TEXT_MUTED
                },
            );
            let cell =
                egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(name.size().x + pad, TABS));
            let response = ui.interact(
                cell,
                ui.id().with(("mission-menu-tab", index)),
                egui::Sense::click(),
            );
            if response.clicked() {
                pointer.clicked = Some(Click::Tab(index));
            }
            if selected && on_strip {
                painter.rect_filled(cell, 0.0, colour(palette::ROW_SELECTED));
                painter.rect_stroke(
                    cell,
                    0.0,
                    egui::Stroke::new(1.0, colour(palette::ROW_SELECTED_STROKE)),
                    egui::StrokeKind::Inside,
                );
            }
            if selected {
                painter.rect_filled(
                    egui::Rect::from_min_max(egui::pos2(cell.min.x, cell.max.y - 3.0), cell.max),
                    0.0,
                    colour(palette::AMBER),
                );
            }
            painter.galley(
                egui::pos2(
                    cell.min.x + pad * 0.5,
                    cell.center().y - name.size().y * 0.5 - 1.0,
                ),
                name,
                colour(if selected || response.hovered() {
                    palette::TEXT_TITLE
                } else {
                    palette::TEXT_MUTED
                }),
            );
            x = cell.max.x + 6.0;
        }
        // The strip is the page's first item to the pointer too.
        let strip = egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(inner, TABS));
        if ui
            .interact(
                strip,
                ui.id().with("mission-menu-strip"),
                egui::Sense::hover(),
            )
            .hovered()
        {
            pointer.hovered = Some(STRIP);
        }
    }
    y += TABS;
    painter.rect_filled(
        egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(inner, 1.0)),
        0.0,
        colour(palette::DIVIDER),
    );
    y += 1.0 + GAP;
    y
}

/// **The options page** (layout A): the title and BACK, the tab strip, the
/// tab's entries as one-line rows, the chosen item's explanation, and the
/// keys.
#[allow(clippy::too_many_lines)]
fn draw_options(ui: &egui::Ui, menu: MissionMenu, situation: Situation) -> Pointer {
    use measure::{GAP, HEADING, HINT, LINE, LINE_GAP, PAD, STRIP as STRIP_HEIGHT};
    let mut pointer = Pointer::default();
    let screen = ui.max_rect();
    let painter = ui.painter().clone();
    let width = measure::WIDTH.min(screen.width() - 2.0 * measure::MARGIN);
    let (height, rows_height) = options_height(screen.height(), situation);
    let panel = egui::Rect::from_center_size(screen.center(), egui::vec2(width, height));
    let names: Vec<&str> = tabs(situation).into_iter().map(Tab::name).collect();
    let open = menu.tab(situation);
    let mut y = head(
        ui,
        panel,
        "OPTIONS",
        &names,
        menu.tab.min(names.len() - 1),
        menu.chosen() == STRIP,
        &mut pointer,
    );
    let left = panel.min.x + PAD;
    let right = panel.max.x - PAD;
    let inner = right - left;

    // The tab's entries, clipped to their share of the panel and scrolled
    // only as far as keeps the chosen row in view.
    let entries = entries(open, situation);
    let area = egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(inner, rows_height));
    let scroll = {
        let mut top = 0.0;
        let mut item = STRIP;
        let mut wanted: f32 = 0.0;
        for entry in &entries {
            let high = match entry {
                Entry::Heading(_) => HEADING,
                Entry::Setting(_) => {
                    item += 1;
                    LINE + LINE_GAP
                }
            };
            if matches!(entry, Entry::Setting(_)) && item == menu.chosen() {
                wanted = (top + high - rows_height).max(0.0);
            }
            top += high;
        }
        wanted
    };
    let clipped = painter.with_clip_rect(area);
    let mut top = area.min.y - scroll;
    let mut item = STRIP;
    for entry in &entries {
        let setting = match entry {
            Entry::Heading(text) => {
                let heading = line(
                    &clipped,
                    &text.to_uppercase(),
                    &type_ramp::COLUMN_HEADER,
                    palette::AMBER_DIM,
                );
                clipped.galley(
                    egui::pos2(left + 2.0, top + HEADING - heading.size().y - 5.0),
                    heading,
                    colour(palette::AMBER_DIM),
                );
                top += HEADING;
                continue;
            }
            Entry::Setting(setting) => *setting,
        };
        item += 1;
        let rect = egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(inner, LINE));
        top += LINE + LINE_GAP;
        if !area.intersects(rect) {
            continue;
        }
        let seen = rect.intersect(area);
        let response = ui.interact(
            seen,
            ui.id().with(("mission-menu-line", item)),
            egui::Sense::click(),
        );
        if response.hovered() {
            pointer.hovered = Some(item);
        }
        if response.clicked() {
            pointer.clicked = Some(Click::Item(item));
        }
        let chosen = item == menu.chosen();
        let greyed = locked(setting, situation).is_some();
        clipped.rect_filled(
            rect,
            0.0,
            colour(if chosen {
                palette::ROW_SELECTED
            } else {
                palette::ROW
            }),
        );
        if chosen {
            clipped.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, colour(palette::ROW_SELECTED_STROKE)),
                egui::StrokeKind::Inside,
            );
            clipped.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(3.0, LINE)),
                0.0,
                colour(palette::AMBER),
            );
        }
        let ink = match (greyed, chosen) {
            (true, _) => palette::TEXT_DISABLED,
            (false, true) => palette::TEXT_TITLE,
            (false, false) => palette::TEXT,
        };
        let label = line(&clipped, setting_label(setting), &type_ramp::BODY, ink);
        let label_right = rect.min.x + 14.0 + label.size().x;
        clipped.galley(
            egui::pos2(rect.min.x + 14.0, rect.center().y - label.size().y * 0.5),
            label,
            colour(ink),
        );
        let cy = rect.center().y;
        let edge = rect.max.x - 8.0;
        let room = edge - label_right - 18.0;
        let value = |change: Change| Click::Value(item, change);
        // A hit inside the row, clipped to what is seen of it.
        let hit = |ui: &egui::Ui, at: egui::Rect, id: (&str, usize), sense: egui::Sense| {
            ui.interact(
                at.intersect(area),
                ui.id().with(("mission-menu-value", item, id)),
                sense,
            )
        };
        // One of a list between two arrows: what a row too long for its
        // choices falls back to, so nothing ever overlaps its label.
        let mut stepped = |ui: &egui::Ui, words: &str, lower: bool, higher: bool| {
            let words = line(
                &clipped,
                words,
                &type_ramp::BUTTON_SMALL,
                if greyed {
                    palette::TEXT_DISABLED
                } else {
                    palette::AMBER
                },
            );
            let arrow = |ui: &egui::Ui, x: f32, towards: f32, enabled: bool, id: &str| -> bool {
                let at = egui::Rect::from_center_size(egui::pos2(x, cy), egui::vec2(24.0, LINE));
                let response = hit(ui, at, (id, 0), egui::Sense::click());
                let fill = if !enabled || greyed {
                    palette::TEXT_DISABLED
                } else if response.hovered() {
                    palette::AMBER_BRIGHT
                } else {
                    palette::AMBER_DIM
                };
                clipped.add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(x - 5.0 * towards, cy - 7.0),
                        egui::pos2(x - 5.0 * towards, cy + 7.0),
                        egui::pos2(x + 5.0 * towards, cy),
                    ],
                    colour(fill),
                    egui::Stroke::NONE,
                ));
                enabled && response.clicked()
            };
            let words_left = edge - 24.0 - words.size().x;
            if arrow(ui, edge - 10.0, 1.0, higher, "higher") {
                pointer.clicked = Some(value(Change::Step(1)));
            }
            if arrow(ui, words_left - 14.0, -1.0, lower, "lower") {
                pointer.clicked = Some(value(Change::Step(-1)));
            }
            clipped.galley(
                egui::pos2(words_left, cy - words.size().y * 0.5),
                words,
                colour(palette::AMBER),
            );
        };
        match control(setting, situation) {
            Control::Choices { labels, at } => {
                let galleys: Vec<_> = labels
                    .iter()
                    .enumerate()
                    .map(|(index, label)| {
                        let ink = match (Some(index) == at, greyed) {
                            (true, _) => palette::ON_AMBER,
                            (false, true) => palette::TEXT_DISABLED,
                            (false, false) => palette::TEXT,
                        };
                        (line(&clipped, label, &type_ramp::BUTTON_INLINE, ink), ink)
                    })
                    .collect();
                let total: f32 = galleys
                    .iter()
                    .map(|(galley, _)| cell_width(galley.size().x) + CELL_GAP)
                    .sum();
                if total > room {
                    let words = at.map_or("CUSTOM", |at| labels[at].as_str());
                    stepped(ui, words, at != Some(0), at != Some(labels.len() - 1));
                } else {
                    let mut x = edge;
                    for (index, (galley, ink)) in galleys.into_iter().enumerate().rev() {
                        let wide = cell_width(galley.size().x);
                        let cell = egui::Rect::from_min_size(
                            egui::pos2(x - wide, cy - CELL_HEIGHT * 0.5),
                            egui::vec2(wide, CELL_HEIGHT),
                        );
                        x -= wide + CELL_GAP;
                        let response = hit(ui, cell, ("choice", index), egui::Sense::click());
                        if response.clicked() {
                            pointer.clicked = Some(value(Change::Choose(index)));
                        }
                        if Some(index) == at {
                            clipped.rect_filled(
                                cell,
                                0.0,
                                colour(if greyed {
                                    palette::AMBER_DIM.with_alpha(150)
                                } else {
                                    palette::AMBER
                                }),
                            );
                        } else {
                            clipped.rect_stroke(
                                cell,
                                0.0,
                                egui::Stroke::new(
                                    1.0,
                                    colour(if response.hovered() && !greyed {
                                        palette::STROKE_HOVER
                                    } else {
                                        palette::STROKE_CONTROL
                                    }),
                                ),
                                egui::StrokeKind::Inside,
                            );
                        }
                        clipped.galley(cell.center() - galley.size() * 0.5, galley, colour(ink));
                    }
                }
            }
            Control::Track {
                low,
                high,
                mark,
                value: number,
                words,
            } => {
                let ink = if greyed {
                    palette::TEXT_DISABLED
                } else {
                    palette::AMBER
                };
                let words = line(
                    &clipped,
                    &words.to_uppercase(),
                    &type_ramp::BUTTON_SMALL,
                    ink,
                );
                let wide = TRACK.min(room - words.size().x - 14.0).max(60.0);
                let track = egui::Rect::from_min_max(
                    egui::pos2(edge - 6.0 - wide, cy - 2.0),
                    egui::pos2(edge - 6.0, cy + 2.0),
                );
                let span = f32::from(high.saturating_sub(low)).max(1.0);
                let share = |n: u8| (f32::from(n.saturating_sub(low)) / span).clamp(0.0, 1.0);
                clipped.galley(
                    egui::pos2(
                        track.min.x - 14.0 - words.size().x,
                        cy - words.size().y * 0.5,
                    ),
                    words,
                    colour(ink),
                );
                clipped.rect_filled(track, 0.0, colour(palette::TEXT_MUTED.with_alpha(110)));
                clipped.rect_filled(
                    egui::Rect::from_min_max(
                        track.min,
                        egui::pos2(track.min.x + wide * share(number), track.max.y),
                    ),
                    0.0,
                    colour(ink),
                );
                clipped.rect_filled(
                    egui::Rect::from_center_size(
                        egui::pos2(track.min.x + wide * share(mark), cy),
                        egui::vec2(2.0, 16.0),
                    ),
                    0.0,
                    colour(palette::TEXT_MUTED),
                );
                clipped.rect_filled(
                    egui::Rect::from_center_size(
                        egui::pos2(track.min.x + wide * share(number), cy),
                        egui::vec2(7.0, 18.0),
                    ),
                    0.0,
                    colour(if greyed {
                        palette::TEXT_DISABLED
                    } else {
                        palette::TEXT_TITLE
                    }),
                );
                let response = hit(
                    ui,
                    track.expand2(egui::vec2(6.0, LINE * 0.5 - 2.0)),
                    ("track", 0),
                    egui::Sense::click_and_drag(),
                );
                if (response.clicked() || response.dragged())
                    && let Some(at) = response.interact_pointer_pos()
                {
                    let along = ((at.x - track.min.x) / wide).clamp(0.0, 1.0);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let wanted = low + (along * span).round() as u8;
                    if wanted != number {
                        pointer.clicked = Some(value(Change::Number(wanted)));
                    }
                }
            }
            Control::Steps {
                words,
                lower,
                higher,
            } => stepped(ui, &words, lower, higher),
        }
        // A lever over the row is named beside its label, in two words
        // that never reach the choices; the strip says which.
        if matches!(setting, Setting::Row(id) if rows::lever(id).is_some()) {
            let tag = line(
                &clipped,
                "LEVER",
                &type_ramp::STATUS_BADGE,
                palette::AMBER_DIM,
            );
            if tag.size().x + 10.0 < room {
                clipped.galley(
                    egui::pos2(label_right + 10.0, cy - tag.size().y * 0.5),
                    tag,
                    colour(palette::AMBER_DIM),
                );
            }
        }
    }
    y += rows_height + GAP;
    painter.rect_filled(
        egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(inner, 1.0)),
        0.0,
        colour(palette::DIVIDER),
    );
    y += 1.0 + GAP;

    // The chosen item's explanation.
    let words = match menu.chosen_setting(situation) {
        Some(setting) => strip(setting, situation),
        None => tab_about(open).to_owned(),
    };
    let strip_rect =
        egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(inner, STRIP_HEIGHT));
    let explanation = painter.layout(
        words,
        crate::ui::font_id(&type_ramp::BODY_SMALL),
        colour(palette::TEXT_BODY),
        inner,
    );
    painter.with_clip_rect(strip_rect).galley(
        strip_rect.min,
        explanation,
        colour(palette::TEXT_BODY),
    );
    y += STRIP_HEIGHT + GAP;
    let hint = line(
        &painter,
        "UP DOWN ROW   LEFT RIGHT CHANGE   ENTER NEXT   Q E TAB   ESC BACK",
        &type_ramp::FOOTNOTE,
        palette::TEXT_MUTED,
    );
    painter.galley(
        egui::pos2(left, y + (HINT - hint.size().y) * 0.5),
        hint,
        colour(palette::TEXT_MUTED),
    );
    pointer
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFERED: controls::Offered = controls::Offered {
        devices: false,
        touch: false,
        last: controls::Source::KeyboardMouse,
    };
    const CAMPAIGN: Situation = Situation {
        shell_behind: true,
        campaign: true,
        flies_again: false,
        coop: None,
        over: false,
        cockpit: Some(crate::cockpit_modes::Mode::Active),
        displays_in_view: true,
        vr: false,
        restart_as: None,
        remade_cockpit: true,
        classic_look: false,
        controls: OFFERED,
    };
    const STANDALONE: Situation = Situation {
        shell_behind: false,
        campaign: false,
        flies_again: false,
        coop: None,
        over: false,
        cockpit: Some(crate::cockpit_modes::Mode::Active),
        displays_in_view: true,
        vr: false,
        restart_as: None,
        remade_cockpit: true,
        classic_look: false,
        controls: OFFERED,
    };
    /// A campaign contract's Enhanced flight, its caller able to restart it.
    const RESTARTABLE: Situation = Situation {
        restart_as: Some(Side::Classic),
        ..CAMPAIGN
    };
    /// A contract whose failure would end the career, outside Classic.
    const FLIES_AGAIN: Situation = Situation {
        flies_again: true,
        ..CAMPAIGN
    };

    /// **The menu says what leaving such a mission does** (ADR 0327): the
    /// row and both questions promise the mission back and no failure, and
    /// every other contract's say what they said.
    #[test]
    fn a_mission_that_can_be_flown_again_says_so() {
        for row in [Row::Abort, Row::Quit] {
            let (_, words, _) = question(row, FLIES_AGAIN);
            assert!(words.contains("not recorded"), "{words}");
            assert!(!words.contains("as a failure"), "{words}");
            let (_, words, _) = question(row, CAMPAIGN);
            assert!(words.contains("as a failure"), "{words}");
        }
        assert!(row_note(Row::Abort, FLIES_AGAIN).contains("not recorded"));
        assert_eq!(row_note(Row::Abort, CAMPAIGN), "Counts as a failed mission");
        let over = Situation {
            over: true,
            ..FLIES_AGAIN
        };
        assert_eq!(row_note(Row::Abort, over), "On to the debrief");
    }
    /// **In co-op the menu says whose mission it ends**: the commander's
    /// words are of every player, a contract's failure or its return; a
    /// guest's are of himself, and never of the contract.
    #[test]
    fn a_coop_missions_words_fit_the_commander_and_a_guest() {
        let commander = |flies_again| Situation {
            flies_again,
            coop: Some(Coop::Commander { flies_again }),
            ..CAMPAIGN
        };
        let guest = Situation {
            campaign: false,
            coop: Some(Coop::Guest),
            ..CAMPAIGN
        };
        for row in [Row::Abort, Row::Quit] {
            for flies_again in [true, false] {
                let (_, words, _) = question(row, commander(flies_again));
                assert!(words.contains("every player"), "{words}");
                assert_eq!(words.contains("not recorded"), flies_again, "{words}");
                assert_eq!(words.contains("as a failure"), !flies_again, "{words}");
            }
            let (_, words, _) = question(row, guest);
            assert!(words.contains("The others fly on"), "{words}");
            assert!(!words.contains("recorded"), "{words}");
        }
        assert_eq!(row_label(Row::Abort, guest), "Leave mission");
        assert_eq!(row_note(Row::Abort, guest), "The others fly on");
        assert_eq!(row_label(Row::Abort, commander(true)), "Abort mission");
        assert_eq!(
            row_note(Row::Abort, commander(true)),
            "Everyone back before the mission"
        );
        let over = |situation| Situation {
            over: true,
            ..situation
        };
        assert_eq!(row_note(Row::Abort, over(guest)), "Back to the lobby");
        assert_eq!(
            row_note(Row::Abort, over(commander(true))),
            "On to the debrief"
        );
    }

    /// The same flight in a headset.
    const HEADSET: Situation = Situation {
        vr: true,
        ..CAMPAIGN
    };

    /// **The restart's row stands after *Controls*** in every place it is
    /// offered: a contract's, instant action's (abort below it) and the
    /// command line's (quit below it); named for the other preset.
    #[test]
    fn the_restart_row_follows_controls_and_names_the_other_preset() {
        assert_eq!(
            MissionMenu::rows(RESTARTABLE),
            vec![
                Row::Resume,
                Row::Options,
                Row::Controls,
                Row::Restart,
                Row::Abort,
                Row::Quit
            ]
        );
        let command_line = Situation {
            restart_as: Some(Side::Enhanced),
            ..STANDALONE
        };
        assert_eq!(
            MissionMenu::rows(command_line),
            vec![
                Row::Resume,
                Row::Options,
                Row::Controls,
                Row::Restart,
                Row::Quit
            ]
        );
        assert_eq!(row_label(Row::Restart, RESTARTABLE), "Restart as Classic");
        assert_eq!(row_label(Row::Restart, command_line), "Restart as Enhanced");
        assert!(row_note(Row::Restart, RESTARTABLE).contains("not recorded"));
        assert!(!MissionMenu::rows(CAMPAIGN).contains(&Row::Restart));
    }

    /// **The restart asks once, on *Cancel***, as *Abort* does: `Enter,
    /// Enter` is back on the rows with the row chosen; confirmed, it is
    /// taken once and the menu stays up on "please wait, switching...",
    /// where every key waits.
    #[test]
    fn the_restart_asks_first_then_waits_on_the_switch() {
        let mut menu = opened();
        menu.key(MenuKey::Down, RESTARTABLE);
        menu.key(MenuKey::Down, RESTARTABLE);
        menu.key(MenuKey::Down, RESTARTABLE);
        assert_eq!(menu.key(MenuKey::Take, RESTARTABLE), Outcome::Stay);
        assert_eq!(menu.page(), Page::Confirm(Row::Restart));
        assert_eq!(menu.chosen(), CANCEL);
        assert_eq!(menu.key(MenuKey::Take, RESTARTABLE), Outcome::Stay);
        assert_eq!(menu.page(), Page::Rows);
        assert_eq!(menu.chosen(), 3, "back on the row that asked");
        let (title, body, button) = question(Row::Restart, RESTARTABLE);
        assert_eq!(
            (title, button),
            ("Restart as Classic?", "Restart as Classic")
        );
        assert!(body.contains("not recorded") && body.contains("Classic"));

        menu.key(MenuKey::Take, RESTARTABLE);
        menu.key(MenuKey::Up, RESTARTABLE);
        assert_eq!(
            menu.key(MenuKey::Take, RESTARTABLE),
            Outcome::Restart(Side::Classic)
        );
        assert!(menu.is_open(), "the mission stays held");
        assert_eq!(menu.page(), Page::Switching(Side::Classic));
        for key in [
            MenuKey::Take,
            MenuKey::Back,
            MenuKey::Up,
            MenuKey::Down,
            MenuKey::Left,
            MenuKey::TabRight,
        ] {
            assert_eq!(menu.key(key, RESTARTABLE), Outcome::Stay, "{key:?}");
        }
        assert_eq!(menu.take(0, RESTARTABLE), Outcome::Stay, "a click too");
        assert_eq!(
            menu.click(Click::Item(0), RESTARTABLE),
            Outcome::Stay,
            "and the pointer's"
        );
        assert_eq!(menu.page(), Page::Switching(Side::Classic));
    }

    /// **Not after the mission has ended**: the caller offers no side at
    /// the viewpoint hold, and a stale confirm with none goes back to the
    /// rows rather than restarting.
    #[test]
    fn with_no_side_offered_a_restart_cannot_be_taken() {
        let mut menu = opened();
        menu.take(3, RESTARTABLE);
        assert_eq!(menu.page(), Page::Confirm(Row::Restart));
        assert_eq!(menu.take(0, CAMPAIGN), Outcome::Stay);
        assert_eq!(menu.page(), Page::Rows);
        let mut menu = MissionMenu::default();
        menu.show_switching(Side::Enhanced);
        assert!(menu.is_open());
        assert_eq!(menu.page(), Page::Switching(Side::Enhanced));
    }

    /// **Six rows stand whole in every window**, a 960 by 600 one too.
    #[test]
    fn six_rows_fit_every_window() {
        for size in [(960, 600), (1280, 720), (1920, 1080), crate::vr_hud::CANVAS] {
            let mut host = crate::ui::UiHost::new();
            let mut screen = egui::Rect::NOTHING;
            for _ in 0..2 {
                host.run(size, |context| {
                    screen = context.screen_rect();
                    draw(context, opened(), RESTARTABLE, "Mission clock 00:00");
                });
            }
            let rows = crate::ui::touch::kit::pressables(host.context());
            assert_eq!(rows.len(), 6);
            for (_, rect) in rows {
                // The title is over the first row and the hint under the last.
                assert!(rect.top() > screen.top() + 60.0, "{size:?}: {rect:?}");
                assert!(rect.bottom() < screen.bottom() - 30.0, "{size:?}: {rect:?}");
                assert!(rect.height() >= ROW_LEAST, "{size:?}: {rect:?}");
            }
        }
    }

    fn opened() -> MissionMenu {
        let mut menu = MissionMenu::default();
        menu.open();
        menu
    }

    /// The menu on its options page at a tab, the strip chosen.
    fn options(tab: Tab, situation: Situation) -> MissionMenu {
        let mut menu = MissionMenu::default();
        menu.show_options(tab, situation);
        menu
    }

    /// The place of a setting among a tab's items (the strip is 0).
    fn item(tab: Tab, setting: Setting, situation: Situation) -> usize {
        1 + settings(tab, situation)
            .iter()
            .position(|s| *s == setting)
            .unwrap_or_else(|| panic!("{setting:?} is not on {tab:?}"))
    }

    /// Audit step: 6 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_pause_menu_walks_resume_abort_and_quit() {
        // it_opens_on_resume_and_esc_resumes
        {
            let mut menu = opened();
            assert_eq!(
                menu.page(),
                Page::Rows,
                "it_opens_on_resume_and_esc_resumes"
            );
            assert_eq!(menu.chosen(), 0, "it_opens_on_resume_and_esc_resumes");
            assert_eq!(
                menu.key(MenuKey::Back, CAMPAIGN),
                Outcome::Resume,
                "it_opens_on_resume_and_esc_resumes"
            );
            assert!(!menu.is_open(), "it_opens_on_resume_and_esc_resumes");
        }
        // enter_on_the_first_row_resumes
        {
            let mut menu = opened();
            assert_eq!(
                menu.key(MenuKey::Take, CAMPAIGN),
                Outcome::Resume,
                "enter_on_the_first_row_resumes"
            );
        }
        // abort_asks_first_and_the_question_opens_on_cancel
        // **Nothing ends a mission on one key.** Abort asks, and asks with
        // *Cancel* chosen, so `Down`, `Enter`, `Enter` is back on the rows.
        {
            let mut menu = opened();
            menu.key(MenuKey::Down, CAMPAIGN);
            menu.key(MenuKey::Down, CAMPAIGN);
            menu.key(MenuKey::Down, CAMPAIGN);
            assert_eq!(
                menu.key(MenuKey::Take, CAMPAIGN),
                Outcome::Stay,
                "abort_asks_first_and_the_question_opens_on_cancel"
            );
            assert_eq!(
                menu.page(),
                Page::Confirm(Row::Abort),
                "abort_asks_first_and_the_question_opens_on_cancel"
            );
            assert_eq!(
                menu.chosen(),
                CANCEL,
                "abort_asks_first_and_the_question_opens_on_cancel"
            );
            assert_eq!(
                menu.key(MenuKey::Take, CAMPAIGN),
                Outcome::Stay,
                "abort_asks_first_and_the_question_opens_on_cancel"
            );
            assert_eq!(
                menu.page(),
                Page::Rows,
                "abort_asks_first_and_the_question_opens_on_cancel"
            );
            assert_eq!(
                menu.chosen(),
                3,
                "abort_asks_first_and_the_question_opens_on_cancel: back on the row that asked"
            );

            menu.key(MenuKey::Take, CAMPAIGN);
            menu.key(MenuKey::Up, CAMPAIGN);
            assert_eq!(
                menu.key(MenuKey::Take, CAMPAIGN),
                Outcome::Abort,
                "abort_asks_first_and_the_question_opens_on_cancel"
            );
            assert!(
                !menu.is_open(),
                "abort_asks_first_and_the_question_opens_on_cancel"
            );
        }
        // esc_on_a_question_steps_back_not_out
        {
            let mut menu = opened();
            menu.take(4, CAMPAIGN);
            assert_eq!(
                menu.page(),
                Page::Confirm(Row::Quit),
                "esc_on_a_question_steps_back_not_out"
            );
            assert_eq!(
                menu.key(MenuKey::Back, CAMPAIGN),
                Outcome::Stay,
                "esc_on_a_question_steps_back_not_out"
            );
            assert!(menu.is_open(), "esc_on_a_question_steps_back_not_out");
            assert_eq!(
                menu.page(),
                Page::Rows,
                "esc_on_a_question_steps_back_not_out"
            );
            assert_eq!(menu.chosen(), 4, "esc_on_a_question_steps_back_not_out");
        }
        // quit_confirmed_quits
        {
            let mut menu = opened();
            menu.take(4, CAMPAIGN);
            assert_eq!(
                menu.take(0, CAMPAIGN),
                Outcome::Quit,
                "quit_confirmed_quits"
            );
        }
        // a_closed_menu_takes_nothing
        {
            let mut menu = MissionMenu::default();
            assert_eq!(
                menu.key(MenuKey::Take, CAMPAIGN),
                Outcome::Stay,
                "a_closed_menu_takes_nothing"
            );
            assert_eq!(
                menu.take(0, CAMPAIGN),
                Outcome::Stay,
                "a_closed_menu_takes_nothing"
            );
            assert_eq!(
                menu.click(Click::Back, CAMPAIGN),
                Outcome::Stay,
                "a_closed_menu_takes_nothing"
            );
        }
    }

    #[test]
    fn the_choice_wraps_both_ways() {
        let mut menu = opened();
        menu.key(MenuKey::Up, CAMPAIGN);
        assert_eq!(menu.chosen(), 4, "up from the top is quit");
        menu.key(MenuKey::Down, CAMPAIGN);
        assert_eq!(menu.chosen(), 0);
        // Left and right are the options page's; the rows take neither.
        assert_eq!(menu.key(MenuKey::Left, CAMPAIGN), Outcome::Stay);
        assert_eq!(menu.key(MenuKey::TabRight, CAMPAIGN), Outcome::Stay);
        assert_eq!((menu.page(), menu.chosen()), (Page::Rows, 0));
    }

    #[test]
    fn leaving_a_finished_mission_is_not_asked_about() {
        let over = Situation {
            over: true,
            ..CAMPAIGN
        };
        let mut menu = opened();
        assert_eq!(row_label(Row::Abort, over), "Leave mission");
        assert_eq!(menu.take(3, over), Outcome::Abort);
    }

    #[test]
    fn with_no_shell_behind_there_is_nowhere_to_abort_to() {
        assert_eq!(
            MissionMenu::rows(STANDALONE),
            vec![Row::Resume, Row::Options, Row::Controls, Row::Quit]
        );
        let mut menu = opened();
        menu.key(MenuKey::Up, STANDALONE);
        assert_eq!(menu.key(MenuKey::Take, STANDALONE), Outcome::Stay);
        assert_eq!(menu.page(), Page::Confirm(Row::Quit));
    }

    #[test]
    fn the_pointer_chooses_what_it_hovers() {
        let mut menu = opened();
        menu.hover(2, CAMPAIGN);
        assert_eq!(menu.chosen(), 2);
        menu.hover(7, CAMPAIGN);
        assert_eq!(menu.chosen(), 2, "a stale index is ignored");
    }

    /// **Options opens on its first tab with the strip chosen**, a setting
    /// changes from its row with the menu kept up, and `Esc` or BACK
    /// returns to the rows with *Options* chosen.
    #[test]
    fn options_change_a_setting_and_esc_returns_to_the_rows() {
        let mut menu = opened();
        menu.key(MenuKey::Down, CAMPAIGN);
        assert_eq!(menu.key(MenuKey::Take, CAMPAIGN), Outcome::Stay);
        assert_eq!(menu.page(), Page::Options);
        assert_eq!(menu.tab(CAMPAIGN), Tab::Graphics);
        assert_eq!(menu.chosen(), STRIP);
        assert_eq!(menu.chosen_setting(CAMPAIGN), None);
        assert_eq!(menu.key(MenuKey::TabRight, CAMPAIGN), Outcome::Stay);
        let cockpit = item(Tab::Cockpit, Setting::Cockpit, CAMPAIGN);
        assert_eq!(
            menu.take(cockpit, CAMPAIGN),
            Outcome::Change(Setting::Cockpit, Change::Forward)
        );
        assert_eq!(menu.chosen_setting(CAMPAIGN), Some(Setting::Cockpit));
        assert_eq!(
            menu.key(MenuKey::Right, CAMPAIGN),
            Outcome::Change(Setting::Cockpit, Change::Step(1))
        );
        assert!(menu.is_open());
        assert_eq!(menu.page(), Page::Options);
        assert_eq!(menu.key(MenuKey::Back, CAMPAIGN), Outcome::Stay);
        assert_eq!(menu.page(), Page::Rows);
        assert_eq!(menu.chosen(), 1, "back on Options");
        let mut menu = options(Tab::Sound, CAMPAIGN);
        assert_eq!(menu.click(Click::Back, CAMPAIGN), Outcome::Stay);
        assert_eq!((menu.page(), menu.chosen()), (Page::Rows, 1));
    }

    /// **No renderer in a flight** (the owner, 2026-11-12: "Remove option
    /// to change renderer between hardware and software mid-flight"): no
    /// tab of any flight's Options holds the Graphics page's Renderer row
    /// or a choice of the software rasteriser, and walking every row of
    /// every tab with the keys changes nothing but the rows it holds. The
    /// title's Graphics page keeps the row, for the next start.
    #[test]
    fn the_pause_menu_offers_no_renderer_row() {
        let classic = Situation {
            cockpit: None,
            classic_look: true,
            ..HEADSET
        };
        let archive = Situation {
            remade_cockpit: false,
            over: true,
            ..STANDALONE
        };
        for situation in [CAMPAIGN, STANDALONE, RESTARTABLE, HEADSET, classic, archive] {
            for tab in tabs(situation) {
                let held = settings(tab, situation);
                for setting in &held {
                    assert_ne!(*setting, Setting::Row(Id::Renderer), "{tab:?}");
                    assert_ne!(setting_label(*setting), "Renderer", "{tab:?}");
                    if let Control::Choices { labels, .. } = control(*setting, situation) {
                        assert!(
                            !labels.iter().any(|l| l.eq_ignore_ascii_case("software")),
                            "{setting:?} on {tab:?} offers {labels:?}"
                        );
                    }
                }
                let mut menu = options(tab, situation);
                for _ in 0..=held.len() {
                    menu.key(MenuKey::Down, situation);
                    for key in [MenuKey::Take, MenuKey::Left, MenuKey::Right] {
                        match menu.key(key, situation) {
                            Outcome::Stay => {}
                            Outcome::Change(setting, _) => {
                                assert!(held.contains(&setting), "{setting:?} on {tab:?}");
                            }
                            other => panic!("{other:?} from {key:?} on {tab:?}"),
                        }
                    }
                }
            }
        }
        assert!(
            rows::PageTab::Advanced
                .entries()
                .contains(&rows::Entry::Row(Id::Renderer)),
            "the title's Graphics page keeps its Renderer row"
        );
    }

    /// **The tabs and what each holds** (`docs/PAUSE_MENU_DESIGN.md`,
    /// layout A): three on the desktop and the headset's fourth; what
    /// applies at once first and the rows that wait for the next flight
    /// under their heading; this flight's cockpit mode under the Enhanced
    /// HUD only.
    #[test]
    fn each_tab_holds_its_group() {
        use Entry::{Heading, Setting as S};
        let row = |id| S(Setting::Row(id));
        assert_eq!(
            tabs(CAMPAIGN),
            vec![Tab::Graphics, Tab::Cockpit, Tab::Sound]
        );
        assert_eq!(
            tabs(HEADSET),
            vec![Tab::Graphics, Tab::Cockpit, Tab::Sound, Tab::Vr]
        );
        assert_eq!(
            entries(Tab::Graphics, CAMPAIGN),
            vec![
                row(Id::Quality),
                row(Id::FrameCap),
                row(Id::RenderScale),
                row(Id::Upscaling),
                row(Id::AntiAliasing),
                row(Id::FieldOfView),
                row(Id::FoliageDistance),
                Heading(NEXT_FLIGHT),
                row(Id::WorldTextures),
                row(Id::GroundDetail),
                row(Id::Shadows),
                row(Id::BlastShadows),
                row(Id::WindowGlass),
            ]
        );
        // A headset sets its own field of view.
        assert!(!settings(Tab::Graphics, HEADSET).contains(&Setting::Row(Id::FieldOfView)));
        assert_eq!(
            entries(Tab::Cockpit, CAMPAIGN),
            vec![
                S(Setting::Cockpit),
                row(Id::DisplayRefresh),
                row(Id::DashModel),
                row(Id::CockpitBob),
                row(Id::ReduceFlashing),
                Heading(NEXT_FLIGHT),
                row(Id::CockpitLights),
            ]
        );
        let classic = Situation {
            cockpit: None,
            ..HEADSET
        };
        assert!(!settings(Tab::Cockpit, classic).contains(&Setting::Cockpit));
        assert_eq!(
            settings(Tab::Sound, CAMPAIGN),
            [Level::Master, Level::Effects, Level::Speech, Level::Music].map(Setting::Volume)
        );
        assert_eq!(
            settings(Tab::Vr, HEADSET),
            vec![
                Setting::Row(Id::VrDistance),
                Setting::Row(Id::VrSize),
                Setting::Row(Id::VrLayout),
                Setting::Row(Id::VrCompassPitch),
                Setting::Row(Id::VrCentreDrop),
                Setting::Row(Id::VrDashHide),
                Setting::Row(Id::VrRecoil),
            ]
        );
        // Under the original's HUD the headset's layout is Classic's lock,
        // and the recoil, the Enhanced HUD's, is not offered.
        assert!(settings(Tab::Vr, classic).contains(&Setting::Row(Id::VrClassic)));
        assert!(!settings(Tab::Vr, classic).contains(&Setting::Row(Id::VrLayout)));
        assert!(!settings(Tab::Vr, classic).contains(&Setting::Row(Id::VrRecoil)));
    }

    /// **The strip is the first item, and left and right on it change the
    /// tab**, going round, so a pad or a hat reaches every tab; `Q` and
    /// `E` change it from any row, and the choice stays on a row the new
    /// tab has.
    #[test]
    fn the_tabs_turn_from_the_strip_and_from_any_row() {
        let mut menu = options(Tab::Graphics, HEADSET);
        assert_eq!(menu.key(MenuKey::Right, HEADSET), Outcome::Stay);
        assert_eq!(menu.tab(HEADSET), Tab::Cockpit);
        assert_eq!(menu.key(MenuKey::Left, HEADSET), Outcome::Stay);
        assert_eq!(menu.key(MenuKey::Left, HEADSET), Outcome::Stay);
        assert_eq!(menu.tab(HEADSET), Tab::Vr, "left of the first is the last");
        assert_eq!(menu.key(MenuKey::Take, HEADSET), Outcome::Stay);
        assert_eq!(
            menu.tab(HEADSET),
            Tab::Graphics,
            "Enter on the strip is the next"
        );
        // Down to the last row of Graphics, then E: Cockpit has fewer rows.
        menu.key(MenuKey::Up, HEADSET);
        let last = settings(Tab::Graphics, HEADSET).len();
        assert_eq!(menu.chosen(), last, "up from the strip is the last row");
        assert_eq!(menu.key(MenuKey::TabRight, HEADSET), Outcome::Stay);
        assert_eq!(menu.tab(HEADSET), Tab::Cockpit);
        assert_eq!(menu.chosen(), settings(Tab::Cockpit, HEADSET).len());
        assert_eq!(menu.key(MenuKey::TabLeft, HEADSET), Outcome::Stay);
        assert_eq!(menu.tab(HEADSET), Tab::Graphics);
        // The pointer shows a tab by its place and chooses the strip.
        assert_eq!(menu.click(Click::Tab(2), HEADSET), Outcome::Stay);
        assert_eq!((menu.tab(HEADSET), menu.chosen()), (Tab::Sound, STRIP));
        assert_eq!(menu.click(Click::Tab(9), HEADSET), Outcome::Stay);
        assert_eq!(menu.tab(HEADSET), Tab::Sound, "a stale tab is ignored");
    }

    /// **Left and right change the chosen row's value, Enter steps it on,
    /// and a click takes a choice by name**; the menu stays up, and a
    /// click on a row's line only chooses it.
    #[test]
    fn a_rows_keys_and_clicks_change_its_value() {
        let mut menu = options(Tab::Cockpit, CAMPAIGN);
        menu.key(MenuKey::Down, CAMPAIGN);
        assert_eq!(menu.chosen_setting(CAMPAIGN), Some(Setting::Cockpit));
        assert_eq!(
            menu.key(MenuKey::Left, CAMPAIGN),
            Outcome::Change(Setting::Cockpit, Change::Step(-1))
        );
        assert_eq!(
            menu.key(MenuKey::Take, CAMPAIGN),
            Outcome::Change(Setting::Cockpit, Change::Forward)
        );
        let bob = item(Tab::Cockpit, Setting::Row(Id::CockpitBob), CAMPAIGN);
        assert_eq!(menu.click(Click::Item(bob), CAMPAIGN), Outcome::Stay);
        assert_eq!(menu.chosen(), bob);
        let music =
            options(Tab::Sound, CAMPAIGN).click(Click::Value(4, Change::Number(3)), CAMPAIGN);
        assert!(
            music == Outcome::Change(Setting::Volume(Level::Music), Change::Number(3))
                || music == Outcome::Stay,
            "the music's level, unless its lever decides it: {music:?}"
        );
        assert_eq!(
            menu.click(Click::Value(40, Change::Forward), CAMPAIGN),
            Outcome::Stay,
            "a stale item is ignored"
        );
        assert!(menu.is_open());
        assert_eq!(menu.page(), Page::Options);
    }

    /// **A row with nothing to change here stays as it is**: the remade
    /// cockpit's rows in a flight that draws the original's, the render
    /// scale under Classic's look; and the strip says why.
    #[test]
    fn a_greyed_row_changes_nothing_and_says_why() {
        let archive = Situation {
            remade_cockpit: false,
            ..CAMPAIGN
        };
        let mut menu = options(Tab::Cockpit, archive);
        let refresh = item(Tab::Cockpit, Setting::Row(Id::DisplayRefresh), archive);
        assert_eq!(menu.take(refresh, archive), Outcome::Stay);
        assert_eq!(menu.key(MenuKey::Left, archive), Outcome::Stay);
        assert!(strip(Setting::Row(Id::DisplayRefresh), archive).contains("remade cockpit"));
        let classic = Situation {
            classic_look: true,
            cockpit: None,
            ..CAMPAIGN
        };
        assert!(locked(Setting::Row(Id::RenderScale), classic).is_some());
        assert!(locked(Setting::Row(Id::Shadows), classic).is_some());
    }

    /// **The panel stands inside a headset's canvas and a 720-line frame**
    /// with its tallest tab whole, the owner's complaint of 2026-11-11
    /// ("can't fit all items vertically on-screen in VR"), but for the
    /// desktop's Graphics tab at 720 lines, which scrolls since the frame
    /// rate cap joined it (his word of 2026-11-28); on a 960 by 600 window
    /// the rows take what is left and scroll.
    #[test]
    fn the_options_fit_a_headsets_canvas() {
        let points = |size: (u32, u32)| {
            let scale = crate::ui::UiHost::pixels_per_point(size.1);
            (size.0 as f32 / scale, size.1 as f32 / scale)
        };
        let (width, height) = points(crate::vr_hud::CANVAS);
        assert!(measure::WIDTH + 2.0 * measure::MARGIN <= width, "{width}");
        for situation in [CAMPAIGN, HEADSET] {
            for screen in [height, points((1280, 720)).1, points((3840, 2160)).1] {
                let (panel, rows) = options_height(screen, situation);
                assert!(
                    panel + 2.0 * measure::MARGIN <= screen,
                    "{panel} in {screen}"
                );
                for tab in tabs(situation) {
                    // The desktop's Graphics tab scrolls on a 720-line
                    // window since the frame rate cap joined it (the
                    // owner, 2026-11-28: "Graphics tab, allow scroll");
                    // a headset's canvas still holds every tab whole.
                    let desktop_720 = !situation.vr && screen == points((1280, 720)).1;
                    if desktop_720 && tab == Tab::Graphics {
                        continue;
                    }
                    assert!(
                        entries_height(tab, situation) <= rows,
                        "{tab:?} scrolls on a screen {screen} points high"
                    );
                }
            }
        }
        // Twelve rows and a heading are the tallest tab, on the desktop
        // (the renderer's row left on 2026-11-12, the foliage's distance
        // came on 2026-11-23, the frame rate cap on 2026-11-28).
        assert_eq!(settings(Tab::Graphics, CAMPAIGN).len(), 12);
        let (panel, rows) = options_height(600.0, CAMPAIGN);
        assert!(panel + 2.0 * measure::MARGIN <= 600.0);
        assert!(
            rows < entries_height(Tab::Graphics, CAMPAIGN),
            "it scrolls there"
        );
        assert!(rows >= 4.0 * (measure::LINE + measure::LINE_GAP));
    }

    /// **The page draws at a headset's canvas and at a small window**
    /// without a row's choices reaching its label: the chosen row's
    /// choices, or the arrows a long row falls back to, start right of it.
    #[test]
    fn the_page_paints_every_tab() {
        for (size, situation) in [
            (crate::vr_hud::CANVAS, HEADSET),
            ((1920, 1080), CAMPAIGN),
            ((960, 600), CAMPAIGN),
        ] {
            for tab in tabs(situation) {
                let mut menu = options(tab, situation);
                for _ in 0..=settings(tab, situation).len() {
                    let mut host = crate::ui::UiHost::new();
                    let (paint, _) = host.run(size, |context| {
                        draw(context, menu, situation, "");
                    });
                    let mut layer = crate::Framebuffer::new(size.0, size.1);
                    layer.clear_transparent();
                    assert!(paint.paint(&mut layer).written > 0, "{tab:?} at {size:?}");
                    menu.key(MenuKey::Down, situation);
                }
            }
        }
    }

    #[test]
    fn a_campaign_abort_says_it_is_a_failure() {
        let (_, body, _) = question(Row::Abort, CAMPAIGN);
        assert!(body.contains("failure"));
        let (_, body, _) = question(Row::Quit, CAMPAIGN);
        assert!(body.contains("failure") && body.contains("saved"));
    }

    /// **The music's level has a tab always**, the original's in-mission
    /// *Audio Ctrl* carried over: a track over its eight levels, its words
    /// the level's.
    #[test]
    fn the_music_row_is_a_track_over_its_levels() {
        let Control::Track {
            low,
            high,
            mark,
            value,
            words,
        } = control(Setting::Volume(Level::Music), CAMPAIGN)
        else {
            panic!("the music is a track");
        };
        assert_eq!((low, high), (0, 7));
        assert_eq!(
            crate::sound_settings::LEVELS[usize::from(mark)],
            crate::sound_settings::DEFAULT_MUSIC_LEVEL
        );
        assert!(value <= high);
        assert!(words == "Off" || words.ends_with('%'), "{words}");
        assert_eq!(setting_label(Setting::Volume(Level::Music)), "Music");
        assert_eq!(volume_stop(0.0), 0);
        assert_eq!(volume_stop(0.56), 4);
        assert_eq!(volume_stop(1.0), 7);
        assert_eq!(volume_after(Level::Music, Change::Choose(2)), None);
    }

    /// **The field of view's row** (ADR 0153), on the desktop and not in a
    /// headset: a track with the default's mark, left and right a degree,
    /// Enter to the next multiple of five (`settings_rows`); its words the
    /// angle and the angle across.
    #[test]
    fn the_field_of_view_row_is_a_track_with_the_defaults_mark() {
        let Control::Track {
            low,
            high,
            mark,
            words,
            ..
        } = control(Setting::Row(Id::FieldOfView), CAMPAIGN)
        else {
            panic!("the field of view is a track");
        };
        assert_eq!(
            (low, high, mark),
            (
                crate::graphics_settings::FIELD_OF_VIEW_RANGE.0,
                crate::graphics_settings::FIELD_OF_VIEW_RANGE.1,
                crate::graphics_settings::FIELD_OF_VIEW_DEFAULT
            )
        );
        assert!(words.contains("across"), "{words}");
        assert_eq!(
            setting_label(Setting::Row(Id::FieldOfView)),
            "Field of view"
        );
        assert!(DASH_HINT.contains("Quiet (End)"));
    }
}
