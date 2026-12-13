//! **The cockpit's modes, Active and Quiet** (`docs/PLAN_ENHANCED_HUD.md`,
//! the owner's cockpit modes and E6), under the Enhanced HUD. Presentation
//! only: it decides where each instrument is drawn, and nothing reads it
//! back.
//!
//! - **Active**, the default: the cockpit's displays carry the instruments
//!   they have: the target on the dash's left display, the pilot's own Mech
//!   on its right, the speed bar, radar and heat bar drawn flat on its
//!   centre. The HUD keeps the compass, the lance and objectives, the centre
//!   and the weapons table, which moves to the top right, where the target
//!   panel stood.
//! - **Quiet**: every instrument on the HUD, as E4 built it, and the
//!   displays dim with secondary pages.
//!
//! **A placement table, not two layouts**: each element has one place (the
//! HUD or a named display; off comes with E8's per-element switches), and
//! the two modes are presets of it, so a later per-element switch or another
//! preset (minimal, VR) is more rows of the same table (E8).
//!
//! **Where the displays are not in view** (the chase camera, a chassis
//! with no interior, the interior off) the HUD is Quiet's whatever the mode,
//! so nothing the pilot needs is on a display nobody sees.
//!
//! The pilot switches mid-mission: `End` (the owner's pick, 2026-09-30; a
//! key the original binds nothing to), or the mission menu's options. The
//! mode is the flight's; `MERCS_COCKPIT_MODE=active|quiet` starts it in
//! one, for a self-test. Keeping it between flights is E8's (the
//! presentation setting).

/// The two presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Active,
    Quiet,
}

impl Mode {
    /// The other one.
    #[must_use]
    pub fn toggled(self) -> Mode {
        match self {
            Mode::Active => Mode::Quiet,
            Mode::Quiet => Mode::Active,
        }
    }

    /// Its name as the HUD's indicator and the menu write it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Mode::Active => "ACTIVE",
            Mode::Quiet => "QUIET",
        }
    }

    /// **The mode a flight starts in**: the last one flown, kept on the
    /// Graphics tab (E8); `MERCS_COCKPIT_MODE` overrides it.
    #[must_use]
    pub fn at_start() -> Mode {
        crate::graphics_settings::cockpit_mode_at_start()
    }
}

/// An element the table places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Compass,
    /// The lance list with the objectives under it.
    Lance,
    /// The crosshair, the brackets and their boxes, the fire groups, the
    /// target's box and the lock.
    Centre,
    Weapons,
    /// The target panel: its silhouettes, weapons and name.
    Target,
    /// The own Mech panel.
    Own,
    /// The speed bar, the radar and the heat bar.
    Console,
}

/// A display of the cockpit's dash, by the layout's names (`dash_left`,
/// `dash_centre`, `dash_right`). The wall's (the centre stack, the keypad)
/// join them with the quiet pages, so the prefix names where each stands.
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    DashLeft,
    DashCentre,
    DashRight,
}

/// Where an element is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// On the HUD, where E4 built it.
    Hud,
    /// On the HUD at its top right: the weapons table in Active, where the
    /// target panel stood.
    HudTopRight,
    /// On the HUD at its bottom left: the weapons table in Active in a
    /// cockpit whose displays stand in the view's top right (the Atlas's),
    /// where the own Mech's panel stands in Quiet.
    HudBottomLeft,
    Display(Display),
    /// Nowhere: an element the player has switched off the HUD (E8).
    Off,
}

/// **The placement table**: a place for each element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub compass: Place,
    pub lance: Place,
    pub centre: Place,
    pub weapons: Place,
    pub target: Place,
    pub own: Place,
    pub console: Place,
}

impl Placement {
    /// **Quiet**: everything on the HUD, as E4 built it.
    pub const QUIET: Placement = Placement {
        compass: Place::Hud,
        lance: Place::Hud,
        centre: Place::Hud,
        weapons: Place::Hud,
        target: Place::Hud,
        own: Place::Hud,
        console: Place::Hud,
    };

    /// **Active**: the target, the own Mech and the console on the dash,
    /// the weapons table at the HUD's top right.
    pub const ACTIVE: Placement = Placement {
        compass: Place::Hud,
        lance: Place::Hud,
        centre: Place::Hud,
        weapons: Place::HudTopRight,
        target: Place::Display(Display::DashLeft),
        own: Place::Display(Display::DashRight),
        console: Place::Display(Display::DashCentre),
    };

