# How a mission stops

Status: the two latches, the player-only pass that sets one of them, the
sequencer's two timers and both banners confirmed; the fade, the viewpoint
walk and the network arms read and not built

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- The player-only frame pass: `0x100158D6`
- Its method, and the only writer of the death latch: `0x1003B7DD`
- The end-of-mission sequencer: `0x10026391`
- The objective latch's writer: `0x10042414`, in the group loop `0x100421E6`
- The ejection and self-destruct entry: `0x10037FD6`
- The view-mode setter: `0x10023385`
- Evidence type: `static`, independently written Rust tests

Addresses apply only to the exact module hash above.

## Winning a mission and stopping one are two machines

[`mission-objective-predicates.md`](mission-objective-predicates.md) has the
first: the group loop evaluates each star's objectives, writes the star's
status byte `+0x38`, and on the pass where the **player's** group is no longer
running latches `[0x100A70B0]` — `0x100423EE`–`0x10042428`, gated on the group
index equalling `[0x10090698]`.

Nothing in that machine has any opinion about the player's own Mech. A player
whose Timber Wolf is a wreck has objectives that stay pending for the rest of
the mission, and before this document there was nothing else to read: the
result block would never be written and the simulation would keep integrating a
corpse.

The second machine is a **separate latch**, `[0x100AD360]`, written by a pass
that runs for the local player and for nobody else.

## The pass runs for the local player, structurally

`0x1008F400` is a per-class table of `0x20`-byte records — a class id and seven
method pointers, for the eight actor classes. The spawn path copies the methods
into the actor record (`0x10071E3C` onward), and **two of the seven are copied
only for the player**:

```text
0x10071EAF   if actor_index == [0x100AEA48]:
0x10071ED9       actor[+0x34] = row[+0x14]      /* 0x1003B7DD */
0x10071EEB       actor[+0x38] = row[+0x18]      /* 0x1003BB66 */
0x10071EF6   else:
                 actor[+0x34] = 0;  actor[+0x38] = 0
```

`0x100158D6` is the frame pass over `+0x34`. It does not iterate: it reads the
actor at `[0x100AEA48]` directly, skips a null method, and calls it with that
actor's Mech (`+0x20`). Its sibling `0x1001591A` does the same for `+0x38`.

That the pass is player-only is not a guard inside the method — the method has
none. Its arms end the mission with no test of whose Mech they are looking at,
so an AI death reaching it would end every mission on its first casualty.

## The pass's arms

`0x1003B7DD` switches on the Mech's lifecycle word `+0xDD4`. Arms `2`
(running), `4` (destroyed) and `5` (ejected) are the ones that do anything.

### `5`, ejected — five seconds, then the end

```text
0x1003B81D   if [0x100AD37C] == 0:
0x1003B826       mech[+0xDBC] = now + 0x389
0x1003B839       [0x100AD37C] += 1
0x1003B84A   else if now < mech[+0xDBC]:
0x1003B85B       0x10023385(4)                 /* the view mode */
0x1003B867   else:
                 [0x100AD360] = 1
```

`0x389` is 905 ticks — **five seconds** exactly at 181 ticks a second. It is
the only pause in the chain. `[0x100AD37C]` is the one-shot that arms the
deadline; it lives in the uninitialised tail of `.data`, opens at zero, and is
not reset by the mission load that clears the other two latches (`0x10052057`,
`0x10052061`).

### `4`, destroyed — at once

```text
0x1003B876   if [0x100AD378] == 0:
0x1003B87F       [0x100AD378] = 1
0x1003B889       0x1003285C()                  /* 0x1006B46F(0x10, 0x16A, 1) */
0x1003B88E       [0x100AD360] = 1
0x1003B898       0x10023385(1)
```

No hold at all: a pilot who rode the Mech down ends the mission on the frame
the wreck is seen. `0x1003285C` is a palette dip to slot 16 and back over
362 ticks, `BLACK` (the 8-bit build's `0x100246E0` fades to slot 17,
`ZAPPED`, red), and nothing else; corrected 2026-10-02, this had called it
force feedback ([damage-resolution.md](damage-resolution.md), *What the
player sees of a blow*).

