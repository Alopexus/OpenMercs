//! Assembling a mission's groups from its authored records.
//!
//! This is the bridge the placement recovery made possible. A `GPS\0` spawn
//! record has no coordinate; what it has is a group, an anchor flag and a slot,
//! and a group is placed as a unit at a navigation marker with every member
//! deriving its position from a formation slot. See
//! `docs/behavior/group-placement-and-formations.md`.
//!
//! Two boundaries follow the pattern the rest of this crate keeps.
//!
//! - **Resolver-free.** The caller hands in the resources of a closure, in
//!   ingest order, already resolved. Nothing here opens a file or consults an
//!   archive, so the whole module is testable against synthetic resources.
//! - **The rules live in `mercs_sim::formation`.** This module decides *which*
//!   actor joins *which* group in *what* order; the arithmetic that turns a slot
//!   into a position is the kernel's.
//!
//! Ingest order is load-bearing and must not be reordered or de-duplicated:
//! actors take slots in creation order, and creation order is chunk order within
//! a resource and ingest order across resources.

use std::collections::BTreeMap;

use mercs_formats::bwd::{self, ActorSpawnRecord};
use mercs_formats::{formation as ftbl, star};
use mercs_sim::formation::{
    FormationFrame, FormationTemplate, GROUP_CAPACITY, GroupPlacement, LEADER_SLOT,
    MemberPlacement, SlotAssignment, SlotOffset, classic_anchor_placement,
    classic_member_placement, classic_slot_for_spawn,
};

use crate::instantiate;

/// One actor a roster authored, in creation order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssembledMember {
    /// Creation order across the whole closure. This is what orders slot
    /// assignment and what an actor handle's low byte would carry.
    pub actor_index: usize,
    /// The resource the spawn record came from, for reporting.
    pub resource: String,
    /// The spawn chunk's offset inside that resource.
    ///
    /// This is what joins a member to the objective-target registration the same
    /// chunk produced. The registrar reports the same offset, so the join is exact
    /// rather than a positional assumption about two walks agreeing.
    pub chunk_offset: u64,
    /// The group the actor joined, after the handler's clamp.
    pub group_index: u8,
    /// The formation slot the actor was given, or `None` when the assignment was
    /// refused because the group was already full.
    pub slot: Option<usize>,
    /// Whether this actor claimed the group's formation anchor.
    pub is_anchor: bool,
    /// Whether this actor took the leader branch.
    pub is_leader: bool,
    /// The chassis `BWD` resource the record names.
    pub chassis_resource: String,
    /// `+0x36`, copied into the runtime actor at `+0x110`: **the unit's
    /// display name** — *SJ Elemental*, *SJ Mad Cat*, *Hover Truck*. The
    /// target readout draws it and substitutes `Mech` when it is empty
    /// (`0x10065DCD`).
    pub label_a: String,
    /// `+0x4C`, copied into the runtime actor at `+0x126`: a second authored
    /// string, usually a pilot — *Star Commander Lane*, *MechWarrior Lania* —
    /// and **empty in 239 of the 469 shipped records**. The readout reads it
    /// on the tick a target changes (`0x10065B20`, beside the `0xF0` sound).
    pub label_b: String,
    /// The `MEK` configuration the record names. Authored, so no name-prefix
    /// heuristic is needed.
    pub configuration: String,
    /// `+0x0E`, verbatim. Zero selected this actor's group as the player's.
    pub role: u8,
    /// `+0x10` through `+0x1F`, the eight halfwords the spawn path turns into the
    /// actor's AI configuration — its firing modulus, its three sentinel-named
    /// ranges and its skill. Carried verbatim, because the substitutions and
    /// scales that give them meaning belong to the simulation and live in
    /// `mercs_sim::ai::AiConfiguration`.
    pub serialized_state: [i16; 8],
}

/// One of the sixteen runtime groups, as far as authored records determine it.
#[derive(Debug, Clone, PartialEq)]
pub struct AssembledGroup {
    pub index: u8,
    /// From `STAR +0x00`, and also the camouflage key. `None` when no `STAR`
    /// record covered this group index.
    pub team_identity: Option<u32>,
    /// From `STAR +0x04`.
    pub allegiance: Option<star::StarAllegiance>,
    /// The formation name the `STAR` record named, as stored.
    pub formation_name: Option<String>,
    /// The group's own copy of the resolved template, already rebased onto the
    /// anchor's slot.
    ///
    /// `None` when the name resolved to nothing. That is not an error: the
    /// original's lookup fails silently and leaves the group's storage as it was
    /// found, which stacks every member on the anchor. One shipped `STAR` record
    /// does exactly this.
    pub formation: Option<FormationTemplate>,
    /// **Which template it resolved to**, as an index into the runtime table.
    ///
    /// The original keeps exactly this at `0x1024F5D8 + group * 0x3C`, and it is
    /// what the Command Computer's *Current Form:* reads and what *Change
    /// Formation* writes. Kept beside the template because the index is a
    /// position in the load-order table and cannot be recovered from the
    /// template alone — two `FTBL` chunks may carry the same slots.
    pub formation_index: Option<usize>,
    /// Creation index of the anchor, if a record claimed it.
    pub anchor: Option<usize>,
    /// Creation index of the leader, if one took the branch.
    pub leader: Option<usize>,
    /// Members in join order. This is the array, not the count.
    pub members: Vec<usize>,
    /// The count the original increments, which is **not** the member array's
    /// length: the leader branch writes at a fixed index and does not increment
    /// it. Conflating the two gives the member after the player slot one, and is
    /// what makes a five-strong lance fit without colliding with the leader.
    pub appended_members: usize,
}

