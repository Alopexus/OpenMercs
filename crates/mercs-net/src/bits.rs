//! The bit packer: a writer and a reader over a byte buffer, least
//! significant bit first.
//!
//! Every snapshot and message is packed by hand (the plan's *Rates and
//! sizes*), so a field takes exactly the bits its quantisation needs and no
//! byte alignment is paid between fields. Bits fill each byte from bit 0
//! upwards and a value's low bits go first, so `write_bits(v, n)` followed
//! by `read_bits(n)` returns `v` whatever the alignment.
//!
//! The reader never panics on hostile input: every read past the end is a
//! [`BitError`], which is what a packet from the network must be able to
//! produce.

use std::fmt;

/// A read ran past the end of the buffer, or a value was out of its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitError {
    /// Fewer bits remained than the read asked for.
    Overrun,
    /// A length or count larger than its declared bound.
    TooLong,
    /// A value outside its field's set (an unknown enum tag, bad UTF-8).
    Invalid,
}

impl fmt::Display for BitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Overrun => "packet ended before its fields did",
            Self::TooLong => "a length in the packet exceeds its bound",
            Self::Invalid => "a field in the packet holds no valid value",
        })
    }
}

impl std::error::Error for BitError {}

/// Packs fields into bytes, least significant bit first.
#[derive(Debug, Default, Clone)]
pub struct BitWriter {
    bytes: Vec<u8>,
    /// Bits written in total.
    bits: usize,
}

