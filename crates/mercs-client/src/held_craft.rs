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
