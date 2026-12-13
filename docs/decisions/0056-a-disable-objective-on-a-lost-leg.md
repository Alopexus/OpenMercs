# ADR 0056: Under Enhanced, a disable objective is granted on a lost leg

- Status: **Built**, 2026-10-16, wave 5's A8; unflown. The number is a
  placeholder until integration, as is `RULE` version 28. The decision is
  the owner's: after the read of rog1scn1's objective, "Good question,
  let's add an enhanced rule to grant it as soon as the rogue loses a leg."
  It is a rule departure under [ADR 0019](0019-the-ruleset-switch.md), and
  Classic keeps the original.

## Context

The owner flew rog1scn1 and asked: "What's the trigger for disabling the
mech? I took it's leg off but that didn't seem to qualify." The read
(`<lane-scratch>/scratch-coordinator-5/research/rog1-disable.md`) found that
**"Disable Rogue Mech" has no damage test** in the original:

- Group 0 record 6, the objective, is a reach record whose dependency
  expression names only itself, so it never activates. It is a
  placeholder that controls resolve.
- Records 15 to 19 are `0x100000` controls that mark it succeeded, each on
  `failed(1, k)`: one of the rogue's five waypoint legs (group 1, records
  1 to 5, reach records with deadlines of 90 to 120 s) has run out of time.
  The dependency test reads relation 3 as status 6, and a reach record
  whose deadline expires (strictly) takes status 6.
- Record 9, a `0x80000` control, marks it failed on `complete(0, 1)`, the
  destroy record bound to the rogue (`rog1ens1`, "Rogue Thug"). Record 3
  fails the player's whole group on the same record, or on the rogue
  reaching its last waypoint.

So a legged rogue stops (the leg arm writes the drive multiplier `+0xDE4`
as `0.0`), misses the leg it was walking, and the objective is granted when
that leg's deadline runs out, up to 91 to 121 s after the leg began. Nothing
happens when the leg comes off. His flight quit 45 ticks before the stalled
rogue's leg would have run out.

