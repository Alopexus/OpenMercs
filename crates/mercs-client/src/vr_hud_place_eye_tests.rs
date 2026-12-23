// Included inside vr_frames::eye_tests (N06) to reuse the real stand-in
// device harness: the status HUD drawn through the frame's own path.

/// How far round the aim's pixel its reticle is kept out of a mask, pixels.
const AIM_KEEP_OUT: f32 = 80.0;

/// The pixels of an eye the status HUD changed: the eye drawn with it
/// against the same eye without, in RGB, outside `keep_out` (the aim's
/// reticle, which is not the status HUD's).
fn hud_mask(bare: &[u8], with: &[u8], side: u32, keep_out: Option<[f32; 2]>) -> Vec<bool> {
    bare.chunks_exact(4)
        .zip(with.chunks_exact(4))
        .enumerate()
        .map(|(i, (a, b))| {
            let (x, y) = ((i as u32 % side) as f32, (i as u32 / side) as f32);
            let near_aim = keep_out.is_some_and(|p| (x - p[0]).hypot(y - p[1]) < AIM_KEEP_OUT);
            !near_aim && a[..3] != b[..3]
        })
        .collect()
}

/// One eye's measure at a pose: the HUD's mask and the aim's pixel.
type EyeMeasure = (Vec<bool>, [f32; 2]);

/// `mask` without the pixels round `aim` that [`hud_mask`] keeps out of a
/// mask of its own aim (none where the aim is off the eye, not a number).
fn without_aim(mask: &[bool], side: u32, aim: [f32; 2]) -> Vec<bool> {
    mask.iter()
        .enumerate()
        .map(|(i, on)| {
            let (x, y) = ((i as u32 % side) as f32, (i as u32 / side) as f32);
            let near_aim = (x - aim[0]).hypot(y - aim[1]) < AIM_KEEP_OUT;
            *on && !near_aim
        })
        .collect()
}

/// A mask's centroid and count.
fn centroid(mask: &[bool], side: u32) -> ([f32; 2], usize) {
    let (mut sx, mut sy, mut n) = (0.0_f64, 0.0_f64, 0_usize);
    for (i, on) in mask.iter().enumerate() {
        if *on {
            sx += f64::from(i as u32 % side);
            sy += f64::from(i as u32 / side);
            n += 1;
        }
    }
    let n_f = n.max(1) as f64;
    ([(sx / n_f) as f32, (sy / n_f) as f32], n)
}

/// How much of two masks is shared: their intersection over their union.
fn overlap(a: &[bool], b: &[bool]) -> f32 {
    let (mut both, mut either) = (0_usize, 0_usize);
    for (p, q) in a.iter().zip(b) {
        both += usize::from(*p && *q);
        either += usize::from(*p || *q);
    }
    both as f32 / either.max(1) as f32
}

fn write_eye(out: &std::path::Path, name: &str, extent: (u32, u32), eye: &[u8]) {
    let pixels: Vec<[u8; 4]> = eye.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
    std::fs::write(
        out.join(format!("{name}.png")),
        mercs_render::png::encode_rgba(extent.0, extent.1, &pixels),
    )
    .unwrap();
}

