//! **A landing over a relief basin, as the client draws it** (`RULE` 105,
//! ADR 0212, `mercs_sim::actor_ground`; a diagnostic, ignored: it needs the
//! archive).
//!
//! The owner's checklist 25 note on `out4scn1`: after skating with the jump
//! jets into the air "the external camera places the mech far beneath the
//! bottom of the screen space and on the player's MFDs in the cockpit, their
//! mech's 3D damage doll also appears vertically offset very low".
//!
//! `a_landing_over_a_basin_is_drawn_where_it_stands`: the player's Catapult
//! on `out4scn1`, left 6 s for its reactor, set 20 m over the floor plane
//! over the deepest open relief within 600 m of its start and let fall,
//! under both builds' rule and under Enhanced's, the planted walk stepped
//! every third tick as a presented frame. Per frame it reads what the
//! simulation holds (the origin, the support) and what the client draws
//! (the pelvis and the soles of the pose, in the world), and prints a line
//! at each change of the support and every half second.
//!
//! Under the plane rule the simulation stands on the plane over the basin
//! and the drawn feet go down to the relief under them, so the drawn body
//! leaves the origin the chase camera and the cockpit follow (the control,
//! asserted: the fault this pins). Under the relief rule it lands on the
//! relief and is drawn standing there.

use super::Walker;
use super::ramps::archive;
use mercs_assets::gait::posed;
use mercs_campaign::ruleset::ActorGround;

/// One presented frame of the fall.
#[derive(Debug, Clone, Copy)]
struct Frame {
    time: f64,
    supported: bool,
    /// The simulation's origin (the feet), and the relief under it.
    origin: f32,
    relief: f32,
    /// The drawn pelvis and the lower of the drawn soles, world heights.
    pelvis: f32,
    sole: f32,
}

/// The deepest open relief within `reach` of the player on a 10 m grid:
/// where, and its height.
fn deepest(client: &crate::Client, reach: f32) -> Option<(f32, f32, f32)> {
    let support = &client.sim.runtime.support;
    let field = support.relief()?;
    let me = client.sim.runtime.pilots[0].mech.position;
    #[allow(clippy::cast_possible_truncation)]
    let n = (reach / 1_000.0) as i32;
    let mut best: Option<(f32, f32, f32)> = None;
    for i in -n..=n {
        for j in -n..=n {
            #[allow(clippy::cast_precision_loss)]
            let (x, z) = (me.x + i as f32 * 1_000.0, me.z + j as f32 * 1_000.0);
            let Some(h) = field.height_at(x, z) else {
                continue;
            };
            // Open: nothing placed stands over it.
            if (support.height_below(x, z, 1.0e7) - h).abs() > 1.0 {
                continue;
            }
            if best.is_none_or(|b| h < b.2) {
                best = Some((x, z, h));
            }
        }
    }
    best
}

