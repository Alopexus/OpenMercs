//! **The side panels leaned in a headset** (B5; the wave 4 review's Q78;
//! ADR 0046, the B5 section).
//!
//! On the desktop the weapons table and the lance list lie on planes
//! fitted to the owner's reference by their pixels (the "3D effect",
//! `enhanced_hud::fitted_plane`): homographies from each panel's flat
//! layout onto the 1920 by 1080 frame. N20 drew them flat in a headset,
//! each on a plane facing the eye, since drawing the fitted homography on
//! a plane that already faced the eye would lean it twice. The owner
//! (2026-10-12): "I want a real leaned panel in VR."
//!
//! So **the lean is taken out of the fitted homography as a turn in 3D and
//! given to the panel's plane** ([`Lean::of_fitted`]): seen through the
//! desktop's own camera (centred on the frame, [`DESKTOP_FIELD_DEGREES`]
//! of vertical field, the cockpit's), a homography `H` of a plane is
//! `K [r1 r2 t]`, its columns the plane's two axes and its origin in the
//! camera's axes (right, down, ahead). The fits are an artist's reference,
//! not a rigid camera's, so `r1` and `r2` are not quite square to each
//! other (the target panel's 76 degrees apart, the lance list's 99): they
//! are made square symmetrically, the closest turn in their own plane.
//! In a layout each panel is still drawn flat ([`crate::enhanced_hud`]'s
//! `FLAT_SIDES`) and its plane placed facing the eye at its spot, as N20
//! placed it; **then that plane is turned by the lean about the panel's
//! pin** ([`leaned`]), its axes taking the lean's in the plane's own
//! right, down and ahead, exactly as the desktop's frame shows the panel
//! turned against the screen. The lean is applied once, as the plane's
//! geometry: what is drawn on it is flat.
//!
//! **The leans** (the cockpit's 60 degree camera): the Active cockpit's
//! weapons table, on the target panel's plane at the top right, turned
//! 37.3 degrees from facing (its normal 33.5 to the right and 20.7 up, so
//! its far right corner comes toward the eye); the Quiet cockpit's at the
//! bottom right 30.2 (22.6 right, 22.1 down); the lance list 14.3, a tilt
//! of its top away and a roll of 6.8. At the default 10 m a panel 16
//! degrees across is 2.8 m wide, and turned 37 degrees its far corner
//! stands about 1.6 m nearer than its pin: about one pixel of the 6.3 a
//! 10 m plane is apart in the two eyes, so the lean reads by its
//! perspective (the rows' run toward a vanishing point, the far end taller
//! than the near) rather than by stereo depth.
//!
//! `MERCS_VR_HUD_LEAN=off` draws N20's flat panels facing the eye, the
//! control. Presentation only, and only in a headset's layout: the desktop
//! and the single plane draw the fitted homography as before.
//!
//! **Each panel leaned for where the headset puts it** (B6, the owner's Q2
//! of 2026-10-14: "The leaned panels look to be leaned correctly for if the
//! cockpit was in passive mode (radar on HUD) but in the default active
//! mode, they are angled incorrectly for where they are placed
//! currently"). B5 read the lean through the desktop's camera with the
//! panel where the desktop draws it, and gave that lean to a plane facing
//! the eye at the headset's place. But a lean read through a camera holds
//! the panel's place on the frame with it: the Active weapons table stands
//! at the frame's top right, 39 degrees right and 19 up, on a plane that
//! faces the eye there within 6 degrees. Most of its 37 degrees is that
//! view angle. Given again to a plane already facing the eye 13.5 right and
//! 2 down, it turned the table's top toward the eye below the horizon, and
//! its rows ran down to the right (-1.1 and -7.7 degrees, top and bottom)
//! as the Quiet table's do on the desktop (-1.6 and -4.6), not up as the
//! Active's own (+6.3 and +2.7). So **the lean is now read with the
//! desktop's panel moved, as drawn, to where the headset pins it**
//! ([`Lean::placed`]): its homography carried across the frame until its
//! pin stands at the headset's direction through the desktop's camera,
//! then read as before, then expressed in the axes of the plane facing the
//! eye there. Its rows then run as the desktop's do (Active +5.2 and +1.6,
//! Quiet -1.1 and -3.6; the lance list -3.4 and -3.4 against the
//! desktop's -2.2 and -2.2). `MERCS_VR_HUD_LEAN=corner` keeps B5's lean,
//! read at the desktop's corner, to compare.
//!
//! **The owner's own leans** (B7, the owner's Q7 of 2026-10-14 evening:
//! "I still don't like it", then his placement in a web tool, approved):
//! the Pilot layout takes each panel's lean from the placement he approved
//! (`vr_hud_place::placement`), the tool's axes verbatim, no reading of the
//! desktop's fitted planes at all ([`Rule::Owner`], the default, word
//! `owner`). B6's rule keeps its word `on`, B5's `corner`, N20's `off`: the
//! controls. A layout with no placement (helmet, horizon) leans as
//! B6's rule under `owner`. Since B8 the cockpit layout is the same
//! placement fixed in the cockpit, and takes its leans too.

