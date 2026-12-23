//! **The planted walk on every walking chassis** (`docs/PLAN_MECH_IK.md`,
//! M1): [`mercs_assets::gait::walk::Gait`] driven at a walk, a run and in
//! reverse, then stopped, on flat ground and on a 1-in-3 ramp, with each
//! foot's sole measured as the bench measures it (the middle of its contact
//! points, posed, in the world):
//!
//! - **no slide**: a foot down does not move through its stance (on flat
//!   ground to a unit; on the steep hill a foot may shift a few units where
//!   the two feet's reach and fold disagree);
//! - **no bury, no hang**: a foot down stands on the ground within a few
//!   units on the flat; on a slope a flat sole bridges the ground's curve;
//! - **the knee keeps its side**: the solved knee bends the way the seed's
//!   does;
//! - **a stop settles**: the feet are still within about a second.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-assets --test integration corpus_planted_walk:: -- --ignored --nocapture
//! ```

use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::gait::walk::{Gait, GaitInput, GaitRig, Tuning};
use mercs_assets::gait::{self, KneeSide, LegRig};
use mercs_assets::pose::Pose;
use mercs_assets::{chassis_animation, chassis_model};
use mercs_formats::prj_directory;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Each leg's contact points with the part that carries each.
pub fn soles(model: &ChassisModel, legs: &[LegRig; 2]) -> [Vec<(usize, [f32; 3])>; 2] {
    let read = |leg: &LegRig| {
        leg.sole_points(model, 3.0)
            .into_iter()
            .filter_map(|p| {
                leg.below_knee
                    .iter()
                    .copied()
                    .find(|&part| {
                        model.triangles[model.part_nodes[part].triangles.clone()]
                            .iter()
                            .flatten()
                            .any(|v| v.x == p[0] && v.y == p[1] && v.z == p[2])
                    })
                    .map(|part| (part, p))
            })
            .collect()
    };
    [read(&legs[0]), read(&legs[1])]
}

/// A sole's middle and its lowest point, model space, under `pose`.
fn sole_at(pose: &Pose, sole: &[(usize, [f32; 3])]) -> ([f32; 3], f32) {
    let n = sole.len().max(1) as f32;
    let mut mid = [0.0_f32; 3];
    let mut low = f32::MAX;
    for &(part, p) in sole {
        let q = gait::posed(pose, part, p);
        mid = [mid[0] + q[0] / n, mid[1] + q[1] / n, mid[2] + q[2] / n];
        low = low.min(q[1]);
    }
    (mid, low)
}

/// **A sole's gap to the ground**: each contact point against the ground
/// under it, at `position` (heading zero). The least gap: negative is the
/// deepest point buried, positive the foot hanging clear by that much.
pub fn sole_gap(
    pose: &Pose,
    sole: &[(usize, [f32; 3])],
    position: [f32; 3],
    ground: &dyn Fn(f32, f32) -> f32,
) -> f32 {
    sole.iter()
        .map(|&(part, p)| {
            let q = gait::posed(pose, part, p);
            q[1] + position[1] - ground(q[0] + position[0], q[2] + position[2])
        })
        .fold(f32::MAX, f32::min)
}

#[derive(Default, Debug, Clone, Copy)]
struct Measured {
    slide: f32,
    buried: f32,
    hanging: f32,
    clamped: usize,
    flipped: usize,
    settle: f32,
    plants: usize,
}

const DT: f32 = 1.0 / 60.0;

/// The trace's case name: `walk` or `ramp`, by the ground under z = 2000.
fn speed_case(_speed: f32, ground: &dyn Fn(f32, f32) -> f32) -> &'static str {
    if ground(0.0, 2_000.0) > 1.0 {
        "ramp"
    } else {
        "flat"
    }
}

