# `DATABASE.MW2` outer container

Status: outer index and legacy access methods confirmed; font schema confirmed

## Source identity

- Installed Titanium file size: 16,359,005 bytes
- SHA-256:
  `6F04FC958C88E6BDFEFEA9A43FF8624B6EEB99FDD8454A943B7D0234FFD7435E`
- Evidence: static analysis of `MW2SHELL.DLL` plus full-file validation
- Confidence: confirmed

## Outer layout

All integers are little-endian.

| Offset | Type | Meaning |
|---:|---|---|
| `0` | `u32` | Item count |
| `4` | `u32[count]` | Absolute file offsets for each item |
| first recorded offset | byte sequences | Item payloads |

Items are numbered from 1 by the legacy API. For item `n`, where `n` is
one-based:

- start = `offsets[n - 1]`
- end = `offsets[n]` when another item follows
- final item end = file length
- size = `end - start`

The installed database contains 121 items. Its offset table occupies 488 bytes,
and the first item begins at byte 488. All offsets are nondecreasing and in
bounds; all 16,358,517 bytes after the header belong to an indexed item. There
are no empty items.

Observed item sizes range from 372 to 1,172,384 bytes.

## Legacy object and access methods

The shell creates a `0x8C`-byte database object. It opens the file read-only,
reads the count and offsets, seeks to end-of-file, and derives item lengths. Its
in-memory index entries contain an offset and derived size.

Recovered methods include:

1. Allocate and read an entire raw item.
2. Allocate and decompress an entire compressed item.
3. Read a requested byte range from a position inside an item.
4. Read from a position until newline or NUL.
5. Read from a position until NUL.

The original positioned and string methods do not visibly enforce item bounds.
The new parser must reject out-of-range IDs, offsets, lengths, unterminated
strings, truncated streams, and arithmetic overflow.

The legacy lookup subtracts one from its public item ID. Observed callers use
positive one-based IDs. The new API deliberately rejects ID zero even though a
decompiled legacy range check appears not to reject it before subtraction.

## Compressed item stream

A compressed item begins with a little-endian `u32` decompressed length followed
by an LZSS-style token stream:

- 4,096-byte zero-initialized circular dictionary;
- one flag byte controls eight tokens, least-significant bit first;
- flag bit 1: one literal byte;
- flag bit 0: one little-endian 16-bit match token;
- match source = low 12 bits;
- match length = high 4 bits + 3, producing lengths from 3 through 18;
- both source and destination dictionary positions wrap modulo 4,096.

The decoder stops after producing the declared decompressed length. A safe
implementation must impose an output-size limit and reject any literal or match
that would exceed the declared result or read beyond the compressed item.

## Installed-file validation

Item 27 is passed through the decompression accessor by observed shell code:

- compressed size: 248,900 bytes
- compressed SHA-256:
  `FFFA9A39F7ECB57AE5B9B00280BCB45A1003D6CA7972D63E565098C63C0F1A80`
- decompressed size: 361,900 bytes
- decompressed SHA-256:
  `A88A6294878207E2988F66E383E65C6C3E0146A4CA5B6D56CA11515C8E30127B`

These hashes identify local research results; decompressed content is not stored
in the repository.

## Observed item usage

- Shell startup reads raw items 4, 5, 6, 7, 9, 10, and 11.
- Items 1 through 4 are indexed multi-frame sprites. See
  [sprite.md](sprite.md).
- Items 5, 6, 7, 9, 10, and 11 are indexed bitmap fonts. Adjacent item 8 uses
  the same format. See [font.md](font.md).
- Item 4's single sprite frame is retained by the shell mouse/input object, but
  its data pointer has not yet been observed in an active Titanium code path.
  Its likely cursor role remains tentative.
- Another shell path reads raw items 3 and 53.
- Item 27 is an observed compressed-resource request.
- Items 6 and 9 are byte-for-byte identical in this installed edition.

Other item meanings remain unnamed until their inner schemas and callers are
corroborated.

## Tool support

- `mercs-tool database-info <DATABASE.MW2>` validates and reports the index.
- `mercs-tool database-item-info <DATABASE.MW2> <id>` validates a compressed
  item and reports hashes/sizes without exporting its content.
