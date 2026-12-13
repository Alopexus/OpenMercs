//! Archive `SNDS` audio resources.
//!
//! The group holds two structurally unrelated container classes, discriminated
//! by the first four bytes of the resource content. `SFLX` is an in-house
//! streaming container carrying a block-coded unsigned 8-bit waveform. `RIFF`
//! is the standard Microsoft container, stored verbatim. Nothing else appears
//! in the group.
//!
//! This module frames and decodes the `SFLX` block grammar and reads the `RIFF`
//! framing and format descriptor. It has **no writer and no playback path**: it
//! produces sample bytes only into a caller-owned buffer, and the `RIFF` reader
//! retains the offset and length of the sample payload rather than the payload
//! itself. See `docs/formats/snds.md`.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Signature of the in-house streaming container class.
pub const SFLX_SIGNATURE: [u8; 4] = *b"SFLX";

/// Signature of the standard Microsoft container class.
pub const RIFF_SIGNATURE: [u8; 4] = *b"RIFF";

/// Bytes the `SFLX` header occupies before the first block control byte.
pub const SFLX_HEADER_LEN: usize = 14;

/// Bytes a `RIFF` resource needs before its first chunk header.
pub const RIFF_HEADER_LEN: usize = 12;

/// Smallest `fmt ` chunk body this reader accepts.
pub const RIFF_FORMAT_BODY_LEN: usize = 16;

/// Unsigned 8-bit silence, and the byte the predictor's zero point encodes.
pub const SILENCE_BYTE: u8 = 0x80;

/// Bias added to the signed predictor to produce the stored sample byte.
pub const PREDICTOR_BIAS: i32 = 128;

/// Upper predictor bound.
pub const PREDICTOR_CEILING: i32 = 127;

/// Lower predictor bound.
///
/// Note the asymmetry: the floor is `-127`, not `-128`. A reimplementation that
/// "corrects" it to the natural two's-complement minimum diverges on every
/// sample that reaches the bottom of the range.
pub const PREDICTOR_FLOOR: i32 = -127;

/// Output bytes per block in every shipped `SFLX` resource.
pub const SHIPPED_BLOCK_UNIT: u16 = 128;

/// Highest block kind the legacy decoder implements. Kinds 6 through 15 make it
/// return failure.
pub const MAX_BLOCK_KIND: u8 = 5;

/// Block kind: fill with silence and reset the predictor.
pub const KIND_SILENCE: u8 = 0;
/// Block kind: reuse the previous block's bytes.
pub const KIND_REPEAT: u8 = 1;
/// Block kind: two-entry dictionary, one bit per sample.
pub const KIND_ONE_BIT: u8 = 2;
/// Block kind: four-entry dictionary, two bits per sample.
pub const KIND_TWO_BIT: u8 = 3;
/// Block kind: sixteen-entry dictionary, four bits per sample.
pub const KIND_FOUR_BIT: u8 = 4;
/// Block kind: literal sample bytes.
pub const KIND_LITERAL: u8 = 5;

/// One of the two container classes in the `SNDS` group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SndsResource<'a> {
    Sflx(SflxStream<'a>),
    Riff(RiffSample),
}

/// Discriminates a `SNDS` resource on its first four bytes and validates its
/// framing.
///
/// The two classes share no header field. The legacy loader compares four bytes
/// against `SFLX` and this reader applies the same test before falling back to
/// the `RIFF` reader; a resource matching neither signature is rejected rather
/// than guessed at.
pub fn parse(bytes: &[u8]) -> Result<SndsResource<'_>, SndsError> {
    let signature: [u8; 4] = bytes
        .get(..4)
        .and_then(|prefix| <[u8; 4]>::try_from(prefix).ok())
        .ok_or(SndsError::TruncatedSignature {
            actual: bytes.len(),
        })?;
    match signature {
        SFLX_SIGNATURE => Ok(SndsResource::Sflx(parse_sflx(bytes)?)),
        RIFF_SIGNATURE => Ok(SndsResource::Riff(parse_riff(bytes)?)),
        _ => Err(SndsError::UnknownSignature { signature }),
    }
}

/// The fourteen-byte `SFLX` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SflxHeader {
    /// Field at `+0x04`. The legacy loader never reads it; it is retained so a
    /// scan can report whether it agrees with the archived content length.
    pub declared_size: u32,
    /// Field at `+0x08`. The number of blocks the streaming loop decodes.
    pub block_count: u32,
    /// Field at `+0x0C`, zero-extended from `u16`. Output bytes per block.
    pub block_unit: u16,
}

impl SflxHeader {
    /// Whether [`Self::declared_size`] agrees with the archived content length.
    ///
    /// The relationship is `declared_size + 4 == content_len`, which holds in
    /// every shipped resource. It is reported, never enforced: the field is
    /// dead on the legacy load path, so a disagreement is a data observation
    /// and not a framing failure.
    pub fn matches_content_len(&self, content_len: usize) -> bool {
        u64::from(self.declared_size) + 4 == content_len as u64
    }
}

/// A framed `SFLX` resource: its header and the payload that follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SflxStream<'a> {
    header: SflxHeader,
    payload: &'a [u8],
    content_len: usize,
}

/// An incremental `SFLX` decoder: one block per call, predictor carried.
///
/// Built by [`SflxStream::decoder`]. It exists so a playback path can pull a
/// block at a time without losing the predictor between pulls — the property
/// the container makes load-bearing and the one an obvious implementation
/// loses.
#[derive(Debug, Clone)]
pub struct SflxBlockDecoder<'a> {
    stream: SflxStream<'a>,
    planned: usize,
    unit: usize,
    index: usize,
    offset: usize,
    scratch: Vec<u8>,
    predictor: i32,
}

impl SflxBlockDecoder<'_> {
    /// Bytes one block emits, whatever its rate mode.
    #[must_use]
    pub fn block_unit(&self) -> usize {
        self.unit
    }

    /// Blocks not yet decoded.
    #[must_use]
    pub fn blocks_remaining(&self) -> usize {
        self.planned.saturating_sub(self.index)
    }

    /// Decode the next block into `out`, which must be exactly
    /// [`Self::block_unit`] bytes.
    ///
    /// Returns `Ok(false)` once the planned blocks are exhausted. The predictor
    /// persists across calls; kinds 0 and 5 reset it, kinds 1 through 4 carry it
    /// forward, exactly as the whole-payload path does.
    pub fn next_block(&mut self, out: &mut [u8]) -> Result<bool, SndsError> {
        if self.index >= self.planned {
            return Ok(false);
        }
        if out.len() != self.unit {
            return Err(SndsError::OutputTooSmall {
                needed: self.unit,
                actual: out.len(),
            });
        }
        let block = frame_block(
            self.stream.payload,
            self.stream.header.block_unit,
            self.offset,
            self.index,
        )?
        .ok_or(SndsError::MissingBlocks {
            declared: self.stream.header.block_count,
            present: self.index,
        })?;
        self.stream
            .decode_block(&block, &mut self.scratch, &mut self.predictor)?;
        out.copy_from_slice(&self.scratch);
        self.offset += block.source_len;
        self.index += 1;
        Ok(true)
    }
}

/// One framed block, described without decoding any sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SflxBlock {
    /// Zero-based position in the payload's block sequence.
    pub index: usize,
    /// Control byte bits 0 through 3.
    pub kind: u8,
    /// Control byte bits 6 and 7.
    pub rate_mode: u8,
    /// Control byte bits 4 and 5. Zero in every shipped block.
    pub reserved_bits: u8,
    /// Samples the kind arm produces before rate expansion,
    /// `block_unit >> rate_mode`.
    pub sample_count: usize,
    /// Offset of the control byte from the start of the payload.
    pub payload_offset: usize,
    /// Bytes the block occupies in the payload, including its control byte.
    pub source_len: usize,
    /// Bytes the block contributes to the output. Always `block_unit`,
    /// independent of the rate mode.
    pub output_len: usize,
}

/// Frames every block in a payload without decoding samples.
///
/// The iterator fuses after it yields an error, so a caller can drain it
/// without looping on a stuck offset.
#[derive(Debug, Clone)]
pub struct SflxBlockIter<'a> {
    payload: &'a [u8],
    block_unit: u16,
    offset: usize,
    index: usize,
    stopped: bool,
}

