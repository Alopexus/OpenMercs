# ADR 0099: The player attacks what his shot strikes or he touches

- Status: **Built**, 2026-10-24, wave 5's stage 12 lane R19; unflown. The
  number is a placeholder until integration, as is **`RULE` version 71**
  (one byte appended after R18's 70, over D10's 65, R15's 66, R16r's 67,
  G15r's 68 and R17's 69). **A recovery, in both presets.**
- The owner's answer 4 of the night of 2026-10-23
  (design review notes, "2026-10-23, night"): told both originals
  count the player as attacking a Mech when his shot hits it or he bumps
  into it (what turns an asleep or busy Mech on him), where this project
  stands in with the nearest enemy within 10 degrees of his aim on any tick
  he fires, and asked whether to build the original's rule: "Yes."
- Found by R16 (ADR 0095, a placeholder, on R16r's branch
  `0095-lut4s-ravine-group-wakes-on-sight-wol1s-defenders-engage-the-helicopter.md`,
  not yet picked here). Reads
  [AI targeting and navigation](../behavior/ai-targeting-and-navigation.md)
  ("What puts the player in attack"), corrects
  [actor collision](../behavior/actor-collision.md) (the mark was recorded
  as "a log, not a gameplay path") and
  [AI transition rules](../behavior/ai-transition-rules.md) (the stand-in's
  description).

## 1. Both builds' attacker mark

The reactive acquisition an unlocked AI actor runs before its transition
pass (16-bit `0x10008A55`, 8-bit `0x100057D0`) turns it to `target`,
saving what it was doing, against the first object in the table that is in
`attack` (`+0x176` is 3) with this actor as its persistent target (`+0x17A`)
and is on another side (`0x1000A058`, 8-bit `0x10006BE0`). For the player
the only writer of those two fields is **the attacker mark**, 16-bit
`0x1000B392(actor, target)`, 8-bit `0x100079F0`: nothing unless `actor` is
the local player (or the session networked), then `+0x17A = target | 0x200`
and `+0x176 = 3`. It has two callers in each build (three searches agree):

- **the hit** (16-bit `0x10011638` in the projectile update `0x10010F40`,
  8-bit `0x1000BFF7`): every direct hit of his shot on an actor's node,
  after the damage dispatcher, whether the damage lands, on any side. A
  seeker's arrival (no actor node) and a splash do not mark;
- **the contact** (16-bit `0x100084CE` in the dispatcher `0x10008407`, 8-bit
  `0x10005492`): his collision counter set and his sweep's partner `+0x7C`
  in an opposing group, read at the head of his control update from the
  last physical update.

**It lasts until the next mark** or his own death's or spawn's AI reset
(`0x10008330`; 8-bit `0x10005360`); every other writer of the two fields in
either build is an AI object's own or another group's. So a Mech he struck
once stays attacked by him, through its own death, until he strikes or
touches another, and striking a lancemate or a neutral moves the mark to
it.

## 2. The stand-in, and the ten degrees

This project published him as attacking what lay under his reticle ray
(`MissionRuntime::player_aimed_at`: an actor or a static the validators
accept, not a friendly) on any tick his weapons emitted a shot, and nothing
on any other tick. Its documents, and R16's report after them, called it
the nearest hostile inside a ten-degree window: it was that until
2026-09-12, when `TARGET_AT_RETICLE` became a ray. **`AI_AIM_WINDOW_DEGREES`
is the AI's own recovered firing gate** (`MissionRuntime::fire_decision`)
and the only thing that uses the ten degrees; nothing of the player's does,
before or after this ADR, so it stays as it is.

## 3. Measured per opportunity

The runtime keeps both builds' mark under either rule and counts the two
side by side, so one flight measures both with everything else held still
(`Tally`).

**The owner's 36 stage 11 flights**, replayed at the head as recorded
(the stand-in in force; every one matched all its checkpoints):

