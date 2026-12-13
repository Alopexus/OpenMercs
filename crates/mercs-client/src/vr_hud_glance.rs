//! **The dash glance, per cockpit package** (B5; the wave 4 review's Q15,
//! Q50 and Q82; ADR 0046, the B5 section).
//!
//! N15 hid the head HUD once the head pitched more than 20 degrees below
//! the cockpit's level and showed it again above 14, one pair for every
//! chassis, the yaw not read. The owner (2026-10-12): "Fade out the status
//! HUD to blank below the head pitch please, and as the head raises back
//! up, fade it back in"; the thresholds "Probably set per cockpit package
//! to be safe. A sideways glance down should count too."
//!
//! So **the gaze is measured against the dash's top edge in the direction
//! it looks** ([`DashEdge`]): for each yaw the head can face, the highest
//! pitch below the eye's level at which a line of sight from the cockpit's
//! eye first meets the package's opaque interior. Looking out through the
//! canopy the gaze is above it; looking down at the dash, the side consoles
//! or the panels beside the seat it is below. **The HUD fades out once the
//! gaze is [`HIDE_PAST_EDGE`] degrees below the edge at its yaw and back in
//! once it is within [`SHOW_ABOVE_EDGE`] of it**: N15's margins (it hid 5
//! past what it took for the dash's top and showed 1 above it), on the
//! edge as measured here.
//!
//! **Measured from the package, not stored in it**: the interior's
//! triangles about the eye (the archive's model axes, `+X` the pilot's
//! left, `+Y` up, `+Z` ahead), each cut by the vertical half-plane of a yaw
//! every [`YAW_STEP`] degrees from 90 left to 90 right. A line segment in
//! that half-plane sweeps its pitches in order, so the cut's two ends give
//! every pitch a line of sight at that yaw meets it at; the edge is the
//! highest of them below level. The glass is left out (the canopy is seen
//! through). A yaw whose line of sight just over level ([`OPEN_PITCH`])
//! meets a face has no window there (a canopy pillar, the cockpit's wall):
//! it takes the deeper edge of its nearest windowed neighbours either side,
//! so a pillar never hides the HUD sooner than the dash beside it.
//!
//! **The Catapult's**, measured from its committed package: straight ahead
//! the windscreen's lower frame at 7.0 degrees down (the large display's
//! bezel starts at about 12.5, its screen at 16.5), 9 to 10 down at 25 to
//! 40 either side, and the side consoles at 17.5 to 20 down from 45 to 80;
//! canopy pillars stand at about 70 and the cockpit's walls past 85. So it
//! hides 12 degrees down ahead and shows again above 6, and at 60 to the
//! side hides at about 24.5. N15's 15.0 for the coaming was the highest
//! vertex within 15 degrees of ahead: the windscreen's frame's are at 16.3,
//! so its long triangles crossed the window with no vertex inside it.
//!
//! **A cockpit without a package** (the archive's shell) has no interior
//! to measure: it keeps N15's pair at every yaw, [`FALLBACK_HIDE_BELOW`] and
//! [`FALLBACK_SHOW_ABOVE`] below the cockpit's level.
//!
//! Presentation only: nothing here reaches the simulation, a replay or the
//! desktop's frame.

use std::cell::RefCell;

use mercs_render::math::Vec3;

use crate::remake_cockpit::Interior;
use crate::views::View;
use crate::vr_head::Frame;

/// **How far below the dash's edge the gaze goes before the HUD fades
/// out**, degrees (N15's margin past what it took for the edge).
pub const HIDE_PAST_EDGE: f32 = 5.0;
/// **How near the edge the gaze comes back before the HUD fades in**,
/// degrees below the edge: just over it, so the HUD is back as the gaze
/// clears the dash; the 6 between the two keep a head resting at either
/// from flickering it (N15's).
pub const SHOW_ABOVE_EDGE: f32 = 1.0;
/// **A cockpit with no package**: N15's pair, below the cockpit's level at
/// every yaw (measured from the Catapult's dash ahead, as N15 read it).
pub const FALLBACK_HIDE_BELOW: f32 = crate::vr_hud_place::GLANCE_HIDE_BELOW_DEGREES;
pub const FALLBACK_SHOW_ABOVE: f32 = crate::vr_hud_place::GLANCE_SHOW_ABOVE_DEGREES;
/// The yaws the edge is measured at, degrees apart, from [`YAW_REACH`]
/// left to as far right.
pub const YAW_STEP: f32 = 2.5;
pub const YAW_REACH: f32 = 90.0;
/// A line of sight this far over level that meets a face: no window at
/// that yaw.
pub const OPEN_PITCH: f32 = 3.0;