impl AssembledGroup {
    fn new(index: u8) -> Self {
        Self {
            index,
            team_identity: None,
            allegiance: None,
            formation_name: None,
            formation_index: None,
            formation: None,
            anchor: None,
            leader: None,
            members: Vec::new(),
            appended_members: 0,
        }
    }

    /// Whether this group can be placed meaningfully.
    ///
    /// A group with no anchor has nothing for its members to be relative to. The
    /// original selects one on demand in that case; this reports it instead,
    /// because a closure that authored none is a data question rather than a
    /// runtime one.
    #[must_use]
    pub fn is_placeable(&self) -> bool {
        self.anchor.is_some() && !self.members.is_empty()
    }
}

/// What assembling found that a caller should know about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupReport {
    /// Group indices a spawn authored out of range, which the handler replaces
    /// with zero.
    pub clamped_group_indices: Vec<u8>,
    /// Formation names a `STAR` named that no `FTBL` in the closure defines.
    pub unresolved_formations: Vec<String>,
    /// Groups with members and no anchor.
    pub groups_without_an_anchor: Vec<u8>,
    /// Spawns whose slot assignment was refused because the group was full.
    pub refused_slots: Vec<usize>,
    /// Groups whose member count would overwrite the leader's member-array entry.
    pub leader_slot_collisions: Vec<u8>,
    /// `FTBL` chunks beyond the runtime template table's capacity, which the
    /// original refuses while continuing the load.
    pub refused_templates: usize,
    /// Resources of the closure that failed to parse, by name.
    pub unreadable_resources: Vec<String>,
}

impl GroupReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.clamped_group_indices.is_empty()
            && self.unresolved_formations.is_empty()
            && self.groups_without_an_anchor.is_empty()
            && self.refused_slots.is_empty()
            && self.leader_slot_collisions.is_empty()
            && self.refused_templates == 0
            && self.unreadable_resources.is_empty()
    }
}

/// A mission's groups and their members.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupAssembly {
    /// The sixteen runtime groups. A group no record touched is still present, so
    /// an index is always meaningful.
    pub groups: Vec<AssembledGroup>,
    /// Every actor, in creation order.
    pub members: Vec<AssembledMember>,
    /// Which group a `GPS\0` record selected as the player's, if any.
    pub player_group: Option<u8>,
    /// Formation templates the closure defined, in load order. Retained because
    /// resolution takes the **first** case-folded match and a later duplicate is
    /// shadowed rather than merged.
    pub templates: Vec<ftbl::FormationTable>,
    pub report: GroupReport,
    /// **Which frame a slot is turned in** ([`FormationFrame`]; wave 5's
    /// R14, `RULE` version 64, a placeholder): the scene's, with its marker,
    /// unless a caller asks for the misread before version 64.
    pub formation_frame: FormationFrame,
    /// **Where `lut1scn1`'s Boom groups stand**
    /// ([`mercs_sim::trap_markers::TrapMarkers`]; `RULE` version 146): at
    /// their own markers, both Windows releases' placement, unless a caller
    /// asks for the DOS release's, on the bait, with its nukes' sweep alone
    /// (the columns') or the whole effect.
    pub trap_markers: mercs_sim::trap_markers::TrapMarkers,
    /// **Where `sol1scn1`'s three champions start**
    /// ([`mercs_sim::arena_starts::ArenaStarts`]; `RULE` version 154): at the
    /// archive's own markers unless a caller asks for the DOS release's, in
    /// the arena's caves (the columns').
    pub arena_starts: mercs_sim::arena_starts::ArenaStarts,
}

/// A non-anchor member's placement from its slot: the slot taken into the
/// scene's frame with its marker ([`instantiate::slot_in_scene_frame`])
/// under [`FormationFrame::Scene`], or as the archive's frame reads it
/// under [`FormationFrame::Unconverted`], then the recovered arithmetic.
fn member_placement(
    frame: FormationFrame,
    placement: GroupPlacement,
    slot: SlotOffset,
) -> MemberPlacement {
    let slot = match frame {
        FormationFrame::Scene => instantiate::slot_in_scene_frame(slot),
        FormationFrame::Unconverted => slot,
    };
    classic_member_placement(placement, slot)
}

impl GroupAssembly {
    /// **Puts a Clan Jenner on the chassis `rule` gives it** (`RULE` version
    /// 155, [`mercs_sim::clan_jenner`]): the model, the hit shapes, the gait
    /// and every name that goes by the chassis follow it, the configuration
    /// and the labels stay. A caller that does not ask keeps the archive's.
    pub fn set_clan_jenner(&mut self, rule: mercs_sim::clan_jenner::ClanJenner) {
        for member in &mut self.members {
            if let Some(chassis) = mercs_sim::clan_jenner::chassis(
                rule,
                &member.chassis_resource,
                &member.configuration,
            ) {
                chassis.clone_into(&mut member.chassis_resource);
            }
        }
    }

