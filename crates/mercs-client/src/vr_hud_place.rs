//! **Where the floating status HUD sits in a headset** (N06 of
//! [the next-phase plan](../../../docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md);
//! ADR 0046, section 15).
//!
//! V5 floated the Enhanced HUD's instruments on a plane anchored to the
//! cockpit, 2 m ahead of the untracked cockpit eye and 80 degrees wide
//! (`vr_hud::Plane::canopy`): looking about, the head left it behind. The
//! owner, after flying it (2026-10-05): "The HUD should be attached to the
//! player's head as they look around, and positioned a sensible distance
//! from their view, but overlayed on top of everything else (like a real
//! fighter pilot HUD system works)."
//!
//! So **the plane is placed in the head's own axes** ([`Anchor::Head`], the
//! default): its middle [`Placement::distance_cm`] straight ahead of the
//! head's middle (between the two eyes as they are drawn), its width
//! [`Placement::size_degrees`] across, rolled with the head. Each eye
//! projects that one plane through its own lens, so both eyes see it at the
//! same depth, and it holds its place in each eye whatever the head does:
//! turning, leaning, leaning past the cockpit's clamp (the eyes are drawn
//! where the clamp holds them, and the plane is placed about those eyes),
//! and a recentre. It is drawn after the world and the cockpit, with no
//! depth test (`Hardware::record_instruments`), so nothing in the scene
//! covers it.
//!
//! **What does not follow the head**: the reticle, the target box and the
//! lead marker stay projected per eye from the simulation's own aim and the
//! actors' places (`vr_hud::draw`), so they keep showing where the weapons
//! point and where the target is; the head never aims. The dash's
//! instruments stay on the dash, and the mission menu, the satellite map and
//! V7's camera panel stay on the cockpit, where the mouse's pointer is
//! inverted through them.
//!
//! **The setting**: the distance and the width are this machine's, kept in
//! `graphics.json` (`graphics_settings::Graphics::vr_hud`), stepped on the
//! mission menu's Options page in a headset and on the Graphics tab, and
//! bounded ([`DISTANCE_BOUNDS_CM`], [`SIZE_BOUNDS_DEGREES`]). The levers win
//! while they are set: [`DISTANCE_ENV`] (metres), [`SIZE_ENV`] (degrees) and
//! [`ANCHOR_ENV`] (`head`, or `cockpit` for V5's placement, the control).
//! The default is 2 m and 55 degrees (N15: the owner took N06's suggestion
//! of 50 to 60, to adjust to taste); the cockpit anchor keeps V5's own 2 m
//! and 80 degrees, so the control still draws what V5 drew.
//!
//! **Hidden on a glance at the dash** (N15, [`Placement::dash_hide`], on
//! by default since B5, the owner's Q15): the status HUD fades out as the
//! head looks down into the dash and back in as it comes up, over
//! [`GLANCE_FADE_SECONDS`] with hysteresis, the gaze measured against the
//! dash's top edge where it looks, per cockpit package ([`glance`], Q50);
//! N15's [`GLANCE_HIDE_BELOW_DEGREES`] and [`GLANCE_SHOW_ABOVE_DEGREES`]
//! where the cockpit has no package. In a layout only the centre fades
//! (Q82); the single plane fades whole, as N15's did. The reticle, the
//! target box and the lead marker never hide. [`DASH_ENV`] (`hide` or
//! `keep`, `on` or `off`) wins over the setting.
//!
//! **Laid out for a headset** (N20, [`layout`], [`Placement::layout`]):
//! the compass, the weapons table and the lance list each on a plane of
//! their own; the pilot's layout by default (B5), its compass fixed in the
//! cockpit over the reticle and its side panels leaned ([`lean`]); the
//! single plane above stays as the control. [`layout::LAYOUT_ENV`] wins
//! over the setting.
//!
//! **Moved once** (B5, the coordinator's call on Q51): a `graphics.json`
//! written before [`Placement::stamp`] that names exactly V5's untouched
//! 2 m and 80 degrees is moved to the current defaults, and stamped so it
//! never moves again ([`Placement::settled`]); any other distance and width
//! is the owner's choice and stays. B7 moved B6's untouched compass height
//! of 18 the same way, and B8 a saved single plane to the pilot's layout
//! ([`LAYOUT_STAMP`]). B9 moves every layout saved before it to the one
//! fixed in the cockpit, the new default ([`CHOICE_STAMP`]).
//!
//! **Classic's HUD in a headset** (B9, [`classic`]): under the original's
//! HUD, its canvas on one plane ahead, fixed in the cockpit or held to the
//! horizon ([`Placement::classic`]), and its marks on the world per eye.
//!
//! **Presentation only**: nothing here reaches the simulation, a replay or
//! the desktop's frame; with VR off nothing here runs.

use std::cell::Cell;
use std::sync::Mutex;

use mercs_render::math::Vec3;

use crate::views::{self, View};
use crate::vr_head::Frame;
use crate::vr_hud::{CANVAS, Plane};

/// **The status HUD's elements laid out on planes of their own** (N20).
#[path = "vr_hud_layout.rs"]
pub mod layout;

/// **The dash glance measured per cockpit package** (B5).
#[path = "vr_hud_glance.rs"]
pub mod glance;

/// **The side panels leaned in a layout** (B5).
#[path = "vr_hud_lean.rs"]
pub mod lean;

/// **The headset HUD as the owner placed it** (B7).
#[path = "vr_hud_placement.rs"]
pub mod placement;

/// **Classic's HUD in a headset** (B9): the original's on a plane ahead.
#[path = "vr_hud_classic.rs"]
pub mod classic;

/// **The target's box, its lock and the lead marker sized by angle in a
/// headset** (B8).
#[path = "vr_hud_box.rs"]
pub mod target_marks;

