# ADR 0062: A splash reaches by the effect model's stored sphere; a landing is credited to the last to damage the Mech; a career's stored 2.0 becomes 1.0

- Status: **Built**, 2026-10-20, wave 5's D7; unflown. The number is a
  placeholder until integration, as is `RULE` version 40 (B12 and V12 may
  take 41 and 42 beside it). Every decision is the owner's, his answers to
  stage 7's questions (earlier test records, recorded in
  design review notes, "2026-10-19, night"): Q4, Q5 and Q2. Each
  applies in **both presets**.
- Amends [ADR 0036](0036-ai-mechs-keep-clear-of-burning-wrecks.md) (the
  blast's reach Enhanced's AI keeps clear of), [ADR 0058](0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md)
  section 1 (the radius it left as "a separate small divergence") and
  [ADR 0061](0061-the-original-s-difficulty.md) (which careers' 2.0 moves).

## 1. A splash reaches by the effect model's stored sphere (a recovery, both presets)

### Context

The owner's Q4 of stage 7: "Now that splash reaches Mechs, should it take
the original's radius too (about 564 units about the model's centre,
against this project's 893 about the origin)?" His answer: "Yes, with the
original's measure."

**Both builds, read first** (16-bit `mercsw.dll`, the unpacked 8-bit
`MERCSW.DLL`; Python and capstone, nothing committed):

- **The radius.** The effect update (16-bit `0x1001280E`, 8-bit
  `0x1000CE40`) chooses the sweep's radius three ways: index 22 grows it by
  28 units a tick and 35 by 24, and every other index takes
  `[[node]+0x6C]+0x40` (16-bit `0x10012945`, 8-bit `0x1000CEC7`), the
  bounding sphere of the model its pool slot draws. **That sphere is built
  once per model by the loader**, after the placement's build scale has
  been put into the vertices ([bwd-scene-placement.md](../formats/bwd-scene-placement.md),
  *The build scale is a vector in vertex space*): the box round every
  vertex, its middle stored at `+0x34..+0x3C` (and `+0x28..+0x30`), and the
  farthest any vertex lies from that middle as the radius at `+0x40`
  (16-bit `0x10003EFA`, called from `0x10003DF0`: the min and max at
  `0x10003F5E`-`0x10004018`, the halving `[0x10087028]` = 0.5 at
  `0x10004023`, the squared distances at `0x100040AF`-`0x100040F2`, the root
  stored at `0x10004120`; 8-bit `0x100027A0`: the `sar 1` at `0x10002897`,
  the root at `0x10002955`).
- **The point it is measured about.** The effect update hands the sweep the
  pool entry's `+0x08..+0x10`, the point the effect was spawned at, the
  burst's (16-bit `0x100128BB`-`0x100128D3` into the call at `0x10012999`;
  8-bit `0x1000CEAA`-`0x1000CEB0` into `0x1000CF3D`), and the sweep
  subtracts it from each actor's node `+0x50..+0x58`, its origin (V11's
  read, ADR 0058). So **the sphere is about the model's box centre, and it
  is measured from the burst's point to the actor's origin**: the box
  centre builds the radius and is not where the sweep measures from.
- **`+0xE1C`** is the struck actor's, its movement record's (`[node]+0x20`)
  `MGEO` field 6, the collision radius this project already adds
  (`ChassisSpec::collision_radius`).
- **The static objects' half** (`0x10012D1A`) takes the same radius against
  each object's own sphere about its own box centre (`0x10003C5E`), which
  this project already measures that way (`scenery[..].sphere_centre`).
- **The eight dispatcher calls and the head**, as V11 built them: one call
  per location each update, the damage times the update's ticks (linear,
  so a one-tick step delivers the same; a breach's critical attempts are
  rolled per call, so about 2.5 times as often as at the original's 2.3 to
  2.7 ticks a frame). The 16-bit build halves the head's share
  (`0x10012C48`, `[0x1008719C]` = 2.0); **the 8-bit build quarters it**
  (`sar 2` at `0x1000D18F`). This project keeps the 16-bit build's half,
  which the instrumented captures measured; a question for the owner. Both
  double a wreck's damage (16-bit `0x10012C3A`, 8-bit `0x1000D189`).

**This project** handed each pool slot one radius, the farthest face corner
from the model's origin (`mercs_app::effects::BoundEffects::radii`), which
both the splash and the debris mover took. The shipped models (both
archives author the same):

