//! **The thermal view through the cockpit's glass** (wave 5, B12; the
//! owner's note 3 of stage 7: "With thermal optics running, lets only apply
//! the thermal optics filter to anything visible through the cockpit glass,
//! not the rest of the cockpit, it can add a slight orange glow
//! (proportionate to what's visible through the glass) to the cockpit as
//! ambiance, however", and of Classic: "Agreed, Enhanced only").
//!
//! **What the thermal view is.** The original's `INFRARED` key (`l`, the
//! computer's *Light amplification*; `0x100272F7` through `0x1001F733`) fades
//! the display palette to slot 12 and holds it
//! (`mercs_app::palette_flash::PaletteState::set_light_amplification`). Its
//! display recolours the whole eight-bit picture; this client composes in
//! true colour and reads each pixel back to its nearest base entry through
//! the palette on display, **one full-screen pass over the whole frame**
//! after the world's passes and before the HUD (`compose_tail`,
//! `Device::remap`), the cockpit with it, desktop and headset alike.
//!
//! **What changes** under `Presentation::thermal` = `Thermal::Glass`
//! (Enhanced's column; `RULE` version 41, a placeholder): while the light
//! amplification holds or fades back, and the remade cockpit's interior is
//! drawn this frame, the read-back falls on the world alone, the world seen
//! through the glass, and the interior keeps its own colours, lit by a glow
//! in proportion to what the glass shows (`hardware::thermal_glass`,
//! `Device::remap_through_glass`). A palette flash with the view off (a
//! weapon's impact, the nuke) stays the whole picture's, as does every frame
//! with no interior (the chase view, the archive's cockpit, Classic).
//!
//! Levers: [`LEVER`] `whole` or `glass` over the flight's presentation, and
//! [`GLOW_LEVER`] the glow's strength ([`DEFAULT_GLOW`]). Presentation only:
//! nothing simulated reads a drawn pixel.

use mercs_campaign::ruleset::Thermal;
use mercs_render::device::Device;
use mercs_render::palette::{DisplayPalette, GlassRemap, PaletteRemap};

/// `MERCS_THERMAL=whole|glass`: where the thermal view's filter falls, over
/// the flight's presentation.
pub const LEVER: &str = "MERCS_THERMAL";

/// `MERCS_THERMAL_GLOW=<strength>`: the interior's glow, `0` none, held
/// within [`GLOW_BOUNDS`]; [`DEFAULT_GLOW`] unset.
pub const GLOW_LEVER: &str = "MERCS_THERMAL_GLOW";

/// **The glow's strength by default**: the share of the recoloured world's
/// mean colour (over the whole frame, so the glass's share of the view
/// weighs it) added to each interior pixel, in proportion to its own colour
/// and [`GlassRemap::FLOOR`]. **1.5, the owner's** (his Q12 of stage 8:
/// "lets set ThermalGlow to 1.5. I tested a few different settings and
/// liked that the most."; B13, ADR 0071); B12 built 0.6, from two proposed
/// strengths' renders. Enhanced's alone: Classic's whole picture has none.
pub const DEFAULT_GLOW: f32 = 1.5;

/// The glow's lever is held within these.
pub const GLOW_BOUNDS: (f32, f32) = (0.0, 4.0);

/// The depth under which a pixel is the cockpit's: the cockpit pass's slice
/// of the range (`COCKPIT_DEPTH_RANGE` in the client), which the interior's
/// opaque faces write and its glass does not.
pub const COCKPIT_DEPTH: f32 = 0.01;

/// The lever's word: `whole` (or `classic`, `original`, `off`) the
/// original's whole picture, `glass` (or `on`, `enhanced`) through the glass.
#[must_use]
pub fn lever_thermal(word: &str) -> Option<Thermal> {
    match word.trim().to_ascii_lowercase().as_str() {
        "whole" | "classic" | "original" | "off" => Some(Thermal::Whole),
        "glass" | "on" | "enhanced" => Some(Thermal::Glass),
        _ => None,
    }
}

/// The glow's lever read: unset or empty the default; `Err` says why a word
/// does not read (the default then stands).
pub fn glow_of(word: Option<&str>) -> Result<f32, String> {
    let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return Ok(DEFAULT_GLOW);
    };
    word.parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(GLOW_BOUNDS.0, GLOW_BOUNDS.1))
        .ok_or_else(|| {
            format!("thermal: {GLOW_LEVER}={word} is not a strength; the glow is {DEFAULT_GLOW}")
        })
}

crate::flight_switch::flight_switch! {
    /// The flight's presentation's thermal view, set as its mission is
    /// built. A flight's switch (`flight_switch`).
    static CAREER_THERMAL: Thermal = Thermal::Whole;
}

crate::flight_switch::flight_switch! {
    /// The glow's strength, read with the flight's setting.
    static GLOW: f32 = DEFAULT_GLOW;
}

