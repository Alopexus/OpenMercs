//! **The target's box, its lock and the lead marker sized by angle in a
//! headset** (B8; the owner's Q20 of stage 3, 2026-10-16: "target square
//! overlays are a bit too large in VR currently, we can probably reduce them
//! quite a bit for headset view, scaled correctly for what they should more
//! sensibly be when viewed through the VR lenses").
//!
//! **What sized them.** In each eye `vr_hud::draw` projects the target
//! (`Client::target_screen` through the eye's own lens: the box's half-size
//! is the original's extent over depth, `target_anchor`, so it is already
//! the right angle) and draws the Enhanced HUD's box, its name, armour and
//! range, the lock's ring or diamond and the lead marker with
//! `enhanced_hud::draw_spatial`, whose pen scaled every stroke, margin and
//! clamp by the eye's height over the desktop's 1,080 lines. The box's
//! corners are held between 22 and 60 of those pixels. A desktop line is
//! the unzoomed 60-degree view's: 935 pixels a radian at the frame's middle.
//! A headset's 2,364 lines span about 109 degrees on the owner's Steam
//! Frame (his trace's tangents: 818 pixels a radian), so that pen was 2.19,
//! and every mark drew **2.5 times the desktop's angle** (2.1 on the
//! stand-in's 100-degree eye, 992 pixels a radian): the brackets' 22-pixel
//! floor 3.4 degrees off the target's middle against the desktop's 1.35.
//! At 100 m a light Mech's own extent (sig2's Kitfox, 3.4 degrees) barely
//! passed that floor. The scene-depth aim mark `vr_hud` draws over the
//! reticle in each eye (four strokes, 9 to 22 of those pixels out) took the
//! same pen, 1.4 to 3.4 degrees, and since B8 takes this one too, so it
//! keeps the desktop's proportion to the box.
//!
//! **The rule** ([`Scale`]): the pen is the eye's own pixels a radian (from
//! its lens's tangents and its height) times the angle wanted, so a mark
//! subtends the same angle whatever the headset. **The default,
//! [`Scale::Hud`], is the head HUD's own scale**: one pixel of the box's
//! drawing subtends what one pixel of the status HUD's canvas does at the
//! HUD's width (1,280 pixels over 55 degrees by default, the layout the
//! owner flew and approved), so the box's name reads at the size of the
//! HUD's own words and its corners keep the desktop's proportions to them:
//! 0.76 of the desktop's angle at 55 degrees, a third of what it was.
//! [`Scale::Desktop`] takes a multiple of the desktop's angle (1, the
//! desktop's own, or the lever's number), and [`Scale::Eye`] is the eye's
//! height over 1,080 lines, as before: the control. The lever is
//! [`SCALE_ENV`] (`hud`, `desktop`, `eye` or a number), and the review
//! launcher's `-VrTargetBoxScale`.
//!
//! **Not changed**: the box's own half-size (the original's angle, in each
//! eye's pixels), the desktop (it never calls this) and the status HUD's
//! planes. Presentation only: nothing here reaches the simulation, a replay
//! or the desktop's frame.

use std::sync::OnceLock;

use crate::views::View;

/// `hud` (the default), `desktop`, `eye`, or a number (times the desktop's
/// angle): how large the target's box, its lock and the lead marker draw in
/// a headset's eye.
pub const SCALE_ENV: &str = "MERCS_VR_TARGET_BOX_SCALE";

/// The numbers [`SCALE_ENV`] takes, times the desktop's angle.
pub const SCALE_BOUNDS: (f32, f32) = (0.25, 4.0);

/// **The desktop's pixels a radian** at the middle of its frame, the scale
/// its HUD is drawn for: 540 lines over the tangent of half its unzoomed
/// 60-degree view (`FOV_Y_RADIANS`), the field of view's default: a
/// headset's marks keep this scale whatever the Graphics page's field
/// (ADR 0153), since the headset sets its own.
#[must_use]
pub fn desktop_focal() -> f32 {
    540.0 / 30f32.to_radians().tan()
}

/// **The status HUD canvas's pixels a radian** on its plane, `degrees`
/// across: [`crate::vr_hud::CANVAS`]'s width over twice the tangent of half
/// the width.
#[must_use]
pub fn hud_focal(degrees: f32) -> f32 {
    crate::vr_hud::CANVAS.0 as f32 * 0.5 / (degrees * 0.5).to_radians().tan()
}

/// **How the target's marks are sized in a headset's eye.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scale {
    /// **The head HUD's own scale** (the default): a pixel of the marks
    /// subtends what a pixel of the status HUD's canvas does at its width.
    Hud,
    /// **This multiple of the desktop's angle**: 1 draws each mark at the
    /// angle the desktop's 60-degree view gives it.
    Desktop(f32),
    /// **The eye's height over 1,080 lines**, as before B8: the control.
    Eye,
}

impl Scale {
    /// The lever's word for it, for the log and a review's names.
    #[must_use]
    pub fn word(self) -> String {
        match self {
            Self::Hud => "hud".to_owned(),
            Self::Desktop(1.0) => "desktop".to_owned(),
            Self::Desktop(k) => format!("{k}"),
            Self::Eye => "eye".to_owned(),
        }
    }

