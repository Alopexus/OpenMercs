# Indexed sprite items

Status: frame table, bounds, and row RLE confirmed for database items 1–4

## Evidence

Items 1 through 4 share the ASCII signature/version `1.10`. Shell code loads
item 3 and passes it to the renderer with frame indices 0 and 1. The renderer
uses an item-relative frame table, applies inclusive frame bounds, and decodes
the command stream directly into an 8-bit destination surface.

All seven frames across items 1 through 4 validate: the decoded row count
matches the inclusive vertical bounds, no command exceeds the horizontal
bounds, and each stream consumes its frame record exactly.

Item 4 is retained by the mouse/input object. Its single 29×25 frame is
consistent with cursor artwork, but the Titanium input paths examined so far do
not dereference the retained payload. Its exact role is therefore tentative.

## Resource header

All integers are little-endian. Offsets are relative to the start of the item.

| Offset | Type | Meaning |
|---:|---|---|
| `0x00` | `u32` | signature/version `0x30312E31` (`1.10`) |
| `0x04` | `u32` | frame count |
| `0x08` | frame entry array | two `u32` values per frame |

Each frame-table entry contains an absolute frame offset followed by an unknown
word observed as zero.

## Frame header

| Relative offset | Type | Meaning |
|---:|---|---|
| `0x00` | `u32` | extent, packed `x << 16 \| y`: `right - left` and `bottom - top` in most frames (see below) |
| `0x04` | `u32` | origin, packed `x << 16 \| y`: the origin's distance from the bitmap's left and top edges, the hotspot (see below) |
| `0x08` | `i32` | inclusive left bound |
| `0x0C` | `i32` | inclusive top bound |
| `0x10` | `i32` | inclusive right bound |
| `0x14` | `i32` | inclusive bottom bound |
| `0x18` | bytes | row RLE stream |

Width is `right - left + 1`; height is `bottom - top + 1`.

### The two packed words, measured on the archive

Over every sprite in the shipped archive (`MW2.PRJ`, SHA-256 `1F4410C0…`): 245
of the `SHP` group's 248 resources are sprites (377 frames), and the four
database items add 7 more frames. The frame-table word after each offset is zero
in all 384.

- **Origin (`0x04`).** Non-zero in 180 of the 377 `SHP` frames (44 distinct
  values) and zero in all 7 database frames. It is zero in every frame whose
  `left` and `top` are both non-negative (204 frames), and every frame that
  carries it has a negative `left` or `top`. Its high half is `max(0, -left)` in
  171 of the 180 and its low half is `max(0, -top)` in 178. The high half is x:
  a frame with bounds `-1..=1` across and `0..=5` down carries `0x0001_0000`. The
  reticle (bounds `-8..=8`) carries `8, 8`, which is why an earlier reading took
  the low half for x. The exceptions are wide frames such as `SHP` 19–27 (x half)
  and 41, 42 (y half); they are not explained.
- **Extent (`0x00`).** Equals `(right - left) << 16 | (bottom - top)` in 323 of
  the 384 frames. The others are a pixel or two more, a few far more on wide
  frames. An earlier note that it mirrors the right and bottom bounds held only
  where `left` and `top` are 0. The renderer's blit uses the bounds, not this
  word.

`crates/mercs-assets/tests/integration/corpus_hud_art.rs`
(`the_sprite_headers_hold_the_measured_relations`) pins these counts.

## Row RLE

Each row ends with command byte zero. Other command bytes are interpreted as:

| Command | Meaning |
|---:|---|
| `0x00` | end row |
| `0x01` | skip the following byte's count of transparent pixels |
| even nonzero `c` | repeat the following palette index `c / 2` times |
| odd `c > 1` | copy the following `c / 2` literal palette indices |

Rows may end before the right bound; untouched destination pixels remain
transparent/background. The legacy renderer clips while decoding. The new
scanner rejects truncated commands, arithmetic overflow, runs beyond the
declared width, incorrect row counts, and trailing bytes.

## Installed Titanium observations

| Item | Frames | Frame dimensions |
|---:|---:|---|
| 1 | 3 | 53×27, 53×27, 296×150 |
| 2 | 1 | 244×248 |
| 3 | 2 | 15×27, 286×21 |
| 4 | 1 | 29×25 |

## Tool support

```powershell
cargo run --release --bin mercs-tool -- database-sprite-info <DATABASE.MW2> <id>
```

The command reports metadata and hashes only; it does not export original pixel
data.
