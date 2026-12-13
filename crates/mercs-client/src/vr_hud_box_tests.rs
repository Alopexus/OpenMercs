//! B8's target marks sized by angle: each rule's pen in the desktop's frame,
//! the stand-in's eye and the owner's Steam Frame eye, the angles the box's
//! corners and the lead marker take under each, and the lever's words. The
//! table each run prints is the measurement's evidence.

use super::*;
use crate::views::{Lens, Tangents};
use mercs_render::math::Vec3;
use mercs_render::overlay::Rect;

/// **The owner's Steam Frame**, its left eye as his trace of 2026-10-16
/// recorded it (`wave5-stage3-h-sig2scn1`, `e0_fov_*`, radians: left,
/// right, down, up), 2,364 pixels square.
const FRAME_LEFT: (f32, f32, f32, f32) = (-1.028_392_9, 0.881_573_7, -1.042_489_6, 0.867_089_6);

/// The stand-in's eye: 100 degrees across, square, 2,364 a side.
const STAND_IN_HALF: f32 = 50.0;
const SIDE: i32 = 2364;

fn eye(lens: Lens, side: i32) -> View {
    View {
        rect: Rect::new(0, 0, side, side),
        lens,
        forward: Vec3::new(0.0, 0.0, -1.0),
        up: Vec3::new(0.0, 1.0, 0.0),
        offset: Vec3::new(0.0, 0.0, 0.0),
        cockpit: None,
    }
}

fn frame_eye() -> View {
    let (l, r, d, u) = FRAME_LEFT;
    eye(Lens::OffAxis(Tangents::of_angles(l, r, d, u)), SIDE)
}

fn stand_in_eye() -> View {
    let t = STAND_IN_HALF.to_radians().tan();
    eye(
        Lens::OffAxis(Tangents {
            left: -t,
            right: t,
            down: -t,
            up: t,
        }),
        SIDE,
    )
}

fn span(view: &View) -> f32 {
    let t = view.lens.tangents();
    t.up - t.down
}

/// **Each rule means what it says**: on the desktop's own frame (1,080
/// lines over 60 degrees) the desktop's angle is a pen of exactly 1; in
/// any eye the desktop rule's corners subtend the desktop's angle, the head
/// HUD's rule the status HUD canvas's (0.76 of the desktop's at 55
/// degrees), and the eye rule is the height over 1,080, as before. The
/// control: the eye rule draws the owner's Frame 2.5 times the desktop's
/// angle, and the head HUD's rule a third of that.
#[test]
fn each_rule_sizes_the_marks_by_what_it_says() {
    let desktop_span = 2.0 * 30f32.to_radians().tan();
    assert!((Scale::Desktop(1.0).pen(1080, desktop_span, 55.0) - 1.0).abs() < 1e-5);
    assert!((Scale::Desktop(1.0).pen(1440, desktop_span, 55.0) - 1440.0 / 1080.0).abs() < 1e-5);
    for view in [frame_eye(), stand_in_eye()] {
        let (h, s) = (view.size().1, span(&view));
        let focal = h as f32 / s;
        let angle = |rule: Scale, px: f32| px * rule.pen(h, s, 55.0) / focal;
        let desktop = 22.0 / desktop_focal();
        assert!((angle(Scale::Desktop(1.0), 22.0) - desktop).abs() < 1e-6);
        assert!((angle(Scale::Desktop(0.5), 22.0) - desktop * 0.5).abs() < 1e-6);
        assert!((angle(Scale::Hud, 22.0) - 22.0 / hud_focal(55.0)).abs() < 1e-6);
        assert!((Scale::Hud.of_desktop(h, s, 55.0) - 0.7608).abs() < 1e-3);
        // The head HUD's scale follows the HUD's width.
        assert!(Scale::Hud.pen(h, s, 70.0) > Scale::Hud.pen(h, s, 55.0));
        assert!((Scale::Eye.pen(h, s, 55.0) - h as f32 / 1080.0).abs() < 1e-6);
    }
    let frame = frame_eye();
    let before = Scale::Eye.of_desktop(SIDE as u32, span(&frame), 55.0);
    assert!((before - 2.50).abs() < 0.02, "{before}");
    let now = Scale::Hud.of_desktop(SIDE as u32, span(&frame), 55.0);
    assert!(now / before < 0.31, "{now} {before}");
}