impl SflxBlockIter<'_> {
    /// Payload bytes the iterator has not yet framed.
    pub fn residual_bytes(&self) -> usize {
        self.payload.len().saturating_sub(self.offset)
    }

    /// Payload offset immediately after the last framed block.
    pub fn offset(&self) -> usize {
        self.offset
    }
}

impl Iterator for SflxBlockIter<'_> {
    type Item = Result<SflxBlock, SndsError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.stopped {
            return None;
        }
        match frame_block(self.payload, self.block_unit, self.offset, self.index) {
            Ok(None) => {
                self.stopped = true;
                None
            }
            Ok(Some(block)) => {
                self.offset += block.source_len;
                self.index += 1;
                Some(Ok(block))
            }
            Err(error) => {
                self.stopped = true;
                Some(Err(error))
            }
        }
    }
}

/// How many blocks a decode consumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SflxDecodeMode {
    /// Decode exactly `block_count` blocks, which is what the legacy streaming
    /// loop does. Any trailing block is left undecoded and reported as residue.
    Strict,
    /// Also decode one well-formed trailing block when the payload holds
    /// exactly one beyond the declared count.
    Lenient,
}

/// Result of a completed decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SflxDecodeReport {
    pub blocks_decoded: usize,
    pub samples_written: usize,
    /// Payload bytes after the last decoded block.
    pub residual_bytes: usize,
    /// Kind of the block at index `block_count`, when the payload holds exactly
    /// one well-formed block there.
    pub trailing_block_kind: Option<u8>,
    pub trailing_block_decoded: bool,
}

/// Whole-payload framing statistics, produced without decoding samples.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SflxWalk {
    pub declared_blocks: u32,
    /// Complete blocks the payload actually holds.
    pub blocks_framed: usize,
    /// `blocks_framed` beyond `declared_blocks`.
    pub blocks_beyond_declared: usize,
    /// One entry per implemented kind, indexed by kind.
    pub kind_counts: [usize; 6],
    /// One entry per rate mode, indexed by mode, including the unobserved mode 3.
    pub rate_mode_counts: [usize; 4],
    /// Blocks whose control-byte bits 4 and 5 are not both zero.
    pub blocks_with_reserved_bits: usize,
    /// Kind of the block at index `block_count`, when one is framed there.
    pub trailing_block_kind: Option<u8>,
    /// Payload bytes the walk could not frame as a complete block.
    pub residual_bytes: usize,
    /// Output bytes the declared block count would produce.
    pub declared_output_len: usize,
}

impl<'a> SflxStream<'a> {
    pub fn header(&self) -> SflxHeader {
        self.header
    }

    /// The payload, beginning at the first block control byte.
    pub fn payload(&self) -> &'a [u8] {
        self.payload
    }

    /// Bounded content length of the whole resource, header included.
    pub fn content_len(&self) -> usize {
        self.content_len
    }

    /// Frames every block the payload holds, decoding nothing.
    pub fn blocks(&self) -> SflxBlockIter<'a> {
        SflxBlockIter {
            payload: self.payload,
            block_unit: self.header.block_unit,
            offset: 0,
            index: 0,
            stopped: false,
        }
    }

    /// Frames the whole payload and summarises it.
    ///
    /// A payload tail too short to complete a block ends the walk and is
    /// reported as `residual_bytes`; the legacy loader never reads past the
    /// declared block count, so a short tail is data to characterise rather
    /// than a framing failure. An unimplemented kind is a grammar violation and
    /// is returned as an error.
    pub fn walk(&self) -> Result<SflxWalk, SndsError> {
        let mut walk = SflxWalk {
            declared_blocks: self.header.block_count,
            blocks_framed: 0,
            blocks_beyond_declared: 0,
            kind_counts: [0; 6],
            rate_mode_counts: [0; 4],
            blocks_with_reserved_bits: 0,
            trailing_block_kind: None,
            residual_bytes: self.payload.len(),
            declared_output_len: self.declared_output_len()?,
        };
        let declared =
            usize::try_from(self.header.block_count).map_err(|_| SndsError::SizeOverflow)?;

        let mut blocks = self.blocks();
        loop {
            match blocks.next() {
                None => break,
                Some(Ok(block)) => {
                    walk.blocks_framed += 1;
                    if let Some(count) = walk.kind_counts.get_mut(usize::from(block.kind)) {
                        *count += 1;
                    }
                    if let Some(count) = walk.rate_mode_counts.get_mut(usize::from(block.rate_mode))
                    {
                        *count += 1;
                    }
                    if block.reserved_bits != 0 {
                        walk.blocks_with_reserved_bits += 1;
                    }
                    if block.index == declared {
                        walk.trailing_block_kind = Some(block.kind);
                    }
                }
                Some(Err(SndsError::BlockBodyOutOfBounds { .. })) => break,
                Some(Err(error)) => return Err(error),
            }
        }

        walk.blocks_beyond_declared = walk.blocks_framed.saturating_sub(declared);
        walk.residual_bytes = blocks.residual_bytes();
        Ok(walk)
    }

    /// The block at index `block_count`, when the payload holds exactly one
    /// well-formed block that consumes the whole tail.
    ///
    /// A tail of two or more blocks, or one that does not frame cleanly, yields
    /// `None`; those shapes have no shipped example and are not guessed at.
    pub fn trailing_block(&self) -> Result<Option<SflxBlock>, SndsError> {
        let offset = self.offset_after_declared_blocks()?;
        let Some(block) = frame_block(
            self.payload,
            self.header.block_unit,
            offset,
            self.declared_block_count()?,
        )
        .or_else(|error| match error {
            SndsError::BlockBodyOutOfBounds { .. } => Ok(None),
            other => Err(other),
        })?
        else {
            return Ok(None);
        };
        if offset + block.source_len == self.payload.len() {
            Ok(Some(block))
        } else {
            Ok(None)
        }
    }

    /// Blocks a decode in `mode` would consume.
    pub fn decodable_blocks(&self, mode: SflxDecodeMode) -> Result<usize, SndsError> {
        let declared = self.declared_block_count()?;
        match mode {
            SflxDecodeMode::Strict => Ok(declared),
            SflxDecodeMode::Lenient => {
                let extra = usize::from(self.trailing_block()?.is_some());
                declared.checked_add(extra).ok_or(SndsError::SizeOverflow)
            }
        }
    }

    /// Output bytes a decode in `mode` produces.
    pub fn output_len(&self, mode: SflxDecodeMode) -> Result<usize, SndsError> {
        self.decodable_blocks(mode)?
            .checked_mul(usize::from(self.header.block_unit))
            .ok_or(SndsError::SizeOverflow)
    }

    /// Decodes into `output`, producing unsigned 8-bit mono samples.
    ///
    /// `output` must be at least [`Self::output_len`] bytes. Samples are written
    /// into its prefix and the rest is left untouched.
    ///
    /// The predictor persists across blocks. Kinds 0 and 5 reset it, kinds 1
    /// through 4 carry it forward, and every block emits exactly `block_unit`
    /// bytes whatever its rate mode.
    pub fn decode_into(
        &self,
        output: &mut [u8],
        mode: SflxDecodeMode,
    ) -> Result<SflxDecodeReport, SndsError> {
        let trailing = self.trailing_block()?;
        let planned = self.decodable_blocks(mode)?;
        let unit = usize::from(self.header.block_unit);
        let needed = planned.checked_mul(unit).ok_or(SndsError::SizeOverflow)?;
        if output.len() < needed {
            return Err(SndsError::OutputTooSmall {
                needed,
                actual: output.len(),
            });
        }

        // The legacy decoder copies `block_unit` bytes out of a scratch buffer
        // it does not always fill, and it never initialises that buffer. This
        // reader seeds it with silence so that the copy-out is well defined for
        // every input; see the divergence table in the specification.
        let mut scratch = vec![SILENCE_BYTE; unit];
        let mut predictor: i32 = 0;
        let mut offset = 0_usize;
        let mut written = 0_usize;

        for index in 0..planned {
            let block = frame_block(self.payload, self.header.block_unit, offset, index)?.ok_or(
                SndsError::MissingBlocks {
                    declared: self.header.block_count,
                    present: index,
                },
            )?;
            self.decode_block(&block, &mut scratch, &mut predictor)?;
            let end = written.checked_add(unit).ok_or(SndsError::SizeOverflow)?;
            let available = output.len();
            let target = output
                .get_mut(written..end)
                .ok_or(SndsError::OutputTooSmall {
                    needed,
                    actual: available,
                })?;
            target.copy_from_slice(&scratch);
            written = end;
            offset += block.source_len;
        }

        Ok(SflxDecodeReport {
            blocks_decoded: planned,
            samples_written: written,
            residual_bytes: self.payload.len().saturating_sub(offset),
            trailing_block_kind: trailing.map(|block| block.kind),
            trailing_block_decoded: matches!(mode, SflxDecodeMode::Lenient) && trailing.is_some(),
        })
    }

    /// An incremental decoder that emits one block at a time.
    ///
    /// [`Self::decode_into`] decodes a whole resource into a caller-owned
    /// buffer, which is the right shape for a corpus walk and the wrong shape
    /// for playback: a voice is fed **one block at a time**, and the predictor
    /// has to survive between them. Decoding per buffer from a fresh decoder
    /// puts a click at every buffer boundary, which is the fault this exists to
    /// make unrepresentable.
    ///
    /// The two are the same arithmetic — the block loop was lifted out of
    /// `decode_into` rather than written twice, and a test asserts the two
    /// agree sample for sample over the whole corpus of shipped kinds.
    pub fn decoder(&self, mode: SflxDecodeMode) -> Result<SflxBlockDecoder<'a>, SndsError> {
        Ok(SflxBlockDecoder {
            stream: self.clone(),
            planned: self.decodable_blocks(mode)?,
            unit: usize::from(self.header.block_unit),
            index: 0,
            offset: 0,
            // The legacy decoder never initialises its scratch buffer; this
            // reader seeds it with silence for the same reason `decode_into`
            // does, and the divergence is recorded in the specification.
            scratch: vec![SILENCE_BYTE; usize::from(self.header.block_unit)],
            predictor: 0,
        })
    }

    fn declared_block_count(&self) -> Result<usize, SndsError> {
        usize::try_from(self.header.block_count).map_err(|_| SndsError::SizeOverflow)
    }

    fn declared_output_len(&self) -> Result<usize, SndsError> {
        self.declared_block_count()?
            .checked_mul(usize::from(self.header.block_unit))
            .ok_or(SndsError::SizeOverflow)
    }

    fn offset_after_declared_blocks(&self) -> Result<usize, SndsError> {
        let declared = self.declared_block_count()?;
        let mut offset = 0_usize;
        for index in 0..declared {
            let block = frame_block(self.payload, self.header.block_unit, offset, index)?.ok_or(
                SndsError::MissingBlocks {
                    declared: self.header.block_count,
                    present: index,
                },
            )?;
            offset += block.source_len;
        }
        Ok(offset)
    }

    fn decode_block(
        &self,
        block: &SflxBlock,
        scratch: &mut [u8],
        predictor: &mut i32,
    ) -> Result<(), SndsError> {
        let body_start = block
            .payload_offset
            .checked_add(1)
            .ok_or(SndsError::SizeOverflow)?;
        let body_end = block
            .payload_offset
            .checked_add(block.source_len)
            .ok_or(SndsError::SizeOverflow)?;
        let body =
            self.payload
                .get(body_start..body_end)
                .ok_or(SndsError::BlockBodyOutOfBounds {
                    index: block.index,
                    needed: block.source_len,
                    available: self.payload.len().saturating_sub(block.payload_offset),
                })?;
        let samples = block.sample_count.min(scratch.len());

        match block.kind {
            KIND_SILENCE => {
                if let Some(region) = scratch.get_mut(..samples) {
                    region.fill(SILENCE_BYTE);
                }
                *predictor = 0;
            }
            // The scratch buffer keeps the previous block's contents, so this
            // block reproduces the previous block verbatim. The rate expansion
            // is not re-run over a buffer this block did not fill.
            KIND_REPEAT => return Ok(()),
            KIND_ONE_BIT | KIND_TWO_BIT | KIND_FOUR_BIT => {
                decode_dictionary_block(block.kind, body, samples, scratch, predictor);
            }
            KIND_LITERAL => {
                let literals = body.get(..samples).unwrap_or(body);
                if let Some(region) = scratch.get_mut(..literals.len()) {
                    region.copy_from_slice(literals);
                }
                if let Some(&last) = literals.last() {
                    *predictor = i32::from(last) - PREDICTOR_BIAS;
                }
            }
            kind => {
                return Err(SndsError::InvalidBlockKind {
                    index: block.index,
                    kind,
                });
            }
        }

        expand_rate(scratch, samples, block.rate_mode);
        Ok(())
    }
}

