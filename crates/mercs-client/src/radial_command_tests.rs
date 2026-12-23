//! The radial command overlay's model (ADR 0231): angle to sector, BACK's
//! slot, the hold and the tap, what a let-go, click or back does, the
//! unpickable cases, the levers, and the list's numbers it sends; and its
//! stills on the CPU's canvas when `MERCS_RADIAL_STILLS` names a folder.

use super::*;
use std::time::Duration;

fn mate(chassis: &str, pilot: &str, health: f32) -> Mate {
    Mate {
        filled: true,
        destroyed: false,
        chassis: chassis.into(),
        pilot: pilot.into(),
        health,
        command: cc::NO_COMMAND,
        status: "In Formation",
        engage: true,
    }
}

/// The board's lance: four points, a target, six formations, Wedge.
fn lance() -> Situation {
    let mut s = Situation {
        mates: [
            mate("CN9-A", "Waldron", 0.46),
            mate("JM6-S", "Freeman", 0.92),
            mate("FSH-9", "Coyote", 0.81),
            mate("HBK-4G", "Kerr", 0.23),
        ],
        has_target: true,
        formations: 6,
        formation: Some(5),
    };
    s.mates[1].command = 3;
    s
}

/// A pointer at `degrees` clockwise from twelve, `r` px out.
fn pointing(degrees: f32, r: f32) -> [f32; 2] {
    let a = degrees.to_radians();
    [r * a.sin(), -r * a.cos()]
}

#[test]
fn the_lance_ring_picks_by_angle_clockwise_from_the_top_past_the_dead_zone() {
    let names: Vec<_> = (0..6)
        .map(|k| sector_at(pointing(60.0 * k as f32, 60.0), Level::Lance, 40.0))
        .collect();
    assert_eq!(names, (0..6).map(Some).collect::<Vec<_>>());
    // Each sector's edges: 29 degrees either side is still its own.
    assert_eq!(sector_at(pointing(29.0, 60.0), Level::Lance, 40.0), Some(0));
    assert_eq!(sector_at(pointing(31.0, 60.0), Level::Lance, 40.0), Some(1));
    assert_eq!(
        sector_at(pointing(-29.0, 60.0), Level::Lance, 40.0),
        Some(0)
    );
    assert_eq!(
        sector_at(pointing(-31.0, 60.0), Level::Lance, 40.0),
        Some(5)
    );
    // The dead zone sends nothing, at any angle.
    for degrees in [0.0, 100.0, 250.0] {
        assert_eq!(sector_at(pointing(degrees, 39.0), Level::Lance, 40.0), None);
    }
    assert_eq!(sector_at([0.0, 0.0], Level::Lance, 40.0), None);
}

#[test]
fn back_stands_where_the_pilot_came_from() {
    // Point 3 is the lance ring's third sector, at 120 degrees: its ring's
    // BACK is there, so the pointer still resting there is on BACK.
    for (level, from) in [
        (Level::Orders(cc::ALL_POINTS), 0.0),
        (Level::Orders(1), 60.0),
        (Level::Orders(2), 120.0),
        (Level::Orders(3), 180.0),
        (Level::Orders(4), 240.0),
        (Level::Formations, 300.0),
    ] {
        assert_eq!(
            sector_at(pointing(from, 60.0), level, 40.0),
            Some(0),
            "{level:?}"
        );
        // The six follow clockwise, a seventh of a turn apart.
        let step = 360.0 / 7.0;
        for k in 1..7 {
            assert_eq!(
                sector_at(pointing(from + step * k as f32, 60.0), level, 40.0),
                Some(k),
                "{level:?} {k}"
            );
        }
    }
}

#[test]
fn a_tap_leaves_the_ring_open_and_a_hold_picks_on_the_let_go() {
    let now = Instant::now();
    let mut tap = Radial::opened(Mode::Held(now), now, false);
    assert!(tap.tapped(now + Duration::from_millis(150)), "under 0.2 s");
    assert_eq!(tap.mode, Mode::Tap);
    let mut hold = Radial::opened(Mode::Held(now), now, false);
    assert!(!hold.tapped(now + Duration::from_millis(250)));
    assert_eq!(hold.mode, Mode::Held(now), "the caller picks");
    let mut open = Radial::opened(Mode::Tap, now, true);
    assert!(
        open.tapped(now + Duration::from_secs(3)),
        "a tap-mode ring stays"
    );
}

