//! **A group its own live record has parked stands still, and wakes up cold.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration parked_actors:: -- --ignored --nocapture
//! ```
//!
//! **Why this exists.** `mercs_sim`'s kernel tests pin the state change's entry
//! and exit actions on an actor arranged by hand. What they cannot pin is the
//! thing a player sees, which is about a *mission*: a reserve group the archive
//! authored to wait, sitting where it spawned for the length of the mission
//! while the AI keeps commanding it forward — and then taking its six to eight
//! seconds to start when its trigger finally comes.
//!
//! It was worth building as a test rather than leaving to a flight because the
//! property is **hard to see from the cockpit**: a Mech standing still looks the
//! same whether it is parked, powered down, out of orders, or simply somewhere
//! you are not. Here the four are distinguishable.
//!
//! **The measurement is that it is commanded and still.** Asserting only that a
//! parked actor does not move would pass just as well if nothing were driving
//! it — which is not the case, and assuming it is what hid the defect this
//! pins. So both halves are required: the AI writes a throttle on essentially
//! every parked tick, and the Mech does not travel. The dead reactor is the only
//! thing between them.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::ai::AiState;
use mercs_sim::mech::MechInput;
use mercs_sim::movement;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::WeaponClass;

/// Long enough for a group's records to advance and for a released one to
/// finish starting up: about 110 seconds at 182 Hz.
const TICKS: u32 = 20_000;

/// Six scenes that between them author twenty-odd parked actors, measured.
///
/// `gra3scn1` and `lut4scn1` author none and are left out deliberately: a scene
/// with nothing to say would only dilute the count below.
const SCENES: &[&str] = &[
    "bet3scn1", "dou1scn1", "bet5scn1", "dom1scn1", "iva5scn1", "sig3scn1",
];

/// What a parked actor is allowed to drift, in world units.
///
/// **Not a tolerance chosen to pass.** A parked actor is commanded four fifths
/// of the axis maximum every tick, and before the reactor was coupled to the
/// state one covered 254,102 units in forty thousand ticks. Anything past a
/// single unit means the command is reaching the drive.
const MAX_DRIFT: f32 = 1.0;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// One actor's life, as far as this test cares.
#[derive(Debug, Default)]
struct Watched {
    parked_ticks: u64,
    /// Parked ticks on which the AI wrote a throttle.
    commanded_ticks: u64,
    /// Parked ticks on which the reactor was not `SHUTDOWN`.
    awake_ticks: u64,
    /// The furthest it got from where it stood when it was first parked.
    drift: f32,
    /// The tick it left the parked state, if it did.
    released_at: Option<u32>,
    /// The lifecycle it was left in on that tick, which the exit writes.
    power_at_release: Option<i32>,
    /// The furthest it got from that spot inside the start-up window.
    drift_after_release: f32,
}