    /// Where every member of one group stands once the group is placed.
    ///
    /// Returns `(actor_index, placement)` in member order. The anchor takes the
    /// group's placement verbatim and every other member takes its slot offset
    /// through the group's heading; a member with no slot, or a group with no
    /// formation, falls back to the anchor's own placement, which is what the
    /// original's untouched storage produces.
    #[must_use]
    pub fn place(
        &self,
        group_index: u8,
        placement: GroupPlacement,
    ) -> Vec<(usize, MemberPlacement)> {
        let Some(group) = self.groups.get(usize::from(group_index)) else {
            return Vec::new();
        };
        let anchor = group.anchor;
        group
            .members
            .iter()
            .map(|actor_index| {
                let member = &self.members[*actor_index];
                if Some(*actor_index) == anchor {
                    return (*actor_index, classic_anchor_placement(placement));
                }
                let offset = group
                    .formation
                    .as_ref()
                    .zip(member.slot)
                    .map(|(formation, slot)| formation.slots[slot]);
                match offset {
                    Some(offset) => (
                        *actor_index,
                        member_placement(self.formation_frame, placement, offset),
                    ),
                    None => (*actor_index, classic_anchor_placement(placement)),
                }
            })
            .collect()
    }

    /// The state a group's placement leaves behind for a spawn that joins it
    /// later: where the group was put, its rebased formation, and how many
    /// members it has appended. See [`JoiningFormation`].
    #[must_use]
    pub fn joining(&self, group_index: u8, placement: GroupPlacement) -> Option<JoiningFormation> {
        let group = self.groups.get(usize::from(group_index))?;
        Some(JoiningFormation {
            placement,
            formation: group.formation,
            appended_members: group.appended_members,
            has_leader: group.leader.is_some(),
            formation_frame: self.formation_frame,
        })
    }
}

/// **A placed group, as a member that joins after the authored ones sees it.**
///
/// The campaign's lance is this case. The shell writes the player and up to
/// two wingmen as `GPS\0` records into the player's group (`0x10052540`:
/// group byte zero, the anchor flag on lance slot 0 only), in a `userstar`
/// resource that stands in for the archive's own. The archive's `userstar`
/// is the player's whole group in 104 of the 108 scenes, so the wingmen are
/// appended after the player and take the next formation slots, and the group
/// places them through its template like any other member.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JoiningFormation {
    pub placement: GroupPlacement,
    /// The group's rebased copy; `None` stacks a joiner on the anchor, as it
    /// stacks an authored member.
    pub formation: Option<FormationTemplate>,
    pub appended_members: usize,
    pub has_leader: bool,
    /// The frame its slots are turned in, as its group's.
    pub formation_frame: FormationFrame,
}

impl JoiningFormation {
    /// The slot and placement of the `nth` Mech to join, counting from zero,
    /// or `None` when the handler's slot bound refuses it.
    ///
    /// A Mech is actor class 1 and never takes the leader branch, so it is
    /// appended at the member count, and a joiner's position is what
    /// [`GroupAssembly::place`] gives an authored member in that slot.
    #[must_use]
    pub fn seat(&self, nth: usize) -> Option<(usize, MemberPlacement)> {
        const MECH_CLASS: i32 = 1;
        let SlotAssignment::Member(slot) = classic_slot_for_spawn(
            MECH_CLASS,
            true,
            self.has_leader,
            self.appended_members + nth,
        ) else {
            return None;
        };
        Some((slot, self.placed(slot)))
    }

    /// **The leader's slot and its placement**, which the handler gives the
    /// first aircraft to join the player's group (`0x100734E6`), whatever the
    /// count of Mechs in it: the hired aerotech's (`RULE` 149), 2 km behind
    /// the anchor in every standard formation. `None` where the group already
    /// has a leader.
    #[must_use]
    pub fn seat_leader(&self) -> Option<(usize, MemberPlacement)> {
        const AIRCRAFT_CLASS: i32 = 2;
        (classic_slot_for_spawn(AIRCRAFT_CLASS, true, self.has_leader, self.appended_members)
            == SlotAssignment::Leader)
            .then(|| (LEADER_SLOT, self.placed(LEADER_SLOT)))
    }

    /// Where the group places a member at `slot`.
    fn placed(&self, slot: usize) -> MemberPlacement {
        match self.formation {
            Some(formation) => {
                member_placement(self.formation_frame, self.placement, formation.slots[slot])
            }
            None => classic_anchor_placement(self.placement),
        }
    }
}

/// The resource that defines the archive's ten standard formations.
pub const STANDARD_FORMATIONS: &str = "formatns";

/// **Gives a scene that loads no formations the standard ones** (`RULE`
/// version 156, [`mercs_sim::scene_formations`]): `formatns`, which holds
/// nothing else and which every scene but `wou1scn1` includes, joins the
/// closure as its last resource.
pub fn load_standard_formations(
    closure: &mut Vec<(String, Vec<u8>)>,
    resources: &BTreeMap<String, Vec<u8>>,
    rule: mercs_sim::scene_formations::SceneFormations,
) {
    use mercs_sim::scene_formations::SceneFormations;
    let has = closure
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case(STANDARD_FORMATIONS));
    if rule == SceneFormations::Authored || has {
        return;
    }
    if let Some((name, content)) = resources
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(STANDARD_FORMATIONS))
    {
        closure.push((name.clone(), content.clone()));
    }
}

