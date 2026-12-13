//! **The status HUD laid out for a headset** (N20 of the wave 4 owner
//! flight, the design review; ADR 0046, the N20
//! section).
//!
//! N06 floated the whole Enhanced status HUD on one plane in the head's
//! axes, and N15 made it 55 degrees wide. Each element kept the place the
//! desktop gives it on a 1080-line frame: the compass at the top, the
//! weapons table at the top right, the lance list at the top left. On one
//! plane that rolls and pitches with the head, the owner, after flying it
//! (2026-10-06): "The hud could be better arranged for VR, the placement of
//! each part of the hud doesn't work very well in VR I feel. Probably want
//! to lock the compass to a vertical position and position the weapon panel
//! and lance panels a bit more appropriately for easy viewing in VR."
//!
//! Measured on the single plane at 2 m and 55 degrees (the populated HUD,
//! `vr_hud_layout_tests`): the compass stands 19.5 to 23 degrees above the
//! view axis, the weapons table 11 to 26 degrees right and 9 to 18 up, the
//! lance list 12 to 26 left and 11 to 17 up. Head-locked, nothing brings
//! them nearer: the eyes must turn up by 10 to 23 degrees, and out by up to
//! 26, past the 10 to 15 an upward glance takes comfortably, to read any of
//! them.
//!
//! So **a layout places each element on its own plane** ([`Layout`]): a
//! [`Lock`] (what the plane follows), and the direction of the element's
//! pin ([`crate::enhanced_hud::vr_pivot`]) from that lock's forward, yaw
//! right and pitch up in degrees ([`Spot`]). Every plane is at the saved
//! distance and drawn at the saved width's scale (one canvas pixel the same
//! angle on every plane), faces the eye along its direction, and is drawn
//! over the scene as N06's is. The side panels are drawn flat for it
//! (`enhanced_hud::draw_vr_grouped`): each plane already faces the eye, so
//! the desktop's lean toward the eye would lean them twice. Since B5 the
//! panels' planes are then turned by that lean, once, as geometry
//! (`vr_hud_place::lean`; `MERCS_VR_HUD_LEAN=off` keeps them facing).
//!
//! **The compass is kept upright**: the owner's "lock the compass to a
//! vertical position" read as "it does not roll with the head". The
//! candidates also offer the other reading, a compass held at one height
//! against the horizon that only turns with the head ([`Lock::Horizon`]).
//!
//! **What does not change**: the centre (the brackets, their boxes, the
//! fire groups and the warnings) stays where N06 put it, head-locked about
//! the view axis; the reticle, the target box and the lead marker stay
//! projected from the simulation's aim and the actors in each eye; the
//! dash's instruments stay on the dash. The desktop HUD is untouched: none
//! of this runs with VR off. [`Layout::Single`] is N06's and N15's one
//! plane, bit for bit, the control; the V5 cockpit anchor
//! (`MERCS_VR_HUD_ANCHOR=cockpit`) draws it too.
//!
//! **The pilot's layout** (B5, [`Layout::Pilot`], the default since the
//! wave 4 review): the owner chose among these (2026-10-12): "I want the
//! compass locked to a fixed position in the cockpit above the crosshair"
//! (Q77), "The horizon result from the roam-4up.gif is what I want for the
//! lancemates and weapons rows HUD elements" (Q80), and "I want a real
//! leaned panel in VR" (Q78). So the compass is fixed in the cockpit
//! ([`Lock::Cockpit`]) over the reticle's rest direction, the cockpit's
//! own forward (under either view pitch the reticle stands there with the
//! torso level), 12 degrees above it as the horizon layout's stands over
//! its horizon: over the boxes on the centre's brackets when the head
//! looks ahead, at the HUD's distance and scale. The weapons table and the
//! lance list stand where the horizon layout puts them. In every layout
//! but the single plane the side panels lean (`vr_hud_place::lean`), and
//! the dash glance fades the centre alone (Q82: "It should apply only to
//! the centre"), so the compass and the panels stay.
//!
//! **B6** (the owner's answers of 2026-10-14): each side panel is leaned for
//! where the layout pins it (`vr_hud_place::lean::Rule`); what is fixed in
//! the cockpit ([`Lock::Cockpit`]: the pilot's compass, the cockpit
//! layout's panels) rides the cockpit's own move that frame, its footstep
//! bounce and its jolt, and is seen through each eye's cockpit pass as the
//! interior is ([`this_frame`], [`reproject`]); and the compass's height is
//! a setting (`vr_hud.compass_pitch`, `MERCS_VR_COMPASS_PITCH`) over the
//! reticle's rest in the pilot's layout and over the horizon in the horizon
//! and cockpit layouts, where B5's 12 degrees were fixed
//! ([`Layout::raises_compass`]).
//!
//! **B7, the owner's placement** (his Q6 and Q7 of 2026-10-14 evening,
//! after three readings of the lean failed): **the pilot's layout is the
//! placement he approved** (`vr_hud_place::placement`, compiled in from
//! `docs/wave5/vr-hud-placement-final.json`, or the file
//! `MERCS_VR_HUD_PLACEMENT` names): each element's lock, pin direction,
//! distance, size and lean taken as given. The compass fixed in the
//! cockpit 20 degrees over the reticle's rest, facing the eye; **one
//! weapons table in both cockpit modes, drawn as Quiet's** ([`drawn_places`]:
//! the bottom right's plane, pinned by its foot's left, growing upward);
//! the lance list top left; and in the Quiet cockpit **the target's card,
//! the own Mech's card and the console on planes of their own** ([`CARDS`])
//! instead of the centre's, drawn flat (`enhanced_hud`'s `FLAT_CARDS`: the
//! cards without their fitted homographies, the console without its 82
//! degree pose) so the placement's lean is the only lean. The centre stays
//! head-locked. At the default distance and width the placement draws as
//! the file says; another distance or width moves and scales it as it does
//! every layout.
//!
//! **B8, the closer placement and a choice fixed in the cockpit** (the
//! owner's Q20 of stage 3, 2026-10-16): the pilot's layout draws the closer
//! placement he flew ("This is perfectly usable now"; `vr_hud_place::placement`).
//! And "we should probably also have an option that locks the hud elements
//! to their positions inside of the cockpit so the user can glance directly
//! at them instead as well if they prefer that approach (rather than the
//! default horizon head tracking). We'll keep the center square tracking to
//! the head in either scenario": [`Layout::Cockpit`], its saved word kept,
//! is re-pointed from N20's panels to **the same placement fixed in the
//! cockpit** ([`fixed_in_cockpit`]): each element where the pilot's layout
//! puts it with the head and the cockpit facing ahead, with the same lean
//! and size, but every one [`Lock::Cockpit`], so it rides the cockpit's
//! bounce and jolt (B6) as the pilot's compass does and stays where it is
//! as the head turns and pitches; the centre stays head-locked. The menus
//! name the two "Pilot (follows the horizon)" and "Pilot (fixed in the
//! cockpit)". N20's cockpit panels (the horizon layout's spots fixed in the
//! cockpit, the compass on the horizon) are gone: no flight of the owner's
//! chose them, and one cockpit-fixed choice is clearer than two.
//!
//! **B9, the cockpit-fixed layout the default** (the owner's Q5 of stage 4,
//! 2026-10-18: "the cockpit layout might actually be the better default. I
//! think we should keep pilot (follows the horizon) as an option, but Pilot
//! (fixed in the cockpit) can be the default option"): [`Layout::Cockpit`]
//! is the default and comes first in the menus; a settings file stamped
//! before B9 moves to it once, whatever layout it names
//! (`vr_hud_place::CHOICE_STAMP`). And "raise the positions of the two lower
//! hud elements (weapon list and own mech damage status) up a bit to ensure
//! that they're clear of the MFDs": fixed in the cockpit, the weapons table
//! and the own Mech's card stand [`lift`] degrees higher than the pilot's
//! layout puts them ([`lifted`], [`DEFAULT_LIFT_DEGREES`], measured from the
//! cockpit's reference eye against the dash's displays; [`LIFT_ENV`] steps
//! it). The pilot's layout, following the horizon, is unchanged.
//!
//! **B10, the console clear of the centre display** (the owner's Q6 of
//! stage 5, 2026-10-18: "Yes, I think they can probably come up a bit too,
//! just enough to clear the top of the centre MFD should be good enough"):
//! fixed in the cockpit, the Quiet cockpit's console (the speed bar, the
//! radar and the heat bar) stands [`console_lift`] degrees higher
//! ([`console_lifted`], [`DEFAULT_CONSOLE_LIFT_DEGREES`], measured as B9's
//! lift was, against the centre display's housing; [`CONSOLE_LIFT_ENV`]
//! steps it). Nothing else moves; the pilot's layout is unchanged.
//!
//! **B11, the console lower and pitched forward** (the owner's Q5 of stage
//! 6, 2026-10-19: "it is much too close to the reticle now. I'm inclied to
//! say that we lower it a bit (-ConsoleLift 9) and pitch it forward a
//! little more"): the console's lift is 9 by default, and fixed in the
//! cockpit its face tilts up [`console_tilt`] degrees ([`console_tilted`],
//! `B11_CONSOLE_TILT_DEGREES` 24 against the placement's 16;
//! [`CONSOLE_TILT_ENV`] steps it), standing on its foot, so its top stands
//! 3.7 degrees under the reticle's rest rather than 0.5.
//!
//! **B12, the tilt he flew** (the owner's Q10 of stage 7, 2026-10-19: "I
//! tested it at several levels across multiple sessions just now and have
//! decided that -ConsoleTilt 40 is good in VR. Lets use that."): the face
//! tilts [`DEFAULT_CONSOLE_TILT_DEGREES`], 40, by default; the lift stays
//! 9. Its top then stands 5.6 degrees under the reticle's rest (3.7 at 24),
//! its foot where it was, its text 78% of its height at 24.
//!
//! **Round nine, the centre at the eyes' middle** (the owner's report of
//! round eight: with the crosshair centred on the headset's screens, "the
//! bottom of the box is vertically aligned with the crosshair"; ADR 0046,
//! section 28): a headset's eye sees more below its axis than above (his
//! Steam Frame 49.7 degrees up, 59.7 down), so the head-locked centre is
//! dropped from the head's axis to the eyes' own vertical middle
//! ([`centre_plane`], `vr_hud_place::centre_drop_degrees`; 4.95 degrees on
//! his headset, none on a symmetric eye), a setting
//! (`vr_hud.centre_drop`, `MERCS_VR_HUD_CENTRE_DROP`). The single plane
//! stays on the axis, the control.
//!
//! **The setting** is `graphics.json`'s `vr_hud.layout`, beside the
//! distance, the width and the dash-glance hide, stepped on the mission
//! menu's Options page in a headset and on the Graphics tab;
//! [`LAYOUT_ENV`] wins while it is set. Presentation only: nothing here
//! reaches the simulation, a replay or the desktop's frame.

