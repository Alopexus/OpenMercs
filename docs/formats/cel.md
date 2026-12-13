# Archive `CEL` image records

Status: **two disjoint record classes confirmed; both size equations validated
with zero residual across the whole group; class B colour byte order resolved as
blue, green, red from three independent device readings; the position-3 byte
corrected from opacity to transparency, with polarity stated**

## Source identity

- `mercsw.dll` SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- `MW2SHELL.DLL` SHA-256
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- `MW2.PRJ` SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Secondary source identity: the 8-bit-colour variant engine and its archive on
  the install media. That edition supplies the class A consumer chain. Addresses
  and offsets from the two editions are never combined; only the recovered
  record grammar is shared.

Evidence type: `static`, with a read-only full-corpus scan of the archive
group.

## Headline result

`CEL` is not one format with a variant flag. It holds two structurally
different record classes whose symbol-name sets are completely disjoint, so a
resource's class is a property of the resource, not of a runtime option.

| Class | Records | Signature | Colour source |
|---|---:|---|---|
| A | 1,469 | none | external `PAL` colour table |
| B | 1,158 | ASCII `1.22` | the record's own embedded table |

1,469 plus 1,158 accounts for all 2,627 resources in the group. Both size
equations below hold exactly, with zero residual bytes, zero equation failures,
and zero unclassified resources.

All integers are little-endian and all offsets are relative to the start of the
bounded resource content described in the [PRJ archive notes](prj.md).

## Class A layout

| Offset | Type | Meaning |
|---:|---|---|
| `0x00` | `u16` | width in pixels |
| `0x02` | `u16` | height in pixels |
| `0x04` | `u8[width * height]` | row-major indices into an external `PAL` |

```text
content_size == 4 + width * height
```

There is no signature, no row padding, and no encoding selector.

Class A dimensions cover 41 distinct pairs, widths 16 through 128 and heights 6
through 128. Only 769 of 1,469 records have both dimensions a power of two and
at most 128, which is consistent with the class serving both world texture
sources and artwork that is never submitted through the texture accessor.

### Reserved index 255

Confidence: `probable`, evidence `static`.

Index 255 is the maximum-intensity entry in all 122 archived palettes and
accounts for a majority of all class A index bytes, which is the signature of a
skipped or transparent texel rather than a drawn colour. The claim stops short
of `confirmed` because the span inner loop is reached through a function
pointer, so the texel comparison itself was not read. The discriminator is the
selected span routine for a known blitter configuration.

The reader therefore reports the count of index-255 bytes and does not act on
it.

## Class B layout

| Offset | Type | Meaning |
|---:|---|---|
| `0x00` | `char[4]` | ASCII signature; only `1.22` occurs |
| `0x04` | `u16` | `mode` |
| `0x06` | `u16` | width in pixels |
| `0x08` | `u16` | height in pixels |
| `0x0A` | `u16` | `table_len`, entries in the embedded table |
| `0x0C` | `u8[table_len * 4]` | embedded colour table |
| `0x0C + 4 * table_len` | `u8[width * height]` | row-major indices into that table |

```text
content_size == 12 + 4 * table_len + width * height
```

The loader compares only the first three signature characters. The fourth is a
revision digit it ignores, so classification must use the three-character
prefix; the reader retains the fourth byte rather than requiring a value.

### Indices address the embedded table

The maximum index in the record equals `table_len - 1` in 1,158 of 1,158
records, and no record contains an index equal to or above `table_len`. That
exact-fit result across the whole class is the proof that the indices address
the embedded table rather than a global palette, and it doubles as the reader's
validation rule.

### Table entry

Confidence: `confirmed`, evidence `static` across three independent device
readings.

Each entry is four bytes. In **ascending byte order** they are:

| Byte | Channel |
| ---: | --- |
| 0 | blue |
| 1 | green |
| 2 | red |
| 3 | transparency |