/// **The status HUD follows the head; the aim stays in the world** (N06's
/// stand-in evidence), through the device path a flight draws: `sig2scn1`
/// from the remade Catapult's cockpit, Enhanced, at `MERCS_VR_EYE` an eye,
/// both world renderers, ground detail as `MERCS_RELIEF` says.
///
/// At each of V4's tour poses and along a yaw sweep, each eye is drawn
/// with the HUD and without; the pixels the HUD changed (the aim's reticle
/// kept out) are its mask. **Under the head anchor the mask holds still in
/// each eye** (its centroid within a few pixels of the head at rest, most
/// of it shared); **under the cockpit anchor, V5's, the control, it
/// moves** with any turn. In both, the aim's pixel (`vr_hud_place::Noted`)
/// moves with the head as the world does, and the simulation's tick and aim
/// are untouched. `MERCS_VIEWS_OUT` takes each eye as a PNG, the sweep's
/// frames numbered for a clip.
#[test]
#[ignore = "needs original MW2.PRJ and GPU; functional N06 evidence"]
fn n06_the_status_hud_follows_the_head_and_the_aim_stays_in_the_world() {
    use crate::vr_hud_place::{self as place, Anchor, Resolved};
    use mercs_campaign::ruleset::{GroundRelief, Ruleset};
    // The HUD is what two draws of a pose differ in, so nothing else may
    // change between them: the far cascade is drawn every frame (by default
    // every other one, a turned head's first draw reading the pose before
    // it), and the dash's radar map, drawn on a thread, is waited for.
    let mut env = crate::test_switches::Environment::hold();
    env.set("MERCS_SHADOW_REFRESH", "1");
    let _maps = crate::radar_map::wait_on_this_thread();
    let path = std::env::var("MERCS_PRJ").expect("archive");
    let bytes = std::fs::read(&path).expect("archive reads");
    let out = std::path::PathBuf::from(std::env::var("MERCS_VIEWS_OUT").expect("fresh folder"));
    std::fs::create_dir_all(&out).unwrap();
    let extent = std::env::var(EYE_ENV)
        .ok()
        .and_then(|v| parse_extent(&v))
        .unwrap_or(EYE);
    assert_eq!(extent.0, extent.1, "the masks are measured on square eyes");
    let side = extent.0;
    let relief_on = std::env::var("MERCS_RELIEF").is_ok_and(|v| v == "1");
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.rules.ground_relief = if relief_on {
        GroundRelief::Detailed
    } else {
        GroundRelief::Flat
    };
    ruleset.rules.ground_relief_strength = 1.0;
    let mut client = flight(&bytes, &path, ruleset);
    assert_eq!(client.runtime.relief.is_some(), relief_on);
    assert_eq!(client.relief_ground.is_some(), relief_on);
    println!("n06: enhanced relief installed={relief_on}, drawn={relief_on}");
    let tick = client.runtime.tick;
    let aim = client.runtime.presentation_aim_ray();
    let Some((mut frames, mut pair)) = shared(extent, 1000.0) else {
        panic!("stand-in GPU unavailable");
    };
    let mut held = Some(hold(&client, &mut pair));
    let mut layer = Framebuffer::new(1, 1);
    // The first located pose, at rest, is the reference.
    client.hud_off = true;
    with_world(&mut client, &mut held, true, |c| {
        posed_frame(&mut frames, &mut pair, c, &mut layer);
    });
    let sweep: Vec<(String, HeadPose)> = (0..=16)
        .map(|i| {
            let yaw = -40.0 + 5.0 * i as f32;
            (
                format!("sweep-{i:02}"),
                HeadPose {
                    yaw_degrees: yaw,
                    pitch_degrees: -0.25 * yaw,
                    roll_degrees: 0.2 * yaw,
                    position: [0.002 * yaw, 0.0, 0.0],
                },
            )
        })
        .collect();
    let mut poses: Vec<(String, HeadPose)> = POSES
        .iter()
        .map(|(name, pose)| ((*name).to_owned(), *pose))
        .collect();
    // Leaning past V7's clamp, right and forward, then turned while held.
    // Right 55 cm: the Catapult's lean volume reaches 44 to the right since
    // the owner's Blender pass of 2026-11-30 (38 before; its right pull
    // handle dropped, the wall pieces pressed out), and the clamp must hold
    // the head more than 5 cm back. Forward 50 since the view follows the
    // head to the faces (ADR 0333), 37 ahead.
    for (name, position, yaw) in [
        ("lean-right-55cm", [0.55, 0.0, 0.0], 0.0),
        ("lean-forward-50cm", [0.0, 0.0, -0.50], 0.0),
        ("lean-right-55cm-left-30", [0.55, 0.0, 0.0], 30.0),
    ] {
        poses.push((
            name.to_owned(),
            HeadPose {
                yaw_degrees: yaw,
                pitch_degrees: 0.0,
                roll_degrees: 0.0,
                position,
            },
        ));
    }
    poses.extend(sweep);
    for (renderer, gpu) in [("gpu", true), ("cpu", false)] {
        for anchor in [Anchor::Head, Anchor::Cockpit] {
            let _watchdog = watchdog("n06_the_status_hud_follows_the_head");
            // The cockpit anchor at V5's own placement, as the lever
            // resolves it (N15: the head's default is narrower). The head
            // anchor on N06's single plane, which this test measures (N20's
            // layouts place the compass and the panels apart).
            // The dash glance kept (B5 hides it by default): this test
            // measures the placement, and its tour looks down at the dash.
            place::force(Some(match anchor {
                Anchor::Head => Resolved {
                    placement: place::Placement {
                        layout: place::layout::Layout::Single,
                        dash_hide: false,
                        ..place::Placement::default()
                    },
                    ..Resolved::default()
                },
                Anchor::Cockpit => {
                    let control = Resolved::control();
                    Resolved {
                        placement: place::Placement {
                            dash_hide: false,
                            ..control.placement
                        },
                        ..control
                    }
                }
            }));
            let mut rest: Option<[EyeMeasure; 2]> = None;
            let mut rest_centre = [[f32::NAN; 2]; 2];
            for (name, pose) in &poses {
                // The CPU world draws the tour only: the sweep is the clip.
                if !gpu && name.starts_with("sweep") {
                    continue;
                }
                hold_head(&mut frames, *pose);
                client.hud_off = true;
                let (_, bare) = with_world(&mut client, &mut held, gpu, |c| {
                    posed_frame(&mut frames, &mut pair, c, &mut layer)
                });
                let _ = place::take_noted();
                client.hud_off = false;
                let (_, eyes) = with_world(&mut client, &mut held, gpu, |c| {
                    posed_frame(&mut frames, &mut pair, c, &mut layer)
                });
                let noted = place::take_noted().expect("the status HUD was drawn and noted");
                let clamped = frames.head.lean.clamped;
                if name.starts_with("lean-") {
                    println!("n06: {name}: the clamp held the head {clamped:.3} m back");
                    assert!(clamped > 0.05, "{name}: the clamp held only {clamped} m");
                }
                assert_eq!(noted.anchor, anchor);
                let mut now: Vec<EyeMeasure> = Vec::new();
                for k in 0..2 {
                    let aim_px = noted.eyes[k].aim;
                    let mask = hud_mask(&bare[k], &eyes[k], side, aim_px);
                    let (c, n) = centroid(&mask, side);
                    // Turned far enough, the cockpit's HUD leaves the eye.
                    assert!(
                        n > 1000 || anchor == Anchor::Cockpit,
                        "{name} eye {k}: the HUD drew only {n} pixels"
                    );
                    let hud_px = noted.eyes[k].pixel.unwrap_or([f32::NAN; 2]);
                    // The aim is kept out of each mask, and it moves over
                    // the HUD as the head turns, so a panel is missing from
                    // one mask and not from the other: the two are compared
                    // where neither pose's aim is kept out.
                    let (shift, shared) = rest.as_ref().map_or((0.0, 1.0), |r| {
                        let here = without_aim(&mask, side, r[k].1);
                        let rest = without_aim(&r[k].0, side, aim_px.unwrap_or([f32::NAN; 2]));
                        let (a, b) = (centroid(&here, side).0, centroid(&rest, side).0);
                        ((a[0] - b[0]).hypot(a[1] - b[1]), overlap(&here, &rest))
                    });
                    let aim_moved = rest.as_ref().and_then(|r| {
                        aim_px.map(|a| (a[0] - r[k].1[0]).hypot(a[1] - r[k].1[1]))
                    });
                    println!(
                        "n06: {},{renderer},{name},eye={k},hud_pixels={n},hud_centroid=({:.1},{:.1}),centroid_shift={shift:.2},shared={shared:.3},hud_centre_px={hud_px:?},hud_centre_eye_m={:?},aim_px={aim_px:?},aim_moved={aim_moved:?}",
                        anchor.word(),
                        c[0],
                        c[1],
                        noted.eyes[k].centre,
                    );
                    if rest.is_some() {
                        match anchor {
                            Anchor::Head => {
                                // The plane's middle, projected: exact.
                                let c = rest_centre[k];
                                assert!(
                                    (hud_px[0] - c[0]).hypot(hud_px[1] - c[1]) < 0.05,
                                    "{name} eye {k}: the HUD's middle went from {c:?} to {hud_px:?}"
                                );
                                // The drawn pixels: their mask also
                                // depends on what is behind them (a
                                // glyph over a like colour does not
                                // differ), so a looser bound. Below
                                // 1024 an eye, the HUD's strokes are a
                                // pixel wide and green over the dash's
                                // green screens when looking down; the
                                // mask then loses a quarter of them
                                // (down-35 at 512: 0.72 shared) with
                                // the middle exact, so only the exact
                                // check above holds there.
                                if side >= 1024 {
                                    assert!(
                                        shift < 15.0 && shared > 0.9,
                                        "{name} eye {k}: the head's HUD moved {shift} px, {shared} shared"
                                    );
                                }
                            }
                            Anchor::Cockpit => {
                                if pose.yaw_degrees.abs() >= 10.0 || pose.pitch_degrees.abs() >= 10.0 {
                                    assert!(
                                        shift > 50.0,
                                        "{name} eye {k}: the control moved only {shift} px"
                                    );
                                }
                            }
                        }
                    }
                    if rest.is_none() {
                        rest_centre[k] = hud_px;
                    }
                    now.push((mask, aim_px.unwrap_or([f32::NAN; 2])));
                    let stem = format!("{renderer}-{}-{name}-eye{k}", anchor.word());
                    if gpu || k == 0 {
                        write_eye(&out, &stem, extent, &eyes[k]);
                    }
                }
                if rest.is_none() {
                    let mut it = now.into_iter();
                    rest = Some([it.next().unwrap(), it.next().unwrap()]);
                }
                assert_eq!(client.runtime.tick, tick);
                assert_eq!(
                    client.runtime.presentation_aim_ray(),
                    aim,
                    "the head and the HUD never move the simulation's aim"
                );
            }
        }
    }
    place::force(None);
}

