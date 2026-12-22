//! Where an actor stands: group placement and formation slots.
//!
//! An actor is never placed on its own. A **group** is placed at a point with a
//! heading, and every member takes its position from a **formation slot**
//! expressed in the frame of one designated member, the group's **formation
//! anchor**. That is why an authored spawn record has no coordinate in it.
//!
//! See `docs/behavior/group-placement-and-formations.md` for the recovery, and
//! `docs/formats/bwd-formation-tables.md` for the record the template comes from.
//!
//! This module owns the rules and the caller owns the world, the same division
//! the other kernels keep. Nothing here reads a group table, allocates an actor,
//! or resolves a marker; the caller supplies a placement and a slot and gets a
//! placement back.

use mercs_maths::Maths;

/// Slots in a formation template, and members in a group's member array. The two
/// are the same width, which is what lets a template address a full group.
pub const FORMATION_SLOTS: usize = 8;

/// Runtime group records. An authored group index at or above this is replaced
/// with zero rather than rejected.
pub const GROUP_CAPACITY: usize = 16;

/// The slot the group's leader is given, and the member-array index it is written
/// at.
///
/// It is a literal in the original, not a computed position, which is why an
/// ordinary member appended at index 4 would collide with it. No shipped roster
/// is large enough to.
pub const LEADER_SLOT: usize = 4;

/// The raw actor classes that can take the leader slot.
///
/// The test is membership in this pair and not a range, so a class between them
/// is an ordinary member.
pub const LEADER_ELIGIBLE_CLASSES: [i32; 2] = [2, 8];

/// The divisor the loader applies to an authored `16.16` heading.
pub const HEADING_FIXED_POINT_DIVISOR: f32 = 65_536.0;

/// One slot of a formation, in the anchor's frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SlotOffset {
    /// World units along X, relative to the anchor.
    pub offset_x: f32,
    /// World units along Z, relative to the anchor.
    pub offset_z: f32,
    /// Degrees. **Absolute**, not relative to the anchor's heading — the original
    /// writes it straight into the member's Y rotation while rotating the
    /// member's *position* by the anchor's matrix. Reproducing only the intuitive
    /// half would turn a formation's positions without turning the Mechs standing
    /// in them.
    pub heading_degrees: f32,
}

impl SlotOffset {
    /// Builds a slot from the three authored integers, applying the heading's
    /// `16.16` divisor and nothing else.
    pub fn from_authored(offset_x: i32, offset_z: i32, heading_16_16: i32) -> Self {
        Self {
            offset_x: offset_x as f32,
            offset_z: offset_z as f32,
            heading_degrees: heading_16_16 as f32 / HEADING_FIXED_POINT_DIVISOR,
        }
    }
}

/// A group's mutable copy of a formation template.
///
/// The runtime copies a template into per-group storage and then modifies that
/// copy; the template table itself is never touched. Modelling the copy is the
/// point of this type, because [`FormationTemplate::rebase_onto`] is destructive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FormationTemplate {
    pub slots: [SlotOffset; FORMATION_SLOTS],
    /// How many slots the authored record actually declared. Slots past this are
    /// zero, exactly as the runtime storage leaves them.
    pub authored_slots: usize,
}

impl FormationTemplate {
    /// Copies up to [`FORMATION_SLOTS`] authored slots into a group's storage.
    ///
    /// Extra slots are dropped rather than rejected here, because the record
    /// reader already refuses a chunk that declares more than the loader accepts;
    /// this is the runtime side and takes what it is given.
    pub fn from_slots(slots: &[SlotOffset]) -> Self {
        let authored_slots = slots.len().min(FORMATION_SLOTS);
        let mut copied = [SlotOffset::default(); FORMATION_SLOTS];
        copied[..authored_slots].copy_from_slice(&slots[..authored_slots]);
        Self {
            slots: copied,
            authored_slots,
        }
    }

    /// Rebases the formation so the given slot sits at the origin.
    ///
    /// Marking a group's anchor does this: it takes the anchor's own slot offsets
    /// and subtracts them from **all eight** slots, including the slots past the
    /// authored count. Afterwards the anchor's offset is exactly `(0, 0)` and
    /// every other slot is relative to it.
    ///
    /// The operation is a **uniform translation** of all eight offsets, so it
    /// composes additively: rebasing onto a second slot rebases the already-rebased
    /// copy onto the new anchor, and rebasing back onto the first restores the
    /// authored offsets exactly. Rebasing twice onto the same slot is a no-op.
    /// Headings are untouched.
    ///
    /// That it is reversible was established by a test that failed a claim to the
    /// contrary. It matters, because it means re-anchoring a group cannot
    /// accumulate error, and the group's copy is therefore only as fragile as the
    /// order the rebases happen in.
    ///
    /// An out-of-range slot leaves the template alone, matching the runtime's
    /// bound on the slot it reads.
    pub fn rebase_onto(&mut self, anchor_slot: usize) {
        if anchor_slot >= FORMATION_SLOTS {
            return;
        }
        let base_x = self.slots[anchor_slot].offset_x;
        let base_z = self.slots[anchor_slot].offset_z;
        for slot in &mut self.slots {
            slot.offset_x -= base_x;
            slot.offset_z -= base_z;
        }
    }
}