/// `head` (the default) or `cockpit`: the status HUD placed in the head's
/// axes, or on the cockpit as V5 placed it.
pub const ANCHOR_ENV: &str = "MERCS_VR_HUD_ANCHOR";
/// The status HUD's distance ahead, metres, over the saved setting.
pub const DISTANCE_ENV: &str = "MERCS_VR_HUD_DISTANCE";
/// The status HUD's width, degrees across, over the saved setting.
pub const SIZE_ENV: &str = "MERCS_VR_HUD_SIZE";
/// `hide` or `keep` (`on` or `off`): the status HUD hidden on a glance at
/// the dash, or kept, over the saved setting.
pub const DASH_ENV: &str = "MERCS_VR_HUD_DASH";
/// **The compass's height**, degrees over the reticle's rest (the pilot's
/// layout) or the horizon (the horizon and cockpit layouts), over the saved
/// setting (B6).
pub const COMPASS_PITCH_ENV: &str = "MERCS_VR_COMPASS_PITCH";
/// **The centre's height** (round nine, ADR 0046 section 28): `lens` (the
/// eyes' own middle, the default), `axis` (the head's axis, as before) or
/// whole degrees under the head's axis, over the saved setting.
pub const CENTRE_DROP_ENV: &str = "MERCS_VR_HUD_CENTRE_DROP";
/// **The centre's drops the setting is held within**, degrees under the
/// head's axis: the axis itself to 20 (past the brackets' whole height at
/// the default width).
pub const CENTRE_DROP_BOUNDS: (u8, u8) = (0, 20);
/// **The centre's heights the menus step through**: the eyes' middle (the
/// default), then degrees under the head's axis, 0 the axis it stood on
/// before round nine. The brackets stand about 7 degrees either side of
/// the centre at the default width, where the owner's report puts the
/// answer, so the steps are closest there; seven, as the compass's, so the
/// Graphics tab's row fits. The lever takes any whole degree.
pub const CENTRE_DROPS: [Option<u8>; 7] =
    [None, Some(0), Some(3), Some(5), Some(7), Some(9), Some(12)];

/// **The distances the setting is held within**, centimetres: half a metre
/// (nearer, the eyes converge much harder than a headset's fixed focus
/// asks) to 10 m (at a 2364-pixel, 100-degree eye the HUD's disparity is
/// about 6 pixels there against 32 at 2 m, so farther changes little).
/// This project's comfort bounds, not measured on the owner's headset.
pub const DISTANCE_BOUNDS_CM: (u16, u16) = (50, 1000);
/// **The widths the setting is held within**, degrees: 20 (the HUD's
/// smallest text is still a few pixels) to 100 (the stand-in's whole
/// field; wider and the corners leave a headset's view).
pub const SIZE_BOUNDS_DEGREES: (u8, u8) = (20, 100);
/// The distances the menus step through, centimetres.
pub const DISTANCES_CM: [u16; 7] = [75, 100, 150, 200, 300, 500, 1000];
/// The widths the menus step through, degrees: the default among them.
pub const SIZES_DEGREES: [u8; 7] = [40, 50, 55, 60, 70, 80, 90];
/// **The compass's heights the setting is held within**, degrees: B5's 12
/// at the lowest (its strip from 9 up, just over the centre's boxes) to 30.
pub const COMPASS_PITCH_BOUNDS: (u8, u8) = (12, 30);
/// The compass's heights the menus step through, degrees.
pub const COMPASS_PITCHES: [u8; 7] = [12, 14, 16, 18, 20, 22, 24];
/// **The compass's default height** (B6, the owner's flight note of
/// 2026-10-14: "Compass needs to be pushed further up in VR"), degrees over
/// the reticle's rest in the pilot's layout and over the horizon in the
/// horizon and cockpit layouts. B5's was 12, B6 proposed 18; **20 since B7**,
/// the owner's Q6 of 2026-10-14 evening: "20 is good. Lets lock that in as
/// default." The approved placement's compass stands there too.
pub const DEFAULT_COMPASS_PITCH: u8 = 20;
/// **B6's default height**, degrees: a file stamped before
/// [`COMPASS_STAMP`] that names it moves once to [`DEFAULT_COMPASS_PITCH`]
/// ([`Placement::settled`]).
pub const B6_COMPASS_PITCH: u8 = 18;

/// **The default distance**: 10 m, the farthest the bounds allow, the
/// owner's pick after trying 0.75 to 10 m in the headset (2026-10-12, the
/// wave 4 review's Q14). It was V5's 2 m, which the cockpit anchor keeps
/// ([`V5_DISTANCE_CM`]).
pub const DEFAULT_DISTANCE_CM: u16 = 1000;
/// **The default width** (N15): 55 degrees, the middle of the 50 to 60 N06
/// suggested and the owner took (2026-10-05), to adjust to taste. Head-
/// locked, V5's 80 put the side panels about 35 degrees off the axis; at 55
/// they sit within about 24, where the eyes reach them without the head.
pub const DEFAULT_SIZE_DEGREES: u8 = 55;
/// V5's distance, centimetres: the cockpit anchor's own.
pub const V5_DISTANCE_CM: u16 = 200;
/// V5's width (`vr_hud::Plane::canopy`), degrees: the cockpit anchor's
/// own, so the control draws V5's plane whatever the default is.
pub const V5_SIZE_DEGREES: u8 = 80;

/// **Hide on a glance once the head is pitched this far below the
/// cockpit's level**, degrees (N15): since B5 the pair for a cockpit with no
/// package ([`glance::FALLBACK_HIDE_BELOW`]); a package's are measured from
/// its dash where the head looks ([`glance::DashEdge`]). From the
/// Catapult's dash, measured
/// from its package about the eye (`cockpit.glb`, `cockpit.json`): the
/// coaming straight ahead is 15.0 degrees down, the large centre display
/// runs from 15.6 to 36.4 degrees down (its middle 26.0), the two side
/// displays from 14.8 to 31.1, and the speed and heat gauges from 28.4 to
/// 32.7. At 20 the head's forward is past the coaming and a quarter of the
/// way into the centre display, so the player is looking at the dash and
/// not over it; the 55-degree HUD, about 24 degrees above and below the
/// gaze and 27.5 either side, then lies over all three dash displays.
pub const GLANCE_HIDE_BELOW_DEGREES: f32 = 20.0;
/// **Show again once the head is back above this**, degrees below the
/// cockpit's level: just over the coaming (15.0), so the HUD is back by
/// the time the gaze clears the dash. The 6 degrees between the two keep
/// a head resting near the threshold from flickering the HUD.
pub const GLANCE_SHOW_ABOVE_DEGREES: f32 = 14.0;
/// **The fade's length each way**, seconds: short enough to read as a
/// response to the glance, long enough never to pop.
pub const GLANCE_FADE_SECONDS: f32 = 0.25;
/// The longest frame the fade takes as one step, seconds, so a stall
/// cannot pop the HUD in or out.
const GLANCE_LONGEST_STEP: f32 = 0.05;

