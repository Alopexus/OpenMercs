//! **`MERCS_FEET_TRACE=<metres>`: where each walking Mech's feet are
//! drawn against the ground** (an instrument; nothing reads it back).
//!
//! Every presented frame, for each Mech walking planted within `<metres>`
//! of the eye (the player's own left out), one line: the frame, the time
//! the walk was stepped at, the walker, how far it is, its speed and turn
//! rate measured from the drawn origin between the frames this instrument
//! saw, the ground's slope under it, how far its origin stands over the
//! ground the client samples there (`oy`: the simulation's height in single
//! player, the server's in a net game), what the walk was fed (`dt`, the
//! speed along the heading) and whether it was solved this frame, and per
//! leg whether its foot is down (planted) or swinging and **how far its
//! lowest drawn point stands over the ground under that point** (world
//! units, 100 to the metre; negative is through the ground).
//!
//! "Drawn" is `Client::push_actor`'s placement of a planted pose: every
//! vertex of the leg's parts below the knee (`LegRig::below_knee`) through
//! the pose's part matrix, lifted by the model's feet offset (a planted
//! pose carries its body's height, so no contact lift), turned by the
//! heading and set on the drawn origin. Vertices only: a ridge of the
//! ground under a flat sole between two vertices is not seen. The archive's
//! geometry (moved to the remade hinges where the Mech is drawn remade), so
//! for a remade Mech it is the rig's legs, not the remade package's feet.
//!
//! The owner's report of 2026-11-02 (a Crab's feet through the ground in a
//! net game) was read with it: the same in single player
//! (`tests::a_crabs_feet_fed_as_single_player_and_as_a_puppet`), the
//! deepest point a Crab's toe.

use std::cell::RefCell;
use std::collections::HashMap;

use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::gait::walk::GaitRig;
use mercs_assets::pose::Pose;

use crate::mech_gait::{Fed, Walker};

/// Where a walker was last traced: its origin, heading and time.
type Seen = ([f32; 3], f32, f64);

thread_local! {
    static RANGE: Option<f32> = std::env::var("MERCS_FEET_TRACE")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|m| *m > 0.0)
        .map(|m| m * 100.0);
    static FRAME: RefCell<u64> = const { RefCell::new(0) };
    static LAST: RefCell<HashMap<Walker, Seen>> = RefCell::new(HashMap::new());
}

/// Within this of the eye, world units, a walker is traced; `None` when
/// the instrument is off.
#[must_use]
pub fn range() -> Option<f32> {
    RANGE.with(|r| *r)
}

/// The frame about to be drawn (the window's `frames_drawn`, which names
/// its shots), for the lines that follow.
pub fn set_frame(frame: u64) {
    FRAME.with(|f| *f.borrow_mut() = frame);
}

/// What one walker shows this frame.
pub struct Sample<'a> {
    pub walker: Walker,
    pub chassis: &'a str,
    /// The time the walk was stepped at, seconds.
    pub time: f64,
    pub distance: f32,
    /// The drawn origin (the actor's feet place, not the model's), and its
    /// heading, degrees.
    pub origin: [f32; 3],
    pub heading_degrees: f32,
    pub model: &'a ChassisModel,
    pub rig: &'a GaitRig,
    pub pose: Option<&'a Pose>,
    pub fed: Option<Fed>,
    pub solved: bool,
    pub ground: &'a dyn Fn(f32, f32) -> f32,
}

/// **How far each leg's lowest drawn point stands over the ground** under
/// it, world units (negative below): `None` for a leg with no vertex.
#[must_use]
pub fn clearances(
    model: &ChassisModel,
    rig: &GaitRig,
    pose: &Pose,
    origin: [f32; 3],
    heading_degrees: f32,
    ground: &dyn Fn(f32, f32) -> f32,
) -> [Option<f32>; 2] {
    deepest(model, rig, pose, origin, heading_degrees, ground).map(|d| d.map(|(c, _, _)| c))
}

