# The Command Computer: the on-screen menu that commands a lance

Status: **recovered whole and built**, *Change Formation* included — the menu
tree, its three tables, the per-point state, the order path, the voices and the
formation; `b` opens it, the numbers pick a row and the `ALT` shortcuts reach
the same six orders. The one link not pinned is which registered panel the
original's tree hangs from

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Key map: `GAMEKEY.MAP`, 4,177 bytes, as installed
- The menu tree: `0x1008A958`
- The command table: `0x100895F0`, 8 entries
- The formation table: `0x10089568`, 7 entries
- The status table: `0x10089678`, 14 entries
- The per-point command state: `0x1008AC90`, 5 entries; read by `0x1000795F`
- The panel registrar: `0x1003BEE0`; the opener `0x1003BF5A`, `0x1003BFA7`;
  the lookup `0x1003D153`
- Evidence type: `static`, plus the shipped key map

Addresses apply only to the exact module hash above.

## The result

> The original commands its lance through an **on-screen menu**, not through
> the `ALT` keys alone. `b` opens the **COMMAND COMPUTER**; it lists each
> point, shows what that lancemate was last told and what it is doing now, and
> offers six orders and a formation change.

This document exists because a session claimed the opposite — that single
player had no such menu and one would have to be designed. That was wrong, and
the way it was wrong is worth recording: the claim rested on a **single flag**
(`0x100A6C3C`) seen gating the `STARMATE_*_MENU` key arms, with the branches
read the wrong way round. Searching for the menu's **labels** instead settled
it in one pass. Before concluding that authored content is absent, look for
its strings.

## The menu tree

`0x1008A958` is a menu record: a title, a handler, and six entries of five
dwords each — `{label, entry handler 0x1003D7CE, aux, submenu, 0}` — then a
footer and an empty-case label.

```text
COMMAND COMPUTER
    Change Formation        -> 0x100899C8
    Command Point 2         -> 0x10089EF8
    Command Point 3         -> 0x1008A190
    Command Point 4         -> 0x1008A428
    Command Point 5         -> 0x1008A6C0
    Command All             -> 0x10089C60
(Esc to exit)
```

`NO STAR MATES` is the label shown when the player has none, and
`Current Form:` is drawn beside the formation the group is holding.

Each point's submenu carries the same six orders, under a `Status:` line and a
`NOT AVAILABLE` label for a point that is not filled:

```text
COMMAND POINT 2
Status: <state>
    Attack My Target
    Defend My Target
    Join Formation
    Disengage
    Engage at Will
    Shutdown
```

**Five points are addressable from the menu** — *Point 2*, *3*, *4* and *5*,
plus *All* — which is a wider set than the voice path accepts. See *What the
menu can say that the voice cannot*, below.

### The label is one above the slot it commands

Read 2026-09-07, after the owner flew a lance of two and found only *All points*
and *Point 2* on offer, with *Point 3* reading `NOT AVAILABLE`.

**Each point's submenu record carries the addressee it commands at its own
`+0x08`**, and the five of them settle the numbering outright:

| Menu row | Submenu record | Addressee at `+0x08` |
|---|---|---:|
| `COMMAND ALL` | `0x10089C60` | `0` |
| `COMMAND POINT 2` | `0x10089EF8` | `1` |
| `COMMAND POINT 3` | `0x1008A190` | `2` |
| `COMMAND POINT 4` | `0x1008A428` | `3` |
| `COMMAND POINT 5` | `0x1008A6C0` | `4` |

