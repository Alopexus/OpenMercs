//! **N10's motion review**: a camera approaching one prop through each of
//! its changes of level, in both stand-in eyes at the headset's size, under
//! each way of changing level ([`Transitions`]). An instrument, ignored:
//! it needs a GPU and builds the library into the cache it is given.
//!
//! Two sequences a change of level:
//!
//! - **approach**: both eyes and the level's distance move together from
//!   1.2 to 0.6 of the change's distance, as a flight moves them;
//! - **level-only**: the eyes stay at 0.9 of it while the distance the
//!   level is picked from moves as in the approach, so every pixel that
//!   changes is the change of level's own.
//!
//! Per frame and eye it records the level, coverage and morph drawn, the
//! triangles, the prop's pixels, the pixels that changed since the last
//! frame and the **detached arrivals**: pixels the prop newly covers with
//! none of its pixels within two of them in the last frame, which is what a
//! branch or a block popping in makes and a branch growing out of its
//! parent does not. Both eyes' selections are checked equal. The left eye's
//! central crop is written for the clips.
//!
//! **N21**: `MERCS_N10_SNAGS=kept|full|n10` picks the snags' levels under
//! the morph ([`Snags`]; the folder is then `<kind>-morph-<snags>`),
//! `MERCS_N10_PROP` a prop by its name's start (`snag_burnt_1`), and each
//! level-only sequence also records what its change of level adds and takes
//! away over the whole sequence, first frame against last, in each eye
//! (`whole`: `emerged`, `vanished`, `emerged_detached`): what a branch
//! growing out of its parent makes, which no single frame's detached
//! arrivals see.
//!
//! ```text
//! MERCS_RENDER_OUT=<fresh folder> MERCS_N10_KIND=broadleaf|conifer|snag|shrub|grass|rock
//! MERCS_N10_MODE=morph|dither|off [MERCS_N10_SNAGS=kept|full|n10] [MERCS_N10_PROP=<name>]
//! [MERCS_N10_EYE=2364] [MERCS_N10_STEPS=48]
//! [MERCS_DRESSING_SCENE=bet1scn1] <client tests> dressing::approach -- --ignored
//! ```

use super::*;
use mercs_render::{math::Vec3, raster::Lighting, texture::SkyAnimation};

const BACKGROUND: [u8; 4] = [100, 130, 160, 255];
/// The eyes' separation, units: 64 mm.
const IPD: f64 = 6.4;
/// The eye's height over the prop's foot, units: a Catapult's cockpit.
const EYE_HEIGHT: f64 = 900.0;
/// The stand-in eye's field of view, degrees, square.
const FOV_DEGREES: f32 = 100.0;

/// What one rendered eye shows.
struct Shot {
    colour: Vec<[u8; 4]>,
    painted: Vec<bool>,
}

fn painted_of(colour: &[[u8; 4]]) -> Vec<bool> {
    colour.iter().map(|p| p[..3] != BACKGROUND[..3]).collect()
}

/// The pixels newly painted in `now` with nothing painted within `radius`
/// of them in `before`.
fn detached(before: &[bool], now: &[bool], side: usize, radius: usize) -> usize {
    // A summed-area table of `before`.
    let mut sum = vec![0u32; (side + 1) * (side + 1)];
    for y in 0..side {
        let mut row = 0u32;
        for x in 0..side {
            row += u32::from(before[y * side + x]);
            sum[(y + 1) * (side + 1) + x + 1] = sum[y * (side + 1) + x + 1] + row;
        }
    }
    let mut count = 0;
    for y in 0..side {
        for x in 0..side {
            let at = y * side + x;
            if !now[at] || before[at] {
                continue;
            }
            let (x0, y0) = (x.saturating_sub(radius), y.saturating_sub(radius));
            let (x1, y1) = ((x + radius + 1).min(side), (y + radius + 1).min(side));
            let near = sum[y1 * (side + 1) + x1] + sum[y0 * (side + 1) + x0]
                - sum[y0 * (side + 1) + x1]
                - sum[y1 * (side + 1) + x0];
            count += usize::from(near == 0);
        }
    }
    count
}

