# Environment parameters and the ground plane

Status: **the ground geometry, the per-mission parameter record, the tile-extent
chain and the support-height fallback are confirmed; the claim that terrain
introduces no new scale stands, with its supporting statement about the
model-to-world scale corrected; the auxiliary source the parameter loader
prefers over the on-disk file is now identified as a command-line-supplied
override archive; the `HRZM` horizon units are resolved as raster space and its
one consumer is now located; the sky half of the file is now specified — the
per-frame background fill, its authored colour, and the two scroll rates; the
quad's vertex construction is now read corner by corner and its texture
coordinates are confirmed to bypass the model normaliser; the far depth band is
corrected to exactly ten million; and the sky scroll's accumulator is located,
at the top of the ground path's own frame driver**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
(732,672 bytes), together with a read-only reading of the plain-text
environment parameter file `SKYGND.PAR`, 21,518 bytes, in the install root, and
a read-only full-corpus scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`. No content
hash is recorded for `SKYGND.PAR`: the accepted evidence did not carry one, and
inventing one would be worse than leaving the gap visible.

Evidence type is `static` throughout. No original text, keys, payloads or
listings are stored in this repository; only counts, value distributions and
arithmetic are described.

Preferred addresses are meaningful only against the `mercsw.dll` hash above.

## The engine has no heightfield

Stated first, because every other statement in this document depends on it.

**The ground is a single flat quad at world `Y = 0`.** It is rebuilt each frame,
recentred on the camera, textured with one repeating image, and drawn through
three fixed depth bands. There is no elevation grid, no terrain mesh, no tile
array, no cell record and no heightmap anywhere in the module or in the archive.
The companion investigation into the BWD chunk families that looked most like a
lattice found an image registry instead; see
[BWD authored image registry](bwd-image-registry.md).

Elevation in this game comes **only** from placed world objects. A future
contributor must not add a heightfield on the assumption that one was merely not
found yet.

## The ground quad

| Preferred address | Role |
|---|---|
| `0x1005521B` | ground quad builder |
| `0x1005559A` | per-frame driver; passes the fixed image argument `0x4A` |
| `0x100186B1` | support-height query |

The frame driver passes a fixed argument of `0x4A`, and the draw consumer adds
`0x100` to it, so the ground is always drawn with registry identifier
`0x4A + 0x100 = 330`. That identifier is not authored per mission by the ground
path: it is compiled in. What each mission *does* author is the content of
identifier 330, and identifier 330 is bound by a `BMID` chunk in **68 of the 73
resources** that carry image-registry records.

### The three depth bands, and a correction

The builder submits the **same four corners three times**, clipping each
submission to its own slab of depth. The bounds, in the order the calls issue:

```text
[ view[+0x3C], 2500.0 ]
[ 2500.0,      8000.0 ]
[ 8000.0,      10000000.0 ]
```

The near bound of the first is not a constant: it is read from the view record
at `+0x3C`, which the driver passes as the builder's first argument. The other
three bounds are immediates written into the frame at `0x10055231`, `0x1005523B`
and `0x10055245`.

**The far bound is exactly ten million, and this document previously said it was
not.** The immediate is `0x4B189680`. Its exponent field puts it at `2^23`, where
one unit in the last place is exactly `1.0`, and its mantissa adds `0x189680 =
1,611,392`, so the value is `8,388,608 + 1,611,392 = 10,000,000` with no
remainder. The figure this document carried, `9,999,872.0`, is `0x4B189600` — the
same constant with one mantissa byte adrift — and the warning against tidying it
into ten million was guarding a misreading rather than a value. The warning is
withdrawn; the value is ten million.

The three bands are contiguous and cover the whole quad between them, and the
recovered listing shows no per-band state: what differs between the submissions
is only which slab of depth each occupies. It is a depth-precision measure for
the device, and a reimplementation whose depth buffer resolves the whole span at
once may submit the quad once. This project does, and says so at
`mercs_app::ground`.

### The four corners, and what makes the image hold still

Read at `0x100552A0`–`0x1005540E`. The builder writes four vertices of 88 bytes
each — position at `+0x0C`, texel pair at `+0x18` — in this order, where `h` is
`half_extent` and `(cx, cz)` is the camera position taken from `[0x1009E90C]`
`+0x00` and `+0x08`:

```text
(cx - h, 0, cz + h)   (cx + h, 0, cz + h)   (cx + h, 0, cz - h)   (cx - h, 0, cz - h)
```

Each corner's texel pair is

```text
u = (world_x - u_origin) / repeat_span
v = (world_z - v_origin) / repeat_span
```

and both origin terms are written to zero at `0x10055261` and `0x1005526B`. They
are frame-local and nothing else touches them, so on this path they are
constants and the pair is simply the world coordinate over the repeat span.

**It is the world coordinate and not the offset from the camera**, which is what
anchors the image to the world: the quad travels with the viewer and the picture
on it does not.

### The ground's texel pair is already normalised

Stated as its own heading because it is the single easiest thing to get wrong
here, and because getting it wrong produces a floor that looks like a floor.

**The ground quad never reaches `0x10001081`.** That is the submission-time
normaliser every `POLY` face goes through — the one that divides by the bound
image's dimensions and, on the mode-nonzero path, rebases `V` on the polygon's
own minimum. The ground's submitter is `0x100019C1`, and at `0x10001ACD` and
`0x10001AD9` it copies the pair straight from the source vertex's `+0x18` and
`+0x1C` into the render vertex's `+0x1C` and `+0x20`, with no call to the
normaliser anywhere in the function.

So the ground's coordinates are in **image repeats**, and normalising them a
second time would divide by the image dimension and stretch one tile of floor
across a hundred and twenty-eight. Rebasing `V` on the polygon minimum would be
worse: it would re-anchor the floor to wherever the frame's edges happen to cut
it, which is the fault the backdrop work spent a session on — see
[POLY model geometry blocks](poly.md).

### The floor and the road are in the same plane, and the device settles it

**`bet1scn1` authors 574 horizontal triangles at exactly `y = 0`** and
`bet3scn1` authors 464 — the roads and pavements of the two city maps, in the
ground quad's own plane to the bit. Against them `gra3scn1` authors 55 and
`lut4scn1` 28, which is why the first flight of this quad reported the fault on
a city and not on a desert.

Nothing about the ground path resolves that. **The device does**, with two
properties recorded in
the renderer plugin interface:
its depth compare is `GR_CMP_LEQUAL`, and its depth buffer is 16 bits. The frame
at `0x1004C64C` draws the ground quad first and the scene second, so the road
ties with the floor and the later draw takes the pixel.

A reimplementation with a finer depth buffer does not get this for free, and
being more accurate is what breaks it: two surfaces the device cannot tell apart
are separated by a fraction of a step, and the tie-break never runs.

### A second gate, on the tile itself

`0x10053E1C` compares the scaled tile against zero immediately after the parse
and clears the renderer's ground gate at `0x1009E930` when it is at or below it.
That is a distinct gate from the authored one in `PLNT` and it writes the same
global, so a record authoring a non-positive `tile_ground` draws no floor however
its map's `PLNT` is authored. No shipped record exercises it: all 94 author
15,000 or 7,000.

### Support height

`0x100186B1` answers "what surface is under this position". It walks the scene
bucket head table, follows the sibling links, dispatches on node kind, keeps the
greatest candidate that lies inside a `±1000.0` vertical band around the query,
and **returns the compiled constant `0.0` when no candidate exists**.

That fallback is not an error value. It is exactly the plane the renderer draws.
The drawn ground and the walked ground are the same surface, at the same height,
by construction. Terrain participates in movement only through that flat plane.

The node kinds in those bucket lists, the authored distribution behind them, and
the reason the bucket table is rebuilt per query rather than retained are now
specified in the runtime scene graph.
That document reports the dispatch as keeping a candidate from kind 5 and from
kind 0 only. It does not reconcile that with the kind 6 named above; the
discrepancy is recorded in both documents' open items rather than resolved by
preferring one measurement.

## The per-mission parameter record

`SKYGND.PAR` is plain text and line-oriented. Its parser is at `0x100538A0`.
Records are keyed by a **four-character mission key**, and the shipped file
holds **94 mission entries**.

The loader prefers an auxiliary container over the on-disk file when one is
available, and installs a set of compiled fallback values when neither yields a
record.

**That auxiliary container is a command-line-supplied override archive, not the
mission container.** It is opened from a command-line assignment, retained in a
single global, and searched by literal file name. In a stock install no such
option is given, the global is null, and the on-disk file is therefore always
the source that runs. Evidence `static`, confidence `confirmed`.

This closes what was previously an open item and **rejects** the reading it
recorded: the mission container is not consulted on this path, and no archive
group is reached from it at all. A reimplementation should model the override as
what it is — a development hook keyed on a command-line option — and must not
implement it as an archive lookup.

There are therefore two selection gates before any value is used, and a
reimplementation must model both:

1. **Source gate.** The command-line override archive is consulted first when
   one was supplied; the on-disk file is the second source; compiled fallbacks
   are installed only when neither supplies a record.
2. **Key gate.** Within a source, a record is selected by exact four-character
   mission key. A mission whose key is absent gets the compiled fallbacks, not
   the previous mission's values.

### The two authored values that reach the renderer

Only two authored quantities have a live reader on the ground path. Both are
read twice by the chain below, and both have a narrow shipped distribution.

| Working name | Shipped values | Entries |
|---|---|---:|
| `ground_max` | 160,000 | 94 of 94 |
| `tile_ground` | 15,000 | 86 |
| | 7,000 | 8 |

`ground_max` is constant across every shipped mission, so the only authored
variation in the entire ground path is the two-valued `tile_ground`.

## The tile-extent chain

The chain below is the whole of the ground path's arithmetic. It is written in
the order the original evaluates it, because the intermediate names are what
make the final relation legible.

```text
tile_scaled = tile_ground / 128.0
plane_max   = ground_max  * 2.0
half_extent = plane_max   * 2.0                  =   4 * ground_max
repeat_span = half_extent / tile_scaled          = 512 * ground_max / tile_ground