/// Assemble the groups of one mission closure.
///
/// `resources` are `(name, bytes)` in **ingest order** — depth-first, pre-order,
/// repeats retained, exactly as `bwd_graph` produces them. Reordering them
/// changes which actor gets which slot.
///
/// `chassis_class` maps a spawn's chassis resource name to that chassis's raw
/// actor class. It is a parameter rather than something this module resolves,
/// because the class lives in the chassis resource's `GP\0\0` chunk and reaching
/// it means resolving another resource — which this module deliberately cannot
/// do. Returning `None` for everything is valid and simply makes the leader
/// branch unreachable, which a caller that has not resolved chassis should
/// prefer over guessing: a wrong class silently moves the player out of slot four.
#[must_use]
pub fn assemble<F>(resources: &[(String, Vec<u8>)], chassis_class: F) -> GroupAssembly
where
    F: Fn(&str) -> Option<i32>,
{
    let mut assembly = GroupAssembly {
        groups: (0..GROUP_CAPACITY)
            .map(|index| AssembledGroup::new(index as u8))
            .collect(),
        members: Vec::new(),
        player_group: None,
        templates: Vec::new(),
        report: GroupReport::default(),
        formation_frame: FormationFrame::Scene,
        trap_markers: mercs_sim::trap_markers::TrapMarkers::Windows,
        arena_starts: mercs_sim::arena_starts::ArenaStarts::Titanium,
    };

    // Pass one: templates, groups and members, in ingest order. The three are
    // collected together because a single resource can carry any of them and the
    // order within a resource is chunk order.
    for (name, bytes) in resources {
        let Ok(file) = bwd::parse(bytes) else {
            assembly.report.unreadable_resources.push(name.clone());
            continue;
        };
        for chunk in &file.chunks {
            let Ok(chunk_bytes) = bwd::chunk_bytes(bytes, chunk) else {
                continue;
            };
            match chunk.tag.as_str() {
                ftbl::FORMATION_TAG => {
                    if let Ok(table) = ftbl::parse(chunk_bytes, chunk.offset) {
                        if assembly.templates.len() < ftbl::FORMATION_TABLE_CAPACITY {
                            assembly.templates.push(table);
                        } else {
                            assembly.report.refused_templates += 1;
                        }
                    }
                }
                "STAR" => {
                    if let Ok(table) = star::parse(chunk_bytes) {
                        for (index, record) in table.records.iter().enumerate() {
                            if index >= GROUP_CAPACITY {
                                break;
                            }
                            let group = &mut assembly.groups[index];
                            group.team_identity = Some(record.team_identity);
                            group.allegiance = Some(record.allegiance);
                            group.formation_name = Some(record.formation_name.clone());
                        }
                    }
                }
                "GPS\0" => {
                    if let Ok(record) = bwd::parse_actor_spawn_record(chunk_bytes, chunk.offset) {
                        let class = chassis_class(&record.resource_name);
                        join_group(&mut assembly, name, &record, class);
                    }
                }
                _ => {}
            }
        }
    }

    resolve_formations(&mut assembly);
    assembly
}

/// One spawn joining its group, reproducing the handler's order of operations.
///
/// The order matters in one place: the role byte selects the player's group
/// **before** the leader test consults it, so a record with role zero can itself
/// take the leader branch for the group it has just nominated.
fn join_group(
    assembly: &mut GroupAssembly,
    resource: &str,
    record: &ActorSpawnRecord,
    actor_class: Option<i32>,
) {
    let group_index = record.effective_group_index();
    if group_index != record.authored_group_index {
        assembly
            .report
            .clamped_group_indices
            .push(record.authored_group_index);
    }
    if record.selects_player_group() {
        assembly.player_group = Some(group_index);
    }

    let actor_index = assembly.members.len();
    let is_player_group = assembly.player_group == Some(group_index);
    let group = &mut assembly.groups[usize::from(group_index)];

    let assignment = match actor_class {
        Some(class) => classic_slot_for_spawn(
            class,
            is_player_group,
            group.leader.is_some(),
            group.appended_members,
        ),
        // With no class the leader branch is unreachable by construction, which
        // is why it is not simulated with a placeholder class: an invented class
        // that happened to be 2 or 8 would move the player's Mech into slot four
        // on evidence nobody supplied.
        None => classic_slot_for_spawn(0, false, group.leader.is_some(), group.appended_members),
    };

    let slot = match assignment {
        SlotAssignment::Leader => {
            group.leader = Some(actor_index);
            Some(LEADER_SLOT)
        }
        SlotAssignment::Member(slot) => {
            // The leader is written at member index four while ordinary members
            // append from zero, so a group large enough to append there overwrites
            // it. No shipped roster is, and this is how a modified one would say so.
            if slot == LEADER_SLOT && group.leader.is_some() {
                assembly.report.leader_slot_collisions.push(group_index);
            }
            group.appended_members += 1;
            Some(slot)
        }
        SlotAssignment::Refused => {
            assembly.report.refused_slots.push(actor_index);
            None
        }
    };

    if record.formation_anchor {
        group.anchor = Some(actor_index);
    }
    group.members.push(actor_index);

    assembly.members.push(AssembledMember {
        actor_index,
        resource: resource.to_owned(),
        chunk_offset: record.chunk_offset,
        group_index,
        slot,
        is_anchor: record.formation_anchor,
        is_leader: matches!(assignment, SlotAssignment::Leader),
        chassis_resource: record.resource_name.clone(),
        label_a: record.label_a.clone(),
        label_b: record.label_b.clone(),
        configuration: record.configuration_name.clone(),
        role: record.role,
        serialized_state: record.serialized_state,
    });
}

