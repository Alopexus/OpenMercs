# Archive `PAL` colour tables and `LUMA` light ramps

Status: **`PAL` layout, channel order, six-bit domain, the cross-fade and the
day clock that drives the base slot confirmed; the six-bit
widening's destination identified as an engine-side float vertex-colour table
rather than a device colour table; `LUMA` framing and light-level role
confirmed; `LUMA` consumer boundary probable; the `PALG` slot record specified
and read, with its observed identifier range corrected and the meaning of its
twenty slots still unclaimed**

## Source identity

- `mercsw.dll` SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- `MW2SHELL.DLL` SHA-256
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- `MW2.PRJ` SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Secondary source identity: the 8-bit-colour variant engine and its archive on
  the install media, which is the only proven consumer of `LUMA`.

Evidence type: `static`, with a read-only full-corpus scan of both groups.

## `PAL` layout

A `PAL` resource is 768 bytes with no header, no signature, and no trailing
data: 256 entries of three bytes each.

| Offset | Type | Meaning |
|---:|---|---|
| `entry * 3 + 0` | `u8` | red, six-bit |
| `entry * 3 + 1` | `u8` | green, six-bit |
| `entry * 3 + 2` | `u8` | blue, six-bit |

### Six-bit domain

Confidence: `confirmed`.

Channel values occupy 0 through 63, not 0 through 255. Three independent lines
of evidence agree:

1. Corpus: zero of 93,696 archived channel bytes exceed 63.
2. One consumer converts each channel to a floating-point colour component with
   a left shift of two applied first.
3. A separate lookup path indexes a ramp with 64 entries per channel, which only
   makes sense over the 0 through 63 domain.

The widening is a shift, not a rescale:

```text
eight_bit = six_bit << 2
```

The maximum six-bit value therefore widens to 252, not 255. A reimplementation
that "improves" this to a full-range rescale changes every colour in the game
and will not match reference captures.

#### Where the widened value goes

Confidence: `confirmed`, evidence `static`. `mercsw.dll` preferred address
`0x10004CC0`.

The shift is performed **engine-side**, and its destination is a 256-entry table
of 12-byte **floating-point** red, green, and blue triples at `0x102880C0`. That
table is a vertex-colour source.

It is **not** a device colour table, and the widened values never reach one. The
distinction matters because the two structures are both "256 colours derived
from a palette" and are otherwise unrelated: one is engine-side float triples
feeding the colour bytes of a
[render vertex record](render-vertex.md); the other is a 1,024-byte little-endian
byte table handed to a plugin through a texture descriptor. Nothing converts
between them.

### Channel order

Confidence: `confirmed`.

The order is red, green, blue. It is fixed independently of the archive by a
second consumer that builds a Win32 logical-palette entry array, whose public
structure field order is part of the platform interface rather than a project
inference.

### Corpus observations

122 archived palettes. Entry 255 is the per-channel maximum in 122 of 122.
Entry 0 is all zero in 120 of 122. This is the numeric basis for treating index
255 as the skipped or transparent index in class A
[`CEL` records](cel.md), a claim that remains `probable` there.

## Seam with the renderer colour table

The device-side colour table is 256 entries of four bytes; the archived table is
256 entries of three. This is not a contradiction and not a variant format, and
the reconciliation is now closed.

**On the model path the device never sees a `PAL` resource at all.** The
1,024-byte device colour table a model texture carries is the embedded table of
a class B [`CEL` record](cel.md), copied verbatim into a zero-filled buffer by
the runtime texture builder. Its fourth byte is that record's transparency byte,
authored in the image resource itself. See
the texture channel table.

The fourth byte therefore does not come from this format, in either of the two
senses that matter:

- it does not exist in a `PAL` resource, which is exactly 768 bytes of
  three-byte entries with no room for it; and
- no widened `PAL` entry reaches a device colour table to need one, because the
  widening's destination is the engine-side float table described above.

