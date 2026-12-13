# Indexed bitmap-font items

Status: layout confirmed for `DATABASE.MW2` items 5 through 11

## Evidence

Shell startup passes raw database items 5, 6, 7, 9, 10, and 11 to the same
font object. Its width accessor indexes the resource by character code, follows
an absolute item-relative offset, and reads the first `u32` in the glyph record.
The rasterizer treats the remaining bytes as a row-major indexed bitmap with a
shared height from the resource header.

Adjacent item 8 validates against the same layout, although it is not among the
observed startup loads. Every glyph in items 5 through 11 satisfies the record
size equation below exactly.

## Layout

All integers are little-endian. Offsets are relative to the beginning of the
database item.

| Offset | Type | Meaning |
|---:|---|---|
| `0x00` | `u32` | signature/version value `0x00002E31` |
| `0x04` | `u32` | glyph-slot count |
| `0x08` | `u32` | common glyph height in pixels |
| `0x0C` | `u32` | unknown; observed as 0 or 255 |
| `0x10` | `u32[glyph_count]` | absolute glyph-record offsets |

Each glyph record is:

| Relative offset | Type | Meaning |
|---:|---|---|
| `0x00` | `u32` | glyph width in pixels |
| `0x04` | `u8[width * height]` | row-major indexed pixels |

The first glyph begins immediately after the offset table. Records are tightly
packed, including four-byte records for zero-width glyphs.

## Installed Titanium observations

| Item | Slots | Height | Field `0x0C` | Width range | Zero-width glyphs |
|---:|---:|---:|---:|---:|---:|
| 5 | 256 | 8 | 255 | 0–8 | 138 |
| 6 | 256 | 15 | 255 | 0–16 | 137 |
| 7 | 256 | 16 | 255 | 0–14 | 139 |
| 8 | 128 | 8 | 0 | 0–8 | 32 |
| 9 | 256 | 15 | 255 | 0–16 | 137 |
| 10 | 256 | 15 | 255 | 0–16 | 137 |
| 11 | 240 | 10 | 255 | 0–11 | 121 |

Items 6 and 9 are identical. Item 10 has the same dimensions and offset layout
but different indexed pixel data.

The meaning of header field `0x0C` is deliberately unnamed. The renderer can
either copy indices directly or map them through a caller-provided translation
table, skipping translated value 255. That does not yet prove that field
`0x0C` itself specifies transparency.

## Tool support

`mercs-formats::font::scan` validates the signature, header and offset bounds,
monotonic glyph records, multiplication overflow, and exact record sizes.

```powershell
cargo run --release --bin mercs-tool -- database-font-info <DATABASE.MW2> <id>
```

The command reports metadata and hashes only; it does not export original pixel
data.