/// Resolve each group's formation name and rebase its copy onto its anchor.
///
/// Resolution is case-insensitive and takes the **first** match, because the
/// runtime table is appended to and searched linearly. A name that matches
/// nothing leaves the group's formation `None` rather than substituting one.
fn resolve_formations(assembly: &mut GroupAssembly) {
    let mut first_match: BTreeMap<String, usize> = BTreeMap::new();
    for (index, table) in assembly.templates.iter().enumerate() {
        first_match
            .entry(table.name.to_ascii_lowercase())
            .or_insert(index);
    }

    let mut unresolved = Vec::new();
    for group in &mut assembly.groups {
        if group.members.is_empty() {
            continue;
        }
        if group.anchor.is_none() {
            assembly.report.groups_without_an_anchor.push(group.index);
        }
        let Some(name) = group.formation_name.as_ref() else {
            continue;
        };
        let Some(index) = first_match.get(&name.to_ascii_lowercase()) else {
            if !unresolved.contains(name) {
                unresolved.push(name.clone());
            }
            continue;
        };
        let slots: Vec<SlotOffset> = assembly.templates[*index]
            .slots
            .iter()
            .map(|slot| SlotOffset::from_authored(slot.offset_x, slot.offset_z, slot.heading_16_16))
            .collect();
        let mut template = FormationTemplate::from_slots(&slots);
        if let Some(anchor) = group.anchor {
            // The anchor's own slot, not its member position: they differ as soon
            // as a leader takes slot four.
            if let Some(anchor_slot) = assembly.members.get(anchor).and_then(|member| member.slot) {
                template.rebase_onto(anchor_slot);
            }
        }
        group.formation = Some(template);
        group.formation_index = Some(*index);
    }
    assembly.report.unresolved_formations = unresolved;
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPAWN_LEN: usize = 100;

    struct Builder {
        bytes: Vec<u8>,
    }

    impl Builder {
        fn new() -> Self {
            Self {
                bytes: vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0],
            }
        }

        fn chunk(&mut self, tag: &[u8; 4], size: usize) -> usize {
            let start = self.bytes.len();
            self.bytes.resize(start + size, 0);
            self.bytes[start..start + 4].copy_from_slice(tag);
            self.bytes[start + 4..start + 8].copy_from_slice(&(size as u32).to_le_bytes());
            start
        }

        fn spawn(&mut self, group: u8, anchor: bool, role: u8, chassis: &str) -> &mut Self {
            let start = self.chunk(b"GPS\0", SPAWN_LEN);
            self.bytes[start + 0x0c] = group;
            self.bytes[start + 0x0d] = u8::from(anchor);
            self.bytes[start + 0x0e] = role;
            let name = chassis.as_bytes();
            self.bytes[start + 0x24..start + 0x24 + name.len()].copy_from_slice(name);
            self
        }

        fn star(&mut self, records: &[(u32, u32, &str)]) -> &mut Self {
            let start = self.chunk(b"STAR", 8 + records.len() * 0x18);
            for (index, (team, allegiance, formation)) in records.iter().enumerate() {
                let base = start + 8 + index * 0x18;
                self.bytes[base..base + 4].copy_from_slice(&team.to_le_bytes());
                self.bytes[base + 4..base + 8].copy_from_slice(&allegiance.to_le_bytes());
                let name = formation.as_bytes();
                self.bytes[base + 8..base + 8 + name.len()].copy_from_slice(name);
            }
            self
        }

        fn formation(&mut self, name: &str, slots: &[(i32, i32, i32)]) -> &mut Self {
            let start = self.chunk(b"FTBL", 0x18 + slots.len() * 0x0c);
            let field = name.as_bytes();
            self.bytes[start + 8..start + 8 + field.len()].copy_from_slice(field);
            for (index, (x, z, heading)) in slots.iter().enumerate() {
                let base = start + 0x18 + index * 0x0c;
                self.bytes[base..base + 4].copy_from_slice(&x.to_le_bytes());
                self.bytes[base + 4..base + 8].copy_from_slice(&z.to_le_bytes());
                self.bytes[base + 8..base + 12].copy_from_slice(&heading.to_le_bytes());
            }
            self
        }

        fn finish(&mut self) -> Vec<u8> {
            let declared = self.bytes.len() as u32;
            self.bytes[4..8].copy_from_slice(&declared.to_le_bytes());
            let largest = declared;
            self.bytes[8..12].copy_from_slice(&largest.to_le_bytes());
            self.bytes.clone()
        }
    }

    fn one_resource(name: &str, bytes: Vec<u8>) -> Vec<(String, Vec<u8>)> {
        vec![(name.to_owned(), bytes)]
    }

    #[test]
    fn a_roster_joins_its_group_in_chunk_order_and_the_first_spawn_anchors() {
        let mut builder = Builder::new();
        builder
            .star(&[(0, 0, "wedge")])
            .formation("wedge", &[(0, 0, 0), (-300, -200, 0), (300, -200, 0)])
            .spawn(0, true, 2, "ANIHILAT")
            .spawn(0, false, 2, "TIMBERW")
            .spawn(0, false, 2, "MADCAT");
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);

        assert!(assembly.report.is_clean(), "{:?}", assembly.report);
        assert_eq!(assembly.members.len(), 3);
        assert_eq!(assembly.groups[0].members, vec![0, 1, 2]);
        assert_eq!(assembly.groups[0].anchor, Some(0));
        assert_eq!(assembly.members[0].slot, Some(0));
        assert_eq!(assembly.members[1].slot, Some(1));
        assert_eq!(assembly.members[2].slot, Some(2));
        assert_eq!(assembly.members[0].chassis_resource, "ANIHILAT");
    }

    /// Placing the group puts the anchor at the marker and the others at their
    /// offsets, and turning the group turns the offsets.
    #[test]
    fn placing_a_group_puts_the_anchor_at_the_marker_and_the_rest_around_it() {
        let mut builder = Builder::new();
        builder
            .star(&[(0, 0, "wedge")])
            .formation("wedge", &[(0, 0, 0), (-300, -200, 0), (300, -200, 0)])
            .spawn(0, true, 2, "A")
            .spawn(0, false, 2, "B");
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);

        let placement = GroupPlacement {
            x: 5_000.0,
            y: 0.0,
            z: -7_000.0,
            heading_degrees: 0.0,
        };
        let placed = assembly.place(0, placement);
        assert_eq!(placed.len(), 2);
        assert_eq!(placed[0].1.x, 5_000.0);
        assert_eq!(placed[0].1.z, -7_000.0);
        // In the scene's frame the slot's `X` is negated with the marker's
        // `Z` (`instantiate::slot_in_scene_frame`): the authored slot west
        // of a group facing north stands east of one facing south.
        assert_eq!(placed[1].1.x, 5_300.0);
        assert_eq!(placed[1].1.z, -7_200.0);
        assert_eq!(placed[1].1.heading_degrees, 180.0);

        // The misread before `RULE` version 64 turned the authored slot.
        let unconverted = GroupAssembly {
            formation_frame: FormationFrame::Unconverted,
            ..assembly
        };
        let placed = unconverted.place(0, placement);
        assert_eq!(placed[1].1.x, 4_700.0);
        assert_eq!(placed[1].1.z, -7_200.0);
        assert_eq!(placed[1].1.heading_degrees, 0.0);
    }

    /// **Both builds' placement, in the scene's frame** (R14): a member
    /// placed by the archive-frame arithmetic at the authored marker and
    /// then mirrored in `Z` stands, and faces, exactly where the scene-frame
    /// placement at the converted marker puts it, at every heading.
    #[test]
    fn a_member_stands_where_both_builds_put_it_mirrored_into_the_scene() {
        let mut builder = Builder::new();
        builder
            .star(&[(0, 0, "spread")])
            .formation(
                "spread",
                &[
                    (0, 0, 270 << 16),
                    (5_000, 0, 270 << 16),
                    (60_000, 0, 90 << 16),
                    (0, 5_000, 0),
                    (10_000, -2_500, 52 << 16),
                ],
            )
            .spawn(0, true, 2, "A")
            .spawn(0, false, 2, "B")
            .spawn(0, false, 2, "C")
            .spawn(0, false, 2, "D")
            .spawn(0, false, 2, "E");
        let assembly = assemble(&one_resource("ROSTER1", builder.finish()), |_| None);
        let formation = assembly.groups[0].formation.unwrap();
        for authored_heading in [0.0_f32, 30.0, 90.0, 122.0, 180.0, 245.0, 320.0] {
            // The marker as the archive authors it, and as the scene reads it.
            let (ax, ay, az) = (38_700.0_f32, 0.0_f32, 8_000.0_f32);
            let scene = GroupPlacement {
                x: ax,
                y: ay,
                z: -az,
                heading_degrees: (180.0 - authored_heading).rem_euclid(360.0),
            };
            let placed = assembly.place(0, scene);
            for (actor_index, member) in placed.iter().skip(1) {
                let slot = formation.slots[assembly.members[*actor_index].slot.unwrap()];
                let original = classic_member_placement(
                    GroupPlacement {
                        x: ax,
                        y: ay,
                        z: az,
                        heading_degrees: authored_heading,
                    },
                    slot,
                );
                let what = format!("member {actor_index} at {authored_heading}");
                assert!((member.x - original.x).abs() < 0.05, "{what} x");
                assert!((member.z + original.z).abs() < 0.05, "{what} z");
                let faces = (180.0 - original.heading_degrees).rem_euclid(360.0);
                assert!(
                    (member.heading_degrees - faces).abs() < 1e-3,
                    "{what} heading"
                );
            }
        }
    }

    /// **A joiner stands exactly where an authored member of its slot would.**
    /// The campaign lance joins a one-member group after assembly; seating two
    /// of them must reproduce placing a three-member roster, under a rotation.
    #[test]
    fn a_member_joining_later_stands_where_an_authored_one_would() {
        let formation = [(0, 0, 0), (-300, -200, 90 << 16), (300, -200, 0)];
        let mut full = Builder::new();
        full.star(&[(0, 0, "wedge")])
            .formation("wedge", &formation)
            .spawn(0, true, 0, "A")
            .spawn(0, false, 2, "B")
            .spawn(0, false, 2, "C");
        let full = assemble(&one_resource("ROSTER1", full.finish()), |_| None);
        let mut alone = Builder::new();
        alone
            .star(&[(0, 0, "wedge")])
            .formation("wedge", &formation)
            .spawn(0, true, 0, "A");
        let alone = assemble(&one_resource("ROSTER1", alone.finish()), |_| None);

        let placement = GroupPlacement {
            x: 5_000.0,
            y: 40.0,
            z: -7_000.0,
            heading_degrees: 145.0,
        };
        let authored = full.place(0, placement);
        let joining = alone.joining(0, placement).unwrap();
        for nth in 0..2 {
            let (slot, seated) = joining.seat(nth).unwrap();
            assert_eq!(slot, nth + 1);
            assert_eq!(seated, authored[nth + 1].1, "joiner {nth}");
        }
        assert_eq!(
            authored[1].1.heading_degrees, 90.0,
            "the slot's own heading"
        );

        // No template stacks a joiner on the anchor, as it stacks a member.
        let stacked = JoiningFormation {
            formation: None,
            ..joining
        };
        assert_eq!(stacked.seat(0).unwrap().1, authored[0].1);
        // And the handler's bound refuses a ninth member.
        assert_eq!(joining.seat(6).map(|(slot, _)| slot), Some(7));
        assert!(joining.seat(7).is_none());
        // An aircraft takes the leader's slot instead, whatever the count of
        // Mechs, and only where nobody has it.
        let (slot, led) = joining.seat_leader().unwrap();
        assert_eq!(slot, LEADER_SLOT);
        assert_eq!(led, joining.placed(LEADER_SLOT));
        let taken = JoiningFormation {
            has_leader: true,
            ..joining
        };
        assert_eq!(taken.seat_leader(), None);
    }

    /// The rebase is what makes an anchor at a nonzero slot work. With the anchor
    /// at slot 1 the whole formation shifts so slot 1 lands on the marker.
    #[test]
    fn an_anchor_at_a_nonzero_slot_still_lands_on_the_marker() {
        let mut builder = Builder::new();
        builder
            .star(&[(0, 0, "wedge")])
            .formation("wedge", &[(0, 0, 0), (-300, -200, 0)])
            // The second spawn anchors, so it takes slot 1 and the rebase moves
            // slot 1 to the origin.
            .spawn(0, false, 2, "A")
            .spawn(0, true, 2, "B");
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);
        assert_eq!(assembly.groups[0].anchor, Some(1));

        let placed = assembly.place(0, GroupPlacement::ORIGIN);
        let by_actor: BTreeMap<usize, MemberPlacement> = placed.into_iter().collect();
        assert_eq!(by_actor[&1].x, 0.0, "the anchor sits on the marker");
        // The rebased slot (300, 200), its `X` negated in the scene's frame.
        assert_eq!(by_actor[&0].x, -300.0);
        assert_eq!(by_actor[&0].z, 200.0);
    }

    /// A formation name with no template stacks the group on its anchor, which is
    /// what the original's silent lookup failure produces. One shipped `STAR`
    /// record does this.
    #[test]
    fn an_unresolved_formation_stacks_the_group_on_its_anchor() {
        let mut builder = Builder::new();
        builder
            .star(&[(0, 0, "line")])
            .formation("wedge", &[(0, 0, 0), (-300, -200, 0)])
            .spawn(0, true, 2, "A")
            .spawn(0, false, 2, "B");
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);

        assert_eq!(
            assembly.report.unresolved_formations,
            vec!["line".to_owned()]
        );
        assert!(assembly.groups[0].formation.is_none());
        let placed = assembly.place(0, GroupPlacement::ORIGIN);
        assert!(
            placed
                .iter()
                .all(|(_, member)| member.x == 0.0 && member.z == 0.0),
            "every member takes the anchor's position"
        );
    }

    /// Audit step: 5 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_star_roster_fixture_holds() {
        // formation_resolution_folds_case
        // Resolution folds case, because the two namespaces do not agree on it.
        {
            let mut builder = Builder::new();
            builder
                .star(&[(0, 0, "STAR")])
                .formation("star", &[(0, 0, 0)])
                .spawn(0, true, 2, "A");
            let bytes = builder.finish();
            let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);
            assert!(
                assembly.groups[0].formation.is_some(),
                "formation_resolution_folds_case"
            );
            assert!(
                assembly.report.unresolved_formations.is_empty(),
                "formation_resolution_folds_case"
            );
        }
        // a_role_of_zero_selects_the_player_group
        {
            let mut builder = Builder::new();
            builder
                .star(&[(0, 0, "wedge"), (1, 1, "wedge")])
                .formation("wedge", &[(0, 0, 0)])
                .spawn(1, true, 0, "A");
            let bytes = builder.finish();
            let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);
            assert_eq!(
                assembly.player_group,
                Some(1),
                "a_role_of_zero_selects_the_player_group"
            );
        }
        // an_ineligible_class_leaves_the_player_an_ordinary_member
        // A class outside the eligible pair leaves the player an ordinary member, so
        // a caller that cannot resolve the class is right to supply none.
        {
            let mut builder = Builder::new();
            builder
                .star(&[(0, 0, "wedge")])
                .formation("wedge", &[(0, 0, 0)])
                .spawn(0, true, 0, "PLAYER");
            let bytes = builder.finish();
            let assembly = assemble(&one_resource("ROSTER1", bytes), |_| Some(4));
            assert!(
                !assembly.members[0].is_leader,
                "an_ineligible_class_leaves_the_player_an_ordinary_member"
            );
            assert_eq!(
                assembly.members[0].slot,
                Some(0),
                "an_ineligible_class_leaves_the_player_an_ordinary_member"
            );
        }
        // a_group_with_members_and_no_anchor_is_reported
        {
            let mut builder = Builder::new();
            builder
                .star(&[(0, 0, "wedge")])
                .formation("wedge", &[(0, 0, 0)])
                .spawn(0, false, 2, "A");
            let bytes = builder.finish();
            let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);
            assert_eq!(
                assembly.report.groups_without_an_anchor,
                vec![0],
                "a_group_with_members_and_no_anchor_is_reported"
            );
            assert!(
                !assembly.groups[0].is_placeable(),
                "a_group_with_members_and_no_anchor_is_reported"
            );
        }
        // a_ninth_member_is_reported_rather_than_wrapped
        // A ninth member of one group is refused a slot rather than wrapping onto
        // another member's.
        {
            let mut builder = Builder::new();
            builder
                .star(&[(0, 0, "wedge")])
                .formation("wedge", &[(0, 0, 0)]);
            builder.spawn(0, true, 2, "A");
            for _ in 0..8 {
                builder.spawn(0, false, 2, "B");
            }
            let bytes = builder.finish();
            let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);
            assert_eq!(
                assembly.report.refused_slots,
                vec![8],
                "a_ninth_member_is_reported_rather_than_wrapped"
            );
            assert_eq!(
                assembly.members[8].slot, None,
                "a_ninth_member_is_reported_rather_than_wrapped"
            );
        }
    }

    /// A duplicate name is shadowed, not merged: the first definition wins,
    /// because the runtime table is appended to and searched linearly.
    #[test]
    fn the_first_template_of_a_duplicated_name_wins() {
        let mut builder = Builder::new();
        builder
            .star(&[(0, 0, "twice")])
            .formation("twice", &[(0, 0, 0), (111, 0, 0)])
            .formation("twice", &[(0, 0, 0), (999, 0, 0)])
            .spawn(0, true, 2, "A")
            .spawn(0, false, 2, "B");
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);

        let placed: BTreeMap<usize, MemberPlacement> = assembly
            .place(0, GroupPlacement::ORIGIN)
            .into_iter()
            .collect();
        // The first slot's 111, its `X` negated in the scene's frame.
        assert_eq!(placed[&1].x, -111.0);
    }

    /// Ingest order across resources continues creation order rather than
    /// restarting it, which is what keeps slots unique inside a group.
    #[test]
    fn creation_order_continues_across_resources() {
        let mut first = Builder::new();
        first
            .star(&[(0, 0, "wedge")])
            .formation("wedge", &[(0, 0, 0), (-300, 0, 0), (300, 0, 0)])
            .spawn(0, true, 2, "A");
        let mut second = Builder::new();
        second.spawn(0, false, 2, "B").spawn(0, false, 2, "C");

        let resources = vec![
            ("SCENE".to_owned(), first.finish()),
            ("ROSTER".to_owned(), second.finish()),
        ];
        let assembly = assemble(&resources, |_| None);
        assert_eq!(assembly.groups[0].members, vec![0, 1, 2]);
        assert_eq!(assembly.members[2].slot, Some(2));
        assert_eq!(assembly.members[2].resource, "ROSTER");
    }

    /// With a class supplied, the player's Mech takes the leader slot — and the
    /// role byte nominating its group is read before the leader test, so the same
    /// record can do both.
    #[test]
    fn a_supplied_class_lets_the_player_take_the_leader_slot() {
        let mut builder = Builder::new();
        builder
            .star(&[(0, 0, "wedge")])
            .formation(
                "wedge",
                &[(0, 0, 0), (-1, 0, 0), (-2, 0, 0), (-3, 0, 0), (9, 9, 0)],
            )
            .spawn(0, true, 0, "PLAYER")
            .spawn(0, false, 2, "WING");
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("ROSTER1", bytes), |chassis| {
            (chassis == "PLAYER").then_some(2)
        });

        assert_eq!(assembly.player_group, Some(0));
        assert_eq!(assembly.groups[0].leader, Some(0));
        assert!(assembly.members[0].is_leader);
        assert_eq!(assembly.members[0].slot, Some(LEADER_SLOT));
        assert_eq!(
            assembly.members[1].slot,
            Some(0),
            "the leader branch does not consume a member count"
        );
    }

    /// The leader is written at member index four, so a group that appends there
    /// overwrites it. Nothing shipped is this large; a modified roster would be.
    #[test]
    fn appending_onto_the_leaders_member_slot_is_reported() {
        let mut builder = Builder::new();
        builder
            .star(&[(0, 0, "wedge")])
            .formation("wedge", &[(0, 0, 0)]);
        builder.spawn(0, true, 0, "PLAYER");
        for _ in 0..5 {
            builder.spawn(0, false, 2, "WING");
        }
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("ROSTER1", bytes), |chassis| {
            (chassis == "PLAYER").then_some(2)
        });
        assert_eq!(assembly.report.leader_slot_collisions, vec![0]);
    }

    #[test]
    fn an_out_of_range_group_is_clamped_and_reported() {
        let mut builder = Builder::new();
        builder.spawn(20, true, 2, "A");
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("ROSTER1", bytes), |_| None);
        assert_eq!(assembly.report.clamped_group_indices, vec![20]);
        assert_eq!(assembly.members[0].group_index, 0);
    }

    #[test]
    fn an_unreadable_resource_is_reported_rather_than_failing_the_walk() {
        let resources = vec![
            ("BROKEN".to_owned(), vec![0_u8; 4]),
            ("ROSTER".to_owned(), {
                let mut builder = Builder::new();
                builder
                    .star(&[(0, 0, "wedge")])
                    .formation("wedge", &[(0, 0, 0)])
                    .spawn(0, true, 2, "A");
                builder.finish()
            }),
        ];
        let assembly = assemble(&resources, |_| None);
        assert_eq!(assembly.report.unreadable_resources, vec!["BROKEN"]);
        assert_eq!(assembly.members.len(), 1);
    }

    /// Templates past the runtime table's capacity are refused and the rest of
    /// the load continues, which is the original's behaviour rather than an
    /// error.
    #[test]
    fn templates_past_the_table_capacity_are_refused_and_counted() {
        let mut builder = Builder::new();
        for index in 0..(ftbl::FORMATION_TABLE_CAPACITY + 2) {
            builder.formation(&format!("f{index}"), &[(0, 0, 0)]);
        }
        let bytes = builder.finish();
        let assembly = assemble(&one_resource("MANY", bytes), |_| None);
        assert_eq!(assembly.templates.len(), ftbl::FORMATION_TABLE_CAPACITY);
        assert_eq!(assembly.report.refused_templates, 2);
    }
}