/// **The dash's top edge at every yaw**, degrees below the eye's level,
/// from 90 left to 90 right every [`YAW_STEP`]; and which yaws were
/// windowed (the rest filled from their neighbours).
#[derive(Debug, Clone, PartialEq)]
pub struct DashEdge {
    pub below: Vec<f32>,
    pub windowed: Vec<bool>,
}

/// The number of yaws measured.
#[must_use]
pub fn columns() -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (2.0 * YAW_REACH / YAW_STEP).round() as usize + 1;
    n
}

/// The `k`th yaw, degrees, positive to the pilot's right.
#[must_use]
pub fn yaw_of(k: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let k = k as f32;
    -YAW_REACH + k * YAW_STEP
}

impl DashEdge {
    /// **Measured from triangles about the eye** (model axes: `+X` the
    /// pilot's left, `+Y` up, `+Z` ahead). `None` where no yaw has both a
    /// window and something below it.
    #[must_use]
    pub fn measure(triangles: &[[[f32; 3]; 3]]) -> Option<Self> {
        let n = columns();
        let mut below = vec![f32::NAN; n];
        let mut windowed = vec![false; n];
        for k in 0..n {
            let yaw = yaw_of(k).to_radians();
            // The yaw's direction across the ground, and the normal of its
            // vertical plane.
            let (s, c) = yaw.sin_cos();
            let ahead = [-s, 0.0, c];
            let normal = [-c, 0.0, -s];
            let mut highest = f32::NEG_INFINITY;
            let mut closed = false;
            for t in triangles {
                let Some((low, high)) = cut(t, ahead, normal) else {
                    continue;
                };
                if low <= OPEN_PITCH && high >= OPEN_PITCH {
                    closed = true;
                }
                if low < 0.0 {
                    highest = highest.max(high.min(0.0));
                }
            }
            windowed[k] = !closed;
            if highest.is_finite() {
                below[k] = -highest;
            }
        }
        // Fill the yaws with no window, or nothing below, from the nearest
        // windowed yaws either side that have an edge: the deeper of the two.
        let good: Vec<bool> = (0..n)
            .map(|k| windowed[k] && below[k].is_finite())
            .collect();
        if !good.iter().any(|g| *g) {
            return None;
        }
        let measured = below.clone();
        for k in 0..n {
            if good[k] {
                continue;
            }
            let left = (0..k).rev().find(|j| good[*j]).map(|j| measured[j]);
            let right = (k + 1..n).find(|j| good[*j]).map(|j| measured[j]);
            below[k] = match (left, right) {
                (Some(a), Some(b)) => a.max(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => unreachable!("some yaw is good"),
            };
        }
        Some(Self { below, windowed })
    }

    /// **The package's**: its opaque interior's triangles (not the glass).
    #[must_use]
    pub fn of_interior(interior: &Interior) -> Option<Self> {
        Self::measure(&opaque_triangles(interior))
    }

    /// **The edge at `yaw`** (degrees, positive right; held at the ends
    /// past 90), between the two measured yaws either side.
    #[must_use]
    pub fn at(&self, yaw: f32) -> f32 {
        let n = self.below.len();
        let at = ((yaw.clamp(-YAW_REACH, YAW_REACH) + YAW_REACH) / YAW_STEP).max(0.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let k = (at.floor() as usize).min(n - 1);
        let next = (k + 1).min(n - 1);
        #[allow(clippy::cast_precision_loss)]
        let share = at - k as f32;
        self.below[k] + (self.below[next] - self.below[k]) * share
    }
}

/// **The window's top frame at `yaw`** (B6, for the compass: the owner,
/// 2026-10-14, "Compass needs to be pushed further up in VR"): the lowest
/// pitch above the eye's level, degrees, at which a line of sight at that
/// yaw (degrees, positive right) first meets the opaque interior about the
/// eye (model axes, as [`DashEdge::measure`] takes them). `None` where
/// nothing above level stands at that yaw.
#[must_use]
pub fn frame_above(triangles: &[[[f32; 3]; 3]], yaw: f32) -> Option<f32> {
    let (s, c) = yaw.to_radians().sin_cos();
    let ahead = [-s, 0.0, c];
    let normal = [-c, 0.0, -s];
    triangles
        .iter()
        .filter_map(|t| cut(t, ahead, normal))
        .filter(|(_, high)| *high > 0.0)
        .map(|(low, _)| low.max(0.0))
        .min_by(f32::total_cmp)
}

/// **The package's opaque triangles** about the eye (not the glass).
#[must_use]
pub fn opaque_triangles(interior: &Interior) -> Vec<[[f32; 3]; 3]> {
    interior.indices[..interior.glass_from as usize]
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]].map(|i| interior.vertices[i as usize].position))
        .collect()
}

