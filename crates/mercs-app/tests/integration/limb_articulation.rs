//! **How far a walking Mech's own animation carries its muzzles**, which is the
//! last approximation the muzzle recovery left.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration limb_articulation:: -- --ignored --nocapture
//! ```
//!
//! The runtime composes a fire origin in the chassis's own frame: the torso's
//! pan and tilt about the authored torso pivot, then the legs' heading. The
//! original does no such thing — it reads the node's world position out of the
//! transform tree after the animation has posed it — and the difference is
//! whatever the **walk cycle** does to the node in between.
//!
//! The combat analysis calls that difference *limb articulation* and bills
//! closing it as the next task, on the grounds that an arm hangs off a shoulder
//! line which hangs off the torso, so an arm origin composes three transforms
//! where this project applies one. **The limbs turn out to be the smaller half.**
//! What this measures, and what the numbers say, is in that document under
//! *The muzzle, the walk cycle and the bob nobody had named*.
//!
//! Nothing here is a claim that the approximation should stay. It is a claim
//! about how big it is, which is what a decision to spend an architecture change
//! on it needs and did not have.

use crate::common::archive;
use mercs_app::geometry;
use mercs_assets::chassis_animation::{self, ActorAnimation};
use mercs_assets::chassis_model::{self, ChassisModel};
use mercs_assets::pose;

/// The chassis resources this walks, which are the six the client binds.
const CHASSIS: [&str; 6] = [
    "timbrwlf", "commando", "crab", "sentinel", "tankb", "aircrfta",
];

/// Body locations, in `FireOrigins::locations` order.
const LOCATIONS: [(usize, &str); 8] = [
    (0, "head"),
    (1, "left torso"),
    (2, "centre torso"),
    (3, "right torso"),
    (4, "left arm"),
    (5, "right arm"),
    (6, "left leg"),
    (7, "right leg"),
];

/// **The bound the approximation is held to**, in world units — four metres at
/// this project's hundred units to the metre.
///
/// Measured rather than chosen: the worst departure over a whole walk cycle on
/// any of the four shipped Mech chassis, at any of the torso articulations
/// below, is 313 units on a Crab's leg mount. The bound is that with room, and
/// its job is to catch a change that makes the approximation *worse* — a
/// composition that lost the torso pivot would blow through it by a factor of
/// three.
const BOUND_UNITS: f32 = 400.0;

/// The torso articulations the comparison is made at: level, and hard over
/// each way, so the two compositions are held together across the range a
/// pilot uses rather than at rest alone.
const ARTICULATIONS: [(f32, f32); 4] = [(0.0, 0.0), (20.0, 45.0), (-20.0, -45.0), (10.0, 90.0)];

/// The part whose node **is** a fire origin's node, or the nearest part above
/// it in the chain — which is what a pose can move, since a pose is per part.
fn part_of_origin(model: &ChassisModel, location: usize) -> Option<usize> {
    model
        .fire_origin_chain(location)
        .iter()
        .find_map(|(key, _)| {
            model
                .part_nodes
                .iter()
                .position(|node| node.node_key == *key)
        })
}

