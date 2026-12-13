//! **The water's cooling and the AI's way to it, flown by a script** (item
//! 11; `mercs_sim::water_cooling`, `mercs_sim::water_seeking`):
//! `--probe river-cooling <scene>` on a scene whose ground recipe 7 cuts a
//! river under.
//!
//! - **The player in the river**: from 60 heat, five seconds standing at
//!   the course's middle against five standing on dry ground 60 m off it;
//!   the water's share of the dissipation is what the depth gives.
//! - **A hot veteran walks to the water**: an AI Mech made skill 2 at 75
//!   heat, 200 m off the stretch of course farthest from every actor (at
//!   least 600 m), so nothing presses it; within 90 s it reaches the water, its feet in, and lets go
//!   once it is cool.
//! - **The control: a regular does not**: another AI Mech, the same place,
//!   skill 3, and it never wades.

use mercs_app::input::ActionState;
use mercs_sim::movement::Vector3;

use super::Probe;

/// What the review measured.
pub struct Measured {
    pub depth: f32,
    pub shed_wet: f32,
    pub shed_dry: f32,
    pub share: f32,
    /// Per skill: whether it reached the water (feet in), the least
    /// distance to the water's point, the tick it let go, and its heat
    /// then.
    pub seekers: Vec<(i8, bool, f32, Option<i32>, f32)>,
}

fn ground(probe: &Probe, x: f32, z: f32) -> Vector3 {
    let y = probe.client.runtime.support.height_below(x, z, 1.0e6);
    Vector3 { x, y, z }
}