/// Decodes one dictionary-coded block into `scratch[..samples]`.
///
/// A stored dictionary byte `b` becomes the signed delta `(b << 1) - 0x80`,
/// which spans `-128` through `+382` and must be held wider than eight bits.
fn decode_dictionary_block(
    kind: u8,
    body: &[u8],
    samples: usize,
    scratch: &mut [u8],
    predictor: &mut i32,
) {
    let bits_per_code = match kind {
        KIND_ONE_BIT => 1_u32,
        KIND_TWO_BIT => 2,
        _ => 4,
    };
    let entry_count = 1_usize << bits_per_code;
    let codes_per_byte = 8 / bits_per_code;
    let mask = u8::try_from((1_u32 << bits_per_code) - 1).unwrap_or(u8::MAX);

    let mut deltas = [0_i32; 16];
    let dictionary = body.get(..entry_count).unwrap_or(body);
    for (delta, &stored) in deltas.iter_mut().zip(dictionary) {
        *delta = (i32::from(stored) << 1) - PREDICTOR_BIAS;
    }

    let packed = body.get(entry_count..).unwrap_or(&[]);
    let Some(region) = scratch.get_mut(..samples) else {
        return;
    };
    let mut sink = region.iter_mut();
    'packed: for &byte in packed {
        for slot in 0..codes_per_byte {
            let Some(sample) = sink.next() else {
                break 'packed;
            };
            let code = usize::from((byte >> (slot * bits_per_code)) & mask);
            let delta = deltas.get(code).copied().unwrap_or_default();
            // The legacy floor is -127, not -128, and the clamped value is what
            // the next sample accumulates onto.
            *predictor = (*predictor + delta).clamp(PREDICTOR_FLOOR, PREDICTOR_CEILING);
            *sample = (*predictor + PREDICTOR_BIAS) as u8;
        }
    }
}

/// Expands `scratch[..samples]` in place to `samples << rate_mode` bytes.
///
/// Mode 0 is a no-op. Mode 1 inserts one midpoint between neighbours, mode 2
/// inserts three. Mode 3 has no expansion arm in the legacy decoder and none
/// here; a mode 3 block therefore leaves everything past its `samples` prefix
/// holding the previous block's bytes, which is what the legacy `block_unit`
/// copy-out does.
///
/// The final group has no successor. The legacy code reads one element past the
/// region it just produced; this reader repeats the last sample instead. See
/// the divergence table in the specification.
fn expand_rate(scratch: &mut [u8], samples: usize, rate_mode: u8) {
    if samples == 0 || rate_mode == 0 || rate_mode > 2 {
        return;
    }
    let factor = 1_usize << rate_mode;
    if scratch.len() < samples * factor {
        return;
    }

    for index in (0..samples).rev() {
        let first = u16::from(scratch[index]);
        let second = u16::from(scratch[(index + 1).min(samples - 1)]);
        let base = index * factor;
        if rate_mode == 1 {
            scratch[base] = first as u8;
            scratch[base + 1] = ((first + second) >> 1) as u8;
        } else {
            let middle = (first + second) >> 1;
            scratch[base] = first as u8;
            scratch[base + 1] = ((middle + first) >> 1) as u8;
            scratch[base + 2] = middle as u8;
            scratch[base + 3] = ((middle + second) >> 1) as u8;
        }
    }
}