/// Drive one chassis at `speed` for `seconds`, then stop for three, on
/// `ground`; measure.
#[allow(clippy::too_many_arguments)]
fn drive(
    model: &ChassisModel,
    animation: &chassis_animation::ChassisAnimation,
    rig: &GaitRig,
    soles: &[Vec<(usize, [f32; 3])>; 2],
    sides: [KneeSide; 2],
    speed: f32,
    run: f32,
    ground: &dyn Fn(f32, f32) -> f32,
) -> Measured {
    let mut gait = Gait::new();
    let tuning = Tuning::default();
    let mut m = Measured::default();
    let mut z = 0.0_f32;
    let mut down_at: [Option<[f32; 3]>; 2] = [None, None];
    let moving_frames = (8.0 / DT) as usize;
    let total = moving_frames + (3.0 / DT) as usize;
    let mut last_feet: Option<[[f32; 3]; 2]> = None;
    let mut last_moved = moving_frames;
    let trace = std::env::var("MERCS_GAIT_TRACE").is_ok();
    let trace_from: usize = std::env::var("MERCS_GAIT_TRACE_FROM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let trace_every: usize = std::env::var("MERCS_GAIT_TRACE_EVERY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    for frame in 0..total {
        let v = if frame < moving_frames { speed } else { 0.0 };
        z += v * DT;
        let position = [0.0, ground(0.0, z), z];
        let input = GaitInput {
            dt: DT,
            position,
            heading_degrees: 0.0,
            speed: v,
            drift: 0.0,
            turn_rate: 0.0,
            run_share: run,
            commanded: v,
            jets: false,
            supported: true,
            climb: 0.0,
            torso: &[],
        };
        let (pose, out) = gait.step(rig, model, animation, &input, ground, &tuning);
        m.clamped += usize::from(out.clamped[0]) + usize::from(out.clamped[1]);
        m.plants += usize::from(out.plants[0]) + usize::from(out.plants[1]);
        let mut feet = [[0.0_f32; 3]; 2];
        if trace
            && frame % trace_every == 0
            && frame >= trace_from
            && frame < trace_from + 400
            && std::env::var("MERCS_GAIT_TRACE").is_ok_and(|v| v == speed_case(speed, ground))
        {
            let tl: usize = std::env::var("MERCS_GAIT_TRACE_LEG")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let (mid, low) = sole_at(&pose, &soles[tl]);
            let t = out.footholds[tl];
            let knee = rig.legs[tl].knee_offset(&pose);
            let g = ground(mid[0] + position[0], mid[2] + position[2]);
            println!(
                "g {g:>6.1} f{frame:>4} ph {:.3} down {}{} clamp {} target y {:>7.1} z {:>8.1} | sole y {:>7.1} z {:>8.1} low {:>7.1} knee {:>6.1}",
                gait.phase(),
                out.down[0] as u8,
                out.down[1] as u8,
                out.clamped[0] as u8,
                t[1],
                t[2],
                mid[1] + position[1],
                mid[2] + position[2],
                low + position[1],
                knee
            );
        }
        for leg in 0..2 {
            let (mid, low) = sole_at(&pose, &soles[leg]);
            let world = [
                mid[0] + position[0],
                mid[1] + position[1],
                mid[2] + position[2],
            ];
            feet[leg] = world;
            // The knee's side, against the seed's.
            let offset = rig.legs[leg].knee_offset(&pose);
            let wrong = match sides[leg] {
                KneeSide::Forward => offset < -0.15 * rig.legs[leg].chain_length(),
                KneeSide::Reverse => offset > 0.15 * rig.legs[leg].chain_length(),
            };
            m.flipped += usize::from(wrong);
            // Skip the first second: the walk starting.
            if frame < 60 {
                continue;
            }
            if out.down[leg] {
                let _ = low;
                let gap = sole_gap(&pose, &soles[leg], position, ground);
                m.buried = m.buried.max(-gap);
                m.hanging = m.hanging.max(gap);
                match down_at[leg] {
                    None => down_at[leg] = Some(world),
                    Some(from) => {
                        let slid = (world[0] - from[0]).hypot(world[2] - from[2]);
                        if trace && slid > m.slide && slid > 2.0 {
                            println!(
                                "slide {slid:.1} at frame {frame} leg {leg}: from {from:?} to {world:?}"
                            );
                        }
                        m.slide = m.slide.max(slid);
                    }
                }
            } else {
                down_at[leg] = None;
            }
        }
        if frame >= moving_frames {
            if let Some(last) = last_feet {
                let moved = (0..2).any(|l| (0..3).any(|a| (last[l][a] - feet[l][a]).abs() > 0.05));
                if moved {
                    last_moved = frame;
                }
            }
        }
        last_feet = Some(feet);
    }
    m.settle = (last_moved - moving_frames) as f32 * DT;
    m
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_chassis_walks_planted() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let flat = |_x: f32, _z: f32| 0.0_f32;
    // The bench's ramp (`gait_review.rs`): up at 1 in 3 for 1,200, level
    // for 800, down at 1 in 3; and its hill, a swell 700 high whose steepest
    // is 29 degrees, the relief's cap.
    let ramp = |_x: f32, z: f32| {
        let p = z.rem_euclid(4_000.0);
        if p < 800.0 {
            0.0
        } else if p < 2_000.0 {
            (p - 800.0) / 3.0
        } else if p < 2_800.0 {
            400.0
        } else {
            (400.0 - (p - 2_800.0) / 3.0).max(0.0)
        }
    };
    let hill = |_x: f32, z: f32| {
        350.0 * (1.0 - (std::f32::consts::TAU * z.rem_euclid(4_000.0) / 4_000.0).cos())
    };
    let mut failures = Vec::new();
    let mut rows = 0;
    let only = std::env::var("MERCS_GAIT_ONLY").ok();
    println!("chassis   case          slide  buried hanging clamped flipped settle plants");
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|n| n == name))
        {
            continue;
        }
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() || model.foot_parts().is_empty() {
            continue;
        }
        let rig = match GaitRig::new(&model, &animation) {
            Ok(rig) => rig,
            Err(why) => {
                failures.push(format!("{name}: {why:?}"));
                continue;
            }
        };
        let soles = soles(&model, &rig.legs);
        let sides = {
            // The census's reading: the walk, run and reverse loops played
            // by the recovered cycle (`corpus_leg_rig.rs`).
            let mut seen = Vec::new();
            for (speed, reverse) in [(0.020_f32, false), (0.031_25, false), (0.020, true)] {
                let mut actor = chassis_animation::ActorAnimation::new(&animation);
                for tick in 0..500 {
                    actor.advance(&animation, tick, speed, reverse);
                    if tick >= 150 {
                        seen.push(actor.pose(&model, &animation));
                    }
                }
            }
            let r = [
                gait::read_knee_side(&rig.legs[0], &seen),
                gait::read_knee_side(&rig.legs[1], &seen),
            ];
            if std::env::var("MERCS_GAIT_TRACE").is_ok() {
                println!("{name} knees {r:?}");
            }
            [r[0].side, r[1].side]
        };
        let walk = rig.walk_stride() * rig.hz_floor * 2.0;
        for (case, speed, run, ground) in [
            ("walk flat", walk, 0.0, &flat as &dyn Fn(f32, f32) -> f32),
            ("run flat", walk * 1.6, 1.0, &flat),
            ("reverse flat", -walk * 0.5, 0.0, &flat),
            ("walk ramp", walk, 0.0, &ramp),
            ("walk hill", walk, 0.0, &hill),
            ("run hill", walk * 1.6, 1.0, &hill),
        ] {
            let m = drive(&model, &animation, &rig, &soles, sides, speed, run, ground);
            rows += 1;
            println!(
                "{name:<9} {case:<13} {:>5.1} {:>7.1} {:>7.1} {:>7} {:>7} {:>6.2} {:>6}",
                m.slide, m.buried, m.hanging, m.clamped, m.flipped, m.settle, m.plants
            );
            // Flat ground: planted to the unit. A slope: a flat sole on a
            // curved or kinked ground stands on its heel and toe in a
            // hollow and on its middle over a crest, so its ends hang or
            // its middle sinks by the curve's sag under the foot (a
            // 773-unit Stormcrow foot on the hill's 1,160 radius sags 64
            // at the worst; standing on heel and toe takes most of it).
            let flat_case = case.ends_with("flat");
            let (slide, buried, hanging) = if flat_case {
                (1.0, 3.0, 3.0)
            } else {
                // Hanging 45: a sole across the ramp's top kink rests on the
                // kink between its contact points, which then all hang (the
                // Stalker's 773-unit foot 33, since the sole's taps between
                // heel and toe find an edge, M1b; 42 since the descent's
                // shorter stride, 2026-11-01, which lands it across the kink
                // at another place: 33.5 at twice the shortening).
                (6.0, 25.0, 45.0)
            };
            if m.slide > slide
                || m.buried > buried
                || m.hanging > hanging
                || m.flipped > 0
                // Settled within 1.05 s: the footholds give up the loops'
                // stance middle over a few frames once stopped rather than
                // in one, which jumped a swinging foot (2026-11-01; a frame
                // or two past the second on four chassis).
                || m.settle > 1.05
            {
                failures.push(format!("{name} {case}: {m:?}"));
            }
        }
    }
    println!("{rows} cases; {} failing", failures.len());
    for f in &failures {
        println!("FAIL {f}");
    }
    assert!(rows > 300, "{rows}");
    assert!(failures.is_empty(), "{} failing", failures.len());
}

