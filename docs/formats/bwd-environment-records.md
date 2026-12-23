# BWD per-map environment records

Status: **the per-map partition is confirmed and the single-family framing that
prompted this investigation is refuted; `PLNT`'s gravity multiplier, day clock
and ground-quad gate, `CLIM`'s cutoff gate, `INIT`'s phase index and `LTBL`'s
reference are confirmed; the ground-quad gate now has a reader and its polarity
is corroborated by which maps suppress the quad; the producer of the record that overrides the authored
gravity, and the meaning of nine `PLNT` fields with a traced destination and no
decompiled reader, remain open**

## Source identity

| Role | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Simulation module | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Campaign/shell module | `MW2SHELL.DLL` | `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3` | not recorded |
| Archive | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

Evidence type is `static` plus a read-only full-corpus scan of the archive's
`BWD` group, unless a claim says otherwise. Every corpus figure below was
produced by one walk and independently reproduced by a second, and the gravity
dataflow was independently reproduced in the decompiler. No original records,
payloads, listings, resource names or mission names are stored in this
repository; only counts, offsets, value distributions and arithmetic.

Chunk offsets are measured from the start of the complete chunk and therefore
include its eight-byte tag and size header, matching the convention in
[BWD world construction](bwd-world-construction.md). All integers are
little-endian.

## The set investigated here is three families, not one

This is the main result, and it is stated first because everything else depends
on it.

These records were approached as a single "per-map environment header set",
because their chunk counts cluster at 68, 67 and 66 and each tag places exactly
one fixed-size chunk in each resource that carries it. **That framing is wrong.**
A pairwise co-occurrence matrix over the whole `BWD` group partitions the set
into three families whose resource sets are **disjoint**.

| Family | Resources | Tags, with complete chunk size | Presence |
| --- | ---: | --- | --- |
| planet | **68** | `PLNT` 80, `CLIM` 32, `LITE` 40, `INIT` 28, `VIEW` 16, `HRZM` 32, `HTXT` 24, `LTBL` 24 | all eight tags occur in all 68 |
| briefing | **67** | `SDSC` 72, `SUPS` 24 | both tags occur in all 67 |
| chassis | **67** | `VPTF` 20, `CPTF` 20, `HUDF` 20, `PITF` 20 | the first three occur in all 67; `PITF` in 66 |

This table is **complete**: it lists every tag in the investigated set. The three
pairwise intersections are **zero**, and the union is exactly
**202 = 68 + 67 + 67** resources. No resource carries records from two of these
families, and no tag carries more than one chunk per resource.

Two consequences follow, and both are load-bearing.

**The planet family is per-map; the chassis family is not.** The chassis tags
are specified separately in
[BWD chassis reference records](bwd-chassis-references.md), which states the
per-chassis reading and the evidence for it. A reimplementation that loads all
fourteen tags out of a mission's environment resource will find four of them in
resources that are not maps at all.

**The count is fourteen tags, not fifteen.** The briefed set contained a
fifteenth, `ASND`, which an earlier wave decoded and which was removed from the
tag table but not from the headline count. `ASND` is not a per-map record: its 67
host resources include **63 chassis-family resources and zero planet or briefing
resources**. Its record contents belong to
[BWD audio records](bwd-audio-records.md) and are not restated here.

`SKYM` and `GNDM`, whose names invite an environment reading, carry **zero**
shipped chunks; they appear in the dispatcher's tag table only. See the complete
zero-chunk list in [BWD world construction](bwd-world-construction.md).

### Naming policy applied in this document

A pool of developer-facing descriptive names is compiled into the simulation
module, and it corroborates several of the readings below. Under the naming
decision taken this wave it is **corroboration only** and never supplies a name
on its own: a field is named here only where a traced runtime consumer proves
its meaning. Fields whose destination is traced but whose reader was not
decompiled keep an offset-derived neutral name and are recorded as `confirmed`
layout with **unresolved meaning**. Several tags in this set are tempting to name
from their four-character tag, and that is not evidence either.

## `PLNT`, 80 bytes

One chunk in each of the 68 planet-family resources.

