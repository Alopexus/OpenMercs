// Included inside vr_frames::eye_tests to reuse the real stand-in device harness.
fn comfort_frame(
    frames: &mut VrFrames,
    pair: &mut Hardware,
    client: &crate::Client,
    layer: &mut Framebuffer,
    view: ViewMode,
) -> ([View; EYES], [Vec<u8>; EYES]) {
    let mut frame = frames.begin().expect("stand-in frame");
    frames.locate(&mut frame);
    let head = client.head_frames(ViewMode::Cockpit, frames.head_settings());
    let views = frames
        .eye_views(&frame, &head, client.drawn_interior(), pair.size())
        .unwrap();
    crate::compose_hardware_views(pair, client, view, None, layer, Some(&views))
        .unwrap()
        .unwrap();
    frames.draw_comfort(pair, &views).unwrap();
    frames.end(frame, 0, Some(pair));
    let (_, eyes) = frames.stand_in_eyes().unwrap();
    (views, eyes)
}

#[test]
#[ignore = "needs original MW2.PRJ and scheduled GPU; functional V7 evidence"]
fn vr7_comfort_and_camera_restoration() {
    use mercs_campaign::ruleset::{GroundRelief, Ruleset};
    // The dash's radar map is drawn on a thread: not waited for, it arrives
    // between the seated frame and the recovered one.
    let _maps = crate::radar_map::wait_on_this_thread();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let out = std::env::var("MERCS_VIEWS_OUT").unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let extent = std::env::var(EYE_ENV)
        .ok()
        .and_then(|v| parse_extent(&v))
        .unwrap_or(EYE);
    let relief_on = std::env::var("MERCS_RELIEF").is_ok_and(|v| v == "1");
    for (preset, mut ruleset) in [
        ("enhanced", Ruleset::ENHANCED),
        ("classic", Ruleset::CLASSIC),
    ] {
        ruleset.rules.ground_relief = if relief_on {
            GroundRelief::Detailed
        } else {
            GroundRelief::Flat
        };
        ruleset.rules.ground_relief_strength = 1.0;
        let mut client = flight(&bytes, &path, ruleset);
        // `flight` steps simulation only. Real flight calls this presentation
        // hook each frame; without it the palette remains on neutral black.
        let at = client.runtime.pilots[0].mech.position;
        for _ in 0..365 {
            client.frame_palette([at.x, at.z], 1);
        }
        let palette = client.palette.as_ref().expect("mission palette");
        assert!(!palette.fading(), "opening palette fade settled");
        assert!(crate::hud_palette(&client)[7][2] > 32);
        println!(
            "vr7: {preset} real frame palette settled, base={}",
            palette.base()
        );
        assert_eq!(client.runtime.relief.is_some(), relief_on);
        assert_eq!(client.relief_ground.is_some(), relief_on);
        println!("vr7: {preset} relief installed={relief_on}, drawn={relief_on}");
        let (mut frames, mut pair) = shared(extent, 1000.0).expect("stand-in GPU");
        let mut held = Some(hold(&client, &mut pair));
        let mut layer = Framebuffer::new(1, 1);
        hold_head(&mut frames, HeadPose::default());
        let volume = frames
            .head
            .volume(client.drawn_interior())
            .expect("measured cockpit");
        // The head's place with its right eye at the faces on that side.
        let boundary = -volume.min[0] / 100.0 - 0.032;
        frames.fade_on = true;
        frames.vignette_on = false;
        for (renderer, gpu) in [("cpu", false), ("gpu", true)] {
            let _watchdog = watchdog("vr7_comfort_and_camera_restoration");
            let save = |name: &str, eyes: &[Vec<u8>; EYES]| {
                for (k, eye) in eyes.iter().enumerate() {
                    let pixels: Vec<[u8; 4]> =
                        eye.chunks_exact(4).map(|p| p.try_into().unwrap()).collect();
                    std::fs::write(
                        std::path::Path::new(&out)
                            .join(format!("{preset}-{renderer}-{name}-eye{k}.png")),
                        mercs_render::png::encode_rgba(extent.0, extent.1, &pixels),
                    )
                    .unwrap();
                }
            };
            hold_head(&mut frames, HeadPose::default());
            let (seated, before) = with_world(&mut client, &mut held, gpu, |c| {
                comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
            });
            save("seated", &before);
            let fingerprint = crate::flight_record::state_hash(&client.runtime);
            let effects = client.runtime.effects.clone();
            let tick = client.runtime.tick;
            let aim = client.runtime.presentation_aim_ray();
            for (name, excess) in [("boundary", 0.0), ("half-fade", 0.05), ("black", 0.11)] {
                hold_head(
                    &mut frames,
                    HeadPose {
                        position: [boundary + excess, 0.0, 0.0],
                        ..HeadPose::default()
                    },
                );
                let (held_views, eyes) = with_world(&mut client, &mut held, gpu, |c| {
                    comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
                });
                println!(
                    "vr7: {preset},{renderer},{name}: physical_x={}, past={}, fade={}",
                    boundary + excess,
                    frames.head.lean.excess,
                    frames.comfort.fade
                );
                assert!((frames.head.lean.excess - excess).abs() < 0.002);
                if name == "black" {
                    assert!(
                        eyes.iter()
                            .all(|e| e.chunks_exact(4).all(|p| p[..3] == [0, 0, 0]))
                    );
                }
                save(name, &eyes);
                if name == "half-fade" {
                    frames.fade_on = false;
                    let (control_views, control) = with_world(&mut client, &mut held, gpu, |c| {
                        comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
                    });
                    assert_eq!(
                        held_views, control_views,
                        "fade never changes the clamped eye pose"
                    );
                    for k in 0..2 {
                        assert!(
                            differing_pixels(&eyes[k], &control[k]) > 1000,
                            "fade visibly activates in each eye"
                        );
                    }
                    save("half-fade-off", &control);
                    frames.fade_on = true;
                }
            }
            hold_head(&mut frames, HeadPose::default());
            let (_, recovered) = with_world(&mut client, &mut held, gpu, |c| {
                comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
            });
            assert_eq!(before, recovered, "fade fully recovers");
            save("recovered", &recovered);
            // Drive the actual comfort drawing with a held turning strength;
            // the update-rate entry/release is independently covered numerically.
            frames.comfort.vignette = 1.0;
            frames.vignette_on = true;
            let (_, vignette) = with_world(&mut client, &mut held, gpu, |c| {
                comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
            });
            save("vignette", &vignette);
            assert!(differing_pixels(&before[0], &vignette[0]) > 1000);
            for k in 0..2 {
                let centre = ((extent.1 / 2 * extent.0 + extent.0 / 2) * 4) as usize;
                assert_eq!(
                    &before[k][centre..centre + 3],
                    &vignette[k][centre..centre + 3],
                    "vignette leaves the gaze centre clear"
                );
            }
            frames.vignette_on = false;
            for name in ["outside", "free", "ordnance"] {
                let saved_shots = client.runtime.projectiles.clone();
                if name == "ordnance" {
                    use mercs_sim::{
                        movement::Vector3,
                        projectiles::{Spawn, SpawnOutcome},
                    };
                    // A player-owned live missile aimed at a real scene actor,
                    // so the existing Enhanced thermal feed has a visible subject.
                    let target = client
                        .runtime
                        .ai
                        .first()
                        .expect("scene actor")
                        .mech
                        .position;
                    let source = client.runtime.player_shot_source();
                    let shot = client.runtime.projectiles.spawn(Spawn {
                        position: Vector3 {
                            x: target.x,
                            y: target.y + 500.0,
                            z: target.z - 5000.0,
                        },
                        velocity: Vector3 {
                            x: 0.0,
                            y: 0.0,
                            z: 100.0,
                        },
                        acceleration: Vector3::default(),
                        damage: 1.0,
                        heat_payload: 0.0,
                        source,
                        impact_effect: 0,
                        lifetime_ticks: 1000,
                        cadence_remainder: 0,
                        weapon_type: 4,
                        streak: false,
                        carries_light: false,
                        target: None,
                    });
                    let SpawnOutcome::Created(slot) = shot else {
                        panic!("missile fixture");
                    };
                    assert!(client.runtime.projectiles.flag_ordnance(slot));
                    client.ordnance_return = Some(ViewMode::Cockpit);
                    assert!(client.ordnance_placement().is_some());
                    // Diagnose the source image separately from the cockpit atlas.
                    use mercs_render::device::Device;
                    let [_, _, w, h] = client
                        .cockpit_instruments
                        .borrow()
                        .as_ref()
                        .unwrap()
                        .camera_feed_rect()
                        .unwrap();
                    let camera = client.placement(ViewMode::Chase);
                    let fov = client.fov_y(ViewMode::Chase);
                    let frustum = crate::reach::Frustum::looking(
                        camera.eye,
                        camera.forward(),
                        fov,
                        w as f32 / h as f32,
                    );
                    let world = client.world_through(ViewMode::Chase, &frustum, false, false);
                    let colours: std::collections::BTreeSet<_> =
                        world.solid.iter().filter_map(|f| f.outline).collect();
                    if client.enhancing(ViewMode::Chase) {
                        assert!(
                            colours.iter().any(|rgb| rgb.iter().any(|v| *v > 32)),
                            "thermal outlines use the settled mission palette"
                        );
                    }
                    let actor = client.runtime.ai.first().unwrap();
                    let actual_pose = client.live_placement_with_pitch(actor.actor_index);
                    let actual_offset = actual_pose.0.minus(camera.eye);
                    println!(
                        "vr7-ordnance-target: actual_pose={actual_pose:?}, depth={}, vertical_offset={}",
                        actual_offset.dot(camera.forward()),
                        actual_offset.y
                    );
                    println!(
                        "vr7-ordnance: {preset},{renderer}, target_actor={}, chassis={:?}, camera={:?}, target={target:?}, solid={}, outlines={}, colours={colours:?}",
                        actor.actor_index,
                        client.drawn_chassis(actor.actor_index),
                        camera,
                        world.solid.len(),
                        world.solid.iter().filter(|f| f.outline.is_some()).count()
                    );
                    let folder = std::path::Path::new(&out).join("ordnance-source");
                    std::fs::create_dir_all(&folder).unwrap();
                    for direct in [false, true] {
                        pair.begin_frame(client.background).unwrap();
                        with_world(&mut client, &mut held, gpu, |c| {
                            if direct {
                                c.render_view(
                                    &mut pair,
                                    Rect::new(0, 0, w as i32, h as i32),
                                    camera,
                                    1.0 / ((fov * 0.5).tan() * w as f32 / h as f32),
                                    &c.point_lights(),
                                    crate::ViewLook {
                                        enhanced: c.enhancing(ViewMode::Chase),
                                        hidden_shot: Some(slot),
                                    },
                                );
                                pair.frame_boundary();
                            } else {
                                assert!(crate::vr_comfort::capture_camera(
                                    &mut pair,
                                    c,
                                    ViewMode::Chase
                                ));
                            }
                        });
                        let pixels = pair.read_back().unwrap();
                        let pixels = crop(&pixels, Rect::new(0, 0, w as i32, h as i32));
                        let rgba: Vec<[u8; 4]> = pixels
                            .chunks_exact(4)
                            .map(|p| p.try_into().unwrap())
                            .collect();
                        let bright = rgba
                            .iter()
                            .filter(|p| p[0].max(p[1]).max(p[2]) > 32)
                            .count();
                        println!(
                            "vr7-ordnance: {preset},{renderer}, direct={direct}, source_bright_pixels={bright}"
                        );
                        assert!(bright > 100, "ordnance source has a visible subject");
                        std::fs::write(
                            folder.join(format!("{preset}-{renderer}-direct-{direct}.png")),
                            mercs_render::png::encode_rgba(w, h, &rgba),
                        )
                        .unwrap();
                    }
                }
                if name == "free" {
                    let p = client.placement(ViewMode::Chase);
                    client.free.start(p.eye, p.heading_degrees() + 30.0, -10.0);
                }
                let pages = client.dash_pages();
                let (views, eyes) = with_world(&mut client, &mut held, gpu, |c| {
                    comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Chase)
                });
                assert_eq!(views, seated, "head stays seated for {name}");
                assert_eq!(
                    pages,
                    client.dash_pages(),
                    "camera cannot select an instrument page"
                );
                assert!(
                    differing_pixels(&before[0], &eyes[0]) > 100,
                    "centre camera visible: {name}"
                );
                save(name, &eyes);
                client.free.stop();
                client.ordnance_return = None;
                client.runtime.projectiles = saved_shots;
                let (_, restored) = with_world(&mut client, &mut held, gpu, |c| {
                    comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
                });
                assert_eq!(before, restored, "instruments restore after {name}");
                save(&format!("{name}-restored"), &restored);
            }
            // Exercise the archive/no-display route: remove the remade package
            // and instruments so the actual archive cockpit is drawn.
            let remade = client.remade.take();
            let instruments = client.cockpit_instruments.borrow_mut().take();
            assert!(!crate::vr_comfort::has_centre(&client));
            let (_, archive) = with_world(&mut client, &mut held, gpu, |c| {
                comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
            });
            let (_, panel) = with_world(&mut client, &mut held, gpu, |c| {
                comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Chase)
            });
            let (_, restored) = with_world(&mut client, &mut held, gpu, |c| {
                comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
            });
            assert!(
                differing_pixels(&archive[0], &panel[0]) > 1000,
                "virtual centre camera activates"
            );
            assert_eq!(archive, restored, "virtual centre camera restores");
            save("archive-seated", &archive);
            save("archive-camera", &panel);
            save("archive-restored", &restored);
            client.remade = remade;
            *client.cockpit_instruments.borrow_mut() = instruments;
            assert_eq!(
                crate::flight_record::state_hash(&client.runtime),
                fingerprint,
                "all presentation leaves full replay fingerprint unchanged"
            );
            assert_eq!(
                client.runtime.effects, effects,
                "effects viewer and pool unchanged"
            );
            assert_eq!(client.runtime.tick, tick);
            assert_eq!(
                client.runtime.presentation_aim_ray(),
                aim,
                "presentation leaves aim unchanged"
            );
        }
    }
}

