# ADR 0061: The original's difficulty, in both presets, MEDIUM by default, in place of Enhanced's doubled durability

- Status: **Built**, 2026-10-19, wave 5's D6; unflown. The number is a
  placeholder until integration, as is `RULE` version 39 (G8 holds 38
  beside it; in D6's branch 39 follows 37 directly). Every decision is the
  owner's, after the stage 7 research read
  (`scratch-coordinator-6/research/stage7-difficulty.md`): "That's a big
  finding and it explains a lot. Yes we should add this into the project
  properly, likely replacing our current doubled durability." and "medium
  as the default, old Enhanced careers' 2.0 becoming 1.0, and the setting
  per career. is fine with me." (the research's option 1).
- Supersedes [ADR 0014](0014-durability-scale.md)'s doubling as Enhanced's
  default. ADR 0014's lever survives as a Custom-only extra factor, at 1.0
  in both columns.

## Context

The original multiplies armour by a difficulty level, the player and
everyone else apart; this project did none of it, and doubled every Mech's
armour and structure under Enhanced instead (ADR 0014). The research read
both builds (16-bit `mercsw.dll`, 8-bit `MERCSW.DLL`) and found them
identical, address for address. The level is `mw2dif.cfg` byte `+5`, one
global file the shell's options page writes (`~EASY` / `~MEDIUM` /
`~HARD`), shipped at 1, MEDIUM, and read by the simulation at every mission
load. A network game forces HARD.

## Decision: the rule (a recovery, both presets)

| | EASY (0) | MEDIUM (1, shipped) | HARD (2) |
| --- | ---: | ---: | ---: |
| The local player's front and rear armour | x4 | x4 | x4 |
| A friendly actor's (`STAR` allegiance 0: lancemates, allies) | x3 | x3 | x4 |
| Everyone else's (opposing, neutral) | x1 | x3 | x4 |
| Internal structure, everyone; a static building | x1 | x1 | x1 |
| The local player's heat dissipation | x1.4 | x1.0 | x0.9 |
| An AI actor's heat dissipation | x1.0 | x1.0 | x1.0 |
| Every AI actor's pilot record | record 0 | as authored | as authored |

- **Armour, once, at spawn, on the stored value**: the constructor
  `0x1002F9E0` sets the multipliers (`0x1002FA21`-`0x1002FA93`; 8-bit
  `0x10022518`-`0x10022561`) and multiplies `+0x00` and `+0x04` of each of
  the eight sections (`0x1003037A`-`0x10030424`; 8-bit
  `0x10022A7F`-`0x10022ADB`). Nothing scales a hit. Every actor the `GPS`
  arm spawns takes it: Mechs, vehicles, aircraft, emplacements
  (`mercs_assets::mission_runtime::assemble`, classes 1-5 and 8). A Mech
  launched damaged has its remaining armour multiplied, and what its repair
  would restore with it.
- **The player's heat**: `0x10030CBB`-`0x10030E95` (8-bit
  `0x10022F70`-`0x10023035`), the middle temperature band's factor, the
  only band a spawn reads (every `GPS` record precedes the `PLNT` chunk in
  all 68 scenes). A heat-sink critical still takes one unscaled sink's
  worth (`0x10037481`), so a player on EASY loses the same dissipation per
  critical as on MEDIUM; the HUD's count of lost sinks divides the factor
  back out (`mercs_app::hud::heat_sinks_lost`).
- **EASY's pilot record**: `0x10073393`-`0x100733A7` (8-bit
  `0x10065587`-`0x1006559A`) zeroes `GPS` slot 6 for every spawned actor,
  enemy or ally, after the eight halfwords are copied: a 25% missile-lock
  chance, no alpha-strike regrouping, heat tolerance 75%. This project
  clears `AiConfiguration::pilot_index` at the same point, for the
  closure's actors and the career's lance alike.