The record is eighteen consecutive four-byte fields after the chunk header,
which exactly spans 80 bytes: `8 + 18 * 4 = 80`. The width of the fields with a
traced consumer is `confirmed`; the uniform four-byte spacing of the remainder
is `probable`, resting on the exact fit and on the observed value ranges.

| Chunk offset | Working name | Status |
| ---: | --- | --- |
| `+0x08` | `gravity_multiplier` | meaning confirmed |
| `+0x0C` | `plnt_0c` | zero in all 68; no reader |
| `+0x10` | `day_count_modulus` | consumer confirmed |
| `+0x14` | `day_length` | consumer confirmed |
| `+0x18` | `plnt_18` | zero in all 68; no reader |
| `+0x1C` | `plnt_1c` | 27,000 in all 68; no reader anywhere in the module |
| `+0x20` | `plnt_20` | zero in all 68; no reader |
| `+0x24` | `plnt_24` | destination traced, reader not decompiled |
| `+0x28` | `jump_climb_divisor` | **consumer confirmed** |
| `+0x2C` | `plnt_2c` | destination traced, reader not decompiled |
| `+0x30` | **`radar_floor`** | **consumer confirmed** (2026-09-06): stored at `0x100AF974`, a thousand taken off by the radar's initialiser (`0x1004F548`), and the radar's frame extends its plan's far distance by it when negative (`0x1004F951`–`0x1004F96E`: `far = range − floor`); `0x1009E134 = plnt_2c − floor` beside it, unread. See [the HUD](../behavior/hud.md#the-radar). `PlanetRecord::radar_floor` |
| `+0x34` | `plnt_34` | destination traced, reader not decompiled; scaled by `2^-16` when positive |
| `+0x38` | `plnt_38` | destination traced, reader not decompiled; boolean-shaped, stored negated |
| `+0x3C` | **`damage_appearance`** | **consumer confirmed** (2026-09-10): stored raw at `0x100A6710` (`0x10070FCB`) and read only by the surface filter's damage fold at `0x1001B5C7` — zero collapses a hurt section to black, non-zero washes it towards full brightness. See [damage resolution](../behavior/damage-resolution.md), *The damage appearance*. `PlanetRecord::damage_appearance` |
| `+0x40` | `plnt_40` | destination traced, reader not decompiled; boolean-shaped, stored negated |
| `+0x44` | `plnt_44` | destination traced, reader not decompiled; boolean-shaped, stored negated |
| `+0x48` | `ground_quad_gate` | consumer confirmed |
| `+0x4C` | `plnt_4c` | destination traced, reader not decompiled; boolean-shaped, stored negated |

This table is **complete** for the record: every byte of the 80 is accounted for.

### `+0x28` is the jump climb ceiling, per map

Evidence `static`, confidence `confirmed`. The chunk handler at `0x10071020`
tests the field and, **only when it is positive**, loads it with `fild` and stores
it unscaled — it is a whole number, not a `16.16` — into the global at
`0x10099fe8`:

```text
if PLNT[+0x28] > 0:
    [0x10099fe8] = f32(PLNT[+0x28])       /* 0x10071029, 0x1007102c */
```

That global has exactly two references in the module: this store and one read, at
`0x10038c2b`, which is the divisor of the physical update's rising-jump
correction. It therefore sets the **terminal climb of a jump** outright. The
correction opposes the thrust in proportion to the climb rate, so the net vertical
acceleration reaches zero at

```text
terminal climb = divisor / 3620      units a tick
```

and **neither the chassis nor the gravity appears in it** — a heavier Mech takes
longer to get there and does not pass it, and a low-gravity world does not raise
it. See [Articulated controls and jump jets](../behavior/articulated-controls-and-jump-jets.md).

The authored distribution is **complete over all 68 records**:

| Stored | Terminal climb, units a tick | Records |
| ---: | ---: | ---: |
| 5,000 | 1.38 | 1 |
| 10,000 | 2.76 | 2 |
| 12,000 | 3.31 | 5 |
| 30,000 | 8.29 | 1 |
| 50,000 | 13.81 | **57** |
| 100,000 | 27.62 | 1 |
| 400,000 | 110.50 | 1 |