/// [`clearances`], with **the vertex that sets each**: its part and its
/// rest place, model space.
#[must_use]
pub fn deepest(
    model: &ChassisModel,
    rig: &GaitRig,
    pose: &Pose,
    origin: [f32; 3],
    heading_degrees: f32,
    ground: &dyn Fn(f32, f32) -> f32,
) -> [Option<(f32, usize, [f32; 3])>; 2] {
    let lift = model.feet_offset();
    let (sin, cos) = heading_degrees.to_radians().sin_cos();
    let mut out = [None, None];
    for (leg, slot) in out.iter_mut().enumerate() {
        let mut lowest: Option<(f32, usize, [f32; 3])> = None;
        for &index in &rig.legs[leg].below_knee {
            let (Some(part), Some(transform)) =
                (model.part_nodes.get(index), pose.transforms.get(index))
            else {
                continue;
            };
            for triangle in &model.triangles[part.triangles.clone()] {
                for vertex in triangle {
                    let p = transform.transform_point([
                        f64::from(vertex.x),
                        f64::from(vertex.y),
                        f64::from(vertex.z),
                    ]);
                    #[allow(clippy::cast_possible_truncation)]
                    let (vx, vy, vz) = (p[0] as f32, p[1] as f32, p[2] as f32);
                    let x = origin[0] + vx * cos + vz * sin;
                    let y = origin[1] + vy + lift;
                    let z = origin[2] - vx * sin + vz * cos;
                    let clear = y - ground(x, z);
                    if lowest.is_none_or(|(l, _, _)| clear < l) {
                        lowest = Some((clear, index, [vertex.x, vertex.y, vertex.z]));
                    }
                }
            }
        }
        *slot = lowest;
    }
    out
}

/// The ground's slope under `(x, z)`, degrees, read 150 units either side.
fn slope_degrees(ground: &dyn Fn(f32, f32) -> f32, x: f32, z: f32) -> f32 {
    const SPAN: f32 = 150.0;
    let gx = (ground(x + SPAN, z) - ground(x - SPAN, z)) / (2.0 * SPAN);
    let gz = (ground(x, z + SPAN) - ground(x, z - SPAN)) / (2.0 * SPAN);
    gx.hypot(gz).atan().to_degrees()
}

/// **Print one walker's line.**
pub fn trace(s: &Sample<'_>) {
    let frame = FRAME.with(|f| *f.borrow());
    let [x, y, z] = s.origin;
    let (speed, turn) = LAST.with(|last| {
        let mut last = last.borrow_mut();
        let was = last.insert(s.walker, (s.origin, s.heading_degrees, s.time));
        match was {
            Some((from, heading, time)) if s.time > time => {
                #[allow(clippy::cast_possible_truncation)]
                let dt = (s.time - time) as f32;
                (
                    (x - from[0]).hypot(z - from[2]) / dt,
                    crate::shortest_arc(s.heading_degrees - heading) / dt,
                )
            }
            _ => (f32::NAN, f32::NAN),
        }
    });
    let ground_here = (s.ground)(x, z);
    let slope = slope_degrees(s.ground, x, z);
    let legs = s
        .pose
        .map(|pose| clearances(s.model, s.rig, pose, s.origin, s.heading_degrees, s.ground));
    let leg = |i: usize| -> String {
        let state = match s.fed {
            Some(fed) if fed.frame.down[i] => "down",
            Some(_) => "swing",
            None => "-",
        };
        let clear = legs
            .and_then(|l| l[i])
            .map_or_else(|| "-".to_owned(), |c| format!("{c:.1}"));
        format!("{state} {clear}")
    };
    let walker = match s.walker {
        Walker::Actor(index) => index.to_string(),
        Walker::Player => "player".to_owned(),
    };
    let (fed_dt, fed_speed) = s.fed.map_or((f32::NAN, f32::NAN), |f| (f.dt, f.speed));
    println!(
        "feet: frame {frame} t {:.4} walker {walker} {} d {:.1} m v {:.2} m/s turn {:.1} deg/s slope {:.1} deg oy {:.1} dt {:.4} fed {:.2} m/s solved {} L {} R {}",
        s.time,
        s.chassis,
        s.distance / 100.0,
        speed / 100.0,
        turn,
        slope,
        y - ground_here,
        fed_dt,
        fed_speed / 100.0,
        s.solved,
        leg(0),
        leg(1),
    );
}

