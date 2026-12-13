#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **A splash measures its reach from the object's origin** (wave 5, V11;
//! ADR section a placeholder; the owner's note 3 of stage 6 and his
//! "Agreed."; `mercs_sim::splash_centre`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration splash_centre:: -- --ignored --nocapture
//! ```
//!
//! Both original builds measure a splash from the node's `+0x50..+0x58`,
//! the object's origin (16-bit `0x10012BBE`, 8-bit `0x1000D104`); this
//! project measured from the actor's position, its frame on the ground, so a
//! burst on `AIRCRFTA`'s model, 100 m over its frame, never reached it.

use mercs_sim::effects::SpawnOutcome;
use mercs_sim::mech::MechInput;
use mercs_sim::splash_centre::{CENSUS_KINDS, SplashCensus, SplashCentre};

use crate::common::{archive, stand_ins};
use crate::helicopters::{flight, scenes};

/// **The census over the corpus, per opportunity**: every mission scene
/// stepped `MERCS_SPLASH_CENSUS_TICKS` (3,000) ticks with the player idle,
/// the fight driven under the runtime's own rule (the origin, or the
/// position with `MERCS_SPLASH_CENSUS_DRIVE=position`), and at every actor
/// the sweep tests both centres asked of the same state. A diagnostic: it
/// prints the census by kind of actor and the scenes where the two differ,
/// and asserts only that it ran. (V11's run: a Mech is reached from its
/// origin alone by most of the bursts that reach it, since a shot bursts on
/// its body, 440 to 890 units over its soles; see ADR 0058.)
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_splash_centre_census_per_opportunity() {
    let bytes = archive();
    let ticks: u32 = std::env::var("MERCS_SPLASH_CENSUS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_000);
    let drive = match std::env::var("MERCS_SPLASH_CENSUS_DRIVE").as_deref() {
        Ok("position") => SplashCentre::Position,
        _ => SplashCentre::Origin,
    };
    let mut total = SplashCensus::default();
    let mut differing = Vec::new();
    let mut scenes_run = 0;
    for scene in scenes(&bytes) {
        let Some(mut flight) = flight(&bytes, &scene, stand_ins()) else {
            continue;
        };
        scenes_run += 1;
        let runtime = &mut flight.runtime;
        runtime.splash_centre = drive;
        runtime.splash_census = Some(SplashCensus::default());
        for _ in 0..ticks {
            runtime.step(&MechInput::default());
        }
        let census = runtime.splash_census.take().unwrap_or_default();
        if census.by_kind.iter().any(|row| row[2] + row[3] > 0) {
            differing.push(format!("{scene}: {:?}", census.by_kind));
        }
        total.add(&census);
    }
    println!(
        "splash centre census: {scenes_run} scenes, {ticks} ticks each, driven from the {drive:?}"
    );
    println!("  kind: [tests, both reach, the position alone, the origin alone]");
    for (kind, row) in CENSUS_KINDS.iter().zip(&total.by_kind) {
        println!("  {kind}: {row:?}");
    }
    for line in &differing {
        println!("  {line}");
    }
    let tests: u64 = total.by_kind.iter().map(|row| row[0]).sum();
    assert!(tests > 0, "the sweep tested nothing");
}

/// **`bet1scn1`'s `AIRCRFTA` takes a burst on its model** under both
/// builds' rule and not under this project's before: effect 3, a missile's
/// impact, spawned 200 units over its origin (`MGEO` field 0, 10,000 over
/// its frame, the model's root), reaches it from the origin and never from
/// the position.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_burst_on_bet1_s_helicopter_reaches_it_from_its_origin() {
    let bytes = archive();
    for rule in [SplashCentre::Origin, SplashCentre::Position] {
        let mut flight = flight(&bytes, "bet1scn1", stand_ins()).expect("bet1scn1 assembles");
        let runtime = &mut flight.runtime;
        runtime.splash_centre = rule;
        runtime.splash_census = Some(SplashCensus::default());
        let slot = (0..runtime.ai.len())
            .find(|slot| runtime.ai[*slot].mech.flies())
            .expect("bet1scn1 has a flyer");
        let origin = runtime.ai[slot].mech.classic_origin();
        let lift = origin.y - runtime.ai[slot].mech.position.y;
        assert!(lift >= 10_000.0, "the model's root 100 m up: {lift}");
        let before: f32 = runtime.ai[slot]
            .mech
            .sections
            .iter()
            .map(|s| s.front_armor + s.rear_armor + s.internal)
            .sum();
        runtime.open_damage_gate();
        let burst = mercs_sim::movement::Vector3 {
            y: origin.y + 200.0,
            ..origin
        };
        assert!(matches!(
            runtime.effects.spawn(3, burst, None),
            SpawnOutcome::Created(_)
        ));
        for _ in 0..300 {
            runtime.pilots[0].mech.sections = runtime.pilots[0].mech.undamaged;
            runtime.step(&MechInput::default());
        }
        let after: f32 = runtime.ai[slot]
            .mech
            .sections
            .iter()
            .map(|s| s.front_armor + s.rear_armor + s.internal)
            .sum();
        let census = runtime.splash_census.take().unwrap_or_default();
        println!(
            "{rule:?}: the craft lost {:.2}; flyer census {:?}",
            before - after,
            census.by_kind[2]
        );
        match rule {
            SplashCentre::Origin => {
                assert!(before - after > 0.0, "the splash reached it");
                assert!(census.by_kind[2][3] > 0, "from the origin alone");
            }
            SplashCentre::Position => assert_eq!(before - after, 0.0, "never from the position"),
        }
    }
}