#[test]
fn letting_go_sends_on_a_second_ring_and_closes_on_the_lance_ring() {
    let s = lance();
    // The lance ring: a let-go anywhere closes, sending nothing.
    for sector in [None, Some(0), Some(2), Some(5)] {
        assert_eq!(on_release(&s, Level::Lance, sector), Pick::Close);
    }
    // Point 3's ring: Join Formation (the third order) is sent as the list's 3.
    let point = Level::Orders(2);
    assert_eq!(on_release(&s, point, Some(3)), Pick::Send(3));
    assert_eq!(on_release(&s, point, Some(0)), Pick::Close, "on BACK");
    assert_eq!(on_release(&s, point, None), Pick::Close, "in the dead zone");
    // Change Formation's: Line Abreast, the third, is the list's row 4.
    assert_eq!(on_release(&s, Level::Formations, Some(3)), Pick::Send(4));
}

#[test]
fn a_click_opens_a_points_ring_sends_or_goes_back() {
    let s = lance();
    assert_eq!(
        on_click(&s, Level::Lance, Some(2)),
        Pick::Open(3),
        "Point 3"
    );
    assert_eq!(
        on_click(&s, Level::Lance, Some(0)),
        Pick::Open(1),
        "Command All"
    );
    assert_eq!(
        on_click(&s, Level::Lance, Some(5)),
        Pick::Open(6),
        "Change Formation"
    );
    assert_eq!(on_click(&s, Level::Lance, None), Pick::Nothing);
    assert_eq!(on_click(&s, Level::Orders(2), Some(0)), Pick::Back);
    assert_eq!(
        on_click(&s, Level::Orders(2), Some(2)),
        Pick::Send(2),
        "Attack"
    );
    assert_eq!(on_back(Level::Orders(2)), Pick::Back);
    assert_eq!(on_back(Level::Formations), Pick::Back);
    assert_eq!(on_back(Level::Lance), Pick::Close);
}

/// **A pick is the list's number key**: the lance ring's numbers are the
/// list's rows (Command All 1, Points 2 to 5, Change Formation 6), a point's
/// ring sends each order's own command, and Change Formation's rows are
/// numbered from 2, as `Client::command_menu_number` takes them.
#[test]
fn every_sector_sends_the_number_the_list_takes() {
    let lance: Vec<_> = (0..6).map(|i| Level::Lance.number(i)).collect();
    assert_eq!(lance, [1, 2, 3, 4, 5, 6].map(Some));
    for i in 1..=4 {
        let number = Level::Lance.number(i).unwrap();
        assert_eq!(
            cc::slot_for_point_number(i32::from(number)),
            Some(i as i32),
            "the sector of Point {number} commands its slot"
        );
        assert_eq!(Level::Orders(i as i32).came_from(), i);
    }
    for (index, order) in cc::ORDERS.iter().enumerate() {
        assert_eq!(
            Level::Orders(2).number(index + 1),
            Some(order.command as u8)
        );
    }
    for k in 0..cc::SELECTABLE_FORMATIONS {
        assert_eq!(Level::Formations.number(k + 1), Some(k as u8 + 2));
    }
    assert_eq!(Level::Orders(2).number(0), None, "BACK sends nothing");
}