    /// The mode's preset, with the displays in view or not.
    #[must_use]
    pub fn of(mode: Mode, displays_in_view: bool) -> Placement {
        match mode {
            Mode::Active if displays_in_view => Placement::ACTIVE,
            _ => Placement::QUIET,
        }
    }

    /// **The mode's preset in a cockpit whose target display stands aside**
    /// (`remake_cockpit::Interior::target_on_hud`; the Jenner's, the owner,
    /// 2026-11-23: "we might also need to keep the target information on
    /// the HUD too, simply because the target display module is off to the
    /// side and out of the way a bit"): as [`Placement::of`], the target on
    /// the HUD whatever the mode, and the weapons table with it at its own
    /// HUD place: Active moves the table to the top right only because the
    /// target has left that corner (the first still drew one over the
    /// other).
    #[must_use]
    pub fn of_cockpit(mode: Mode, displays_in_view: bool, target_on_hud: bool) -> Placement {
        let mut placement = Placement::of(mode, displays_in_view);
        if target_on_hud && matches!(placement.target, Place::Display(_)) {
            placement.target = Place::Hud;
            placement.weapons = Place::Hud;
        }
        placement
    }

    /// **The placement in a cockpit whose displays stand in the view's top
    /// right** (`remake_cockpit::Interior::weapons_low_left`; the Atlas's
    /// column of three, the owner, 2026-11-24: "We may need to move the
    /// weapons list for the Atlas", then "Bottom Left. However if the
    /// cockpit is switched to 'quiet' mode it will need to occupy it's
    /// standard quiet mode position"): Active's weapons table, which stands
    /// at the HUD's top right, at its bottom left, the corner the own Mech's
    /// panel has left for its display. Quiet's stays at its own place, and
    /// so does a table already there (a target kept on the HUD).
    #[must_use]
    pub fn weapons_low_left(mut self, low_left: bool) -> Placement {
        if low_left && self.weapons == Place::HudTopRight {
            self.weapons = Place::HudBottomLeft;
        }
        self
    }

    /// Where `element` is drawn.
    #[must_use]
    pub fn place(&self, element: Element) -> Place {
        match element {
            Element::Compass => self.compass,
            Element::Lance => self.lance,
            Element::Centre => self.centre,
            Element::Weapons => self.weapons,
            Element::Target => self.target,
            Element::Own => self.own,
            Element::Console => self.console,
        }
    }

    /// Whether `element` is drawn on the HUD, at either of its places.
    #[must_use]
    pub fn on_hud(&self, element: Element) -> bool {
        matches!(
            self.place(element),
            Place::Hud | Place::HudTopRight | Place::HudBottomLeft
        )
    }

    /// **The placement with the elements the player has switched off**
    /// taken off the HUD (E8, `graphics_settings::HudElements`): an element
    /// placed on a dash display stays there.
    #[must_use]
    pub fn without_hidden(mut self, on: impl Fn(Element) -> bool) -> Self {
        for element in [
            Element::Compass,
            Element::Lance,
            Element::Centre,
            Element::Weapons,
            Element::Target,
            Element::Own,
            Element::Console,
        ] {
            if self.on_hud(element) && !on(element) {
                *self.place_mut(element) = Place::Off;
            }
        }
        self
    }

    fn place_mut(&mut self, element: Element) -> &mut Place {
        match element {
            Element::Compass => &mut self.compass,
            Element::Lance => &mut self.lance,
            Element::Centre => &mut self.centre,
            Element::Weapons => &mut self.weapons,
            Element::Target => &mut self.target,
            Element::Own => &mut self.own,
            Element::Console => &mut self.console,
        }
    }

    /// Whether `element` is drawn on `display`.
    #[cfg(test)]
    #[must_use]
    pub fn on(&self, element: Element, display: Display) -> bool {
        self.place(element) == Place::Display(display)
    }
}

/// How long the HUD says which mode it switched to, in seconds (the
/// board's: steady, then gone in one frame).
pub const INDICATOR_SECONDS: f32 = 1.5;

/// **A page a dash display shows** (E6): the Active cockpit's three (the
/// target, the flat console, the own Mech's damage), the quiet pages (the
/// board's LOG, MISSION, and HEAT AND WEAPONS), and the centre display's
/// ORDNANCE, the original's weapon view live (the owner, 2026-10-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Target,
    Console,
    Damage,
    Log,
    Mission,
    HeatWeapons,
    Ordnance,
}

/// The dash's three displays, left to right, which `F9`, `F10` and `F11`
/// step (the owner, 2026-09-29).
pub const DASH: [Display; 3] = [Display::DashLeft, Display::DashCentre, Display::DashRight];