Where a `PAL` is converted into a platform palette-entry array, the fourth byte
of each entry is a constant flags value rather than an authored one. An importer
must allocate that byte itself and must not look for it in the resource. See
[the renderer texture handle specification](render-texture-handle.md).

## `LUMA` layout

A `LUMA` resource is 4,096 bytes with no header: 16 rows of 256 bytes.

| Offset | Type | Meaning |
|---:|---|---|
| `level * 256 + source_index` | `u8` | destination palette index |

The row index is a light level clamped to 0 through 15. The consumer offsets the
base pointer by `level * 256` and copies exactly one 256-byte row into the
rasteriser's remap buffer; the rasteriser then substitutes indices through that
single row.

It is therefore a **light ramp**: a per-level index remap. It is not a
translucency table, not a blend table, and not a two-operand mixing table. A
two-dimensional 256-by-256 reading of the same byte count would be wrong, and so
would any interpretation that consumes more than one row per draw.

### Corpus observations

All 5 archived resources are exactly 4,096 bytes. In 2 of the 5, the level-15
row is an exact identity permutation, which is the expected shape for a
full-brightness level in a remap table and is further evidence against a
blending interpretation.

**Some entries are fixed at every level** (measured 2026-10-04, task T3e;
the same in both archives): an entry whose 16 rows all map it to itself is
drawn at its own colour whatever the light, and, in `FOG`, through the fog.

| Resource | Entries fixed at every level |
| --- | --- |
| `STANDARD` (2) | 0, 4, 8, 12, 16–47, 80–127, 224–255 |
| `FOG` (1) | 4, 8, 12, 16–47, 80–111, 113–127, 224–255 |
| `FOGJJ` (4) | 4, 8, 12, 16–47, 80–127, 224–255 |
| `STANDAJJ` (5) | `STANDARD`'s and 48, 64, 128, 144, 160, 176, 192, 208 |
| `TRAINING` (3) | 0–48 and scattered others; its level 15 is the identity |

The shaded entries fall in ramps of sixteen (48–63, 64–79, 128–143 and on,
each row moving an entry down its own ramp). Entries 16 to 47 are the same in
103 of the archive's 122 palettes (every scene's day, dusk and night table but
the `REDA0T` set; the others are the vision modes' and the flashes'): a fire
ramp from white-yellow to dark red (16–31), a blue-white ramp (32–43) and
four reds (44–47). **They are the 8-bit build's lights**: of the 8-bit
archive's 1,167 palette-indexed images, the effects draw from them, and the
world's draw from the shaded ramps, but for the light panel `VLIGHT`, whose
panel is entries 253 and 254 (1,803 of its 4,096 texels). See
[ADR 0047](../decisions/0047-remade-textures.md), decision 12.

### Consumer boundary

Confidence: `probable`, evidence `static`.

`LUMA` is consumed only by the 8-bit software engine. The search boundary is
explicit: the 16-bit simulation and shell binaries named above reference the
group zero times, and the renderer plugin's light-ramp entry point is resolved
but never called from any traced path. The claim is not raised to `confirmed`
because an untraced indirect call in the plugin cannot be excluded from static
evidence alone; a runtime observation of the 16-bit path would settle it.

A modern renderer will normally not need `LUMA` at all. It is documented so that
a Classic-fidelity 8-bit path can reproduce the original lighting exactly.

## `PALG`: the world-side palette slot record

Confidence: `confirmed` for the record shape and the identifier resolution;
`tentative` for what the twenty slots mean. Evidence `static` plus a full-corpus
scan. `mercsw.dll` preferred addresses `0x1006B768` and `0x1006B46F`.

A `PALG` chunk is how the world side names `PAL` resources. It is a **fixed
48-byte chunk** under the BWD container grammar: the standard eight-byte chunk
header followed by twenty `i16` values, sign-extended by the consumer.

| Offset | Type | Meaning |
|---:|---|---|
| `0x00` | 8 bytes | BWD chunk header; see [BWD world construction](bwd-world-construction.md) |
| `0x08 + 2 * slot` | `i16` | `PAL` resource **identifier**, for `slot` in 0 through 19 |