/// **A model moved to pivots composes as the model about them**
/// ([`gait::pivoted`], the remade Mechs' rig, ADR 0043): on every walking
/// chassis, every node moved by a few units, the walk cycle's poses at
/// eight phases composed on the moved model equal those composed about the
/// pivots with `compose_about`, to rounding; and a rig built on it stands
/// its joints at the moved places.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_pivoted_model_composes_as_its_pivots() {
    use mercs_assets::gait::seed::{self, SeedLoop, Segment};
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mut checked = 0;
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() || model.foot_parts().is_empty() {
            continue;
        }
        let Some(walk) = SeedLoop::read(&animation, Segment::Walk) else {
            continue;
        };
        let pivots: std::collections::BTreeMap<i32, [f32; 3]> = model
            .node_origins
            .iter()
            .enumerate()
            .map(|(i, (&key, at))| {
                let k = (i % 7) as f32 - 3.0;
                (key, [at[0] + k, at[1] - 2.0 * k, at[2] + 0.5 * k])
            })
            .collect();
        let moved = gait::pivoted(&model, &pivots);
        let mut raw = Vec::new();
        for i in 0..8 {
            walk.raw_at(i as f32 / 8.0, &mut raw);
            let channels = seed::channels(&animation, &raw, |_| true);
            let a = mercs_assets::pose::compose(&moved, &channels);
            let b = mercs_assets::pose::compose_about(&model, &channels, |key| {
                pivots.get(&key).copied()
            });
            for (part, (x, y)) in a.transforms.iter().zip(&b.transforms).enumerate() {
                for r in 0..4 {
                    for c in 0..4 {
                        let d = (x.rows[r][c] - y.rows[r][c]).abs();
                        assert!(d < 1e-6, "{name} part {part}: {d}");
                    }
                }
            }
        }
        if let Ok(rig) = GaitRig::new(&moved, &animation) {
            for leg in &rig.legs {
                let key = model.part_nodes[leg.joints[0].part].node_key;
                assert_eq!(leg.joints[0].rest, pivots[&key], "{name}: the hip moved");
            }
        }
        checked += 1;
    }
    println!("{checked} chassis composed about their moved pivots");
    assert!(checked >= 60, "{checked}");
}