/// **The pages a display steps through**, its mode's own first: in Active
/// its instrument, then the quiet pages; in Quiet the quiet pages, each
/// display starting on its own (the board's assignment: the log on the
/// left, the mission in the middle, heat and weapons on the right).
#[must_use]
pub fn pages(mode: Mode, display: Display) -> &'static [Page] {
    use Page::{Console, Damage, HeatWeapons, Log, Mission, Ordnance, Target};
    match (mode, display) {
        (Mode::Active, Display::DashLeft) => &[Target, Log, Mission, HeatWeapons],
        (Mode::Active, Display::DashCentre) => &[Console, Ordnance, Mission, Log, HeatWeapons],
        (Mode::Active, Display::DashRight) => &[Damage, HeatWeapons, Log, Mission],
        (Mode::Quiet, Display::DashLeft) => &[Log, Mission, HeatWeapons],
        (Mode::Quiet, Display::DashCentre) => &[Mission, Ordnance, HeatWeapons, Log],
        (Mode::Quiet, Display::DashRight) => &[HeatWeapons, Log, Mission],
    }
}

/// **What a display shows after `step` presses of its key**: round its
/// pages, and where it stands among them (for the page's marks). The
/// tests' form: the client asks [`page_for`] with its cockpit's setting.
#[cfg(test)]
#[must_use]
pub fn page(mode: Mode, display: Display, step: u8) -> (Page, usize, usize) {
    page_for(mode, display, step, false)
}

/// **The pages a display steps through in a cockpit whose target stays on
/// the HUD** (`Placement::of_cockpit`): the left display, freed of the
/// target, starts on the mission's objectives, then heat and weapons, then
/// the log (the owner, 2026-11-23: "Lets repurpose that display for either
/// mission objectives or weapons system details"); every other display,
/// and every cockpit that keeps its target display, as [`pages`].
#[must_use]
pub fn pages_for(mode: Mode, display: Display, target_on_hud: bool) -> &'static [Page] {
    use Page::{HeatWeapons, Log, Mission};
    match (mode, display, target_on_hud) {
        (Mode::Active, Display::DashLeft, true) => &[Mission, HeatWeapons, Log],
        _ => pages(mode, display),
    }
}