use std::cell::Cell;

use mercs_render::math::Vec3;

use crate::cockpit_modes::{Element, Placement as Places};
use crate::enhanced_hud::VrGroup;
use crate::instrument::{self, Canvas, Panel};
use crate::views::View;
use crate::vr_head::Frame;
use crate::vr_hud::{CANVAS, Plane};

/// `cockpit` (the default since B9), `pilot`, `helmet`, `horizon` or
/// `single`: the status HUD's layout in a headset, over the saved setting.
pub const LAYOUT_ENV: &str = "MERCS_VR_HUD_LAYOUT";

/// **A layout of the status HUD's elements**, saved by its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// **The pilot's, following the horizon** (B5, the default until B9):
    /// since B7 the owner's own placement (`vr_hud_place::placement`; the
    /// closer one since B8): the compass fixed in the cockpit over the
    /// reticle's rest ([`Lock::Cockpit`]), every other panel following the
    /// horizon, turned toward the centre, as he placed it.
    Pilot,
    /// **The helmet** (N20's default): every element follows the head, the
    /// compass upright ([`Lock::Upright`]) and lowered to 14 degrees above
    /// the axis, the weapons table and the lance list beside the centre's
    /// brackets, level with the axis, either side.
    Helmet,
    /// **The horizon**: the compass and the side panels turn with the head
    /// but hold their height against the horizon and never roll
    /// ([`Lock::Horizon`]); the panels just under the horizon, the compass
    /// 12 degrees over it. Looking down at the dash leaves them above.
    Horizon,
    /// **The pilot's, fixed in the cockpit** (B8, the owner's Q20 of stage
    /// 3): the pilot's placement with every element fixed in the cockpit
    /// ([`Lock::Cockpit`], [`fixed_in_cockpit`]), where the pilot's layout
    /// puts it looking ahead, leaned and sized as it, riding the cockpit's
    /// bounce and jolt, glanced at rather than following the horizon; the
    /// centre head-locked. Its word stays `cockpit` (N20's cockpit layout,
    /// the horizon layout's panels fixed in the cockpit, before). **The
    /// default since B9** (the owner's Q5 of stage 4), its weapons table and
    /// own Mech's card raised clear of the dash's displays ([`lift`]).
    #[default]
    Cockpit,
    /// **N06's single plane**, every element where the desktop puts it, all
    /// rolling with the head: the control.
    Single,
}

impl Layout {
    /// Every layout, in the order the menus step through them: the default
    /// first, the pilot's other beside it (B9).
    pub const ALL: [Layout; 5] = [
        Layout::Cockpit,
        Layout::Pilot,
        Layout::Helmet,
        Layout::Horizon,
        Layout::Single,
    ];

    /// Its word, as the lever and the settings file write it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Pilot => "pilot",
            Self::Helmet => "helmet",
            Self::Horizon => "horizon",
            Self::Cockpit => "cockpit",
            Self::Single => "single",
        }
    }

    /// The menus' name for it (B8: the pilot's two say which they are).
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Pilot => "Pilot (follows the horizon)",
            Self::Helmet => "Helmet",
            Self::Horizon => "Horizon",
            Self::Cockpit => "Pilot (fixed in the cockpit)",
            Self::Single => "Single plane",
        }
    }

    /// **The Graphics tab's button for it**, short enough for a row of
    /// five (B8).
    #[must_use]
    pub const fn button(self) -> &'static str {
        match self {
            Self::Pilot => "PILOT, HORIZON",
            Self::Helmet => "HELMET",
            Self::Horizon => "HORIZON",
            Self::Cockpit => "PILOT, COCKPIT",
            Self::Single => "SINGLE",
        }
    }

    /// The layout of a word, `None` for anything else.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        let word = word.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|l| l.word() == word)
    }

    /// **Whether the compass's height setting places its compass** (B6):
    /// the pilot's two over the reticle's rest, the horizon layout over the
    /// horizon, each B5's 12 degrees by default before; the helmet's
    /// head-locked 14 over the head's axis stays.
    #[must_use]
    pub const fn raises_compass(self) -> bool {
        matches!(self, Self::Pilot | Self::Horizon | Self::Cockpit)
    }

    /// **Its elements' places**; `None` for the single plane. The pilot's
    /// two are the placement in force's (B7, B8).
    #[must_use]
    pub fn table(self) -> Option<Table> {
        match self {
            Self::Pilot | Self::Cockpit => {
                let p = self.placement()?;
                Some(Table {
                    compass: p.compass.spot(),
                    weapons: p.weapons.spot(),
                    lance: p.lance.spot(),
                    centre: CENTRE,
                })
            }
            Self::Helmet => Some(HELMET),
            Self::Horizon => Some(HORIZON),
            Self::Single => None,
        }
    }

    /// **The owner's placement, where this layout draws it** (B7): the
    /// pilot's as it is in force; under the cockpit's (B8) the same, every
    /// element fixed in the cockpit ([`fixed_in_cockpit`]); `None` for the
    /// rest.
    #[must_use]
    pub fn placement(self) -> Option<crate::vr_hud_place::placement::HudPlacement> {
        match self {
            Self::Pilot => Some(crate::vr_hud_place::placement::in_force().placement),
            Self::Cockpit => Some(console_tilted(
                console_lifted(
                    lifted(
                        fixed_in_cockpit(crate::vr_hud_place::placement::in_force().placement),
                        lift(),
                    ),
                    console_lift(),
                ),
                console_tilt(),
            )),
            _ => None,
        }
    }
}

