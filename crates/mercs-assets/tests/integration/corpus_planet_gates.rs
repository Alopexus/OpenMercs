//! The `PLNT` record's two **negated** gates, censused over the whole archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`, which is not in
//! this repository and never will be:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_planet_gates:: -- --ignored --nocapture
//! ```
//!
//! **This test exists because a boolean-shaped field is exactly the sort of
//! thing to build on before checking**, and item 4 turned up one that decides
//! whether a critical hit kills the pilot outright. `PLNT +0x38` gates the
//! critical handler's life-support arm, and the loader writes the
//! **complement** of it into the global the arm reads, so the natural reading
//! of a one as *enable* is backwards.
//!
//! The census settles it: every shipped record authors `1`, so the global is
//! zero everywhere and the arm never fires. A build that took the field at
//! face value would have made a life-support critical fatal on every map in
//! the game.
//!
//! The ground quad's gate at `+0x48` is measured beside it because it is the
//! same shape and was read the same way, and having both in one place is what
//! makes the polarity a rule rather than a coincidence.

use mercs_formats::{bwd, prj_directory};
use std::collections::BTreeMap;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

/// Every `PLNT` record in the archive, however its resource is grouped.
fn planets(bytes: &[u8]) -> Vec<bwd::PlanetRecord> {
    let mut out = Vec::new();
    let Ok(directory) = prj_directory::parse_directory(bytes) else {
        return out;
    };
    for group in &directory.groups {
        let Ok(parsed) = prj_directory::parse_group(bytes, &group.tag) else {
            continue;
        };
        for entry in &parsed.resources {
            let Ok(content) = prj_directory::resource_content(bytes, entry) else {
                continue;
            };
            if let Some(planet) = bwd::parse_planet(content) {
                out.push(planet);
            }
        }
    }
    out
}

/// **No shipped map makes a life-support critical fatal**, and the field says
/// the opposite of what it means.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn no_shipped_map_turns_the_life_support_death_on() {
    let bytes = archive();
    let planets = planets(&bytes);
    assert!(
        planets.len() >= 68,
        "the archive should carry at least the sixty-eight map records, found {}",
        planets.len()
    );

    let mut gate: BTreeMap<i32, usize> = BTreeMap::new();
    let mut quad: BTreeMap<i32, usize> = BTreeMap::new();
    let mut fatal = 0usize;
    for planet in &planets {
        *gate.entry(planet.life_support_gate).or_default() += 1;
        *quad.entry(planet.ground_quad_gate).or_default() += 1;
        if planet.life_support_critical_is_fatal() {
            fatal += 1;
        }
    }
    println!("{} PLNT records", planets.len());
    println!("  +0x38 life-support gate: {gate:?}");
    println!("  +0x48 ground-quad gate:  {quad:?}");
    println!("  maps where a life-support critical kills: {fatal}");

    assert_eq!(
        fatal, 0,
        "a map turns the life-support death on, which changes what item 4 should build"
    );
    assert_eq!(
        gate.len(),
        1,
        "the gate is not uniform any more: {gate:?} — re-read the arm before trusting the build"
    );
}
