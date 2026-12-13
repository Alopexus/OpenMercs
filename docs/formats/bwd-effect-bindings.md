# BWD effect and projectile bindings — what an effect looks like

Status: **the two chunk grammars, the binding rule, the loader's pool fill, the
spawner's matching rule and the spawn placement are confirmed; the models'
faces are measured to be class-3 sprite tags and the screen-space square the
original builds from a tag is recovered, which closes the question of what
turns an explosion towards the viewer — nothing does, because it is never drawn
as a card; the `BTHG` payload halfword is the weapon type the projectile
creator matches a firing class's `+0x10` against, read on 2026-09-05**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
together with a read-only full-corpus scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
(51,841,737 bytes). Evidence type is `static` plus corpus distribution. No
original records, payloads, listings or model data are stored in this
repository.

Preferred addresses are meaningful only against the `mercsw.dll` hash above.

## Why this document exists

The effect record closed what an effect *does*:
the compiled 36-record table at `0x1009BB08` says how long an instance lives,
what it damages, how much it heats and whether it flashes the palette. It says
nothing whatever about what an instance **shows**, and there is no field left in
the record for it to say so — the reader set for that table is closed by a
whole-image scan.

The answer is that the appearance is not compiled at all. **It is authored, in
the world data, as an ordinary scene placement**, and two chunk families bind
placements to the two runtime instance pools:

- `XPLO` binds a placement to the **effect** pool at `0x102434A0`;
- `BTHG` binds a placement to the **projectile** pool at `0x1023C900`.

The consequence that matters to a reimplementation is stated once here and
returned to below: **an effect index with no `XPLO` record can never spawn**,
because the spawner only ever takes a pool slot that was already bound to the
index it wants.

## An effect is a placed `POLY` model, and its faces are sprite tags

This is the main result, and it took two readings to get right.

The placement an `XPLO` names is a plain `OBJ\0` record like any other in
[BWD block placement](bwd-scene-placement.md), and its geometry identifier at
`+0x38` resolves in the archive's `POLY` group. All 183 distinct identifiers the
live library's effect placements name resolve there, with no sentinel and no
miss. The symbols are the authored explosion models — one family per effect
index, numbered within the family. That much the first reading had right: an
effect is drawn by whatever draws a model, through the model path with its LOD
chain and face emitter, and there is no separate effect renderer.

