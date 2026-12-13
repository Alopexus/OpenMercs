//! **Where an actor target's box, its pane and its lead marker are
//! centred** (wave 4, N03; `docs/behavior/hud.md`, *The target boxes*).
//!
//! Both original builds centre an actor's box on the projection of the
//! object's own position (`0x10033E92`; the 8-bit build's `0x10025A90`),
//! sized by `+0xE1C` at that depth. That position is the origin the physical
//! update writes, `MGEO` field 0 over the support (`0x1003985B`; the 8-bit
//! `0x10029D4E`), which is where the model's root is drawn.
//!
//! **This project's positions are not that origin**, and the box was placed
//! as if every one were a Mech's feet: half an extent above it. A vehicle's
//! position is its model's frame (`mercs_sim::mech::ChassisSpec::rest_height`),
//! the root's authored height below the origin, so `AIRCRFTA`, a helicopter
//! whose field 0 and root are both 10,000, rests its frame on the ground and
//! hangs its model 10,031..10,495 above it; its box sat on the ground. The
//! owner's report of 2026-10-05.
//!
//! - [`Anchor::Origin`], the default in every preset: a vehicle of raw class
//!   2, 4, 5 or 8 is centred on its origin, `position + origin_lift`
//!   (`MechState::origin_lift`). A Mech keeps half its extent above its
//!   feet, the stand-in `Client::chassis_extent` documents.
//! - [`Anchor::Middle`], `MERCS_TARGET_ANCHOR=middle`: half an extent above
//!   every position, as this client placed it before.
//!
//! A static's box is not changed here (it is centred over its placement's
//! origin, where the original takes its node's sphere): see the census in
//! `mercs-app/tests/integration/airborne_targets.rs`.
//!
//! **The box's size** is the extent at the point's depth, as both
//! original builds measure it, from every bearing ([`Size::Depth`], wave 5,
//! A7). Before A7 this client moved the point along world `x` and measured
//! the projected step, so a target due east or west of the eye drew the
//! eight-pixel floor whatever its size or range; `MERCS_ACTOR_BOX=axis`
//! keeps that as the control ([`Size::Axis`]).
//!
//! Presentation only: the simulation's aim, target and lock never read it.

use std::sync::atomic::{AtomicU8, Ordering};

use mercs_render::hud::TargetScreen;
use mercs_render::math::{Mat4, Vec3};

/// The lever.
pub const LEVER: &str = "MERCS_TARGET_ANCHOR";

/// Where a target's box is centred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// The original's: a vehicle's origin.
    Origin,
    /// Half an extent above every position, as before wave 4.
    Middle,
}

impl Anchor {
    /// The lever's word, for the load log.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Origin => "origin",
            Self::Middle => "middle",
        }
    }
}

/// The anchor this flight takes, read once.
#[must_use]
pub fn anchor() -> Anchor {
    static ANCHOR: std::sync::OnceLock<Anchor> = std::sync::OnceLock::new();
    *ANCHOR.get_or_init(|| parse(std::env::var(LEVER).ok().as_deref()))
}

fn parse(value: Option<&str>) -> Anchor {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("middle" | "legacy" | "off" | "0") => Anchor::Middle,
        _ => Anchor::Origin,
    }
}

/// What a target is centred on, in world units, and the half extent its box
/// is sized by at that depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Centre {
    pub point: Vec3,
    pub extent: f32,
}

/// An actor's centre: `position`, its half `extent`, and `origin_lift` for a
/// vehicle drawn from its model's frame (`None` for a Mech or an
/// emplacement, whose position is its feet).
#[must_use]
pub fn actor(position: Vec3, extent: f32, origin_lift: Option<f32>, anchor: Anchor) -> Centre {
    let lift = match (anchor, origin_lift) {
        (Anchor::Origin, Some(lift)) => lift,
        _ => extent,
    };
    Centre {
        point: Vec3::new(position.x, position.y + lift, position.z),
        extent,
    }
}

/// The size rule's lever (wave 5, A7).
pub const SIZE_LEVER: &str = "MERCS_ACTOR_BOX";

