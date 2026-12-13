# POLY per-face surface word

Status: **bit-field decode confirmed at four independent dispatch sites; the
class table, the texture-channel bias, and the class 0x3000 split confirmed; the
load-time substitution path confirmed dead in this module; full-corpus
decomposition reproduced independently; the camouflage remap that shares the
load path identified and specified separately, which closes the hook
configuration and alternate-filter open items and corrects both**

## Source identity

- `mercsw.dll` SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`, 732,672
  bytes
- `MW2.PRJ` SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`,
  51,841,737 bytes

Evidence type: `static`, with a read-only full-corpus scan of the archive's
`POLY` group. Every preferred address below belongs to `mercsw.dll` and is
meaningless against any other module; addresses from the renderer plugins are
never combined with these. No original records, payloads, listings, or decoded
geometry are stored in this repository.

## Headline result

The per-face `surface_word` described in
[the POLY geometry specification](poly.md) is a **packed bit-field decoded
arithmetically**. It is not an index into an authored table, not a resource
identifier, and not a string handle.

```text
class   = word & 0xF000
mid     = word & 0x0F00
channel = word & 0x00FF
```

The high nibble selects a dispatch arm. What the remaining twelve bits mean is a
property of that arm, and the arms do not agree with each other — which is the
single most important thing to carry into a reimplementation, because a decoder
that applies one arm's split to another arm's word produces a plausible wrong
answer rather than an error.

The class nibble decode was read at four independent sites: `0x1001AFB0`,
`0x1005581D`, `0x1005100A`, and `0x10053040`. Four separate readers agreeing on
the same four-bit field is why the layout is `confirmed` rather than inferred
from the shape of the value distribution.

## Class dispatch

Recovered from the dispatcher at `0x10053040`. This table is a **subset**: it
lists the eleven classes with an arm recovered in this reading, and the five
that have none are named below it rather than omitted.

| Class | Effect on the traced path |
| --- | --- |
| `0x0000` | untextured, per-vertex colour, submission mode `0x0F`, null texture handle |
| `0x1000` | untextured, per-vertex colour, submission mode `0x0F`, null texture handle |
| `0x2000` | **16-bit: no handler; nothing is drawn. 8-bit: textured, channel `word & 0xFF`, keyed** (V11, see below) |
| `0x3000` | requires `word & 0xF` to be 0 or 3; index is `(word & 0xFF0) >> 4` |
| `0x4000` | untextured, submission mode `0x0F`, flag taken from `word & 0xFF` |
| `0x5000` | textured; channel is `word & 0xFF`. **The windscreen's class**, see below |
| `0x6000` | textured; channel is `word & 0xFF`, with `[0x1009E95C]` forced to 1 for the submission |
| `0x7000` | textured; additionally a sub-parameter `(word & 0xF00) >> 8` |
| `0x8000` | pass-through, handled with `word & 0xFFF` |
| `0x9000` | pass-through, handled with `word & 0xFFF` |
| `0xA000` | untextured, submission mode `0x12` |

Submission modes are the selector described in
[the render vertex record](render-vertex.md); mode `0x0F` is the untextured
constant-colour family and `0x12` is a line family.

Classes `0xB000` through `0xF000` have **no arm recorded in this reading of the
dispatcher**. That is a statement about what was read, not a claim that the
dispatcher rejects them. They are retained as members of a closed set with no
recovered behaviour rather than being dropped.

Class `0x2000` deserves its own sentence. Its faces are shaded by the filter
stage and then reach a dispatcher that has nowhere to send them, so they are
**authored, processed, and never drawn**. 452 shipped faces across 4 distinct
values are in this state. A reimplementation that "helpfully" draws them will
add geometry the original never displayed.

