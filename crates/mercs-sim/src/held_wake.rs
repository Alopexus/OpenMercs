//! **lut4's ravine group wakes when it sees the player** (wave 5, stage 12's
//! R16, `RULE` version 67, a placeholder; the owner's note under stage 11's
//! Q15: "The powered down mechs in front of the player in the ravine (two
//! hellbringers and a timberwolf) remain shutdown even when the player is
//! very close to them. A failed recovery? They should probably be powered up
//! and engaging the player long before they can be attacked by the player I
//! should think.", and in the session: "Yes, I'm quite sure that they
//! should.").
//!
//! **What both builds do.** A group the mission table parks powered down
//! holds one of two record kinds, and the record change gives each its own
//! state (16-bit `0x1000BAFE`-`0x1000BB2D`, 8-bit `0x10007FC1`-`0x10007FF2`):
//! `0x400` enters state 10, *shutdown*, and `0x800` (like the bootstrap's
//! `0x10`) state 11, *dead*. Both entries set the dormant bit and take the
//! reactor down (16-bit `0x1000A79B`, the dead arm `0x1000A78E` falling
//! into it; 8-bit `0x10007130`-`0x1000713D`), and both kinds are timers that
//! succeed on their deadline alone. What differs is the one rule each state
//! carries in `DEFLT`, the table every actor holds underneath its order
//! (byte-identical in both archives): state 10's is a reactive-nearest
//! sighting of a hostile actor inside the actor's own `-1` range (`GPS`
//! slot 2, 16-bit `0x10009BB5`, 8-bit `0x1000687B`) forwarded to the group's
//! leader, who sends one actor at a time to `target` (16-bit `0x1000C0C2`),
//! and its exit wakes it (16-bit `0x1000A5EE`, 8-bit `0x10007010`); state
//! 11's is the always-false condition. So a `0x400` group wakes when an
//! enemy comes within its range, and a `0x800` group only when its record
//! changes or when something attacking it sets off the reactive acquisition
//! (16-bit `0x10008A55` with `0x1000A058`, 8-bit `0x100057D0` with
//! `0x10006BE0`).
//!
//! **lut4scn1 authors `0x800`.** Its group 1 (`lut4ens1`: a Timber Wolf and
//! two Hellbringers, in the ravine 600 m west of the player's start) holds
//! record 2, kind `0x800` with a 100-second deadline, before record 1, the
//! order to destroy the player. In both builds it sleeps for 100 seconds
//! however close the player comes, unless he shoots it first. The archive's
//! other 169 powered-down holds are `0x400` and wake on sight.
//!
//! **The owner's "Yes" (R16r)** to "should lut4's other two dormant groups
//! and lut2's and lut5's timed holds wake on sight too?" adds them: lut4's
//! group 2 (a Storm Crow and a Mad Dog) and group 3 (a Warhawk and two
//! Cauldron-Borns), which both builds release only on the player's own
//! records 1 and 2, and lut2scn1's and lut5scn1's groups 3, 4 and 5, each
//! an `0x800` hold its 90, 160 or 210 seconds release.
//!
//! [`HeldWake::Sighted`] (both presets' column) holds each group
//! [`HOLDS`] names as `0x400` instead: the same timer and the same order
//! after it, and the authors' own sighting at the actors' own range (400 m
//! for lut4's three, 500 m or 400 m for the others) in front of it. Every
//! other `0x800` hold stays as authored. [`HeldWake::Authored`] keeps the table
//! as both builds read it: every recording made before version 67 and
//! `MERCS_HELD_WAKE=authored`.

use crate::mission::{MissionState, Reference, kind};

/// **How a group the table holds powered down wakes.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeldWake {
    /// The tables as authored: both builds, and this project before `RULE`
    /// version 67.
    Authored,
    /// Every hold [`HOLDS`] names wakes on sight, as a `0x400` hold does.
    #[default]
    Sighted,
}

/// One hold: the scene, the group and record, and the kind it is authored
/// as, so a table that does not match is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hold {
    pub scene: &'static str,
    pub group: u8,
    pub record: u8,
    pub kind_mask: u32,
}