`table_len` ranges from 1 to 256 with 194 distinct values, and is exactly 256 in
388 records. The loader reads the table into a fixed 1,024-byte buffer, which is
why 256 is a hard cap rather than an observed maximum.

### Colour byte order, resolved

The order was previously held open because nothing in the archive alone
distinguishes it: the values are unconstrained in every position. It is now
settled by what the three renderer plugins do with an entry, which is a fixed
device interface rather than a project inference:

- the DirectDraw plugin writes the entry's byte 2 into the red field of a
  platform palette-entry structure, byte 1 into green, and byte 0 into blue;
- the Rendition plugin's R5G6B5 conversion takes red from bits 19 through 23 of
  the entry word, green from bits 10 through 15, and blue from bits 3 through 7,
  which is the same assignment expressed against a little-endian word.

Blue, green, red ascending is therefore the same order as a device colour-table
entry, and the **opposite** of a vertex colour. See
[the renderer texture handle specification](render-texture-handle.md) and
[the render vertex record](render-vertex.md); a shared packing helper must take
the ordering as a parameter.

### Position 3 is a transparency, not an opacity

Confidence: `confirmed`. **This corrects an earlier reading in this document.**

The byte at position 3 is an **inverse alpha**. Its polarity is:

```text
0   = fully opaque
255 = fully transparent
alpha = 255 - transparency
```

Two devices independently compute a `maximum - value` inversion, which is what
settles the polarity rather than a convention chosen by this project:

| Module | What it computes |
| --- | --- |
| `zglide.dll` | `alpha = 255 - (int8) byte 3` |
| `zredline.dll` | ARGB4444 `alpha_nibble = 15 - (byte 3 >> 4)` |
| `dx5draw.dll` | ARGB4444 `alpha_nibble = 15 - (byte 3 >> 4)` on the alpha-variant upload; discarded on a palettised surface |

**The DirectDraw row corrects an earlier reading of this document**, which had
the plugin discarding the byte outright. It does discard it on one path: a
texture surface created palettised (`DDPF_PALETTEINDEXED8`) takes a palette
built with `DDPCAPS_8BIT | DDPCAPS_ALLOW256` and no alpha capability, and its
entries carry a constant flags byte. That is not the path an alpha-carrying
image takes. The descriptor's alpha-variant selector (`+0x18`, see
[the texture handle](render-texture-handle.md)) indexes a two-slot pixel-format
table the plugin fills at start-up from the device's own enumeration — slot 0
the first 5-6-5 format offered, slot 1 the first 4-4-4-4, falling back to
1-5-5-5 — and the upload converts the indexed texels into that format itself,
one table look-up per texel. The alpha-variant conversion loop is

```text
entry = table[index]                    # b, g, r, byte 3 packed as one dword
alpha = 15 - ((entry >> 28) & 0xF)      # 15 - (byte 3 >> 4)
texel = alpha << 12 | (r >> 4) << 8 | (g >> 4) << 4 | (b >> 4)
```

which is the software device's arithmetic to the bit. Three devices, then:
two of them — the shipped one among them — keep the high nibble of the
transparency and no more, and one keeps the byte.

### The device alpha is a nibble

Confidence: `confirmed`, evidence `static`, from the two conversion loops.

Sixteen levels, not 256: a transparency of `240` through `255` is fully
transparent on the shipped device, `224` through `239` is one level in
fifteen, and only the Glide device would draw the difference. The archive's
art relies on it. Every frame of a laser impact's fifteen-frame set has its
outermost row and column in the laser's colour at transparency `240` to `245`
— index 45 of a 52-entry table on the first frame, `(0, 0, 140)` at `240` —
with the row inside it fully clear, and the first frame's whole disc lies at
`249` to `252`. On the device the rim and the disc are nothing; blended as an
eight-bit alpha the rim is a six-per-cent box around every laser hit, and the
project owner saw the box. Over one mission's images the difference is not
small: 290 keyed images carry 442,987 texels at an archive alpha of 1 to 15.
A reimplementation that draws through the byte reproduces the Glide device's
picture, not the shipped one; `mercs_render::texture::device_alpha` keeps the
nibble.

