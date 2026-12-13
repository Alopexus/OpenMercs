#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **The planted walk on the game's own ramps** (ADR 0168; a diagnostic,
//! ignored, it needs the archive).
//!
//! `what_the_game_s_ramps_are`: a census of the ground about the player's
//! start over the mission scenes (`MERCS_RAMP_SCENES`, a list, default every
//! one): out along 72 rays to 4 km, a metre at a time, the runs of ground
//! that rise or fall one way at 8 to 40 degrees for 15 m or more (the slope
//! over 4 m), each with its mean and steepest slope and how far it bends
//! from a straight ramp (the ground a 6 m leg's length ahead and behind
//! against the chord between, a share of the leg); its stepped ground (a
//! staircase's: two risers or more within a ramp's chord, see [`Stairs`]),
//! with the ground about the first; and the share of all the ground within
//! 2 km past 5, 10, 15 and 20 degrees. The best ramp of each scene (the
//! longest of mean 12 degrees or more) is printed as the `MERCS_RAMP_AT` the
//! walk takes, and over every scene the longest of 12 and of 18 degrees.
//!
//! `what_the_walk_does_on_a_ramp`: the player's Mech (`MERCS_RAMP_CHASSIS`,
//! default the Catapult; `MERCS_RAMP_REMADE=0` for the archive's model) on
//! `MERCS_RAMP_SCENES`' first scene, after its reactor's wait, set 15 m
//! before the best ramp's foot facing up it and walked up at each throttle
//! of `MERCS_RAMP_THROTTLES` (default `0.5,1`), then set 15 m past its top
//! facing down and walked down; once with the ramp's tuning off (before)
//! and once as the levers set it (after). Every plant printed (the time, the
//! distance along the ramp, the ground's slope, the stride, the time since
//! that foot's last plant, the pelvis over the ground) and, per walk, the
//! cadence, stride and pelvis on the ramp against the flat before it.
//! `MERCS_RAMP_FRAMES=<dir>` also writes the client's own hardware frames of
//! each walk from a camera beside the Mech (`MERCS_RAMP_FRAME_EVERY`, frames
//! at 60 a second, default 6), which needs a GPU.

use super::{MechGait, Walker, tuning_from_env};
use mercs_assets::gait::walk::Tuning;
use mercs_render::math::Vec3;

/// A metre, in the world's units.
pub(super) const METRE: f32 = 100.0;
/// The slope's baseline, samples either side (a metre each): 4 m.
const SLOPE_HALF: usize = 2;
/// The bend's leg, samples: 6 m, about the Catapult's.
const BEND_LEG: usize = 6;

pub(super) fn archive() -> (Vec<u8>, String) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names an archive");
    (std::fs::read(&path).expect("the archive reads"), path)
}

pub(super) fn list(name: &str) -> Option<Vec<String>> {
    std::env::var(name).ok().map(|v| {
        v.split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    })
}

/// The scene built under Enhanced with the planted walk, the player's Mech
/// `chassis`, drawn remade or from the archive.
fn build(
    bytes: &[u8],
    path: &str,
    scene: &str,
    chassis: &str,
    remade: bool,
) -> Option<crate::Client> {
    let mut ruleset = crate::campaign::resolved_ruleset(None);
    ruleset.presentation.mech_gait = MechGait::Planted;
    ruleset.presentation.mech_models = if remade {
        mercs_campaign::ruleset::MechModels::Remade
    } else {
        mercs_campaign::ruleset::MechModels::Archive
    };
    crate::campaign::pin_ruleset(Some(ruleset));
    let built = crate::build_mission(
        bytes,
        path,
        &[scene.to_owned()],
        Some(chassis.to_owned()),
        None,
        crate::audio::SoundHost::null(bytes),
    );
    crate::campaign::pin_ruleset(None);
    built.map(|b| b.client)
}

/// A ramp found out along a ray: its foot (world `x`, `z`), the way up it,
/// its length (units), its mean and steepest slope (degrees), and its mean
/// and most bend (a share of a 6 m leg).
#[derive(Clone, Copy, Debug)]
pub(super) struct Ramp {
    pub(super) foot: [f32; 2],
    pub(super) up: [f32; 2],
    pub(super) length: f32,
    pub(super) mean: f32,
    most: f32,
    bend: f32,
    bend_most: f32,
    /// The share of its metres whose bend is past 0.03, 0.06 and 0.12.
    over: [f32; 3],
    /// How far out from the player's start its foot lies, units.
    out: f32,
}

/// Stepped ground found along the rays: the metres whose chord a 6 m leg's
/// length either side rises 8 to 40 degrees (as a ramp's) with two risers or
/// more within it (a metre's rise of 0.3 m or more and 2.5 times the
/// chord's; adjacent such metres are one riser), as a staircase's are; the
/// bench's steps (0.8 m risers on 3.2 m treads) read so, a plane, a smooth
/// hill or one low step (a ledge) never does. And the first, with its ray.
/// In the game it found creases, never a staircase (ADR 0168, *Measured*):
/// a faceted slope, a trough, a slope's foot, a ridge, each bent past the
/// walk's guard.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Stairs {
    metres: u32,
    first: Option<([f32; 2], [f32; 2])>,
}

