//! BWD writers for the recovered generator's existing loader commands.
pub(super) struct Bwd {
    chunks: Vec<Vec<u8>>,
}
fn chunk(tag: &[u8; 4], size: usize) -> Vec<u8> {
    let mut b = vec![0; size];
    b[..4].copy_from_slice(tag);
    b[4..8].copy_from_slice(&(size as u32).to_le_bytes());
    b
}
fn text(b: &mut [u8], at: usize, len: usize, s: &str) {
    for (out, input) in b[at..at + len].iter_mut().zip(s.bytes()) {
        *out = input;
    }
}
impl Bwd {
    pub fn new() -> Self {
        Self { chunks: Vec::new() }
    }
    pub fn include(&mut self, name: &str, id: i16) {
        let mut b = chunk(b"INCL", (name.len() + 15) & !3);
        b[8..10].copy_from_slice(&id.to_le_bytes());
        text(&mut b, 10, name.len(), name);
        self.chunks.push(b);
    }
    pub fn begin(&mut self, x: i32, z: i32) {
        let mut b = chunk(b"BLKX", 44);
        for at in [8, 12, 16] {
            b[at..at + 4].copy_from_slice(&1_i32.to_le_bytes());
        }
        b[32..36].copy_from_slice(&x.to_le_bytes());
        b[40..44].copy_from_slice(&z.to_le_bytes());
        self.chunks.push(b);
        let mut b = chunk(b"BLK\0", 32);
        for at in [20, 24, 28] {
            b[at..at + 4].copy_from_slice(&1_i32.to_le_bytes());
        }
        self.chunks.push(b);
    }
    pub fn end(&mut self) {
        self.chunks.push(chunk(b"ENDB", 8));
    }
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        group: usize,
        member: usize,
        chassis: &str,
        config: &str,
        faction: &str,
        pilot: &str,
        mut skills: [i16; 7],
    ) {
        let mut b = chunk(b"GPS\0", 100);
        b[8..12].copy_from_slice(&[255; 4]);
        b[12] = group as u8;
        b[13] = u8::from(member == 0);
        b[14] = 2;
        for i in [0, 4] {
            if !(1..=5).contains(&skills[i]) {
                skills[i] = 5;
            }
        }
        for (i, value) in skills.iter().enumerate() {
            b[16 + i * 2..18 + i * 2].copy_from_slice(&value.to_le_bytes());
        }
        b[32..34].copy_from_slice(&6_i16.to_le_bytes());
        b[34..36].copy_from_slice(&0x1000_i16.to_le_bytes());
        text(&mut b, 36, 8, chassis);
        text(&mut b, 45, 8, config);
        text(&mut b, 54, 21, &format!("{faction}: {chassis}"));
        text(&mut b, 76, 21, pilot);
        self.chunks.push(b);
    }
    /// **One Mech of a lance the Instant Action shell writes** (`0x10052540`,
    /// ADR 0274): the same 100-byte `GPS\0` record as [`Self::spawn`], with
    /// the shell's own values where they differ: all eight attribute slots
    /// (the caller's block, its slot 7 the point), the contact flag `0x400`
    /// at `+0x22`, and the two labels as given. The two resource ids at
    /// `+0x08` stay `-1`, as the generator's do: this loader resolves the
    /// names (the shell's lookup of a lab design's id is not reproduced).
    #[allow(clippy::too_many_arguments)]
    pub fn lance_spawn(
        &mut self,
        group: usize,
        point: usize,
        stem: &str,
        config: &str,
        label: &str,
        pilot: &str,
        attributes: [i16; 8],
    ) {
        let mut b = chunk(b"GPS\0", 100);
        b[8..12].copy_from_slice(&[255; 4]);
        b[12] = group as u8;
        b[13] = u8::from(point == 0);
        b[14] = if group == 0 && point == 0 { 0 } else { 2 };
        for (i, value) in attributes.iter().enumerate() {
            b[16 + i * 2..18 + i * 2].copy_from_slice(&value.to_le_bytes());
        }
        b[32..34].copy_from_slice(&6_i16.to_le_bytes());
        b[34..36].copy_from_slice(&0x400_i16.to_le_bytes());
        text(&mut b, 36, 8, stem);
        text(&mut b, 45, 8, config);
        text(&mut b, 54, 21, label);
        text(&mut b, 76, 21, pilot);
        self.chunks.push(b);
    }
    pub fn finish(self) -> Vec<u8> {
        let size = 12 + self.chunks.iter().map(Vec::len).sum::<usize>();
        let largest = self.chunks.iter().map(Vec::len).max().unwrap_or(0);
        let mut out = Vec::with_capacity(size);
        out.extend_from_slice(b"BWD\0");
        out.extend_from_slice(&(size as u32).to_le_bytes());
        out.extend_from_slice(&(largest as u32).to_le_bytes());
        for b in self.chunks {
            out.extend(b);
        }
        out
    }
}
pub(super) fn nav(index: usize) -> Vec<u8> {
    let mut b = chunk(b"NAVP", 80);
    b[24..26].copy_from_slice(&1_i16.to_le_bytes());
    b[32..34].copy_from_slice(&100_i16.to_le_bytes());
    b[34..36].copy_from_slice(&0x100_i16.to_le_bytes());
    text(
        &mut b,
        36,
        21,
        &format!("Nav {}", ["Alpha", "Beta"][index - 1]),
    );
    Bwd { chunks: vec![b] }.finish()
}