#[test]
#[ignore = "needs local archive and scheduled GPU"]
fn stereo_match_chat_review() {
    use crate::vr_hud_place::{self as place, Resolved};
    use mercs_campaign::ruleset::{GroundRelief, Ruleset};
    use mercs_net::msg::{ChatRelay, ChatScope, Presence, ScoreBoard, ScoreLine};
    use winit::keyboard::KeyCode;
    let _guard = watchdog("stereo_match_chat_review");
    let path = std::env::var("MERCS_PRJ").unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let out = std::path::PathBuf::from(std::env::var("MERCS_RENDER_OUT").unwrap());
    let size = (1280, 1280);
    for (name, mut rules) in [
        ("classic", Ruleset::CLASSIC),
        ("enhanced", Ruleset::ENHANCED),
    ] {
        rules.rules.ground_relief = GroundRelief::Flat;
        let mut client = flight(&bytes, &path, rules);
        let at = client.runtime.pilots[0].mech.position;
        for _ in 0..365 {
            client.frame_palette([at.x, at.z], 1);
        }
        let (mut frames, mut pair) = shared(size, 1000.).unwrap();
        let mut held = Some(hold(&client, &mut pair));
        let mut layer = Framebuffer::new(1, 1);
        hold_head(&mut frames, HeadPose::default());
        for (anchor, resolved, yaw) in [
            ("head", Resolved::default(), 0.),
            ("turn", Resolved::control(), -38.),
            ("away", Resolved::control(), 38.),
        ] {
            place::force(Some(resolved));
            hold_head(
                &mut frames,
                HeadPose {
                    yaw_degrees: yaw,
                    ..Default::default()
                },
            );
            client.hud_off = yaw != 0.;
            frames.vignette_on = yaw != 0.;
            let mut reference = None;
            for state in ["bare", "receive", "draft"] {
                frames.comfort.vignette = if yaw != 0. { 1. } else { 0. };
                client.review_chat = None;
                if state != "bare" {
                    let mut chat = crate::match_chat::Chat::new(true);
                    let board = ScoreBoard {
                        leader: None,
                        players: vec![ScoreLine {
                            slot: 1,
                            name: "LongRangeCourier".into(),
                            score: 0,
                            kills: 0,
                            presence: Presence::Here,
                        }],
                    };
                    for (scope, text) in [
                        (ChatScope::All, "Good luck!"),
                        (
                            ChatScope::Team,
                            "Meet at the northern gate. Follow the markers to the landing pad.",
                        ),
                    ] {
                        chat.receive(
                            std::time::Instant::now(),
                            ChatRelay {
                                from: 1,
                                scope,
                                text: text.into(),
                            },
                            0,
                            Some(&board),
                        );
                    }
                    if state == "draft" {
                        chat.touch(KeyCode::Enter, None, |_| panic!());
                        chat.touch(KeyCode::Tab, None, |_| panic!());
                        chat.touch(KeyCode::KeyA, Some("Arriving in ten"), |_| panic!());
                    }
                    client.review_chat = Some(chat);
                }
                if anchor == "head" && state != "bare" {
                    with_world(&mut client, &mut held, true, |c| {
                        crate::compose_hardware(&mut pair, c, ViewMode::Cockpit, None, &mut layer)
                            .unwrap()
                            .unwrap();
                    });
                    let screen = pair.read_back().unwrap();
                    image::save_buffer(
                        out.join(format!("{name}-monitor-{state}.png")),
                        screen.colour.as_flattened(),
                        screen.width,
                        screen.height,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                }
                let (_, eyes) = with_world(&mut client, &mut held, true, |c| {
                    comfort_frame(&mut frames, &mut pair, c, &mut layer, ViewMode::Cockpit)
                });
                for (k, eye) in eyes.iter().enumerate() {
                    if let Some(ref bare) = reference {
                        let baseline: &[Vec<u8>; 2] = bare;
                        let changed = differing_pixels(&baseline[k], eye);
                        println!("{name} {anchor} {state} eye {k}: {changed} pixels");
                        assert!(changed > 5000, "chat absent in eye {k}");
                    }
                    if state != "bare" {
                        image::save_buffer(
                            out.join(format!("{name}-{anchor}-{state}-{k}.png")),
                            eye,
                            size.0,
                            size.1,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                }
                if state == "bare" {
                    reference = Some(eyes);
                }
            }
        }
        place::force(None);
    }
}