u = world_x / repeat_span
v = world_z / repeat_span
```

`half_extent` is the half-size of the quad about the camera in world units.
`repeat_span` is the world distance over which the ground image repeats once.

### Evaluated cases

The compiled fallback is a useful self-check, because it produces a clean power
of two. If a reimplementation of the chain does not reproduce `16384.0` exactly
from the fallback inputs, it has the chain wrong.

| Case | `tile_scaled` | `plane_max` | `half_extent` | `repeat_span` |
|---|---:|---:|---:|---:|
| compiled fallback | 39.0625 | 320,000.0 | 640,000.0 | **16,384.0 exactly** |
| shipped, `tile_ground` 15,000 | 117.1875 | 320,000.0 | 640,000.0 | ≈ 5,461.33 |
| shipped, `tile_ground` 7,000 | 54.6875 | 320,000.0 | 640,000.0 | ≈ 11,702.86 |

The fallback's `tile_scaled` of 39.0625 corresponds to a `tile_ground` of 5,000,
which is neither of the two authored values. The compiled fallback is a distinct
configuration, not a copy of a shipped record.

In every shipped case the quad extends `±640,000` world units about the camera.

### The parameter named for the tile is inverse to the tile

`repeat_span` is **inversely** proportional to `tile_ground`. A larger authored
`tile_ground` produces a *smaller* world tile and therefore a more densely
repeated ground. This is counter-intuitive enough that it is the most likely
place for a reimplementation to introduce a silent factor error, which is why it
has its own heading.

## The background fill, which is the sky the backdrop is drawn in front of

Confidence `confirmed`, evidence `static`, read instruction by instruction.
**This is the largest thing this document was missing**, and it was missing
because the document had only ever specified the ground half of a file named for
both.

**The engine paints the whole viewport with one flat colour at the top of every
frame.** `0x10004DBA` builds four screen-space vertices from a rectangle's
`+0x04`..`+0x10`, gives every one of them the same colour bytes and a depth term
of `1.0`, and submits them untextured. It is called from `0x100473C5`, between
the `[0x100A6670] = 1` that opens the render at `0x10047392` and the `= 0` that
closes it at `0x10047413` — so it is the first thing in the frame and everything
else is drawn over it.

```text
fill(rect = 0x1025F040,
     r = ftol( f32[0x102EB57C] ),
     g = ftol( f32[0x102EB580] ),
     b = ftol( f32[0x102EB584] ))
