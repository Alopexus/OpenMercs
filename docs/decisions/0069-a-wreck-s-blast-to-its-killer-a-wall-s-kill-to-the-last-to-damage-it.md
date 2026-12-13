# ADR 0069: A wreck's blast is credited to its killer; a death against a wall to the last unit that damaged the Mech

- Status: **Built**, 2026-10-20, wave 5's D8; unflown. The number is a
  placeholder until integration (R10 may take 0068 and G11 0070 beside it).
  **No `RULE` byte**: nothing a recording replays reads the credit (the
  census below holds every scene's fight to the tick under both rules).
  Both decisions are the owner's, his answers to stage 8's questions
  (earlier test records, recorded in
  design review notes, "2026-10-20"): Q4 and Q5. Each applies in
  **both presets**. Q3 ("Keep the half (Titanium's)") leaves the head's
  splash share as it is.
- Amends [ADR 0062](0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md)
  section 2 (which found the first and left the second as both builds have
  it).
- Amended by [ADR 0078](0078-mcc1-ends-without-the-meeting-an-ammunition-explosion-credited-three-dropships-unseen.md)
  section 2 (G12, the owner's Q7 of stage 9): an ammunition explosion's
  effect 7, found here, is owned by the critical's attacker, both presets.

## 1. A wreck's blast and its pops are credited to the wreck's killer (a recovery, both presets)

### Context

The owner's Q4 of stage 8: in both originals a Mech you killed that blows up
and kills a neighbour gives you that kill and its salvage; this project
credited nobody. His answer: "yes, both presets."

### Read in both builds

(16-bit `mercsw.dll`, the unpacked 8-bit `MERCSW.DLL`; Python and capstone,
nothing committed.)

- **The burn.** The destroyed arm of the per-Mech update calls the burn on
  every update of a dead Mech (16-bit `0x1003B69C` and `0x1003B6D3` into
  `0x1003292E`; 8-bit `0x1002AF8F` and `0x1002AFBE` into `0x100247B0`), and
  a dead emplacement's class 3 arm calls the same burn (16-bit
  `0x10058DF1`). With the deadline `+0xDBC` clear it spawns the death
  blast, effect 13; after, a pop each reference frame on a chance, effect 3
  or the burst of four `0x10B`. **Every one of the three spawns passes
  `[obj+0x13C]` as the owner**: 16-bit `0x10032980`, `0x10032A01`,
  `0x10032A34` into `0x10011E0B`; 8-bit `0x100247CE`, `0x1002482B`,
  `0x10024847` into `0x1000C680`.
- **The owner reaches the dispatcher.** The spawner writes its first
  argument to the pool entry's `+0x28` (16-bit `0x10011E0B` into
  `0x10011EA8`, the store at `0x100122FE`; 8-bit `0x1000C680` into
  `0x1000C730`, the store at `0x1000C92C`, the pool at `0x1017AA20`); the
  effect update hands it to the sweep (16-bit `0x10012995`; 8-bit
  `0x1000CF35`, `[esi+0x20]` with `esi` the entry plus 8), and the sweep to
  the dispatcher as its attacker (16-bit `0x10012C56`; 8-bit `0x1000D194`),
  which hands it on to the section's destruction and the critical handler
  and from them to the death `0x10035EF6` (8-bit `0x10027650`).