The earlier name "opacity" is inverted relative to every device that reads the
byte. A reimplementation that keeps the old name and treats a high value as more
opaque gets transparency backwards on every graded record in the archive — and
the error is self-consistent, so it looks like an art decision rather than a
bug. The reader therefore exposes the stored byte as `transparency` and offers
`alpha()` as the derived, device-facing value.

### Four corner texels just short of clear

Confidence: `measured`, 2026-09-25, on `wol1scn1`'s images, from the owner's
report of "notches in each of the four corners" of a PPC bolt in flight.

142 of the scene's 470 images that carry any transparency have their four
corner texels at transparency `238`, black, with every texel beside them fully
clear. They are all 32 × 32 (130 images) or 64 × 64 (12), and every frame of
the PPC bolt's sets `0x52` and `0x53` is one of them. It is too regular to be
drawing: most likely the conversion tool's mark.

**The shipped device draws them.** `238 >> 4` is `14`, so the alpha nibble is
`1`, one level in fifteen, and the Glide device's byte gives the same seven
per cent. Only `240` and above vanishes. So a reimplementation that keeps
`device_alpha` draws a faint dark dot at each corner of every such sprite, as
the original's hardware did. The PPC bolt shows it most: its model carries
two sprite tags over one another, so the dots reach about thirteen per cent.
Measured over a pale sky, in a scratch render of the bolt 700 units from the
eye: `(175, 175, 188)` against `(200, 200, 215)`.

The owner called them an accident of the art. Under Enhanced they are
cleared when the mission's images load, the corners only
([ADR 0042](../decisions/0042-the-sprite-corner-marks-are-cleared.md)).
Across all 108 scenes, 121 of 711 distinct images carry all four marks, and
500 corner texels on 128 images in all. 153 more isolated texels sit at transparency 238
on an edge or inside an image. They are left, because the art uses 238 for
its own faintest glow.

Two consequences follow immediately:

- an all-zero entry, which is what the runtime builder's zero-filled buffer
  leaves past `table_len`, is **opaque black**, not transparent;
- a record with `mode` bit 0 clear carries no intermediate value in position 3,
  so each of its entries is either fully opaque or fully transparent, with no
  grade between them.

### `mode`

Two consumers read this word, and **they do not read it the same way**.

| `mode` | Records | bit 0 set | non-zero |
|---:|---:|---:|---:|
| 0 | 317 | no | no |
| 1 | 5 | yes | yes |
| 2 | **45** | **no** | **yes** |
| 3 | 663 | yes | yes |
| 7 | 128 | yes | yes |

Bit 0 exactly gates graded transparency within the record: all 796 records with
the bit set contain at least one intermediate value in position 3, and none of
the 362 records with the bit clear does. Bits 1 and 2 vary independently of any
measured property of the record and remain neutral; the reader keeps the raw
word.

The runtime submitter uses a different test. The descriptor field selecting the
alpha-carrying colour-table variant is set from `mode != 0`, **not** from
`mode & 1`. The two tests disagree on exactly the 45 records with `mode == 2`,
which therefore take the alpha-carrying variant despite having bit 0 clear.

The difference is small enough to survive review and large enough to matter: a
reimplementation written to `mode & 1` passes every test built from modes 0, 1,
3, and 7, and is wrong on 45 shipped images. The reader exposes the runtime test
as its own accessor with a `mode == 2` fixture behind it. See
the texture channel table.

### Only class B enters the model texture path

Confidence: `probable`, evidence `static`.

The runtime builder that registers an image into the texture channel table gates
on the same three-character signature this document classifies with. Class A
records carry no signature, so they do not pass that gate and never enter the
model texture table in the simulation module.

The search boundary is that the registered payload pointers have 4 references
across 2 functions — the builder and the corresponding freer — and the builder is
the only writer. The claim stays at `probable` because an untraced writer in
another module cannot be excluded from static evidence alone.

