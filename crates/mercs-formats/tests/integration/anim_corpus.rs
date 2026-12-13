//! The `ANIM` reader against the shipped corpus.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-formats --test integration anim_corpus:: -- --ignored
//! ```
//!
//! Every figure here was measured from the archive before the reader existed
//! and is recorded in `docs/formats/anim.md`. The suite is deliberately a
//! *corpus* suite rather than a set of fixtures: the format's own integrity
//! properties — the size identity and the closed-loop sums — are strong enough
//! that a wrong stride, a wrong key offset or a wrong delta reading cannot pass
//! them, which is worth more than any number of hand-written cases.

use mercs_formats::anim::{self, AnimResource, KEY_END, KEY_KNOWN_FLAGS, KEY_LOOP_START};
use mercs_formats::{bwd, prj_directory};
use std::collections::{BTreeMap, BTreeSet};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

fn corpus(bytes: &[u8]) -> Vec<(u16, AnimResource)> {
    let group = prj_directory::parse_group(bytes, "ANIM").expect("ANIM group should parse");
    group
        .resources
        .iter()
        .map(|entry| {
            let content = prj_directory::resource_content(bytes, entry)
                .unwrap_or_else(|error| panic!("resource {} content: {error}", entry.id));
            let parsed = anim::parse(content)
                .unwrap_or_else(|error| panic!("resource {} should parse: {error}", entry.id));
            (entry.id, parsed)
        })
        .collect()
}