fn moved(pose: &pose::Pose, part: usize, point: [f32; 3]) -> [f32; 3] {
    let at = pose.transforms[part].transform_point([
        f64::from(point[0]),
        f64::from(point[1]),
        f64::from(point[2]),
    ]);
    [at[0] as f32, at[1] as f32, at[2] as f32]
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// **How far the muzzle is from the barrel**, per chassis and per mount, over
/// a whole walk cycle.
///
/// Two numbers are printed for each: the worst distance between where the pose
/// draws the origin and where the runtime composes it, and what that distance
/// is worth as an aim error at three hundred metres — the range the crosshair
/// question is asked at.
///
/// **The body's own movement is separated out**, because it is the larger half
/// and because most of it is not real: a posed model's feet leave the ground
/// and the client puts the whole body back down on them before drawing
/// (`pose::foot_contact_lift`). Without that lift a Timber Wolf's hips rise
/// three metres over its cycle; with it, two point two. And it is nearly the
/// whole story — every one of that chassis's eight mounts is within six units
/// of the body's own figure, so what the *limbs* add is centimetres.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_walk_cycle_never_carries_a_muzzle_further_than_the_bound() {
    let bytes = archive();
    println!(
        "the walk cycle against the runtime's composition, in world units \
         (a hundred to the metre), with the foot contact lift the client draws with"
    );
    let mut worst_overall: (f32, String) = (0.0, String::new());
    for chassis in CHASSIS {
        let model = chassis_model::geometry(&bytes, chassis, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, chassis) else {
            println!("\n{chassis}: no animation");
            continue;
        };
        let Some(origins) = geometry::fire_origins(&model) else {
            println!("\n{chassis}: authors no fire origins");
            continue;
        };
        // **Which mounts the two compositions are meant to agree about**: the
        // ones that hang off the torso node, and the legs, which hang off the
        // root and turn with it.
        //
        // A mount that hangs off neither is turned by the torso heading by the
        // runtime and by nothing at all by the pose, so it disagrees by the
        // whole pan — a question about what a vehicle's turret is rather than
        // about the walk cycle, and every one of them in the archive is on a
        // tank or an aircraft. It is reported and not measured.
        let comparable: [bool; 8] = std::array::from_fn(|location| {
            model.fire_origin_hangs_off_torso(location) || matches!(location, 6 | 7)
        });
        let mut driven: Vec<i32> = animation
            .tracks
            .iter()
            .filter(|track| track.kind.is_some())
            .map(|track| track.node_key)
            .collect();
        driven.sort_unstable();
        driven.dedup();
        println!(
            "\n{chassis}: {} tracks bound to a channel, on nodes {driven:?}",
            driven.len()
        );

        let mut actor = ActorAnimation::new(&animation);
        // The root part, whose transform carries whatever the cycle does to
        // the **whole body** — every origin takes it alike, and the runtime's
        // composition, which works in the chassis's own frame, cannot see it.
        let root_key = (0..LOCATIONS.len()).find_map(|location| {
            model
                .fire_origin_chain(location)
                .last()
                .map(|(key, _)| *key)
        });
        let root_part = root_key.and_then(|key| {
            model
                .part_nodes
                .iter()
                .position(|node| node.node_key == key)
        });

        let mut worst = [0.0f32; 8];
        let mut body = 0.0f32;
        for tick in 0..600 {
            actor.advance(&animation, tick, 1.0, false);
            for (pitch, yaw) in ARTICULATIONS {
                let posed = actor.pose_articulated(&model, &animation, pitch, yaw);
                // The lift the client draws with: a posed model's feet leave
                // the ground and the body is put back down on them.
                let lift = pose::foot_contact_lift(&model, &posed);
                if let Some(part) = root_part {
                    let at = moved(&posed, part, [0.0; 3]);
                    body = body.max(distance([at[0], at[1] + lift, at[2]], [0.0; 3]));
                }
                for (location, _) in LOCATIONS {
                    if !comparable[location] {
                        continue;
                    }
                    let (Some(origin), Some(part)) = (
                        model.fire_origins[location],
                        part_of_origin(&model, location),
                    ) else {
                        continue;
                    };
                    let drawn = moved(&posed, part, origin);
                    let drawn = [drawn[0], drawn[1] + lift, drawn[2]];
                    // The runtime's own composition, in the same frame: the
                    // torso heading is the pan and the legs' heading is zero.
                    let composed = origins
                        .offset(Some(location as u8), yaw, 0.0, pitch)
                        .expect("an authored origin composes");
                    worst[location] =
                        worst[location].max(distance(drawn, [composed.x, composed.y, composed.z]));
                }
            }
        }
        println!("  the body itself moves up to {body:.1} units over the cycle");
        for (location, name) in LOCATIONS {
            if model.fire_origins[location].is_none() {
                continue;
            }
            if !comparable[location] {
                println!(
                    "  {name:<13} hangs off neither the torso nor the root: composed by the \
                     pan, drawn by nothing"
                );
                continue;
            }
            let units = worst[location];
            let degrees = (units / 30_000.0).atan().to_degrees();
            println!("  {name:<13} {units:>7.1} units, {degrees:>6.3}° at 300 m");
            if units > worst_overall.0 {
                worst_overall = (units, format!("{chassis} {name}"));
            }
        }
    }
    println!(
        "\nworst of all: {:.1} units on the {}, against a bound of {BOUND_UNITS:.0}",
        worst_overall.0, worst_overall.1
    );
    assert!(
        worst_overall.0 > 1.0,
        "the walk cycle should move a muzzle by something; {worst_overall:?} reads as a \
         comparison that is not comparing anything"
    );
    assert!(
        worst_overall.0 <= BOUND_UNITS,
        "a muzzle is {:.1} units from where its barrel is drawn on the {}, past the \
         {BOUND_UNITS:.0} this approximation is held to",
        worst_overall.0,
        worst_overall.1
    );
}