- **Divided back out** where armour is read as the chassis's own: the
  damage appearance (`mercs_sim::damage::damage_appearance_level_scaled`),
  the lance's return (`mercs_campaign::combat::returned_config`, the
  original's mission-end export `0x10058FBA`), the salvage
  (`mercs-client`'s `recovery_sections`, the salvage node `0x10059BB9`) and
  the rumble's durability total. `ChassisSpec::armour_multiplier` records
  the level's factor beside `durability_scale`.
- **Who the player is, read again for this lane.** The constructor tests
  the actor's index, `actor+4`, against `[0x100AEA48]`, which single
  player sets to 0 (`0x10046924`). `actor+4` is a spawn counter: 16-bit
  `[0x100A6634]`, stored only by its own increment at `0x10071F22`, never
  reset in the module, `.bss` (zero at load), and capped at 60 actors
  (`0x10071CE1`); 8-bit `[0x100836A4]`, stored only at `0x10064A05`,
  `.data` 0, capped at 60 (`0x100648F2`). So the first actor spawned in a
  freshly loaded module is the player, and a module kept loaded across
  missions would refuse every spawn past the sixtieth of the session: the
  simulation must be reloaded per mission. That last step is an inference
  from the counter (the packed `mercswin.exe` was not read), and it is the
  same one that makes the temperature band read the module's 25. This
  project's player is the first Mech of the closure's spawns, as before.

### Not carried

- **The per-hit appearance's divisor.** The original divides the player's
  armour by the player's multiplier and every other actor's by the
  *enemy* multiplier (`0x10037F4B`, `0x10037F89`), so a friendly actor on
  EASY (stored x3, divided by 1) looks less damaged than it is. This
  project divides each actor by its own multiplier in both presets; the
  owner has not ruled on it (questions for the owner).
- **The shell's opposing-star skill row** (`en%02dstar.bwd`, row 7/6/5 by
  level; `0x100529D9`-`0x10052A54`): read but unplaced, and this project
  builds no flow that writes those files.
- **The network force to HARD**: no network game.

## Decision: Enhanced's doubled durability set to 1.0

`Rules::durability_scale` is 1.0 in both columns. Enhanced at MEDIUM lands
near its old balance against enemies (x3 armour against x2 armour and
structure: 2.17 against 2.00 of the authored pool, the research's median
over 286 configurations), with the original's shape: structure is
authored, so a breach and the two-stage leg's restore (ADR 0013) come
sooner after the armour goes. The player is clearly tougher than before
(2.76 against 2.00). The stepper on the Gameplay page stays as an extra
factor over the level ("Extra armour and structure scale (over the
difficulty; Custom)"): 1.0 is both columns', so any other value is Custom.
It stays on the page because the preset is computed and the CUSTOM segment
keeps what is there; hiding it outside Custom would leave no way to reach
it.

## Decision: the level per career (`RULE` version 39, a placeholder)

