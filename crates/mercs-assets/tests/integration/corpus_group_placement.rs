//! Checks the recovered actor-placement chain against the whole archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_group_placement:: -- --ignored --nocapture
//! ```
//!
//! An actor spawn carries no coordinate. What it carries is a group, an anchor
//! flag and a role, and the group is placed as a unit at a navigation marker
//! with every member falling into a slot of a `FTBL` formation template. See
//! `docs/behavior/group-placement-and-formations.md`.
//!
//! Every assertion here is over the whole `BWD` group, and each one is a claim
//! the specification makes. Where the corpus cannot settle something the test
//! reports the measurement instead of asserting a number, and says so.

use mercs_formats::{bwd, formation, prj_directory, star};
use std::collections::{BTreeMap, BTreeSet};

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

/// One resource's worth of the records this test joins.
struct Resource {
    name: String,
    spawns: Vec<bwd::ActorSpawnRecord>,
    formations: Vec<formation::FormationTable>,
    stars: Vec<star::StarRecord>,
    markers: Vec<bwd::NavigationMarkerRecord>,
}

fn resources(bytes: &[u8]) -> Vec<Resource> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let names: BTreeMap<u16, String> = group
        .symbols
        .iter()
        .map(|symbol| (symbol.resource_id, symbol.name.clone()))
        .collect();
    let mut resources = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let name = names
            .get(&entry.id)
            .cloned()
            .unwrap_or_else(|| format!("#{}", entry.id));
        let spawns = bwd::actor_spawn_records(content, &file).expect("spawn records should read");
        let markers = bwd::navigation_markers(content, &file).expect("marker records should read");
        let mut formations = Vec::new();
        let mut stars = Vec::new();
        for chunk in &file.chunks {
            let chunk_bytes = bwd::chunk_bytes(content, chunk).expect("chunk should be in bounds");
            match chunk.tag.as_str() {
                formation::FORMATION_TAG => formations.push(
                    formation::parse(chunk_bytes, chunk.offset)
                        .unwrap_or_else(|error| panic!("{name} has an unreadable FTBL: {error}")),
                ),
                "STAR" => stars.extend(
                    star::parse(chunk_bytes)
                        .unwrap_or_else(|error| panic!("{name} has an unreadable STAR: {error}"))
                        .records,
                ),
                _ => {}
            }
        }
        resources.push(Resource {
            name,
            spawns,
            formations,
            stars,
            markers,
        });
    }
    resources
}

/// Every `FTBL` in the archive reads, and its slot count is inside what the
/// loader accepts.
///
/// The formation namespace is the join between a `STAR` record and a member's
/// position, so a name a `STAR` uses with no template behind it would leave a
/// group with no formation at all.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn every_formation_a_star_names_has_a_template_behind_it() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = resources(&bytes);

    let mut templates: BTreeMap<String, usize> = BTreeMap::new();
    let mut slot_counts: BTreeMap<usize, usize> = BTreeMap::new();
    let mut chunk_total = 0;
    let mut resources_with_a_template = 0;
    for resource in &resources {
        if !resource.formations.is_empty() {
            resources_with_a_template += 1;
        }
        for table in &resource.formations {
            chunk_total += 1;
            *templates
                .entry(table.name.to_ascii_lowercase())
                .or_default() += 1;
            *slot_counts.entry(table.slots.len()).or_default() += 1;
            assert!(
                table.slots.len() <= formation::FORMATION_SLOT_CAPACITY,
                "{} declares {} slots",
                resource.name,
                table.slots.len()
            );
        }
    }

    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    for resource in &resources {
        for record in &resource.stars {
            *named
                .entry(record.formation_name.to_ascii_lowercase())
                .or_default() += 1;
        }
    }

    println!("FTBL chunks: {chunk_total} across {resources_with_a_template} resources");
    println!("distinct template names: {}", templates.len());
    println!("slot-count distribution: {slot_counts:?}");
    println!("distinct formation names STAR uses: {}", named.len());

    assert!(
        chunk_total > 0,
        "the archive must define the formations its STAR records name"
    );

    let unresolved: Vec<(String, usize)> = named
        .iter()
        .filter(|(name, _)| !templates.contains_key(*name))
        .map(|(name, count)| (name.clone(), *count))
        .collect();
    println!("STAR formation names with no FTBL template: {unresolved:?}");

    // Exactly one name in the archive is used and never defined, and the
    // consequence matters: the lookup fails silently, leaving the group's
    // formation storage as it was found, so every member of that group takes the
    // anchor's own offset. The number is asserted rather than the emptiness,
    // because a reader that quietly resolved it would hide an authoring defect
    // and a reader that rejected it would refuse a shipped mission.
    assert_eq!(
        unresolved,
        vec![("line".to_owned(), 1)],
        "the shipped set of formation names with no template has changed"
    );

    // 24 names are defined and 17 are used, so a template may exist with nothing
    // naming it. Duplicates matter in the other direction: the loader appends and
    // the lookup takes the first match, so a later duplicate is shadowed.
    let duplicated: Vec<(&String, &usize)> =
        templates.iter().filter(|(_, count)| **count > 1).collect();
    println!("template names defined more than once: {duplicated:?}");
}