/// The fall under `rule`: every presented frame from the release until the
/// Mech has stood two seconds, or twelve seconds.
fn fall(bytes: &[u8], path: &str, rule: ActorGround) -> Vec<Frame> {
    use mercs_app::input::ActionState;
    use mercs_app::runner::Simulation as _;
    let tps = mercs_assets::gait::seed::TICKS_PER_SECOND;
    let mut ruleset = crate::campaign::resolved_ruleset(None);
    ruleset.presentation.mech_gait = super::MechGait::Planted;
    ruleset.rules.actor_ground = rule;
    crate::campaign::pin_ruleset(Some(ruleset));
    let built = crate::build_mission(
        bytes,
        path,
        &["out4scn1".to_owned()],
        Some("catapult".to_owned()),
        None,
        crate::audio::SoundHost::null(bytes),
    );
    crate::campaign::pin_ruleset(None);
    let Some(crate::MissionBuild { mut client, .. }) = built else {
        panic!("out4scn1 should build")
    };
    client.mech_gaits.tuning = Some(super::tuning_from_env());
    let idle = ActionState::default();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    for _ in 0..(6.0 * tps) as u32 {
        client.step(&idle);
    }
    let (x, z, h) = deepest(&client, 60_000.0).expect("out4scn1 holds open relief");
    println!(
        "\n==== {rule:?}: the player's {} let fall from 2000 over the plane at ({x:.0}, {z:.0}), the relief there {h:.0}; the simulation's rule {:?}",
        client.player_chassis, client.sim.runtime.actor_ground
    );
    assert!(h < -1_050.0, "a basin deeper than the band: {h:.0}");
    let place = mercs_sim::movement::Vector3 { x, y: 2_000.0, z };
    let pilot = &mut client.sim.runtime.pilots[0];
    pilot.mech.position = place;
    pilot.previous_position = place;
    pilot.mech.motion_y.position = place.y;
    pilot.mech.motion_y.velocity = 0.0;
    pilot.mech.supported = false;
    pilot.mech.jump_fuel = 0;
    client.mech_gaits.retain(|walker| walker != Walker::Player);

    let chassis = client.player_chassis.clone();
    let (mut frames, mut standing) = (Vec::<Frame>::new(), 0_u32);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    for tick in 0..(12.0 * tps) as u32 {
        client.step(&idle);
        let supported = client.sim.runtime.pilots[0].mech.supported;
        standing = if supported { standing + 1 } else { 0 };
        if tick % 3 != 2 {
            continue;
        }
        let eye = client.placement(crate::ViewMode::Chase).eye;
        let time = f64::from(client.runtime.tick) / f64::from(tps);
        client.step_mech_gaits(time, eye);
        let Some(rig) = client
            .mech_gaits
            .rigs
            .iter()
            .find(|((c, _), rig)| c.eq_ignore_ascii_case(&chassis) && rig.is_some())
            .and_then(|(_, rig)| rig.clone())
        else {
            continue;
        };
        let (Some(model), Some(pose)) = (
            client.models.get(&chassis),
            client.mech_gaits.pose(Walker::Player, &chassis),
        ) else {
            continue;
        };
        let mech = &client.sim.runtime.pilots[0].mech;
        let lift = model.feet_offset();
        let up = |v: [f32; 3]| mech.position.y + v[1] + lift;
        let legs = &rig.rig.legs;
        let hips = [0, 1].map(|l| up(posed(pose, legs[l].joints[0].part, legs[l].joints[0].rest)));
        let soles = [0, 1].map(|l| up(posed(pose, legs[l].foot[0].part, rig.rig.sole(l))));
        let frame = Frame {
            time,
            supported: mech.supported,
            origin: mech.position.y,
            relief: client
                .sim
                .runtime
                .support
                .relief()
                .and_then(|f| f.height_at(mech.position.x, mech.position.z))
                .unwrap_or(0.0),
            pelvis: (hips[0] + hips[1]) * 0.5,
            sole: soles[0].min(soles[1]),
        };
        let changed = frames.last().is_none_or(|w| w.supported != frame.supported);
        if changed || frames.len() % 30 == 0 {
            println!(
                "   t {:7.3} sup {} | the origin {:6.0}, {:6.0} over the relief ({:.0}) | drawn: the pelvis {:6.0} ({:5.0} over the origin), the lower sole {:6.0} ({:5.0} over the relief)",
                frame.time,
                u8::from(frame.supported),
                frame.origin,
                frame.origin - frame.relief,
                frame.relief,
                frame.pelvis,
                frame.pelvis - frame.origin,
                frame.sole,
                frame.sole - frame.relief,
            );
        }
        frames.push(frame);
        if standing > 2 * 181 {
            break;
        }
    }
    frames
}

#[test]
#[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ"]
fn a_landing_over_a_basin_is_drawn_where_it_stands() {
    let (bytes, path) = archive();
    // The frames it stands in, a second after it first stood (the landing's
    // brace settled).
    let stood = |frames: &[Frame]| -> Vec<Frame> {
        let first = frames
            .iter()
            .position(|f| f.supported)
            .expect("it comes to stand");
        frames[first..]
            .iter()
            .copied()
            .filter(|f| f.supported && f.time > frames[first].time + 1.0)
            .collect()
    };
    let relief = stood(&fall(&bytes, &path, ActorGround::Relief));
    assert!(!relief.is_empty());
    let standing_pelvis = relief.last().map(|f| f.pelvis - f.origin).unwrap();
    for f in &relief {
        assert!(
            (f.origin - f.relief).abs() <= 1.0,
            "under the relief rule it stands on the relief: {f:?}"
        );
        assert!(
            (f.sole - f.relief).abs() <= 60.0,
            "and its drawn feet are on it: {f:?}"
        );
    }
    // The control: both builds' rule holds it on the plane over the basin,
    // and what is drawn leaves it.
    let plane = stood(&fall(&bytes, &path, ActorGround::Plane));
    assert!(!plane.is_empty());
    let last = plane.last().unwrap();
    println!(
        "\nstanding, the drawn pelvis over the origin: {standing_pelvis:.0} under the relief rule, {:.0} under the plane rule; the origin over the relief 0 and {:.0}",
        last.pelvis - last.origin,
        last.origin - last.relief
    );
    assert!(
        last.origin - last.relief > 1_000.0,
        "the control: under the plane rule it stands over the basin: {last:?}"
    );
}
