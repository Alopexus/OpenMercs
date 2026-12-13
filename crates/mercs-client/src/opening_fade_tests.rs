//! **The opening frames' palette** (N05, the owner's B8: "the fade in at
//! the start should be from black, not from red"), driven through the
//! client's own frame hook as the window drives it: a frame's steps, then
//! [`crate::Client::frame_palette`] with that frame's tick count.
//!
//! The red was a flash spawned before the day clock's first stage, sent to
//! the neutral base plus one — slot 17, `ZAPPED` — where the original adds
//! the offset to a global still at zero (`mercs_app::palette_flash`,
//! `PaletteState::flash_base`). Whether a flash lands in the opening frames
//! depends on how many ticks the first frames carry, so each schedule below
//! is a different window.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;

/// `sig2scn1` built as the window builds it, the Mech left as it spawns.
///
/// **sig2's turrets as wrecks, as before RULE 27** (A7): the flash spawned
/// before the first stage, the case that was red, is their tick-1 wrecking;
/// standing until struck, they spawn none, and the test's control finds no
/// flash on any schedule. This test is of the opening's palette.
fn opening(bytes: &[u8], path: &str) -> crate::Client {
    let arguments: Vec<String> = ["sig2scn1", "--mech", "catapult"]
        .map(String::from)
        .to_vec();
    let mut client = crate::build_mission(
        bytes,
        path,
        &arguments,
        Some("catapult".to_owned()),
        None,
        crate::audio::SoundHost::null(bytes),
    )
    .expect("the mission builds")
    .client;
    client.runtime.empty_sections = mercs_sim::empty_sections::EmptySections::Lost;
    client
}

/// One window frame: `due` steps, then the palette hook with that count.
fn frame(client: &mut crate::Client, due: u32) {
    for _ in 0..due {
        client.step(&ActionState::default());
    }
    let at = client.runtime.pilots[0].mech.position;
    let _ = client.frame_palette([at.x, at.z], due);
}

/// The ticks each opening frame carries: the first frame's, then the rest.
/// The window's first frames carried 9, 10 and 19 ticks in three flights;
/// the frame after the first draw carried 21 and 64 until the window stopped
/// owing the first frame its draw (`App::redraw`'s end), and a flash started
/// in a 64-tick frame runs in one step, which no schedule here asks.
const SCHEDULES: [(u32, u32); 4] = [(1, 1), (3, 3), (12, 3), (24, 1)];

/// Fly the opening of `client` on `schedule` until the fade has landed;
/// the frames on which a flash spawned before the first stage started.
fn assert_black_led(client: &mut crate::Client, (first, rest): (u32, u32), label: &str) -> u32 {
    use mercs_app::palette_flash::NEUTRAL_SLOT;
    let mut last = 255u8;
    let mut early_flashes = 0;
    for n in 0..2_000u32 {
        let due = if n == 0 { first } else { rest };
        let staged = client
            .palette
            .as_ref()
            .is_some_and(|p| p.base() != NEUTRAL_SLOT);
        frame(client, due);
        let palette = client.palette.as_ref().expect("sig2scn1 authors a PALG");
        if !staged && palette.flashing() {
            early_flashes += 1;
        }
        if palette.base() != NEUTRAL_SLOT && palette.on_base() {
            return early_flashes;
        }
        assert!(
            !palette.read_back_due(),
            "{label} frame {n}: the opening is not read back through the neutral"
        );
        let transition = palette
            .analytic_transition()
            .unwrap_or_else(|| panic!("{label} frame {n}: the opening is shown"));
        assert_eq!(
            transition.constant,
            [0, 0, 0],
            "{label} frame {n}: from black, not from red"
        );
        // A flash started in the first frame has taken its first step: at 24
        // ticks, one of five.
        if n == 0 {
            assert!(
                transition.weight >= 200,
                "{label}: the first frame is black: {}",
                transition.weight
            );
        }
        assert!(
            transition.weight <= last,
            "{label} frame {n}: the black only falls, {} after {last}",
            transition.weight
        );
        last = transition.weight;
    }
    panic!("{label}: the opening fade never landed");
}