/// Where a group has been put, and therefore where its anchor stands.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GroupPlacement {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading_degrees: f32,
}

impl GroupPlacement {
    /// The placement a group gets when its objective binds no navigation marker.
    ///
    /// The original initialises the coordinates to zero and calls the placement
    /// path **unconditionally**, overwriting them only when it finds a marker, so
    /// this is a reachable state rather than a defensive default. Its caller
    /// discards the "found a marker" answer.
    pub const ORIGIN: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        heading_degrees: 0.0,
    };
}

/// Where one actor stands after its group was placed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MemberPlacement {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading_degrees: f32,
}

/// The placement of the group's anchor: the group's own, verbatim.
///
/// The anchor is not exempt from the sweep that places members — it is simply the
/// one member whose slot is not consulted, because its stored placement was just
/// written.
pub fn classic_anchor_placement(group: GroupPlacement) -> MemberPlacement {
    MemberPlacement {
        x: group.x,
        y: group.y,
        z: group.z,
        heading_degrees: group.heading_degrees,
    }
}

/// The placement of a non-anchor member.
///
/// The offset `(offset_x, 0, offset_z)` is transformed by the anchor's world
/// matrix, which is a Y rotation by the group's heading with the group's position
/// as its translation. Read from the rotation builder, that matrix gives
///
/// ```text
/// x' = x·cos θ + z·sin θ
/// z' = −x·sin θ + z·cos θ
/// ```
///
/// Two things the arithmetic does that a reimplementation would not choose:
///
/// - **Y comes from the group, not from the transform.** The transform produces a
///   Y and the original discards it, writing the group's Y for every member. The
///   formation is strictly planar.
/// - **The heading is the slot's, uncomposed.** The member's position turns with
///   the anchor and its facing does not.
pub fn classic_member_placement(group: GroupPlacement, slot: SlotOffset) -> MemberPlacement {
    let theta = group.heading_degrees.to_radians();
    let (sin, cos) = theta.sine_cosine();
    MemberPlacement {
        x: slot.offset_x * cos + slot.offset_z * sin + group.x,
        y: group.y,
        z: -slot.offset_x * sin + slot.offset_z * cos + group.z,
        heading_degrees: slot.heading_degrees,
    }
}

/// **Which frame a formation slot is turned in** (wave 5's R14, `RULE`
/// version 64, a placeholder; both presets the scene's).
///
/// Both builds have one frame: the archive's. The world, the markers and
/// the formation templates are all read in it, and
/// [`classic_member_placement`] turns a slot in it (16-bit `0x1002A57C`
/// through `0x10031730` with the rotation `0x10031EC9` builds; 8-bit
/// `0x1001E0E0` through `0x10023A20` with `0x100240B0`'s). This project
/// assembles the world in a frame mirrored in `Z` and has taken the markers
/// into it since 2026-09-12 (`3383afee`), a position's `Z` negated and a
/// heading `h` turned to `180 - h`; the slot has to go into that frame too,
/// or every member stands mirrored across its group's facing and faces its
/// slot heading as the archive's frame reads it. The caller converts the
/// slot (`mercs_assets::instantiate::slot_in_scene_frame`); the recovered
/// arithmetic is the same in either frame and is not touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FormationFrame {
    /// The slot taken into the scene's frame with its group's marker: every
    /// member at its authored side, facing its authored heading, where both
    /// builds put it.
    #[default]
    Scene,
    /// The slot as the archive's frame reads it, turned by a heading in the
    /// scene's: the misread from `3383afee` to `RULE` version 64, every
    /// recording made before it and `MERCS_FORMATION_FRAME=before`.
    Unconverted,
}

/// What slot a spawn joining a group is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotAssignment {
    /// The group's leader, written at [`LEADER_SLOT`] in both the slot and the
    /// member array.
    Leader,
    /// An ordinary member, appended at the group's current member count.
    Member(usize),
    /// The slot bound rejected the assignment and the actor keeps whatever slot
    /// it already had. The original's guard is silent; this is not.
    Refused,
}