- **What `[obj+0x13C]` holds when the Mech dies: its killer.** The death
  handler writes its first argument, the attacker of the call that killed,
  to `[obj+0x13C]` once, behind the lifecycle guard that refuses a Mech
  already dead (16-bit `0x10035FA5`, after `[obj+0x14] & 2` or `& 4` at
  `0x10035F3F`-`0x10035F5A`; 8-bit `0x100276C0`, after `test dl, 6` at
  `0x10027688`). The only other writer in either image is the network
  replication handler (16-bit `0x100214A8` in `0x10021376`, a received
  record's word at `+5`; 8-bit `0x1001766A` in `0x10015C20`), which the
  network receive loop reaches with more than one machine; a single-player
  game never does. The only readers are the burn and the network code (the
  three in each burn; 16-bit `0x10020FB5` in `0x10020ED3`, which copies it
  into an outgoing record and is called only from the network loop
  `0x10020760`, and `0x10021990`, `0x100219DD`-`0x10021A36` in the
  replication handler; 8-bit `0x10017449`, `0x100178BD`, `0x100179A4`,
  `0x100179B1` in its counterpart `0x10015C20`).
- **Nothing in the fight reads the owner.** The dispatcher reads its
  attacker three times, each a push to the section's destruction or the
  critical handler (16-bit `0x10037E69`, `0x10037EDF`, `0x10037F0E`); every
  read of the argument in the section's destruction `0x100365D3` and the
  critical handler `0x10036AA9` is a push onward (to the cascade, the death,
  the effect spawner). So the owner decides only the death's record and
  what reads it: the tally behind `0x1003614E` (the player's kills and the
  score), the salvage candidate link `0x100361D0`, and in turn the next
  wreck's own owner.
- **The pops and the burn carry the same owner**: the three spawns read
  the same `[obj+0x13C]` on every update, and it is written once.
- **A chain.** A wreck's blast that kills Mech B calls B's death with the
  blast's owner, the first wreck's killer K: B's `[obj+0x13C]` is K, and
  B's own blast and pops carry K. So a chain credits K all the way, and a
  wreck that nobody killed (a wall's `-2`, a heat death's own index) blasts
  for the same.

### What this project did

`MissionRuntime::light_death` recorded the killer (`killed_by`, the
counterpart of `[obj+0x13C]`) and then ignited the burn with **the victim's
own handle** as the owner, the handle `EffectPool::burn_at` and
`EffectPool::hold_burn` also found the burn by (so a moving wreck takes its
fire along, V11). A neighbour the blast or a pop killed was credited to the
wreck: never the player's tally, never a salvage candidate.

### Decision

`mercs_sim::effects::Wreck` keeps two handles: **`of`**, the wreck's own,
which `burn_at` and `hold_burn` find the burn by, so the burn still rides
its wreck; and **`owner`**, who the death blast and every pop are credited
to. `EffectPool::ignite(position, of, owner)` and `smoulder` take both.
`MissionRuntime::blast_credit`, `kill_credit::BlastCredit::Killer` in both
presets, passes the death's own attacker (`by`, nobody when nobody) as the
owner; `BlastCredit::Wreck`, this project's rule before, the control under
`MERCS_BLAST_CREDIT=wreck` (or `before`), read by the client at launch. A
stand-in target with no chassis blasts for the shot that killed it. The
credit feeds what a landing's does (ADR 0062 section 2): the player's
confirmed kills (his pilot's record, the mission's result, the debrief's
line), a lancemate's kills, and whether a hostile Mech is a salvage
candidate. **Not the pay**: the career handoff's kill counts take every
enemy destroyed whoever killed it. **Not the AI**: nothing in either
build's fight, nor this project's, reads the attacker.

## 2. A death against a wall or a building is credited to the last unit that damaged the Mech, else nobody (a correction, both presets)

### Context

The owner's Q5 of stage 8: a Mech that dies running into a wall or building
at speed is credited to nobody, as in both originals; credit it to the last
unit that damaged it, as a fall now is. His answer: "yes, for consistency
with falls."

### Read in both builds

The world entry (16-bit `0x100353AF`; 8-bit its arm at `0x10026F1D` in
`0x10026E20`), behind `mw2dif.cfg`'s byte `+3` (16-bit `0x100354AF`, 8-bit
`0x10026F16`), calls the contact resolver with the Mech and **no other
actor** (`push 0`, 16-bit `0x100354C1`, 8-bit `0x10026F1E`). The resolver
(16-bit `0x1003519E`, 8-bit `0x10026CA0`) takes the other actor's index as
the attacker when there is one (16-bit `0x100351AF`, 8-bit `0x10026CAF`)
and **`-2`, nobody, when there is none** (16-bit `0x100351B7`, 8-bit
`0x10026CB4`), and passes it to every dispatcher call it makes (16-bit
`0x10035232` through `0x100353A3`). The world is everything the world
sweep meets that is not an actor: the terrain's faces, a wall, a building
(a static whose node carries `0x200` takes its own share of the blow after,
16-bit `0x100354CF`-`0x1003550E` with the Mech's index as that damage's
attacker; 8-bit `0x10026F2D`-`0x10026F4A`). So in both builds a Mech that
dies against a wall or a building at speed is nobody's kill.

### Decision

`MissionRuntime::collision_credit`, `kill_credit::CollisionCredit::LastDamager`
in both presets: the world collision's blows pass the last unit whose damage
reached the Mech (`MechState::last_damaged_by`, D7's, every blow `deliver`
applies with an attacker other than the Mech itself), and nobody when there
was none, as a landing does. `CollisionCredit::Nobody`, both builds' rule,
is the control under `MERCS_COLLISION_CREDIT=nobody` (or `original`). A
collision with another actor still credits that actor, as both builds do.

### Every other death with no hit, and what each credits now