/// What the status HUD is placed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// **The head's axes** (N06, the default): it follows the head.
    #[default]
    Head,
    /// **The cockpit's**, as V5 placed it: the control.
    Cockpit,
}

impl Anchor {
    /// The lever's word for it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Cockpit => "cockpit",
        }
    }
}

/// **The settings file's stamp for this setting** (B5): a file written
/// from here on names it; one from before names none and reads 0, and is
/// moved once where it names V5's untouched pair ([`Placement::settled`]).
/// Since B7 it is [`COMPASS_STAMP`], since B8 [`LAYOUT_STAMP`], since B9
/// [`CHOICE_STAMP`].
pub const STAMP: u8 = CHOICE_STAMP;
/// **B5's stamp**: a file stamped below it is moved once where it names
/// V5's untouched 2 m and 80 degrees.
pub const V5_STAMP: u8 = 1;
/// **B7's stamp**: a file stamped below it is moved once where it names B6's
/// untouched compass height, 18, to the owner's 20.
pub const COMPASS_STAMP: u8 = 2;
/// **B8's stamp**: a file stamped below it that names N06's single plane is
/// moved once to the pilot's layout (the coordinator's call on the owner's
/// Q20 of stage 3, 2026-10-16: "I would suggest that Pilot HUD mode should
/// be the default"; his own file had named `single`, the control, since
/// that afternoon, and the launcher's lever had overridden it in his
/// flight). Every other saved layout is kept.
/// Since B9 [`CHOICE_STAMP`]'s move covers it; kept for the record and
/// the tests.
#[allow(dead_code)]
pub const LAYOUT_STAMP: u8 = 3;
/// **B9's stamp**: a file stamped below it is moved once to the layout fixed
/// in the cockpit, the new default, whatever layout it names (the owner's
/// Q5 of stage 4, 2026-10-18: "Pilot (fixed in the cockpit) can be the
/// default option", and of his own file, which names `horizon` since
/// 2026-10-17 23:45: "yes, the saved layout can be fixed up to correctly
/// set the cockpit default"). Every layout chosen after it is kept.
pub const CHOICE_STAMP: u8 = 4;

/// A file's stamp where it names none.
const fn unstamped() -> u8 {
    0
}

/// **The saved setting**: how far ahead and how wide, as whole centimetres
/// and degrees so the settings file stays comparable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Placement {
    pub distance_cm: u16,
    pub size_degrees: u8,
    /// **Hidden on a glance at the dash** (N15): on by default since B5
    /// (the owner's Q15); a file naming `false` keeps it.
    pub dash_hide: bool,
    /// **The elements' layout** (N20): the pilot's by default since B5; a
    /// file from before it takes the default, one naming a layout keeps it.
    pub layout: layout::Layout,
    /// **The file's stamp** ([`STAMP`]); 0 in a file from before it.
    #[serde(default = "unstamped")]
    pub stamp: u8,
    /// **The compass's height** (B6), degrees: over the reticle's rest in
    /// the pilot's layout, over the horizon in the horizon and cockpit
    /// layouts. A file from before it takes the default.
    pub compass_pitch: u8,
    /// **Classic's HUD in a headset** (B9): its plane fixed in the cockpit
    /// (the default) or held to the horizon. A file from before it takes
    /// the default. [`classic::LOCK_ENV`] over it.
    pub classic: classic::Lock,
    /// **The centre's height** (round nine): `None`, the eyes' own middle
    /// ([`lens_middle_degrees`], the default), or whole degrees under the
    /// head's axis (0 the axis, as before). A file from before it takes the
    /// default. [`CENTRE_DROP_ENV`] over it.
    pub centre_drop: Option<u8>,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            distance_cm: DEFAULT_DISTANCE_CM,
            size_degrees: DEFAULT_SIZE_DEGREES,
            dash_hide: true,
            layout: layout::Layout::default(),
            stamp: STAMP,
            compass_pitch: DEFAULT_COMPASS_PITCH,
            classic: classic::Lock::default(),
            centre_drop: None,
        }
    }
}

impl Placement {
    /// Held inside the bounds.
    #[must_use]
    pub fn bounded(self) -> Self {
        Self {
            distance_cm: self
                .distance_cm
                .clamp(DISTANCE_BOUNDS_CM.0, DISTANCE_BOUNDS_CM.1),
            size_degrees: self
                .size_degrees
                .clamp(SIZE_BOUNDS_DEGREES.0, SIZE_BOUNDS_DEGREES.1),
            compass_pitch: self
                .compass_pitch
                .clamp(COMPASS_PITCH_BOUNDS.0, COMPASS_PITCH_BOUNDS.1),
            centre_drop: self
                .centre_drop
                .map(|d| d.clamp(CENTRE_DROP_BOUNDS.0, CENTRE_DROP_BOUNDS.1)),
            ..self
        }
    }

