# Group placement and formations: where an actor is placed

Status: **the chain is confirmed end to end — an actor is never placed
individually, a group is placed at a navigation marker and every member derives
its position from a formation slot; the marker's heading field is settled and
closes an open item elsewhere, and so is the objective activation the binding
depends on**

## Source identity

| Boundary | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Producer | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Corpus | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

This table is complete: those are the only two files this document rests on.
Evidence type is `static` plus a read-only full-corpus scan. Preferred addresses
apply only to the module hash above. No original record, payload, listing or
decompiler output is stored in this repository.

## The result

Four hypotheses about where a `GPS\0` actor-spawn record keeps its coordinate
were eliminated, and the fifth question — which include carries the transform —
was the wrong question too. The record has no coordinate because **actors are
not placed individually at all.**

> A **group** is placed, as a unit, at a **navigation marker**. Every actor in
> the group takes its position from a **formation slot** expressed in the frame
> of one designated member, the group's **formation anchor**.

That is why the spawn record's numeric region is 28 bytes with a widest halfword
of 20,000 against a world reaching 4,000,000, why all 469 spawns sit at block
depth zero, and why a spawn-bearing resource is a roster rather than a world. A
roster names *who*, and nothing about *where*; where is a mission property.

## The chain

Four steps. Each is traced, and the last one is the one that carries the
coordinate.

### 1. A spawn joins a group and may claim its anchor

The `GPS\0` handler reads the group index from `+0x0C`, clamps it against the
sixteen-entry runtime group table, and appends the new actor to that group's
member array. `+0x0D` equal to exactly `1` additionally makes the actor the
group's **formation anchor**. The full record map is in
[BWD actor spawn records](../formats/bwd-actor-spawn.md).

Slot assignment happens here and has two branches:

| Condition | Slot | Member array |
| --- | ---: | --- |
| the actor's class is 2 or 8, its group is the player's group, and the group has no leader yet | `4` | written at index 4, leader flag set |
| otherwise | the group's current member count | appended, count incremented |

This table is complete for the handler's two branches. The slot is stored on
the actor at `+0x0C` and is what indexes the formation — and what a lancemate's
report is addressed to; see [lancemate voices](lancemate-voices.md).

**An earlier draft of this section said the player's Mech sits at slot 4. It
does not, and the class is what refutes it.** The leader branch's class test
reads the actor's `+0x00`, the same raw actor class the kill announcement
dispatches on, where **1 is every Mech** and 2 and 8 are aircraft and
dropships. A player flying a Mech is class 1 and takes the ordinary branch, so
the player's own Mech is the **first appended member of its group, at slot
`0`**, and the wingmen fill 1, 2, 3. Slot 4 belongs to an aircraft or a
dropship in the player's group, and **no shipped scene has one**: the leader
branch fires in 0 of the archive's 108 scenes, measured by resolving every
spawn's chassis class against its `GP\0\0` chunk.

That reading is corroborated from the other end. The `ADDRESSEE` table a
lancemate's report would be spoken with holds exactly three records — *All
points*, *Point 2*, *Point 3* — so the player is Point 1 at slot 0, the first
wingman is Point 2 at slot 1, and the second is Point 3 at slot 2.

The assignment is guarded by `slot < 8` and silently does nothing when it fails,
so a ninth member of a group keeps whatever slot it already had.

### 2. `STAR` gives the group a formation template

The `STAR` loader at `0x10070145` writes each group's team identity and
allegiance and resolves its formation name into the compiled template table,
copying the winning template into **group-local mutable storage**. Two override
hooks sit in that path: one substitutes a name for the player's group and one for
every other group, and both are module-scope values rather than authored ones.

The template is a relative arrangement — see
[BWD formation tables](../formats/bwd-formation-tables.md) — so it arranges a
group without anchoring one. That is the half of the answer `STAR` supplies, and
on its own it is not enough.

### 3. Marking the anchor rebases the template onto it

Setting a group's anchor does more than record an index. It reads the anchor's
own slot, takes that slot's X and Z offsets, and **subtracts them from all eight
slots** of the group's copy of the template. After it, the anchor's own offset is
exactly `(0, 0)` and every other slot is relative to the anchor.

