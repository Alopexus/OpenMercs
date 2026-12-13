//! **The satellite map on the centre display** in a headset (B5; the wave 4
//! review's Q17; ADR 0046, the B5 section).
//!
//! V5 floated the satellite map (`F3`, the radar's map mode) on a panel
//! fixed in the cockpit 1.5 m ahead, and hid the status HUD while it was
//! up. The owner (2026-10-12): "The mission menu should stay fixed in the
//! cockpit as it currently is, that's fine. The Satellite map can occupy the
//! centre MFD while it's active please."
//!
//! So **while the map is up it is drawn on the dash's centre display**: the
//! same picture (`compose_map`, the existing renderer, refreshed on a
//! simulation tick or a zoom), on the display's own rectangle in the
//! cockpit, seen through each eye from where that eye sees the cockpit.
//! The display's page is left as it is underneath and shows again the
//! moment the map closes. The rectangle is the package's: the screen faces
//! on the centre display's channel (`dash_centre/display_large`), fitted to
//! their decal coordinates, so the map lies where the page's pixels lie,
//! its top left the page's, at the page's shape (the Catapult's: 32 by 24
//! centimetres, 66 away, its corners 15.6 to 36.4 degrees below level).
//!
//! **A cockpit without a package** (the archive's shell) has no centre
//! display to draw on: the map floats as V5 placed it, and the status HUD
//! hides under it as before. With the map on the display the status HUD
//! stays up, since nothing covers it, and is drawn over the dash as it
//! always is; looking down at the display, the dash glance fades its
//! centre.
//!
//! **It rides the cockpit** (B6, the owner's Q3 of 2026-10-14: "It works,
//! but it doesn't remain aligned with the MFD screen in sync with the
//! bobbing of the cockpit"). B5 turned the map's plane with the cockpit but
//! placed it about the frame's eye, while the interior is also moved each
//! frame by the footstep's bounce less the jolt's shift (`interior_parts`,
//! `main.rs`): at 63 cm a centimetre of bounce is a degree. The plane is now
//! moved by that same amount ([`ride`]), so its corners stay on the
//! display's; the trace's `map_drift_px` says how far B5's would have stood
//! off ([`drift_px`]).
//!
//! Presentation only, and only in a headset: the desktop's map still
//! replaces the frame as the original's does.

use mercs_render::math::Vec3;

use crate::hardware::interior::{CHANNEL_SHIFT, PART_SHIFT};
use crate::remake_cockpit::Interior;

/// The centre display's channel, as the layout names it.
pub const CHANNEL: &str = "dash_centre/display_large";
/// **The Clan cockpit's large display's channel** (the Timber Wolf's band,
/// `"style": "clan"`): the band's middle, its screen named as the Inner
/// Sphere's.
pub const CLAN_CHANNEL: &str = "dash_centre/band";
/// Its rectangle of the decals, as the package names it.
pub const SCREEN: &str = "SCREEN_dash_centre";
/// The screen surface, in `remake_cockpit::SURFACES`' numbering.
const SCREEN_SURFACE: u32 = 16;
/// The map's width on the display, pixels; its height follows the
/// display's shape.
pub const MAP_WIDTH: u32 = 1024;

/// **The centre display's page in the cockpit**, about the eye in the
/// model's axes (`+X` the pilot's left, `+Y` up, `+Z` ahead): the page's
/// top-left corner, and the vectors along its top and down its side, whole
/// width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    pub top_left: [f32; 3],
    pub across: [f32; 3],
    pub down: [f32; 3],
}

impl Display {
    /// **Found in a package's interior**: the screen faces on [`CHANNEL`],
    /// their corners fitted (least squares) to an affine map of their decal
    /// coordinates, evaluated at [`SCREEN`]'s rectangle's corners. `None`
    /// where the package has no such display or the fit is degenerate.
    #[must_use]
    pub fn of_interior(interior: &Interior) -> Option<Self> {
        let channel = match interior.style {
            crate::remake_cockpit::Style::InnerSphere => CHANNEL,
            crate::remake_cockpit::Style::Clan => CLAN_CHANNEL,
        };
        Self::of_channel(interior, channel, SCREEN)
    }

