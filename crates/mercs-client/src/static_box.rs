//! **Where a static's target box is drawn, and how big** (wave 5, A6; the
//! owner's Q6 of wave 4 and Q22 of stage 1: "If you recommend it, then ok.
//! perhaps give me several renders comparing the two target boxes side by
//! side before we commit to this though, I want to be sure").
//!
//! Both original builds draw a static's box from its node's world sphere,
//! which the actor arm never reads (`docs/behavior/hud.md`, *The target
//! boxes*):
//!
//! - **16-bit, `0x100340EF`**: `0x10003C5E(node +0x6C, &x, &y, &z)` returns
//!   the sphere's centre and radius (`+0x34..+0x3C`, `+0x40`); the centre is
//!   projected (`0x1006ABCD`) and the half-size is `camera+0x94 x radius /
//!   depth` (`0x100341D8`), **at most `camera+0x84 / 2`**
//!   (`0x100341ED`-`0x10034211`), and `+0x84` is half the view's width
//!   (`0x1006A8E2`-`0x1006A915`), so the box is at most half the view across.
//! - **8-bit, `0x10025C50`**: the same accessor (`0x10002510`), the same
//!   centre, the same cap (`0x10025D43`-`0x10025D4F`), and **half the
//!   radius** (`sar esi, 1` at `0x10025D16`). The 8-bit sphere is the same
//!   quantity (`0x100027A0`: the vertex box's middle and the furthest
//!   vertex's distance, `fsqrt` at `0x1000294E`).
//!
//! This client has drawn a static's box half an extent over its
//! placement's origin, the extent of whichever actor shares its slot number
//! or the 900 stand-in (`Client::chassis_extent`), a stand-in from before
//! the static arm was read. A5's census (`docs/world-assets/box-rules/`):
//! it covers a static whole 21% of the time; the 16-bit sphere 1,463 of
//! 1,467.
//!
//! **The sphere rule is the recovery** (Classic's, as Titanium draws it),
//! not an Enhanced departure, and **the default in both presets** since the
//! owner saw the side by side renders (`--probe static-box-review`),
//! 2026-10-15: "The sphere target boxes (16-bit titanium) are definitely the
//! best of the bunch and we should use that." The lever selects:
//!
//! - `MERCS_STATIC_BOX=sphere` (unset): the 16-bit build's;
//! - `sphere8`: the 8-bit build's, half the radius;
//! - `placement`: this client's stand-in before, the control.
//!
//! Presentation only: the simulation's aim, target and lock never read it.

use std::sync::atomic::{AtomicU8, Ordering};

use mercs_render::hud::TargetScreen;
use mercs_render::math::{Mat4, Vec3};
use mercs_sim::ai::{TargetFamily, TargetHandle};

use crate::Client;
use crate::target_anchor::{self, Centre};

/// The lever.
pub const LEVER: &str = "MERCS_STATIC_BOX";

/// A static's box rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// This client's stand-in: half an extent over the placement's origin.
    Placement,
    /// The 16-bit build's: the node's sphere, half-size its radius.
    Sphere,
    /// The 8-bit build's: the node's sphere, half-size half its radius.
    SphereHalf,
}

impl Rule {
    /// Every rule, in the order a review draws them.
    pub const ALL: [Self; 3] = [Self::Placement, Self::Sphere, Self::SphereHalf];

    /// The lever's word, for the load log and a review's file names.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Placement => "placement",
            Self::Sphere => "sphere",
            Self::SphereHalf => "sphere8",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Placement => 1,
            Self::Sphere => 2,
            Self::SphereHalf => 3,
        }
    }

    fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Placement),
            2 => Some(Self::Sphere),
            3 => Some(Self::SphereHalf),
            _ => None,
        }
    }

    /// The share of the sphere's radius the half-size takes, `None` for the
    /// placement rule.
    fn radius_share(self) -> Option<f32> {
        match self {
            Self::Placement => None,
            Self::Sphere => Some(1.0),
            Self::SphereHalf => Some(0.5),
        }
    }
}

fn parse(value: Option<&str>) -> Rule {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("placement" | "stand-in" | "before") => Rule::Placement,
        Some("sphere8" | "8" | "8-bit" | "half") => Rule::SphereHalf,
        _ => Rule::Sphere,
    }
}

/// A review's override, which wins over the lever (0: none).
static OVERRIDE: AtomicU8 = AtomicU8::new(0);