**The compiled default is dead on shipped data**, in exactly the way the gravity
multiplier's is: the global initialises to `100,000`, every one of the
sixty-eight records authors a positive value, and only one of them authors that
figure. A reimplementation that takes the compiled default lets a Mech climb
about twice as fast as fifty-seven of the sixty-eight maps allow.

### `+0x08` authors gravity, per map

Evidence `static`, confidence `confirmed`. Both halves of the dataflow were
reproduced independently: the chunk handler loads the signed 32-bit value at
`+0x08`, scales it by `2^-16`, multiplies by the compiled constant `0.0296` and
stores the product; the primary movement update loads that stored value and
**negates** it to seed vertical acceleration.

```text
authored  = i32 at PLNT +0x08
magnitude = f32(authored) * 2^-16 * 0.0296      # in this order, in f32
vertical_acceleration_seed = -magnitude
```

The authored distribution is **complete over all 68 records**:

| Stored | Stored ÷ 65,536 | Records |
| ---: | ---: | ---: |
| 19,660 | 0.299988 | 3 |
| 45,875 | 0.699997 | 4 |
| 52,428 | 0.799988 | 28 |
| 65,536 | 1.000000 | 21 |
| 72,089 | 1.099991 | 10 |
| 78,643 | 1.199997 | 2 |

**Two of the six authored values are confirmed dynamically.** Instrumented
captures on two different planets measured the acceleration actually applied to a
falling Mech:

| Planet's authored multiplier | Stored | Predicted per tick | Measured | Ratio |
| ---: | ---: | ---: | ---: | ---: |
| 0.8 | 52,428 | `0.02367964` | `0.02367973` | **1.0000** |
| 1.1 | 72,089 | `0.03255973` | `0.03255971` | **1.0000** |

Both to four decimal places, over 489 and 475 unthrusted descent samples. The
chain from the authored `16.16` integer through the compiled `0.0296` to observed
physics is therefore confirmed at two separated points on the scale rather than
one, which distinguishes a correct formula from a coincidence at a single value.

**The override did not fire in either case.** Every observed multiplier lies in
the authored set, so the record described below is inactive in ordinary play on
these maps — though its producer remains untraced and it stays a hazard for any
map not yet measured.

**The values are stored truncated, not rounded.** A multiplier of 0.8 is stored
as 52,428 rather than 52,429, and 1.1 as 72,089 rather than 72,090. Every
authored value is `floor(intended * 65536)`. A reimplementation must therefore
carry the stored integer and apply the two multiplies in the order above; one
that recovers a decimal multiplier first, or that rounds instead of truncating,
produces a slightly different acceleration on 47 of the 68 maps.

The multiplier-1.0 case reproduces `0.0296` exactly, which is the constant
recorded as a flat vertical acceleration in
[Primary Mech movement](../behavior/mech-movement.md). That value is now known
to be the 21-of-68 case of an authored parameter, and that document has been
narrowed accordingly.

### The override record pre-empts the authored value

Confidence `confirmed` for both branches.

Before using the authored value, the handler tests a pointer global and a second
global. When the pointer is non-null **and** the second global is non-zero, it
reads an integer from the record the pointer addresses instead of from the
chunk, and applies the identical `2^-16` and `0.0296` multiplies to that value.
The authored `PLNT` value is then never used.

That record is written outside the simulation module and **its producer is
untraced**. It is called out here rather than buried in the open items because
it is the one thing that can make a byte-perfect reimplementation of `PLNT`
still produce the wrong number: the arithmetic is right, the input is not.

### The day clock

The handler forces `day_length` to 1 when the authored value is zero, and does
so **before** the modulo, which is what keeps the expression below defined.

```text
day_length = i32 at PLNT +0x14
if day_length == 0:
    day_length = 1

day_time  = (absolute_ticks / 181 + start) mod day_length     # integer divide
hour_span = day_length / 24                                   # integer divide
phase_thresholds = [5, 7, 17, 19] * hour_span
```

The divisor 181 is the same one the heading update already uses; see
[Primary Mech movement](../behavior/mech-movement.md). Ticks are the absolute
simulation ticks of
[the legacy simulation clock](../behavior/simulation-clock.md). Both divides
are integer divides and truncate, and the modulo stays in the same integer
domain.

