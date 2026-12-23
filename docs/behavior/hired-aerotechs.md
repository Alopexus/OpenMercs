# Hired aerotech pilots

Status: **the original's chain is read from the hiring hall to the debrief, in
both builds' shells and simulations where stated; the fighter is seated only
beside a lance of at most one wingman; built with its faults mended, `RULE`
149 for Enhanced and 150 for Classic** ([ADR 0321](../decisions/0321-a-hired-aerotech-flies-with-the-lance.md),
[ADR 0322](../decisions/0322-the-hired-fighter-answers-craft-and-flies-in-classic.md)).
Static reading and an archive census: no flight of the original was watched.

This is a specification of what the original does with the one support pilot a
company may hire, and of what this project does with him.

## Source identity

| Module or archive | SHA-256 |
| --- | --- |
| 16-bit shell `MW2SHELL.DLL`, 881,152 bytes | `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3` |
| 16-bit simulation `mercsw.dll`, 732,672 bytes | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` |
| 8-bit shell `MW2SHELL.DLL`, 571,424 bytes, packed | `39F878DDCB0DDF66C25B059F517AF7A01BC8723021EB44FC144E00C0DBAAA9F1` |
| 8-bit simulation `MERCSW.DLL`, 431,576 bytes, packed | `2CF44B086CF48443DA0D7EBAC424FC693225BADDBCA6B2A0FD7DF60DA6770764` |
| 16-bit archive `MW2.PRJ`, 51,841,737 bytes | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` |

Addresses are 16-bit ones unless marked. The two packed modules were read
unpacked. The census figures are the 16-bit archive's; the personnel records,
the starmate limits and the fighter's configuration are the same in both.

## In short

- **The original does fly him, but only with at most one wingman.** The shell
  puts the fighter after the wingmen, and its launch file holds three places:
  the player and two more. With two wingmen, the most the original allows, he
  is fourth and is left out without a word.
- **When he does fly, he is a Stuka** 2 km behind the player, whichever pilot
  was hired, and he answers two keys: `ALT+X` attacks the player's target and
  `ALT+C` calls him back.
- **He flies at a fixed 45 m above the map's zero height**, not above the
  ground. Where the ground is higher, he is inside it or far under it.
- **This project flies him** beside any lance, over the ground under him, in
  both presets, in the fighter his record names. Under Enhanced he answers a craft that comes after him, and
  gets away from anything else that shoots at him.

## Before the mission

### The pilot

Ten `TECH` records exist, `aerotec0` to `aerotec9`. Contract definitions offer
them through their `THLT` chunk: 40 definitions name one each, and none names
`aerotec9`. Another 25 name `mcc1tec1` to `mcc1tec4`, which the archive does
not hold.

| Resource | Fighter named in the text | Salary | Attribute block |
| --- | --- | ---: | --- |
| `aerotec0` | Stuka | 100,000 | 1, 2000, 500, 500, 1, 0, 5, 0 |
| `aerotec1` | Reiver | 120,000 | 1, 20000, 500, 500, 1, 0, 5, 0 |
| `aerotec2` | Slayer | 90,000 | 1, 2000, 500, 500, 1, 0, 5, 0 |
| `aerotec3` | Thrush | 60,000 | 2, 2000, 500, 500, 2, 0, 5, 0 |
| `aerotec4` | Chippewa | 100,000 | 1, 2000, 500, 500, 1, 0, 5, 0 |
| `aerotec5` | Stingray | 60,000 | 3, 2000, 500, 500, 1, 0, 5, 0 |
| `aerotec6` | Shilone | 75,000 | 1, 2000, 500, 500, 1, 0, 5, 0 |
| `aerotec7` | Sholagar | 90,000 | 1, 2000, 500, 500, 1, 0, 5, 0 |
| `aerotec8` | Stuka | 50,000 | 1, 2000, 500, 500, 1, 0, 5, 0 |
| `aerotec9` | Stuka | 100,000 | 1, 2000, 500, 500, 1, 0, 5, 0 |

**Every one of the ten carries the configuration `aro00std`.** The fighter
types are only in the text. The archive also holds `stu00std`, `rie00std`,
`sla00std`, `chi00std`, `sti00std`, `shi00std` and `sho00std`, and all seven
are byte for byte the same as `aro00std`: 50 tons, movement 10, one medium
laser, two LRM 10s and four tons of ammunition.

Hiring costs nothing. The salary joins every settlement's expenses
(`0x1001B6A0`) whether he flew or not. One may be hired; the refusal at the
second says the dropship can transport only one Aerotech.

### Assigning him