/// The rule this flight takes: a review's override, else the lever, read
/// once.
#[must_use]
pub fn rule() -> Rule {
    if let Some(rule) = Rule::from_code(OVERRIDE.load(Ordering::Relaxed)) {
        return rule;
    }
    static LEVERED: std::sync::OnceLock<Rule> = std::sync::OnceLock::new();
    *LEVERED.get_or_init(|| parse(std::env::var(LEVER).ok().as_deref()))
}

/// Draw every static box by `rule` until set again; `None` returns to the
/// lever. For the side by side review only.
pub fn set_override(rule: Option<Rule>) {
    OVERRIDE.store(rule.map_or(0, Rule::code), Ordering::Relaxed);
}

/// Where a centre goes on a frame through `mvp` under a sphere rule: its
/// point projected as [`target_anchor::screen`] projects it, and the
/// half-size **the original's, `camera+0x94 x radius / depth`**, whatever the
/// direction the target is seen from, held to a quarter of the frame's width
/// (the original's `camera+0x84 / 2`).
///
/// The point is moved along the eye's own horizontal right
/// ([`target_anchor::depth_half`]), a direction the depth does not change,
/// so the projected distance is the extent over the depth. Before A7 the
/// actors' box (and so the placement rule) moved it along world `x`, which
/// collapses to the eight-pixel floor for a target seen east or west of the
/// eye; that is [`target_anchor::Size::Axis`] now, a control.
#[must_use]
pub fn screen(mvp: Mat4, centre: Centre, width: u32, height: u32) -> Option<TargetScreen> {
    let cap = (width / 4).max(8) as i32;
    match target_anchor::screen(mvp, centre, width, height)? {
        TargetScreen::OnScreen { x, y, .. } => {
            let half = target_anchor::depth_half(mvp, centre, width, height).unwrap_or(8);
            Some(TargetScreen::OnScreen {
                x,
                y,
                half: half.clamp(8, cap),
            })
        }
        off => Some(off),
    }
}

impl Client {
    /// **A static's world sphere as its node carries it**, `+0x34..+0x3C` and
    /// `+0x40` (`MissionWorld::bodies`), carried by the path task that moves
    /// it if one does; `None` for anything not a placed static.
    pub(crate) fn static_sphere(&self, handle: TargetHandle) -> Option<(Vec3, f32)> {
        if handle.family() != Some(TargetFamily::StaticWorldObject) {
            return None;
        }
        let placed = self.placed_statics.iter().find(|p| p.handle == handle)?;
        let body = self
            .world
            .bodies
            .get(&(placed.resource.clone(), placed.placement_key))?;
        let first = self
            .static_faces
            .iter()
            .find(|e| e.handle == handle)
            .and_then(|entry| entry.standing.first())
            .map(|range| range.start);
        // A path task's carry, or a spin task's turn (W8, a turbine's blade).
        let carried = first.and_then(|first| {
            self.moving_faces
                .iter()
                .zip(&self.runtime.path_tasks)
                .find(|(moving, _)| moving.ranges.iter().any(|r| r.contains(&first)))
                .map(|(_, task)| task.carried)
                .or_else(|| self.turbines.carry_of(&self.runtime, first))
        });
        let centre = [
            f64::from(body.centre.x),
            f64::from(body.centre.y),
            f64::from(body.centre.z),
        ];
        let [x, y, z] = carried.map_or(centre, |carried| carried.apply(centre));
        Some((Vec3::new(x as f32, y as f32, z as f32), body.radius))
    }

    /// The held target's box under `rule` if it is a static and `rule` a
    /// sphere rule; `None` leaves it to the actor arm
    /// ([`target_anchor::screen`] over `Client::target_centre`).
    pub(crate) fn static_box_screen_under(
        &self,
        rule: Rule,
        mvp: Mat4,
        width: u32,
        height: u32,
    ) -> Option<Option<TargetScreen>> {
        let share = rule.radius_share()?;
        let handle = self.runtime.hud_target()?;
        let (point, radius) = self.static_sphere(handle)?;
        let centre = Centre {
            point,
            extent: radius * share,
        };
        Some(screen(mvp, centre, width, height))
    }

