//! **spa2's carrier, cages and JumpShip under the path tasks' corrections**
//! (wave 5, G8; `mercs_sim::path_motion::PathRepairs`, `RULE` version 38).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration spa2_paths:: -- --ignored --nocapture
//! ```
//!
//! `spa2scn1` flown with the player standing at his spawn, under both rules:
//! - **corrected**, each Merc Mech drops to the ice within 1,200 ticks of its
//!   cage starting to rise (the cages rise at 2,730, 4,550 and 6,734), the
//!   carrier is posed for the whole of its last climb (ticks 7,826 to
//!   9,646), and the JumpShip stands where its path stops, authored
//!   (-7800, 215000, 150000), at ticks 6,000 and 10,000;
//! - **before**, the first Mech rides its cage up past y 400,000 and the
//!   carrier is unposed for its climb, as the owner's flights showed.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::path_motion::PathRepairs;
use mercs_sim::weapons::WeaponClass;

/// spa2's `VIEW` far, the distance the client hands the fly-on.
const VIEW_FAR: f32 = 200_000.0;

/// The ticks each cage's rise begins ("enter1" to "enter3").
const RISES: [i32; 3] = [2_730, 4_550, 6_734];

/// The deck sheet's top under the three drop points.
const ICE: f32 = 199_776.0;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// What one flight of spa2 showed.
#[derive(Debug, Default)]
struct Seen {
    /// Per Merc Mech: the tick it was first unsupported, the tick it was
    /// supported again after that, and its height then.
    left: [Option<i32>; 3],
    landed: [Option<(i32, f32)>; 3],
    /// Per Merc Mech: whether it was whole 200 ticks after it landed, and
    /// how near it came to the player by the end.
    whole_after_landing: [Option<bool>; 3],
    nearest_to_player: [f32; 3],
    /// The first Mech's height at tick 3,500.
    first_at_3500: f32,
    /// Ticks of the carrier's last climb it was unposed.
    carrier_unposed: usize,
    /// The JumpShip's world position at ticks 6,000 and 10,000.
    ship: Vec<[f64; 3]>,
}

fn fly(bytes: &[u8], repairs: PathRepairs) -> Seen {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, "spa2scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .expect("spa2scn1 assembles");
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    runtime.path_fly_on = Some(VIEW_FAR);
    runtime.path_repairs = repairs;
    let task = |resource: &str, key: i16| {
        scene_world
            .path_tasks
            .iter()
            .position(|t| t.resource == resource && t.key == key)
            .unwrap_or_else(|| panic!("{resource}#{key} has a path task"))
    };
    let carrier = task("SPA2ARE3", 2);
    let ship = task("SPA2ARE5", 0);
    for (index, key) in [3, 5, 7].into_iter().enumerate() {
        assert!(
            runtime.path_tasks[task("SPA2ARE5", key)].releases_rising,
            "cage {index} releases"
        );
    }
    let mut seen = Seen::default();
    let input = MechInput::default();
    let start = runtime.tick;
    while runtime.tick - start < 10_000 {
        runtime.step(&input);
        let tick = runtime.tick - start;
        for slot in 0..3 {
            let mech = &runtime.ai[slot].mech;
            // Past the spawn's settling onto the plate.
            if tick > 100 && seen.left[slot].is_none() && !mech.supported {
                seen.left[slot] = Some(tick);
            } else if seen.left[slot].is_some() && seen.landed[slot].is_none() && mech.supported {
                seen.landed[slot] = Some((tick, mech.position.y));
            }
            if seen.landed[slot].is_some_and(|(at, _)| tick == at + 200) {
                seen.whole_after_landing[slot] = Some(!mech.destroyed);
            }
            let player = runtime.pilots[0].mech.position;
            let apart = ((mech.position.x - player.x).powi(2)
                + (mech.position.z - player.z).powi(2))
            .sqrt();
            if tick == 1 || apart < seen.nearest_to_player[slot] {
                seen.nearest_to_player[slot] = apart;
            }
        }
        if tick == 3_500 {
            seen.first_at_3500 = runtime.ai[0].mech.position.y;
        }
        if (7_830..9_640).contains(&tick) && runtime.path_tasks[carrier].unposed {
            seen.carrier_unposed += 1;
        }
        if tick == 6_000 || tick == 10_000 {
            let moving = &runtime.path_tasks[ship];
            let pose = moving.motion.pose().expect("the ship is posed");
            seen.ship
                .push(moving.world_point(pose.position, PathRepairs::Corrected));
        }
    }
    println!("spa2 paths, {repairs:?}: {seen:?}");
    seen
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn spa2_s_mechs_drop_its_carrier_flies_out_and_its_jumpship_stays() {
    let bytes = archive();

    let corrected = fly(&bytes, PathRepairs::Corrected);
    for (slot, rise) in RISES.into_iter().enumerate() {
        let left = corrected.left[slot].expect("each Mech leaves its cage");
        let (landed, height) = corrected.landed[slot].expect("each Mech lands");
        assert!(
            (rise..rise + 60).contains(&left),
            "Mech {slot} drops as its cage rises: {left}"
        );
        assert!(
            landed - rise <= 1_200,
            "Mech {slot} lands within 1,200 ticks: {landed}"
        );
        assert!(
            (height - ICE).abs() < 1_000.0,
            "Mech {slot} lands on the ice: {height}"
        );
        assert_eq!(
            corrected.whole_after_landing[slot],
            Some(true),
            "Mech {slot} survives its drop"
        );
    }
    assert_eq!(corrected.carrier_unposed, 0, "the carrier flies its climb");
    // Where the task ended, its position filter about 1,700 short of the
    // last point along x, as both builds leave it; and still there later.
    assert_eq!(corrected.ship[0], corrected.ship[1], "the JumpShip stays");
    let expected = [-7_800.0, 215_000.0, -150_000.0];
    let at = corrected.ship[0];
    assert!(
        (0..3).all(|a| (at[a] - expected[a]).abs() < 2_500.0),
        "the JumpShip stays on its harpoons: {at:?}"
    );

    let before = fly(&bytes, PathRepairs::Before);
    assert!(
        before.first_at_3500 > 400_000.0,
        "before, the first Mech rides its cage up: {}",
        before.first_at_3500
    );
    assert!(
        before.carrier_unposed > 1_000,
        "before, the carrier is unposed for its climb: {}",
        before.carrier_unposed
    );
}