/// **The opening frames are black-led**, on every schedule, and again on a
/// second entry into the mission: the first frame is black, the fade's
/// constant is black throughout and its weight only falls, and nothing is
/// read back. At least one schedule has a flash spawn before the day
/// clock's first stage — the case that was red — so the test sees it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_opening_frames_are_black_led() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("the archive");
    let mut early = 0;
    for schedule in SCHEDULES {
        let mut client = opening(&bytes, &path);
        let flashes = assert_black_led(&mut client, schedule, &format!("{schedule:?}"));
        println!("opening on {schedule:?}: {flashes} frames of a flash before the first stage");
        early += flashes;
    }
    assert!(early > 0, "no schedule had a flash before the first stage");
    // **Re-entry**: the mission built again, as the shell builds it for the
    // next flight, opens the same way.
    let mut again = opening(&bytes, &path);
    let flashes = assert_black_led(&mut again, (12, 3), "re-entry");
    assert!(flashes > 0, "the re-entered opening had its early flash");

    // a_damage_tint_still_tints: a damage tint still tints once the opening
    // has landed: the dip a blow asks for (`MissionRuntime::palette_dips`, the
    // 16-bit build's black slot 16) darkens the picture, through the same
    // hook. A flash already running refuses a dip, as the original's does, so
    // the blow is asked for on a frame with nothing fading.
    'tint: {
        let mut client = opening(&bytes, &path);
        assert_black_led(&mut client, (3, 3), "the opening");
        for n in 0..2_000 {
            if client.palette.as_ref().is_some_and(|p| p.fading()) {
                frame(&mut client, 3);
                continue;
            }
            client.runtime.pilots[0].palette_dips += 1;
            client.runtime.pilots[0].palette_dip_ticks = 72;
            let dips = client.runtime.pilots[0].palette_dips;
            let at = client.runtime.pilots[0].mech.position;
            let _ = client.frame_palette([at.x, at.z], 3);
            let palette = client.palette.as_ref().expect("a PALG");
            if !palette.fading() || (palette.flashing() && palette.analytic_transition().is_none())
            {
                // A flash the pool started this frame took it; try again.
                continue;
            }
            let transition = palette.analytic_transition().expect("the dip is shown");
            assert_eq!(transition.constant, [0, 0, 0], "a_damage_tint_still_tints");
            assert!(
                transition.weight > 0,
                "a_damage_tint_still_tints: the dip darkens: {}",
                transition.weight
            );
            assert!(
                palette.flashing(),
                "a_damage_tint_still_tints: the dip is a flash, out and back"
            );
            println!("dip {dips} shown {n} frames after the opening landed");
            break 'tint;
        }
        panic!("a_damage_tint_still_tints: no frame took the dip");
    }
}

/// What the frame's tail shows as arithmetic, decided as `compose_tail`
/// decides it.
fn shown(client: &crate::Client) -> Option<mercs_render::palette::Transition> {
    let palette = client.palette.as_ref().expect("sig2scn1 authors a PALG");
    client
        .opening_fade
        .frame_transition(palette, client.analytic_fades)
}

/// **Classic opens black-led too** (N15, the owner's answer to N05), and
/// `MERCS_OPENING_FADE=off` restores full colour on the first frame. Under
/// Classic's read-back path (the analytic fades off) the first frame shows
/// black at full or near-full weight, the constant stays black and its
/// weight only falls until the fade lands, on every schedule; with the
/// opening off no frame of it shows anything and nothing is read back.
/// After the opening, a dip is Classic's own read-back again, with the
/// opening on or off.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn classic_opens_black_led_and_off_opens_at_full_colour() {
    use mercs_app::palette_flash::{NEUTRAL_SLOT, OpeningFade, OpeningPace};
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("the archive");
    for shown_on in [true, false] {
        for (first, rest) in SCHEDULES {
            let label = format!("opening {shown_on}, ({first}, {rest})");
            let mut client = opening(&bytes, &path);
            client.analytic_fades = false;
            // N15's opening as it was: the recovered pace (C5 keeps it
            // under `MERCS_OPENING_FADE_PACE=recovered`).
            client.opening_fade = OpeningFade::new(shown_on, OpeningPace::Recovered);
            let mut last = 255u8;
            let mut frames = 0u32;
            loop {
                let due = if frames == 0 { first } else { rest };
                frame(&mut client, due);
                let palette = client.palette.as_ref().expect("a PALG");
                let landed = palette.base() != NEUTRAL_SLOT && palette.on_base();
                let transition = shown(&client);
                if landed {
                    assert_eq!(transition, None, "{label}: the opening has landed");
                    break;
                }
                assert!(
                    !client.palette.as_ref().unwrap().read_back_due(),
                    "{label} frame {frames}: nothing read back"
                );
                if shown_on {
                    let transition =
                        transition.unwrap_or_else(|| panic!("{label} frame {frames}: shown"));
                    assert_eq!(transition.constant, [0, 0, 0], "{label} frame {frames}");
                    if frames == 0 {
                        assert!(
                            transition.weight >= 200,
                            "{label}: the first frame is black: {}",
                            transition.weight
                        );
                    }
                    assert!(transition.weight <= last, "{label} frame {frames}");
                    last = transition.weight;
                } else {
                    assert_eq!(
                        transition, None,
                        "{label} frame {frames}: full colour from the first frame"
                    );
                }
                frames += 1;
                assert!(frames < 2_000, "{label}: the opening never landed");
            }
            println!("{label}: {frames} frames of opening");
            // A dip after the opening: Classic's own, never arithmetic.
            for _ in 0..2_000 {
                if client.palette.as_ref().is_some_and(|p| p.fading()) {
                    frame(&mut client, 3);
                    continue;
                }
                client.runtime.pilots[0].palette_dips += 1;
                client.runtime.pilots[0].palette_dip_ticks = 72;
                let at = client.runtime.pilots[0].mech.position;
                let _ = client.frame_palette([at.x, at.z], 3);
                if client.palette.as_ref().is_some_and(|p| p.fading()) {
                    break;
                }
            }
            assert!(client.palette.as_ref().unwrap().fading(), "{label}: a dip");
            assert_eq!(shown(&client), None, "{label}: the dip is Classic's");
        }
    }
}