The practical reading is that class A's dependence on an external `PAL` colour
table, described below, is not a model-path dependency. On the model path the
device receives the class B record's own embedded table, copied verbatim, and no
`PAL` resource reaches it. See
[archive `PAL` colour tables](palette.md).

### Runtime dimension gate

The runtime accessor requires both dimensions to be a power of two and at most
128. Of the class B records, 1,149 pass and 9 fail: eight are 64 pixels wide
with a non-power-of-two height, and one is 120 by 128.

Those nine parse cleanly under the size equation. A reader that rejected them
would reject shipped data, so the gate result is reported alongside the record
rather than applied as a validity rule.

Complete class B dimension census:

| Dimensions | Records |
|---|---:|
| 64×64 | 829 |
| 128×128 | 187 |
| 32×32 | 133 |
| 64×67 | 3 |
| 64×49, 64×58, 64×66, 64×73, 64×78, 120×128 | 1 each |

## No compression

Firm negative, evidence `static` plus full-corpus arithmetic.

No `CEL` resource is compressed. Zero of 2,627 carry an encoded payload: both
size equations are exact and unconditional, neither consumer performs a decode
pass before the pixel bytes are used, and there is no encoding selector field in
either class.

This is stated explicitly because the accepted `DATABASE.MW2`
[sprite format](sprite.md) does use row-wise run-length encoding. A `CEL`
decoder written by analogy with that format would be structurally wrong from the
first byte.

## Comparison with the database image formats

The archive image formats and the `DATABASE.MW2` image formats are different
families that happen to share an era and a toolchain. What carries over:

- little-endian integers throughout;
- a leading ASCII version token, in class B only — class A has none;
- row-major, uncompressed, indexed pixels with no row padding;
- the significance of value 255 as skipped or transparent.

What does not carry over, and would produce a wrong decoder if assumed:

- no frame table and no glyph slot table, unlike [sprites](sprite.md) and
  [bitmap fonts](font.md);
- no item-relative offset table of any kind;
- no inclusive-bounds arithmetic; `CEL` dimensions are direct counts;
- above all, no run-length encoding.

Class B's embedded four-byte table with a transparency byte has no counterpart in
either database format.

## Reimplementation

`mercs_formats::cel::scan` classifies on the three-character prefix, validates
the exact size equation for the detected class, and rejects any residual. It
rejects zero dimensions, dimension products that cannot be represented, class B
table lengths outside 1 through 256, and any class B index at or above the table
length. It reports the runtime dimension gate without enforcing it, and retains
the revision byte, the raw `mode` word, and the raw table bytes.

The reader does not retain, decode, or export pixel bytes; it exposes counts,
the maximum index, and the count of index-255 bytes.

Each table entry exposes its stored bytes unchanged as `colour_bytes`, plus
`blue`, `green`, and `red` accessors naming the resolved order, the stored
`transparency` byte, and `alpha()` computing `255 - transparency`. The inversion
has a round-trip test asserting `alpha(0) == 255` and `alpha(255) == 0`, which
exists so that anyone "fixing" the polarity back to an opacity fails loudly
rather than quietly. `EmbeddedTable::alpha_variant_selector` reproduces the
runtime `mode != 0` test and has a `mode == 2` fixture behind it.

Class A resources are meaningless without an external colour table. Pairing a
class A resource with a specific `PAL` resource is a separate open question
belonging to the world material path — not to the model path, which class A does
not enter.

## Related specifications

- [Archive `PAL` colour tables and `LUMA` light ramps](palette.md)
- [PRJ resource archive](prj.md)
- [Indexed sprite items](sprite.md)
- [Indexed bitmap-font items](font.md)
- [Renderer texture handles](render-texture-handle.md)
- Texture channel table
- [POLY per-face surface word](poly-surface-word.md)
- [Render vertex record](render-vertex.md)