/// Frames one block at `offset`, or `Ok(None)` when the payload is exhausted.
fn frame_block(
    payload: &[u8],
    block_unit: u16,
    offset: usize,
    index: usize,
) -> Result<Option<SflxBlock>, SndsError> {
    let Some(&control) = payload.get(offset) else {
        return Ok(None);
    };
    let kind = control & 0x0F;
    let reserved_bits = (control >> 4) & 0x03;
    let rate_mode = control >> 6;
    let sample_count = usize::from(block_unit) >> rate_mode;

    let body_len = match kind {
        KIND_SILENCE | KIND_REPEAT => 0,
        KIND_ONE_BIT => 2 + sample_count.div_ceil(8),
        KIND_TWO_BIT => 4 + sample_count.div_ceil(4),
        KIND_FOUR_BIT => 16 + sample_count.div_ceil(2),
        KIND_LITERAL => sample_count,
        kind => return Err(SndsError::InvalidBlockKind { index, kind }),
    };

    let source_len = body_len.checked_add(1).ok_or(SndsError::SizeOverflow)?;
    let end = offset
        .checked_add(source_len)
        .ok_or(SndsError::SizeOverflow)?;
    if end > payload.len() {
        return Err(SndsError::BlockBodyOutOfBounds {
            index,
            needed: source_len,
            available: payload.len().saturating_sub(offset),
        });
    }

    Ok(Some(SflxBlock {
        index,
        kind,
        rate_mode,
        reserved_bits,
        sample_count,
        payload_offset: offset,
        source_len,
        output_len: usize::from(block_unit),
    }))
}