| Effect | Models | Stored sphere (about the box centre) | Farthest corner from the origin |
| --- | --- | ---: | ---: |
| 3, a missile's impact | `XPL0_0`-`_7`, build scale 4 | 564.3 | 892.6 |
| 13, the death blast | `DEATH0_0`, `_1` | 1,906.1 | 2,112.8 |

### Decision

`Rules::splash_sphere`, `SplashSphere::BoxCentre` in both columns
(`mercs_sim::splash_sphere`). `mercs_app::effects::EffectModel::sphere` is
the loader's sphere over every vertex of the model after its build scale;
`BoundEffects::spheres` carries it per model and `give_radii_to` hands it
to each slot (`EffectPool::set_slot_sphere`) beside the corner from the
origin, which stays the debris mover's. `EffectPool::splash_sphere`
chooses which a splash reaches by, per slot, so **every effect reaches by
its own model's sphere**, not one constant: the impacts, the death blast,
the wreck's pops, every card. `EffectPool::reach_of`, which ADR 0036's
wreck clearance reads, follows the same rule.

`SplashSphere::Origin` is this project's rule before; a recording made
before `RULE` version 40 replays under it, and `MERCS_SPLASH_SPHERE=origin`
(or `before`) is the control; the flight reads Custom.

**Not changed, found on the read:** the debris mover (`0x100150C7`) takes
the same stored sphere and its centre (`0x10003C5E` at `0x1001510C`) where
this project gives it the corner from the origin; moving it would move
every card's bounces and the shared random stream with them. Left for a
lane that asks.

### Measured