**Once the latch is set the view mode is no longer the caller's**: `0x10023385`
tests `[0x100AD360]` at its head and, when it is set, substitutes
`[0x1009030C]` — defaulting to `1` — for whatever was asked. **But only when
something asks** (corrected 2026-10-01): after an ejection the arm above
makes no more calls, nor does anything else each frame, so the camera
**stays in mode 4**, restarting its climb at the latch and at each viewpoint
walk; see [external-camera.md](external-camera.md), *Mode 4: the ejection*.

## Which of `4` and `5` a dead player gets

`5` is **ejected**, not a second destroyed state, and this document's first
reading of it was wrong on that point.

| Written at | When | Then |
| --- | --- | --- |
| `0x10038018` | the eject action `0x100271B8` → `0x10037FD6(mech, 1)` | `MECBEJXX` (214), then full-unit destruction |
| `0x10037168` | an **ammunition explosion**, with `[0x10099FB4]` set | full-unit destruction |
| `0x10036417` | every other victim, in the destruction handler | — |

The destruction handler is the arbiter. `0x100363FB` overwrites `+0xDD4` with
`4` for every victim **except** a local player already at `5`, which it leaves
alone (`0x1003640C`: `obj[0][+4] == [0x100AEA48]`), and only outside a network
game (`0x100A6C3C`). So the ejection wins, and only for the player.

