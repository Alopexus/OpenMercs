//! **A craft unseen until its path task moves it** (wave 5, G11; the
//! owner's note after stage 8: "The dropship that lands at the end of the
//! mission on buz1scn1 is visible the whole time up high, lets have it be
//! invisible until it starts moving", and in the session, "Yes, classic
//! too.").
//!
//! Every path task starts when the world loads, and its first tick puts its
//! object at point 0 (`docs/formats/bwd-path-tasks.md`): a path that opens
//! with segments of no length holds the object there, drawn, until its
//! first segment that goes somewhere. Neither build hides it: the type 5
//! tick (16-bit `0x1000EE7F`, 8-bit `0x10009FC0`'s tick arm) writes the
//! node's position, angles and subtree every tick (`0x1005A79B`,
//! `0x1005AACC`, `0x1005AF3D`; 8-bit `0x10043610`, `0x100438A0`,
//! `0x10043BD0`) and touches no visibility bit. `buz1scn1`'s DropShip,
//! `BUZ1ARE8` #1 (`dropship1`, a one-shot), holds at point 0, 801 m over
//! the mesa, for 32,760 ticks (181 s), then comes down to land in 5,460
//! (`path_task_holds`, the census of every such hold).
//!
//! **A departure in both presets, drawing only**: the craft [`HELD`] names
//! is not drawn until its pose first leaves point 0 ([`moving`]). buz1's
//! first (G11), then the three other DropShips the census found hanging in
//! the air (wave 5's G12; the owner's Q25 of stage 9: "Yes, both presets."):
//! `big1scn1`'s, `BIG1ARE2` #1 (`dship1`), 500 m up for 30,940 ticks
//! (171 s), and the one `mcc4scn1` and `mcc7scn1` share, `MCC4ARE4` #1
//! (`ds`), 63 m up for 72,800 ticks (402 s). The holds on the ground (buz1's
//! fighters on their pads, mcc1's DropShip, med1's trucks) stay drawn.

use mercs_sim::path_motion::MovingPlacement;

/// The craft unseen until they move, as the resource and the placement key
/// their path task moves: buz1's DropShip, big1's, and mcc4's and mcc7's
/// (one resource, both scenes).
pub const HELD: [(&str, i16); 3] = [("BUZ1ARE8", 1), ("BIG1ARE2", 1), ("MCC4ARE4", 1)];

/// Whether the path task on `resource`'s placement `key` is one of
/// [`HELD`].
#[must_use]
pub fn unseen_until_moving(resource: &str, key: i16) -> bool {
    HELD.iter()
        .any(|(name, k)| *k == key && name.eq_ignore_ascii_case(resource))
}

/// **Whether a path task has started moving its object**: its pose has
/// left point 0. Before its first tick it has not. The position filters
/// are seeded at point 0 (the create message), so the pose stays exactly
/// there through every segment of no length; the angles turn from zero
/// meanwhile, which is not moving.
#[must_use]
pub fn moving(task: &MovingPlacement) -> bool {
    match (task.motion.pose(), task.motion.first_point()) {
        (Some(pose), Some(first)) => pose.position != first.position,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_dropships_in_the_air_are_the_held_craft() {
        assert!(unseen_until_moving("BUZ1ARE8", 1));
        assert!(unseen_until_moving("buz1are8", 1));
        assert!(!unseen_until_moving("BUZ1ARE8", 2));
        assert!(unseen_until_moving("BIG1ARE2", 1), "big1's (Q25)");
        assert!(
            unseen_until_moving("mcc4are4", 1),
            "mcc4's and mcc7's (Q25)"
        );
        assert!(!unseen_until_moving("BIG1ARE2", 2));
        // The holds on the ground stay drawn: buz1's fighters on their
        // pads, mcc1's DropShip, med1's trucks.
        for (resource, key) in [
            ("BUZ1ARE3", 2),
            ("BUZ1ARE7", 2),
            ("MCC1ARE6", 1),
            ("MED1ARE2", 1),
        ] {
            assert!(!unseen_until_moving(resource, key), "{resource} #{key}");
        }
    }
}