/// **How a box's half-size is measured** (wave 5, A7; the owner's Q23 of
/// stage 2b: "Yes, fix it in both presets").
///
/// Both original builds size an actor's box by its extent over its depth:
/// the 16-bit actor arm (`0x10033E92`) projects the object's position
/// through `0x1006ABCD`, which writes the point's **view depth** (the eye's
/// forward row, `0x1006AC54`-`0x1006AC7C`) back into its `z`, and takes
/// `camera+0x94 x +0xE1C / depth` (`0x10033F67`-`0x10033F87`); the 8-bit
/// arm (`0x10025A90`) does the same in fixed point through `0x1005F550`
/// (`0x10025B38`-`0x10025B67`: `imul`, `shrd 8`, `idiv` by the depth,
/// `sar 6`, the static arm's own sequence less its halving). Neither arm
/// bounds or floors the result. So the box is the same size from every
/// bearing at one range, in both builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// The original's, the default in every preset: the extent at the
    /// point's depth.
    Depth,
    /// This client's before A7, the control: the point moved along world
    /// `x`, so a target due east or west of the eye draws the eight-pixel
    /// floor whatever its size.
    Axis,
}

impl Size {
    /// Both rules, in the order a review draws them.
    pub const ALL: [Self; 2] = [Self::Axis, Self::Depth];

    /// The lever's word, for the load log and a review's file names.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Depth => "depth",
            Self::Axis => "axis",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Depth => 1,
            Self::Axis => 2,
        }
    }

    fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Depth),
            2 => Some(Self::Axis),
            _ => None,
        }
    }
}

fn parse_size(value: Option<&str>) -> Size {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("axis" | "legacy" | "before" | "x") => Size::Axis,
        _ => Size::Depth,
    }
}

/// A review's override, which wins over the lever (0: none).
static SIZE_OVERRIDE: AtomicU8 = AtomicU8::new(0);

/// The size rule this flight takes: a review's override, else the lever,
/// read once.
#[must_use]
pub fn size() -> Size {
    if let Some(size) = Size::from_code(SIZE_OVERRIDE.load(Ordering::Relaxed)) {
        return size;
    }
    static LEVERED: std::sync::OnceLock<Size> = std::sync::OnceLock::new();
    *LEVERED.get_or_init(|| parse_size(std::env::var(SIZE_LEVER).ok().as_deref()))
}

/// Size every box by `size` until set again; `None` returns to the lever.
/// For the side by side review only.
pub fn set_size_override(size: Option<Size>) {
    SIZE_OVERRIDE.store(size.map_or(0, Size::code), Ordering::Relaxed);
}

/// The floor's lever (wave 5, B8).
pub const FLOOR_LEVER: &str = "MERCS_TARGET_BOX_FLOOR";

/// **Whether a box's half-size has a floor** (wave 5, B8; the owner's Q16
/// of stage 3, 2026-10-16: "Sounds good. we'll follow the original under
/// classic.").
///
/// Neither original arm floors the half-size: the 16-bit actor arm
/// (`0x10033E92`) takes `camera+0x94 × +0xE1C / depth` in floating point
/// (`0x10033F67`-`0x10033F87`) and blits the four corner shapes at the
/// point `±` it, each rounded by `_ftol` (`0x1003402B`-`0x100340E3`); the
/// 8-bit arm (`0x10025A90`) the same in integers (`0x10025B38`-`0x10025B67`,
/// the corners at `0x10025BEE`-`0x10025C40`). So a far target's four
/// corners close in until they meet. This client held the half at eight
/// pixels at least (and the original HUD's drawing at two).
///
/// **The floor follows the HUD the flight draws**, the presentation's
/// `hud` column (`Presentation::hud`, stored since `RULE` version 11): the
/// original's HUD, Classic's column, has none ([`Floor::Original`]); the
/// Enhanced HUD keeps this client's eight ([`Floor::Eight`]), which its own
/// brackets (22 to 60 pixels) never reach anyway. No new `RULE` version: the
/// box is drawn from the simulation's state and nothing reads it back, so
/// it reaches no recording. `MERCS_TARGET_BOX_FLOOR=8` (or `none`) overrides
/// it for a flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    /// The original's: none.
    Original,
    /// This client's eight pixels.
    Eight,
}

impl Floor {
    /// The fewest pixels a box's half-size takes.
    #[must_use]
    pub fn pixels(self) -> i32 {
        match self {
            Self::Original => 0,
            Self::Eight => 8,
        }
    }

    /// The lever's word, for the load log.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Original => "none",
            Self::Eight => "8",
        }
    }
}

fn parse_floor(value: Option<&str>) -> Option<Floor> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("none" | "original" | "off" | "0") => Some(Floor::Original),
        Some("8" | "eight" | "on" | "kept") => Some(Floor::Eight),
        _ => None,
    }
}