So **the player is Point 1**, standing at formation slot `0` — his group's
first appended spawn, the leader branch that would move him to slot `4` testing
for actor class `2` or `8` where a Mech is class `1`. His first wingman is slot
`1`, and the menu calls it *Point 2*. *Point 5* addresses
[`LEADER_SLOT`](#the-three-tables), which every order then refuses.

Two other readings corroborate it, and neither was produced by this one. The
per-point command array `0x1008AC90` opens `[7, 7, 7, 7, 7]` — five entries at
`No Cmd` — and its reader `0x1000795F` indexes it **by the slot itself**,
`[0x1008AC90 + slot * 4]` under a single `slot < 8` bound, not by `slot - 1`.
And the voice path's `0x10010800` accepts addressees `0`, `1`, `2` and `4`,
which under this numbering are *All points*, *Point 2*, *Point 3* and the
leader — exactly the three authored `ADDRESSEE` records plus the slot nobody
sits in.

**This project had the label and the slot equal**, so its rows asked after slots
`2`, `3`, `4` and `5`. A lance of two, seated at slots `1` and `2`, therefore
lost its first wingman entirely — no row addressed him — while its second
answered to the row labelled *Point 2*. `command_computer::ADDRESSEES` is the
slots now, `point_number` and `slot_for_point_number` convert, and
`LanceCommands` indexes by the slot as the module does.

## The three tables

### Commands, `0x100895F0`

| Index | Label | The key that writes it | Order code | What the lancemate says |
| ---: | --- | --- | ---: | --- |
| 0 | `Change Formation` | — | — | — |
| 1 | `Engage at Will` | `STARMATE_ENGAGE`, ALT+W | 3 | **nothing** |
| 2 | `Attack` | `STARMATE_ATTACK`, ALT+A | 2 | attacking |
| 3 | `Join Formation` | `STARMATE_JOIN`/`REFORM`, ALT+J, ALT+R | 5 | joining |
| 4 | `Defend` | `STARMATE_DEFEND`, ALT+D | 7 | defending |
| 5 | `Disengage` | `STARMATE_FLEE`, ALT+F | 8 | fleeing |
| 6 | `Shutdown` | `STARMATE_SHUTDOWN`, ALT+S | 11 | acknowledgement |
| 7 | `No Cmd` | — | — | — |

**This table is complete**, and the index is the finding: it is exactly the
value the six sibling handlers at `0x10007A7F` write into `0x1008AC90[point]`.
The menu and the `ALT` keys are two faces of one state — the keys are
shortcuts that set what the menu displays. `0x1000795F(point)` reads it back
and answers `7`, *No Cmd*, for a point at or above 8.

The order codes and the reports are in
[lancemate voices](lancemate-voices.md); `Engage at Will` is the one order that
posts no report at all, because its arm of `0x1000B7AA`'s dispatch sets no
report code.

### Formations, `0x10089568`

`Echelon Left`, `Echelon Right`, `Line Abreast`, `Line Astern`, `V Form`,
`Wedge`, `No Formation`.

**This table is complete.** These are display names for the formation a group
holds; the authored templates they correspond to are `FTBL` chunks, and
[group placement](group-placement-and-formations.md) has the loader.

**They map onto no template names at all — the menu writes a position**, read
2026-09-07. Each of the six rows in the submenu at `0x100899C8` carries its
index at its action record's `+0x0C` — `0x100897E8` and the five after it,
`0x28` apart, holding `0` through `5` in the order the labels are listed — and
the action `0x1000799E` hands that straight to `0x1002A29E`, which copies
template *index* out of the **load-order** table at `0x1024E7C0`.

So the labels are right only where a closure loads the six standard templates
first, and what a closure loads is its own business. Measured across the
archive's 78 scenes by `corpus_formation_menu`:

| | Scenes |
|---|---:|
| first six loaded are the menu's six, in order | **66** |
| shifted by scene-specific templates loading ahead | **11** |
| no templates loaded at all | **1** (`wou1scn1`) |

From `RULE` 156 `wou1scn1` has the standard ten too
([ADR 0330](../decisions/0330-a-mission-takes-the-lancemates-its-briefing-allows.md)).

The eleven are shifted by one — `elm` on `lut4scn1` and `wol3scn1`, `sline` on
four, `spread` on `gra3scn1`, `platoon` on two, `group1form` on `rev1scn1` — and
`mcc2scn1` by **four** at once (`single`, `mcc2tur1`, `mcc2tur2`, `tight`). On
every one of those the original's own menu applies a template its label does not
name. It is the module's behaviour and it is reproduced rather than corrected.

**The seventh name is not selectable.** `No Formation` is what *Current Form:*
draws for a group whose authored name resolved to nothing, or one holding a
template past the sixth; the submenu lists `Echelon Left` through `Wedge` and
nothing else.

### What choosing one does

`0x1000CA85`'s order `-1` arm, and it is three writes and a report:

```text
0x1002A1EE(player group, &template[index])      /* resolves by name — and the
                                                   template's first 16 bytes are
                                                   its name, so passing a pointer
                                                   into the table finds itself */
    [0x1024F5D8 + group * 0x3C] = index          /* what Current Form: reads */
    copy template[index] -> [0x1024F9A0 + group * 0x70]
[0x1008AC90] = 0                                 /* the player's own point */
0x10010AA2(index) -> 0x10010985(2, 0)            /* report 2 to All points */
```

Report `2` is the **joining** line, so the lance acknowledges in two voices. The
index handed to the announcement is loaded and discarded: it does not name the
formation.

**Nothing reads the per-group copy.** `0x1024F9A0` has three references in the
whole image and all three are the writes above; a whole-file scan for the
address as a dword finds nothing else, and the adjacent tables — the templates
at `0x1024E7C0` and the per-group records at `0x1024F5C4`, which are contiguous
with it — are reached separately. Formation templates are consumed at **spawn
placement** and nowhere else. So the order changes what the computer reports and
makes the lance answer, and no one walks anywhere: `MissionRuntime::
change_formation` builds exactly that, and moving actors onto their slots is a
runtime formation-following this project does not have and the module does not
appear to either.

### Status, `0x10089678`

`None`, `Idle`, `Avoiding`, `Targeting`, `Engaging`, `Disengaging`,
`In Formation`, `Reconning`, `Defending`, `En Route`, `Disengaging`, `Silent`,
`Shutdown`, `Destroyed`.

**This table is complete**, fourteen entries, each with a trailing space in the
authored string. `Disengaging` appears twice, at 5 and 10.

**It is indexed by the state plus one**, `None` standing for an actor with no
state, and that is inference from the contents rather than a read — nothing in
the module names the table's address, so it is reached through a pointer like
the menu tree. The support is strong: with the shift applied, nine of the
entries agree name-for-name with the states this project derived independently
from the module's own diagnostic names, and the labels the **keys** produce
agree too — `STARMATE_DEFEND` issues order `7`, and index `8` reads
*Defending*.

| State | This project's name | The authored label |
| ---: | --- | --- |
| 0 | `Idle` | Idle |
| 1 | `Avoid` | Avoiding |
| 2 | `Target` | Targeting |
| 3 | `Attack` | Engaging |
| 4 | `Flee` | Disengaging |
| 5 | `Follow` | In Formation |
| 6 | `Recon` | Reconning |
| 7 | `Patrol` | **Defending** |
| 8 | `GoDirect` | En Route |
| 9 | `Rest` | Disengaging |
| 10 | `Shutdown` | **Silent** |
| 11 | `Dead` | **Shutdown** |
| 12 | `Unassigned` | **Destroyed** |

**The last three names are worth a second look and are not changed here.**
`Dead = 11` carries the authored label *Shutdown*, which is also what
`STARMATE_SHUTDOWN`'s order code `11` says it does; and `12`, which this
project named for the state an actor **spawns** in, is labelled *Destroyed* —
both are true of it, since the death path sets `12` as well. Renaming wants
the diagnostic table read side by side with this one, which has not been
done.

## The key

`GAMEKEY.MAP` binds `STARMATE_MENU` to **`b`** and to `CTRL+F1`. Its arm
(action 89) is:

```text
[0x100B18FC] = 0                  /* close the objectives pane */
if [0x100A6C3C] != 0:
    [0x100B18F8] = -1             /* the other mode's selection */
else:
    0x1003BFA7(1)                 /* open panel 1 */
```

So in ordinary play the key **opens panel 1**. Panels are nodes in a linked
list built at mission setup: `0x1003BEE0(id)` allocates a `0x18`-byte node,
writes the id at `+0x00` and links it; `0x10046D20` registers six of them in
order — **4, 5, 1, 7, 8, 3**. `0x1003D153(id)` walks the list and
`0x1003BF5A` sets the found node's `+0x08` to open it.

`MAIN_MENU` is `Esc` and opens panel 4, which is what the tree's own
`(Esc to exit)` footer expects to return to.

### What `0x100A6C3C` is, and what it is not

It is a mode flag set once at start-up from an imported call
(`0x1002282D`) and tested in dozens of places. Every `STARMATE_*` command arm
runs only when it is **clear**, and the `STARMATE_*_MENU` arms take their
selection branch only when it is **set**. **It is the network game's player
count** (recovered 2026-10-31, [netmech.md](netmech.md), *The network
flag*): in a MercNet game the lance orders do nothing and the
`STARMATE_*_MENU` keys address chat to all players or to one player slot.
The command keys and the Command Computer are the single-player path.

## What the menu can say that the voice cannot

The menu addresses points 2, 3, 4 and 5. The voice dispatch
(`0x10010800`) accepts addressees `0`, `1`, `2` and `4` only, and the voice
assignment writes slots `1..=5` except `4`. So a lance can be **commanded**
more widely than it can **answer**:

| Point | Commandable from the menu | Can be assigned a voice | Can be spoken to |
| ---: | --- | --- | --- |
| 2 | yes | yes | yes |
| 3 | yes | yes | yes |
| 4 | yes | **no** | yes, on the opening voice 32 |
| 5 | yes | yes | **no** |

**This table is complete.** The mismatch is the original's and is recorded in
[lancemate voices](lancemate-voices.md) from the other side. A reimplementation
must not quietly widen either range to make them agree.

## What an order actually does

`0x1000B57F(commander, recipients, order, target)` is the whole order path, and
it is **not** a new machine: an order drives the same transition-rule state
machine the AI drives itself with. See
[AI transition rules](ai-transition-rules.md).

| Argument | What it is |
| --- | --- |
| `commander` | the actor issuing it, always the local player here |
| `recipients` | a **selector**, in the rules' own namespace: `0x4200` is the whole player force, `actor_index \| 0x200` is one actor |
| `order` | the **state** to enter |
| `target` | a selector for what the order is about — the player's current target (`+0xDC`), `0x2201`, `0x2100`, or `0` |

`0x1000B7AA` fills them from the key: the six command handlers pass the
addressee's actor handle, or `0x4200` for *All points*.

### The orders are states

| Order | `AiState` | Menu label | Key | What the lancemate says |
| ---: | --- | --- | --- | --- |
| 2 | `Target` | Attack | ALT+A | attacking |
| 3 | `Attack` | Engage at Will | ALT+W | **nothing** |
| 5 | `Follow` | Join Formation | ALT+J, ALT+R | joining |
| 7 | `Patrol` | Defend | ALT+D | defending |
| 8 | `GoDirect` | Disengage | ALT+F | fleeing |
| 11 | `Dead` | Shutdown | ALT+S | acknowledgement |

**This table is complete** for the six the shipped keys issue.

### The walk, and every refusal in it

For each actor the recipient selector yields (`0x1000AA2F` iterates, returning
`-1` when done):

1. handles without bit `0x200` are skipped — actors only;
2. the handle equal to the **order's own target** is skipped, so an actor is
   never ordered to act against itself;
3. an actor whose formation slot is `4` is refused — for orders `2` and `5`
   only when the order was force-wide, for every other order always;
4. the **local player is never ordered**, whatever the selector matched;
5. an actor in state `12` is skipped;
6. `0x1000AEEA(actor, order)` refuses the order unless one of the actor's
   **three rule layers declares that state**. This is the important one: a
   lancemate can only be ordered into a state its own profile defines, so what
   a Mech will accept is authored per actor, not global.

The function returns the number of candidates that could **not** take it.
`0x1000B7AA` ignores the answer.

### Applying it, `0x1000AF67(actor, order, target, save)`

1. refuse `-1`, and refuse again through `0x1000AEEA`;
2. save the current state — `0x10009F6A` when `save` is set, `0x10009F4E`
   otherwise. Every order passes `1` except **Defend**, order `7`, which
   passes `0`;
3. `0x1000A44F(actor)` runs the state's **exit arm** — the same teardown the
   death reset runs, which is why an ordered actor lets go of a besieged
   sector;
4. one special case: order `5` with target `0x2201` aimed at the actor that is
   its own group's anchor becomes a **null order**, both fields zeroed;
5. `0x100094AA(actor, target)` resolves the target selector, and the answer is
   written to **both** `+0x178` and `+0x17A` — the working and the persistent
   target together;
6. `0x1000A5E5(actor, order)` enters the state;
7. `0x100086F6(actor)` rebuilds the merged transition list, so the next rule
   pass runs against the ordered state's rules.

### Two fields the orders write

**`+0x17E`, the order flags** — already modelled as
`mercs_sim::mission_runtime::AiActor::order_flags`. Every order but *Engage at
Will* clears it first, then:

| Order | Bits set |
| --- | --- |
| Attack (2) | `0x11` |
| Join Formation (5) | `0x11`, then `0x12` |
| every other | `0x12` |
| Engage at Will (3) | clears the low two bits and sets nothing |

**`+0x182`, engage at will.** The spawn path sets it to *the actor is **not** in
the player's group* (`0x10007FA1`), so **a lancemate spawns holding fire and
everybody else engages freely**. All four readers (`0x1000C23D`,
`0x1000C2C2`, `0x1000C394`, `0x1000C464`) sit in the sighting dispatch
`0x1000C0C2`, which sends a lancemate after what the group has sighted; the
reactive search itself never reads it. So a cleared flag means the actor is not
sent hunting. *Engage at Will* toggles it (`0x1000B6BA`); **Join Formation**
clears it (`0x1000B75B`). *Disengage* (order 8, `GoDirect` at selector
`0x2100`) leaves it alone and sets only `0x12`, which stops the reactive search
and the sighting dispatch through the low two order bits. *Engage at Will*
changes no state, which is why it is the one order with no spoken reply — it
is a standing permission, not a task. *Corrected 2026-09-24*: this said
*Disengage* clears it, and the table row above was labelled *Disengage*.

**Every order enters its state directly.** The command path `0x1000B57F` calls
`0x1000AF67` itself, saving what the actor was doing (`0x1000B727`) or, for
*Defend*, clearing the slot (`0x1000B70D`). It does not go through
`0x1000AE8F`, the wrapper that refuses when something is saved; only the record
change and the work assignment do. A player's order therefore reaches a
lancemate that is off on a chase of its own.

### A refusal that latches

The "allowed" flag is initialised **once, before the loop**, and inside the
loop it is only ever cleared. So the first candidate refused for standing at
formation slot `4` refuses **every actor after it in the same order**, and a
force-wide command can silently reach nobody.

This is the same shape as the transition rules' match flag, which
[ai-transition-rules.md](ai-transition-rules.md) records as *set once before
the loop and never cleared*. Two independent loops in this module have it.
Shipped incidence: unreachable today, because the leader branch that seats an
actor at slot 4 fires in **0 of the archive's 108 scenes** — but a campaign
lance with an aerotech reaches it. It does no harm there: his record is the last
of the launch file, so no actor of the group follows him
([hired aerotech pilots](hired-aerotechs.md)).

## Three oddities, each measured

- **`ALL_PT_MENU`, `PT_2_MENU` and `PT_3_MENU` are names without cases.**
  Actions 76, 77 and 78 exist in the action table at `0x10095148`, and all
  three index the key dispatch's **default** arm. The shipped `GAMEKEY.MAP`
  binds none of them. They are the shape of a menu that was reached another
  way.
- **`STARMATE_JOIN` and `STARMATE_REFORM` call the same handler**,
  `0x10007E55`. Two actions, two key bindings, one behaviour — so the menu's
  seven labels cover six behaviours.
- **`Engage at Will` is silent.** Its order code is `3`, whose arm assigns no
  report, so the lancemate obeys without answering. Every other order speaks.

## Go-direct, and an order that waits for a fight

Read 2026-10-23 for the owner's bet2scn1 note (wave 5, R15): the friendly
tank never moves toward the player before the three LBTs destroy it.
Both builds, the same code:

- **The work assignment** puts an actor in go-direct (state 8, *En
  Route*) at its record's bound target for a record of kind `0x20`,
  `0x100`, `0x200` or `0x400` (`0x1000C4C4`), drawing only on idle and
  following actors. The generic handler (`0x10009CD7`; the 8-bit build's
  `0x10006970`) resolves the target first (`0x1000A168`; 8-bit
  `0x10006CA0`, which writes the active handle and calls the resolver
  `0x10067668`; 8-bit `0x1004C890`) and **discards the answer**: recon,
  patrol and go-direct share one arm (`0x10009DB2`; 8-bit `0x10006A10`)
  that sweeps the torso, checks avoidance and drives the throttle law and
  the yaw on the shared solution at `+0xC0` (distance) and `+0xD4`
  (bearing), whatever it holds. The preferred distance is the marker's
  radius, raised to 100 where it is under 100 (`0x1000A18F`).
- **A marker whose slot word is zero** (marker `+0x00`, the `NAVP` record's
  `+0x18`) is rejected by the validator (`0x10066F01`; 8-bit `0x1004C280`,
  its table at `0x1017D600`) with `-3` (`0x10066F5D`; 8-bit `0x1004C2E4`)
  before it reads the marker's position or writes a solution (written only
  past every gate, `0x10067077`-`0x1006711F`). An actor sent there is never
  steered toward it; it drives on whatever was last written. bet2's marker
  0, "Nav Alpha" at the player's start (0, 1000) m, is one (both archives);
  the player's nav keys cycle through the same validator and reach marker
  6, also "Nav Alpha", in use, at (-90, -300) m.