/// Every shipped resource parses, and the size identity leaves **zero slack**.
///
/// `anim::parse` rejects any mismatch, so reaching the end of this test is the
/// assertion. The shape histogram is checked alongside it because a reader that
/// silently transposed the two counts would still satisfy the identity on the
/// square cases and not on these.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn all_forty_six_resources_parse_with_no_slack() {
    let bytes = archive();
    let corpus = corpus(&bytes);
    assert_eq!(corpus.len(), 46, "the ANIM group ships 46 resources");

    let mut shapes: BTreeMap<usize, usize> = BTreeMap::new();
    let mut keys = 0usize;
    for (id, anim) in &corpus {
        *shapes.entry(anim.sample_count).or_default() += 1;
        keys += anim.keys.len();
        assert_eq!(
            anim.keys.len(),
            anim.sample_count,
            "resource {id} should carry one key per sample"
        );
        assert!(
            anim.track_indices_are_sequential(),
            "resource {id} should store its tracks in index order"
        );
        for track in &anim.tracks {
            assert_eq!(
                track.samples.len(),
                anim.sample_count,
                "resource {id} track {} should share the resource's sample count",
                track.index
            );
        }
    }

    assert_eq!(
        shapes,
        BTreeMap::from([(2, 14), (7, 1), (32, 31)]),
        "sample counts are 32 on the walkers, 2 on the vehicles, and 7 on TRCKANIM"
    );
    assert_eq!(keys, 1_027, "keys across the whole group");

    // the_key_flag_domain_is_exactly_what_the_original_tests
    // The flag word's measured domain: union exactly `0xFDF`, nothing unknown.
    //
    // `0x020` is never set and no bit above `0x800` is. The reader reports unknown
    // bits rather than rejecting them, so this asserts the corpus rather than the
    // parser.
    {
        let mut union = 0u32;
        let mut state_bytes: BTreeSet<i8> = BTreeSet::new();

        for (id, anim) in &corpus {
            assert!(
                anim.keys_with_unknown_flags().is_empty(),
                "the_key_flag_domain_is_exactly_what_the_original_tests: resource {id} sets a flag bit outside the known mask"
            );
            for key in &anim.keys {
                union |= key.flags;
                state_bytes.extend(key.bytes.iter().copied());
            }
        }

        assert_eq!(
            union, KEY_KNOWN_FLAGS,
            "the_key_flag_domain_is_exactly_what_the_original_tests: the union of every flag ever set"
        );
        assert_eq!(
            union & 0x020,
            0,
            "the_key_flag_domain_is_exactly_what_the_original_tests: bit 0x20 is never set"
        );
        assert_eq!(
            state_bytes,
            BTreeSet::from([-1, 0, 1, 2]),
            "the_key_flag_domain_is_exactly_what_the_original_tests: state tags are three gaits and a 'none'"
        );
    }
    // every_closed_loop_sums_to_exactly_zero
    // **The acceptance test.** Every closed loop sums to exactly zero.
    //
    // If the samples are deltas and the segments are where the key flags say, a
    // limb that walks a loop must return to where it started or it would drift off
    // the Mech. This is one assertion over 1,810 sums, and a wrong header stride, a
    // wrong key-array offset, a wrong delta reading or a wrong loop boundary each
    // break it independently.
    //
    // The ranges are the measured skeleton every walking resource shares: loop
    // bodies `3..9`, `13..19` and `23..29`, and the entry and exit chains `0..12`
    // and `20..32`.
    {
        const RANGES: [(usize, usize); 5] = [(3, 9), (13, 19), (23, 29), (0, 12), (20, 32)];

        let mut sums = 0usize;
        let mut walkers = 0usize;
        for (id, anim) in &corpus {
            if anim.sample_count != 32 {
                continue;
            }
            walkers += 1;
            for track in &anim.tracks {
                for (start, end) in RANGES {
                    let sum = track.raw_sum(start..end);
                    assert_eq!(
                        sum, 0,
                        "every_closed_loop_sums_to_exactly_zero: resource {id} track {} does not close over keys {start}..{end}",
                        track.index
                    );
                    sums += 1;
                }
            }
        }

        assert_eq!(
            walkers, 31,
            "every_closed_loop_sums_to_exactly_zero: resources carrying a full gait timeline"
        );
        assert_eq!(
            sums, 1_810,
            "every_closed_loop_sums_to_exactly_zero: closed-loop sums checked"
        );
    }
    // the_walking_resources_share_one_state_skeleton
    // All 31 walking resources share one authoring skeleton, with no exceptions.
    {
        let mut skeletons: BTreeSet<Vec<(i8, usize)>> = BTreeSet::new();
        let mut loop_heads: BTreeSet<Vec<usize>> = BTreeSet::new();
        let mut ends: BTreeSet<Vec<usize>> = BTreeSet::new();
        let mut walkers = 0usize;

        for (_, anim) in &corpus {
            if anim.sample_count != 32 {
                continue;
            }
            walkers += 1;
            skeletons.insert(
                anim.segments()
                    .iter()
                    .map(|segment| (segment.state, segment.start))
                    .collect(),
            );
            loop_heads.insert(flagged(anim, KEY_LOOP_START));
            ends.insert(flagged(anim, KEY_END));
        }

        assert_eq!(
            walkers, 31,
            "the_walking_resources_share_one_state_skeleton"
        );
        assert_eq!(
            skeletons,
            BTreeSet::from([vec![(0, 0), (1, 12), (2, 20)]]),
            "the_walking_resources_share_one_state_skeleton: walk at key 0, run at 12, reverse at 20 -- one skeleton, all 31"
        );
        assert_eq!(
            loop_heads,
            BTreeSet::from([vec![3, 13, 23]]),
            "the_walking_resources_share_one_state_skeleton"
        );
        assert_eq!(
            ends,
            BTreeSet::from([vec![11, 31]]),
            "the_walking_resources_share_one_state_skeleton"
        );
    }
    // the_vehicle_resources_are_a_single_state_that_does_not_move
    // The fifteen non-walking resources carry one state and no motion.
    {
        let mut vehicles = 0usize;

        for (id, anim) in &corpus {
            if anim.sample_count == 32 {
                continue;
            }
            vehicles += 1;
            let states: Vec<i8> = anim
                .segments()
                .iter()
                .map(|segment| segment.state)
                .collect();
            assert!(
                states.iter().all(|&state| state == 0),
                "the_vehicle_resources_are_a_single_state_that_does_not_move: resource {id} carries a gait state a vehicle should not have: {states:?}"
            );
            for track in &anim.tracks {
                assert!(
                    track.samples.iter().all(|&sample| sample == 0),
                    "the_vehicle_resources_are_a_single_state_that_does_not_move: resource {id} track {} should not move",
                    track.index
                );
            }
        }

        assert_eq!(
            vehicles, 15,
            "the_vehicle_resources_are_a_single_state_that_does_not_move: resources without a full gait timeline"
        );
    }
    // no_authored_rotation_exceeds_a_joints_travel
    // Rotation channels stay inside a joint's plausible travel — the check that
    // distinguishes degrees from radians.
    //
    // The largest integrated rotation anywhere in the group is 131.22 degrees. Read
    // as radians the same figure would be 7,518, which is what makes this a
    // decisive corpus check rather than a plausibility argument.
    {
        let mut worst = 0.0f32;

        for (_, anim) in &corpus {
            for track in &anim.tracks {
                if !track.kind.is_some_and(anim::ChannelKind::is_rotation) {
                    continue;
                }
                let mut accumulator = 0.0f32;
                for key in 0..anim.sample_count {
                    accumulator += track.delta(key).unwrap_or(0.0);
                    worst = worst.max(accumulator.abs());
                }
            }
        }

        assert!(
            (131.0..132.0).contains(&worst),
            "no_authored_rotation_exceeds_a_joints_travel: largest integrated rotation should be about 131.22 degrees, got {worst}"
        );
    }
}

fn flagged(anim: &AnimResource, mask: u32) -> Vec<usize> {
    anim.keys
        .iter()
        .enumerate()
        .filter(|(_, key)| key.has(mask))
        .map(|(index, _)| index)
        .collect()
}

