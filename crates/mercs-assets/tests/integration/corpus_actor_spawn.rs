//! Locates the position fields of the `GPS\0` actor spawn record.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_actor_spawn:: -- --ignored --nocapture
//! ```
//!
//! The spawn record is a uniform 100 bytes and only its flag word, its two
//! names, its resource reference and its objective-kind mask are attributed.
//! Where an actor stands is not, and that is what blocks instantiating a
//! populated world.
//!
//! This walks every record and reports, per four-byte offset, what the field
//! looks like across the corpus. A coordinate triple should announce itself:
//! three adjacent `i32` fields whose values span a world's worth of range, vary
//! across records, and are not dominated by one repeated value. The navigation
//! markers are the control — their coordinates are recovered, so whatever
//! signature they show is the signature to look for.

use mercs_formats::{bwd, prj_directory};
use std::collections::BTreeSet;

const SPAWN_CHUNK_LEN: usize = 100;

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

/// Every `GPS\0` chunk body in the archive.
fn spawn_chunks(bytes: &[u8]) -> Vec<Vec<u8>> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let mut chunks = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != "GPS\0" {
                continue;
            }
            let start = chunk.offset as usize;
            let end = start + SPAWN_CHUNK_LEN;
            if end <= content.len() {
                chunks.push(content[start..end].to_vec());
            }
        }
    }
    chunks
}

/// Where one `GPS\0` chunk sits relative to the block placement language.
struct SpawnScope {
    resource: String,
    /// Block nesting depth at the spawn, counting from zero for unscoped.
    depth: usize,
    /// The tag immediately preceding it, which is what a positional convention
    /// would key on.
    preceded_by: String,
}

/// Walk every resource's chunk sequence and place each spawn in block scope.
fn spawn_scopes(bytes: &[u8]) -> Vec<SpawnScope> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let names: std::collections::BTreeMap<u16, String> = group
        .symbols
        .iter()
        .map(|symbol| (symbol.resource_id, symbol.name.clone()))
        .collect();

    let mut scopes = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let resource = names
            .get(&entry.id)
            .cloned()
            .unwrap_or_else(|| format!("#{}", entry.id));

        let mut depth = 0usize;
        let mut previous = String::new();
        for chunk in &file.chunks {
            match chunk.tag.as_str() {
                "BLK\0" => depth += 1,
                "ENDB" => depth = depth.saturating_sub(1),
                "GPS\0" => scopes.push(SpawnScope {
                    resource: resource.clone(),
                    depth,
                    preceded_by: previous.clone(),
                }),
                _ => {}
            }
            previous = chunk.tag.clone();
        }
    }
    scopes
}

/// Every navigation marker's coordinates, as the control sample.
fn marker_coordinates(bytes: &[u8]) -> Vec<[i32; 3]> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let mut coordinates = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(markers) = bwd::navigation_markers(content, &file) else {
            continue;
        };
        for marker in markers {
            coordinates.push([marker.position_x, marker.position_y, marker.position_z]);
        }
    }
    coordinates
}

struct FieldSummary {
    offset: usize,
    distinct: usize,
    min: i32,
    max: i32,
    zero: usize,
    /// The most common value and how often it occurs.
    modal: (i32, usize),
}

fn summarise(chunks: &[Vec<u8>], offset: usize) -> FieldSummary {
    let mut values = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        let word = i32::from_le_bytes(chunk[offset..offset + 4].try_into().unwrap());
        values.push(word);
    }
    let distinct: BTreeSet<i32> = values.iter().copied().collect();
    let zero = values.iter().filter(|value| **value == 0).count();

    let mut sorted = values.clone();
    sorted.sort_unstable();
    let mut modal = (0i32, 0usize);
    let mut index = 0;
    while index < sorted.len() {
        let value = sorted[index];
        let mut run = 0;
        while index + run < sorted.len() && sorted[index + run] == value {
            run += 1;
        }
        if run > modal.1 {
            modal = (value, run);
        }
        index += run;
    }

    FieldSummary {
        offset,
        distinct: distinct.len(),
        min: *sorted.first().unwrap_or(&0),
        max: *sorted.last().unwrap_or(&0),
        zero,
        modal,
    }
}

