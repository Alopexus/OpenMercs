# ADR 0109: Enhanced plants a Mech's feet

- Status: **Built**, 2026-10-31, unflown; `RULE` version 83 (one byte after
  82's). **An Enhanced departure** in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md); Classic keeps the original's
  recovered walk cycle to the frame.
- The owner's decisions: design plan, "The owner's decisions"
  (2026-10-28) and "Questions for the owner" (answered 2026-10-31).

## Context

Today a Mech's legs play the chassis's `ANIM` cycle on the mission tick at
three fixed tempos, and the body stands on the ground under its centre
lifted onto its lowest foot. So every foot slides through its stance (140
to 550 units a step on the M0 bench, the Cicada's 1,190), a foot on a slope
or a step is buried or hangs by up to 400 units, and the legs walk on for
two to four seconds after the Mech has stopped. The owner asked for planted
feet on every chassis, seeded by the original's own cycle, Enhanced only,
with a calmer hip bob than the original's.

## Decision

Under `Presentation::mech_gait` (`MechGait::{Recovered, Planted}`, Planted
in Enhanced's column), the client draws a Mech's legs with
`mercs_assets::gait`:

1. **The seed**: each chassis's walk, run and reverse loops, read by
   playing the recovered cycle itself and evaluated at a continuous phase;
   what each loop does with its feet (stance by the original's own contact,
   duty, stride, step height, the stance's middle) is measured from its
   poses, so there is no per-chassis table.
2. **The clock**: the phase advances by the distance travelled over the
   measured stride (the feet cannot slide by construction), walk and run
   mixed near the selector's threshold (the owner's answer 1), a creep
   cadence at low speed, the player's turn in place stepped through a
   turning radius (the AI's left out: answer 3), and on a stop each foot
   steps home and the clock freezes.
3. **The planner and the solve**: footholds locked in the world at
   touch-down, their height re-read from the ground every frame; swings to
   the moving neutral; the leg solved in its bend plane (two segments
   exactly, the ankle chassis as a stub chain), the knee kept on the side
   the chassis's cycle bends it, the sole turned to the ground.
4. **The body**: over the feet, never under the centre; the original's mean
   carriage kept, its bob kept only in part as a smooth dip after each
   footfall (answer 2), a slope leaning it, a ledge read as level.
5. **The draw** (`crates/mercs-client/src/mech_gait.rs`,
   `Client::step_mech_gaits`): one walk per Mech, stepped once a presented
   frame from the poses as drawn (interpolated where interpolation is on),
   before the world is composed, in the window's loop and the self-test's.
   Both draw paths take its pose: the archive's (`push_actor`, stood on the
   model's feet offset without the contact lift) and the remade one, whose
   rig is the archive's moved to the remade hinges and soles
   (`mercs_assets::gait::pivoted`, `GaitRig::with_soles`;
   `remake_mission::Posing`). The target pane, the chase view's player and
   the cockpit's bob (the same law, the planted body's eye) follow it. A
   Mech is solved every frame within 250 m of the eye, every second frame
   within 700 m, every fourth within 1.5 km, and past that takes the
   recovered cycle; so does a wreck, an emplacement or vehicle, a Mech off
   its feet in a fall, or one more than 60 units over the ground (a jump:
   M2). Its plants are the footsteps (the step sound, the wading splash and
   the player's rumble); the gait-change sound stays the cycle's.
6. **Presentation only.** The simulation's rig, muzzles, eye and hit boxes
   stay the archive's static ones, the torso keeps the simulation's twist
   and tilt exactly, and nothing in `mercs-sim` or any `classic_*` path
   changes. The replays and the soak fingerprint are untouched.

The byte is 0 recovered, 1 planted; an older save takes its preset's
column. The lever `MERCS_MECH_GAIT=recovered|planted` overrides the rule;
`MERCS_MECH_GAIT_BOB`, `_STRIDE` and `_LEAN` tune a review.

## Consequences

- Footsteps, splashes and rumble follow real plants under Planted.
- The drawn arms swing a little differently from the static muzzles: the
  gap existed before (project notes) and is not widened.
- Jumps, falls, limps and death poses are later milestones (M2 to M4).