    /// **The rule from the lever's word**: unset or empty the default;
    /// `Err` says why a word does not read (the default then stands).
    pub fn parse(word: Option<&str>) -> Result<Self, String> {
        let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
            return Ok(Self::Hud);
        };
        match word.to_ascii_lowercase().as_str() {
            "hud" | "on" | "angle" => Ok(Self::Hud),
            "desktop" => Ok(Self::Desktop(1.0)),
            "eye" | "off" | "before" | "height" => Ok(Self::Eye),
            number => match number.parse::<f32>() {
                Ok(k) if k.is_finite() && (SCALE_BOUNDS.0..=SCALE_BOUNDS.1).contains(&k) => {
                    Ok(Self::Desktop(k))
                }
                _ => Err(format!(
                    "vr: {SCALE_ENV}={word} is not hud, desktop, eye or a number from {} to {}; the target's marks draw at the head HUD's scale",
                    SCALE_BOUNDS.0, SCALE_BOUNDS.1
                )),
            },
        }
    }

    /// **The pen's scale** for an eye `height` pixels tall whose lens spans
    /// `span` in tangents top to bottom (`up - down`), the status HUD
    /// `hud_degrees` across: what multiplies the desktop's 1,080-line sizes.
    #[must_use]
    pub fn pen(self, height: u32, span: f32, hud_degrees: f32) -> f32 {
        let focal = height as f32 / span.max(1e-3);
        match self {
            Self::Hud => focal / hud_focal(hud_degrees),
            Self::Desktop(k) => k * focal / desktop_focal(),
            Self::Eye => height as f32 / 1080.0,
        }
    }

    /// **What it is in the desktop's angles**: the pen over the one that
    /// draws a mark at the desktop's angle in the same eye.
    #[must_use]
    pub fn of_desktop(self, height: u32, span: f32, hud_degrees: f32) -> f32 {
        self.pen(height, span, hud_degrees) / Self::Desktop(1.0).pen(height, span, hud_degrees)
    }
}

/// **The rule this flight takes**: the lever's, read once, a word that does
/// not read said and the default kept; a review's override first.
#[must_use]
pub fn scale() -> Scale {
    #[cfg(test)]
    if let Some(forced) = FORCED.with(std::cell::Cell::get) {
        return forced;
    }
    if let Some(forced) = *OVERRIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
    {
        return forced;
    }
    static SCALE: OnceLock<Scale> = OnceLock::new();
    *SCALE.get_or_init(|| {
        Scale::parse(std::env::var(SCALE_ENV).ok().as_deref()).unwrap_or_else(|warning| {
            println!("{warning}");
            Scale::Hud
        })
    })
}

/// A review's override of the rule (`--probe vr-box-review`), over the lever.
static OVERRIDE: std::sync::Mutex<Option<Scale>> = std::sync::Mutex::new(None);

/// **Draw the target's marks by `scale`** until set again; `None` hands it
/// back to the lever. For a review only.
pub fn set_override(scale: Option<Scale>) {
    *OVERRIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = scale;
}

#[cfg(test)]
thread_local! {
    static FORCED: std::cell::Cell<Option<Scale>> = const { std::cell::Cell::new(None) };
}

/// **This rule on this thread**, whatever the lever says; `None` hands it
/// back.
#[cfg(test)]
pub fn force(scale: Option<Scale>) {
    FORCED.with(|cell| cell.set(scale));
}

/// **The pen for `eye`** under the flight's rule, the status HUD
/// `hud_degrees` across; said once a flight.
#[must_use]
pub fn pen_for(eye: &View, hud_degrees: f32) -> f32 {
    let t = eye.lens.tangents();
    let height = eye.size().1;
    let span = t.up - t.down;
    let rule = scale();
    announce(rule, height, span, hud_degrees);
    rule.pen(height, span, hud_degrees)
}

/// The brackets' clamp, desktop pixels at 1,080 lines (`enhanced_hud`'s
/// `target_box`): its corners stand between these off the target's middle.
pub const BRACKETS_PX: (f32, f32) = (22.0, 60.0);

/// The log's line, once a flight.
fn announce(rule: Scale, height: u32, span: f32, hud_degrees: f32) {
    static ANNOUNCED: std::sync::Once = std::sync::Once::new();
    ANNOUNCED.call_once(|| {
        let pen = rule.pen(height, span, hud_degrees);
        let focal = height as f32 / span.max(1e-3);
        let degrees = |px: f32| (px * pen / focal).atan().to_degrees();
        println!(
            "vr: the target's box, its lock, the lead marker and the aim mark drawn at {:.2} of the desktop's angle ({}; a pen of {pen:.3} in a {height}-line eye of {:.0} pixels a radian), the box's corners {:.2} to {:.2} degrees off its middle against the desktop's {:.2} to {:.2} ({SCALE_ENV})",
            rule.of_desktop(height, span, hud_degrees),
            match rule {
                Scale::Hud => format!("the head HUD's scale at {hud_degrees} degrees"),
                Scale::Desktop(1.0) => "the desktop's own".to_owned(),
                Scale::Desktop(_) => "the lever's multiple of the desktop's".to_owned(),
                Scale::Eye => "the eye's height over 1,080 lines, as before".to_owned(),
            },
            focal,
            degrees(BRACKETS_PX.0),
            degrees(BRACKETS_PX.1),
            (BRACKETS_PX.0 / desktop_focal()).atan().to_degrees(),
            (BRACKETS_PX.1 / desktop_focal()).atan().to_degrees(),
        );
    });
}

#[cfg(test)]
#[path = "vr_hud_box_tests.rs"]
mod tests;