/// Prints a per-offset profile of the spawn record beside the marker control.
///
/// It asserts only the two facts already established — the record count and its
/// uniform length — so that it reports rather than presumes. Reading the table
/// is the point; a premature assertion about which offsets are coordinates
/// would be the hypothesis and the test at once.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn profiles_the_actor_spawn_record_against_the_marker_control() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ not set; skipping");
        return;
    };

    let chunks = spawn_chunks(&bytes);
    assert_eq!(chunks.len(), 469, "the published spawn record count");
    assert!(chunks.iter().all(|chunk| chunk.len() == SPAWN_CHUNK_LEN));

    let markers = marker_coordinates(&bytes);
    let flat: Vec<i32> = markers.iter().flatten().copied().collect();
    let marker_min = flat.iter().copied().min().unwrap_or(0);
    let marker_max = flat.iter().copied().max().unwrap_or(0);
    let marker_distinct: BTreeSet<i32> = flat.iter().copied().collect();
    println!(
        "CONTROL|markers={}|coordinate_span={marker_min}..{marker_max}|distinct={}",
        markers.len(),
        marker_distinct.len()
    );

    println!(
        "--- GPS\\0 per-offset profile over {} records ---",
        chunks.len()
    );
    for offset in (0..SPAWN_CHUNK_LEN - 3).step_by(4) {
        let summary = summarise(&chunks, offset);
        // A field that is almost always the same value, or almost always zero,
        // is not a coordinate. Reporting the ratio rather than filtering keeps
        // the whole record visible.
        println!(
            "OFFSET|+0x{:02x}|distinct={:>4}|min={:>12}|max={:>12}|zero={:>4}|modal={} x{}",
            summary.offset,
            summary.distinct,
            summary.min,
            summary.max,
            summary.zero,
            summary.modal.0,
            summary.modal.1
        );
    }

    // The record is not uniformly 32-bit. Everything from the resource
    // reference onward is text, so the numeric region is narrow and a
    // coordinate, if there is one, has to live inside it.
    println!("--- GPS\\0 numeric region at 16-bit granularity ---");
    for offset in (8..0x24).step_by(2) {
        let mut values: Vec<i16> = chunks
            .iter()
            .map(|chunk| i16::from_le_bytes(chunk[offset..offset + 2].try_into().unwrap()))
            .collect();
        let distinct: BTreeSet<i16> = values.iter().copied().collect();
        values.sort_unstable();
        println!(
            "HALF|+0x{:02x}|distinct={:>4}|min={:>7}|max={:>7}",
            offset,
            distinct.len(),
            values.first().copied().unwrap_or(0),
            values.last().copied().unwrap_or(0)
        );
    }

    // Where the printable text begins, which bounds the numeric region.
    let printable = |offset: usize| {
        chunks
            .iter()
            .all(|chunk| matches!(chunk[offset], 0 | 0x20..=0x7e))
    };
    let text_start = (8..SPAWN_CHUNK_LEN).find(|offset| (*offset..SPAWN_CHUNK_LEN).all(printable));
    println!("TEXT_FROM|{text_start:?}");

    // The strongest candidates: three adjacent offsets whose ranges all sit
    // inside the marker coordinate span and which vary widely across records.
    println!("--- adjacent triples inside the marker coordinate span ---");
    let span = |summary: &FieldSummary| {
        summary.min >= marker_min
            && summary.max <= marker_max
            && summary.distinct > chunks.len() / 4
    };
    let mut triples = 0;
    for offset in (0..SPAWN_CHUNK_LEN - 11).step_by(4) {
        let first = summarise(&chunks, offset);
        let second = summarise(&chunks, offset + 4);
        let third = summarise(&chunks, offset + 8);
        if span(&first) && span(&second) && span(&third) {
            triples += 1;
            println!(
                "TRIPLE|+0x{:02x}..+0x{:02x}|distinct={},{},{}",
                offset,
                offset + 8,
                first.distinct,
                second.distinct,
                third.distinct
            );
        }
    }

    // --- the negative this test exists to state -------------------------
    //
    // The record carries no world coordinate. Three facts establish it, and
    // each is asserted rather than eyeballed so the claim cannot rot.

    // One: the text begins at `+0x24` and runs to the end of every record, so
    // the numeric region is the 28 bytes from `+0x08` to `+0x24`.
    assert_eq!(
        text_start,
        Some(0x24),
        "printable text should begin exactly where the resource reference does"
    );

    // Two: every halfword in that region is small. The largest magnitude across
    // all 469 records and all fourteen halfwords is well inside 16 bits.
    let widest = (8..0x24)
        .step_by(2)
        .flat_map(|offset| {
            chunks.iter().map(move |chunk| {
                i32::from(i16::from_le_bytes(
                    chunk[offset..offset + 2].try_into().unwrap(),
                ))
                .abs()
            })
        })
        .max()
        .unwrap_or(0);
    assert!(
        widest <= 20_000,
        "the numeric region's widest halfword was {widest}"
    );

    // Three: the world the markers describe is two orders of magnitude larger
    // than that, so no field in the region could express a position in it.
    let marker_reach = marker_min.abs().max(marker_max.abs());
    assert!(
        marker_reach > widest * 100,
        "marker coordinates reach {marker_reach}, spawn fields only {widest}"
    );

    // And no 32-bit triple anywhere in the record looks like a coordinate.
    assert_eq!(triples, 0, "no adjacent 32-bit triple spans the world");

    println!(
        "NEGATIVE|the GPS spawn record carries no world coordinate: \
         numeric region +0x08..+0x24, widest halfword {widest}, world reach {marker_reach}"
    );
}