use crate::cockpit_modes::{Element, Placement as Places};
use crate::vr_hud::Plane;
use mercs_render::math::Vec3;

/// `owner` (the default), `on`, `corner` or `off`: the panels leaned in a
/// headset's layout as the owner's placement gives them, for where B6
/// places them, as B5 read them at the desktop's corners, or flat facing
/// the eye as N20 drew them.
pub const LEAN_ENV: &str = "MERCS_VR_HUD_LEAN";

/// **How the side panels lean** in a headset's layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// **As the owner's placement gives them** (B7, the default): each
    /// panel's lean taken verbatim from `vr_hud_place::placement`, in the
    /// pilot's layouts (following the horizon, or fixed in the cockpit
    /// since B8); as [`Rule::Placed`] in a layout with no placement.
    Owner,
    /// **For where the headset places them** (B6's, the default before
    /// B7): the desktop's panel moved, as drawn, to the headset's direction
    /// ([`Lean::placed`]).
    Placed,
    /// **As read at the desktop's corner** (B5's, [`Lean::of_fitted`]): the
    /// control for the owner's Q2.
    Corner,
    /// **Flat, facing the eye** (N20's).
    Off,
}

impl Rule {
    /// Its word, as the lever takes it and the log says it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Placed => "on",
            Self::Corner => "corner",
            Self::Off => "off",
        }
    }

    /// The rule a lever's word names; `None` for a word it does not know.
    /// Every word B5 and B6 took keeps its meaning; unset is the owner's.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "" | "owner" | "b7" => Some(Self::Owner),
            "on" | "1" | "placed" | "b6" => Some(Self::Placed),
            "corner" | "b5" => Some(Self::Corner),
            "off" | "0" => Some(Self::Off),
            _ => None,
        }
    }

    /// **`element`'s lean under this rule, read from the desktop's fitted
    /// plane**, placed as `places` (the cockpit's mode) puts it on the
    /// desktop and pinned by the headset at `yaw` right and `pitch` up from
    /// its lock's forward; `None` facing the eye (the rule off, or no fitted
    /// plane). The owner's rule reads as B6's here: its own leans come from
    /// the placement, which the layout hands its planes (`vr_hud_layout`).
    #[must_use]
    pub fn lean(self, element: Element, places: Places, yaw: f32, pitch: f32) -> Option<Lean> {
        let h = crate::enhanced_hud::fitted_plane(element, places)?;
        match self {
            Self::Off => None,
            Self::Corner => Lean::of_fitted(h),
            Self::Owner | Self::Placed => {
                Lean::placed(h, desktop_pin(h, element, places), yaw, pitch)
            }
        }
    }
}