The consumer at `0x1006B768` sign-extends each halfword and writes it into a
twenty-slot array at `0x100B6740`. A later cross-fade at `0x1006B46F` fetches
two `PAL` resources by slot, which is the confirmation that the stored values
are resource identifiers rather than indices into anything local to the chunk.

**What drives that cross-fade in play is the effect table.** Twelve of its
thirty-six records carry a signed slot **offset** at `+0x04`, which the spawner
adds to the world's current base slot at `0x100B1944` and forwards through
`0x1006B64F`, using the effect's own lifetime as the fade duration; the `cNUKE`
blast instead names the absolute slot `0x12` from two sites. So the twenty slots
are how a world authors the screen flash of every explosion it can produce. See
the effect record.

### Corpus

Independently reproduced from a read-only scan of the archive's `BWD` group:

| Measure | Value |
|---|---:|
| `PALG` chunks | 27 |
| resources containing one | 27 |
| chunks that are not exactly 48 bytes | 0 |
| halfwords | 540 |
| halfwords resolving to a live `PAL` identifier | 540 |
| identifier range **observed** | 2 through 121 |
| the palette group's identifier space | 1 through 122 |

This table is complete for the measurements this section claims.

Every one of the 540 halfwords resolves. Nothing authored is left over and
nothing dangles.

**The last two rows are different quantities, and an earlier revision of this
document conflated them.** It recorded the observed range as 1 through 122,
which is the palette group's identifier space — its 122 live symbols — rather
than anything measured inside a chunk. No `PALG` chunk names identifier 1 or
identifier 122. The observed range is 2 through 121, and both endpoints of the
group's space are unused by this record family.

The correction does not weaken the resolution result, which was never a claim
about the endpoints: all 540 halfwords resolve either way. It matters because a
reimplementation that validated a slot against "1 through 122" would be applying
a bound this format has never been observed to reach, and one that read a dense
one-based index out of the coincidence between `122` and the palette count would
be reading it out of the wrong measurement.

Distinct values per slot:

| Slots | Distinct values across the 27 chunks |
|---|---:|
| 0 – 11 | 27 |
| 12 – 15 | 7 |
| 16 – 19 | 1 |

This table is complete: it covers all twenty slots.

The slots are clearly not interchangeable: the first twelve vary per scene, the
next four take one of seven values, and the last four are constant across the
whole archive. Only slot 16 has a proven selector on the traced path. The rest
keep positional names.

The four constant slots hold:

| Slot | Identifier in all 27 chunks |
| ---: | ---: |
| 16 | 99 |
| 17 | 100 |
| 18 | 101 |
| 19 | 101 |

This table is complete for the constant slots.

**Slots 18 and 19 name the same palette in every chunk.** That is a fact about
the shipped data and not about the grammar: they are distinct fields at distinct
offsets, and nothing observed makes one an alias of the other. Its practical
value is a negative one. An importer that treated the two slots differently
would have no shipped input capable of revealing the difference, so their
distinctness cannot be tested against this archive at all — which is exactly the
situation in which a reimplementation quietly collapses two fields into one and
nothing notices.

### The asset closure is wider than the BWD closure

This resolves a question left open by the scene dependency closure in
[BWD world construction](bwd-world-construction.md), and it is a **property of
the reference mechanism, not a defect in that closure**.

`PALG` reaches a `PAL` by **PRJ resource identifier**, not by a BWD ingest edge.
A closure computed over BWD include and reference edges is therefore complete as
a BWD closure and incomplete as an asset closure: it will never contain a `PAL`,
however far it is walked, because no BWD edge points at one.

For the candidate scene, the `PALG` chunk lives in the resource `S20NPAL1`,
which is already inside the accepted 26-resource distinct set and carries
exactly one `PALG` chunk. The palettes it names are real dependencies of the
scene that the graph walk cannot see.

