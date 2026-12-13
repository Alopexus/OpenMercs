# Render texture handle and device colour table

Status: **handle pair, descriptor offsets, refusable upload, and the 1024-byte
device colour table confirmed; the fourth colour byte's origin is now closed —
it is the archived transparency byte, and its polarity is inverse; descriptor
`+0x10` identified as the transparency key with a device divergence recorded;
descriptor `+0x14` confirmed uninitialised**

## Source identity

| Boundary | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Producer | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Consumer | `plugin/dx5draw.dll` | `2AD911C98A36B3A88CF072F62DB56DF6DAC3E7D40D3F0CDC4CA3E5A8C9500631` | 83,968 |
| Consumer | `plugin/zglide.dll` | `12748A4F0512F0AF47D017D101F6C2ABADFE7CC600C091D439227B270898CBEB` | 133,120 |
| Consumer | `plugin/zredline.dll` | `DBF9705A9A9B31C40EDD059DDE5B86A344301A61CD0F62C56391C14844BAF7A9` | 90,624 |

Evidence type: `static`. Addresses belong to exactly one of the four modules and
must never be combined across them; they remain in ignored local evidence. Only
structural offsets, constants, and counts are cited here.

## Scope, and what this document is not about

This describes the **device-side** texture interface: the handle the engine hands
a plugin, the descriptor that handle points at, the residency call that uploads
pixels, and the 256-entry colour table the device receives alongside them.

It does **not** describe the archived colour table stored in the `PAL` archive
group, which is 122 resources of uniformly 768 bytes and is specified in
[archive `PAL` colour tables](palette.md). That is a different structure at a
different layer.

### The fourth-byte reconciliation, now closed

The width difference between the device table and the `PAL` archive resource —
**1024 bytes** against **768 bytes** — was previously held open. It is closed,
and the answer is that the two structures were never in the same chain.

On the model path the device colour table is **not derived from a `PAL`
resource at all**. It is the embedded four-byte-per-entry table of a class B
[`CEL` record](cel.md), copied verbatim into a zero-filled 1,024-byte buffer by
the runtime texture builder. The fourth byte is authored in that image resource.
The archived `PAL` group's six-bit entries are widened engine-side into a
floating-point vertex-colour table and never reach a device.

Neither figure needed adjusting, because neither converts into the other. See
the texture channel table for
the builder and the verbatim copy, and the section on the fourth byte below for
its polarity.

## Handle

The residency calls take a two-word handle by pointer:

| Word | Direction | Meaning |
| ---: | --- | --- |
| 0 | engine to device | pointer to the texture descriptor |
| 1 | device to engine | device-side slot identifier, filled in by the plugin |

The handle is therefore an in/out pair, not an opaque scalar. The engine supplies
the description; the device writes back where it put the texture. A
reimplementation must keep the second word writable and must not treat the pair
as immutable engine data.

A null texture handle is meaningful at the submission call: the full-screen
overlay quad is submitted with one, and the untextured modes require no texture.

## Texture descriptor

| Offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `u32` | width in texels |
| `+0x04` | `u32` | height in texels |
| `+0x08` | pointer | pixel data |
| `+0x0C` | pointer | 256-entry device colour table |
| `+0x10` | `u32` | transparency-key index; written `0` for model textures |
| `+0x14` | — | **never written by the model-path producer** |
| `+0x18` | `u32` | `0` or `1`; `1` selects the colour table variant carrying alpha |

Everything from `+0x1C` onward is not assigned on the traced path. Those offsets
are unknown rather than absent; a reimplemented descriptor should preserve the
gaps rather than compacting the layout.

Dimensions are in texels and are read directly by all three plugins, which is
what makes them a confirmed meaning rather than an inference from plausible
values.

### `+0x18` is a two-valued flag, and its source test is not `mode & 1`

The field takes only `0` and `1` on the traced path. The model-path producer
computes it from the source image's mode word as `mode != 0`.

That test is **not** `mode & 1`, and the difference is observable: 45 shipped
class B image records have `mode == 2`, so bit 0 is clear but the word is
non-zero, and they take the alpha-carrying variant. A producer written to
`mode & 1` gets those 45 wrong and nothing else, which makes the error easy to
ship. The archive-side detail is in [`CEL` image records](cel.md).

### `+0x10` is the transparency key, and the devices disagree about it

The engine writes `0` there for model textures. The plugins then diverge:

| Module | Behaviour |
| --- | --- |
| `zredline.dll` | reads the key from descriptor `+0x10` |
| `zglide.dll` | hard-codes `0xFF` in one branch |

Both readings are recorded and neither is canonical. A texture submitted with
this field set to 0 keys on index 0 under one device and on index 255 under the
other. Choosing one silently is choosing a rendering behaviour, not implementing
the interface.