/// The slot a spawn takes as it joins a group.
///
/// The leader branch needs all three of its conditions: the actor's class is one
/// of [`LEADER_ELIGIBLE_CLASSES`], the group is the player's, and the group has no
/// leader yet. Otherwise the actor is appended, which is why the ordinary members
/// of a roster fill slots from zero and the player's Mech sits at slot 4.
pub fn classic_slot_for_spawn(
    actor_class: i32,
    is_player_group: bool,
    group_has_leader: bool,
    member_count: usize,
) -> SlotAssignment {
    if LEADER_ELIGIBLE_CLASSES.contains(&actor_class) && is_player_group && !group_has_leader {
        return SlotAssignment::Leader;
    }
    if member_count >= FORMATION_SLOTS {
        return SlotAssignment::Refused;
    }
    SlotAssignment::Member(member_count)
}

/// A group member the re-slot pass considers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReslotMember {
    pub actor_index: usize,
    /// The runtime actor's kind word. Only kind `1` is re-slotted.
    pub actor_kind: i32,
    /// The actor's contact flag word. Bits `0x02` and `0x04` exclude it.
    pub flags: u16,
}

/// Flag bits that exclude a member from the re-slot pass.
pub const RESLOT_EXCLUDED_FLAGS: u16 = 0x0006;

impl ReslotMember {
    /// Whether the re-slot pass counts this member.
    pub fn is_countable(&self) -> bool {
        self.actor_kind == 1 && self.flags & RESLOT_EXCLUDED_FLAGS == 0
    }
}