**That is the 16-bit build's dispatcher (`0x10053040`, read again for stage
7: it tests 0x1000, 0, 0x4000, 0x3000, 0x6000, 0x5000, 0x8000, 0x7000, 0x9000
and 0xA000 and falls through to the exit `0x100536EE`). The 8-bit build's
dispatcher `0x1003D000` has a class 2 arm at `0x1003D125`**, gated on the
textures-on flag like 5, 6 and 7: it takes the channel `word & 0xFF` and the
shade `(word >> 8) & 0xF`, rescales the texels as class 5 does and calls the
texture submitter `0x10001090`, which adds the `0x100` bias and shows the
identifier's current frame; its filter joins class 2 to the class 5 branch
(`0x10013553`). The four words: `0x2447` (104 faces, every rotor disc and
`S_1AHUEY`, `V_BHELOB`, `V_BRADB`, `VA1HELOB`, `VA1RADB`), `0x2070` (212,
the force fields `TL1HEXG*` and `TL1SHIEL`), `0x24C6` (134, `*TFBSI`) and
`0x24EC` (2, `S_1MOONA`), the same in both archives. **This client draws a
chassis's class 2 faces, the rotor discs, by the flight's rotor look**
(`Presentation::rotor`: the 8-bit build's keyed flipbook under Classic, a
modern spun rotor under Enhanced; `mercs-client`'s `rotor`; ADR 0058, a
placeholder).