An importer must therefore run a second, identifier-keyed resolution pass over
`PALG` chunks after the graph walk, using the archive directory. A closure that
stops at the graph boundary is not wrong; it is answering a narrower question
than an asset importer asks.

### Implementation

`mercs_formats::bwd::parse_palette_group` reads one chunk and
`mercs_formats::bwd::palette_group_records` collects every chunk in a resource,
in chunk order. The chunk belongs to the BWD container grammar, so the reader
sits beside the other chunk readers rather than beside the `PAL` and `LUMA`
readers, which take bare resource content.

Four inputs are refused: a chunk carrying another tag, a declared size other
than 48, a declared size that disagrees with the supplied slice, and a slice
too short to hold the record.

Two things are deliberately **not** refused.

- A slot is decoded as a signed `i16`, because the consumer sign-extends it, and
  a negative value is retained rather than rejected.
- A slot outside the observed 2 through 121 is retained too. Deciding whether an
  identifier is live requires the archive directory, and a record reader that
  consulted one would stop being a record reader and would acquire an archive
  dependency that nothing else in this module has.

The slots keep positional names. Only slot 16 has a proven selector, and naming
the other nineteen from the distribution above would be promoting a label from a
frequency count.

## The cross-fade

Confidence `confirmed`, evidence `static`. `mercsw.dll` preferred addresses
`0x1006B46F` (the fade request), `0x1004A545` and `0x1004A653` (the fade
record's set-up and step), `0x1006B3F0` and `0x1006B34B` (the frame tail),
`0x1001F584` (the day clock) and `0x1006B802` (the start state).

This is how a `PALG` slot reaches the screen. The display is eight-bit and its
palette is animated; a fade blends two `PAL` resources byte by byte over a
number of frames and uploads the blend to the display every frame, and the
whole picture recolours with it.

**Correction, 2026-12-20: the whole picture recolours only in the 8-bit
build.** In the 16-bit build's hardware display path the upload
(`0x10047DAC`) refills only the 565 colour table at `0x100A4630`
(`0x1007DFA0`), which the HUD's sprites, text and rectangle fills read. The
world takes nothing from the animated base there: textures carry their own
tables, class 0 and class 1 faces read a float palette filled once a mission
from slot 0 (`0x10004D5D`, called from `0x10047206` before the frame loop),
and sky, fog and lights come from `SKYGND.PAR`. Across the thirteen palette
groups whose stages differ, the HUD's entries (0 to 15 and 240 to 255) are
the same in the day, dusk and night palettes, so a fade of the base shows
nothing in a 16-bit frame (`ICEB0FDA` differs slightly in four entries).

### The fade record

The record at `0x100B1910` holds three buffers of 768 bytes each — the current
table, a signed delta per byte, and a sixteen-bit accumulator per byte — and a
step count with a counter. Set-up copies `from` into the current table, stores
`to − from` **as a byte** in each delta, and zeroes the accumulators. Each
step, while the counter is below the step count:

```text
for every byte:
    accumulator += delta                      # sign-extended
    current     += accumulator / steps        # idiv, truncating
    accumulator  = accumulator % steps        # the remainder is kept
upload the current table to the display     # [0x100A6850]->0x18
counter += 1
```

An integer line-drawing fade: after `steps` steps every byte has moved by
exactly its delta and the table is `to`. The bytes are the six-bit stored
values; widening happens on upload.

### The request

`0x1006B46F(slot, duration_ticks, mode)` starts a fade to the `PAL` a slot
names, with three modes:

| Mode | Who asks | What it does |
| ---: | --- | --- |
| 0 | the day clock, the return leg | fade to the slot over the duration and hold it |
| 1 | the effect spawner, `0x1001271D` | **halve the duration**, fade to the slot, then fade back over the same count |
| 2 | the pool update for the nuke, `0x10012905` | **one step** to the slot, then fade back over the whole duration |

The step count is the duration divided by the frame's tick delta, truncated
and at least one, or twenty when no tick has passed. **A fade already running
refuses a mode 1 or mode 2 request** and returns without starting; a mode 0
request takes over from the blended table where it stands. Otherwise the fade
starts from the current slot's `PAL`. The return leg is a mode 0 fade back to
the slot the request came from, started by the frame tail when the first leg
lands, over the count the request recorded.

### The frame tail

Every frame, after drawing: the fade steps and its remaining count falls; when
it reaches zero the current slot becomes the target, and either the return leg
starts or a finished flag is set. Then, if the flag is set and nothing is
fading, the flag is cleared and **the base slot's `PAL` is uploaded and made
current**. So a mode 0 fade to a slot that is not the base is a transient
that snaps back to the base as it lands, and a flash lands exactly on the base
it came from.

### The base slot and the day clock

The subsystem starts at `0x1006B802` on slot 16, the constant palette every
`PALG` names there. The day clock at `0x1001F584` then picks the base. It runs
on the mission tick as seconds — 181 ticks each — from noon of an 86,400-second
day, with stage thresholds at 5, 7, 17 and 19 hours (`0x1001F4F0`), and checks
every 1,810 ticks after two warm-up frames which stage the hour falls in:

| Stage | Hours | Slot | Fade, ticks |
| ---: | --- | ---: | ---: |
| 0 | 05:00 – 07:00 | 4 | 2,715 |
| 1 | 07:00 – 17:00 | 0 | 2,715 |
| 2 | 17:00 – 19:00 | 4 | 3,620 |
| 3 | 19:00 – 05:00 | 8 | 2,715 |

A stage change fades to its slot in mode 0 and makes that slot the base
(`0x1006B7BB`). **The first selection fades over 362 ticks instead**, on the
third frame, so a mission opens with a two-second fade from slot 16 to slot 0
and stays there for five hours of play. The twelve per-scene slots are
therefore three lighting states four apart — 0, 4 and 8 — each with the two
flash slots above it that the effect records' offsets of `1` and `2` reach.

**Correction, 2026-12-20: noon is only the start's default.** Noon (43,200
of an 86,400-second day) is the `.data` value of the start, `[0x10090158]`,
read when the start phase `[0x10090140]` is −1. The planet's `INIT` handler
writes that phase from the record's `start_phase` (`0x10071264`; a net
match's time-of-day byte instead, `0x10071256`), and the clock's start
(`0x1001F4F0`) then takes the threshold the phase indexes as the start
(`0x1001F546`–`0x1001F552`), in the planet's own day length (`PLNT +0x14`):
phase 0 starts at 05:00 (stage 0, slot 4), 1 at 07:00 (slot 0), 2 at 17:00
(slot 4), 3 at 19:00 (stage 3, slot 8, the `..NI` palettes). The 8-bit build
does the same (`0x100642D4`, `0x10015F3D`; stage table `0x1006EE08`). On the
16-bit archive's 68 planets that is 39 starting by day, 19 at slot 4 and nine
at night (`big1`, `dou1`, `gra2`, `gra5`, `mcc2`, `out1`, `out4`, `rog1`,
`sol3`), with `spa1`'s 250 out of range. This project's `PaletteState` still
starts every mission at noon; that is not changed by this note.