/// The second name a spawn carries resolves in the `MEK` group.
///
/// The record names a chassis `BWD` at `+0x24` and something else at `+0x2D`,
/// and the two namespaces are known not to share symbols — `ANI00STD` against
/// `ANIHILAT`. If the second name is a `MEK` symbol then the binding from a
/// configuration to its chassis is authored here rather than needing to be
/// guessed from a name prefix.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn resolves_the_second_spawn_name_against_the_mek_group() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = resources(&bytes);
    let mek = prj_directory::parse_group(&bytes, "MEK").expect("MEK group should parse");
    let symbols: BTreeSet<String> = mek
        .symbols
        .iter()
        .map(|symbol| symbol.name.to_ascii_uppercase())
        .collect();
    let bwd = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");
    let chassis: BTreeSet<String> = bwd
        .symbols
        .iter()
        .map(|symbol| symbol.name.to_ascii_uppercase())
        .collect();

    let mut pairs: BTreeSet<(String, String)> = BTreeSet::new();
    for resource in &resources {
        for spawn in &resource.spawns {
            pairs.insert((
                spawn.resource_name.to_ascii_uppercase(),
                spawn.configuration_name.to_ascii_uppercase(),
            ));
        }
    }

    let unresolved_configuration: Vec<&(String, String)> = pairs
        .iter()
        .filter(|(_, configuration)| !symbols.contains(configuration))
        .collect();
    let unresolved_chassis: Vec<&(String, String)> = pairs
        .iter()
        .filter(|(resource, _)| !chassis.contains(resource))
        .collect();

    println!("{} distinct (chassis, configuration) pairs", pairs.len());
    println!("{} MEK symbols in the archive", symbols.len());
    println!("configurations that are not MEK symbols: {unresolved_configuration:?}");
    println!("chassis names that are not BWD symbols: {unresolved_chassis:?}");

    let sharing_a_prefix = pairs
        .iter()
        .filter(|(resource, configuration)| {
            resource.len() >= 3 && configuration.len() >= 3 && resource[..3] == configuration[..3]
        })
        .count();
    println!(
        "pairs whose first three letters agree: {sharing_a_prefix} of {}",
        pairs.len()
    );

    assert!(
        unresolved_chassis.is_empty(),
        "the first name must be a BWD symbol: {unresolved_chassis:?}"
    );
    assert!(
        unresolved_configuration.is_empty(),
        "the second name must be a MEK symbol: {unresolved_configuration:?}"
    );
}

/// The distribution of a formation slot's third component, the heading.
///
/// It matters because the placement path writes it into a member's Y rotation
/// **without composing it with the group's heading**, so a slot authoring zero
/// leaves that member facing world `+Z` however the group was turned. Whether
/// that is the original's behaviour or a misread of the placement call is a
/// question the corpus can inform: a field that is zero everywhere makes the two
/// readings differ only in effect, and a field with authored values constrains
/// what it can mean.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn profiles_the_formation_slot_heading() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = resources(&bytes);

    let mut slots = 0;
    let mut nonzero = 0;
    let mut whole_degrees = 0;
    let mut distinct: BTreeSet<i32> = BTreeSet::new();
    let mut templates_with_any_nonzero = 0;
    let mut names_with_nonzero: BTreeSet<String> = BTreeSet::new();
    for resource in &resources {
        for table in &resource.formations {
            let mut any = false;
            for slot in &table.slots {
                slots += 1;
                distinct.insert(slot.heading_16_16);
                if slot.heading_16_16 != 0 {
                    nonzero += 1;
                    any = true;
                }
                if slot.heading_16_16 % 65_536 == 0 {
                    whole_degrees += 1;
                }
            }
            if any {
                templates_with_any_nonzero += 1;
                names_with_nonzero.insert(table.name.to_ascii_lowercase());
            }
        }
    }

    println!("{slots} slots across every FTBL, {nonzero} with a nonzero heading");
    println!("templates with any nonzero heading: {templates_with_any_nonzero}");
    println!("their names: {names_with_nonzero:?}");
    println!("whole multiples of 65536: {whole_degrees} of {slots}");
    println!(
        "as degrees: {:?}",
        distinct
            .iter()
            .map(|value| *value as f32 / 65_536.0)
            .collect::<Vec<f32>>()
    );

    assert!(slots > 0, "the archive must define formation slots");
}

/// The formation template capacity and the group member array are both eight
/// wide, and the loader's leader branch writes slot four unconditionally.
///
/// A roster of more than five spawns would therefore have an ordinary member
/// land on the leader's slot. This asserts the corpus never reaches that.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn no_roster_can_collide_with_the_leader_slot() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = resources(&bytes);

    const LEADER_SLOT: usize = 4;
    let mut largest = 0;
    let mut widest = String::new();
    let mut sizes: BTreeMap<usize, usize> = BTreeMap::new();
    for resource in &resources {
        if resource.spawns.is_empty() {
            continue;
        }
        *sizes.entry(resource.spawns.len()).or_default() += 1;
        if resource.spawns.len() > largest {
            largest = resource.spawns.len();
            widest = resource.name.clone();
        }
    }
    println!("roster-size distribution: {sizes:?}");
    println!("largest roster: {largest} in {widest}");
    assert!(
        largest <= LEADER_SLOT + 1,
        "a roster of {largest} spawns in {widest} would assign an ordinary member the leader's slot"
    );
}

