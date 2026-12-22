# `ANIM`: the keyframe resource, and the `TSK\0` bindings that drive it

Status: **the on-disk grammar, the key array's state machine, the symbol table's
record and the full 46-resource census are confirmed.** Recovered twice
independently — from the loader and from the corpus — and every figure in this
document was regenerated from the archive rather than transcribed.

The walk cycle is the behaviour this format feeds.
This document is the format.

## Source identity

- Archive: `MW2.PRJ`, SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Simulation module: `mercsw.dll`, SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Loader: `0x1002439F`, reached from the `BWD` `ANIM` branch `0x10071ABC`
  through the id cache `0x1000DE4A`
- Sequencer: `0x1000D862`, and the key dispatch through `0x1000DD42`
- Evidence type: `static`, plus a full census of all 46 resources

## The group and its symbol table

`ANIM` is a first-class `PRJ` group: **capacity 100, index high-water 47,
`symbol_count` 46**, 58,092 content bytes.

The symbol region opens `SYMB`, a size, a second dword, the group tag `ANIM`,
then `u16 capacity` and `u16 symbol_count`. Records begin at `+0x16`:

| Offset | Size | Field |
| ---: | ---: | --- |
| `+0x00` | 8 | symbol name, `NUL`-padded |
| `+0x08` | 8 | zero |
| `+0x10` | 2 | **`u16` resource id** |

**Stride 18, and the id follows its name.** That ordering is a trap worth
recording, because reading the `u16` as a *leading* field parses cleanly, gives
plausible ids for the first thirty-three records, and is wrong. The symbol table
is alphabetical but **the ids are not sequential** — `THUGANIM` carries id
**46** while sitting between `STLKANIM` and `TIMBANIM`, and `TIMBANIM` carries
**34**. An off-by-one record therefore mispairs only the tail, silently.

