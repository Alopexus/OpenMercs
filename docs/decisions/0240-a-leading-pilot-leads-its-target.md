# ADR 0240: A leading pilot leads its target (both presets, a recovery)

- Status: **Accepted**, 2026-12-07, **built, unflown**; `RULE` version 118 (one
  byte after 117's). **A recovery in both presets**: the original's leading
  aim routine, in its own module (`mercs_sim::ai_lead`), the presets' one
  difference in one guarded place (`AiLead::tilts_led`). No `classic_*`
  function is touched.
- The owner, checklist 3: "Yes" to "the AI does not lead its guns at all (by
  calculation a Mech crossing at 400 m is missed sideways by 9 m with lasers
  and up to 29 m with a PPC; the original's lead routine is wired only to the
  HUD's marker)". The session's rule: read the original first; if its AI
  leads, this is a recovery owed to both presets behind the next rule.

## What the binary says

Read in the 16-bit `mercsw.dll` (lane r-lead, then again for this ADR to the
end of each routine) and in the 8-bit build (`Install/8bit/MERCSW.DLL`,
unpacked in `ref_env/analysis/mercsw8/`).

- **Who.** The firing dispatcher `0x10005370` tests the actor's `+0x1C0` and
  runs `0x100053AF` where it is set, `0x10005633` where it is not. The spawn
  path copies the pilot record's `+0x18` into `+0x1C0` (`0x10008309`). In the
  pilot table (`0x1008B2F8`, nine records of `0x1C` bytes) records **6 and 8**
  carry it. On EASY every spawned actor's slot 6 is zeroed (`0x100733A7`), so
  every actor flies record 0 and **none leads**; this project already
  carries that at both spawn sites (`mercs-assets`' assembly and
  `mercs-session`'s launch of the lance).
- **Both routines select a weapon the same way.** `pilot.rs` called the flag
  "two weapon-selection paths", and `ai-weapon-decisions.md`'s sketch of
  `0x10005370` left the lead out; both corrected. What differs is the aim:
  - `0x100053AF` first calls the lead `0x10005CAA(ai, &bearing, &pitch,
    &point)` (its only two callers are this one, `0x100053E6`, and the HUD's
    marker, `0x10033393`). The lead takes the class of the **seated** slot
    (`mech+0xDE0`, before this tick's selection), its speed `+0x3C` and
    lifetime `+0x5C`; the flight time is `t = R / (c - s)` with `R` the
    actor's slant range `+0xC4`, `c` the class's speed and `s` the target's
    **whole speed, negative where it closes** (the sign of `d . v`; lane
    r-lead's summary said "its speed along the line", which the code does not
    do); `t = 2` where `|s| == c`. A point is written only for a target of
    the actor family that is moving, with `0 < t <= lifetime` and `t` more
    than the frame's ticks: the target's origin plus its velocity times
    `trunc(t)`; then the bearing relative to the actor's heading (wrapped)
    and the pitch to it overwrite the two arguments. This project's port of it
    is `mercs_sim::lead::predict` (ADR 0236), shared with the HUD's marker.
  - The window: **bearing within one degree** (`[0x10087050]` 1.0,
    `[0x10087054]` -1.0, both strict) and pitch within ten
    (`[0x10087058]`, `[0x1008705C]`), the pitch the led one. The plain routine:
    ten and ten. Both take the decision draw first (`random_mod(ai+0x186)`,
    rescheduling by 22 ticks a step), and both then draw `random_mod(3)`
    against a target that is not the player.
  - The torso's pan command is `0x1000A35D(ai, bearing, 0)` times 4096 in both
    routines; in the leading one the bearing is the led one.
  - The tilt command is `-0x1000A38B(ai, ai+0xD8, 0)` times 4096 in **both**
    16-bit routines: the actor's own pitch to its target, **unled**. In the
    8-bit build's leading routine (`0x10003120`) it is built from the **led**
    pitch (`0x10006E30(esi, [esp+0x28])`, the local the lead wrote).
  - The plain routine calls `0x1000A168(ai, ai+0x17A)` after the window,
    which writes `ai+0xDC = handle` and runs the validation `0x10067668`,
    its answer discarded. The leading routine does not. Every arm this
    project runs resolves its target before it aims (`retarget`), and the one
    later reader of `+0xDC`, a guided cycle's latch, takes the handle aimed at
    here, so the skip is carried as nothing.
- No skill term reaches either aim. What misses on purpose is the window, the
  `random_mod(3)` (which this project carries on neither path: not this
  rule's) and the weapon's own scatter.

## The rule

`Rules::ai_lead` (`AiLead::{Unled, Bearing, BearingAndPitch}`), the byte 0,
1, 2: **`Bearing` in Classic's column, `BearingAndPitch` in Enhanced's**.
`mercs_sim::ai_lead` (`offset`, `AiLead::leads`, `bearing_window`,
`tilts_led`); the runtime's `ai_lead` (default `Unled`, so every harness and
the soak aim as before), `ai_aim`, `ai_lead_offset`, `ai_bearing_window`.

Under the rule, for an actor whose pilot record leads, in both of the port's
firing sites (the attack state's `aim_and_fire_at` and the target state's
branch of the generic handler):

- the lead's offset (`ai_lead::offset`: `lead::predict` from the actor's and
  the target's origins, the seated slot's class, the target's velocity as the
  HUD's marker reads it, `lead_velocity`, and one tick as the frame) moves the
  bearing the torso pans by and the point whose pitch the window tests (the
  target's centre mass, ADR 0018, plus the offset);
- the window in bearing is one degree, whether the lead wrote a point or not;
- the tilt is built toward the target's own centre mass under `Bearing` (the
  16-bit build) and toward the led one under `BearingAndPitch` (the 8-bit
  build), which with `RULE` 115 leads a walker up and down a slope by the
  ground's rise, as the HUD's marker does;
- in the target state, where the legs are driven at the target and the plain
  path leaves the torso alone, a leading pilot's torso is panned by the led
  bearing and its window is taken against the torso, as the attack state's.
  (**Corrected 2026-12-17**, ADR 0281: the plain routine does not leave the
  torso alone. `0x10005633` writes the same pan command from the bearing it
  is handed and takes its window against the torso's pan `+0x6C`; `RULE`
  141 asks it of every pilot.)

Every other pilot, and every pilot under `Unled`, is unchanged to the bit
(`the_rule_changes_no_plain_pilots_aim`). A recording made before 118 decodes
`Unled`. `MERCS_AI_LEAD=off|unled|none`, `classic|bearing`,
`enhanced|pitch`; any value against the column is Custom. The Classic blocks of
`preset_restart` and the review launcher carry `MERCS_AI_LEAD=classic`.

**The presets.** Classic follows the 16-bit build, as the recovery does
elsewhere; **the 8-bit build's tilt was led**, and Enhanced takes it. Which
build Classic should follow here is put to the owner (his flights have matched
the 8-bit build before; `two-simulation-builds`).

**Departures of this port, stated.** The window's tests are `<=` as this
project's ten-degree window has always been (the original's are strict); the
lead's frame is one tick, this simulation's update, where the original's was
the frame's ticks (about 2.5 on his captures), which matters only for a target
within a few metres.

## Who it reaches

The census (`mercs-app` `ai_lead_diagnostic::census_of_leading_pilots`, every
spawn of the 108 mission scenes through the groups' assembly): 572 spawns, by
pilot record `[274, 3, 0, 30, 199, 32, 34, 0, 0]`. **Record 6 is on 34
spawns, record 8 on none.** 33 are enemy Mechs and one an ally (`gra3scn1`'s
DC Thug, group 2, player-aligned):

| Scene | Group | Chassis | Name |
| --- | --- | --- | --- |
| gra3scn1 | 1 | crab | DL Crab |
| gra3scn1 | 2 (ally) | thug | DC Thug |
| gra5scn1 | 1 | crab | DL Crab |
| iva2scn1 | 3 | flashman | FC Flashman |
| iva3scn1 | 5 | thug | FC Thug |
| iva4scn1 | 4 | thug | FC Thug |
| iva5scn1 | 5 | zeus, victor, thug | FC Zeus, FC Victor, FC Thug |
| lut1scn1 | 3, 6, 7 | warhawk, summoner, warhawk | SJ Masakari, SJ Thor, SJ Masakari |
| lut2scn1 | 3, 3, 5 | strmcrow, timbrwlf, warhawk | SJ Ryoken, SJ Mad Cat, SJ Masakari |
| lut3scn1 | 4 | summoner | SJ Thor |
| lut4scn1 | 1 | timbrwlf | SJ Mad Cat |
| lut5scn1 | 3, 5 | strmcrow, warhawk | SJ Ryoken, SJ Masakari |
| lut6scn1 | 4 | summoner | SJ Thor |
| mcc1scn1 | 6 | awesome | DC Awesome |
| sig1scn1 | 3 | strmcrow, summoner | Unknown Mech (both) |
| sig3scn1 | 4, 6 | nova, warhawk | Wolf Black Hawk, Wolf Masakari |
| sig4scn1 | 4, 5 | nova, summoner | Wolf Black Hawk, Wolf Thor |
| sol5scn1 | 1 | thug | Thug |
| sol6scn1 | 2 | panther | Panther |
| spa3scn1 | 3 | crab | Merc Crab |
| wol1scn1 | 2 | summoner | SJ Thor |
| wol3scn1 | 4 | summoner | SJ Thor |
| wol4scn1 | 4 | warhawk | SJ Masakari |
| wol5scn1 | 4 | summoner | SJ Thor |

Lane r-lead's raw scan of the archive found 38 `GPS` records on record 6;
the four no scene places (an Awesome, a Mad Cat and two Thors) are in records
no scene's closure reaches (inferred from the counts by chassis, not traced).
**Seven hireable pilots** carry record 6 in their `PILT` attributes (raw scan,
rerun here): Sally Kent, Jake 'Killer' Ives, Saburo Mitsu, Curtis Dacey,
Jules Hidleman, Rolf 'BigBear' Hasenfeld, Edmond Ferren: under the rule a
lancemate the player hires among them leads too.

## What it does to a fight

The lead itself, by the formula (`ai_lead` tests): a Mech crossing at 6 a tick
is led at 400 m by **8.7 m with a laser** (280 a tick, 145 ticks), **29.2 m
with a PPC** (88, 487), 10.2 m with an AC/10 (240, 170); at 200 m by 4.3, 14.6
and 5.1 m. A small laser (90 ticks) and a medium pulse laser (144) cannot
reach 400 m in their lives and get none.

The duel (`ai_lead_diagnostic::a_leading_pilot_against_a_crossing_mech`,
release, MEDIUM): `lut4scn1`'s Mad Cat (record 6) on its own chassis and
muzzles, every slot one class, held where it stands; the player's Mech moved
round it on a circle of 200 or 400 m at 6 a tick (a walk) or 12 (a run), so
always crossing; every other actor 20 km away; 180 s counted after 10 s.
Hits of shots, and shots a minute (the speed the lead read: 5.93 to 5.96 and
11.87 to 11.92 a tick):

| Preset | Class | Range | Speed | Before: hits / shots, /min | After: hits / shots, /min |
| --- | --- | --- | --- | --- | --- |
| Classic | MLAS | 400 m | either | no shot (out of range) | no shot |
| Classic | MLAS | 200 m | 6 | 53 / 84 (63 %), 28.0 | 67 / 67 (100 %), 22.3 |
| Classic | MLAS | 200 m | 12 | 2 / 166 (1 %), 55.3 | 53 / 53 (100 %), 17.7 |
| Classic | LLAS | 400 m | 6 | 0 / 72, 24.0 | 53 / 55 (96 %), 18.3 |
| Classic | LLAS | 400 m | 12 | 0 / 74, 24.7 | 33 / 33 (100 %), 11.0 |
| Classic | LLAS | 200 m | 6 | 43 / 68 (63 %), 22.7 | 33 / 33 (100 %), 11.0 |
| Classic | LLAS | 200 m | 12 | 0 / 78, 26.0 | 44 / 44 (100 %), 14.7 |
| Classic | PPC | 400 m | 6 | 0 / 58, 19.3 | 38 / 45 (84 %), 15.0 |
| Classic | PPC | 400 m | 12 | 0 / 58, 19.3 | 12 / 58 (21 %), 19.3 |
| Classic | PPC | 200 m | 6 | 0 / 60, 20.0 | 18 / 18 (100 %), 6.0 |
| Classic | PPC | 200 m | 12 | 1 / 50 (2 %), 16.7 | 40 / 50 (80 %), 16.7 |
| Classic | AC10 | 400 m | 6 | 0 / 201, 67.0 | 31 / 34 (91 %), 11.3 |
| Classic | AC10 | 400 m | 12 | 1 / 194 (1 %), 64.7 | 65 / 65 (100 %), 21.7 |
| Classic | AC10 | 200 m | 6 | 24 / 61 (39 %), 20.3 | 7 / 7 (100 %), 2.3 |
| Classic | AC10 | 200 m | 12 | 7 / 195 (4 %), 65.0 | 21 / 21 (100 %), 7.0 |
| Enhanced | MLAS | 200 m | 6 | 53 / 63 (84 %), 21.0 | 25 / 26 (96 %), 8.7 |
| Enhanced | MLAS | 200 m | 12 | 45 / 64 (70 %), 21.3 | 42 / 42 (100 %), 14.0 |
| Enhanced | LLAS | 400 m | 6 | 0 / 72, 24.0 | 23 / 26 (88 %), 8.7 |
| Enhanced | LLAS | 400 m | 12 | 0 / 74, 24.7 | 33 / 33 (100 %), 11.0 |
| Enhanced | LLAS | 200 m | 6 | 33 / 43 (77 %), 14.3 | 44 / 44 (100 %), 14.7 |
| Enhanced | LLAS | 200 m | 12 | 30 / 46 (65 %), 15.3 | 29 / 29 (100 %), 9.7 |
| Enhanced | PPC | 400 m | 6 | 0 / 58, 19.3 | 38 / 45 (84 %), 15.0 |
| Enhanced | PPC | 400 m | 12 | 0 / 58, 19.3 | 12 / 58 (21 %), 19.3 |
| Enhanced | PPC | 200 m | 6 | 0 / 60, 20.0 | 26 / 29 (90 %), 9.7 |
| Enhanced | PPC | 200 m | 12 | 1 / 50 (2 %), 16.7 | 21 / 22 (95 %), 7.3 |
| Enhanced | AC10 | 400 m | 6 | 0 / 201, 67.0 | 31 / 34 (91 %), 11.3 |
| Enhanced | AC10 | 400 m | 12 | 1 / 194 (1 %), 64.7 | 51 / 51 (100 %), 17.0 |
| Enhanced | AC10 | 200 m | 6 | 42 / 46 (91 %), 15.3 | 29 / 30 (97 %), 10.0 |
| Enhanced | AC10 | 200 m | 12 | 74 / 156 (47 %), 52.0 | 49 / 49 (100 %), 16.3 |

**So a leading pilot hits a crossing Mech with almost every shot it fires,
where it hit with almost none at 400 m before, and it fires less often**: the
one-degree window holds fire until the torso is on the point, so shots a
minute fall by up to nine tenths (the AC/10 at 400 m from 67 to 11). Its hits
rise in every row at 400 m and in every row at a run; at 200 m and a walk,
where the unled aim already hit with 39 to 84 % of its shots (the lead there
is 4 to 5 m, about a Mech's width), the window costs more shots than the lead
gains and hits fall in four of the eight rows (the Classic AC/10 from 24 to 7
in 180 s, the Enhanced medium laser from 53 to 25). The one row it mostly
misses is
the original's own formula: a PPC at a running target 400 m off is led by
`t = R / (c - s)` with `s` the whole crossing speed, 526 ticks, where the shot
reaches the point in about 460, so the point is 8 m ahead of him. At 400 m the
two columns give the same rows (the pilot sat in the target state, and the
convergence's closing error was nothing on flat ground); they part at 200 m.

What these figures are not: a probe on flat ground (no world installed), with
the shooter held and the target moved by hand, its own pilot's draws and one
class at a time; a real fight has terrain, cover, a moving shooter and mixed
weapons, where the seated class's lead goes with whatever weapon is fired.

**One whole mission**: the owner's Enhanced flight of `sig3scn1`
(`fleet-e-sig3scn1-20261206-211929`, a Catapult, 253 s; the scene places two
leading pilots, a Wolf Black Hawk and a Wolf Masakari), its recording at
ruleset 113 moved on to 118 (the four bytes between as a recording before each
decodes them) and replayed headless on this build, his inputs as flown. The
damage his Mech took, by the log's section lines (front, rear, structure):

| Replay | Checkpoints | Damage taken | End |
| --- | --- | --- | --- |
| As flown (his log) | | 212.4 | mission successful, 251.3 s |
| 118, unled (the control) | 253 of 253 matched | 212.4 | mission successful, 251.3 s |
| 118, Enhanced's column (`BearingAndPitch`) | drifted at 104.0 s | 290.9 (+37 %) | mission successful, 251.2 s |
| 118, Classic's value under his Enhanced flight (`Bearing`, Custom) | drifted at 104.0 s | 572.1 | **his Mech destroyed** at 248.4 s |

One sample each: after the first difference his inputs no longer answer the
fight they fly in, so the two led rows are the size of the change, not a
measure of it; and the Classic-valued row differs from Enhanced's only in the
tilt and its own draws, so its larger figure is the stream's as much as the
rule's. That the first difference is a leading pilot's shot is inferred (both
led rows part at the same tick), not traced.

## Consequences

- Every recording made before 118 replays as flown (the 11 replays). The soak
  places no leading pilot under the rule (the runtime's default is `Unled`),
  so its fingerprint does not move.
- The lead is the HUD marker's port, one function: a mend of it moves both.
- Not measured: a flight; the GTX 960 (no rendering is touched); a net game
  (the welcome carries the ruleset, so a client and its server agree).

## Amendment, 2026-12-08: Classic takes the 8-bit build's tilt (`RULE` 127)

The owner, checklist 4, D1 ("Classic's AI tilt: the 16-bit build's or the
8-bit build's? Your flights have matched the 8-bit build before"): "Shall go
with your suggestion for this", and asked plainly: **"Yes, the 8-bit build's
tilt is good if that's what you recommend, that's what we'll do."**

**From `RULE` version 127 Classic's column of `ai_lead` is
`BearingAndPitch`**, as Enhanced's: a leading pilot tilts by the led pitch
in both presets. It stays a recovery (the 8-bit build is the original); no
`classic_*` function and nothing in `mercs_sim::ai_lead` changes, only the
column. Version 127 appends no byte.

- **Before** (118 to 126): Classic tilted by the target's own centre mass
  (`Bearing`, the 16-bit build). **After**: by the led point's pitch.
- **A career** saved before 127 that is Classic but for the tilt it stored
  (the 16-bit one, its column then) takes the led one and still reads as
  Classic (`save::take_corrections`, `classic_tilt_of`, as version 21's sight
  line and 36's pan moved theirs); the Classic check that picks the column a
  later setting takes reads that stored tilt as Classic's too. A career whose
  other rules are not Classic's keeps what it stored.
- **A recording** replays as flown: a Classic one made from 118 to 126
  stored `Bearing` and decodes it.
- **The lever**: `MERCS_AI_LEAD=bearing`, and `classic`, keep the meaning
  they had (the 16-bit tilt), so an old command line flies what it flew; under
  Classic either now makes the flight Custom, which is how the 16-bit tilt is
  flown for a comparison. `enhanced` or `pitch` is both columns.
  `preset_restart`'s Classic list and the review launcher's Classic block no
  longer set `MERCS_AI_LEAD` (with `classic` they would fly the old tilt and
  the log would say Custom). The log's line names what flies and the lever
  for each other value.

**What Classic gains** (this ADR's duel, `ai_lead_diagnostic::a_leading_pilot_against_a_crossing_mech`
with `MERCS_LEAD_PRESETS=Classic`: Classic's convergence and lead rise,
`lut4scn1`'s Mad Cat held, the player's Mech crossing on a circle; hits of
shots in 180 s, the 16-bit tilt against the 8-bit one):

| Class | Range | Speed | 16-bit tilt (before): hits / shots | 8-bit tilt (from 127): hits / shots |
| --- | --- | --- | --- | --- |
| MLAS | 400 m | either | no shot | no shot |
| MLAS | 200 m | 6 / 12 | 67 / 67, 53 / 53 | 67 / 67, 53 / 53 |
| LLAS | 400 m | 6 / 12 | 53 / 55, 33 / 33 | 53 / 55, 33 / 33 |
| LLAS | 200 m | 6 / 12 | 33 / 33, 44 / 44 | 33 / 33, 44 / 44 |
| PPC | 400 m | 6 / 12 | 38 / 45, 12 / 58 | 38 / 45, 12 / 58 |
| PPC | 200 m | 6 / 12 | 18 / 18, 40 / 50 | 18 / 18, 40 / 50 |
| AC10 | 400 m | 6 / 12 | 31 / 34, **65 / 65** | 31 / 34, **51 / 51** |
| AC10 | 200 m | 6 / 12 | 7 / 7, 21 / 21 | 7 / 7, 21 / 21 |

**On this instrument the tilt alone moves one row of sixteen** (the AC/10 at
400 m against a running Mech: 14 fewer shots, every one a hit either way).
The duel is on flat ground with the shooter held: the target's centre mass
and the led point stand at one height, so the two tilts differ only by the
lead's small change of slant. **The gain the table above showed for
Enhanced over Classic at 200 m is Enhanced's convergence and lead rise, not
the tilt.** The tilt parts where the led point is higher or lower than the
target: a Mech walking up or down a slope, jumping, or a shooter above or
below it (not measured here; the sig3scn1 replay above, the one whole
mission, parted at 104 s with Enhanced's other rules).

So a Classic fight against a leading pilot is **harder from 127 only where
its target moves up or down** (slopes, jumps, height between the two); on flat
ground it is the fight it was. This amends the brief's expectation that the
table above's Classic-to-Enhanced gain would come to Classic: that gain was
the convergence and the lead rise, Enhanced's columns, which 127 leaves alone.