    /// **The setting as read, settled** (B5, the coordinator's call on the
    /// wave 4 review's Q51): a file from before [`STAMP`] that names exactly
    /// V5's untouched 2 m and 80 degrees (which N06's and N15's builds wrote
    /// whether or not anyone chose them) moves once to the current default
    /// distance and width; any other pair is the owner's choice and stays.
    /// Either way it is stamped, so a 2 m and 80 chosen from here on is
    /// kept. Whether it moved beside it, so the file can be written at once.
    ///
    /// **And B6's untouched compass height** (B7, the owner's Q6: "20 is
    /// good. Lets lock that in as default."): a file stamped before
    /// [`COMPASS_STAMP`] that names B6's default 18 (which B6's build wrote
    /// into every file it saved, chosen or not) moves once to 20; any other
    /// height stays.
    ///
    /// **And N06's single plane** (B8, [`LAYOUT_STAMP`]): a file stamped
    /// before it that names the single plane moved once to the pilot's
    /// layout, then the default. **Since B9 ([`CHOICE_STAMP`]) a file
    /// stamped before it moves to the layout fixed in the cockpit, whatever
    /// it names** (B8's single plane among them); one naming it already is
    /// stamped and not written.
    #[must_use]
    pub fn settled(self) -> (Self, bool) {
        if self.stamp >= STAMP {
            return (self, false);
        }
        let untouched = self.stamp < V5_STAMP
            && self.distance_cm == V5_DISTANCE_CM
            && self.size_degrees == V5_SIZE_DEGREES;
        let compass = self.stamp < COMPASS_STAMP && self.compass_pitch == B6_COMPASS_PITCH;
        let choice = self.stamp < CHOICE_STAMP && self.layout != layout::Layout::default();
        let moved = Self {
            layout: if choice {
                layout::Layout::default()
            } else {
                self.layout
            },
            compass_pitch: if compass {
                DEFAULT_COMPASS_PITCH
            } else {
                self.compass_pitch
            },
            distance_cm: if untouched {
                DEFAULT_DISTANCE_CM
            } else {
                self.distance_cm
            },
            size_degrees: if untouched {
                DEFAULT_SIZE_DEGREES
            } else {
                self.size_degrees
            },
            stamp: STAMP,
            ..self
        };
        (moved, untouched || compass || choice)
    }

    /// **What [`Self::settled`] moved**, for the log: `before` as the file
    /// named it, `self` as settled.
    #[must_use]
    pub fn moved_words(self, before: Self) -> String {
        let mut words = Vec::new();
        if (before.distance_cm, before.size_degrees) != (self.distance_cm, self.size_degrees) {
            words.push(format!(
                "V5's untouched head HUD, 2 m and 80 degrees, to {:.0} m and {} degrees",
                f32::from(self.distance_cm) / 100.0,
                self.size_degrees
            ));
        }
        if before.compass_pitch != self.compass_pitch {
            words.push(format!(
                "B6's untouched compass height, {} degrees, to the owner's {}",
                before.compass_pitch, self.compass_pitch
            ));
        }
        if before.layout != self.layout {
            words.push(format!(
                "the head HUD's layout, {}, to {} ({}), the default since B9",
                before.layout.word(),
                self.layout.word(),
                self.layout.title()
            ));
        }
        words.join(", and ")
    }

    /// The same, stamped.
    #[cfg(test)]
    #[must_use]
    pub fn stamped(self) -> Self {
        Self {
            stamp: STAMP,
            ..self
        }
    }

    /// V5's placement, the cockpit anchor's: 2 m and 80 degrees, and the
    /// glance setting as it is.
    #[must_use]
    pub fn v5(self) -> Self {
        Self {
            distance_cm: V5_DISTANCE_CM,
            size_degrees: V5_SIZE_DEGREES,
            ..self
        }
    }

    /// The distance in world units.
    #[must_use]
    pub fn distance(self) -> f32 {
        f32::from(self.distance_cm) * views::UNITS_PER_METRE / 100.0
    }

    /// The width, degrees.
    #[must_use]
    pub fn size(self) -> f32 {
        f32::from(self.size_degrees)
    }

    /// The compass's height, degrees (B6).
    #[must_use]
    pub fn compass_pitch(self) -> f32 {
        f32::from(self.compass_pitch)
    }
}

/// **The placement a frame draws with**: the anchor, the placement, and
/// which levers decided it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Resolved {
    pub anchor: Anchor,
    pub placement: Placement,
    /// Whether [`DISTANCE_ENV`], [`SIZE_ENV`] and [`DASH_ENV`] were set
    /// and read.
    pub distance_lever: bool,
    pub size_lever: bool,
    pub dash_lever: bool,
    /// Whether [`layout::LAYOUT_ENV`] was set and read (N20).
    pub layout_lever: bool,
    /// Whether [`COMPASS_PITCH_ENV`] was set and read (B6).
    pub compass_lever: bool,
    /// Whether [`CENTRE_DROP_ENV`] was set and read (round nine).
    pub centre_lever: bool,
}

impl Resolved {
    /// **The layout this frame draws** (N20): the placement's, or the
    /// single plane under the cockpit anchor, V5's, which places one plane.
    #[must_use]
    pub fn layout(&self) -> layout::Layout {
        match self.anchor {
            Anchor::Head => self.placement.layout,
            Anchor::Cockpit => layout::Layout::Single,
        }
    }

    /// **The control**, as [`read`] resolves `MERCS_VR_HUD_ANCHOR=cockpit`
    /// with no other lever: the cockpit anchor at V5's own placement.
    #[cfg(test)]
    #[must_use]
    pub fn control() -> Self {
        Self {
            anchor: Anchor::Cockpit,
            placement: Placement::default().v5(),
            ..Self::default()
        }
    }
}

/// The levers' words, as [`read`] takes them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Levers<'a> {
    pub anchor: Option<&'a str>,
    pub distance: Option<&'a str>,
    pub size: Option<&'a str>,
    pub dash: Option<&'a str>,
    /// [`layout::LAYOUT_ENV`]'s word (N20).
    pub layout: Option<&'a str>,
    /// [`COMPASS_PITCH_ENV`]'s (B6).
    pub compass: Option<&'a str>,
    /// [`CENTRE_DROP_ENV`]'s (round nine).
    pub centre: Option<&'a str>,
}

