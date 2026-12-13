//! **big1's, mcc4's and mcc7's DropShips before their path tasks move
//! them** (wave 5's G12; the owner's Q25 of stage 9, "Yes, both presets.",
//! after G11's buz1).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration held_dropships:: -- --ignored --nocapture
//! ```
//!
//! Each scene flown with the player standing at his spawn: the craft
//! `mercs_app::held_craft::HELD` names on it (the census's `BIG1ARE2` #1,
//! `dship1`, and `MCC4ARE4` #1, `ds`, which mcc4 and mcc7 share), its path
//! and hold, the tick its pose first leaves point 0 (what
//! `held_craft::moving` answers), the static contacts its subtree carries
//! with their flags, and whether the player's target keys
//! (`ACTORS_AND_STATICS`) take any of them while it holds and once it
//! moves: nothing but its drawing changes.

use mercs_app::{held_craft, world};
use mercs_sim::mech::MechInput;
use mercs_sim::sensors::ContactOptions;

use crate::common::{archive, stand_ins};
use crate::helicopters::flight;
use crate::path_task_holds::hold_of;

/// Each scene, the held craft's resource and key, and its hold in ticks
/// (`path_task_holds`).
///
/// **buz1's is the fourth row** (the tests' audit, C135: it was `buz1_dropship`,
/// G11's single-scene form of this test): `BUZ1ARE8` #1, which holds 32,760
/// ticks and first moves at tick 32,762.
const CASES: [(&str, &str, i16, i32); 4] = [
    ("buz1scn1", "BUZ1ARE8", 1, 32_760),
    ("big1scn1", "BIG1ARE2", 1, 30_940),
    ("mcc4scn1", "MCC4ARE4", 1, 72_800),
    ("mcc7scn1", "MCC4ARE4", 1, 72_800),
];

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_held_dropships_hold_until_their_tasks_move_them() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    for (scene, resource, key, hold) in CASES {
        let closure = mercs_assets::mission_runtime::closure_of(&resources, scene);
        let built = world::assemble(&bytes, &closure);
        let held: Vec<usize> = built
            .path_tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| held_craft::unseen_until_moving(&task.resource, task.key))
            .map(|(index, _)| index)
            .collect();
        assert_eq!(held.len(), 1, "{scene}: one held craft: {held:?}");
        let index = held[0];
        let task = &built.path_tasks[index];
        // Exact, as `buz1_s_dropship_holds_until_its_task_moves_it` held it.
        assert_eq!(task.resource, resource, "{scene}");
        assert_eq!(task.key, key, "{scene}");
        let (authored_hold, moves) = hold_of(&task.points);
        println!(
            "{scene}: {} #{} holds {authored_hold} ticks ({:.1} s) of its path, moves {moves}",
            task.resource,
            task.key,
            f64::from(authored_hold) / 181.0
        );
        assert_eq!(
            (authored_hold, moves),
            (hold, true),
            "{scene}: the census's hold"
        );

        let mut flight = flight(&bytes, scene, stand_ins()).expect("the scene assembles");
        let runtime = &mut flight.runtime;
        let statics = runtime.path_tasks[index].statics.clone();
        for s in &statics {
            println!(
                "{scene}: static {:?} flags {:?} at {:?}",
                s.handle,
                runtime.world.flags(s.handle),
                runtime.world.position(s.handle)
            );
        }
        let input = MechInput::default();
        let (mut moved_at, mut taken_holding, mut taken_moving) = (None, 0usize, 0usize);
        let start = runtime.tick;
        while runtime.tick - start < hold + 2_000 {
            runtime.step(&input);
            let tick = runtime.tick - start;
            let moving = held_craft::moving(&runtime.path_tasks[index]);
            if moving && moved_at.is_none() {
                moved_at = Some(tick);
                println!(
                    "{scene}: first moves at tick {tick}, pose {:?}",
                    runtime.path_tasks[index].motion.pose().map(|p| p.position)
                );
            }
            let taken = statics
                .iter()
                .filter(|s| runtime.player_accepts(0, s.handle, ContactOptions::ACTORS_AND_STATICS))
                .count();
            if moving {
                taken_moving += taken;
            } else {
                taken_holding += taken;
            }
        }
        println!(
            "{scene}: moved at {moved_at:?}; the player's keys take it on {taken_holding} contact-ticks holding, {taken_moving} moving"
        );
        let moved_at = moved_at.expect("it moves");
        assert!(
            (hold - 60..hold + 60).contains(&moved_at),
            "{scene}: its hold is {hold} ticks: {moved_at}"
        );
    }
}