/// **A turn in place keeps its feet** (M1b, the bench's first fault): every
/// walking chassis turned on the spot at 45 degrees a second for six
/// seconds on flat ground, the player's case (the turn steps through its
/// radius). Each foot down is measured in the world, as the bench does,
/// through its stance. Before the hip's yaw the bench measured 80 to 280
/// units of slide here; the leg now turns about the vertical at its hip.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_turn_in_place_keeps_its_feet() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let flat = |_x: f32, _z: f32| 0.0_f32;
    let tuning = Tuning::default();
    let mut worst: Vec<(String, f32)> = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() || model.foot_parts().is_empty() {
            continue;
        }
        let Ok(rig) = GaitRig::new(&model, &animation) else {
            continue;
        };
        let soles = soles(&model, &rig.legs);
        let mut gait = Gait::new();
        let mut down_at: [Option<[f32; 3]>; 2] = [None, None];
        let mut slide = 0.0_f32;
        let rate = 45.0_f32;
        for frame in 0..(6.0 / DT) as usize {
            let heading = rate * DT * frame as f32;
            let input = GaitInput {
                dt: DT,
                position: [0.0, 0.0, 0.0],
                heading_degrees: heading,
                speed: 0.0,
                drift: 0.0,
                turn_rate: rate,
                run_share: 0.0,
                commanded: 0.0,
                jets: false,
                supported: true,
                climb: 0.0,
                torso: &[],
            };
            let (pose, out) = gait.step(&rig, &model, &animation, &input, &flat, &tuning);
            let (sin, cos) = heading.to_radians().sin_cos();
            for leg in 0..2 {
                let (mid, _) = sole_at(&pose, &soles[leg]);
                let world = [
                    mid[0] * cos + mid[2] * sin,
                    mid[1],
                    -mid[0] * sin + mid[2] * cos,
                ];
                if frame < 60 || !out.down[leg] {
                    down_at[leg] = None;
                    continue;
                }
                match down_at[leg] {
                    None => down_at[leg] = Some(world),
                    Some(from) => {
                        slide = slide.max((world[0] - from[0]).hypot(world[2] - from[2]));
                    }
                }
            }
        }
        println!("{name:<9} turn in place: slide {slide:>6.1}");
        worst.push((name, slide));
    }
    worst.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mean = worst.iter().map(|w| w.1).sum::<f32>() / worst.len().max(1) as f32;
    println!(
        "{} chassis turned in place: mean slide {mean:.1}, worst {:?}",
        worst.len(),
        &worst[..worst.len().min(5)]
    );
    assert!(worst.len() >= 60, "{}", worst.len());
    // Measured 2026-10-31 with the hip's yaw: a mean of 26.5 and the
    // Stalker's 204 the worst (without it 148.5 and the Lineback's 412).
    // What is left is the foot's own heading, which turns with the leg.
    assert!(mean < 35.0, "the mean slide {mean:.1}");
    assert!(worst[0].1 < 260.0, "{:?}", worst[0]);
}