| Death | Both builds | This project |
| --- | --- | --- |
| a landing | the local player (16-bit `0x100396F0`, 8-bit `0x10029C47`) | the last damager, else nobody (D7; `MERCS_LANDING_CREDIT=player`) |
| a collision with another actor | the other actor (`0x100351AF`) | the other actor |
| **a collision with the world** | **nobody** (`-2`, `0x100351B7`) | **the last damager, else nobody (D8; `MERCS_COLLISION_CREDIT=nobody`)** |
| heat, the severe band and the override's cook-off tail | the Mech itself, `[obj+4]` (16-bit `0x10035CCB`, `0x10035C9D`; 8-bit `0x10027451`, `0x1002749D`) | nobody (`None`) |
| a self-destruct, an eject | the Mech itself, `[obj+4]` (16-bit `0x1003806C`; 8-bit `0x10028BCE`, `0x10028BA3`) | nobody |
| the catch-all settle of a section a path left at zero | (no counterpart) | nobody |
| the scripted nuke | nobody (`-2`, `0x1001355C`) | nobody |
| a wreck's blast and pops | the wreck's killer (section 1) | the wreck's killer (D8; `MERCS_BLAST_CREDIT=wreck`) |
| an ammunition explosion's own effect 7 | the critical's attacker (16-bit `0x10036FD4`, 8-bit `0x1002818F`) | the critical's attacker, else the Mech itself (G12, [ADR 0078](0078-mcc1-ends-without-the-meeting-an-ammunition-explosion-credited-three-dropships-unseen.md) section 2; `MERCS_AMMUNITION_CREDIT=victim`); the victim before |

The heat and self-destruct rows correct `damage-resolution.md`, which said
the band hands on the attacker it was called with and that the
self-destruct passes none: both pass the Mech's own index. No consumer this
project builds tells a Mech's own credit from nobody's (the tally wants the
local player and an enemy; a Mech's own death is neither, or for the player
his own side's, which the original scores down by one and this project does
not score), so those rows stand. **Only the collision changes.**

## Measured

### The tests

- `mission_runtime::tests::a_wreck_s_blast_kills_for_its_killer_and_a_chain_carries_him_on`:
  three hostiles in a line 1,600 units apart, the blast reaching 1,750; the
  player kills the first, whose blast kills the second, whose blast kills
  the third. Under `BlastCredit::Killer` all three are the player's (kills
  3) and every burn's pops his; under `Wreck` the second is the first
  wreck's and the third the second's (kills 1). Each burn on its own wreck.
- `a_wreck_nobody_killed_blasts_for_nobody`: a heat death's blast kills a
  neighbour, credited to nobody.
- `a_death_against_a_wall_is_credited_to_the_last_to_damage_it_else_nobody`:
  the player, his centre torso gone, runs into a wall at speed: credited to
  the hostile that hurt him first under `LastDamager`, to nobody when
  nothing had, and to nobody under `Nobody` though the hostile had.
- `effects::tests::a_death_explodes_once_and_the_wreck_pops_while_it_burns`:
  the blast and the pops carry the killer (9), the burn is found by the
  wreck (5): `burn_at(9, ..)` moves nothing.
- `kill_credit::tests`, and the client's
  `a_blast_credits_the_killer_and_a_wall_the_last_damager_unless_the_levers_say`.

### Over the corpus