/// Recomputes a group's slots from its current membership.
///
/// The anchor takes slot `0`, every other countable member takes `1`, `2`, `3`…
/// in member order, and then the leader's slot — if the group has one — is
/// **overwritten with [`LEADER_SLOT`]**. The overwrite is last and unconditional,
/// so a leader that the sequential pass had already given a different slot loses
/// it, and the slot it vacates is not reused.
///
/// Returns one `(actor_index, slot)` pair per member the pass touched, in member
/// order, so a caller can see which members were skipped by their absence.
pub fn classic_reslot(
    members: &[ReslotMember],
    anchor_actor_index: usize,
    leader_actor_index: Option<usize>,
) -> Vec<(usize, usize)> {
    let mut assigned = Vec::with_capacity(members.len());
    let mut next = 1;
    for member in members {
        if !member.is_countable() {
            continue;
        }
        if member.actor_index == anchor_actor_index {
            assigned.push((member.actor_index, 0));
        } else {
            assigned.push((member.actor_index, next));
            next += 1;
        }
    }
    if let Some(leader) = leader_actor_index {
        for entry in &mut assigned {
            if entry.0 == leader {
                entry.1 = LEADER_SLOT;
            }
        }
    }
    assigned
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template() -> FormationTemplate {
        FormationTemplate::from_slots(&[
            SlotOffset::from_authored(0, 0, 0),
            SlotOffset::from_authored(-200, -100, 90 * 65_536),
            SlotOffset::from_authored(200, -100, 0),
        ])
    }

    #[test]
    fn an_authored_heading_is_divided_by_the_fixed_point_scale() {
        let slot = SlotOffset::from_authored(1_500, -2_500, 122 * 65_536);
        assert_eq!(slot.offset_x, 1_500.0);
        assert_eq!(slot.offset_z, -2_500.0);
        assert_eq!(slot.heading_degrees, 122.0);
    }

    /// The offsets are world units and take no divisor. A reader that applied the
    /// heading's scale to them would put a whole formation inside one Mech.
    #[test]
    fn the_offsets_take_no_fixed_point_divisor() {
        let slot = SlotOffset::from_authored(65_536, 0, 0);
        assert_eq!(slot.offset_x, 65_536.0);
    }

    #[test]
    fn rebasing_puts_the_anchor_slot_at_the_origin() {
        let mut formation = template();
        formation.rebase_onto(1);
        assert_eq!(formation.slots[1].offset_x, 0.0);
        assert_eq!(formation.slots[1].offset_z, 0.0);
        assert_eq!(formation.slots[0].offset_x, 200.0);
        assert_eq!(formation.slots[0].offset_z, 100.0);
        assert_eq!(formation.slots[2].offset_x, 400.0);
        assert_eq!(formation.slots[2].offset_z, 0.0);
    }

    /// The rebase leaves headings alone. Only the offsets move.
    #[test]
    fn rebasing_does_not_touch_headings() {
        let mut formation = template();
        formation.rebase_onto(1);
        assert_eq!(formation.slots[1].heading_degrees, 90.0);
        assert_eq!(formation.slots[0].heading_degrees, 0.0);
    }

    /// The rebase is a uniform translation, so it composes additively and
    /// re-anchoring back restores the authored offsets exactly.
    ///
    /// This test exists because the specification once claimed the opposite. The
    /// claim was an invention and the arithmetic refuted it.
    #[test]
    fn rebasing_is_a_translation_and_rebasing_back_restores_the_template() {
        let authored = template();
        let mut formation = authored;
        formation.rebase_onto(1);
        formation.rebase_onto(0);
        assert_eq!(formation, authored);
    }

    /// Rebasing onto the same slot twice subtracts zero the second time.
    #[test]
    fn rebasing_twice_onto_the_same_slot_changes_nothing() {
        let mut once = template();
        once.rebase_onto(2);
        let mut twice = once;
        twice.rebase_onto(2);
        assert_eq!(twice, once);
    }

    #[test]
    fn an_out_of_range_anchor_slot_leaves_the_formation_alone() {
        let authored = template();
        let mut formation = authored;
        formation.rebase_onto(FORMATION_SLOTS);
        assert_eq!(formation, authored);
    }

    /// **Where a member stands for a group and a slot offset.** A row is (its
    /// name, the group, the slot's authored offset, then what the row checks as
    /// (the value, its tolerance; a tolerance of zero is an exact match): the
    /// placement's x, z, y and heading; `None` where the row does not say).
    ///
    /// - A group placed facing zero puts a member exactly at its offset.
    /// - **The sign convention**, read from the rotation builder: at 90 degrees
    ///   an offset along +X lands along −Z. Getting it backwards mirrors every
    ///   formation in the game while still looking plausible, which is the same
    ///   hazard chirality has.
    /// - Rotation happens about the anchor and the anchor's position is added
    ///   afterwards, so a turned group does not drag its members around the
    ///   world origin.
    /// - **The recovered asymmetry**: the position turns with the group and the
    ///   facing does not.
    #[test]
    fn a_member_stands_where_the_groups_turn_and_its_slot_put_it() {
        let exact = |want: f32| Some((want, 0.0_f32));
        for (row, group, slot, x, z, y, heading) in [
            (
                "a_member_of_an_unturned_group_sits_at_its_offset",
                GroupPlacement {
                    x: 1_000.0,
                    y: 50.0,
                    z: -2_000.0,
                    heading_degrees: 0.0,
                },
                SlotOffset::from_authored(-200, -100, 0),
                exact(800.0),
                exact(-2_100.0),
                Some(50.0),
                None,
            ),
            (
                "a_quarter_turn_takes_positive_x_to_negative_z",
                GroupPlacement {
                    heading_degrees: 90.0,
                    ..GroupPlacement::ORIGIN
                },
                SlotOffset::from_authored(100, 0, 0),
                Some((0.0, 1e-4)),
                Some((-100.0, 1e-3)),
                None,
                None,
            ),
            (
                "the_turn_is_about_the_anchor_and_not_the_world_origin",
                GroupPlacement {
                    x: 10_000.0,
                    y: 0.0,
                    z: 10_000.0,
                    heading_degrees: 180.0,
                },
                SlotOffset::from_authored(0, 500, 0),
                Some((10_000.0, 1e-2)),
                Some((9_500.0, 1e-2)),
                None,
                None,
            ),
            (
                "a_members_heading_is_its_slots_and_not_composed_with_the_groups",
                GroupPlacement {
                    heading_degrees: 90.0,
                    ..GroupPlacement::ORIGIN
                },
                SlotOffset::from_authored(0, 0, 45 * 65_536),
                None,
                None,
                None,
                Some(45.0),
            ),
        ] {
            let placement = classic_member_placement(group, slot);
            for (axis, got, want) in [
                ("x", placement.x, x),
                ("z", placement.z, z),
                (
                    "heading",
                    placement.heading_degrees,
                    heading.map(|h| (h, 0.0)),
                ),
            ] {
                if let Some((want, tolerance)) = want {
                    let held = if tolerance == 0.0 {
                        got == want
                    } else {
                        (got - want).abs() < tolerance
                    };
                    assert!(held, "{row}: {axis} was {got}, not {want}");
                }
            }
            if let Some(y) = y {
                assert_eq!(placement.y, y, "{row}: y");
            }
        }
    }

    /// Every member is given the group's Y. The transform's own Y is discarded,
    /// so a formation stays planar however the group is turned.
    #[test]
    fn every_member_takes_the_groups_height() {
        let group = GroupPlacement {
            y: 1_234.0,
            heading_degrees: 37.0,
            ..GroupPlacement::ORIGIN
        };
        for slot in template().slots {
            assert_eq!(classic_member_placement(group, slot).y, 1_234.0);
        }
        assert_eq!(classic_anchor_placement(group).y, 1_234.0);
    }

    #[test]
    fn the_anchor_takes_the_groups_placement_verbatim() {
        let group = GroupPlacement {
            x: 7.0,
            y: 8.0,
            z: 9.0,
            heading_degrees: 10.0,
        };
        let placement = classic_anchor_placement(group);
        assert_eq!(placement.x, 7.0);
        assert_eq!(placement.y, 8.0);
        assert_eq!(placement.z, 9.0);
        assert_eq!(placement.heading_degrees, 10.0);
    }

    #[test]
    fn the_leader_branch_needs_all_three_of_its_conditions() {
        assert_eq!(
            classic_slot_for_spawn(2, true, false, 0),
            SlotAssignment::Leader
        );
        assert_eq!(
            classic_slot_for_spawn(2, true, true, 3),
            SlotAssignment::Member(3),
            "a group that already has a leader appends"
        );
        assert_eq!(
            classic_slot_for_spawn(2, false, false, 1),
            SlotAssignment::Member(1),
            "a leader-eligible class outside the player's group appends"
        );
        assert_eq!(
            classic_slot_for_spawn(1, true, false, 2),
            SlotAssignment::Member(2),
            "an ineligible class appends even in the player's group"
        );
    }

    /// The eligible classes are a pair and not a range. Class 4 sits between them
    /// and is an ordinary member.
    #[test]
    fn leader_eligibility_is_membership_and_not_a_range() {
        assert_eq!(
            classic_slot_for_spawn(8, true, false, 0),
            SlotAssignment::Leader
        );
        assert_eq!(
            classic_slot_for_spawn(4, true, false, 0),
            SlotAssignment::Member(0)
        );
    }

    #[test]
    fn a_ninth_member_is_refused_rather_than_wrapped() {
        assert_eq!(
            classic_slot_for_spawn(1, false, true, FORMATION_SLOTS),
            SlotAssignment::Refused
        );
    }

    /// The re-slot pass gives the anchor zero, numbers the rest in member order,
    /// and then overwrites the leader with four.
    #[test]
    fn the_reslot_pass_anchors_at_zero_and_forces_the_leader_to_four() {
        let members = [
            ReslotMember {
                actor_index: 10,
                actor_kind: 1,
                flags: 0,
            },
            ReslotMember {
                actor_index: 11,
                actor_kind: 1,
                flags: 0,
            },
            ReslotMember {
                actor_index: 12,
                actor_kind: 1,
                flags: 0,
            },
        ];
        let assigned = classic_reslot(&members, 10, Some(12));
        assert_eq!(assigned, vec![(10, 0), (11, 1), (12, LEADER_SLOT)]);
    }

    /// The slot the leader vacates is not reused, so a group can have a gap.
    #[test]
    fn the_leader_overwrite_leaves_a_gap() {
        let members = [
            ReslotMember {
                actor_index: 1,
                actor_kind: 1,
                flags: 0,
            },
            ReslotMember {
                actor_index: 2,
                actor_kind: 1,
                flags: 0,
            },
        ];
        let assigned = classic_reslot(&members, 1, Some(2));
        assert_eq!(assigned, vec![(1, 0), (2, LEADER_SLOT)]);
        assert!(
            !assigned.iter().any(|(_, slot)| *slot == 1),
            "slot one is left empty rather than reassigned"
        );
    }

    #[test]
    fn the_reslot_pass_skips_the_wrong_kind_and_the_excluded_flags() {
        let members = [
            ReslotMember {
                actor_index: 1,
                actor_kind: 1,
                flags: 0,
            },
            ReslotMember {
                actor_index: 2,
                actor_kind: 5,
                flags: 0,
            },
            ReslotMember {
                actor_index: 3,
                actor_kind: 1,
                flags: 0x0002,
            },
            ReslotMember {
                actor_index: 4,
                actor_kind: 1,
                flags: 0x0004,
            },
            ReslotMember {
                actor_index: 5,
                actor_kind: 1,
                flags: 0x0010,
            },
        ];
        let assigned = classic_reslot(&members, 1, None);
        assert_eq!(
            assigned,
            vec![(1, 0), (5, 1)],
            "only kind one with neither excluded bit is counted"
        );
    }
}