| | count |
| --- | ---: |
| ticks his weapons fired | 3,844 |
| the stand-in's marks (it named an actor) | 2,974 |
| ... a shot fired that tick struck it | 2,567 |
| ... **no shot of that tick struck it: fired at and missed**, a mark both builds never make | **391** (13%) |
| ... a shot struck another actor instead | 13 |
| direct hits of his shots on an actor: both builds' marks | 5,679 |
| ... on the actor the stand-in named when the shot left | 4,826 |
| ... **from outside the reticle**, a mark the stand-in never made | **853** (15%) |
| ... on a lancemate or neutral (both builds mark it all the same) | 506 |
| ticks he touched an opposing actor: both builds' contact marks | 74 (11 new marks; the stand-in named the actor on none) |
| actor-ticks an opposing or neutral actor saw him as attacking it: the stand-in | 2,757 |
| ... both builds | 222,337 (80 times as many: the mark lasts) |

**Over the corpus** (`player_attack::both_attack_rules_per_opportunity_over_the_corpus`:
the 67 mission scenes with an opposing actor, 9,000 ticks each, a scripted
pilot closing to 150 m and firing when his torso is on the nearest enemy),
flown under the stand-in: 1,545 firing ticks, 290 stand-in marks of which 47
(16%) were missed; 366 hits of which **132 (36%) from outside the reticle**;
52 contact ticks (4 new marks); actor-ticks the stand-in 283, both builds
92,638. Reactions to him under the stand-in 22 in 13 scenes; flown under
both builds' rule 219 in 13 scenes, 201 of them taking an actor out of
`flee` (191 in `mcc1scn1`, below).

**lut4's ravine group** (R16's watch; `lut4s_ravine_group_woken_by_a_touch_or_a_hit`:
the player set down 300 m from the group held in state 11 by its `0x800`
record): walking into it with the trigger off, the stand-in never wakes it
(79 contact ticks in 6,000), both builds wake the Hellbringer he touches on
that tick (2,917), to `attack` at him. Firing at it, **the stand-in never
names it: the reticle's validators refuse a powered-down Mech**, so its 9
hits woke nothing; both builds wake it on the tick after the first hit.
So under the stand-in a powered-down Mech could not be woken by shooting it
at all. wol1's watch (a defender on the helicopter turned by a hit) needs
R16r's craft defence, which is not on this branch: both builds' reactive
acquisition turns such a defender, in `target` against the helicopter, on
the first hit from him, where the stand-in needed it under his reticle on
the tick he fired.

**mission_fight** passes (5); **the soak's fingerprint is unmoved**,
`0x59a0704d2ca632d2`: its scripted player fires on 39 ticks and strikes
nothing and touches nothing in the run, so both rules publish the same.

**His flights at the new rule** (each brought to 71 with 65's and 66's
bytes at the rules before them, so only this byte moves): with the stand-in
(the control) all 36 match every checkpoint; with both builds' mark 33 part
and 3 (no shot, no contact) match. Each parts at the first checkpoint after
his first hit or touch (8 to 102 s), because a checkpoint folds the
published attack; where their AI then parts, and the endings after it, are
the replayed controls flown into another fight and are not his outcomes.

## 4. Built

`mercs_sim::player_attack`: `PlayerAttack::{Aimed, Struck}` and `Marks`,
which keeps both builds' mark whichever rule is in force and counts both
rules per opportunity beside it (`Tally`: firing ticks, the stand-in's
marks struck, missed or struck another; hits on the actor named or from
outside the reticle; contact ticks and the marks they moved; the actor-ticks
each rule publishes; the reactions). `MissionRuntime::player_attack`
chooses what `player_attack_target` publishes: the contact mark before the
AI step (`mark_player_attack`), the hit mark in the impact loop
(`mark_player_hit`), the mark cleared by his own death and no longer by his
victim's (the stand-in's went with the lock, and still does under
`Aimed`). The runtime's default is `Struck`, so every harness and the soak
fly both builds' rule. `Impact::entry`, the pool entry a shot occupied,
ties a hit to the tick it was fired on, for the count.

`Rules::player_attack`, **`Struck` in both columns**; `RULE` 71's byte, 0
the stand-in and 1 both builds'. A career saved before it takes the column
and keeps its preset; a recording that predates it replays with the
stand-in. `MERCS_PLAYER_ATTACK=aimed` (or `before`, `reticle`) makes a
flight Custom with the stand-in; `struck` (`on`, `original`) the column.
The client logs `player attack: Struck` at each mission's build, and
`--replay-check` prints the flight's tally.