/// Tests whether the block placement language is what positions an actor.
///
/// The spawn record carries no coordinate, so something else must. `GP\0\0` is
/// the sole creator of an actor slot and it lives in the resource a `GPS\0`
/// *names*, so the natural candidate is the placement context active where the
/// spawn sits — a block scope, whose world matrix already carries a translation
/// this repository computes.
///
/// The hypothesis is falsifiable in one line: if spawns sit outside block scope,
/// the block cannot be what places them.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn locates_every_actor_spawn_against_the_block_placement_language() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ not set; skipping");
        return;
    };

    let scopes = spawn_scopes(&bytes);
    assert_eq!(scopes.len(), 469, "the published spawn record count");

    let mut by_depth: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut by_predecessor: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for scope in &scopes {
        *by_depth.entry(scope.depth).or_default() += 1;
        *by_predecessor.entry(scope.preceded_by.clone()).or_default() += 1;
    }

    println!("--- spawn block-scope depth ---");
    for (depth, count) in &by_depth {
        println!("DEPTH|{depth}|{count}");
    }
    println!("--- what immediately precedes a spawn ---");
    let mut predecessors: Vec<_> = by_predecessor.iter().collect();
    predecessors.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    for (tag, count) in predecessors.iter().take(8) {
        println!("PRECEDED_BY|{}|{count}", tag.escape_debug());
    }

    let unscoped = by_depth.get(&0).copied().unwrap_or(0);
    println!("SCOPED|{}|UNSCOPED|{unscoped}", scopes.len() - unscoped);
    if unscoped > 0 {
        let example = scopes.iter().find(|scope| scope.depth == 0).unwrap();
        println!("UNSCOPED_EXAMPLE|{}", example.resource);
    }
}

