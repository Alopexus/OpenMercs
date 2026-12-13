//! Assembles every original mission's groups and checks the placement chain.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_mission_groups:: -- --ignored --nocapture
//! ```
//!
//! A scene is a `STAR`-bearing resource. Closing one over its includes gives the
//! resources a mission actually loads, in ingest order, and assembling that gives
//! the groups and their members. See
//! `docs/behavior/group-placement-and-formations.md`.
//!
//! The structural claims are asserted over every scene in the archive. The
//! objective-key join is reported per scene and asserted in aggregate, because it
//! is the chain's last link and a single scene proving it would not show whether
//! it is the ordinary case.

use mercs_assets::groups;
use mercs_formats::formation as ftbl;
use mercs_formats::{bwd, bwd_graph, mtbl, prj_directory};
use mercs_sim::formation::GroupPlacement;
use mercs_sim::mission::kind;
use mercs_sim::targets::Family;
use std::collections::{BTreeMap, BTreeSet};

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

/// Every `BWD` resource of the archive, by folded name.
fn bwd_resources(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let by_id: BTreeMap<u16, &prj_directory::PrjResourceEntry> = group
        .resources
        .iter()
        .map(|entry| (entry.id, entry))
        .collect();
    let mut resources = BTreeMap::new();
    for symbol in &group.symbols {
        let Some(entry) = by_id.get(&symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        resources.insert(bwd_graph::fold_name(&symbol.name), content.to_vec());
    }
    resources
}

/// Every formation-template name defined anywhere in the archive, case-folded.
///
/// Used to tell a name that is defined nowhere from one that is defined and
/// simply not included by a given closure. The runtime only ever has the
/// templates its closure loaded, so the second case is a real load-time failure
/// even though the template exists.
fn archive_template_names(resources: &BTreeMap<String, Vec<u8>>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for bytes in resources.values() {
        let Ok(file) = bwd::parse(bytes) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != ftbl::FORMATION_TAG {
                continue;
            }
            let Ok(chunk_bytes) = bwd::chunk_bytes(bytes, chunk) else {
                continue;
            };
            if let Ok(table) = ftbl::parse(chunk_bytes, chunk.offset) {
                names.insert(table.name.to_ascii_lowercase());
            }
        }
    }
    names
}

/// Names of the resources that carry a `STAR` chunk, which is what makes one a
/// scene.
fn scene_names(resources: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut names = Vec::new();
    for (name, bytes) in resources {
        let Ok(file) = bwd::parse(bytes) else {
            continue;
        };
        if file.chunks.iter().any(|chunk| chunk.tag == "STAR") {
            names.push(name.clone());
        }
    }
    names
}

/// The closure of one scene, in ingest order, with repeats retained.
fn closure(root: &str, resources: &BTreeMap<String, Vec<u8>>) -> Vec<(String, Vec<u8>)> {
    let graph = bwd_graph::build(root, |name| resources.get(name).cloned());
    graph
        .visits
        .iter()
        .filter_map(|visit| {
            resources
                .get(&visit.folded_name)
                .map(|bytes| (visit.authored_name.clone(), bytes.clone()))
        })
        .collect()
}