/// **The floor this flight's box takes**: the lever's where it reads, else
/// the HUD's ([`Floor`]): none under the original's HUD, eight under the
/// Enhanced HUD. Said once a flight.
#[must_use]
pub fn floor() -> Floor {
    static LEVERED: std::sync::OnceLock<Option<Floor>> = std::sync::OnceLock::new();
    let levered = *LEVERED.get_or_init(|| parse_floor(std::env::var(FLOOR_LEVER).ok().as_deref()));
    let enhanced = crate::enhanced_hud::enabled();
    let floor = levered.unwrap_or_else(|| floor_for(enhanced));
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| {
        println!(
            "hud: a target box's floor is {} ({}; {FLOOR_LEVER})",
            floor.word(),
            match levered {
                Some(_) => "the lever's",
                None if enhanced => "the Enhanced HUD's: this client's eight pixels",
                None => "the original's HUD: none, as both builds draw it",
            }
        );
    });
    floor
}

/// The floor the HUD takes: eight under the Enhanced HUD, none under the
/// original's.
#[must_use]
pub fn floor_for(enhanced_hud: bool) -> Floor {
    if enhanced_hud {
        Floor::Eight
    } else {
        Floor::Original
    }
}

/// Where a target centred on `centre` goes on a frame of this size through
/// `mvp`, by the flight's [`size`] rule and [`floor`]: see [`screen_by`].
#[must_use]
pub fn screen(mvp: Mat4, centre: Centre, width: u32, height: u32) -> Option<TargetScreen> {
    screen_by(mvp, centre, width, height, size(), floor())
}

/// Where a target centred on `centre` goes on a frame of this size through
/// `mvp`: its point projected, with the box's half-size its extent at that
/// depth (`camera+0x94 × extent / depth`, [`Size`]), held at `floor`'s
/// pixels at least (this client's eight under the Enhanced HUD; neither
/// original arm has one, [`Floor`]), or the edge point the original clamps
/// an off-screen target to. Each eye of a stereo frame calls it with its
/// own `mvp`.
#[must_use]
pub fn screen_by(
    mvp: Mat4,
    centre: Centre,
    width: u32,
    height: u32,
    size: Size,
    floor: Floor,
) -> Option<TargetScreen> {
    let Centre { point, extent } = centre;
    let clip = mvp.transform_point(point);
    let (w, h) = (width as i32, height as i32);
    if clip[3] <= 0.0 {
        // Behind the camera: the original clamps the projection, which
        // lands on the side the target is on.
        let x = if clip[0] < 0.0 { 0 } else { w - 1 };
        return Some(TargetScreen::OffScreen { x, y: h / 2 });
    }
    let (x, y) = crate::project(mvp, point, width, height)?;
    if x < 0 || y < 0 || x >= w || y >= h {
        return Some(TargetScreen::OffScreen {
            x: x.clamp(0, w - 1),
            y: y.clamp(0, h - 1),
        });
    }
    // The extent is a **half** extent, so the box is about the size of the
    // target.
    let half = match size {
        Size::Depth => depth_half(mvp, centre, width, height).unwrap_or(8),
        Size::Axis => crate::project(
            mvp,
            Vec3::new(point.x + extent, point.y, point.z),
            width,
            height,
        )
        .map_or(8, |(ex, _)| (ex - x).abs()),
    }
    .max(floor.pixels());
    Some(TargetScreen::OnScreen { x, y, half })
}