```

The three floats are written only by the parser, at `0x10053D5C`, `0x10053D7E`
and `0x10053D9F`, from three parsed integers. The packer two instructions
earlier combines the same three as `(first << 16) | (second << 8) | third` into
`0x1008FB7C`, and the submitted vertex's colour bytes run R, G, B, A in
ascending memory order — see
[the render vertex record](render-vertex.md#byte-order-trap) — so **the first
authored field is red**. The shipped data agrees rather than merely permitting
it: 61 of the 94 records author `64,64,255`, a blue sky under this reading and a
red one under the other.

### Why it matters more than a clear colour usually would

**The backdrop is not a picture of a sky. It is a stack of things in front of
one.** Measured on `bet1scn1`'s `skydome`, whose seven bound images all carry a
graded alpha channel rather than a transparency key:

| Face | What | Alpha |
| --- | --- | --- |
| the panorama ring | mountains under a gradient | opaque at the mountains, fading smoothly to clear going up; 20.3% of each image is fully clear |
| the cloud sheet | a soft cloud mask | spread across the whole range; 6.4% fully clear |
| the two panels | a sun and a moon | a disc, clear everywhere else |

None of those is legible as a cutout, and with nothing behind them the frame
shows its clear colour through every gap. **A reimplementation that treats the
mode-nonzero images as opaque and fills the frame with a colour of its own
choosing gets holes in the sky**, which is exactly the fault this section was
written to close.

### There is a second fill, and it is a different one

`0x1004FA29`, in the per-viewport path, fills the same way from a **different**
source: a 12-byte-stride table of RGB float triples at `0x102880C0`, indexed by
`[0x1008FB78]`. That index is `0xDF` when `[0x100B0090]` is non-zero and `0xD0`
otherwise, and `0x100B0090` has exactly one writer in the image — `0x100538BD`,
which writes zero — so in shipped data the index is always `0xD0`. The `GNDM`
chunk handler can also write the index, and `GNDM` has **zero chunks in the
shipped archive**.

The two fills are recorded as two rather than reconciled: which one reaches a
given frame depends on the view path, and that has not been traced.

### The compiled fallback authors no colour, so the fallback really is black

The three globals live in `.bss` and the fallback branch at `0x10053E67` writes
the ground values and not these. A mission whose key is absent — or one of the
**14 shipped records that author no `sky` key at all** — is therefore drawn
against black in the original too. A reimplementation must not substitute a
pleasant default there; the absence is the behaviour.

### The record's full key set

Measured across the shipped file's 94 records, so a reader knows what it will
meet:

| Key | Records | Status |
| --- | ---: | --- |
| `mission` | 94 | the four-character key |
| `ground_max` | 94 | live, the ground chain above |
| `tile_ground` | 94 | live, the ground chain above |
| `globalintensity` | 94 | no traced consumer |
| `shadowtable` | 94 | no traced consumer |
| `gclip` | 94 | two of its three components are the dead clip values above |
| `grounddelta` | 94 | the dead ground-delta value above |
| `sky` | 80 | live, the background fill |
| `skyAnim` | 78 | live, the animated sky channel's scroll |
| `fog` | 79 | live: the device's fog colour, packed into the plugin block's `+0x14` at `0x1004718A` |
| `density` | 79 | live: the third field doubled is the fog distance (`0x10053ADC`), the first two set the fog byte's scale by camera height (`0x1006A594`); see the frame's reach |
| `amb`, `wa`, `wb` | 79 | **live** (corrected 2026-10-04): the three fixed lights' colours over 255, and `wa`'s and `wb`'s kind (`D` directional, `P` point) and direction, written at `0x10053B85`–`0x10053C7B`; see dynamic lighting, *The fixed lights are authored per mission*. The 8-bit build does not parse them |

### Two more parsed values reach the renderer, on the sky side

This document's title says sky and ground and its body has only ever specified
the ground. Two further parsed values are live, and they are the **sky texture's
scroll rates**: `0x100539E9`/`0x100539EE` hand the parser `0x100B0098` and
`0x100B0094`, and both are divided by `181.0` immediately afterwards, at
`0x10053E39` and again on the fallback path at `0x10053EC1`. The divisor converts
a per-second rate into a per-tick one and is **181 rather than the 182 the clock
runs at**.

Their consumer is the animated sky channel, specified in
[POLY model geometry blocks](poly.md#the-animated-sky-channel-0x8c). It is named
here because this is the file the rates are authored in and this is where a
reader will look for them.

#### The accumulator that consumes them is in the ground path

Confidence `confirmed`, evidence `static`, read instruction by instruction at
`0x100555CD`–`0x10055647`. **The sky's scroll offset is accumulated at the top of
the ground quad's own per-frame driver**, before anything about the ground is
touched, and that is worth recording where a reader of either half will find it:
the sky's scroll is authored in this file, accumulated in the ground path, and
consumed in the model normaliser.

```text
scroll_u = scroll_u + f32(frame_delta_ticks) * rate_u          /* 0x100555CD */
scroll_v = scroll_v + f32(frame_delta_ticks) * rate_v          /* 0x100555E5 */
if scroll_u > 1.0: scroll_u = scroll_u - 1.0                   /* 0x100555FD */
if scroll_v > 1.0: scroll_v = scroll_v - 1.0                   /* 0x10055622 */
```

`frame_delta_ticks` is the integer at `0x100A6644`, loaded with `fild`. The two
rates are the per-tick quantities this file authors, `0x100B0094` and
`0x100B0098`, already divided by the `181.0` above. The accumulators are
`0x100B009C` and `0x100B00A0`, and the wrap constant is the `1.0` at
`0x1008821C`.

**The wrap is a subtract and not a modulus**, and the comparison is strict: a
value that has run more than one whole tile past the wrap in a single frame comes
back only one tile. At the shipped rates — `5.52e-5` and `2.76e-4` a tick — that
needs a frame of thousands of ticks, so no real frame reaches it, but a
reimplementation that tidies the pair into `fract()` has changed the behaviour
for a paused or stalled frame.

### Dead parameters

Three parsed values have zero readers anywhere in the module:

- the ground-delta value;
- the second clip component;
- the third clip component.

They are parsed and stored, and nothing consumes them. They are recorded here so
that a future reader does not rediscover them and assume a missing feature.

## Environment values this file does not author

Three quantities a contributor would expect to find here are authored elsewhere,
by fixed-size per-map records inside the mission's `BWD` environment resource.
They are specified in
[BWD per-map environment records](bwd-environment-records.md) and are listed
here because this is where they will be looked for.

- **Gravity is authored per map.** The vertical acceleration seed is
  `stored * 2^-16 * 0.0296`, evaluated in `f32` in that order, where `stored` is
  an authored 32-bit integer. The flat `0.0296` recorded in
  [Primary Mech movement](../behavior/mech-movement.md) is the multiplier-1.0
  case, which **21 of the 68** maps author; the other 47 author a multiplier
  between 0.299988 and 1.199997.
- **The ground quad has an authored gate, and it is a negation.** The quad is
  drawn when the authored value is zero and suppressed otherwise, and 4 of the
  68 maps suppress it. The per-frame rebuild described above therefore runs in
  64 maps, not in all 68. The gate decides whether the tile-extent chain above
  runs; it does not change that chain, so the two-valued `tile_ground` remains
  the only authored variation in its arithmetic.
- **The horizon pair is raster-space.** This document previously recorded the
  `HRZM` family's second output as a horizon height with unresolved units. It is
  resolved: the pair is a raster-space position against a fixed 320×200
  reference frame, rescaled in place at raster mode set with divisors 319 and
  199. It is not a world height and must not be reconciled with the `Y = 0`
  plane.

## Relation to the two accepted scales

This is stated explicitly because the ground is where scale confusion would
naturally arise, and there is none to be had.

**Terrain introduces no new model or world scale.** That claim is unchanged and
stands. The supporting bullet below has been corrected, because it previously
asserted more than the ground path can support.

- **The ground path does not touch the model-to-world scale**, and the ground
  quad is built while the compiled default — scale `1.0f` with zero bias on all
  three axes — is in force. What must not be carried away from this document is
  that the scale is *universally* one. It is a build-time parameter with a
  compiled default, not a constant: a placement record can install a different
  per-axis scale, and 1,092 of the archive's 18,903 placements do. See
  [POLY model geometry blocks](poly.md) for the parameter and
  [BWD block placement](bwd-scene-placement.md) for the records that author it.
  Nothing on the ground path is affected either way.
- The ground plane sits at `Y = 0` with no bias, and the support-height fallback
  is the same literal zero. The two agree by construction rather than by
  coincidence.
- The `105.49` movement constant in
  [Primary Mech movement](../behavior/mech-movement.md) is untouched by, and
  unrelated to, everything in this document. It converts a serialized chassis
  movement integer into a runtime control quantity. It is not a world scale and
  must never be applied to a position or an extent.

The only ratio this document introduces is `repeat_span`, and it is a **texture**
ratio: it maps a world coordinate to a texture coordinate. It never converts a
world position into anything else, and it must not be reused as a length
conversion.

## What the archive authors for the floor, measured

A walk over every mission scene in the archive, reproducing from the other end
the distributions this document and
[BWD per-map environment records](bwd-environment-records.md) record from the
records themselves. It is `crates/mercs-app/tests/integration/ground_quad.rs`, archive-backed
and `--ignored`.

| | Scenes |
| --- | ---: |
| draw the quad (`PLNT +0x48` zero) | 64 |
| suppress it (`PLNT +0x48` non-zero) | 4 |
| carry no `PLNT` at all | 40 |
| **total mission scenes** | **108** |

The 68 that carry a `PLNT` are the planet family, and the 64-against-4 split
matches the record-level census exactly. **The other 40 carry no `PLNT` and
assemble no world geometry either** — they are the campaign's mission slots
rather than maps, and they are also exactly the 40 whose scene key `SKYGND.PAR`
does not carry, so they take the compiled fallback on both paths and have no
floor to put it under.

The four that suppress the quad are two `sol` scenes and two `spa` scenes, which
is the corroboration the gate's polarity most wanted: the maps that author the
value meaning "no floor" are the ones with no ground to stand on.

The extent is one value across all 108, `±640,000`, as `ground_max` being 160,000
in all 94 records requires. The tiling takes three: `5,461.33` for the 60 scenes
authoring `tile_ground` 15,000, `11,702.86` for the 8 authoring 7,000, and the
fallback's `16,384.00` for the 40 with no record.

## Open items

Four items previously listed here are now closed: the identity of the auxiliary
source the parameter loader prefers, the units of the `HRZM` horizon quantity,
the absence of a reader for this file, and the ground quad itself. All four are
recorded above rather than deleted, because the rejected readings are worth
keeping.

- **`SKYGND.PAR` now has a reader.** `mercs_formats::skygnd` parses it and
  `GroundExtent` carries the tile-extent chain, checked against the compiled
  fallback's exact `16,384.0`. Both live values on the ground side reach a
  renderer: `mercs_app::ground` builds the quad and `mercs-client` draws it. The
  two scroll rates are read; **their accumulator is still not built**, which is
  the one unbuilt piece of this file and is specified above.

What remains open:

- **Which of the two fills reaches a frame**, and therefore whether the palette
  table at `0x102880C0` is ever the source. Both are described above; the view
  path that selects between them is not traced.
- **What `HRZM`'s one consumer does with it.** The destination global is
  `0x1009E978`, written by the chunk handler at `0x100714A7` and rescaled in
  place at `0x1005B7E8`–`0x1005B820`. It has exactly **one reader in the image**,
  `0x10055663`, at the top of the ground quad's own frame driver, which converts
  it to a float and hands it to `0x10031730` together with a rotation built from
  the view's angle. That reader is inside the ground path rather than the sky
  one, which is a fact about the horizon quantity worth having before the next
  reading is attempted: it is not the background fill's, and the background fill
  needs no horizon because it covers the whole viewport. **The quad is built
  without it**: `0x10031730` is called before the gate and the builder, and
  neither reads anything it writes, so the floor is complete without this being
  answered.
- Whether a kind 6 node exists. This document recorded the support walk as
  dispatching on kinds 0, 5 and 6; the authored node-kind set recovered since
  contains no 6, and the dispatch reported in
  the runtime scene graph keeps a
  candidate from kinds 5 and 0 only. Kinds 2, 3 and 6 pass the loader's
  acceptance test and no record authors any of them.

## Related specifications

- [BWD per-map environment records](bwd-environment-records.md)
- [BWD chassis reference records](bwd-chassis-references.md)
- [BWD authored image registry](bwd-image-registry.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [POLY model geometry blocks](poly.md)
- [BWD block placement](bwd-scene-placement.md)
- The runtime scene graph
- [Primary Mech movement](../behavior/mech-movement.md)