- **A record change moves no actor holding a saved excursion**
  (`0x1000BA52` through `0x1000AE8F`; `ai_rules::enter_state_or_hold`). A
  unit that turned on whoever hit it keeps that fight when its group's
  next record comes.

**Corrected 2026-11-22 (`RULE` 107, ADR 0214).** Two statements in this
section were wrong, and `myb1scn1`'s escort is what showed it (the owner's
checklist 27: the Dragon "stands still and doesn't proceed to the next nav
point"). First, the refusal above reaches only an actor still in `target`
on a saved excursion, or in a state a player ordered: the rule evaluator's
own entry clears the saved slot (`ai-transition-rules.md`, *The entry
flag*), so an actor in `attack` has nothing saved and takes its group's
next record. This project kept the slot across those entries, which is how
a unit came to hold "a saved attack" through a whole fight. Second, the
selector `0x2100` does not expand to nothing: with no kind-`0x20` record it
is the first bound target of the group's record 0, its start marker
(`ai-targeting-and-navigation.md`). bet2's tank's home is `BET2ST41`, in
use, and resolves in both builds; the account below of where it stood and
why is this project's behaviour before `RULE` 107, not the original's.
`RULE` 66 is kept as built; whether it is still needed under 107 has not
been tried.

**bet2's tank** (group 4, a player-aligned `tanka` among three opposing
LBTs): record 1 fights them for 30 s; record 2 (kind `0x100`) sends it
direct to marker 9, in use, by the player's start ((27, 1063) m). At 31 s
it holds a saved attack on the other LBT, so it fights on; in the owner's
stage 11 flight it fled with its weapons gone at 35 s and was destroyed at
50 s, 770 m from him. After a won fight its table leaves it in go-direct at
the selector `0x2100`, which with no kind-`0x20` record expands to nothing
and reads as marker 0's family and slot: it stands there here, and drives
on a stale solution in both builds. **Since `RULE` version 66** (a
placeholder, both presets; the owner: "it needs to get moving towards Nav
Alpha", and "Both."), that group's go-direct record change clears the
saved excursion first, so the tank takes record 2 as it comes and drives
toward the player's start (`mercs_sim::bet2_tank`; `MERCS_TANK_DRIVE=held`
for both builds'). Since R15s it also fights on its way: an actor in
go-direct holds fire in both builds (their shared recon, patrol and
go-direct arm writes no trigger: 16-bit `0x10009DB2`, 8-bit `0x10006A10`),
and this tank's turret, turning all the way round, fires at its attacker
as it drives (`MERCS_TANK_DRIVE=ordered` for R15's silent drive). Its rear
armour takes its front's and both are four times its own
(`MERCS_TANK_ARMOUR=authored`). Its secondary objective, the
player's record 2 (a protect with no deadline), is completed only by
record 10, a control that marks it succeeded when record 5 (the three
LBTs destroyed) succeeds; the tank's death fails it.
See [ADR 0093](../decisions/0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md)
(a placeholder). Nine AI records in six other scenes send a group direct
to a marker not in use (mcc2, sig2, sig3, sig4, wol2, wol4); they are
listed there and left as both builds have them.

## Deliberately unresolved

- **Which registered panel the menu tree hangs from.** `0x1008AC88` holds the
  root pointer and **no instruction in the module names it**, nor any address
  within `0x1008AB00`–`0x1008AC90`; the tree is reached through a pointer chain.
  Panel `1` is what the key opens and is the obvious candidate, and that is not
  the same as having read the link. Discriminator: the writer that stores
  `0x1008AC88`'s containing structure into a panel node, or the panel draw that
  reads it.
- ~~**What `0x100A6C3C` distinguishes.**~~ Closed 2026-10-31: the network
  game's player count ([netmech.md](netmech.md)).

## Reimplementation

Nothing here needed designing: the labels, their order, the state, the status
vocabulary and the orders are all authored, and the `ALT` shortcuts drive the
same array the menu displays.

`mercs_sim::command_computer` owns the tables, the per-point state
([`LanceCommands`]) and the walk's refusals; `MissionRuntime::issue_order` is
`0x1000B57F` and `apply_order` is `0x1000AF67`, both delegating the state
entry to `mercs_sim::ai_rules` — which already had `enter_state_or_hold`,
`declares` and the follow-the-leader rewrite, because they were recovered from
the AI's own side first. `MissionRuntime::address_point` is `0x10007C6E`, the
check-in the report dispatch never produces.
`MissionRuntime::lance_point` is what the menu draws.

**Four decisions are this project's** and are recorded as such:

- **`b` opens it**, which is the shipped binding and the owner's choice.
- **The rows are picked by number**, `1` to `6`. The original walks its tree
  with `CTRL+F` keys; the numbers are the owner's design and they reach the
  same six orders through the same per-point state. While the menu is open the
  number keys are the menu's, which is where the throttle presets give way —
  `Esc` steps back out, as the authored footer says.
- **The `ALT` shortcuts are kept alongside**, because both halves write
  `0x1008AC90` and keeping them costs nothing.
- **The panel's layout is host-designed**: centred, over everything, drawn
  beside the message bar rather than inside a draw set. The menu **engine**
  that positions the original's panels is not recovered — only the tree it
  walks — so the position is not a claim about the original.

**`Attack My Target` and `Defend My Target` take the player's lock**, which is
what the HUD's box is drawn around and what the targeting keys select. With
nothing selected the order is **refused outright** rather than given with a
null handle: the original's `+0xDC` with no selection reaches the acquisition
search, a path not read here, and a lancemate sent at handle zero enters the
attack state aimed at nothing, has `TargetLost` succeed on the next rule pass,
announces a kill and stands still. That is not a hypothetical — it is what the
first flight of this menu did, because the aim was reading
`player_attack_target`, a per-tick transient set only on a tick the player's
weapons fired.

**The walk's latched refusal is reported rather than reproduced.** The
original's "allowed" flag never clears, so one candidate refused at the
leader's slot silences every actor after it; reproducing that would make a
force-wide order fail for a reason no player could see. It is unreachable in
shipped data and named in the hazards above.

*Change Formation* is built: the six names are positions in the load-order
template table, the choice is recorded and announced, and nothing walks —
because nothing in the module reads the per-group copy either.

## Related specifications

- [What a lancemate actually says](lancemate-voices.md)
- [Group placement and formations](group-placement-and-formations.md)
- [The player's command block](player-command-block.md)
- [The computer's messages](computer-messages.md)