/// **Where `element`'s pin stands on the desktop's frame**, pixels: the
/// canvas point the headset pins it by ([`crate::enhanced_hud::vr_pivot`]),
/// taken off the flat panel and carried through its fitted homography `h`.
#[must_use]
pub fn desktop_pin(h: [f32; 9], element: Element, places: Places) -> [f32; 2] {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let size = (DESKTOP.0 as u32, DESKTOP.1 as u32);
    let pin = crate::enhanced_hud::vr_pivot(size, element, places);
    let origin = apply(h, [0.0, 0.0]);
    apply(h, [pin[0] - origin[0], pin[1] - origin[1]])
}

fn apply(h: [f32; 9], p: [f32; 2]) -> [f32; 2] {
    let w = h[6] * p[0] + h[7] * p[1] + h[8];
    [
        (h[0] * p[0] + h[1] * p[1] + h[2]) / w,
        (h[3] * p[0] + h[4] * p[1] + h[5]) / w,
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// **The desktop camera the fits are read through**: the cockpit's
/// vertical field at its default (`FOV_Y_RADIANS`), centred on the 1920 by
/// 1080 frame; the fits stand whatever the Graphics page's field (ADR 0153).
pub const DESKTOP_FIELD_DEGREES: f32 = 60.0;
pub const DESKTOP: (f32, f32) = (1920.0, 1080.0);

/// **A panel's lean**: its plane's axes (across, down) and its normal (away
/// from the eye), in the axes of a plane facing the eye (right, down,
/// ahead). Facing, they are those axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lean {
    pub across: [f32; 3],
    pub down: [f32; 3],
    pub normal: [f32; 3],
}

fn normalised(v: [f32; 3]) -> Option<[f32; 3]> {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (l > 1e-9).then(|| v.map(|c| c / l))
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Lean {
    /// Facing the eye: no lean.
    #[cfg(test)]
    pub const FACING: Self = Self {
        across: [1.0, 0.0, 0.0],
        down: [0.0, 1.0, 0.0],
        normal: [0.0, 0.0, 1.0],
    };

    /// **The lean of a fitted homography** (row-major, panel units to the
    /// desktop's frame pixels), through [`DESKTOP_FIELD_DEGREES`]' camera.
    /// `None` where its axes are degenerate.
    #[must_use]
    pub fn of_fitted(h: [f32; 9]) -> Option<Self> {
        let (cx, cy) = (DESKTOP.0 * 0.5, DESKTOP.1 * 0.5);
        let f = cy / (DESKTOP_FIELD_DEGREES * 0.5).to_radians().tan();
        let column = |j: usize| {
            [
                (h[j] - cx * h[6 + j]) / f,
                (h[3 + j] - cy * h[6 + j]) / f,
                h[6 + j],
            ]
        };
        let r1 = normalised(column(0))?;
        let r2 = normalised(column(1))?;
        // Square them symmetrically: about their bisector, each 45 degrees.
        let b = normalised(std::array::from_fn(|c| r1[c] + r2[c]))?;
        let d = normalised(std::array::from_fn(|c| r1[c] - r2[c]))?;
        let k = std::f32::consts::FRAC_1_SQRT_2;
        let across: [f32; 3] = std::array::from_fn(|c| (b[c] + d[c]) * k);
        let down: [f32; 3] = std::array::from_fn(|c| (b[c] - d[c]) * k);
        let normal = normalised(cross(across, down))?;
        Some(Self {
            across,
            down,
            normal,
        })
    }

    /// **The lean for where the headset pins the panel** (B6): the fitted
    /// homography `h` carried across the desktop's frame, unchanged, until
    /// its pin (`pin`, the frame's pixels) stands where the direction `yaw`
    /// right and `pitch` up (degrees, from the camera's forward) meets the
    /// frame; read as [`Self::of_fitted`] reads it; then turned into the
    /// axes of the plane that faces the eye along that direction, as the
    /// layout places it (`vr_hud_layout::direction`: its right level, its
    /// down in the plane of the direction and the vertical). The panel then
    /// shows the eye at its place the shape the desktop's frame gives it.
    /// `None` for a direction at or behind the camera's side, or a
    /// degenerate fit.
    #[must_use]
    pub fn placed(h: [f32; 9], pin: [f32; 2], yaw: f32, pitch: f32) -> Option<Self> {
        let (cx, cy) = (DESKTOP.0 * 0.5, DESKTOP.1 * 0.5);
        let f = cy / (DESKTOP_FIELD_DEGREES * 0.5).to_radians().tan();
        let (sy, cyaw) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        let toward = [cp * sy, -sp, cp * cyaw];
        if toward[2] < 1e-3 {
            return None;
        }
        let at = [
            cx + f * toward[0] / toward[2],
            cy + f * toward[1] / toward[2],
        ];
        let (dx, dy) = (at[0] - pin[0], at[1] - pin[1]);
        let moved = [
            h[0] + dx * h[6],
            h[1] + dx * h[7],
            h[2] + dx * h[8],
            h[3] + dy * h[6],
            h[4] + dy * h[7],
            h[5] + dy * h[8],
            h[6],
            h[7],
            h[8],
        ];
        let seen = Self::of_fitted(moved)?;
        // The facing plane's axes in the camera's (right, down, ahead).
        let right = [cyaw, 0.0, -sy];
        let down = [sp * sy, cp, sp * cyaw];
        let into = |v: [f32; 3]| [dot(v, right), dot(v, down), dot(v, toward)];
        Some(Self {
            across: into(seen.across),
            down: into(seen.down),
            normal: into(seen.normal),
        })
    }

    /// **How far it is turned from facing the eye**, degrees.
    #[must_use]
    pub fn degrees(&self) -> f32 {
        self.normal[2].clamp(-1.0, 1.0).acos().to_degrees()
    }

    /// Its normal's turn to the right and up, and its across axis's roll
    /// (clockwise), degrees: for the log.
    #[must_use]
    pub fn angles(&self) -> [f32; 3] {
        let n = self.normal;
        [
            n[0].atan2(n[2]).to_degrees(),
            (-n[1]).atan2(n[2]).to_degrees(),
            self.across[1].atan2(self.across[0]).to_degrees(),
        ]
    }

    /// The angle between its axes as the fit drew them, degrees, before
    /// they were squared: how far from a rigid plane the fit is.
    #[cfg(test)]
    #[must_use]
    pub fn fitted_axes_degrees(h: [f32; 9]) -> Option<f32> {
        let (cx, cy) = (DESKTOP.0 * 0.5, DESKTOP.1 * 0.5);
        let f = cy / (DESKTOP_FIELD_DEGREES * 0.5).to_radians().tan();
        let column = |j: usize| {
            [
                (h[j] - cx * h[6 + j]) / f,
                (h[3 + j] - cy * h[6 + j]) / f,
                h[6 + j],
            ]
        };
        let (a, b) = (normalised(column(0))?, normalised(column(1))?);
        Some(
            (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees(),
        )
    }
}

/// **`plane` turned by `lean` about the canvas point `pin`**: its right and
/// down take the lean's axes in the plane's own right, down and ahead, at
/// the plane's scale, and the pin stays where it was.
#[must_use]
pub fn leaned(plane: &Plane, pin: [f32; 2], lean: Lean) -> Plane {
    let unit = |v: Vec3| v.normalised();
    let (r, d) = (unit(plane.right), unit(plane.down));
    let a = r.cross(d).normalised();
    let along = |axis: [f32; 3], length: f32| {
        Vec3::new(
            (r.x * axis[0] + d.x * axis[1] + a.x * axis[2]) * length,
            (r.y * axis[0] + d.y * axis[1] + a.y * axis[2]) * length,
            (r.z * axis[0] + d.z * axis[1] + a.z * axis[2]) * length,
        )
    };
    let right = along(lean.across, plane.right.length());
    let down = along(lean.down, plane.down.length());
    let at = |o: Vec3, x: Vec3, y: Vec3| {
        Vec3::new(
            o.x + x.x * pin[0] + y.x * pin[1],
            o.y + x.y * pin[0] + y.y * pin[1],
            o.z + x.z * pin[0] + y.z * pin[1],
        )
    };
    let fixed = at(plane.origin, plane.right, plane.down);
    let origin = at(
        fixed,
        Vec3::new(-right.x, -right.y, -right.z),
        Vec3::new(-down.x, -down.y, -down.z),
    );
    Plane {
        origin,
        right,
        down,
    }
}

/// **How the panels lean** this flight: [`LEAN_ENV`]'s rule, [`Rule::Owner`]
/// unset or unread, read once and said; a test's override first.
#[must_use]
pub fn rule() -> Rule {
    #[cfg(test)]
    if let Some(forced) = FORCED.with(std::cell::Cell::get) {
        return forced;
    }
    static RULE: std::sync::OnceLock<Rule> = std::sync::OnceLock::new();
    *RULE.get_or_init(|| {
        let word = std::env::var(LEAN_ENV).unwrap_or_default();
        let rule = Rule::parse(&word).unwrap_or_else(|| {
            println!(
                "vr: {LEAN_ENV}={word} is not owner, on, corner or off; the panels lean as the owner placed them"
            );
            Rule::Owner
        });
        println!(
            "vr: the status HUD's side panels in a layout are {} ({LEAN_ENV}={})",
            match rule {
                Rule::Owner =>
                    "leaned as the owner's placement gives them (the Pilot layout; B6's rule elsewhere)",
                Rule::Placed =>
                    "leaned for where the headset places them: the desktop's panel moved there, as drawn",
                Rule::Corner =>
                    "leaned as the desktop's corners draw them (B5's), turned in 3D about their pins",
                Rule::Off => "flat, facing the eye, as N20 drew them",
            },
            rule.word()
        );
        rule
    })
}

/// **The log's line for the leans**, once a flight: each placed panel's
/// name, where the layout pins it (yaw right and pitch up, degrees) and the
/// lean its plane takes.
pub fn announce(rule: Rule, panels: &[(&str, f32, f32, Option<Lean>)]) {
    static ANNOUNCED: std::sync::Once = std::sync::Once::new();
    ANNOUNCED.call_once(|| {
        let words: Vec<String> = panels
            .iter()
            .map(|(name, yaw, pitch, lean)| {
                lean.map_or_else(
                    || format!("the {name} at {yaw:+.1} yaw {pitch:+.1} pitch facing the eye"),
                    |lean| {
                        let [right, up, roll] = lean.angles();
                        format!(
                            "the {name} at {yaw:+.1} yaw {pitch:+.1} pitch {:.1} degrees from facing (its normal {right:+.1} right, {up:+.1} up, rolled {roll:+.1})",
                            lean.degrees()
                        )
                    },
                )
            })
            .collect();
        println!(
            "vr: the side panels lean ({LEAN_ENV}={}): {}",
            rule.word(),
            words.join("; ")
        );
    });
}

#[cfg(test)]
thread_local! {
    static FORCED: std::cell::Cell<Option<Rule>> = const { std::cell::Cell::new(None) };
}

/// **This rule** on this thread, whatever the lever says; `None` hands it
/// back.
#[cfg(test)]
pub fn force(rule: Option<Rule>) {
    FORCED.with(|cell| cell.set(rule));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cockpit_modes::{Element, Placement as Places};

    /// **The leans of the fitted planes**, through the desktop's camera:
    /// the Active weapons table's 37.3 degrees (its normal 33.5 right, 20.7
    /// up), the Quiet's 30.2, the lance list's 14.3; each squared plane's
    /// axes are square and its normal away from the eye. Printed as the
    /// run's evidence, with how far from square each fit drew its axes.
    #[test]
    fn the_fitted_planes_lean_as_the_desktop_draws_them() {
        let cases = [
            (
                "active weapons",
                Element::Weapons,
                Places::ACTIVE,
                37.3,
                [33.5, 20.7],
            ),
            (
                "quiet weapons",
                Element::Weapons,
                Places::QUIET,
                30.2,
                [22.6, -22.1],
            ),
            ("lance", Element::Lance, Places::ACTIVE, 14.3, [0.6, 14.3]),
        ];
        for (what, element, places, degrees, [right, up]) in cases {
            let h = crate::enhanced_hud::fitted_plane(element, places).expect("a fitted plane");
            let lean = Lean::of_fitted(h).expect("a lean");
            let [yaw, tilt, roll] = lean.angles();
            println!(
                "b5 lean: {what:<15} {:5.1} degrees from facing; normal {yaw:+5.1} right, {tilt:+5.1} up; roll {roll:+5.1}; the fit's axes {:.1} degrees apart",
                lean.degrees(),
                Lean::fitted_axes_degrees(h).unwrap()
            );
            assert!((lean.degrees() - degrees).abs() < 0.3, "{what}: {lean:?}");
            assert!(
                (yaw - right).abs() < 0.5 && (tilt - up).abs() < 0.5,
                "{what}: {yaw} {tilt}"
            );
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            assert!(dot(lean.across, lean.down).abs() < 1e-5);
            assert!(lean.normal[2] > 0.0);
        }
        assert!(crate::enhanced_hud::fitted_plane(Element::Compass, Places::ACTIVE).is_none());
        // Facing, no lean.
        assert!(Lean::FACING.degrees().abs() < 1e-6);
    }

    /// **The panel's shape as an eye sees it**: the slopes of its top and
    /// bottom edges (degrees, positive rising to the right) and its right
    /// edge's height over its left's, from its four corners in the tangent
    /// plane (x right, y down).
    fn shape(corners: [[f32; 2]; 4]) -> [f32; 3] {
        let [tl, tr, br, bl] = corners;
        let slope = |a: [f32; 2], b: [f32; 2]| (-(b[1] - a[1])).atan2(b[0] - a[0]).to_degrees();
        let length = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
        [
            slope(tl, tr),
            slope(bl, br),
            length(tr, br) / length(tl, bl),
        ]
    }

    /// **Each panel's corners** about its pin, in its flat units: the
    /// Active table and the lance list hang from their pins, the Quiet table
    /// stands on its.
    fn corners_of(element: Element, places: Places) -> [[f32; 2]; 4] {
        let (w, h) = if element == Element::Lance {
            (250.0, 120.0)
        } else {
            (333.0, 177.0)
        };
        let top = if element == Element::Weapons && places == Places::QUIET {
            -h
        } else {
            0.0
        };
        [[0.0, top], [w, top], [w, top + h], [0.0, top + h]]
    }

    /// **The panel as the desktop's frame shows it**, in its camera's
    /// tangent plane, and **as a headset's eye sees it** on a plane leaned
    /// by `lean` and pinned at `yaw` right and `pitch` up, a canvas pixel
    /// the angle the default 55 degrees gives it.
    fn seen(
        element: Element,
        places: Places,
        lean: Option<Lean>,
        yaw: f32,
        pitch: f32,
    ) -> ([f32; 3], [f32; 3]) {
        let h = crate::enhanced_hud::fitted_plane(element, places).unwrap();
        let pin = desktop_pin(h, element, places);
        let origin = apply(h, [0.0, 0.0]);
        let (cx, cy) = (DESKTOP.0 * 0.5, DESKTOP.1 * 0.5);
        let f = cy / (DESKTOP_FIELD_DEGREES * 0.5).to_radians().tan();
        // The pin's offset on the flat panel, which `desktop_pin` carries.
        let at = crate::enhanced_hud::vr_pivot((1920, 1080), element, places);
        let offset = [at[0] - origin[0], at[1] - origin[1]];
        let corners = corners_of(element, places);
        let desktop = corners.map(|c| {
            let p = apply(h, [offset[0] + c[0], offset[1] + c[1]]);
            [(p[0] - cx) / f, (p[1] - cy) / f]
        });
        assert!((apply(h, offset)[0] - pin[0]).abs() < 1e-3);
        let (sy, cyaw) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        let toward = [cp * sy, -sp, cp * cyaw];
        let right = [cyaw, 0.0, -sy];
        let down = [sp * sy, cp, sp * cyaw];
        let lean = lean.unwrap_or(Lean::FACING);
        let out = |v: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|k| right[k] * v[0] + down[k] * v[1] + toward[k] * v[2])
        };
        let (a, d) = (out(lean.across), out(lean.down));
        let k = 2.0 * 27.5_f32.to_radians().tan() / 1280.0;
        let headset = corners.map(|c| {
            let p: [f32; 3] = std::array::from_fn(|i| toward[i] + (a[i] * c[0] + d[i] * c[1]) * k);
            [p[0] / p[2], p[1] / p[2]]
        });
        (shape(desktop), shape(headset))
    }

    /// **Each panel reads at the headset's place as the desktop draws it**
    /// (B6, the owner's Q2): with the lean read for its place, the rows of
    /// the Active weapons table rise to the right as the desktop's do, the
    /// Quiet table's fall, and the lance list's run as its own; each within
    /// 2 degrees of the desktop's slopes and 6% of its edges' ratio.
    /// **The control**: B5's lean, read at the desktop's corner, turns the
    /// Active table's rows down to the right, as the Quiet table's run on
    /// the desktop; that is the fault the owner saw. Printed as evidence.
    #[test]
    fn each_panel_reads_at_its_place_as_the_desktop_draws_it() {
        let cases = [
            (
                "active weapons",
                Element::Weapons,
                Places::ACTIVE,
                13.5,
                -2.0,
            ),
            ("quiet weapons", Element::Weapons, Places::QUIET, 13.5, -2.0),
            ("lance list", Element::Lance, Places::ACTIVE, -27.5, -2.0),
        ];
        for (what, element, places, yaw, pitch) in cases {
            let placed = Rule::Placed.lean(element, places, yaw, pitch).unwrap();
            let corner = Rule::Corner.lean(element, places, yaw, pitch).unwrap();
            let (desktop, headset) = seen(element, places, Some(placed), yaw, pitch);
            let (_, b5) = seen(element, places, Some(corner), yaw, pitch);
            let (_, flat) = seen(element, places, None, yaw, pitch);
            let [r, u, roll] = placed.angles();
            println!(
                "b6 lean: {what:<14} placed {:5.1} deg (normal {r:+5.1} right {u:+5.1} up, roll {roll:+5.1}); corner {:5.1}",
                placed.degrees(),
                corner.degrees()
            );
            for (name, s) in [
                ("desktop", desktop),
                ("placed", headset),
                ("corner (B5)", b5),
                ("flat (N20)", flat),
            ] {
                println!(
                    "b6 lean:   {name:<12} top {:+5.1}  bottom {:+5.1}  right/left {:.3}",
                    s[0], s[1], s[2]
                );
            }
            assert!(
                (headset[0] - desktop[0]).abs() < 2.0 && (headset[1] - desktop[1]).abs() < 2.0,
                "{what}: {desktop:?} {headset:?}"
            );
            assert!(
                (headset[2] / desktop[2] - 1.0).abs() < 0.06,
                "{what}: {desktop:?} {headset:?}"
            );
            assert!(dot(placed.across, placed.down).abs() < 1e-5);
            assert!(placed.normal[2] > 0.0);
        }
        // The control: B5's lean turns the Active table's rows the other way.
        let corner = Rule::Corner
            .lean(Element::Weapons, Places::ACTIVE, 13.5, -2.0)
            .unwrap();
        let (desktop, b5) = seen(Element::Weapons, Places::ACTIVE, Some(corner), 13.5, -2.0);
        assert!(
            desktop[0] > 4.0 && b5[0] < 0.0 && b5[1] < -5.0,
            "{desktop:?} {b5:?}"
        );
        // Off, nothing leans.
        assert!(
            Rule::Off
                .lean(Element::Weapons, Places::ACTIVE, 13.5, -2.0)
                .is_none()
        );
        assert_eq!(Rule::parse("corner"), Some(Rule::Corner));
        // B7: unset is the owner's; every older word keeps its meaning.
        assert_eq!(Rule::parse(""), Some(Rule::Owner));
        assert_eq!(Rule::parse("owner"), Some(Rule::Owner));
        for word in ["on", "1", "placed"] {
            assert_eq!(Rule::parse(word), Some(Rule::Placed), "{word}");
        }
        assert_eq!(Rule::parse("off"), Some(Rule::Off));
        assert_eq!(Rule::parse("sideways"), None);
        for rule in [Rule::Owner, Rule::Placed, Rule::Corner, Rule::Off] {
            assert_eq!(Rule::parse(rule.word()), Some(rule));
        }
        // Read from a fitted plane, the owner's rule is B6's.
        assert_eq!(
            Rule::Owner.lean(Element::Weapons, Places::ACTIVE, 13.5, -2.0),
            Rule::Placed.lean(Element::Weapons, Places::ACTIVE, 13.5, -2.0)
        );
    }

    /// **A leaned plane keeps its pin and its scale**: the pin's point does
    /// not move, its axes keep their lengths and stay square, its normal is
    /// the lean's in the plane's axes, and facing changes nothing.
    #[test]
    fn a_leaned_plane_turns_about_its_pin() {
        let plane = Plane {
            origin: Vec3::new(-640.0, 540.0, -1000.0),
            right: Vec3::new(1.0, 0.0, 0.0),
            down: Vec3::new(0.0, -1.0, 0.0),
        };
        let pin = [900.0, 300.0];
        let at = |p: &Plane, q: [f32; 2]| {
            Vec3::new(
                p.origin.x + p.right.x * q[0] + p.down.x * q[1],
                p.origin.y + p.right.y * q[0] + p.down.y * q[1],
                p.origin.z + p.right.z * q[0] + p.down.z * q[1],
            )
        };
        let same = leaned(&plane, pin, Lean::FACING);
        assert!(same.origin.minus(plane.origin).length() < 1e-3);
        let h = crate::enhanced_hud::fitted_plane(Element::Weapons, Places::ACTIVE).unwrap();
        let lean = Lean::of_fitted(h).unwrap();
        let turned = leaned(&plane, pin, lean);
        assert!(at(&turned, pin).minus(at(&plane, pin)).length() < 1e-2);
        assert!((turned.right.length() - 1.0).abs() < 1e-5);
        assert!((turned.down.length() - 1.0).abs() < 1e-5);
        assert!(turned.right.dot(turned.down).abs() < 1e-5);
        // The plane faced -Z (its ahead); the lean's normal is in its axes
        // right (+X), down (-Y), ahead (-Z).
        let n = turned.right.cross(turned.down).normalised();
        let expected = Vec3::new(lean.normal[0], -lean.normal[1], -lean.normal[2]);
        assert!(n.minus(expected).length() < 1e-4, "{n:?} {expected:?}");
        // Its far right end comes toward the eye (the target panel's lean):
        // a point to the pin's right is nearer than the pin.
        let right_end = at(&turned, [pin[0] + 300.0, pin[1]]);
        assert!(right_end.z > at(&turned, pin).z, "{right_end:?}");
    }
}