**Second correction, 2026-12-20: the day is the planet's, and it is long.**
The 86,400 seconds above are only the `.data` default of `[0x10090150]`. The
planet's `PLNT` handler overwrites it with `PLNT +0x14` (`0x10070F70`; 8-bit
`0x10064071`), and an hour is that day divided by 24. On 64 of the 68 planets
the day is 1,000,000 seconds, so the shortest stage lasts about 23 hours of
play and "stays there for five hours of play" above is wrong: on those
planets the stage a mission starts in is the stage it ends in. Two planets
turn during a mission, in both builds: `iva3` and `iva5`, with a
5,000-second day, start at dawn, reach day at about 6 minutes 56 seconds,
dusk at 41 minutes 36 seconds and night at 48 minutes 32 seconds. `tra2`'s
100,000-second day turns after 11.6 hours. `spa1`'s 1,000-second day (the
16-bit archive only) cycles every 16.7 minutes, but its palette group holds
one palette. Nothing but the palette base reads the clock: no AI, sensor,
visibility or light code (an index of both images' instructions and a scan
for each global's address). And "the 8-bit build does the same" holds for
the code only: the 8-bit archive's planet records differ from the 16-bit's
in seven places (`bet2` to `bet5`, `mcc4`, `mcc7`, `spa1`), 40 planets
starting by day, 8 at 05:00, 9 at 17:00 and 11 at night. Read on 20 December
2026; nobody has watched either build run a planet through a stage.

### The flash's base is a global of its own

Read 2026-10-05 (N05), both builds. The spawner's request `0x1006B64F`
(8-bit `0x10060020`, its one caller the spawner's `0x1000CC16`) adds the
record's offset to `[0x100B1944]` (8-bit `[0x1008E88C]`), **not** to the
base slot `[0x100A110C]` (8-bit `[0x1008316C]`). The two are written
together by the base setter `0x1006B7BB` (8-bit `0x10060180`), whose two
callers are the day clock's stage apply and light amplification, and by a
second setter `0x1006B7EC` (8-bit `0x100601B0`) that nothing calls, reads or
holds an address of. The start state `0x1006B802` (8-bit `0x100601C0`)
writes 16 to the current and the base slot and leaves `[0x100B1944]` alone:
it lies past the initialised `.data` and loads as zero (both builds), and the
DLL is loaded fresh for every mission. So until the day clock's first stage
on the third frame:

| Global | Value |
| --- | ---: |
| current slot | 16 |
| base slot | 16 |
| flash base | 0 |

and a flash spawned in those frames reaches slot 1 or 2 — the noon base's own
palette on shipped data — not slot 17, `ZAPPED`, red (63, 0, 0) at entries
0–239. The fade it starts runs from the neutral black to the noon palette, a
fade-in, and the stage's hold takes it over where it stands.

This client had used the base slot. On `sig2scn1`, where actors 9 and 10 are
destroyed on the first tick and effects 3 and 11 spawn from tick 12, a window
whose second frame carried 64 ticks flashed slot 17 before the first stage,
and the stage's hold then faded in from red: the owner's "from red, not from
black" (2026-10-05). `PaletteState::flash_base` is the global, zero at the
start and set by `set_base`.

The same global is the one dynamic lighting
reads as its "pixel mode": `0x1002ED9E`–`0x1002EDB2` take the scalar branch
for `12 <= [0x100B1944] < 16`, which on the traced writers is light
amplification's slot 12 alone. Not followed further here; the 8-bit build
reads `[0x1008E88C]` only in the request.

### Light amplification holds slot 12

Read 2026-09-18. `INFRARED` — `l` in the shipped `GAMEKEY.MAP`, action 191 —
dispatches to `0x100272F7`, which calls `0x1001F733(0, [0x10250F88] == 0)`:

```text
if on == [0x10250F88]:                      return
if on:
    if HUD element [0x1025F080]'s state >= 1: return   /* sensor damage */
    [0x10250F88] = 1
    [0x100A6BB8] = 0                        /* the day clock applies nothing */
    0x1006B7BB(12, 0xB5)                    /* fade to slot 12, make it the base */
    0x10007134(0x95, 100, 0x40, 5, 0x50)
    0x10010AB9(0x1C, 1)                     /* "Light amplification engaged" */
else:
    [0x100A6BB8] = 1;  [0x10090140] = -1;  [0x10250F84] = 0
```

Switching off frees the clock and forces it to re-apply its stage on the next
frame. The stage apply `0x1001F6A1` sees the flag still set, fades over 181
ticks instead of the table's duration and clears it. The day clock also
switches light amplification off when that HUD element's state reaches 1
(`0x1001F591`), and `0x1006A18B` is an options setter that reaches the same
toggle. Slot 12 is authored per scene with one of seven values; on `wou1scn1`
it is a grey ramp. `ENHANCED_VISION` (action 192) has a handler that does
nothing (`0x100272E8`); *image enhancement* is render mode 1, set through the
options setter.

Built as `PaletteState::set_light_amplification`, on `l`. Because this client
composes the world in true colour, the picture is read back through the
display palette, from the base it engaged from, for as long as light
amplification holds and while it fades back (`PaletteState::light_view`).
The HUD element damage gates are built (2026-09-18): the radar element's
state, `MissionRuntime::hud_element_states[0]`, refuses the engage and
switches light amplification off at 1 or more.

### What flashes, and when it is refused

A spawn flashes only from inside the spawner's camera-effect block, which
effect record `+0x10` gates: eleven records carry both that gate and a slot
offset, and the nuke flashes slot 18 from the pool update instead. While a
camera effect is running, a new spawn takes it over — and flashes — only if it
is nearer the camera than the one running (`0x10012580`–`0x100125F0`). See
the effect record.

### What the archive authors for it

Measured over every mission scene's closure, and asserted by
`crates/mercs-app/tests/integration/render_effects.rs`:

| Measure | Value |
| --- | ---: |
| mission scenes | 108 |
| scenes whose closure authors a `PALG` | 68 |
| scenes whose closure authors none — every generated `mis*scn*` scene | 40 |
| scenes, of the 68, whose slots all resolve to a live `PAL` | 68 |
| scenes in which slot 1 or 2 differs from slot 0, 5 or 6 from 4, 9 or 10 from 8 | **0** |
| scenes in which slot 18 differs from slot 0 | 68 |

**The eleven records' flash is invisible on shipped data.** In every scene
that authors a `PALG`, the flash slots above each of the three bases name the
base's own palette, so the fade the spawner starts runs between identical
tables and the display never changes. The mechanism is real and complete; the
data never gives it a second palette. The one visible flash in the shipped
game is the nuke's, whose absolute slot 18 differs from the base in every
scene. A scene with no `PALG` flashes nothing: the loader's array holds no
identifier the fade can load.

A second fade record at `0x100B1930`, with its own flag at `0x100B1950`, is
set up by `0x1006B66E` from the current slot's palette with a fixed step of
`0x80` and a count of 16; it has no caller in the traced paths and is not
specified here.

### The nuke's table against the bases, over the corpus

Measured 2026-09-08 by `crates/mercs-app/tests/integration/corpus_nuke_palette.rs`
(ignored; `MERCS_PRJ`), for the GPU plan's question whether the nuke's
flash could be arithmetic on a colour rather than a lookup:

| Measure | Value |
| --- | ---: |
| scenes with a `PALG` | 68 |
| distinct tables at slot 18 | 1 (identifier 101) |
| its entries that are pure white | 241 |
| its entries that are not: indices | 240 through 254 |
| what they hold | a grey ramp, `0, 4, 8, 13, 17, 21, 25, 29, 34, 38, 42, 46, 50, 55, 59` |
| distinct base tables at slots 0, 4, 8 | 22 each |
| bases holding the same ramp at 240–254 | all |
| distinct base colours under slot 0 | 1,750 |
| of which meeting white and nothing else | 1,735 |
| of which meeting both their own grey and white | 15, the ramp's greys, which also occur below 240 |

So the nuke's flash is a white-out of every index outside a reserved
grey ramp the flash preserves, and the exception is by index: a colour
alone cannot say whether a black pixel came from index 240, which stays,
or from one of the eleven other black entries a typical base carries,
which white out. The reproduction's read-back lookup stays.

## Reimplementation

`mercs_formats::palette::PaletteFade` is the fade record and its step,
byte-exact, with a test per property. `mercs_app::palette_flash::PaletteState`
is the request, the frame tail, the day clock and the spawn gate, driven by
the simulation's tick and the pool's spawns. `mercs_render::palette::PaletteRemap`
is the one divergence, labelled where it lives: this project's framebuffer
holds colours rather than indices, so a flash is applied to the finished
frame by reading each pixel back to its nearest base-palette entry and
writing it out through the palette on display — and left alone while the
display shows the base, so the picture is never quantised for nothing.
`MERCS_EIGHT_BIT=1` on the software rasteriser removes that exemption on
purpose: `PaletteRemap::quantise` puts every finished frame through the
palette on display, HUD included, as the original's eight-bit display did,
which is the period option's Enhanced-of-the-past look (2026-09-08).
`MERCS_FADES=analytic` (2026-09-09) shows the fades that need no read-back
at all: where one of a fade's two tables is one colour but the reserved
ramp — the neutral black the mission opens from, the nuke's white — every
display entry is that colour at one weight over the base, and
`PaletteState::analytic_transition` hands the devices the blend to apply
to each pixel (`mercs_render::palette::Transition`). The opening fade-in
and the nuke's flash and return show through it, quantisation-free; a
stage change, between two full palettes, does not.

**The opening frames** (N05, 2026-10-05). Before the day clock's first stage
the display is the neutral, so once the frame tail has run the transition is
black at full weight: the first presented frames are black, as the
original's are. A hold that takes a running leg over carries that leg's
weight on — the stage taking over a flash spawned in those frames — so the
blend stays one constant over one picture throughout. The picture must be
the base's, or the base must still be the neutral. The read-back
(`PaletteState::read_back_due`) is refused while the picture would be read
back from the neutral: a true-colour frame was never composed through it,
and the read-back kept only the reserved grey ramp, a grey frame. And the
window does not owe the simulation the first frame's draw, as it does not
owe the time the devices took to attach or the mission menu was up: the
frame after it carried 21 steps on the desktop and 64 — the accumulator's
most — on the VR stand-in, whose first frame for the eyes it was, inside
the palette's two warm-up frames. A flash started in such a frame runs in a
step or a few (126 ticks over the frame's), so the opening fade-in started
part-way or not at all. The original's frame delta (`0x10016022`, the
timer's advance) has no cap and no reset, but its warm-up frames carry about
2.5 ticks each. `MERCS_PALETTE_TRACE=1` prints every frame the base is not
on display: its ticks, the slots and what the display shows.

**The opening's pace** (C5, 2026-10-13). The first stage's fade is 362 ticks
(16-bit `0x1001F6F8`, 8-bit `0x100160B1`) over the tick delta of the frame
it starts on, in 16.16, at least one step and twenty with no delta (16-bit
`0x1006B525`–`0x1006B58D`, delta `[0x100A6644]`; 8-bit
`0x1005FF3F`–`0x1005FF71`, delta `[0x100836B4]`), one step a frame. So it
lasts 362 ticks, about two seconds, only while the frames after the stage
carry the stage frame's ticks; a stage frame with none runs it in twenty
frames, falling fast and then slowly against the frames that do carry
ticks, and one with a stall's 64 in five. This client shows the opening's
black **evenly over 362 ticks' worth of frame time** (1,988,828 µs) from
the stage frame instead, in both presets, and keeps the recovered step
count under `MERCS_OPENING_FADE_PACE=recovered`
(`mercs_app::palette_flash::OpeningPace`; ADR 0019, *The opening fade's
even pace*). The palette state steps as recovered either way; the even
black is the wrapper's. The eight-bit look, which shows the display
palette itself, keeps the recovered pace.

`mercs_formats::palette::parse_pal` requires exactly 768 bytes, rejects any
channel byte above 63, and exposes 256 entries in stored order plus the
six-bit-to-eight-bit widening as an explicit method.

`mercs_formats::palette::parse_luma` requires exactly 4,096 bytes and exposes 16
rows of 256 with a checked row accessor. A separate accessor reproduces the
consumer's level clamp for Classic-fidelity callers.

Decoded colour tables and ramp rows are original content. The readers keep them
in memory for a runtime; probes must report only metadata.

## Related specifications

- [Archive `CEL` image records](cel.md)
- [PRJ resource archive](prj.md)
- [Renderer texture handles](render-texture-handle.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- Texture channel table
- [Render vertex record](render-vertex.md)