/// [`page`] in such a cockpit.
#[must_use]
pub fn page_for(
    mode: Mode,
    display: Display,
    step: u8,
    target_on_hud: bool,
) -> (Page, usize, usize) {
    let ring = pages_for(mode, display, target_on_hud);
    let at = usize::from(step) % ring.len();
    (ring[at], at, ring.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **An element switched off leaves the HUD and nothing else** (E8):
    /// off in Active, the compass and the weapons table go; the target
    /// panel, which Active puts on the dash's left, stays there.
    #[test]
    fn a_switched_off_element_leaves_the_hud_only() {
        let off = |e: Element| !matches!(e, Element::Compass | Element::Weapons | Element::Target);
        let placed = Placement::ACTIVE.without_hidden(off);
        assert_eq!(placed.place(Element::Compass), Place::Off);
        assert_eq!(placed.place(Element::Weapons), Place::Off);
        assert!(!placed.on_hud(Element::Weapons));
        assert!(placed.on(Element::Target, Display::DashLeft));
        assert_eq!(placed.place(Element::Centre), Place::Hud);
        let quiet = Placement::QUIET.without_hidden(off);
        assert_eq!(quiet.place(Element::Target), Place::Off);
        assert_eq!(Placement::QUIET.without_hidden(|_| true), Placement::QUIET);
    }

    #[test]
    fn active_moves_the_panels_and_the_console_to_the_dash() {
        let p = Placement::of(Mode::Active, true);
        assert!(p.on(Element::Target, Display::DashLeft));
        assert!(p.on(Element::Own, Display::DashRight));
        assert!(p.on(Element::Console, Display::DashCentre));
        assert_eq!(p.place(Element::Weapons), Place::HudTopRight);
        for e in [Element::Compass, Element::Lance, Element::Centre] {
            assert_eq!(p.place(e), Place::Hud);
        }
        assert!(!p.on_hud(Element::Target) && p.on_hud(Element::Weapons));
    }

    #[test]
    fn quiet_is_everything_on_the_hud() {
        let p = Placement::of(Mode::Quiet, true);
        for e in [
            Element::Compass,
            Element::Lance,
            Element::Centre,
            Element::Weapons,
            Element::Target,
            Element::Own,
            Element::Console,
        ] {
            assert_eq!(p.place(e), Place::Hud, "{e:?}");
        }
    }

    /// **A cockpit whose displays stand in its top right takes Active's
    /// table at the bottom left** (the Atlas's), on the HUD still; Quiet
    /// keeps its own place, Active out of the cockpit is Quiet's, a table
    /// the target sent to its own place stays there, and without the
    /// setting nothing differs.
    #[test]
    fn a_cockpit_with_displays_top_right_takes_the_table_low_left() {
        let active = Placement::of_cockpit(Mode::Active, true, false).weapons_low_left(true);
        assert_eq!(active.weapons, Place::HudBottomLeft);
        assert!(active.on_hud(Element::Weapons));
        assert_eq!(
            Placement {
                weapons: Placement::ACTIVE.weapons,
                ..active
            },
            Placement::ACTIVE
        );
        assert_eq!(
            Placement::of_cockpit(Mode::Quiet, true, false).weapons_low_left(true),
            Placement::QUIET
        );
        assert_eq!(
            Placement::of_cockpit(Mode::Active, false, false).weapons_low_left(true),
            Placement::QUIET
        );
        assert_eq!(
            Placement::of_cockpit(Mode::Active, true, false).weapons_low_left(false),
            Placement::ACTIVE
        );
        assert_eq!(
            Placement::of_cockpit(Mode::Active, true, true)
                .weapons_low_left(true)
                .weapons,
            Place::Hud
        );
    }

    /// **Nothing on a display nobody sees**: out of the cockpit, Active is
    /// Quiet's HUD.
    #[test]
    fn without_the_displays_active_falls_back_to_the_hud() {
        assert_eq!(Placement::of(Mode::Active, false), Placement::QUIET);
        // **A cockpit whose target display stands aside** keeps the target
        // on the HUD in Active, the rest as Active's; its left display then
        // starts on the mission; and without the setting nothing differs.
        let aside = Placement::of_cockpit(Mode::Active, true, true);
        assert_eq!(aside.target, Place::Hud);
        assert_eq!(
            aside.weapons,
            Place::Hud,
            "the corner is the target's again"
        );
        assert_eq!(
            Placement {
                target: Placement::ACTIVE.target,
                weapons: Placement::ACTIVE.weapons,
                ..aside
            },
            Placement::ACTIVE
        );
        assert_eq!(
            Placement::of_cockpit(Mode::Active, true, false),
            Placement::ACTIVE
        );
        assert_eq!(
            Placement::of_cockpit(Mode::Quiet, true, true),
            Placement::QUIET
        );
        assert_eq!(
            pages_for(Mode::Active, Display::DashLeft, true),
            &[Page::Mission, Page::HeatWeapons, Page::Log]
        );
        assert_eq!(
            page_for(Mode::Active, Display::DashLeft, 4, true),
            (Page::HeatWeapons, 1, 3)
        );
        for mode in [Mode::Active, Mode::Quiet] {
            for display in DASH {
                assert_eq!(pages_for(mode, display, false), pages(mode, display));
                if (mode, display) != (Mode::Active, Display::DashLeft) {
                    assert_eq!(pages_for(mode, display, true), pages(mode, display));
                }
            }
        }
    }

    /// **Each display starts on its mode's own page and steps round.**
    #[test]
    fn the_keys_step_each_display_round_its_pages() {
        assert_eq!(page(Mode::Active, Display::DashLeft, 0).0, Page::Target);
        assert_eq!(page(Mode::Active, Display::DashCentre, 0).0, Page::Console);
        assert_eq!(page(Mode::Active, Display::DashRight, 0).0, Page::Damage);
        assert_eq!(page(Mode::Quiet, Display::DashLeft, 0).0, Page::Log);
        assert_eq!(page(Mode::Quiet, Display::DashCentre, 0).0, Page::Mission);
        assert_eq!(
            page(Mode::Quiet, Display::DashRight, 0).0,
            Page::HeatWeapons
        );
        assert_eq!(page(Mode::Active, Display::DashLeft, 1).0, Page::Log);
        assert_eq!(page(Mode::Quiet, Display::DashLeft, 3), (Page::Log, 0, 3));
    }

    #[test]
    fn the_modes_toggle_and_name_themselves() {
        assert_eq!(Mode::default(), Mode::Active);
        assert_eq!(Mode::Active.toggled(), Mode::Quiet);
        assert_eq!(Mode::Quiet.toggled().word(), "ACTIVE");
    }
}
