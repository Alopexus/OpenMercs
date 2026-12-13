# SNDS audio resources

Status: **the two-class split, the `SFLX` header, the complete block grammar,
the sample transform, and the whole-group framing validation are confirmed; the
trailing-block interpretation is probable**

## Source identity

| Role | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Loader and decoder | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Archive | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

Evidence type is `static` plus a read-only full-corpus scan of the `SNDS` group.
No decoded sample, no stored payload, and no listing of original audio exists in
this repository, and nothing in this specification requires one.

## The group holds two disjoint container classes

`SNDS` is the largest untouched group in the archive, and it is not one format.
Every resource begins with a four-byte signature, and exactly two values occur.

| Class | Resources | Content bytes | What it is |
| --- | ---: | ---: | --- |
| `SFLX` | 679 | 13,436,433 | in-house block-coded stream, described below |
| `RIFF` | 36 | 3,410,390 | standard Microsoft `WAVE`, stored verbatim |
| **Total** | **715** | **16,846,823** | |

This table is **complete**. There is no third class, no unsignatured resource,
and no resource that fails to frame under its class's grammar. Resource
identifiers run 1 through 715 with no gap, and the group carries 715 symbols,
one per resource.

The two classes share no header field, no size convention, and no sample
coding. A reader must discriminate on the signature before doing anything else,
which is what the legacy loader does: it compares four bytes against `SFLX` with
a length-limited comparison and takes an entirely separate path otherwise.

## The `SFLX` container

### Header, 14 bytes, little-endian

| Offset | Width | Meaning |
| ---: | --- | --- |
| `+0x00` | 4 | ASCII `SFLX` |
| `+0x04` | `u32` | declared size; **never read by the loader** |
| `+0x08` | `u32` | block count the streaming loop decodes |
| `+0x0C` | `u16` | output bytes per block, zero-extended before use |

The payload begins at `+0x0E`.

The field at `+0x04` is dead on the load path. It nevertheless equals
`content_size - 4` in **679 of 679** resources, so it is a size field that the
authoring tool wrote and the loader stopped consulting. A reader should report
disagreement rather than reject it: nothing at run time depends on it.

The field at `+0x0C` is the **output** width of a block, called the block unit
throughout this document. It is **128 in 679 of 679** resources. It is also a
divisor in the legacy loader's buffer arithmetic, so a zero here would fault the
original; a reader must reject it rather than reproduce the fault.

### Block grammar

Each block begins with one control byte:

| Bits | Meaning |
| --- | --- |
| 0–3 | kind |
| 4–5 | reserved; **zero in all 145,381 shipped blocks** |
| 6–7 | rate mode |

The rate mode fixes how many samples the kind arm produces:

```text
n = block_unit >> rate_mode
```

Modes 0, 1 and 2 therefore produce 128, 64 and 32 samples from a 128-byte unit.
**Mode 3 never occurs**, and the legacy decoder has no expansion arm for it.

Bytes consumed after the control byte, and the behaviour of each kind. This
table is **complete**: it covers all sixteen encodable kind values.

| Kind | Body bytes | Behaviour |
| ---: | --- | --- |
| 0 | 0 | fill `n` bytes with `0x80`; predictor becomes 0 |
| 1 | 0 | no operation; the block buffer is reused |
| 2 | 2 + `n`/8 | two dictionary bytes, then eight samples per byte, LSB first |
| 3 | 4 + `n`/4 | four dictionary bytes, then four samples per byte |
| 4 | 16 + `n`/2 | sixteen dictionary bytes, then two samples per byte |
| 5 | `n` | literal sample bytes; predictor becomes `last_byte - 0x80` |
| 6–15 | — | the decoder returns failure; **no shipped occurrence** |

### The sample transform

A stored dictionary byte `b` becomes a signed delta:

```text
delta = (b << 1) - 0x80
```

The delta spans `-128` through `+382` and is held as a **signed 32-bit** value.
Eight bits are not enough, and a reimplementation that narrows it is wrong on
every dictionary entry above `0xBF`.

Each sample then runs:

```text
predictor += delta[code]
if predictor >  127: predictor =  127
if predictor < -127: predictor = -127
emit (predictor + 0x80)
```

Two details in that fragment carry more weight than their size suggests.

**The floor is `-127`, not `-128`.** The asymmetry is in the original and is not
a transcription slip. Because the clamp writes back into the predictor, a
"corrected" floor diverges not only on the clamped sample but on every sample
after it until the next reset.

**The emitted byte is therefore never `0x00`.** A dictionary arm can emit `0x01`
through `0xFF` and nothing else. Literal blocks are exempt: kind 5 copies stored
bytes verbatim and can emit any value.

