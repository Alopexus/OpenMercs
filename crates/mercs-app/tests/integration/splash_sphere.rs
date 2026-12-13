#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **A splash reaches by the effect model's stored sphere** (wave 5, D7;
//! `RULE` version 40 and its ADR section, placeholders; the owner's Q4 of
//! stage 7, "Yes, with the original's measure."; `mercs_sim::splash_sphere`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration splash_sphere:: -- --ignored --nocapture
//! ```
//!
//! Both original builds reach by `[[node]+0x6C]+0x40`, the sphere the loader
//! builds about the middle of the box round a model's vertices (16-bit
//! `0x10003EFA`, 8-bit `0x100027A0`); this project reached by the farthest
//! corner from the model's origin. **These harnesses bind both radii to the
//! pool's slots as the client does** (`BoundEffects::give_radii_to`), which
//! V11's census did not: without them every slot reaches 0 and only the
//! actors' own collision radii count.

use mercs_app::effects::{EffectModels, assemble as assemble_effects};
use mercs_assets::effects::effect_library;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::effects::{DEATH_INDEX, EffectPool};
use mercs_sim::mech::MechInput;
use mercs_sim::splash_centre::{CENSUS_KINDS, SplashCensus};
use mercs_sim::splash_sphere::SplashSphere;

use crate::common::{archive, stand_ins};
use crate::helicopters::{flight, scenes};

/// The effect models a scene's pool slots draw, slot for slot.
pub(crate) fn effect_models(bytes: &[u8], scene: &str) -> EffectModels {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    assemble_effects(bytes, &effect_library(&closure))
}

/// Hand every slot both of its model's radii, as the client's
/// `BoundEffects::give_radii_to` does.
pub(crate) fn give_radii(models: &EffectModels, pool: &mut EffectPool) {
    for (slot, model) in models.slots.iter().enumerate() {
        if let Some(model) = model.and_then(|m| models.models.get(m)) {
            pool.set_slot_radius(slot, model.origin_radius());
            pool.set_slot_sphere(slot, model.sphere);
        }
    }
}

/// **The two radii of the shipped effect models**, by index: effect 3, a
/// missile's impact (`XPL0_0`-`_7` at a build scale of 4), stores a sphere of
/// 564.3 where its farthest corner from the origin is 892.6; effect 13, the
/// death blast (`DEATH0_0`, `_1`), 1,906.1 against 2,112.8. The figures a
/// read-only walker of the archive gave (the stage 7 research's
/// `lrm_effect3.py`), and both archives author the same models.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_stored_spheres_of_a_missile_s_impact_and_the_death_blast() {
    let bytes = archive();
    let models = effect_models(&bytes, "sig2scn1");
    let library = effect_library(&assembly::closure_of(
        &assembly::bwd_resources(&bytes),
        "sig2scn1",
    ));
    let mut pool = EffectPool::bind(library.slots.iter().map(|slot| slot.effect_index));
    let mut by_index: std::collections::BTreeMap<usize, Vec<(f32, f32)>> = Default::default();
    for (slot, entry) in library.slots.iter().enumerate() {
        if let Some(model) = models.slot(slot) {
            by_index
                .entry(entry.effect_index)
                .or_default()
                .push((model.sphere, model.origin_radius()));
        }
    }
    for (index, radii) in &by_index {
        let (sphere, origin) = radii[0];
        println!(
            "effect {index}: {} slots, stored sphere {sphere:.1}, corner from the origin {origin:.1}",
            radii.len()
        );
    }
    for (index, sphere, origin) in [
        (3, 564.27, 892.65),
        (DEATH_INDEX as usize, 1_906.14, 2_112.83),
    ] {
        let radii = by_index.get(&index).expect("the index is bound");
        for (got_sphere, got_origin) in radii {
            assert!((got_sphere - sphere).abs() < 0.5, "{index}: {got_sphere}");
            assert!((got_origin - origin).abs() < 0.5, "{index}: {got_origin}");
        }
    }
    // And the pool reaches by the rule.
    give_radii(&models, &mut pool);
    assert!((pool.reach_of(3) - 564.27).abs() < 0.5);
    pool.splash_sphere = SplashSphere::Origin;
    assert!((pool.reach_of(3) - 892.65).abs() < 0.5);
}

/// **The census over the corpus, per opportunity**: every mission scene
/// stepped `MERCS_SPLASH_CENSUS_TICKS` (3,000) ticks with the player idle and
/// both radii bound, the fight driven under the stored sphere (or the corner
/// from the origin with `MERCS_SPLASH_SPHERE_CENSUS_DRIVE=origin`), and at
/// every actor the sweep tests, both radii asked of the same state from the
/// origin, and V11's two centres beside them. A diagnostic: it prints both
/// censuses by kind of actor and the scenes where the radii differ, and
/// asserts only that it ran.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_splash_sphere_census_per_opportunity() {
    let bytes = archive();
    let ticks: u32 = std::env::var("MERCS_SPLASH_CENSUS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_000);
    let drive = match std::env::var("MERCS_SPLASH_SPHERE_CENSUS_DRIVE").as_deref() {
        Ok("origin") => SplashSphere::Origin,
        _ => SplashSphere::BoxCentre,
    };
    let mut spheres = SplashCensus::default();
    let mut centres = SplashCensus::default();
    let mut differing = Vec::new();
    let mut scenes_run = 0;
    for scene in scenes(&bytes) {
        let Some(mut flight) = flight(&bytes, &scene, stand_ins()) else {
            continue;
        };
        scenes_run += 1;
        let models = effect_models(&bytes, &scene);
        let runtime = &mut flight.runtime;
        give_radii(&models, &mut runtime.effects);
        runtime.effects.splash_sphere = drive;
        runtime.splash_census = Some(SplashCensus::default());
        runtime.splash_sphere_census = Some(SplashCensus::default());
        for _ in 0..ticks {
            runtime.step(&MechInput::default());
        }
        let sphere = runtime.splash_sphere_census.take().unwrap_or_default();
        let centre = runtime.splash_census.take().unwrap_or_default();
        if sphere.by_kind.iter().any(|row| row[2] + row[3] > 0) {
            differing.push(format!("{scene}: {:?}", sphere.by_kind));
        }
        spheres.add(&sphere);
        centres.add(&centre);
    }
    println!(
        "splash sphere census: {scenes_run} scenes, {ticks} ticks each, driven by {drive:?}, both radii bound"
    );
    println!(
        "  kind: [tests, both reach, the corner from the origin alone, the stored sphere alone]"
    );
    for (kind, row) in CENSUS_KINDS.iter().zip(&spheres.by_kind) {
        println!("  {kind}: {row:?}");
    }
    println!(
        "  V11's centres under the same run: [tests, both reach, the position alone, the origin alone]"
    );
    for (kind, row) in CENSUS_KINDS.iter().zip(&centres.by_kind) {
        println!("  {kind}: {row:?}");
    }
    for line in &differing {
        println!("  {line}");
    }
    let tests: u64 = spheres.by_kind.iter().map(|row| row[0]).sum();
    assert!(tests > 0, "the sweep tested nothing");
}