`start` is the threshold `INIT`'s `start_phase` indexes (read 2026-12-20,
both builds; see the palette document's day clock): phase 3 starts the day
at 19:00. Noon is only the start's default, for a phase of −1.

The four thresholds are integer multiples 5, 7, 17 and 19 of the hour span, so
they partition a day into four phases. They are the same four entries that
`INIT`'s start-phase field indexes; see [`INIT`](#init-28-bytes).

Authored `day_length`, **complete over all 68 records**:

| Value | Records |
| ---: | ---: |
| 1,000 | 1 |
| 5,000 | 2 |
| 100,000 | 1 |
| 1,000,000 | 64 |

No shipped record authors zero, so the zero substitution is a guard that shipped
data never exercises. It must still be reproduced, because it is what makes the
modulo safe on authored or modified data.

`day_count_modulus` at `+0x10` is **365 in all 68 records**. The consumer applies
it as a modulus. The value invites a calendar-year reading; the value alone does
not prove one, and the field keeps a neutral name.

### `+0x48` gates the ground quad, and it is a negation

Confidence `confirmed`. The quad is drawn when the authored value is **zero**
and suppressed when it is non-zero. The polarity is the trap: the natural
reading of a one-valued flag as "enable" is exactly backwards.

The dataflow, at `0x10070FFF`: the handler compares the field against zero,
`sete` writes the **complement** into the renderer's gate global at `0x1009E930`,
and `0x1005579B` tests that global before calling the quad builder. So the
`sete` is where the negation happens, and it is one instruction.

| Authored | Records | Effect |
| ---: | ---: | --- |
| 0 | 64 | ground quad drawn |
| 1 | 4 | ground quad suppressed |

**The four that suppress it are two `sol` scenes and two `spa` scenes**, measured
by `crates/mercs-app/tests/integration/ground_quad.rs`. That is the corroboration the
polarity most wanted: the maps authoring the value that means "no floor" are the
ones with no ground to stand on, which is a check the record's own distribution
could not supply.

`0x1009E930` has a second writer, and a reimplementation needs both. The
parameter parser clears it at `0x10053E2F` when the scaled tile is at or below
zero, so a non-positive `tile_ground` suppresses the quad however this field is
authored. No shipped record exercises that path; see
[Environment parameters and the ground plane](environment-parameters.md).

This table is **complete over all 68 records**. It qualifies the per-frame
rebuild described in
[Environment parameters and the ground plane](environment-parameters.md): the
quad is rebuilt each frame in 64 of the 68 maps and in none of the other four.
Nothing else about the ground path is authored by this record.

### The nine unresolved `PLNT` fields

`plnt_3c` left this list on 2026-09-10: its authored split of 0 in 47 records
and 1 in 21 is the split between the two arms of the damage appearance, which
is the sort of discriminator the paragraph below hoped for.

Each of the nine has a traced destination and no decompiled reader, so the layout is
`confirmed` and the meaning is **unresolved**. The distributions below are
**complete over all 68 records**. They are recorded because an authored
distribution is itself a discriminator for whoever traces the readers next.

| Field | Distribution |
| --- | --- |
| `plnt_24` | −200 ×1, −101 ×32, −100 ×1, −50 ×1, 0 ×19, 10 ×7, 60 ×5, 70 ×2 |
| `plnt_28` | 5,000 ×1, 10,000 ×2, 12,000 ×5, 30,000 ×1, 50,000 ×57, 100,000 ×1, 400,000 ×1 |
| `plnt_2c` | 10,000 ×67, 400,000 ×1 |
| `plnt_30` | 0 ×67, 350,000 ×1 |
| `plnt_34` | 0 ×67, 6,553 ×1 |
| `plnt_38` | boolean-shaped; stored negated |
| `plnt_40` | boolean-shaped; stored negated |
| `plnt_44` | boolean-shaped; stored negated |
| `plnt_4c` | boolean-shaped; stored negated |

Two mechanical details survive the missing readers and must be reproduced.
`plnt_34` is scaled by `2^-16` when positive, and its single non-zero authored
value of 6,553 is `floor(0.1 * 65536)` — the same truncated fixed-point
convention the gravity multiplier uses. The four boolean-shaped fields left
here are **stored negated** on the way to their destination, while the
now-resolved `plnt_3c` beside them was stored raw; a reader that treats all
five alike inverts four of them.