/// Every original mission's groups assemble with no structural complaint.
///
/// The four assertions are the four ways the assembly could be wrong about
/// shipped data, and each corresponds to a hazard the specification records as
/// unreachable. If one fires, the reading of the records has changed rather than
/// the archive.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn every_scene_assembles_its_groups_without_a_structural_complaint() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = bwd_resources(&bytes);
    let scenes = scene_names(&resources);
    println!("{} scenes in the archive", scenes.len());

    let mut total_groups = 0;
    let mut total_members = 0;
    let mut scenes_with_members = 0;
    let mut unresolved: BTreeMap<String, usize> = BTreeMap::new();
    let mut clamped = 0;
    let mut collisions = 0;
    let mut refused_slots = 0;
    let mut anchorless: Vec<(String, u8)> = Vec::new();
    let mut refused_templates = 0;
    let mut player_groups = 0;
    let mut members_per_group: BTreeMap<usize, usize> = BTreeMap::new();

    for scene in &scenes {
        let closure = closure(scene, &resources);
        // No chassis resolution here, so the leader branch stays unreachable and
        // no class is invented. Slot four is the player's and this pass does not
        // claim to know which actor that is.
        let assembly = groups::assemble(&closure, |_| None);

        let populated: Vec<&groups::AssembledGroup> = assembly
            .groups
            .iter()
            .filter(|group| !group.members.is_empty())
            .collect();
        if !populated.is_empty() {
            scenes_with_members += 1;
        }
        total_groups += populated.len();
        total_members += assembly.members.len();
        for group in &populated {
            *members_per_group.entry(group.members.len()).or_default() += 1;
        }
        if assembly.player_group.is_some() {
            player_groups += 1;
        }
        for name in &assembly.report.unresolved_formations {
            *unresolved.entry(name.clone()).or_default() += 1;
        }
        clamped += assembly.report.clamped_group_indices.len();
        collisions += assembly.report.leader_slot_collisions.len();
        refused_slots += assembly.report.refused_slots.len();
        refused_templates += assembly.report.refused_templates;
        for index in &assembly.report.groups_without_an_anchor {
            anchorless.push((scene.clone(), *index));
        }
    }

    println!("{scenes_with_members} scenes have populated groups");
    println!("{total_groups} populated groups, {total_members} members");
    println!("members per populated group: {members_per_group:?}");
    println!("scenes nominating a player group: {player_groups}");
    // A closure only has the templates it loaded, so an unresolved name splits
    // into two very different cases and reporting them together hides one.
    let defined_somewhere = archive_template_names(&resources);
    let never_defined: BTreeMap<&String, &usize> = unresolved
        .iter()
        .filter(|(name, _)| !defined_somewhere.contains(&name.to_ascii_lowercase()))
        .collect();
    let not_included: BTreeMap<&String, &usize> = unresolved
        .iter()
        .filter(|(name, _)| defined_somewhere.contains(&name.to_ascii_lowercase()))
        .collect();
    println!("unresolved formation names: {unresolved:?}");
    println!("  defined nowhere in the archive: {never_defined:?}");
    println!("  defined but not in that closure: {not_included:?}");
    println!("groups with members and no anchor: {anchorless:?}");
    println!("templates refused for capacity: {refused_templates}");

    assert_eq!(clamped, 0, "no shipped spawn needs the group clamp");
    assert_eq!(refused_slots, 0, "no shipped group exceeds its slots");
    assert_eq!(
        collisions, 0,
        "no shipped roster appends onto the leader's member entry"
    );
    assert!(
        anchorless.is_empty(),
        "every populated group must have an anchor: {anchorless:?}"
    );
    assert!(
        total_members > 0,
        "the scenes must contain the archive's rosters"
    );

    // Three groups across the archive load with no formation, for two different
    // reasons. Asserting the measured split rather than emptiness is what keeps a
    // future reader from "fixing" a name that the runtime genuinely never had.
    assert_eq!(
        never_defined.keys().copied().collect::<Vec<&String>>(),
        vec![&"line".to_owned()],
        "the set of names defined nowhere has changed"
    );
    assert_eq!(
        not_included.keys().copied().collect::<Vec<&String>>(),
        vec![&"Star".to_owned(), &"nuke".to_owned()],
        "the set of names defined but not included has changed"
    );
}

/// Objective 0 of a populated group names a key under which a navigation marker
/// is registered in the same closure.
///
/// This is the chain's last link: the group is placed at the marker bound as
/// objective 0's first target. It is reported per scene and asserted in
/// aggregate, because the interesting question is whether it is the ordinary case
/// rather than whether it ever happens.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn a_populated_groups_first_objective_names_a_key_that_registers_a_marker() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = bwd_resources(&bytes);
    let scenes = scene_names(&resources);

    let mut examined = 0;
    let mut matched = 0;
    let mut no_table = 0;
    let mut key_does_not_bind = 0;
    let mut unmatched: Vec<(String, u8, String)> = Vec::new();

    for scene in &scenes {
        let closure = closure(scene, &resources);
        let assembly = groups::assemble(&closure, |_| None);

        // Keys under which this closure registers a navigation marker. Both key
        // sources are honoured by `registrations_from_bwd`: the enclosing resource
        // name, and the reserved `$` after an `MTBL`.
        let mut marker_keys: BTreeSet<String> = BTreeSet::new();
        let mut tables: BTreeMap<i32, mtbl::MissionTable> = BTreeMap::new();
        for (name, resource) in &closure {
            for (key, registration) in mercs_assets::mission::registrations_from_bwd(resource, name)
            {
                if registration.family == Family::NavigationMarker {
                    marker_keys.insert(key.to_ascii_uppercase());
                }
            }
            let Ok(file) = bwd::parse(resource) else {
                continue;
            };
            for chunk in &file.chunks {
                if chunk.tag != "MTBL" {
                    continue;
                }
                let Ok(chunk_bytes) = bwd::chunk_bytes(resource, chunk) else {
                    continue;
                };
                if let Ok(table) = mtbl::parse(chunk_bytes) {
                    tables.insert(table.group_index, table);
                }
            }
        }

        for group in assembly.groups.iter().filter(|g| !g.members.is_empty()) {
            examined += 1;
            let Some(table) = tables.get(&i32::from(group.index)) else {
                no_table += 1;
                continue;
            };
            let keys = mercs_assets::mission::keys_from_mtbl(table);
            let Some(first) = keys.keys.first() else {
                no_table += 1;
                continue;
            };
            if !mercs_assets::mission::key_binds(first) {
                key_does_not_bind += 1;
                continue;
            }
            if marker_keys.contains(&first.to_ascii_uppercase()) {
                matched += 1;
            } else {
                unmatched.push((scene.clone(), group.index, first.clone()));
            }
        }
    }

    println!("{examined} populated groups examined");
    println!("{matched} whose objective 0 key registers a marker in the same closure");
    println!("{no_table} with no mission table for their group index");
    println!("{key_does_not_bind} whose objective 0 key binds nothing by design");
    println!("{} unmatched", unmatched.len());
    for entry in unmatched.iter().take(10) {
        println!("  unmatched: {entry:?}");
    }

    assert!(
        matched > 0,
        "the placement chain must be exercised by shipped data"
    );
}

