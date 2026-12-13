# ADR 0214: A rule-taken AI state entry clears the saved slot and sends 0x2100 home, both presets

- Status: **Built**, 2026-11-22 (branch `fleet/fixes-27`). **Unflown.** `RULE`
  107, both presets.
- The owner's words (his checklist 27 notes, 2026-11-22, on `myb1scn1`):
  "It seems that the friendly Dragon escort mech (Prince Luther). Can become
  'stuck' after the first engagement with the jagermech. The dragon stands
  still and doesn't proceed to the next nav point, blocking progress on the
  mission. We'll need to resolve this." And in the session: "it stopped at
  the foot of a mountain, I didn't intervene with the dragon [...] The
  mission was softlocked seemingly."

## In short

**An AI that fought and won was left holding a saved state the original
would have dropped, and that saved state refused its next order for good.**
Two things the original's state entry does were read again from both builds
after his flight, and both are now what runs, in both presets:

1. **A state entry the rules take clears the actor's saved excursion.** This
   simulation kept it. So an actor attacked in the middle of a fight carried
   "what I was doing before" out of that fight, and the order wrapper, which
   moves no actor with something saved, dropped the next record's order.
2. **The selector `0x2100` is the asking actor's group's home**, in every
   shipped mission its start marker. This simulation read it as a marker
   that names nothing, so a recon leader sent "home" after a fight stood
   where it was.

`MERCS_AI_ENTRY=held` and every recording made before `RULE` 107 keep the
entry as it was.

## What his flight showed

His flight's recording replays to the checkpoint with no window (200 of 200;
`--replay-check` with `MERCS_ACTOR_TRACE` and `MERCS_MISSION_TRACE`). The
Dragon is AI 0, the leader and only member of group 1:

| Tick | What happens |
|---|---|
| 724 to 15,564 | It walks records 1 and 2 (nav records) at throttle 1.0, 0.8 near each marker. |
| 15,564 | Record 3 (destroy) goes active; it attacks AI 1 (`0x0202`). |
| about 18,100 | AI 2 attacks it. The reactive acquisition takes AI 2 as its target and **saves (attack, `0x0202`)**. |
| 18,811 | AI 1 dies. The saved slot still names it. |
| 25,340 | Manoeuvre 4 (jump and shoot) zeroes its throttle. |
| 25,661 | AI 2 dies. Record 3 succeeds and record 4 (a nav record) goes active. |
| 25,662 | The record change installs `LRECON`'s rules and asks the Dragon to go idle. **Refused: something is saved.** It is not asked again. `LRECON`'s rule "target lost: resume, else go direct to `0x2100`" resumes the dead `0x0202`. |
| 25,663 | The same rule, nothing saved now: go direct to `0x2100`, which resolves to nothing. The handler writes throttle 0 and turn 0. |
| to 36,200 | It stands at (-134 m, 0 m), throttle 0 every tick, through record 5's activation. |

(The trace's "target `0x0203`" on those lines is the manoeuvre's own stale
field, not the working target.)

The same end state was met before on `bet2scn1`'s tank and mended for that
one scene (`RULE` 66, ADR 0093). Two instances of one selector said the
reading was incomplete, so the binary was read again rather than the scene
list lengthened.

## What the original does

Read from the 16-bit `mercsw.dll` in full and checked instruction for
instruction in the 8-bit build, by two readers independently; the second was
asked to prove the first wrong. Listings stay local
(`docs/research-protocol.md`).

**The entry's fourth argument.** The state entry (`0x1000AF67`; 8-bit
`0x100076C0`) takes `(actor, state, destination, mode)`. It returns before
touching the saved slot where the state is -1 or no layer declares it. Then
on `mode` 0 it sets the saved count to 0, and on any other value it stores
(the state it is leaving, the working target) in slot 0 with count 1.

The rule evaluator's call is at `0x100086DC`. Three pushes sit directly above
it, which is what an earlier session counted: it concluded the callee read a
stack slot nothing wrote, and chose to leave the saved slot alone. The fourth
argument is pushed first: `push 0` at `0x100086A2` (8-bit `0x10005609`),
before the nested call that expands the destination (`0x1000A10F`), whose own
four arguments are removed by `add esp, 0x10`, leaving the 0. The caller pops
16 bytes after the entry. There is one path to the call.

Every caller of the entry, found three ways (the call index, a byte scan for
the relative encodings, a search for the address as data):