/// **The holds that wake on sight**, each its group's record 2, authored
/// `0x800`: lut4scn1's ravine group (R16), lut4's other two dormant groups,
/// and lut2scn1's and lut5scn1's three timed holds each (R16r).
pub const HOLDS: [Hold; 9] = [
    // lut4scn1's ravine group: a Timber Wolf and two Hellbringers, 400 m,
    // released at 100 s.
    hold("lut4scn1", 1),
    // lut4scn1's group 2 (a Storm Crow and a Mad Dog, 500 m) and group 3 (a
    // Warhawk, 500 m, and two Cauldron-Borns, 400 m), released by the
    // player's records 1 and 2.
    hold("lut4scn1", 2),
    hold("lut4scn1", 3),
    // lut2scn1's and lut5scn1's timed holds, each 500 m: group 3 (lut2 a
    // Storm Crow and a Timber Wolf, lut5 a Storm Crow; 90 s), group 4 (a
    // Linebacker, 160 s) and group 5 (a Warhawk, 210 s).
    hold("lut2scn1", 3),
    hold("lut2scn1", 4),
    hold("lut2scn1", 5),
    hold("lut5scn1", 3),
    hold("lut5scn1", 4),
    hold("lut5scn1", 5),
];

/// Group `group`'s record 2, authored `0x800`.
const fn hold(scene: &'static str, group: u8) -> Hold {
    Hold {
        scene,
        group,
        record: 2,
        kind_mask: kind::TIMED_ORDER_C,
    }
}

/// **Apply [`HOLDS`] to a built mission under `rule`**: the table's record
/// and the kind the runtime's order paths read
/// ([`MissionRuntime::kinds`](crate::mission_runtime::MissionRuntime::kinds)),
/// returning every record changed.
pub fn apply(
    runtime: &mut crate::mission_runtime::MissionRuntime,
    scene: &str,
    rule: HeldWake,
) -> Vec<Reference> {
    let changed = apply_to_table(&mut runtime.mission, scene, rule);
    for hold in &changed {
        let star = runtime
            .mission
            .spec
            .stars
            .iter()
            .position(|s| s.group_index == i32::from(hold.group));
        if let Some(kind) = star
            .and_then(|star| runtime.kinds.get_mut(star))
            .and_then(|kinds| kinds.get_mut(usize::from(hold.record)))
        {
            *kind = kind::TIMED_ORDER_B;
        }
    }
    changed
}