/// How much of the archive the reach kind's sequencing gate actually governs.
///
/// The gate holds a reach objective back unless its group's current objective is
/// that record, and it exempts the **player's** group. Whether that is a rule
/// with hundreds of subjects or a rule with none is a property of the archive
/// and not of the kernel, and it is the difference between an implemented rule
/// and an unobservable one — so it is counted here rather than assumed.
///
/// The count is also the reason the soak does not move: the soak drives
/// `LUT4SCN1`, whose reach objectives are its player star's and therefore exempt.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_reach_sequencing_gate_governs_shipped_objectives() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = bwd_resources(&bytes);
    let scenes = scene_names(&resources);

    let mut reach_total = 0usize;
    let mut gated = 0usize;
    let mut exempt_as_the_players = 0usize;
    let mut ungoverned_no_player_group = 0usize;
    let mut scenes_with_a_gated_objective: BTreeSet<String> = BTreeSet::new();

    for scene in &scenes {
        let closure = closure(scene, &resources);
        let assembly = groups::assemble(&closure, |_| None);

        let mut tables: Vec<mtbl::MissionTable> = Vec::new();
        for (_, resource) in &closure {
            let Ok(file) = bwd::parse(resource) else {
                continue;
            };
            for chunk in &file.chunks {
                if chunk.tag != "MTBL" {
                    continue;
                }
                let Ok(chunk_bytes) = bwd::chunk_bytes(resource, chunk) else {
                    continue;
                };
                if let Ok(table) = mtbl::parse(chunk_bytes) {
                    tables.push(table);
                }
            }
        }
        let (spec, _) = mercs_assets::mission::mission_from_tables(&tables);

        for star in &spec.stars {
            let reach = star
                .objectives
                .iter()
                .filter(|objective| objective.kind_mask & kind::REACH_TARGET != 0)
                .count();
            reach_total += reach;
            if reach == 0 {
                continue;
            }
            match assembly.player_group {
                None => ungoverned_no_player_group += reach,
                Some(player) if i32::from(player) == star.group_index => {
                    exempt_as_the_players += reach;
                }
                Some(_) => {
                    gated += reach;
                    scenes_with_a_gated_objective.insert(scene.clone());
                }
            }
        }
    }

    println!("{reach_total} reach objectives across every scene");
    println!("  {gated} in a group the gate sequences");
    println!("  {exempt_as_the_players} in the scene's player group, exempt");
    println!("  {ungoverned_no_player_group} in a scene nominating no player group");
    println!(
        "  {} scenes hold at least one gated reach objective",
        scenes_with_a_gated_objective.len()
    );

    assert!(
        gated > 0,
        "the sequencing gate must have subjects in shipped data, or it is a rule \
         nothing can observe"
    );
}