impl BitWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(bytes: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(bytes),
            bits: 0,
        }
    }

    /// Bits written so far.
    pub fn bit_len(&self) -> usize {
        self.bits
    }

    /// Bytes the buffer occupies (the last one possibly part-filled).
    pub fn byte_len(&self) -> usize {
        self.bits.div_ceil(8)
    }

    /// Write the low `count` bits of `value`, `count <= 64`. Bits of `value`
    /// above `count` must be zero (a debug assertion; release builds mask
    /// them off so a caller's mistake cannot corrupt the next field).
    pub fn write_bits(&mut self, value: u64, count: u32) {
        assert!(count <= 64, "at most 64 bits at a time");
        debug_assert!(
            count == 64 || value >> count == 0,
            "{value:#x} does not fit in {count} bits"
        );
        let mut value = if count == 64 {
            value
        } else {
            value & ((1u64 << count) - 1)
        };
        let mut left = count;
        while left > 0 {
            let used = (self.bits % 8) as u32;
            if used == 0 {
                self.bytes.push(0);
            }
            let room = 8 - used;
            let take = room.min(left);
            let chunk = (value & ((1u64 << take) - 1)) as u8;
            *self.bytes.last_mut().expect("a byte was pushed") |= chunk << used;
            value >>= take;
            left -= take;
            self.bits += take as usize;
        }
    }

    pub fn write_bool(&mut self, value: bool) {
        self.write_bits(u64::from(value), 1);
    }

    pub fn write_u8(&mut self, value: u8) {
        self.write_bits(u64::from(value), 8);
    }

    pub fn write_u16(&mut self, value: u16) {
        self.write_bits(u64::from(value), 16);
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_bits(u64::from(value), 32);
    }

    pub fn write_u64(&mut self, value: u64) {
        self.write_bits(value, 64);
    }

    /// An unsigned integer in groups of seven bits, each followed by a
    /// continuation bit: 8 bits up to 127, 16 up to 16,383. For counts and
    /// identifiers whose usual values are small and whose bound is not.
    pub fn write_var(&mut self, mut value: u64) {
        loop {
            let group = value & 0x7f;
            value >>= 7;
            self.write_bits(group, 7);
            self.write_bool(value != 0);
            if value == 0 {
                break;
            }
        }
    }

    /// A signed integer as [`zigzag`] then [`Self::write_var`].
    pub fn write_var_signed(&mut self, value: i64) {
        self.write_var(zigzag(value));
    }

    /// A length (as [`Self::write_var`]) followed by the bytes, unaligned.
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.write_var(bytes.len() as u64);
        self.write_raw(bytes);
    }

    /// The bytes alone, eight bits each, with no length.
    pub fn write_raw(&mut self, bytes: &[u8]) {
        if self.bits % 8 == 0 {
            self.bytes.extend_from_slice(bytes);
            self.bits += bytes.len() * 8;
        } else {
            for &b in bytes {
                self.write_u8(b);
            }
        }
    }

    /// A string as its UTF-8 bytes with a length.
    pub fn write_str(&mut self, text: &str) {
        self.write_bytes(text.as_bytes());
    }

    /// The packed bytes; the last byte's unused high bits are zero.
    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Unpacks what a [`BitWriter`] wrote.
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    bytes: &'a [u8],
    /// Bits read so far.
    bits: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, bits: 0 }
    }

    /// Bits left, counting the last byte's padding.
    pub fn remaining_bits(&self) -> usize {
        self.bytes.len() * 8 - self.bits
    }

    /// Bits consumed so far.
    pub fn position(&self) -> usize {
        self.bits
    }

    pub fn read_bits(&mut self, count: u32) -> Result<u64, BitError> {
        assert!(count <= 64, "at most 64 bits at a time");
        if (count as usize) > self.remaining_bits() {
            return Err(BitError::Overrun);
        }
        let mut value = 0u64;
        let mut got = 0u32;
        while got < count {
            let byte = self.bytes[self.bits / 8];
            let used = (self.bits % 8) as u32;
            let take = (8 - used).min(count - got);
            let chunk = (u64::from(byte) >> used) & ((1u64 << take) - 1);
            value |= chunk << got;
            got += take;
            self.bits += take as usize;
        }
        Ok(value)
    }

    pub fn read_bool(&mut self) -> Result<bool, BitError> {
        Ok(self.read_bits(1)? != 0)
    }

    pub fn read_u8(&mut self) -> Result<u8, BitError> {
        Ok(self.read_bits(8)? as u8)
    }

    pub fn read_u16(&mut self) -> Result<u16, BitError> {
        Ok(self.read_bits(16)? as u16)
    }

    pub fn read_u32(&mut self) -> Result<u32, BitError> {
        Ok(self.read_bits(32)? as u32)
    }

    pub fn read_u64(&mut self) -> Result<u64, BitError> {
        self.read_bits(64)
    }

    pub fn read_var(&mut self) -> Result<u64, BitError> {
        let mut value = 0u64;
        let mut shift = 0u32;
        loop {
            let group = self.read_bits(7)?;
            if shift >= 64 || (shift == 63 && group > 1) {
                return Err(BitError::TooLong);
            }
            value |= group << shift;
            shift += 7;
            if !self.read_bool()? {
                return Ok(value);
            }
        }
    }

    /// [`Self::read_var`] with an upper bound, for lengths and counts.
    pub fn read_var_max(&mut self, max: u64) -> Result<u64, BitError> {
        let value = self.read_var()?;
        if value > max {
            Err(BitError::TooLong)
        } else {
            Ok(value)
        }
    }

    pub fn read_var_signed(&mut self) -> Result<i64, BitError> {
        Ok(unzigzag(self.read_var()?))
    }

    /// Bytes with their length, at most `max` of them.
    pub fn read_bytes(&mut self, max: usize) -> Result<Vec<u8>, BitError> {
        let len = self.read_var_max(max as u64)? as usize;
        self.read_raw(len)
    }

    /// `len` bytes with no length before them.
    pub fn read_raw(&mut self, len: usize) -> Result<Vec<u8>, BitError> {
        if len * 8 > self.remaining_bits() {
            return Err(BitError::Overrun);
        }
        if self.bits % 8 == 0 {
            let start = self.bits / 8;
            self.bits += len * 8;
            return Ok(self.bytes[start..start + len].to_vec());
        }
        (0..len).map(|_| self.read_u8()).collect()
    }

    /// A fixed-size array of bytes.
    pub fn read_array<const N: usize>(&mut self) -> Result<[u8; N], BitError> {
        let mut out = [0u8; N];
        for b in &mut out {
            *b = self.read_u8()?;
        }
        Ok(out)
    }

    pub fn read_str(&mut self, max_bytes: usize) -> Result<String, BitError> {
        String::from_utf8(self.read_bytes(max_bytes)?).map_err(|_| BitError::Invalid)
    }
}