`[0x10099FB4]` is the **auto-eject** option: `1` in the image's static data
(8-bit `[0x10078C04]`, also `1`), and no file loads it. Two things write it:
the `TOGGLE_AUTOEJECT` key (action `0x53`; `0x100271FA`/`0x1002722D`, behind
the player's power bit `+0x14 & 0x2000`) and the in-mission options menu's
*Auto Eject* item (same id), whose getter and setter are `0x1006A0C5` and
`0x1006A20D` (8-bit `0x1004E7F3`, `0x1004E920`). An earlier reading of those
two as "saved with the configuration" was wrong. The DLL is loaded fresh for
every mission (project notes, *The host*), so the option is back on at each mission's start
and a toggle lasts only that mission. In a single-player game
the ammunition arm takes every victim and not only the player (`0x1003715C`
skips it for a non-player only in a network game).

**Every bin that explodes ejects**: the arm runs whether the section survives
or not (`0x10037016` jumps straight to it when the structure stays at zero or
above) and with or without CASE, which skips only the transfer. So a Mech that
would have survived the explosion is destroyed, as an ejection. The
override's cook-off (`0x10035915`, [heat.md](heat.md)) goes through the same
arm and ejects too. The sweep of a section destroyed outright passes `1` and
never explodes its bins.

**A hostile atmosphere refuses an ejection.** `0x1003800C` tests
`[0x100A6BC4]`; when it is set the pilot is told *Atmosphere hostile : ejection
aborted* (computer line 32) and the Mech is destroyed with them in it.

### The pilot's status is written once

Read 2026-10-02 in both builds; the 8-bit build's addresses are in brackets.
The career handoff's status byte `+0x1D`
([campaign-mission-result.md](campaign-mission-result.md)) has three writes,
`0x100360E7`, `0x10036119` and `0x1003613E` [`0x10027755`, `0x1002777D`,
`0x1002779C`]. All three are in the destruction handler, after its guard:
the handler returns at once when the victim's `+0x14` already carries bit `2`
or `4` (`0x10035F3A`–`0x10035F5A` [`0x10027684`]), and its first entry sets
those bits (`0x100363C9` [`0x10027913`]). So the status is written on the
first entry only:

| Lifecycle on entry | Atmosphere | Status | Line |
| --- | --- | --- | --- |
| `5` | breathable | `2`, ejected | 12, *Ejecting* |
| `5` | hostile | `4`, dead, and the lifecycle becomes `4` | 32, *Ejection aborted* |
| anything else | — | `4`, dead | — |

Apart from these, the byte is set to `1` at mission start (`0x1004722D`
[`0x10033D21`]) and cleared with the block (`0x10010D6C`).

**A wreck can still flip its lifecycle to `5`, but not the status.** A Mech at
lifecycle `4` still takes splash and criticals: the splash sweep doubles its
damage and skips only a wreck that has come apart, the dispatcher
`0x10037B59` [`0x10028890`] tests the lifecycle only to decide whether the
screen flashes, and the critical handler has no guard on entry. The ammunition
arm then writes `5` over the `4` with no test (`0x10037143`–`0x1003717A`
[`0x10028249`–`0x1002827A`]). The handler it calls returns at the guard, so
the pilot stays dead. Nothing that matters reads the `5` afterwards: case 5
of the per-Mech switch is the empty tail, and the end latch is already set.

**A bin that takes the centre torso records a death**, auto-eject or not.
The section's own chain reaches the handler first (`0x10036A81`), at
lifecycle `2`, so the later `5` is dropped at the guard. A side torso's bin
only subtracts its overflow from the centre torso (`0x10037110`) and records
an ejection.

**Flee to Windows records a death.** `0x1001F994` ("Confirm your cowardice",
*Accept*) calls the eject action with `0`, a self-destruct. *Abort mission*
(`0x1001F870`) does not.

This project lights a death at the next settle rather than inside the
section's chain. `MissionRuntime::record_pilot_fate` therefore records the
status the first time `light_death` sees the Mech destroyed. The ammunition
arm also records it before flipping the lifecycle of a Mech that is already
destroyed. `player_ejected()` answers from that record, so the career
handoff, the failure box and the death's dip all follow it. Until
2026-10-02 the handoff read the lifecycle at mission end. A dead Mech whose
own fire cooked off a bin a second or two later, after a head kill or the
campaign self-test's staged death, then played the ejection's movie and
skipped the death's dip.

## The self-destruct

The command block's `SELF_DESTRUCT` byte `+0x44`
([player-command-block.md](player-command-block.md)) does not destroy the Mech
where it is read:

```text
0x1003A593   if mech[+0x4C][+0x44]:
0x1003A5A0       mech[+0xDBC] = now + 0x16A     /* two seconds */
0x1003A5B1       mech[+0xDD4] = 7
...
0x1003B425   case 7:  if now > mech[+0xDBC]:  0x10037FD6(mech, 0)
```

`0x10037FD6` with a zero second argument is the arm that does **not** eject: it
posts *Self-destruct sequence initiated* (computer line 4) to the local player
and runs the destruction handler, so the wreck settles at `4` and the mission
ends at once. State `7` therefore never survives its own two seconds.

## The sequencer

`0x10026391`, once a frame, gated on `[0x100AEA90]` being clear.

```text
0x100263AE   if [0x100A7088] and now > [0x100A7088]:  0x100105C5(1)   /* cut the voice */
0x100263CF   if [0x100A7084] or [0x100A7098]:  goto the tail
0x100263E9   if [0x100A70B0] or [0x100A6BF8]:                          /* objectives, or an abort */
0x100263FB       [0x100A70B4] = 0
0x10026405       [0x100A7098] = 1
0x1002641B       [0x100A7088] = now + 0x108
0x1002642D       [0x100A7084] = now + 0x16A
0x10026441       0x10042D4E("Exiting Mission Area...", 1, 0x1536, 0x64)
0x1002644E   else if [0x100AD360]:                                     /* the player is gone */
0x10026469       0x1002351E(0, 1);  0x1001F733(0, 0)           /* the view to the player; light amplification off */
0x10026491       [0x100A7088] = now + 0x108
0x1002649F       [0x100A7098] = 1                                      /* single-player */
0x100264B5       [0x100A7084] = now + 0x16A
0x100264C9       0x10042D4E("Exiting Mission Area...", 1, 0x1536, 0x64)
0x100264D3       /* networked instead: [0x100A7084] = now + 0x43E */
0x100264EA   tail: if [0x100A7084] > 0 and now > [0x100A7084]:
0x10026508       [0x100A7098] = 1
0x10026552       [0x100A7084] = -1
0x1002656A       0x10042D4E("Press SPACEBAR to advance viewpoint, or CTRL-Q to exit.",
                            1, 0x58610, 0x64)
0x10026572       [0x100A70B4] = 1;  [0x100A6E4C] = 1
```

The two timers, in ticks and in seconds at 181 a second:

| Global | Ticks | Seconds | What |
| --- | ---: | ---: | --- |
| `[0x100A7088]` | `0x108` | 1.46 | the computer's voice queue is flushed |
| `[0x100A7084]` | `0x16A` | 2.00 | the mission is over |
| `[0x100A7084]`, networked | `0x43E` | 6.00 | as above |

**`[0x100A7088]` is not a banner timer**, which is what it was first read as:
`0x100263BB` spends it on `0x100105C5(1)`, the *voice queue's* own advance
(`[0x100A65B0]`). So what it does is cut Betty off about a second and a half
into the ending rather than let a ten-second line run over the debrief. The
banner itself is posted for thirty seconds and stays up.

**Both entries take the same two timers**; they differ in what else they do —
the player's-death arm resets the camera and switches the light
amplification off (first read as a fade) — and not in when the mission stops.
The banner is the same string at two addresses, `0x100904CC` and `0x100904E4`.

`[0x100A70B4]` is the ending's phase, read by the presentation at `0x10068F2E`,
`0x10068FA2`, `0x10069052` and `0x10069098`: `0` while exiting, `1` at the
viewpoint hold, `2` when `[0x100AEA44][+8]` is nonzero, `3` from `0x100472CE`.

## The two keys the viewpoint banner offers

`[0x100A6E4C]`, set beside the viewpoint line at `0x1002657C`, opens a third
key handler at `0x10026745`. It accepts exactly three codes and only while
that flag is set. **The codes are action numbers**, the byte each
`GAMEKEY.MAP` name resolves to through the table at `0x10095148` — corrected
2026-09-18; the table here first put the banner's *SPACEBAR* on `0x4A`:

| Code | Action | What it does |
| ---: | --- | --- |
| `0x4A`, 74 | `MAIN_MENU`, *Esc* | `0x1003BF5A(4)`: requests menu 4 — `0x1009C210[4]`, the **MAIN MENU** with *Abort Mission* — which opens when no other menu is up |
| `0x67`, 103 | the banner's *SPACEBAR* (no name in the table) | `0x1002351E(1, 0)`: **the viewpoint walk**, the next actor in the table as the camera's subject; see [hud.md](hud.md), *Element 20* |
| `0x71`, 113 | `EXIT_SIM`, the banner's *CTRL-Q* | `[0x100AEA38] = 1`, `[0x100AEA3C] = 0x29A`: the pair the module's own loop reads at `0x100474DE` as *quit the simulation* |

`0x1002351E(advance, reset)` is not a fade: with `reset` it sets the tracked
actor `[0x100A6E54]` to the player, with `advance` it adds one, wrapping over
the actor count `[0x100A6634]`; it takes the actor as the camera's subject
`[0x100A6E50]`, steps again past one whose flags carry `0x4800`, and sets the
last frame's mode `[0x10090300]` to −1 so the view is set up anew (the mode
itself is `[0x100A6E40]`; see [external-camera.md](external-camera.md)). The
death arm's `0x1002351E(0, 1)` at `0x10026469` resets the view to the
player; beside it `0x1001F733(0, 0)` switches the light amplification off.