    /// **Any display's page** (B9, for the dash's three): the screen faces
    /// on `channel`, fitted as [`Self::of_interior`] fits the centre's, at
    /// the decals' rectangle `screen`.
    #[must_use]
    pub fn of_channel(interior: &Interior, channel: &str, screen: &str) -> Option<Self> {
        let channel = interior.channels.iter().position(|c| c == channel)? as u32 + 1;
        let rect = *interior.screens.get(screen)?;
        let corners: Vec<([f32; 3], [f32; 2])> = interior
            .vertices
            .iter()
            .filter(|v| {
                v.word & 0xff == SCREEN_SURFACE
                    && (v.word >> PART_SHIFT) & 0b11 == 0
                    && v.word >> CHANNEL_SHIFT == channel
            })
            .map(|v| (v.position, v.decal))
            .collect();
        if corners.len() < 3 {
            return None;
        }
        // p = o + a u + b v, by the normal equations over [1, u, v].
        let mut m = [[0.0_f64; 3]; 3];
        let mut r = [[0.0_f64; 3]; 3];
        for (p, uv) in &corners {
            let x = [1.0, f64::from(uv[0]), f64::from(uv[1])];
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] += x[i] * x[j];
                }
                for c in 0..3 {
                    r[i][c] += x[i] * f64::from(p[c]);
                }
            }
        }
        let inverse = invert3(m)?;
        let coef: [[f64; 3]; 3] = std::array::from_fn(|i| {
            std::array::from_fn(|c| (0..3).map(|k| inverse[i][k] * r[k][c]).sum())
        });
        #[allow(clippy::cast_possible_truncation)]
        let at = |u: f32, v: f32| -> [f32; 3] {
            std::array::from_fn(|c| {
                (coef[0][c] + coef[1][c] * f64::from(u) + coef[2][c] * f64::from(v)) as f32
            })
        };
        // The rectangles are Blender's, v up from the image's foot; the
        // decal coordinates the glTF carries run down from its top, as the
        // page's rows do.
        let [u0, v0, u1, v1] = rect;
        let (top, bottom) = (1.0 - v1, 1.0 - v0);
        let top_left = at(u0, top);
        let top_right = at(u1, top);
        let bottom_left = at(u0, bottom);
        let sub = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|c| a[c] - b[c]) };
        let display = Self {
            top_left,
            across: sub(top_right, top_left),
            down: sub(bottom_left, top_left),
        };
        let length = |v: [f32; 3]| v.iter().map(|c| c * c).sum::<f32>().sqrt();
        (length(display.across) > 1.0 && length(display.down) > 1.0).then_some(display)
    }

    /// Its width over its height.
    #[must_use]
    pub fn aspect(&self) -> f32 {
        let length = |v: [f32; 3]| v.iter().map(|c| c * c).sum::<f32>().sqrt();
        length(self.across) / length(self.down)
    }

    /// **The map's size on it**: [`MAP_WIDTH`] across, its height by the
    /// display's shape.
    #[must_use]
    pub fn map_size(&self) -> (u32, u32) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let height = (MAP_WIDTH as f32 / self.aspect()).round().max(1.0) as u32;
        (MAP_WIDTH, height)
    }

    /// **Its plane in the world**, a pixel of a `size` map a step, about the
    /// frame's eye: the model's axes turned into the world's by `model`
    /// (`Client::cockpit_rotation`, rows), as the interior is drawn, and
    /// moved by `ride` ([`ride`]: the footstep's bounce and the jolt's shift
    /// the interior takes that frame), so it stays on the display.
    #[must_use]
    pub fn plane(
        &self,
        model: [[f32; 3]; 3],
        ride: [f32; 3],
        size: (u32, u32),
    ) -> crate::vr_hud::Plane {
        let world = |p: [f32; 3]| {
            Vec3::new(
                model[0][0] * p[0] + model[0][1] * p[1] + model[0][2] * p[2],
                model[1][0] * p[0] + model[1][1] * p[1] + model[1][2] * p[2],
                model[2][0] * p[0] + model[2][1] * p[1] + model[2][2] * p[2],
            )
        };
        let per = |v: [f32; 3], n: u32| v.map(|c| c / n as f32);
        let at = world(self.top_left);
        crate::vr_hud::Plane {
            origin: Vec3::new(at.x + ride[0], at.y + ride[1], at.z + ride[2]),
            right: world(per(self.across, size.0)),
            down: world(per(self.down, size.1)),
        }
    }

    /// The page's middle, about the eye in the model's axes.
    #[must_use]
    pub fn middle(&self) -> [f32; 3] {
        std::array::from_fn(|c| self.top_left[c] + 0.5 * (self.across[c] + self.down[c]))
    }
}

