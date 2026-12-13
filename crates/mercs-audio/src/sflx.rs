//! The `SFLX` block decoder as the stream's [`BlockDecoder`].
//!
//! `mercs_formats::snds::SflxBlockDecoder` already emits one block per call
//! with the predictor carried across calls, which is the shape the protocol
//! wants; this is only the seam between the two crates' vocabularies. A
//! decode error ends the stream the way exhaustion does, since a voice fed
//! a broken block has nothing better to do than fall silent at the end of
//! what it had.

use mercs_formats::snds::SflxBlockDecoder;

use crate::{BLOCK_UNIT_BYTES, BlockDecoder};

impl BlockDecoder for SflxBlockDecoder<'_> {
    fn decode_block(&mut self, out: &mut [u8]) -> bool {
        debug_assert_eq!(out.len(), BLOCK_UNIT_BYTES);
        if self.block_unit() != out.len() {
            // A block unit other than the shipped 128 cannot fill a buffer
            // block for block; no shipped resource authors one.
            return false;
        }
        self.next_block(out).unwrap_or(false)
    }
}