**Read in both builds.** The 16-bit evaluator `0x1004154A`, its dependency
test `0x100413BF` and the leg arm `0x100366B3`/`0x100367C8`, in the research
note. The 8-bit build agrees in every part that decides this: its evaluator
(the function holding `0x1002F238`-`0x1002FAB4`) takes kind `0x100000` at
`0x1002F898` (status 5 unless the target is already 5 or 6, the completion
second stamped at `+0x6B`), `0x80000` at `0x1002F838` (6 under the same
guard) and `0x20000` at `0x1002F778` (the group's status 3, no guard); the
expiry is `now - started > deadline` with both non-negative
(`0x1002F607`-`0x1002F623`, `setg`); the tail gives 5 on the target flag and
6 on expiry (`0x1002F946`). Its dependency slot test `0x1002F0E0` reads
relation 1 as status 5 or 6, 2 as 5 and 3 as 6. Its leg arm (in the section
handler `0x10027AB0`) draws against 95 (`0x10027B59`), holds the leg with
`+0xDE4 = 0x3333`, 0.2 in its 16.16 fixed point (`0x10027B78`), and
otherwise sets `+0xE40 |= 0x20`, writes `+0xDE4 = 0` and starts the topple
(`0x10027BA7`-`0x10027BC4`). Neither evaluator reads `+0xE40` or `+0xDE4`.

This project matches the original's rule
([mission objective predicates](../behavior/mission-objective-predicates.md)).

## Decision

**Under Enhanced, a disable objective is granted the moment its target
loses a leg; Classic keeps the original's rule.**

- **Which objectives.** Every record of exactly rog1scn1's shape
  (`mercs_sim::disable_on_leg::disable_objectives`): a placeholder (no
  bootstrap bit, not a control, a dependency expression naming only
  itself); granted by one or more `0x100000` controls and by no other,
  each depending only on `failed(g, k)` of one other group `g`, every such
  record a reach record with a deadline (a waypoint leg); failed by one or
  more `0x80000` controls, each depending only on the completion or
  success of destroy records (kind `0x1` or `0x2`) of its own group. The
  target is those destroy records' bound actors that fly in group `g`.
  The census (below) finds rog1scn1's record 6 and nothing else.
- **"Lost a leg" is the leg section's destruction that stuck**: the section
  handler's mark (`MechState::destroyed_marks`) on a leg, which only the
  leg arm's loss branch leaves set, in the same step that throws the leg,
  writes the drive multiplier `0.0` and seeds the topple. The drive's `0.0`
  and the mark are the same event; the mark is read because it names the
  leg.
- **A held leg does not count.** The handler's hold (the module's one point
  on a draw below 95, or this project's two-stage hold at half the leg's
  structure under `LegLoss::TwoStage`, Enhanced's) clears the mark and
  leaves the drive at `0.2`: the leg is on and the rogue still walks, at a
  fifth of its speed. Recommended, because the owner's words are "loses a
  leg" and a hobbled rogue may still make its waypoint, which the original
  rewards with nothing; asked of him all the same.
- **Alive.** The target must not be destroyed (the Mech's death mark, and
  the world's destruction bits the destroy record asks). A rogue that loses
  its second leg loses its centre torso with it and is destroyed: record 9
  fails the objective, as in the original.
- **As a control would.** The grant runs before each mission pass and
  applies the `0x100000` arm's own guard and stamp: succeeded at the pass's
  mission second, unless the record has already succeeded or failed. It
  sits above the recovered evaluator, which is untouched
  (`MissionRuntime::grant_disables_on_leg`, in `mercs_sim::disable_on_leg`).

**Everything that follows is the original's.** The pass that follows sees
the record succeeded exactly as if one of its controls had applied: on
rog1scn1, record 22 fails the rogue's last leg in that same pass, the
controls 15 to 19 find the record resolved and stay running (the original's
guard), and so does record 9 when the rogue is later destroyed. **The
rogue's later destruction still fails the mission**: record 3's group-fail
arm overwrites a resolved group, as the original's does.

**What the player sees.** Exactly what the controls give him later under
Classic, at the moment the leg comes off: the objective's line
("Disable Rogue Mech") turns from *Not started* to *Complete* in the mission
menu's objectives and the Enhanced HUD's objective list, and the record's
own success line plays on the voice channel (under the speech option), as
any objective of the player's group announces its completion. Nothing new
is drawn or said.

## The census

`mercs-app`'s `disable_on_leg::every_disable_objective_of_the_shipped_scenes`
(archive-backed) walks the 108 mission scenes of the 16-bit archive. **One
record in the corpus is granted by a control on another group's failed
record, and it is rog1scn1's group 0 record 6, an exact match**: granted
by records 15 to 19 on legs (1,1) to (1,5) of 90, 100, 100, 100 and 120 s,
failed by record 9 on the destroy record (0,1), its target the one actor
of group 1 that record binds, "Rogue Thug" (`thug`, pilot "Colonel Jeremy
Cottin"). No near shape exists to set aside. (The corpus holds 18
placeholder records in all, a dependency expression naming only
themselves; rog1scn1's record 7, "Destroy All Other Mechs", is one; no
other is granted on a failure.) The 8-bit build's archive, read from its
tables alone (`every_disable_objective_by_its_tables`; no flight assembles
from it), holds the same: 108 scenes, rog1scn1's record 6 the one exact
match. So the rule applies to rog1scn1 alone, and to any edited mission
authoring the same shape.

## Measured on rog1scn1 (headless, everything else held still)

`disable_on_leg::a_legged_rogue_is_disabled_at_once_under_enhanced_and_at_the_deadline_under_classic`
and its two siblings, the same scene, stand-ins and idle inputs under each
rule. The 120 s timer starts the rogue's first leg at second 121 (tick
21,902). The rogue's left leg emptied once at second 132 holds (drive 0.2,
hobbled) and grants nothing under either rule; emptied again it is thrown
(drive 0, the leg's mark set, the rogue alive) at tick 23,895, second 132:

- **the rule**: record 6 *Succeeded* at second 132, on that tick; record 22
  fails the rogue's last leg in the same pass;
- **the original's**: record 6 still *Not started* on that tick; leg 1 runs
  out at second 212 (121 + 91, the strict expiry) and record 6 is
  *Succeeded* at second 212, 80 s later.

Untouched, under the rule, the rogue reaches its first waypoint at second
145 and record 6 stays pending. Destroyed (its centre torso emptied) under
either rule, record 6 is *Failed* and the player's group fails. Legged
under the rule and destroyed five seconds later, record 6 stays
*Succeeded* and the player's group fails through record 3.

## Plumbing

`Rules::disable_on_leg` (`mercs_campaign::ruleset::DisableOnLeg`):
`Deadline` in Classic, `LegLost` in Enhanced. `RULE` version 28 appends its
byte (0 the deadline, 1 the lost leg); a career saved before it takes its
preset's column, and a recording made before it replays under the
original's, as every flight was flown. `MERCS_DISABLE_ON_LEG=deadline` (or
`classic`, `off`) the original's, `leg` (or `on`) the rule; either against
its column makes a flight Custom. The runtime's own default is the
original's (`MissionRuntime::disable_on_leg`), so every harness that builds
a runtime directly, the soak and the fight suite among them, flies it; the
client hands the flight's rule to the runtime and logs it
(`disable objectives: LegLost ...`).

## Consequences

- The soak and the fight suite fly the runtime's default, the original's,
  and med1scn1 has no disable objective: the soak's fingerprint stays
  `0x34f2504efea29458`. Every committed recording predates version 28 and
  replays under the original's.
- A rogue that is hobbled (drive `0.2`) and then still misses its leg is
  granted at the leg's deadline under both rules, as before.