/// **How far the cockpit's interior is moved this frame**, world units
/// about the frame's eye, in the world's axes: the footstep's bounce
/// (`Client::eye_bob_world`) less the hit jolt's shift of the eye
/// (`Client::jolt_shift`), exactly as `interior_parts` (`main.rs`) moves
/// every part of the interior before the cockpit pass draws it. Whatever is
/// placed on the cockpit takes it (B6, the owner's Q3 of 2026-10-14: the
/// map "doesn't remain aligned with the MFD screen in sync with the bobbing
/// of the cockpit"), and is drawn through each eye's cockpit pass, which
/// carries the jolt's turn.
#[must_use]
pub fn ride(client: &crate::Client) -> [f32; 3] {
    let (bob, jolt) = (client.eye_bob_world(), client.jolt_shift());
    std::array::from_fn(|i| bob[i] - jolt[i])
}

/// **How far B5's map would have stood off the display** this frame, in
/// `eye`'s pixels (B6's evidence): the largest move of a corner of the map,
/// seen through the eye's cockpit pass, between its plane placed with the
/// cockpit's move (`ride`) and without it. `None` where a corner is behind
/// the eye.
#[must_use]
pub fn drift_px(
    display: &Display,
    model: [[f32; 3]; 3],
    ride: [f32; 3],
    eye: &crate::views::View,
) -> Option<f32> {
    let size = display.map_size();
    let (cockpit, _) = eye.cockpit_pass(1.0);
    let corners = |plane: &crate::vr_hud::Plane| -> Option<Vec<[f32; 2]>> {
        let h = plane.projection(&cockpit);
        let (w, t) = (size.0 as f32, size.1 as f32);
        [[0.0, 0.0], [w, 0.0], [w, t], [0.0, t]]
            .iter()
            .map(|p| {
                let z = h[6] * p[0] + h[7] * p[1] + h[8];
                (z > 0.0).then(|| crate::instrument::apply(&h, *p))
            })
            .collect()
    };
    let now = corners(&display.plane(model, ride, size))?;
    let before = corners(&display.plane(model, [0.0; 3], size))?;
    Some(
        now.iter()
            .zip(&before)
            .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
            .fold(0.0, f32::max),
    )
}

/// A 3 by 3 inverse, `None` where it is singular.
fn invert3(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-12 {
        return None;
    }
    let c =
        |r0: usize, c0: usize, r1: usize, c1: usize| m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0];
    let adj = [
        [c(1, 1, 2, 2), -c(0, 1, 2, 2), c(0, 1, 1, 2)],
        [-c(1, 0, 2, 2), c(0, 0, 2, 2), -c(0, 0, 1, 2)],
        [c(1, 0, 2, 1), -c(0, 0, 2, 1), c(0, 0, 1, 1)],
    ];
    Some(adj.map(|row| row.map(|v| v / det)))
}

thread_local! {
    /// The display last found, and the interior it was found in.
    static FOUND: std::cell::Cell<Option<(usize, Option<Display>)>> = const { std::cell::Cell::new(None) };
}