/// **The Nova's hips are fastened to its torso, its legs turning in their
/// own joints** ([`Tuning::hips_lock`]; the owner, 2026-12-23: "the hip pivot
/// needs to be locked to the torso for this mech and instead the thighs of
/// the legs need to be able to pivot on their ball joints", and of a lock to
/// the torso's twist alone: "turning while moving forward or reverse at speed
/// still has the hips cylinder rotating and clipping out of the body"):
/// standing, walking, running and reversing, its torso twisted and tilted and
/// its body sliding through a turn, the hips' part goes everywhere as one
/// piece with the torso's, each thigh stays on the axle's end and the feet
/// stay on the ground. Without it, the control, the turn swings the hips away.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_novas_hips_are_fastened_to_its_torso() {
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "nova", chassis_model::NEAREST_DETAIL_LEVEL);
    let animation = chassis_animation::animation(&bytes, "nova").expect("its walk");
    let rig = GaitRig::new(&model, &animation).expect("its legs");
    let part = |name: &str| model.part_names.iter().position(|n| n == name).unwrap();
    let (hips, head) = (part("NV1_HIPS"), part("NV1_HEAD"));
    let thighs = [part("NV1LULEG"), part("NV1RULEG")];
    let flat = |_x: f32, _z: f32| 0.0_f32;
    let soles = soles(&model, &rig.legs);
    #[allow(clippy::cast_possible_truncation)]
    let at = |pose: &Pose, part: usize, p: [f32; 3]| {
        pose.transforms[part]
            .transform_point(p.map(f64::from))
            .map(|v| v as f32)
    };
    let apart =
        |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
    // The speed along the heading, the slide across it, the turn, the run's
    // share: as the simulation turns it at its full throttle either way.
    let drives = [
        (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32),
        (400.0, 0.0, 0.0, 0.0),
        (1200.0, -900.0, 90.0, 1.0),
        (1200.0, 900.0, -90.0, 1.0),
        (-600.0, -450.0, 90.0, 0.0),
        (-600.0, 450.0, -90.0, 0.0),
    ];
    for (twist, tilt) in [(0.0_f32, 0.0_f32), (15.0, 8.0), (-15.0, -8.0)] {
        let torso = mercs_assets::pose::torso_channels(&model, tilt, twist);
        for (speed, drift, turn_rate, run_share) in drives {
            for lock in [1.0_f32, 0.0] {
                let tuning = Tuning {
                    hips_lock: lock,
                    ..Tuning::default()
                };
                let mut gait = Gait::new();
                let (mut heading, mut x, mut z) = (0.0_f32, 0.0_f32, 0.0_f32);
                let (mut parted, mut off_axle, mut foot) = (0.0_f32, 0.0_f32, 0.0_f32);
                for frame in 0..240 {
                    let (sin, cos) = heading.to_radians().sin_cos();
                    x += (speed * sin + drift * cos) * DT;
                    z += (speed * cos - drift * sin) * DT;
                    heading += turn_rate * DT;
                    let input = GaitInput {
                        dt: DT,
                        position: [x, 0.0, z],
                        heading_degrees: heading,
                        speed,
                        drift,
                        turn_rate,
                        run_share,
                        commanded: speed,
                        jets: false,
                        supported: true,
                        climb: 0.0,
                        torso: &torso,
                    };
                    let (pose, out) = gait.step(&rig, &model, &animation, &input, &flat, &tuning);
                    if frame < 60 {
                        continue;
                    }
                    for k in [0, 1] {
                        let hip = rig.legs[k].joints[0].rest;
                        let on_hips = at(&pose, hips, hip);
                        parted = parted.max(apart(on_hips, at(&pose, head, hip)));
                        off_axle = off_axle.max(apart(on_hips, at(&pose, thighs[k], hip)));
                        if out.down[k] {
                            foot = foot.max(sole_at(&pose, &soles[k]).0[1].abs());
                        }
                    }
                }
                let what = format!("twist {twist} tilt {tilt} at {speed}/{drift}, lock {lock}");
                println!("{what}: parted {parted:.1}, off the axle {off_axle:.1}, foot {foot:.1}");
                if lock > 0.0 {
                    assert!(parted < 0.5, "{what}: the hips {parted} from the torso");
                    assert!(off_axle < 1.0, "{what}: a thigh {off_axle} off the axle");
                    assert!(foot < 12.0, "{what}: a foot {foot} off the ground");
                } else if drift != 0.0 {
                    assert!(parted > 100.0, "{what}: the control parted {parted}");
                }
            }
        }
    }
}