/// **A placement fixed in the cockpit** (B8, the owner's Q20 of stage 3):
/// every element locked to the cockpit ([`Lock::Cockpit`]) at the same
/// yaw and pitch from the cockpit's forward as it had from its own lock's,
/// with its distance, size and lean as they were. With the head and the
/// cockpit facing ahead each stands exactly where the placement put it (the
/// horizon's forward is then the cockpit's, its up the cockpit's up); as the
/// head turns or pitches it stays in the cockpit, and it rides the cockpit's
/// bounce and jolt (B6, [`Planes::riding`]). Its lean is given in the axes
/// of the plane facing the eye at its spot, which the lock's frame
/// supplies, so the panel keeps its look.
#[must_use]
pub fn fixed_in_cockpit(
    placement: crate::vr_hud_place::placement::HudPlacement,
) -> crate::vr_hud_place::placement::HudPlacement {
    use crate::vr_hud_place::placement::{HudPlacement, Panel};
    let fixed = |panel: Panel| Panel {
        lock: Lock::Cockpit,
        ..panel
    };
    HudPlacement {
        compass: fixed(placement.compass),
        weapons: fixed(placement.weapons),
        lance: fixed(placement.lance),
        target: fixed(placement.target),
        own: fixed(placement.own),
        console: fixed(placement.console),
    }
}

/// **The lower panels raised clear of the dash's displays** (B9, the
/// owner's Q5 of stage 4, 2026-10-18: "we may want to raise the positions
/// of the two lower hud elements (weapon list and own mech damage status)
/// up a bit to ensure that they're clear of the MFDs when running in 'fixed
/// in the cockpit' mode"): `placement` with the weapons table's and the own
/// Mech's card's pins `degrees` higher, their yaw, distance, size and lean
/// kept. Only the cockpit-fixed layout takes it ([`Layout::placement`]);
/// the pilot's, following the horizon, stays as placed.
#[must_use]
pub fn lifted(
    placement: crate::vr_hud_place::placement::HudPlacement,
    degrees: f32,
) -> crate::vr_hud_place::placement::HudPlacement {
    use crate::vr_hud_place::placement::{HudPlacement, Panel};
    let raised = |panel: Panel| Panel {
        pitch: panel.pitch + degrees,
        ..panel
    };
    HudPlacement {
        weapons: raised(placement.weapons),
        own: raised(placement.own),
        ..placement
    }
}

/// `MERCS_VR_HUD_LIFT`: how far the cockpit-fixed layout raises its weapons
/// table and own Mech's card, degrees ([`lifted`]), over
/// [`DEFAULT_LIFT_DEGREES`]; `0` draws them where the pilot's layout puts
/// them (B8's, the control).
pub const LIFT_ENV: &str = "MERCS_VR_HUD_LIFT";

/// **The lift by default**, degrees: measured from the reference eye of the
/// one cockpit the client draws with displays (the Catapult's package; the
/// archive's shells have none), the least that puts both panels' lower
/// edges a margin over the top of the dash's displays, their bezels
/// included, wherever they cross them, rounded up to the half degree
/// (`vr_hud_layout_tests`, `the_cockpit_layouts_lower_panels_clear_the_displays`).
/// Kept at 8 when the owner's Blender pass of 2026-11-30 lowered the
/// Catapult's displays (7.5 would now clear; his word: the VR HUD stays
/// where it is).
pub const DEFAULT_LIFT_DEGREES: f32 = 8.0;

/// **The margin the lift leaves** over the displays' tops, degrees: about
/// the bezel's own height seen from the eye, so the panel's foot reads as
/// clear of the display rather than resting on it.
pub const LIFT_MARGIN_DEGREES: f32 = 1.0;

/// The lifts the lever is held within, degrees.
pub const LIFT_BOUNDS: (f32, f32) = (0.0, 20.0);

/// **The lift from the lever's word**: unset or empty the default; `Err`
/// says why a word does not read (the default then stands); a number out of
/// bounds is held inside them.
pub fn lift_of(word: Option<&str>) -> Result<f32, String> {
    degrees_of(word, LIFT_ENV, DEFAULT_LIFT_DEGREES, "the lower panels")
}

/// **A lift from a lever's word** ([`lift_of`], [`console_lift_of`]).
fn degrees_of(word: Option<&str>, env: &str, default: f32, what: &str) -> Result<f32, String> {
    let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return Ok(default);
    };
    match word.parse::<f32>() {
        Ok(v) if v.is_finite() => Ok(v.clamp(LIFT_BOUNDS.0, LIFT_BOUNDS.1)),
        _ => Err(format!(
            "vr: {env}={word} is not a number of degrees; {what} rise {default}"
        )),
    }
}

/// **The console raised clear of the centre display** (B10, the owner's Q6
/// of stage 5, 2026-10-18: "Yes, I think they can probably come up a bit
/// too, just enough to clear the top of the centre MFD should be good
/// enough"): `placement` with the console's pin (the Quiet cockpit's speed
/// bar, radar and heat bar) `degrees` higher, its yaw, distance, size and
/// lean kept. Only the cockpit-fixed layout takes it ([`Layout::placement`]);
/// the pilot's, following the horizon, stays as placed.
#[must_use]
pub fn console_lifted(
    placement: crate::vr_hud_place::placement::HudPlacement,
    degrees: f32,
) -> crate::vr_hud_place::placement::HudPlacement {
    use crate::vr_hud_place::placement::{HudPlacement, Panel};
    HudPlacement {
        console: Panel {
            pitch: placement.console.pitch + degrees,
            ..placement.console
        },
        ..placement
    }
}

/// `MERCS_VR_HUD_CONSOLE_LIFT`: how far the cockpit-fixed layout raises the
/// Quiet cockpit's console, degrees ([`console_lifted`]), over
/// [`DEFAULT_CONSOLE_LIFT_DEGREES`]; `0` draws it where the pilot's layout
/// puts it (B9's, the control).
pub const CONSOLE_LIFT_ENV: &str = "MERCS_VR_HUD_CONSOLE_LIFT";

/// **The console's lift by default**, degrees: the owner's 9 (B11, his Q5
/// of stage 6, 2026-10-19: "it is much too close to the reticle now. I'm
/// inclied to say that we lower it a bit (-ConsoleLift 9) and pitch it
/// forward a little more"), with [`DEFAULT_CONSOLE_TILT_DEGREES`].
/// B10's was [`CLEARING_CONSOLE_LIFT_DEGREES`], measured as
/// [`DEFAULT_LIFT_DEGREES`] was, the least that puts the console's lower
/// edge [`LIFT_MARGIN_DEGREES`] over the top of the centre display's housing
/// (screen and bezel); at 11.5 the console's top stood half a degree under
/// the reticle's rest. At 9 its foot stands on the housing's bezel, over
/// the screen's own top edge (`vr_hud_layout_tests`,
/// `the_cockpit_layouts_console_clears_the_centre_display`, which prints the
/// angles).
pub const DEFAULT_CONSOLE_LIFT_DEGREES: f32 = 9.0;

/// **B10's console lift**, degrees, kept as the measure's reference: the
/// least half degree that clears the centre display's housing by
/// [`LIFT_MARGIN_DEGREES`] (`the_cockpit_layouts_console_clears_the_centre_display`);
/// 11 since the owner's Blender pass of 2026-11-30 lowered the Catapult's
/// displays, the reference kept.
pub const CLEARING_CONSOLE_LIFT_DEGREES: f32 = 11.5;

/// **The console's lift from the lever's word**, as [`lift_of`].
pub fn console_lift_of(word: Option<&str>) -> Result<f32, String> {
    degrees_of(
        word,
        CONSOLE_LIFT_ENV,
        DEFAULT_CONSOLE_LIFT_DEGREES,
        "the console's speed bar, radar and heat bar",
    )
}