/// Audit step: 3 tests folded into one; each block is one of them, named in its
/// assertion messages.
#[test]
fn a_sector_that_cannot_be_taken_is_not_picked() {
    // a_destroyed_lancemate_and_an_empty_point_cannot_be_picked
    {
        let mut s = lance();
        s.mates[2].destroyed = true;
        s.mates[2].status = "Destroyed";
        s.mates[3].filled = false;
        assert!(
            !s.pickable(Level::Lance, 3),
            "a_destroyed_lancemate_and_an_empty_point_cannot_be_picked: Point 4 destroyed"
        );
        assert!(
            !s.pickable(Level::Lance, 4),
            "a_destroyed_lancemate_and_an_empty_point_cannot_be_picked: Point 5 absent"
        );
        assert_eq!(
            on_click(&s, Level::Lance, Some(3)),
            Pick::Nothing,
            "a_destroyed_lancemate_and_an_empty_point_cannot_be_picked"
        );
        assert!(
            s.pickable(Level::Lance, 0),
            "a_destroyed_lancemate_and_an_empty_point_cannot_be_picked: Command All, with living points"
        );
        // A point's ring left open while it dies offers nothing.
        assert_eq!(
            on_release(&s, Level::Orders(3), Some(3)),
            Pick::Close,
            "a_destroyed_lancemate_and_an_empty_point_cannot_be_picked"
        );
        // Every lancemate destroyed: Command All too.
        for m in &mut s.mates {
            m.destroyed = true;
        }
        assert!(
            !s.pickable(Level::Lance, 0),
            "a_destroyed_lancemate_and_an_empty_point_cannot_be_picked"
        );
        assert!(
            !s.no_mates(),
            "a_destroyed_lancemate_and_an_empty_point_cannot_be_picked: destroyed is not NO STAR MATES"
        );
    }
    // attack_and_defend_need_a_target
    {
        let mut s = lance();
        s.has_target = false;
        for level in [Level::Orders(2), Level::Orders(cc::ALL_POINTS)] {
            assert!(
                !s.pickable(level, 2),
                "attack_and_defend_need_a_target: Attack My Target"
            );
            assert!(
                !s.pickable(level, 4),
                "attack_and_defend_need_a_target: Defend My Target"
            );
            assert_eq!(
                on_click(&s, level, Some(2)),
                Pick::Nothing,
                "attack_and_defend_need_a_target"
            );
            assert_eq!(
                on_release(&s, level, Some(4)),
                Pick::Close,
                "attack_and_defend_need_a_target"
            );
            for other in [1, 3, 5, 6] {
                assert!(
                    s.pickable(level, other),
                    "attack_and_defend_need_a_target: {other}"
                );
            }
        }
        s.has_target = true;
        assert!(
            s.pickable(Level::Orders(2), 2),
            "attack_and_defend_need_a_target"
        );
    }
    // no_mates_and_no_formations_leave_nothing_to_pick
    {
        let mut s = lance();
        s.formations = 0;
        assert!(
            !s.pickable(Level::Lance, 5),
            "no_mates_and_no_formations_leave_nothing_to_pick: no formations loaded"
        );
        assert!(
            !s.pickable(Level::Formations, 1),
            "no_mates_and_no_formations_leave_nothing_to_pick"
        );
        let mut none = Situation {
            formations: 6,
            ..Situation::default()
        };
        assert!(
            none.no_mates(),
            "no_mates_and_no_formations_leave_nothing_to_pick"
        );
        assert!(
            (0..6).all(|i| !none.pickable(Level::Lance, i)),
            "no_mates_and_no_formations_leave_nothing_to_pick"
        );
        none.has_target = true;
        assert!(
            !none.pickable(Level::Orders(cc::ALL_POINTS), 3),
            "no_mates_and_no_formations_leave_nothing_to_pick"
        );
        // Fewer templates than names: the ones past the end are unlit.
        s.formations = 4;
        assert!(
            s.pickable(Level::Formations, 4) && !s.pickable(Level::Formations, 5),
            "no_mates_and_no_formations_leave_nothing_to_pick"
        );
    }
}

/// **The hired aerotech** (`RULE` 149) is named for what he is, takes attack
/// and join and nothing else, and is no part of *Command All*.
#[test]
fn the_aerotech_takes_his_two_orders_and_nothing_given_to_all() {
    let mut s = lance();
    assert_eq!(s.point_name(1), "POINT 2");
    assert_eq!(s.point_name(cc::LEADER_SLOT), "AEROTECH");
    let taken = |s: &Situation| -> Vec<usize> {
        (1..=6)
            .filter(|i| s.pickable(Level::Orders(cc::LEADER_SLOT), *i))
            .collect()
    };
    assert_eq!(taken(&s), [2, 3]);
    s.has_target = false;
    assert_eq!(taken(&s), [3], "no target, no strike");
    for mate in &mut s.mates[..3] {
        mate.filled = false;
    }
    assert!(s.pickable(Level::Lance, 4), "alone, he can be addressed");
    assert!(!s.pickable(Level::Lance, 0), "and there is nobody else");
    s.mates[3].filled = false;
    assert_eq!(s.point_name(cc::LEADER_SLOT), "POINT 5");
}