/// **Quick changes between full forward and full reverse keep their feet**
/// ([`Tuning::turnabout`]; the owner, 2026-12-23: "the legs seem to sometimes
/// get a bit confused and hop around a bit unnaturally and the torso sometimes
/// dips for a moment as it recovers"): the throttle thrown over every second
/// and every half, the speed following as a drive's ramp has it. No foot leaps
/// over the body in a frame and the body sinks no more than a stride moves it.
/// Without it, the control, both do on at least one of these; and a walk that
/// keeps its way is the same to the last bit.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn quick_changes_of_way_keep_their_feet() {
    let bytes = archive();
    let flat = |_x: f32, _z: f32| 0.0_f32;
    let (mut leapt, mut sank) = (0.0_f32, 0.0_f32);
    for name in ["summoner", "timbrwlf", "catapult", "hnchback", "nova"] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let animation = chassis_animation::animation(&bytes, name).expect("its walk");
        let rig = GaitRig::new(&model, &animation).expect("its legs");
        let soles = soles(&model, &rig.legs);
        let chain = rig.legs[0].chain_length();
        let hips = &rig.legs[0].joints[0];
        let drive = |every: f32, turnabout: f32| {
            let tuning = Tuning {
                turnabout,
                ..Tuning::default()
            };
            let mut gait = Gait::new();
            let (mut z, mut speed) = (0.0_f32, 0.0_f32);
            let mut was: Option<[f32; 2]> = None;
            let (mut leap, mut heights, mut poses) = (0.0_f32, Vec::new(), Vec::new());
            for frame in 0..780 {
                let t = frame as f32 * DT;
                let forward = every == 0.0 || t < 3.0 || ((t - 3.0) / every) as i32 % 2 == 1;
                let commanded = if forward { 1500.0 } else { -750.0 };
                speed += (commanded - speed) * (1.0 - (-DT / 0.45_f32).exp());
                z += speed * DT;
                let input = GaitInput {
                    dt: DT,
                    position: [0.0, 0.0, z],
                    heading_degrees: 0.0,
                    speed,
                    drift: 0.0,
                    turn_rate: 0.0,
                    run_share: if speed > 0.0 { speed / 1500.0 } else { 0.0 },
                    commanded,
                    jets: false,
                    supported: true,
                    climb: 0.0,
                    torso: &[],
                };
                let (pose, _) = gait.step(&rig, &model, &animation, &input, &flat, &tuning);
                poses.extend(pose.transforms.iter().map(|t| t.rows));
                if t < 2.5 {
                    continue;
                }
                let feet = [0, 1].map(|k| sole_at(&pose, &soles[k]).0[2]);
                if let Some(was) = was {
                    for k in [0, 1] {
                        leap = leap.max((feet[k] - was[k]).abs() / chain);
                    }
                }
                was = Some(feet);
                #[allow(clippy::cast_possible_truncation)]
                let hip = pose.transforms[hips.part].transform_point(hips.rest.map(f64::from))[1];
                heights.push(hip as f32);
            }
            heights.sort_by(f32::total_cmp);
            let sink = (heights[heights.len() / 2] - heights[0]) / chain;
            (leap, sink, poses)
        };
        for every in [1.0_f32, 0.5] {
            let (before, now) = (drive(every, 0.0), drive(every, 1.0));
            println!(
                "{name} every {every}: a foot in a frame {:.2} from {:.2} legs, the body sinks {:.2} from {:.2}",
                now.0, before.0, now.1, before.1
            );
            assert!(
                now.0 < 0.35,
                "{name} every {every}: a foot leapt {} legs",
                now.0
            );
            assert!(
                now.1 < 0.25,
                "{name} every {every}: the body sank {} legs",
                now.1
            );
            leapt = leapt.max(before.0);
            sank = sank.max(before.1);
        }
        assert_eq!(
            drive(0.0, 0.0).2,
            drive(0.0, 1.0).2,
            "{name} keeping its way"
        );
    }
    assert!(leapt > 0.35 && sank > 0.25, "the control: {leapt}, {sank}");
}