/// **This flight's console lift**, the lever's read once and said once.
#[must_use]
pub fn console_lift() -> f32 {
    #[cfg(test)]
    if let Some(forced) = CONSOLE_LIFT_FORCED.with(Cell::get) {
        return forced;
    }
    static LIFT: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *LIFT.get_or_init(|| {
        let word = std::env::var(CONSOLE_LIFT_ENV).ok();
        let degrees = console_lift_of(word.as_deref()).unwrap_or_else(|warning| {
            println!("{warning}");
            DEFAULT_CONSOLE_LIFT_DEGREES
        });
        println!(
            "vr: fixed in the cockpit, the Quiet cockpit's console (speed bar, radar, heat bar) stands {degrees:.1} degrees higher than the pilot's layout puts it ({DEFAULT_CONSOLE_LIFT_DEGREES} by default, its foot on the Catapult's centre display's bezel; {CLEARING_CONSOLE_LIFT_DEGREES} clears it; {CONSOLE_LIFT_ENV}{})",
            if word.is_some() { " set" } else { "" }
        );
        degrees
    })
}

#[cfg(test)]
thread_local! {
    static CONSOLE_LIFT_FORCED: Cell<Option<f32>> = const { Cell::new(None) };
}

/// **This console lift on this thread**, whatever the lever says; `None`
/// hands it back.
#[cfg(test)]
pub fn force_console_lift(degrees: Option<f32>) {
    CONSOLE_LIFT_FORCED.with(|cell| cell.set(degrees));
}

/// **The console pitched forward** (B11, the owner's Q5 of stage 6,
/// 2026-10-19: "pitch it forward a little more to give us a bit more
/// vertical space to work with there. I think that it will still read
/// alright in VR with that change"): `placement` with the console's face
/// tilted up `degrees` from facing the eye, its top away from the eye and
/// its foot toward it, turned about its own across axis (which it keeps),
/// so it stands on its foot (its pin) and takes less of the view's height.
/// The approved placement tilts it [`PLACED_CONSOLE_TILT_DEGREES`] (his Q19
/// of stage 2b); its pin, yaw, pitch, distance and size are kept. Only the
/// cockpit-fixed layout takes it ([`Layout::placement`]).
#[must_use]
pub fn console_tilted(
    placement: crate::vr_hud_place::placement::HudPlacement,
    degrees: f32,
) -> crate::vr_hud_place::placement::HudPlacement {
    use crate::vr_hud_place::placement::{HudPlacement, Panel};
    // The placement's own tilt keeps its lean verbatim (the control draws
    // what the placement draws, to the pixel).
    if let Some(lean) = placement.console.lean
        && (face_tilt(&lean) - degrees).abs() < 0.01
    {
        return placement;
    }
    let lean = placement
        .console
        .lean
        .unwrap_or(crate::vr_hud_place::lean::Lean {
            across: [1.0, 0.0, 0.0],
            down: [0.0, 1.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        });
    HudPlacement {
        console: Panel {
            lean: Some(tilted_to(lean, degrees)),
            ..placement.console
        },
        ..placement
    }
}

/// **A face tilt**, degrees, of a lean: how far its down axis comes toward
/// the eye (its foot nearer than its top).
#[must_use]
pub fn face_tilt(lean: &crate::vr_hud_place::lean::Lean) -> f32 {
    (-lean.down[2]).clamp(-1.0, 1.0).asin().to_degrees()
}

/// `lean` turned about its across axis until its face tilt is `degrees`
/// ([`face_tilt`]); across kept, down and the normal turned with it.
fn tilted_to(
    lean: crate::vr_hud_place::lean::Lean,
    degrees: f32,
) -> crate::vr_hud_place::lean::Lean {
    let turn = (degrees - face_tilt(&lean)).to_radians();
    let (s, c) = turn.sin_cos();
    let a = lean.across;
    let d = lean.down;
    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let cross = |u: [f32; 3], v: [f32; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    // Rodrigues about `a` by `-turn`: a positive turn brings the down axis
    // toward the eye (its `z` falls).
    let n = cross(a, d);
    let ad = dot(a, d);
    let down: [f32; 3] = std::array::from_fn(|k| d[k] * c - n[k] * s + a[k] * ad * (1.0 - c));
    crate::vr_hud_place::lean::Lean {
        across: a,
        down,
        normal: cross(a, down),
    }
}

/// `MERCS_VR_HUD_CONSOLE_TILT`: the cockpit-fixed layout's console's face
/// tilt, degrees ([`console_tilted`]), over [`DEFAULT_CONSOLE_TILT_DEGREES`];
/// [`PLACED_CONSOLE_TILT_DEGREES`] is the placement's (B10's, the control).
pub const CONSOLE_TILT_ENV: &str = "MERCS_VR_HUD_CONSOLE_TILT";

/// **The console's face tilt fixed in the cockpit by default**, degrees:
/// the owner's 40 (B12, his Q10 of stage 7, 2026-10-19: "I tested it at
/// several levels across multiple sessions just now and have decided that
/// -ConsoleTilt 40 is good in VR. Lets use that."). B11's was
/// `B11_CONSOLE_TILT_DEGREES`. Measured with the lift of 9 in
/// `the_cockpit_layouts_console_clears_the_centre_display`.
pub const DEFAULT_CONSOLE_TILT_DEGREES: f32 = 40.0;

/// **B11's console tilt**, degrees: the approved placement's 16 "a little
/// more", halfway back to the 32 he first placed and then found to flatten
/// the radar (his Q19 of stage 2b: "Lets try drawing it with a reduced tilt
/// (perhaps -16)"). Kept as the measure's reference.
#[cfg(test)]
pub const B11_CONSOLE_TILT_DEGREES: f32 = 24.0;

/// **The approved placement's console tilt**, degrees (his Q19 of stage
/// 2b): what the pilot's layout draws, and the control.
pub const PLACED_CONSOLE_TILT_DEGREES: f32 = 16.0;

/// The tilts the lever is held within, degrees.
pub const TILT_BOUNDS: (f32, f32) = (0.0, 60.0);

/// **The console's tilt from the lever's word**: unset or empty the
/// default; `Err` says why a word does not read (the default then stands);
/// a number out of bounds is held inside them.
pub fn console_tilt_of(word: Option<&str>) -> Result<f32, String> {
    let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return Ok(DEFAULT_CONSOLE_TILT_DEGREES);
    };
    match word.parse::<f32>() {
        Ok(v) if v.is_finite() => Ok(v.abs().clamp(TILT_BOUNDS.0, TILT_BOUNDS.1)),
        _ => Err(format!(
            "vr: {CONSOLE_TILT_ENV}={word} is not a number of degrees; the console's face tilts {DEFAULT_CONSOLE_TILT_DEGREES}"
        )),
    }
}

/// **This flight's console tilt**, the lever's read once and said once.
#[must_use]
pub fn console_tilt() -> f32 {
    #[cfg(test)]
    if let Some(forced) = CONSOLE_TILT_FORCED.with(Cell::get) {
        return forced;
    }
    static TILT: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *TILT.get_or_init(|| {
        let word = std::env::var(CONSOLE_TILT_ENV).ok();
        let degrees = console_tilt_of(word.as_deref()).unwrap_or_else(|warning| {
            println!("{warning}");
            DEFAULT_CONSOLE_TILT_DEGREES
        });
        println!(
            "vr: fixed in the cockpit, the Quiet cockpit's console's face tilts up {degrees:.1} degrees, its top away from the eye ({DEFAULT_CONSOLE_TILT_DEGREES} by default; the placement's {PLACED_CONSOLE_TILT_DEGREES}; {CONSOLE_TILT_ENV}{})",
            if word.is_some() { " set" } else { "" }
        );
        degrees
    })
}

#[cfg(test)]
thread_local! {
    static CONSOLE_TILT_FORCED: Cell<Option<f32>> = const { Cell::new(None) };
}

/// **This console tilt on this thread**, whatever the lever says; `None`
/// hands it back.
#[cfg(test)]
pub fn force_console_tilt(degrees: Option<f32>) {
    CONSOLE_TILT_FORCED.with(|cell| cell.set(degrees));
}

/// **This flight's lift**, the lever's read once and said once.
#[must_use]
pub fn lift() -> f32 {
    #[cfg(test)]
    if let Some(forced) = LIFT_FORCED.with(Cell::get) {
        return forced;
    }
    static LIFT: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *LIFT.get_or_init(|| {
        let word = std::env::var(LIFT_ENV).ok();
        let degrees = lift_of(word.as_deref()).unwrap_or_else(|warning| {
            println!("{warning}");
            DEFAULT_LIFT_DEGREES
        });
        println!(
            "vr: fixed in the cockpit, the weapons table and the own Mech's card stand {degrees:.1} degrees higher than the pilot's layout puts them ({DEFAULT_LIFT_DEGREES} by default, clear of the Catapult's displays by {LIFT_MARGIN_DEGREES} degree or more; {LIFT_ENV}{})",
            if word.is_some() { " set" } else { "" }
        );
        degrees
    })
}

#[cfg(test)]
thread_local! {
    static LIFT_FORCED: Cell<Option<f32>> = const { Cell::new(None) };
}

/// **This lift on this thread**, whatever the lever says; `None` hands it
/// back.
#[cfg(test)]
pub fn force_lift(degrees: Option<f32>) {
    LIFT_FORCED.with(|cell| cell.set(degrees));
}

/// **The cockpit's mode's places as a headset draws them** (B7): under the
/// owner's placement one weapons table in both modes, drawn as Quiet's (the
/// bottom right's plane, pinned by its foot's left, growing upward), so the
/// Active mode's top right table becomes the Quiet one; every other place
/// as the mode has it. Unchanged in a layout with no placement.
#[must_use]
pub fn quiet_weapons(places: Places) -> Places {
    use crate::cockpit_modes::Place;
    Places {
        weapons: match places.weapons {
            Place::HudTopRight | Place::HudBottomLeft => Place::Hud,
            other => other,
        },
        ..places
    }
}

/// **The places `resolved`'s layout draws**: [`quiet_weapons`] under the
/// owner's placement (the pilot's layout), `places` as they are otherwise.
#[must_use]
pub fn drawn_places(resolved: &crate::vr_hud_place::Resolved, places: Places) -> Places {
    if resolved.layout().placement().is_some() {
        quiet_weapons(places)
    } else {
        places
    }
}

/// **What an element's plane follows.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    /// The head's axes, as N06's plane: it turns, pitches and rolls with
    /// the head.
    Head,
    /// The head's forward, kept upright: it turns and pitches with the head
    /// and never rolls, its up in the plane of the forward and the
    /// vertical.
    Upright,
    /// The head's heading only: it turns with the head and holds its
    /// height against the horizon, upright.
    Horizon,
    /// The cockpit's axes, about the cockpit's eye: it stays in the
    /// cockpit.
    Cockpit,
}