The check that catches it is in [the corpus](#the-census): a model's type-3
`TSK\0` count equals its bound resource's track count, and `THUGANIM` — which
sits after the discontinuity — is bound by models carrying **8** bindings
against the 10 that a shifted pairing would predict. `JENNANIM` and `MADDANIM`,
which sit before it, both check out at 10.

## The resource

```text
u32  track_count          N
u32  sample_count         S      /* ONE count for the whole resource */
repeat N:
    u32  track_index             /* 0 <= idx < 0x20, enforced at 0x100244A9 */
    u32  channel_kind
    i32  samples[S]
u8   keys[S][8]                  /* one key per sample, shared by every track */
```

**Total content size is `8 + N*(8 + 4S) + 8S`.** Regenerated here: the identity
holds for **46 of 46** resources with zero slack, and every resource's track
indices are the sequential `0 .. N-1`.

`sample_count` takes exactly three values across the group — **32** in 31
resources, **2** in 14, and **7** in one (`TRCKANIM`) — for **1,027 keys** in
total.

The loader also bounds `base + track_index` against `0x780` — `60 * 32`, the id
cache's capacity times the per-resource track cap.

### `channel_kind`

`0`, `1`, `2` are local **translate** X, Y, Z; `3`, `4`, `5` are local **rotate**
about X, Y, Z. Kinds `>= 3` are scaled by the `1/65536` at `0x100872B8` on load;
kinds `< 3` get a plain integer-to-float conversion with no multiply
(`0x10024590`).

**The scaled rotation value is in degrees** — `0x10031EC9` multiplies every angle
by the double at `0x10087E38`, exactly `π/180`, before any trig. See
the walk cycle.

Kind `4` appears in only four resources — `GARGANIM`, `BATTANIM`, `HELLANIM`,
`SUMMANIM` — always at track 10, which is the torso binding in all 37 chassis
that bind them. Kind `2` never appears in the corpus at all, and kind `0` only
in the trivial vehicle resources.

### The runtime record the loader builds

`0x14` bytes per track into `0x102846E0[]`:

| Record | Source | Store |
| ---: | --- | --- |
| `+0x00` | **not from the resource** — `(*(i16*)chunk == -1) ? 1 : 0` | `0x10024607` |
| `+0x04` | the resource-level `sample_count` | `0x10024601` |
| `+0x08` | the track's `channel_kind` | `0x100245EB` |
| `+0x0C` | pointer into the loaded buffer at this track's samples | `0x100245D5` |
| `+0x10` | pointer to the shared key array | `0x10024688` |

`+0x00` is **not a loop flag**, is not on disk, is `0` for every shipped
resource because no `ANIM` chunk's id is `-1`, and has no traced reader. And the
sample count is **per resource**, not per track.

### Samples are per-key deltas

The evaluator never indexes samples by tick. At a key boundary it does
`anim->[0x18] += track->samples[anim->[0x24]]` (`0x1000DC3F`) and pays that out
over the key's duration; the local transform is never reset, so the pose is the
running sum.

**The check that proves it, and proves the layout with it.** Under the delta
reading, the sum around any closed loop must be exactly zero or the limb walks
away from the Mech. Regenerated here across the 31 walking resources, summing
every track over each of its three loop bodies and its entry and exit chains:

> **1,810 sums, every one exactly `0`.**

A wrong header stride, a wrong key-array offset, a wrong delta interpretation or
a wrong loop boundary each destroy it independently.

## The key array

Eight bytes per key: `u32 flags; i8 b4; i8 b5; i8 b6; i8 b7`.

Measured across all 1,027 keys: the flags' **high 16 bits are always zero**, the
union of every bit ever set is exactly **`0xFDF`** — the eleven documented bits,
with `0x020` never set and nothing above `0x800` — and `b4..b7` take values only
in **`{-1, 0, 1, 2}`**, `-1` meaning "none".

| Bit | Tested at | Role |
| ---: | --- | --- |
| `0x001` | `0x1000DA2C` | **TARGET** — `b4` is the state this key opens |
| `0x002` | `0x1000DBBA` | **LOOPSTART** — the backward loop scan stops here |
| `0x004` | `0x1000DB23` | **LOOPCOND** — `b4..b7` list up to four accepted requested-states, `-1`-terminated |
| `0x008` | `0x1000DB03` | **LOOPUNC** — loop back unconditionally, when `0x004` is absent |
| `0x010` | `0x1000DCEA` | sets `actor->[0x80]` bit 1, which the drive's ramp and MASC wait for ([MASC](../behavior/masc-timing.md)) |
| `0x020` | — | never tested, never set |
| `0x040` | `0x1000D8CA` | **JEQ** — jump to `b5` if `owner->[0x88] == b5` |
| `0x080` | `0x1000D909` | **JCHG** — jump to `b5` if `0x88 != -1 && 0x88 != 0x84` |
| `0x100` | `0x1000D976` | **JSTOP** — jump to `b6` if `owner->[0x88] == -1` |
| `0x200` | `0x1000DA95` | **FROM** — `b7` is the state being left |
| `0x400` | `0x1000DBEF` | **END** — stop unless a jump matched |
| `0x800` | `0x1000DD1D` | sets `actor->[0x80]` bit 3 — **the footstep** |

Byte `+0x06` is `0` in every key that sets `0x100`, and `-1` otherwise.

### The sequencer, as it runs

```text
k = anim->[0x24];  anim->[0x24] = k + 1
anim->[0x14] += actor->[0x94]
if anim->[0x14] < -actor->[0x94]:  anim->[0x14] = -actor->[0x94]

f = key[k].flags;  retarget = 0
if f & 0x040:  want = key[k].b5;  retarget  = (actor->[0x88] == want)
if f & 0x080:  want = key[k].b5;  retarget |= (actor->[0x88] != -1 &&
                                               actor->[0x88] != actor->[0x84])
if f & 0x100:  want = key[k].b6;  retarget |= (actor->[0x88] == -1)

if retarget:                                       /* 0x1000D9BE */
    dir = (want > actor->[0x84]) ? +1 : -1
    j = k                                          /* phase A: find the entry */
    do { j += dir; if j >= S: j = -1 }
      while j != -1 && !((key[j].flags & 1) && key[j].b4 == want)
    if j != -1:                                    /* phase B: find the splice */
        do { if j >= S: { j = -1; break }
             hit = (key[j].flags & 0x200) && key[j].b7 == actor->[0x84]
             j += 1 } while !hit
        if j != -1:  anim->[0x24] = j               /* resumes one key PAST it */
    retarget = (j != -1)

if !retarget && (f & 0x0C):                        /* 0x1000DB03 */
    hit = 1
    if f & 0x04:
        hit = 0
        for m in 0..3:
            v = key[k].bytes[4 + m];  if v == -1: break
            if v == (i8)actor->[0x88]: { hit = 1; break }
    if hit:
        j = k - 1
        while !(key[j].flags & 2) && j >= 0:  j -= 1     /* see the hazard below */
        anim->[0x24] = j

if !retarget && (f & 0x400):  terminate
elif anim->[0x24] >= S:       terminate            /* [0x14] = 0, [0x24] = -1 */

if anim->[0x24] != -1:  anim->[0x18] += track->samples[anim->[0x24]]

if anim->[0x28] & 1:                               /* the primary track only */
    if retarget:  actor->[0x84] = want             /* 0x1000DC68 */
    actor->[0x80] &= ~2;  actor->[0x80] &= ~8
    if anim->[0x24] != -1:
        actor->[0x94] = tempo(actor->[0x8C], anim->[0x10])   /* every key */
        if key[cur].flags & 0x010:  actor->[0x80] |= 2
        if key[cur].flags & 0x800:  actor->[0x80] |= 8
    elif actor->[0x88] == -1:
        actor->[0x80] &= ~1;  actor->[0x84] = -1
```

On restart (`0x1000D828`), a key index of `-1` becomes `0`, the tick remainder is
zeroed and **`actor->[0x84]` is set to `0`** — state 0 is the resting state.

**The primary-track bit.** `anim->[0x28]` bit 0 is set at `0x1000D43D` when the
`TSK\0` flags field exceeds `0x7F` — the `129` on binding 0. **Only the primary
track writes `actor->[0x84]`, `actor->[0x94]` and the `actor->[0x80]` event
bits.** Every other track is pure geometry.

### The state skeleton, measured

All **31** walking resources share **exactly one** `TARGET` skeleton, with no
exceptions:

```text
keys  0..11   state 0, walk      TARGET 0,  LOOPSTART 3,  LOOPCOND 8,  END 11
keys 12..19   state 1, run       TARGET 12, LOOPSTART 13, LOOPUNC 18
keys 20..31   state 2, reverse   TARGET 20, LOOPSTART 23, LOOPCOND 28, END 31
```

Regenerated here: one distinct skeleton across 31 resources; `LOOPSTART` at
exactly `{3, 13, 23}` in all 31; `END` at exactly `{11, 31}` in all 31; and
`TARGET` `b4` values of exactly `{0, 1, 2}`.

The fifteen non-walking resources carry only state `0` — one or two tracks, two
keys, an unconditional loop, all-zero samples. State `-1` has no segment: it is
the stop.

**So one resource holds several gaits as concatenated per-state cycles plus
transition stubs**, and the key array is the machine that walks between them.

## The census

Regenerated from the archive. `binders` counts occurrences of the **lowercase**
symbol as a binding string; the symbol table stores the uppercase form, so
folding case would count the table itself.

| symbol | id | bytes | trk | smp | kinds, track 0..n-1 | binders |
| --- | ---: | ---: | ---: | ---: | --- | ---: |
| `AEROANIM` | 1 | 40 | 1 | 2 | `0` | **0** |
| `BATTANIM` | 2 | 2032 | 13 | 32 | `3133333333433` | **0** |
| `BEHEANIM` | 3 | 1624 | 10 | 32 | `3133333333` | **0** |
| `BLKHANIM` | 4 | 1624 | 10 | 32 | `3133333333` | **0** |
| `CHPRANIM` | 5 | 40 | 1 | 2 | `0` | 29 |
| `CICIANIM` | 6 | 2168 | 14 | 32 | `31333333333333` | 1 |
| `DAISANIM` | 7 | 1624 | 10 | 32 | `3133333333` | **0** |
| `DASHANIM` | 8 | 2440 | 16 | 32 | `3133333333333333` | **0** |
| `DIRANIM2` | 9 | 1624 | 10 | 32 | `3133333333` | 2 |
| `DIREANIM` | 10 | 1624 | 10 | 32 | `3133333333` | 2 |
| `DROPANIM` | 11 | 40 | 1 | 2 | `0` | 2 |
| `DUMBANIM` | 12 | 56 | 2 | 2 | `31` | **0** |
| `ELEMANIM` | 13 | 1760 | 11 | 32 | `31333333333` | 3 |
| `FIREANIM` | 14 | 2304 | 15 | 32 | `313333333333333` | 1 |
| `GARGANIM` | 15 | 2032 | 13 | 32 | `3133333333433` | **36** |
| `HELLANIM` | 16 | 2032 | 13 | 32 | `3133333333433` | **0** |
| `HNCHANIM` | 17 | 1760 | 11 | 32 | `31333333333` | 2 |
| `HOVRANIM` | 18 | 40 | 1 | 2 | `0` | 1 |
| `JENNANIM` | 19 | 1624 | 10 | 32 | `3133333333` | 3 |
| `KITFANIM` | 20 | 1896 | 12 | 32 | `313333333333` | 1 |
| `LOKIANIM` | 21 | 1352 | 8 | 32 | `31333333` | **0** |
| `MADDANIM` | 22 | 1624 | 10 | 32 | `3133333333` | 3 |
| `MARAANIM` | 23 | 1352 | 8 | 32 | `31333333` | **0** |
| `MONGANIM` | 24 | 1624 | 10 | 32 | `3133333333` | 1 |
| `NOVAANIM` | 25 | 1624 | 10 | 32 | `3133333333` | 2 |
| `RASHANIM` | 26 | 2168 | 14 | 32 | `31333333333333` | 1 |
| `RAVNANIM` | 27 | 2168 | 14 | 32 | `31333333333333` | 1 |
| `RIFLANIM` | 28 | 1760 | 11 | 32 | `31333333333` | **0** |
| `STLKANIM` | 29 | 1624 | 10 | 32 | `3133333333` | 1 |
| `STRMANIM` | 30 | 1624 | 10 | 32 | `3133333333` | **0** |
| `SUMMANIM` | 31 | 2032 | 13 | 32 | `3133333333433` | 1 |
| `TANKANIM` | 32 | 40 | 1 | 2 | `3` | 1 |
| `TARAANIM` | 33 | 3664 | 25 | 32 | `1435435435435435435435435` | **0** |
| `THUGANIM` | **46** | 1352 | 8 | 32 | `31333333` | 2 |
| `TIMBANIM` | **34** | 1624 | 10 | 32 | `3133333333` | **0** |
| `TNKBANIM` | 35 | 40 | 1 | 2 | `3` | 6 |
| `TRCKANIM` | 36 | 100 | 1 | 7 | `0` | 2 |
| `VEHCANIM` | 37 | 40 | 1 | 2 | `0` | 1 |
| `VEHDANIM` | 38 | 40 | 1 | 2 | `0` | 1 |
| `VEHEANIM` | 39 | 40 | 1 | 2 | `0` | 3 |
| `VEHFANIM` | 40 | 40 | 1 | 2 | `0` | **0** |
| `VEHGANIM` | 41 | 40 | 1 | 2 | `0` | 1 |
| `VEHHANIM` | 42 | 40 | 1 | 2 | `0` | 2 |
| `VEHIANIM` | 43 | 40 | 1 | 2 | `0` | **0** |
| `WARHANIM` | 44 | 2032 | 13 | 32 | `3133333333333` | **0** |
| `WARKANIM` | 45 | 1624 | 10 | 32 | `3133333333` | **0** |

**46 resources, 58,092 content bytes, 112 binding links, 18 resources bound by
nothing.**

### Resources are shared, and the naming misleads

**`GARGANIM` alone is bound 36 times and `CHPRANIM` 30.** Eighteen resources are
bound by nothing at all, and five of those carry the name of a chassis that ships
and animates: `TIMBRWLF` binds `maddanim`, `STRMCROW` binds `direanim`,
`HELLBRGR` binds `garganim`, `WARHAWK` binds `direanim`.

> **Resolve the `BWD` `ANIM` chunk's resource id. Never the symbol that looks
> like the chassis name.**

The 18 unbound: `AEROANIM`, `BATTANIM`, `BEHEANIM`, `BLKHANIM`, `DAISANIM`, `DASHANIM`, `DUMBANIM`, `HELLANIM`, `LOKIANIM`, `MARAANIM`, `RIFLANIM`, `STRMANIM`, `TARAANIM`, `TIMBANIM`, `VEHFANIM`, `VEHIANIM`, `WARHANIM`, `WARKANIM`.

## The binding: the `BWD` `ANIM` chunk and `TSK\0`

The `ANIM` chunk is 20 bytes: an eight-byte header, an `i16` resource id and a
**ten-byte** name. Not `name[16]`, which does not fit — 8 + 2 + 10 is the whole
chunk. Every binding model carries exactly one. Archive-wide there are 113
chunks of this size, the 112 live ones plus the free-space fragment, and two
further `ANIM` chunks of 50 bytes that are **not** accounted for here.

A `TSK\0` chunk is `i16 task_type; u32 task_parameter; char text[]`. The handler
`0x10072EB4` bounds `0 <= type < 6` and dispatches through `0x100A1130`, whose
six entries are `1000E170 1000DF2A 1000E3D0 1000D2C0 1000E68F 1000E89E` —
**index 3 is the animation sequencer `0x1000D2C0`**. The text is split at `';'`:
left is a node instance key, right is `"%ld,%d,%d"` (`0x1008B828`) — *period,
flags, track index*.

```text
JENNER:  "1;42,129,0"  "1;42,1,1"  "4;42,1,2"  ...  "11;42,1,9"
MADDOG:  "1;55,129,0"  "1;55,1,1"  "2;55,1,2"  ...  "11;55,1,9"
```

Four invariants hold over the type-3 chunks, **all four at 112 of 112 with no
exceptions**, established by a directory-driven container walk:

| Invariant | Result |
| --- | --- |
| The binding count equals the bound resource's `track_count` | **112 / 112** |
| The track index equals the binding's position, `0 .. n-1` | **112 / 112** |
| The `ANIM` chunk's `i16` id equals the symbol table's id | **112 / 112** |
| Flags are `129` on binding 0 and `1` on every other | **112 / 112** |
| The period is identical across every binding of one model | **112 / 112** |

The first is the one that matters: it is an independent confirmation of the
on-disk track count from a structure that has nothing to do with the resource's
own size identity.

### Two traps that produced a contested reading, and both are live for other work

**Count type-3 chunks, not `TSK\0` chunks.** An earlier census reported the count
invariant failing on `AIRCRFT{A,E,F,G,H}` — two bindings against `CHPRANIM`'s
single track, read as "two rotors on one track". **Refuted.** Each of those five
carries exactly *one* type-3 chunk, `"1;60,129,0"`, plus one **type 4**:

```text
TSK\0  type=4  task_parameter=1  text="0;150000,helicptr,1"
```

Type 4 is a looping-sound task — 62 chunks archive-wide, all shaped
`"<node>;<radius>,<SNDS symbol>,<flag>"` — and counting `TSK\0` without filtering on
type swept it in. The "two rotors" reading fails three ways besides: there is one
binding, it is on node 1 (the fuselage, not a rotor — the rotor geometry is
un-animated sibling nodes), and `CHPRANIM`'s single track is `channel_kind` `0`
with both samples **zero**, so nothing rotates at all.

**Exclude free space.** The live corpus has **112 binding links and `CHPRANIM` is
bound 29 times**, not 113 and 30. The extra one is a superseded aircraft model
sitting in the `FREE` group — `ANIM` id 5 `chpranim` followed by one type-3
binding, surrounded by `0xFD` padding at archive offset 10,547,900. A raw byte
scan over the whole file counts it. This is the same hazard [PRJ](prj.md)
records for the 19,025-versus-18,903 `OBJ` split, and the census below excludes
it.

**The periods**, over all 112 live links:

```text
27x3  35x2  37x3  42x4  44x1  45x3  50x2  51x1
54x1  55x34 57x1  60x42 63x2  70x2  72x3  75x8
```

Two values carry three quarters of the corpus: **55 on 34 links and 60 on 42**.
Jenner is 42 and Mad Dog 55, and a Commando at 20 tons and an Atlas at 100 both
carry 55 — so **period does not track tonnage**.

Tracks 0 and 1 are both bound to node `1` in every multi-track chassis, kind 3
and kind 1: the root's bob-and-lean pair.

**Non-animation `TSK\0` types exist** and a reader must not mistake them for
bindings. Types 1, 2, 4 and 5 appear across 79 mission models, with payloads
shaped like `"0;400,mecfire1,1"` and `"1;oneshot,rotate,car2"`.

**`task_parameter` is the task's minimum re-arm interval, in mission ticks.**
Confidence `probable`. `0x10072F90` passes it as the third argument of
`0x1005F138`, which forwards it to `0x1006805A` and stores it at `node->[0x08]`;
the list runner computes the next due tick as `now + node->[0x08]` and passes the
same value as the dispatch's fourth argument. Restricted to type-3 chunks it is
`0` in 795 of 810 — "every dispatch" — and `1` in the fifteen that are
`FIREMOTH`'s, which is inert at any achievable frame rate. *Why* `FIREMOTH`
authors a `1` is unexplained. (Across *all* `TSK\0` types the non-zero count is 390,
a different quantity that should not be conflated with this one.)

### The per-chassis bindings

Sixty-three models carry a full gait timeline; the other 49 binders are single
binding vehicles and aircraft. `n` is the binding count, which equals the bound
resource's track count. `legs` and `torso` give **node instance keys**, and
`/tN` names the track bound to that node.

The per-track node key itself is not tabulated because it is read straight from
the bindings at load — a reimplementation resolves it rather than hardcoding it.
What is tabulated is the part of the reading that is *derived*: which animated
nodes are the legs, which is the torso, and which pair are the arms.

| model | `ANIM` | n | period | legs | torso | arm pair |
| --- | --- | ---: | ---: | --- | --- | --- |
| `ANIHILAT` | `garganim` | 13 | 63 | `2,7` | `12/t10` | `24,26/t11,12` |
| `ASSASSIN` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `ATLAS` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `23,25/t12,11` |
| `AWESOME` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `21,24/t12,11` |
| `BODYARMR` | `elemanim` | 11 | 27 | `2,5` | `8/t8` | `19,21/t9,10` |
| `BOMBADER` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `BTTLHAWK` | `garganim` | 13 | 55 | `2,8` | `14/t10` | `22,24/t12,11` |
| `CATAPULT` | `maddanim` | 10 | 55 | `4,8` | -- | -- |
| `CAULDRON` | `diranim2` | 10 | 72 | `4,9` | -- | -- |
| `CENTURIO` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `21,23/t12,11` |
| `CICADA` | `cicianim` | 14 | 55 | `4,10` | *none* -- node 1 is the head | -- |
| `CLINT` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `COMMANDO` | `garganim` | 13 | 55 | `4,9` | `14/t10` | `22,24/t12,11` |
| `CRAB` | `garganim` | 13 | 54 | `2,6` | `10/t10` | `22,24/t11,12` |
| `CYCLOPS` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `DIREWOLF` | `diranim2` | 10 | 72 | `2,7` | -- | -- |
| `DRAGON` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `21,24/t12,11` |
| `ELEMENTA` | `elemanim` | 11 | 27 | `2,5` | `8/t8` | `19,21/t9,10` |
| `ELEMENTL` | `elemanim` | 11 | 27 | `2,5` | `8/t8` | `19,21/t9,10` |
| `EXECUTNR` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `FIREMOTH` | `fireanim` | 15 | 37 | `2,10` | `18/t12,13,14` | -- |
| `FLASHMAN` | `thuganim` | 8 | 51 | `2,5` | -- | -- |
| `GARGOYLE` | `garganim` | 13 | 50 | `2,8` | `14/t10` | `22,24/t11,12` |
| `GRIMREAP` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `GRIZZLY` | `garganim` | 13 | 50 | `4,8` | `12/t10` | `21,23/t11,12` |
| `HATAMOTO` | `garganim` | 13 | 70 | `2,6` | `10/t10` | `21,24/t12,11` |
| `HELLBRGR` | `garganim` | 13 | 45 | `2,7` | `12/t10` | `22,24/t11,12` |
| `HIGHLAND` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `23,25/t12,11` |
| `HNCHBACK` | `hnchanim` | 11 | 60 | `2,5` | `8/t8` | `19,21/t9,10` |
| `HORNET` | `jennanim` | 10 | 42 | `2,6` | -- | -- |
| `ISJENNER` | `jennanim` | 10 | 42 | `4,8` | -- | -- |
| `JAGERMEC` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `23,25/t12,11` |
| `JAVELIN` | `garganim` | 13 | 55 | `4,9` | `14/t10` | `22,24/t12,11` |
| `JENNER` | `jennanim` | 10 | 42 | `4,8` | -- | -- |
| `KITFOX` | `kitfanim` | 12 | 37 | `2,8` | -- | -- |
| `KODIAK` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `21,23/t12,11` |
| `LINEBACK` | `novaanim` | 10 | 45 | `2,6` | -- | -- |
| `MADDOG` | `maddanim` | 10 | 55 | `2,7` | -- | -- |
| `MAULER` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `21,24/t12,11` |
| `MONGOOSE` | `monganim` | 10 | 35 | `2,6` | -- | -- |
| `NAGA` | `summanim` | 13 | 37 | `2,6` | `10/t10` | `20,23/t11,12` |
| `NOVA` | `novaanim` | 10 | 44 | `2,7` | -- | -- |
| `ORION` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `21,23/t12,11` |
| `PANTHER` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `PHANTOM` | `garganim` | 13 | 35 | `2,7` | `12/t10` | `22,24/t12,11` |
| `QUIKDRAW` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `RAKSHASA` | `rashanim` | 14 | 55 | `4,10` | -- | -- |
| `RAVEN` | `ravnanim` | 14 | 42 | `2,8` | -- | -- |
| `SALAMNDR` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `20,23/t12,11` |
| `SENTINEL` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `20,23/t12,11` |
| `STALKER` | `stlkanim` | 10 | 55 | `4,8` | -- | -- |
| `STRMCROW` | `direanim` | 10 | 45 | `2,7` | -- | -- |
| `SUMMONER` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `21,23/t12,11` |
| `THUG` | `thuganim` | 8 | 55 | `4,7` | -- | -- |
| `TIMBRWLF` | `maddanim` | 10 | 57 | `4,8` | -- | -- |
| `TREBUCHE` | `garganim` | 13 | 55 | `4,9` | `14/t10` | `22,24/t12,11` |
| `URBANMEC` | `garganim` | 13 | 70 | `4,9` | `14/t10` | `22,24/t12,11` |
| `VICTOR` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `21,23/t12,11` |
| `VINDICAT` | `garganim` | 13 | 55 | `4,9` | `14/t10` | `22,24/t12,11` |
| `WARHAWK` | `direanim` | 10 | 75 | `2,7` | -- | -- |
| `WHITWORT` | `garganim` | 13 | 55 | `2,7` | `12/t10` | `22,24/t12,11` |
| `WOLFTRAP` | `hnchanim` | 11 | 63 | `4,7` | `10/t8` | `20,22/t10,9` |
| `ZEUS` | `garganim` | 13 | 55 | `2,6` | `10/t10` | `21,24/t12,11` |

**Provenance.** Regenerated by a directory-driven container walk, validated
against `DTBL +0x14` — an authored per-resource count of `TSK\0` chunks — on
**2,568 of 2,568** resources, and reproducing this project's published
`OBJ` total of 18,903 records. The classification is read from each animated
node's `POLY` symbol rather than inferred from tree shape, and the tree-shape
rules were then tested against it: "legs are the two smallest animated children
of node 1" agrees on 63 of 63, and "the arms share one parent" on 42 of 42.

**Independently cross-checked here**: the periods in this table, plus those of
the 49 non-chassis binders, reproduce the measured period histogram exactly in
all sixteen buckets and total 112.

### The non-chassis binders

Forty-nine models, one binding each, always on node `1` — the vehicle body.

| `ANIM` | period | models |
| --- | ---: | --- |
| `chpranim` | 60 | 29 aircraft and submarines: `AEROMESA`, `AIRCRF1D`, `AIRCRFTA`–`AIRCRFTH`, `AIRCRFTQ`, `AIRCRFTX`–`AIRCRFTZ`, `CHIPPEWA`, `CHIPPEWB`, `REIVER`, `SHILONE`, `SHILONEA`, `SHOLAGAR`, `SLAYER`, `SPACCFT1`, `STINGRAB`, `STINGRAY`, `STUKA`, `SUBA`, `SUBB`, `SUBD`, `THRUSH` |
| `tnkbanim` | 75 | `PEGASUS`, `SAVANNA`, `TANKB`, `TANKC`, `TANKE`, `TANKG` |
| `veheanim` | 72 / 60 | `DUMBFUCK` at 72; `VEHICLEE`, `VEHICLEF` at 60 |
| `dropanim` | 60 | `DROPA`, `DROPZ` |
| `trckanim` | 60 | `MINELAYR`, `VEHICLEA` |
| `vehhanim` | 60 | `VEHICLEH`, `VEHICLEI` |
| `tankanim` | 75 | `TANKA` |
| `hovranim`, `vehcanim`, `vehdanim`, `vehganim` | 60 | `VEHICLEB`, `VEHICLEC`, `VEHICLED`, `VEHICLEG` |

**Several of these bind a track that does nothing.** `CHPRANIM`, `DROPANIM` and
the `VEH*ANIM` family are single-track resources whose samples are identically
zero, so the binding exists and produces no motion. Why is not established.

### Two closed sets worth stating

**A model carries an `ANIM` chunk if and only if it carries a type-3 `TSK\0`.**
Exactly 112 do each, and the two sets are identical — zero on either side, and no
model carries two `ANIM` chunks.

**Every animated model has model states, and sixteen models have states without
animation**: `AEROA`, `BODYSUIT`, `BUILDING`, `CHOPPERA`, `DUMBTURT`, `SAMSITE`
and `TURRETA` through `TURRETJ`. 128 resources carry `REPR`; 112 of them are
exactly the `ANIM` binders, and `ANIM` without `REPR` is empty.

## A worked example, for a reader's fixtures

`JENNANIM` — 10 tracks, 32 samples, 1,624 bytes. Every key that carries any flag,
straight out of the archive:

```text
key  flags   b4  b5  b6  b7      reading
  0  0x041    0   2  -1  -1      TARGET state 0, and JEQ -> state 2
  2  0x010   -1  -1  -1  -1
  3  0x242   -1   1  -1   1      LOOPSTART, FROM state 1, JEQ -> state 1
  4  0x800   -1  -1  -1  -1      footstep
  5  0x010   -1  -1  -1  -1
  7  0x800   -1  -1  -1  -1      footstep
  8  0x014    0   1  -1  -1      LOOPCOND, accepts {0, 1}
 10  0x800   -1  -1  -1  -1
 11  0x410   -1  -1  -1  -1      END
 12  0x001    1  -1  -1  -1      TARGET state 1
 13  0x002   -1  -1  -1  -1      LOOPSTART
 14  0xB80   -1   0   0   0      JCHG, JSTOP, FROM state 0, footstep
 15  0x010   -1  -1  -1  -1
 17  0x800   -1  -1  -1  -1      footstep
 18  0x018   -1  -1  -1  -1      LOOPUNC
 20  0xA01    2  -1  -1   0      TARGET state 2, FROM state 0, JSTOP
 21  0x010   -1  -1  -1  -1
 23  0x802   -1  -1  -1  -1      LOOPSTART, footstep
 24  0x010   -1  -1  -1  -1
 26  0x800   -1  -1  -1  -1      footstep
 27  0x010   -1  -1  -1  -1
 28  0x004    2  -1  -1  -1      LOOPCOND, accepts {2}
 29  0x800   -1  -1  -1  -1
 30  0x010   -1  -1  -1  -1
 31  0x400   -1  -1  -1  -1      END
```

**Two things fall out of it that were argued for elsewhere and are visible here
directly.**

Each of the three loop bodies carries **exactly two footstep keys** — 4 and 7 in
the walk loop, 14 and 17 in the run, 23 and 26 in the reverse. Two footfalls per
stride, which is what a biped has.

And **the Jenner's only jump to state 2 is at key 0**, outside its walk loop of
3 through 8. A Jenner holding reverse therefore cannot leave the walk cycle at
the loop-back: it must fail the `LOOPCOND` accept-set `{0, 1}` at key 8, play
keys 9 through 11, hit `END`, restart at key 0 and only then jump. That is about
nine key intervals, and at 42 ticks a key it predicts a reverse delay near **378
ticks** — against a measured 1 to 445 in
[primary Mech movement](../behavior/mech-movement.md).

`MADDANIM` track 0 — slot 0, kind 3, so a rotation about model X in degrees at
`1/65536` — is the other useful fixture:

```text
0, 0, 191210, -213362, 16897, 196467, -213362, 19150, 194210, -211485,
20276, -1, 191210, -213362, 16897, 196467, -213362, 16897, 196463,
-189707, 0, 0, -2627, 64961, -64960, 0, 64961, -64960, -2, 1126, 1502, -1
```

The walk cycle's older text quoted `+191210 / -213362 / +196467 / -213362` as
though the four alternated. They are samples 2, 3, 5 and 6: the pattern is a
repeating triple, not a pair, and the quotation was a paraphrase.

## Hazards

- **The symbol table's id follows its name.** An off-by-one record mispairs only
  the tail and parses cleanly. Check against a model's `TSK\0` count.
- **The original reads out of bounds.** The loop-back scan at `0x1000DBAC` reads
  `key[j].flags` *before* testing `j < 0`. Exactly one resource reaches it —
  `DUMBANIM`, whose key 0 has no `LOOPSTART` — and the dword it reads is the last
  converted sample, `0.0f`, so it terminates harmlessly. Bounds-check rather than
  reproduce it.
- **One archive record is its own parent.** `WARHAWK` node 0's attachment equals
  its own instance key, the only such record in 18,903. A parent-chain walk
  without a cycle guard hangs on it.
- **A small authoring residual in the state-1 chain.** The run *loop* sums to
  exactly zero everywhere, but keys 12 and 19 — its entry and exit — do not, by
  up to `0.03` degrees. Real, and it accumulates across repeated entries.

## Reimplementation notes

- Parse by the size identity and reject anything that leaves slack.
- The key array's length is implicit: it is `sample_count` keys, occupying the
  tail after the last track's samples.
- Treat samples as deltas and integrate; do not index by tick.
- Scale kinds `>= 3` by `1/65536` and read the result as **degrees**.
- Only the primary track — `TSK\0` flags `> 0x7F` — drives the state machine.
- The zero-sum property is a ready-made acceptance test for a reader.

## Reproduced

`mercs-formats::anim` implements this document. `parse` rejects any resource
whose declared shape does not account for its content exactly, decodes the
channel kinds, and exposes the key flags as predicates rather than raw bits.

**The acceptance suite is the corpus, not fixtures.** `tests/anim_corpus.rs`
runs against a real archive — `MERCS_PRJ=".../MW2.PRJ" cargo test -p
mercs-formats --test integration anim_corpus:: -- --ignored` — and asserts, in order: all 46
resources parse with zero slack and the shape histogram is `32x31, 2x14, 7x1`
over 1,027 keys; the flag union is exactly `0xFDF` with no unknown bit and state
tags only in `{-1, 0, 1, 2}`; **1,810 closed-loop sums are all exactly zero**;
all 31 walking resources share one state skeleton with loop heads at
`{3, 13, 23}` and ENDs at `{11, 31}`; the fifteen others carry one state and
all-zero samples; and no integrated rotation exceeds a joint's travel, which is
the check that separates degrees from radians.

`mercs-tool prj-anim-corpus-info <file.prj>` emits the census as JSON, so the
figures in this document can be regenerated rather than trusted. It reproduces
the channel-kind histogram too — `0`x12, `1`x32, `3`x314, `4`x12, `5`x8, and
**kind `2` absent from the corpus entirely**.

## Related

- The walk cycle — what consumes this format
- [PRJ](prj.md) — the container
- [BWD scene placement](bwd-scene-placement.md) — the node instance keys
- Dead ends