/// Every `step`-th pixel of an eye, as RGBA rows: a small PNG for a clip.
fn write_small(out: &std::path::Path, name: &str, side: u32, eye: &[u8], step: u32) {
    let small = side / step;
    let mut pixels = Vec::with_capacity((small * small) as usize);
    for y in 0..small {
        for x in 0..small {
            let i = ((y * step * side + x * step) * 4) as usize;
            pixels.push([eye[i], eye[i + 1], eye[i + 2], eye[i + 3]]);
        }
    }
    std::fs::write(
        out.join(format!("{name}.png")),
        mercs_render::png::encode_rgba(small, small, &pixels),
    )
    .unwrap();
}

/// **The status HUD fades on a glance at the dash, and the aim never does**
/// (N15's stand-in evidence), through the device path a flight draws, at
/// `MERCS_VR_EYE` an eye: one slow nod (`mercs_xr`'s `nod_at`, level to 35
/// degrees down and back over six seconds) drawn at 30 frames a second
/// with the glance stepped a thirtieth of a second a frame, the option on
/// and off. Each frame is drawn with the HUD and without; the status HUD's
/// pixels are those that differ outside the aim's reticle, and the aim's
/// those that differ within 30 pixels of its own.
///
/// Off, the HUD shows on every frame. On, it shows while the head is above
/// 20 degrees down, is gone (no pixel of it) once the fade has run, and
/// comes back below 14; it starts to fade only past 20 and back only above
/// 14, and its drawn weight never moves by more than a 0.25 s fade allows
/// in a frame. The aim's reticle is drawn in every frame of both. The
/// simulation's tick and aim are untouched. `MERCS_VIEWS_OUT` takes every
/// third frame's eyes, a quarter across, numbered for a clip.
#[test]
#[ignore = "needs original MW2.PRJ and GPU; functional N15 evidence"]
fn n15_the_status_hud_fades_on_a_glance_at_the_dash() {
    use crate::vr_hud_place::{self as place, Placement, Resolved};
    use mercs_campaign::ruleset::{GroundRelief, Ruleset};
    use mercs_xr::session::frame_loop::{NOD_SECONDS, nod_at};
    const RATE: f32 = 30.0;
    let path = std::env::var("MERCS_PRJ").expect("archive");
    let bytes = std::fs::read(&path).expect("archive reads");
    let out = std::path::PathBuf::from(std::env::var("MERCS_VIEWS_OUT").expect("fresh folder"));
    std::fs::create_dir_all(&out).unwrap();
    let extent = std::env::var(EYE_ENV)
        .ok()
        .and_then(|v| parse_extent(&v))
        .unwrap_or(EYE);
    assert_eq!(extent.0, extent.1, "the masks are measured on square eyes");
    let side = extent.0;
    let relief_on = std::env::var("MERCS_RELIEF").is_ok_and(|v| v == "1");
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.rules.ground_relief = if relief_on {
        GroundRelief::Detailed
    } else {
        GroundRelief::Flat
    };
    ruleset.rules.ground_relief_strength = 1.0;
    let mut client = flight(&bytes, &path, ruleset);
    println!("n15: enhanced relief installed={relief_on}");
    let tick = client.runtime.tick;
    let aim = client.runtime.presentation_aim_ray();
    let Some((mut frames, mut pair)) = shared(extent, 1000.0) else {
        panic!("stand-in GPU unavailable");
    };
    let mut held = Some(hold(&client, &mut pair));
    let mut layer = Framebuffer::new(1, 1);
    // The first located pose, at rest, is the reference.
    client.hud_off = true;
    with_world(&mut client, &mut held, true, |c| {
        posed_frame(&mut frames, &mut pair, c, &mut layer);
    });
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = (NOD_SECONDS as f32 * RATE).round() as u32;
    for hide in [true, false] {
        place::force(Some(Resolved {
            placement: Placement {
                dash_hide: hide,
                layout: place::layout::Layout::Single,
                ..Placement::default()
            },
            ..Resolved::default()
        }));
        place::reset_glance();
        let state = if hide { "hide" } else { "keep" };
        let mut full: Option<[f64; 2]> = None;
        let mut last_weight = 0.0_f32;
        let (mut began_out, mut began_in) = (None, None);
        let mut hidden_frames = 0;
        for i in 0..=count {
            let _watchdog = watchdog("n15_the_status_hud_fades_on_a_glance_at_the_dash");
            let pose = nod_at(f64::from(i) / f64::from(RATE));
            hold_head(&mut frames, pose);
            // The frame without the HUD steps the glance by nothing.
            place::force_glance_seconds(Some(0.0));
            client.hud_off = true;
            let (_, bare) = with_world(&mut client, &mut held, true, |c| {
                posed_frame(&mut frames, &mut pair, c, &mut layer)
            });
            let _ = place::take_noted();
            place::force_glance_seconds(Some(1.0 / RATE));
            client.hud_off = false;
            let (_, eyes) = with_world(&mut client, &mut held, true, |c| {
                posed_frame(&mut frames, &mut pair, c, &mut layer)
            });
            let noted = place::take_noted().expect("the status HUD was drawn and noted");
            let pitch = noted.pitch_down.expect("the head's pitch");
            let weight = noted.hide;
            // B5: the gaze against the thresholds where it looks (the
            // package's, or N15's pair without one).
            let below = noted.gaze.map_or(pitch, |g| g.below);
            let at = noted.at.expect("the thresholds where the head looks");
            if last_weight == 0.0 && weight > 0.0 && began_out.is_none() {
                began_out = Some((below, at.hide_below));
            }
            if last_weight == 1.0 && weight < 1.0 && began_in.is_none() {
                began_in = Some((below, at.show_above));
            }
            assert!(
                (weight - last_weight).abs() <= 1.0 / RATE / place::GLANCE_FADE_SECONDS + 1e-4,
                "{state} frame {i}: the hide went {last_weight} to {weight}"
            );
            last_weight = weight;
            let mut intensity = [0.0_f64; 2];
            for k in 0..2 {
                let aim_px = noted.eyes[k].aim;
                let mask = hud_mask(&bare[k], &eyes[k], side, aim_px);
                let (_, n) = centroid(&mask, side);
                intensity[k] = bare[k]
                    .chunks_exact(4)
                    .zip(eyes[k].chunks_exact(4))
                    .zip(&mask)
                    .filter(|(_, on)| **on)
                    .map(|((a, b), _)| {
                        (0..3)
                            .map(|c| f64::from(a[c].abs_diff(b[c])))
                            .sum::<f64>()
                    })
                    .sum();
                let aim_pixels = aim_px.map_or(0, |p| {
                    bare[k]
                        .chunks_exact(4)
                        .zip(eyes[k].chunks_exact(4))
                        .enumerate()
                        .filter(|(j, (a, b))| {
                            let (x, y) = ((*j as u32 % side) as f32, (*j as u32 / side) as f32);
                            (x - p[0]).hypot(y - p[1]) < 30.0 && a[..3] != b[..3]
                        })
                        .count()
                });
                println!(
                    "n15: {state},frame={i},pitch_down={pitch:.2},hide={weight:.3},eye={k},hud_pixels={n},hud_intensity={:.0},aim_pixels={aim_pixels}",
                    intensity[k]
                );
                assert!(aim_pixels > 0, "{state} frame {i} eye {k}: the aim is drawn");
                if weight == 0.0 {
                    assert!(n > 1000, "{state} frame {i} eye {k}: the HUD drew only {n} pixels");
                }
                if weight >= 1.0 {
                    assert_eq!(n, 0, "{state} frame {i} eye {k}: a hidden HUD drew {n} pixels");
                }
                if i % 3 == 0 {
                    write_small(&out, &format!("{state}-{i:03}-eye{k}"), side, &eyes[k], 4);
                }
            }
            if weight >= 1.0 {
                hidden_frames += 1;
            }
            if let Some(full) = full {
                // While shown at full weight, the HUD's drawn weight is its
                // own; fading, it falls with the weight, never at once.
                if weight > 0.0 && weight < 1.0 {
                    for k in 0..2 {
                        assert!(
                            intensity[k] < full[k] * 1.5,
                            "{state} frame {i} eye {k}: fading, the HUD drew more than in full"
                        );
                    }
                }
            } else {
                full = Some(intensity);
            }
            assert_eq!(client.runtime.tick, tick);
            assert_eq!(
                client.runtime.presentation_aim_ray(),
                aim,
                "the head and the HUD never move the simulation's aim"
            );
        }
        println!(
            "n15: {state}: hidden on {hidden_frames} frames; the fade out began at {began_out:?} degrees down, the fade in at {began_in:?}"
        );
        if hide {
            assert!(hidden_frames > 10, "hidden on only {hidden_frames} frames");
            let (out_at, hide_below) = began_out.expect("the HUD faded out");
            let (in_at, show_above) = began_in.expect("the HUD came back");
            assert!(out_at > hide_below, "faded out at {out_at} (below {hide_below})");
            assert!(in_at <= show_above, "came back at {in_at} (above {show_above})");
            assert_eq!(last_weight, 0.0, "back in full by the nod's end");
        } else {
            assert_eq!(hidden_frames, 0);
            assert!(began_out.is_none());
        }
    }
    place::force_glance_seconds(None);
    place::reset_glance();
    place::force(None);
}