/// A group is positioned relative to its formation anchor, and the runtime reads
/// the anchor's composed transform while placing members in creation order.
///
/// A member created before the anchor would therefore be transformed by the
/// anchor's stale matrix. The defect is unreachable exactly when the anchor is
/// the first spawn of its roster, so that is what this measures. It reports
/// rather than asserts where the corpus disagrees, because the reading of the
/// order is what would be wrong in that case.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn profiles_the_anchor_flag_and_the_role_byte() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = resources(&bytes);

    let mut spawn_total = 0;
    let mut rosters = 0;
    let mut anchors = 0;
    let mut anchors_per_roster: BTreeMap<usize, usize> = BTreeMap::new();
    let mut anchor_positions: BTreeMap<usize, usize> = BTreeMap::new();
    let mut roles: BTreeMap<u8, usize> = BTreeMap::new();
    let mut groups: BTreeMap<u8, usize> = BTreeMap::new();
    let mut clamped = 0;
    let mut unread_0f: BTreeSet<u8> = BTreeSet::new();
    let mut tail_not_zero = 0;
    let mut configuration_names: BTreeSet<String> = BTreeSet::new();
    let mut resource_names: BTreeSet<String> = BTreeSet::new();

    for resource in &resources {
        if resource.spawns.is_empty() {
            continue;
        }
        rosters += 1;
        let mut in_this_roster = 0;
        for (position, spawn) in resource.spawns.iter().enumerate() {
            spawn_total += 1;
            *roles.entry(spawn.role).or_default() += 1;
            *groups.entry(spawn.authored_group_index).or_default() += 1;
            if spawn.effective_group_index() != spawn.authored_group_index {
                clamped += 1;
            }
            unread_0f.insert(spawn.unread_0f);
            if !spawn.unread_tail_all_zero {
                tail_not_zero += 1;
            }
            resource_names.insert(spawn.resource_name.to_ascii_uppercase());
            configuration_names.insert(spawn.configuration_name.to_ascii_uppercase());
            if spawn.formation_anchor {
                anchors += 1;
                in_this_roster += 1;
                *anchor_positions.entry(position).or_default() += 1;
            }
        }
        *anchors_per_roster.entry(in_this_roster).or_default() += 1;
    }

    println!("{spawn_total} spawns across {rosters} rosters");
    println!("anchors: {anchors}");
    println!("anchors per roster: {anchors_per_roster:?}");
    println!("anchor position within its roster: {anchor_positions:?}");
    println!("role byte: {roles:?}");
    println!("authored group index: {groups:?}");
    println!("group indices needing the clamp: {clamped}");
    println!("distinct +0x0F values: {unread_0f:?}");
    println!("records whose unread tail is not zero: {tail_not_zero}");
    println!(
        "distinct resource names: {}, distinct configuration names: {}",
        resource_names.len(),
        configuration_names.len()
    );

    assert_eq!(
        clamped, 0,
        "no shipped spawn should need the out-of-range group clamp"
    );
    assert!(
        *groups.keys().next_back().expect("at least one group") < bwd::GROUP_TABLE_CAPACITY,
        "authored groups must fit the runtime table"
    );
}

/// The marker a group is placed at supplies its heading from `NAVP +0x14`,
/// divided by `65536`.
///
/// That field previously had one recovered consumer, a HUD path, which was not
/// enough to name it. The placement path is a second, and it settles what the
/// value is. This reports the authored distribution so the specification can
/// state whether shipped data exercises a nonzero heading at all.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn profiles_the_marker_heading_field() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = resources(&bytes);

    let mut total = 0;
    let mut nonzero = 0;
    let mut whole_degrees = 0;
    let mut distinct: BTreeSet<i32> = BTreeSet::new();
    let mut minimum = i32::MAX;
    let mut maximum = i32::MIN;
    for resource in &resources {
        for marker in &resource.markers {
            total += 1;
            let value = marker.scalar_16_16;
            distinct.insert(value);
            minimum = minimum.min(value);
            maximum = maximum.max(value);
            if value != 0 {
                nonzero += 1;
            }
            if value % 65_536 == 0 {
                whole_degrees += 1;
            }
        }
    }

    println!("{total} markers, {nonzero} with a nonzero +0x14");
    println!("distinct values: {}", distinct.len());
    println!("range: {minimum} to {maximum}");
    println!("values that are whole multiples of 65536: {whole_degrees} of {total}");
    if nonzero > 0 {
        println!(
            "as degrees: {:?}",
            distinct
                .iter()
                .map(|value| *value as f32 / 65_536.0)
                .collect::<Vec<f32>>()
        );
    }

    assert!(total > 0, "the archive must contain navigation markers");
}
