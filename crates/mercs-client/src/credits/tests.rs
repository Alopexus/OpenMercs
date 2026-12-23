use super::*;
use crate::ui::UiHost;
use mercs_render::raster::Framebuffer;

/// A roll stepped over `seconds` in frames of `frame`.
fn run(roll: &mut Roll, seconds: f32, frame: f32) {
    for _ in 0..(seconds / frame).round() as usize {
        roll.advance(frame, None);
    }
}

/// **By time and not by frames**: a phone at 30 frames and a desktop at 144
/// are at the same line at the same second, and it ends with its track.
#[test]
fn the_roll_goes_by_time_and_ends_with_its_track() {
    for frame in [1.0 / 30.0, 1.0 / 60.0, 1.0 / 144.0] {
        let mut roll = Roll::of(SILENT_SECONDS);
        run(&mut roll, 60.0, frame);
        assert!((roll.at - 60.0).abs() < 0.05, "{} at {frame}", roll.at);
        run(&mut roll, SILENT_SECONDS - 60.5, frame);
        assert!(!roll.over());
        run(&mut roll, 1.0, frame);
        assert!(roll.over());
    }
}

/// It leans on the track while that is heard, and is never held by one that
/// stops: no device, a device that dies, the last frame.
#[test]
fn it_follows_the_track_and_no_stalled_track_holds_it() {
    let mut roll = Roll::of(100.0);
    for i in 0..600_u16 {
        roll.advance(0.0166, Some(f32::from(i) * 0.0166 + 0.3));
    }
    assert!(
        (roll.at - (600.0 * 0.0166 + 0.28)).abs() < 0.05,
        "{}",
        roll.at
    );
    // Hidden for a minute with the track playing on: to where that is.
    roll.advance(60.0, Some(70.0));
    assert!((roll.at - 70.0).abs() < 0.01);
    // The device dies with thirty seconds to go.
    let mut frames = 0;
    while !roll.over() {
        roll.advance(0.0166, Some(70.0));
        frames += 1;
        assert!(frames < 2_000, "held at {}", roll.at);
    }
}

/// One press asks, a second while the question stands leaves; left alone the
/// question goes and the roll goes on.
#[test]
fn one_press_asks_and_the_second_leaves() {
    let mut roll = Roll::of(100.0);
    roll.press();
    assert!(roll.asking > 0.0 && roll.leaving.is_none());
    run(&mut roll, ASK_SECONDS + 0.1, 0.02);
    roll.press();
    assert!(roll.leaving.is_none(), "asked again, not left");
    run(&mut roll, 1.0, 0.02);
    roll.press();
    assert!(roll.leaving.is_some() && !roll.over());
    roll.press();
    run(&mut roll, LEAVE_SECONDS + 0.05, 0.02);
    assert!(roll.over());
}