/// Run the review; `Err` where the scene has no river under it.
pub fn run(probe: &mut Probe) -> Result<Measured, String> {
    let rivers = probe
        .client
        .relief_ground
        .as_ref()
        .and_then(|g| g.terrain().relief.rivers().cloned())
        .ok_or("no river here (recipe 7, a scene with a course, ground detail on)")?;
    let me = probe.client.runtime.pilots[0].mech.position;
    let points = rivers.points();
    let distance =
        |p: [f64; 2]| ((p[0] - f64::from(me.x)).powi(2) + (p[1] - f64::from(me.z)).powi(2)).sqrt();
    let k = (1..points.len() - 1)
        .filter(|&k| rivers.water(points[k][0], points[k][1]).is_some())
        .min_by(|&a, &b| distance(points[a]).total_cmp(&distance(points[b])))
        .ok_or("no water on the course")?;
    let (a, b) = (points[k - 1], points[k + 1]);
    let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let side = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
    #[allow(clippy::cast_possible_truncation)]
    let off = |metres: f64| {
        [
            (points[k][0] + side[0] * metres * 100.0) as f32,
            (points[k][1] + side[1] * metres * 100.0) as f32,
        ]
    };
    let idle = ActionState::default();

    // The player, wet and dry.
    let mut shed = Vec::new();
    let mut depth = 0.0;
    for spot in [off(0.0), off(60.0)] {
        let at = ground(probe, spot[0], spot[1]);
        let toward = Vector3 {
            x: at.x + 100.0,
            ..at
        };
        probe.place_player(at, toward);
        probe.client.runtime.pilots[0].mech.heat.current = 60.0;
        probe.run(1, &idle);
        if shed.is_empty() {
            let p = probe.client.runtime.pilots[0].mech.position;
            #[allow(clippy::cast_possible_truncation)]
            let level = rivers
                .water(f64::from(p.x), f64::from(p.z))
                .map(|l| l as f32);
            depth = level.map_or(0.0, |l| l - p.y);
            println!(
                "river cooling: the player at ({:.0}, {:.0}, {:.0}), the water at {level:?}, its share {:.3}",
                p.x, p.y, p.z, probe.client.runtime.pilots[0].mech.water_cooling
            );
        }
        let from = probe.client.runtime.pilots[0].mech.heat.current;
        probe.run(5 * 181, &idle);
        shed.push(from - probe.client.runtime.pilots[0].mech.heat.current);
    }

    // The player out of the way, 800 m off the other side.
    let away = off(-800.0);
    let at = ground(probe, away[0], away[1]);
    probe.place_player(
        at,
        Vector3 {
            x: at.x + 100.0,
            ..at
        },
    );
    // The seekers far from every actor, so nothing presses them: the
    // course's step whose nearest actor is farthest, at least 600 m off.
    let actors: Vec<Vector3> = std::iter::once(probe.client.runtime.pilots[0].mech.position)
        .chain(
            probe
                .client
                .runtime
                .ai
                .iter()
                .map(|actor| actor.mech.position),
        )
        .collect();
    let lonely = |p: [f64; 2]| {
        actors
            .iter()
            .map(|a| ((p[0] - f64::from(a.x)).powi(2) + (p[1] - f64::from(a.z)).powi(2)).sqrt())
            .fold(f64::INFINITY, f64::min)
    };
    let far = (1..points.len() - 1)
        .filter(|&j| rivers.water(points[j][0], points[j][1]).is_some())
        .max_by(|&a, &b| lonely(points[a]).total_cmp(&lonely(points[b])))
        .filter(|&j| lonely(points[j]) > 60_000.0)
        .ok_or("no stretch of river 600 m from every actor")?;
    let (a, b) = (points[far - 1], points[far + 1]);
    let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    #[allow(clippy::cast_possible_truncation)]
    let start = [
        (points[far][0] - (b[1] - a[1]) / length * 20_000.0) as f32,
        (points[far][1] + (b[0] - a[0]) / length * 20_000.0) as f32,
    ];
    let mechs: Vec<usize> = probe
        .client
        .runtime
        .ai
        .iter()
        .enumerate()
        // Awake: a held Mech, shut down until woken, cannot walk anywhere.
        .filter(|(_, actor)| {
            actor.mech.spec.actor_class == 1
                && !actor.mech.destroyed
                && actor.mech.power.running()
                && ![10, 11, 12].contains(&actor.rules.state)
        })
        .map(|(i, _)| i)
        .take(2)
        .collect();
    if mechs.len() < 2 {
        return Err("fewer than two awake AI Mechs to send".to_owned());
    }
    let mut seekers = Vec::new();
    for (index, skill) in [(mechs[0], 2_i8), (mechs[1], 3)] {
        let at = ground(probe, start[0], start[1]);
        {
            let actor = &mut probe.client.runtime.ai[index];
            actor.mech.position = at;
            actor.mech.integrated_position = at;
            actor.mech.heat.current = 75.0;
            actor.mech.heat.input = 0.0;
            actor.config.skill = skill;
            actor.seeking_water = false;
        }
        let (mut reached, mut least, mut let_go) = (false, f32::INFINITY, None);
        let mut was = false;
        for tick in 0..90 * 181 {
            probe.step(&idle);
            let actor = &probe.client.runtime.ai[index];
            let p = actor.mech.position;
            if let Some(near) = rivers.water_near(f64::from(p.x), f64::from(p.z), 40_000.0) {
                #[allow(clippy::cast_possible_truncation)]
                let d = ((near[0] - f64::from(p.x)).powi(2) + (near[1] - f64::from(p.z)).powi(2))
                    .sqrt() as f32;
                least = least.min(d);
            }
            reached |= crate::wading::depth(&probe.client, p)
                .is_some_and(|d| d >= mercs_sim::water_seeking::STANDING_DEPTH * 0.6);
            if was && !actor.seeking_water && let_go.is_none() {
                let_go = Some(tick);
            }
            if tick % 181 == 0 {
                println!(
                    "river cooling: skill {skill} t{:.0} s at ({:.0}, {:.0}) heat {:.1} seeking {} state {} power {:?} throttle {:.2} turn {:.2} cooling {:.2} target {} at {:?} latched {} impairment {:.2}",
                    tick as f32 / 181.0,
                    p.x,
                    p.z,
                    actor.mech.heat.current,
                    actor.seeking_water,
                    actor.rules.state,
                    actor.mech.power,
                    actor.mech.throttle_ramp.current,
                    actor.input.turn,
                    actor.mech.water_cooling,
                    actor.rules.targets.working,
                    probe
                        .client
                        .runtime
                        .world
                        .position(mercs_sim::ai::TargetHandle(actor.rules.targets.working))
                        .map(|t| ((t.x - p.x).hypot(t.z - p.z) / 100.0).round()),
                    actor.mech.heat.shut_down,
                    actor.mech.impairment
                );
            }
            was = actor.seeking_water;
            if let_go.is_some() {
                break;
            }
        }
        let heat = probe.client.runtime.ai[index].mech.heat.current;
        seekers.push((skill, reached, least, let_go, heat));
    }
    Ok(Measured {
        depth,
        shed_wet: shed[0],
        shed_dry: shed[1],
        share: mercs_sim::water_cooling::share(depth),
        seekers,
    })
}