| Caller | Mode |
|---|---|
| The rule evaluator | 0 |
| The resume gate | 0 |
| The order wrapper (the record change, the work assignment) | 0 |
| The reactive acquisition | 1 (and 0 for a peer's reset) |
| The sighting | 1 |
| A player's order: patrol | 0 |
| A player's order: any other | 1 |
| The flee entry | 0 |

**So a saved excursion lives only in `target`.** Being attacked or sent
saves what the actor was doing and enters `target`. The rule that then takes
it on into `attack` is the evaluator's, and clears. An actor in `attack`
never has anything saved; "target lost: resume" there takes its own
destination; and a record change is not refused for it. The wrapper's
refusal is real, and reaches only an actor still in `target` on a saved
excursion or in a state a player ordered.

**The save gate.** The gates are called before the entry. Gate 2 saves and
returns; the evaluator's entry then clears. `DEFLT`'s patrol rule is the only
rule in the nine tables with gate 2, and after it the slot is empty: a
patroller returns to its route through the work assignment, not through the
slot. The earlier session's argument for keeping the slot ("the only reading
the shipped tables are coherent under") rested on that rule.

**The selector `0x2100`.** A destination with a selector bit is resolved at
the entry. `0x2100` calls `0x100427F3` (8-bit `0x1002FEF0`) with the actor's
group: the first bound handle of the group's first record whose kind is
`0x20`, and **where there is none, of its record 0**. The entry keeps the
handle only where the group has a live record and a living member and the
handle resolves for the actor; otherwise both targets become 0. `0x2101` is
the actor's patrol-return marker; no other `0x21xx` or `0x20xx` matches
anything.

In the archive: no record of kind `0x20` among 3,231; record 0's first bound
target is a start marker in all 533 groups; of 78 non-player groups with a
recon or go-to record, 77 have that marker in use (the exception is
`mcc2scn1` group 1). `0x2100` appears in one rule, `LRECON`'s attack rule,
and in the player's Disengage order.

**Where the target does not resolve**, the original's handler discards the
resolver's answer and drives on the last written solution; it does not stand.
That is unchanged here (this simulation stands), and with the two readings
above it is no longer on the Dragon's path.

**For the escort**, then: its fight is under record 3, whose profile sends a
leader that loses its target to follow its leader, which for a leader is
idle; the change to record 4 is not refused; it heads for the next nav
point. That is what the owner remembers.

## What is built

`mercs_sim::state_entry::StateEntry::{Held, Recovered}`, read by the rule
pass (`MissionRuntime::state_entry`, `Held` by default so the soak, the
harnesses and every older recording step as they did):

- `ai_rules::evaluate_pass_with` takes what the pass's own entry does to the
  saved slot: `OnEntry::Clear` under `Recovered`, `OnEntry::Keep` under
  `Held`. `evaluate_pass` is the `Keep` form, as before.
- After the pass, an entry the rules took at `0x2100` is expanded to the
  group's home (`MissionRuntime::group_home`: the first bound handle of the
  first record of kind `0x20`, else of record 0) where that resolves for the
  actor, and to no target where it does not.

`Rules::state_entry` is `Recovered` in both columns: it is the original's own
behaviour, so Classic takes it as Enhanced does. One byte at version 107
after 106's. `MERCS_AI_ENTRY=held` (or `kept`, `off`) is the entry before and
makes a flight Custom. `RULE` 66's scoped mend of bet2's tank stays as it is.

## What it changes in a fight (measured after the build, 2026-11-22)

The owner's nine recorded flights of that afternoon (build `a934be6d`,
ruleset 106), each replayed with no window on the flight build `bb2fa107`
twice: as recorded, and from a copy whose ruleset is moved to 107 with the
byte set, the same inputs under the rule.

- **As recorded, all nine match every checkpoint**: an older recording
  replays as flown, the four with remade ranges included (their sheets
  unseated, as they flew).
- **Under the rule, six are identical to the end** (out1, both out4 flights,
  med1, rog1, the second dom1). Three differ: myb1 at tick 26,245 (the
  escort, above), the first dom1 flight at 19,186 and out3 at 13,032.