**What the scenes place** (V12, both archives: every resource's `OBJ`
records, and every one of the 108 scenes assembled, `mercs-app`'s archive
test `class2_census`): of the 23 `POLY` resources only three kinds are ever
drawn. `AIRCRFTA`'s rotor (`AA1BLADE`..`AA4BLADE`, two faces at each detail
level) on `bet1scn1`, `bet2scn1`, `bet5scn1`, `iva2scn1`, `iva4scn1` and
`sur1scn1`; `S_1AHUEY`, a tandem rotor craft whose four `0x2447` faces are
two seven-sided discs about 30 m apart (1.7 m apart in height), placed as
`BET4ARE2` #1 (bet4's rescue helicopter) and `WOL1ARE5` #1, **each flown by
a one-shot path task**, not parked; and the lattice towers `SAATFBSI`,
`S_ATFBSI` and `SCFTFBSI` (word `0x24C6`, 105 faces a tower; `MCC1ARE3` #2,
#3, #7 on `mcc1scn1`, `MCC2ARE2` and `MCC2ARE4` #3, #4, #10 on `mcc2scn1`).
**No resource of either archive places** `V_BRADB`, `VA1RADB`, `V_BHELOB`,
`VA1HELOB` (nor `V_BRAD`, `VA1RAD`, `V_BHELOA`, `VA1HELOA`), the force
fields `TL1HEXG*` and `TL1SHIEL`, or the moon `S_1MOONA`; and no scene's
actors include `AIRCRFTB`, `E`-`H`, `X`, `Y`, `Z` or `CHOPPERA`. The
channels bind, in this archive: `0x147` the nine `A9HELE` frames (period
45, mode 1) on every map placing a rotor; `0x1C6` one still keyed image,
`M1TWLEGS` on mcc1 and `UTRWLD13` on mcc2 (64×64, mode 2, 55% clear: a
braced lattice panel), where the 8-bit archive binds its palette image
`STRWLD13` (the same lattice) on both; `0x170` the explosion library's
two-frame ring `A9WLAF01`-`02`; `0x1EC` nothing here, `MOON2` or `PLANET0`
in some 8-bit libraries. **This client draws the world's class 2 faces
too** (`mercs-client`'s `class2_world`, V12; ADR 0064, a placeholder): a
rotor disc by the flight's rotor look, spun only while a path task flies
its craft, and any other channel on the frame its registry clock is on,
keyed; a face whose channel binds no frame is left out, never flat
(`MERCS_WORLD_CLASS2=flat` is the control).

### Class `0x5000` is the windscreen's, and it is class 6 minus one statement

Recovered 2026-09-12. The two rows above look interchangeable and the data
says they are not used interchangeably: **every class-5 face in the whole
chassis corpus is a `WINSH` face**, 284 of them across 63 of the 65 chassis,
and every one names channel `0x8C` — the channel `0x10001081` animates. No
other part of any chassis authors either the class or the channel.

The dispatcher gives both classes the same call with the same seven arguments.
Class 6 saves `[0x1009E95C]`, forces it to `1` for the duration and restores
it; class 5 does not. That global is offset `0x4C` of the render-state block
at `0x1009E910`, is reset to `0` by `0x1003F152`, is forced to `0` around the
2D screen quad `0x10054DC9`, and is consumed only by the predicate
`0x1004EC06` — reached through a data table at `0x1009C28C` — which answers
true when `[0x100A1100] == 1` or `[0x1009E95C] == 0`. **What that predicate
gates is not recovered.** It is not needed for the picture: the animation the
canopy shows is selected by the channel, not by the class.

See [the cockpit](../behavior/cockpit.md), *What makes a Mech's windscreen
glass*.

## The texture channel bias

For a textured class the eight-bit channel byte is biased before it indexes the
runtime table:

```text
table_index = (word & 0xFF) + 0x100
```

The bias is applied in the draw path at `0x10001081`, with the addition itself
at `0x10001124`. A second draw path at `0x100019C1` applies the same bias, so
the bias is a property of the binding rather than of one call site. The
accessor's bound is `0x200`; see
the texture channel table.

The arithmetic consequence is exact and is worth stating as a range rather than
as a formula. The two rows below are the **endpoints only**, not an enumeration;
every byte between them maps linearly:

| Channel byte | Table index |
| ---: | ---: |
| 0 | 256 |
| 255 | 511 |

An eight-bit channel therefore addresses **exactly the upper half** of the
512-entry table and can never reach the lower half. The maximum channel byte
observed in shipped faces is 255, which biases to 511, so the authored range
fills that upper half to its last slot.

**This does not mean the lower half is unused, and it does not mean the two
halves split into "effects" and "models".** The authoring side reaches both
halves: a concurrent measurement of BWD-authored identifiers found values
spanning the whole 0 through 511 range, with 243 distinct values at or above
256, and the world ground surface bound at identifier 330. What the `+0x100`
bias restricts is the range a **POLY face** can name, not the range the table
holds.

### A decoder must mask eight bits, not nine

The channel is `word & 0xFF`. It is not `word & 0x1FF`. The nine-bit reading is
the mistake this specification exists to prevent: it looks correct because the
table has 512 entries, it produces in-range indices for every shipped value, and
it silently folds bit 8 — which is part of the mid-nibble, not part of the
channel — into the index. Mask eight bits and add the bias afterwards.

## Class 0x3000 splits the low twelve bits differently

Class `0x3000` uses a split that shares no field boundary with the textured
classes:

```text
selector = word & 0x000F          # accepted values are 0 and 3
index    = (word & 0x0FF0) >> 4
```

Compare the two readings of one word, `0x35A3`:

| Reading | Selector | Index or channel |
| --- | ---: | ---: |
| class 0x3000 split | 3 | `0x5A` |
| class 0x5000 split | — | `0xA3` |

The two disagree. A decoder that reuses the class-5 split for a class-3 face
gets a different index and no diagnostic, so the divergence has its own test in
the reader.

The accepted reading records the class `0x3000` index derivation but does **not**
record that index passing through the `+0x100` bias that the class 5, 6, and 7
channel byte takes. Do not assume it does.

## The mid-nibble is not authored for classes 2, 5, 6, and 7

The primary filter at `0x1001AFB0` **discards bits 8 through 11 of the authored
word** for classes `0x2000`, `0x5000`, `0x6000`, and `0x7000`, and substitutes a
shade level computed at run time.

So for the great majority of shipped faces the mid-nibble is not an authored
field at all: whatever the authoring tool wrote there is overwritten before the
value reaches the dispatcher. The reader still exposes the stored bits, because
they are stored, but a consumer must not treat them as an authored parameter for
those classes. Class `0x7000`'s sub-parameter is read at the dispatcher from the
same bit positions, which is a divergence between the two stages rather than a
contradiction, and it is recorded as an open item below.

## Bit 0x8000 is not a live indirection

Bit `0x8000` has been described elsewhere as selecting "a runtime indirection
path". Two separate facts replace that description, and both matter.

### At load time the substitution table is dead

The load path at `0x100745EB` implements:

```text
if word & 0x8000:
    word &= 0x7FFF
    if table != NULL and word <= limit:
        word = table32[word]
```

The pointer and limit pair that gates this substitution lives at `0x100B19A8`
and `0x100B19CC`. The **only** writer of that pair is `0x10073B80`, and
`0x10073B80` has **zero call sites**. Nothing in this module ever installs a
substitution table, so the table pointer is always null and the substitution
never fires.

Search boundary, stated because a zero result is only as good as its method:
every reference recorded by the reference manager to `0x10073B80` across all
initialised blocks was enumerated. The same query form returned non-zero counts
for several control addresses, so the method recovers references where they
exist. The claim is bounded to this module: an untraced installer in another
image is not excluded.

### At draw time it is simply the class nibble's top bit

The dispatcher does not treat `0x8000` specially. It is bit 15 of the four-bit
class field, so a word with it set selects class `0x8000` or `0x9000` — the two
pass-through arms — exactly as the class table above says.

### It is set in zero shipped faces

Bit `0x8000` is set in **0 of 198,157** shipped faces, and no shipped value
falls in any class above `0x7000`. That figure was reproduced independently.
Both the load-time substitution and the two pass-through classes are therefore
unexercised by shipped data on every axis measured.

## The same load path carries the camouflage remap

`0x100745EB` is not only the home of the dead substitution above. Before that
substitution it applies a **per-team channel remap**, and a face that reaches it
with one of seven specific low bytes can be drawn with a channel other than the
one it names.

The remap is gated on `0x100B19E0`, with a mode word at `0x100B19E4` and an
actor index at `0x100B19E8`. Two functions arm it, and the mode they write
decides which arm runs:

| Enabler | Mode | Effect on an eligible low byte |
|---|---:|---|
| `0x1001E9DF` | `0x100` | the remap runs |
| `0x1005F729` | `0x200` | the word is returned unchanged |

An earlier reading recorded `0x1001E9DF` as the only enabler. **There are two**,
and the second one's mode suppresses the six-channel arm, so a reimplementation
built on the single-enabler reading would camouflage effect and projectile
models that the original leaves alone.

Two consequences belong to this specification, and the rest belongs to
the camouflage channel remap.

- **Low bytes `0x00`, `0x02`, `0x04`, `0x06`, `0x08`, `0x0A` and `0x3F` are
  reserved by that remap.** For a camouflaged actor those seven are inputs to a
  substitution rather than final channels. Every other low byte passes through
  untouched.
- **The decode in this document is unaffected.** The remap consumes and produces
  the same packed word with the same field boundaries; it rewrites the low byte
  and, on one arm, adds to the assembled value. Nothing about the class nibble,
  the mid-nibble, or the `+0x100` bias changes.

## Full-corpus decomposition

Reproduced independently from a read-only scan of the archive's `POLY` group.
The totals are the accepted corpus totals from
[the POLY geometry specification](poly.md); this table decomposes them, it does
not restate a different measurement. Both tables in this section are
**complete**: every observed class appears, and the class rows sum to the corpus
totals.

| Class | Distinct values | Faces |
| --- | ---: | ---: |
| `0x0000` | 18 | 860 |
| `0x1000` | 65 | 13,391 |
| `0x2000` | 4 | 452 |
| `0x3000` | 194 | 560 |
| `0x4000` | 28 | 23,167 |
| `0x5000` | 185 | 90,621 |
| `0x6000` | 69 | 64,196 |
| `0x7000` | 150 | 4,910 |
| **Total** | **713** | **198,157** |

Grouped by what the dispatcher does with them:

| Group | Classes | Distinct values | Faces | Share of faces |
| --- | --- | ---: | ---: | ---: |
| textured | 3, 5, 6, 7 | 598 | 160,287 | 80.9% |
| untextured | 0, 1, 4 | 111 | 37,418 | 18.9% |
| never drawn | 2 | 4 | 452 | 0.2% |
| any class above 7 | 8 – 15 | 0 | 0 | 0% |

713 distinct values is the same figure the geometry specification reports for
the raw word, which is the arithmetic check that this decomposition partitions
the observed set rather than sampling it.

## Reimplementation

`mercs_formats::poly::SurfaceWord` is a **view over the stored halfword that
performs bit extraction and nothing else**. It does not resolve an image, does
not consult a table, and does not decide what a class means. Every accessor is
one mask and at most one shift:

- `class_nibble` and `class`, the latter a closed `SurfaceClass` enumeration
  covering all sixteen nibble values with the eight unobserved members retained;
- `channel`, the raw low byte, and `biased_channel`, that byte plus `0x100`,
  returned as a `u16` that is always within `0x100..=0x1FF`;
- `mid_nibble`, exposed with the warning above attached to it;
- `class3_selector`, `class3_index`, and `class3_selector_accepted`, kept
  separate from the textured split so the two cannot be confused at a call site;
- `class89_field`, the low twelve bits the two pass-through arms use;
- `indirect`, the state of bit `0x8000`.

`PolyFace::surface` returns the view; the raw word remains available as
`PolyFace::surface_word`, and nothing in the parser consults either one.

The synthetic tests assert the properties this specification says are easy to
get wrong: that the channel is `word & 0xFF` and never `word & 0x1FF` across all
eight observed classes plus the two pass-through classes, that every one of the
256 channel bytes biases into `0x100..=0x1FF` with `0xFF` mapping to 511, and
that the class `0x3000` split disagrees with the class `0x5000` split on a word
where a reused split would silently succeed. No test loads an original file.

Deliberately **not** implemented: the runtime texture channel table, the
per-submission descriptor, and anything that would resolve a channel to pixels.
Those are the renderer boundary and are described, unimplemented, in
the texture channel table
under the standing architecture rule.

## Rejected interpretations

| Interpretation | Why it was rejected |
| --- | --- |
| the surface word is an index into an authored per-model table | the dispatcher decodes it arithmetically; no table lookup occurs on the draw path |
| the low nine bits are the texture channel | the mask is eight bits; bit 8 belongs to the mid-nibble, and the `+0x100` bias supplies the ninth bit |
| every class shares one field split | class `0x3000` uses `& 0xF` and `(& 0xFF0) >> 4`, which shares no boundary with the textured split |
| the mid-nibble is an authored parameter | for classes 2, 5, 6, and 7 the filter overwrites it with a computed shade level, which is the light index with the node's damage level folded in |
| bit `0x8000` selects a live runtime indirection | the substitution table's only writer has zero call sites, and the bit is set in zero shipped faces |
| the alternate filter's table at view context `+0x74` is the camouflage system | camouflage is the `CAMO` chain; that table is a compiled-in constant with no producer and emits untextured colour indices |
| the load-time transform has one enabler | `0x1001E9DF` and `0x1005F729` both arm it, with modes `0x100` and `0x200` |
| a face's low byte is always the channel drawn | seven low bytes are rewritten by the camouflage remap when it is armed under mode `0x100` |
| classes above `0x7000` are unreachable code | they have dispatcher arms; they are merely unexercised by shipped data, which is a different claim |
| the `+0x100` bias means the table's lower half is for effects and its upper half for models | the authoring side spans the whole 0 through 511 range; the bias restricts POLY faces only |

## Where the shade level comes from

Recovered 2026-09-10. The "computed shade level" the filter substitutes for
classes 2, 5, 6 and 7 is a `0..15` light index from `0x1002F543` — the sun's
term, the dynamic light pool and the fog's distance subtraction, clamped — and
the filter then folds **the drawn node's damage level** into it before it
reaches the word. The level is the four bits `0x1005B367` writes into the node
descriptor as the Mech's sections are hurt, and which way it goes is authored
per map by `PLNT +0x3C`. That closes the question of what the mid-nibble
carries for the textured classes, and the same expression is applied to the
frame vertex array's per-vertex light levels, which is how the term reaches a
textured face at all. The whole mechanism is in
[damage resolution](../behavior/damage-resolution.md), *The damage appearance*.

The filter is reached through the slot `[0x1009E970]`, installed at
`0x1001BCCC` beside the class dispatcher's own slot `[0x1009E974]`. It has no
call site anywhere in the module, which is worth recording because a scan for
one finds nothing and reads as dead code.

## Open items

- Class `0x7000` reads its sub-parameter from bit positions the filter
  overwrites for that same class. Which stage wins in ordinary gameplay is not
  established here.
- Whether the class `0x3000` index takes the `+0x100` bias is not recorded.
- The selector values 0 and 3 that class `0x3000` accepts are a gate with no
  recovered meaning; the other fourteen selector values have no recovered
  behaviour.
- The class `0x4000` flag byte reaches an untextured submission and its use is
  not traced.
- **Class `0x4000`'s mid-nibble is authored, and it separates a Mech's canopy
  from the cockpit shell it is set into.** Across the archive's 65 cockpit
  subtrees a part whose faces are *all* class 4 with mid-nibble 7 (`0x47F0`)
  is that chassis's `WINSH` part, all 59 of them, and no other part is one;
  the shells' faces carry mid-nibble 4 or 6. What consumes the distinction is
  still not found, and three candidates are now closed (2026-09-12). The
  filter's **tail** `0x1001B6C7` folds `(word & 0x0F00) >> 4` into the output
  word's `0x00F0` field for every class but 2, 5, 6 and 7 — so class 4 does
  *not* simply fall to `0x1001B480` and return; that arm returns early only
  on node-descriptor bit `0x400`, which **no cockpit node authors**, 0 of 59
  canopies and 0 of 26 other class-4 parts. The alternative of forcing that
  field opaque is gated on `[0x1009E950]`, three reads and no writer, zero in
  `.data`. And the dispatcher throws the field away regardless: `0x1005341F`
  writes the vertex intensity word as a literal `0xFF` on every class-4
  corner. See [the cockpit](../behavior/cockpit.md).
- The class `0x4000` colour index is the **vertex's `U`** (`+0x1C`), read
  through `ftol` into the float palette at `0x102880C0` by both dispatcher
  branches (`0x100533CC`, `0x100534DA`) — not the `V` slot. Measured over the
  cockpit subtrees: 12,594 corners carry a non-zero `U` against 770 a
  non-zero `V`.
- Classes `0xB000` through `0xF000` have no recovered arm.
- The alternate filter at `0x10050D4F` substitutes a word from a table for
  models whose attribute nibble is outside `{0x10, 0x20, 0x60}`. Four earlier
  statements about it are **corrected**: the table is at **view** context
  `+0x74`, not actor context; it has **no producer at all**, being a compiled-in
  module constant at `0x1009E418` with three references, all from data and none
  from code, enumerated across all initialised blocks of this module; its
  outputs are untextured colour indices rather than texture channels; and it is
  **not** the camouflage system, which is the `CAMO` chain described in
  the camouflage channel remap.
  What remains open is narrower than before: what the alternate view index is in
  product terms, and whether the three view-context slots that are null in the
  image would carry a different `+0x74` if built at run time.
- **Closed.** The primary hook configuration `0x1001BC8A` is installed exactly
  once, from `SimMain`, and is the ordinary-gameplay path. The alternate is a
  latching one-way switch installed only by the two view-index routines
  `0x1004F802` and `0x1004FAE4`, neither of which restores the primary
  filter/emit pair. Whether that missing restore is an original defect or
  whether the view is terminal in practice is not decidable from static
  evidence.


## Class `0x3000`: the index is unbiased, and the selector only admits — closed

Status: **confirmed**

Two open items here are answered, and the answer is that class `0x3000` is not a
polygon at all.

**The index takes no `+0x100` bias.** Class 3 reaches the texture submitter
`0x10001375` — a near-clone of the documented `0x10001081` — with argument 5 set
to `1`, and that argument makes the submitter jump over `0x1000140B`, the
`add edx, 0x100`. The index reaches the channel accessor raw. So the two POLY
classes address the two halves of the 512-slot registry disjointly:

```text
class 3:      registry_id = (word & 0x0FF0) >> 4        range 0..255
class 5/6/7:  registry_id = (word & 0x00FF) + 0x100     range 256..511
```

That corrects [the image registry](bwd-image-registry.md), which states that a
face can only address identifiers 256 through 511. **The split is by face class,
not between author and consumer.**

**The selector's only effect is admission.** It is stored, compared against `0`
and `3`, and never read again; a class-3 face whose selector is neither draws
nothing.

**And class 3 does not normalise texel coordinates at all.** The same argument
makes the submitter skip the normalisation loop, because the builder at
`0x1004ED0C` has already substituted generated unit-square coordinates from the
four-corner table at `0x1009DFA0`. The three "vertices" are **role tags**
identified by their authored texel coordinates — `(0,0)` is the anchor, `(0,v)`
the extent marker — and the renderer discards the triangle and draws a
screen-axis-aligned textured square. See
[the POLY record](poly.md).

The archive corroborates independently: **0 of 1,680 class-3 vertex references
have both halfwords non-zero**, and every class-3 face is a right triangle at the
texel origin. Classes 5/6/7 have both components non-zero on 77–92% of theirs.

**The consumer is the effect library.** 279 of the 359 faces across the live
library's 183 models are class 3, and the 140 models made of nothing else are
the animated explosions; the builder's square is what an explosion is on
screen, and the anchor-to-marker edge is vertical in every one of them. The
census and the square's construction are in
[BWD effect and projectile bindings](bwd-effect-bindings.md#the-cards-face-the-viewer-because-they-are-never-drawn-as-cards).

## Related specifications

- [POLY model geometry blocks](poly.md)
- Camouflage channel remap
- [BWD `CAMO` team camouflage assignments](bwd-camo.md)
- Texture channel table
- [Archive `CEL` image records](cel.md)
- [Renderer texture handles](render-texture-handle.md)
- [Render vertex record](render-vertex.md)
- Renderer plugin interface
