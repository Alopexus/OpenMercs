//! **buz1's DropShip unseen until its path task moves it** (wave 5's G11;
//! the owner's note after stage 8: "The dropship that lands at the end of
//! the mission on buz1scn1 is visible the whole time up high, lets have it
//! be invisible until it starts moving", and "Yes, classic too."), **and
//! big1's, mcc4's and mcc7's** (G12; his Q25 of stage 9: "Yes, both
//! presets.").
//!
//! A craft [`mercs_app::held_craft::HELD`] names (buz1's `BUZ1ARE8` #1,
//! big1's `BIG1ARE2` #1, and `MCC4ARE4` #1, which mcc4 and mcc7 share) is
//! **not drawn** until its pose first leaves its point 0
//! ([`mercs_app::held_craft::moving`]): neither its faces (original or
//! remade, which ride the same run), nor the target view's picture of it,
//! nor the HUD's box round it. Both presets, drawing only: its colliders,
//! its support and its path are untouched, and nothing of the simulation
//! reads this, so no recording changes. `MERCS_HELD_CRAFT=drawn` draws it
//! from the start, as both builds do (the control).

use std::sync::OnceLock;

use mercs_app::world::WorldPathTask;
use mercs_sim::path_motion::MovingPlacement;

/// `MERCS_HELD_CRAFT`: `drawn` draws a held craft from the start.
pub const LEVER: &str = "MERCS_HELD_CRAFT";

/// Whether a held craft goes unseen until it moves: yes unless
/// `MERCS_HELD_CRAFT=drawn`.
#[must_use]
pub fn unseen() -> bool {
    static UNSEEN: OnceLock<bool> = OnceLock::new();
    *UNSEEN.get_or_init(|| {
        !std::env::var(LEVER).is_ok_and(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "drawn" | "off" | "shown" | "original"
            )
        })
    })
}

/// **Whether this path task's object is left undrawn now**: it is a held
/// craft and its task has not yet moved it.
#[must_use]
pub fn hides(world: &WorldPathTask, task: &MovingPlacement) -> bool {
    unseen()
        && mercs_app::held_craft::unseen_until_moving(&world.resource, world.key)
        && !mercs_app::held_craft::moving(task)
}

/// **Whether the world leaves this path task's object out before anything
/// destroys it**: its task's last pose was not a number, or it is a held
/// craft its task has not yet moved. What every picture of a carried object
/// asks: the world's faces, the remade statics, the target view.
#[must_use]
pub fn hidden(world: &WorldPathTask, task: &MovingPlacement) -> bool {
    task.unposed || hides(world, task)
}

/// **Whether the object this path task carries is destroyed**: a static
/// standing on it carries the destruction bit. The runtime then stops the
/// task where it was (`step_path_tasks`, the original's walk skipping a
/// hidden object) and the world hides the object's standing faces and shows
/// its destroyed form (`Client::world_seen`).
#[must_use]
pub fn destroyed(task: &MovingPlacement, contacts: &mercs_sim::world::World) -> bool {
    task.hidden_by.iter().any(|handle| {
        contacts
            .flags(*handle)
            .is_some_and(|flags| flags.contains(mercs_sim::sensors::ContactFlags::DESTRUCTION_B))
    })
}

/// One line for the load log, when the mission has such a craft.
#[must_use]
pub fn describe(tasks: &[WorldPathTask]) -> Option<String> {
    let held: Vec<String> = tasks
        .iter()
        .filter(|task| mercs_app::held_craft::unseen_until_moving(&task.resource, task.key))
        .map(|task| format!("{} #{}", task.resource, task.key))
        .collect();
    (!held.is_empty()).then(|| {
        format!(
            "held craft: {} {} until its path task moves it ({LEVER}=drawn draws it from the start)",
            held.join(", "),
            if unseen() { "unseen" } else { "drawn" },
        )
    })
}