    /// [`Self::static_box_screen_under`] by the flight's [`rule`].
    pub(crate) fn static_box_screen(
        &self,
        mvp: Mat4,
        width: u32,
        height: u32,
    ) -> Option<Option<TargetScreen>> {
        self.static_box_screen_under(rule(), mvp, width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_reads_every_way_and_defaults_to_the_16_bit_sphere() {
        assert_eq!(parse(None), Rule::Sphere);
        assert_eq!(parse(Some("placement")), Rule::Placement);
        assert_eq!(parse(Some("garbage")), Rule::Sphere);
        for word in ["sphere", " Sphere ", "16", "original", "titanium"] {
            assert_eq!(parse(Some(word)), Rule::Sphere, "{word:?}");
        }
        for word in ["sphere8", "8-bit", "half"] {
            assert_eq!(parse(Some(word)), Rule::SphereHalf, "{word:?}");
        }
        for rule in Rule::ALL {
            assert_eq!(Rule::from_code(rule.code()), Some(rule));
            assert_eq!(parse(Some(rule.word())), rule);
        }
        assert_eq!(Rule::from_code(0), None);
    }

    /// The 8-bit rule is half the 16-bit one; the placement rule takes no
    /// sphere.
    #[test]
    fn the_radius_shares() {
        assert_eq!(Rule::Placement.radius_share(), None);
        assert_eq!(Rule::Sphere.radius_share(), Some(1.0));
        assert_eq!(Rule::SphereHalf.radius_share(), Some(0.5));
    }

    /// **The cap is a quarter of the frame's width**: a sphere that fills the
    /// view draws a box half the view across, as `camera+0x84 / 2` holds it.
    #[test]
    fn a_near_sphere_is_held_to_half_the_view() {
        let size = (1920u32, 1080u32);
        let mvp = Mat4::perspective(
            60f32.to_radians(),
            size.0 as f32 / size.1 as f32,
            1.0,
            1.0e6,
        )
        .multiply(Mat4::look_at(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let far = Centre {
            point: Vec3::new(0.0, 0.0, 100_000.0),
            extent: 1_000.0,
        };
        let near = Centre {
            point: Vec3::new(0.0, 0.0, 1_000.0),
            extent: 1_000.0,
        };
        let half = |centre| match screen(mvp, centre, size.0, size.1) {
            Some(TargetScreen::OnScreen { half, .. }) => half,
            other => panic!("{other:?}"),
        };
        let uncapped = |centre| match target_anchor::screen(mvp, centre, size.0, size.1) {
            Some(TargetScreen::OnScreen { half, .. }) => half,
            other => panic!("{other:?}"),
        };
        assert_eq!(half(far), uncapped(far), "a far box is not held");
        assert!(uncapped(near) > 480, "{}", uncapped(near));
        assert_eq!(half(near), 480, "a quarter of 1920");
    }

    /// **The half-size does not depend on the bearing**: a sphere seen along
    /// world `x` draws the box a sphere seen along `z` does, where the axis
    /// rule ([`target_anchor::Size::Axis`], the actors' box before A7)
    /// collapses to its floor.
    #[test]
    fn the_box_is_the_same_size_from_every_bearing() {
        let size = (1920u32, 1080u32);
        let lens = Mat4::perspective(60f32.to_radians(), 16.0 / 9.0, 1.0, 1.0e6);
        let at = |eye: Vec3| {
            let target = Vec3::new(0.0, 0.0, 0.0);
            let mvp = lens.multiply(Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0)));
            let centre = Centre {
                point: target,
                extent: 1_000.0,
            };
            let ours = match screen(mvp, centre, size.0, size.1) {
                Some(TargetScreen::OnScreen { half, .. }) => half,
                other => panic!("{other:?}"),
            };
            let axis = match target_anchor::screen_by(
                mvp,
                centre,
                size.0,
                size.1,
                target_anchor::Size::Axis,
                target_anchor::Floor::Eight,
            ) {
                Some(TargetScreen::OnScreen { half, .. }) => half,
                other => panic!("{other:?}"),
            };
            (ours, axis)
        };
        let (along_z, axis_z) = at(Vec3::new(0.0, 0.0, 30_000.0));
        let (along_x, axis_x) = at(Vec3::new(30_000.0, 0.0, 0.0));
        assert!((along_z - along_x).abs() <= 1, "{along_z} {along_x}");
        assert!((along_z - axis_z).abs() <= 1, "seen along z the two agree");
        assert_eq!(axis_x, 8, "the axis offset collapses seen along x");
        assert!(along_x > 20, "{along_x}");
    }
}