#[test]
fn the_mouse_and_the_stick_point() {
    let mut r = Radial::default();
    r.mouse((0.0, -400.0), 40.0);
    assert_eq!(sector_at(r.pointer, Level::Lance, 40.0), Some(0));
    assert!(
        (r.pointer[1] + 80.0).abs() < 1e-3,
        "kept within twice the dead zone"
    );
    r.mouse((400.0, 0.0), 40.0);
    assert_eq!(
        sector_at(r.pointer, Level::Lance, 40.0),
        Some(1),
        "a turn of the hand"
    );
    // The stick: half its travel is the dead zone's edge.
    r.stick([0.0, -0.45], 40.0);
    assert!(r.pad);
    assert_eq!(sector_at(r.pointer, Level::Lance, 40.0), None);
    r.stick([0.0, -0.6], 40.0);
    assert_eq!(sector_at(r.pointer, Level::Lance, 40.0), Some(3), "down");
    // At rest the pad's pointer returns to the middle.
    r.stick([0.0, 0.0], 40.0);
    assert_eq!(r.pointer, [0.0, 0.0]);
}

#[test]
fn the_levers_read_and_turn_off() {
    let d = Levers::default();
    assert!(d.on);
    assert_eq!((d.outer, d.dead_zone, d.vr_scale), (146.0, 40.0, 1.0));
    assert_eq!(d.ground_alpha(false), 0.43);
    assert_eq!(d.ground_alpha(true), 0.55);
    let off = Levers::from(|name| (name == LEVER).then(|| "off".to_owned()));
    assert!(!off.on);
    let set = Levers::from(|name| match name {
        OUTER_LEVER => Some("200".into()),
        GROUND_LEVER => Some("0.3".into()),
        VR_SCALE_LEVER => Some("1.25".into()),
        _ => None,
    });
    assert_eq!(
        (set.outer, set.ground, set.vr_scale),
        (170.0, Some(0.3), 1.25)
    );
}

/// **Classic never has the ring**, at any lever: `b` stays the list's.
#[test]
fn classic_keeps_the_list_at_any_lever() {
    for word in [None, Some("on"), Some("off"), Some("1"), Some("0")] {
        let levers =
            Levers::from(|name| (name == LEVER).then(|| word.map(str::to_owned)).flatten());
        assert!(!active(false, levers), "{word:?}");
    }
    assert!(active(true, Levers::default()), "Enhanced, by default");
    assert!(
        !active(true, Levers::from(|_| Some("off".into()))),
        "Enhanced, off"
    );
}

/// **A sector covers its band and leaves the gap**: full inside, nothing
/// in the parallel gap at the border or inside the inner radius.
#[test]
fn a_sector_shape_covers_its_band_and_leaves_the_gap() {
    let mut atlas = crate::instrument::GlyphAtlas::new();
    let mut canvas = Canvas::new((400, 400), &mut atlas);
    canvas.sector(
        [200.0, 200.0],
        60.0,
        146.0,
        0.0,
        TAU / 12.0,
        2.0,
        0.0,
        GREEN,
    );
    let i = canvas.instances[0];
    let at = |q: [f32; 2]| crate::instrument::coverage(&i, q, &[], &canvas.panels);
    assert!(at([200.0, 97.0]) > 0.99, "the band's middle");
    assert!(at([200.0, 170.0]) < 0.01, "inside the inner radius");
    // The border at 30 degrees: a point on it is in the gap.
    let a = TAU / 12.0;
    assert!(at([200.0 + 100.0 * a.sin(), 200.0 - 100.0 * a.cos()]) < 0.01);
    assert!(at([200.0 - 100.0 * a.sin(), 200.0 - 100.0 * a.cos()]) < 0.01);
}

/// **The text sizes are three** at any frame height (the shared atlas).
#[test]
fn three_text_sizes() {
    for h in [720.0, 1080.0, 1200.0, 2160.0] {
        let s = h / 1080.0;
        let mut sizes = vec![Size::L.px(s), Size::M.px(s), Size::S.px(s)];
        sizes.dedup();
        assert_eq!(sizes.len(), 3, "{h}");
    }
    assert_eq!(
        [
            Size::S.px(1200.0 / 1080.0),
            Size::M.px(1200.0 / 1080.0),
            Size::L.px(1200.0 / 1080.0)
        ],
        [22.0, 27.0, 33.0],
        "the board's 1200-line sizes"
    );
}

