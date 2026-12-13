//! The effect library every mission scene binds, over the shipped corpus.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_effect_library:: -- --ignored --nocapture
//! ```
//!
//! `mercs-formats` proves the `XPLO` grammar against the three resources that
//! author it. This proves the consequence: what a *mission* ends up with after
//! its whole include closure is walked, which is the thing the simulation is
//! given. The two readings are independent — the formats suite walks resources
//! and this one walks closures — and they must agree about the same 226 slots.
//!
//! The result that matters to anything downstream is the census: which effect
//! indices a mission can spawn at all, and how many of each may be alive at
//! once.

use mercs_assets::effects::{self, BindingIssue};
use mercs_assets::mission_runtime as assembly;
use mercs_sim::effects::{POOL_CAPACITY, TABLE_LEN};
use std::collections::BTreeMap;

/// The library every shipped mission scene includes.
const LIBRARY: &str = "mw2_sht1";
/// Effect indices no scene can spawn, because nothing binds an appearance.
const UNBOUND: [usize; 9] = [24, 26, 27, 28, 29, 30, 31, 32, 33];

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// The library's census, read through its own closure.
///
/// Every slot resolves, nothing is substituted and nothing overflows — so the
/// 226 authored bindings all become usable slots, well inside the pool's 255.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_shipped_library_binds_two_hundred_and_twenty_six_slots() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, LIBRARY);
    let library = effects::effect_library(&closure);

    assert!(
        library.issues.is_empty(),
        "the shipped library should bind cleanly: {:?}",
        library.issues
    );
    assert_eq!(library.slots.len(), 226);
    assert!(library.slots.len() <= POOL_CAPACITY);

    let mut census: BTreeMap<usize, usize> = BTreeMap::new();
    for slot in &library.slots {
        *census.entry(slot.effect_index).or_default() += 1;
    }
    println!("index -> slots: {census:?}");
    // Spot the two the fight cares about, and the largest.
    assert_eq!(census.get(&35), Some(&4), "the ArrowIV impact");
    assert_eq!(census.get(&22), Some(&4), "the nuke");
    assert_eq!(census.get(&11), Some(&32), "the ballistic impact");
    assert_eq!(census.get(&13), Some(&2), "the smallest bound index");
    assert_eq!(census.values().sum::<usize>(), library.slots.len());

    assert_eq!(library.unbound_indices(), UNBOUND.to_vec());
    for index in UNBOUND {
        assert!(
            (23..=33).contains(&index),
            "every index with no appearance should be a muzzle record, but {index} is not"
        );
    }

    // Geometry on every slot, and a frame set on all but the debris.
    assert!(
        library.slots.iter().all(|slot| slot.geometry_id.is_some()),
        "every effect placement should name a model"
    );
    let animated = library
        .slots
        .iter()
        .filter(|slot| slot.image_registry_id.is_some())
        .count();
    assert_eq!(animated, 194);
    assert_eq!(library.slots.len() - animated, 32, "still debris geometry");
}

/// Every mission scene ends up with the same census.
///
/// The library is included rather than copied, so this is not a tautology: a
/// scene that pulled in a second effect library, or one that authored bindings
/// of its own, would show a different census here and does not.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mission_scene_binds_the_same_pool() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert!(!scenes.is_empty(), "the archive should hold mission scenes");

    let reference = effects::effect_library(&assembly::closure_of(&resources, LIBRARY));
    let mut with_effects = 0usize;
    let mut without = Vec::new();

    for scene in &scenes {
        let library = effects::effect_library(&assembly::closure_of(&resources, scene));
        assert!(library.issues.is_empty(), "{scene}: {:?}", library.issues);
        if library.slots.is_empty() {
            without.push(scene.clone());
            continue;
        }
        with_effects += 1;
        assert_eq!(
            library.slots, reference.slots,
            "{scene} binds a different pool from {LIBRARY}"
        );
    }

    println!(
        "{} mission scenes, {with_effects} binding the shared library, {} binding none: {without:?}",
        scenes.len(),
        without.len()
    );
    assert!(
        with_effects > 0,
        "no mission scene reached the effect library"
    );
    assert!(
        without.is_empty(),
        "these mission scenes can draw and spawn no effect at all: {without:?}"
    );
}

/// The pool a mission is given can spawn what the mission's weapons select.
///
/// This is the joint the wiring rests on: the fight asks the pool for an index
/// and the pool answers from the world's own authoring. A muzzle-B index answers
/// `Unbound` for every weapon class in the game, which is the behaviour a
/// renderer must not paper over.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_bound_pool_refuses_the_indices_the_world_never_authored() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let library = effects::effect_library(&assembly::closure_of(&resources, LIBRARY));
    let pool = library.pool();

    for index in 0..TABLE_LEN {
        assert_eq!(
            pool.can_spawn(index),
            !UNBOUND.contains(&index),
            "index {index}"
        );
        assert_eq!(pool.bound_slots(index), library.slots_for(index));
    }

    // Exhausting one index leaves the rest untouched, which is the whole point
    // of a per-index limit.
    let mut pool = pool;
    let at = mercs_sim::movement::Vector3::default();
    for _ in 0..library.slots_for(13) {
        assert!(matches!(
            pool.spawn(13, at, None),
            mercs_sim::effects::SpawnOutcome::Created(_)
        ));
    }
    assert_eq!(
        pool.spawn(13, at, None),
        mercs_sim::effects::SpawnOutcome::PoolFull
    );
    // A ballistic impact is a burst of eight cards, not a card.
    assert_eq!(
        pool.spawn(11, at, None),
        mercs_sim::effects::SpawnOutcome::Burst(8)
    );
    assert_eq!(
        pool.spawn(24, at, None),
        mercs_sim::effects::SpawnOutcome::Unbound,
        "muzzle B of the ballistic classes has no appearance anywhere"
    );
    assert_eq!(pool.unbound(), 1);
    assert_eq!(pool.refused(), 1);
}

/// A closure that includes no effect library binds nothing, and the reader says
/// so rather than failing.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_resource_outside_the_include_graph_binds_nothing() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    // `mw2_xpl1` is the image half: frame sets and no placements at all.
    let library = effects::effect_library(&assembly::closure_of(&resources, "mw2_xpl1"));
    assert!(library.slots.is_empty());
    assert!(library.issues.is_empty());
    assert_eq!(library.unbound_indices().len(), TABLE_LEN);
    assert!(
        !library
            .issues
            .iter()
            .any(|issue| matches!(issue, BindingIssue::Unreadable { .. })),
        "a resource with no bindings is not a malformed one"
    );
}