#[test]
#[ignore = "bounded GPU motion review: explicit kind, mode and a fresh MERCS_RENDER_OUT"]
fn stereo_lod_approach() {
    let _watchdog = super::tests::watchdog("stereo_lod_approach");
    let var = |name: &str| std::env::var(name).ok();
    let kind = var("MERCS_N10_KIND").unwrap_or_else(|| "broadleaf".into());
    let mode = match var("MERCS_N10_MODE").as_deref() {
        Some("off") => Transitions::Off,
        Some("dither") => Transitions::Dither,
        _ => Transitions::Morph,
    };
    let side: u32 = var("MERCS_N10_EYE")
        .and_then(|v| v.parse().ok())
        .unwrap_or(2364);
    let steps: u32 = var("MERCS_N10_STEPS")
        .and_then(|v| v.parse().ok())
        .unwrap_or(48);
    let scene = var("MERCS_DRESSING_SCENE").unwrap_or_else(|| "bet1scn1".into());
    let biome = mercs_dressing::biome::for_scene(&scene).expect("a biome");
    let snags_word = var("MERCS_N10_SNAGS");
    let snags = Snags::of(snags_word.as_deref());
    let label = match (&snags_word, mode) {
        (Some(_), Transitions::Morph) => format!("{kind}-morph-{snags:?}"),
        _ => format!("{kind}-{mode:?}"),
    };
    let folder = std::path::PathBuf::from(var("MERCS_RENDER_OUT").expect("a fresh folder"))
        .join(label.to_ascii_lowercase());
    std::fs::create_dir_all(&folder).unwrap();
    let wanted = var("MERCS_N10_PROP").unwrap_or_else(|| kind.clone());

    // One copy of the kind's first prop (or the one named), alone at the
    // origin, its phase putting its changes at exactly the layer's
    // distances.
    let dressing = super::tests::review_dressing_with(biome, false, mode, snags, [1.0, 1.0]);
    let mut built = {
        let mut state = dressing.state.lock().unwrap();
        let State::Ready(built) = std::mem::replace(&mut *state, State::Making) else {
            panic!("built")
        };
        Arc::try_unwrap(built).ok().unwrap()
    };
    let prop = built
        .props
        .iter()
        .position(|p| p.name.starts_with(&wanted))
        .unwrap_or_else(|| panic!("no {wanted} in {}", biome.name()));
    let (name, layer, height) = {
        let p = &built.props[prop];
        (p.name.clone(), p.layer, p.height)
    };
    let phase = (std::f64::consts::PI) as f32;
    assert!((jitter(phase) - 1.0).abs() < 1e-6);
    built.copies = vec![Standing {
        at: [0.0; 3],
        turn: [1.0, 0.0, 1.0],
        prop: prop as u16,
        tint: 1.0,
        paint: [1.0; 3],
        phase,
        up: [0.0, 1.0, 0.0],
        reach: 100.0,
    }];
    built.cells = vec![Cell {
        layer,
        centre: [0.0; 2],
        low: -100.0,
        high: height + 100.0,
        copies: 0..1,
        padding: height,
        whole: false,
    }];
    *dressing.state.lock().unwrap() = State::Ready(Arc::new(built));
    let built = dressing.built().unwrap();
    let mut device = Hardware::headless(side, side).expect("device");
    dressing.adopt(&mut device, true);

    let target = [0.0, height * 0.5, 0.0];
    let fov = FOV_DEGREES.to_radians();
    let at_distance = |d: f64| -> [f64; 3] {
        let h = (d * d - EYE_HEIGHT * EYE_HEIGHT).max(1.0).sqrt();
        [0.0, EYE_HEIGHT, -h]
    };
    let mut render = |view: [f64; 3], lod: [f64; 3]| -> ([Shot; 2], Chosen) {
        let forward = Vec3::new(
            (target[0] - view[0]) as f32,
            (target[1] - view[1]) as f32,
            (target[2] - view[2]) as f32,
        );
        let mut signature = None;
        let mut shots = Vec::with_capacity(2);
        let mut chosen = None;
        for offset in [-IPD * 0.5, IPD * 0.5] {
            let eye = [view[0] + offset, view[1], view[2]];
            let frame = ResidentWorldFrame {
                view_projection: Mat4::perspective(fov, 1.0, 10.0, 4_000_000.0).multiply(
                    Mat4::look_along(Vec3::new(0.0, 0.0, 0.0), forward, Vec3::new(0.0, 1.0, 0.0)),
                ),
                eye: Vec3::new(eye[0] as f32, eye[1] as f32, eye[2] as f32),
                lighting: Lighting {
                    ambient: 0.65,
                    ..Lighting::default()
                },
                fog: None,
                far: f32::INFINITY,
                backface: false,
                sky: SkyAnimation::STILL,
                floor_texels: None,
            };
            let picked = select(&built, &[[0.0; 4]; 4], eye, lod, f64::INFINITY, 1.0);
            let sign: Vec<_> = picked
                .layers
                .iter()
                .flat_map(|layer| layer.iter())
                .flat_map(|(mesh, instances)| {
                    instances.iter().map(move |i| {
                        (
                            *mesh,
                            i.colour[3].to_bits(),
                            i.morph.to_bits(),
                            i.lod_right.map(f32::to_bits),
                        )
                    })
                })
                .collect();
            match &signature {
                Some(previous) => assert_eq!(previous, &sign, "both eyes draw one selection"),
                None => signature = Some(sign),
            }
            assert_eq!(device.begin_frame(BACKGROUND), Ok(true));
            dressing.draw(&mut device, &frame, eye, lod, 600);
            device.frame_boundary();
            let shot = device.read_back().unwrap();
            let painted = painted_of(&shot.colour);
            shots.push(Shot {
                colour: shot.colour,
                painted,
            });
            chosen = Some(picked);
        }
        let [left, right]: [Shot; 2] = shots.try_into().ok().unwrap();
        ([left, right], chosen.unwrap())
    };

    let reaches = REACHES[layer];
    let mut records = Vec::new();
    for (boundary, threshold) in reaches.levels.into_iter().enumerate() {
        if !threshold.is_finite() {
            continue;
        }
        let change = threshold * 100.0;
        // The crop: the prop at the approach's nearest, with a margin.
        let (nearest, _) = render(at_distance(change * 0.6), at_distance(change * 0.6));
        let (mut lo, mut hi) = ([side as usize; 2], [0usize; 2]);
        for (k, &p) in nearest[0].painted.iter().enumerate() {
            if p {
                let (x, y) = (k % side as usize, k / side as usize);
                lo = [lo[0].min(x), lo[1].min(y)];
                hi = [hi[0].max(x), hi[1].max(y)];
            }
        }
        assert!(hi[0] > lo[0], "positive prop pixels at the nearest");
        let extent = ((hi[0] - lo[0]).max(hi[1] - lo[1]) as f64 * 1.2).max(96.0);
        let crop = (extent as usize).min(side as usize) & !1;
        let centre = [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2];
        let origin = [
            centre[0].saturating_sub(crop / 2).min(side as usize - crop),
            centre[1].saturating_sub(crop / 2).min(side as usize - crop),
        ];
        for sequence in ["approach", "level-only"] {
            let mut before: Option<[Shot; 2]> = None;
            let mut first: Option<Vec<Vec<bool>>> = None;
            let mut rows = Vec::new();
            for step in 0..=steps {
                let d = change * (1.2 - 0.6 * f64::from(step) / f64::from(steps));
                let lod = at_distance(d);
                let view = if sequence == "approach" {
                    lod
                } else {
                    at_distance(change * 0.9)
                };
                let (shots, chosen) = render(view, lod);
                let mut eyes = Vec::new();
                for (e, shot) in shots.iter().enumerate() {
                    let painted = shot.painted.iter().filter(|&&p| p).count();
                    // A snag's card at 360 m is a few dozen thin pixels.
                    let least = if boundary + 1 == IMPOSTOR_LEVEL {
                        4
                    } else {
                        20
                    };
                    assert!(
                        painted > least,
                        "positive prop pixels: {name} b{boundary} {sequence} {step}: {painted}"
                    );
                    let (changed, arrivals) = match &before {
                        Some(previous) => (
                            previous[e]
                                .colour
                                .iter()
                                .zip(&shot.colour)
                                .filter(|(a, b)| a[..3] != b[..3])
                                .count(),
                            detached(&previous[e].painted, &shot.painted, side as usize, 2),
                        ),
                        None => (0, 0),
                    };
                    eyes.push(serde_json::json!({"painted": painted, "changed": changed, "detached": arrivals}));
                }
                let drawn: Vec<_> = chosen
                    .layers
                    .iter()
                    .flat_map(|layer| layer.iter())
                    .map(|(mesh, instances)| {
                        let i = &instances[0];
                        serde_json::json!({"mesh": mesh, "coverage": i.colour[3], "morph": i.morph})
                    })
                    .collect();
                // The left eye's crop, for the clips.
                let mut pixels = Vec::with_capacity(crop * crop);
                for y in origin[1]..origin[1] + crop {
                    let row = y * side as usize;
                    pixels.extend_from_slice(
                        &shots[0].colour[row + origin[0]..row + origin[0] + crop],
                    );
                }
                let file = format!("b{boundary}-{sequence}-{step:03}.png");
                std::fs::write(
                    folder.join(&file),
                    mercs_render::png::encode_rgba(crop as u32, crop as u32, &pixels),
                )
                .unwrap();
                if first.is_none() {
                    first = Some(shots.iter().map(|s| s.painted.clone()).collect());
                }
                rows.push(serde_json::json!({
                    "step": step,
                    "metres": d / 100.0,
                    "drawn": drawn,
                    "triangles": chosen.triangles,
                    "eyes": eyes,
                    "crop": file,
                }));
                before = Some(shots);
            }
            // The whole change of level, first frame against last, with the
            // view held: what it adds (grown in or popped) and takes away.
            let whole: Vec<_> = match (sequence, &first, &before) {
                ("level-only", Some(first), Some(last)) => first
                    .iter()
                    .zip(last.iter())
                    .map(|(a, b)| {
                        let emerged = a.iter().zip(&b.painted).filter(|(x, y)| !**x && **y).count();
                        let vanished = a.iter().zip(&b.painted).filter(|(x, y)| **x && !**y).count();
                        let apart = detached(a, &b.painted, side as usize, 2);
                        serde_json::json!({"emerged": emerged, "vanished": vanished, "emerged_detached": apart})
                    })
                    .collect(),
                _ => Vec::new(),
            };
            records.push(serde_json::json!({
                "boundary": boundary,
                "change_metres": threshold,
                "sequence": sequence,
                "frames": rows,
                "whole": whole,
            }));
        }
    }
    std::fs::write(
        folder.join("approach.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "kind": kind,
            "prop": name,
            "biome": biome.name(),
            "mode": format!("{mode:?}"),
            "snags": format!("{snags:?}"),
            "eye_pixels": side,
            "fov_degrees": FOV_DEGREES,
            "ipd_units": IPD,
            "eye_height_units": EYE_HEIGHT,
            "steps": steps,
            "background": BACKGROUND,
            "records": records,
        }))
        .unwrap(),
    )
    .unwrap();
}
