//! A destroyed object's wreck comes apart, on the second training mission.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration wreck_debris:: -- --ignored --nocapture
//! ```
//!
//! The owner watched the original throw the pieces of the hangar, the power
//! plant and the three parked fighters in `tra2scn1`, and this project threw
//! none. The removal reveals the wreck hanging off the destroyed form's stub
//! and, because the wreck's own `GT\0\0` slot carries `0x8000`, throws each of
//! its parts — every part of a wreck model is its own node — from where it
//! hung. See `docs/behavior/effect-records.md`, *The removal*.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::WRECK_PIECE_OWNER;
use mercs_sim::movement::Vector3;

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_destroyed_fighter_throws_its_wreck_apart() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "tra2scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).expect("assembles");
    measure_actors(&bytes, &mut runtime, &report);
    let world = world::assemble(&bytes, &closure);
    world.install(&mut runtime, &report.statics);

    // The hangar, the power plant, the dropship and the three fighters.
    println!("{} wrecks to throw", runtime.wreck_throws.len());
    for wreck in &runtime.wreck_throws {
        let name = report
            .statics
            .iter()
            .find(|s| s.handle == wreck.standing)
            .map_or("?", |s| s.name.as_str());
        println!("  {name}: {} pieces", wreck.pieces.len());
    }
    assert_eq!(runtime.wreck_throws.len(), 6);

    // **The wreck's parts stand where they hang**, not stacked at its origin:
    // a fighter's wings are hundreds of units either side of its fuselage.
    let fighter = report
        .statics
        .iter()
        .find(|s| s.name == "Fighter")
        .expect("a fighter");
    let wreck = runtime
        .wreck_throws
        .iter()
        .find(|w| w.standing == fighter.handle)
        .cloned()
        .expect("the fighter's wreck");
    assert_eq!(wreck.pieces.len(), 7, "SCFREIVR is seven parts");
    let span = wreck
        .pieces
        .iter()
        .map(|p| p.pivot.x)
        .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
    println!("the pieces hang across x {:.0}..{:.0}", span.0, span.1);
    assert!(span.1 - span.0 > 1_000.0, "the parts are spread: {span:?}");

    // **Blow it up where it stands**, with the scripted nuke's sweep. It
    // stands where its path task parked it; its wreck is authored at a stub
    // 184,000 units away, which the reveal carries onto it.
    let collider = runtime
        .scenery_statics
        .iter()
        .position(|l| l.is_some_and(|l| l.handle == fighter.handle))
        .expect("the fighter's collider");
    let at = runtime.scenery[collider].sphere_centre;
    runtime.pilots[0].mech.position = Vector3 {
        x: at.x + 60_000.0,
        ..runtime.pilots[0].mech.position
    };
    runtime.fire_scripted_nuke(at);
    let mut thrown = Vec::new();
    let mut parts_thrown = 0;
    for _ in 0..400 {
        parts_thrown += runtime.step(&MechInput::default()).parts_thrown;
        let pieces: Vec<_> = runtime
            .effects
            .parts()
            .iter()
            .filter(|p| p.owner == WRECK_PIECE_OWNER)
            .copied()
            .collect();
        if thrown.is_empty() && !pieces.is_empty() {
            thrown = pieces;
        }
    }
    assert!(
        runtime
            .world
            .flags(fighter.handle)
            .is_some_and(|f| f.contains(mercs_sim::sensors::ContactFlags::DESTRUCTION_B)),
        "the fighter was destroyed"
    );
    println!("{} pieces thrown at the first step", thrown.len());
    for piece in &thrown {
        let dx = piece.position.x - at.x;
        let dz = piece.position.z - at.z;
        println!(
            "  piece {} from ({:.0}, {:.0}, {:.0}), {:.0} from the fighter",
            piece.node,
            piece.position.x,
            piece.position.y,
            piece.position.z,
            (dx * dx + dz * dz).sqrt()
        );
        assert!(
            (dx * dx + dz * dz).sqrt() < 4_000.0,
            "a piece comes off the fighter, not its stub"
        );
    }
    // **Seven thrown**; the nuke's own sweep, still expanding over them, can
    // blow a piece up in the step it is thrown (sixteen hit points), so the
    // count is the step's and not what is left in the air.
    println!("{parts_thrown} parts thrown in all");
    // The sweep reaches 10,000 units, and the three fighters are parked
    // 5,000 apart, so all three come apart: seven parts each.
    assert_eq!(parts_thrown, 21, "each fighter's seven parts were thrown");
    assert!(
        runtime
            .wreck_throws
            .iter()
            .all(|w| w.standing != fighter.handle),
        "a wreck is thrown once"
    );
    assert!(
        runtime
            .form_carries
            .iter()
            .any(|(handle, _)| *handle == fighter.handle),
        "and its form was carried onto it"
    );
}
