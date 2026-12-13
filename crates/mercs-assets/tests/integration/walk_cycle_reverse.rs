//! **An AI Mech's reverse waits for its walk cycle** (`RULE` version 130, ADR
//! 0256), against lane r-backdelay's model of the original's sequencer over
//! the archive's key arrays (`testfig.py`).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-assets --test integration walk_cycle_reverse:: -- --ignored
//! ```

use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::{MechInput, MechState};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

fn catalog(class: u32) -> Option<mercs_sim::weapons::WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The update the reverse byte is set on.
const BYTE_AT: u32 = 1_000;
/// How long after the reverse node the byte clears.
const HELD_PAST_THE_NODE: u32 = 400;

/// What one run did, every figure an update number from 1.
#[derive(Debug, Default)]
struct Run {
    /// Each change of the cycle's current gait: the update and the new gait.
    transitions: Vec<(u32, i8)>,
    /// The update the cycle reached the reverse.
    node: Option<u32>,
    /// The first update from the byte's clearing on with the cycle out of
    /// the reverse.
    left: Option<u32>,
    /// The first update from the byte on whose drive slowed the Mech: the
    /// first reversed drive.
    reversed: Option<u32>,
    /// The first update after that whose drive sped it up again.
    forward_again: Option<u32>,
}

/// A Mech seated at rest, the throttle held full from the first update (the
/// fast tempo, the run requested), the byte set at [`BYTE_AT`] and cleared
/// [`HELD_PAST_THE_NODE`] updates after the cycle reached the reverse; the
/// drive on the cycle (`RULE` 130) or on the byte (`RULE` 124 as built).
fn run(mut mech: MechState, by_cycle: bool) -> Run {
    mech.reverse_by_cycle = by_cycle;
    mech.throttle_ramp.current = 1.0;
    mech.throttle_ramp.target = 1.0;
    let mut out = Run::default();
    let mut gait = mech.gait_cycle.as_ref().expect("a cycle").current();
    let mut speed = 0.0_f32;
    for update in 1..=BYTE_AT + 1_600 {
        let reverse = update >= BYTE_AT
            && out
                .node
                .is_none_or(|node| update < node + HELD_PAST_THE_NODE);
        let input = MechInput {
            throttle: 1.0,
            reverse,
            ..MechInput::default()
        };
        mech.step(&input, 1);
        let now = mech.gait_cycle.as_ref().expect("a cycle").current();
        if now != gait {
            out.transitions.push((update, now));
            gait = now;
        }
        if out.node.is_none() && now == 2 {
            out.node = Some(update);
        }
        if out
            .node
            .is_some_and(|node| update >= node + HELD_PAST_THE_NODE)
            && now != 2
            && out.left.is_none()
        {
            out.left = Some(update);
        }
        let forward = mech.forward();
        let along = mech.motion_x.velocity * forward.x + mech.motion_z.velocity * forward.z;
        if update >= BYTE_AT {
            if out.reversed.is_none() && along < speed - 1e-4 {
                out.reversed = Some(update);
            } else if out.reversed.is_some() && out.forward_again.is_none() && along > speed + 1e-4
            {
                out.forward_again = Some(update);
            }
        }
        speed = along;
    }
    out
}

/// **The forward window and the hold are the original's** (lane
/// r-backdelay's model, `testfig.py`, one sequencer call an update): a Kit
/// Fox seated at rest at full throttle, the byte set at update 1000, reaches
/// the reverse at 1290 (activation at 1, walk at 2, run at 86, back to the
/// walk at 1094, the reverse at 1290, the walk at 1827), its drive reversing from the next
/// update; with the byte cleared 400 updates after the node the reverse
/// holds 137 more and the drive goes forward on the update after. The same
/// start gives a Jenner 315 and 295, a Fire Moth 319 and 212, a Centurion 473
/// and 180, a Mad Dog 430 and 399. Under `RULE` 124 as built the drive
/// reverses on the byte's own update and goes forward on its clearing.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn an_ai_mechs_reverse_waits_for_its_walk_cycle() {
    let bytes = archive();
    let pairs = assembly::spawnable_mechs(&bytes);
    for (chassis, window, hold) in [
        ("kitfox", 290, 137),
        // The Inner Sphere Jenner binds the Jenner's `JENNANIM`, period 42.
        ("isjenner", 315, 295),
        ("firemoth", 319, 212),
        ("centurio", 473, 180),
        ("maddog", 430, 399),
    ] {
        let pair = pairs
            .iter()
            .find(|pair| pair.chassis.eq_ignore_ascii_case(chassis))
            .unwrap_or_else(|| panic!("{chassis} spawns"));
        let fresh = || {
            assembly::mech_from_pair(&bytes, &pair.chassis, &pair.configuration, &catalog, 1.0)
                .unwrap_or_else(|| panic!("{chassis} builds"))
        };
        let cycle = run(fresh(), true);
        println!("{chassis} ({}): {cycle:?}", pair.configuration);
        let node = BYTE_AT + window;
        assert_eq!(cycle.node, Some(node), "{chassis}'s forward window");
        assert_eq!(
            cycle.reversed,
            Some(node + 1),
            "{chassis}'s drive reverses after the node"
        );
        let left = node + HELD_PAST_THE_NODE + hold;
        assert_eq!(cycle.left, Some(left), "{chassis}'s hold");
        assert_eq!(
            cycle.forward_again,
            Some(left + 1),
            "{chassis}'s drive forward again"
        );
        if chassis == "kitfox" {
            assert_eq!(
                cycle.transitions[..5],
                [(2, 0), (86, 1), (1094, 0), (1290, 2), (1827, 0)],
                "the Kit Fox's gaits"
            );
        }
        let at_once = run(fresh(), false);
        assert_eq!(
            at_once.reversed,
            Some(BYTE_AT),
            "{chassis} under RULE 124 as built"
        );
        assert_eq!(
            at_once.forward_again,
            at_once.node.map(|node| node + HELD_PAST_THE_NODE),
            "{chassis}: forward on the byte's clearing"
        );
    }
}