## `CLIM`, 32 bytes

One chunk in each of the 68 planet-family resources. Six four-byte fields follow
the header. Only one has a consumer, so this is effectively a one-field record.

| Chunk offset | Working name | Status |
| ---: | --- | --- |
| `+0x08` | `clim_08` | zero in all 68; no reader |
| `+0x0C` | `clim_0c` | **the one-shot sound's range gate, in metres** (resolved 2026-09-05) |
| `+0x10` … `+0x1C` | `clim_10` … `clim_1c` | zero in all 68; no reader |

Authored `clim_0c`, **complete over all 68 records**: 0 in 67, 10 in 1.

The gate is:

```text
if authored == 0 or queried / 100.0 < authored:
    run the gated helper
```

**Zero means "no cutoff", not "cutoff at zero".** The disjunction is what makes
that true, and a reimplementation that keeps only the comparison disables the
gated path on 67 of the 68 maps instead of enabling it. The gated helper returns

```text
100 - (v * 100) / 250000
```

as an integer, with an integer divide.

**Resolved, 2026-09-05.** The consumer is the audio request builder
`0x10007081`: the queried quantity is a one-shot sound's distance from the
listener, in world units, over `100` — metres — and the gated helper is the
volume law `0x10007648`, whose `v` is the square of that distance in
hectometres. So `clim_0c` is the distance in metres beyond which a placed
sound is not played at all; zero is no gate, and the one record authoring
`10` mutes everything ten metres off on that planet. The audio interface
document's *The one-shot's placement* carries the reading.

## `LITE`, 40 bytes

One chunk in each of the 68 planet-family resources.

| Chunk offset | Type | Working name | Status |
| ---: | --- | --- | --- |
| `+0x08` | 4 bytes | `lite_08` | zero in all 68; no reader |
| `+0x0C` | 4 bytes | `lite_0c` | zero in all 68; no reader |
| `+0x10` | 4 bytes | `lite_10` | first element of the compared triple |
| `+0x14` | 4 bytes | `lite_14` | second element of the compared triple |
| `+0x18` | 4 bytes | `lite_18` | third element of the compared triple |
| `+0x1C` | 2 bytes | `lite_1c` | destination traced, reader not decompiled |
| `+0x1E` | 2 bytes | `lite_1e` | destination traced, reader not decompiled |
| `+0x20` | 4 bytes | `lite_20` | destination traced, reader not decompiled |
| `+0x24` | 4 bytes | `lite_24` | destination traced, reader not decompiled |

This table is **complete** for the record: the fields span all 40 bytes.

The three fields at `+0x10`, `+0x14` and `+0x18` are handled as one triple and
compared as a unit against two sentinel triples, whose constants are the `f32`
bit patterns of **999999.0** and **888888.0**. The comparison is on bit
patterns, so a reimplementation must compare encodings rather than numeric
values. **Neither sentinel occurs anywhere in shipped data**, which is a
measured negative over all 68 records: whatever the two sentinels select, no
shipped map selects it.

The triple's role is corroborated by the tag but not proved by a decompiled
reader, so the three fields keep neutral names, as do the four parameters that
follow them.

### Legacy defect: `LITE` reads past the end of its own record

Confidence `confirmed`, and it is the clearest defect in this family.

The handler reads a doubleword at chunk offset `+0x28` from a record whose
declared complete size is **40 bytes**, so the last byte inside the chunk is
`+0x27`. All 68 records declare size 40, so the read is out of bounds in every
one. What it actually returns is fixed: in all 68 resources the next chunk is
`INIT`, so the four bytes read are that chunk's tag constant `0x54494E49`.

The value lands in globals that the frame driver overwrites every frame, so the
defect is **inert in the shipped configuration**. It is reported here so that a
future reader does not rediscover a mysterious constant and model it; it must
not be reproduced. A compatible reader bounds `LITE` to its declared 40 bytes.

## `INIT`, 28 bytes

One chunk in each of the 68 planet-family resources.