- **The other two are one mechanism: a record change now moves an actor out
  of `attack`.** On dom1 the player's third kill (tick 19,083) advanced the
  records of groups 3, 4 and 5; AI 4, attacking the player since a sighting,
  is in `patrol` on its new record by tick 19,110, where as flown it stayed
  in `attack` and was destroyed. On out3 a kill at tick 13,022 moved group
  1 from a destroy record to a protect record, and AI 0 left its attack the
  same way. As flown both held a saved state from the sighting or the
  reactive acquisition that entered them, which the order wrapper refused
  on.
- **No actor stood**: across the eighteen replays the one AI left in a
  pursuit state at throttle 0 is the Dragon as flown.

That is the consequence the readings predict ("a record change is not
refused for an actor in `attack`"), and it is felt: an enemy can break off
when its mission's script moves its group on. Whether it matches the
owner's memory of the original is asked in checklist 28. If it does not,
the next read is what the original's record change does with an attacking
actor's order flags (`0x1000BA52`, and the bits the work assignment sets at
`0x1000CA07`), since those decide whether it engages again on its new
order. After the first difference a replay's inputs no longer fit, so the
replays say where an AI first acts differently and nothing of how the rest
of the fight would go.

## The second stop is the mission's own (checklist 28, 2026-11-23)

The owner flew the rule and wrote: "the Dragon continues forward after the
Whitworth and Jagermech are destroyed but then still stopped progressing
part way towards Nav Delta. Pushing it a bit does not get it moving again."

His flight replays (273 of 273 checkpoints). The Dragon finishes its fight,
takes its next order, reaches its third waypoint (`myb1goe3`, about (301,
538) m) and idles there with no live record. `MERCS_MISSION_TRACE` prints
every group's table since this session, and group 1's says why:

| Record | Kind | Target | Waits on (any of) |
|---|---|---|---|
| 1 | reach | `myb1goe1` (at Nav Beta) | its own record 0 |
| 2 | reach | `myb1goe2` | **the player's reach of Nav Beta** |
| 3 | destroy | `myb1ens2` | its own record 2 |
| 4 | reach | `myb1goe3` | the player's destroy of `myb1ens2`, or its own record 3 |
| 5 | reach | `myb1goe4` | **the player's reach of Nav Gamma** |
| 6 | reach | `myb1goe5` | **the player's reach of Nav Delta** |
| 7 | destroy | `myb1ens3` | its own record 6 |
| 8 | reach | `myb1goe6` (the start) | the player's destroy of `myb1ens3`, or its own record 7 |

(The archive names `myb1nav1` Nav Beta, `myb1nav2` Nav Gamma, `myb1nav3`
Nav Delta and `myb1nav4`, at the start, Nav Epsilon.) Each leg of the
escort but the first is released by the player's own Mech coming within
100 m of one of his nav points. In that flight he walked with the Dragon
and never came within 100 m of Nav Gamma, 800 m south of where it stood; in
his afternoon flight he did, and its record 5 went active on that tick.

**Both builds do the same.** Read again for this: the dependency's four
bytes are relation, record, group and one never read (the loader at
`0x10040103`, the slot test `0x100413BF`, 8-bit `0x1002F0E0`); a reference to
another group's record takes the same path as one to its own, and nothing
on it reads the record's visibility, its requirement or the player's
group. The proximity question measures from the group's one anchor, the
player's Mech for his group, at the marker's authored 100 m. Nothing else
in the scene writes the player's three nav records. With no eligible
record the group stands (see `docs/behavior/ai-transition-rules.md`, *The
record change*). The mission needs the visit in any case: the player's
"Survey the planet" is granted only when his reaches of Nav Beta, Gamma
and Delta have all succeeded. A pilot who flies his nav points in order
touches Nav Gamma before the Dragon reaches `goe3` and never sees it wait.

So nothing was changed. Whether Enhanced should tell the pilot what the
escort waits for, or release the leg without the nav point, is the owner's
to say.

## Not built, not settled

- The entry's two further conditions on the home (a live record, a living
  member), and the player's Disengage order's use of `0x2100`.
- Driving on a stale solution where a go-direct target does not resolve.
- Whether `RULE` 66 is still needed under this rule: bet2's tank's home
  resolves in the original, so the general reading may make the scoped one
  redundant. Not tried.
- The second reader did not re-read the 8-bit build's work assignment or
  wrapper.

## Checks

See the commit: the kernel's test of the entry under both values with its
controls, the rule's plumbing tests, and the owner's own recording replayed
under the rule.