/// **Set as a flight's mission is built**, from its resolved presentation
/// (which holds [`LEVER`] already) and whether its look is Classic's, and
/// said once.
pub fn set_career(thermal: Thermal, classic_look: bool) {
    CAREER_THERMAL.set(thermal);
    CAREER_SMOOTH.set(!classic_look);
    println!(
        "thermal: the light view reads the picture back {} ({READ_LEVER}=smooth|nearest)",
        if smooth_read() {
            "smoothly, by luminance through the light amplification's table, between its cells (Enhanced's)"
        } else {
            "by the nearest palette entry (Classic's)"
        }
    );
    let word = std::env::var(GLOW_LEVER).ok();
    let glow = glow_of(word.as_deref()).unwrap_or_else(|warning| {
        eprintln!("{warning}");
        DEFAULT_GLOW
    });
    GLOW.set(glow);
    match chosen() {
        Thermal::Glass => println!(
            "thermal: the light amplification falls on the world through the remade cockpit's glass, the interior glowing at {glow:.2} (Enhanced; {LEVER}=whole for the original's whole picture; {GLOW_LEVER}{})",
            if word.is_some() { " set" } else { " unset" }
        ),
        Thermal::Whole => println!(
            "thermal: the light amplification over the whole picture, as the original's display (Classic; {LEVER}=glass through the remade cockpit's glass)"
        ),
    }
}

/// **The flight's thermal view**: [`LEVER`] where it is set (a replay takes
/// today's), unless the flight's ruleset already holds it (a restart,
/// `preset_restart::lever`); otherwise the flight's presentation.
#[must_use]
pub fn chosen() -> Thermal {
    crate::preset_restart::lever(LEVER)
        .and_then(|word| lever_thermal(&word))
        .unwrap_or_else(|| CAREER_THERMAL.get())
}

/// What a frame's read-back is, from the flight's view and the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReadBack {
    /// The whole picture, as the original's display.
    Whole,
    /// The world through the glass alone, the interior glowing.
    Glass(GlassRemap),
}

/// **Which read-back a frame takes**: through the glass where the flight's
/// view is [`Thermal::Glass`], the light amplification holds or fades back
/// (`light_view`), the remade interior is drawn (`interior`) and the device
/// can keep the cockpit's pixels; the whole picture otherwise.
#[must_use]
pub fn read_back(thermal: Thermal, light_view: bool, interior: bool, device_can: bool) -> ReadBack {
    if thermal == Thermal::Glass && light_view && interior && device_can {
        ReadBack::Glass(GlassRemap {
            cockpit_depth: COCKPIT_DEPTH,
            glow: GLOW.get(),
        })
    } else {
        ReadBack::Whole
    }
}

/// **The frame's read-back**, `compose_tail`'s: [`read_back`] for this
/// frame, drawn.
pub fn remap(
    device: &mut dyn Device,
    remap: &PaletteRemap,
    display: &DisplayPalette,
    light_view: bool,
    interior: bool,
) {
    match read_back(
        chosen(),
        light_view,
        interior,
        device.remaps_through_glass(),
    ) {
        ReadBack::Glass(glass) => device.remap_through_glass(remap, display, &glass),
        ReadBack::Whole => device.remap(remap, display),
    }
}

/// `MERCS_THERMAL_READ=smooth|nearest`: **how the light view reads the
/// picture back** (the owner's note on checklist 17, 2026-11-12: "Night
/// time fog looks strange in thermal optics mode"; ADR 0197). `nearest`
/// recolours each pixel by the palette entry it lands nearest, which breaks
/// a night's soft gradients (the sky's clouds, the lit ground, the night
/// mist's banks) into rings, since the light amplification's table is no
/// function of brightness; `smooth` recolours by luminance through one ramp
/// of that table (`PaletteRemap::smoothed_toward`), read between the
/// table's cells, fading in from the frame. **Smooth is Enhanced's**, and
/// Classic's look keeps the nearest read-back (the owner, checklist 19,
/// 2026-11-13: "Smooth as enhanced's default. Agreed."); the lever decides
/// for either. The light view alone (a flash's read-back is untouched), the
/// hardware device alone.
pub const READ_LEVER: &str = "MERCS_THERMAL_READ";

crate::flight_switch::flight_switch! {
    /// Whether the flight's look reads the light view back smoothly: not
    /// under Classic's. Set as its mission is built. A flight's switch.
    static CAREER_SMOOTH: bool = true;
}

/// What a [`READ_LEVER`] word asks: `Some(true)` for `smooth`,
/// `Some(false)` for `nearest` (or `classic`, `off`), `None` otherwise.
fn lever_smooth(word: Option<&str>) -> Option<bool> {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("smooth" | "on") => Some(true),
        Some("nearest" | "classic" | "off") => Some(false),
        _ => None,
    }
}

/// **Whether the light view's read-back is the smoothed one**: the lever
/// where it names one, else the flight's look's.
#[must_use]
pub fn smooth_read() -> bool {
    lever_smooth(std::env::var(READ_LEVER).ok().as_deref()).unwrap_or_else(|| CAREER_SMOOTH.get())
}

/// `MERCS_THERMAL_AT=<tick>`, **a test hook, not a setting**: the
/// light amplification's key pressed once, at the first palette frame whose
/// simulation tick has reached it, in the window's flight or the self-test
/// alike (`Client::frame_palette`), so a frame sequence shows the view off,
/// toggled on and held.
pub const HOOK_LEVER: &str = "MERCS_THERMAL_AT";