/// Signed to unsigned with small magnitudes small: 0, -1, 1, -2 ... become
/// 0, 1, 2, 3 ...
pub fn zigzag(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

pub fn unzigzag(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

/// Bits needed to hold `value` (0 for 0).
pub fn bits_for(value: u64) -> u32 {
    64 - value.leading_zeros()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_rng::Lcg;

    #[test]
    fn mixed_widths_round_trip_at_every_alignment() {
        let mut rng = Lcg(7);
        let fields: Vec<(u64, u32)> = (0..5000)
            .map(|_| {
                let n = (rng.next() % 65) as u32;
                let v = if n == 64 {
                    rng.next()
                } else if n == 0 {
                    0
                } else {
                    rng.next() & ((1u64 << n) - 1)
                };
                (v, n)
            })
            .collect();
        let mut w = BitWriter::new();
        for &(v, n) in &fields {
            w.write_bits(v, n);
        }
        let total: usize = fields.iter().map(|&(_, n)| n as usize).sum();
        assert_eq!(w.bit_len(), total);
        assert_eq!(w.byte_len(), total.div_ceil(8));
        let bytes = w.finish();
        assert_eq!(bytes.len(), total.div_ceil(8));
        let mut r = BitReader::new(&bytes);
        for &(v, n) in &fields {
            assert_eq!(r.read_bits(n).unwrap(), v);
        }
        assert!(r.remaining_bits() < 8, "only the padding is left");
    }

    #[test]
    fn the_layout_is_lsb_first() {
        let mut w = BitWriter::new();
        w.write_bits(0b1, 1);
        w.write_bits(0b10, 2);
        w.write_bits(0x1f, 5);
        w.write_bits(0xabc, 12);
        assert_eq!(w.finish(), vec![0b1111_1101, 0xbc, 0x0a]);
    }

    #[test]
    fn var_and_signed_round_trip_and_are_small_when_small() {
        let values = [0u64, 1, 127, 128, 16_383, 16_384, u32::MAX as u64, u64::MAX];
        let mut w = BitWriter::new();
        for &v in &values {
            w.write_var(v);
        }
        for s in [-1i64, 0, 1, -64, 63, i64::MIN, i64::MAX] {
            w.write_var_signed(s);
        }
        let bytes = w.finish();
        let mut r = BitReader::new(&bytes);
        for &v in &values {
            assert_eq!(r.read_var().unwrap(), v);
        }
        for s in [-1i64, 0, 1, -64, 63, i64::MIN, i64::MAX] {
            assert_eq!(r.read_var_signed().unwrap(), s);
        }
        let mut w = BitWriter::new();
        w.write_var(127);
        assert_eq!(w.bit_len(), 8);
        w.write_var(128);
        assert_eq!(w.bit_len(), 8 + 16);
    }

    #[test]
    fn strings_and_bytes_round_trip_unaligned() {
        let mut w = BitWriter::new();
        w.write_bits(5, 3);
        w.write_str("Hanson's Roughriders");
        w.write_raw(&[1, 2, 3]);
        let bytes = w.finish();
        let mut r = BitReader::new(&bytes);
        assert_eq!(r.read_bits(3).unwrap(), 5);
        assert_eq!(r.read_str(64).unwrap(), "Hanson's Roughriders");
        assert_eq!(r.read_raw(3).unwrap(), vec![1, 2, 3]);
    }

    #[test]
    fn hostile_input_is_an_error_not_a_panic() {
        let mut r = BitReader::new(&[0xff]);
        assert_eq!(r.read_bits(9), Err(BitError::Overrun));
        // A run of continuation bits longer than any u64.
        let mut r = BitReader::new(&[0xff; 32]);
        assert_eq!(r.read_var(), Err(BitError::TooLong));
        // A length beyond the bound.
        let mut w = BitWriter::new();
        w.write_var(1000);
        let bytes = w.finish();
        assert_eq!(
            BitReader::new(&bytes).read_bytes(10),
            Err(BitError::TooLong)
        );
        // A length within the bound but past the end.
        let mut w = BitWriter::new();
        w.write_var(5);
        w.write_u8(1);
        let bytes = w.finish();
        assert_eq!(
            BitReader::new(&bytes).read_bytes(10),
            Err(BitError::Overrun)
        );
        // Bad UTF-8.
        let mut w = BitWriter::new();
        w.write_bytes(&[0xc3, 0x28]);
        let bytes = w.finish();
        assert_eq!(BitReader::new(&bytes).read_str(10), Err(BitError::Invalid));
        // Random garbage through every reader never panics.
        let mut rng = Lcg(99);
        for _ in 0..2000 {
            let len = (rng.next() % 12) as usize;
            let bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
            let mut r = BitReader::new(&bytes);
            let _ = r.read_var();
            let _ = r.read_str(8);
            let _ = r.read_bits(13);
        }
    }

    #[test]
    fn zigzag_maps_small_magnitudes_to_small_codes() {
        assert_eq!(zigzag(0), 0);
        assert_eq!(zigzag(-1), 1);
        assert_eq!(zigzag(1), 2);
        assert_eq!(zigzag(-2), 3);
        for v in [i64::MIN, -5, 0, 5, i64::MAX] {
            assert_eq!(unzigzag(zigzag(v)), v);
        }
        assert_eq!(bits_for(0), 0);
        assert_eq!(bits_for(1), 1);
        assert_eq!(bits_for(255), 8);
    }
}
