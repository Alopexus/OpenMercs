//! Which placement field carries a pilot's voice, measured over the archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_pilot_voices:: -- --ignored --nocapture
//! ```
//!
//! `0x10008149` takes an actor's voice from `+0x16A`, which the `GPS\0`
//! handler copies from the record's `+0x10` array (`0x10073389` writes
//! `+0x15C + i * 2`), so the voice is **slot 7** — the eighth halfword.
//! `mercs_sim::ai::AiConfiguration` carried that slot as the lance slot index
//! for one session, on the campaign shell's own seeding of it, and this is
//! the measurement that corrects it.
//!
//! Two populations, and they answer different halves:
//!
//! - every shipped `GPS\0` record, which is the AI's actors — slot 7 is `0`
//!   in all 469, and their voice is never read because they are in nobody's
//!   lance;
//! - every authored `PILT` personnel record, which is where the player's own
//!   lance comes from — the shell's launch writer copies the hired person's
//!   attribute block into the spawn chunk it emits (`0x10052540`), so a
//!   pilot's slot 7 *is* an actor's slot 7.
//!
//! A lance slot index would have spanned `0..2`. What the pilots author is
//! one value per pilot inside the voice table's `0..=32`, which is what
//! settles the field.

use mercs_assets::groups;
use mercs_formats::{bwd, bwd_graph, prj_directory};
use std::collections::{BTreeMap, BTreeSet};

/// The eighth halfword of the `GPS\0` record's `+0x10` array.
const SLOT_SEVEN: usize = 0x10 + 7 * 2;
/// Fixed extent of a `GPS\0` chunk.
const SPAWN_CHUNK_LEN: usize = 100;
/// `PILT` `+0x28` plus seven halfwords: the same slot, one module boundary on.
const PERSONNEL_SLOT_SEVEN: usize = 0x28 + 7 * 2;
/// The fixed extent of an authored personnel record.
const PERSONNEL_RECORD_LEN: usize = 0x5C;

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

/// Every chunk of one tag in the `BWD` group, with the symbol that names its
/// resource.
fn chunks(bytes: &[u8], tag: &str, len: usize) -> Vec<(String, Vec<u8>)> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let names: BTreeMap<u16, String> = group
        .symbols
        .iter()
        .map(|symbol| (symbol.resource_id, symbol.name.clone()))
        .collect();
    let mut found = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != tag {
                continue;
            }
            let start = chunk.offset as usize;
            let Some(body) = content.get(start..start + len) else {
                continue;
            };
            found.push((
                names.get(&entry.id).cloned().unwrap_or_default(),
                body.to_vec(),
            ));
        }
    }
    found
}

fn halfword(bytes: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// **No mission spawn authors a voice.** All 469 leave slot 7 at zero, which
/// is consistent with the field being read for the player's group alone: an
/// authored roster's actors are never in it.
#[test]
#[ignore]
fn every_mission_spawn_leaves_the_voice_at_zero() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let spawns = chunks(&bytes, "GPS\0", SPAWN_CHUNK_LEN);
    assert_eq!(spawns.len(), 469, "the archive's spawn census");
    let authored: BTreeSet<i16> = spawns
        .iter()
        .map(|(_, body)| halfword(body, SLOT_SEVEN))
        .collect();
    assert_eq!(
        authored,
        BTreeSet::from([0]),
        "slot 7 is zero in every shipped spawn record"
    );
}

