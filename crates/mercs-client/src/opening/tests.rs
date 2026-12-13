use super::*;

fn library() -> music::Library {
    music::Library::at(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/soundtrack"),
    )
}

#[test]
fn starlight_hunt_starts_at_the_mark_and_fits_the_queue_with_both_fades() {
    use mercs_audio::music::{MusicQueue, RATE};
    let library = library();
    let clip = soundtrack(&library).unwrap();
    assert_eq!(clip.len(), 354_240);
    let mut queue = MusicQueue::new();
    assert_eq!(queue.push(&clip), clip.len());
    assert_eq!(clip[0], [0.; 2]);
    assert_eq!(clip.last(), Some(&[0.; 2]));
    // Decode from the file's start for an independent sample reference.
    let mut track = library.open(20).unwrap();
    let mut all = Vec::new();
    let offset = 217_440; // 4530 ms at 48 kHz
    track.fill(&mut all, offset + clip.len()).unwrap();
    let reference = &all[offset..];
    let second = RATE as usize;
    assert_eq!(clip[second..second * 6], reference[second..second * 6]);
    for part in [0..second / 10, second * 7..clip.len()] {
        let energy = |samples: &[[f32; 2]]| samples.iter().flatten().map(|x| x * x).sum::<f32>();
        let level = energy(&clip[part.clone()]);
        assert!(level > 0. && level < energy(&reference[part]));
    }
}

#[test]
fn replay_draws_the_fox_then_credits_and_releases_the_menu() {
    let mut opening = Opening::fox();
    let mut ui = UiHost::new();
    let mut layer = Framebuffer::new(640, 360);
    for (t, lit) in [
        (0., false),
        (0.72, true),
        (1.12, true),
        (2.8, true),
        (CARD_START, false),
        (4.5, true),
        (6.75, false),
    ] {
        assert_eq!(opening.paint(&mut ui, &mut layer, t), None);
        let count = layer.colour.iter().filter(|p| p[2] > 30).count();
        if lit {
            assert!(count > 1000, "only {count} pixels at {t}");
        } else {
            assert_eq!(count, 0, "expected black at {t}");
        }
    }
    assert_eq!(opening.paint(&mut ui, &mut layer, MENU_START), Some(0.));
    assert_eq!(opening.paint(&mut ui, &mut layer, END), Some(1.));
}

#[test]
fn pointer_parts_the_cloud_and_a_second_press_skips() {
    let mut opening = Opening::fox();
    let mut ui = UiHost::new();
    let mut layer = Framebuffer::new(640, 360);
    opening.paint(&mut ui, &mut layer, 2.4);

    let pos = pos2(790., 370.);
    ui.push_events(vec![egui::Event::PointerMoved(pos)]);
    opening.paint(&mut ui, &mut layer, 2.6);
    let still = layer.colour.clone();
    let mut other = fox::Fox::new();
    other.draw(&mut layer, 2.6, None, None, 1.);
    assert!(still != layer.colour);
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    ui.push_events(vec![press(true)]);
    opening.paint(&mut ui, &mut layer, 2.7);
    assert_eq!(opening.burst, Some(2.7));
    assert!(!opening.skip);
    ui.push_events(vec![press(false), press(true)]);
    opening.paint(&mut ui, &mut layer, 2.8);
    assert!(opening.skip);
    opening.skipped_at = Some(2.8);
    assert_eq!(opening.paint(&mut ui, &mut layer, 3.3), Some(1.));
}

#[test]
fn launch_opens_on_the_logo_and_only_three_fast_green_pulses_pass_it() {
    let mut opening = Opening::new();
    assert!(opening.fox.is_none());
    let mut ui = UiHost::new();
    let mut layer = Framebuffer::new(960, 540);
    for t in [0., 0.9, 1.93, 2.05, 2.20, 2.32, 2.47, 2.59, 3.41, 5.0, 6.74] {
        assert_eq!(opening.paint(&mut ui, &mut layer, t), None);
        let centre = &layer.colour[180 * 960..305 * 960];
        let white = centre.iter().filter(|p| p[0] > 180).count();
        if t == 0. || t > 6.7 {
            assert_eq!(white, 0);
        } else {
            assert!(white > 2000, "missing logo at {t}");
        }
        // The amber URL also has more green than blue. Count only pixels
        // where the pulse colour dominates both other channels.
        let green = centre
            .iter()
            .filter(|p| p[1].saturating_sub(p[0].max(p[2])) > 35)
            .count();
        let blue = centre
            .iter()
            .filter(|p| p[2].saturating_sub(p[0].max(p[1])) > 35)
            .count();
        if [1.93, 2.20, 2.47].contains(&t) {
            assert!(green > 2000, "missing green streak at {t}");
        } else {
            assert_eq!(green, 0, "unexpected streak at {t}");
        }
        assert_eq!(blue, 0, "blue at {t}");
    }
    assert_eq!(opening.paint(&mut ui, &mut layer, END), Some(1.));
}

#[test]
fn steps_and_shake_approach_then_recede() {
    let fx = passage::effects();
    let energy = |start: f32| {
        let i = (start * 48000.) as usize;
        fx[i..i + 14400]
            .iter()
            .flatten()
            .map(|v| v * v)
            .sum::<f32>()
    };
    assert!(energy(0.04) > 0. && energy(3.49) > energy(0.04) * 10.);
    assert!(energy(6.15) > 0. && energy(3.49) > energy(6.15) * 10.);
    assert!(passage::shake(3.61).length() > passage::shake(0.16).length() * 4.);
    assert_eq!(passage::shake(4.1), egui::Vec2::ZERO);
    assert!(fx.iter().flatten().all(|v| v.abs() < 0.4));
}

// A reproducible preview using the real shell fonts, software title, and audio.
// Run explicitly from the client package. No game archive or sound card needed.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "writes raw video and audio for a local preview"]
fn record_opening() {
    use std::io::Write;
    std::fs::create_dir_all("out").unwrap();
    let mut output = std::io::BufWriter::new(std::fs::File::create("out/opening.rgba").unwrap());
    let mut opening = Opening::new();
    let mut ui = UiHost::new();
    let mut layer = Framebuffer::new(1280, 720);
    for i in 0..480 {
        let t = i as f32 / 60.;
        if let Some(visible) = opening.paint(&mut ui, &mut layer, t) {
            let (menu, _, _) = crate::campaign::test_title(&mut ui, (1280, 720));
            layer.clear([0, 0, 0, 255]);
            menu.paint(&mut layer);
            let (cover, _) = ui.run((1280, 720), |ctx| curtain(ctx, visible));
            cover.paint(&mut layer);
        }
        output.write_all(layer.colour.as_flattened()).unwrap();
    }
    let mut frames = soundtrack(&library()).unwrap();
    for (frame, effect) in frames.iter_mut().zip(passage::effects()) {
        for c in 0..2 {
            frame[c] = frame[c] * crate::sound_settings::DEFAULT_MUSIC_LEVEL + effect[c];
        }
    }
    let audio: Vec<_> = frames
        .into_iter()
        .flatten()
        .flat_map(f32::to_le_bytes)
        .collect();
    std::fs::write("out/opening.f32", audio).unwrap();
}