thread_local! {
    static OWN: bool = std::env::var("MERCS_OWN_WALK_TRACE")
        .is_ok_and(|v| !v.trim().is_empty() && v.trim() != "0");
}

/// **`MERCS_OWN_WALK_TRACE=1`: the player's own walk, every frame and
/// every footstep** (an instrument, net-feet's): what the walk was fed
/// and raised, where the Mech is drawn and, in a net game, the
/// prediction's own pose and its reconciliations.
#[must_use]
pub fn own() -> bool {
    OWN.with(|o| *o)
}

/// The frame [`set_frame`] last named.
#[must_use]
pub fn frame() -> u64 {
    FRAME.with(|f| *f.borrow())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mech_gait::{Gaits, Stride, Walker};
    use mercs_campaign::ruleset::MechGait;

    /// One leg-frame: its clearance, whether the foot is down, the slope
    /// under the Mech (degrees), its turn rate (degrees a second, unsigned)
    /// and its speed (metres a second).
    type Leg = (f32, bool, f32, f32, f32);

    /// [`deepest`] over **a remade Mech's soles** (each a rest point on a
    /// part, as `GaitRig::with_soles` takes them), each leg's from the parts
    /// below its knee; `origin` carries the feet offset.
    fn sole_deepest(
        soles: &[(usize, [f32; 3])],
        rig: &GaitRig,
        pose: &Pose,
        origin: [f32; 3],
        heading_degrees: f32,
        ground: &dyn Fn(f32, f32) -> f32,
    ) -> [Option<(f32, usize, [f32; 3])>; 2] {
        let (sin, cos) = heading_degrees.to_radians().sin_cos();
        let mut out = [None, None];
        for (leg, slot) in out.iter_mut().enumerate() {
            let below = &rig.legs[leg].below_knee;
            for &(part, rest) in soles.iter().filter(|(part, _)| below.contains(part)) {
                let Some(transform) = pose.transforms.get(part) else {
                    continue;
                };
                let p = transform.transform_point(rest.map(f64::from));
                #[allow(clippy::cast_possible_truncation)]
                let (vx, vy, vz) = (p[0] as f32, p[1] as f32, p[2] as f32);
                let x = origin[0] + vx * cos + vz * sin;
                let z = origin[2] - vx * sin + vz * cos;
                let clear = origin[1] + vy - ground(x, z);
                if slot.is_none_or(|(l, _, _)| clear < l) {
                    *slot = Some((clear, part, rest));
                }
            }
        }
        out
    }

    fn tally(name: &str, legs: &[Leg]) -> String {
        let moving = |r: &&Leg| r.4 > 0.5;
        let mut out = format!("{name}: {} leg-frames", legs.len());
        for (label, lo, hi) in [
            ("slope 0-3", 0.0, 3.0),
            ("3-6", 3.0, 6.0),
            ("6-10", 6.0, 10.0),
            ("10+", 10.0, 90.0),
        ] {
            let rows: Vec<&Leg> = legs
                .iter()
                .filter(moving)
                .filter(|r| r.2 >= lo && r.2 < hi)
                .collect();
            let below = rows.iter().filter(|r| r.0 < -5.0).count();
            let least = rows.iter().map(|r| r.0).fold(f32::MAX, f32::min);
            out += &format!(
                "; {label}: {below}/{} below 5 cm, least {least:.1}",
                rows.len()
            );
        }
        for (label, lo, hi) in [("turn <5", 0.0, 5.0), ("turn 60+", 60.0, 999.0)] {
            let rows: Vec<&Leg> = legs
                .iter()
                .filter(moving)
                .filter(|r| r.3 >= lo && r.3 < hi)
                .collect();
            let below = rows.iter().filter(|r| r.0 < -5.0).count();
            out += &format!("; {label}: {below}/{}", rows.len());
        }
        for (label, down) in [("down", true), ("swing", false)] {
            let rows: Vec<&Leg> = legs.iter().filter(|r| r.1 == down).collect();
            let below = rows.iter().filter(|r| r.0 < -5.0).count();
            let least = rows.iter().map(|r| r.0).fold(f32::MAX, f32::min);
            out += &format!("; {label} {below}/{} least {least:.1}", rows.len());
        }
        out
    }

    /// **The same Crab on the same ground, fed two ways** (the owner's
    /// report of 2026-11-02: a Crab's feet through the ground in a net
    /// game). Single player's simulation walks a Crab over bet1scn1's hills
    /// at full and part throttle with held turns; every presented frame
    /// (each third tick) its state feeds one planted walk as single player
    /// feeds an AI Mech's (`Client::step_mech_gaits`: the state as the
    /// simulation has it), and another as a net game feeds a puppet's (the
    /// position, heading and velocity as the server quantises them, posed
    /// by `net_puppet::pose`, which infers the throttle from the velocity).
    /// Each foot's lowest drawn point is measured against the ground under
    /// it ([`clearances`]). A diagnostic: it prints both.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ"]
    fn a_crabs_feet_fed_as_single_player_and_as_a_puppet() {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation as _;
        use mercs_net::quant;
        let path = std::env::var("MERCS_PRJ").unwrap();
        // `FEET_CHASSIS`: another chassis walked the same way (the Crab
        // unless set).
        let chassis = std::env::var("FEET_CHASSIS").unwrap_or_else(|_| "crab".to_owned());
        let chassis = chassis.as_str();
        // `FEET_REMADE=1`: the chassis drawn remade, walked on its
        // package's hinges and soles, and each foot measured at those soles
        // (the remade feet) rather than at the archive's vertices.
        let remade = std::env::var("FEET_REMADE").is_ok();
        let bytes = std::fs::read(&path).unwrap();
        let mut ruleset = crate::campaign::resolved_ruleset(None);
        ruleset.presentation.mech_gait = MechGait::Planted;
        ruleset.presentation.mech_models = if remade {
            mercs_campaign::ruleset::MechModels::Remade
        } else {
            mercs_campaign::ruleset::MechModels::Archive
        };
        crate::campaign::pin_ruleset(Some(ruleset));
        let built = crate::build_mission(
            &bytes,
            &path,
            &["bet1scn1".to_owned()],
            Some(chassis.to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        );
        crate::campaign::pin_ruleset(None);
        let Some(crate::MissionBuild { mut client, .. }) = built else {
            panic!("bet1scn1 should build")
        };
        let model = client
            .models
            .get(chassis)
            .expect("the Crab's model")
            .clone();
        let animation = client
            .animations
            .get(chassis)
            .expect("the Crab's cycle")
            .clone();
        let hinges = client
            .remade
            .as_ref()
            .filter(|mission| remade && mission.draws(chassis))
            .and_then(|mission| mission.gait_hinges(chassis));
        assert_eq!(hinges.is_some(), remade, "{chassis} drawn remade");
        let soles = hinges.map(|(_, soles)| soles.to_vec());
        let rig = client
            .mech_gaits
            .rig(
                chassis,
                &model,
                &animation,
                hinges,
                client
                    .remade
                    .as_ref()
                    .filter(|_| remade)
                    .and_then(|mission| mission.gait_settings(chassis)),
            )
            .expect("the Crab's rig");
        let chain = rig.rig.legs[0].chain_length();
        let tps = mercs_assets::gait::seed::TICKS_PER_SECOND;
        let torso = mercs_assets::pose::torso_channels(&model, 0.0, 0.0);
        let (mut single, mut puppet) = (Gaits::default(), Gaits::default());
        let (mut single_legs, mut puppet_legs): (Vec<Leg>, Vec<Leg>) = (Vec::new(), Vec::new());
        let mut last_frame: Option<([f32; 3], f32)> = None;
        let seconds: u32 = std::env::var("FEET_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(150);
        for tick in 0..seconds * 181 {
            // Full throttle, then a walk; a held turn either way between
            // straight runs, as the bots' flights hold them.
            let second = tick / 181;
            let throttle = if (second / 20) % 2 == 0 { 1.0 } else { 0.55 };
            let turn = match second % 12 {
                3 | 4 => 1.0,
                8 | 9 => -1.0,
                _ => 0.0,
            };
            let held = ActionState {
                throttle,
                turn,
                ..ActionState::default()
            };
            let before = client.runtime.pilots[0].mech.position;
            client.step(&held);
            let mech = client.runtime.pilots[0].mech.clone();
            let velocity = [
                (mech.position.x - before.x) * tps,
                (mech.position.y - before.y) * tps,
                (mech.position.z - before.z) * tps,
            ];
            if tick % 3 != 2 || mech.pitch_degrees.abs() > 0.01 {
                continue;
            }
            let time = f64::from(client.runtime.tick) / f64::from(tps);
            // The puppet: what the server's state says, posed as the client
            // poses it.
            let mut posed = mech.clone();
            let p = quant::dequantise_position(quant::quantise_position([
                mech.position.x,
                mech.position.y,
                mech.position.z,
            ]));
            let v = quant::dequantise_velocity(quant::quantise_velocity(velocity));
            let heading = quant::HEADING
                .dequantise(quant::HEADING.quantise(f64::from(mech.heading_degrees).to_radians()));
            #[allow(clippy::cast_possible_truncation)]
            let pose = mercs_net::interp::Pose {
                class: 0,
                position: p.map(f64::from),
                velocity: v,
                heading: heading as f32,
                torso_yaw: 0.0,
                torso_pitch: 0.0,
                phase: 0.0,
                flags: 0,
                visible_damage: 0,
            };
            crate::net_puppet::pose(&mut posed, &pose);
            let support = &client.runtime.support;
            let probe = |gx: f32, gz: f32| support.height_below(gx, gz, mech.position.y + chain);
            let slope = slope_degrees(&probe, mech.position.x, mech.position.z);
            let (turn_rate, speed) = last_frame.map_or((0.0, 0.0), |(at, heading)| {
                (
                    (crate::shortest_arc(mech.heading_degrees - heading) * tps / 3.0).abs(),
                    (mech.position.x - at[0]).hypot(mech.position.z - at[2]) * tps / 300.0,
                )
            });
            last_frame = Some((
                [mech.position.x, mech.position.y, mech.position.z],
                mech.heading_degrees,
            ));
            for (gaits, legs, m) in [
                (&mut single, &mut single_legs, &mech),
                (&mut puppet, &mut puppet_legs, &posed),
            ] {
                let [x, y, z] = [m.position.x, m.position.y, m.position.z];
                let top = y + chain * 0.5;
                let ground = |gx: f32, gz: f32| support.height_below(gx, gz, top);
                let stride = Stride {
                    walker: Walker::Actor(0),
                    chassis,
                    position: [x, y + model.feet_offset(), z],
                    heading_degrees: m.heading_degrees,
                    time,
                    distance: 0.0,
                    run_share: crate::mech_gait::run_share(m.throttle_ramp.current),
                    commanded: m.commanded_speed() * crate::scene::TICKS_PER_SECOND,
                    turns: false,
                    // No jets on this walk: on its ground, as single player
                    // stands it.
                    jets: false,
                    supported: true,
                    climb: Some(0.0),
                    torso: &torso,
                };
                gaits.step(&stride, &rig, &model, &animation, &ground);
                let (Some(pose), Some(fed)) = (
                    gaits.pose(Walker::Actor(0), chassis),
                    gaits.fed(Walker::Actor(0)),
                ) else {
                    continue;
                };
                let deep = match &soles {
                    Some(soles) => sole_deepest(
                        soles,
                        &rig.rig,
                        pose,
                        [x, y + model.feet_offset(), z],
                        m.heading_degrees,
                        &ground,
                    ),
                    None => deepest(
                        &model,
                        &rig.rig,
                        pose,
                        [x, y, z],
                        m.heading_degrees,
                        &ground,
                    ),
                };
                let clear = deep.map(|d| d.map(|(c, _, _)| c));
                // `FEET_DUMP=1`: every frame as the instrument's line, each
                // feed under its own name, for `feet_stats.py`.
                if std::env::var("FEET_DUMP").is_ok() {
                    let name = if std::ptr::eq(m, &mech) {
                        format!("{chassis}-sp")
                    } else {
                        format!("{chassis}-net")
                    };
                    let leg = |i: usize| {
                        format!(
                            "{} {:.1}",
                            if fed.frame.down[i] { "down" } else { "swing" },
                            clear[i].unwrap_or(f32::NAN)
                        )
                    };
                    // The vertex that sets it: its part, and its rest place
                    // from the sole's middle (across, up, along).
                    let at = |i: usize| {
                        deep[i].map_or_else(String::new, |(_, part, rest)| {
                            let sole = rig.rig.sole(i);
                            format!(
                                "{} ({:.0} {:.0} {:.0})",
                                model.part_names.get(part).map_or("?", String::as_str),
                                rest[0] - sole[0],
                                rest[1] - sole[1],
                                rest[2] - sole[2]
                            )
                        })
                    };
                    // The sole's middle as the main foot part carries it:
                    // what the walk's own taps read.
                    let mid = |i: usize| {
                        let part = rig.rig.legs[i].foot[0].part;
                        let s = rig.rig.sole(i).map(f64::from);
                        let p = pose.transforms[part].transform_point(s);
                        #[allow(clippy::cast_possible_truncation)]
                        let (vx, vy, vz) = (p[0] as f32, p[1] as f32, p[2] as f32);
                        let (sin, cos) = m.heading_degrees.to_radians().sin_cos();
                        let gx = x + vx * cos + vz * sin;
                        let gz = z - vx * sin + vz * cos;
                        y + vy + model.feet_offset() - ground(gx, gz)
                    };
                    println!(
                        "feet: frame {} t {time:.4} walker 0 {name} d 0.0 m v {speed:.2} m/s turn {turn_rate:.1} deg/s slope {slope:.1} deg oy {:.1} dt {:.4} fed {:.2} m/s solved true L {} R {} | L {} R {} | mid {:.1} {:.1}",
                        tick / 3,
                        y - ground(x, z),
                        fed.dt,
                        fed.speed / 100.0,
                        leg(0),
                        leg(1),
                        at(0),
                        at(1),
                        mid(0),
                        mid(1)
                    );
                }
                for (leg, c) in clear.iter().enumerate() {
                    if let Some(c) = c {
                        legs.push((*c, fed.frame.down[leg], slope, turn_rate, speed));
                    }
                }
            }
        }
        println!(
            "{}",
            tally("single player (an AI Mech's feed)", &single_legs)
        );
        println!("{}", tally("net game (a puppet's feed)", &puppet_legs));
        let sloped = single_legs
            .iter()
            .filter(|r| r.2 >= 6.0 && r.4 > 0.5)
            .count();
        assert!(sloped > 0, "the control: the flight crossed sloped ground");
    }
}