/// **Every hireable pilot authors a different voice**, and every one of them
/// is inside the table.
///
/// This is the discriminator. The values are one per pilot across `0..=30`,
/// which is what an identity looks like; a lance slot would have been `0..2`
/// and a skill or a range would have repeated across the roster the way
/// slots 0 through 6 do.
#[test]
#[ignore]
fn the_hireable_pilots_author_a_voice_each() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let pilots = chunks(&bytes, "PILT", PERSONNEL_RECORD_LEN);
    assert_eq!(pilots.len(), 33, "32 hireable pilots and the player's own");

    // The player's own template is `PILOT`; the hireable ones are `PILOT1`
    // through `PILOT32`, and they are the population.
    let hireable: Vec<(String, i16)> = pilots
        .iter()
        .filter(|(symbol, _)| symbol != "PILOT")
        .map(|(symbol, body)| (symbol.clone(), halfword(body, PERSONNEL_SLOT_SEVEN)))
        .collect();
    assert_eq!(hireable.len(), 32);

    let voices: Vec<i16> = hireable.iter().map(|(_, voice)| *voice).collect();
    let distinct: BTreeSet<i16> = voices.iter().copied().collect();
    assert_eq!(distinct.len(), 27, "27 distinct voices across 32 pilots");
    assert_eq!(
        (*distinct.first().unwrap(), *distinct.last().unwrap()),
        (0, 30),
        "and all of them inside the 33-entry table"
    );
    for (symbol, voice) in &hireable {
        assert!(
            (0..mercs_sim::lance_voices::VOICE_COUNT as i16).contains(voice),
            "{symbol} authors {voice}, outside the table"
        );
    }

    // **Five pilots collide onto two voices**, which is what makes the
    // table's duplicated sets reachable rather than merely present: the
    // three pilots on voices 24, 27 and 28 all speak Cross-bones's clips,
    // and the two on 11 and 15 both speak Death-Angel's.
    let clips = |voice: i16| mercs_sim::lance_voices::VOICES[voice as usize].map(|line| line.sound);
    let mut by_clips: BTreeMap<[i32; 8], Vec<i16>> = BTreeMap::new();
    for voice in &distinct {
        by_clips.entry(clips(*voice)).or_default().push(*voice);
    }
    let colliding: Vec<Vec<i16>> = by_clips
        .into_values()
        .filter(|voices| voices.len() > 1)
        .collect();
    assert_eq!(
        colliding,
        vec![vec![11, 15], vec![24, 27, 28]],
        "five authored pilots, two voices"
    );

    // The `TECH` family shares the record shape and authors no voice at all,
    // which is consistent: an aerotech never stands in a lance point.
    let techs = chunks(&bytes, "TECH", PERSONNEL_RECORD_LEN);
    assert_eq!(techs.len(), 10);
    for (symbol, body) in &techs {
        assert_eq!(
            halfword(body, PERSONNEL_SLOT_SEVEN),
            0,
            "{symbol} authors a voice"
        );
    }
}

/// **Who stands in the lance, across every shipped scene.**
///
/// Two claims rest on this and both were wrong before it was run. The player
/// does **not** stand at formation slot 4: the group handler's leader branch
/// wants an actor of raw class `2` or `8` — aircraft and dropships — and every
/// Mech is class `1`, so the player takes the ordinary branch and lands on
/// slot `0` as his roster's first spawn. And the branch is not merely
/// unlikely: resolving every spawn's chassis class against its `GP\0\0`
/// chunk fires it in **no scene at all**.
///
/// The second measurement is what a flight needs: exactly **one** shipped
/// scene seats anybody beside the player.
#[test]
#[ignore]
fn one_scene_in_the_archive_has_a_lancemate() {
    let Some(bytes) = archive() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    let resources = bwd_resources(&bytes);
    let class_of = chassis_classes(&resources);
    let scenes: Vec<String> = resources
        .iter()
        .filter(|(_, content)| {
            bwd::parse(content).is_ok_and(|file| file.chunks.iter().any(|c| c.tag == "STAR"))
        })
        .map(|(name, _)| name.clone())
        .collect();
    assert_eq!(scenes.len(), 108, "the archive's scene census");

    let mut with_lance: Vec<Lance> = Vec::new();
    let mut leaders = 0usize;
    for scene in &scenes {
        let closed = closure(scene, &resources);
        let assembly = groups::assemble(&closed, |name| {
            class_of.get(&bwd_graph::fold_name(name)).copied()
        });
        leaders += assembly
            .groups
            .iter()
            .filter(|group| group.leader.is_some())
            .count();
        let Some(player) = assembly.members.iter().position(|m| m.role == 0) else {
            continue;
        };
        let group = assembly.members[player].group_index;
        assert_eq!(
            assembly.members[player].slot,
            Some(0),
            "{scene}: the player is his group's first appended spawn"
        );
        let mates: Vec<(Option<usize>, i16)> = assembly
            .members
            .iter()
            .enumerate()
            .filter(|(index, m)| *index != player && m.group_index == group)
            .map(|(_, m)| (m.slot, m.serialized_state[7]))
            .collect();
        if !mates.is_empty() {
            with_lance.push((scene.clone(), mates));
        }
    }

    assert_eq!(leaders, 0, "the leader branch fires in no shipped scene");
    assert_eq!(
        with_lance,
        vec![("sig2scn1".to_string(), vec![(Some(1), 0)])],
        "one scene, one wingman, at the first addressable point, voice zero"
    );
}

/// One scene's lance: the scene's name, and each wingman's slot and voice.
type Lance = (String, Vec<(Option<usize>, i16)>);

/// Every chassis's raw actor class, which is what the leader branch tests.
fn chassis_classes(resources: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, i32> {
    let mut out = BTreeMap::new();
    for (name, content) in resources {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(records) = bwd::actor_class_records(content, &file) else {
            continue;
        };
        if let Some(record) = records.first() {
            out.insert(name.clone(), i32::from(record.class));
        }
    }
    out
}

/// Every `BWD` resource by folded name, which is how the graph walker names them.
fn bwd_resources(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let by_id: BTreeMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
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

/// One scene closed over its includes, in ingest order with repeats retained.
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