/// Establishes what a spawn's resource reference actually names.
///
/// If the record is a declaration rather than a placement, what it declares
/// matters: 469 spawns resolve to only 70 distinct resources, and those
/// resources are chassis. A spawn says *what kind of actor*, by direct
/// identifier, and says nothing about where.
///
/// The placement name form was compared against these and shares nothing, but
/// that comparison is **not** asserted: `OBJ\0`'s name field is the recorded
/// hazard that begins inside the chunk and ends ten bytes past it, and a read
/// that returns nothing usable is as consistent with misreading the field as
/// with the field being empty. Only the spawn side is claimed here.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn a_spawn_reference_names_a_chassis_by_direct_identifier() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ not set; skipping");
        return;
    };

    let group = prj_directory::parse_group(bytes.as_slice(), "BWD").expect("BWD group");
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut ids: BTreeSet<i16> = BTreeSet::new();
    let mut records = 0usize;

    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != "GPS\0" {
                continue;
            }
            let start = chunk.offset as usize;
            if start + SPAWN_CHUNK_LEN > content.len() {
                continue;
            }
            let body = &content[start..start + SPAWN_CHUNK_LEN];
            records += 1;
            ids.insert(i16::from_le_bytes(body[0x0a..0x0c].try_into().unwrap()));
            let text = &body[0x24..0x30];
            let end = text.iter().position(|b| *b == 0).unwrap_or(text.len());
            let name = String::from_utf8_lossy(&text[..end])
                .trim()
                .to_ascii_uppercase();
            if !name.is_empty() {
                names.insert(name);
            }
        }
    }

    println!(
        "SPAWN_RECORDS|{records}|NAMES|{}|IDS|{}",
        names.len(),
        ids.len()
    );
    for name in names.iter().take(8) {
        println!("SPAWN_NAME|{name}");
    }

    assert_eq!(records, 469);
    // Far fewer distinct references than records: a spawn names a *kind*.
    assert_eq!(names.len(), 70, "distinct referenced resources");
    assert_eq!(ids.len(), 70, "and identifiers agree with them one for one");

    // Every identifier is a direct lookup. The `-1` and `-2` sentinels that
    // request name-based resolution are confirmed for `INCL` and the reader
    // applies the same classification here for uniformity; no shipped spawn
    // actually uses one, so that classification is untested by the archive.
    assert!(
        ids.iter().all(|id| *id >= 0),
        "no shipped spawn requests name-based resolution"
    );

    println!("FINDING|a spawn declares an actor kind by direct identifier, and no position");
}

/// Per-resource counts of the three things a placement answer must relate.
struct ResourceShape {
    name: String,
    spawns: usize,
    markers: usize,
    groups: usize,
    /// Markers by their `slot_kind`, whose values 1 and 2 no recovered
    /// consumer distinguishes.
    marker_kinds: std::collections::BTreeMap<i16, usize>,
    /// Distinct owning group indices across this resource's markers.
    marker_groups: BTreeSet<i16>,
}

fn resource_shapes(bytes: &[u8]) -> Vec<ResourceShape> {
    let group_index = prj_directory::parse_group(bytes, "BWD").expect("BWD group");
    let names: std::collections::BTreeMap<u16, String> = group_index
        .symbols
        .iter()
        .map(|symbol| (symbol.resource_id, symbol.name.clone()))
        .collect();

    let mut shapes = Vec::new();
    for entry in &group_index.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };

        let spawns = file.chunks.iter().filter(|c| c.tag == "GPS\0").count();
        let markers = bwd::navigation_markers(content, &file).unwrap_or_default();
        // A `STAR` chunk holds 0x18-byte records after the eight-byte header.
        let groups: usize = file
            .chunks
            .iter()
            .filter(|c| c.tag == "STAR")
            .map(|c| {
                let start = c.offset as usize;
                let len = if start + 8 <= content.len() {
                    u32::from_le_bytes(content[start + 4..start + 8].try_into().unwrap()) as usize
                } else {
                    0
                };
                len.saturating_sub(8) / 0x18
            })
            .sum();

        if spawns == 0 && markers.is_empty() && groups == 0 {
            continue;
        }

        let mut marker_kinds: std::collections::BTreeMap<i16, usize> =
            std::collections::BTreeMap::new();
        let mut marker_groups = BTreeSet::new();
        for marker in &markers {
            *marker_kinds.entry(marker.slot_kind).or_default() += 1;
            marker_groups.insert(marker.owning_group_index);
        }

        shapes.push(ResourceShape {
            name: names
                .get(&entry.id)
                .cloned()
                .unwrap_or_else(|| format!("#{}", entry.id)),
            spawns,
            markers: markers.len(),
            groups,
            marker_kinds,
            marker_groups,
        });
    }
    shapes
}