static HOOK_FIRED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The hook's tick, read once.
fn hook_tick() -> Option<i32> {
    static TICK: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    *TICK.get_or_init(|| {
        std::env::var(HOOK_LEVER)
            .ok()
            .and_then(|v| v.trim().parse::<i32>().ok())
    })
}

/// **Whether the hook presses the key now**: once, at the first call whose
/// `tick` has reached the hook's; said when it does.
pub fn hook_due(tick: i32) -> bool {
    hook_fires(hook_tick(), tick, &HOOK_FIRED)
}

fn hook_fires(at: Option<i32>, tick: i32, fired: &std::sync::atomic::AtomicBool) -> bool {
    let due =
        at.is_some_and(|at| tick >= at) && !fired.swap(true, std::sync::atomic::Ordering::Relaxed);
    if due {
        println!("thermal: {HOOK_LEVER} presses the light amplification's key at tick {tick}");
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The read-back's lever** (ADR 0197): `smooth` and `nearest` decide
    /// either way, anything else leaves the flight's look to decide
    /// (Enhanced smooth, Classic nearest; the owner, checklist 19).
    #[test]
    fn the_read_backs_lever_names_either_way() {
        assert_eq!(lever_smooth(Some("smooth")), Some(true));
        assert_eq!(lever_smooth(Some(" SMOOTH ")), Some(true));
        assert_eq!(lever_smooth(Some("nearest")), Some(false));
        assert_eq!(lever_smooth(Some("classic")), Some(false));
        assert_eq!(lever_smooth(Some("")), None);
        assert_eq!(lever_smooth(None), None);
        // With no lever, the flight's look decides.
        CAREER_SMOOTH.set(true);
        assert!(lever_smooth(None).unwrap_or_else(|| CAREER_SMOOTH.get()));
        CAREER_SMOOTH.set(false);
        assert!(!lever_smooth(None).unwrap_or_else(|| CAREER_SMOOTH.get()));
        CAREER_SMOOTH.set(true);
    }

    /// The lever's words, the glow's, and **which frames take the glass**:
    /// only the light amplification's, with the interior drawn, on a device
    /// that can, under the glass setting.
    #[test]
    fn the_glass_takes_the_light_amplification_under_the_interior_only() {
        assert_eq!(lever_thermal(" Glass "), Some(Thermal::Glass));
        assert_eq!(lever_thermal("on"), Some(Thermal::Glass));
        assert_eq!(lever_thermal("classic"), Some(Thermal::Whole));
        assert_eq!(lever_thermal("off"), Some(Thermal::Whole));
        assert_eq!(lever_thermal("thermal"), None);
        // The owner's 1.5 (his Q12 of stage 8), inside the lever's bounds.
        assert_eq!(DEFAULT_GLOW, 1.5);
        assert!((GLOW_BOUNDS.0..=GLOW_BOUNDS.1).contains(&DEFAULT_GLOW));
        assert_eq!(glow_of(None), Ok(DEFAULT_GLOW));
        assert_eq!(glow_of(Some("")), Ok(DEFAULT_GLOW));
        assert_eq!(glow_of(Some(" 1.5 ")), Ok(1.5));
        assert_eq!(glow_of(Some("9")), Ok(GLOW_BOUNDS.1));
        assert_eq!(glow_of(Some("-1")), Ok(GLOW_BOUNDS.0));
        assert!(glow_of(Some("bright")).is_err());
        GLOW.set(0.7);
        let glass = ReadBack::Glass(GlassRemap {
            cockpit_depth: COCKPIT_DEPTH,
            glow: 0.7,
        });
        assert_eq!(read_back(Thermal::Glass, true, true, true), glass);
        for (thermal, light_view, interior, can) in [
            (Thermal::Whole, true, true, true),
            (Thermal::Glass, false, true, true),
            (Thermal::Glass, true, false, true),
            (Thermal::Glass, true, true, false),
        ] {
            assert_eq!(
                read_back(thermal, light_view, interior, can),
                ReadBack::Whole,
                "{thermal:?} {light_view} {interior} {can}"
            );
        }
        GLOW.set(DEFAULT_GLOW);
        // The columns: the original's under Classic, the glass under
        // Enhanced (the owner: "Agreed, Enhanced only").
        use mercs_campaign::ruleset::Presentation;
        assert_eq!(Presentation::CLASSIC.thermal, Thermal::Whole);
        assert_eq!(Presentation::ENHANCED.thermal, Thermal::Glass);
    }

    /// The test hook presses once, at the first tick past its own; never
    /// without one.
    #[test]
    fn the_hook_presses_once_at_its_tick() {
        let fired = std::sync::atomic::AtomicBool::new(false);
        assert!(!hook_fires(Some(181), 180, &fired));
        assert!(hook_fires(Some(181), 183, &fired));
        assert!(!hook_fires(Some(181), 200, &fired), "once");
        let never = std::sync::atomic::AtomicBool::new(false);
        assert!(!hook_fires(None, 10_000, &never));
    }
}