/// **The reverse's settings move nothing going forward**: the Summoner walked
/// and run with every one of them set, against none, to the last bit.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_reverse_settings_leave_the_forward_walk_alone() {
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "summoner", chassis_model::NEAREST_DETAIL_LEVEL);
    let animation = chassis_animation::animation(&bytes, "summoner").expect("its walk");
    let rig = GaitRig::new(&model, &animation).expect("its legs");
    let flat = |_x: f32, _z: f32| 0.0_f32;
    let walk = |speed: f32, run_share: f32, tuning: &Tuning| {
        let mut gait = Gait::new();
        let mut poses = Vec::new();
        for frame in 0..180 {
            let input = GaitInput {
                dt: DT,
                position: [0.0, 0.0, speed * DT * frame as f32],
                heading_degrees: 0.0,
                speed,
                drift: 0.0,
                turn_rate: 0.0,
                run_share,
                commanded: speed,
                jets: false,
                supported: true,
                climb: 0.0,
                torso: &[],
            };
            let (pose, _) = gait.step(&rig, &model, &animation, &input, &flat, tuning);
            poses.extend(pose.transforms.iter().map(|t| t.rows));
        }
        poses
    };
    let set = Tuning {
        reverse_stride: 1.4,
        reverse_lead: 0.6,
        reverse_centre: 0.0,
        reverse_duty: 0.45,
        reverse_bob: 0.5,
        ..Tuning::default()
    };
    for (speed, run_share) in [(400.0, 0.0), (1500.0, 1.0)] {
        assert_eq!(
            walk(speed, run_share, &set),
            walk(speed, run_share, &Tuning::default()),
            "forward at {speed}"
        );
    }
    assert_ne!(
        walk(-600.0, 0.0, &set),
        walk(-600.0, 0.0, &Tuning::default()),
        "the control: the reverse moves"
    );
}

/// **A foot across a step's riser** (M1b, the bench's third fault): every
/// walking chassis walked over the bench's steps (five risers 80 high, 320
/// apart, up and then down), each foot down measured against the ground
/// under each of its contact points. Reported, and held to what the sole's
/// taps between heel, middle and toe give.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_foot_across_a_riser_stands_on_its_edge() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    // The bench's steps (`gait_review.rs`, `Ground::Steps`).
    let steps = |_x: f32, z: f32| {
        let p = z.rem_euclid(4_000.0);
        let up = (0..5).filter(|i| p >= 600.0 + 320.0 * *i as f32).count();
        let down = (0..5).filter(|i| p >= 2_600.0 + 320.0 * *i as f32).count();
        80.0 * (up as f32 - down as f32)
    };
    let mut rows: Vec<(String, f32, f32)> = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() || model.foot_parts().is_empty() {
            continue;
        }
        let Ok(rig) = GaitRig::new(&model, &animation) else {
            continue;
        };
        let soles = soles(&model, &rig.legs);
        let sides = [KneeSide::Forward; 2];
        let walk = rig.walk_stride() * rig.hz_floor * 2.0;
        let m = drive(&model, &animation, &rig, &soles, sides, walk, 0.0, &steps);
        println!(
            "{name:<9} walk steps: buried {:>6.1} hanging {:>6.1}",
            m.buried, m.hanging
        );
        rows.push((name, m.buried, m.hanging));
    }
    let n = rows.len().max(1) as f32;
    let buried = rows.iter().map(|r| r.1).sum::<f32>() / n;
    let hanging = rows.iter().map(|r| r.2).sum::<f32>() / n;
    let worst = rows.iter().max_by(|a, b| a.1.total_cmp(&b.1)).cloned();
    println!(
        "{} chassis over the steps: mean buried {buried:.1}, mean hanging {hanging:.1}, the most buried {worst:?}",
        rows.len()
    );
    assert!(rows.len() >= 60, "{}", rows.len());
    // Measured 2026-10-31: a mean of 7.5 buried with the taps between heel,
    // middle and toe, 33.8 without; the hanging rose from 12.9 to 33.9, the
    // sole resting on the step's edge with an end off it. The Body Armor's
    // 80 is a foot past the ledge rule's reach, buried either way.
    assert!(buried < 10.0, "the mean buried {buried:.1}");
}