/// Placing a group spreads its members instead of stacking them.
///
/// A **geometry** check, not an authored one: the placement here is a chosen point
/// rather than the mission's marker, because what is being tested is that the
/// formation reaches the members at all. A group whose formation failed to resolve
/// stacks, and one shipped scene does that, so the check is stated as a count.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn placing_a_group_spreads_its_members() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = bwd_resources(&bytes);
    let scenes = scene_names(&resources);

    let placement = GroupPlacement {
        x: 1_000_000.0,
        y: 0.0,
        z: -2_000_000.0,
        heading_degrees: 45.0,
    };

    let mut multi_member = 0;
    let mut spread = 0;
    let mut stacked: Vec<(String, u8, Option<String>)> = Vec::new();
    for scene in &scenes {
        let closure = closure(scene, &resources);
        let assembly = groups::assemble(&closure, |_| None);
        for group in assembly.groups.iter().filter(|g| g.members.len() > 1) {
            multi_member += 1;
            let placed = assembly.place(group.index, placement);
            let distinct: BTreeSet<(u32, u32)> = placed
                .iter()
                .map(|(_, member)| (member.x.to_bits(), member.z.to_bits()))
                .collect();
            if distinct.len() == placed.len() {
                spread += 1;
            } else {
                stacked.push((scene.clone(), group.index, group.formation_name.clone()));
            }
        }
    }

    println!("{multi_member} groups with more than one member");
    println!("{spread} whose members all take distinct positions");
    println!("{} that stack: {stacked:?}", stacked.len());

    assert!(
        multi_member > 0,
        "the archive must contain multi-member groups"
    );
    assert_eq!(
        spread + stacked.len(),
        multi_member,
        "every multi-member group is either spread or stacked"
    );
    // Two multi-member groups stack, each because its closure loaded no template
    // of the name its `STAR` record asked for. That is the original's silent
    // lookup failure, reproduced rather than repaired.
    let names: Vec<String> = stacked
        .iter()
        .map(|(_, _, formation)| formation.clone().unwrap_or_default().to_ascii_lowercase())
        .collect();
    assert_eq!(
        names,
        vec!["line".to_owned(), "nuke".to_owned()],
        "the set of stacking groups has changed"
    );
}

