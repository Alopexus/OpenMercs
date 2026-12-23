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

## Amended 2026-12-23: a lower body, hips fastened to the torso, a reverse of its own, and a steady foot uphill

The owner flew eight newly remade Mechs, twice. These things in the walk came of it.

**A lower body** (`Tuning::crouch`, a share of the leg, 0 for every Mech whose package does not say). Of the
Summoner, the Flashman and the Assassin: "Lots of short small footsteps currently"; of the Javelin: "could use longer
strides, more time with both legs in the air at a running pace". Their walks had been tuned only to keep a leg under 97
percent of its length, and had bought it with a stride of 0.57 to 0.80 s where the Mechs he likes take 1.1 to 2.2. The
original's own walk carries the hips at a height that leaves a remade leg no longer step. The body may now be carried
lower by a share of the leg, moving only. Their packages carry the new walks: at half and full throttle a stride of 1.42
and 1.18 s (Flashman), 1.18 and 1.15 (Summoner), 0.78 and 0.99 (Assassin), 0.94 and 1.13 (Javelin), none past 97 percent
on the level.

**Hips fastened to the torso** (`Tuning::hips_lock`, 0 for every Mech but the Nova). Of the Nova: "the hip pivot needs to
be locked to the torso for this mech and instead the thighs of the legs need to be able to pivot on their ball joints".
Its arms hang outside its legs on the hips' axle but turn with the torso, so whatever turned the hips parted the arms
from their shoulders. Taking the torso's twist alone was not enough: "turning while moving forward or reverse at speed
still has the hips cylinder rotating and clipping out of the body", for in a turn the hips and legs also turn toward the
way the body goes (`drift_hips`), 45 degrees from the torso at full stick. The hips are now drawn as one piece with the
torso, whatever turns either; each leg hangs from its end of the axle and turns there, about its own hip. The
simulation's torso, its fire origins and its aim are as they were.

**The reverse's own step** (`reverse_stride`, `reverse_lead`, `reverse_centre`, `reverse_duty`, `reverse_bob`; 1 for a
Mech that names none). "The summoner bobs up and down strangely when reversing", and the Assassin and the Javelin "might
need a look also". The stride and lead tuned going forward were taken into the reverse, whose loop already stands behind
the hip: the Summoner's foot went from 91 to 371 behind its hip on a leg of 422, and the body sank 281 each stride to
reach it. Told apart, its body moves 37; the Assassin's and the Javelin's full reverse stride takes 0.80 s where it took
0.50 and 0.57. The Flashman had the Summoner's fault (a third of its leg) and the Nova's is steadier in a turn. Nothing
going forward changes, to the bit.

**A shorter step in a hard turn** (`turn_stride`, there since 2026-11-01 at 0): the Summoner's and the Flashman's
lengthened strides ran out of reach with the stick hard over at speed, and the body jumped 22 percent of a leg in a
frame. 0.4 and 0.3 bring that to 2 and 7; the Stalker's 0.2 cures a smaller one to one side. Straight ahead it does
nothing.

**A steady foot uphill** (every Mech). Of the Stalker: "a small wobble in each of it's thighs while walking up-hill".
At a run a trailing foot is carried on with the body once it is as far behind its hip as the leg reaches
(`run_carry`), and how far that is was read from the foot's height at the last frame. On a slope the height is what the
answer changes, so up a steep one each frame undid the last: the Stalker's foot went 100 units to and fro every frame
at 22 degrees and its thigh 18 degrees, the Nova's shin 33. The place on the slope at the leg's reach is now found
directly (`carry_back`): 0.6 and 0.3 degrees. The level is unchanged to the bit.

**Quick changes between forward and reverse** (`Tuning::turnabout`, 1; every Mech). "The legs seem to sometimes get a
bit confused and hop around a bit unnaturally and the torso sometimes dips for a moment as it recovers." Three causes,
all in the frames where the body passes through a stop. A first step leads by a whole stride's stance whichever way the
body goes, and leapt 1.5 legs in a frame as the way flipped. The run's hold on the place a foot swings from went with the
run, and the foot was swept back to where it had lifted. And the body sank after a planted foot it was leaving, up to 77
percent of a leg. While the throttle asks for the other way, and until each foot has stepped that way, a foot is now kept
within its leg's reach and to a swing's pace, one waits for the other to come down, and the body sinks 5 percent for a
foot left behind, which steps. Over twelve remade Mechs thrown over every 2, 1 and half seconds and irregularly, the most
the body sinks is 7 to 15 percent of a leg, from 16 to 77. A walk that keeps its way, straight or turning, is the same to
the bit.

Left as it is: going down a hill steeper than about 25 degrees the body is raised in one frame for a leg folded too
tight, which moves a thigh by about 3 degrees on every Mech, those flown and passed among them.

Each is a lab slider and a lever (`MERCS_MECH_GAIT_CROUCH`, `MERCS_MECH_GAIT_HIPS_LOCK`,
`MERCS_MECH_GAIT_REVERSE_STRIDE` and so on). Presentation only: no
`RULE`, nothing in a recording.