So the banner is literal: one key advances the camera over what is left of the
mission, the other ends the process and hands back to the campaign shell; and
*Esc* opens the main menu, as it does in flight.

## An end that never comes

The objective latch is set only when every mandatory record of the player's
group holds status 5, so a mission that "does not end" is a mandatory record
that never succeeds, or a control that never grants it. `MERCS_MISSION_TRACE`
(a runlog lever) names it on a replay: the star's table, then every mandatory
record still holding the end, its targets and their distance; since wave 5's
G13 it also names every computer line spoken and every AI actor whose
dormant bit clears.

Four causes have been found in shipped missions:

- **A mandatory record shown only through an optional one** (mcc1scn1's
  "Rendezvous with Rebel Mech at Nav Beta"): both builds hold the end on it
  too; the table is repaired, `RULE` version 52, ADR 0078.
- **A record that bound nothing** (spa3scn1, bet3scn1): the shown objective
  the end waits on ("Destroy all enemy Mechs", a reach of a marker high
  above and off the map, which no pilot reaches) is granted by a control
  once every "destroy" record of the player's group has succeeded, and one
  of those names a resource the scene includes but which places no actor
  and registers nothing (`spa3ens2`, `bet3ens3`: `REV` and `DTBL` chunks
  alone, no spawn). Both
  builds complete a record that bound nothing on its first evaluation (see
  [mission-objective-predicates.md](mission-objective-predicates.md)), so
  both missions end as the last hostile dies; this project kept it pending
  until `RULE` version 61 (ADR 0084), and spa3 ran on until its timer
  (group 5, 240 s) fired its scripted nuke and a control of the player's
  group failed the mission.