The rebase is a **uniform translation of all eight slots**, so it composes
additively: a second anchor assignment rebases the already-rebased storage onto
the new anchor, re-anchoring back onto the first restores the authored offsets
exactly, and rebasing twice onto the same slot is a no-op. The template table
itself is untouched; only the group's copy moves.

An earlier draft of this section claimed the operation was irreversible. It is
not, and the arithmetic is what refuted it — a test asserting the claim failed. It
is recorded because "the group's copy has lost the authored values" is a plausible
thing to believe about a mutation performed in place, and it is false here.

Passing `-1` clears the anchor rather than rebasing anything.

### 4. Mission start places every group at a marker

At mission start the simulation walks all mission groups and, for each, calls the
placement path at `0x10040733`. That path reads three bytes of the group's
mission record:

| Field | Meaning |
| --- | --- |
| `+0x128` | the number of targets bound to the group's **objective 0** |
| `+0x129` | the low byte of objective 0's **first bound target handle** |
| `+0x12A` | the high byte of that handle, that is its family |

This table is complete for the fields the placement path reads. The three are not
group-header fields — the mission group record's header is `0x3A` bytes and these
lie inside objective 0, whose bound-handle count is at objective `+0xEE` and whose
40-entry handle array starts at objective `+0xEF`. See
[BWD `MTBL` mission tables](../formats/bwd-mtbl.md) for the runtime tiling.

When the count is nonzero and the family byte is `1` — the navigation-marker
family, `0x0100 | slot` — the handle's low byte is a marker slot, and the group is
placed at that marker:

| Placement argument | Source |
| --- | --- |
| X | marker `+0x18` |
| Y | marker `+0x1C` |
| Z | marker `+0x20` |
| heading | marker `+0x14`, the authored `16.16` quantity |

Which objectives can hold a bound marker is not open: an objective becomes
bindable only once its **symbolic key has been activated**, which happens at the
top of every dispatcher entry with the enclosing resource's name and again after
an `MTBL` with the reserved key `$`. Registration is additionally short-circuited
on the activation having matched something, so a resource whose name activates no
objective registers nothing at all. See
[BWD objective target registration](../formats/bwd-objective-targets.md).

**Placement happens unconditionally.** The coordinates are initialised to zero
and only overwritten when the test above passes, and the call is made either way,
so a group whose objective 0 binds no marker — or binds something that is not a
marker — is placed at the world origin facing zero. The path returns whether it
found a marker, and its caller ignores the answer.

**The pass walks every group, the player's included**, which this project did
not reproduce: `mercs_assets::mission_runtime` gave each AI actor its group's
placement and left the player's Mech at the origin. It is behind
`StandIns::place_player_at_spawn` (`MERCS_PLACE_PLAYER=1`) rather than fixed,
because turning it on costs one scene's AI its engagement — the entry at the
head of the earlier project notes has the measurement and
the decision it wants.