/// **The even opening on the archive** (C5, the owner's Q53 and Q13), both
/// presets' paths: on every schedule — N05's four, a frame the stage lands
/// on with no tick (the desktop's, N15) and one with a 400 ms stall's 64
/// ticks (the stand-in's first eye frame, N05) — the opening's black is
/// black, full on the first frame, only falls, and falls for the same
/// number of frames from the first stage at the window's 60 frames a
/// second, however many ticks each frame carries. The frame never shows
/// lighter than the even black while it falls. After it, a dip is each
/// preset's own.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_even_opening_is_black_led_and_its_length_fixed() {
    use mercs_app::palette_flash::{NEUTRAL_SLOT, OpeningFade, OpeningPace};
    const SIXTY: u64 = 16_667;
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("the archive");
    let mut schedules: Vec<(String, u32, u32, u32, u64)> = SCHEDULES
        .iter()
        .map(|&(first, rest)| (format!("({first}, {rest})"), first, rest, rest, SIXTY))
        .collect();
    schedules.push(("a stage frame with no tick".to_owned(), 12, 3, 0, SIXTY));
    schedules.push(("a stall at the stage frame".to_owned(), 12, 3, 64, 400_000));
    let mut lengths = Vec::new();
    for analytic in [true, false] {
        for (label, first, rest, stage_due, stage_micros) in &schedules {
            let label = format!("{label}, analytic {analytic}");
            let mut client = opening(&bytes, &path);
            client.analytic_fades = analytic;
            client.opening_fade = OpeningFade::new(true, OpeningPace::Even);
            let mut last = 255u8;
            let mut stage = None;
            let mut n = 0u32;
            loop {
                let (due, micros) = match n {
                    0 => (*first, SIXTY),
                    2 => (*stage_due, *stage_micros),
                    _ => (*rest, SIXTY),
                };
                client.opening_fade.feed_microseconds(micros);
                frame(&mut client, due);
                let palette = client.palette.as_ref().expect("a PALG");
                if stage.is_none() && palette.base() != NEUTRAL_SLOT {
                    stage = Some(n);
                }
                let Some(even) = client.opening_fade.even_transition(palette) else {
                    break;
                };
                assert_eq!(even.constant, [0, 0, 0], "{label} frame {n}: black");
                if n == 0 {
                    assert_eq!(even.weight, 255, "{label}: the first frame is black");
                }
                assert!(even.weight <= last, "{label} frame {n}: only falls");
                last = even.weight;
                let shown = client
                    .opening_fade
                    .frame_fade(palette, analytic)
                    .transition
                    .unwrap_or_else(|| panic!("{label} frame {n}: shown"));
                assert!(
                    shown.weight >= even.weight,
                    "{label} frame {n}: never lighter"
                );
                n += 1;
                assert!(n < 2_000, "{label}: the even opening never ended");
            }
            let stage = stage.expect("the first stage landed");
            println!(
                "{label}: the even black fell over {} frames from the stage",
                n - stage
            );
            lengths.push((label.clone(), n - stage));
            // Past it, and past the palette's own opening, a dip is the
            // preset's own.
            for _ in 0..2_000 {
                if client.palette.as_ref().is_some_and(|p| p.fading()) {
                    client.opening_fade.feed_microseconds(SIXTY);
                    frame(&mut client, 3);
                    continue;
                }
                client.runtime.pilots[0].palette_dips += 1;
                client.runtime.pilots[0].palette_dip_ticks = 72;
                client.opening_fade.feed_microseconds(SIXTY);
                frame(&mut client, 3);
                if client.palette.as_ref().is_some_and(|p| p.fading()) {
                    break;
                }
            }
            let palette = client.palette.as_ref().expect("a PALG");
            assert!(palette.fading(), "{label}: a dip");
            let fade = client.opening_fade.frame_fade(palette, analytic);
            assert!(client.opening_fade.ended(), "{label}: the opening is over");
            if analytic {
                assert_eq!(fade.transition, palette.analytic_transition(), "{label}");
            } else {
                assert_eq!(fade.transition, None, "{label}: the dip is Classic's");
            }
        }
    }
    let first = lengths[0].1;
    assert!(
        lengths.iter().all(|(_, length)| *length == first),
        "one length on every schedule: {lengths:?}"
    );
}