**Every bound effect model** (`splash_sphere::the_stored_spheres_of_a_missile_s_impact_and_the_death_blast`,
`sig2scn1`'s library; the stored sphere against the corner from the origin):
0-2, 14-16 282.1 / 446.3; 3, 4, 34 564.3 / 892.6; 5, 8, 9, 18 141.1 /
223.2; 6, 19, 20, 35 1,410.7 / 2,231.6; 7 140.7 / 140.7; 10 707.1 / 1,127.0;
11 47.9 / 48.5; 12 1,410.7 / 2,059.2; 13 1,906.1 / 2,112.8; 17 2,116.0 /
3,347.4; 21 1,414.2 / 2,000.0; 23 140.7 / 141.4; 25 258.0 / 516.0 (22, the
nuke, grows with age either way). The test asserts effect 3's and 13's
against the research's archive walker and that the pool reaches by the
rule.

**Per opportunity over the corpus, both radii bound**
(`splash_sphere::the_splash_sphere_census_per_opportunity`: all 108 mission
scenes, 3,000 ticks each, the player idle, the fight driven by the stored
sphere, both radii asked from the origin of the same state at every actor
the sweep tested):

| Kind | Tests | Reached by both | By the corner from the origin alone | By the stored sphere alone |
| --- | ---: | ---: | ---: | ---: |
| Mech | 1,020,217 | 110,504 | 12,809 | 0 |
| ground vehicle | 123,135 | 9,477 | 285 | 0 |
| flyer | 42,647 | 0 | 0 | 0 |

So **10.4% fewer bursts reach a Mech** (110,504 against 123,313) and 2.9%
fewer a vehicle; none reaches anything the corner did not. Fifteen scenes
differ, `myb1scn1` most (1,674 bursts the corner alone reached).

**V11's census was taken with no effect radius.** Its harness, and the
soak's and `mission_fight`'s, never call `BoundEffects::give_radii_to`
(only the client does), so every slot reached 0 and only the actors' own
collision radii counted. Asked in the same run with the radii bound,
V11's two centres read: Mech 103,267 both, 275 the position alone, 7,237
the origin alone; vehicles 9,443, 0, 34. **With the effects' real reach,
measuring from the origin adds 6.7% to the bursts that reach a Mech**
(110,504 against 103,542), not the 7.8 times V11's zero-radius census
reported. V11's own census, re-run
unchanged, reads exactly as it did (Mech 994,652 / 6,278 / 1,227 / 52,191),
the control that nothing without radii moved.

**bet1's helicopter and the Catapult's two LRM 15s at MEDIUM**
(`--probe lrm-review`, the craft held on its post, killed outright at 300 to
500 m; the Classic block's rules for Classic): Enhanced 6, 4, 2, 2, 2
volleys (mean 3.2) by the stored sphere and by the corner alike, to the
tick; Classic 4, 4, 4, 2, 2 (3.2) both ways. Every burst that reached the
craft did so under both radii (its flyer census, e.g. 1,368 of 1,368 at
400 m): the missiles burst on its model, well inside either. **Held** for
eight volleys, the same missiles both ways: Enhanced 270.2 points taken by
the stored sphere against 272.8 by the corner (43.8 and 43.9 from its
centre torso; 87 of 6,031 tests reached by the corner alone), Classic 272.0
against 274.4 (44.8, 44.9; 84 of 6,031). The same counts D6 measured, so
the radius moves the helicopter by about 1%.

## 2. A landing is credited to the last unit that damaged the Mech, else nobody (a correction, both presets)

### Context

G8 replayed the owner's spa2 flight of stage 6: the three Merc Mechs rode
their cages up, fell to their deaths out of sight, and the log read "AI 0
destroyed, credited to the player" for each, though nothing of his reached
them. The owner's Q5: "The last to damage it, else no one seems fair to me.
We'll go with your recommendation."

**Both builds, read first.** A hard landing calls the dispatcher twice,
location 8 and then 7, **with the local player's index as the attacker,
whoever landed**: 16-bit `0x100396F0` and `0x1003970C` push `[0x100AEA48]`;
8-bit `0x10029C47` and `0x10029C59` push `[0x1008B9D0]`, the 8-bit build's
own local player index (its dispatcher's invulnerability guard compares the
victim against it at `0x100288B2`, as the 16-bit one does `[0x100AEA48]` at
`0x10037BCE`). **Neither build keeps a last attacker**: the dispatcher
(16-bit `0x10037B59`, 8-bit `0x10028890`) hands its attacker argument only
to the section's destruction (`0x100365B8`, from `0x10037E69` and
`0x10037EDF`) and the critical handler (`0x10036AA9`, from `0x10037F0E`)
and stores it nowhere. The one lasting store is the death's, `[obj+0x13C]`
(16-bit `0x10035FA5`, 8-bit `0x100276C0` in `0x10027650`), from whatever
call killed. So in both builds a fall, a landing after a cage's climb or a
walk-off is the player's kill. The original's rule, then, and the owner's
answer a correction of it.

**What the credit feeds.** The death handler's attacker-gated tally block
(16-bit `0x10036145`-`0x1003625B`) holds the player's kills and the score
`[0x100AD338]`; the block after it (`0x1003625B`-`0x1003633E`), which the
career handoff's kill bonus reads, counts every enemy destroyed whoever
killed it. In this project: `MissionRuntime::confirmed_kills` (the player's
pilot record and the mission's result), a lancemate's kills (`killer_of`
against its own source, the client's `pilot_reports`), and whether a
hostile Mech is a salvage candidate (killed by the local player,
`salvage::candidate_allowed`). **Not the pay**: `handoff_kills` is
unchanged. Nothing in the simulation reads the attacker, so no recording's
checkpoints move and **no `RULE` byte records it**.

### Decision

`MechState::last_damaged_by`: the attacker of the last blow
`MissionRuntime::deliver` applied with damage, a shot's, a splash's, a
collision's or a critical's, **never the Mech's own** (its ammunition's
cook-off, its own missile's splash). `MissionRuntime::landing_credit`,
`LandingCredit::LastDamager` in both presets
(`mercs_sim::kill_credit`): a landing passes that attacker to the
dispatcher and to the settle after it, and nobody when there was none.
`LandingCredit::Player`, both builds' rule, is the control under
`MERCS_LANDING_CREDIT=player` (or `original`), read by the client at launch;
it is not a rule of the career and the flight stays its preset.

A collision with the world still credits nobody (both builds pass `-2`,
`0x100353AF`); a collision with another actor still credits that actor.

**Found on the read, not built:** both builds spawn a wreck's death blast
and every pop with the killer, `[obj+0x13C]`, as the effect's owner
(`0x1003292E`: `0x10032980`, `0x10032A01`, `0x10032A34`, into `0x10011E0B`
and the spawner's `+0x28` at `0x100122FE`), so a wreck that kills another
Mech credits that kill to its own killer. This project ignites the burn
with the victim's own handle as the owner, which is also the handle
`EffectPool::follow` moves the burn by; such a kill is credited to the
wreck. A question for the owner.

**Amended by [ADR 0069](0069-a-wreck-s-blast-to-its-killer-a-wall-s-kill-to-the-last-to-damage-it.md)**
(wave 5's D8, a placeholder; the owner's Q4 and Q5 of stage 8): a wreck's
blast and pops now carry its killer, and a collision with the world is
credited as a landing is, to the last unit that damaged the Mech, else
nobody. (The burn is moved by `EffectPool::burn_at`, keyed by the wreck's
own handle; `follow` moves the flamer's fire.)

### Measured

`mission_runtime::tests::a_hostiles_fatal_landing_is_credited_to_the_last_to_damage_it_else_nobody`:
a hostile killed by its landing is credited to nobody when nothing reached
it, to the other hostile when it hurt it last, to the player (and his
tally) when he did, to the player when its own splash came after his shot,
and to the player whatever happened under `LandingCredit::Player`.

**The owner's spa2 flights replayed** (`--replay-check`, the flight's own
environment): stage 6's `1792335497` (G8's, before the cages let go;
119 of 119 checkpoints) credits the three Merc Mechs' landing deaths at
ticks 12,062, 13,350 and 15,733 **to nobody**, the player's kills 0; under
`MERCS_LANDING_CREDIT=player` to the player, his kills 1, 2, 3, as he saw.
Stage 7's `1792409506` (325 of 325) credits the same deaths under either
rule (AI 2, 0 and 1 at 11,618, 12,350 and 23,015, and AI 3 at 56,840, to the
player; AI 4 at 58,592 to another actor): G8's drop put the three on the
ice whole at 3,323, 5,143 and 7,327 and the owner killed them in the fight,
so no landing death in that flight changes.

## 3. A career saved before version 40 that stored 2.0 takes 1.0 (a load correction)

### Context

D6 (ADR 0061) moved an Enhanced career's stored durability 2.0 to 1.0 when
it took MEDIUM, and left a Custom career its factor, so a Custom career at
2.0 flew x6 armour for enemies. The owner's Q2: "Yes, the same as
enhanced."

### Decision

`save::take_corrections` runs `durability_as_corrected` first: **every
career saved before `RULE` version 40 that stored 2.0 takes 1.0**, whatever
its other rules. Exactly:

- an Enhanced career (2.0 before 39, D6's case) loads Enhanced;
- a Custom career, Enhanced's rules with any one moved, or no column at
  all, loads 1.0 with the rest as stored, still Custom;
- a career saved at 39 that chose 2.0 on the Gameplay page moves too;
- **a career otherwise Classic** at 2.0 loads Classic: the columns a
  setting it predates takes are judged with the moved factor
  (`read_ruleset_as_stored`), so it takes Classic's, and the corrections
  after it in `take_corrections` (the sound pan, the relief) see 1.0;
- any other factor (1.5, 3.0) is kept, and a career saved at 40 or later
  keeps whatever it stores, 2.0 included.

A recording keeps the factor it was flown with (`decode_ruleset` takes no
correction). The Gameplay page's DURABILITY stepper is unchanged: a player
still chooses a factor, and a save at 40 keeps it.

### Measured

`save::tests::a_career_saved_before_40_that_stored_2_takes_1` holds each
case above; `the_difficulty_loads_from_its_own_version` (D6's) now has a
Custom career's 2.0 at 37 take 1.0 and a save at 40 keep 2.0. The owner's
eight saves (a read-only copy, `census_of_a_folder_of_saves`) all load
Enhanced, durability 1, MEDIUM, as they did under D6: none is Custom.

## Consequences

- `RULE` version 40 (a placeholder) appends one byte, the splash sphere: 0
  the corner from the origin, 1 the stored sphere. A career saved before it
  takes the column and keeps its preset; a recording made before it
  replays with the corner from the origin.
- Levers: `MERCS_SPLASH_SPHERE=origin|centre`, `MERCS_LANDING_CREDIT=player`.
- ADR 0036's reach shrinks under version 40 with the radii it reads: the
  death blast's 2,113 is 1,906, a pop's 893 is 564 (its scatter added as
  before), so Enhanced's AI walks out of a smaller zone.
- **The soak's anchor stays `0x7f6202edb456bef7` and `mission_fight`
  passes (5) unmoved**, and so does every archive suite of `mercs-app`:
  their harnesses bind no effect radius (every slot reaches 0 under either
  rule), and the credit is folded into no fingerprint. The client binds
  them, so its fights move: A9's sig2 fight and flight over the remade
  sheets both pass (the remade fight parts from the original's by tick
  16,000), the career and combat suites pass but the wall test known to fail
  since D6 (the Enhanced Javelin takes 2.43, as it did there). The standard
  run's eleven recordings predate version 40 and replay to every checkpoint.
- ADR 0019's version 40 paragraph; the divergences entries; damage-resolution.md.