/// The census of one scene's ground about `at`: its ramps, its stepped
/// ground, and the share of the ground within 2 km past 5, 10, 15 and 20
/// degrees.
pub(super) fn census(
    height: &dyn Fn(f32, f32) -> f32,
    at: [f32; 2],
) -> (Vec<Ramp>, [f32; 4], Stairs) {
    let samples = 4_000_usize;
    let mut ramps = Vec::new();
    let mut stairs = Stairs::default();
    let mut steep = [0_u32; 4];
    let mut counted = 0_u32;
    for ray in 0..72_u16 {
        let angle = f32::from(ray) * 5.0_f32.to_radians();
        let way = [angle.sin(), angle.cos()];
        #[allow(clippy::cast_precision_loss)]
        let h: Vec<f32> = (0..samples)
            .map(|k| {
                let d = k as f32 * METRE;
                height(at[0] + way[0] * d, at[1] + way[1] * d)
            })
            .collect();
        // The slope at each sample along the ray, degrees (rising
        // positive), and the bend there.
        let mut slope = vec![0.0_f32; samples];
        let mut bend = vec![0.0_f32; samples];
        let edge = SLOPE_HALF.max(BEND_LEG);
        for k in edge..samples - edge {
            #[allow(clippy::cast_precision_loss)]
            let run = (2 * SLOPE_HALF) as f32 * METRE;
            slope[k] = ((h[k + SLOPE_HALF] - h[k - SLOPE_HALF]) / run)
                .atan()
                .to_degrees();
            // The most the ground at the leg's middle and halfway departs from
            // the chord between its ends.
            let (a, b) = (h[k - BEND_LEG], h[k + BEND_LEG]);
            let mut most = 0.0_f32;
            for j in [k - BEND_LEG / 2, k, k + BEND_LEG / 2] {
                #[allow(clippy::cast_precision_loss)]
                let t = (j + BEND_LEG - k) as f32 / (2 * BEND_LEG) as f32;
                most = most.max((h[j] - (a + (b - a) * t)).abs());
            }
            #[allow(clippy::cast_precision_loss)]
            let leg = BEND_LEG as f32 * METRE;
            bend[k] = most / leg;
            // Stepped: the chord a leg either side a ramp's, with two risers.
            let chord = (b - a) / (2.0 * leg);
            if (8.0..=40.0).contains(&chord.abs().atan().to_degrees()) {
                let rise = chord.abs() * METRE;
                let (mut risers, mut on) = (0, false);
                for j in k - BEND_LEG..k + BEND_LEG {
                    let d = (h[j + 1] - h[j]).abs();
                    let riser = d >= 0.3 * METRE && d >= 2.5 * rise;
                    risers += usize::from(riser && !on);
                    on = riser;
                }
                if risers >= 2 {
                    stairs.metres += 1;
                    #[allow(clippy::cast_precision_loss)]
                    let d = k as f32 * METRE;
                    stairs
                        .first
                        .get_or_insert(([at[0] + way[0] * d, at[1] + way[1] * d], way));
                }
            }
            if k < 2_000 {
                counted += 1;
                for (i, limit) in [5.0, 10.0, 15.0, 20.0].iter().enumerate() {
                    if slope[k].abs() >= *limit && slope[k].abs() <= 45.0 {
                        steep[i] += 1;
                    }
                }
            }
        }
        // The runs: one way, 8 to 40 degrees, 15 m or more.
        let mut k = edge;
        while k < samples - edge {
            let sign = slope[k].signum();
            if slope[k].abs() < 8.0 || slope[k].abs() > 40.0 {
                k += 1;
                continue;
            }
            let start = k;
            while k < samples - edge
                && slope[k].signum() == sign
                && (8.0..=40.0).contains(&slope[k].abs())
            {
                k += 1;
            }
            let n = k - start;
            #[allow(clippy::cast_precision_loss)]
            let length = n as f32 * METRE;
            if length >= 15.0 * METRE {
                #[allow(clippy::cast_precision_loss)]
                let mean_of = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
                let s = &slope[start..k];
                let b = &bend[start..k];
                #[allow(clippy::cast_precision_loss)]
                let (from, to) = (start as f32 * METRE, k as f32 * METRE);
                // The foot is the low end: up the ray for a rise, down it
                // (from the far end) for a fall.
                let (foot_d, up) = if sign > 0.0 {
                    (from, way)
                } else {
                    (to, [-way[0], -way[1]])
                };
                ramps.push(Ramp {
                    foot: [at[0] + way[0] * foot_d, at[1] + way[1] * foot_d],
                    up,
                    length,
                    mean: mean_of(s).abs(),
                    most: s.iter().fold(0.0_f32, |m, v| m.max(v.abs())),
                    bend: mean_of(b),
                    bend_most: b.iter().copied().fold(0.0_f32, f32::max),
                    over: [0.03, 0.06, 0.12].map(|limit| {
                        #[allow(clippy::cast_precision_loss)]
                        let share = b.iter().filter(|v| **v > limit).count() as f32 / n as f32;
                        share
                    }),
                    out: foot_d,
                });
            }
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let shares = steep.map(|n| n as f32 / counted.max(1) as f32);
    (ramps, shares, stairs)
}

/// The best ramp to walk: the longest of mean 12 degrees or more.
fn best(ramps: &[Ramp]) -> Option<Ramp> {
    ramps
        .iter()
        .filter(|r| r.mean >= 12.0)
        .max_by(|a, b| a.length.total_cmp(&b.length))
        .copied()
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ"]
fn what_the_game_s_ramps_are() {
    let (bytes, path) = archive();
    let scenes = list("MERCS_RAMP_SCENES").unwrap_or_else(|| {
        mercs_assets::mission_runtime::mission_scenes(
            &mercs_assets::mission_runtime::bwd_resources(&bytes),
        )
    });
    let mut all: Vec<(String, Ramp)> = Vec::new();
    let mut slopes: Vec<(String, [f32; 4])> = Vec::new();
    let mut stepped: Vec<(String, Stairs)> = Vec::new();
    for scene in &scenes {
        let Some(client) = build(&bytes, &path, scene, "catapult", false) else {
            println!("{scene}: did not build");
            continue;
        };
        let at = client.sim.runtime.pilots[0].mech.position;
        let support = &client.sim.runtime.support;
        let height = |x: f32, z: f32| support.height_below(x, z, 1.0e7);
        let (ramps, shares, stairs) = census(&height, [at.x, at.z]);
        if let Some((first, way)) = stairs.first {
            // The ground along the ray 6 m either side, every half metre,
            // over the first's.
            let base = height(first[0], first[1]);
            let profile: Vec<String> = (-12..=12_i16)
                .map(|i| {
                    let d = f32::from(i) * 0.5 * METRE;
                    let y = height(first[0] + way[0] * d, first[1] + way[1] * d);
                    format!("{:.0}", y - base)
                })
                .collect();
            println!(
                "  stepped: {} m along the rays (the first at {:.0},{:.0}, the ground 6 m either side every half metre: {})",
                stairs.metres,
                first[0],
                first[1],
                profile.join(" ")
            );
        }
        stepped.push((scene.clone(), stairs));
        let longest = ramps.iter().map(|r| r.length).fold(0.0_f32, f32::max);
        let steepest = ramps.iter().map(|r| r.mean).fold(0.0_f32, f32::max);
        println!(
            "{scene}: {} ramps of 15 m or more (longest {:.0} m, steepest mean {steepest:.1} deg); ground within 2 km past 5/10/15/20 deg: {:.1}/{:.1}/{:.1}/{:.1}%",
            ramps.len(),
            longest / METRE,
            shares[0] * 100.0,
            shares[1] * 100.0,
            shares[2] * 100.0,
            shares[3] * 100.0
        );
        if let Some(b) = best(&ramps) {
            println!(
                "  best: MERCS_RAMP_AT={:.0},{:.0},{:.4},{:.4},{:.0} ({:.0} m out, mean {:.1} deg, steepest {:.1}, bend {:.3} mean {:.3} most)",
                b.foot[0],
                b.foot[1],
                b.up[0],
                b.up[1],
                b.length,
                b.out / METRE,
                b.mean,
                b.most,
                b.bend,
                b.bend_most
            );
        }
        slopes.push((scene.clone(), shares));
        all.extend(ramps.into_iter().map(|r| (scene.clone(), r)));
    }
    println!("\n==== {} ramps over {} scenes", all.len(), slopes.len());
    for (lo, hi) in [
        (8.0, 12.0),
        (12.0, 16.0),
        (16.0, 20.0),
        (20.0, 25.0),
        (25.0, 30.0),
        (30.0, 41.0),
    ] {
        let these: Vec<&Ramp> = all
            .iter()
            .map(|(_, r)| r)
            .filter(|r| r.mean >= lo && r.mean < hi)
            .collect();
        if these.is_empty() {
            println!("mean {lo:>4.0}-{hi:<4.0}: none");
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let n = these.len() as f32;
        let mut lengths: Vec<f32> = these.iter().map(|r| r.length / METRE).collect();
        lengths.sort_by(f32::total_cmp);
        let mut bends: Vec<f32> = these.iter().map(|r| r.bend).collect();
        bends.sort_by(f32::total_cmp);
        let mut mosts: Vec<f32> = these.iter().map(|r| r.bend_most).collect();
        mosts.sort_by(f32::total_cmp);
        // The ramps' metres past each bend, weighted by length.
        let metres: f32 = these.iter().map(|r| r.length).sum();
        let past = [0, 1, 2]
            .map(|i| these.iter().map(|r| r.over[i] * r.length).sum::<f32>() / metres.max(1.0));
        println!(
            "mean {lo:>4.0}-{hi:<4.0}: {:>5} ramps, length median {:.0} m (90th {:.0}), bend median {:.3} (90th {:.3}), mean bend {:.3}; most median {:.3} (90th {:.3}); metres past 0.03/0.06/0.12: {:.1}/{:.1}/{:.1}%",
            these.len(),
            lengths[lengths.len() / 2],
            lengths[lengths.len() * 9 / 10],
            bends[bends.len() / 2],
            bends[bends.len() * 9 / 10],
            these.iter().map(|r| r.bend).sum::<f32>() / n,
            mosts[mosts.len() / 2],
            mosts[mosts.len() * 9 / 10],
            past[0] * 100.0,
            past[1] * 100.0,
            past[2] * 100.0
        );
    }
    let ramp_metres: f32 = all.iter().map(|(_, r)| r.length / METRE).sum();
    let stairs_metres: u32 = stepped.iter().map(|(_, s)| s.metres).sum();
    println!(
        "stepped ground: {stairs_metres} m over {} scenes ({} with any), against {ramp_metres:.0} m of ramps",
        stepped.len(),
        stepped.iter().filter(|(_, s)| s.metres > 0).count()
    );
    for (least, many) in [(12.0, 20), (18.0, 10)] {
        let mut ranked: Vec<&(String, Ramp)> =
            all.iter().filter(|(_, r)| r.mean >= least).collect();
        ranked.sort_by(|a, b| b.1.length.total_cmp(&a.1.length));
        println!("\n==== the longest of mean {least:.0} degrees or more");
        for (scene, r) in ranked.iter().take(many) {
            println!(
                "{scene}: {:.0} m at {:.1} deg (steepest {:.1}), bend {:.3} (most {:.3}), {:.0} m out: MERCS_RAMP_AT={:.0},{:.0},{:.4},{:.4},{:.0}",
                r.length / METRE,
                r.mean,
                r.most,
                r.bend,
                r.bend_most,
                r.out / METRE,
                r.foot[0],
                r.foot[1],
                r.up[0],
                r.up[1],
                r.length
            );
        }
    }
    assert!(!slopes.is_empty(), "no scene built");
}

/// One frame of a walk, as the client drew it.
struct Frame {
    time: f64,
    origin: [f32; 3],
    heading: f32,
    pelvis: Option<[f32; 3]>,
    fed: Option<super::Fed>,
    /// The HUD's speed, as `mercs_app::hud` forms it from the velocity.
    kph: i32,
    /// The throttle's command and the slope pull's shift of it, units a
    /// tick (ADR 0174), and the map's gravity.
    commanded: f32,
    shift: f32,
    gravity: f32,
    /// The velocity's magnitude, units a tick, and the heading's slope on
    /// the face the support stands the Mech on (the drive's own, ADR 0174;
    /// `None` on a level face).
    speed: f32,
    face: Option<f32>,
}

/// The player's pelvis in the world, from the pose the client draws.
fn pelvis(client: &crate::Client) -> Option<[f32; 3]> {
    let mech = &client.sim.runtime.pilots[0].mech;
    let name = client.player_chassis.as_str();
    let model = client.models.get(name)?;
    let rig = client
        .mech_gaits
        .rigs
        .iter()
        .find(|((chassis, _), rig)| chassis.eq_ignore_ascii_case(name) && rig.is_some())
        .and_then(|(_, rig)| rig.clone())?;
    let pose = client.mech_gaits.pose(Walker::Player, name)?;
    let lift = model.feet_offset();
    let (sin, cos) = mech.heading_degrees.to_radians().sin_cos();
    let at = [mech.position.x, mech.position.y, mech.position.z];
    let world = |v: [f32; 3]| {
        [
            at[0] + v[0] * cos + v[2] * sin,
            at[1] + v[1] + lift,
            at[2] - v[0] * sin + v[2] * cos,
        ]
    };
    let legs = &rig.rig.legs;
    let hips = [0, 1].map(|l| {
        world(mercs_assets::gait::posed(
            pose,
            legs[l].joints[0].part,
            legs[l].joints[0].rest,
        ))
    });
    Some([0, 1, 2].map(|c| (hips[0][c] + hips[1][c]) * 0.5))
}

/// Writes the client's hardware frames of a walk from beside the Mech (and
/// of a replayed flight's, `descent`).
pub(super) struct Frames {
    device: crate::hardware::Hardware,
    layer: mercs_render::raster::Framebuffer,
    uploaded: bool,
    pub(super) dir: std::path::PathBuf,
    every: u32,
    pub(super) written: u32,
}

impl Frames {
    fn from_env() -> Option<Self> {
        let dir = std::env::var("MERCS_RAMP_FRAMES").ok()?;
        let every = std::env::var("MERCS_RAMP_FRAME_EVERY")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(6);
        Some(Self::new(dir.into(), every))
    }

    /// Frames of 960 by 540 under `dir`, every `every`th of each walk.
    pub(super) fn new(dir: std::path::PathBuf, every: u32) -> Self {
        let (w, h) = (960, 540);
        Self {
            device: crate::hardware::Hardware::headless(w, h).expect("a GPU adapter"),
            layer: mercs_render::raster::Framebuffer::new(w, h),
            uploaded: false,
            dir,
            every,
            written: 0,
        }
    }

    /// The frame `n` of the walk `walk`, from `side` of the Mech (a unit
    /// vector across the ramp), `distance` out and `rise` up.
    pub(super) fn shoot(
        &mut self,
        client: &mut crate::Client,
        walk: &str,
        n: u32,
        side: [f32; 2],
        distance: f32,
        rise: f32,
    ) {
        if n % self.every != 0 {
            return;
        }
        if !self.uploaded {
            self.device.upload_images(&client.world.images);
            if let Some(mission) = client.remade.as_ref() {
                mission
                    .upload(&mut self.device)
                    .expect("the remade Mechs upload");
            }
            self.uploaded = true;
        }
        let p = client.sim.runtime.pilots[0].mech.position;
        let target = Vec3::new(p.x, p.y + rise * 0.6, p.z);
        let eye = Vec3::new(
            p.x + side[0] * distance,
            p.y + rise,
            p.z + side[1] * distance,
        );
        // `MERCS_RAMP_SHOT=chase`: the game's own chase camera instead;
        // `top`: from above the Mech, a little behind it, looking down (the
        // Panther's torso twist, 2026-11-15).
        let shot = std::env::var("MERCS_RAMP_SHOT").unwrap_or_default();
        match shot.trim() {
            "chase" => {}
            "top" => {
                let (s, c) = client.sim.runtime.pilots[0]
                    .mech
                    .heading_degrees
                    .to_radians()
                    .sin_cos();
                let above = Vec3::new(
                    p.x - s * distance * 0.08,
                    p.y + distance * 0.9,
                    p.z - c * distance * 0.08,
                );
                let at = Vec3::new(p.x, p.y + rise * 0.55, p.z);
                client.review_camera = Some(mercs_render::camera::Placement::at(above, at));
            }
            _ => client.review_camera = Some(mercs_render::camera::Placement::at(eye, target)),
        }
        let drawn = crate::compose_hardware(
            &mut self.device,
            client,
            crate::ViewMode::Chase,
            None,
            &mut self.layer,
        );
        client.review_camera = None;
        if let Err(why) = drawn {
            println!("frame {n} of {walk}: {why}");
            return;
        }
        let frame = match self.device.read_back() {
            Ok(frame) => frame,
            Err(why) => {
                println!("frame {n} of {walk}: {why}");
                return;
            }
        };
        let dir = self.dir.join(walk);
        let _ = std::fs::create_dir_all(&dir);
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        if std::fs::write(dir.join(format!("{n:05}.png")), png).is_ok() {
            self.written += 1;
        }
    }
}

/// The player placed at `at` facing `way` (world `x`, `z`), its walk
/// started afresh there.
fn place(client: &mut crate::Client, at: [f32; 2], way: [f32; 2]) {
    let y = client.sim.runtime.support.height_below(at[0], at[1], 1.0e7);
    let place = mercs_sim::movement::Vector3 {
        x: at[0],
        y,
        z: at[1],
    };
    let pilot = &mut client.sim.runtime.pilots[0];
    pilot.mech.position = place;
    pilot.previous_position = place;
    pilot.mech.motion_y.position = place.y;
    pilot.mech.motion_x.velocity = 0.0;
    pilot.mech.motion_z.velocity = 0.0;
    pilot.mech.heading_degrees = way[0].atan2(way[1]).to_degrees();
    client.mech_gaits.retain(|walker| walker != Walker::Player);
}

/// `seconds` of the player's walk at `throttle`, every presented frame (a
/// 60th of a second, three ticks) recorded, ended early once `done` says so
/// of the origin.
#[allow(clippy::too_many_arguments)]
fn walk(
    client: &mut crate::Client,
    throttle: f32,
    seconds: f32,
    done: &dyn Fn([f32; 3]) -> bool,
    frames: &mut Option<Frames>,
    name: &str,
    side: [f32; 2],
    shot: (f32, f32),
) -> Vec<Frame> {
    use mercs_app::input::ActionState;
    use mercs_app::runner::Simulation as _;
    let ticks_per_second = mercs_assets::gait::seed::TICKS_PER_SECOND;
    // `MERCS_RAMP_PAN` and `MERCS_RAMP_TILT`: the torso's twist and tilt
    // demands held through each named walk, not the waits before it, so its
    // frames see the torso turn from ahead (-1 to 1, the chassis's limit and
    // range; the Panther's torso hinge, 2026-11-15).
    let demand = |lever: &str| -> f32 {
        if name.is_empty() {
            return 0.0;
        }
        std::env::var(lever)
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0.0)
    };
    let held = ActionState {
        throttle,
        torso_pan: demand("MERCS_RAMP_PAN"),
        torso_tilt: demand("MERCS_RAMP_TILT"),
        ..ActionState::default()
    };
    if held.torso_pan != 0.0 || held.torso_tilt != 0.0 {
        let spec = &client.sim.runtime.pilots[0].mech.spec;
        println!(
            "torso held: pan {} tilt {} (the chassis's pan limit {} degrees)",
            held.torso_pan, held.torso_tilt, spec.torso_pan_limit_degrees
        );
    }
    let mut out = Vec::new();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ticks = (seconds * ticks_per_second) as u32;
    let mut n = 0;
    // `MERCS_RAMP_STOP_AFTER=<seconds>`: each named walk's throttle let go
    // that far in, so it sets off, walks and stops (the Panther's knees
    // through a straight leg, 2026-11-16).
    let stop_after: Option<f32> = std::env::var("MERCS_RAMP_STOP_AFTER")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|_| !name.is_empty());
    let stopped = ActionState {
        throttle: 0.0,
        ..held
    };
    for tick in 0..ticks {
        #[allow(clippy::cast_precision_loss)]
        let at = tick as f32 / ticks_per_second;
        client.step(if stop_after.is_some_and(|s| at >= s) {
            &stopped
        } else {
            &held
        });
        if tick % 3 != 2 {
            continue;
        }
        let eye = client.placement(crate::ViewMode::Chase).eye;
        #[allow(clippy::cast_precision_loss)]
        let time = client.runtime.tick as f64 / f64::from(ticks_per_second);
        client.step_mech_gaits(time, eye);
        let mech = &client.sim.runtime.pilots[0].mech;
        out.push(Frame {
            time,
            origin: [mech.position.x, mech.position.y, mech.position.z],
            heading: mech.heading_degrees,
            pelvis: pelvis(client),
            fed: client.mech_gaits.fed(Walker::Player),
            kph: mercs_sim::movement::classic_displayed_speed(mercs_sim::movement::Vector3 {
                x: mech.motion_x.velocity,
                y: mech.motion_y.velocity,
                z: mech.motion_z.velocity,
            }),
            commanded: mech.commanded_speed() - mech.slope_shift,
            shift: mech.slope_shift,
            gravity: mech.gravity.magnitude(),
            speed: (mech.motion_x.velocity.powi(2)
                + mech.motion_y.velocity.powi(2)
                + mech.motion_z.velocity.powi(2))
            .sqrt(),
            face: {
                let at = mech.support_query();
                let forward = mech.forward();
                client
                    .sim
                    .runtime
                    .support
                    .normal_at(at.x, at.z, at.y)
                    .map(|n| mercs_sim::slope_pull::heading_slope(forward.x, forward.z, n))
            },
        });
        if let Some(f) = frames.as_mut() {
            f.shoot(client, name, n, side, shot.0, shot.1);
        }
        n += 1;
        if out.last().is_some_and(|f| done(f.origin)) {
            break;
        }
    }
    out
}

/// A walk's plants, one line each, and its cadence, stride and pelvis on
/// the ramp (`0..length` along it from its foot, the ground under the
/// origin past 8 degrees) against the flat before it, for `leg`.
fn measure(
    frames: &[Frame],
    ramp: &Ramp,
    up: bool,
    leg: f32,
    height: &dyn Fn(f32, f32) -> f32,
) -> String {
    let along =
        |p: [f32; 3]| (p[0] - ramp.foot[0]) * ramp.up[0] + (p[2] - ramp.foot[1]) * ramp.up[1];
    let slope_at = |p: [f32; 3], heading: f32| {
        let (s, c) = heading.to_radians().sin_cos();
        let a = height(p[0] + s * 2.0 * METRE, p[2] + c * 2.0 * METRE);
        let b = height(p[0] - s * 2.0 * METRE, p[2] - c * 2.0 * METRE);
        ((a - b) / (4.0 * METRE)).atan().to_degrees()
    };
    let mut last: [Option<([f32; 3], f64)>; 2] = [None, None];
    // (on the ramp, the time since that foot's last plant, the stride, the pelvis share).
    let mut plants: Vec<(bool, f64, f32, f32)> = Vec::new();
    let mut pelvis_on = (0.0_f32, 0_u32);
    let mut pelvis_flat = (0.0_f32, 0_u32);
    let mut time_on = 0.0_f64;
    let mut time_flat = 0.0_f64;
    let mut clamped_on = 0_u32;
    let mut frames_on = 0_u32;
    // Level ground anywhere on the walk (under 3 degrees along the heading),
    // past its first 3 s (the speed's ramp): the walk's own flat share of
    // clamped frames, against the ramp's.
    let mut clamped_level = 0_u32;
    let mut frames_level = 0_u32;
    let start = frames.first().map_or(0.0, |f| f.time);
    let mut prev_time = None;
    // The HUD's speed on the ramp's far half (the drive settled there on a
    // long ramp), with what the slope pull's law settles on over the ground
    // under it (ADR 0174: the throttle's command plus `gravity * s * 90.5`
    // past the limit, kept on its side of zero), and the shift the drive
    // took; and the HUD's speed on the level ground past 3 s.
    let mut far = Far::default();
    let mut speed_level = (0.0_f64, 0_u32);
    println!("      t   along  slope foot  stride interval  pelvis share");
    for f in frames {
        let a = along(f.origin);
        let slope = slope_at(f.origin, f.heading);
        let on = (0.0..=ramp.length).contains(&a) && slope.abs() >= 8.0;
        let flat = if up {
            a < -3.0 * METRE
        } else {
            a > ramp.length + 3.0 * METRE
        };
        let far_half = on
            && if up {
                a > ramp.length * 0.5
            } else {
                a < ramp.length * 0.5
            };
        if far_half {
            far.add(f, slope);
        } else if !on && slope.abs() < 3.0 && f.time - start >= 3.0 {
            speed_level.0 += f64::from(f.kph);
            speed_level.1 += 1;
        }
        let dt = prev_time.map_or(0.0, |p| f.time - p);
        prev_time = Some(f.time);
        let share = f
            .pelvis
            .map(|p| (p[1] - height(f.origin[0], f.origin[2])) / leg);
        if on {
            time_on += dt;
            frames_on += 1;
            if let Some(s) = share {
                pelvis_on.0 += s;
                pelvis_on.1 += 1;
            }
        } else if flat {
            time_flat += dt;
            if let Some(s) = share {
                pelvis_flat.0 += s;
                pelvis_flat.1 += 1;
            }
        }
        let Some(fed) = f.fed else { continue };
        let clamps = u32::from(fed.frame.clamped[0]) + u32::from(fed.frame.clamped[1]);
        if on {
            clamped_on += clamps;
        } else if slope.abs() < 3.0 && f.time - start >= 3.0 {
            clamped_level += clamps;
            frames_level += 1;
        }
        for (i, slot) in last.iter_mut().enumerate() {
            if !fed.frame.plants[i] {
                continue;
            }
            let at = fed.frame.footholds[i];
            if let Some((was, when)) = *slot {
                let stride = (at[0] - was[0]).hypot(at[2] - was[2]);
                let interval = f.time - when;
                println!(
                    "  {:>5.2} {:>6.1} m {:>5.1} {i:>4} {:>7.0} {:>7.2} s {:>7.0} {:>5.2}",
                    f.time,
                    a / METRE,
                    slope,
                    stride,
                    interval,
                    share.map_or(0.0, |s| s * leg),
                    share.unwrap_or(0.0)
                );
                if on || flat {
                    plants.push((on, interval, stride, share.unwrap_or(0.0)));
                }
            }
            *slot = Some((at, f.time));
        }
    }
    let stat = |on: bool| {
        let these: Vec<&(bool, f64, f32, f32)> = plants.iter().filter(|p| p.0 == on).collect();
        if these.is_empty() {
            return "no plants".to_owned();
        }
        #[allow(clippy::cast_precision_loss)]
        let n = these.len() as f32;
        let stride = these.iter().map(|p| p.2).sum::<f32>() / n;
        let interval = these.iter().map(|p| p.1).sum::<f64>() / f64::from(n);
        let (lo, hi) = these.iter().fold((f64::MAX, 0.0_f64), |(lo, hi), p| {
            (lo.min(p.1), hi.max(p.1))
        });
        format!(
            "{} plants, stride {stride:.0}, interval {interval:.2} s ({lo:.2} to {hi:.2})",
            these.len()
        )
    };
    #[allow(clippy::cast_precision_loss)]
    let mean = |(sum, n): (f32, u32)| if n > 0 { sum / n as f32 } else { f32::NAN };
    format!(
        "on the ramp {time_on:.1} s: {}, pelvis {:.2} of the leg, clamped {:.1}% | flat {time_flat:.1} s: {}, pelvis {:.2} | level {frames_level} frames, clamped {:.1}% | {} | level HUD {:.1}",
        stat(true),
        mean(pelvis_on),
        100.0 * f64::from(clamped_on) / f64::from(2 * frames_on.max(1)),
        stat(false),
        mean(pelvis_flat),
        100.0 * f64::from(clamped_level) / f64::from(2 * frames_level.max(1)),
        far.line(),
        speed_level.0 / f64::from(speed_level.1.max(1)),
    )
}

/// **The speed on a ramp's far half against the slope pull's law** (ADR
/// 0174), summed over its frames: the HUD's whole kph, the same unrounded,
/// the law's settled speed over the face the drive stood on (the
/// throttle's command plus `gravity * s * 90.5` past the limit), the
/// throttle's, the drive's own shift, the face's slope and the ground's
/// over 4 m (degrees, up positive), each in kph through the HUD's
/// conversion unrounded.
#[derive(Default)]
struct Far {
    hud: f64,
    kph: f64,
    law: f64,
    throttle: f64,
    shift: f64,
    face_degrees: f64,
    ground_degrees: f64,
    frames: u32,
}

impl Far {
    fn add(&mut self, f: &Frame, ground_degrees: f32) {
        let kph = |units: f32| {
            f64::from(
                units * mercs_sim::movement::CLASSIC_DISPLAY_SCALE
                    / mercs_sim::movement::CLASSIC_DISPLAY_DIVISOR
                    * mercs_sim::movement::CLASSIC_DISPLAY_TRIM,
            )
        };
        let s = f.face.unwrap_or(0.0);
        let pull = mercs_sim::slope_pull::pull_per_tick(
            f.gravity,
            s,
            mercs_sim::slope_pull::CLASSIC_SLOPE_LIMIT,
        );
        self.hud += f64::from(f.kph);
        self.kph += kph(f.speed);
        self.law += kph(mercs_sim::slope_pull::drive_command(f.commanded, pull));
        self.throttle += kph(f.commanded);
        self.shift += kph(f.shift);
        self.face_degrees += f64::from(-s.asin().to_degrees());
        self.ground_degrees += f64::from(ground_degrees);
        self.frames += 1;
    }

    fn line(&self) -> String {
        let n = f64::from(self.frames.max(1));
        format!(
            "far half {} frames: HUD {:.1} kph ({:.2} unrounded), the law {:.2}, the throttle {:.2}, shift {:+.2}; the face {:.1} deg, the ground over 4 m {:.1}",
            self.frames,
            self.hud / n,
            self.kph / n,
            self.law / n,
            self.throttle / n,
            self.shift / n,
            self.face_degrees / n,
            self.ground_degrees / n
        )
    }
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ (and a GPU with MERCS_RAMP_FRAMES)"]
#[allow(clippy::too_many_lines)]
fn what_the_walk_does_on_a_ramp() {
    let (bytes, path) = archive();
    let scene = list("MERCS_RAMP_SCENES")
        .and_then(|l| l.into_iter().next())
        .unwrap_or_else(|| "bet1scn1".to_owned());
    let chassis = std::env::var("MERCS_RAMP_CHASSIS").unwrap_or_else(|_| "catapult".to_owned());
    let remade = std::env::var("MERCS_RAMP_REMADE").map_or(true, |v| v != "0");
    let throttles: Vec<f32> = list("MERCS_RAMP_THROTTLES")
        .map(|l| l.iter().filter_map(|t| t.parse().ok()).collect())
        .unwrap_or_else(|| vec![0.5, 1.0]);
    let mut frames = Frames::from_env();
    let mut summary = Vec::new();
    type Variant = (&'static str, fn(&mut Tuning));
    let variants: [Variant; 2] = [
        ("before", |t| {
            (t.ramp_stride, t.ramp_shift, t.ramp_level, t.ramp_crouch) = (0.0, 0.0, 0.0, 0.0);
        }),
        ("after", |_| {}),
    ];
    // `MERCS_RAMP_VARIANTS` narrows the tuning's variants (`before,after`).
    let wanted = list("MERCS_RAMP_VARIANTS");
    let variants: Vec<Variant> = variants
        .into_iter()
        .filter(|(name, _)| wanted.as_ref().is_none_or(|w| w.iter().any(|v| v == name)))
        .collect();
    // **The slope pull** (`RULE` 99, ADR 0174): `MERCS_RAMP_PULL`, a list
    // of `level` and `pulled` (default `level`, the walk the tuning was set
    // on), each walk flown under each, set on the runtime after the build.
    let pulls: Vec<mercs_sim::slope_pull::SlopePull> = list("MERCS_RAMP_PULL")
        .unwrap_or_else(|| vec!["level".to_owned()])
        .iter()
        .map(|p| match p.as_str() {
            "pulled" | "on" => mercs_sim::slope_pull::SlopePull::Pulled,
            _ => mercs_sim::slope_pull::SlopePull::Level,
        })
        .collect();
    // `MERCS_RAMP_SECONDS`: how long a walk may run (default 40).
    let seconds: f32 = std::env::var("MERCS_RAMP_SECONDS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(40.0);
    let mut ramp: Option<Ramp> = std::env::var("MERCS_RAMP_AT").ok().and_then(|v| {
        let v: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        let [x, z, ux, uz, length] = v[..] else {
            return None;
        };
        Some(Ramp {
            foot: [x, z],
            up: [ux, uz],
            length,
            mean: 0.0,
            most: 0.0,
            bend: 0.0,
            bend_most: 0.0,
            over: [0.0; 3],
            out: 0.0,
        })
    });
    for &throttle in &throttles {
        for &(variant, vary) in &variants {
            for &pull in &pulls {
                for up in [true, false] {
                    let Some(mut client) = build(&bytes, &path, &scene, &chassis, remade) else {
                        panic!("{scene} should build")
                    };
                    client.sim.runtime.slope_pull = pull;
                    let mut tuning = tuning_from_env();
                    vary(&mut tuning);
                    client.mech_gaits.tuning = Some(tuning);
                    // `MERCS_RAMP_FLAT=<length>`: no ramp, the ground from
                    // the player's start along its heading for that long
                    // (the Panther's stride, 2026-11-15: a walk and a run on
                    // the mission the owner flew).
                    let flat: Option<f32> = std::env::var("MERCS_RAMP_FLAT")
                        .ok()
                        .and_then(|v| v.trim().parse().ok());
                    if let (None, Some(length)) = (ramp, flat) {
                        let mech = &client.sim.runtime.pilots[0].mech;
                        let (s, c) = mech.heading_degrees.to_radians().sin_cos();
                        let back = 15.0 * METRE;
                        let (x, z) = (mech.position.x, mech.position.z);
                        ramp = Some(Ramp {
                            foot: [x + s * back, z + c * back],
                            up: [s, c],
                            length,
                            mean: 0.0,
                            most: 0.0,
                            bend: 0.0,
                            bend_most: 0.0,
                            over: [0.0; 3],
                            out: 0.0,
                        });
                        println!(
                            "{scene}: flat from the start ({x:.0}, {z:.0}) heading {:.1}, {length:.0} long",
                            mech.heading_degrees
                        );
                    }
                    if ramp.is_none() {
                        let at = client.sim.runtime.pilots[0].mech.position;
                        let support = &client.sim.runtime.support;
                        let height = |x: f32, z: f32| support.height_below(x, z, 1.0e7);
                        let (ramps, _, _) = census(&height, [at.x, at.z]);
                        ramp = best(&ramps);
                        match ramp {
                            Some(r) => println!(
                                "{scene}'s best ramp: MERCS_RAMP_AT={:.0},{:.0},{:.4},{:.4},{:.0} (mean {:.1} deg, steepest {:.1}, bend {:.3})",
                                r.foot[0],
                                r.foot[1],
                                r.up[0],
                                r.up[1],
                                r.length,
                                r.mean,
                                r.most,
                                r.bend
                            ),
                            None => panic!("{scene} has no ramp of 15 m at 12 degrees within 4 km"),
                        }
                    }
                    let r = ramp.expect("a ramp");
                    // The reactor's wait where it starts, then set before the
                    // ramp's foot (or past its top) facing along it.
                    let mut none = None;
                    let never = |_: [f32; 3]| false;
                    walk(
                        &mut client,
                        0.0,
                        6.0,
                        &never,
                        &mut none,
                        "",
                        [0.0, 0.0],
                        (0.0, 0.0),
                    );
                    let back = 15.0 * METRE;
                    let (at, way) = if up {
                        (
                            [r.foot[0] - r.up[0] * back, r.foot[1] - r.up[1] * back],
                            r.up,
                        )
                    } else {
                        let top = r.length + back;
                        (
                            [r.foot[0] + r.up[0] * top, r.foot[1] + r.up[1] * top],
                            [-r.up[0], -r.up[1]],
                        )
                    };
                    place(&mut client, at, way);
                    walk(
                        &mut client,
                        0.0,
                        1.0,
                        &never,
                        &mut none,
                        "",
                        [0.0, 0.0],
                        (0.0, 0.0),
                    );
                    let leg = client
                        .mech_gaits
                        .rigs
                        .iter()
                        .find(|((c, _), rig)| c.eq_ignore_ascii_case(&chassis) && rig.is_some())
                        .and_then(|(_, rig)| rig.clone())
                        .map_or(1.0, |rig| rig.rig.legs[0].chain_length());
                    // Until 10 m past the ramp's far end, 40 s at the most.
                    let (from, to) = (at, way);
                    let span = r.length + 2.0 * back + 10.0 * METRE;
                    let done = move |p: [f32; 3]| {
                        (p[0] - from[0]) * to[0] + (p[2] - from[1]) * to[1] > span
                    };
                    let name = format!(
                        "{variant}-{}{}-{throttle}",
                        if pull == mercs_sim::slope_pull::SlopePull::Pulled {
                            "pulled-"
                        } else {
                            ""
                        },
                        if up { "up" } else { "down" }
                    );
                    println!(
                        "\n==== {scene}, the player's {chassis}{}, {name}",
                        if remade { " (remade)" } else { "" }
                    );
                    let side = [r.up[1], -r.up[0]];
                    let shot = (leg * 4.0, leg * 1.2);
                    let recorded = walk(
                        &mut client,
                        throttle,
                        seconds,
                        &done,
                        &mut frames,
                        &name,
                        side,
                        shot,
                    );
                    let support = &client.sim.runtime.support;
                    let height = |x: f32, z: f32| support.height_below(x, z, 1.0e7);
                    let line = measure(&recorded, &r, up, leg, &height);
                    println!("{line}");
                    summary.push(format!("{name:<25} {line}"));
                }
            }
        }
    }
    println!(
        "\n==== the walks ({scene}, {chassis}{})",
        if remade { ", remade" } else { "" }
    );
    for line in &summary {
        println!("{line}");
    }
    if let Some(f) = &frames {
        println!("{} frames written under {}", f.written, f.dir.display());
    }
}