/// **The extent's projected size at the centre's depth**, in pixels: the
/// point moved along the eye's horizontal right (`mvp`'s depth row crossed
/// with up), a direction the depth does not change, so the projected
/// distance is `focal × extent / depth` whatever the bearing, the pitch or
/// (in a headset) the roll. A6 built it for the statics' sphere rule
/// (`crate::static_box`); the actors' box takes it since A7.
pub(crate) fn depth_half(mvp: Mat4, centre: Centre, width: u32, height: u32) -> Option<i32> {
    let m = mvp.0;
    let forward = Vec3::new(m[12], m[13], m[14]);
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    let length = right.dot(right).sqrt();
    let right = if length > 1e-6 {
        Vec3::new(right.x / length, 0.0, right.z / length)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let p = centre.point;
    let (x0, y0) = crate::project(mvp, p, width, height)?;
    let moved = Vec3::new(
        p.x + right.x * centre.extent,
        p.y,
        p.z + right.z * centre.extent,
    );
    let (x1, y1) = crate::project(mvp, moved, width, height)?;
    let (dx, dy) = ((x1 - x0) as f32, (y1 - y0) as f32);
    Some(dx.hypot(dy).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `AIRCRFTA` as the census measures it
    /// (`mercs-app/tests/integration/airborne_targets.rs`): field 0 and its
    /// root both 10,000, so its frame rests on the support and its model
    /// spans 10,031..10,495 of it; `+0xE1C` 1,000.
    const HOVERING: f32 = 10_000.0;
    const SPAN: (f32, f32) = (10_031.0, 10_495.0);
    const EXTENT: f32 = 1_000.0;

    #[test]
    fn the_lever_reads_both_ways() {
        assert_eq!(parse(None), Anchor::Origin);
        assert_eq!(parse(Some("origin")), Anchor::Origin);
        assert_eq!(parse(Some("garbage")), Anchor::Origin);
        for word in ["middle", " Middle ", "legacy", "off", "0"] {
            assert_eq!(parse(Some(word)), Anchor::Middle, "{word:?}");
        }
    }

    /// A helicopter is centred on its origin, where its root is drawn, and
    /// not half an extent over the ground below it.
    #[test]
    fn a_hovering_vehicle_is_centred_on_its_origin() {
        let ground = Vec3::new(1_000.0, 250.0, -3_000.0);
        let centre = actor(ground, EXTENT, Some(HOVERING), Anchor::Origin);
        assert_eq!(centre.point, Vec3::new(1_000.0, 250.0 + HOVERING, -3_000.0));
        assert_eq!(centre.extent, EXTENT, "the box keeps its size");
        let before = actor(ground, EXTENT, Some(HOVERING), Anchor::Middle);
        assert_eq!(before.point.y, 1_250.0, "the lever restores the old centre");
    }

    /// A Mech has no origin lift: half its extent over its feet, either way.
    #[test]
    fn a_mech_keeps_its_middle() {
        let feet = Vec3::new(0.0, 100.0, 0.0);
        for anchor in [Anchor::Origin, Anchor::Middle] {
            assert_eq!(actor(feet, 500.0, None, anchor).point.y, 600.0);
        }
    }

    /// One eye's view-projection, looking along `forward` from `eye`.
    fn eye_mvp(eye: Vec3, forward: Vec3, size: (u32, u32)) -> Mat4 {
        Mat4::perspective(
            60f32.to_radians(),
            size.0 as f32 / size.1 as f32,
            10.0,
            1_000_000.0,
        )
        .multiply(Mat4::look_along(eye, forward, Vec3::new(0.0, 1.0, 0.0)))
    }

    fn on_screen(screen: Option<TargetScreen>) -> (i32, i32, i32) {
        match screen {
            Some(TargetScreen::OnScreen { x, y, half }) => (x, y, half),
            other => panic!("expected the box on screen, got {other:?}"),
        }
    }

    /// Where the box is on a frame, and the rows of the model's top, middle
    /// and bottom, the model's frame at `frame`.
    fn boxed(
        mvp: Mat4,
        frame: Vec3,
        anchor: Anchor,
        size: (u32, u32),
    ) -> ((i32, i32, i32), [i32; 3]) {
        let row = |y: f32| {
            crate::project(
                mvp,
                Vec3::new(frame.x, frame.y + y, frame.z),
                size.0,
                size.1,
            )
            .expect("in front")
            .1
        };
        let rows = [row(SPAN.1), row((SPAN.0 + SPAN.1) / 2.0), row(SPAN.0)];
        let centre = actor(frame, EXTENT, Some(HOVERING), anchor);
        (on_screen(screen(mvp, centre, size.0, size.1)), rows)
    }

    /// Whether a box at row `y`, `half` either way, holds the model whose
    /// top, middle and bottom rows are `rows`: its middle inside the box, and
    /// the box over most of it.
    fn holds((_, y, half): (i32, i32, i32), [top, middle, bottom]: [i32; 3]) -> bool {
        (y - half..=y + half).contains(&middle) && y - half <= top + (bottom - top) / 4
    }

    /// **The box is on the hovering model in each eye**, and the old centre
    /// was below it: `AIRCRFTA` 200 m out, its frame on the ground, seen by
    /// two eyes 64 mm apart at the stand-in's 2364×2364 looking a little up
    /// at it, and by a desktop frame. The control is the old anchor, which
    /// must miss in every one.
    #[test]
    fn a_hovering_helicopter_is_boxed_on_its_model_in_both_eyes() {
        let frame = Vec3::new(41_000.0, 180.0, 90_000.0);
        let pilot = Vec3::new(41_000.0, 1_100.0, 70_000.0);
        let forward = Vec3::new(0.0, 0.3, 1.0);
        let views = [
            (Vec3::new(pilot.x - 3.2, pilot.y, pilot.z), (2_364, 2_364)),
            (Vec3::new(pilot.x + 3.2, pilot.y, pilot.z), (2_364, 2_364)),
            (pilot, (1_920, 1_080)),
        ];
        for (eye, size) in views {
            let mvp = eye_mvp(eye, forward, size);
            let (now, rows) = boxed(mvp, frame, Anchor::Origin, size);
            assert!(
                holds(now, rows),
                "{eye:?}: the box {now:?} misses the model's rows {rows:?}"
            );
            let column = crate::project(
                mvp,
                Vec3::new(frame.x, frame.y + HOVERING, frame.z),
                size.0,
                size.1,
            )
            .unwrap()
            .0;
            assert_eq!(now.0, column, "the box is over the model's own column");
            assert!(now.2 > 8, "the box is sized by the extent, not the floor");
            let centre = actor(frame, EXTENT, Some(HOVERING), Anchor::Middle);
            let before = match screen(mvp, centre, size.0, size.1) {
                Some(TargetScreen::OnScreen { x, y, half }) => (x, y, half),
                Some(TargetScreen::OffScreen { x, y }) => (x, y, 0),
                None => panic!("the old centre projects"),
            };
            assert!(
                !holds(before, rows),
                "the control: the old box {before:?} held {rows:?}"
            );
            assert!(before.1 > rows[2], "the old box was under the model");
        }
    }

    /// **The box follows the model as it flies**: frame after frame along a
    /// climbing pass across the view, the box holds the model in every one.
    #[test]
    fn the_box_follows_a_moving_helicopter() {
        let size = (1_920u32, 1_080u32);
        let mvp = eye_mvp(
            Vec3::new(0.0, 1_000.0, 0.0),
            Vec3::new(0.0, 0.25, 1.0),
            size,
        );
        for step in 0..40 {
            let t = step as f32 / 39.0;
            let frame = Vec3::new(-8_000.0 + 16_000.0 * t, 200.0 + 1_500.0 * t, 40_000.0);
            let (now, rows) = boxed(mvp, frame, Anchor::Origin, size);
            assert!(
                holds(now, rows),
                "step {step}: the box {now:?} misses {rows:?}"
            );
        }
    }

    #[test]
    fn the_size_lever_reads_both_ways() {
        assert_eq!(parse_size(None), Size::Depth);
        assert_eq!(parse_size(Some("depth")), Size::Depth);
        assert_eq!(parse_size(Some("garbage")), Size::Depth);
        for word in ["axis", " Axis ", "legacy", "before", "x"] {
            assert_eq!(parse_size(Some(word)), Size::Axis, "{word:?}");
        }
        for size in Size::ALL {
            assert_eq!(Size::from_code(size.code()), Some(size));
            assert_eq!(parse_size(Some(size.word())), size);
        }
        assert_eq!(Size::from_code(0), None);
    }

    /// **The box is the same size at bearings 0, 90, 180 and 270** at one
    /// range (the owner's Q23 of stage 2b), and it is the original's
    /// `focal × extent / depth`: a Mech's half extent 520 at 300 m, seen
    /// from each side, by a desktop frame looking a little down at it and
    /// by a stand-in eye at 2364×2364 with the head rolled. The control is
    /// the axis rule, which must collapse to the floor seen east or west.
    #[test]
    fn a_box_is_the_same_size_at_every_bearing() {
        let target = Vec3::new(41_000.0, 600.0, 90_000.0);
        let range = 30_000.0f32;
        let extent = 520.0f32;
        let views: [((u32, u32), f32); 2] = [((1_920, 1_080), 0.0), ((2_364, 2_364), 0.2)];
        for (size, roll) in views {
            // The original's `camera+0x94`, the focal length in pixels.
            let focal = (size.1 as f32 / 2.0) / 30f32.to_radians().tan();
            let expected = focal * extent / range;
            let mut depth = Vec::new();
            let mut axis = Vec::new();
            for bearing in [0.0f32, 90.0, 180.0, 270.0] {
                let b = bearing.to_radians();
                // The target lies on `bearing` from the eye (zero along +Z,
                // growing toward +X), level with it.
                let eye = Vec3::new(
                    target.x - b.sin() * range,
                    target.y,
                    target.z - b.cos() * range,
                );
                let forward = Vec3::new(b.sin(), 0.0, b.cos());
                let up = Vec3::new(roll.sin() * b.cos(), roll.cos(), -roll.sin() * b.sin());
                let mvp = Mat4::perspective(
                    60f32.to_radians(),
                    size.0 as f32 / size.1 as f32,
                    10.0,
                    1_000_000.0,
                )
                .multiply(Mat4::look_along(eye, forward, up));
                let centre = Centre {
                    point: target,
                    extent,
                };
                let by = |rule| screen_by(mvp, centre, size.0, size.1, rule, Floor::Eight);
                depth.push(on_screen(by(Size::Depth)).2);
                axis.push(on_screen(by(Size::Axis)).2);
            }
            for half in &depth {
                assert!(
                    (*half as f32 - expected).abs() <= 1.5,
                    "{size:?}: halves {depth:?} against the original's {expected:.1}"
                );
            }
            assert!(depth.iter().all(|h| *h > 8), "{depth:?}");
            assert_eq!(
                (axis[1], axis[3]),
                (8, 8),
                "the control: seen east or west the axis rule is the floor"
            );
            if roll == 0.0 {
                assert_eq!(
                    (axis[0], axis[2]),
                    (depth[0], depth[2]),
                    "seen along z they agree"
                );
            }
        }
    }

    /// **The floor follows the HUD** (B8, the owner's Q16 of stage 3): a
    /// Mech's half extent 520 at 1,500 m, its box 3 pixels half on a desktop
    /// frame by the original's rule, keeps them under the original's HUD
    /// (the corners close in) and is held at eight under the Enhanced HUD,
    /// as before; a near one is the same either way. The lever's words.
    #[test]
    fn the_floor_is_the_originals_under_its_hud_and_eight_under_the_enhanced() {
        assert_eq!(floor_for(false), Floor::Original);
        assert_eq!(floor_for(true), Floor::Eight);
        assert_eq!(parse_floor(None), None);
        assert_eq!(parse_floor(Some("garbage")), None);
        for word in ["none", " Original ", "off", "0"] {
            assert_eq!(parse_floor(Some(word)), Some(Floor::Original), "{word:?}");
        }
        for word in ["8", "eight", "on", "kept"] {
            assert_eq!(parse_floor(Some(word)), Some(Floor::Eight), "{word:?}");
        }
        for floor in [Floor::Original, Floor::Eight] {
            assert_eq!(parse_floor(Some(floor.word())), Some(floor));
        }
        let size = (1_920u32, 1_080u32);
        let eye = Vec3::new(0.0, 600.0, 0.0);
        let mvp = eye_mvp(eye, Vec3::new(0.0, 0.0, 1.0), size);
        let at = |metres: f32| Centre {
            point: Vec3::new(0.0, 600.0, metres * 100.0),
            extent: 520.0,
        };
        let half = |metres, floor| {
            on_screen(screen_by(
                mvp,
                at(metres),
                size.0,
                size.1,
                Size::Depth,
                floor,
            ))
            .2
        };
        let focal = 540.0 / 30f32.to_radians().tan();
        let expected = (focal * 520.0 / 150_000.0).round() as i32;
        assert_eq!(expected, 3);
        assert_eq!(half(1_500.0, Floor::Original), expected);
        assert_eq!(half(1_500.0, Floor::Eight), 8);
        assert_eq!(half(100.0, Floor::Original), half(100.0, Floor::Eight));
        assert!(half(100.0, Floor::Original) > 8);
    }

    /// A Mech's box is where the old rule put it, to the pixel.
    #[test]
    fn a_mechs_box_is_unchanged() {
        let size = (1_920u32, 1_080u32);
        let mvp = eye_mvp(Vec3::new(0.0, 900.0, 0.0), Vec3::new(0.2, -0.05, 1.0), size);
        let feet = Vec3::new(2_000.0, 0.0, 15_000.0);
        assert_eq!(
            screen(
                mvp,
                actor(feet, 520.0, None, Anchor::Origin),
                size.0,
                size.1
            ),
            screen(
                mvp,
                actor(feet, 520.0, None, Anchor::Middle),
                size.0,
                size.1
            )
        );
    }
}