/// Tests whether navigation markers could be what anchors a spawned group.
///
/// The `STAR` formation is a *relative* template copied into group storage, so
/// it arranges a group without anchoring one. Markers are the world's only
/// recovered coordinate carrier and they carry an **owning group index**, which
/// makes "a group starts at the marker that owns it" the obvious shape.
///
/// Two things would have to hold: resources that spawn actors must have markers
/// at all, and their markers must name the groups that exist.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn relates_spawns_to_markers_and_groups_per_resource() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ not set; skipping");
        return;
    };

    let shapes = resource_shapes(&bytes);
    let spawning: Vec<&ResourceShape> = shapes.iter().filter(|s| s.spawns > 0).collect();
    let spawning_without_markers = spawning.iter().filter(|s| s.markers == 0).count();

    println!(
        "RESOURCES|with_spawns={}|of_those_without_markers={}",
        spawning.len(),
        spawning_without_markers
    );

    let mut kinds: std::collections::BTreeMap<i16, usize> = std::collections::BTreeMap::new();
    for shape in &shapes {
        for (kind, count) in &shape.marker_kinds {
            *kinds.entry(*kind).or_default() += count;
        }
    }
    println!("--- marker slot_kind across the archive ---");
    for (kind, count) in &kinds {
        println!("SLOT_KIND|{kind}|{count}");
    }

    println!("--- a sample of spawning resources ---");
    for shape in spawning.iter().take(4) {
        println!(
            "SHAPE|{}|spawns={}|markers={}|groups={}|marker_groups={:?}",
            shape.name, shape.spawns, shape.markers, shape.groups, shape.marker_groups
        );
    }

    // A three-way census. If a group were anchored by a marker it owns, some
    // resource would have to carry both; none does.
    let holds = |shape: &ResourceShape| (shape.spawns > 0, shape.markers > 0, shape.groups > 0);
    let mut census: std::collections::BTreeMap<(bool, bool, bool), usize> =
        std::collections::BTreeMap::new();
    for shape in &shapes {
        *census.entry(holds(shape)).or_default() += 1;
    }
    println!("--- resources by what they carry (spawns, markers, groups) ---");
    for ((spawns, markers, groups), count) in &census {
        println!("CENSUS|spawns={spawns}|markers={markers}|groups={groups}|resources={count}");
    }

    // Every class is pure: no resource carries two of the three.
    let mixed: usize = census
        .iter()
        .filter(|((spawns, markers, groups), _)| {
            usize::from(*spawns) + usize::from(*markers) + usize::from(*groups) > 1
        })
        .map(|(_, count)| *count)
        .sum();
    assert_eq!(
        mixed, 0,
        "spawns, markers and group records never share a resource"
    );
    println!("NEGATIVE|no resource carries two of spawns, markers and group records");
}