| Chunk offset | Type | Working name | Status |
| ---: | --- | --- | --- |
| `+0x08` | 4 bytes | `init_08` | zero in all 68; no reader |
| `+0x0C` | 4 bytes | `init_0c` | zero in all 68; no reader |
| `+0x10` | 4 bytes | `start_phase` | consumer confirmed |
| `+0x14` | 2 bytes | `init_14` | destination traced: the day counter's start day, `[0x100A6BC0]` (`0x10071270`), which nothing drawn reads. Not the day clock's `start` offset, as this row said before 2026-12-20: that comes from `start_phase` |
| `+0x16` | 2 bytes | `init_16` | zero in all 68; no reader |
| `+0x18` | 4 bytes | `init_18` | zero in all 68; no reader |

This table is **complete** for the record: the fields span all 28 bytes.

`start_phase` indexes the four-entry threshold array derived from `PLNT`'s day
length, and **the index is not bounds-checked**. Authored values, **complete
over all 68 records**:

| Value | Records |
| ---: | ---: |
| 0 | 10 |
| 1 | 39 |
| 2 | 9 |
| 3 | 9 |
| **250** | **1** |

The value 250 reads far past a four-entry array. `init_14` is 0 in 67 records
and −10,060 in one. **Both outliers occur in the same single resource**, which
makes one authored record, rather than two independent authoring mistakes, the
economical reading. A compatible reader must reject an out-of-range phase index
and report it; it must not clamp silently, because clamping invents a phase the
original never selected.

## `VIEW`, 16 bytes

One chunk in each of the 68 planet-family resources. Two four-byte fields follow
the header and span the record.

| Chunk offset | Name | Shipped values |
| ---: | --- | --- |
| `+0x08` | **near draw distance** | 64 in all 68 records |
| `+0x0C` | **far draw distance** | ten distinct values, from 40,000 to 640,000 |