**The predictor persists across blocks.** Kinds 0 and 5 reset or reseed it;
kinds 1 through 4 carry it forward. A decoder that restarts the predictor at
each block produces a signal that drifts away from the original within the first
few blocks.

### Rate expansion

After the kind arm, mode 1 doubles the produced region and mode 2 quadruples it:

```text
mode 1:  out[2i]   = in[i]
         out[2i+1] = (in[i] + in[i+1]) >> 1

mode 2:  mid       = (in[i] + in[i+1]) >> 1
         out[4i]   = in[i]
         out[4i+1] = (mid + in[i]) >> 1
         out[4i+2] = mid
         out[4i+3] = (mid + in[i+1]) >> 1
```

Both read `in[i+1]` for the final `i`, which is one element past the region the
kind arm just produced. That read is a hazard, not a format rule; see the
divergence table.

### Every block emits a whole unit

The block always copies **`block_unit` bytes out, not `n`**. A mode 1 block
produces 64 samples, expands them to 128, and copies 128. A mode 3 block would
produce `block_unit >> 3` samples, get no expansion at all, and still copy
`block_unit` bytes — the tail being whatever the buffer already held. Output
length is a function of the block count alone:

```text
output_bytes = block_count * block_unit
```

## Whole-group framing validation

Every one of the 679 `SFLX` payloads was walked block by block under the grammar
above. The results below are reproduced by
`mercs-tool snds-corpus-info MW2.PRJ` and are for the whole class, not a sample.

| Observation | Result |
| --- | ---: |
| Payloads walking to exactly zero residual bytes | **679 of 679** |
| Blocks framed | **145,381** |
| Blocks the headers declare | 144,794 |
| Block unit equal to 128 | 679 of 679 |
| `+0x04` equal to `content_size - 4` | 679 of 679 |
| Blocks with a nonzero reserved field | **0** |
| Blocks with an unimplemented kind | **0** |
| Blocks at rate mode 3 | **0** |

Kind histogram over all 145,381 framed blocks. **Complete**, every kind listed:

| Kind | Blocks |
| --- | ---: |
| 0, silence | 30,145 |
| 1, repeat | 216 |
| 2, one bit | 1,161 |
| 3, two bits | 5,788 |
| 4, four bits | 15,370 |
| 5, literal | 92,701 |

Rate mode histogram, **complete**:

| Mode | Blocks |
| --- | ---: |
| 0, no expansion | 142,786 |
| 1, doubled | 1,829 |
| 2, quadrupled | 766 |
| 3, no expansion arm | 0 |

Two conclusions follow. The grammar is exact — a wrong body cost anywhere would
desynchronise a walk and leave residue in some payload, and none does. And the
format is dominated by literal blocks: nearly two thirds of all blocks store
uncompressed bytes, and 97 percent of blocks use no rate reduction at all.

The declared block counts total 18,533,632 output bytes, about 28 minutes at the
default 11,025 Hz playback rate.

## The trailing block

The payload does not always hold exactly `block_count` blocks.

| Shape | Resources |
| --- | ---: |
| exactly `block_count` blocks | **92** |
| `block_count + 1` blocks | **587** |
| more than one extra block | 0 |
| a partial block left over | 0 |

The extra block is **never decoded**. The streaming loop consumes exactly
`block_count` blocks and stops, so up to 128 samples at the end of 587 resources
are present in the archive and unreachable at run time.

The obvious reading — that the extra block is a terminator sentinel — does not
survive its own contents:

| Trailing block kind | Resources |
| --- | ---: |
| 0, silence | 359 |
| 1, repeat | 1 |
| 2, one bit | 4 |
| 3, two bits | 1 |
| 4, four bits | 15 |
| 5, literal | 207 |

**227 of the 587 trailing blocks carry coded waveform data** (kinds 2 through 5)
rather than silence or a repeat. A sentinel would not be authored as a literal
block 207 times. The supported reading is that the authoring tool wrote a
partial final block and rounded the count down, so playback is truncated by
under one block. Confidence for that interpretation is `probable`; the counts
themselves are `confirmed`.

A reimplementation should default to the legacy behaviour and decode exactly
`block_count` blocks. Decoding the trailing block is a legitimate Enhanced
choice — it recovers up to 11.6 ms of authored audio — but it is a divergence
and must be selected explicitly, not silently.

## The `RIFF` class

The 36 `RIFF` resources are ordinary `WAVE` files. The format census below is
**complete** for the class.

| Format tag | Channels | Rate | Bits | Resources |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 11,025 | 8 | 30 |
| 1 | 1 | 22,050 | 8 | 3 |
| 1 | 1 | 22,050 | 16 | 1 |
| 1 | 1 | 44,100 | 8 | 1 |
| 1 | 2 | 11,025 | 8 | 1 |