Note that this is the same index-value convention described under
"Transparency" below, seen from the descriptor side rather than the flag-argument
side.

### `+0x14` is left uninitialised

The model-path producer builds its descriptor **on the stack, per submission**,
and writes `+0x00`, `+0x04`, `+0x08`, `+0x0C`, `+0x10`, and `+0x18`. It never
writes `+0x14`, so that field carries whatever the previous stack frame left
behind.

This is a hazard in both directions. A reimplemented consumer that reads the
field is reading uninitialised memory. A reimplemented producer that zeroes it is
not reproducing the original — which is probably the right choice, but it is a
deliberate deviation and should be recorded as one rather than assumed. No device
reader for the field was recovered and its meaning is unknown.

## Residency and the budget

Two calls take a handle: a preload that makes a texture resident, and an update
that refreshes an already-resident one. The update call has **zero call sites in
the simulation**; where a texture becomes resident at all, it does so through
preload alone.

Both take a flag argument alongside the handle.

The preload is **budgeted**. A plugin computes the device memory the texture
would require and may return a "no room" status **instead of uploading**. This is
an ordinary outcome, not an error path: the engine is written to continue after a
refusal.

This is the single most important property of the interface for a
reimplementation to preserve, and it is easy to lose. A modern backend with
effectively unlimited texture memory will never refuse, and so will never
exercise whatever the engine does when refused. Any reimplementation of the
caller must keep the refusal path live and testable — for instance by making the
budget injectable — rather than assuming success.

The configuration block passed at device start-up carries a texture cache
capacity, observed as 512; see
the renderer plugin interface.

### Model textures never take this path

Everything above is real, and on the traced path it is **not the model path**.

The preload entry point has exactly **one call site** in the simulation, and that
call site is the **particle system**. Model surfaces never become resident
through it. Their descriptors are stack-local and rebuilt for every submission,
as described under `+0x14` above and in
the texture channel table.

The consequence is architectural rather than cosmetic. For model surfaces there
is no upload pass to mirror, no upload ordering to preserve, and no device slot
that persists between frames. A reimplementation that builds a texture-residency
stage for them is adding a stage the original does not have, and the budget and
refusal behaviour it would then be modelling belongs to the particle system.

### Source pixel formats

One plugin accepts two source formats:

| Format | Description |
| --- | --- |
| 8-bit indexed | one byte per texel, resolved through the device colour table |
| 16-bit direct | `X1R5G5B5`: one unused bit, then five bits each of red, green, and blue |

The other plugins were not confirmed to accept both, so the two-format acceptance
is a device property until shown otherwise.

### Transparency

Colour index `0xFF` is treated as fully transparent **when the flag argument is
non-zero**. The flag is decided per render mode by the caller, so the same
texture data can be uploaded as opaque or as index-keyed depending on how it will
be drawn.

Note that this is an index-value convention, not an alpha channel: the
transparency lives in the meaning of an index, decided at upload time, not in the
colour table entry. Descriptor `+0x10` is the same convention seen from the
descriptor side, and the two plugins disagree about which index it names.

On the DirectDraw device the flag reaches the surface as a colour key rather
than an index: the descriptor's `+0x10` is packed into the texture's own pixel
format and set with `SetColorKey(DDCKEY_SRCBLT)`, but **only when the flag is
non-zero and the chosen format is not 4-4-4-4**. An alpha-carrying image on a
device that offers 4-4-4-4 — the shipped configuration on the reference
hardware — gets no key at all; its alpha nibble does the keying. The key is
set to zero outright when the descriptor's `+0x0C` is non-zero.

A separate colour-key render state exists and is a third mechanism; see
[render state](../behavior/render-state.md). Three transparency mechanisms meet
at this boundary — an index-value key, a per-entry byte in the colour table, and
a render state — and conflating any two of them produces a plausible-looking
wrong result.

## Device colour table

The table referenced at descriptor offset `+0x0C` is:

```text
256 entries x 4 bytes = 1024 bytes
```

Written out as memory bytes in ascending order, an entry is:

| Byte | Meaning |
| ---: | --- |
| `+0x00` | blue |
| `+0x01` | green |
| `+0x02` | red |
| `+0x03` | **transparency**, not opacity |

**This is the opposite channel order from a vertex colour**, which is R, G, B, A
ascending. The two structures genuinely differ and must not share a packing
helper without an explicit ordering parameter. See
[the render vertex record](render-vertex.md).

### Byte 3 is an inverse alpha

Confidence: `confirmed`, from three independent device readings.
**This corrects an earlier description of the field as an alpha channel.**

```text
0   = fully opaque
255 = fully transparent
alpha = 255 - transparency
```

