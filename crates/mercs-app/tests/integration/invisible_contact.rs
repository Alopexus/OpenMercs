//! **The invisible wall on `sig2scn1` is a nuke marker, and Mechs pass through it.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration invisible_contact:: -- --ignored --nocapture
//! ```
//!
//! The owner flew `sig2scn1` (2026-10-14) and was stopped by something nobody
//! could see. `MERCS_CONTACT_TRACE=1` on the replay named it: actor 7, chassis
//! `DUMBFUCK`, HUD label *Boom*, a scripted nuke's invisible anchor. It is a
//! class-1 actor that spawns powered down and never moves, whose model is one
//! flat triangle at height 0 and whose `MGEO` collision radius is 100. The
//! original's sweep meets it at the sum of the two radii, 740 units for the
//! Catapult he flew. Its twin, actor 9, stopped him earlier in the same flight.
//!
//! The owner's correction, in both presets ("lets have mechs pass through the
//! nuke markers in both classic and enhanced as a correction"):
//! `MissionRuntime::nuke_markers_pass_through`, with the markers picked out by
//! their flat model (`mercs_app::geometry::is_flat_marker`). The census says
//! the key takes exactly the sixteen Booms and none of the hidden Mechs that
//! share their contact bit; the walk says the correction lets a Mech through
//! and that, off, the wall is the original's.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;

/// The chassis, as the assembly report names it. Sixteen spawn records carry
/// it, every one authored with contact flags `0x0C00`
/// (`docs/formats/bwd-contact-records.md`), in `lut1scn1`, `med1scn1`,
/// `sig2scn1`, `spa3scn1` and `wol1scn1`.
const BOOM: &str = "dumbfuck";

/// The authored contact bit that hides an actor from the radar and the target
/// keys, which the Booms share with `spa2scn1`'s hidden Merc Mechs.
const HIDDEN: u16 = 0x0800;

/// A scene assembled in its own world and measured, with the chassis and the
/// HUD label of each placed actor; `None` for a scene that does not assemble.
fn scene(bytes: &[u8], name: &str) -> Option<(MissionRuntime, Vec<String>, Vec<String>)> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    measure_actors(bytes, &mut runtime, &report);
    world::assemble(bytes, &closure).install(&mut runtime, &report.statics);
    Some((runtime, report.actor_chassis, report.actor_labels))
}

/// The authored contact flags of the placed actor at `index`.
fn flags(runtime: &MissionRuntime, index: usize) -> u16 {
    runtime.actor_handles[index]
        .and_then(|handle| runtime.world.flags(handle))
        .map_or(0, |flags| flags.0)
}

/// **The key takes the sixteen Booms and nothing else**, over every mission
/// scene the archive holds: every marker is a `DUMBFUCK`, every `DUMBFUCK` is
/// a marker, and no other actor carrying the hidden bit is one, which names
/// `spa2scn1`'s three hidden Merc Mechs explicitly.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_nuke_markers_are_the_sixteen_booms() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let (mut markers, mut hidden_solid) = (Vec::new(), Vec::new());
    for name in assembly::mission_scenes(&resources) {
        let Some((runtime, chassis, labels)) = scene(&bytes, &name) else {
            continue;
        };
        for (index, marker) in runtime.nuke_markers.iter().enumerate() {
            let boom = chassis[index].eq_ignore_ascii_case(BOOM);
            assert_eq!(*marker, boom, "{name} actor {index} {:?}", chassis[index]);
            let at = &runtime.actors[index];
            if *marker {
                markers.push(format!(
                    "{name} actor {index} {:?} at ({:.0}, {:.0}, {:.0}), flags {:#06x}",
                    labels[index],
                    at.x,
                    at.y,
                    at.z,
                    flags(&runtime, index)
                ));
            } else if flags(&runtime, index) & HIDDEN != 0 {
                hidden_solid.push(format!(
                    "{name} actor {index} {:?} ({}), flags {:#06x}",
                    labels[index],
                    chassis[index],
                    flags(&runtime, index)
                ));
            }
        }
    }
    for line in markers.iter().chain(&hidden_solid) {
        println!("{line}");
    }
    assert_eq!(markers.len(), 16, "sixteen spawn records author a DUMBFUCK");
    assert_eq!(
        markers
            .iter()
            .filter(|line| line.contains("\"Boom\""))
            .count(),
        16,
        "every marker is labelled Boom"
    );
    let spa2: Vec<&String> = hidden_solid
        .iter()
        .filter(|line| line.starts_with("spa2scn1 "))
        .collect();
    assert_eq!(
        spa2.len(),
        3,
        "spa2scn1's three hidden Merc Mechs stay solid: {hidden_solid:?}"
    );
}

/// What a walk at `sig2scn1`'s actor 7 met: whether the player's sweep
/// resolved against it, and how near the player's centre came to its centre.
fn walk_at_the_boom(pass_through: bool) -> (bool, f32) {
    let bytes = archive();
    let (mut runtime, chassis, _) = scene(&bytes, "sig2scn1").expect("sig2scn1 assembles");
    let slot = runtime
        .ai
        .iter()
        .position(|actor| actor.actor_index == 7)
        .expect("sig2scn1 places actor 7");
    assert!(
        chassis[7].eq_ignore_ascii_case(BOOM) && runtime.nuke_markers[7],
        "actor 7 is the Boom the owner met, and a marker"
    );
    runtime.nuke_markers_pass_through = pass_through;
    let boom = runtime.ai[slot].mech.position;
    // 1,500 units east of it, facing west and running, as the owner was.
    runtime.pilots[0].mech.position = Vector3 {
        x: boom.x + 1_500.0,
        ..boom
    };
    runtime.pilots[0].previous_position = runtime.pilots[0].mech.position;
    runtime.pilots[0].mech.heading_degrees = -90.0;
    runtime.pilots[0].mech.previous_heading_degrees = -90.0;
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    let input = MechInput {
        throttle: 1.0,
        ..MechInput::default()
    };
    let (mut met, mut nearest) = (false, f32::MAX);
    for _ in 0..2_000 {
        runtime.step(&input);
        met |= runtime.pilots[0].collision.partner == Some(7);
        let (dx, dz) = (
            runtime.pilots[0].mech.position.x - boom.x,
            runtime.pilots[0].mech.position.z - boom.z,
        );
        nearest = nearest.min((dx * dx + dz * dz).sqrt());
    }
    let boom_now = runtime.ai[slot].mech.position;
    assert_eq!(boom_now, boom, "the marker itself never moves");
    println!(
        "sig2scn1, pass-through {pass_through}: met the Boom {met}, nearest {nearest:.0} (radii {:.0} + {:.0})",
        runtime.pilots[0].mech.spec.collision_radius, runtime.ai[slot].mech.spec.collision_radius,
    );
    (met, nearest)
}

/// **The correction lets the Mech through, and off it is the original's
/// wall**: the same walk with the switch on and off. (The switch off is what
/// `MERCS_NUKE_MARKERS=solid` and a recording older than `RULE` version 20
/// hand the runtime; the client's own tests pin that routing.)
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_mech_walks_through_a_nuke_marker_under_the_correction() {
    let (met, nearest) = walk_at_the_boom(true);
    assert!(!met, "the corrected sweep never meets the marker");
    assert!(
        nearest < 100.0,
        "the Pegasus walks through actor 7's spot, nearest {nearest:.0}"
    );
    let (met, nearest) = walk_at_the_boom(false);
    assert!(met, "the original's sweep resolves against the Boom");
    assert!(
        (650.0..=740.0).contains(&nearest),
        "held off the Boom at the radii's sum, at {nearest:.0}"
    );
}