/// **Apply [`HOLDS`] to `scene`'s table under `rule`**, returning every
/// record changed. A record of another kind, or not in the table, is left
/// alone.
pub fn apply_to_table(mission: &mut MissionState, scene: &str, rule: HeldWake) -> Vec<Reference> {
    let mut changed = Vec::new();
    if rule == HeldWake::Authored {
        return changed;
    }
    for hold in HOLDS.iter().filter(|h| h.scene.eq_ignore_ascii_case(scene)) {
        let Some(star) = mission
            .spec
            .stars
            .iter_mut()
            .find(|s| s.group_index == i32::from(hold.group))
        else {
            continue;
        };
        let Some(objective) = star.objectives.get_mut(usize::from(hold.record)) else {
            continue;
        };
        if objective.kind_mask != hold.kind_mask {
            continue;
        }
        objective.kind_mask = kind::TIMED_ORDER_B;
        changed.push(Reference {
            group: hold.group,
            record: hold.record,
        });
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::{
        Dependency, DependencyMode, MissionSpec, ObjectiveSpec, Relation, Requirement, StarSpec,
    };

    fn record(kind_mask: u32, deadline_seconds: i32, after: Option<u8>) -> ObjectiveSpec {
        ObjectiveSpec {
            kind_mask,
            visible: true,
            dependency_mode: DependencyMode::Any,
            dependencies: after
                .map(|record| Dependency {
                    relation: Relation::Complete,
                    reference: Reference { group: 1, record },
                })
                .into_iter()
                .collect(),
            deadline_seconds,
            requirement: Requirement::Mandatory,
            control_target: None,
            actor_limit: 0,
            assignment_mode: 0,
        }
    }

    /// lut4's group 1 as authored: a bootstrap, the order to destroy the
    /// player after the hold, and the hold.
    fn lut4_like(hold_kind: u32) -> MissionState {
        MissionState::new(
            MissionSpec {
                stars: vec![
                    StarSpec {
                        group_index: 0,
                        deadline_seconds: -1,
                        objectives: vec![record(kind::BOOTSTRAP, -1, None)],
                    },
                    StarSpec {
                        group_index: 1,
                        deadline_seconds: -1,
                        objectives: vec![
                            record(kind::BOOTSTRAP, -1, None),
                            record(kind::ALL_TARGETS_PASS, -1, Some(2)),
                            record(hold_kind, 100, Some(0)),
                        ],
                    },
                ],
            },
            0,
        )
        .for_player_group(0)
    }

    /// Sighted: lut4's hold is a `0x400` with its deadline and its order
    /// after it; Authored, or another scene, or a hold already `0x400`: as
    /// the table has it.
    #[test]
    fn lut4s_ravine_hold_is_held_as_a_shutdown() {
        let mut mission = lut4_like(kind::TIMED_ORDER_C);
        let changed = apply_to_table(&mut mission, "LUT4SCN1", HeldWake::Sighted);
        assert_eq!(
            changed,
            vec![Reference {
                group: 1,
                record: 2
            }]
        );
        let hold = &mission.spec.stars[1].objectives[2];
        assert_eq!(hold.kind_mask, kind::TIMED_ORDER_B);
        assert_eq!(hold.deadline_seconds, 100);
        assert_eq!(
            mission.spec.stars[1].objectives[1].kind_mask,
            kind::ALL_TARGETS_PASS
        );

        for (scene, rule, authored) in [
            ("lut4scn1", HeldWake::Authored, kind::TIMED_ORDER_C),
            ("lut2scn1", HeldWake::Sighted, kind::TIMED_ORDER_C),
            ("lut4scn1", HeldWake::Sighted, kind::TIMED_ORDER_B),
        ] {
            let mut mission = lut4_like(authored);
            let changed = apply_to_table(&mut mission, scene, rule);
            if authored == kind::TIMED_ORDER_B {
                assert!(changed.is_empty(), "{scene} {rule:?}: already a shutdown");
            } else {
                assert!(changed.is_empty(), "{scene} {rule:?}");
            }
            assert_eq!(mission.spec.stars[1].objectives[2].kind_mask, authored);
        }
    }

    /// **The holds R16r adds** (the owner's "Yes"): with groups 1 to 5 each
    /// holding an `0x800` record 2, lut4 wakes groups 1, 2 and 3 on sight,
    /// lut2 and lut5 groups 3, 4 and 5, and any other scene none.
    #[test]
    fn lut4s_three_groups_and_lut2s_and_lut5s_timed_holds_are_named() {
        for (scene, groups) in [
            ("lut4scn1", vec![1, 2, 3]),
            ("lut2scn1", vec![3, 4, 5]),
            ("LUT5SCN1", vec![3, 4, 5]),
            ("wol1scn1", vec![]),
        ] {
            let mut mission = MissionState::new(
                MissionSpec {
                    stars: (0..=5)
                        .map(|group| StarSpec {
                            group_index: group,
                            deadline_seconds: -1,
                            objectives: vec![
                                record(kind::BOOTSTRAP, -1, None),
                                record(kind::ALL_TARGETS_PASS, -1, Some(2)),
                                record(kind::TIMED_ORDER_C, 90, Some(0)),
                            ],
                        })
                        .collect(),
                },
                0,
            )
            .for_player_group(0);
            let changed: Vec<u8> = apply_to_table(&mut mission, scene, HeldWake::Sighted)
                .iter()
                .map(|r| r.group)
                .collect();
            assert_eq!(changed, groups, "{scene}");
            for star in &mission.spec.stars {
                let woken = groups.iter().any(|&g| i32::from(g) == star.group_index);
                assert_eq!(
                    star.objectives[2].kind_mask,
                    if woken {
                        kind::TIMED_ORDER_B
                    } else {
                        kind::TIMED_ORDER_C
                    },
                    "{scene} group {}",
                    star.group_index
                );
            }
        }
    }

    /// Both kinds hold the group in a state that goes dormant and takes the
    /// reactor down, and both are released by the same record change: only
    /// state 10's sighting rule tells them apart.
    #[test]
    fn both_kinds_park_the_group_and_only_the_shutdown_sights() {
        use crate::ai::{AiState, classic_record_change_state, classic_state_entry_goes_dormant};
        let shutdown = classic_record_change_state(kind::TIMED_ORDER_B);
        let dead = classic_record_change_state(kind::TIMED_ORDER_C);
        assert_eq!(shutdown, AiState::Shutdown as i16);
        assert_eq!(dead, AiState::Dead as i16);
        assert!(classic_state_entry_goes_dormant(shutdown));
        assert!(classic_state_entry_goes_dormant(dead));
        for kind_mask in [kind::TIMED_ORDER_B, kind::TIMED_ORDER_C] {
            assert_ne!(kind_mask & kind::TIMED_ORDER_MASK, 0);
            assert_ne!(kind_mask & crate::ai::ASSIGNMENT_SUPPRESSING_KINDS, 0);
        }
    }
}
