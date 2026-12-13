//! Validates the mission bridge against every `MTBL` table in the archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_mission:: -- --ignored --nocapture
//! ```
//!
//! Two things are under test and they are different. The **conversion** must
//! carry every authored record across without an unrecognised enumerant, which
//! is a claim about this code. And the **structural properties** the kernel
//! relies on must actually hold in shipped data — every group having a
//! bootstrap record, every control record naming a target, every dependency
//! resolving — which are claims about the archive that the kernel would
//! otherwise be assuming.

use mercs_assets::mission;
use mercs_formats::{bwd, mtbl, prj_directory, star};
use mercs_sim::forces::Allegiance;
use mercs_sim::mission::{Reference, Requirement, can_resolve, kind};
use mercs_sim::targets::Family;
use std::collections::{BTreeMap, BTreeSet};

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

/// Collect every `MTBL` chunk in every `BWD` resource, grouped by the resource
/// that holds them — because a mission is the tables one scene loads, and
/// comparing across scenes would mix two missions together.
fn tables_by_resource(bytes: &[u8]) -> BTreeMap<String, Vec<mtbl::MissionTable>> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let names: BTreeMap<u16, String> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.clone()))
        .collect();
    let mut found: BTreeMap<String, Vec<mtbl::MissionTable>> = BTreeMap::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != "MTBL" {
                continue;
            }
            let Ok(body) = bwd::chunk_bytes(content, chunk) else {
                continue;
            };
            // The MTBL header **is** the BWD chunk header: the tag and size are
            // shared, so the whole chunk is the record and not its body.
            if let Ok(table) = mtbl::parse(body) {
                found
                    .entry(
                        names
                            .get(&entry.id)
                            .cloned()
                            .unwrap_or_else(|| format!("#{}", entry.id)),
                    )
                    .or_default()
                    .push(table);
            }
        }
    }
    found
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_authored_mission_table_converts_and_holds_its_structure() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let by_resource = tables_by_resource(&bytes);
    assert!(
        !by_resource.is_empty(),
        "the archive should hold mission tables"
    );

    let mut tables = 0usize;
    let mut records = 0usize;
    let mut kinds: BTreeMap<u32, usize> = BTreeMap::new();
    let mut requirements: BTreeMap<&str, usize> = BTreeMap::new();
    let mut unknown_enumerants = 0usize;
    let mut controls_without_a_target = Vec::new();
    let mut groups_without_a_bootstrap = Vec::new();
    let mut unresolvable_stars = Vec::new();
    let mut dangling_dependencies = Vec::new();
    let mut dangling_controls = Vec::new();

    for (resource, mission_tables) in &by_resource {
        let (spec, report) = mission::mission_from_tables(mission_tables);
        tables += mission_tables.len();
        unknown_enumerants += report.unknown_visibility.len()
            + report.unknown_dependency_mode.len()
            + report.unknown_requirement.len()
            + report.unknown_relations.len();
        for index in &report.controls_without_a_target {
            controls_without_a_target.push(format!("{resource} record {index}"));
        }

        let groups: BTreeSet<i32> = spec.stars.iter().map(|s| s.group_index).collect();
        let sizes: BTreeMap<i32, usize> = spec
            .stars
            .iter()
            .map(|s| (s.group_index, s.objectives.len()))
            .collect();

        for star in &spec.stars {
            records += star.objectives.len();
            if !star
                .objectives
                .iter()
                .any(|o| o.kind_mask & kind::BOOTSTRAP != 0)
            {
                groups_without_a_bootstrap.push(format!("{resource}/{}", star.group_index));
            }
            if !can_resolve(star) {
                unresolvable_stars.push(format!("{resource}/{}", star.group_index));
            }
            for objective in &star.objectives {
                *kinds.entry(objective.kind_mask).or_default() += 1;
                if objective.kind_mask & kind::ACTOR_POSITION_EFFECT != 0 {
                    println!(
                        "kind 0x1000 (the scripted nuke): {resource} group {} record {:?}",
                        star.group_index, objective.control_target
                    );
                }
                *requirements
                    .entry(match objective.requirement {
                        Requirement::Mandatory => "mandatory",
                        Requirement::Optional => "optional",
                        Requirement::Neither => "neither",
                    })
                    .or_default() += 1;

                let resolves = |reference: Reference| {
                    groups.contains(&(reference.group as i32))
                        && sizes
                            .get(&(reference.group as i32))
                            .is_some_and(|size| (reference.record as usize) < *size)
                };
                for dependency in &objective.dependencies {
                    if !resolves(dependency.reference) {
                        dangling_dependencies.push(format!("{resource}/{}", star.group_index));
                    }
                }
                if let Some(target) = objective.control_target {
                    if !resolves(target) {
                        dangling_controls.push(format!("{resource}/{}", star.group_index));
                    }
                }
            }
        }
    }

    println!("scenes with mission tables : {}", by_resource.len());
    println!("tables                     : {tables}");
    println!("objective records          : {records}");
    println!("requirement split          : {requirements:?}");
    println!("distinct kind masks        : {}", kinds.len());
    println!(
        "groups without a bootstrap : {}",
        groups_without_a_bootstrap.len()
    );
    println!("stars that cannot resolve  : {}", unresolvable_stars.len());
    println!(
        "dangling dependencies      : {}",
        dangling_dependencies.len()
    );
    println!("dangling control targets   : {}", dangling_controls.len());

    // --- the cross-check ---------------------------------------------------
    //
    // `bwd-mtbl.md` publishes a count per kind bit, reached through a different
    // reader. Reproducing them exactly is a genuine cross-check rather than
    // this code confirming itself, and it is sharper than a total: a reader
    // that mixed two bits up would still get the total right.
    //
    // Their sum is 3,231, which is also the record count — so every record sets
    // exactly one of these bits, and the 533 bootstrap records are one per
    // table. Neither of those is stated in the specification and both fall out.
    let published: &[(u32, usize)] = &[
        (kind::TARGET_STATUS, 0),
        (kind::ALL_TARGETS_PASS, 907),
        (kind::PROTECT_TARGETS, 158),
        (kind::TARGETS_DISCOVERED, 52),
        (kind::BOOTSTRAP, 533),
        (kind::GROUP_DISCOVERY, 0),
        (kind::REACH_TARGET, 483),
        (0x00_0200, 219),
        (0x00_0400, 190),
        (0x00_0800, 48),
        (0x00_1000, 8),
        (kind::LEAVE_AREA, 187),
        (kind::CONTROL_GROUP_SUCCEEDS, 34),
        (kind::CONTROL_GROUP_FAILS, 126),
        (kind::CONTROL_TOGGLE_VISIBILITY, 56),
        (kind::CONTROL_OBJECTIVE_FAILS, 84),
        (kind::CONTROL_OBJECTIVE_SUCCEEDS, 146),
        (kind::CONTROL_GROUP_RESETS, 0),
        (kind::CONTROL_OBJECTIVE_RESETS, 0),
    ];
    let mut mismatches = Vec::new();
    let mut published_total = 0usize;
    for (bit, expected) in published {
        published_total += expected;
        let counted: usize = kinds
            .iter()
            .filter(|(mask, _)| *mask & bit != 0)
            .map(|(_, count)| count)
            .sum();
        println!("  kind {bit:#08x}: {counted:>4} against a published {expected}");
        if counted != *expected {
            mismatches.push(format!("{bit:#08x}: {counted} against {expected}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "the per-kind counts must reproduce the published table: {mismatches:?}"
    );
    assert_eq!(
        published_total, records,
        "the published counts sum to the record count, so every record sets \
         exactly one classified bit"
    );
    assert_eq!(
        kinds
            .iter()
            .filter(|(mask, _)| *mask & kind::BOOTSTRAP != 0)
            .map(|(_, count)| count)
            .sum::<usize>(),
        tables,
        "one bootstrap record per table"
    );

    // --- claims about this code -------------------------------------------
    assert_eq!(
        unknown_enumerants, 0,
        "every authored visibility, mode, requirement and relation must be one \
         this reader knows; {unknown_enumerants} were not"
    );
    // **Two control records name nothing to act on**, out of 446. The absent
    // sentinel is authored rather than corrupt -- `bwd-mtbl.md` documents `-1`
    // as meaning absent -- so these are control records that perform no
    // control. Reported and pinned rather than asserted to zero, because zero
    // is not the truth and a bound that moves is worth noticing.
    println!("controls with no target    : {controls_without_a_target:?}");
    assert_eq!(
        controls_without_a_target.len(),
        2,
        "the archive authors exactly two targetless control records; a change          here is a finding: {controls_without_a_target:?}"
    );

    // --- claims about the archive, which the kernel relies on ---------------
    //
    // These are stated as measurements rather than asserted to zero where the
    // specification does not claim they are zero. `bwd-mtbl.md` does say every
    // observed group has a bootstrap record as its first, so that one is an
    // assertion; the others are reported so a real figure exists to reason
    // about rather than an assumption.
    assert!(
        groups_without_a_bootstrap.is_empty(),
        "every observed group is documented as having a bootstrap record; {} do not: {:?}",
        groups_without_a_bootstrap.len(),
        &groups_without_a_bootstrap[..groups_without_a_bootstrap.len().min(5)]
    );
    assert!(
        requirements.get("mandatory").copied().unwrap_or(0) > 0,
        "no mandatory objective anywhere would mean no star can succeed"
    );

    // The kernel resolves references by group and index and stalls a branch it
    // cannot resolve. Shipped data never exercises that path, which is worth
    // knowing: the stall is a guard against damaged or modded data, not a
    // routine occurrence.
    assert!(
        dangling_dependencies.is_empty(),
        "{} dependencies name a record that does not exist: {:?}",
        dangling_dependencies.len(),
        &dangling_dependencies[..dangling_dependencies.len().min(5)]
    );
    assert!(
        dangling_controls.is_empty(),
        "{} control records act on something that does not exist: {:?}",
        dangling_controls.len(),
        &dangling_controls[..dangling_controls.len().min(5)]
    );

    // Every authored star can reach a terminal state on its own. The kernel
    // deliberately does not invent a vacuous success for one that cannot, and
    // this is the measurement that says the choice costs nothing on shipped
    // data while still catching a damaged table.
    assert!(
        unresolvable_stars.is_empty(),
        "{} stars have nothing mandatory and no deadline, so they can never \
         finish: {:?}",
        unresolvable_stars.len(),
        &unresolvable_stars[..unresolvable_stars.len().min(5)]
    );
}

/// The other half: objective keys binding to the world objects that registered
/// under them.
///
/// `bwd-objective-targets.md` publishes four figures from a scan that reached
/// them a different way — the registration families, the count of keyed
/// records, the count whose key resolves to a registering symbol, and the count
/// that also passes the mask intersection. Reproducing all four is the
/// cross-check; each one isolates a different step, so a reader that got the
/// key rule right and the mask rule wrong still fails.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn objective_keys_bind_to_the_targets_the_archive_registers() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");

    // Every registration in the archive, under the key it binds with. A
    // resource's own registrations split across two keys: its name, and the
    // reserved `$` for records after its own MTBL chunk.
    let mut registrations: BTreeMap<String, Vec<mission::Registration>> = BTreeMap::new();
    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    let mut total = 0usize;
    for symbol in &group.symbols {
        let Some(entry) = group.resources.iter().find(|e| e.id == symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        for (key, registration) in mission::registrations_from_bwd(content, &symbol.name) {
            total += 1;
            *families
                .entry(match registration.family {
                    Family::StaticWorldObject => "static object",
                    Family::NavigationMarker => "navigation",
                    Family::Actor => "actor",
                })
                .or_default() += 1;
            registrations.entry(key).or_default().push(registration);
        }
    }
    println!("registrations              : {total}");
    println!("by family                  : {families:?}");

    // The published family counts, from a scan of all 2,569 BWD symbols. The
    // three sum to the total with no residue, which the specification states
    // and this reproduces.
    assert_eq!(families.get("static object").copied(), Some(1_826));
    assert_eq!(families.get("navigation").copied(), Some(966));
    assert_eq!(families.get("actor").copied(), Some(469));
    assert_eq!(total, 3_261, "the three families must sum with no residue");

    // Now the join, over every table in the archive.
    let mut keyed = 0usize;
    let mut resolved = 0usize;
    let mut compatible = 0usize;
    let mut refused_handles = 0usize;
    for (_, tables) in tables_by_resource(&bytes) {
        for table in &tables {
            let (star, _) = mission::star_from_mtbl(table);
            let keys = mission::keys_from_mtbl(table);
            let (bound, report) = mission::bind_star_targets(&star, &keys, &registrations);
            refused_handles += report.refused_handles;
            keyed += star.objectives.len() - report.unkeyed.len();
            resolved += star.objectives.len() - report.unkeyed.len() - report.unresolved_keys.len();
            compatible += bound
                .iter()
                .enumerate()
                .filter(|(index, targets)| {
                    !targets.is_empty()
                        && !report.unkeyed.contains(index)
                        && !report.unresolved_keys.contains(index)
                })
                .count();
        }
    }
    println!("records with a binding key : {keyed}");
    println!("keys resolving to a symbol : {resolved}");
    println!("also passing the mask join : {compatible}");
    println!("handles refused at forty   : {refused_handles}");

    // The three published join figures. Each isolates a different step: the
    // key rule, the symbol lookup, and the mask intersection.
    assert_eq!(
        keyed, 2_640,
        "records with a nonempty, non-Null key; empty and `Null` both mean no \
         binding and a reader that treated `Null` as a name would over-count"
    );
    assert_eq!(
        resolved, 2_249,
        "keys resolving to a BWD symbol that registers targets, within the PRJ \
         alone; the rest are consistent with loose installed BWDs and \
         dynamically supplied random-mission resources"
    );
    assert_eq!(
        compatible, 2_222,
        "and passing the normalised-mask intersection; the 27 that resolve but \
         do not are mainly control records reusing a resource-shaped name"
    );

    // **Six registrations are dropped at the forty-handle limit.** The limit is
    // real and shipped data reaches it, so an implementation that grew the list
    // instead would bind six targets the original never did — and those
    // objectives would then need six more kills to complete than the original
    // asked for. Pinned, because a change here is a change in what a mission
    // requires of the player.
    assert_eq!(
        refused_handles, 6,
        "shipped data reaches the forty-handle limit exactly six times"
    );
}

/// Group identity and allegiance, against the counts `bwd-star.md` publishes.
///
/// The allegiance table is documented as **complete** — its record column sums
/// to the corpus total with no residue — so an unknown value anywhere would
/// mean either a reader fault or a specification that is not complete after
/// all. Either is worth failing over.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_star_record_yields_a_group_identity() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");

    let mut chunks = 0usize;
    let mut records = 0usize;
    let mut allegiances: BTreeMap<&str, usize> = BTreeMap::new();
    let mut teams: BTreeSet<u8> = BTreeSet::new();
    let mut formations: BTreeMap<String, usize> = BTreeMap::new();
    let mut unknown = 0usize;
    let mut out_of_range = 0usize;

    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != "STAR" {
                continue;
            }
            let Ok(body) = bwd::chunk_bytes(content, chunk) else {
                continue;
            };
            let Ok(table) = star::parse(body) else {
                continue;
            };
            chunks += 1;
            let (forces, report) = mission::forces_from_star(&table);
            unknown += report.unknown_allegiance.len();
            out_of_range += report.team_out_of_range.len();
            for force in &forces {
                records += 1;
                teams.insert(force.identity.team);
                *allegiances
                    .entry(match force.identity.allegiance {
                        Allegiance::PlayerAligned => "player-aligned",
                        Allegiance::Opposing => "opposing",
                        Allegiance::Neutral => "neutral",
                    })
                    .or_default() += 1;
                *formations
                    .entry(force.formation.to_ascii_lowercase())
                    .or_default() += 1;
            }
        }
    }

    println!("STAR chunks                : {chunks}");
    println!("records                    : {records}");
    println!("allegiance split           : {allegiances:?}");
    println!("team identities            : {teams:?}");
    println!("distinct formations        : {}", formations.len());
    println!("records using `star`       : {:?}", formations.get("star"));

    // The published figures, from a scan that reached them another way.
    assert_eq!(chunks, 108);
    assert_eq!(records, 537);
    assert_eq!(allegiances.get("player-aligned").copied(), Some(151));
    assert_eq!(allegiances.get("opposing").copied(), Some(376));
    assert_eq!(allegiances.get("neutral").copied(), Some(10));
    assert_eq!(formations.len(), 17, "case-insensitive formation namespace");
    assert_eq!(formations.get("star").copied(), Some(504));

    // The allegiance table is documented as complete, so nothing may fall
    // outside it — and the team identity doubles as the camouflage index, so
    // anything outside `0..=7` would index past an eight-entry table.
    assert_eq!(unknown, 0, "the published allegiance table is complete");
    assert_eq!(
        out_of_range, 0,
        "team identities index the camouflage table"
    );
    assert!(
        teams.iter().all(|team| *team < 8),
        "team identities are confined to 0 through 7: {teams:?}"
    );
}