/// Establishes that a spawn-bearing resource is a group **roster**.
///
/// The three negatives said what a spawn is not. This says what it is. Every
/// resource holding spawns holds no navigation marker and no `STAR` record, and
/// every resource holding those holds no spawn — the two are disjoint classes,
/// not two halves of one description. A roster names the chassis a group is
/// made of and nothing about where the group stands, which is why no amount of
/// looking inside the record was going to produce a coordinate.
///
/// The chain that remains unfollowed is which scene includes which roster and
/// what anchors the group once it has.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn a_spawn_bearing_resource_is_a_roster_not_a_scene() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ not set; skipping");
        return;
    };

    let shapes = resource_shapes(&bytes);
    let spawning: Vec<&ResourceShape> = shapes.iter().filter(|s| s.spawns > 0).collect();
    let scened: Vec<&ResourceShape> = shapes.iter().filter(|s| s.spawns == 0).collect();

    assert_eq!(spawning.len(), 316, "resources that hold spawns");
    assert!(
        spawning.iter().all(|s| s.markers == 0 && s.groups == 0),
        "a roster carries no marker and no group record"
    );
    assert!(
        scened.iter().all(|s| s.spawns == 0),
        "and the resources that do are not rosters"
    );

    // A roster is small: a lance, not a scene.
    let largest = spawning.iter().map(|s| s.spawns).max().unwrap_or(0);
    let total: usize = spawning.iter().map(|s| s.spawns).sum();
    println!(
        "ROSTERS|{}|spawns={total}|largest={largest}|mean={:.2}",
        spawning.len(),
        total as f64 / spawning.len() as f64
    );
    assert_eq!(total, 469);
    assert!(largest <= 12, "the largest roster held {largest}");

    // Who includes a roster, and does anything?
    let group_index = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let names: std::collections::BTreeMap<u16, String> = group_index
        .symbols
        .iter()
        .map(|symbol| (symbol.resource_id, symbol.name.clone()))
        .collect();
    let roster_names: BTreeSet<String> = spawning
        .iter()
        .map(|shape| shape.name.to_ascii_uppercase())
        .collect();

    let mut including: BTreeSet<String> = BTreeSet::new();
    let mut includes_seen = 0usize;
    for entry in &group_index.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(references) = bwd::resource_references(content, &file) else {
            continue;
        };
        let holder = names
            .get(&entry.id)
            .cloned()
            .unwrap_or_default()
            .to_ascii_uppercase();
        for reference in references {
            if reference.kind != bwd::ReferenceKind::Include {
                continue;
            }
            includes_seen += 1;
            if roster_names.contains(&reference.name.to_ascii_uppercase()) {
                including.insert(holder.clone());
            }
        }
    }

    println!(
        "INCLUDES|total={includes_seen}|resources_including_a_roster={}",
        including.len()
    );
    for name in including.iter().take(10) {
        println!("INCLUDER|{name}");
    }
}

/// Tests whether an included resource is placed by the block scope around its
/// `INCL`.
///
/// The earlier depth test asked whether a **spawn chunk** sits in a block scope
/// and found it never does — but a spawn lives in a roster, and a roster is
/// pulled in by an `INCL` that lives in the *scene*, where block scopes are.
/// The question was asked one resource too deep.
///
/// If includes are block-scoped, the block world matrix is what positions
/// everything an include brings with it, and that is the placement answer.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn locates_every_include_against_the_block_placement_language() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ not set; skipping");
        return;
    };

    let group_index = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let mut by_depth: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut preceded: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();

    for entry in &group_index.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let mut depth = 0usize;
        let mut previous = String::new();
        for chunk in &file.chunks {
            match chunk.tag.as_str() {
                "BLK\0" => depth += 1,
                "ENDB" => depth = depth.saturating_sub(1),
                "INCL" => {
                    *by_depth.entry(depth).or_default() += 1;
                    *preceded.entry(previous.clone()).or_default() += 1;
                }
                _ => {}
            }
            previous = chunk.tag.clone();
        }
    }

    println!("--- include block-scope depth ---");
    for (depth, count) in &by_depth {
        println!("INCL_DEPTH|{depth}|{count}");
    }
    let mut order: Vec<_> = preceded.iter().collect();
    order.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    for (tag, count) in order.iter().take(6) {
        println!("INCL_PRECEDED_BY|{}|{count}", tag.escape_debug());
    }

    let scoped: usize = by_depth
        .iter()
        .filter(|(depth, _)| **depth > 0)
        .map(|(_, count)| *count)
        .sum();
    let unscoped = by_depth.get(&0).copied().unwrap_or(0);
    println!("INCL_SCOPED|{scoped}|INCL_UNSCOPED|{unscoped}");

    // Not block-scoped either, so the block world matrix is not what places an
    // included resource.
    assert_eq!(scoped, 0, "no include sits inside a block scope");
    assert_eq!(unscoped, 2767, "the archive's include count");

    // But 74 of them are immediately preceded by the block **transform
    // accumulator**, which the specification describes as loaded for "the next
    // `BLK`". An include that consumed it instead would be a placement, and
    // that is the lead this leaves behind. It is printed and counted, not
    // claimed: adjacency is not consumption.
    assert_eq!(
        preceded.get("BLKX").copied().unwrap_or(0),
        74,
        "includes immediately preceded by a transform accumulator"
    );
    println!("LEAD|74 includes follow a BLKX directly; adjacency is not yet consumption");
}
