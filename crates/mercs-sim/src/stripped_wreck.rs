//! **A wreck with nothing left on it stops no shot** (both presets, `RULE`
//! version 117, ADR 0238; the owner's checklist of 2026-12-06, of
//! `rec1scn1`: "it seems the hitbox of a destroyed mech can still be present
//! and block shots aimed at a mech behind the position of the destroyed
//! mech, despite it being long gone", and "Yes, classic too for the
//! destroyed mech's hit volume").
//!
//! **The fault.** A shot, the reticle's ray and the AI's line test meet a
//! placed actor by one box: its intact first-detail chassis bounds
//! (`ActorVolume`), pitched with the body. A destroyed Mech throws its parts
//! off in stages as its sections go; once every node of its scatter list is
//! thrown the client draws nothing of it (its parts fly as thrown parts, each
//! a target of its own), but the box stayed a target until the mission
//! ended, or until another actor ran into the wreck and scattered it. In his
//! flight nine Mechs died and none was scattered; 70 of his shots stopped on
//! a wreck with nothing left on it, 63 of them on the whitwort's box 20 to
//! 34 s after its death, with a live Commando 16 m behind it on the line.
//!
//! **The departure, both columns.** Under [`StrippedWreck::NoTarget`] a
//! destroyed actor whose scatter list is not empty and **wholly thrown**
//! ([`wholly_thrown`]) is no target: `MissionRuntime::actor_target` gives
//! none for it, as it already did for a scattered wreck. So every reader of
//! the target list passes it: shots and beams, the aim ray and its
//! convergence, the AI's line test, the net's hit views, the HUD's
//! incoming-missile sphere. **What stays**: the movers' collision with the
//! wreck (it still blocks and scatters when run into), the splash, the AI's
//! avoidance (`ActorObstacles` builds its own box), and a wreck with a node
//! still on it keeps its whole box. Every recording made before 117 keeps
//! the box ([`StrippedWreck::WholeBox`], the runtime's default).

use crate::mission_runtime::PartThrow;

/// Whether a destroyed actor stripped of every node is a target (`RULE`
/// version 117).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StrippedWreck {
    /// The whole intact chassis box stays a target until the wreck is
    /// scattered: every recording made before `RULE` version 117, and the
    /// runtime's default (harnesses, the soak).
    #[default]
    WholeBox,
    /// The departure: a destroyed actor whose scatter list is wholly thrown
    /// is no target. Both columns'.
    NoTarget,
}

/// **Whether every node a scatter list names has been thrown**: `false` for
/// an empty list (a runtime the client never told, the soak, a model with
/// no flying node), which keeps its box.
#[must_use]
pub fn wholly_thrown(list: &[PartThrow], gone: &std::collections::BTreeSet<i32>) -> bool {
    !list.is_empty() && list.iter().all(|throw| gone.contains(&throw.node))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::Vector3;

    fn node(node: i32) -> PartThrow {
        PartThrow {
            node,
            part: Some(0),
            section: 2,
            offset: Vector3::default(),
            radius: 10.0,
            half_extents: Vector3::default(),
            turns_with_torso: false,
            tilts_with_mount: false,
        }
    }

    #[test]
    fn a_list_is_wholly_thrown_only_when_every_node_is_gone() {
        let list = [node(3), node(5), node(8)];
        let mut gone = std::collections::BTreeSet::new();
        assert!(!wholly_thrown(&list, &gone));
        gone.extend([3, 5]);
        assert!(!wholly_thrown(&list, &gone), "one node still on");
        gone.insert(8);
        assert!(wholly_thrown(&list, &gone));
        gone.insert(40);
        assert!(wholly_thrown(&list, &gone), "a node off another list");
        assert!(!wholly_thrown(&[], &gone), "an empty list keeps its box");
    }

    #[test]
    fn the_default_is_the_whole_box() {
        assert_eq!(StrippedWreck::default(), StrippedWreck::WholeBox);
    }
}
