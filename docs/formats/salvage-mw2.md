# Salvage record file

Status: the standalone grammar and the in-save framing are confirmed
byte-exactly against one installed salvage file; record interiors are
retained as opaque blocks here, and their meaning (the name as a chassis
key, `block_a` as per-section armour, `block_c` as one random roll per
slot) is read in [Campaign salvage](../behavior/campaign-salvage.md)
(2026-09-11), where the producer and every consumer are traced

The shell writes a small record file that it can also carry verbatim inside a
career save. This specification covers both forms: the framing used when the
file is embedded in a career save, and the standalone grammar of the file
itself.

## Corpus limitation

**Exactly one salvage file exists on the reference installation, and the single
installed career save has a clear salvage flag.** The standalone grammar is
therefore confirmed against one file, and the **in-save framing has never been
observed populated** — no career save on the reference installation carries a
salvage section at all.

The framing is established from the producer's serialization sequence and from
the loader's read sequence, not from measured bytes. Treat it as `confirmed` for
shape and `unvalidated` for breadth.

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Save writer: preferred address `0x1006D093`
- Save loader: `0x1006DDF6`
- Evidence types: `static`, plus a read-only structural measurement of one
  installed salvage file
- Confidence: `confirmed` for the record count field, the `0x453` stride, and
  the five-block record partition

No salvage content is stored in the repository; only sizes, counts, offsets, and
the derived arithmetic.

## In-save framing

Inside a career save, the salvage section sits immediately after the `0x2E63`
career record and before the first record array. It is:

```text
u32 length
u8  body[length]
```

The body is the salvage file's bytes, verbatim and unmodified.

There is **no cap and no sanity check** on the length. The loader reads the
`u32` and consumes that many bytes without comparing it to the remaining file
size or to any maximum. A reimplementation must bound it against the bytes
actually remaining.

The section is present only when the career flag at `+0x0156` reads exactly `1`.
The producer's condition for setting that flag differs from the condition it
later uses to decide whether to emit the section, so the two can disagree; see
the compatibility-hazards section of
[Shell career save container](save-shell-career.md). A disagreement shifts every
following array by `4 + length` bytes.

The salvage section is re-exported to its standalone file on **both** loader
paths, the explicit user load and the post-mission resume.

## Standalone grammar

```text
i32    record_count
Record records[record_count]     // stride 0x453 (1107), no padding

Record {
    u8 name[0x19];      //  25 bytes
    u8 label[0x3A];     //  58 bytes
    u8 block_a[0x140];  // 320 bytes
    u8 block_b[0x140];  // 320 bytes
    u8 block_c[0x180];  // 384 bytes
}
```

The five members tile the record exactly:
`0x19 + 0x3A + 0x140 + 0x140 + 0x180 = 0x453`, with no padding anywhere.

### Validation

The installed salvage file declares 3 records. `4 + 3 * 1107 = 3325`; the actual
file is 3,325 bytes, with zero residue. Because the record stride is large and
the count is small, no alternative stride divides the same residue-free, so the
exact fit confirms the stride and the count field together.

### Block correspondences

Two of the three blocks correspond to structures already documented elsewhere,
and those correspondences are the strongest available evidence about the block
interiors.

`block_a` is read as eight groups of words. Word 2 of each group feeds location
record `+0x00`; word 0 feeds `+0x08`; word 1 feeds `+0x0C`, **but only for
groups 1, 2 and 3**. That is the same asymmetry the primary-record constructor
produces independently — the constructor also populates `+0x0C` only for
location indices 1 through 3 and leaves `-1` at 0 and 4 through 7. Two
independent producers agreeing on an unusual asymmetry is a much stronger signal
than either one alone.

`block_c` maps one-to-one onto the `u32[8][12]` table at primary-record `+0x368`
(`0x180` bytes in both places).

`block_b` has the same `0x140` size as `block_a` but no recovered
correspondence.

None of this establishes gameplay meaning, and the block names stay neutral.

## Hazards in the original path

The original salvage path performs **no length or overflow checks at all**:

- the declared record count sizes an allocation without any bound or overflow
  test;
- every read return value is ignored;
- no end-of-file test bounds the record loop.

A malformed or truncated salvage file therefore produces an over-large
allocation, a partially initialized record array, or a read loop that runs past
the data, with no diagnostic. A reimplementation must not reproduce any of this.

## A second, incompatible parser

The shell contains a **second salvage parser that disagrees with the first**. It
reads the record count from an **unsigned byte** at a different offset, and it
expects an incompatible record shape.

Applied to the shipped salvage file, that parser desynchronizes immediately,
while the grammar documented above consumes the same file exactly, with zero
residue. The shipped file is therefore written in the grammar above.

**Only the confirmed grammar should be implemented.** The second parser is best
understood as an older, incompatible layout that survives in the binary; it is
recorded here so that a future reader encountering it does not mistake it for
the authoritative one, and so that nobody "reconciles" the two into a hybrid
that reads neither. **Confirmed dead 2026-09-11**: the second parser is
`0x1001C96A`, and a callers query over the shell finds no call site and no
data reference to it.

## Reader boundary

The reader in `crates/mercs-formats/src/save.rs`:

- exposes the in-save salvage body as an opaque span with its declared length
  retained, so container parsing never depends on the body being well formed;
- offers `parse_salvage`, a separate fallible step, for the standalone grammar;
- rejects a body with fewer than four bytes, a negative record count, a record
  count whose stride multiplication overflows 32 bits, and any body whose length
  differs from `4 + record_count * 0x453` in either direction;
- retains all five record members as raw byte spans, because their interiors are
  not decoded.

There is no writer.

## Remaining unknowns

- The interiors of `name` and `label`; both are retained as raw bytes because no
  terminator convention has been confirmed.
- The whole of `block_b`.
- The word-level layout within each of the eight `block_a` groups beyond the
  three words with recovered consumers.
- Everything about the in-save framing that would only be visible in a populated
  example, including whether the embedded body is ever anything other than a
  byte-for-byte copy of the standalone file.
- The edition or code path that produced files for the second, incompatible
  parser.

## Related specifications

- [Shell career save container](save-shell-career.md)
- [Campaign career state record](../behavior/campaign-career-state.md)
- [MEK chassis configuration resources](mek.md)
