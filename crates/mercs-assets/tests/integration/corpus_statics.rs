//! Validates the `GT\0\0` binding against every static object in the archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --release --test integration corpus_statics:: -- --ignored --nocapture
//! ```
//!
//! # What this is a claim about
//!
//! **A static contact has no position of its own.** The runtime record is mapped
//! to its last byte in `docs/formats/bwd-contact-records.md` and there is no
//! coordinate in any of its `0x40` bytes; the proximity predicate resolves a
//! static's centre through its world object instead. So a static object cannot be
//! placed at all until something says *which* object — and until this test's
//! subject was read, the mission assembler skipped every one of them.
//!
//! The binding is `GT +0x08`: the **authored** instance key of a placement in the
//! same resource. The two facts below are what make that a recovery rather than a
//! plausible reading, and they are why the assertions are exact counts:
//!
//! - every one of the 1,826 shipped records names a placement that exists, that
//!   carries geometry, and that no other record names;
//! - every one names the placement **immediately before it in chunk order**. The
//!   field is therefore redundant with position, which is the same shape as the
//!   `0x800`/`attachment == -2` biconditional in `docs/formats/bwd-objects.md`
//!   — and the same conclusion follows: read the field, because it carries
//!   strictly more information than the chunk order does, and a disagreement in a
//!   modified archive is a defect to report rather than a case to resolve by
//!   precedence.

use mercs_assets::mission_runtime as assembly;
use mercs_formats::{bwd, bwd_scene, prj_directory};
use mercs_sim::ai::TargetFamily;
use mercs_sim::mission_runtime::StandIns;
use std::collections::{BTreeMap, BTreeSet};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// Every `GT\0\0` record in the archive, with the resource that holds it and that
/// resource's resolved placements.
struct Corpus {
    records: usize,
    resources: usize,
    /// Records whose `placement_key` resolves to a placement in the same resource.
    resolves: usize,
    /// Of those, how many name a placement that carries geometry.
    with_geometry: usize,
    /// Records whose `placement_key` is the placement immediately before them in
    /// chunk order.
    nearest_preceding: usize,
    /// Records whose key another record in the same resource also names.
    reused_keys: usize,
    /// `secondary_placement_key` outcomes.
    secondary_negative: usize,
    secondary_resolves: usize,
    secondary_dangling: usize,
    /// Records whose three reserved words are not all `-1`.
    reserved_written: usize,
    /// A name that ran to the end of its field with no terminator.
    unterminated_names: usize,
}

fn walk(bytes: &[u8]) -> Corpus {
    let group = prj_directory::parse_group(bytes, "BWD").expect("the BWD group should parse");
    let mut corpus = Corpus {
        records: 0,
        resources: 0,
        resolves: 0,
        with_geometry: 0,
        nearest_preceding: 0,
        reused_keys: 0,
        secondary_negative: 0,
        secondary_resolves: 0,
        secondary_dangling: 0,
        reserved_written: 0,
        unterminated_names: 0,
    };

    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let records = bwd::static_object_records(content, &file).expect("GT records should read");
        if records.is_empty() {
            continue;
        }
        corpus.resources += 1;

        let chunks = bwd_scene::scene_chunks(content, &file).expect("scene chunks should read");
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        let by_key: BTreeMap<i16, &bwd_scene::ResolvedPlacement> = resolved
            .placements
            .iter()
            .map(|placement| (placement.record.authored_instance_key, placement))
            .collect();
        // Placement keys in chunk order, so "the one before this record" is
        // answerable without assuming the resolver's own ordering.
        let mut in_chunk_order: Vec<(u64, i16)> = resolved
            .placements
            .iter()
            .map(|p| (p.record.chunk_offset, p.record.authored_instance_key))
            .collect();
        in_chunk_order.sort_unstable();

        let mut seen: BTreeSet<i16> = BTreeSet::new();
        for record in &records {
            corpus.records += 1;
            if record.reserved != [-1, -1, -1] {
                corpus.reserved_written += 1;
            }
            if record.name_unterminated || record.alternate_name_unterminated {
                corpus.unterminated_names += 1;
            }
            if !seen.insert(record.placement_key) {
                corpus.reused_keys += 1;
            }
            if let Some(placement) = by_key.get(&record.placement_key) {
                corpus.resolves += 1;
                if placement.record.geometry_id > 0 {
                    corpus.with_geometry += 1;
                }
            }
            let preceding = in_chunk_order
                .iter()
                .filter(|(offset, _)| *offset < record.chunk_offset)
                .map(|(_, key)| *key)
                .next_back();
            if preceding == Some(record.placement_key) {
                corpus.nearest_preceding += 1;
            }
            if record.secondary_placement_key < 0 {
                corpus.secondary_negative += 1;
            } else if by_key.contains_key(&record.secondary_placement_key) {
                corpus.secondary_resolves += 1;
            } else {
                corpus.secondary_dangling += 1;
            }
        }
    }
    corpus
}