impl Lock {
    /// Its word, for the log and the trace.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Upright => "upright",
            Self::Horizon => "horizon",
            Self::Cockpit => "cockpit",
        }
    }
}

/// **Where one element stands**: what it follows, and the direction of its
/// pin from that lock's forward, degrees (yaw positive right, pitch
/// positive up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub lock: Lock,
    pub yaw: f32,
    pub pitch: f32,
}

/// **A layout's places**: the compass, the weapons table, the lance list
/// with the objectives under it, and the centre, which everything else on
/// the HUD (the own Mech, the target and the console in the Quiet cockpit,
/// the mode's indicator, CRITICAL DAMAGE) goes with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Table {
    pub compass: Spot,
    pub weapons: Spot,
    pub lance: Spot,
    pub centre: Spot,
}

impl Table {
    /// The spot `element` takes.
    #[must_use]
    pub fn spot(&self, element: Element) -> Spot {
        match element {
            Element::Compass => self.compass,
            Element::Weapons => self.weapons,
            Element::Lance => self.lance,
            _ => self.centre,
        }
    }
}

/// **The centre where N06 put it**: head-locked, its canvas's middle on the
/// view axis.
const CENTRE: Spot = Spot {
    lock: Lock::Head,
    yaw: 0.0,
    pitch: 0.0,
};

/// **The centre's plane `drop` degrees under the head's axis** (round
/// nine, ADR 0046 section 28): [`CENTRE`] pitched down by it, its canvas's
/// middle on that direction, facing the eye along it, at the HUD's
/// distance and width. Unlike a placed spot, the drop is not spread with a
/// wider HUD ([`scaled`]): it is where the eyes' field has its middle, the
/// same angle whatever the HUD's width. `drop` 0 is [`planes`]' own centre
/// to the bit.
#[must_use]
pub fn centre_plane(frames: &Frames, drop: f32, distance: f32, size: f32) -> Plane {
    let spot = Spot {
        // `0 - drop`, not `-drop`: a drop of 0 keeps a positive zero.
        pitch: 0.0 - drop,
        ..CENTRE
    };
    let pin = [CANVAS.0 as f32 * 0.5, CANVAS.1 as f32 * 0.5];
    spot_plane(frames, spot, pin, distance, size)
}

/// **The centre's height said once a flight** (round nine): the drop, what
/// chose it, and the first eye's field it was measured against.
fn announce_centre(resolved: &crate::vr_hud_place::Resolved, drop: f32, eyes: &[View]) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let Some(eye) = eyes.first() else {
        return;
    };
    ONCE.call_once(|| {
        let t = eye.lens.tangents();
        let chosen = match resolved.placement.centre_drop {
            None => "the eyes' own middle, the default".to_owned(),
            Some(d) => format!("the setting's {d}"),
        };
        println!(
            "vr: the status HUD's centre stands {drop:.1} degrees under the head's axis ({chosen}{}): the first eye's field {:.1} up and {:.1} down, {:.1} left and {:.1} right ({}, lens, axis or degrees)",
            if resolved.centre_lever { ", a lever" } else { "" },
            t.up.atan().to_degrees(),
            -t.down.atan().to_degrees(),
            -t.left.atan().to_degrees(),
            t.right.atan().to_degrees(),
            crate::vr_hud_place::CENTRE_DROP_ENV,
        );
    });
}

/// **The side panels' inner edges**, degrees from the view axis: 2.5
/// outside the centre's brackets, which stand about 11 degrees either side
/// at the default width. The weapons table's pin is its top left, so it
/// starts there and runs out to the right, about 16 degrees wide; the lance
/// list's pin is its top left too, so it is pinned its usual width (about
/// 13 degrees with a pilot's name) further out, to end near 14.5 on the
/// left. Both stay inside 30 degrees of the axis.
const SIDE_INNER: f32 = 13.5;
const LANCE_OUTER: f32 = 27.5;

const HELMET: Table = Table {
    // **Upright, 14 degrees above the axis**: over the boxes on the
    // brackets (about 8.5 up), a third lower than the single plane's 21.
    compass: Spot {
        lock: Lock::Upright,
        yaw: 0.0,
        pitch: 14.0,
    },
    // Their tops 1 degree over the axis, so the rows lie across it: read
    // with a sideways glance, not an upward one.
    weapons: Spot {
        lock: Lock::Head,
        yaw: SIDE_INNER,
        pitch: 1.0,
    },
    lance: Spot {
        lock: Lock::Head,
        yaw: -LANCE_OUTER,
        pitch: 1.0,
    },
    centre: CENTRE,
};

const HORIZON: Table = Table {
    compass: Spot {
        lock: Lock::Horizon,
        yaw: 0.0,
        pitch: 12.0,
    },
    // Their tops 2 degrees under the horizon: where a seated pilot's gaze
    // rests, above the coaming (15 down on the Catapult).
    weapons: Spot {
        lock: Lock::Horizon,
        yaw: SIDE_INNER,
        pitch: -2.0,
    },
    lance: Spot {
        lock: Lock::Horizon,
        yaw: -LANCE_OUTER,
        pitch: -2.0,
    },
    centre: CENTRE,
};

// The pilot's table (B5's: the compass in the cockpit 12 degrees over the
// reticle's rest, the side panels at the horizon layout's spots) is since
// B7 the owner's placement's ([`Layout::table`]). N20's cockpit table (the
// horizon layout's side panels fixed in the cockpit, the compass on the
// horizon) is since B8 the owner's placement fixed in the cockpit
// ([`fixed_in_cockpit`]).