| Module | What it does with byte 3 |
| --- | --- |
| `zglide.dll` | `alpha = 255 - (int8) byte 3` |
| `zredline.dll` | ARGB4444 `alpha_nibble = 15 - (byte 3 >> 4)` |
| `dx5draw.dll` | on the alpha-variant upload, ARGB4444 `alpha_nibble = 15 - (byte 3 >> 4)`; on a palettised surface, discards it and writes a constant flags byte |

All three devices compute a `maximum - value` inversion — the DirectDraw row
corrects an earlier reading that had it discarding the byte; the loop is in
[`CEL` image records](cel.md), *The device alpha is a nibble* — and that
agreement, not a convention, is what fixes the polarity. Describing the entry as `0xAARRGGBB`
is therefore wrong in its most consequential position: the high byte is the
complement of alpha, and a reimplementation that reads it as alpha renders every
graded surface inverted. Worse, the error is self-consistent across a whole
image, so it reads as an art choice rather than as a defect.

The byte arrives from the archive unchanged. Its authored form is specified in
[`CEL` image records](cel.md), which uses the same name and the same polarity.

An entry that is all zero is therefore **opaque black**, not transparent. This
matters because the runtime builder zero-fills its 1,024-byte buffer and copies
only `table_len` entries into it, so every slot past the source table's length is
an opaque black entry rather than an absent one.

A standalone colour-table upload entry point exists on the plugin interface and
has **zero call sites in the simulation**. On the traced path a device receives
colour tables exclusively through the descriptor pointer, as part of making a
texture resident. Whether the campaign shell's independent copy of the binder
uses the standalone call is untraced and must not be asserted.

## Rejected interpretations

| Interpretation | Why it was rejected |
| --- | --- |
| the standalone colour-table upload is the engine's palette path | zero call sites in the simulation; tables arrive through the descriptor pointer |
| the handle is an opaque engine-owned identifier | the device writes its slot into the second word |
| device colour entries and vertex colours share a byte order | they are B,G,R and R,G,B respectively |
| a preload always succeeds | the upload is budgeted and may refuse |
| byte 3 of a colour entry is an alpha | two devices compute `maximum - value` from it; it is a transparency |
| the fourth colour byte is synthesised from a `PAL` resource | it is authored in the class B image record and copied verbatim; no `PAL` reaches the device on the model path |
| model textures become resident through the preload call | that entry point's only call site is the particle system |
| the `+0x18` selector is the source image's `mode & 1` | it is `mode != 0`; 45 shipped records diverge |
| descriptor `+0x14` is zero | it is never written, and the descriptor is stack memory |

## Remaining unknowns

- the meaning of descriptor `+0x14`, which the producer never writes and no
  recovered device reads;
- whether the transparency-key divergence between `zredline` and `zglide` is
  visible on shipped content;
- the unassigned descriptor fields from `+0x1C` onward;
- whether the two source pixel formats are accepted by all three devices or only
  by the one confirmed;
- the count-prefixed R5G6B5 colour-table form that all three plugins accept and
  that the traced model path never produces;
- whether the campaign shell exercises the update and standalone-upload entry
  points.

## Deferred implementation

**Partly landed, 2026-09-08.** The seam in `mercs_render::device` names a
resident image by `TextureHandle`, and departs from this document's
per-submission stack descriptor on purpose: every image is resident from
load, because a GPU cannot rebuild a descriptor per face (design plan,
section 1.2). The descriptor codec and the device colour-table encoding
described below are not landed; nothing draws from them. The paragraphs
below are the position before, kept as written.

The coordinator has deferred all renderer implementation. Nothing here lands as
code yet: this is an output ABI, and where its codecs belong depends on whether
an importer crate is created once the two concurrent asset investigations return.

The deterministic boundary this document would eventually justify is the
descriptor encode and decode with `+0x14` preserved as unassigned rather than
zeroed, and the device colour-table encoding — 1024 bytes, B, G, R, transparency
per entry — with round-trip and channel-order tests that would fail loudly if the
vertex ordering were used by mistake, and an inversion test that would fail if
byte 3 were treated as an alpha. Both are pure data transformations testable
against small synthetic fixtures with no device present.

The archive-side half of that inversion is implemented today, in
`mercs_formats::cel`: the stored byte is exposed as `transparency` and `alpha()`
computes `255 - transparency`, with a round-trip test asserting
`alpha(0) == 255` and `alpha(255) == 0`.

Anything that allocates device memory, models the residency budget's real
behaviour, or produces GPU or window state stays out of the repository. None of
this belongs in `mercs-sim`.

## Related specifications

- Renderer plugin interface
- [Render vertex record](render-vertex.md)
- [Render state channel](../behavior/render-state.md)
- Texture channel table
- [Archive `CEL` image records](cel.md)
- [Archive `PAL` colour tables and `LUMA` light ramps](palette.md)
- [POLY per-face surface word](poly-surface-word.md)