**The placement writes the marker's height and asks for no ground**, in both
builds (read for wave 5's stage 8, `stage8-gra1-spawns-sides.md` in the
coordinator's research): 16-bit `0x10040733` passes the marker's `+0x1C` to
`0x1002A44B`, which stores the anchor's `X, Y, Z` and heading at
`+0x50..+0x60` and gives every member the same `Y` through `0x1002A57C`,
`0x1005A79B`, `0x1005AACC` and `0x1005AF3D`; 8-bit `0x1002E5C0` into
`0x1001DFE0` stores `Y` to `+0x54` for every member. Neither calls the support
query, and the physical update runs from the first frame, so a group whose
marker stands above its ground falls until it lands
([primary Mech movement](mech-movement.md)). Titanium's archive raised the
enemy markers of `gra1`, `gra2`, `gra4`, `iva3` and `mou1` by 200 to 300 m
over the 1997 8-bit archive's, and the 40 `mis` scenes' player start from 0
to 100 m; this project's runtime counts 151 actors and players more than the
ground-follow band up, 148 of them more than 3 m, in 63 of the 108 scenes
(the archive test `spawn_ground`). **This project sets them down** in both
presets since `RULE` version 46 (wave 5's G10, a correction:
`mercs_sim::spawn_drop`, ADR 0067, a placeholder); `MERCS_SPAWN_DROP=fall`
and every recording made before keep the original's drop.

**Nor does it test a collider**, so a marker inside a building places its
actor inside it (the same four callees, `0x1001DFE0`'s likewise). Five do
in the archive (R11's census, `mercs-app`'s `spawn_beside`): bet4's Armored
Scout and SRM Carrier, bet2's Rebel Jenner, bet3's and bet5's Rebel
Panther, 6.6 to 14.6 m inside a building's box. The first step's swept
query then begins inside that box, finds no entry face and takes its normal
from the box's centre, so the actor leaves through the wall facing away
from it when it first moves (bet4's two at 6.4 and 7.3 s); the Panthers,
which do not move in the first 30 s, stay inside. **This project puts
each beside its building** in both presets since `RULE` version 54 (R11, a
correction: `mercs_sim::spawn_beside`, ADR 0080, a placeholder; none of the
five is ordered to wait hidden), on the first step, before the settle above,
at the nearest clear spot, facing as authored; `MERCS_SPAWN_PLACEMENT=authored`
and every recording made before it keep the authored start.

**Nor does the support lift a start out of a solid deeper than its band.**
A marker under a terrain sheet's or a solid's surface places its actor
inside it, and the support lifts it onto that surface on its first update
only within ten metres of its feet. On Titanium's archive sig3's player
starts 13.1 m inside the hill `TL1WHAMO` (the 1997 8-bit archive's marker
stands 255 m east, outside it), and seven AI actors in dom1, out1, out3
and tra1 start 12 to 49 m under the hill or mountain they stand in
(the archive test `start_inside`); each walks out through the faces it is
behind, the swept query meeting a face only from the side it faces. **This
project moves each clear** in both presets since `RULE` version 60 (R12, a
correction: `mercs_sim::spawn_clear`, ADR 0086, a placeholder): to the
nearest spot clear of every collider, on the ground the support holds it
on there, facing as authored; a scripted nuke's anchor is never moved. The
same version stands R11's starts beside a building out in the middle of
the road in front of the face they leave by (at most 30 m), bet3's Panther
in its main road. `MERCS_SPAWN_PLACEMENT=beside` and every recording made
before version 60 keep R11's rule alone.

## The placement arithmetic

Placing a group at `(x, y, z, heading)` does this:

1. Write `(x, y, z, heading)` onto the **anchor** actor's stored placement.
2. For every actor whose group index matches, in **actor-index order**:
   - if the actor *is* the anchor, take its stored placement verbatim;
   - otherwise take its formation slot's `(offset_x, offset_z)`, transform the
     point `(offset_x, 0, offset_z)` by the **anchor's composed world matrix**,
     and take the slot's heading;
   - push the result into the actor's world object as position
     `(result_x, y, result_z)` and rotation `(0, heading, 0)`, then recompose;
   - store the same values back onto the actor.

Three properties of that arithmetic are worth stating separately, because each is
a place a reimplementation would naturally differ.

- **Y is the group's, not the member's.** The transform produces a Y and it is
  discarded; every member is given the marker's Y. The formation is strictly
  planar.
- **The heading is not composed with the anchor's.** The member's facing is the
  formation slot's authored heading, absolutely, while the member's *position*
  offset is rotated by the anchor's heading. The asymmetry is what the code does;
  it is not a transcription slip, and reproducing only the intuitive half would
  rotate a formation's positions without rotating the Mechs standing in them.

  This one was read off the **instructions** rather than the decompiler, because
  it is exactly the case the project's own caution names: the meaning turns on
  argument order into a float-taking call. The pushes confirm it — the rotation
  builder receives `(0, slot_heading, 0)` with nothing added.

  There is a second, independent argument, and it is the stronger one. The anchor
  and the non-anchor paths write the **same field through the same call**, and the
  anchor's value is the marker's heading, which is unambiguously absolute. A
  quantity cannot be an absolute heading on one path and an offset on the other.
- **The transform includes translation.** It is a full affine transform of a
  point by the anchor's world matrix, so the anchor's position arrives through it
  rather than being added afterwards.

**Both builds do this in one frame, the archive's** (read in both for wave
5's R14: 16-bit `0x10040733` -> `0x1002A44B`, the slot at `0x1002A57C`
turned at `0x10031730` by the rotation `0x10031EC9` builds, whose yaw-only
arm writes `m0 = m8 = cos`, `m2 = sin`, `m6 = -sin`; 8-bit `0x1002E5C0` ->
`0x1001DFE0`, the slot at `0x1001E0E0` turned at `0x10023A20` by
`0x100240B0`'s rotation, the same arm in 2.29 fixed point; the `NAVP` and
`FTBL` loaders store the marker and the slot as read, nothing negated).
**This project's scene is that frame mirrored in `Z`**, and since
`3383afee` (2026-09-12) it takes each marker into it (`Z` negated, a
heading `h` to `180 - h`). Mirrored, both builds' member is the slot with
its `X` negated turned by the converted heading, facing `180 - s` of the
slot's `s`, so the slot goes into the scene's frame with its marker
(`mercs_assets::instantiate::slot_in_scene_frame`, in both presets since
`RULE` version 64, R14, ADR 0091, placeholders). Until then the archive's
slot was turned by the converted heading: **137 members in 51 scenes stood
mirrored across their group's facing**, `2 |x|` from both builds' point,
**142 in 49 faced otherwise**, and every campaign wingman sat in a
mirrored seat (gra3's DL Flashman 1,200 m east of the wreck's other half
both builds put it in). `MERCS_FORMATION_FRAME=before` and every recording
made before version 64 keep that misread.

## The re-slot pass

A separate path recomputes a group's slots from its current membership: the
anchor takes slot `0`, every other live member takes `1`, `2`, `3`… in member
order, and then — if the group has a leader — the leader's slot is overwritten
with `4`. Only members whose class is `1` and whose flag word has neither of bits
`0x02` and `0x04` set are counted, so casualties and excluded members are skipped.

If the group has no anchor, this path selects one first, choosing the first live
member that is not the current anchor.

## Runtime state, for a reimplementation that has to match it

Group table: **16 entries of `0x3C` bytes**. This table is complete — the seven
fields tile the record exactly.

| Offset | Type | Role |
| ---: | --- | --- |
| `+0x00` | `i32` | formation anchor's actor index; `-1` for none |
| `+0x04` | `i32` | member count |
| `+0x08` | `i32` | leader flag |
| `+0x0C` | `i32` | team identity, from `STAR +0x00`; also the camouflage key |
| `+0x10` | `i32` | zeroed by both authoring paths; no recovered reader |
| `+0x14` | `i32` | allegiance, from `STAR +0x04` |
| `+0x18` | `i32` | index of the formation template this group resolved |
| `+0x1C` | `i32[8]` | member actor indices; **index 4 is the leader's slot** |

Formation storage: **16 entries of `0x70` bytes**, laid out exactly like a
template — a `0x10`-byte name followed by three arrays of eight floats: X, Z, and
heading. The name is carried along by the copy and is not consulted again.

Template table: **32 entries of `0x70` bytes**, filled by `FTBL` chunks in load
order. A `FTBL` arriving when the table is full is refused and the load
continues, so the last templates of an over-large closure are silently absent.

## Corpus results

Reproduced over the whole `BWD` group of the archive by
`crates/mercs-assets/tests/integration/corpus_group_placement.rs`, through independently
written readers.

### The anchor flag

| Measurement | Value |
| --- | ---: |
| spawn records | 469 |
| rosters containing at least one | 316 |
| records with `+0x0D == 1` | 316 |
| rosters with exactly one anchor | 316 |
| rosters with none or more than one | 0 |
| anchor's position within its roster | **0 in all 316** |

This table is complete. A byte that is set in exactly one record per roster and
always in the first is not a coincidence, and it is the strongest single piece of
corpus evidence for the reading.

It also makes one defect unreachable. Members are placed in actor-index order and
read the anchor's *composed* matrix, so a member created before the anchor would
be transformed by the anchor's stale matrix. Because every anchor is its roster's
first spawn, no shipped roster reaches it.

### Roster sizes, against the leader slot

| Spawns in a roster | Rosters |
| ---: | ---: |
| 1 | 195 |
| 2 | 96 |
| 3 | 20 |
| 4 | 3 |
| 5 | 2 |

**This table is complete**, and the largest matters: the leader is written at
member index 4 while ordinary members are appended from zero, so a roster of six
would put an ordinary member on the leader's entry. Five is the maximum, so the
collision is unreachable in shipped data.

### The role byte and the group index

| `+0x0E` | Records |
| ---: | ---: |
| `0` | 5 |
| `2` | 464 |

**This table is complete.** Only five shipped spawns select their group as the
player's, so in the general case the player's group is established by something
other than a spawn record. `+0x0F` is `0` in all 469, consistent with nothing
reading it, and the two bytes after the second label are zero in all 469.

Authored group indices span **0 through 11**, with no record needing the
out-of-range clamp. That range is exactly the range `NAVP +0x1E` spans, which is
independent corroboration that the two fields index the same namespace.

### Formations

| Measurement | Value |
| --- | ---: |
| `FTBL` chunks | 34 |
| resources containing one | 20 |
| distinct template names, case-folded | 24 |
| templates with 5 slots | 33 |
| templates with 8 slots | 1 |
| distinct formation names `STAR` records use | 17 |
| names used with no template anywhere in the archive | **1** |
| names defined more than once | 5 |

The one unresolved name is `line`, used by a single `STAR` record. The lookup
fails silently and leaves the group's formation storage as it was found, so every
member of that group takes the anchor's own offset and they stack. This is an
authoring defect in shipped data; a reader must neither resolve it by guessing
nor refuse the mission over it.

The five duplicated names are `bridge` and `elm` twice, `platoon` four times,
`sline` five times, and `wait` twice. The loader appends and the lookup takes the
**first** match, so a later duplicate is shadowed rather than merged — the same
shape as the AI rule table's duplicate handling.

### Assembling every scene

The chain above is not only traced; it is exercised by every mission in the
archive. `crates/mercs-assets/tests/integration/corpus_mission_groups.rs` closes each of the
108 `STAR`-bearing scenes over its includes, in ingest order with repeats retained,
and assembles the groups.

| Measurement | Value |
| --- | ---: |
| scenes | 108 |
| scenes with at least one populated group | 108 |
| populated groups | 418 |
| members across all closures | 572 |
| groups with members and no anchor | **0** |
| spawns needing the group clamp | 0 |
| groups exceeding their eight slots | 0 |
| rosters appending onto the leader's member entry | 0 |
| templates refused for the 32-entry capacity | 0 |

Members per populated group: 296 with one, 97 with two, 20 with three, 3 with
four, 2 with five. **This table is complete** and sums to 418.

The member total exceeds the archive's 469 spawn records because ingest retains
repeats: a roster included by two scenes, or twice by one, is loaded twice and
creates its actors twice. That is the behaviour, not double-counting.

#### Objective 0 binds a marker in every single case

| Measurement | Value |
| --- | ---: |
| populated groups examined | 418 |
| whose objective 0 key registers a navigation marker in the same closure | **418** |
| with no mission table for their group index | 0 |
| whose objective 0 key binds nothing by design | 0 |
| unmatched | 0 |

**This table is complete, and the result is unanimous.** Every populated group in
every shipped scene has an objective 0 whose authored symbolic key is a key under
which that same closure registers a navigation marker. The chain is the ordinary
case rather than a special one, and 418 of 418 is much stronger evidence for the
reading than the arithmetic alone.

#### Three groups load with no formation, for two different reasons

A closure only has the templates it loaded, so an unresolved name splits in two
and reporting the cases together would hide one:

| Name | Groups | Case |
| --- | ---: | --- |
| `line` | 1 | defined by no `FTBL` anywhere in the archive |
| `Star` | 1 | defined in the archive, **not included by that closure** |
| `nuke` | 1 | defined in the archive, **not included by that closure** |

**This table is complete.** The second case is the one an archive-wide join hides:
a name can resolve across the archive and still fail at load, because the runtime
template table only ever holds what the closure put in it. Two of the three groups
have more than one member and therefore stack every member on the anchor —
`lut3scn1` group 1 and `med1scn1` group 2. 120 of the 122 multi-member groups
spread.

A reimplementation must neither resolve these by reaching outside the closure nor
refuse the mission over them.

### The formation slot heading, and what it means in play

| Measurement | Value |
| --- | ---: |
| slots across all 34 `FTBL` chunks | 173 |
| with a nonzero heading | 40 |
| templates with at least one nonzero heading | 12 |
| values that are whole multiples of 65,536 | **173 of 173** |

**This table is complete.** The authored set is seven values: 0, 52, 90, 104, 180,
208 and 270 degrees. All 173 being exact multiples of 65,536 confirms the divisor
a third time, by the same argument as the `BLKX` rotations and `NAVP +0x14`.

The consequence is blunt and worth stating on its own: **133 of 173 slots author
zero**, and because the heading is not composed with the group's, every member in
one of those slots faces world `+Z` however the group was turned. A lance placed
at a marker facing 180 stands with its anchor facing 180 and its wingmen facing 0.
That is what the recovered code does, and it is visible in a render rather than
hidden in a count. (In the archive's frame; in this project's scene the
anchor faces `180 - 180 = 0` and the wingmen `180 - 0 = 180`, still the
opposite way, since version 64.)

The twelve templates that do author headings are suggestive of the same reading:
alongside `ring` and `spread`, they include `mcc2tur1` and `mcc2tur2` — two
mission-specific turret formations whose angles are 52, 104 and 208. Odd angles
authored per slot for named emplacements are what an absolute facing looks like.

### The marker heading field

| Measurement | Value |
| --- | ---: |
| markers | 966 |
| with a nonzero `+0x14` | 422 |
| distinct values | 21 |
| values that are whole multiples of 65,536 | **966 of 966** |

**All 966 are exact multiples of 65,536**, which independently confirms the
`1/65536` divisor by the same argument the `BLKX` rotations settle it with: a
wrong divisor would not produce integers. As degrees the authored set is `0`, `1`,
`30`, `35`, `40`, `60`, `90`, `100`, `110`, `120`, `122`, `130`, `160`, `180`,
`225`, `245`, `270`, `290`, `300`, `320` and `1800`.

This closes an open item in
[BWD navigation markers](../formats/bwd-navigation-markers.md), which recorded
`+0x14` as authored, divided by `65536`, read by exactly one HUD path, and not
supported well enough to name. The placement path is a second consumer and it
settles the role: **the field is the heading a group faces when it is placed at
the marker.** The two consumers agree, and 422 shipped markers exercise it.

`1800` degrees is five full turns and is congruent to zero. It is recorded rather
than normalised, because whether the runtime reduces it is a property of the
rotation builder and not of this field.

## The second spawn name closes a separate open question

The spawn record carries two names: a chassis `BWD` at `+0x24` and an eight-byte
name at `+0x2D` that the resource opener never sees and that model selection
receives alongside the first.

| Measurement | Value |
| --- | ---: |
| distinct `(first, second)` pairs | 91 |
| first names that are `BWD` symbols | **91 of 91** |
| second names that are `MEK` symbols | **91 of 91** |
| pairs whose first three letters agree | 23 of 91 |

**This table is complete.** The binding from a `MEK` configuration to its chassis
`BWD` was recorded as unrecovered, with a three-letter-prefix heuristic as the
best available approximation. It is authored, per spawn, in this record. The
prefix heuristic agrees on 23 of the 91 shipped pairs and would be wrong about
the other 68, so it must not be used where a spawn record is available.

## What the render showed

A render refutes and never confirms, and `crates/mercs-app/tests/integration/render_groups.rs` exists because the placement arithmetic has a rotation sign
convention that a wrong reading would mirror while leaving every count intact.

It draws one mission's chosen group as arrows on the ground, each pointing along
its own heading, with a ring at the nav point the group was placed at. Two things
it caught, neither visible in any assertion:

- **The first version framed all of a mission's groups at once and was useless.**
  A mission's groups stand at different nav points — the one drawn spans 182,000
  units end to end — so every lance rendered at under a pixel and a single ground
  triangle filled the frame. Coverage was 1.0 and the test passed. The subject of
  the picture is a formation, so the frame has to be a formation.
- **Coverage is the wrong instrument for "is this picture informative".** A ground
  plane under an oblique camera legitimately fills every pixel. The test now
  asserts the number of primitives that reached pixels and the number of distinct
  colours that survived, which a flat frame fails and a scene passes.

What the picture then showed is a three-Mech lance strung along a road, the anchor
standing exactly on its nav point, and the two wingmen facing the opposite way
from the anchor. That last is the uncomposed slot heading, made visible; it sent
this document back to the instructions, and the instructions confirmed it.

## Hazards

Every entry is a defect of the original, given with how much shipped data reaches
it. **Report them; do not reproduce them.**

| Hazard | Shipped incidence |
| --- | --- |
| members are transformed by the anchor's matrix in actor-index order, so a member created before the anchor uses a stale matrix | **0 of 316 rosters**; every anchor is its roster's first spawn |
| the leader is written at member index 4 while ordinary members append from zero, so a sixth member overwrites the leader's entry | largest roster is **5** |
| an out-of-range authored group index is replaced with zero rather than rejected | **0 of 469** |
| a formation name with no template leaves the group's formation storage as found | **1** `STAR` record, name `line` |
| the anchor query returns `0` rather than `-1` for a group index at or above 16, so an out-of-range group appears to be anchored on actor zero | unreachable from authored data; groups top out at 11 |
| the transformed Y is computed and discarded | every non-anchor member, by design rather than by accident |
| a `FTBL` arriving when the 32-entry template table is full is refused silently | 34 chunks exist archive-wide but only a closure's worth load together |

## Deliberately unresolved

Each names the discriminator that would settle it.

- **Whether a group with no marker really stands at the origin in play.** The
  arithmetic says so and the call is unconditional. Discriminator: a mission whose
  objective 0 binds no marker, checked against the group's position at start.
- **The heading of the anchor's own slot.** The anchor takes the group's placement
  heading and never reads its slot's heading, so a template's heading for the
  anchor slot has no recovered consumer. Discriminator: a consumer that reads the
  heading array at the anchor's slot.
- **The two formation-name override hooks in the `STAR` path.** Both are
  module-scope values with no traced writer on this path. Discriminator: their
  writers.

## Reimplementation

`mercs-sim::formation` owns the rules and the caller owns the world, the same
division the other kernels keep. It has no group table, allocates no actor and
resolves no marker: the caller supplies a group placement and a slot and gets a
member placement back.

- `classic_member_placement` is the arithmetic above, with the Y-rotation sign
  convention read from the rotation builder rather than chosen. It turns a
  slot in whichever frame its group's placement is in: the caller
  (`GroupAssembly::place`, `JoiningFormation::seat`) takes the slot into the
  scene's frame first, under `FormationFrame::Scene`. A test asserts
  that a quarter turn takes `+X` to `−Z`, because getting it backwards mirrors
  every formation in the game while still looking plausible — the same hazard
  chirality has.
- `FormationTemplate::rebase_onto` models the group's **copy** of the template,
  which is what the rebase mutates.
- `classic_slot_for_spawn` keeps the leader branch's three conditions separate,
  and `classic_reslot` keeps the leader overwrite last, so the vacated slot stays
  empty rather than being reassigned.
- `GroupPlacement::ORIGIN` is a named reachable state rather than a defensive
  default, because the placement call is unconditional.

`mercs_formats::formation` reads the `FTBL` record and
`mercs_formats::bwd::parse_actor_spawn_record` the spawn record. Neither performs
any of the arithmetic, on the rule the navigation-marker reader already follows:
the transforms belong to mission instantiation.

## Related specifications

- [BWD actor spawn records](../formats/bwd-actor-spawn.md)
- [BWD formation tables](../formats/bwd-formation-tables.md)
- [BWD `STAR` team and formation table](../formats/bwd-star.md)
- [BWD navigation markers](../formats/bwd-navigation-markers.md)
- [BWD objective target registration](../formats/bwd-objective-targets.md)
- [BWD containers and `MTBL` mission tables](../formats/bwd-mtbl.md)
- [BWD world construction and resource dependencies](../formats/bwd-world-construction.md)