fn flat_distance(a: Vector3, b: Vector3) -> f32 {
    let (dx, dz) = (a.x - b.x, a.z - b.z);
    (dx * dx + dz * dz).sqrt()
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_parked_group_stands_still_while_the_ai_keeps_commanding_it() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    let mut parked_actors = 0usize;
    let mut releases = 0usize;

    for scene in SCENES {
        let closure = assembly::closure_of(&resources, scene);
        assert!(!closure.is_empty(), "{scene} resolved to nothing");
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let (mut runtime, report) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
                .expect("the scene should assemble into a runnable mission");
        measure_actors(&bytes, &mut runtime, &report);
        let scene_world = world::assemble(&bytes, &closure);
        scene_world.install(&mut runtime, &report.statics);

        let count = runtime.ai.len();
        let mut watched: Vec<Watched> = (0..count).map(|_| Watched::default()).collect();
        let mut anchor: Vec<Option<Vector3>> = vec![None; count];
        let mut release_anchor: Vec<Option<Vector3>> = vec![None; count];
        let parked = AiState::Shutdown as i16;
        // **The guaranteed part of the start-up, not the whole of it.** The
        // `OFF` arm sets the timer to `now + rand(0x16A) + 0x43E` and the
        // transition is strict, so an actor cannot be `RUNNING` before
        // `STARTUP_TICKS` have passed however the draw fell. Asserting across
        // the jitter as well would be asserting the draw: a small one leaves the
        // actor free to drive inside the rest of the window, quite correctly,
        // and that is what the first run of this test caught in itself.
        let window = u32::try_from(movement::STARTUP_TICKS).unwrap_or(0);

        let mut coasting = vec![0u32; runtime.ai.len()];
        let input = MechInput::default();
        for tick in 1..=TICKS {
            runtime.step(&input);
            for (index, actor) in runtime.ai.iter().enumerate() {
                let watch = &mut watched[index];
                let here = actor.mech.position;
                // **Anchored once the actor is at rest.** An actor parked while
                // it was charging coasts to a stop under the same drive that
                // stops any Mech with its throttle gone; that run-out is not the
                // default arm driving it, and it is the default arm this measures.
                let moving =
                    actor.mech.motion_x.velocity != 0.0 || actor.mech.motion_z.velocity != 0.0;
                if actor.rules.state == parked && anchor[index].is_none() && moving {
                    coasting[index] += 1;
                } else if actor.rules.state == parked {
                    let from = *anchor[index].get_or_insert(here);
                    watch.parked_ticks += 1;
                    if actor.input.throttle.abs() > 0.01 {
                        watch.commanded_ticks += 1;
                    }
                    if actor.mech.power.state != movement::power::SHUTDOWN {
                        watch.awake_ticks += 1;
                    }
                    watch.drift = watch.drift.max(flat_distance(here, from));
                } else if anchor[index].is_some()
                    && watch.released_at.is_none()
                    // **Two ways out of `shutdown` that are not releases**, and
                    // both are on `iva5scn1`. Into `dead`: that state takes the
                    // same entry arm, so the exit's `OFF` is immediately `OR`ed
                    // back to `SHUTDOWN` and the actor is as parked as before.
                    // And into `unassigned` with the Mech destroyed: the death's
                    // AI reset puts a wreck in state 12, which is a corpse rather
                    // than a group whose orders arrived. Reading either as a
                    // release is what the first runs of this test caught.
                    && !mercs_sim::ai::classic_state_entry_goes_dormant(actor.rules.state)
                    && actor.rules.state != mercs_sim::ai::UNASSIGNED_STATE
                    && !actor.mech.destroyed
                {
                    watch.released_at = Some(tick);
                    release_anchor[index] = Some(here);
                    // **A released actor parks again where its fight left it**,
                    // so the next parked stretch is measured from there. Since
                    // arm 0's close-in request was wired (2026-09-18) a released
                    // `dom1scn1` actor fights across 2,265 units before it is
                    // parked again, which the first anchor read as drift.
                    anchor[index] = None;
                    watch.power_at_release = Some(actor.mech.power.state);
                }
                if let (Some(at), Some(from)) = (watch.released_at, release_anchor[index])
                    && tick <= at + window
                {
                    watch.drift_after_release =
                        watch.drift_after_release.max(flat_distance(here, from));
                }
            }
        }

        println!("{scene}:");
        for (index, watch) in watched.iter().enumerate() {
            if watch.parked_ticks == 0 {
                continue;
            }
            parked_actors += 1;
            println!(
                "  ai {index:2}: parked {:6}, commanded {:6}, awake {:6}, drift {:6.1}, \
                 released {:?} then drifted {:6.1}",
                watch.parked_ticks,
                watch.commanded_ticks,
                watch.awake_ticks,
                watch.drift,
                watch.released_at,
                watch.drift_after_release,
            );

            assert!(
                watch.drift <= MAX_DRIFT,
                "{scene} ai {index}: a parked actor travelled {:.0} units, so its \
                 reactor is not down and the default arm is driving it",
                watch.drift
            );
            assert_eq!(
                watch.awake_ticks, 0,
                "{scene} ai {index}: parked with a live reactor on {} of {} ticks",
                watch.awake_ticks, watch.parked_ticks
            );
            // **The half that makes the stillness mean anything.** The AI writes
            // four fifths of the axis maximum while the actor is parked; if it
            // stopped, this test would pass for the wrong reason.
            //
            // **Half, not nearly all, and the reason is not established.** Most
            // parked actors are commanded on 97 to 100 per cent of their parked
            // ticks, but `iva5scn1`'s third is commanded on exactly every other
            // one — 10,000 of 19,999 — its throttle alternating 0.8, 0.0, 0.8.
            // **It is not the state change doing it**: the state, the dormant
            // bit, the lifecycle and `entered_state` were each measured steady
            // across the pair, so no entry action is firing. That leaves the rule
            // pass deciding on alternate ticks and the handler being skipped,
            // which is the documented order — but what then writes the zero has
            // not been found, so it is recorded rather than guessed at. It does
            // not weaken what this measures: four fifths of throttle on ten
            // thousand ticks against zero travel says what it needs to.
            //
            // **A third since classes 2, 5 and 8 were built.** `bet5scn1`'s
            // parked fifth is commanded on 7,180 of 19,999 ticks: its throttle
            // falls to zero at about tick 7,200 and stays there, while the
            // scene's three class 5 gunships, player-aligned and newly built,
            // fly down to within 45,000 units of it without firing. It is not
            // destroyed and its state does not change. **Traced 2026-09-18**:
            // from tick 7,181 its rule 1 sends it to `shutdown` from `shutdown`
            // every tick; `0x1000AF67` runs the entry, whose arm zeroes the
            // throttle (`0x1000A7C7`), and the evaluator having decided, the
            // handler that writes four fifths is skipped.
            assert!(
                watch.commanded_ticks * 3 >= watch.parked_ticks,
                "{scene} ai {index}: commanded on only {} of {} parked ticks, so \
                 its stillness does not show that the reactor is what stops it",
                watch.commanded_ticks,
                watch.parked_ticks
            );

            if watch.released_at.is_some() {
                releases += 1;
                // **`OFF`, not `RUNNING`.** `0x1000A612` writes the lifecycle
                // to zero, so a released group starts its reactors from cold.
                assert_eq!(
                    watch.power_at_release,
                    Some(movement::power::OFF),
                    "{scene} ai {index}: released into lifecycle {:?} rather than OFF",
                    watch.power_at_release
                );
                assert!(
                    watch.drift_after_release <= MAX_DRIFT,
                    "{scene} ai {index}: moved {:.0} units inside the fixed part of
                     its start-up, so a released group is not restarting cold",
                    watch.drift_after_release
                );
            }
        }
    }

    assert!(
        parked_actors >= 12,
        "only {parked_actors} parked actors across {} scenes, so this asserts far \
         less than it was built to",
        SCENES.len()
    );
    assert!(
        releases > 0,
        "no parked group was ever released, so the cold-restart half of this test \
         measured nothing"
    );
    println!("{parked_actors} parked actors, {releases} of them released");
}