- **An order that waits for a DropShip that never arrives** (sig1scn1): the
  mission ends when one of two Clan stars is destroyed, each star is sent by
  its DropShip's reach of a drop zone, and a DropShip destroyed or left
  without engines reaches nothing. Both builds wait for good; under Enhanced
  the reach succeeds when the DropShip would have arrived (`RULE` 152, ADR
  0324, `mercs_sim::craft_arrivals`).
- **A self-dependent mandatory record granted by a control** (dow2scn1's two
  primaries, mou1scn1's "Defend HPG"): it never activates and needs no
  binding; the control grants it, as authored.

And one authored on purpose: **gra3scn1's deserter** (read 2026-10-23,
wave 5's G15, ADR 0094). A pilot who turns back toward Nav Alpha before
the ship is clear has "Clear the ship of Enemies" (group 0 record 1,
mandatory) hidden and "Destroy Draconis Support" shown, and the two
Draconis Mechs turn on him. On Nav Alpha with them alive the mission does
not end in either build: record 1 still holds it. With both destroyed it
ends at once, failed: record 12 fails record 1. Both endings are the
table's, and both builds and this project end them alike. The failure is
the betrayal the Dread Legion's offer (`gra3001S`, record 2's success
line) buys: the shell pays a failed gra3 `gra3cam1`'s `contract_award_b`,
4,000,000, twice its `award_a`, and shows `gra3dbff`, the bribe's
debrief; nothing in the table takes the offer at the DropShip itself
(ADR 0094, *gra3's betrayal*).

**This project closes that hole, in both presets** (since `RULE` version
68, a placeholder; wave 5's G15r, the owner's "Yes, fix the hole."; ADR
0094, *gra3's bribe taken at the DropShip*): record 10 waits on record 4
(the turn back) in place of the two Draconis deaths, so a deserter who
reaches Nav Alpha with them alive completes it beside record 5, and record
11 fails the group on that pass: MISSION FAILED, outcome code 3, the
bribe's debrief and award B, with record 10's rate. An appended record 20
fails record 10 once the ship is cleared, so a deserter who goes back and
clears it still wins at Nav Alpha, as both builds have it; destroying both
Draconis Mechs still fails it at once by record 12. A recording made
before version 68 replays with the table as authored, and
`MERCS_DEPENDENCY_REPAIRS=authored` keeps it so.

## What a flight says and shows at the end

Since 2026-10-23 (wave 5's G15, ADR 0094, a placeholder), on the step the
end is latched, the client writes the verdict to stdout and to the
flight's log (`MERCS_LOG`): `mission: ENDED at tick T (s), <why>; the
player's star (group G) <status>: MISSION SUCCESSFUL` (or `MISSION
FAILED`, `MISSION FAILED: OUT OF TIME`), then `mission: decided by ...`
(the failed mandatory record and the control that failed it, every
mandatory record succeeded, a control on the whole group, or the deadline;
for a dead or ejected player with the star still running, the records
still holding the end) and `mission: debrief: ...`, every shown record
with its status, as the result block carries it. `mission: over at tick
...` follows two seconds later, as before.

**On screen, in a direct launch only** (no shell to show the debrief; a
campaign flight hands the window back to the shell's debrief as the
original does): under the Enhanced HUD, which leaves the message bar off
the screen, a box at the frame's middle, under CRITICAL DAMAGE's place,
*MISSION SUCCESSFUL* in the HUD's green or *MISSION FAILED* in its red,
from the latch while the window stays; under Classic's HUD the bar's
*Exiting Mission Area...* line reads the verdict after it (*Exiting
Mission Area... Mission successful.*). Neither touches the runtime's bar
or the simulation. `MERCS_MISSION_VERDICT=off` shows nothing. The VR
HUD does not draw the box.

## What the shell is then told

**Nothing on this path writes an objective status.** The result writer
`0x100424DD` reads the player group's `+0x38` and widens it into the block's
outcome code ([campaign-mission-result.md](campaign-mission-result.md)), and a
mission that never finished still holds `0` there — one of the three codes both
of the shell's classifiers treat as a failure.

So a dead player fails the mission by **not having completed it**, and there is
no separate "you died" outcome code to look for. `0x1004761E` is where the
writer runs, in `SimWindowProc`'s teardown; `0x10047649` is the one thing that
changes the module's own return value, and it reads `[0x100A6BF8]` — the abort
— rather than the death latch.

## What this project builds

`mercs_sim::mission_end` is the two latches, the ejection hold and the
sequencer's two timers, as one value on `MissionRuntime::mission_end`.
`MissionRuntime::step_player_end` is the player-only pass, called from the step
beside the other player-only pass; the sequencer runs at the step's tail, after
the objective update that can latch it. `MissionRuntime::mission_over` is what
a caller reads, and the client's frame ends the session on it.

`crate::movement::power::EJECTED` and `SELF_DESTRUCTING` name `5` and `7`,
which that module recorded as untraced.

Two things are read here and not built:

- **The light amplification switched off** (`0x1001F733(0, 0)`, which this
  file first read as a fade; corrected 2026-10-01). The camera side of the
  death, `0x1002351E(0, 1)` and the mode it forces, is in
  [external-camera.md](external-camera.md), and built.

**The palette dip** on the destroyed arm (`0x1003285C`, above; not force
feedback) **is built** (2026-10-02): black over 362 ticks, mode 1, as the
camera leaves the cockpit for a destroyed Mech (`Client::leave_cockpit_due`,
at once in Classic and after the Enhanced HUD's 1.8 s hold, where it covers
the cut), never for an ejection, whose arm has none; refused while any fade
runs, as every mode-1 request is. `MERCS_SELFTEST_DESTROY=<seconds before
the run's end>` destroys the player in a self-test, and
`MERCS_PALETTE_TRACE=1` reports the dip. **The window keeps stepping until
it has played** (the owner, after flying it: the window stopped before the
dip could show): the mission still ends when the original's does, two
seconds after the latch, but the window stops only once the camera has left
the cockpit and the death's dip has run (`Client::death_still_playing`),
about 3.8 s after the death under the Enhanced HUD and the original's 2 s in
Classic; the wreck burns and the world goes on meanwhile.
- **The computer's voice queue**, which this project does not have: the clips
  go straight to the device, so the flush above takes the voice lines off the
  message bar instead.
- ~~**The viewpoint walk**, `0x4A`. `0x1003D153(4)` selects a view object~~
  **Corrected 2026-10-01**: the walk is `0x67`, `0x1002351E(1, 0)`, as the
  key table above has it, and it is built (`Client::advance_viewpoint`);
  `0x1003D153` is the Command Computer's panel lookup, and `(4)` opens the
  main menu, which is what `Esc` (`0x4A`) does here.

**`CTRL-Q` is built**: the client leaves on it, gated the way the module gates
it — only once `MissionRuntime::mission_over` is true. There is no shell to go
back to, so it is the same door `Escape` opens.

The banners themselves are **built**: `MissionEnd::step` answers with the line
to post and how long for, and the runtime puts it on the bar — see
[message-bar.md](message-bar.md), which was written for this and turned out to
close a gap four other documents were carrying.

And one thing is deliberately not modelled: the network arms, along with
everything else behind `[0x100A6C88]` and `[0x100A6C3C]`.