/// **The drawn cockpit's centre display**, found once an interior and said
/// in the log; `None` without a package or a display.
pub fn display_for(interior: Option<&Interior>) -> Option<Display> {
    let key = interior.map_or(0, |i| std::ptr::from_ref(i) as usize);
    if let Some((k, found)) = FOUND.with(std::cell::Cell::get)
        && k == key
    {
        return found;
    }
    let found = interior.and_then(Display::of_interior);
    match &found {
        Some(d) => {
            let m = d.middle();
            let length = |v: [f32; 3]| v.iter().map(|c| c * c).sum::<f32>().sqrt();
            println!(
                "vr: the satellite map is drawn on the centre display while it is up ({:.1} by {:.1} cm, its middle {:.1} cm from the eye and {:.1} degrees below level; the map {}x{}); the mission menu stays where it was",
                length(d.across),
                length(d.down),
                length(m),
                -(m[1].atan2(m[0].hypot(m[2]))).to_degrees(),
                d.map_size().0,
                d.map_size().1
            );
        }
        None => println!(
            "vr: no centre display in this cockpit; the satellite map floats as V5 placed it, 1.5 m ahead"
        ),
    }
    FOUND.with(|cell| cell.set(Some((key, found))));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The Timber Wolf's large display is found by its style** (the Clan
    /// band's middle, `dash_centre/band`), wider than it is tall and ahead
    /// of the eye, below level.
    #[test]
    fn the_timber_wolfs_band_is_found_by_its_style() {
        let dir = crate::remake::root().join("timbrwlf");
        let interior = crate::remake_cockpit::load(&dir).unwrap().unwrap();
        let display = Display::of_interior(&interior).expect("the band's middle");
        assert!(display.aspect() > 1.5, "{}", display.aspect());
        let m = display.middle();
        assert!(m[1] < 0.0, "below the eye: {m:?}");
    }

    /// **The Catapult's centre display, from its committed package**: 32 by
    /// 24 cm, its page's top at the pilot's upper left, facing the eye, 15.6
    /// to 36.4 degrees below level.
    #[test]
    fn the_catapults_centre_display_is_found() {
        let dir = crate::remake::root().join("catapult");
        let interior = crate::remake_cockpit::load(&dir)
            .expect("it validates")
            .expect("it has one");
        let d = Display::of_interior(&interior).expect("a centre display");
        println!("b5 centre display: {d:?}, aspect {}", d.aspect());
        let length = |v: [f32; 3]| v.iter().map(|c| c * c).sum::<f32>().sqrt();
        assert!((length(d.across) - 32.0).abs() < 0.1, "{d:?}");
        assert!((length(d.down) - 24.0).abs() < 0.1, "{d:?}");
        assert_eq!(d.map_size(), (1024, 768));
        // Its top left on the pilot's left (+X), above its bottom.
        assert!(
            d.top_left[0] > 10.0 && d.across[0] < -30.0 && d.down[1] < -15.0,
            "{d:?}"
        );
        let pitch = |p: [f32; 3]| p[1].atan2(p[0].hypot(p[2])).to_degrees();
        let bottom: [f32; 3] = std::array::from_fn(|c| d.top_left[c] + d.down[c]);
        let top_middle: [f32; 3] = std::array::from_fn(|c| d.top_left[c] + 0.5 * d.across[c]);
        let bottom_middle: [f32; 3] = std::array::from_fn(|c| bottom[c] + 0.5 * d.across[c]);
        // Its corners stand 15.6 and 36.4 below level; its edges' middles,
        // nearer the eye's line, 16.0 and 37.7.
        assert!(
            (pitch(top_middle) + 16.0).abs() < 1.0,
            "{}",
            pitch(top_middle)
        );
        assert!(
            (pitch(bottom_middle) + 37.7).abs() < 1.0,
            "{}",
            pitch(bottom_middle)
        );
        // It faces the eye.
        let n = [
            d.across[1] * d.down[2] - d.across[2] * d.down[1],
            d.across[2] * d.down[0] - d.across[0] * d.down[2],
            d.across[0] * d.down[1] - d.across[1] * d.down[0],
        ];
        let m = d.middle();
        let facing = -(n[0] * m[0] + n[1] * m[1] + n[2] * m[2]) / (length(n) * length(m));
        assert!(facing.abs() > 0.99, "{facing}");
        // A cockpit with no such channel has no display.
        let mut other = interior;
        other.channels.retain(|c| c != CHANNEL);
        assert!(Display::of_interior(&other).is_none());
    }

    /// **Its plane in the world** puts the page's corners where the model's
    /// axes, turned, put the display's: a cockpit facing -Z puts its left
    /// (+X) at the world's -X.
    #[test]
    fn the_display_turns_with_the_cockpit() {
        let d = Display {
            top_left: [16.0, -17.7, 61.6],
            across: [-32.0, 0.0, 0.0],
            down: [0.0, -21.2, -11.2],
        };
        let facing = [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        let plane = d.plane(facing, [0.0; 3], (1024, 768));
        assert!((plane.origin.x + 16.0).abs() < 1e-4 && (plane.origin.z + 61.6).abs() < 1e-4);
        assert!((plane.right.x - 32.0 / 1024.0).abs() < 1e-6);
        assert!((plane.down.y + 21.2 / 768.0).abs() < 1e-6);
        // **It rides the interior's move** (B6): a bounce of 1.5 units up
        // and a jolt's shift moves its corner by as much, its axes not.
        let rode = d.plane(facing, [0.25, 1.5, -0.5], (1024, 768));
        assert!((rode.origin.x - plane.origin.x - 0.25).abs() < 1e-5);
        assert!((rode.origin.y - plane.origin.y - 1.5).abs() < 1e-5);
        assert!((rode.origin.z - plane.origin.z + 0.5).abs() < 1e-5);
        assert_eq!(rode.right.x, plane.right.x);
    }
}