/// **A triangle cut by a yaw's vertical half-plane**: the pitches, degrees,
/// of the two ends of the cut where it lies ahead, lowest first; `None`
/// where it misses.
pub(crate) fn cut(t: &[[f32; 3]; 3], ahead: [f32; 3], normal: [f32; 3]) -> Option<(f32, f32)> {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let side = t.map(|p| dot(p, normal));
    let mut ends: Vec<[f32; 3]> = Vec::with_capacity(3);
    for i in 0..3 {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let (sa, sb) = (side[i], side[(i + 1) % 3]);
        if sa == 0.0 {
            ends.push(a);
        }
        if (sa < 0.0 && sb > 0.0) || (sa > 0.0 && sb < 0.0) {
            let k = sa / (sa - sb);
            ends.push(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * k));
        }
    }
    if ends.len() < 2 {
        return None;
    }
    let (mut a, mut b) = (ends[0], ends[1]);
    // Only what lies ahead along the yaw: the cut clipped to the half-plane.
    const NEAR: f32 = 1.0;
    let (ha, hb) = (dot(a, ahead), dot(b, ahead));
    if ha < NEAR && hb < NEAR {
        return None;
    }
    if ha < NEAR || hb < NEAR {
        let k = (NEAR - ha) / (hb - ha);
        let p: [f32; 3] = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * k);
        if ha < NEAR {
            a = p;
        } else {
            b = p;
        }
    }
    let pitch = |p: [f32; 3]| p[1].atan2(dot(p, ahead)).to_degrees();
    let (pa, pb) = (pitch(a), pitch(b));
    Some((pa.min(pb), pa.max(pb)))
}

/// **What decides the glance in this cockpit**: its package's dash edge,
/// or N15's pair where it has none.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    Package(DashEdge),
    Fallback,
}

/// **The thresholds where the gaze looks**, degrees below the cockpit's
/// level: the edge, hide past, show above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    pub edge: Option<f32>,
    pub hide_below: f32,
    pub show_above: f32,
}

impl Rule {
    /// The thresholds at `yaw` (degrees, positive right).
    #[must_use]
    pub fn at(&self, yaw: f32) -> Thresholds {
        match self {
            Self::Package(edge) => {
                let e = edge.at(yaw);
                Thresholds {
                    edge: Some(e),
                    hide_below: e + HIDE_PAST_EDGE,
                    show_above: (e - SHOW_ABOVE_EDGE).max(0.0),
                }
            }
            Self::Fallback => Thresholds {
                edge: None,
                hide_below: FALLBACK_HIDE_BELOW,
                show_above: FALLBACK_SHOW_ABOVE,
            },
        }
    }