/// **The placement from the levers' words over `page`**, the saved setting:
/// a word that does not read is said and the setting stands; a number out
/// of bounds is held inside them and said. **The cockpit anchor takes V5's
/// own placement** ([`Placement::v5`]) under its levers, not the page's, so
/// the control draws V5's plane whatever the default or the file says.
#[must_use]
pub fn read(levers: Levers<'_>, page: Placement) -> (Resolved, Vec<String>) {
    let Levers {
        anchor,
        distance,
        size,
        dash,
        layout: layout_word,
        compass,
        centre,
    } = levers;
    let mut warnings = Vec::new();
    let mut resolved = Resolved {
        placement: page.bounded(),
        ..Resolved::default()
    };
    match anchor.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("head") => {}
        Some("cockpit") => {
            resolved.anchor = Anchor::Cockpit;
            resolved.placement = resolved.placement.v5();
        }
        Some(other) => warnings.push(format!(
            "vr: {ANCHOR_ENV}={other} is not head or cockpit; the HUD follows the head"
        )),
    }
    match dash.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") => {}
        Some("on" | "1" | "hide") => {
            resolved.placement.dash_hide = true;
            resolved.dash_lever = true;
        }
        Some("off" | "0" | "keep") => {
            resolved.placement.dash_hide = false;
            resolved.dash_lever = true;
        }
        Some(other) => warnings.push(format!(
            "vr: {DASH_ENV}={other} is not hide or keep (on or off); the setting stands"
        )),
    }
    if let Some(word) = layout_word.map(str::trim).filter(|w| !w.is_empty()) {
        match layout::Layout::parse(word) {
            Some(chosen) => {
                resolved.placement.layout = chosen;
                resolved.layout_lever = true;
            }
            None => warnings.push(format!(
                "vr: {}={word} is not pilot, helmet, horizon, cockpit or single; the setting stands",
                layout::LAYOUT_ENV
            )),
        }
    }
    let number = |lever: &str, value: Option<&str>, warnings: &mut Vec<String>| {
        let value = value?.trim();
        if value.is_empty() {
            return None;
        }
        match value.parse::<f32>() {
            Ok(v) if v.is_finite() => Some(v),
            _ => {
                warnings.push(format!(
                    "vr: {lever}={value} is not a number; the setting stands"
                ));
                None
            }
        }
    };
    if let Some(metres) = number(DISTANCE_ENV, distance, &mut warnings) {
        let (low, high) = DISTANCE_BOUNDS_CM;
        let cm = (metres * 100.0).round();
        let held = cm.clamp(f32::from(low), f32::from(high));
        if held != cm {
            warnings.push(format!(
                "vr: {DISTANCE_ENV}={metres} is held to {:.2} m ({:.2} to {:.2})",
                held / 100.0,
                f32::from(low) / 100.0,
                f32::from(high) / 100.0
            ));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            resolved.placement.distance_cm = held as u16;
        }
        resolved.distance_lever = true;
    }
    if let Some(degrees) = number(SIZE_ENV, size, &mut warnings) {
        let (low, high) = SIZE_BOUNDS_DEGREES;
        let whole = degrees.round();
        let held = whole.clamp(f32::from(low), f32::from(high));
        if held != whole {
            warnings.push(format!(
                "vr: {SIZE_ENV}={degrees} is held to {held} degrees ({low} to {high})"
            ));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            resolved.placement.size_degrees = held as u8;
        }
        resolved.size_lever = true;
    }
    if let Some(degrees) = number(COMPASS_PITCH_ENV, compass, &mut warnings) {
        let (low, high) = COMPASS_PITCH_BOUNDS;
        let whole = degrees.round();
        let held = whole.clamp(f32::from(low), f32::from(high));
        if held != whole {
            warnings.push(format!(
                "vr: {COMPASS_PITCH_ENV}={degrees} is held to {held} degrees ({low} to {high})"
            ));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            resolved.placement.compass_pitch = held as u8;
        }
        resolved.compass_lever = true;
    }
    // **The centre's height** (round nine): the eyes' middle, the head's
    // axis, or degrees under it.
    match centre.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") => {}
        Some("lens" | "eyes" | "middle") => {
            resolved.placement.centre_drop = None;
            resolved.centre_lever = true;
        }
        Some("axis" | "off") => {
            resolved.placement.centre_drop = Some(0);
            resolved.centre_lever = true;
        }
        Some(word) => {
            if let Some(degrees) = number(CENTRE_DROP_ENV, Some(word), &mut warnings) {
                let (low, high) = CENTRE_DROP_BOUNDS;
                let whole = degrees.round();
                let held = whole.clamp(f32::from(low), f32::from(high));
                if held != whole {
                    warnings.push(format!(
                        "vr: {CENTRE_DROP_ENV}={degrees} is held to {held} degrees ({low} to {high})"
                    ));
                }
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    resolved.placement.centre_drop = Some(held as u8);
                }
                resolved.centre_lever = true;
            }
        }
    }
    (resolved, warnings)
}

/// The placement a flight holds when no interactive start read the file (a
/// self-test, a probe): the menus still step it, for the flight.
static SESSION: Mutex<Option<Placement>> = Mutex::new(None);

/// **The saved setting**: the file's where an interactive start read it,
/// the flight's own otherwise.
#[must_use]
pub fn saved() -> Placement {
    if crate::graphics_settings::is_active() {
        return crate::graphics_settings::current().vr_hud.bounded();
    }
    SESSION
        .lock()
        .ok()
        .and_then(|held| *held)
        .unwrap_or_default()
        .bounded()
}

/// **Change the saved setting**: into `graphics.json` where an interactive
/// start read it, for the flight otherwise.
fn change(edit: impl FnOnce(Placement) -> Placement) {
    let after = edit(saved());
    if crate::graphics_settings::is_active() {
        if let Err(error) = crate::graphics_settings::change(|g| g.vr_hud = after) {
            eprintln!("graphics: {error}");
        }
    } else if let Ok(mut held) = SESSION.lock() {
        *held = Some(after);
    }
    let now = resolved();
    println!(
        "vr: the status HUD's setting is now {:.2} m and {} degrees, {} on a glance at the dash, laid out as {}, the compass {} degrees up, the centre {}, Classic's {}{}",
        f32::from(after.distance_cm) / 100.0,
        after.size_degrees,
        if after.dash_hide { "hidden" } else { "kept" },
        after.layout.word(),
        after.compass_pitch,
        drop_words(after.centre_drop),
        after.classic.word(),
        if now.distance_lever
            || now.size_lever
            || now.dash_lever
            || now.layout_lever
            || now.compass_lever
            || now.centre_lever
        {
            "; a lever set over it decides this flight"
        } else {
            ""
        }
    );
}

