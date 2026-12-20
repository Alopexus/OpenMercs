# ADR 0309: lut1's trap goes off on its bait, its short blast only (RULE 146)

Status: built, unflown (2026-12-20, tester feedback item 99). `RULE` version 146, **both columns**: one byte
appended after 145's, `Rules::trap_markers`, 1 `Dos` in Classic and in Enhanced. **The DOS release's placement of
the trap, with a departure of ours on its damage**: the Boom groups stand on the bait, as the original's own
earlier release has them, and their nukes deal only their 100 m sweep's damage, the nuke effect's spreading fire
drawn and heard but damaging nobody. The owner's two decisions, in order: "Yes, both presets" (the DOS
placement); then, shown that the DOS release's whole effect destroys the player at his start, "Trap on the
dummies, short blast only".

## The report

A tester, relayed by the owner: "During the First mission of the luthien final campaign, the "dummy Atlas" mechs
get destroyed by the SJ forces, but do not trigger an explosion that damages/destroys them during the initial
encounter. All 3 of the SJ mechs are at full health after." Luthien's first mission flies `lut1scn1`.

## What the scene authors

Two "Dummy Mech" Atlases (groups 1 and 2, 49 points each) stand at the markers `LUT1ST11` (59, 0) m and
`LUT1ST21` (186, 0) m as bait. The Smoke Jaguars' Masakari and Gladiator (group 3) and Loki (group 4) stand
beside them and destroy them in the first 8 to 13 seconds. Two hidden groups of "Boom" emplacements (groups 8
and 9, two members each) stand at `LUT1ST81` and `LUT1ST91`. **The trap is a timer, not the bait's deaths**:
each Boom group's record 2 is a timed order (kind `0x400`) that succeeds 13.0 s in (tick 2,353), and its nuke
record (kind `0x1000`) then fires a scripted nuke from its second member: `0x10013407`, a sweep whose radius
grows 200 units a tick to a cap of 10,000 units (about 100 m) round that member, 4,096 damage to whatever it
reaches (the target's collision radius added), with effect 22's own pool splash beside it, which grows 28 units
a tick over its 1,810-tick life (`mercs_sim::effects::NUKE_RADIUS_PER_TICK`, about 507 m at its end).

## The three archives

| marker | Titanium 16-bit | Titanium 8-bit | DOS v1.05 |
| --- | --- | --- | --- |
| `LUT1ST11` (bait, group 1) | (5900, 0, 0) | (5900, 0, 0) | (5900, 0, 0) |
| `LUT1ST21` (bait, group 2) | (18600, 0, 0) | (18600, 0, 0) | (18600, 0, 0) |
| `LUT1ST81` (Boom, group 8) | **(135900, 0, 0)** | **(135900, 0, 0)** | **(5900, 0, 0)** |
| `LUT1ST91` (Boom, group 9) | **(148600, 0, 0)** | **(148600, 0, 0)** | **(18600, 0, 0)** |

Every other marker and table key of `lut1scn1` is the same in the three. So **both Windows releases fire the trap
1,300 m east of the bait**, on empty ground about a kilometre from every Jaguar, which this project reproduced
exactly: the tester's report is the Windows original's own behaviour. The DOS release puts the Boom groups on
the bait. The four other scenes with scripted nukes (`med1scn1`, `sig2scn1`, `spa3scn1`, `wol1scn1`) have the
same data in all three archives.

## The decision

Version 146's `Rules::trap_markers`: `Windows` (0), each Boom group at its own marker; `Dos` (1), at its bait's,
**its nukes' sweep alone dealing damage**; `DosFull` (2), at its bait's with the nuke effect's whole splash, the
DOS release as it is (a lever's only). On the bait (`mercs_sim::trap_markers::MOVED`) the group at `LUT1ST81`
takes `LUT1ST11`'s position and the one at `LUT1ST91` `LUT1ST21`'s, each keeping its own marker's heading, as
the DOS records do; the nukes then fire from the second members at (144, 85) and (271, 85) m, the DOS data's.
**Both columns `Dos`.**

**Why not the DOS release's whole effect.** The player's start is the same in all three archives, and in the
DOS placement it is 180 m and 211 m from the two blasts' centres. The sweep does not reach him there, but effect
22's own pool splash does, 3.4 s after the fire, and destroys him at 18.3 s; it destroys a player wherever he
stands within about 400 m of the blasts when they fire, backing away at full throttle from his start too
(19.8 s). Measured below; the first build of 146 shipped that, and the owner chose the short blast.

**How the fire is withheld, and only this trap's.** The sweep (`0x100134F0`) and the effect's pool splash
(`0x100128DF`, effect 22 at 28 units a tick) are separate in the original and here: the sweep is
`MissionRuntime::scripted_nukes`, the fire is the effect pool's splash of its effect 22. Under `Dos` the
assembly (`mercs_assets::mission_runtime::assemble_seats`) names the two groups whose record 0 binds `LUT1ST81`
or `LUT1ST91`, the markers that make them the trap's, in `MissionRuntime::sweep_only_nuke_groups`. A nuke fired
for a member of such a group (`fire_nuke_for_record`, the kind-`0x1000` record) spawns its effect 22 as before
and marks it `splash_withheld` (`EffectPool::withhold_splash`); the pool then pushes no splash for it, so its fire
damages no actor, no building and no thrown part, while it is drawn, heard, lit and aged exactly as before. The
sweep runs unchanged. Every other scene's nuke (`med1scn1`, `sig2scn1`, `spa3scn1`, `wol1scn1`), a debug or
client nuke (`fire_scripted_nuke`), and any weapon's effect 22 keep their splash: nothing else names a group to
the runtime. No `classic_*` routine is edited. A save that predates 146 takes its column's (`Dos`); **a recording
that predates it replays as flown**, with the Windows markers and the whole effect. `MERCS_TRAP_MARKERS=windows`
(or `before`, `titanium`, `original`) gives 0, `dos` (or `bait`, `on`) 1, `full` (or `dos-full`) 2; either of the
first and last against the column makes a flight Custom. Every harness that builds a group assembly itself keeps
the Windows markers (the field's default).

## Measured

`crates/mercs-session/tests/lut1_trap.rs`, flown headless as a launch builds it (`diagnostic_the_trap_table`,
`diagnostic_the_sweeps_reach`, `diagnostic_the_mission_with_the_player_idle`), the player in the scene's Timber
Wolf (1,034 points), never firing. The nukes fire at 13.0 s (tick 2,353) under every rule. **The sweep's reach**
is 10,000 units plus the target's collision radius, from the centre the splash measures from: 105.5 m against
the player's Timber Wolf, 107.0 m against a Masakari, 107.2 m against the Gladiator, 105.0 m against the Loki,
101.2 m against an Elemental. It stays at that radius for 20 s (3,620 ticks).

The opening, the player idle at his start, first minute (the presets agree within a few ticks; Classic's
seconds, Enhanced's where they differ):

| | Windows markers | `Dos`, 146 (short blast) | `DosFull` (the DOS release) |
| --- | --- | --- | --- |
| dummy Atlases | destroyed 8.6 and 10.5 s by the Loki and the Masakari | the same (8.6, 12.6 s) | the same |
| Gladiator | untouched | destroyed 13.06 s, inside the sweep | destroyed 13.06 s |
| Masakari | untouched | destroyed 13.22 s, inside the sweep | destroyed 13.22 s |
| Loki | untouched | destroyed when it walks into the sweep, 21.8 s (Enhanced 25.2 s) | destroyed 16.9 s by the fire (Enhanced 17.2 s) |
| four Elementals (105 to 223 m) | untouched | untouched | destroyed 15.3 to 17.7 s by the fire |
| LineBacker (399 m) | untouched | untouched | destroyed 22.7 s by the fire |
| Thor, second Masakari (580 to 600 m) | untouched | untouched | untouched |
| the player at his start (180 / 211 m) | untouched | **untouched** | destroyed 18.3 s by the fire |

The player, by case (trap damage is what he lost on ticks he stood inside the sweep's reach or inside a fire
that still damages; both presets):

| case | where at 13.0 s (first / second blast) | `Dos`, 146 | `DosFull` |
| --- | --- | --- | --- |
| standing at his start | 180 / 211 m | nothing; alive | 550 to the fire; destroyed 18.3 s |
| full throttle forward | 92 / 144 m | 930 to 940 to the sweep; destroyed 13.2 s | the same, 13.2 s |
| full throttle reverse | 213 / 240 m | nothing; alive | 545 to the fire; destroyed 19.8 s |
| half throttle forward | 148 / 185 m | 740 to 800 to the sweep as he walks into it; destroyed 18.0 s | 550 to the fire; destroyed 17.4 s |
| standing beside the group 1 dummy | 115 / 229 m | nothing from the trap (Classic 98, Enhanced 142 to the Jaguars); alive | 490 to 510 to the fire; destroyed 17.7 s |
| standing beside the group 2 dummy | 77 / 107 m | 670 to 890 to the sweep; destroyed 13.2 s | the same, 13.2 s |

**The mission, the player idle, five minutes** (`diagnostic_the_mission_with_the_player_idle`): under 146 the
player is never touched; the Thor, the LineBacker and the second Masakari stand where they were placed and the four
Elementals stand still, none of them closing on him; the mission does not end. With the Windows markers the
Masakari, the Gladiator and the Loki, whole, come for him and destroy him at 175.6 s (Classic) and 275.1 s
(Enhanced). The scene has no lancemates. **The control** (`another_scenes_nuke_keeps_its_spreading_fire`):
`med1scn1`'s scripted nuke fires at 176 s, 230 m from the idle player, and its fire destroys him at 183.7 s under
146, under the Windows markers and under `DosFull` alike, to the point.

The seconds-apart traces of the Windows and the first 146 build are the first two measuring agents' probe runs
(`lanes/sim/logs/99-probe-before.log`, `99-probe-after.log` in the batch's records).

## Not done

The other four scenes' nukes. The effect's look, sound and reach. Whether a player may fly or salvage a "Dummy Mech" (items 71
and 98). The release tools' ruleset number (the orchestrator's).