/// **The whole chain, on a real chassis.** A model's `ANIM` chunk names a
/// resource by id, its type-3 `TSK\0` chunks name tracks of that resource, and
/// the binding count equals the resource's track count.
///
/// That last equality is the invariant a container walk settled at 112 of 112
/// after two investigations reported it broken — the break was counting `TSK\0`
/// chunks without filtering on the task type. Here the filter is structural:
/// `animation_binding` returns `None` for anything else, so the count cannot go
/// wrong the same way.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_models_bindings_match_the_resource_they_name() {
    let bytes = archive();
    let bwd = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");
    let anim_group = prj_directory::parse_group(&bytes, "ANIM").expect("ANIM group should parse");

    // Chassis whose bindings docs/formats/anim.md quotes, plus two that bind a
    // resource named after a different chassis.
    let expected: [(&str, &str, usize, i32); 5] = [
        ("jenner", "jennanim", 10, 42),
        ("maddog", "maddanim", 10, 55),
        ("thug", "thuganim", 8, 55),
        ("timbrwlf", "maddanim", 10, 57),
        ("strmcrow", "direanim", 10, 45),
    ];

    for (model, resource, tracks, period) in expected {
        let symbol = bwd
            .symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(model))
            .unwrap_or_else(|| panic!("{model} should be in the BWD group"));
        let entry = bwd
            .resources
            .iter()
            .find(|r| r.id == symbol.resource_id)
            .unwrap_or_else(|| panic!("{model} should have a resource"));
        let content =
            prj_directory::resource_content(&bytes, entry).expect("content should resolve");
        let file = bwd::parse(content).expect("the model should walk");

        let mut reference = None;
        let mut bindings = Vec::new();
        for chunk in &file.chunks {
            let start = usize::try_from(chunk.offset).expect("offset fits") + 8;
            let end = start + usize::try_from(chunk.size).expect("size fits") - 8;
            let Some(payload) = content.get(start..end) else {
                continue;
            };
            match chunk.tag.as_str() {
                "ANIM" => reference = anim::parse_reference(payload).ok(),
                "TSK\u{0}" => {
                    if let Some(binding) = anim::parse_task(payload)
                        .ok()
                        .and_then(|task| task.animation_binding())
                    {
                        bindings.push(binding);
                    }
                }
                _ => {}
            }
        }

        let reference = reference.unwrap_or_else(|| panic!("{model} should carry an ANIM chunk"));
        assert_eq!(
            reference.name, resource,
            "{model} should bind {resource}; resolve the id, not the name"
        );

        // The id is what a reimplementation must resolve.
        let bound = anim_group
            .resources
            .iter()
            .find(|r| i32::from(r.id) == i32::from(reference.id))
            .unwrap_or_else(|| panic!("{model}'s ANIM id {} should resolve", reference.id));
        let content = prj_directory::resource_content(&bytes, bound).expect("content resolves");
        let parsed = anim::parse(content).expect("the bound resource should parse");

        assert_eq!(
            bindings.len(),
            parsed.tracks.len(),
            "{model}: binding count should equal {resource}'s track count"
        );
        assert_eq!(
            bindings.len(),
            tracks,
            "{model} should carry {tracks} bindings"
        );

        // The four invariants, on this model.
        assert!(
            bindings[0].is_primary(),
            "{model} binding 0 should be primary"
        );
        assert!(
            bindings[1..].iter().all(|b| !b.is_primary()),
            "{model} should have exactly one primary track"
        );
        for (position, binding) in bindings.iter().enumerate() {
            assert_eq!(
                binding.track,
                i32::try_from(position).expect("fits"),
                "{model}: track index should equal binding position"
            );
            assert_eq!(
                binding.period, period,
                "{model}: every binding should carry the same period"
            );
        }

        // Tracks 0 and 1 are both the root, and the root is node 1.
        assert_eq!(bindings[0].node_key, 1);
        assert_eq!(bindings[1].node_key, 1);
    }
}

/// The type filter, measured over every model that carries tasks.
///
/// Counting every `TSK\0` chunk instead of every type-3 one is the trap; this
/// asserts the two figures genuinely differ, so a future reader who conflates
/// them has a failing test rather than a plausible wrong number.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_task_type_filter_actually_excludes_something() {
    let bytes = archive();
    let bwd = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");

    let mut all_tasks = 0usize;
    let mut animation_tasks = 0usize;
    let mut other_types: BTreeSet<i16> = BTreeSet::new();

    for entry in &bwd.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in file.chunks.iter().filter(|c| c.tag == "TSK\u{0}") {
            let start = usize::try_from(chunk.offset).expect("offset fits") + 8;
            let end = start + usize::try_from(chunk.size).expect("size fits") - 8;
            let Some(payload) = content.get(start..end) else {
                continue;
            };
            let Ok(task) = anim::parse_task(payload) else {
                continue;
            };
            all_tasks += 1;
            if task.animation_binding().is_some() {
                animation_tasks += 1;
            } else {
                other_types.insert(task.task_type);
            }
        }
    }

    assert!(
        animation_tasks > 0,
        "the archive should carry animation bindings"
    );
    assert!(
        all_tasks > animation_tasks,
        "if these were equal the type filter would be untested; \
         {all_tasks} tasks, {animation_tasks} of them animation"
    );
    assert!(
        other_types.contains(&4),
        "type 4, the looping-sound task, is the one that broke the count: saw {other_types:?}"
    );
}