/// **Every formation member against both builds' placement** (R12's second
/// follow-up counted the misread; R14 corrects it, `RULE` version 64): the
/// census of every non-anchor member, and of the campaign's two wingmen in
/// each player's group, placed by this project under each
/// [`FormationFrame`] and by both builds' arithmetic.
///
/// Both builds turn a slot in the archive's frame by the group's marker
/// heading there and face the member the slot's own heading (16-bit
/// `0x1002A57C` / `0x10031730` / `0x10031EC9`, 8-bit `0x1001E0E0` /
/// `0x10023A20` / `0x100240B0`); this project's scene is that frame mirrored
/// in `Z`, so a member is where both builds put it when it stands at their
/// point with `Z` negated and faces `180 - h` of their heading. The group is
/// placed at a test marker (authored `(38,700, 0, 8,000)`) at seven
/// headings, the marker taken into the scene's frame as
/// `instantiate::marker_position` and `marker_heading_degrees` take it: a
/// member's slot, not the marker's arithmetic, is what is measured.
/// Moved: more than a centimetre from both builds' point at any heading;
/// turned: its facing off theirs by more than a hundredth of a degree.
/// Under [`FormationFrame::Unconverted`] (the misread) the counts are R12's
/// (137 members moved in 51 scenes, 142 turned in 49, the wingmen moved in
/// 211 of 214 seats and turned in 214); under [`FormationFrame::Scene`] none.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_formation_mirror_census() {
    use mercs_sim::formation::{FormationFrame, MemberPlacement, classic_member_placement};
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = bwd_resources(&bytes);
    let scenes: Vec<String> = scene_names(&resources)
        .into_iter()
        .filter(|name| name.len() == 8 && &name[4..7] == "scn")
        .collect();
    let authored_headings = [0.0_f32, 30.0, 90.0, 122.0, 180.0, 245.0, 320.0];
    let (ax, ay, az) = (38_700.0_f32, 0.0_f32, 8_000.0_f32);
    // Both builds' point and facing, in the scene's frame.
    let original = |heading: f32, slot| {
        let at = classic_member_placement(
            GroupPlacement {
                x: ax,
                y: ay,
                z: az,
                heading_degrees: heading,
            },
            slot,
        );
        MemberPlacement {
            z: -at.z,
            heading_degrees: (180.0 - at.heading_degrees).rem_euclid(360.0),
            ..at
        }
    };
    let scene_marker = |heading: f32| GroupPlacement {
        x: ax,
        y: ay,
        z: -az,
        heading_degrees: (180.0 - heading).rem_euclid(360.0),
    };
    let differs = |a: &MemberPlacement, b: &MemberPlacement| {
        let moved = (a.x - b.x).hypot(a.z - b.z) > 1.0;
        let d = (a.heading_degrees - b.heading_degrees).rem_euclid(360.0);
        (moved, d.min(360.0 - d) > 0.01)
    };
    for frame in [FormationFrame::Unconverted, FormationFrame::Scene] {
        let mut scenes_moved = BTreeSet::new();
        let mut scenes_turned = BTreeSet::new();
        let (mut members, mut moved, mut moved_player, mut turned) = (0usize, 0, 0, 0);
        let mut by_distance: BTreeMap<u32, usize> = BTreeMap::new();
        let (mut seats, mut seats_moved, mut seats_turned) = (0usize, 0, 0);
        for scene in &scenes {
            let closure = closure(scene, &resources);
            let mut assembly = groups::assemble(&closure, |_| None);
            assembly.formation_frame = frame;
            for group in &assembly.groups {
                let Some(formation) = group.formation.as_ref() else {
                    continue;
                };
                let is_player = assembly.player_group == Some(group.index);
                for actor_index in &group.members {
                    if Some(*actor_index) == group.anchor {
                        continue;
                    }
                    let member = &assembly.members[*actor_index];
                    let Some(slot) = member.slot else {
                        continue;
                    };
                    members += 1;
                    let (mut m, mut t, mut far) = (false, false, 0.0_f32);
                    for heading in authored_headings {
                        let placed = assembly.place(group.index, scene_marker(heading));
                        let (_, here) = placed
                            .iter()
                            .find(|(index, _)| index == actor_index)
                            .expect("the member is placed");
                        let theirs = original(heading, formation.slots[slot]);
                        let (dm, dt) = differs(here, &theirs);
                        m |= dm;
                        t |= dt;
                        far = far.max((here.x - theirs.x).hypot(here.z - theirs.z));
                    }
                    if m {
                        moved += 1;
                        moved_player += usize::from(is_player);
                        scenes_moved.insert(scene.clone());
                        *by_distance.entry((far / 100.0).round() as u32).or_default() += 1;
                    }
                    if t {
                        turned += 1;
                        scenes_turned.insert(scene.clone());
                    }
                    if frame == FormationFrame::Unconverted {
                        let s = formation.slots[slot];
                        println!(
                            "{scene} group {} {} slot {slot} ({:.1}, {:.1}) m heading {:.0}: \
                             moved {:.1} m{}{}",
                            group.index,
                            member.chassis_resource,
                            s.offset_x / 100.0,
                            s.offset_z / 100.0,
                            s.heading_degrees,
                            far / 100.0,
                            if t { ", turned" } else { "" },
                            if is_player { " (player's group)" } else { "" },
                        );
                    }
                }
                if is_player {
                    // The campaign's two wingmen take the next two slots.
                    for nth in 0..2 {
                        let (mut m, mut t) = (false, false);
                        let mut seated = false;
                        for heading in authored_headings {
                            let joining = assembly
                                .joining(group.index, scene_marker(heading))
                                .expect("the player's group");
                            let Some((slot, here)) = joining.seat(nth) else {
                                continue;
                            };
                            seated = true;
                            let (dm, dt) =
                                differs(&here, &original(heading, formation.slots[slot]));
                            m |= dm;
                            t |= dt;
                        }
                        if seated {
                            seats += 1;
                            seats_moved += usize::from(m);
                            seats_turned += usize::from(t);
                        }
                    }
                }
            }
        }
        println!(
            "{frame:?}: {} scenes; {members} non-anchor formation members; {moved} stand \
             apart from both builds' point in {} scenes ({moved_player} in the player's \
             groups); {turned} face otherwise in {} scenes",
            scenes.len(),
            scenes_moved.len(),
            scenes_turned.len()
        );
        println!("{frame:?}: apart by (m: members): {by_distance:?}");
        println!(
            "{frame:?}: campaign wingmen seats: {seats}; apart {seats_moved}; turned \
             {seats_turned}"
        );
        assert!(members > 0 && seats > 0);
        match frame {
            FormationFrame::Scene => {
                assert_eq!(
                    (moved, turned),
                    (0, 0),
                    "every member where both builds put it"
                );
                assert_eq!((seats_moved, seats_turned), (0, 0), "every wingman's seat");
            }
            // The control: the misread R12 counted, on Titanium's archive.
            FormationFrame::Unconverted => assert!(moved > 0 && turned > 0 && seats_moved > 0),
        }
    }
}
