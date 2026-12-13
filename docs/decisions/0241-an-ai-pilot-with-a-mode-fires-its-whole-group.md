# ADR 0241: An AI pilot whose record has a mode fires through the group trigger (both presets)

- Status: **Accepted**, 2026-12-07, **built, unflown**; `RULE` version 119 (one
  byte after 118's). **A recovery in both presets**: the original's AI
  presses the current group's trigger, and ours pressed the cursor's.
- **Amended 2026-12-08** (`RULE` version 129, Classic's column): the player's
  group keys, `;` and the promoted trigger sweep the group as the original's
  do. See the last section.
- The owner (checklist 3, `tra3scn1`, build `wr4-1-4600bbff`): "Ok this is
  working well. One odd detail though, Dead-Eye only engages the trucks with
  his pair of LRM15 missile racks. He never fires his medium lasers with this
  change for some reason, where as he used to use his medium lasers while
  destroying the trucks. Can we investigate why this might be and fix it
  also?" And of his pace from beside the road: "Good, but we need to fix
  whatever's preventing him from firing his lasers."

## Context: the cause, in two steps

**1. Seen in a probe** (lane d-lasers, `<lane-notes>\wr5-d-lasers.md`; its
tables in `<lane-scratch>\world-remake-5\d-lasers\`; both of his flights
replayed with every checkpoint matched). Dead-Eye's pilot record is 3, a
**mode** pilot, so `select_ai_weapon` sends him to `alpha_strike_weapons`
(`0x10005A23`). It marks every in-band, supplied slot into group 1 within the
pilot's heat tolerance and seats the cursor: the first ready guided slot;
else the cursor where it stands if it is in the group; else the group's first
selectable slot. Over 30 m both LRM 15s (band 30 to 630 m, recycle about
13 s) are in the group and the cursor sits on a launcher. **Our trigger fired
only the cursor's slot** (`mech.rs`: `input.fire && input.selected_weapon ==
Some(index)`), so his four ready medium lasers (band 0 to 270 m, recycle
0.5 s) never fired: 0 laser cycles, 7 and 7 LRM cycles in 87 s. Under 30 m
the launchers leave the band and the first laser is seated, which is the only
reason the old charge fired lasers (20 cycles, all from one slot, none past
30 m). RULE 116 keeps him at 33 m or more, so the lasers went quiet.

**2. Read in the original** (lane r-alpha, `wr5-r-alpha.md`; the
orchestrator's rerun; re-read by this lane over `0x1006BC57`-`0x1006C060`,
`0x10009D40`, `0x10005528`, `0x100057AC`, `0x1006CC81`, `0x1006D4F2`, and
the 8-bit `0x10003230`):

```text
0x10005531 / 0x100057AF   if ai+0x192 (the record's mode):  control[+0x27] = 1
                          else:                             control[+0x25] = 1
0x10009D40                the attack handler: +0x25 = 0, +0x27 = 0, then the dispatcher 0x10005370
0x1006BD79                if control[+0x27]:
                              if not (mech+0xE40 & 1):  mech+0xE40 |= 1;  0x1006D4F2(mech)
0x1006D4F2                saved = cursor;  0x1006CC81(mech, 0);  first = cursor
                          loop: if slot[cursor]+0x08 == 1: open its cycle
                                0x1006CC81(mech, 0)
                                until cursor == first            ; jne 0x1006D51E at 0x1006D5FF
                          cursor = saved
0x1006C021                no command set and the latch set: clear it;  0x1006CC81(mech, 0)
```

The opening is the four writes every path makes (state 2, the class's count
`+0x2C`, the accumulator, `0x10064F91`, the lock's latch for a guided class).
`0x1006CC81(mech, 0)` is the advance within the cursor's group: the next
slot that carries a weapon, is in the group, is not destroyed, is not the
slot it started from and whose record is selectable (`+0x08` bit 2); none,
and the cursor stays. **So a mode pilot's shot opens every ready weapon of
the group the alpha strike marked**, with no heat, range or ammunition test:
the marking budgeted them. The routine that marks group 1 is an alpha strike
in fact. The 8-bit build agrees: `0x10003258` writes `+0x27` for a mode pilot
and `0x10061570` is the same loop.

**Not a fault of RULE 116**: it took away the accident (closing inside 30 m)
that hid this one, in every mission with a mode pilot.

## Decision

`Rules::ai_group_fire` (`AiGroupFire::{Cursor, Group}`), **Group in both
columns**; byte 0 the cursor's slot, 1 the group. `mercs_sim::ai_group_fire`
(`visited`, the sweep's order by `MechState::advance_from`; `sweep`, the
cycles it opens through `weapons::open_cycle`); `MissionRuntime::ai_group_fire`
(default `Cursor`, so every harness and the soak are unchanged);
`MechState::{group_trigger, group_trigger_latched, group_sweeps}`.

**Who**: an AI actor for which `MissionRuntime::takes_the_alpha_strike` holds
(its pilot record's mode is not 0, and `ai_alpha_strike` leaves the routine
on: the predicate `select_ai_weapon` already used, now one function). The
runtime sets `mech.group_trigger` each AI tick. A pilot without a mode keeps
the cursor's trigger. The player's trigger and group keys are not this rule.

**What**: in the Mech's update, after the alpha strike's command and before
the slot loop, a group-trigger actor with its cursor on a slot: an update
with the fire flag clear clears the latch; the flag set with the latch clear
sets it and sweeps. Its cursor trigger (`+0x25`) is not pressed. **A press
for an AI is a fire tick after a tick without one** (the attack handler zeroes
the bytes every update, so every update it does not shoot on clears the
latch); a fire decision drawn on consecutive ticks sweeps once. The sweep
opens nothing that is not ready (recycling, firing, destroyed, a parked AMS)
and nothing outside the cursor's group; the cursor is untouched.

**Not reproduced**: the no-command branch's advance of the cursor on release
(`0x1006C021`). The alpha strike reseats the cursor in group 1 on every
decision, and the sweep covers the whole group from any member, so where in
the group the cursor sits is not observable in what fires.

`MERCS_AI_GROUP_FIRE=cursor` (or `off`, `one`) puts the cursor's trigger back
and makes a flight Custom. A recording made before 119 decodes the cursor's
trigger and replays as flown.

## Dead-Eye (`tra3scn1`, the session harness, the player standing)

`dead_eye_fires_his_lasers` (`crates/mercs-session/tests/path_keep_off.rs`),
the two trucks identified at the ticks of the owner's flight, firing cycles
counted by slot (a cycle is one weapon's shot of a press: one beam for a
laser, fifteen missiles for an LRM 15):

| | LRM 15 (slots 0, 1) | Medium lasers (slots 2 to 5) | Nearest live truck | Kills (s) | Last kill |
| --- | --- | --- | ---: | --- | ---: |
| Enhanced, RULE 119 | 1, 1 | 9, 9, 9, 9 | 66.9 m | 156.0, 158.6, 159.6, 161.1, 162.4, 163.6 | **163.6 s** |
| Classic, RULE 119 | 2, 2 | 12, 12, 12, 12 | 39.4 m | 155.8, 156.9, 157.9, 163.3, 164.3, 170.8 | **170.8 s** |
| Enhanced, the cursor's trigger (before) | 7, 7 | 0, 0, 0, 0 | 33.1 m | 167.7, 181.4, 195.8, 209.9, 224.2, 238.6 | 238.6 s |

- **The lasers fire**, all four slots, from the first press: the first laser
  cycle at 153.1 s, 1.7 s after he enters attack (151.4 s); 36 of the 36
  laser cycles under Enhanced, 48 of 48 under Classic, with every live truck
  30 m or more away. He hits from 66.9 to 193.2 m (Enhanced).
- **Distance**: never on a truck (0 s), never within 10 m of the road, no
  request for the unstick and no unstick; his nearest to a live truck 66.9 m
  (Enhanced), 39.4 m (Classic), against 33.1 m before.
- **Six kills, sooner**: the convoy dies in 12.2 s of attack under Enhanced
  (16.4 s Classic) where it took 87.1 s. The last kill moves from 238.6 s
  (233 s in his flight under 116, by the brief) to **163.6 s**: every press
  opens whichever of his six weapons are ready, and a laser (270 m reach) is
  ready again half a second later, where the press opened the launcher under
  the cursor or, while it recycled, nothing.
- **Heat**: peak 42.8 (Enhanced, 89 % of record 3's tolerance of 48) and
  38.6 (Classic, 80 %); no shutdown. Before, 7.7.
- **The September cure holds** (project notes
  item 5: he stood while a truck drove past, and after his first kill he
  followed himself and left the rest): `arm_0_requests_the_unstick_for_a_close_target`
  and `a_leader_told_to_follow_its_leader_goes_idle` pass (`mercs-sim`), and
  in all three flights he enters attack and destroys all six trucks one after
  another, in arm 0 throughout (where he goes next is not measured here).
- `dead_eye_keeps_off_the_convoy` (RULE 116's) passes with its charge
  control given the cursor's trigger too: under the group trigger he kills
  the convoy from range before the charge has a truck to run down.

### His flight

`<flight-runs>\fleet-e-tra3scn1-20261207-042208`, recorded at 117,
replayed by `--replay-check` on this branch's release client (8f0be631) with
`MERCS_AI_FIRE_TRACE=1`, which writes each firing cycle an AI weapon opens and
each static destroyed (`replays\` in `<lane-scratch>\world-remake-5\alpha\`):

- **As flown (117): every one of its 230 checkpoints matched.** Moved to 119
  with the cursor's trigger (`reflight119.py`, bytes 0 and 0: 118 unled, 119
  the cursor), the control: 230 of 230.
- **Moved to 119 with the group trigger** (bytes 0 and 1): it drifts at
  **147.0 s** (tick 26607), 146 checkpoints matched before, as it must.
  **Dead-Eye's first press under the rule is at tick 26422 (146.0 s), the
  same tick his first launcher fired as flown, and it opens both launchers
  and all four lasers.** Over the flight: lasers 10, 10, 10, 10 cycles,
  launchers 2 and 2 (as flown: lasers none, launchers 6 and 6).
- **The trucks' deaths**: under the rule 150.1, 151.1, 153.6, 158.4, 159.3,
  **160.2 s**; as flown 160.2, 161.0, 174.6, 188.6, 202.7, **216.6 s** (the
  statics' destruction, 2 to 12).
- **His Mech took 42 armour under the rule** from tick 29121 (161 s; none as
  flown), the first hit a shot's jolt and then a run of tenths. Inferred, not
  instrumented: Dead-Eye's last launcher salvo (tick 28948, at the last truck,
  `0x040c`) was in the air when his lasers killed the truck (tick 28990) and
  came down where the owner stood on his own inputs. A flown check, not a
  measured one.

## Who else it reaches

**A census of pilot records by scene** (`mode_pilots_by_scene`, every mission
scene as Enhanced assembles it) finds a mode pilot in **62 of the 108
scenes**, mostly record 4: far more than `ai-weapon-decisions.md`'s table of
five (whose `bet3scn1` row, records 0x2, 3x1, 4x1, also differs from the
census's 0x4, 3x2, 4x1). Every one of them changes under this rule wherever it
fires.

**The measure** (`who_the_group_trigger_reaches`): each of the 62 flown under
Enhanced (the rule) and Enhanced with the cursor's trigger (before), the
player standing; from the first firing cycle any AI actor opens, three
minutes (or until the player dies); the mode pilots' firing cycles a minute
by weapon, the player's armour and structure lost a minute, and the mode
pilots' heat. One sample each way.

- **Over all 62**: the mode pilots' cycles a minute go from 16.7 to **33.1**
  (twice as many), the player's damage a minute from 192 to **230** (+20 %).
- **In the 39 scenes where a mode pilot fires at all** (the 23 others, where
  none fires in those three minutes, run identically both ways, the player's
  damage to the point: `bet3`, `bet4`, `dow2`, `gra2`, `gra3`, `gra5`, `iva1`,
  `lut3`, `lut4`, `mcc2`, `mcc3`, `mcc4`, `med1`, `myb1`, `out1`, `rec1`,
  `sig1`, `sig2`, `tra1`, `tra2`, `tra3` with the trucks unidentified, `wol3`,
  `wol5`): the player's damage a minute, summed over the scenes, goes from
  11,935 to **16,249 (+36 %)**; up by more than a tenth in 20 scenes, down by
  more than a tenth in 5 (one fight each, which the rule re-runs). The
  largest: `iva5scn1` 403 to 1,149, `rec2scn1` 192 to 665, `gra1scn1` 310 to
  717, `gra4scn1` 726 to 1,236, `sol2scn1` 247 to 611, `sol3scn1` 130 to
  398, `wol4scn1` 64 to 218, `dom1scn1` 125 to 242, `out4scn1` 128 to 259.
- **What fires**: the weapons the cursor never reached, above all the
  lasers (medium lasers from 0 to 64.6 a minute on `sol2scn1`, 9.4 to 58.6
  on `rec2scn1`) and the small weapons beside a launcher or a cannon.
- **Heat**: the mode pilots run far hotter, commonly at or past their
  record's tolerance (`dou1scn1` 125 %, `out3scn1` 124 %, `wou1scn1` 115 %,
  `sol2scn1` 111 %). Inferred, not instrumented: the marking budgets the
  heat now plus one shot (`record+0x44`) of each weapon it marks, while a
  cycle of several projectiles adds that heat for each, and cycles already
  open add theirs after the budget was taken.
  **No mode pilot shut down in any of the 124 flights**, before or after.
  The tolerance is the AI's budget for choosing weapons, not the shutdown
  point.

So **these enemies hit harder**: twice the shots, and about a third more
damage to the player where they fight him. That is the original's rate, by
this reading; it was lost here since the alpha strike was reproduced
(2026-09-11).

| Scene | Mode pilots firing | Their cycles a minute | By weapon, a minute (changes of 0.5 or more) | Player's damage a minute | Mode pilots' peak heat, % of tolerance | Shut down |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| `bet1scn1` | 3 -> 3 | 19.3 -> 20.7 | AC5 8.3->5.7, LLAS 10.7->13.3, MLAS 0.0->1.0 | 0.0 -> 0.0 | 36 -> 98 | none |
| `bet2scn1` | 1 -> 1 | 4.7 -> 37.3 | MLAS 2.0->34.7 | 0.0 -> 0.0 | 4 -> 101 | none |
| `bet5scn1` | 8 -> 7 | 23.3 -> 53.7 | AC5 13.0->0.3, LLAS 2.0->6.7, MGun 1.0->11.7, MLAS 0.0->10.0, PPC 2.3->3.0, SLAS 0.0->7.3, SRM6 0.7->10.0 | 0.0 -> 0.0 | 14 -> 98 | none |
| `big1scn1` | 5 -> 5 | 32.0 -> 45.7 | AC10 2.3->1.0, MLAS 21.7->34.3, PPC 2.7->1.0, SLAS 0.0->2.0, SRM4 0.0->1.7 | 0.0 -> 0.0 | 20 -> 102 | none |
| `buz1scn1` | 4 -> 2 | 16.5 -> 46.1 | MLAS 0.0->29.6 | 444.5 -> 599.9 | 13 -> 17 | none |
| `dom1scn1` | 6 -> 7 | 35.6 -> 127.5 | LRM10 2.7->1.5, LRM15 6.4->2.1, MLAS 9.0->34.1, SRM4 0.5->2.1, cLBAC5 0.0->7.7, cLRM20 0.0->1.0, cLRM5 4.2->2.1, cMGun 0.0->1.0, cMPLAS 0.0->1.5, cSPLAS 0.0->4.1, cSRM4 0.0->1.0, cSRM6 0.5->3.1, cerLLAS 0.5->12.9, cerMLAS 4.8->21.2, cerSLAS 3.7->28.4 | 124.7 -> 242.3 | 24 -> 100 | none |
| `dou1scn1` | 2 -> 2 | 42.9 -> 85.6 | AC10 5.2->6.4, FLAMER 0.0->3.2, LLAS 24.1->12.8, MLAS 0.0->31.9, SLAS 13.6->31.3 | 275.7 -> 359.7 | 20 -> 125 | none |
| `gra1scn1` | 1 -> 1 | 6.5 -> 33.0 | LRM5 4.3->7.8, MLAS 2.2->21.3, SRM2 0.0->3.9 | 309.9 -> 716.9 | 5 -> 20 | none |
| `gra4scn1` | 2 -> 2 | 40.3 -> 131.4 | LRM5 5.3->6.4, MLAS 35.0->113.8, SRM2 0.0->6.4, SRM4 0.0->4.8 | 726.2 -> 1235.8 | 12 -> 101 | none |
| `iva3scn1` | 1 -> 1 | 17.2 -> 34.7 | MLAS 17.2->32.8, SRM4 0.0->1.9 | 438.4 -> 332.8 | 5 -> 101 | none |
| `iva5scn1` | 3 -> 1 | 29.8 -> 85.7 | LRM5 3.6->6.9, MLAS 19.9->48.0, PPC 6.3->24.0, SLAS 0.0->6.9 | 402.6 -> 1148.9 | 10 -> 43 | none |
| `lut1scn1` | 1 -> 1 | 7.5 -> 10.8 | cMPLAS 0.0->4.0, cSSRM6 4.5->2.7, cerSLAS 0.0->1.3 | 365.3 -> 203.9 | 24 -> 67 | none |
| `lut2scn1` | 1 -> 1 | 9.0 -> 8.7 | cLBAC5 0.0->3.3, cerLLAS 9.0->5.3 | 271.0 -> 288.9 | 76 -> 82 | none |
| `lut6scn1` | 4 -> 4 | 9.7 -> 14.0 | ArrowIV 2.7->2.0, PPC 2.7->4.7, cLBAC5 0.0->2.3, cerLLAS 3.7->4.7 | 0.0 -> 0.0 | 57 -> 79 | none |
| `mcc5scn1` | 1 -> 1 | 16.6 -> 25.1 | LLAS 16.6->13.7, MLAS 0.0->6.9, SLAS 0.0->4.6 | 257.2 -> 255.9 | 76 -> 98 | none |
| `mcc6scn1` | 5 -> 5 | 65.7 -> 14.0 | PPC 64.7->10.7, SRM4 0.0->2.3 | 0.0 -> 0.0 | 72 -> 63 | none |
| `mcc7scn1` | 3 -> 3 | 10.7 -> 31.3 | AC10 6.7->4.0, MGun 0.0->17.0, PPC 2.0->1.0, SLAS 0.0->3.3, SRM4 0.0->1.3, SRM6 2.0->4.7 | 0.0 -> 0.0 | 21 -> 18 | none |
| `mou1scn1` | 4 -> 1 | 16.1 -> 33.0 | AC10 5.1->0.0, LRM15 5.9->0.0, LRM5 5.1->7.1, MLAS 0.0->7.1, PPC 0.0->18.9 | 342.6 -> 659.7 | 18 -> 13 | none |
| `out2scn1` | 2 -> 2 | 15.6 -> 42.2 | LRM10 15.6->14.8, MLAS 0.0->27.4 | 415.6 -> 334.3 | 13 -> 17 | none |
| `out3scn1` | 4 -> 4 | 16.0 -> 52.3 | AC20 0.7->4.0, MLAS 9.0->31.0, SLAS 0.0->3.7, SRM6 0.0->1.0, cLPLAS 1.0->2.7, cLRM20 2.0->1.3, cMPLAS 0.0->2.7, cerPPC 1.0->2.0, cerSLAS 0.0->1.7 | 0.0 -> 0.0 | 55 -> 124 | none |
| `out4scn1` | 2 -> 2 | 78.3 -> 100.0 | cLBAC5 13.3->14.3, cMGun 15.0->8.6, cSRM6 0.0->7.9, cerLLAS 13.7->32.1 | 127.8 -> 259.0 | 80 -> 97 | none |
| `rec2scn1` | 2 -> 2 | 16.6 -> 75.3 | LRM5 3.6->5.9, MLAS 9.4->58.6, SRM2 0.0->5.0, SRM4 0.7->3.3 | 191.5 -> 665.1 | 6 -> 82 | none |
| `rev1scn1` | 1 -> 1 | 55.1 -> 55.1 | - | 349.7 -> 349.7 | 27 -> 27 | none |
| `rog1scn1` | 2 -> 2 | 16.5 -> 26.1 | PPC 11.0->14.9, SRM4 0.0->3.7, SRM6 5.5->7.5 | 406.9 -> 554.0 | 24 -> 64 | none |
| `sig3scn1` | 1 -> 1 | 1.5 -> 34.0 | LLAS 1.5->15.6, MLAS 0.0->18.4 | 365.9 -> 600.8 | 8 -> 78 | none |
| `sig4scn1` | 1 -> 1 | 2.7 -> 2.0 | cLBAC5 0.0->0.7, cerLLAS 2.3->1.0 | 0.0 -> 0.0 | 38 -> 33 | none |
| `sol1scn1` | 1 -> 1 | 14.4 -> 65.3 | PPC 14.4->45.0, SLAS 0.0->20.3 | 853.6 -> 593.0 | 10 -> 98 | none |
| `sol2scn1` | 3 -> 3 | 19.3 -> 131.4 | AC20 2.3->5.1, LLAS 3.7->24.2, LRM10 4.0->5.9, LRM20 2.0->2.9, MLAS 0.0->64.6, PPC 7.3->18.3, SRM4 0.0->7.3, SRM6 0.0->2.9 | 246.8 -> 611.4 | 23 -> 111 | none |
| `sol3scn1` | 3 -> 3 | 18.0 -> 98.3 | LLAS 0.0->8.4, LRM10 4.7->4.2, LRM20 1.0->2.1, MLAS 7.3->71.1, SRM4 0.0->2.1, SRM6 0.0->5.2 | 130.2 -> 398.2 | 13 -> 91 | none |
| `sol5scn1` | 1 -> 1 | 37.5 -> 72.3 | LRM5 4.0->7.4, MLAS 33.4->55.6, SRM2 0.0->9.3 | 554.6 -> 840.7 | 7 -> 42 | none |
| `sol6scn1` | 1 -> 1 | 15.9 -> 12.2 | AC10 15.9->12.2 | 915.2 -> 1168.0 | 3 -> 3 | none |
| `spa2scn1` | 1 -> 1 | 25.9 -> 71.9 | AC5 12.4->16.9, MLAS 13.6->55.0 | 483.8 -> 690.9 | 9 -> 99 | none |
| `spa3scn1` | 1 -> 1 | 3.9 -> 4.6 | SRM4 0.0->0.5, SRM6 0.0->0.5 | 559.6 -> 396.0 | 4 -> 20 | none |
| `sur1scn1` | 2 -> 2 | 34.5 -> 30.5 | MLAS 18.9->11.4, PPC 13.8->11.4, SRM4 0.0->5.7 | 435.3 -> 531.1 | 20 -> 19 | none |
| `tra4scn1` | 2 -> 2 | 2.7 -> 6.0 | MLAS 0.3->4.0, PPC 1.0->0.3 | 0.0 -> 0.0 | 16 -> 48 | none |
| `wol1scn1` | 1 -> 1 | 19.8 -> 69.3 | cLBAC5 0.0->24.8, cSPLAS 0.0->6.6, cSSRM4 5.0->6.6, cerLLAS 14.9->31.4 | 659.7 -> 601.1 | 33 -> 101 | none |
| `wol2scn1` | 2 -> 2 | 18.3 -> 42.4 | cLBAC5 2.8->17.1, cerLLAS 13.9->23.9 | 192.8 -> 228.7 | 93 -> 98 | none |
| `wol4scn1` | 1 -> 1 | 16.7 -> 48.6 | cSRM4 0.0->3.1, cSRM6 0.0->3.1, cerMLAS 16.7->42.4 | 63.8 -> 217.8 | 5 -> 96 | none |
| `wou1scn1` | 2 -> 2 | 11.4 -> 22.5 | cLPLAS 0.0->11.2 | 1024.0 -> 1164.5 | 42 -> 115 | none |

## Not measured

- **The slot loop's re-fire under a held command** (`0x1006C466`-`0x1006C4C5`,
  `0x1006C113`-`0x1006C196`): a cycle of a repeating class that ends while
  any of `+0x25`, `+0x27` to `+0x2A` is set recycles into state 3, and at the
  end of that recycle the **cursor's own slot** re-fires (as does any slot
  while a group byte is set). Our recycle takes the trigger as it then is,
  and a group-trigger actor's is clear between presses, so a repeating
  weapon under the cursor goes ready instead of firing again by itself.
  It touches the cursor's slot only, of a class that repeats; not measured.
- **The advance on release** (`0x1006C021`), above: argued unobservable,
  not instrumented.
- **The fight against a player who moves.** The measure holds the player
  still, so where an actor engages the player only once he comes to it, the
  player's damage reads 0 both ways; its figures are its own scenes' fights.
- **Recordings made under 119** do not exist yet; none of the eleven
  standard replays (rulesets 11 and 12) reaches this rule.
- The figures by scene are one sample each: the two fights part at the
  first sweep and every later draw differs.
- **The soak** (`lut4scn1`) runs the runtime's default, the cursor's
  trigger, as every harness does; under the rule `lut4scn1`'s five mode
  pilots fire nothing in the measured window either (all parked dead, as
  `ai-weapon-decisions.md` says).

## The player's group keys: a question for the owner

Not changed here; the owner decides. The same reading reaches the player's
side of the weapon update. **The original's group keys** (`+0x28` to `+0x2A`,
`0x1006BE13`, `0x1006BE6F`, `0x1006BECC`) select into the group
(`0x1006CFF2`) and call `0x1006D4F2`: **each press fires every ready weapon
of the group, whatever the group-fire toggle says**. `FIRE_WEAPON_GROUP`
(`+0x27`, `;`) sweeps the cursor's group the same way, and the held trigger
with group fire engaged is promoted into `+0x27` (`0x1006BD26`, the player
only) and sweeps too. With chain fire (the shipped `.data` opens the toggle
at chain fire) the trigger `+0x25` opens the cursor's slot once a press
(latched), and the release advances the cursor one step within its group
(`0x1006C021`): that walk is the original's chain fire. This project's
Classic group keys, `;` and promoted trigger (`MechState::resolve_group_fire`,
`resolve_current_group_fire`) fire **one** weapon and step the cursor, which
by this reading is the departure, and Enhanced's group volley
(`weapons::group_volley`, `MERCS_GROUP_FIRE`), there called the project's
own rule, is near the original's group key (which needs no toggle). The
comments and documents that carry the one-weapon reading:
`MissionRuntime::group_volleys`, the test
`a_group_command_volleys_the_whole_group_while_group_fire_is_engaged`,
`MechInput::fire_current_group`, `MechState::resolve_current_group_fire`,
`weapons::group_volley` and `docs/divergences-from-the-original.md`'s group
fire entry; `weapons-and-projectiles.md` is corrected here. Whether the
player's trigger walks the group on release here is not checked.

## The tests

- `mercs-sim` (`mech.rs`): `the_group_trigger_fires_every_ready_weapon_of_the_cursors_group`
  (the cursor on a recycling launcher, four ready lasers in the group: the
  four fire on the press, the launcher and a laser of group 0 do not, the
  cursor is where it was), `the_sweep_visits_the_whole_group_from_any_member`
  (the order: from the slot after the cursor round to it; a group of one is
  its slot), `the_group_trigger_sweeps_once_a_press` (held past the recycle
  it sweeps no more; released one tick and set again it sweeps),
  `without_the_group_trigger_the_cursors_slot_fires_alone` (a pilot without
  a mode, and the rule before), `the_sweep_passes_a_destroyed_weapon_and_a_shut_down_mech`.
- `mercs-sim` (`mission_runtime.rs`): `a_mode_pilot_fires_its_whole_group_only_under_the_group_trigger`
  (an engagement: under the cursor's trigger the first press opens one
  cycle, under the group's both marked slots; a pilot without a mode keeps
  the cursor's trigger).
- `mercs-campaign`: `the_ai_group_fire_is_both_columns`; the client's
  `the_ai_group_fire_is_the_group_unless_the_lever_or_the_recording_says`
  (a recording at 118 decodes the cursor's trigger); the save fixture
  re-pinned (`0xf2a9_e22b_dc03_25f5`). Since 2026-12-08 the two tests are rows of
  `every_rule_has_its_column_values_and_moving_one_makes_custom` and of
  `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`.
- `mercs-session` (archive, ignored): `dead_eye_fires_his_lasers`; and
  `crates/mercs-session/tests/ai_group_fire.rs`, `mode_pilots_by_scene` (the
  census) and `who_the_group_trigger_reaches` (the measure above;
  `MERCS_GROUP_FIRE_SCENES` narrows it).
- The fleet's single-player check on 8f0be631: 11 of 11 standard replays
  matched every checkpoint; the soak's fingerprint `0x59a0704d2ca632d2`
  unchanged (it runs the runtime's default, the cursor's trigger).
- **`mercs-server`'s suite, last and alone: 94 passed, 1 failed**,
  `the_server_locks_another_pilot_held_in_the_reticle_and_its_missiles_home`
  (since 2026-12-08 a row of
  `the_server_locks_what_is_held_in_the_reticle_and_its_missiles_home`),
  its Classic arm ("guided shots follow pilot 1 aside and strike it"): pilot
  0's guided shots strike the dodging pilot 0 times, where with the cursor's
  trigger they strike him once (seen: the same test with Classic's
  `ai_group_fire` set to the cursor passes, 1 shot on target). `bet1scn1`'s
  two record-4 AI actors near the pilots fire through the group trigger in
  the test's ten seconds (14 to 19 sweeps), so the world the lock is tested in
  differs; that it is their fire that costs the one hit is inferred. Not
  changed here: pinning the lock tests' AI to the cursor's trigger (as
  `enhanced_recovered_seeker` pins the seeker) would keep them measuring the
  lock, and moving a test's pin is the owner's call.

## Amendment, 2026-12-08: the player's group keys under Classic (`RULE` 129)

**His words** (checklist 4, D4: "The player's own group keys under Classic
fire one weapon and step the cursor, where the original's keys fire every
ready weapon of the group: should Classic's change?"): **"Sounds like we
should change it."**

**The read** (lane r-trigger, `<lane-notes>\wr7-r-trigger.md`; both builds
agree, 8-bit addresses there). The group keys (`+0x28`-`+0x2A`) and the
trigger are **level** bytes of the input-map table (`0x10094628`, type 1:
the poll `0x1002C516` zeroes each typed byte every frame and ORs in the held
state); GAMEKEY.MAP's `;` writes `+0x27` for one frame. A group key's press
(the latch `+0xE40` bit 0 clear) sets the latch, selects into its group
(`0x1006CFF2`: the cursor kept if it is in the group, else the group's first
slot that is not destroyed and is selectable) and sweeps (`0x1006D4F2`):
every member whose slot is ready opens its cycle; no heat, range, ammunition
or lock test. `;` and the held trigger under group fire (promoted into
`+0x27`, `0x1006BD26`) sweep the cursor's group without the select. While
any of them is held, a cycle of a repeating class (`record+0x20`: lasers,
autocannons, machine guns, flamers) that ends goes to state 3 and re-fires
at its recycle end (`0x1006C454`-`0x1006C4D5`, `0x1006C113`); a launcher,
PPC or Gauss fires once a press; a weapon that was recycling at the press
stays silent until the next. **Every release steps the cursor** one slot
within its group (`0x1006C021`, `0x1006CC81(mech, 0)`: wraps, passes a
destroyed or unselectable slot, not one that is recycling). `+0x2B`
(`weapon_cycle_group`) is an edge byte the poll clears every frame:
`player-command-block.md`'s "never cleared" is corrected there.

**What 129 builds.** `Rules::group_keys` (`GroupKeys::{Walk, Sweep}`), one
byte after 126's: **Sweep in Classic's column, Walk in Enhanced's** (what
Enhanced flew, unchanged). `MissionRuntime::group_keys` (default Walk: every
harness, the soak and every recording before 129 fly the walk); the runtime
sets `MechState::group_sweep` for each seated pilot.
`MechState::sweep_group_keys` takes the three inputs with one latch
(`group_latched`, `+0x27` before a group key, the original's order), the
select inline (it also refuses a destroyed slot, as `0x1006CFF2` does), and
the sweep through this ADR's own `ai_group_fire::visited` and `sweep`;
`MechState::swept_slots` holds what the held press opened, and only a
repeating one of those is triggered, and only while it is recycling, so
nothing opens late. **The release step is built**: unlike the AI's (whose
cursor the mode routine reseats each decision), the player's cursor is read
wherever the client's `selected_weapon` is `None`, a pilot who has pressed
no number key: the HUD's selected weapon and reticle, the lock, the
jettison, the group assignment and the player pass's cues all take
`selected_weapon.or(group_cursor)`. Under Sweep the walk, the held walk and
Enhanced's volley do not run for the player, so the toggle and
`MERCS_GROUP_FIRE` change nothing for a group key; `MERCS_GROUP_KEYS=walk`
puts the walk back (a Custom flight), and then `MERCS_GROUP_FIRE` means
what it meant. A net game flies the match's ruleset: a server running a
Classic match sweeps every pilot's group key, an Enhanced one walks it; the
client's own column does not enter.

**Measured** (`crates/mercs-session/tests/group_keys.rs`, `bet1scn1`, the
player in `atl01std`, AI disarmed; the archive puts all ten weapons in group
0: two ER large lasers, two ER mediums, an ER small, a medium pulse, two
machine guns, two LRM 20s). A tap of the group key: **the sweep opens all
ten, heat to 21.2; the walk one ER large laser, 6.0** (3.5 times). Held 3 s
from that tap: the sweep re-fires the eight repeating weapons at their
recycles (pulse laser 10 cycles, machine guns 25 each, lasers 3 to 4), the
LRMs not again, heat 10.0 to 99.1; the walk's held key repeats its one
weapon (an ER medium, 4 cycles, 2.5). Released 3 s and pressed 0.5 s, the
sweep opens the eight again and not the LRMs (still recycling); after that
sequence the Atlas shuts down (129.3). The cursor steps at each release
(0, 1, 2, 3). `;` and the promoted trigger measure the same as the key.
**Found on the way**: under the walk a *held* `;` or promoted trigger was
never one weapon a press: `resolve_group_fire` clears the latch on every
update no group key is held, so the walk advanced and fired every update and
rippled through the whole group with late openings (3 s: every weapon,
the LRMs too, heat 87.6); a tap fires one. Enhanced keeps that, as flown.

**Left as flown, put to the owner**: the chain trigger's own press (the
original fires the cursor's slot only if ready, never later, with sound
`0x15D`; the port fires the client's `selected_weapon`, fires a recycling
one when it comes ready if still held, no sound) and its release step; one
cursor owned by the simulation in place of the client's `selected_weapon`
(touches recordings and the HUD); `;` swallowed under group fire while the
trigger is up; an empty bin clearing the latch. Not reproduced: `;` is a
held level here, a one-frame pulse there (the sweep is the same; the release
step comes on key-up rather than the next frame); the state-3 re-fire is
checked per tick here, per frame there.

**Tests**: `mission_runtime`'s
`under_rule_129_a_group_key_sweeps_its_group_and_the_walk_fires_one` (the
press opens every ready weapon and not a recycling one or another group's,
the cursor selected and not stepped; held, the repeating weapon re-fires,
the non-repeating and the late-ready ones do not; the release steps; the
next press opens all; `;` and the promoted trigger sweep; the walk opens
one); `ruleset`'s `the_group_keys_part_the_columns` (since 2026-12-08 a row of
`every_rule_has_its_column_values_and_moving_one_makes_custom`); the client's
`the_group_keys_are_the_columns_unless_the_lever_or_the_recording_says`
(since 2026-12-08 a row of `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`) (the
lever's words, a Classic recording at 128 decodes the walk); the save
fixture re-pinned (`0x46e3_9503_7602_5276`).

**Amended again by [0260](0260-classic-s-chain-trigger-and-one-weapon-cursor.md) (`RULE` 133,
2026-12-08)**: Classic's column is now the sweep with the original's chain trigger and one weapon
cursor (the byte's value 2); the sweep above is `MERCS_GROUP_KEYS=sweep`, every Classic recording made at
129 to 132, and a net game under Classic.

**Amended a third time by [0266](0266-classic-s-group-keys-follow-the-chain-fire-toggle.md) (`RULE` 134,
2026-12-09)**: Classic's column is now 133's cursor with a group key following the chain fire toggle (the
byte's value 3): under chain fire a group key is the chain trigger on its group, one weapon a press; under group
fire it sweeps as above. The sweep above is still the original's group keys (lane read-chain); 133's is
`MERCS_GROUP_KEYS=cursor`.