/// **One stand-in frame seen through `lenses`**, as [`posed_frame`] draws
/// it, each eye's lens replaced before the frame composes: the stand-in's
/// own head and eyes, a headset's fields.
fn lensed_frame(
    frames: &mut VrFrames,
    pair: &mut Hardware,
    client: &crate::Client,
    layer: &mut Framebuffer,
    lenses: [crate::views::Tangents; EYES],
) -> ([View; EYES], [Vec<u8>; EYES]) {
    let mut frame = frames.begin().expect("the stand-in begins a frame");
    frames.locate(&mut frame);
    let head = client.head_frames(ViewMode::Cockpit, frames.head_settings());
    let mut views = frames
        .eye_views(&frame, &head, client.drawn_interior(), pair.size())
        .expect("the eyes' views");
    for (view, lens) in views.iter_mut().zip(lenses) {
        view.lens = crate::views::Lens::OffAxis(lens);
    }
    crate::compose_hardware_views(pair, client, ViewMode::Cockpit, None, layer, Some(&views))
        .expect("the frame composes")
        .expect("the frame was drawn");
    frames.end(frame, 0, Some(pair));
    let (_, eyes) = frames.stand_in_eyes().expect("the eyes read back");
    (views, eyes)
}

/// **The centre square about the crosshair through the owner's lenses**
/// (round nine; the stills for his report of round eight). `sig2scn1` from
/// the remade Catapult's cockpit, Enhanced, the GPU world, each eye 1024
/// square through the Steam Frame's fields (his `-Case H` trace: 49.7
/// degrees up, 59.7 down; the stand-in's own are 50 each way). The head is
/// pitched up until the crosshair (the aim, drawn per eye in the world)
/// stands at the eyes' vertical middle, where he centred it. Then the HUD
/// is drawn twice: **before**, the centre on the head's axis
/// (`centre_drop` 0, what round eight drew), and **after**, at the eyes'
/// middle (the default). The centre's middle and the aim in each eye are
/// printed; before, the middle stands about 5 degrees (some 31 pixels)
/// over the crosshair, after, within 3 pixels of it. Each eye is written
/// to `MERCS_VIEWS_OUT` as `r9-<before|after>-eye<k>.png`, the bare eye
/// beside as `r9-bare-eye<k>.png`.
#[test]
#[ignore = "needs original MW2.PRJ and GPU; round nine's centre stills"]
fn r9_the_centre_square_stands_about_the_crosshair_through_his_lenses() {
    use crate::views::Tangents;
    use crate::vr_hud_place::{self as place, Placement, Resolved};
    use mercs_campaign::ruleset::{GroundRelief, Ruleset};
    // The owner's Steam Frame: left, right, up, down, radians.
    const STEAM_FRAME: [[f32; 4]; 2] = [
        [-1.028_392_9, 0.881_573_7, 0.867_089_6, -1.042_489_6],
        [-0.877_850_2, 1.032_457, 0.869_969_5, -1.039_875_4],
    ];
    let lenses = STEAM_FRAME.map(|[l, r, u, d]| Tangents::of_angles(l, r, d, u));
    let path = std::env::var("MERCS_PRJ").expect("archive");
    let bytes = std::fs::read(&path).expect("archive reads");
    let out = std::path::PathBuf::from(std::env::var("MERCS_VIEWS_OUT").expect("fresh folder"));
    std::fs::create_dir_all(&out).unwrap();
    let side = 1024_u32;
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.rules.ground_relief = GroundRelief::Flat;
    let mut client = flight(&bytes, &path, ruleset);
    let tick = client.runtime.tick;
    let aim = client.runtime.presentation_aim_ray();
    let Some((mut frames, mut pair)) = shared((side, side), 1000.0) else {
        panic!("stand-in GPU unavailable");
    };
    let _watchdog = watchdog("r9_the_centre_square_stands_about_the_crosshair");
    let mut held = Some(hold(&client, &mut pair));
    let mut layer = Framebuffer::new(1, 1);
    let kept = |resolved: Resolved| Resolved {
        placement: Placement {
            dash_hide: false,
            ..resolved.placement
        },
        ..resolved
    };
    let after = kept(Resolved::default());
    let before = kept(Resolved {
        placement: Placement {
            centre_drop: Some(0),
            ..Placement::default()
        },
        ..Resolved::default()
    });
    // The first located pose, at rest, is the reference.
    client.hud_off = true;
    with_world(&mut client, &mut held, true, |c| {
        lensed_frame(&mut frames, &mut pair, c, &mut layer, lenses);
    });
    // Each eye's pixel row at an elevation, and back, through its lens.
    let row_of = |t: &Tangents, degrees: f32| {
        (t.up - degrees.to_radians().tan()) / (t.up - t.down) * side as f32
    };
    let elevation_of =
        |t: &Tangents, row: f32| (t.up - row / side as f32 * (t.up - t.down)).atan().to_degrees();
    let middle: Vec<f32> = lenses
        .iter()
        .map(|t| (t.up.atan() + t.down.atan()).to_degrees() * 0.5)
        .collect();
    // Where the aim stands at rest; the head pitched up by its height over
    // the eyes' middle brings it there.
    place::force(Some(after));
    client.hud_off = false;
    let _ = place::take_noted();
    with_world(&mut client, &mut held, true, |c| {
        lensed_frame(&mut frames, &mut pair, c, &mut layer, lenses);
    });
    let rest = place::take_noted().expect("the status HUD was drawn and noted");
    let lift: f32 = (0..2)
        .map(|k| {
            let a = rest.eyes[k].aim.expect("the aim is in the eye");
            elevation_of(&lenses[k], a[1]) - middle[k]
        })
        .sum::<f32>()
        * 0.5;
    println!(
        "r9: the aim at rest stands {lift:.2} degrees over the eyes' middle; the head pitched up by it"
    );
    hold_head(
        &mut frames,
        HeadPose {
            yaw_degrees: 0.0,
            pitch_degrees: lift,
            roll_degrees: 0.0,
            position: [0.0; 3],
        },
    );
    client.hud_off = true;
    let (_, bare) = with_world(&mut client, &mut held, true, |c| {
        lensed_frame(&mut frames, &mut pair, c, &mut layer, lenses)
    });
    for (k, eye) in bare.iter().enumerate() {
        write_eye(&out, &format!("r9-bare-eye{k}"), (side, side), eye);
    }
    client.hud_off = false;
    for (name, resolved) in [("before", before), ("after", after)] {
        place::force(Some(resolved));
        let _ = place::take_noted();
        let (_, eyes) = with_world(&mut client, &mut held, true, |c| {
            lensed_frame(&mut frames, &mut pair, c, &mut layer, lenses)
        });
        let noted = place::take_noted().expect("the status HUD was drawn and noted");
        for k in 0..2 {
            let hud = noted.eyes[k].pixel.expect("the centre is in the eye");
            let aim = noted.eyes[k].aim.expect("the aim is in the eye");
            let mask = hud_mask(&bare[k], &eyes[k], side, Some(aim));
            let (c, n) = centroid(&mask, side);
            let off = hud[1] - aim[1];
            println!(
                "r9: {name},eye={k},centre_px=({:.1},{:.1}),aim_px=({:.1},{:.1}),centre_minus_aim_rows={off:.1},centre_elev={:.2},aim_elev={:.2},eyes_middle={:.2},eyes_middle_row={:.1},frame_middle_row={},hud_pixels={n},hud_centroid=({:.1},{:.1})",
                hud[0],
                hud[1],
                aim[0],
                aim[1],
                elevation_of(&lenses[k], hud[1]),
                elevation_of(&lenses[k], aim[1]),
                middle[k],
                row_of(&lenses[k], middle[k]),
                side / 2,
                c[0],
                c[1],
            );
            assert!(
                (elevation_of(&lenses[k], aim[1]) - middle[k]).abs() < 0.3,
                "eye {k}: the aim at {aim:?} is not at the eyes' middle"
            );
            match name {
                "before" => assert!(off < -25.0, "eye {k}: before, the centre only {off} rows off"),
                _ => assert!(off.abs() < 3.0, "eye {k}: after, the centre {off} rows off the aim"),
            }
            write_eye(&out, &format!("r9-{name}-eye{k}"), (side, side), &eyes[k]);
        }
    }
    place::force(None);
    assert_eq!(client.runtime.tick, tick);
    assert_eq!(client.runtime.presentation_aim_ray(), aim);
}
