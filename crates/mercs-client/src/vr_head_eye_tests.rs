// Included inside vr_frames::eye_tests, for its stand-in device harness: the
// head at rest in the Commando, the settled reference and the recentre on
// unpausing, through the client's own frame path (ADR 0333).

/// One located frame of the stand-in at `pose`, handed back undrawn.
fn located_at(frames: &mut VrFrames, pose: HeadPose) {
    hold_head(frames, pose);
    let mut frame = frames.begin().expect("stand-in frame");
    frames.locate(&mut frame);
    frames.end(frame, 0, None);
}

/// **A first pose with the headset still going on**, bent down and not
/// tracked, then upright: the reference is the settled head's. And the
/// headset put back on takes the head's new place once it has settled.
#[test]
fn the_reference_waits_for_the_headset_to_be_on() {
    use mercs_xr::session::frame_loop as xr;
    let _watchdog = watchdog("the_reference_waits_for_the_headset_to_be_on");
    let _ = vr_head::take_recentre_request();
    let Some((mut frames, _pair)) = shared((64, 64), 1000.0) else {
        eprintln!("no stand-in device; skipped");
        return;
    };
    let valid = xr::VIEW_ORIENTATION_VALID | xr::VIEW_POSITION_VALID;
    let tracked = valid | xr::VIEW_ORIENTATION_TRACKED | xr::VIEW_POSITION_TRACKED;
    let stand_in = |frames: &mut VrFrames, tell: &dyn Fn(&mut xr::StandIn)| {
        tell(
            frames
                .pacer
                .as_mut()
                .and_then(|pacer| pacer.as_stand_in_mut())
                .expect("the stand-in"),
        );
    };
    stand_in(&mut frames, &|s| s.set_view_flags(Some(valid)));
    located_at(
        &mut frames,
        HeadPose {
            pitch_degrees: -60.0,
            position: [0.0, -0.4, 0.1],
            ..HeadPose::default()
        },
    );
    assert_eq!(frames.head.recentres, [1, 0, 0, 0, 0, 0]);
    stand_in(&mut frames, &|s| s.set_view_flags(Some(tracked)));
    let settle = |frames: &mut VrFrames, pose: HeadPose| {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(700);
        while std::time::Instant::now() < until {
            located_at(frames, pose);
        }
    };
    settle(&mut frames, HeadPose::default());
    assert_eq!(frames.head.recentres, [2, 0, 0, 0, 0, 0]);
    let place = frames.head.reference().unwrap().position;
    assert!(place.iter().all(|c| c.abs() < 1e-5), "{place:?}");
    // Taken off and put back on, sitting 12 cm higher.
    stand_in(&mut frames, &xr::StandIn::announce_shown_again);
    settle(
        &mut frames,
        HeadPose {
            position: [0.0, 0.12, 0.0],
            ..HeadPose::default()
        },
    );
    assert_eq!(frames.head.recentres, [2, 0, 0, 0, 0, 1]);
    let place = frames.head.reference().unwrap().position;
    assert!((place[1] - 0.12).abs() < 1e-5, "{place:?}");
}

/// **Closing the mission menu that paused recentres the head** on the first
/// frame after it, in a flight's own menu: the head has moved 15 cm. A menu
/// opened over a mission already held asks nothing.
#[test]
#[ignore = "needs original MW2.PRJ and the GPU"]
fn closing_the_mission_menu_recentres_the_head() {
    use mercs_campaign::ruleset::Ruleset;
    let _watchdog = watchdog("closing_the_mission_menu_recentres_the_head");
    let _ = vr_head::take_recentre_request();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive reads");
    for ruleset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
        let client = flight_in(&bytes, &path, ruleset, "commando");
        let Some((frames, _pair)) = shared((64, 64), 1000.0) else {
            panic!("no stand-in device");
        };
        let mut app = crate::App::new(client, None, None);
        app.vr = frames;
        assert!(app.vr.head_settings().on_resume);
        let moved = HeadPose {
            position: [0.10, 0.09, 0.07],
            ..HeadPose::default()
        };
        app.session.resume();
        located_at(&mut app.vr, HeadPose::default());
        app.open_menu();
        located_at(&mut app.vr, moved);
        assert_eq!(app.vr.head.recentres, [1, 0, 0, 0, 0, 0], "not in the menu");
        app.menu_outcome(crate::mission_menu::Outcome::Resume);
        located_at(&mut app.vr, moved);
        assert_eq!(app.vr.head.recentres, [1, 0, 0, 0, 1, 0]);
        let place = app.vr.head.reference().unwrap().position;
        for (got, want) in place.iter().zip(moved.position) {
            assert!((got - want).abs() < 1e-5, "{place:?}");
        }
        // Held before the menu opened: closing it changes nothing.
        app.session.pause();
        app.open_menu();
        app.menu_outcome(crate::mission_menu::Outcome::Resume);
        located_at(&mut app.vr, HeadPose::default());
        assert_eq!(app.vr.head.recentres, [1, 0, 0, 0, 1, 0]);
    }
}