/// **Every device the toolkit hears**: any key, any mouse button, a tap. A
/// key held down, a release and a moved pointer are no press.
#[test]
fn any_key_click_or_tap_is_a_press() {
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let button = |button, pressed| egui::Event::PointerButton {
        pos: pos2(300.0, 200.0),
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    use egui::PointerButton as B;
    let cases = [
        (vec![key(egui::Key::Escape)], true),
        (vec![key(egui::Key::Space)], true),
        (vec![key(egui::Key::F9)], true),
        (vec![button(B::Primary, true)], true),
        (vec![button(B::Secondary, true)], true),
        (vec![button(B::Extra1, true)], true),
        (vec![button(B::Primary, false)], false),
        (vec![egui::Event::PointerMoved(pos2(9.0, 9.0))], false),
    ];
    for touch in [false, true] {
        for (events, asks) in &cases {
            let mut host = UiHost::new();
            host.set_touch(touch);
            let mut roll = Roll::of(100.0);
            host.push_events(events.clone());
            host.run((640, 360), |context| roll.show(context));
            assert_eq!(roll.asking > 0.0, *asks, "{events:?} touch {touch}");
        }
    }
    // The key that skipped the film, held into the credits and repeating.
    let mut host = UiHost::new();
    host.push_events(vec![key(egui::Key::Enter)]);
    host.run((640, 360), |_| {});
    let mut roll = Roll::of(100.0);
    host.push_events(vec![key(egui::Key::Enter)]);
    host.run((640, 360), |context| roll.show(context));
    assert_eq!(roll.asking, 0.0);
}

/// One frame of the roll at `at` seconds of [`SILENT_SECONDS`].
fn frame(size: (u32, u32), touch: bool, at: f32, pressed: bool) -> Framebuffer {
    let mut host = UiHost::new();
    if touch {
        host.set_touch(true);
        host.fit_touch_frame();
    } else {
        host.set_reference_height(mercs_shell::theme::frame::HEIGHT);
    }
    let mut roll = Roll::of(SILENT_SECONDS);
    let mut layer = Framebuffer::new(size.0, size.1);
    // The toolkit's first pass sizes its faces.
    for _ in 0..2 {
        roll.at = at;
        roll.asking = if pressed { ASK_SECONDS } else { 0.0 };
        let (paint, _) = host.run(size, |context| roll.show(context));
        layer.colour.fill([90, 0, 90, 255]);
        paint.paint(&mut layer);
    }
    layer
}

const SCREENS: [(&str, (u32, u32), bool); 5] = [
    ("1280x720", (1280, 720), false),
    ("1920x1080", (1920, 1080), false),
    ("3440x1440", (3440, 1440), false),
    ("1024x768", (1024, 768), false),
    ("touch-2400x1080", (2400, 1080), true),
];

/// The first lit row and the last, and how far in from either side the
/// picture's light keeps.
fn lit(layer: &Framebuffer) -> Option<(u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32)> = None;
    for (i, texel) in layer.colour.iter().enumerate() {
        if texel[0].max(texel[1]).max(texel[2]) > 60 {
            let (x, y) = (i as u32 % layer.width, i as u32 / layer.width);
            let side = x.min(layer.width - 1 - x);
            found = Some(match found {
                None => (y, y, side),
                Some((top, bottom, near)) => (top, bottom.max(y), near.min(side)),
            });
        }
    }
    found
}

/// **On black, from the wordmark at the middle to nothing**, inside the
/// screen at every shape: light at every second between, none at the end.
#[test]
fn the_roll_covers_the_screen_and_leaves_it_black() {
    for (name, size, touch) in SCREENS {
        let first = frame(size, touch, 1.6, false);
        assert_eq!(first.colour[0], [0, 0, 0, 255], "{name}: opaque black");
        let mark = first
            .colour
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                let y = *i as u32 / size.0;
                p[0] > 180 && y.abs_diff(size.1 / 2) < size.1 / 14
            })
            .count();
        assert!(mark > 1_000, "{name}: the wordmark at the middle, {mark}");
        for at in [20.0, 60.0, 100.0, 140.0] {
            let (_, _, side) = lit(&frame(size, touch, at, false)).expect(name);
            assert!(side > size.0 / 50, "{name} at {at}: {side} from the edge");
        }
        assert_eq!(
            lit(&frame(size, touch, SILENT_SECONDS - 0.2, false)),
            None,
            "{name}"
        );
        // The question reads at the foot.
        let (_, foot, _) = lit(&frame(size, touch, SILENT_SECONDS - 0.2, true)).expect(name);
        assert!(foot > size.1 * 4 / 5, "{name}: {foot}");
    }
}

/// Pictures for a look: `MERCS_CREDITS_OUT` names the folder.
#[test]
#[ignore = "writes pictures to MERCS_CREDITS_OUT"]
fn write_the_credits_pictures() {
    let Some(out) = std::env::var_os("MERCS_CREDITS_OUT").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&out).unwrap();
    let write = |name: String, layer: &Framebuffer| {
        let png = mercs_render::png::encode_rgba(layer.width, layer.height, &layer.colour);
        std::fs::write(out.join(name), png).unwrap();
    };
    for (name, size, touch) in SCREENS {
        for at in [
            2.0, 16.0, 32.0, 44.0, 60.0, 88.0, 110.0, 124.0, 130.0, 136.0, 142.0, 148.0, 156.0,
        ] {
            write(
                format!("{name}-{at:03}s.png"),
                &frame(size, touch, at, false),
            );
        }
        write(format!("{name}-ask.png"), &frame(size, touch, 20.0, true));
    }
    // The whole roll, every nine seconds.
    for i in 0..18_u8 {
        let at = f32::from(i) * 9.0 + 2.0;
        write(
            format!("sheet-{i:02}.png"),
            &frame((1920, 1080), false, at, false),
        );
    }
}