/// **The mission menu's rows set the placement** (`settings_rows::apply`):
/// kept as [`change`] keeps it, held inside its bounds.
pub fn set(placement: Placement) {
    change(|_| placement.bounded());
}

/// **This frame's placement**: the levers over the saved setting, any
/// lever that did not read said once a flight.
#[must_use]
pub fn resolved() -> Resolved {
    #[cfg(test)]
    if let Some(forced) = FORCED.with(Cell::get) {
        return forced;
    }
    static WARNED: std::sync::Once = std::sync::Once::new();
    let lever = |name: &str| std::env::var(name).ok();
    let (anchor, distance, size, dash, layout_word, compass) = (
        lever(ANCHOR_ENV),
        lever(DISTANCE_ENV),
        lever(SIZE_ENV),
        lever(DASH_ENV),
        lever(layout::LAYOUT_ENV),
        lever(COMPASS_PITCH_ENV),
    );
    let centre = lever(CENTRE_DROP_ENV);
    let (resolved, warnings) = read(
        Levers {
            anchor: anchor.as_deref(),
            distance: distance.as_deref(),
            size: size.as_deref(),
            dash: dash.as_deref(),
            layout: layout_word.as_deref(),
            compass: compass.as_deref(),
            centre: centre.as_deref(),
        },
        saved(),
    );
    WARNED.call_once(|| {
        for line in &warnings {
            println!("{line}");
        }
    });
    resolved
}

/// **The centre's height in words** (round nine): the eyes' middle, with
/// its drop once a frame has measured the eyes, or the degrees chosen.
#[must_use]
pub fn drop_words(drop: Option<u8>) -> String {
    match (drop, measured_lens_middle()) {
        (None, Some(middle)) => format!("at the eyes' middle, {:.1} degrees down", -middle),
        (None, None) => "at the eyes' middle".to_owned(),
        (Some(0), _) => "on the head's axis, 0 degrees down".to_owned(),
        (Some(d), _) => format!("{d} degrees down"),
    }
}

/// **The eyes' own vertical middle**, degrees up from their axis (negative
/// below; round nine): each eye's field halfway between its top and bottom
/// angles, as the eye sees them, the eyes' mean. A headset's eye is
/// asymmetric about its axis (the owner's Steam Frame: 49.7 degrees up,
/// 59.7 down, its middle 5.0 below), so the middle of what is seen stands
/// off the axis the pose gives; a symmetric field, the desktop's, has its
/// middle on it. `None` without eyes. Noted for the menus' words.
#[must_use]
pub fn lens_middle_degrees(eyes: &[View]) -> Option<f32> {
    if eyes.is_empty() {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = eyes.len() as f32;
    let sum: f32 = eyes
        .iter()
        .map(|e| {
            let t = e.lens.tangents();
            (t.up.atan() + t.down.atan()).to_degrees() * 0.5
        })
        .sum();
    let middle = sum / n;
    LENS_MIDDLE.store(middle.to_bits(), std::sync::atomic::Ordering::Relaxed);
    Some(middle)
}

/// The last eyes' middle [`lens_middle_degrees`] measured, its bits; NaN's
/// before any.
static LENS_MIDDLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x7fc0_0000);

/// The eyes' middle as last measured, for the menus' words.
fn measured_lens_middle() -> Option<f32> {
    let v = f32::from_bits(LENS_MIDDLE.load(std::sync::atomic::Ordering::Relaxed));
    v.is_finite().then_some(v)
}

/// **How far under the head's axis the centre stands this frame**, degrees
/// (round nine): the setting's degrees, or under the eyes' middle
/// ([`lens_middle_degrees`]) by its default, held inside
/// [`CENTRE_DROP_BOUNDS`]' reach either way (a field taller above its axis
/// than below raises it).
#[must_use]
pub fn centre_drop_degrees(placement: Placement, eyes: &[View]) -> f32 {
    let high = f32::from(CENTRE_DROP_BOUNDS.1);
    match placement.centre_drop {
        Some(d) => f32::from(d),
        None => -lens_middle_degrees(eyes).unwrap_or(0.0).clamp(-high, high),
    }
}

/// **How far the head is pitched below the cockpit's level**, degrees:
/// the head's forward (from the eyes as they are drawn, [`head_frame`])
/// against the cockpit's own horizontal, the plane of its forward and its
/// right. Positive looking down. `None` without eyes.
#[must_use]
pub fn pitch_down_degrees(cockpit: Frame, eyes: &[View]) -> Option<f32> {
    let head = head_frame(eyes)?;
    let ahead = cockpit.forward.normalised();
    let right = ahead.cross(cockpit.up).normalised();
    let up = right.cross(ahead).normalised();
    let sine = head.forward.normalised().dot(up).clamp(-1.0, 1.0);
    Some(-sine.asin().to_degrees())
}

/// **The glance's hide**, stepped once a frame: whether the hysteresis has
/// the HUD hidden, and how far the fade has gone (0 shown, 1 hidden).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Glance {
    pub hidden: bool,
    pub weight: f32,
}

impl Glance {
    /// One frame of `seconds` with the head `pitch_down` degrees below the
    /// cockpit's level (`None`: no eyes, the state holds), the option
    /// `enabled` or not. Off, it fades back in rather than popping.
    #[must_use]
    pub fn step(self, pitch_down: Option<f32>, seconds: f32, enabled: bool) -> Self {
        self.step_against(pitch_down, glance::Rule::Fallback.at(0.0), seconds, enabled)
    }