What the first reading missed is what the model's faces *are*. **279 of the
library's 359 faces are surface class `0x3000`**, and a class-3 face is never
drawn as a polygon: the dispatcher hands it to a builder that keeps two of its
corners and draws a screen-aligned textured square between their projections.
[The surface word](poly-surface-word.md#class-0x3000-the-index-is-unbiased-and-the-selector-only-admits--closed)
specifies that arm; what this document adds is that the effect library is its
consumer. **140 of the 183 models are made of nothing but such faces**, and
they are the animated effects. The other 43 models carry the remaining 80 faces
— textured class `0x7000` and flat-coloured class `0x1000` — and are real
geometry. No model mixes the two. **Most are debris with a still texture, but
not all** (corrected 2026-09-19): 59 class-`0x7000` slot-faces name a
multi-frame identifier — the death explosion, effect 13, is one textured card
on identifier 332's 32-frame set; the ballistic muzzle flash, effect 23, 41
faces on 2 to 3 frames; effect 25, 16 faces on 4. The class-`0x7000` arm
(`0x100536B5` → `0x10001081`) asks `0x1000219E` for the identifier's current
frame on every draw, so these animate as a tag does, and draw nothing once a
play-once set has stopped (mode 0 answers `-1`). This client drew them on
their first frame until then; see `mercs_app::effects::AnimatedFace`.

What makes a tag look like an explosion is its registry identifier,
`(word & 0xFF0) >> 4`, which names a frame set in the authored image registry
that animates over the instance's life. See
[BWD authored image registry](bwd-image-registry.md). The renderer therefore
needs a model, a way to tell a tag from a polygon, the square the builder makes
of a tag, an animated texture binding, and a way to show and hide a node.

### The models are cards, and the cards are never drawn

Decoding all 183 makes the shape plain. **181 of the 183 have no thickness on
one axis** and **156 are a single quad**; 173 of the flat ones lie in the XY
plane and every one of those straddles its own origin. Only two models are
solid, and the whole library is 431 triangles.

**And the models are small, because the placement scales them.** Every `OBJ\0`
carries the per-axis build scale
[BWD compiled object records](bwd-objects.md) specifies, and the loader
multiplies a placed model's vertices by it when it builds the object — for an
effect exactly as for a rock, before the pool ever sees the node. Over the 226
slots the scale is isotropic throughout and above unit on 154:

| Build scale | Slots |
| ---: | ---: |
| 1 | 72 |
| 2 | 76 |
| 4 | 24 |
| 10 | 48 |
| 15 | 2 |
| 50 | 4 |

The four at 50 are the nuke's. A `POLY` resource placed at two scales is two
models on screen, and four of the 183 are, so a renderer keyed on the resource
alone draws 187 models as 183. This project drew them unscaled for one session
and the owner called the explosions very small; the counts in the census below
are over the 187 scaled models.

That measurement reopened a question an earlier reading of this document had
closed — a card drawn with the identity rotation the spawner gives it faces one
fixed direction, and the project owner reports that explosions look about the
same from every side — and the class answers it. The card is an authoring
convenience for a tag. Only one vertical edge of it is ever projected, and a
vertical edge projects to the same length from any bearing. See
[why the cards face the viewer](#the-cards-face-the-viewer-because-they-are-never-drawn-as-cards).

## Chunk framing

Both are ordinary BWD chunks — a four-byte tag and a `u32` complete size that
**includes** the eight-byte header — inside the container described in
[BWD world construction](bwd-world-construction.md). All integers are
little-endian and all offsets below are measured from the start of the chunk.

### `XPLO` — bind the placement before it to an effect index

Complete size 16 in every shipped chunk. Handled at `0x1007282E`.

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `XPLO` |
| `+0x04` | `u32` | complete chunk size, 16 |
| `+0x08` | `i16` | instance key of the placement this record binds |
| `+0x0A` | `i16` | image-registry identifier, or `-1` for no frame set |
| `+0x0C` | `i16` | effect index, range-checked against `0..36` |
| `+0x0E` | `i16` | zero in every shipped chunk; no reader |

The index is checked at `0x10072893` and an out-of-range value is **replaced by
`3`**, the missile impact, rather than rejected. No shipped record needs the
substitution, so it is specified rather than observed.

### `BTHG` — bind the placement before it to the projectile pool

Complete size 12 in every shipped chunk. Handled just before `XPLO` in the same
dispatcher.

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `BTHG` |
| `+0x04` | `u32` | complete chunk size, 12 |
| `+0x08` | `i16` | instance key of the placement this record binds |
| `+0x0A` | `i16` | **the weapon type**, written to the projectile-pool entry's `+0x00` at `0x100727BD` |

**`+0x0A` is the weapon type**, weapon record `+0x10`, `0..=12`. An earlier
reading of this document kept it under a neutral name for want of a reader;
the reader is the projectile creator's slot walk at `0x1006C7FC`, which takes
the first dead entry whose `+0x00` equals the firing class's type and whose
node is set, and returns with no projectile when there is none. The
projectile pool is therefore per weapon type as the effect pool is per
index — the shipped library binds 11 entries per laser type, 32 SRM, 48 LRM,
32 ballistic, 8 PPC, 6 gauss, 32 flamer, 8 torpedo, 5 `ArrowIV`, 3 `NARC`
and none for `11`, which no record uses. See
[what a projectile draws](../behavior/weapons-and-projectiles.md#what-a-projectile-draws--closed).

## The binding rule, which is what makes the offsets checkable

**Every binding names the placement immediately before it.** Over the whole
archive that is 1,187 bindings and 1,187 matches, with every placement in the
three authoring resources claimed by exactly one binding and none claimed twice.

The key is the placement's authored instance key before any `MON\0` rebasing;
the loader adds the same per-resource identifier base to it that a placement
registered itself under, at `0x1007076A`, and then resolves the biased key to an
object with a reverse linear search of the global key table at `0x100B09B8`
(`0x1005E622`). Searching backwards means the **last** registration of a key
wins, which is how an included library's objects can be overridden.

The scene node is then the object's own, read from the object descriptor's
`+0x18` at `0x1000466D` and stored into the pool entry's `+0x00`.

## Where these records live

`XPLO` and `BTHG` occur in **exactly three** of the archive's 2,568 BWD
resources, and nowhere else:

| Resource | `XPLO` | `BTHG` | `OBJ\0` | Included by |
|---|---:|---:|---:|---:|
| `MW2_SHT1` | 226 | 207 | 433 | **108 scenes** |
| `MW2_SHT2` | 162 | 159 | 321 | 0 |
| `MERCSHT1` | 226 | 207 | 433 | 0 |

`MW2_SHT1` is the only one anything includes, so it is the effect library the
whole game runs on. `MERCSHT1` is a duplicate of it and `MW2_SHT2` an alternate;
neither is reachable from shipped scene data. `MW2_SHT1` in turn includes
`MW2_XPL1`, which holds no objects at all — 407 `BMPJ`, 201 `BMID` and 200
`BSEC` beside its two header records. That is the image half; the two are always included
together, and `MW2_XPL1` is included by 110 resources against `MW2_SHT1`'s 108
because the library itself is one of them.

The `OBJ\0` count equals the two binding counts summed in all three, so **every
placement in these resources is an effect or a projectile** and the resources
are libraries rather than scenes.

## What the loader does with them

Both handlers do the same four things, and the effect one is at `0x100728AF`:

1. take the next free pool slot from a running counter — `0x100B19A0` for
   effects, `0x100B199C` for projectiles — and stop once it reaches 255;
2. resolve the placement's key to an object and store the object's scene node in
   the slot's `+0x00`, skipping the slot entirely if it already holds one;
3. **overwrite** the descriptor's flag word at `0x1005ACFD` — `0x20` for an
   effect, `0x400` for a projectile — recursing over the node's children. This
   replaces the authored word from `OBJ\0 +0x34`, which is `0` in 423 of the
   library's 433 placements and `0x60` in the other ten;
4. store the image-registry identifier in the slot's `+0x1C` and, when it is not
   `-1`, precharge it through the registry's mode setter.

The slot's effect index goes to `+0x24` and its live flag `+0x18` is left clear,
so the slot is bound but dormant. Neither counter is ever decremented: the pool
is filled once at load and the entries are recycled, never destroyed.

Because the flag word is overwritten, `flags & 0x00F0` — the collision family
[BWD compiled object records](bwd-objects.md) specifies — is `0x20` for every
effect node and `0x00` for every projectile node at runtime, regardless of what
was authored. `0x20` is not among the categories that document measures in the
authored corpus, which is consistent: it is a runtime-only category.

Its one consumer is the recursive scene walk at `0x10056204`, which at
`0x10056243` **skips** a node of category `0x20` and descends into its children.
That walk serves the frame driver's tree passes — the far scenery, and the
cockpit — while the near world is drawn by a second pass, `0x100560BF`, over the
spatial grid's gathered buckets, which has no category test at all. An effect
node is registered with the grid by the loader and again by the spawner, through
the same helpers a placed object uses, so the skip is not a mechanism: it stops
an effect being drawn twice. Confidence `probable` for the pass attribution,
which rests on the registrations rather than on a read of the gather.

## The spawner only takes a slot already bound to the index it wants

At `0x100121E0` the spawner walks all 255 slots and skips any whose `+0x24` is
not the requested index. Among the matches it takes the first dead one, and —
because effect record `+0x14` is `1` in all thirty-six records — it additionally
**requires the slot's `+0x00` to be non-null**, at `0x1001228E`.

Two consequences follow, and both are load-bearing.

**An effect index with no `XPLO` record never spawns.** Nine of the thirty-six
indices have no binding in `MW2_SHT1`: 24, 26, 27, 28, 29, 30, 31, 32 and 33.
Every one of the nine is a muzzle record, and of the eleven muzzle records
(23–33) only 23 and 25 have an appearance at all — with 25 selected by no weapon
in the catalog. **So the only muzzle flash in the shipped game that has anything
to draw is muzzle A of the twenty-two ballistic classes.** A reimplementation
that draws a flash for every weapon is not reproducing the original.

**The number of simultaneous instances of one effect is authored, not global.**
Index 11, the ballistic impact, has 32 bindings; index 13 has two. When they are
all alive the next spawn of that index finds no free slot and is dropped. That
is the original's concurrency limit and it is per-index.

## The frame set, and what mode 2 means

The identifier at `+0x0A` is an image-registry identifier in the sense of
[BWD authored image registry](bwd-image-registry.md), and all 194 of the live
library's non-`-1` identifiers are ones `MW2_XPL1` binds with a `BMID`. The
other 32 bindings animate nothing: they are the debris models, which are
geometry with a static texture.

On spawn, at `0x10012538` and `0x10012550`, the spawner rewinds the identifier
to frame 0 and then sets its playback mode from **effect record `+0x1C`**. That
field is `2` in thirty-five records and `1` in record 10, and the registry
specification already fixes what those mean: **mode 2 plays once and mode 1
loops.** Record 10 is the flamer's and inferno's persistent fire, the one effect
that should still be burning five seconds later — so the single exception in the
column lands exactly where a looping animation belongs. This is what `+0x1C` is
for, and it was previously recorded as an unexplained constant.

## Where the node goes

The spawner is `0x10011EA8` and takes twelve arguments. Nine callers reach it,
all through four thin wrappers, and no call anywhere in the image is indirect: a
scan of every section finds no absolute reference to the spawner or to any
wrapper, so the four are the whole caller set.

Arguments 3, 4 and 5 are the world position. Arguments 9, 10 and 11 are a
rotation triple, passed to `0x1005AACC` at `0x100124D9`, which builds a matrix
with the same `Zxy` builder at `0x10031EC9` that
[BWD block placement](bwd-scene-placement.md) already specifies and assigns it to
the node.

**Every reachable spawn passes a zero rotation, and for a sprite tag the
rotation is inert.** The builder projects two corners of the model and builds
its square on screen, so what the node's matrix does to the card between them
never reaches the device. The rotation matters only to the 43 debris models,
which are drawn as geometry; those the identity places and the debris mover then
turns, as the effect record
describes.

| Wrapper | Callers | Rotation it passes |
| --- | ---: | --- |
| `0x10011D40` | 2 | `0, 0, 0` |
| `0x10011E0B` | 11 | `0, 0, 0` |
| `0x10011E40` | **0** | its caller's triple |
| `0x10011E79` | 4 | `0, 0, 0` |

The one wrapper that forwards a rotation is dead code. So an effect is
axis-aligned, and the rotation argument exists in the shipped module without a
single live value flowing into it.

### A muzzle flash is attached instead of placed

Indices 23 to 33 are the exception, and they do not use the position arguments at
all. `0x10011E79` stores its second argument in the global `0x100A65F8` before
spawning; the spawner tests at `0x1001248F` for an index in `0x17..=0x21` with
that global set, and takes `0x1006DF1D` instead of the position-and-rotation
path, clearing the global afterwards.

`0x1006DF1D(source, node)` reads the source object's world position, takes the
orientation from its `[source+0x48]` node and copies it onto the effect's node,
then positions the effect there. **A muzzle flash wears the firing object's own
orientation**, which is the only case in the module where an effect is oriented
at all.

## The cards face the viewer, because they are never drawn as cards

Confidence `confirmed`, evidence `static` plus the corpus census below. The
behaviour it explains is the project owner's, who plays the original:
**explosions look about the same from every angle**.

An earlier reading of this section had measured that no function in the module
both reads the camera and writes a scene node's matrix, and concluded that the
turn happens somewhere downstream of the node. Both halves were right. The
mechanism is below the node, in the face class, and it is not a turn.

### The path from the node to the square

An effect draws through the ordinary model path and nothing on it treats an
effect specially: the grid pass `0x100560BF` reaches the model draw
`0x10055950`, which re-skins the model from its node's world matrix, walks its
faces through the emitter `0x10056EB6` — back-face cull, view transform, clip
flags, depth key — and the filter `0x1001AFB0`, and queues each face into the
display list. The list is sorted and drained through `0x1005581D` into the
dispatcher `0x10053040`, which switches on the surface class. Class `0x3000`
goes to `0x100535F0`, which calls `0x1004ECB0` with the word, the corner count
and the projected corners:

- the selector `word & 0xF` must be `0` or `3`, else nothing is drawn;
- bit 0 of the option word at `0x1009E920` must be set — it is `1` in the
  shipped image and the two writers found only touch bits 2 and 3;
- the index `(word & 0xFF0) >> 4` and the corners go to the builder
  `0x1004ED0C`, with the image argument `-1` and the variant flag `0`.

### What the builder makes of a tag

The builder reads the face's **first three corners and no more**
(`0x1004ED9F`–`0x1004EE84`), in screen space, and identifies two of them by
their texel coordinates: the **anchor** is the corner whose texel pair is
`(0, 0)`, the **marker** the corner whose texel U is `0` and whose texel V is
not. A third corner is ignored. If either role is missing the builder returns
without drawing. Then, in pixels:

```text
half_y  = (marker.y - anchor.y) / 2
half_x  = (marker.x - anchor.x) / 2
corners = (anchor.x - half_y, anchor.y - half_x)
          (marker.x - half_y, marker.y + half_x)
          (anchor.x + half_y, marker.y - half_x)
          (marker.x + half_y, anchor.y + half_x)
texels  = (0, 0)  (0, 1)  (1, 1)  (1, 0)          # the table at 0x1009DFA0
```

For a marker straight below its anchor — which is every shipped tag, see the
census — that is an axis-aligned square whose side is the projected length of
the anchor-to-marker edge, whose top edge is centred on the anchor and whose
bottom edge is centred on the marker. The four corners are submitted through the
texture submitter `0x10001375` with the registry index as the image, the
argument that skips the `+0x100` bias and the texel normalisation, a vertex
colour of `(0xC8, 0xC8, 0xC8)` with alpha `0x80`, light intensity `0xFF`, and a
**constant depth of `1.0` and reciprocal W of `1.0`**. The fog word is copied
from the anchor and marker vertices. The builder returns the rounded `half_y`,
which its callers discard.

### What the constant depth does on a device

The reciprocal W is what orders the square, and it puts the square in front of
the world. Both hardware devices derive a vertex's buffer depth from that field:
the Glide device is W-buffered, and the DirectDraw device — a Direct3D Z-buffer,
`D3DZB_TRUE` stored at its `0x10006CC7` — recomputes its depth term from the
reciprocal W in its own transform, as
[the render vertex](render-vertex.md) records. A world vertex's reciprocal W is
the focal length over its view distance, at `0x100014F7`; the sprite's is `1.0`,
which no world vertex farther from the eye than the focal length reaches. So an
explosion sorts in front of everything it is ever seen against, including the
wall a missile just hit, and the display list's painter's sort decides only the
order among sprites. Confidence `confirmed` for Glide and for the ordering
consequence; `probable` for DirectDraw, whose recomputation constant that
specification leaves unresolved.

A marker whose texel V is negative takes a branch that swaps U between paired
corners of the table. **With the shipped table that swap is a no-op**, because
the paired corners share U, and no shipped marker is negative.

A second emitter, `0x10050D4F`, installed in place of `0x1001AFB0` by
`0x1004F802` and `0x1004FAE4`, reaches the same builder with the variant flag
`1`, which draws a square centred on the marker with half-side `|half_x|`
instead. Which view installs that pair was not read.

### Why this is "the same from every angle"

The card's plane never reaches the device. What reaches it is one edge, and the
census says which: in every one of the 287 tags the anchor and the marker
differ only in Y, by 100 to 200 model units before the placement's scale, with
the marker below. A vertical edge in world space projects to the same on-screen
length from any bearing, so the square is the same size and in the same place
whichever way the viewer stands. The orientation the spawner does not set was
never needed.

### The census

Over the live library's 187 scaled models, 367 faces:

| Measurement | Value |
| --- | ---: |
| class `0x3000` faces | 287 |
| class `0x7000` faces (textured debris) | 65 |
| class `0x1000` faces (flat-coloured debris) | 15 |
| tags whose selector is `0` | 287 of 287 |
| tags whose marker is the first corner | 287 of 287 |
| tags whose anchor is the second corner / the third | 143 / 144 |
| tags whose anchor-to-marker edge is vertical, marker below | 287 of 287 |
| edge length, in model units / after the placement's scale | 100 to 200 / 199 to 9,950 |
| models that are all tags / all geometry / mixed | 144 / 43 / 0 |

Two corner orders occur, `(0,v)(0,0)(u,0)` and `(0,v)(u,0)(0,0)`, in near-equal
numbers — one authoring tool's two habits, and the reason the builder finds the
roles by texel rather than by position.

**The tag's identifier against the slot's.** A tag names its own registry
identifier and the `XPLO` names one for the slot; the spawner rewinds and
re-modes the slot's. Over the 303 slot-and-tag pairs, 279 agree. The 24 that
differ belong to three multi-tag models on effects 4, 17 and 35, whose tags name
consecutive frame sets of their own; those sets play on their authored state and
are not restarted by the spawn.

### What a reimplementation must do

- Never draw a class-3 face as a polygon. Reduce it to its anchor and marker and
  build the square on screen from their projections, as above.
- Draw the debris models — the 43 with no tag — as the geometry they are.
- Draw the square with the tag's identifier's current frame, unbiased.
- Apply the placement's build scale to the model before reducing it to tags,
  and key the model cache on the scale as well as the resource.
- Draw the square in front of the world, and order sprites among themselves
  back to front. This project's rasteriser puts the square at its near plane
  and draws sprites farthest-anchor first, which is that ordering on a depth
  buffer. An earlier revision drew the square at the anchor's depth and the
  owner saw explosions cut off by the walls they had hit.

The negative the earlier reading rested on — no function both reads the camera
and writes a node matrix — was correct and is kept. What it bounded was where
the mechanism is not.

## What a mission ends up with

Every one of the archive's **108 mission scenes** reaches `MW2_SHT1` through its
include graph, and every one of them ends up with the **same 226 slots**. None
binds a second library and none authors bindings of its own, so the census below
is the census of the whole game.

| Index | Slots | | Index | Slots | | Index | Slots |
| ---: | ---: | --- | ---: | ---: | --- | ---: | ---: |
| 0 | 10 | | 12 | 8 | | 22 | 4 |
| 1 | 10 | | 13 | 2 | | 23 | 32 |
| 2 | 10 | | 14 | 2 | | 25 | 8 |
| 3 | 8 | | 15 | 2 | | 34 | 8 |
| 4 | 8 | | 16 | 2 | | 35 | 4 |
| 5 | 10 | | 17 | 2 | | | |
| 6 | 6 | | 18 | 4 | | | |
| 7 | 8 | | 19 | 8 | | | |
| 8 | 6 | | 20 | 8 | | | |
| 9 | 10 | | 21 | 6 | | | |
| 10 | 8 | | | | | | |
| 11 | 32 | | | | | | |

Indices 24 and 26–33 are absent, which is the nine that cannot spawn.

**How much this changes.** A soak of 327,630 ticks on `lut4scn1` — the scene
this project's determinism run flies — spawns **1,244** effects against a bound
pool and refuses **2,643** for want of an appearance the world never bound. More
than two thirds of the effect spawns a naive reimplementation makes are ones the
original has no record of. Almost all of the refusals are second muzzle flashes.

The soak fingerprint does **not** move when the pool is bound, because effect
state is deliberately kept out of it; see the effects handover. That is a
property of the instrument, not evidence that nothing changed.

## Reader

`mercs_formats::bwd_scene` exposes `read_effect_binding` and
`read_projectile_binding`, with `EffectBindingRecord::effect_index` reporting
the loader's substitution and `image_registry_id` reporting the `-1` sentinel.
`mercs_assets::effects::effect_library` walks a scene's whole closure and
returns the slots in loader order, and `EffectLibrary::pool` binds the
simulation's `EffectPool` from them; `mercs_sim::effects::EffectPool::bind` is
the only way to make a pool that can spawn anything.

The corpus properties are asserted twice over, by two readings that share no
code: `crates/mercs-formats/tests/integration/effect_binding_corpus.rs` walks resources and
`crates/mercs-assets/tests/integration/corpus_effect_library.rs` walks closures. Both are
`#[ignore]`d and need `MERCS_PRJ`.

## Open

- ~~**`BTHG +0x0A` has no recovered reader.**~~ **Closed, 2026-09-05**: it
  is the weapon type, record `+0x10`, and its reader is the projectile
  creator's slot walk at `0x1006C7FC`, which takes the first dead entry
  whose `+0x00` equals the firing class's type and whose node is set. The
  projectile pool is per type as the effect pool is per index; see
  [what a projectile draws](../behavior/weapons-and-projectiles.md#what-a-projectile-draws--closed).
- **How the device folds the sprite's vertex colour and alpha into the
  texture** — the texture-stage blend — was not read. What *was* read, for
  the box the owner saw around laser hits, is the rest of the sprite's
  compositing on the shipped device. The square goes through the texture
  submitter with an alpha-carrying image, so mode `0x08`, which the DirectDraw
  plugin sets up as Gouraud, bilinear, wrap and a source-over alpha blend
  (`SRCALPHA`, `INVSRCALPHA`); the image is uploaded as `ARGB4444` with each
  alpha nibble `15 - (transparency >> 4)`, and on that format no colour key is
  set. See [the texture handle](render-texture-handle.md), *Transparency*,
  and [render state](../behavior/render-state.md). The laser frames' one-texel
  rim at transparency 240 to 245 is therefore nothing on the device, and was
  the box. The vertex colour and alpha are recorded above; a reimplementation
  draws the image at full intensity with its own device alpha until the stage
  blend is read.
- **Which view installs the second emitter pair** that reaches the builder with
  the centred variant is not identified.
- **Nothing scales a model at spawn, and the placement scales it at load.**
  The spawner writes a position and an identity rotation and no more; the
  build scale is the loader's, applied to the vertices when the placed object
  is built, and 154 of the 226 slots author one above unit. An earlier reading
  of this item answered only the first half and left the explosions at a
  fiftieth of their size.

## Related specifications

- The effect record — what an effect does, and
  the table this binds to
- [BWD block placement](bwd-scene-placement.md) — the `OBJ\0` record in full
- [BWD compiled object records](bwd-objects.md) — the flag word this loader
  overwrites
- [BWD authored image registry](bwd-image-registry.md) — the frame sets, the
  periods and the playback modes
- [BWD world construction](bwd-world-construction.md) — the container, the
  include graph and the tag census
- [POLY model geometry blocks](poly.md) — the models these placements name