/// **The Commando in each eye**, both presets, through the whole frame path:
/// at rest, 8 cm over the reference and looking down, none of it darkened and
/// the view following. `MERCS_VIEWS_OUT` writes the left eye, and beside the
/// 8 cm one the same moment as it was drawn before: the view held at the
/// reference and dark by an 8 cm excess. Then the archive's own shell, which
/// is not measured: free and clear.
#[test]
#[ignore = "needs original MW2.PRJ and the GPU"]
fn the_commando_is_clear_with_the_head_at_rest() {
    use mercs_campaign::ruleset::Ruleset;
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive reads");
    let out = std::env::var("MERCS_VIEWS_OUT").ok();
    let extent = std::env::var(EYE_ENV)
        .ok()
        .and_then(|v| parse_extent(&v))
        .unwrap_or(EYE);
    for (preset, ruleset) in [
        ("enhanced", Ruleset::ENHANCED),
        ("classic", Ruleset::CLASSIC),
    ] {
        let _watchdog = watchdog("the_commando_is_clear_with_the_head_at_rest");
        let mut client = flight_in(&bytes, &path, ruleset, "commando");
        let at = client.runtime.pilots[0].mech.position;
        for _ in 0..365 {
            client.frame_palette([at.x, at.z], 1);
        }
        let (mut frames, mut pair) = shared(extent, 1000.0).expect("stand-in GPU");
        frames.fade_on = true;
        let mut held = Some(hold(&client, &mut pair));
        let mut layer = Framebuffer::new(1, 1);
        let save = |name: &str, eye: &[u8]| {
            let Some(out) = &out else { return };
            std::fs::create_dir_all(out).unwrap();
            let pixels: Vec<[u8; 4]> = eye.chunks_exact(4).map(|p| p.try_into().unwrap()).collect();
            std::fs::write(
                std::path::Path::new(out).join(format!("commando-{preset}-{name}.png")),
                mercs_render::png::encode_rgba(extent.0, extent.1, &pixels),
            )
            .unwrap();
        };
        let up = HeadPose {
            position: [0.0, 0.08, 0.0],
            ..HeadPose::default()
        };
        let poses = [
            ("rest", HeadPose::default()),
            ("8cm-up-after", up),
            (
                "looking-down",
                HeadPose {
                    pitch_degrees: -40.0,
                    position: [0.0, -0.069, -0.029],
                    ..HeadPose::default()
                },
            ),
        ];
        for (name, pose) in poses {
            hold_head(&mut frames, pose);
            let (_, eyes) = with_world(&mut client, &mut held, true, |c| {
                comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
            });
            println!("vr27: {preset}, {name}: {:?}", frames.head.lean);
            assert_eq!(frames.comfort.fade, 0.0, "{preset}, {name}");
            assert!(frames.head.lean.clamped < 1e-4, "{preset}, {name}");
            save(name, &eyes[0]);
        }
        // As it was: held at the reference, dark by the 8 cm outside.
        hold_head(&mut frames, HeadPose::default());
        let (_, before) = with_world(&mut client, &mut held, true, |c| {
            let mut frame = frames.begin().expect("stand-in frame");
            frames.locate(&mut frame);
            let head = c.head_frames(ViewMode::Cockpit, frames.head_settings());
            let views = frames
                .eye_views(&frame, &head, c.drawn_interior(), pair.size())
                .unwrap();
            crate::compose_hardware_views(
                &mut pair,
                c,
                ViewMode::Cockpit,
                None,
                &mut layer,
                Some(&views),
            )
            .unwrap()
            .unwrap();
            frames.comfort.fade = crate::vr_comfort::fade(0.08);
            frames.draw_comfort(&mut pair, &views).unwrap();
            frames.end(frame, 0, Some(&mut pair));
            frames.stand_in_eyes().unwrap()
        });
        save("8cm-up-before", &before[0]);
        // The archive's own shell: nothing measured, nothing held or dark.
        client.remade = None;
        client.cockpit_instruments.borrow_mut().take();
        for (name, up) in [("shell-8cm-up", 0.08), ("shell-30cm-up", 0.30)] {
            hold_head(
                &mut frames,
                HeadPose {
                    position: [0.0, up, 0.0],
                    ..HeadPose::default()
                },
            );
            let (_, eyes) = with_world(&mut client, &mut held, true, |c| {
                comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
            });
            assert_eq!(frames.head.lean.clamped, 0.0);
            assert_eq!(frames.comfort.fade, 0.0);
            save(name, &eyes[0]);
        }
    }
}