Layout is `confirmed`, and **the meaning is now `confirmed` too**
(2026-09-05, the frame's reach).
The handler at `0x100710C8`–`0x100710F1` loads each field with `fild` and
stores it into the engine's view block at `0x1009E828`: `+0x08` to the
block's `+0x3C` (`0x1009E864`) and `+0x0C` to its `+0x40` (`0x1009E868`).
Every frame's view set-up (`0x1006A310`) copies those two into the near
distance at `0x100B6850` and the far distance at `0x100B67F8`, which the
node cull (`0x1006AD7B`) tests a node's bounding sphere against and the
face emitter (`0x10056EB6`) tests every corner against. The block's static
values, standing until a `VIEW` loads, are 64 and 150,000.

The earlier observation that the largest far, 640,000, equals the ground
quad's half-extent is consistent with the reading: that map draws to its
floor's edge. `mercs_formats::bwd::parse_view` reads the record.

## `HRZM`, 32 bytes

One chunk in each of the 68 planet-family resources.

| Chunk offset | Working name | Status |
| ---: | --- | --- |
| `+0x08` | `hrzm_08` | zero in all 68; destination global has no reader anywhere |
| `+0x0C` | `hrzm_0c` | destination traced and rescaled; see below |
| `+0x10` … `+0x1C` | — | **never copied**; the shared extractor is called with a null array argument for this tag |

This table is **complete** for the record. The last four fields are not merely
unread — they are never extracted from the chunk at all, because the extractor's
destination array argument is null for `HRZM`. A reimplementation should retain
their bytes and consume nothing from them.

Authored `hrzm_0c`, **complete over all 68 records**:

| Value | Records |
| ---: | ---: |
| 35 | 26 |
| 45 | 16 |
| 65 | 6 |
| 100 | 19 |
| 150 | 1 |

### These two values are raster-space, and this closes a standing open item

[Environment parameters and the ground plane](environment-parameters.md)
recorded `HRZM`'s second output as a horizon height with unresolved units. It is
resolved, and the resolution changes the space: **it is a raster-space quantity
against a fixed 320×200 reference frame, not a world height.**

At raster mode set — not per frame — both destination globals are rescaled in
place from the reference frame to the active raster:

```text
# evaluated in 16.16 fixed point
scaled    = round_to_nearest( authored * active_raster / reference )
reference = 319 for the first element, 199 for the second
```

Two details must survive reimplementation. **The divisors are 319 and 199**, the
maximum indices of a 320×200 frame, not 320 and 200. And the rescale is applied
**in place, once, at mode set**, so a second mode set operates on an
already-scaled value.

Because the quantity is raster-space, it must never be fed into a world-space
computation and must not be reconciled with the `Y = 0` ground plane. The first
element is zero in every shipped record and its global has **no reader anywhere
in the module**, so only the second is live.

## `HTXT`, 24 bytes

One chunk in each of the 68 planet-family resources. A pure name record: there is
**no identifier field**, so the sixteen bytes after the header are the whole
payload.

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x08` | `char[16]` | name, NUL-terminated inside the field in all 68 records |

The field carries **one distinct value across all 68 records**, so in shipped
data this record authors nothing per map. Its consumer feeds a text-display
call.

**Rejected interpretation.** The tag reads as a horizon texture, and it is not
one: the traced consumer is a text path, and no image, registry identifier or
frame set is reached from this record. The image registry the world side
actually uses is specified in
[BWD authored image registry](bwd-image-registry.md).

The name is copied with an **unbounded string copy**; see
[Legacy hazards](#legacy-hazards).

## `LTBL`, 24 bytes

One chunk in each of the 68 planet-family resources. It has the reference shape
already established for `INCL`, `ASND` and `MUSI`: an identifier and a name that
should select the same resource.

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x08` | `i16` | referenced resource identifier |
| `+0x0A` | `char[14]` | referenced resource name |

The reference resolves in the archive's light-ramp group, whose resources are
specified in
[Archive `PAL` colour tables and `LUMA` light ramps](palette.md). Agreement is
**complete**: in **68 of 68** records the identifier equals the identifier of
the co-stored name's symbol, and **no record uses a sentinel**. As elsewhere,
chunk names are stored lower case and symbol names upper case, so the comparison
must fold case.

**The resolved identifier's destination global has no reader.** The reference is
therefore inert in the traced module: the record resolves correctly and nothing
consumes the result. This is reported as measured rather than explained.

## `SDSC` and `SUPS`: a bounded negative, not a decoded record

`SDSC` (72 bytes) and `SUPS` (24 bytes) form the briefing family: 67 resources,
disjoint from both other families, one chunk of each tag per resource. They are
**not decoded here**, and this section exists so that their status is recorded
rather than rediscovered.

The traced handling of these two tags lives in the **campaign shell**, not in
the simulation module, and no consumer of what it produces was found in either
module. **One was found on 2026-12-23**: the dropship screen's constructor
(`0x100229FA`) takes `SDSC` `+0x14` as the starmates the mission allows, 0, 1 or
3, into career `+0x2E5F` (`mercs_formats::starmates`;
[hired aerotech pilots](../behavior/hired-aerotechs.md)). The rest of the two
records stays as below. The search boundary is exactly those two binaries, at the hashes in
[Source identity](#source-identity); nothing outside them was searched, and the
method caution recorded in
[BWD world construction](bwd-world-construction.md) applies — a tag dispatched
from a data table produces a false negative under an operand scan alone.

These two tags are among the six that document already lists as having no
recovered simulation consumer. That entry stands; this one narrows it by adding
that the shell-side handling exists and that the reading side is still missing.

## Legacy hazards

Each is a defect in the original that a compatible reader must report rather
than reproduce.

**`LITE` reads four bytes past the end of a 40-byte record.** Described in full
above. Inert in the shipped configuration because the frame driver overwrites
the destination every frame, and it returns the following chunk's tag constant
in all 68 resources rather than anything authored.

**`INIT`'s start-phase index is not bounds-checked** against its four-entry
threshold array, and one shipped record authors 250.

**`HTXT` copies its name with an unbounded string copy.** This is worse than the
bounded-but-overlong copy already recorded for `INCL` in
[BWD world construction](bwd-world-construction.md): there is no length limit at
all, so a name with no terminator inside its declared extent runs into whatever
follows the chunk. Two chassis-family tags share this defect; see
[BWD chassis reference records](bwd-chassis-references.md).

Across the name-bearing chunks of these fourteen tags, **every shipped name has
a terminator inside its declared extent**, so the hazard is latent rather than
live. A reader must still bound the name by the declared extent and report
whether a terminator was found, exactly as the `INCL` and `ASND` readers do.

## Reimplementation consequence

No new reader ships with this specification; these are small fixed-size records
that belong with the other fixed-size `BWD` chunk readers, and they must reuse
the existing bounded-name and identifier-sentinel helpers rather than a private
copy.

What a reimplementation must carry away:

- **Gravity is authored data, not a constant.** The compiled `0.0296` is one
  factor of two in a product whose other factor is per-map. Any code that treats
  `0.0296` as the vertical acceleration is correct on 21 of 68 maps and wrong on
  the other 47. The same applies wherever that magnitude is reused, including
  the jump-thrust arithmetic.
- **Carry the stored integer.** Apply `stored * 2^-16 * 0.0296` in `f32`, in that
  order. Do not recover a decimal multiplier first, and do not round; the shipped
  values are truncated.
- **Model the override branch**, or accept that a mission whose override record
  is present will use the wrong gravity. The producer of that record is not yet
  known, so the branch cannot be exercised end to end yet.
- **Force `day_length` to 1 before the modulo**, keep every divide an integer
  divide, and keep the 181 tick divisor identical to the heading update's.
- **`PLNT +0x48` is a negation.** Zero draws the ground quad.
- **`CLIM`'s zero means "no cutoff"**, through the disjunction, not through the
  comparison.
- **`HRZM`'s pair is raster-space**, rescaled once at mode set with divisors 319
  and 199. It is not a world height and must not enter world arithmetic.
- **Reject, do not clamp**, an out-of-range `INIT` start phase, and bound `LITE`
  to its declared 40 bytes.
- **Retain the unresolved fields' raw values.** Ten `PLNT` fields and four
  `LITE` parameters have no proved meaning; discarding them loses the only
  evidence a later trace will have. The two `VIEW` fields are the near and
  far draw distances, above.

Nothing in this family is a heightfield, and nothing here should be used to
build one by analogy. The ground is one flat quad at world `Y = 0`; see
[Environment parameters and the ground plane](environment-parameters.md).

## Open items

- **The producer of the record that overrides the authored gravity.** It is
  written outside the simulation module. This is the highest-value item here,
  because it can silently invalidate an otherwise correct implementation.
- ~~Which authored field supplies `start` in the day-clock expression.~~
  Resolved 2026-12-20: `start_phase` (`+0x10`), through the threshold it
  indexes; `+0x14` goes elsewhere.
- The meaning of the ten `PLNT` fields and four `LITE` parameters whose
  destinations are traced and whose readers were not decompiled. Their
  authored distributions are recorded above as the next discriminator. The
  two `VIEW` fields are resolved: the near and far draw distances.
- ~~What quantity `CLIM`'s gated helper measures, and therefore what its cutoff
  cuts off.~~ Resolved: a one-shot sound's distance from the listener, in
  metres; see the `CLIM` section.
- Whether `LTBL`'s resolved light-ramp identifier is read anywhere. It is not
  read in the traced module, and the reference resolves in all 68 records, which
  is an odd combination for authored data.
- Whether any authored `HTXT` name differs from the single shipped value. None
  does in this archive.
- The record contents of `SDSC` and `SUPS`, and the location of a reader for
  them.
- **A corpus figure this document does not reconstruct.** The accepted evidence
  reports 894 name-bearing chunks across these fourteen tags. The per-tag chunk
  counts in the family table above cannot be combined into 894 under any subset:
  the two attainable subtotals that bracket it are 879, every tag except `PITF`,
  and 945, all fourteen tags. The two figures therefore count different things.
  The negative result they support, that every shipped name terminates inside
  its declared extent, is not in doubt; which fields were counted is. This is
  recorded rather than reconciled by adjusting either number.

## Related specifications

- [BWD chassis reference records](bwd-chassis-references.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [Environment parameters and the ground plane](environment-parameters.md)
- [BWD authored image registry](bwd-image-registry.md)
- [Archive `PAL` colour tables and `LUMA` light ramps](palette.md)
- [BWD audio records](bwd-audio-records.md)
- [Primary Mech movement](../behavior/mech-movement.md)
- [Legacy simulation clock](../behavior/simulation-clock.md)