    /// **One frame against `at`**, the thresholds where the head looks (B5,
    /// [`glance::Rule::at`]): `below` the gaze's depth below the cockpit's
    /// level, degrees, as [`Glance::step`]'s pitch.
    #[must_use]
    pub fn step_against(
        self,
        below: Option<f32>,
        at: glance::Thresholds,
        seconds: f32,
        enabled: bool,
    ) -> Self {
        let hidden = match (enabled, below) {
            (false, _) => false,
            (true, None) => self.hidden,
            (true, Some(p)) if self.hidden => p > at.show_above,
            (true, Some(p)) => p > at.hide_below,
        };
        let step = seconds.clamp(0.0, GLANCE_LONGEST_STEP) / GLANCE_FADE_SECONDS;
        let weight = if hidden {
            (self.weight + step).min(1.0)
        } else {
            (self.weight - step).max(0.0)
        };
        Self { hidden, weight }
    }

    /// **How much of the HUD shows**: 1 to 0 along a smoothstep of the
    /// fade, so it eases out and in.
    #[must_use]
    pub fn shown(self) -> f32 {
        let w = self.weight.clamp(0.0, 1.0);
        1.0 - w * w * (3.0 - 2.0 * w)
    }
}

thread_local! {
    /// The glance's state, and when it was last stepped.
    static GLANCE: Cell<(Glance, Option<std::time::Instant>)> = const {
        Cell::new((
            Glance {
                hidden: false,
                weight: 0.0,
            },
            None,
        ))
    };
}

/// **What a frame's glance read** (B5): the head's pitch below the
/// cockpit's level (N15's), its gaze against the cockpit's model, and the
/// thresholds where it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlanceRead {
    pub pitch_down: Option<f32>,
    pub gaze: Option<glance::Gaze>,
    pub at: Option<glance::Thresholds>,
}

/// **This frame's glance**, stepped by the wall clock since the last frame
/// that stepped it, against `rule` where the head looks (B5): the gaze in
/// the cockpit model's axes (`model`, `Client::cockpit_rotation`) where
/// there is one, else in `cockpit`'s frame. What it read beside it.
pub fn glance_step(
    resolved: &Resolved,
    cockpit: Frame,
    model: Option<[[f32; 3]; 3]>,
    eyes: &[View],
    rule: &glance::Rule,
) -> (Glance, GlanceRead) {
    let pitch = pitch_down_degrees(cockpit, eyes);
    let gaze = glance::gaze(cockpit, model, eyes);
    let at = gaze.map(|g| rule.at(g.yaw));
    let now = std::time::Instant::now();
    let (glance, then) = GLANCE.with(Cell::get);
    let seconds = then.map_or(0.0, |then| now.duration_since(then).as_secs_f32());
    #[cfg(test)]
    let seconds = GLANCE_SECONDS.with(Cell::get).unwrap_or(seconds);
    let next = match at {
        Some(at) => glance.step_against(
            gaze.map(|g| g.below),
            at,
            seconds,
            resolved.placement.dash_hide,
        ),
        None => glance.step(None, seconds, resolved.placement.dash_hide),
    };
    GLANCE.with(|cell| cell.set((next, Some(now))));
    (
        next,
        GlanceRead {
            pitch_down: pitch,
            gaze,
            at,
        },
    )
}

#[cfg(test)]
thread_local! {
    /// A test's frame length for the glance, over the wall clock.
    static GLANCE_SECONDS: Cell<Option<f32>> = const { Cell::new(None) };
}

/// **Step the glance by `seconds` a frame** on this thread, whatever the
/// wall clock says; `None` hands it back to the clock.
#[cfg(test)]
pub fn force_glance_seconds(seconds: Option<f32>) {
    GLANCE_SECONDS.with(|cell| cell.set(seconds));
}

/// The glance back at shown, as a flight starts it.
#[cfg(test)]
pub fn reset_glance() {
    GLANCE.with(|cell| cell.set((Glance::default(), None)));
}

/// **The status HUD's instances faded to `shown`** (1 leaves them as they
/// are, bit for bit; 0 leaves none): each colour's alpha scaled, and an
/// instance that no longer shows dropped.
pub fn fade_instances(instances: &mut Vec<crate::instrument::Instance>, shown: f32) {
    if shown >= 1.0 {
        return;
    }
    if shown <= 0.0 {
        instances.clear();
        return;
    }
    instances.retain_mut(|i| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let alpha = (f32::from(i.colour[3]) * shown).round() as u8;
        i.colour[3] = alpha;
        alpha > 0
    });
}

/// **The head's middle and axes, from the eyes as they are drawn**: the
/// middle between their offsets (each already the clamp's, `vr_head`), the
/// mean of their forwards and of their ups (a canted pair's middle).
/// `None` without eyes.
#[must_use]
pub fn head_frame(eyes: &[View]) -> Option<Frame> {
    if eyes.is_empty() {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = eyes.len() as f32;
    let sum = |f: &dyn Fn(&View) -> Vec3| {
        eyes.iter().fold(Vec3::new(0.0, 0.0, 0.0), |s, e| {
            let v = f(e);
            Vec3::new(s.x + v.x, s.y + v.y, s.z + v.z)
        })
    };
    let middle = sum(&|e| e.offset);
    Some(Frame {
        forward: sum(&|e| e.forward.normalised()).normalised(),
        up: sum(&|e| e.up.normalised()).normalised(),
        offset: Vec3::new(middle.x / n, middle.y / n, middle.z / n),
    })
}

/// **The status HUD's plane this frame**: in the head's axes from `eyes`
/// ([`Anchor::Head`]) or in `cockpit`, the cockpit's own frame
/// ([`Anchor::Cockpit`], V5's), at the placement's distance and width.
#[must_use]
pub fn plane(resolved: &Resolved, cockpit: Frame, eyes: &[View]) -> Plane {
    let frame = match resolved.anchor {
        Anchor::Head => head_frame(eyes).unwrap_or(cockpit),
        Anchor::Cockpit => cockpit,
    };
    Plane::with_field(
        frame,
        CANVAS,
        resolved.placement.distance(),
        resolved.placement.size(),
    )
}

/// **Where the HUD and the aim fell in one eye** (the trace's HUD stage):
/// the HUD's middle in the eye's own axes (metres: right, up, ahead), its
/// pixel in the eye (from the eye's rectangle's corner), and the aim's.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EyeNote {
    pub centre: [f32; 3],
    pub pixel: Option<[f32; 2]>,
    pub aim: Option<[f32; 2]>,
}

