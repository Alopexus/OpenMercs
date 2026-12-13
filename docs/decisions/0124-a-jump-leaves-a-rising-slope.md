# ADR 0124: A jump leaves a rising slope

- Status: **Accepted**, 2026-11-02, the owner's call ("a mech can leave
  the ground with its jump jets even when walking up a slope"), **Classic
  too**. Built by the fleet's `jump-uphill` lane. A correction of both
  original builds, in both presets: `mercs_sim::jump_lift`,
  `JumpLift::Climb` by default; `JumpLift::Recovered` is both builds' snap,
  and every recording's made before `RULE` version 89.
- Related: [Primary Mech movement](../behavior/mech-movement.md), *Support
  and landing damage*; [Articulated controls and jump
  jets](../behavior/articulated-controls-and-jump-jets.md), *Directional jump
  physics*; [actor collision](../behavior/actor-collision.md) (the swept
  ground rule); ADR 0057 (the walk-off, the band); ADR 0040 and
  `a-threshold-is-per-update` (the original's frame step).

## Context

Found by the IK lab's measurement of the simulation's own jets
(`tools/ik-lab/jets.mjs`, the lab's native drive stepping a real
`MechState` over its grounds): a jump while walking up the hill never left
the ground. The slope under a 576 u/s walk rose 1.7 units a tick; the jets
add 0.089 a tick of climb a tick from rest; the support step marked the
candidate (below the surface) supported and the snap put the feet back on
the surface **and zeroed the vertical velocity**, every tick, so the climb
never built. The owner: a bug, to be resolved so that a Mech leaves the
ground on its jets walking up a slope; in Classic too, because the original
let a Mech jump uphill.

## The law, and the original's

The support step here: `MechState::settle_on_ground` forms `feet =
candidate_y - support` (the support asked under the candidate) and marks the
actor supported on `feet <= 0` while it is rising
(`movement::classic_actor_is_supported`: no band going up); the snap
(`snap_to`) puts the feet on the surface and zeroes the vertical velocity.
The swept ground rule (`plant_on_ground`, from the runtime's world sweep)
plants through the same snap on an upward-facing contact.

**Read in both builds for this decision** (a narrow read of the physical
update, 16-bit `mercsw.dll` and the 8-bit build; nothing quoted):

- **The support test and the snap are the original's.** The update clears
  `+0x78`, sets it on `feet <= 0`, and on `feet < 0` runs the landing arms
  and then writes the vertical velocity zero (the local and `+0xE2C`) and
  `y = support + clearance`, **unconditionally**: no test of the velocity's
  sign, no read of the jump byte, the charge (`+0xDF4`) or the thrust (16-bit
  `0x100395A5`-`0x10039745`; 8-bit `0x10029B77`-`0x10029C86`).
- **The swept ground rule plants a jumping Mech too** (16-bit
  `0x1003933A`-`0x10039381`, 8-bit `0x100299AC`-`0x100299CD`): in the
  contact branch only, outside a net game, an upward contact (normal `y >
  0.7071`) with the feet between 10,000 below and 1,000 above the support
  sets `feet = -1`, so the Mech is marked supported and snapped. It reads
  neither the jets nor the velocity.
- **Nothing between the integration (`0x10038EA1`) and the position write
  (`0x10039842`-`0x10039866`) treats a thrusting Mech differently**: no
  take-off arm, no impulse, no skipped query.

So the original's law is this project's, with one difference that matters
here: it stepped the update once a frame with the frame's ticks in it
(measured about 2.5). From rest an update raises a thrusting Mech `a·N²/2`
(`a` the thrust less gravity a tick, `N` the ticks in the update) while the
ground under the step rises `r·N` (`r` the slope's rise a tick at its speed);
while the ground wins the snap plants it and zeroes the climb, and the next
update starts from rest again. **It leaves only for `N ≥ 2r/a`.** At 2.5
ticks a frame that is a grade of about one or two degrees at a walk; the
8-bit build rounds each update's displacement to whole units and leaves no
rising step from a walk at normal frame rates; this project's one-tick
update leaves none at all. What does take off in every build: a Mech
standing on a slope, walking down or across one, on a gentle grade at a low
speed, or reaching a crest.

So **the owner's memory is not the binary's** at this steepness and speed
(a jump from a standstill on a slope, or a slow walk up a gentle one, does
leave in the original), and this is built as **a correction**, not a
recovery: the snap is recovered exactly, and the correction sits beside it.

## Decision

`mercs_sim::jump_lift::JumpLift`:

- **`Climb`** (the default, both presets): while the jets push the Mech up
  on this update — thrusting, with a positive vertical acceleration, so
  straight up with no direction held (`MechState::jets_lifting`, written by
  every step) — the snap still puts the feet on the surface but **keeps the
  climb**, a positive vertical velocity, instead of zeroing it
  (`jump_lift::velocity_after_snap`). The jets' climb then grows tick by tick
  exactly as it does on flat ground, and the Mech leaves the slope on the
  first update its climb outpaces the ground's rise.
- **`Recovered`**: both builds' snap, the velocity zeroed on every snap.

Both snaps go through it (`settle_on_ground` and `plant_on_ground` share
`snap_to`). `MissionRuntime::jump_lift` hands it to every actor's
integration, as `walk_off` is handed; `MechState::new` takes `Climb`, so the
lab, the AI's jump forecast (`jump_landing`'s ghost, a clone) and the net
client's prediction fly it too.

What it leaves alone, by construction and by test
(`only_a_lifting_jet_on_a_rising_slope_parts_the_two_rules`, tick for tick):
a Mech walking uphill without jets (its vertical velocity is zero at the
snap); a skate (jets with a direction on the ground: the vertical
acceleration is zero, so `jets_lifting` is false); a jump standing on a
slope, on flat ground, down a slope or across one (never snapped while
rising); every landing (a descending Mech's velocity is negative, and zeroed
as before, its impact charged as before); a Mech coasting up into a hillside
after its jets stop (not lifting: zeroed). The jets, the walk, the support
test and the band are unchanged.

**`RULE` version 89** (`Rules::jump_lift`, `mercs_campaign::ruleset::JumpLift`,
its byte after 84's): `Climb` in both columns, part of a preset's identity.
A recording made before version 89 decodes `Recovered` and replays as flown;
a save made before it takes the climb and keeps its preset. The assembly
hands the rule to `MissionRuntime::jump_lift` and prints it (`jump lift:`).
No lever. Why a `RULE` was needed: see *Single player* below.

## Measured

The IK lab's native drive (`tools/ik-lab/wasm/src/drive.rs`, the ignored
`jump_slopes`: a real `MechState` on a standard world, one tick at a time
over a plane; five seconds at the throttle on the slope, then a one-second
burn straight up with the throttle held; each case under both rules). The
Catapult (65 t, movement 4, jump 4: thrust 0.1184 a tick², 0.0888 net of
gravity; a walk 597 u/s, a run 1,193 u/s); the heaviest with stock jets,
the 95 t Executioner, has the same movement and jump and so the same numbers
tick for tick (the simulation's jets and walk take no tonnage).

| Slope, up | walk: recovered | walk: corrected | run: recovered | run: corrected |
| --- | --- | --- | --- | --- |
| 0 deg | off tick 1, apex 2,554 | the same | off tick 1, apex 2,554 | the same |
| 5 deg | held 181 of 181 | off tick 4, 2,411 over the slope | held 181 of 181 | off tick 7, 2,272 |
| 10 deg | held 181 of 181 | off tick 7, 2,270 | held 181 of 181 | off tick 14, 2,001 |
| 20 deg | held 181 of 181 | off tick 15, 1,984 | held 181 of 181 | off tick 30, 1,480 |
| 30 deg | held 181 of 181 | off tick 23, 1,680 | held 181 of 181 | off tick 50, 976 |

Standing on any of the slopes, and walking or running down or across them,
the two rules are the same in every column (62 of 78 pairs per chassis; the
16 that differ are exactly the walks and runs up). Raw:
`<lane-scratch>\jump-uphill\slopes-both.txt`.

`mercs-sim`: `a_jump_while_walking_up_a_slope_leaves_it` (a run up twenty
degrees: held all burn under the recovered snap, off within 90 ticks and over
300 units above the slope under the correction, landed again) and
`only_a_lifting_jet_on_a_rising_slope_parts_the_two_rules` (the walk without
jets, a skate up, a standing jump on the slope, flat, down and across, tick
for tick the same; a walk up five degrees not).

## Single player

**Ungated, two standard replays moved.** With the correction unconditional
(`080c860c`), `lut4scn1-classic.flight` and `lut4scn1-enhanced.flight` drifted
at the 68 s checkpoint (tick 12308); the other nine matched every
checkpoint, and the soak's fingerprint stayed `0x59a0704d2ca632d2`. The
case, found by a temporary trace of every actor's jets and climb in
`--replay-check` under each rule: **AI actor 8, the SJ Elemental
(`bodyarmr`)**, walking east up a grade of about 20% (some 4 units across
and 0.8 up a tick), lights its jets at tick 12124 (67.0 s), its manoeuvre 4.
Under the original snap it holds the ground for the 618 ticks to the
recording's end, its burn spent walking the hill (from y 5,426 to 5,902).
Under the correction it leaves on the first tick (the snap keeps 0.089 a
tick of climb), burns 117 ticks to tick 12240 (y 5,972, climbing 8.7 a
tick), peaks at y 7,238 on tick 12530 and is still in the air when the
recording ends (tick 12741). The player never jets in these recordings. With
the original's snap the same build replays both to all 70 checkpoints, so
the correction alone moved them. The owner's rule for this change: he sees
the case before it lands (`notes\questions.md`).

**Gated on `RULE` 89, all 11 match** (`3996595d`): `lane-sp-check.sh` prints
`11 of 11 matched` (every one 70 of 70 checkpoints, the script's exit 0)
and `soak fingerprint unchanged`; the archive test
`the_committed_standard_runs_replay_to_every_checkpoint` (the same
recordings replayed in-process) passes. No recorded value or fingerprint
was changed; the save fixture's `FIXTURE_FINGERPRINT` moved with the new
byte, as at every `RULE`. A new mission still flies the correction under the
gate: at `3996595d`, `whether_any_ai_mech_leaves_the_ground` and
`every_ai_jump_s_landing` print the corrected figures below (actor 8: 2,127
ticks airborne; 69 jumps landed).

**The archive tests that jet**, under each rule (both defaults switched by a
temporary edit, the source restored after; all three pass under both, no
assertion fails):

- `whether_any_ai_mech_leaves_the_ground` (`lut4scn1`, 20,000 ticks): actor 8
  (asked by arm 4, first firing on tick 10609) under the original snap fires
  905 ticks for a "jump height" of 743, all of it the hill, peak rise 0.97 a
  tick, **0 ticks airborne**; under the correction it fires 830 ticks for
  12,527, peak rise 13.75 a tick (the map's ceiling 13.812), **2,127 ticks
  airborne**. Actor 10's arms run 0, 2, 8 instead of 0, 2, 7, a knock-on.
  The player's five-second burn on flat ground is the same (10,372 units).
- `a_walk_off_falls_as_a_jump_s_descent`: the same under both.
- `every_ai_jump_s_landing`: 69 jumps landed instead of 65, still none in a
  narrow corridor and two meeting a box's side. New: `gra4scn1`'s Jenner
  (slot 2; off at 21.2 s, peak 78.2 m, down at 30.1 s), `lut4scn1`'s
  Elemental (slot 8; off at 58.7 s, peak 36.2 m, down at 64.3 s);
  `sig3scn1`'s Black Hawk (slot 2) takes a changed course after its first
  jump (which now peaks 14.7 m, not 10.4) and jumps at 128.0 and 151.7 s
  instead of 97.1 s, and its Uller (slot 3) jumps at 166.1 s. Every changed
  flight is an AI jump through manoeuvre 4, the arm that burns uphill.

**The IK lab**, a wasm of each rule (`jets.mjs`, `jets.mjs --remade`,
`check.mjs --all --remade`): `check.mjs` is the same under both apart from
its timing column. In `jets.mjs`, plain and remade, the only segments that
differ are on the hill, for all three chassis (Catapult, Timber Wolf,
Commando): *jump* (from a walk), *jump from a run* and *jump and glide* (from
a walk), which leave the ground under the correction (the Catapult's jump:
54 frames off the ground in the burn and 246 after, where the original's
snap keeps it on the hill throughout). The hop (standing) and every segment
on flat ground are the same.

## Consequences

- A jump from a walk or a run up any slope leaves the ground within a
  fraction of a second, later the steeper the slope and the faster the walk
  (the climb must outpace `r`), and flies from there as a jump does.
- The AI's jumps uphill (manoeuvre 4's burns on `lut4scn1`, recorded in
  `mech.rs`'s five-second-burn test as rising 610 units "all of it the hill
  they walked up") now leave the ground too.
- Found in the same read, **not changed here**: a non-zero legs-pan input
  cancels the vertical thrust in both builds as a direction key does
  (gravity alone while rising, zero otherwise; 16-bit
  `0x10038C4E`-`0x10038C85`, 8-bit `0x10029442`): a pilot steering while
  pressing jump gets no lift from rest. This project passes a legs pan of
  zero to `classic_jump_jet_acceleration`, so its jets always lift. And the
  ground query's height argument is the higher of the old and the candidate
  origin heights (`0x100391ED`, `0x1003957B`), not the candidate's alone as
  `mech-movement.md` said; corrected there.