/// **The binding, over the whole archive, with no residue.**
///
/// Every count here is exact rather than a proportion, because a rule that holds
/// for most records and not all is a different rule.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_static_object_record_names_a_placement_that_carries_geometry() {
    let bytes = archive();
    let corpus = walk(&bytes);

    println!(
        "{} GT records in {} resources",
        corpus.records, corpus.resources
    );
    println!(
        "  placement_key: {} resolve, {} carry geometry, {} are the nearest preceding placement, {} keys reused",
        corpus.resolves, corpus.with_geometry, corpus.nearest_preceding, corpus.reused_keys
    );
    println!(
        "  secondary_placement_key: {} negative, {} resolve, {} dangling",
        corpus.secondary_negative, corpus.secondary_resolves, corpus.secondary_dangling
    );

    assert_eq!(
        corpus.records, 1_826,
        "the shipped GT population has changed; every count below is measured against it"
    );
    assert_eq!(
        corpus.resolves, corpus.records,
        "a record naming a placement its own resource does not have would be a static \
         object with no body"
    );
    assert_eq!(
        corpus.with_geometry, corpus.records,
        "a placement with no geometry identifier has no volume to be an extent, so a \
         static object standing on one would be a contact that is never drawn"
    );
    assert_eq!(
        corpus.nearest_preceding, corpus.records,
        "the field is redundant with chunk order across the whole archive; a shipped \
         record where it is not would refute the reading"
    );
    assert_eq!(
        corpus.reused_keys, 0,
        "two static contacts sharing one placement would be two objects in one body"
    );
    assert_eq!(
        corpus.secondary_dangling, 0,
        "the second key is either absent or a placement; it is never a stale index"
    );
    assert_eq!(
        corpus.reserved_written, 0,
        "the three words at +0x0C, +0x10 and +0x14 are -1 in every shipped record"
    );
    assert_eq!(
        corpus.unterminated_names, 0,
        "the loader forces a terminator; the shipped records do not need it"
    );
}

/// **And the assembler places them.** The count is what changed: before the
/// binding was read, every mission in the archive assembled with zero static
/// objects, and an objective bound only to statics could never be satisfied.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mission_places_its_own_static_objects() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let stand_ins = StandIns {
        target_radius: 3_000.0,
        target_range: 10_000.0,
        destruction_threshold: 40.0,
        player_actor: 0,
        muzzle_height: 800.0,
        stand_in_actor: None,
        ai_circle_strafe: false,
        // The shipped setting: a leg holds once and goes the second
        // time. See ADR 0013.
        leg_loss: mercs_sim::mission_runtime::LegLoss::TwoStage,
        facing_heading: mercs_sim::mission_runtime::FacingHeading::Torso,
        // The archive's own numbers: a test measures what it
        // authored, not the shipped balance. See ADR 0014.
        durability_scale: 1.0,
        difficulty: None,
        place_player_at_spawn: false,
        spawn_fall_is_harmless: false,
        // **The recovered aim-distance fire**, so a test measures the kernel's own
        // trajectory rather than a balance choice; the soak takes the shipped
        // one and moves with it. See ADR 0018.
        convergence: mercs_sim::convergence::Convergence::Classic,
        convergence_minimum: mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE,
        heat_override_penalty: mercs_sim::mission_runtime::HeatOverridePenalty::CentreTorso,
        heat_override_share: mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE,
        ai_needs_line_of_fire: false,
        ai_clears_wrecks: false,
        flyers_give_way: false,
        ground_relief: false,
        reticle_takes_first_press: false,
        lock_with_any_launcher: false,
        lock_needs_sight: false,
        narc_plants_beacon: true,
        group_volleys: true,
    };

    let mut scenes = 0usize;
    let mut with_statics = 0usize;
    let mut placed = 0usize;
    let mut unresolved = 0usize;
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        if closure.is_empty() {
            continue;
        }
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((runtime, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins)
        else {
            continue;
        };
        scenes += 1;
        placed += report.statics.len();
        unresolved += report.statics_unresolved;
        if !report.statics.is_empty() {
            with_statics += 1;
        }
        // The report and the world have to agree about how many there are, or the
        // handles carried in the report name somebody else's contact.
        assert_eq!(
            report.statics.len(),
            runtime.world.live_count(TargetFamily::StaticWorldObject),
            "{scene} reported a different number of statics from the one it instantiated"
        );
        for entry in &report.statics {
            assert_eq!(
                entry.handle.family(),
                Some(TargetFamily::StaticWorldObject),
                "{scene} gave a static object a handle in another namespace"
            );
        }
    }

    println!(
        "{scenes} missions: {with_statics} place statics, {placed} objects, {unresolved} unresolved"
    );
    assert!(
        with_statics > 40,
        "only {with_statics} of {scenes} missions placed a static object"
    );
    assert_eq!(
        unresolved, 0,
        "a shipped mission naming a placement its own closure cannot resolve would \
         refute the binding at mission scale rather than at resource scale"
    );
}