    /// The log's words for it.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Package(edge) => {
                let at = |yaw: f32| {
                    let t = self.at(yaw);
                    format!(
                        "{yaw:+.0}: {:.1} ({:.1}/{:.1})",
                        edge.at(yaw),
                        t.hide_below,
                        t.show_above
                    )
                };
                format!(
                    "measured from the cockpit's package, the dash's top edge below level at yaw {}, {}, {}, {}, {} (hide below/show above; {} of {} yaws windowed)",
                    at(-60.0),
                    at(-30.0),
                    at(0.0),
                    at(30.0),
                    at(60.0),
                    edge.windowed.iter().filter(|w| **w).count(),
                    edge.windowed.len()
                )
            }
            Self::Fallback => format!(
                "no cockpit package: below {FALLBACK_HIDE_BELOW} degrees at every yaw, back above {FALLBACK_SHOW_ABOVE} (N15's)"
            ),
        }
    }
}

thread_local! {
    /// The rule last measured, and the interior it was measured from.
    static RULE: RefCell<Option<(usize, std::rc::Rc<Rule>)>> = const { RefCell::new(None) };
}

/// **The rule for the drawn cockpit**: measured once an interior (by its
/// place in memory, as the lean volume is keyed) and said in the log.
pub fn rule_for(interior: Option<&Interior>) -> std::rc::Rc<Rule> {
    let key = interior.map_or(0, |i| std::ptr::from_ref(i) as usize);
    if let Some(rule) = RULE.with(|held| {
        held.borrow()
            .as_ref()
            .filter(|(k, _)| *k == key)
            .map(|(_, r)| r.clone())
    }) {
        return rule;
    }
    let rule = std::rc::Rc::new(
        interior
            .and_then(DashEdge::of_interior)
            .map_or(Rule::Fallback, Rule::Package),
    );
    println!(
        "vr: the status HUD's dash glance {}; it fades out {HIDE_PAST_EDGE} degrees past the edge where the head looks and back within {SHOW_ABOVE_EDGE} of it",
        rule.words()
    );
    // **The window's top frame over the compass** (B6), for the log: ahead
    // and the lowest across the compass's strip at the default width.
    if let Some(interior) = interior {
        let triangles = opaque_triangles(interior);
        let lowest = (-9..=9)
            .filter_map(|k| frame_above(&triangles, k as f32 * 2.5))
            .min_by(f32::total_cmp);
        if let (Some(ahead), Some(lowest)) = (frame_above(&triangles, 0.0), lowest) {
            println!(
                "vr: the cockpit's window top frame stands {ahead:.1} degrees over the eye ahead, {lowest:.1} at the lowest within 22.5 either side (the compass's height, MERCS_VR_COMPASS_PITCH, stays under it)"
            );
        }
    }
    RULE.with(|held| *held.borrow_mut() = Some((key, rule.clone())));
    rule
}

/// **Where the head looks against the cockpit**: its forward's yaw
/// (degrees, positive right) and how far below the cockpit's level
/// (degrees, positive down), from the eyes as drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gaze {
    pub yaw: f32,
    pub below: f32,
}

/// **The head's gaze against the cockpit**: in the cockpit model's own
/// axes where it has them (`Client::cockpit_rotation`, rows: each model
/// axis's world direction down its column), as the package's dash was
/// measured; else in `cockpit`'s frame, its forward and the vertical.
/// `None` without eyes.
#[must_use]
pub fn gaze(cockpit: Frame, model: Option<[[f32; 3]; 3]>, eyes: &[View]) -> Option<Gaze> {
    let head = crate::vr_hud_place::head_frame(eyes)?;
    let f = head.forward.normalised();
    let [right, up, ahead] = match model {
        Some(m) => {
            let column = |c: usize| Vec3::new(m[0][c], m[1][c], m[2][c]).normalised();
            // The model's +X is the pilot's left.
            let left = column(0);
            [Vec3::new(-left.x, -left.y, -left.z), column(1), column(2)]
        }
        None => {
            let ahead = cockpit.forward.normalised();
            let right = ahead.cross(cockpit.up).normalised();
            [right, right.cross(ahead).normalised(), ahead]
        }
    };
    Some(Gaze {
        yaw: f.dot(right).atan2(f.dot(ahead)).to_degrees(),
        below: -f.dot(up).clamp(-1.0, 1.0).asin().to_degrees(),
    })
}

#[cfg(test)]
#[path = "vr_hud_glance_tests.rs"]
mod tests;