/// **The change between forward and reverse** (M1b, the bench's second
/// fault): every walking chassis walked forward for three seconds, its
/// speed then run down and into reverse over a second, as the drive's ramp
/// does, reversed for three seconds, and back again. Each foot down is
/// measured in the world through its stance.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_change_to_reverse_keeps_its_feet() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let flat = |_x: f32, _z: f32| 0.0_f32;
    let tuning = Tuning::default();
    let mut rows: Vec<(String, f32)> = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() || model.foot_parts().is_empty() {
            continue;
        }
        let Ok(rig) = GaitRig::new(&model, &animation) else {
            continue;
        };
        let soles = soles(&model, &rig.legs);
        let walk = rig.walk_stride() * rig.hz_floor * 2.0;
        // Forward 3 s, down and into reverse over 1 s, reverse 3 s, back.
        let speed = |t: f32| -> f32 {
            let ramp = |t: f32| 1.0 - t.clamp(0.0, 1.0) * 2.0;
            let (fwd, rev) = (walk, walk * 0.5);
            let mix = |s: f32| if s >= 0.0 { s * fwd } else { s * rev };
            if t < 3.0 {
                fwd
            } else if t < 4.0 {
                mix(ramp(t - 3.0))
            } else if t < 7.0 {
                -rev
            } else if t < 8.0 {
                mix(-ramp(t - 7.0))
            } else {
                fwd
            }
        };
        let mut gait = Gait::new();
        let mut z = 0.0_f32;
        let mut down_at: [Option<[f32; 3]>; 2] = [None, None];
        let mut slide = 0.0_f32;
        for frame in 0..(11.0 / DT) as usize {
            let t = frame as f32 * DT;
            let v = speed(t);
            z += v * DT;
            let position = [0.0, 0.0, z];
            let input = GaitInput {
                dt: DT,
                position,
                heading_degrees: 0.0,
                speed: v,
                drift: 0.0,
                turn_rate: 0.0,
                run_share: 0.0,
                commanded: v,
                jets: false,
                supported: true,
                climb: 0.0,
                torso: &[],
            };
            let (pose, out) = gait.step(&rig, &model, &animation, &input, &flat, &tuning);
            for leg in 0..2 {
                let (mid, _) = sole_at(&pose, &soles[leg]);
                let world = [mid[0], mid[1], mid[2] + z];
                if frame < 60 || !out.down[leg] {
                    down_at[leg] = None;
                    continue;
                }
                match down_at[leg] {
                    None => down_at[leg] = Some(world),
                    Some(from) => {
                        let s = (world[0] - from[0]).hypot(world[2] - from[2]);
                        if std::env::var("MERCS_GAIT_TRACE").is_ok_and(|v| v == name)
                            && s > slide + 5.0
                        {
                            println!(
                                "{name} t {t:.2} z {z:.0} leg {leg} v {v:.1} slide {s:.1} clamped {:?} phase {:.3} target {:?} sole {world:?}",
                                out.clamped,
                                gait.phase(),
                                out.footholds[leg]
                            );
                        }
                        slide = slide.max(s);
                    }
                }
            }
        }
        println!("{name:<9} forward and reverse: slide {slide:>6.1}");
        rows.push((name, slide));
    }
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mean = rows.iter().map(|r| r.1).sum::<f32>() / rows.len().max(1) as f32;
    println!(
        "{} chassis forward and reverse: mean slide {mean:.1}, worst {:?}",
        rows.len(),
        &rows[..rows.len().min(6)]
    );
    assert!(rows.len() >= 60, "{}", rows.len());
    // Measured 2026-10-31 with the quick step home: a mean of 1.8 and the
    // Lineback's 65 the worst; without it 26.6 and the Dire Wolf's 238, a
    // foot planted as the reverse turned forward and held while the body
    // walked off it.
    assert!(mean < 5.0, "the mean slide {mean:.1}");
    assert!(rows[0].1 < 100.0, "{:?}", rows[0]);
}
