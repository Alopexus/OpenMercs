# ADR 0227: The anti-missile system, recovered (both presets) and tuned (Enhanced)

- Status: **Accepted**, 2026-12-04, **flown** (`missiles2-f54b94a8`, both
  presets): "Tested and AMS is working as it should in enhanced and classic
  modes. Good." The odds and the bin as built. `RULE` version 112 (one byte after
  111's). **A recovery in both presets**, with **Enhanced's own odds**: Classic
  the original's interceptor and odds, Enhanced the same interceptor with the
  owner's odds per missile. Every recording made before 112 keeps this
  project's AMS before (a gun that stopped nothing). Enhanced's odds are the
  owner's to pick (the table below); the build carries the recommendation.
- The owner (2026-12-04): "We do need to recover the AMS behaviour for as the
  original does it, (classic and enhanced) and tune for enhanced"; earlier,
  "double-check that AMS is very effective vs ARROW IV and reasonably
  effective vs LRMs and SRMs"; and "Don't change existing loadouts".

## Context

Read in both builds by the missiles lane (`docs/behavior/weapons-and-projectiles.md`,
*The anti-missile system*; the research notes `<lane-scratch>\missiles\ams\report.md`).
The original's AMS is **an automatic interceptor**: the `AMS` and `cAMS`
records' `+0x00` detector runs on every slot every update, opens a 24-round
cycle when a missile closes on its owner within 500 m from a side whose
relation to the player differs from the owner's, and the cycle's cadence
calls a fire method that takes one to five rounds and runs an intercept pass
in place of a projectile. Each missile is rolled once (78 per cent pass,
over the random table) for a kill distance between 25 m and where it was
seen; one inside its kill distance of any AMS owner is shot down at the next
update, its terminal effect played, delivering nothing to its target (an
Arrow IV still splashes). Six shipped configurations carry one: the AS7-K
Atlas `ATL01STD` (in 26 missions), `BHK00STD`, `GRM00STD`, `HOR01STD`,
`RAV00STD`, and `EXE02STD`'s `cAMS`.

This project ran none of it: an `AMS` was an ordinary pool weapon no key
selects, which an alpha strike fired as zero-damage tracers.

## Decision

`Rules::anti_missile` (`AntiMissile::{Absent, Recovered, Tuned}`),
**Recovered in Classic's column, Tuned in Enhanced's, Absent for a recording
made before 112**; `mercs_sim::anti_missile`, `MissionRuntime::anti_missile`.

- **The slots are the runtime's.** While the rule is not `Absent` every
  Mech's weapon loop leaves an `AMS` slot alone (`MechState::ams_driven`);
  an alpha strike may still open its cycle, as the original's does. The
  runtime's pass (`MissionRuntime::step_anti_missile`), after the pool's
  update as the original's control pass follows its pool walk, runs for every
  pilot, then every AI actor, that is running and not shut down or
  destroyed: the detector on a ready slot, then the cadence's fire calls
  (`anti_missile_call`: rounds from the shared random stream and the bin,
  the record's two effects and its sound, the intercept), the recycle, ready.
  An empty bin kills the slot for the mission.
- **The kill distance is the pool's** (`ProjectilePool::kill_distance`, the
  original's `+0x60`, reset with every entry), and a shot marked down
  (`shoot_down`) ends at the head of the next update as an `Impact` with
  `shot_down` set: the runtime plays its terminal effect, owned by its firer
  (so an Arrow IV's splashes), attaches it to nothing, and delivers nothing.
- **Enhanced's odds** (`anti_missile::TUNED`): an Arrow IV 99 (it always
  passes), an LRM 50, everything else (SRMs, Streaks, NARC, the torpedo) 50;
  Classic's 75 for every missile.

**`TOGGLE_AMS`** (added after the owner's flight: "Yes, however a more
sensible keybind might be preferred since we now use the WASD keys for
movement"): `0x1000CBE0` flips each of the local player's AMS slots on its
own, a ready one parked (the original's state 4, which the update never
advances) and a parked one woken, leaving one mid-cycle or dead alone, and
says *Anti-missle suite* with *disengaged* (the voiced suffix 2) or *engaged*
for the last it changed, nothing where it changed none; no lifecycle gate
(`MissionRuntime::request_ams_toggle`, `WeaponSlot::parked`; an alpha strike
skips a parked slot). On **`SHIFT+G`** here, the original's `CTRL+a` being the
trigger and a leg; a discrete input (`SimInput::ToggleAms`, recorded), and a
net order (protocol 26).

**Not reproduced**: the detector's dodge offer (`0x10064F91`, which this
project has for neither caller); the hold quirk (a held fire key reloading a
cycle); the null muzzle; the effects at the muzzle
(here at the owner's body origin); a shot-down missile locked on a static
striking it (this project's arrival ignores a static's handle).

## The table (the owner picks Enhanced's odds)

`mercs-session`'s `missile_juke::the_anti_missile_system_against_each_missile`:
`sig2scn1`, the archive's AS7-K Atlas (`atl01std`, one `AMS`, 480 rounds)
standing on the line, its AMS refilled and ready before every salvo, under
the player's locked salvos, two lines (one under Enhanced's world) and eight
saved random states. Percentage of missiles shot down at the two ranges:

| missile (ranges) | Classic, the original's | Enhanced 25 | **Enhanced 50** | Enhanced 75 | Enhanced, no AMS |
| --- | --- | --- | --- | --- | --- |
| LRM 20 (300, 500 m) | 80, 76 | 32, 28 | **58, 52** | 77, 78 | 0, 0 |
| Arrow IV (500, 800 m) | 15 of 16, 10 of 16 | 8 of 8, 8 of 8 | **8 of 8, 8 of 8** | 8 of 8, 8 of 8 | 0, 0 |
| SRM 6 (150, 250 m) | 82, 78 | 24, 36 | **60, 55** | 76, 88 | 0, 0 |
| Streak SRM 2 (150, 250 m) | 69, 72 | 34, 25 | **53, 59** | 72, 75 | 0, 0 |

(The Arrow IV's odds are 99 in every Enhanced column.) The original's AMS
stops about three quarters of everything; Enhanced's recommendation stops
every Arrow IV and about half of an LRM or SRM stream. Runs:
`<lane-scratch>\missiles\ams1`, `ams2`.

## Consequences

- **The AI's AMS stops the player's missiles**, and the player's stops the
  AI's, whoever flies one of the six configurations. Classic changes too: a
  recovery, the original's behaviour (the owner's "classic and enhanced").
- A recording made before 112 replays as flown (`Absent`); the 11 standard
  replays and the soak predate it.
- The net game carries the rule in the welcome's ruleset; a shot-down
  missile ends as an impact, which the clients' drawn copies already end
  on. Not measured in a net game.
- Not measured: an AMS under fire from several sides at once, a whole
  campaign mission, the HUD's AMS line, the 8-bit build's integer lengths
  (the 16-bit law is built).