/// **The measurement**, printed: for the desktop's frame, the stand-in's eye
/// and the owner's Frame, under each rule, the pen, the brackets' clamp
/// (22 to 60 desktop pixels) and the lead marker's ring (9) in degrees, and
/// a Mech's box at 100, 400 and 1,000 m (sig2scn1's Kitfox, its half
/// extent 600 units as `--probe vr-box-review` read it; the box's half the
/// original's extent over depth, then the brackets' clamp) in degrees and in
/// the eye's pixels.
#[test]
fn the_marks_measured_in_each_eye() {
    let extent_m = 6.0f32;
    let desktop_span = 2.0 * 30f32.to_radians().tan();
    let views: [(&str, u32, f32); 3] = [
        ("desktop 1920x1080, 60 degrees", 1080, desktop_span),
        (
            "stand-in eye 2364, 100 degrees",
            SIDE as u32,
            span(&stand_in_eye()),
        ),
        ("Steam Frame left eye 2364", SIDE as u32, span(&frame_eye())),
    ];
    for (name, h, s) in views {
        let focal = h as f32 / s;
        let rules: Vec<Scale> = if h == 1080 {
            vec![Scale::Desktop(1.0)]
        } else {
            vec![
                Scale::Eye,
                Scale::Desktop(1.4),
                Scale::Desktop(1.0),
                Scale::Hud,
            ]
        };
        for rule in rules {
            let pen = rule.pen(h, s, 55.0);
            let deg = |px: f32| (px / focal).atan().to_degrees();
            let boxes: Vec<String> = [100.0f32, 400.0, 1000.0]
                .iter()
                .map(|m| {
                    let half = (focal * extent_m / m).max(8.0);
                    let drawn = half.clamp(BRACKETS_PX.0 * pen, BRACKETS_PX.1 * pen);
                    format!("{m:.0} m {:.2} deg ({drawn:.0} px)", deg(drawn))
                })
                .collect();
            println!(
                "b8 box: {name:<31} {:<8} pen {pen:5.3} = {:4.2} of the desktop's angle; brackets {:.2} to {:.2} deg, lead ring {:.2} deg; {}",
                rule.word(),
                pen * desktop_focal() / focal,
                deg(BRACKETS_PX.0 * pen),
                deg(BRACKETS_PX.1 * pen),
                deg(9.0 * pen),
                boxes.join(", ")
            );
        }
    }
}

/// **The lever's words**: unset, empty or `hud` the head HUD's scale;
/// `desktop` the desktop's angle; `eye` the control; a number within the
/// bounds that multiple of the desktop's angle; anything else said, with
/// the default standing.
#[test]
fn the_lever_reads_its_words() {
    for word in [None, Some(""), Some(" HUD "), Some("on")] {
        assert_eq!(Scale::parse(word), Ok(Scale::Hud), "{word:?}");
    }
    assert_eq!(Scale::parse(Some("desktop")), Ok(Scale::Desktop(1.0)));
    assert_eq!(Scale::parse(Some("Eye")), Ok(Scale::Eye));
    assert_eq!(Scale::parse(Some("off")), Ok(Scale::Eye));
    assert_eq!(Scale::parse(Some("1.4")), Ok(Scale::Desktop(1.4)));
    for bad in ["0.1", "9", "nan", "big"] {
        let said = Scale::parse(Some(bad)).expect_err(bad);
        assert!(said.contains(SCALE_ENV), "{said}");
    }
    for rule in [
        Scale::Hud,
        Scale::Desktop(1.0),
        Scale::Desktop(1.4),
        Scale::Eye,
    ] {
        assert_eq!(Scale::parse(Some(&rule.word())), Ok(rule));
    }
}

/// **The pen follows the rule in force**: forced on this thread, the eye's
/// pen is that rule's.
#[test]
fn the_pen_is_the_rule_in_force() {
    let frame = frame_eye();
    for rule in [Scale::Hud, Scale::Desktop(1.0), Scale::Eye] {
        force(Some(rule));
        assert_eq!(
            pen_for(&frame, 55.0),
            rule.pen(SIDE as u32, span(&frame), 55.0)
        );
    }
    force(None);
}
