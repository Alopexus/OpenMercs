//! Optional company art, carried as bounded pixels in an independent save chunk.
pub const SIZE: u32 = 256;
pub const RGBA_LEN: usize = SIZE as usize * SIZE as usize * 4;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanyCrest {
    pub rgba: Vec<u8>,
}
impl CompanyCrest {
    pub fn valid(&self) -> bool {
        self.rgba.len() == RGBA_LEN
    }
    pub fn fingerprint(&self) -> u64 {
        self.rgba.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    }
}