/// **The axes each lock stands in this frame**, from the head (the drawn
/// eyes' middle, `vr_hud_place::head_frame`) and the cockpit's frame.
#[derive(Debug, Clone, Copy)]
pub struct Frames {
    pub head: Frame,
    pub cockpit: Frame,
}

/// Right, up, ahead of a frame, orthonormal.
fn axes(frame: Frame) -> [Vec3; 3] {
    let ahead = frame.forward.normalised();
    let right = ahead.cross(frame.up).normalised();
    let up = right.cross(ahead);
    [right, up, ahead]
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn scale(a: Vec3, k: f32) -> Vec3 {
    Vec3::new(a.x * k, a.y * k, a.z * k)
}

impl Frames {
    /// The lock's frame: its forward, its up, and the eye it is placed
    /// about (the head's middle, or the cockpit's eye for the cockpit).
    #[must_use]
    pub fn of(&self, lock: Lock) -> Frame {
        let vertical = self.cockpit.up.normalised();
        let [head_right, head_up, ahead] = axes(self.head);
        match lock {
            Lock::Head => Frame {
                forward: ahead,
                up: head_up,
                offset: self.head.offset,
            },
            Lock::Upright => {
                // The roll taken out: right level, up in the plane of the
                // forward and the vertical. Looking straight up or down the
                // head's own right stands in.
                let level = ahead.cross(vertical);
                let right = if level.length() > 1e-3 {
                    level.normalised()
                } else {
                    head_right
                };
                Frame {
                    forward: ahead,
                    up: right.cross(ahead).normalised(),
                    offset: self.head.offset,
                }
            }
            Lock::Horizon => {
                // The heading only: the forward laid flat; looking straight
                // up or down, the head's up laid flat shows the heading.
                let flat = |v: Vec3| v.minus(scale(vertical, v.dot(vertical)));
                let forward = if flat(ahead).length() > 1e-3 {
                    flat(ahead).normalised()
                } else {
                    flat(head_up).normalised()
                };
                Frame {
                    forward,
                    up: vertical,
                    offset: self.head.offset,
                }
            }
            Lock::Cockpit => Frame {
                forward: self.cockpit.forward.normalised(),
                up: vertical,
                offset: self.cockpit.offset,
            },
        }
    }
}

/// **The direction of `spot` and its plane's up**, in the world's axes:
/// the lock's forward turned `yaw` right about its up, then `pitch` up, and
/// that up pitched with it, so the plane faces the eye along it.
#[must_use]
pub fn direction(frames: &Frames, spot: Spot) -> (Vec3, Vec3, Vec3) {
    let frame = frames.of(spot.lock);
    let [right, up, ahead] = axes(frame);
    let (sy, cy) = spot.yaw.to_radians().sin_cos();
    let (sp, cp) = spot.pitch.to_radians().sin_cos();
    let level = add(scale(ahead, cy), scale(right, sy));
    let toward = add(scale(level, cp), scale(up, sp));
    let plane_up = add(scale(up, cp), scale(level, -sp));
    (toward, plane_up, frame.offset)
}

/// **An element's plane**: [`Plane::with_field`] at the placement's
/// distance and width along the spot's direction, shifted in its own plane
/// so the canvas point `pin`, not the canvas's middle, lands on that
/// direction.
#[must_use]
pub fn spot_plane(frames: &Frames, spot: Spot, pin: [f32; 2], distance: f32, size: f32) -> Plane {
    let (toward, up, offset) = direction(frames, spot);
    let mut plane = Plane::with_field(
        Frame {
            forward: toward,
            up,
            offset,
        },
        CANVAS,
        distance,
        size,
    );
    let (dx, dy) = (
        CANVAS.0 as f32 * 0.5 - pin[0],
        CANVAS.1 as f32 * 0.5 - pin[1],
    );
    plane.origin = add(
        plane.origin,
        add(scale(plane.right, dx), scale(plane.down, dy)),
    );
    plane
}

/// The elements a layout places on planes of their own.
pub const PLACED: [Element; 3] = [Element::Compass, Element::Weapons, Element::Lance];

/// **The Quiet cockpit's cards** (B7): the target's, the own Mech's and the
/// console, on planes of their own under the owner's placement; with the
/// centre in every other layout.
pub const CARDS: [Element; 3] = [Element::Target, Element::Own, Element::Console];

/// **The cards' planes** (B7), as [`Planes`] holds the placed elements'
/// (each pinned at `enhanced_hud::vr_pivot`'s point for it).
pub struct Cards {
    pub planes: [Plane; 3],
    pub riding: [bool; 3],
}

/// **A frame's planes**: the centre's, and each placed element's.
pub struct Planes {
    pub layout: Layout,
    pub centre: Plane,
    pub placed: [Plane; 3],
    /// Each placed element's pin on the canvas.
    pub pins: [[f32; 2]; 3],
    /// **Which placed elements ride the cockpit** (B6): those fixed in it
    /// ([`Lock::Cockpit`]), placed about the interior's own move and drawn
    /// through each eye's cockpit pass, as the interior is.
    pub riding: [bool; 3],
    /// **The cards' own planes** (B7), under the owner's placement; `None`
    /// where they go with the centre.
    pub cards: Option<Cards>,
}

impl Planes {
    /// The plane `element` is drawn on.
    #[cfg(test)]
    #[must_use]
    pub fn of(&self, element: Element) -> &Plane {
        if let (Some(cards), Some(k)) = (&self.cards, CARDS.iter().position(|e| *e == element)) {
            return &cards.planes[k];
        }
        PLACED
            .iter()
            .position(|e| *e == element)
            .map_or(&self.centre, |k| &self.placed[k])
    }
}

/// **Each panel's plane under the owner's placement** (B7): at its spot (as
/// `at` scales it for the width), `distance` times its own over the
/// placement's 10 m, `size` times its own, pinned by `pin` and leaned by
/// `lean` (the placement's own under [`crate::vr_hud_place::lean::Rule::Owner`],
/// read from the desktop's fitted plane under the controls).
fn placed_plane(
    frames: &Frames,
    spot: Spot,
    pin: [f32; 2],
    (distance, size): (f32, f32),
    panel: Option<&crate::vr_hud_place::placement::Panel>,
    lean: Option<crate::vr_hud_place::lean::Lean>,
) -> Plane {
    let (distance, size) = panel.map_or((distance, size), |p| {
        (
            distance * p.distance_m / crate::vr_hud_place::placement::PLACED_AT_METRES,
            size * p.size,
        )
    });
    let plane = spot_plane(frames, spot, pin, distance, size);
    match lean {
        Some(by) => crate::vr_hud_place::lean::leaned(&plane, pin, by),
        None => plane,
    }
}

/// **This frame's planes for `layout`**, its elements pinned as `places`
/// (the cockpit's mode's) puts them, the compass `compass` degrees up where
/// the layout takes the setting ([`Layout::raises_compass`], B6); `None`
/// for the single plane.
///
/// The tables' angles are for the default width
/// ([`crate::vr_hud_place::DEFAULT_SIZE_DEGREES`]). At another width each
/// spot's yaw and pitch scale as the single plane's points would (their
/// tangents by the widths' half-angle tangents), so a wider HUD grows as a
/// whole and its panels keep clear of the centre's brackets.
///
/// **Under the owner's placement** (B7, the pilot's layout) each element
/// takes its own distance, size and lean from it ([`placed_plane`]), the
/// weapons table is Quiet's whatever the mode ([`quiet_weapons`]), and the
/// Quiet cockpit's cards stand on planes of their own ([`Planes::cards`]).
#[must_use]
pub fn planes(
    layout: Layout,
    frames: &Frames,
    places: Places,
    distance: f32,
    size: f32,
    compass: f32,
) -> Option<Planes> {
    use crate::vr_hud_place::lean::Rule;
    let mut table = layout.table()?;
    if layout.raises_compass() {
        table.compass.pitch = compass;
    }
    let placement = layout.placement();
    let places = if placement.is_some() {
        quiet_weapons(places)
    } else {
        places
    };
    let centre_pin = [CANVAS.0 as f32 * 0.5, CANVAS.1 as f32 * 0.5];
    let pins = PLACED.map(|e| crate::enhanced_hud::vr_pivot(CANVAS, e, places));
    let k = scaled(size);
    let at = |s: Spot| Spot {
        yaw: (s.yaw.to_radians().tan() * k).atan().to_degrees(),
        pitch: (s.pitch.to_radians().tan() * k).atan().to_degrees(),
        ..s
    };
    // **The side panels leaned** (B5): each plane, placed facing the eye,
    // turned about its pin by the lean the desktop's fitted plane has, read
    // for where this layout pins it (B6, `vr_hud_place::lean::Rule`); under
    // the owner's placement and rule, the placement's own lean (B7).
    let rule = crate::vr_hud_place::lean::rule();
    let lean_of = |element: Element, s: Spot| match (rule, placement) {
        (Rule::Owner, Some(p)) => p.panel(element).and_then(|p| p.lean),
        _ => rule.lean(element, places, s.yaw, s.pitch),
    };
    let spot_of = |element: Element| match placement.and_then(|p| p.panel(element).copied()) {
        // The compass's height is the table's (the setting's, B6).
        Some(p) if element != Element::Compass => at(p.spot()),
        _ => at(table.spot(element)),
    };
    let plane_of = |element: Element, pin: [f32; 2]| {
        let s = spot_of(element);
        placed_plane(
            frames,
            s,
            pin,
            (distance, size),
            placement.as_ref().and_then(|p| p.panel(element)),
            lean_of(element, s),
        )
    };
    let lock_of = |element: Element| {
        placement
            .and_then(|p| p.panel(element).map(|p| p.lock))
            .unwrap_or_else(|| table.spot(element).lock)
    };
    let cards = placement.map(|_| {
        let pins = CARDS.map(|e| crate::enhanced_hud::vr_pivot(CANVAS, e, places));
        Cards {
            planes: std::array::from_fn(|n| plane_of(CARDS[n], pins[n])),
            riding: CARDS.map(|e| lock_of(e) == Lock::Cockpit),
        }
    });
    let mut announced: Vec<(&str, f32, f32, Option<crate::vr_hud_place::lean::Lean>)> = Vec::new();
    for (element, name) in [
        (Element::Weapons, "weapons table"),
        (Element::Lance, "lance list"),
        (Element::Target, "target's card"),
        (Element::Own, "own Mech's card"),
        (Element::Console, "console"),
    ] {
        if placement.is_some() || PLACED.contains(&element) {
            let s = spot_of(element);
            announced.push((name, s.yaw, s.pitch, lean_of(element, s)));
        }
    }
    crate::vr_hud_place::lean::announce(rule, &announced);
    Some(Planes {
        layout,
        centre: spot_plane(frames, at(table.centre), centre_pin, distance, size),
        placed: std::array::from_fn(|n| plane_of(PLACED[n], pins[n])),
        pins,
        riding: PLACED.map(|e| lock_of(e) == Lock::Cockpit),
        cards,
    })
}

/// How much farther out a point of the single plane stands at `size`
/// degrees across than at the default width: the ratio of their half
/// angles' tangents.
#[must_use]
pub fn scaled(size: f32) -> f32 {
    let default = f32::from(crate::vr_hud_place::DEFAULT_SIZE_DEGREES);
    (size * 0.5).to_radians().tan() / (default * 0.5).to_radians().tan()
}

/// **The compass's height this frame** (B6, B7), degrees: the lever's
/// (`MERCS_VR_COMPASS_PITCH`) where it is set; else, under a placement read
/// from the lever's file, that file's; else the setting's (default 20, the
/// owner's Q6, as the approved placement has it).
#[must_use]
pub fn compass_pitch(resolved: &crate::vr_hud_place::Resolved) -> f32 {
    use crate::vr_hud_place::placement::{Source, in_force};
    if !resolved.compass_lever && resolved.layout().placement().is_some() {
        let in_force = in_force();
        if matches!(in_force.source, Source::File(_)) {
            return in_force.placement.compass.pitch;
        }
    }
    resolved.placement.compass_pitch()
}

/// **This frame's planes**, as `vr_hud::draw` asks: the layout `resolved`
/// draws (the single plane under the cockpit anchor), the head from the
/// drawn `eyes`, the cockpit's frame, and the pins as the cockpit's mode
/// places the elements. Noted for the trace and announced once a flight;
/// `None` (and nothing noted) for the single plane.
///
/// **What is fixed in the cockpit rides it** (B6): placed about `ride`, the
/// interior's own move this frame (`vr_hud::map_mfd::ride`: the footstep's
/// bounce less the jolt's shift), looking along `cockpit`'s still forward,
/// and drawn through each eye's cockpit pass ([`reproject`]), so it moves
/// with the cockpit's frame as the dash under it does.
#[must_use]
pub fn this_frame(
    resolved: &crate::vr_hud_place::Resolved,
    cockpit: Frame,
    ride: [f32; 3],
    eyes: &[View],
    places: Places,
) -> Option<Planes> {
    let layout = resolved.layout();
    let compass = compass_pitch(resolved);
    announce(layout, resolved.layout_lever, compass);
    let frames = Frames {
        head: crate::vr_hud_place::head_frame(eyes).unwrap_or(cockpit),
        cockpit: Frame {
            offset: Vec3::new(ride[0], ride[1], ride[2]),
            ..cockpit
        },
    };
    let (distance, size) = (resolved.placement.distance(), resolved.placement.size());
    // **The centre at the eyes' middle** (round nine): dropped under the
    // head's axis by the setting, the eyes' own vertical middle by default.
    let drop = crate::vr_hud_place::centre_drop_degrees(resolved.placement, eyes);
    announce_centre(resolved, drop, eyes);
    let laid = planes(layout, &frames, places, distance, size, compass).map(|mut p| {
        p.centre = centre_plane(&frames, drop, distance, size);
        p
    });
    note(laid.as_ref().map(|p| {
        let mut noted = noted(&frames, p);
        // **How far B5's placement would have stood off the cockpit** this
        // frame (B6's evidence): each riding element's pin in the first eye,
        // placed about the frame's eye and seen through the eye, against
        // where it rides now.
        let still = Frames { cockpit, ..frames };
        if let (Some(eye), Some(old)) = (
            eyes.first(),
            planes(layout, &still, places, distance, size, compass),
        ) {
            let (cockpit_eye, _) = eye.cockpit_pass(NEAR);
            for k in 0..PLACED.len() {
                if !p.riding[k] {
                    continue;
                }
                let pin = p.pins[k];
                let at = |plane: &Plane, view: &View| {
                    let h = plane.projection(view);
                    (h[6] * pin[0] + h[7] * pin[1] + h[8] > NEAR)
                        .then(|| instrument::apply(&h, pin))
                };
                if let (Some(a), Some(b)) =
                    (at(&p.placed[k], &cockpit_eye), at(&old.placed[k], eye))
                {
                    noted.placed[k].drift_px = Some((a[0] - b[0]).hypot(a[1] - b[1]));
                }
            }
        }
        noted
    }));
    laid
}

/// **The canvas reprojected element by element** into one eye: each
/// group's instances through its element's plane, everything no group
/// names through the centre's, each panel copied once per plane that uses
/// it. As `vr_hud`'s single-plane reprojection otherwise: an instance
/// crossing the eye's near plane is omitted, the rest clipped to the eye.
/// **The centre's instances are faded to `centre_shown`** (the dash
/// glance, B5: the centre alone hides; 1 leaves them as they are, 0 drops
/// them), the placed elements' never.
pub fn reproject(
    canvas: &mut Canvas<'_>,
    groups: &[VrGroup],
    planes: &Planes,
    eye: &View,
    centre_shown: f32,
) {
    let which = plane_of_each(canvas.instances.len(), groups, planes.cards.is_some());
    // A plane riding the cockpit is seen as the interior is, through the
    // eye's cockpit pass (its jolt's turn); the rest through the eye.
    let (cockpit_eye, _) = eye.cockpit_pass(NEAR);
    let cards = planes
        .cards
        .iter()
        .flat_map(|c| c.planes.iter().zip(c.riding));
    let homographies: Vec<[f32; 9]> = std::iter::once((&planes.centre, false))
        .chain(planes.placed.iter().zip(planes.riding))
        .chain(cards)
        .map(|(p, riding)| p.projection(if riding { &cockpit_eye } else { eye }))
        .collect();
    let old = std::mem::take(&mut canvas.panels);
    let mut copies = std::collections::HashMap::new();
    let r = eye.rect;
    let mut kept = Vec::with_capacity(canvas.instances.len());
    for (k, mut i) in which.into_iter().zip(canvas.instances.drain(..)) {
        if k == 0 && centre_shown < 1.0 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let alpha = (f32::from(i.colour[3]) * centre_shown.max(0.0)).round() as u8;
            if alpha == 0 {
                continue;
            }
            i.colour[3] = alpha;
        }
        let h = homographies[k];
        let q = i.quad;
        let corners = [[q[0], q[1]], [q[2], q[1]], [q[2], q[3]], [q[0], q[3]]];
        if corners
            .iter()
            .any(|p| h[6] * p[0] + h[7] * p[1] + h[8] < NEAR)
        {
            continue;
        }
        let p = corners.map(|p| instrument::apply(&h, p));
        let low = |axis: usize| p.iter().map(|p| p[axis]).fold(f32::INFINITY, f32::min);
        let high = |axis: usize| p.iter().map(|p| p[axis]).fold(f32::NEG_INFINITY, f32::max);
        i.quad = [
            low(0).floor().max(r.x as f32),
            low(1).floor().max(r.y as f32),
            high(0).ceil().min((r.x + r.width) as f32),
            high(1).ceil().min((r.y + r.height) as f32),
        ];
        if !(i.quad[0] < i.quad[2] && i.quad[1] < i.quad[3]) {
            continue;
        }
        let (panels, panel) = (&mut canvas.panels, i.panel);
        i.panel = *copies.entry((k, panel)).or_insert_with(|| {
            panels.push(Panel::from_forward(product(h, old[panel as usize].forward)));
            u32::try_from(panels.len() - 1).unwrap_or(u32::MAX)
        });
        kept.push(i);
    }
    canvas.instances = kept;
}