- **Stored per career**, in the `RULE` chunk, one byte: 0 EASY, 1 MEDIUM, 2
  HARD (the original's values), 3 none (this project before 39). **The
  original keeps one global file**, so changing it there changes the next
  mission of every career; this project keeps its rules per career, as it
  does every other rule. Recorded in the divergences.
- **A career saved before 39 takes MEDIUM**, both columns' value. **An
  Enhanced career that stored 2.0 takes 1.0** with it, a correction at the
  version (`save::take_corrections`), so its armour never stacks to x6. A
  Custom career keeps the factor it stored, and nothing tells it anything
  changed. **Amended 2026-10-20** (wave 5's D7, `RULE` version 40, a
  placeholder; the owner's Q2 of stage 7, "Yes, the same as enhanced."):
  every career saved before 40 that stored 2.0, a Custom one and one saved
  at 39 included, takes 1.0; see
  [ADR 0062](0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md)
  section 3.
- **A recording made before 39 replays with no multiplier and its own
  stored durability** (`decode_ruleset`): every fight moves under the
  level, so a recording must not.
- **The level is not part of a preset's identity.** Classic at HARD is
  still Classic: both columns carry MEDIUM, `Rules::preset` compares
  everything else, and choosing a preset keeps the level
  (`mercs_shell::ruleset::rules_for`). The pause menu's restart as the other
  preset keeps the launch's level, since both columns agree on it.
- **The lever**: `MERCS_DIFFICULTY=easy|medium|hard`, and `none` (or `off`)
  for this project's rule before 39, the control. The launcher passes it
  through `-Levers`; its Classic block leaves the level alone, since MEDIUM
  is Classic's column too.
- **The control**: a three-way EASY / MEDIUM / HARD segment on the Gameplay
  page, under the preset. With a career open it is the career's level; with
  none it is the level a new career starts with.

## Evidence

`mercs-app`'s `difficulty::` archive suite (D6's report,
earlier test records, has the logs):

**`sig2scn1`, every actor**, front plus rear armour (structure), none /
EASY / MEDIUM / HARD:

| Actor | Standing | none | EASY | MEDIUM | HARD |
| --- | --- | ---: | ---: | ---: | ---: |
| the player (the scene's own Mech) | player | 132 (77) | 528 (77) | 528 (77) | 528 (77) |
| ai 0, class 1 | friendly | 132 (77) | 396 (77) | 396 (77) | 528 (77) |
| ai 1, class 1 | opposing | 38 (33) | 38 (33) | 114 (33) | 152 (33) |
| ai 3, class 1 | opposing | 115 (67) | 115 (67) | 345 (67) | 460 (67) |
| ai 9, class 3 (a turret) | opposing | 40 (22) | 40 (22) | 120 (22) | 160 (22) |

**Every mission scene** (108): the same factors for every actor, structure
and the 771 static objects with hit points unmoved; the walk met 108
players, 59 friendly actors, 390 opposing, 15 neutral (the enemy's factor),
27 emplacements and the shared-family vehicles, and EASY cleared 298
authored non-zero pilot records to 0, leaving MEDIUM and HARD as authored.
bet1's helicopter (`AIRCRFTA`, `chp00std`) spawns with centre torso 18 front
and 11 structure at MEDIUM, the research's figure.

**The player's heat**, an alpha strike of the Catapult's weapons every 100
ticks for 1,000 ticks through the heat kernel: at 1,000 ticks 124.3 on EASY
(cooling 0.01068 a tick), 127.4 on MEDIUM and with no multiplier (0.00763),
128.1 on HARD (0.00687).

**Old careers**: the owner's eight saves in `%APPDATA%\Mercs\saves`, copied
and loaded, all read Enhanced, durability 1, MEDIUM; a version 37 Enhanced
career that stored 2.0 loads as `Ruleset::ENHANCED`, a Custom one keeps
2.0, and one saved at 39 keeps what it stored
(`save::tests::the_difficulty_loads_from_its_own_version`).

**Fights**: the soak's anchor moves from `0x8253d5c6f34217da` to
`0x7f6202edb456bef7` by the level alone (`MERCS_SOAK_DIFFICULTY=none`
prints the old anchor); the player's Timber Wolf fires 39 shots against 19
and draws 180 AI shots against 34 before he dies. `mission_fight` passes at
MEDIUM. V11's LRM review on bet1's helicopter (killed outright, 300 to 500
m): Enhanced 6, 4, 2, 2, 2 volleys (mean 3.2, against V11's 3.6 at the old
doubled durability), Classic 4, 4, 4, 2, 2 (3.2, against 2.0 at authored
armour); held for eight volleys, 272.8 points taken under Enhanced and 274.4
under Classic, 43.9 and 44.9 from the centre torso.

## Consequences

- Every fight moves under Classic and Enhanced alike. `mission_fight` and
  the soak take MEDIUM (`StandIns::difficulty`); every other fixture keeps
  "no multiplier" (`None`), since it tests something else.
- Classic becomes the original's balance: the player x4, lancemates and
  enemies x3 at MEDIUM. Its fights roughly double in length.
