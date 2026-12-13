# ADR 0085: A splash's heat reaches no Mech: the flamer heats its target once per projectile

- Status: **Built**, 2026-10-22, wave 5's D9; unflown. The number is a
  placeholder until integration (G13 may take 0084 and R12 0086 beside
  it), as is **`RULE` version 59** (G13 may take 58, which appends nothing
  here, and R12 60). A recovery in **both presets**, from the owner's note
  of 2026-10-22 (design review notes, "Other note, the flamer"):
  "The flamer appears to proc against a target many many more times than it
  should, accumulating far more heat on the target than a single shot is
  supposed to (when fired by enemy AI flashman mechs, this is very
  apparent, taking the player's heat up to 180+ nearly instantly) this
  needs to be fixed." His rule for a fault: both presets; asked if the
  originals carry it. They do not.
- Corrects effect records ("record 10's
  authored heat never applies", for the wrong reason) and the
  dead ends register;
  adds to [heat](../behavior/heat.md) ("What a shot heats its target by, and
  what a splash does not"). Amends
  [ADR 0019](0019-the-ruleset-switch.md) (version 59).

## Context

A flamer's record (`FLAMER`, `cFLAMER`) fires a cycle of ten projectiles
four ticks apart (`+0x2C` 10, cadence 4), recycles in 181 ticks and repeats
on a held trigger (`+0x20`); its projectile carries no damage (`+0x40` 0) and
3 heat for what it strikes (`+0x48`); every projectile that dies spawns
effect 10, the persistent fire (905 ticks, damage 0 a tick, heat 1/64 a
tick, `+0x28` bit 0: it rides on the Mech it struck). The infernos
(`cInfSRM`, `cInfSSRM`) share effect 10 and carry no `+0x48`. In the corpus
only the Flashman carries a flamer (nine scenes, one each: dou1, gra3, gra5,
iva2, sig3, sig4, sol5, spa2, spa3), one flamer among its eight mounts; no
placed actor and no player chassis carries an inferno.

## Read in both builds

(16-bit `mercsw.dll`; the unpacked 8-bit `MERCSW.DLL`; Python and capstone,
nothing committed.)

- **A projectile's payload, once, on the Mech it dies on.** The hit
  dispatch adds the shot's `+0x58` (the class's `+0x48`, copied at
  creation, `0x1006C88B`) to the struck Mech's heat input `+0xDC4`, then
  calls the damage dispatcher (16-bit `0x100114BA`-`0x100114D0`, then
  `0x100114FF`; 8-bit `0x1000BF70`-`0x1000BF7E`, then `0x1000BF9C`). In the
  8-bit build both are 16.16 fixed point and the `FLAMER` record holds
  `0x30000`, 3.0, beside the 16-bit record's float 3.0; every other field
  of the two records agrees (speed 20, cycle 10, cadence 4, recycle 181,
  life 543, range 9,000, firer's heat 1.5).
- **It lands.** The frame calls every actor's `+0x2C` method, the physical
  update that zeroes `+0xDC4` (16-bit `0x1003880D`, the store at
  `0x1003887F`; 8-bit `0x10029070`, `0x100290BA`), then the projectile
  walk, then every actor's `+0x30` method, whose heat update spends it
  (16-bit `0x10047329`, `0x1004732E`, `0x10047333`; `0x1003A449` calls
  `0x10035A9B`, which reads `+0xDC4` at `0x10035B55`; 8-bit `0x10033E27`,
  `0x10033E2C`, `0x10033E31`; `0x1002A430` reads it at `0x1002A90A`). The
  method table is `0x1008F3E0`, eight rows of a class id and seven method
  pointers, copied onto the actor at `0x10071E3C`.
- **A splash's heat goes to `+0xDC8`, and nothing reads it.** The effect
  update hands the sweep the record's `+0x20` and `+0x24` (16-bit
  `0x10012977`-`0x10012981`), and the sweep multiplies each by the frame's
  ticks and adds the heat to the struck Mech's `+0xDC8` after the eight
  dispatcher calls (16-bit `0x10012B59`, `0x10012CFF`-`0x10012D0B`; 8-bit
  `0x1000D0B0`, `0x1000D1F8`-`0x1000D203`). The instruction indexes of both
  builds and a byte scan of each image for the displacement find those two
  accesses each and no other; nothing reaches the field through a base near
  it (no `lea`, `add` or `sub` of `0xDBx`/`0xDCx`; the one neighbour
  written, `+0xDC0`, is a different field). With the single-player
  difficulty record's byte `+2` set every damaging record sweeps
  (effect records), so effect 10 reaches
  the sweep every tick it lives and its heat is written there and never
  read. **In both builds a fire heats nobody, and a flamer's projectile
  heats its target by 3, once.** The nuke's blast (22, also 1/64 a tick) is
  the same (the scripted nuke's own sweep, `0x100134F0`, hands the actors'
  sweep a heat of zero). **The one heat the effect update does give a Mech
  is not an effect's** (16-bit; the 8-bit counterpart not read): `0x10013254`, called first in the update
  (`0x1001282E`, behind the difficulty record's byte `+4`), walks the world
  list for descriptors of category `0x10` (`[node+2] & 0xF0`), and adds to
  every Mech within twice such an object's sphere a heat that falls off
  with distance (`0x100133B8`-`0x100133EE`, into `+0xDC4`). Effect nodes
  are category `0x20` at runtime (the pool loader overwrites the word,
  [effect bindings](../formats/bwd-effect-bindings.md)), so a fire is never
  one; category `0x10` is an authored object's. Found here, not read
  further and not built: whether this project heats a Mech near such an
  object is the next lane's question.
- **The AI's rate.** An AI Mech fires through the same firing loop as the
  player; the common selection (`0x10005864`) offers the flamer inside its
  band (0 to 9,000 units), below the pilot's heat tolerance, ready, on a
  preference draw of one in `181 / 90 + 1` = 3. So one trigger pull is one
  cycle in both builds; the heat a cycle can give its target is 30.

## What this project did

`MissionRuntime::apply_splash` handed the splash's heat to `deliver` with
the first location's damage, and `deliver` adds it to the struck Mech's
heat input, so every fire heated the Mech it rode by 1/64 a tick for its
905 ticks, 14.1 in all. Measured per shot (`mercs-app`
`flamer_heat::one_flamer_shot_end_to_end`, dou1scn1, the player's first
mount made a `FLAMER`, one trigger pull at a weaponless Mech 30 m off,
everything else 5 km away; the rule before is `SplashHeat::Delivered`):

| | before (`Delivered`) | after (`Unread`) |
| --- | ---: | ---: |
| projectiles, payload hits | 10, 10 (3 each) | 10, 10 (3 each) |
| payload heat | 30.0 over 36 ticks | 30.0 over 36 ticks |
| fires riding on the target at once | 8 (the scene binds eight slots to effect 10; two spawns refused) | 8 |
| fire heat | 113.1 over 932 ticks | 0 |
| the target's heat at its peak | 128.2 (past 100 at 658 ticks after the first hit) | 29.4 |
| one projectile alone: payload, fire | 3.0, 14.1 over 905 ticks | 3.0, 0 |

**An AI Flashman's** (`flamer_heat::an_ai_flashman_at_a_stood_player`,
spa3scn1's AI 2, the player stood 30 m from wherever it goes, its own heat
held at 0 so the heat gate never refuses): in 3,620 ticks it opened its
flamer 4 times (ticks 38, 1,129, 1,681 and 2,115: 2.4 to 6 seconds apart)
among 65 cycles of its eight mounts; one cycle's ten projectiles struck
the player: 30 payload heat and 113.1 from eight fires before, his heat
127.5 at its peak (past 100 664 ticks after the first hit), against 30 and 29.4 after. Each further
cycle that strikes adds as much again while the last cycle's fires still
burn, which is the owner's 180 and more "nearly instantly": a cycle is
37 ticks, its fires' heat comes over the next five seconds, and the
player's own weapons' heat sits under it.

## Decision

**A splash's heat reaches no Mech**, both builds' rule, in both presets:
`mercs_sim::splash_heat::SplashHeat::Unread`, `Rules::splash_heat` in both
columns (`RULE` version 59, a placeholder). The splash still carries the
record's heat and the census still counts it; `apply_splash` hands the
dispatcher `SplashHeat::delivered(heat)`, zero under the rule. A flamer's
projectile keeps its 3, once, on the Mech it strikes. The fire still rides
its target and burns for its 905 ticks, drawn as before.

`SplashHeat::Delivered` is this project's rule before: a recording made
before version 59 replays with it (`decode_ruleset`), and
`MERCS_SPLASH_HEAT=delivered` makes a flight Custom with it. A career saved
before it takes the column and keeps its preset.

## Measured

### Over the corpus

`flamer_heat::the_fire_s_heat_over_the_corpus`: every mission scene, the
player walking and firing his first weapon (`mission_fight`'s pilot),
MEDIUM, the effect radii bound, once under each rule; the two flights part
at the first fire that heats a Mech, so each is its own fight. Infernos
appear in no scene, so every fire is a Flashman's flamer's.

| run | scenes with a fire | fires on Mechs | fire-ticks on the player, on AI | heat they gave (before) | the player's peak, before / after | AI past 100, before / after | AI shutdowns, before / after |
| --- | ---: | ---: | --- | ---: | --- | --- | --- |
| 20,000 ticks, 0.6 | 1 (spa3) | 8 | 0, 7,232 | 113.0 | 75.9 / 72.8 | 1 / 0 (179.7 / 77.6) | 1 / 0 |
| 60,000 ticks, 0.6 | 2 (sig4, spa3) | 16 | 0, 14,464 | 226.0 | 75.9 / 72.8 | 2 / 0 (179.7 / 77.6) | 2 / 0 |
| 60,000 ticks, 1.0 | 4 (iva2, sig4, sol5, spa3) | 70 / 62 | 48,816, 14,464 | 988.8 | 437.2 / 144.7 | 3 / 0 (250.7 / 66.9) | 3 / 0 |

At full throttle the player walks into the Flashmen: on spa3 his heat
reached 437.2 before (359.8 of it from fires) against 144.7 after (his own
weapon's heat and 84 from flamer projectiles), on iva2 395.2 against 125.7,
on sol5 197.1 against 101.4. A Flashman's flamer on another AI took it to
179.7 (spa3), 150.0 (sig4) and 250.7 (sol5) before, and no AI past 100
after. The player's other heat (17.5 on sol5, a PPC's 3.5s) is the same
under both rules. At 60,000 ticks and 0.6 he took 18.7 of splash heat on
spa3 before with no fire riding on him, nothing after: by its 1/64 rate
and spa3's scripted nuke at four minutes most likely effect 22's, or a fire
on a Mech beside him (not told apart).

## Consequences

- An AI Flashman's flamer heats its target by 30 a cycle that all strikes,
  over 37 ticks, as in both originals; the fire it leaves is a picture.
- The player's flamer the same; a target he flames no longer climbs past
  100 from one trigger pull.
- The nuke's blast (effect 22's 1/64 a tick) no longer heats what it reaches;
  the scripted nuke's sweep never did (its heat is zero in both builds).
- A recording made before version 59 replays as flown.
- Found, not built: the spawner's crowd test (`0x10012218`, a fourth live
  effect of an index within 500 units refused) compares the new impact's
  point with the live fires' positions, and here a riding fire sits at its
  Mech's origin while the impact is on the body above it, so up to the
  scene's eight bound slots fill on one Mech. Where the original's riding
  fire stands relative to the struck node was not read; it decides only how
  many fires are drawn on a Mech, not any heat now.