/// `vr_hud`'s near plane, world units.
const NEAR: f32 = 5.0;

/// `a` times `b`, row-major 3 by 3.
fn product(a: [f32; 9], b: [f32; 9]) -> [f32; 9] {
    std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum())
}

/// **Which plane each of `count` instances is drawn on**: 0 the centre's,
/// `1 + k` the `k`th of [`PLACED`], and where `cards` (B7) `4 + k` the
/// `k`th of [`CARDS`].
#[must_use]
pub fn plane_of_each(count: usize, groups: &[VrGroup], cards: bool) -> Vec<usize> {
    let mut which = vec![0; count];
    for g in groups {
        let k = PLACED
            .iter()
            .position(|e| *e == g.element)
            .map(|k| k + 1)
            .or_else(|| {
                CARDS
                    .iter()
                    .position(|e| *e == g.element)
                    .filter(|_| cards)
                    .map(|k| k + 1 + PLACED.len())
            });
        if let Some(k) = k {
            for w in which.iter_mut().take(g.end.min(count)).skip(g.start) {
                *w = k;
            }
        }
    }
    which
}

/// **Where one element's pin fell, seen from the head**: yaw right and
/// pitch up of its direction from the head's middle against the head's own
/// axes, and how far its plane's horizontal leans from level (positive its
/// right end up), degrees.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ElementNote {
    pub yaw: f32,
    pub pitch: f32,
    pub tilt: f32,
    /// **How far its plane is turned from facing the head** along the line
    /// to its pin, degrees (B5: 0 for a plane facing the eye, the panels'
    /// lean otherwise).
    pub lean: f32,
    /// **For an element riding the cockpit** (B6): how far, in the first
    /// eye's pixels, its pin stands from where B5's placement (about the
    /// frame's eye, seen through the eye) would have put it; `None` for the
    /// rest.
    pub drift_px: Option<f32>,
}