## 5. A fleeing actor is let go (R19r)

Read in both builds, 2026-10-24, after the first build turned fleeing
Mechs back on him. The acquisition runs for a fleeing actor (the pass calls
it first, `0x10008562`, 8-bit `0x10005510`, and the handler runs only when
the pass decides nothing), but **returns at once on the order flags' bit 0**
(`0x10008A5E`, 8-bit `0x100057D7`), and **`flee`'s entry writes those flags
whole to 1** (`0x1000A763`, 8-bit `0x1000710E`); the out-of-ammunition
withdrawal writes 1 again beside its change (`0x10062B17`, 8-bit
`0x10049318`). Leaving `flee` keeps the bit; a record change, the work
assignment, an order or the AI reset clears or rewrites it. The full read,
with every writer, is in
[AI targeting and navigation](../behavior/ai-targeting-and-navigation.md#a-fleeing-actor-is-not-turned-back).

This project never wrote it. Traced per actor (`ReactionTrace`, the census
test `each_turn_back_on_the_player_per_actor` and `--replay-check` under
`MERCS_REACTION_TRACE=1`), every turn-back out of `flee` was one cycle: an
actor out of ammunition withdrew in its attack handler, the next tick's
acquisition put it in `target`, the arrival rule put it in `attack` on the
same pass (so no handler ran), and a tick to ten later its handler withdrew
it again. The flee handler never ran: `mcc1scn1`'s AI 2, 191 reactions from
tick 7,475 to 8,319, facing away and drifting; bet3's AI 3 in his Classic
flight at 71, 584 from tick 18,796 to 19,962, standing disarmed and facing
him, until its group's record bits set bit 0 (flags `0x41`) and it ran. No table rule
and no armour condition took either back to `flee`; the withdrawal did.

**Built, a recovery within `RULE` 71's both-builds value**
(`PlayerAttack::latches_flee`, so the stand-in and every recording before
71 are untouched): entering `flee` and the withdrawal write
`order_flags = 1`, and the record change and the work assignment write
their bits after the state change, as both builds order them. Not built:
`dead`'s identical write (`0x1000A78E`, 8-bit `0x10007130`), which would
also keep a lancemate ordered to shut down deaf to the acquisition, and
the entry's mask for the player's own group (`&3` on entering any state
but `attack`, `0x1000A642`, 8-bit `0x1000704C`); both are in R19r's report.
They are built since R19s (section 6).

## 6. The entry's two other writes (R19s, an amendment)

- Status: **Built**, 2026-10-25, wave 5's stage 13 lane R19s; unflown.
  **`RULE` version 77** (a placeholder: one byte appended after R17b's 74,
  R15u's 75 and R18d's 76 appending nothing). **A recovery, in both
  presets.** The owner, asked whether to build the two writes section 5
  left out (2026-10-24): "Yes, build those too as a recovery."

**Read in both builds** (Python + capstone, 2026-10-25; the full read is in
[AI targeting and navigation](../behavior/ai-targeting-and-navigation.md#the-entrys-two-other-writes-deads-latch-and-the-lance-mask)).
The state change's exit-and-entry function (16-bit `0x1000A5E5`, 8-bit
`0x10007000`) makes both between the exit's dormant test and the entry's
switch, the same shape in both builds: **the lance mask**, `+0x17E &= 3`
when the state entered is not `attack` and the actor's group is the
player's object's (16-bit `0x1000A61C`-`0x1000A651`, 8-bit
`0x10007027`-`0x1000704C`); and **`dead`'s latch**, `+0x17E = 1` on
entering state 11, then `shutdown`'s arm (16-bit `0x1000A78E`, 8-bit
`0x10007130`; slot 12 of the entry tables `0x1000A9FB` and `0x100072B4`,
read from the images). R19r's census of every `+0x17E` writer stands. The
readers: bit 0 the reactive acquisition, bits 0-1 opcode 7 and the
engage-on-sighting, `0x10` the exit arms' report 10 (an empty voice arm),
`0x40` the acquisition's preset path (`+0x1A8`: stand back for a peer
already claiming the attacker that carries `0x40`, else idle that peer),
`0x20` nothing. This project builds neither the preset path nor report 10.

