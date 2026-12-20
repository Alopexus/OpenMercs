#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **Where east is on SIG1CAM1, and what stands there** (ADR 0306): sig1's
//! own key and fill lights and each proposed twilight's, as compass bearings
//! and elevations; the player's start and heading; every placed actor and
//! every nav point the player's group owns, by bearing and distance from
//! the start.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --features instruments \
//!   --test integration sig1_bearings:: -- --ignored --nocapture
//! ```
//!
//! The compass is the HUD's: degrees clockwise of north, north `+z`, east
//! `-x` (`mercs_app::hud::radar_frame` with the map north up); a heading is
//! `atan2(x, z)` and reads on the compass as its negative. A light's vector
//! is the way it travels; the sun stands against it.

use crate::common::{archive, stand_ins};
use mercs_app::environment::{self, SIG1_TWILIGHT};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;

/// The compass bearing of a world displacement.
fn bearing(dx: f32, dz: f32) -> f32 {
    (-dx).atan2(dz).to_degrees().rem_euclid(360.0)
}

/// Where a light's source stands: its compass bearing and elevation.
fn source(vector: [f32; 3]) -> (f32, f32) {
    let [x, y, z] = vector.map(|c| -c);
    let length = (x * x + y * y + z * z).sqrt();
    (bearing(x, z), (y / length).asin().to_degrees())
}

/// A bearing relative to a heading: right positive, left negative.
fn relative(to: f32, from: f32) -> f32 {
    (to - from + 540.0).rem_euclid(360.0) - 180.0
}

#[test]
#[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
fn where_east_is_on_sig1() {
    let bytes = archive();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let shipped = environment::read_beside(std::path::Path::new(&path));
    let scene = "sig1scn1";
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
            .expect("sig1scn1 assembles");
    measure_actors(&bytes, &mut runtime, &report);
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);

    let player = &runtime.pilots[0];
    let start = player.mech.position;
    let heading = (-player.mech.heading_degrees).rem_euclid(360.0);
    println!(
        "player: {} ({}), group {}, starts at ({:.0}, {:.0}, {:.0}) facing {heading:.1} on the compass (heading {:.1})",
        report.player_chassis,
        report.player_configuration,
        player.group,
        start.x,
        start.y,
        start.z,
        player.mech.heading_degrees
    );

    let say = |name: &str, record: &mercs_formats::skygnd::MissionParameters| {
        let (_, [key, fill]) = record.scene_lights().expect("lights");
        let (kb, ke) = source(key.vector);
        let (fb, fe) = source(fill.vector);
        println!(
            "{name}: key light {:?} from {kb:.1} at {ke:.1} up ({:+.1} of the start's heading); fill {:?} from {fb:.1} at {fe:.1}",
            key.colour.map(|c| (c * 255.0).round()),
            relative(kb, heading),
            fill.colour.map(|c| (c * 255.0).round())
        );
        (kb, ke)
    };
    let own = shipped.get("sig1").expect("sig1's record");
    let (own_bearing, own_elevation) = say("sig1's own record", own);
    assert!(
        (own_bearing - 270.0).abs() < 0.1,
        "sig1's sun stands in the west"
    );
    assert!((own_elevation - 45.0).abs() < 0.1);
    for proposal in SIG1_TWILIGHT.proposals {
        say(
            &format!("proposal {}", proposal.name),
            &proposal.parameters().expect("parses"),
        );
    }

    for (index, ai) in runtime.ai.iter().enumerate() {
        let at = ai.mech.position;
        let (dx, dz) = (at.x - start.x, at.z - start.z);
        let to = bearing(dx, dz);
        println!(
            "actor {index}: {} \"{}\" class {} group {}{} at ({:.0}, {:.0}), {:.0} m away, bearing {to:.1} ({:+.1} of the start's heading)",
            report
                .actor_chassis
                .get(ai.actor_index)
                .map_or("?", String::as_str),
            report
                .actor_labels
                .get(ai.actor_index)
                .map_or("", String::as_str),
            ai.mech.spec.actor_class,
            ai.group,
            if ai.group == player.group {
                " (his)"
            } else {
                ""
            },
            at.x,
            at.z,
            dx.hypot(dz) / 100.0,
            relative(to, heading)
        );
    }
    for slot in 0..runtime.world.markers.len() {
        let Some(marker) = runtime.world.markers.get(i32::try_from(slot).unwrap()) else {
            continue;
        };
        if !marker.in_use {
            continue;
        }
        let at = marker.position;
        let (dx, dz) = (at.x - start.x, at.z - start.z);
        let to = bearing(dx, dz);
        let name = String::from_utf8_lossy(&marker.name);
        println!(
            "marker {slot}: \"{}\" group {}{} at ({:.0}, {:.0}), {:.0} m away, bearing {to:.1} ({:+.1} of the start's heading)",
            name.trim_end_matches('\0'),
            marker.owning_group,
            if marker.owning_group == u32::from(player.group) {
                " (his nav point)"
            } else {
                ""
            },
            at.x,
            at.z,
            dx.hypot(dz) / 100.0,
            relative(to, heading)
        );
    }
}
