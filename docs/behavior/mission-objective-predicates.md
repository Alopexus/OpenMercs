# Mission objective predicates

Status: **the three per-target predicates, the control arms and the reach kind's
sequencing gate are confirmed from the evaluator and its callees; six previously
published readings are corrected here and each correction is named**

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Mission/objective update: `0x100421E6`
- Per-objective evaluator: `0x1004154A`
- Destruction predicate: `0x10040854`
- Discovery predicate: `0x100408E6`
- Proximity predicate: `0x10040A04` (single-player); `0x10040C74` is its
  networked counterpart and is **not** traced
- Squared-distance test: `0x10015760`
- Record eligibility, which is both the activation gate and the
  current-objective scan: `0x10041469`
- Dependency-slot test: `0x100413BF`
- `MTBL` loader, which is where the current-objective index starts at zero:
  `0x1003FCA0`
- Evidence type: `static`

[Mission and objective timing](mission-objective-timing.md) owns the clock, the
two deadline comparisons and the aggregation. This document owns what an
objective *asks*, and it starts where that one stops: with the two flags the
evaluator computes before its switch.

## What the evaluator computes, and in what order

Per objective, per pass:

1. If the objective's status is `5` or `6` it returns immediately. Those are the
   only terminal values it tests, so status `8` — see [protect](#protect) — is
   re-evaluated every pass.
2. If the dependency expression is not satisfied it returns.
3. On the **first** evaluation the current mission second is stamped as the
   objective's start. It is `-1` before that, which is what makes the expiry flag
   meaningless until the objective has activated.
4. The **target flag** is computed by the arm for the objective's kind, if it has
   one. It is initialised `true`, and only an arm that runs a per-target loop can
   clear it.
5. The **expiry flag** is `deadline < now - started`, false when either operand is
   negative.
6. A second switch on the kind selects a terminal status, or falls through to a
   tail where the target flag alone decides.

The **default of that second switch is load-bearing**, not defensive: a kind it
does not name completes with success on its first evaluation. See
[`bwd-mtbl.md`](../formats/bwd-mtbl.md), which specifies it.

**A record that bound nothing is answered on its first evaluation** (read
2026-10-22, wave 5's G13, in both builds). Each arm's per-target loop runs
`i < +0xEE`, the bound count, which the loader zeroes (`0x10040264`) and only
the registrar `0x1004045B` raises. With nothing bound no loop runs, so the
target flag stays 1 and the default arm `0x10042164` (8-bit `0x1002F946`)
writes status 5; the protect arm's "every target destroyed" flag, opened at
1 beside it (`0x10041557`, 8-bit `0x1002F248`), makes an unexpired protect
status 6 (`0x10042158`, 8-bit `0x1002F683`). The reach kind's gate is ANDed
in before the loop, so a gated reach still waits its turn. This project kept
such a record pending until `RULE` version 61 (a placeholder;
`mercs_sim::unbound_targets`, `MERCS_UNBOUND_TARGETS=pending` the control),
which held spa3scn1's and bet3scn1's ends: see
[mission-end.md](mission-end.md), *An end that never comes*. Version 61's
column answers every kind as both builds **but a protect**, which it asks
as one with nothing lost (a correction, the owner's: an optional objective
should not fail at the first second), and binds mcc7scn1's two POW
Barracks protects to the camp's three barracks, as the 8-bit build's
archive binds them (`unbound_targets::REBINDS`; ADR 0084).

**The records that decide on their first evaluation, measured** (wave 5's
G14, `mercs_app::objective_census`; every campaign scene flown idle under
both presets, which agree record for record, and the 8-bit build's archive
holding the same tables). Beside 393 bootstraps, the two scripted nukes'
effects and the controls (which decide on their activation by design),
**23 records decide at tick 1**, every one a success: 20 that bound nothing
(17 the player's, all hidden and optional; 3 other groups' first orders)
and 3 hidden reaches whose radius the player starts inside (mcc6's "Goto
Nav Chi", wol3's and wol5's triggers for group 1). None fails. Five classes:
an enemy the authors removed from the mission and still counted (its
resource kept only `REV` and `DTBL`: spa3, bet3, dou1, mcc4, mcc5, rec1,
sol3); an AI group's order released at once (an area of protect-only
buildings asked as a destroy: sig2, mcc1, bet3; a trigger the player starts
inside: wol3, wol5); a hidden record nothing depends on; one heard at once
(dom1's hidden discover of its Leader, whose registration carries no
discover bit: both builds' announcer, `0x10040FBE` / 8-bit `0x1002EDB0`,
plays a hidden record's sound and posts no words); and records meant to,
including the returns to a marker at the start, which decide at once only
if the pilot stands there when they are released. **A hidden record that
fails stays hidden in both builds** (nothing but the loader and the
visibility control writes `+0x74`); mcc7scn1's "Do not destroy POW
Barracks" is shown when it fails, a correction
(`mercs_sim::hidden_failures`, `MERCS_HIDDEN_FAILURES=authored` the
control). At the owner's word two bindings are corrected, both presets
(`unbound_targets::CORRECTIONS`, `MERCS_BINDING_CORRECTIONS=authored`):
dom1's Leader record is bound to the Leader whatever his registration's
mask and succeeds when he is inspected, and mcc4's POW Barracks records are
narrowed from the camp's 32 buildings to its three barracks, as the 8-bit
archive binds them. See ADR 0088.

## The three per-target predicates

Every one of them dispatches on the target handle's **family byte** first, and
the families do not answer alike. The families are `1` navigation marker, `2`
actor, `4` static world object.

### Destruction — `0x10040854`

| Family | Answer |
| --- | --- |
| navigation marker | **always false**; the arm returns zero without reading a flag word |
| actor | `flags & 0x0e` |
| static world object | `flags & 0x0e` |
| anything else | false |

**The mask is `0x0e`, which is three bits**: the two destruction bits and the
static lifecycle bit at `0x08`. A reading that tests only the destruction pair
un-destroys every static world object a mission asks about. The predicate takes
no group and no observer.

### Discovery — `0x100408E6`

Both halves are required, for every family:

```text
(flags & 0x20) != 0  and  (discovered_by & (1 << group)) != 0
```

`discovered_by` is a 16-bit word stored **two bytes past the flag word** on all
three families. The identification bit says the object was found; this word says
by whom. **Two groups can therefore give different answers about the same
target**, which is why the predicate takes the asking group's index.

The word is written by the proximity predicate's marker arm — see below — and
is one bit per group index.

### Proximity — `0x10040A04`

The predicate takes the asking **group** and resolves that group's **formation
anchor** through the same table the timed-order arm reads. It measures from that
one object. A group whose anchor index is negative answers false.

| Family | Centre | Radius |
| --- | --- | --- |
| navigation marker | the marker's stored position | its authored radius, or **20,000** when that is `<= 0` |
| actor | the actor's position | **20,000**, and only if `flags & 0x06 == 0` |
| static world object | resolved through `0x1005FC4F` | **20,000** |
| anything else | — | answers false |

Two things to keep:

- **The comparison is three-dimensional.** `0x10015760` is
  `dx² + dy² + dz² <= r²`, squared on both sides. A Mech high enough over a
  marker is outside it.
- **The actor arm's destruction test is the pair `0x06`, not the three bits
  `0x0e`** the destruction question uses. The two predicates mask differently and
  a shared constant between them would be wrong.

The marker arm has one side effect. When the asking group's **formation anchor
is the local player** — `0x10040BEA` reads the anchor out of
`group_table[group * 0x3C + 0x1024F5C0]` and compares it against `0x100AEA48`,
which holds the local player's actor index and not a group index — the anchor
carries flag `0x2000`, the marker has not already been marked, and the marker's
first word is nonzero, it sets the marker's `0x20` identification bit, ORs the
anchor's group bit into the marker's `discovered_by` word, and enqueues sound
`0xFC`. **That is one way a navigation marker becomes discovered.**

An earlier revision of this sentence called it *the only writer of a discovery
bit this trace reached*, and that is withdrawn: it was the only one **this**
trace reached, and the trace started from the objective evaluator. There are
three more, all in the sensor path's identification step `0x10067668` — one per
family — and the two that answer for an **actor** and a **static world object**
are triggered by the `INSPECT_TARGET` key. See
[the player's command block](player-command-block.md), *Every writer of a
discovery bit*. A discovery objective bound to a Mech or a building is
completed by inspecting it, which is why the key is required for several
missions.

## How each kind combines its answers

Read with the kind table in [`bwd-mtbl.md`](../formats/bwd-mtbl.md).

| Kind | Predicate | Combination | Terminal status |
| --- | --- | --- | --- |
| `0x0001`, `0x0002` | destruction | every bound target | success on all |
| `0x0008` | discovery | every bound target | success on all |
| `0x0020` | discovery | every bound target **and** every other objective in the group at status `5` | success on all |
| `0x0100` | proximity | **every** bound target | success on all |
| `0x2000` | proximity | every bound target answering **false** | success on all-outside |
| `0x0004` | destruction | see [protect](#protect) | `5`, `6` or `8` |
| `0x0000`, `0x0200`, `0x0400`, `0x0800` | none | — | success on expiry |
| the seven control bits | none | — | see [controls](#control-records-complete-themselves) |

Two of those rows correct published readings:

- **`0x0100` is "all", not "any".** Its description — "the player or a group actor
  reaches *a* bound target's proximity radius" — quantifies the *observer*, not
  the target. The arm loops every bound handle and requires each. No shipped
  reach objective binds more than one target, so the two readings agree on the
  archive and differ on any edited mission.
- **`0x2000` succeeds by being outside and never reports a violation.** The arm
  negates the proximity answer and requires all of them. Under the previous
  reading — "an actor inside one is the violation" — a group standing where it was
  placed violated the order on its first evaluation, and in `LUT4SCN1` that failed
  the player's star at second zero through the control record waiting on it.

`0x0100` also carries a **sequencing gate**, and it has its own section below.

### The reach kind's sequencing gate

A reach objective of a group that is **not the player's** requires one more thing
than its targets: the group's *current objective index* must be this record's.
The gate is ANDed into the target flag before the per-target loop, and the `&&`
is short-circuiting, so a gated record never calls the proximity predicate at
all — which matters, because that predicate is the only writer of a discovery
bit. A gated reach objective does not discover its markers.

```text
if group != player_group and not networked:
    target_flag &= current_objective[group] == this_record
```

The arm's second condition selects the single-player predicate `0x10040A04` over
the networked `0x10040C74`. The networked path is not traced, so the
reimplementation carries only the player-group half.

**Where the index comes from.** It is recomputed at the end of every group's
pass — after the records are evaluated and after the group is aggregated — by
`0x10041469`, which answers three questions in this order:

1. is the record's status `5` or `6`? then **no**, before anything else;
2. is its kind exactly `0x10`? then **yes**, unconditionally; otherwise
3. does its dependency expression pass?

and the scan takes the first record answering yes whose kind carries no bit in
`0xFFFF0000`. A group with no such record holds `-1`.

**The first of those three is the one a summary drops, and dropping it disables
the whole mechanism.** Every group's record 0 is a bootstrap, and a bootstrap
answers yes to (2) unconditionally and forever — so a scan without the terminal
test returns `0` for the entire mission, the gate never opens for any other
record, and all 137 shipped reach objectives it governs become unsatisfiable. It
is the *succeeded bootstrap dropping out* that lets the index advance at all.
Note also that this is not "the first active record": a pending record whose
expression has just come true answers on the same pass it activates.

**Before the first pass** the index is `0`, not `-1`. The `MTBL` loader at
`0x1003fca0` stores zero into the group's slot as the last thing it does, and the
first pass reads that before recomputing anything. Record 0 being a bootstrap in
every shipped group is what makes the difference unobservable on the archive.

**How much of the archive it governs**, since a rule with no subjects is not a
rule: of 483 shipped reach objectives, **137 across 35 scenes** belong to a group
the gate sequences and **346** are the scene's player group's and exempt. None is
in a scene nominating no player group. `mercs-assets`'
`the_reach_sequencing_gate_governs_shipped_objectives` is the count, and it is
also why the soak does not move — `LUT4SCN1`'s reach objectives are its player
star's.

Implemented as `MissionState::reach_sequencing_blocks` and
`MissionState::eligible_objective`, over `MissionState::current_objective`.

### Protect

The `0x0004` arm computes two flags over its bound targets: one that no target is
destroyed, and one that every target is.

```text
if expired:
    none destroyed -> 5          # surviving the deadline is the success
    otherwise      -> 6
else:
    any destroyed  -> 6 if this is the player's group, else 8
    all destroyed  -> 6
```

Status `8` is therefore the **non**-player case, and an earlier note in the Stage
7 handover had it the other way round. It matters twice: the evaluator's terminal
test is `5 || 6`, so an objective at `8` keeps being re-evaluated; and the group
aggregation counts `6` **and** `8` as failure.

## Control records complete themselves

Each of the seven control bits has its own arm, and every one of them performs
its operation and then marks **its own record** successful in the same step. A
control record asks nothing of a target and carries no deadline it could expire
on: its dependency expression is its trigger, and applying is its completion.

| Kind | Operation | Guard |
| --- | --- | --- |
| `0x010000` | set the target group's status to succeeded | target group in range |
| `0x020000` | set the target group's status to failed | target group in range |
| `0x040000` | toggle the target objective's visibility byte | group and record in range |
| `0x080000` | set the target objective to failed, stamping its completion second | in range **and** the target's status is neither `5` nor `6` |
| `0x100000` | set the target objective to succeeded, likewise | as above |
| `0x200000` | reset every record of the target group and the group itself | target group in range |
| `0x400000` | reset the target record | group and record in range |

**A guard that fails leaves the control record running.** The `cVar7` local stays
at `3`, so the record stays active and is retried on the next pass — it is not
failed. For the two objective-status arms that means a control whose target
reached a result first never completes at all.

The two group-status arms carry no such test and **overwrite a group that has
already resolved**.

This is what the completability criterion turned on. `LUT4SCN1` group 0 —
"Destroy all enemy 'Mechs" — has six mandatory records, and only three of them
take a world answer:

```text
0  bootstrap                       succeeds on first evaluation
1  destroy lut4ens1   (optional)   world
2  destroy lut4ens2   (mandatory)  world
3  destroy lut4ens3   (mandatory)  world
4  control, all of 1/2/3 succeeded -> mark record 7 successful
5  protect lut4are1   (mandatory)  "Defend Luthien City"
6  control, 4 complete             -> mark record 5 successful
```

Record 5 binds a static world object and is never satisfiable by the protect
predicate within the mission; record 4 grants the unreachable nav point at record
7, and record 6 grants record 5. Every mandatory record then holds status `5` and
the star aggregates to success. A reimplementation that leaves a control record
pending cannot finish this mission — or any of the 446 shipped control records'
missions — no matter how well it is played.

Note also that record 4's dependency set includes record 1, which is authored
**optional**. Whether an objective counts toward the star result and whether
another record depends on it are different questions about the same record.

**One table leaves its protect unclosed.** Of the 68 campaign scenes, 18 author
a mandatory protect with no deadline in the player's group, and 17 close it with
a control as `LUT4SCN1` does. `GRA5SCN1`'s record 3 (protect static 0, hidden)
is closed by nothing: with its building identified (record 1) and the three
Mechs destroyed (record 2) the group never aggregates under both builds' rule.
The 16-bit archive's table was read; the 8-bit build's was not.
Measured on 2026-12-19 (the client's `gra5_ending_tests`); both presets close it
under `RULE` 144 (ADR 0293; Classic too by the owner's word).

## Ordering

The mission update walks groups in index order. For each group it evaluates every
one of that group's records in record order, **then** aggregates that group's
status, **then** recomputes its current-objective index.

Two consequences:

- **A control applies inside the pass**, so a record visited later in the same
  group sees it. The whole `LUT4SCN1` chain above resolves in a single pass.
- **Records of a group that has already resolved are still evaluated.** Only the
  aggregation is gated on the group still running, so a control record in a
  finished group still acts on what it names.

Group aggregation, for a group whose status is still `0`:

```text
every mandatory record at status 5            -> group succeeded
any mandatory record at status 6 or 8         -> group failed
group deadline > 0 and elapsed >= deadline    -> group timed out
```

The mandatory test reads an `int` at `+0x75` of the runtime record. The
success branch is taken when **no mandatory record disagrees**, so a group with
no mandatory records at all succeeds on its first pass. The reimplementation
refuses that vacuous success and is deliberate about it; see
`mercs_sim::mission::star_result`.

**Where the word comes from** (read 2026-10-21, wave 5's G12, in both
builds). The materialiser writes `+0x75` as the serialized requirement byte
(`MTBL` record `+0x2F`) `== 'M'` (16-bit `0x1003FF49`, 8-bit `0x1002E108`),
and the visibility byte `+0x74` apart from it as `+0x2A == 'V'` (16-bit
`0x1003FF13`, 8-bit `0x1002E0F5`); nothing else writes `+0x75` in a
single-player game (the 8-bit build's `0x1001748F` is the network
replication handler). The 8-bit aggregation (`0x1002FB3A`-`0x1002FBCB`) is
the 16-bit one's (`0x1004226F`-`0x10042351`), and both latch the end
on the player's group alone (16-bit `0x100423EE`, 8-bit `0x1002FBE5`). So
**a record authored mandatory and hidden holds the end** until it
succeeds, shown to the player or not. `mcc1scn1` authors one that the
player is shown only through an optional record: group 0's "Rendezvous with
Rebel Mech at Nav Beta" (record 5, a reach of `mcc1nav2`, mandatory and
hidden), which records 1 and 2 swap into view with "... at Nav Alpha"
(record 4, optional and shown) once either, or the hidden reach of
`mcc1gou1` (record 3), completes. A player who skips the meeting completes
both shown primaries (records 10 and 15) and the mission runs on, Nav Beta
alone holding it (the owner's stage 9 flight; `mcc1_ending`, the archive
test). **A correction in both presets** (the owner's "So classic needs the
fix too."): `mercs_sim::objective_repairs` takes that record as optional,
`RULE` version 52 (a placeholder), `MERCS_OBJECTIVE_REPAIRS=authored` the
control. The census of every scene with an optional objective
(`mcc1_ending::the_optional_objectives_census`, 64 scenes) changes no other
scene. Four more have the shape by the census's test (sig3's and sig4's
"New Dust-Off: Nav Beta", spa1's "Defend Engines", spa2's "Destroy Boarding
Harpoons"), but **flown, each is shown whenever it holds the end**: a
revealer the census counts as optional is an optional timer (spa1's at
250 s, spa2's at 40 s) or a record the pirate DropShip's group grants once
it has waited at Nav A (sig3's and sig4's `gou8`, a marker no pilot can
reach), and each completes in every flight that needs it
(`objective_endings`). A record's requirement and its revealer's are
different questions about the same table; a revealer that is a timer or
another group's control is not a choice the pilot can skip. Those four are
left as authored. See [ADR 0078](../decisions/0078-mcc1-ends-without-the-meeting-an-ammunition-explosion-credited-three-dropships-unseen.md).

## Reimplementation

`mercs_sim::objectives` owns the three predicates and the family dispatch,
`mercs_sim::targets` owns the combination, and `mercs_sim::mission` owns the
arms, the ordering, the aggregation and the sequencing gate. The world supplies
positions, flags and the discovery word; the group supplies its index and its
anchor, as `objectives::Observer`.

The gate is the one rule here that is neither a predicate nor a clock, and it
lives entirely in `mission` because both of its halves are mission state:
`MissionState::current_objective` holds the per-group index,
`eligible_objective` recomputes it at the end of each group's pass, and
`reach_sequencing_blocks` answers before the world is asked at all.

**One Enhanced departure sits above the evaluator**, never in it:
`mercs_sim::disable_on_leg` grants a *disable objective* (a placeholder
record its `0x100000` controls grant on another group's timed-out waypoint
legs and its `0x80000` controls fail on a destroy record; rog1scn1's group 0
record 6, "Disable Rogue Mech", is the only one shipped) the moment its
living target loses a leg, before the pass, with the control arm's guard
and stamp. Classic keeps the rule above: the original grants it only when
a leg's deadline runs out, which the 8-bit build's evaluator confirms (the
control arms at `0x1002F838` and `0x1002F898`, the strict expiry at
`0x1002F623`, the dependency slot test `0x1002F0E0` reading relation 3 as
status 6). See [ADR 0056](../decisions/0056-a-disable-objective-on-a-lost-leg.md).

`crates/mercs-app/tests/integration/soak.rs` drives one shipped mission's destruction
objectives and asserts the star reaches success through the control chain, and
walks a group's anchor onto an authored marker to complete a reach objective —
that group being the player's, and so exempt from the gate.

## Related specifications

- [BWD containers and MTBL mission tables](../formats/bwd-mtbl.md)
- [BWD objective target registration](../formats/bwd-objective-targets.md)
- [Mission and objective timing](mission-objective-timing.md)
- [Sensor contacts and target lock](sensor-contacts-and-target-lock.md), for the
  flag vocabulary these predicates mask