`kill_credit::the_kill_credit_census_over_the_corpus` (`mercs-app`, an
archive diagnostic): every one of the 108 mission scenes flown twice in
lockstep from the same assembly, the effect models' radii bound as the
client binds them, the player walking at 0.6 throttle and firing his first
weapon (`mission_fight`'s pilot), MEDIUM; one flight under the rules before
(`Wreck`, `Nobody`), one under D8's. **The two fights hashed equal on every
tick of every scene** (positions, headings, sections, marks, both random
cursors, live shots and effects), and the career handoff's kill counts, the
pay, equal at every scene's end.

At 60,000 ticks a scene: **145 deaths, 12 credited differently, every one a
wreck's blast or pop, none a collision with the world** (no unit died
against the world after another's damage in these fights). At 20,000
ticks: 71 deaths, one (`sol5scn1`).

| Scene, tick | Victim | Before | After | The player's kills | Salvage candidate |
| --- | --- | --- | --- | --- | --- |
| `lut4scn1` 20,177 | AI 9, `bodyarmr` (Mech) | the player | AI 0, `timbrwlf` | 1 -> 0 | yes -> no |
| `mcc7scn1` 43,022 | AI 7, `commando` (Mech) | the player | AI 5, `panther` | 1 -> 0 | yes -> no |
| `mou1scn1` 46,094 | AI 0, `clint` (Mech) | the player | AI 1, `vindicat` | 1 -> 0 | yes -> no |
| `rog1scn1` 37,401 | AI 2, `javelin` (Mech) | the player | AI 3, `panther` | 1 -> 0 | yes -> no |
| `bet5scn1` 52,701 | AI 1, `tankc` | AI 3's wreck | AI 9, `sentinel` | 0 | no |
| `bet5scn1` 53,947 | AI 9, `sentinel` | AI 3's wreck | AI 9 itself | 0 | no |
| `mcc1scn1` 51,900 | AI 3, `commando` | AI 1's wreck | AI 3 itself | 0 | no |
| `mcc5scn1` 59,066 | AI 1, `tanka` | AI 4's wreck | AI 1 itself | 0 | no |
| `sig4scn1` 22,894 | AI 0, `flashman` | AI 3's wreck | AI 0 itself | 0 | no |
| `sol5scn1` 12,859 | AI 0, `thug` | AI 1's wreck | AI 0 itself | 0 | no |
| `spa1scn1` 33,379 | AI 2, `chippewb` | AI 3's wreck | AI 2 itself | 0 | no |
| `spa2scn1` 48,796 | AI 4, `stingrab` | AI 3's wreck | AI 4 itself | 0 | no |

**The first four are the player's own wreck.** The player's wreck is
burned under his own handle, which is also his shot source, so under the
rule before a neighbour his wreck's blast killed was *his* kill, his tally
and his salvage. Both builds credit it to his killer, as they credit any
wreck's, and so does this project now: a pilot who dies loses the kills
his wreck's blast makes. The other eight are AI wrecks: before, credited to
the wreck, nobody's tally; after, to the wreck's killer, which in six is
the victim itself (it had killed the Mech whose blast then killed it, both
builds' own record). `bet5scn1` is a chain: AI 9 killed AI 3, whose blast
killed AI 1 and then AI 9, both credited to AI 9 after.

The same census with the pilot at full throttle (`MERCS_KILL_CREDIT_THROTTLE=1`,
60,000 ticks): 148 deaths, 11 credited differently, every one a wreck's
blast or pop, six of them the player's own wreck (`bet1scn1`'s TANKB,
`big1scn1`'s Atlas, `dow2scn1`'s Phantom, `lut1scn1`'s Warhawk, `mcc7scn1`'s
Panther, `mou1scn1`'s Clint: his kills 1 -> 0 each, the five Mechs no longer
his salvage). Both censuses also print every death in a step its Mech met
something (7 and 6): each was a collision with another actor or a shot in
the same step, credited alike under both rules. **No unit died against the
world in these fights.**

**So the collision's case is made on a real map**
(`kill_credit::a_death_against_a_building_on_a_real_map`, `sig2scn1`): the
player idle until an AI actor's fire reaches him (the Firemoth, AI 1, at
tick 4,413), then set 1,500 units short of the nearest named building
(scenery entry 1, a box 56 m square and 30 m tall) and run into it at twelve units a tick, his centre
torso's structure zeroed just before the step a probe run found him meet
it (the kernel tests' harness). He dies at that contact, 75 ticks into the
run, in both runs alike (the same fight): **credited to nobody before, to
the Firemoth under D8**. The player's kills and the handoff's counts are
unchanged (he is the victim).

### The owner's flights

Replayed with `--replay-check` in each flight's own environment, under D8's
rules and under both levers (the rules before):

- **Stage 6's `rec1scn1` (`1792334627`, Enhanced): two of his kills
  recovered.** 268 of 268 checkpoints match both ways. AI 2 at tick 29,400
  and AI 4 at 32,755, both jump-capable hostile Mechs, die to the blast or
  pops of wrecks he had made (his kills before each: AI 3 at 28,568, AI 5
  at 31,560): before,
  "credited to another actor" (the wreck), the player's kills 7 at the
  end; under D8 "credited to the player", his kills 9, and both are
  salvage candidates in a career. Every other line is the same.
- Stage 8's `gra1scn1` (`1792490424`): 203 of 203 checkpoints both ways;
  the five kill lines identical under either rule, AI 1 at 19,123
  "credited to nobody" under both (no wreck and no wall in its death: the
  credit is a death site this lane leaves alone). Stage 8's `gra4scn1`
  (`1792492859`), the control: 141 of 141 checkpoints both ways and its
  four kills, all his, identical.
- No flight of his has a death against the world after another's damage;
  the census found none either (above).

## Consequences

- Levers: `MERCS_BLAST_CREDIT=wreck`, `MERCS_COLLISION_CREDIT=nobody`. Not
  rules of a career; the flight stays its preset.
- No `RULE` byte; a recording replays the same under either rule (the
  census asserts the two fights equal to the tick in every scene).
- The soak's anchor stays `0xd6e4b94567691382` (G9's) and `mission_fight`
  passes (5) unmoved: no fingerprint folds a credit, and the census shows
  no rule of the fight reads one. The standard run's eleven recordings
  match every checkpoint; the owner's three replayed flights too.
- `damage-resolution.md`, *Kill attribution*; `effect-records.md`'s burn
  owner corrected (it had called `[obj+0x13C]` the Mech's own handle);
  `collision-damage.md`; the divergences' entries and lever rows; ADR 0062's
  amendment.