**What each write does here.** The mask keeps the two bits this project
reads, so it changes the flags and nothing an actor does. The latch lasts
only where nothing after the entry rewrites bits 0-1: **a lancemate the
player orders to shut down** (the order writes 0, the entry 1, the order
`0x12` after: `0x13`), and an actor a table rule sends to 11. A record that
holds a group in 11 clears bits 0-1 and sets its own after the change, so
such a group wakes when attacked exactly as before.

**Built** as `mercs_sim::entry_flags` (`EntryFlags::{Before, BothBuilds}`,
`entry_flags::enter` from `MissionRuntime::run_transition` after the exit's
wake and before the entry's arms, so `flee`'s write of 1 stands after the
mask as in both builds), with a per-opportunity count (`entry_flags::Tally`:
entries into 11, ticks there deaf, attacks on an actor in 11 refused or
answered, sightings sending one out, the mask's entries and the bits it
clears) printed by `--replay-check` and the soak. `Rules::entry_flags`,
`BothBuilds` in both columns; the byte is 0 neither, 1 both; a recording
before 77 replays with neither; `MERCS_ENTRY_FLAGS=before` (`off`,
`neither`) makes a flight Custom.

**Measured per opportunity.** The corpus (67 mission scenes, 9,000 ticks
each, R19's charger, the lance ordered to shut down at tick 600): 460
entries into 11, every one latched under both builds' rule; one lancemate
in the whole corpus (sig2scn1's), ordered to shut down and deaf for 4,558
ticks, and **no actor in state 11 attacked under either rule**; every other
entry was a record's, whose bits replaced the latch the same tick (no other
actor-tick in 11 deaf); the mask's opportunities 2, clearing nothing. The
two rules' tallies are otherwise identical. His 49 flights (36 of stage 11,
13 of stage 12b) carry no lancemate: replayed as recorded, brought to 77
with the byte 0 (the control) and with 1, **147 of 147 match every
checkpoint**; 336 entries into 11, all a record's; one actor in 11
attacked, by him, `mcc2scn1`'s AI 2 (group 2, held by its record, flags
`0x40`) at tick 23,044, which woke on that tick under both rules. A scripted
watch (`entry_flags::a_lancemate_shut_down_in_the_enemy_s_way`, sig2scn1:
the lancemate ordered to shut down at tick 600, the player standing, the
nearest engaged enemy aimed at it by hand from tick 3,802): before, the
lancemate answered on the first tick (`target` at 3,803, `attack` at
4,532) and was destroyed at 9,202; under both builds' latch it was attacked
on 4,762 ticks, refused each, stayed shut down and was destroyed at 8,564.

## Consequences

- An enemy he has struck stays turned on him: every reactive pass that
  finds it out of `target` and `attack` against him puts it back, with its
  saved state. **Not one that flees** (section 5, R19r): `flee`'s entry
  sets the order flag's low bit, which the acquisition returns on, in both
  builds. As first built, without that write, 201 of the corpus's 219
  reactions took an actor out of `flee` (one in `mcc1scn1`, 191 times), and
  his flights brought to 71 showed 584 in bet3's Classic flight and 439 in
  bet2's, all from `flee`; with it the corpus shows 18, none from `flee`.
- Bumping into an enemy, a powered-down one included, turns it on him; a
  shot that misses no longer does.
- Striking a lancemate or a neutral moves the mark to it, so the enemy he
  last struck is let go (a neutral can then answer him).
- `AI_AIM_WINDOW_DEGREES` is unchanged: it is the AI's firing gate only.
- Lever: `MERCS_PLAYER_ATTACK=aimed`, and every recording before 71.
- A lancemate he orders to shut down stays shut down whoever attacks it,
  until he orders it again (section 6, R19s); a group a mission holds in
  state 11 still wakes when attacked. Lever: `MERCS_ENTRY_FLAGS=before`, and
  every recording before 77.