/// **The HUD's placement in a frame**, for the trace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Noted {
    pub anchor: Anchor,
    pub placement: Placement,
    pub eyes: [EyeNote; 2],
    /// The head's pitch below the cockpit's level, degrees (N15).
    pub pitch_down: Option<f32>,
    /// The glance's hide: 0 shown, 1 hidden (N15).
    pub hide: f32,
    /// **The gaze against the cockpit and the thresholds where it looks**
    /// (B5).
    pub gaze: Option<glance::Gaze>,
    pub at: Option<glance::Thresholds>,
    /// **What the hide fades** (B5): the centre alone in a layout, the
    /// whole plane on the single plane.
    pub centre_only: bool,
    /// **The satellite map up on the centre display** this frame (B5).
    pub map_on_display: bool,
    /// **How far the cockpit's interior moved this frame** (B6), the
    /// footstep's bounce less the jolt's shift, centimetres
    /// (`vr_hud::map_mfd::ride`).
    pub ride_cm: Option<f32>,
    /// **How far B5's map would have stood off the display** (B6): the
    /// largest of its corners' moves in the first eye's pixels between the
    /// map placed without the cockpit's move and with it; `None` without the
    /// map on the display.
    pub map_drift_px: Option<f32>,
}

thread_local! {
    /// The last frame's, until the trace takes it.
    static NOTED: Cell<Option<Noted>> = const { Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// A test's placement, over the levers and the setting.
    static FORCED: Cell<Option<Resolved>> = const { Cell::new(None) };
}

/// **Draw with `resolved`** on this thread, whatever the levers say, until
/// set back to `None`: the GPU tests' anchor and control.
#[cfg(test)]
pub fn force(resolved: Option<Resolved>) {
    FORCED.with(|cell| cell.set(resolved));
}

/// The middle of the canvas on `plane`, world units from the frame's eye.
#[must_use]
pub fn centre(plane: &Plane) -> Vec3 {
    let (w, h) = (CANVAS.0 as f32 * 0.5, CANVAS.1 as f32 * 0.5);
    Vec3::new(
        plane.origin.x + plane.right.x * w + plane.down.x * h,
        plane.origin.y + plane.right.y * w + plane.down.y * h,
        plane.origin.z + plane.right.z * w + plane.down.z * h,
    )
}

/// `point` (world units from the frame's eye) in `eye`'s own axes, metres:
/// right, up, ahead.
#[must_use]
pub fn in_eye(eye: &View, point: Vec3) -> [f32; 3] {
    let ahead = eye.forward.normalised();
    let right = ahead.cross(eye.up).normalised();
    let up = right.cross(ahead);
    let d = point.minus(eye.offset);
    [d.dot(right), d.dot(up), d.dot(ahead)].map(|c| c / views::UNITS_PER_METRE)
}

/// **One eye's note**: the plane's middle, and `aim` (world units from the
/// frame's eye) where it falls in the eye.
#[must_use]
pub fn eye_note(plane: &Plane, eye: &View, aim: Option<Vec3>) -> EyeNote {
    let middle = centre(plane);
    let corner = |p: [f32; 3]| [p[0] - eye.rect.x as f32, p[1] - eye.rect.y as f32];
    EyeNote {
        centre: in_eye(eye, middle),
        pixel: crate::vr_hud::project(eye, middle).map(corner),
        aim: aim.and_then(|a| crate::vr_hud::project(eye, a)).map(corner),
    }
}

/// **Note this frame's placement** for the trace: `None` where no status
/// HUD was drawn.
pub fn note(noted: Option<Noted>) {
    NOTED.with(|cell| cell.set(noted));
}

/// The frame's note, taken.
#[must_use]
pub fn take_noted() -> Option<Noted> {
    NOTED.with(Cell::take)
}

/// **The note for a drawn frame**: the plane in each of the first two eyes.
#[must_use]
pub fn noted(resolved: &Resolved, plane: &Plane, eyes: &[View], aim: Option<Vec3>) -> Noted {
    Noted {
        anchor: resolved.anchor,
        placement: resolved.placement,
        eyes: std::array::from_fn(|k| {
            eyes.get(k)
                .map(|eye| eye_note(plane, eye, aim))
                .unwrap_or_default()
        }),
        pitch_down: None,
        hide: 0.0,
        gaze: None,
        at: None,
        centre_only: false,
        map_on_display: false,
        ride_cm: None,
        map_drift_px: None,
    }
}

/// The log's line for the placement, once a flight.
pub fn announce(resolved: &Resolved) {
    static ANNOUNCED: std::sync::Once = std::sync::Once::new();
    ANNOUNCED.call_once(|| {
        println!(
            "vr: the status HUD {} at {:.2} m, {} degrees across, drawn over the scene, {}; the reticle and target markers stay on the aim and the actors ({ANCHOR_ENV}, {DISTANCE_ENV}, {SIZE_ENV}, {DASH_ENV})",
            match resolved.anchor {
                Anchor::Head => "follows the head",
                Anchor::Cockpit => "stays on the cockpit (V5's)",
            },
            f32::from(resolved.placement.distance_cm) / 100.0,
            resolved.placement.size_degrees,
            if resolved.placement.dash_hide {
                format!(
                    "faded out on a glance at the dash (against the dash's edge where the head looks; {}; over {GLANCE_FADE_SECONDS} s)",
                    if resolved.layout() == layout::Layout::Single {
                        "all of it, on the single plane"
                    } else {
                        "the centre alone"
                    }
                )
            } else {
                "kept on a glance at the dash".to_owned()
            },
        );
    });
}

#[cfg(test)]
#[path = "vr_hud_place_tests.rs"]
mod tests;