Every resource declares PCM, has **exactly one** `data` chunk, and satisfies
`RIFF size + 8 == bounded content size` in 36 of 36 cases. Their `data` chunks
total 3,408,281 bytes, and the single 22,050 Hz 16-bit resource is the largest
in the whole group at 2,071,040 payload bytes.

Note that five of the 36 are not in the playback format the simulation device is
opened with. Whatever consumes them either resamples or is not the simulation's
effects path; see
the audio middleware interface.

**A one-shot names this class too** (2026-09-05). The crash a toppling Mech
makes, `0x100071C8(x, y, z, 0xEE, 0)` in the fall's down arm, names resource
238 — one of the 36, an 8-bit mono wave — so the class is not the ambient
emitter's alone, and the one-shot path must reach a `WAVE` image by some route
the streaming loop specified here does not describe. That route is not read.
The client plays a `RIFF` one-shot as plain samples at the file's own rate
through the same double buffer (`mercs_audio::PcmBlocks`), labelled as host
work; the 34 weapon sounds and the ammunition explosion's `0xCD` are `SFLX`,
checked by `mercs-audio/tests/integration/archive_stream.rs`.

## Deliberate divergences

`mercs_formats::snds` keeps the legacy grammar and the legacy arithmetic exactly.
It differs in four places, each chosen so that malformed or adversarial input
cannot produce an out-of-range read or a nondeterministic result.

| Case | Legacy behaviour | This reader |
| --- | --- | --- |
| final group of a mode 1 or mode 2 expansion | reads `in[n]`, one element past the region just produced, so the last interpolated sample depends on a stale byte | repeats the final sample, making the last pair or quad self-consistent |
| block buffer before the first block that fills it | never initialised; a leading kind 1 block copies out whatever the allocation held | seeded with `0x80`, so a leading repeat block emits silence deterministically |
| `block_unit` of zero | divides by it | rejected at header validation |
| a block body running past the payload | not possible on shipped data; unguarded in the original | framing stops and the remaining bytes are reported as residue; a decode that needs the block fails |

The first row is the only one that can change a sample value on well-formed
input, and only in the last two or four samples of a mode 1 or mode 2 block —
2,595 blocks out of 145,381. It is recorded here rather than reproduced because
reproducing it would mean deliberately reading uninitialised memory.

Kind 1 is implemented as "emit the previous block's bytes verbatim". The legacy
arm is literally empty and relies on the buffer's contents surviving, so this
reader also skips the rate expansion for a kind 1 block rather than re-running it
over a buffer the block did not fill. Confidence: `probable`. All 216 shipped
kind 1 blocks would have to be examined against a traced run to raise it.

## Reimplementation

`mercs_formats::snds` provides:

- `parse`, discriminating the two classes on the signature;
- a validated `SflxHeader` that rejects a zero block unit and reports whether the
  dead size field agrees with the content length;
- `SflxBlockIter`, which frames every block — kind, rate mode, reserved bits,
  source length, output length — **without decoding a sample**, so the corpus can
  be validated without producing audio;
- `SflxStream::walk`, the whole-payload summary the corpus tool reports;
- `decode_into`, which writes unsigned 8-bit mono into a caller-owned buffer
  under an explicit `Strict` or `Lenient` mode and returns residual bytes and the
  trailing block's kind;
- a `RiffSample` reader that returns the format descriptor and the **offset and
  length** of the sample payload, never the payload itself.

There is **no writer and no playback path**, and there will not be one in this
crate. Tests are synthetic fixtures written from this specification; none of them
opens an original file, and none contains original audio.

## Open items

- The rate mode is a property of the block, not of the resource, so a single
  stream can change its effective sample rate mid-playback. Nothing traced so
  far indicates whether the authoring tool used that per-block or per-resource.
- Kind 1's interaction with a nonzero rate mode is untested against a traced run.
- Which `RIFF` resources reach a consumer. This item is **narrowed**: a
  `RIFF`-capable consumer is now identified — the looping ambient emitter reached
  from `TSK\0` kind 4 chunks, which hands the resource image to the middleware's
  file-image entry point instead of the `SFLX` streaming path. It statically
  reaches **6 of the 36** `RIFF` resources, one of which is also the resource
  named by four `ASND` chunks. **30 remain unreached** by any traced static
  source, and it is not established whether any of the five resources outside the
  device's playback format is among the six. See
  [BWD audio selection records](bwd-audio-records.md).
- No shipped resource exercises kinds 6 through 15, rate mode 3, a nonzero
  reserved field, or a block unit other than 128. Those paths are described from
  the code, not from data.

## Related specifications

- [PRJ resource archive](prj.md)
- [BWD audio selection records](bwd-audio-records.md)
- [MUS and XMID music resources](mus-and-xmid.md)
- Audio middleware interface