/// **The board's states drawn on the CPU's canvas**: each draws, and with
/// `MERCS_RADIAL_STILLS=<folder>` each is written there as a PNG on the
/// board's grey (its crop, 960 by 540 of the frame's middle).
#[test]
fn the_boards_states_draw() {
    let folder = std::env::var("MERCS_RADIAL_STILLS").ok();
    let at = Instant::now();
    let later = at + Duration::from_secs(1);
    let mut states: Vec<(&str, Situation, Level, Radial, bool)> = Vec::new();
    let r = |pointer: [f32; 2], mode: Mode, pad: bool| Radial {
        mode,
        pointer,
        opened: at,
        pad,
    };
    let held = Mode::Held(at);
    states.push((
        "rest",
        lance(),
        Level::Lance,
        r(pointing(200.0, 24.0), held, false),
        false,
    ));
    states.push((
        "hover",
        lance(),
        Level::Lance,
        r(pointing(120.0, 80.0), held, false),
        false,
    ));
    let mut point = lance();
    point.mates[1].command = 3;
    let to = |level: Level, k: usize| {
        let (count, start) = level.ring();
        let a = start + TAU / count as f32 * k as f32;
        [80.0 * a.sin(), -80.0 * a.cos()]
    };
    states.push((
        "point",
        point.clone(),
        Level::Orders(2),
        r(to(Level::Orders(2), 2), held, false),
        false,
    ));
    states.push((
        "all",
        lance(),
        Level::Orders(0),
        r(to(Level::Orders(0), 3), held, false),
        false,
    ));
    states.push((
        "formation",
        lance(),
        Level::Formations,
        r(to(Level::Formations, 3), held, false),
        false,
    ));
    let mut disabled = lance();
    disabled.mates[2].destroyed = true;
    disabled.mates[3].filled = false;
    disabled.formations = 0;
    states.push((
        "disabled",
        disabled,
        Level::Lance,
        r(pointing(200.0, 24.0), held, false),
        false,
    ));
    let mut target = point.clone();
    target.has_target = false;
    states.push((
        "notarget",
        target,
        Level::Orders(2),
        r(to(Level::Orders(2), 2), held, false),
        false,
    ));
    let none = Situation {
        formations: 6,
        ..Situation::default()
    };
    states.push((
        "nomates",
        none,
        Level::Lance,
        r([0.0, 0.0], held, false),
        false,
    ));
    states.push((
        "pad",
        lance(),
        Level::Lance,
        r(pointing(60.0, 64.0), Mode::Tap, true),
        false,
    ));
    states.push((
        "vr",
        lance(),
        Level::Lance,
        r(pointing(120.0, 80.0), Mode::Tap, true),
        true,
    ));
    states.push((
        "tap-point",
        point,
        Level::Orders(2),
        r(to(Level::Orders(2), 3), Mode::Tap, false),
        false,
    ));
    for (name, situation, level, radial, vr) in &states {
        let size = if *vr { (1280, 1080) } else { (1920, 1080) };
        let mut atlas = crate::instrument::GlyphAtlas::new();
        let mut canvas = Canvas::new(size, &mut atlas);
        let frame = Frame {
            situation,
            level: *level,
            radial,
            levers: Levers::default(),
            vr: *vr,
            now: later,
        };
        draw(&mut canvas, &frame);
        assert!(
            canvas.instances.len() > 40,
            "{name} drew {}",
            canvas.instances.len()
        );
        // The opening's first frame: shapes, no words yet.
        let mut early_atlas = crate::instrument::GlyphAtlas::new();
        let mut early = Canvas::new(size, &mut early_atlas);
        draw(&mut early, &Frame { now: at, ..frame });
        assert!(
            early.instances.len() < canvas.instances.len(),
            "{name}: words come at the end"
        );
        let Some(folder) = &folder else {
            continue;
        };
        let (w, h) = size;
        let mut pixels = vec![[122u8, 122, 122, 255]; (w * h) as usize];
        crate::instrument::rasterise(
            &canvas.instances,
            &canvas.atlas.texels,
            &canvas.panels,
            &mut pixels,
            w,
        );
        let (cw, ch) = (960u32, 540u32);
        let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
        let mut crop = image::RgbaImage::new(cw, ch);
        for y in 0..ch {
            for x in 0..cw {
                let [r, g, b, _] = pixels[((y0 + y) * w + x0 + x) as usize];
                crop.put_pixel(x, y, image::Rgba([r, g, b, 255]));
            }
        }
        let path = std::path::Path::new(folder).join(format!("cpu-{name}.png"));
        crop.save(&path).expect("the still");
    }
}
