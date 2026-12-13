//! **A class 4 actor wakes, drives, aims, fires and dies in its own mission.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration tanks:: -- --ignored --nocapture
//! ```
//!
//! Raw class 4 — `TANKA`, `TANKB`, `TANKC`, `TANKE`, `TANKG`, `VEHICLEG` —
//! shares the Mech's callback family, so it runs through `MechState` as a
//! Mech does, with its reverse coupled to its throttle band. `bet2scn1`
//! authors three opposing `tankb` LBTs in group 2 and a player-aligned
//! `tanka` in group 4 that wake at the start and fight each other. See
//! `docs/behavior/non-mech-movement-classes.md`.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::formation::FormationFrame;
use mercs_sim::mech::{MechInput, REVERSE_COUPLED_CLASS};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::power;

/// 6,000 ticks of `bet2scn1` with the player idle, its
/// formation slots turned in `frame`.
struct Fight {
    runtime: MissionRuntime,
    /// The six class 4 spawns' AI slots: group 2's three LBTs, group 4's
    /// `tanka`, then group 5's two.
    tanks: Vec<usize>,
    shots: usize,
    /// The farthest any tank went from its start, in plan.
    farthest: f32,
    widest_pan: f32,
}

fn fight(bytes: &[u8], frame: FormationFrame) -> Fight {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, "bet2scn1");
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    groups.formation_frame = frame;
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .expect("bet2scn1 assembles");
    measure_actors(bytes, &mut runtime, &report);
    world::assemble(bytes, &closure).install(&mut runtime, &report.statics);

    let tanks: Vec<usize> = (0..runtime.ai.len())
        .filter(|index| runtime.ai[*index].mech.spec.actor_class == REVERSE_COUPLED_CLASS)
        .collect();
    assert_eq!(tanks.len(), 6, "bet2scn1 authors six class 4 spawns");
    assert!(runtime.pilots[0].mech.is_mech(), "the player flies a Mech");
    // Every one of them is posed about its turret, the first `THNG` node.
    assert!(
        tanks
            .iter()
            .all(|t| runtime.ai[*t].mech.turns_about_mount())
    );
    let posts: Vec<_> = tanks.iter().map(|t| runtime.ai[*t].mech.position).collect();

    let (mut shots, mut farthest, mut widest_pan) = (0, 0.0f32, 0.0f32);
    for _ in 0..6_000 {
        runtime.step(&MechInput::default());
        for (t, post) in tanks.iter().zip(&posts) {
            let mech = &runtime.ai[*t].mech;
            shots += mech.last_shots.len();
            let (dx, dz) = (mech.position.x - post.x, mech.position.z - post.z);
            farthest = farthest.max((dx * dx + dz * dz).sqrt());
            widest_pan = widest_pan.max(mech.torso_pan_ramp.current.abs());
        }
    }
    println!(
        "{frame:?}: {shots} shots, farthest {farthest:.0}, widest pan {widest_pan:.1}, destroyed {:?}",
        tanks
            .iter()
            .map(|t| runtime.ai[*t].mech.destroyed)
            .collect::<Vec<_>>()
    );
    Fight {
        runtime,
        tanks,
        shots,
        farthest,
        widest_pan,
    }
}

/// **The tanks wake, aim, fire and die where both builds start them**, and
/// drive where the misread started them.
///
/// Since `RULE` 64 (R14) group 2's two LBTs beside its leader stand on the
/// sides both builds put them, facing the leader's way (180), where before
/// they stood mirrored in x, facing 0. The fight goes the other way: at the
/// corrected starts the `tanka` kills the three LBTs from where it stands
/// (it goes 5.6 m) and is then sent direct to Nav Alpha, which is not in use
/// yet, so it stands; at the misread starts the LBTs kill the `tanka` and
/// drive on at the idle player, 133 m in the 6,000 ticks. The drive is checked
/// there, the starts kept for it as the case where a class 4 actor has
/// somewhere to go.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn tanks_wake_drive_aim_fire_and_die() {
    let bytes = archive();
    let corrected = fight(&bytes, FormationFrame::Scene);
    let runtime = &corrected.runtime;
    let tanks = &corrected.tanks;
    // Groups 2 and 4 wake; group 5 stays parked by its script.
    for t in &tanks[..4] {
        let state = runtime.ai[*t].mech.power.state;
        assert!(
            state == power::RUNNING || state == power::DESTROYED,
            "tank {t} is in state {state}"
        );
    }
    assert!(
        corrected.widest_pan > 20.0,
        "no turret turned: {}",
        corrected.widest_pan
    );
    assert!(corrected.shots > 0, "no tank fired");
    // The corrected starts' fight: the three LBTs down, the `tanka` up.
    for t in &tanks[..3] {
        assert!(runtime.ai[*t].mech.destroyed, "LBT {t} dies");
    }
    assert!(!runtime.ai[tanks[3]].mech.destroyed, "the tanka lives");

    let wrecks: Vec<usize> = tanks
        .iter()
        .copied()
        .filter(|t| runtime.ai[*t].mech.destroyed)
        .collect();
    assert!(!wrecks.is_empty(), "no tank died");
    // **A wreck does not topple**: the leg arm seeds the fall for raw class 1
    // alone (`0x1003674F`–`0x100367A4`).
    for t in wrecks {
        let mech = &runtime.ai[t].mech;
        assert!(mech.fall.is_none(), "tank {t} fell");
        assert_eq!(mech.pitch_degrees, 0.0);
    }

    // The drive, at the misread starts.
    let misread = fight(&bytes, FormationFrame::Unconverted);
    assert!(
        misread.runtime.ai[misread.tanks[3]].mech.destroyed,
        "at the misread starts the LBTs kill the tanka"
    );
    assert!(
        misread.farthest > 1_000.0,
        "no tank drove: {}",
        misread.farthest
    );
}