/// **A frame's layout**, for the trace and the log.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Noted {
    pub layout: Layout,
    /// The compass, the weapons table and the lance list ([`PLACED`]).
    pub placed: [ElementNote; 3],
}

/// The pin of `plane`, canvas point `pin`, in world units from the frame's
/// eye.
fn pin_point(plane: &Plane, pin: [f32; 2]) -> Vec3 {
    add(
        plane.origin,
        add(scale(plane.right, pin[0]), scale(plane.down, pin[1])),
    )
}

/// **One placed element's note**: its pin seen from `head`, and its plane's
/// lean against `vertical`.
#[must_use]
pub fn element_note(head: Frame, vertical: Vec3, plane: &Plane, pin: [f32; 2]) -> ElementNote {
    let [right, up, ahead] = axes(head);
    let d = pin_point(plane, pin).minus(head.offset).normalised();
    let level = plane.right.normalised();
    let normal = plane.right.cross(plane.down).normalised();
    ElementNote {
        yaw: d.dot(right).atan2(d.dot(ahead)).to_degrees(),
        pitch: d.dot(up).clamp(-1.0, 1.0).asin().to_degrees(),
        tilt: level
            .dot(vertical.normalised())
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees(),
        lean: normal.dot(d).abs().clamp(0.0, 1.0).acos().to_degrees(),
        drift_px: None,
    }
}

/// **The note for a drawn frame**: every placed element from the head.
#[must_use]
pub fn noted(frames: &Frames, planes: &Planes) -> Noted {
    Noted {
        layout: planes.layout,
        placed: std::array::from_fn(|k| {
            element_note(
                frames.head,
                frames.cockpit.up,
                &planes.placed[k],
                planes.pins[k],
            )
        }),
    }
}

thread_local! {
    /// The last frame's, until the trace takes it.
    static NOTED: Cell<Option<Noted>> = const { Cell::new(None) };
}

/// **Note this frame's layout** for the trace: `None` where the single
/// plane, or no status HUD, was drawn.
pub fn note(noted: Option<Noted>) {
    NOTED.with(|cell| cell.set(noted));
}

/// The frame's note, taken.
#[must_use]
pub fn take_noted() -> Option<Noted> {
    NOTED.with(Cell::take)
}

/// The log's line for the layout, once a flight.
pub fn announce(layout: Layout, lever: bool, compass: f32) {
    static ANNOUNCED: std::sync::Once = std::sync::Once::new();
    ANNOUNCED.call_once(|| {
        let places = layout.table().map_or_else(
            || "every element on N06's one plane, rolling with the head".to_owned(),
            |mut t| {
                if layout.raises_compass() {
                    t.compass.pitch = compass;
                }
                let words = |name: &str, s: Spot| {
                    format!(
                        "{name} {} at {:+.1} yaw {:+.1} pitch",
                        s.lock.word(),
                        s.yaw,
                        s.pitch
                    )
                };
                // B7: the owner's placement also places the Quiet cockpit's
                // cards, and draws one weapons table, Quiet's.
                let cards = layout.placement().map_or_else(String::new, |p| {
                    format!(
                        ", in the Quiet cockpit {}, {}, {} (the weapons table drawn as Quiet's in both modes; {})",
                        words("the target", p.target.spot()),
                        words("the own Mech", p.own.spot()),
                        words("the console", p.console.spot()),
                        crate::vr_hud_place::placement::in_force().says()
                    )
                });
                format!(
                    "{}, {}, {}, the centre {}{cards}",
                    words("the compass", t.compass),
                    words("the weapons", t.weapons),
                    words("the lance", t.lance),
                    t.centre.lock.word()
                )
            },
        );
        println!(
            "vr: the status HUD laid out as {} ({LAYOUT_ENV}{}): {places}",
            layout.word(),
            if lever { " set" } else { "" }
        );
    });
}

#[cfg(test)]
#[path = "vr_hud_layout_tests.rs"]
mod tests;