fn parse_sflx(bytes: &[u8]) -> Result<SflxStream<'_>, SndsError> {
    if bytes.len() < SFLX_HEADER_LEN {
        return Err(SndsError::TruncatedSflxHeader {
            needed: SFLX_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let block_unit = read_u16(bytes, 12);
    if block_unit == 0 {
        // The legacy loader divides by this field. A zero would fault there and
        // would leave every block with no output here.
        return Err(SndsError::ZeroBlockUnit);
    }
    Ok(SflxStream {
        header: SflxHeader {
            declared_size: read_u32(bytes, 4),
            block_count: read_u32(bytes, 8),
            block_unit,
        },
        payload: bytes.get(SFLX_HEADER_LEN..).unwrap_or(&[]),
        content_len: bytes.len(),
    })
}

/// A `RIFF`/`WAVE` resource's framing and format descriptor.
///
/// The sample payload is described by offset and length only. This reader never
/// retains, copies, or decodes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RiffSample {
    /// The `RIFF` size field. `declared_size + 8` bounds the resource.
    pub declared_size: u32,
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub byte_rate: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    /// Offset of the first `data` chunk body from the start of the content.
    pub data_offset: usize,
    pub data_len: usize,
    /// Number of `data` chunks present. Exactly one in every shipped resource.
    pub data_chunk_count: usize,
    pub content_len: usize,
    /// Content bytes past `declared_size + 8`.
    pub trailing_bytes: usize,
}

fn parse_riff(bytes: &[u8]) -> Result<RiffSample, SndsError> {
    if bytes.len() < RIFF_HEADER_LEN {
        return Err(SndsError::TruncatedRiffHeader {
            needed: RIFF_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let declared_size = read_u32(bytes, 4);
    let bounded_end = usize::try_from(u64::from(declared_size) + 8)
        .ok()
        .filter(|end| *end <= bytes.len())
        .ok_or(SndsError::RiffSizeOutOfBounds {
            declared: declared_size,
            actual: bytes.len(),
        })?;
    if bytes.get(8..12) != Some(b"WAVE") {
        return Err(SndsError::UnsupportedRiffForm);
    }

    let mut format: Option<(u16, u16, u32, u32, u16, u16)> = None;
    let mut data: Option<(usize, usize)> = None;
    let mut data_chunk_count = 0_usize;
    let mut offset = RIFF_HEADER_LEN;

    while offset < bounded_end {
        let header_end = offset.checked_add(8).ok_or(SndsError::SizeOverflow)?;
        if header_end > bounded_end {
            return Err(SndsError::MalformedRiffChunk { offset });
        }
        let tag = bytes.get(offset..offset + 4).unwrap_or(&[]);
        let size =
            usize::try_from(read_u32(bytes, offset + 4)).map_err(|_| SndsError::SizeOverflow)?;
        let body_end = header_end
            .checked_add(size)
            .ok_or(SndsError::SizeOverflow)?;
        if body_end > bounded_end {
            return Err(SndsError::MalformedRiffChunk { offset });
        }

        if tag == b"fmt " {
            if size < RIFF_FORMAT_BODY_LEN {
                return Err(SndsError::ShortRiffFormatChunk { actual: size });
            }
            if format.is_none() {
                format = Some((
                    read_u16(bytes, header_end),
                    read_u16(bytes, header_end + 2),
                    read_u32(bytes, header_end + 4),
                    read_u32(bytes, header_end + 8),
                    read_u16(bytes, header_end + 12),
                    read_u16(bytes, header_end + 14),
                ));
            }
        } else if tag == b"data" {
            data_chunk_count += 1;
            if data.is_none() {
                data = Some((header_end, size));
            }
        }

        offset = body_end
            .checked_add(size % 2)
            .ok_or(SndsError::SizeOverflow)?;
    }

    let (format_tag, channels, sample_rate, byte_rate, block_align, bits_per_sample) =
        format.ok_or(SndsError::MissingRiffChunk { tag: "fmt " })?;
    let (data_offset, data_len) = data.ok_or(SndsError::MissingRiffChunk { tag: "data" })?;

    Ok(RiffSample {
        declared_size,
        format_tag,
        channels,
        sample_rate,
        byte_rate,
        block_align,
        bits_per_sample,
        data_offset,
        data_len,
        data_chunk_count,
        content_len: bytes.len(),
        trailing_bytes: bytes.len() - bounded_end,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SndsError {
    TruncatedSignature {
        actual: usize,
    },
    UnknownSignature {
        signature: [u8; 4],
    },
    TruncatedSflxHeader {
        needed: usize,
        actual: usize,
    },
    ZeroBlockUnit,
    InvalidBlockKind {
        index: usize,
        kind: u8,
    },
    BlockBodyOutOfBounds {
        index: usize,
        needed: usize,
        available: usize,
    },
    MissingBlocks {
        declared: u32,
        present: usize,
    },
    OutputTooSmall {
        needed: usize,
        actual: usize,
    },
    SizeOverflow,
    TruncatedRiffHeader {
        needed: usize,
        actual: usize,
    },
    RiffSizeOutOfBounds {
        declared: u32,
        actual: usize,
    },
    UnsupportedRiffForm,
    MalformedRiffChunk {
        offset: usize,
    },
    ShortRiffFormatChunk {
        actual: usize,
    },
    MissingRiffChunk {
        tag: &'static str,
    },
}

impl Display for SndsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedSignature { actual } => write!(
                formatter,
                "SNDS resource has {actual} bytes, too few to carry a four-byte signature"
            ),
            Self::UnknownSignature { signature } => write!(
                formatter,
                "SNDS resource carries signature {}, which is neither SFLX nor RIFF",
                String::from_utf8_lossy(signature)
            ),
            Self::TruncatedSflxHeader { needed, actual } => write!(
                formatter,
                "SFLX header needs {needed} bytes, but the record has {actual}"
            ),
            Self::ZeroBlockUnit => {
                formatter.write_str("SFLX header declares a block unit of zero output bytes")
            }
            Self::InvalidBlockKind { index, kind } => write!(
                formatter,
                "SFLX block {index} declares kind {kind}, above the highest implemented kind {MAX_BLOCK_KIND}"
            ),
            Self::BlockBodyOutOfBounds {
                index,
                needed,
                available,
            } => write!(
                formatter,
                "SFLX block {index} needs {needed} bytes, but only {available} remain"
            ),
            Self::MissingBlocks { declared, present } => write!(
                formatter,
                "SFLX header declares {declared} blocks, but the payload holds {present}"
            ),
            Self::OutputTooSmall { needed, actual } => write!(
                formatter,
                "SFLX decode needs {needed} output bytes, but the buffer holds {actual}"
            ),
            Self::SizeOverflow => {
                formatter.write_str("SNDS size arithmetic does not fit the address space")
            }
            Self::TruncatedRiffHeader { needed, actual } => write!(
                formatter,
                "RIFF header needs {needed} bytes, but the record has {actual}"
            ),
            Self::RiffSizeOutOfBounds { declared, actual } => write!(
                formatter,
                "RIFF declares {declared} bytes, which exceeds the {actual}-byte record"
            ),
            Self::UnsupportedRiffForm => {
                formatter.write_str("RIFF resource does not declare the WAVE form type")
            }
            Self::MalformedRiffChunk { offset } => {
                write!(formatter, "RIFF chunk at offset {offset} exceeds the form")
            }
            Self::ShortRiffFormatChunk { actual } => write!(
                formatter,
                "RIFF fmt chunk carries {actual} bytes, fewer than the {RIFF_FORMAT_BODY_LEN} a PCM descriptor needs"
            ),
            Self::MissingRiffChunk { tag } => {
                write!(formatter, "RIFF WAVE resource has no {tag} chunk")
            }
        }
    }
}

impl Error for SndsError {}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    bytes
        .get(offset..offset + 2)
        .and_then(|field| <[u8; 2]>::try_from(field).ok())
        .map(u16::from_le_bytes)
        .unwrap_or_default()
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    bytes
        .get(offset..offset + 4)
        .and_then(|field| <[u8; 4]>::try_from(field).ok())
        .map(u32::from_le_bytes)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    /// Block unit used throughout the fixtures. Eight bytes keeps every
    /// expected sample sequence short enough to compute by hand; the shipped
    /// archive always uses 128.
    const UNIT: u16 = 8;

    fn control(kind: u8, rate_mode: u8) -> u8 {
        kind | (rate_mode << 6)
    }

    fn sflx(block_count: u32, block_unit: u16, payload: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::from(SFLX_SIGNATURE);
        let declared = (SFLX_HEADER_LEN + payload.len() - 4) as u32;
        bytes.extend_from_slice(&declared.to_le_bytes());
        bytes.extend_from_slice(&block_count.to_le_bytes());
        bytes.extend_from_slice(&block_unit.to_le_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    fn open_sflx(bytes: &[u8]) -> SflxStream<'_> {
        match parse(bytes).unwrap() {
            SndsResource::Sflx(stream) => stream,
            SndsResource::Riff(_) => panic!("fixture is an SFLX resource"),
        }
    }

    fn decode(bytes: &[u8], mode: SflxDecodeMode) -> (Vec<u8>, SflxDecodeReport) {
        let stream = open_sflx(bytes);
        let mut output = vec![0_u8; stream.output_len(mode).unwrap()];
        let report = stream.decode_into(&mut output, mode).unwrap();
        (output, report)
    }

    fn decode_strict(bytes: &[u8]) -> Vec<u8> {
        decode(bytes, SflxDecodeMode::Strict).0
    }

    /// Pull the whole stream one block at a time, as a playback path does.
    fn decode_blockwise(bytes: &[u8], mode: SflxDecodeMode) -> Vec<u8> {
        let stream = open_sflx(bytes);
        let mut decoder = stream.decoder(mode).unwrap();
        let unit = decoder.block_unit();
        let mut out = Vec::new();
        let mut block = vec![0_u8; unit];
        while decoder.next_block(&mut block).unwrap() {
            out.extend_from_slice(&block);
        }
        out
    }

    /// The incremental decoder and the whole-payload decoder agree exactly.
    ///
    /// This is the test that makes the streaming seam safe to build on. The two
    /// share the block loop, so what it really pins is that **the predictor
    /// carries across blocks the same way in both** — the one property a
    /// per-buffer decoder loses, and one that is audible as a click at every
    /// buffer boundary rather than as a single wrong sample.
    ///
    /// The fixture is deliberately multi-block and mixed: a four-bit block that
    /// leaves the predictor somewhere non-zero, a repeat, and a second four-bit
    /// block whose output depends on where the first two left it. A decoder that
    /// restarted between blocks would still agree on block one, so a
    /// single-block fixture would prove nothing.
    #[test]
    fn the_incremental_decoder_agrees_with_the_whole_payload_decoder() {
        let dictionary = even_dictionary();
        // Eight codes of 1 at two per byte, as the predictor-carry test uses.
        let ones = [0x11, 0x11, 0x11, 0x11];
        let mut payload = four_bit_block(0, &dictionary, &ones);
        payload.push(control(KIND_REPEAT, 0));
        payload.extend_from_slice(&four_bit_block(0, &dictionary, &ones));
        let bytes = sflx(3, UNIT, &payload);

        for mode in [SflxDecodeMode::Strict, SflxDecodeMode::Lenient] {
            let whole = decode(&bytes, mode).0;
            let blockwise = decode_blockwise(&bytes, mode);
            assert_eq!(
                blockwise.len(),
                3 * usize::from(UNIT),
                "three blocks of one unit each"
            );
            assert_eq!(
                &whole[..blockwise.len()],
                &blockwise[..],
                "{mode:?}: the incremental and whole-payload paths disagree"
            );
            // And the predictor really did carry: the third block continues from
            // +16 rather than restarting at the seed.
            let third: Vec<u8> = (9..=16_u8).map(|step| 128 + 2 * step).collect();
            assert_eq!(&blockwise[16..24], third.as_slice());
        }
    }

    /// A four-bit dictionary whose entry `i` carries the delta `2 * i`.
    fn even_dictionary() -> [u8; 16] {
        let mut dictionary = [0_u8; 16];
        for (index, entry) in dictionary.iter_mut().enumerate() {
            *entry = 0x40 + index as u8;
        }
        dictionary
    }

    fn four_bit_block(rate_mode: u8, dictionary: &[u8; 16], codes: &[u8]) -> Vec<u8> {
        let mut block = vec![control(KIND_FOUR_BIT, rate_mode)];
        block.extend_from_slice(dictionary);
        block.extend_from_slice(codes);
        block
    }

    fn literal_block(rate_mode: u8, literals: &[u8]) -> Vec<u8> {
        let mut block = vec![control(KIND_LITERAL, rate_mode)];
        block.extend_from_slice(literals);
        block
    }

    #[test]
    fn discriminates_the_two_container_classes_on_the_signature() {
        let sflx_bytes = sflx(1, UNIT, &literal_block(0, &[1, 2, 3, 4, 5, 6, 7, 8]));
        assert!(matches!(parse(&sflx_bytes).unwrap(), SndsResource::Sflx(_)));

        let riff_bytes = riff_fixture(1, 1, 11_025, 8, &[9; 4]);
        assert!(matches!(parse(&riff_bytes).unwrap(), SndsResource::Riff(_)));

        assert_eq!(
            parse(b"SFLZ\0\0\0\0"),
            Err(SndsError::UnknownSignature {
                signature: *b"SFLZ"
            })
        );
        assert_eq!(
            parse(b"SFL"),
            Err(SndsError::TruncatedSignature { actual: 3 })
        );
    }

    #[test]
    fn reads_the_header_and_reports_the_dead_size_field() {
        let bytes = sflx(1, UNIT, &literal_block(0, &[0; 8]));
        let stream = open_sflx(&bytes);
        let header = stream.header();
        assert_eq!(header.block_count, 1);
        assert_eq!(header.block_unit, 8);
        assert_eq!(header.declared_size, 19);
        assert!(header.matches_content_len(stream.content_len()));

        // The field is never read by the loader, so a disagreement is reported
        // rather than rejected.
        let mut altered = bytes.clone();
        altered[4..8].copy_from_slice(&99_u32.to_le_bytes());
        let stream = open_sflx(&altered);
        assert!(!stream.header().matches_content_len(stream.content_len()));
        assert_eq!(stream.walk().unwrap().blocks_framed, 1);
    }

    /// **Every malformed sound resource is refused by `parse` with its own
    /// error** (the tests' audit, 2026-12-08: 4 tests of one shape folded into
    /// a row each; the stream's own refusals stay apart). A row is the test it
    /// replaces, the error the parser gave (`None` when it gave none) and the
    /// error it must give.
    #[test]
    fn rejects_what_it_should() {
        let riff = riff_fixture(1, 1, 11_025, 8, &[1, 2, 3, 4]);
        let riff_with = |at: std::ops::Range<usize>, put: &[u8]| {
            let mut bytes = riff.clone();
            bytes[at].copy_from_slice(put);
            bytes
        };
        let rows: [(&str, Option<SndsError>, SndsError); 8] = [
            (
                "rejects_a_truncated_thirteen_byte_header",
                {
                    let mut bytes = sflx(0, UNIT, &[]);
                    bytes.truncate(13);
                    parse(&bytes).err()
                },
                SndsError::TruncatedSflxHeader {
                    needed: 14,
                    actual: 13,
                },
            ),
            (
                "rejects_a_zero_block_unit",
                parse(&sflx(1, 0, &[control(KIND_SILENCE, 0)])).err(),
                SndsError::ZeroBlockUnit,
            ),
            (
                // The data chunk's tag blanked; the fmt chunk still parses.
                "rejects_a_riff_resource_with_no_data_chunk",
                {
                    let data_tag = riff
                        .windows(4)
                        .position(|window| window == b"data")
                        .unwrap();
                    parse(&riff_with(data_tag..data_tag + 4, b"junk")).err()
                },
                SndsError::MissingRiffChunk { tag: "data" },
            ),
            (
                "rejects_malformed_riff_framing",
                parse(&riff_with(4..8, &0xFFFF_u32.to_le_bytes())).err(),
                SndsError::RiffSizeOutOfBounds {
                    declared: 0xFFFF,
                    actual: riff.len(),
                },
            ),
            (
                "rejects_malformed_riff_framing",
                parse(&riff_with(8..12, b"AVI ")).err(),
                SndsError::UnsupportedRiffForm,
            ),
            (
                "rejects_malformed_riff_framing",
                parse(&riff_with(16..20, &12_u32.to_le_bytes())).err(),
                SndsError::ShortRiffFormatChunk { actual: 12 },
            ),
            (
                "rejects_malformed_riff_framing",
                parse(&riff_with(16..20, &0xFFFF_u32.to_le_bytes())).err(),
                SndsError::MalformedRiffChunk { offset: 12 },
            ),
            (
                "rejects_malformed_riff_framing",
                parse(b"RIFF\0\0\0\0").err(),
                SndsError::TruncatedRiffHeader {
                    needed: 12,
                    actual: 8,
                },
            ),
        ];
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
    }

    #[test]
    fn rejects_every_unimplemented_block_kind() {
        for kind in 6..=15_u8 {
            let bytes = sflx(1, UNIT, &[control(kind, 0)]);
            let stream = open_sflx(&bytes);
            assert_eq!(
                stream.blocks().next(),
                Some(Err(SndsError::InvalidBlockKind { index: 0, kind })),
                "kind {kind}"
            );
            assert_eq!(
                stream.walk(),
                Err(SndsError::InvalidBlockKind { index: 0, kind })
            );
        }
    }

    #[test]
    fn stops_framing_when_a_block_body_runs_past_the_payload() {
        // A literal block at mode 0 needs eight body bytes; only three follow.
        let bytes = sflx(1, UNIT, &[control(KIND_LITERAL, 0), 1, 2, 3]);
        let stream = open_sflx(&bytes);
        assert_eq!(
            stream.blocks().next(),
            Some(Err(SndsError::BlockBodyOutOfBounds {
                index: 0,
                needed: 9,
                available: 4,
            }))
        );

        // The walk characterises the short tail instead of failing, because the
        // legacy loader never reads past its declared block count.
        let walk = stream.walk().unwrap();
        assert_eq!(walk.blocks_framed, 0);
        assert_eq!(walk.residual_bytes, 4);

        // A decode that needs the block cannot proceed.
        let mut output = vec![0_u8; 8];
        assert_eq!(
            stream.decode_into(&mut output, SflxDecodeMode::Strict),
            Err(SndsError::BlockBodyOutOfBounds {
                index: 0,
                needed: 9,
                available: 4,
            })
        );
    }

    #[test]
    fn frames_every_kind_at_every_rate_mode_without_decoding() {
        // Bytes each block occupies at rate modes 0, 1 and 2, control byte
        // included, with a unit of 8.
        let expected: [[usize; 3]; 6] = [
            [1, 1, 1],    // silence: control byte only
            [1, 1, 1],    // repeat: control byte only
            [4, 4, 4],    // 2 dictionary bytes plus one bit per sample
            [7, 6, 6],    // 4 dictionary bytes plus two bits per sample
            [21, 19, 18], // 16 dictionary bytes plus four bits per sample
            [9, 5, 3],    // literal bytes
        ];
        for (kind, costs) in expected.iter().enumerate() {
            for (rate_mode, &source_len) in costs.iter().enumerate() {
                let kind = kind as u8;
                let rate_mode = rate_mode as u8;
                let mut payload = vec![0_u8; source_len];
                payload[0] = control(kind, rate_mode);
                let bytes = sflx(1, UNIT, &payload);
                let block = open_sflx(&bytes).blocks().next().unwrap().unwrap();
                assert_eq!(block.kind, kind);
                assert_eq!(block.rate_mode, rate_mode);
                assert_eq!(block.reserved_bits, 0);
                assert_eq!(block.sample_count, usize::from(UNIT) >> rate_mode);
                assert_eq!(block.source_len, source_len, "kind {kind} mode {rate_mode}");
                // Every block yields a whole unit whatever its rate mode.
                assert_eq!(block.output_len, usize::from(UNIT));
            }
        }
    }

    fn the_reserved_control_bits_are_reported_verbatim() {
        for reserved in 1..=3_u8 {
            let bytes = sflx(1, UNIT, &[control(KIND_SILENCE, 0) | (reserved << 4)]);
            let walk = open_sflx(&bytes).walk().unwrap();
            assert_eq!(walk.blocks_with_reserved_bits, 1, "reserved {reserved}");
        }
    }

    fn a_silence_block_fills_the_unit_and_resets_the_predictor() {
        for rate_mode in 0..=2_u8 {
            let mut payload = four_bit_block(0, &even_dictionary(), &[0xFF, 0xFF, 0xFF, 0xFF]);
            payload.push(control(KIND_SILENCE, rate_mode));
            payload.extend_from_slice(&four_bit_block(0, &even_dictionary(), &[0x21, 0, 0, 0]));
            let bytes = sflx(3, UNIT, &payload);
            let output = decode_strict(&bytes);

            // Silence is a whole unit of 0x80 whatever the rate mode.
            assert_eq!(&output[8..16], &[SILENCE_BYTE; 8], "mode {rate_mode}");
            // The predictor restarts from zero: codes 1 then 2 give +2 then +4.
            assert_eq!(output[16], 130);
            assert_eq!(output[17], 134);
        }
    }

    fn a_repeat_block_reproduces_the_previous_block_and_carries_the_predictor() {
        let dictionary = even_dictionary();
        // Eight codes of 1, two per byte: deltas of +2 each.
        let ones = [0x11, 0x11, 0x11, 0x11];
        let mut payload = four_bit_block(0, &dictionary, &ones);
        payload.push(control(KIND_REPEAT, 0));
        payload.extend_from_slice(&four_bit_block(0, &dictionary, &ones));
        let bytes = sflx(3, UNIT, &payload);
        let output = decode_strict(&bytes);

        let first: Vec<u8> = (1..=8_u8).map(|step| 128 + 2 * step).collect();
        assert_eq!(&output[0..8], first.as_slice());
        // The repeat block emits the previous block verbatim.
        assert_eq!(&output[8..16], first.as_slice());
        // and leaves the predictor at +16, so the third block continues.
        let third: Vec<u8> = (9..=16_u8).map(|step| 128 + 2 * step).collect();
        assert_eq!(&output[16..24], third.as_slice());
    }

    fn a_leading_repeat_block_emits_silence_rather_than_an_uninitialised_buffer() {
        // The legacy scratch buffer is never initialised. This reader seeds it
        // with silence, which is a deliberate divergence.
        let bytes = sflx(1, UNIT, &[control(KIND_REPEAT, 0)]);
        assert_eq!(decode_strict(&bytes), vec![SILENCE_BYTE; 8]);
    }

    fn a_one_bit_block_walks_the_two_entry_dictionary() {
        // Entry 0 is +2 and entry 1 is -2. The code byte 0x0F selects entry 1
        // for the first four samples, LSB first.
        let payload = vec![control(KIND_ONE_BIT, 0), 0x41, 0x3F, 0x0F];
        let bytes = sflx(1, UNIT, &payload);
        assert_eq!(
            decode_strict(&bytes),
            vec![126, 124, 122, 120, 122, 124, 126, 128]
        );
    }

    fn a_two_bit_block_walks_the_four_entry_dictionary() {
        // Entries are 0, +2, -2 and +8. Codes 1, 2, 3, 0 pack LSB first into
        // 0x39; the second byte selects entry 0 four times.
        let payload = vec![control(KIND_TWO_BIT, 0), 0x40, 0x41, 0x3F, 0x44, 0x39, 0x00];
        let bytes = sflx(1, UNIT, &payload);
        assert_eq!(
            decode_strict(&bytes),
            vec![130, 128, 136, 136, 136, 136, 136, 136]
        );
    }

    fn a_four_bit_block_walks_the_sixteen_entry_dictionary() {
        // Entry i carries 2 * i. The first byte holds codes 1 then 2.
        let payload = four_bit_block(0, &even_dictionary(), &[0x21, 0x00, 0x00, 0x00]);
        let bytes = sflx(1, UNIT, &payload);
        assert_eq!(
            decode_strict(&bytes),
            vec![130, 134, 134, 134, 134, 134, 134, 134]
        );
    }

    fn the_predictor_clamps_to_a_floor_of_minus_127_and_never_emits_zero() {
        let mut dictionary = [0x40_u8; 16];
        dictionary[0] = 0x00; // delta -128
        dictionary[1] = 0xFF; // delta +382
        // Codes 1, 1, 0, 0, 0, 0, 0, 0.
        let payload = four_bit_block(0, &dictionary, &[0x11, 0x00, 0x00, 0x00]);
        let bytes = sflx(1, UNIT, &payload);
        let output = decode_strict(&bytes);

        // +382 twice saturates at the ceiling of +127.
        assert_eq!(output[0], (PREDICTOR_CEILING + PREDICTOR_BIAS) as u8);
        assert_eq!(output[1], (PREDICTOR_CEILING + PREDICTOR_BIAS) as u8);
        // -128 from +127 lands on -1, then the floor holds at -127, not -128.
        assert_eq!(output[2], 127);
        assert_eq!(output[3], (PREDICTOR_FLOOR + PREDICTOR_BIAS) as u8);
        assert_eq!(output[4], 1);
        assert!(
            output.iter().all(|sample| *sample != 0),
            "a dictionary arm can never emit 0x00, because the floor is -127"
        );
    }

    fn a_literal_block_copies_bytes_and_seeds_the_predictor_from_the_last_one() {
        let mut payload = literal_block(0, &[10, 20, 30, 40, 50, 60, 70, 200]);
        // Entry 0 of the next dictionary is a zero delta, so the second block
        // exposes the seeded predictor directly.
        payload.extend_from_slice(&four_bit_block(0, &[0x40; 16], &[0x00, 0x00, 0x00, 0x00]));
        let bytes = sflx(2, UNIT, &payload);
        let output = decode_strict(&bytes);

        assert_eq!(&output[0..8], &[10, 20, 30, 40, 50, 60, 70, 200]);
        // The seed is 200 - 128 = 72, and a zero delta preserves it.
        assert_eq!(&output[8..16], &[200; 8]);
    }

    fn rate_mode_one_inserts_one_midpoint_and_repeats_the_final_sample() {
        let payload = literal_block(1, &[100, 200, 40, 60]);
        let bytes = sflx(1, UNIT, &payload);
        // The last group has no successor. The legacy decoder reads one element
        // past the produced region; this reader repeats the final sample, so the
        // pair is 60, 60 rather than 60 and a stale byte.
        assert_eq!(
            decode_strict(&bytes),
            vec![100, 150, 200, 120, 40, 50, 60, 60]
        );
    }

    fn rate_mode_two_inserts_three_midpoints_and_repeats_the_final_sample() {
        let payload = literal_block(2, &[80, 120]);
        let bytes = sflx(1, UNIT, &payload);
        // Final group: a == b == 120, so the midpoint chain collapses to four
        // copies instead of reading past the region.
        assert_eq!(
            decode_strict(&bytes),
            vec![80, 90, 100, 110, 120, 120, 120, 120]
        );
    }

    fn a_silence_block_expands_to_silence_at_every_rate_mode() {
        for rate_mode in 0..=2_u8 {
            let bytes = sflx(1, UNIT, &[control(KIND_SILENCE, rate_mode)]);
            assert_eq!(
                decode_strict(&bytes),
                vec![SILENCE_BYTE; 8],
                "mode {rate_mode}"
            );
        }
    }

    fn dictionary_blocks_expand_at_every_rate_mode() {
        let dictionary = even_dictionary();
        // Mode 1 produces four samples of +2 each: 130, 132, 134, 136.
        let bytes = sflx(1, UNIT, &four_bit_block(1, &dictionary, &[0x11, 0x11]));
        assert_eq!(
            decode_strict(&bytes),
            vec![130, 131, 132, 133, 134, 135, 136, 136]
        );

        // Mode 2 produces two samples, 130 and 132.
        let bytes = sflx(1, UNIT, &four_bit_block(2, &dictionary, &[0x11]));
        assert_eq!(
            decode_strict(&bytes),
            vec![130, 130, 131, 131, 132, 132, 132, 132]
        );
    }

    fn the_walk_counts_kinds_and_rate_modes_without_decoding() {
        let mut payload = literal_block(0, &[1, 2, 3, 4, 5, 6, 7, 8]);
        payload.push(control(KIND_SILENCE, 1));
        payload.push(control(KIND_REPEAT, 2));
        payload.extend_from_slice(&four_bit_block(0, &even_dictionary(), &[0; 4]));
        let bytes = sflx(4, UNIT, &payload);
        let walk = open_sflx(&bytes).walk().unwrap();

        assert_eq!(walk.declared_blocks, 4);
        assert_eq!(walk.blocks_framed, 4);
        assert_eq!(walk.blocks_beyond_declared, 0);
        assert_eq!(walk.kind_counts, [1, 1, 0, 0, 1, 1]);
        assert_eq!(walk.rate_mode_counts, [2, 1, 1, 0]);
        assert_eq!(walk.blocks_with_reserved_bits, 0);
        assert_eq!(walk.residual_bytes, 0);
        assert_eq!(walk.trailing_block_kind, None);
        assert_eq!(walk.declared_output_len, 32);
    }

    /// **The tests' audit, 2026-12-09: 14 tests folded into one table** of
    /// independent rows (the decoded bytes of an SFLX stream, block kind by block kind and rate mode by rate mode). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn an_sflx_stream_decodes_as_these_rows_say() {
        run_rows(&[
            (
                "the_reserved_control_bits_are_reported_verbatim",
                the_reserved_control_bits_are_reported_verbatim,
            ),
            (
                "a_silence_block_fills_the_unit_and_resets_the_predictor",
                a_silence_block_fills_the_unit_and_resets_the_predictor,
            ),
            (
                "a_repeat_block_reproduces_the_previous_block_and_carries_the_predictor",
                a_repeat_block_reproduces_the_previous_block_and_carries_the_predictor,
            ),
            (
                "a_leading_repeat_block_emits_silence_rather_than_an_uninitialised_buffer",
                a_leading_repeat_block_emits_silence_rather_than_an_uninitialised_buffer,
            ),
            (
                "a_one_bit_block_walks_the_two_entry_dictionary",
                a_one_bit_block_walks_the_two_entry_dictionary,
            ),
            (
                "a_two_bit_block_walks_the_four_entry_dictionary",
                a_two_bit_block_walks_the_four_entry_dictionary,
            ),
            (
                "a_four_bit_block_walks_the_sixteen_entry_dictionary",
                a_four_bit_block_walks_the_sixteen_entry_dictionary,
            ),
            (
                "the_predictor_clamps_to_a_floor_of_minus_127_and_never_emits_zero",
                the_predictor_clamps_to_a_floor_of_minus_127_and_never_emits_zero,
            ),
            (
                "a_literal_block_copies_bytes_and_seeds_the_predictor_from_the_last_one",
                a_literal_block_copies_bytes_and_seeds_the_predictor_from_the_last_one,
            ),
            (
                "rate_mode_one_inserts_one_midpoint_and_repeats_the_final_sample",
                rate_mode_one_inserts_one_midpoint_and_repeats_the_final_sample,
            ),
            (
                "rate_mode_two_inserts_three_midpoints_and_repeats_the_final_sample",
                rate_mode_two_inserts_three_midpoints_and_repeats_the_final_sample,
            ),
            (
                "a_silence_block_expands_to_silence_at_every_rate_mode",
                a_silence_block_expands_to_silence_at_every_rate_mode,
            ),
            (
                "dictionary_blocks_expand_at_every_rate_mode",
                dictionary_blocks_expand_at_every_rate_mode,
            ),
            (
                "the_walk_counts_kinds_and_rate_modes_without_decoding",
                the_walk_counts_kinds_and_rate_modes_without_decoding,
            ),
        ]);
    }

    #[test]
    fn a_trailing_block_is_reported_and_decoded_only_in_lenient_mode() {
        let mut payload = literal_block(0, &[1, 2, 3, 4, 5, 6, 7, 8]);
        payload.extend_from_slice(&literal_block(0, &[9, 10, 11, 12, 13, 14, 15, 16]));
        // The header declares one block; the payload carries two.
        let bytes = sflx(1, UNIT, &payload);
        let stream = open_sflx(&bytes);

        let walk = stream.walk().unwrap();
        assert_eq!(walk.blocks_framed, 2);
        assert_eq!(walk.blocks_beyond_declared, 1);
        assert_eq!(walk.trailing_block_kind, Some(KIND_LITERAL));
        assert_eq!(walk.residual_bytes, 0);

        let trailing = stream.trailing_block().unwrap().unwrap();
        assert_eq!(trailing.index, 1);
        assert_eq!(trailing.kind, KIND_LITERAL);

        let (output, report) = decode(&bytes, SflxDecodeMode::Strict);
        assert_eq!(output, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(report.blocks_decoded, 1);
        assert_eq!(report.samples_written, 8);
        assert_eq!(report.residual_bytes, 9);
        assert_eq!(report.trailing_block_kind, Some(KIND_LITERAL));
        assert!(!report.trailing_block_decoded);

        let (output, report) = decode(&bytes, SflxDecodeMode::Lenient);
        assert_eq!(output.len(), 16);
        assert_eq!(&output[8..16], &[9, 10, 11, 12, 13, 14, 15, 16]);
        assert_eq!(report.blocks_decoded, 2);
        assert_eq!(report.residual_bytes, 0);
        assert!(report.trailing_block_decoded);
    }

    #[test]
    fn a_payload_matching_its_declared_count_has_no_trailing_block() {
        let bytes = sflx(1, UNIT, &literal_block(0, &[1, 2, 3, 4, 5, 6, 7, 8]));
        let stream = open_sflx(&bytes);
        assert_eq!(stream.trailing_block().unwrap(), None);
        for mode in [SflxDecodeMode::Strict, SflxDecodeMode::Lenient] {
            let report = decode(&bytes, mode).1;
            assert_eq!(report.blocks_decoded, 1);
            assert_eq!(report.residual_bytes, 0);
            assert_eq!(report.trailing_block_kind, None);
            assert!(!report.trailing_block_decoded);
        }
    }

    #[test]
    fn a_partial_trailing_block_is_residue_rather_than_a_trailing_block() {
        let mut payload = literal_block(0, &[1, 2, 3, 4, 5, 6, 7, 8]);
        payload.extend_from_slice(&[control(KIND_LITERAL, 0), 9, 10]);
        let bytes = sflx(1, UNIT, &payload);
        let stream = open_sflx(&bytes);

        assert_eq!(stream.trailing_block().unwrap(), None);
        let walk = stream.walk().unwrap();
        assert_eq!(walk.blocks_framed, 1);
        assert_eq!(walk.residual_bytes, 3);
        assert_eq!(decode(&bytes, SflxDecodeMode::Lenient).1.blocks_decoded, 1);
    }

    #[test]
    fn a_declared_count_the_payload_cannot_supply_is_rejected() {
        let bytes = sflx(3, UNIT, &literal_block(0, &[1, 2, 3, 4, 5, 6, 7, 8]));
        let stream = open_sflx(&bytes);
        assert_eq!(stream.decodable_blocks(SflxDecodeMode::Strict), Ok(3));
        let mut output = vec![0_u8; 24];
        assert_eq!(
            stream.decode_into(&mut output, SflxDecodeMode::Strict),
            Err(SndsError::MissingBlocks {
                declared: 3,
                present: 1,
            })
        );
    }

    #[test]
    fn a_short_output_buffer_is_rejected_before_any_sample_is_written() {
        let bytes = sflx(1, UNIT, &literal_block(0, &[1, 2, 3, 4, 5, 6, 7, 8]));
        let mut output = vec![0_u8; 7];
        assert_eq!(
            open_sflx(&bytes).decode_into(&mut output, SflxDecodeMode::Strict),
            Err(SndsError::OutputTooSmall {
                needed: 8,
                actual: 7,
            })
        );
        assert_eq!(output, vec![0_u8; 7]);
    }

    fn riff_fixture(
        format_tag: u16,
        channels: u16,
        sample_rate: u32,
        bits: u16,
        data: &[u8],
    ) -> Vec<u8> {
        let mut form = Vec::from(*b"WAVE");
        form.extend_from_slice(b"fmt ");
        form.extend_from_slice(&16_u32.to_le_bytes());
        form.extend_from_slice(&format_tag.to_le_bytes());
        form.extend_from_slice(&channels.to_le_bytes());
        form.extend_from_slice(&sample_rate.to_le_bytes());
        let block_align = channels * bits / 8;
        form.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
        form.extend_from_slice(&block_align.to_le_bytes());
        form.extend_from_slice(&bits.to_le_bytes());
        form.extend_from_slice(b"data");
        form.extend_from_slice(&(data.len() as u32).to_le_bytes());
        form.extend_from_slice(data);
        if data.len() % 2 == 1 {
            form.push(0);
        }

        let mut bytes = Vec::from(RIFF_SIGNATURE);
        bytes.extend_from_slice(&(form.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&form);
        bytes
    }

    #[test]
    fn reads_a_riff_format_descriptor_and_locates_the_data_chunk() {
        let bytes = riff_fixture(1, 1, 11_025, 8, &[1, 2, 3, 4, 5]);
        let SndsResource::Riff(sample) = parse(&bytes).unwrap() else {
            panic!("fixture is a RIFF resource");
        };
        assert_eq!(sample.format_tag, 1);
        assert_eq!(sample.channels, 1);
        assert_eq!(sample.sample_rate, 11_025);
        assert_eq!(sample.bits_per_sample, 8);
        assert_eq!(sample.block_align, 1);
        assert_eq!(sample.byte_rate, 11_025);
        assert_eq!(sample.data_len, 5);
        assert_eq!(sample.data_chunk_count, 1);
        assert_eq!(sample.trailing_bytes, 0);
        assert_eq!(
            u64::from(sample.declared_size) + 8,
            sample.content_len as u64
        );
        // The odd-length data chunk is followed by a pad byte, which the walk
        // must skip rather than read as a chunk tag.
        assert_eq!(sample.data_offset + sample.data_len + 1, sample.content_len);
    }
}
