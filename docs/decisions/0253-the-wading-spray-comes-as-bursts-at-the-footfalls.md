# ADR 0253: The wading spray comes as bursts at the footfalls and the landings, not as a constant plume

- Status: **Built**, 2026-12-08 (branch `fleet/wr7-spray`). **Unflown.** The picture
  only: no rule, no ruleset field; every recording replays as before.
- The owner's wish (the go-live plan, item 2, 2026-12-07): the spray while
  wading should come as bursts when a foot lands and when a Mech lands in water,
  not as a constant plume. He has picked no look; the plan's own proposal
  stands: build it both ways behind a lever, and he picks from the seat and
  from outside.
- Related: ADR 0218 (the water answers a Mech: the marks, the foot bursts, the
  landing's crown); `wading.rs`; `hardware/plumes.wgsl` (the Spray and Splash
  kinds).

## What drew the spray

`wading::sprays()` made, every frame, one `Spray` plume over every Mech whose
feet stood 30 cm or more under water: a low stir at a stand, thrown higher with
speed, scaled by tons. Beside it, since ADR 0218, each planted foot that lands
in water throws a `Splash` burst (`observe_atmospherics`, from the planted
walk's footholds), and a Mech that lands or falls in throws the larger crown.

**Which walkers threw a foot burst** (counts, `MERCS_WADE_SPRAY_TRACE=1`, the
water-review probe on bet1scn1's river, 2 m deep, the Catapult, running at
62 km/h, walking at 31):

| walk | footsteps in water | foot bursts before | constant plumes a frame |
|---|---|---|---|
| planted (Enhanced, what he flies) | 14 | 14 | 1 |
| archive cycle (`MERCS_MECH_GAIT=recovered`) | 16 | **0** | 1 |

A walker on the archive cycle plants no foothold, so it threw no burst; a
Mech beyond the planted walk's distance ladder (`mech_gait::solve_every`) is
the same. Classic draws no river and so no spray: the launcher's Classic
environment fails the probe's precondition ("the relief is under the
mission"). Vehicles (class other than 1) have no feet; they had only the plume.

## The lever: `MERCS_WADE_SPRAY`

- **`bursts`** (unset; the default, because it is what he asked for): no constant
  plume. A footfall in water throws a burst, sized by the Mech's tons and its gait
  as before, and by its speed too (0.7 of it at a stand, 1.3 at 60 km/h); a walking
  Mech's is thrown 1.5 times as wide and 2.2 as high, the lift fading to none as it
  breaks into a run (`WALK_LIFT`), because at a walk the plain foot burst was faint
  once the plume's mist was gone (the first sheet's fault).
  A walker with no foothold gets its burst from the footstep the wading sound is
  already timed by (`Wading::step`'s record), thrown at a foot's side of the Mech, the
  feet alternating; a planted walker's own bursts are not doubled. The landing's
  and the fall's crown are as they were. A vehicle keeps the low wake (below).
- **`wake`**: `bursts` and a low wake between the steps: from 12 km/h, whole at
  30 km/h, 0.6 of the plume's width and 0.3 of its height, nothing at a stand.
- **`plume`** (or `constant`): today's plume and today's foot bursts, as
  drawn before (the numbers are pinned by the test).

The log says which: `wading: spray Bursts (...)`. `MERCS_WATER_MARKS=off` leaves
the water as it was, plume included. `MERCS_WATER_MARKS_TUNE=spray=<n>` scales
the new foot bursts (and was already the plume's scale).

Counts, by the same trace (`bursts` against `plume`): planted walk 14 footsteps,
14 foot bursts, 0 constant plumes (was 14 and 1); archive cycle 16 footsteps, 16
foot bursts, 0 constant plumes (was 0 and 1); at a walk, 21 and 21.

## What he picks

`bursts`, `wake` or `plume` as the default. From the sheets (bet1scn1's river,
the Catapult, chase camera; `imports\remake\world\world-remake-7\spray\sheets`):
at a run the planted foot bursts arrive every 0.17 s and already make most of what
the eye reads, so `plume`'s extra is a thin constant haze at the shins and the three
rows differ little; at a walk (31 km/h) `plume` is a steady mist and `bursts` a
puff at each footfall with clear water between; `wake` adds a faint haze to that.
The water marks already draw the surface wake, so `wake`'s shin spray adds little
that can be seen. A standing Mech shows nothing in any of the three (the plume's
30 cm stir is not visible); a landing's crown is the same in all three (the plume
only added a spray round the feet as the Mech went in). **From the seat no spray is
seen in any of the three**: the feet are under the dash.

## Not measured

The cost by the GPU's timers (the water-review probe runs no timers: "no GPU timer
to judge by here"; by count `bursts` makes one plume a Mech less, 0 against 1 a
frame, and the foot bursts alive are as many as before, 2 to 4; not expected to
move); the Mech weights other than the Catapult (65 t); a vehicle or an
Elemental wading (none was found to wade in the probe's scene); distant Mechs
beyond the planted walk's ladder under the fallback; the sound's timing against
the burst by ear.