The duty screen has an `Aerotech:` row (drawn at `0x10024200` and
`0x1002426A`). Clicking it flips the record's `+0x2C` between assigned and not
(`0x1002439F`). The row is hidden, and the flag cleared, where the mission's
starmate limit is under 3.

**The limit is authored per mission.** `0x100229FA` opens the scene's `brf2`
resource, takes its `SDSC` chunk (tag index `0x46`) and copies the chunk's
`+0x14` to career `+0x2E5F`; a scene without that resource gets 4. This is the
only reader of `SDSC` found. The count tested against it (`0x1002504D`) is the
wingmen plus an assigned aerotech.

**Over the limit** (`0x1002330D`, as the duty screen opens): the aerotech is
unassigned, and if that is not enough, **every** wingman's Mech is, not only the
ones too many; nothing is said. While the lance is still over it, or is put over
it again, each way on to the mission is refused with *You can assign only %d
starmates for this mission* (`0x100236DE`, `0x10025ABD`, `0x10025B74`,
`0x1005AC14`). The count itself also refuses a third wingman on any map, *You may
assign a max of 2 starmates!* (`0x100250C1`). None of it asks which mode the
shell is in, so the linear career is held to it too.

| Limit | Scenes | Which |
| ---: | ---: | --- |
| 0 | 14 | mcc4, out1, out2, out3, sig2, sig3, sig4, sol1 to sol6, spa3 |
| 1 | 15 | big1, buz1, dom1, dou1, dow2, iva5, med1, mou1, myb1, rec1, rec2, rev1, rog1, sur1, wou1 |
| 3 | 38 | bet1 to bet5, gra1 to gra5, iva1 to iva4, lut1 to lut6, mcc1, mcc2, mcc3, mcc5, mcc6, mcc7, sig1, spa1, spa2, tra1 to tra4, wol1 to wol5 |
| none authored, so 4 | 41 | out4 and the 40 `mis` scenes |

The table covers all 108 scenes. A generated contract has no `brf2` either.

### The launch file, and the fault in it

`0x10024A97` (8-bit `0x1001AE30`) fills the launch roster:

1. the player takes place 0 and each crewed wingman the next, up to place 2;
2. an assigned aerotech takes the next place, tested only against 4. His
   configuration is loaded, renamed `aro00MER`, and written to the `mek`
   folder, as a wingman's Mech is.

The writer `0x10052829` (8-bit `0x1003D500`) then walks **places 0, 1 and 2
only** (`cmp ..., 3` at `0x10052881`; 8-bit at `0x1003D5D8`) and the roster's
own count stops at 3 (`0x100746DF`). So:

| Wingmen | The aerotech's place | In `userstar.bwd` |
| ---: | ---: | --- |
| 0 | 1 | yes |
| 1 | 2 | yes |
| 2 | 3 | **no** |

Nothing tells the player. The limit of 3 and the row's own condition say that
two wingmen and an aerotech were meant to fly together.

Two smaller faults sit in the same path, in both builds:

- **The type is lost.** The spawn builder `0x10052540` finds the chassis by the
  first three letters of the configuration. All eight fighters share the key
  `aro` in its table, so the first, `stuka`, always wins.
- **His own attributes are lost.** The builder has an arm that copies the
  aerotech's block (`0x10052740`), selected by its eighth argument, and both
  of its callers pass `-1`. The writer looks for a crew member whose Mech
  has the same configuration name, finds none, and leaves the last match
  standing, so the fighter flies on the previous lance member's block.

**What this project does with the limit on the lance** is
[ADR 0330](../decisions/0330-a-mission-takes-the-lancemates-its-briefing-allows.md):
`mercs_campaign::lance_limit`.

## In the mission

### Where he is seated

`userstar` is included by 104 of the 108 scenes. The other four (mcc4, out3,
sig2, sig4) bring their own player roster, so no career unit reaches them.

`STUKA` is raw class 2. The spawn handler's leader branch (`0x100734E6` to
`0x10073566`) takes a class 2 or 8 actor in the player's group, gives it
**formation slot 4** and sets the group's leader flag. No shipped roster
reaches that branch, but the shell's file does. Slot 4 was authored for him:
all ten standard formations (`formatns`: star, wedge, both echelons, both
lines, V, ring, closed line, diamond) put it at `(0, -200000)`, **2 km straight
behind the anchor**, while their other slots lie within 500 m. The player's
group uses `star` in 106 scenes, `tight` in one and `sline` in one.

He is a member of the player's group in every other way: player-aligned,
holding fire until ordered, following the player on the group's first record.

### His height

A class 2 actor's height is replaced every update by its chassis's first
`MGEO` value ([non-Mech movement classes](non-mech-movement-classes.md)). It is
4,500, 45 m, for all eight fighters, **from the map's zero**. The player's
start is higher than that in eight of the 38 scenes that allow him:

| Scene | Ground at the player's start |
| --- | ---: |
| mcc3 | 48 m |
| lut3, lut6 | 108 m |
| lut4 | 114 m |
| gra4 | 240 m |
| iva3 | 270 m |
| spa1, spa2 | 1,998 m |

Two scenes that do not allow him are the same: iva5 (270 m) and buz1 (1,860 m
in the archive). In the other 30 the start is low enough. Higher ground
elsewhere on those maps was not surveyed, and several have some: actors of
gra2 start at 236 m and of sig1 at 306 m.

### The two keys

| Action | Id | Key | Handler | What it does |
| --- | ---: | --- | --- | --- |
| `AEROTECHSTRIKE` | 35 | `ALT+X` | `0x10007DEA` (8-bit `0x10004FC0`) | order 2, attack the player's target, to point 4 |
| `AEROTECHSTRIKE_JOIN` | 36 | `ALT+C` | `0x10007E09` (8-bit `0x10004FE0`) | order 5, join formation, to point 4 |

Both do nothing in a network game, and nothing unless slot 4 is filled by an
actor not in state 12 (`0x10007820`, which exempts point 4 from its test
against the group's size). A strike with no target selected is also dropped.
From there they are ordinary lance orders through
[the Command Computer's path](command-computer.md#what-an-order-actually-does).
`DEFLT` declares states 2 and 5, so he accepts both.

The menu's *Command Point 5* row addresses the same slot. It offers all six
orders, and the walk refuses four of them for slot 4. A force-wide order
refuses him always. The latch that then refuses every later actor is harmless
in practice: he is the last record of `userstar`, so nobody follows him.

**He has a voice.** Point 4 opens on clip set 32. Six of that set's eight
lines name sound 236 and its kill line names 216, and those are the
archive's `aerotch1` and `aerotch2`.

### How long he stays, and what he costs

No timer, fuel or withdrawal rule was found: every reference to the group's
leader flag and every test of slot 4 is accounted for above or in the
documents linked here. He stays until he is destroyed or the mission ends.

The simulation writes his damage back to `mek\aro00MER.mek` with the lance's
(`0x100598B1`, which has no class test). The debrief (`0x1001DB52`) loads that
file, and if the head or centre torso is gone it reports that the pilot died
in battle losing an aerotech and marks him. The cleanup (`0x1001CCBD`) deletes
the file and frees a marked record. A surviving fighter's damage goes with the
file, so he is whole for the next mission at no cost.

**One hazard after his death.** The record change `0x1000BA52` reads the group's
members into a local array. The filler (`0x1000BF8B`) writes entry 4 only while
the leader is alive; the reader tests the leader flag, which is never cleared,
and then uses entry 4. After he dies, the next record change of the player's
group uses whatever the stack held. What follows from that was not watched.
This was read in the 16-bit build only.

### Does it work?

| Situation | Result |
| --- | --- |
| limit 0 or 1 (29 scenes) | cannot be assigned |
| the four own-roster scenes, all of limit 0 | never reached |
| limit 3 with two wingmen | assigned, never written, absent |
| limit 3 with none or one, ground under 45 m | flies, follows, takes both keys |
| the same, on the eight high scenes above | flies in or under the ground |

## This project

Under Enhanced from `RULE` 149 ([ADR 0321](../decisions/0321-a-hired-aerotech-flies-with-the-lance.md)) and Classic
from 150 ([ADR 0322](../decisions/0322-the-hired-fighter-answers-craft-and-flies-in-classic.md)), single player. A
recording from before its preset had him, and co-op, fly without him.

| Step | Where |
| --- | --- |
| Offer, hire, release, assign, save | `mercs-campaign`: `personnel.rs`, `progression.rs`, `save.rs` |
| The mission's starmate limit | `mercs_formats::starmates`, through `ResourceSource::starmate_limit` |
| Who flies, and the salary of a mission that bars him | `mercs_campaign::hired_aerotech` |
| What the roster and the briefing say | `Shell::aerotech_line` (`shell/roster.rs`) |
| The launch | `Launch::aerotech`, set by `Shell::launch_from`; the launch codec's version 4 |
| The seat | `seat_aerotech` (`mercs-session/src/launch.rs`), `JoiningFormation::seat_leader` |
| His height and his circle | `mercs_sim::hired_fighter` |
| Staying with the player until he is sent | `MissionRuntime::keep_hired_fighter_on_the_player` |
| Answering an aircraft or a DropShip after him (Enhanced, `RULE` 150) | `hired_fighter::Defence`, `MissionRuntime::step_hired_defence` |
| Getting away from anything else that shoots at him, unless he was sent (Enhanced, `RULE` 150) | `mercs_sim::hired_evasion`, `MissionRuntime::step_hired_evasion` |
| Each pilot in his own fighter (`RULE` 150) | `hired_aerotech::seat` names it, `seat_aerotech` builds on its chassis; its nozzles in `engine_fx::MODELS` (client) |
| Orders | `command_computer::leader_takes`: attack and join, addressed alone |
| The keys | `Alt+X`, `Alt+C`; *Aerotech strike* and *Aerotech recall* on the Controls page |
| The menu, the radial and the touch screen | *Aerotech* where the original has *Command Point 5*; `ORDERS`, `AERO` |
| Voice | set 32, `lance_voices.rs` |
| Loss | `MissionReturn::aerotech_lost`, then the cleanup's own removal flag |

**He is never an entry of `Launch::lance`.** The client and the co-op return both
find a mate's record as `lance[formation_slot - 1]`, so slot 4 would read
entry 3.

**Shot at, he climbs to 395 m over the ground and keeps his distance**, up to 800 m from the player, weaving, until
nothing has shot at him for five seconds; then he comes back. Unsent over four armed minutes on each of the 38 scenes he
is shot down on five in a Stuka, on six in a Reiver and on one in a Thrush; before he got away it was seven
([ADR 0322](../decisions/0322-the-hired-fighter-answers-craft-and-flies-in-classic.md)). Sent by the player he stays at
the target, and is lost on all seven.

**The hazard after his death does not arise**: the group's orders walk the
living actors of the group, and nothing keeps a leader's place.

**He flies the fighter his record names**, not the Stuka the original gives all ten: its box, its height, its muzzles,
its parts, its engine flames (Enhanced) and its name on the HUD. The configuration is the same bytes for every pilot, so
the weapons, the armour and the speed are the same in all eight, and so is his collision radius, 15.5 m, where the
Thrush's and the Sholagar's chassis author 40. A shot strikes the part of him it meets, and he comes apart in his own
pieces; until then his hits were spread over his sections by a draw.

**The mission scripts do not count him.** 282 records of other groups name the
`userstar` roster in a destroy order, and five in other kinds (dom1, iva2, iva4,
out2). This project binds those records to the player alone, the lance as well as
the aerotech being spawned after the roster is bound, so no record waits on him.
The original registers each of the shell's actors: a destroy order there asks for
every bound target, so a fighter still flying keeps an enemy's from succeeding.
The player's own group never names the roster in a protect record.

Flown over two idle minutes on each of the 38 scenes that let him come, with him and without: no record is bound to
him, and none of the player's fails because of him. 36 scenes end the two minutes with the same statuses. On `mcc2scn1`
the two scouts of group 1 turn on him and do not reach the marker that raises the alarm at the 51st second, with any
number of wingmen, so the player's hidden record 1 stays open; on `wol4scn1` record 2, a destroy, comes 45 seconds
later. Both are enemies fighting him as they do a lancemate. dom1 and out2 bar him, so their records do not meet him.

**A rule that names the leader's selector** (`0x2201`) used to send the second of two wingmen, back from a kill, to
whoever stood in world slot 1. `RULE` 151 sends him to the player
([AI transition rules](ai-transition-rules.md#the-leaders-selector)). The hired fighter never took that way.

What a later build could add: loadouts that differ, a time on station, repair
costs, and co-op.

## What this corrected

Four documents said otherwise until 2026-12-23, and now agree:

- [Campaign personnel](campaign-personnel.md) said family B is not consulted by
  the launch and does not deploy. It deploys through the launch roster, and the
  spawn builder has an arm for it that no caller selects. Family B is the
  aerotech pilots.
- [Lancemate voices](lancemate-voices.md) called set 32 a duplicate whose clips
  were never recorded. It is the aerotech's.
- [The Command Computer](command-computer.md) said a campaign lance with an
  aerotech would reach the latched refusal. It would, with nobody after him.
- [The environment records](../formats/bwd-environment-records.md) reported
  no reader for `SDSC`. The shell reads its starmate limit.

## Not established

- Whether the original behaves in play as read here. The one-wingman case is
  the test to fly.
- What the stack read after his death does.
- Where in the 30 low scenes the ground rises above 45 m.

## Related specifications

- [Campaign personnel](campaign-personnel.md)
- [The Command Computer](command-computer.md)
- [Group placement and formations](group-placement-and-formations.md)
- [Non-Mech movement classes](non-mech-movement-classes.md)
- [Company deployment](campaign-deployment.md)
