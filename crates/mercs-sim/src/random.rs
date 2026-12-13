//! The engine's deterministic random source: two 127-entry tables and a cursor.
//!
//! **The contents are recovered, and they are not arbitrary.** The tables are
//! filled once at startup by `0x100515D0`, from the C runtime's `rand()` after
//! `srand(0)` — a seed that is a hard-coded zero in `SimMain` and is never
//! reassigned. So every run of the original draws from the same 127 numbers in the
//! same order, and this module can reproduce them exactly rather than standing in
//! for them.
//!
//! Two tables come out of that one initialiser:
//!
//! - a **uniform** table of the first 127 `rand()` outputs, which
//!   [`ClassicRandom::modulo`] reads. This is the `random_mod` every AI decision
//!   goes through;
//! - a **Gaussian** table of 127 normal deviates in 1024ths, built by summing
//!   thirty further draws per entry and standardising them — the Irwin–Hall
//!   approximation. Recovered but not yet consumed by anything here.
//!
//! ## What is faithful and what is not
//!
//! The **table** is faithful. The **order it is consumed in** cannot be, yet: the
//! original's cursor is a single global shared by roughly eighty call sites across
//! firing, AI manoeuvre selection, damage, audio and presentation, and this project
//! implements a handful of them. Its own specification says so — *changing any
//! unrelated caller of the shared random helper can alter later AI behavior*. A
//! reimplementation that consumes fewer callers reads the same table at different
//! offsets, so individual draws will differ from the original's even though the
//! sequence and the distribution are exact.
//!
//! That is why this lives on the mission rather than in a global: two runtimes
//! given the same input must agree, which a process-wide cursor would break.
//!
//! See `docs/behavior/ai-weapon-decisions.md`.

/// Entries in each table. The cursor wraps here.
pub const TABLE_LEN: usize = 127;

/// The seed `SimMain` passes to the table initialiser.
///
/// **Zero, hard-coded.** Not a clock read and not a mission property, which is what
/// makes the tables reproducible at all.
pub const TABLE_SEED: u32 = 0;

/// The C runtime's linear congruential multiplier.
///
/// Read out of `MSVCRT.dll`'s own `rand` — `imul ecx,[eax+14h],343FDh` — rather
/// than taken from folklore, because the module imports `rand` instead of linking
/// it and the runtime is therefore the authority.
pub const LCG_MULTIPLIER: u32 = 214_013;
/// The runtime's additive constant, `add ecx,269EC3h`.
pub const LCG_ADDEND: u32 = 2_531_011;
/// `rand()` returns the middle bits: `(state >> 16) & 0x7fff`.
pub const LCG_SHIFT: u32 = 16;
/// The mask that makes `rand()` fifteen bits.
pub const LCG_MASK: u32 = 0x7fff;

/// Draws summed into each Gaussian entry.
///
/// Thirty, which with the scale below makes the result a **unit** standard normal:
/// summing `n` uniforms and standardising is the Irwin–Hall approximation, and this
/// is that with `n = 30`.
pub const GAUSSIAN_DRAWS: usize = 30;
/// The divisor the Gaussian standardisation uses: `30 * 32767`, the largest sum
/// thirty draws can reach.
pub const GAUSSIAN_SUM_LIMIT: f64 = 983_010.0;
/// The numerator of the standardising scale.
pub const GAUSSIAN_NUMERATOR: f64 = 2.0;
/// The offset subtracted after scaling, which centres the deviate on zero.
///
/// `sqrt(90)`, and the ninety is not a coincidence: centring `n = 30` uniforms
/// needs `(n/2) * sqrt(12/n)`, which for thirty is `15 * sqrt(0.4)` — and
/// `15² * 0.4` is ninety exactly.
pub const GAUSSIAN_CENTRE_SQUARE: f64 = 90.0;
/// One standard deviation, in the fixed-point units the table is stored in.
pub const GAUSSIAN_UNIT: f64 = 1024.0;

/// The C runtime's `rand`, as the runtime itself implements it.
///
/// Carried here because the tables are built from it and a caller may want to check
/// them rather than trust them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lcg {
    state: u32,
}

impl Lcg {
    /// `srand(seed)`, which stores the seed as the state unchanged.
    #[must_use]
    pub fn seeded(seed: u32) -> Self {
        Self { state: seed }
    }

    /// One `rand()`, in `0..=32767`.
    ///
    /// Named `draw` rather than `next` because this is not an iterator: the sequence
    /// is infinite and a caller wanting one value should not have to unwrap.
    pub fn draw(&mut self) -> i32 {
        self.state = self
            .state
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_ADDEND);
        ((self.state >> LCG_SHIFT) & LCG_MASK) as i32
    }
}

/// The two tables and the cursor over them.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassicRandom {
    uniform: [i32; TABLE_LEN],
    gaussian: [i32; TABLE_LEN],
    cursor: usize,
    /// `0x100AFA28`: the Gaussian table's own cursor, separate from the
    /// uniform one. Its only consumer so far is the debris mover.
    gaussian_cursor: usize,
}

impl Default for ClassicRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl ClassicRandom {
    /// **Where the stream stands**, its two cursors, for a recorded flight's
    /// checkpoints: a replay whose draws have drifted shows it here first.
    #[must_use]
    pub fn cursors(&self) -> (usize, usize) {
        (self.cursor, self.gaussian_cursor)
    }

    /// Build the tables exactly as `0x100515D0` does.
    ///
    /// The order matters and is the initialiser's: the uniform table consumes the
    /// first 127 draws, and only then does the Gaussian loop consume thirty per
    /// entry. Filling them the other way round produces two tables of the right
    /// shape and the wrong contents.
    #[must_use]
    pub fn new() -> Self {
        let mut lcg = Lcg::seeded(TABLE_SEED);
        let mut uniform = [0i32; TABLE_LEN];
        for slot in &mut uniform {
            *slot = lcg.draw();
        }

        let centre = GAUSSIAN_CENTRE_SQUARE.sqrt();
        let scale = GAUSSIAN_NUMERATOR * centre / GAUSSIAN_SUM_LIMIT;
        let mut gaussian = [0i32; TABLE_LEN];
        for slot in &mut gaussian {
            let mut sum = 0i32;
            for _ in 0..GAUSSIAN_DRAWS {
                sum = sum.wrapping_add(lcg.draw());
            }
            // The store is through the legacy float-to-integer call, which
            // truncates toward zero rather than rounding.
            *slot = ((f64::from(sum) * scale - centre) * GAUSSIAN_UNIT) as i32;
        }

        Self {
            uniform,
            gaussian,
            cursor: 0,
            gaussian_cursor: 0,
        }
    }

    /// `0x100516E9`: the next Gaussian entry, a normal deviate in 1024ths.
    ///
    /// **Its own cursor, not the uniform one.** The helper reads the table at
    /// `0x10108240` through `0x100AFA28` and wraps at 127, and nothing else
    /// touches that cursor, so a consumer of this stream is coupled to the
    /// other consumers of *this* stream only. The debris mover draws six of
    /// these per card; see [`crate::effects::Mover`].
    pub fn gaussian(&mut self) -> i32 {
        let value = self.gaussian[self.gaussian_cursor];
        self.gaussian_cursor += 1;
        if self.gaussian_cursor == TABLE_LEN {
            self.gaussian_cursor = 0;
        }
        value
    }

    /// Where the Gaussian cursor stands.
    #[must_use]
    pub fn gaussian_cursor(&self) -> usize {
        self.gaussian_cursor
    }

    /// `random_mod(modulus)`: the next uniform entry reduced by the modulus.
    ///
    /// **A zero modulus is replaced by one**, so the answer is zero rather than a
    /// division fault. The cursor advances whether or not the caller uses the
    /// answer, which is what couples every consumer of this stream to every other.
    pub fn modulo(&mut self, modulus: i32) -> i32 {
        let modulus = if modulus == 0 { 1 } else { modulus };
        let value = self.uniform[self.cursor];
        self.cursor += 1;
        if self.cursor == TABLE_LEN {
            self.cursor = 0;
        }
        value % modulus
    }

    /// The uniform table, for a caller that wants to check it.
    #[must_use]
    pub fn uniform_table(&self) -> &[i32; TABLE_LEN] {
        &self.uniform
    }

    /// The Gaussian table, in 1024ths of a standard deviation.
    ///
    /// Recovered and unconsumed: nothing in this project draws from it yet, and it
    /// is carried so that whatever does will not have to invent a distribution.
    #[must_use]
    pub fn gaussian_table(&self) -> &[i32; TABLE_LEN] {
        &self.gaussian
    }

    /// Where the cursor stands, for diagnosis and for a replay to compare.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The runtime's own generator, pinned. These are the values every original run
    /// starts from, so a change here is a change to every recovered draw.
    #[test]
    fn the_runtime_generator_produces_the_recovered_opening_values() {
        let mut lcg = Lcg::seeded(0);
        let opening: Vec<i32> = (0..8).map(|_| lcg.draw()).collect();
        assert_eq!(
            opening,
            vec![38, 7719, 21238, 2437, 8855, 11797, 8365, 32285]
        );
        // Fifteen bits, never negative, so the modulo is never negative either.
        let mut lcg = Lcg::seeded(0);
        for _ in 0..5_000 {
            let value = lcg.draw();
            assert!((0..=0x7fff).contains(&value), "out of range: {value}");
        }
    }

    /// `srand(0)` really is a stored zero rather than a special case, which is what
    /// makes the first value `38` rather than something seeded from a clock.
    #[test]
    fn the_seed_is_stored_unchanged() {
        assert_eq!(TABLE_SEED, 0);
        let mut lcg = Lcg::seeded(TABLE_SEED);
        assert_eq!(
            lcg.draw(),
            ((LCG_ADDEND >> LCG_SHIFT) & LCG_MASK) as i32,
            "the first draw is the addend's middle bits, so the state started at zero"
        );
    }

    #[test]
    fn the_uniform_table_is_the_first_hundred_and_twenty_seven_draws() {
        let random = ClassicRandom::new();
        let mut lcg = Lcg::seeded(TABLE_SEED);
        for slot in 0..TABLE_LEN {
            assert_eq!(random.uniform_table()[slot], lcg.draw(), "slot {slot}");
        }
        assert_eq!(random.uniform_table()[0], 38);
        assert_eq!(random.uniform_table()[TABLE_LEN - 1], 26_530);
    }

    /// The cursor wraps at 127 and the table repeats. A reader that wrapped at 128
    /// would return a zero from an entry that was never filled.
    #[test]
    fn the_cursor_wraps_at_the_table_length() {
        let mut random = ClassicRandom::new();
        let first = random.modulo(1_000_000);
        for _ in 1..TABLE_LEN {
            random.modulo(1_000_000);
        }
        assert_eq!(random.cursor(), 0, "127 draws should return to the start");
        assert_eq!(random.modulo(1_000_000), first, "and repeat the sequence");
    }

    /// A zero modulus becomes one, which yields zero rather than dividing by zero.
    #[test]
    fn a_zero_modulus_is_replaced_by_one() {
        let mut random = ClassicRandom::new();
        assert_eq!(random.modulo(0), 0);
        assert_eq!(random.cursor(), 1, "and it still advances the cursor");
    }

    /// The cursor advances per **call**, not per distinct modulus, which is the
    /// coupling the specification warns about: an unrelated consumer shifts every
    /// later draw.
    #[test]
    fn an_unrelated_draw_shifts_every_later_one() {
        let mut undisturbed = ClassicRandom::new();
        let mut disturbed = ClassicRandom::new();
        disturbed.modulo(7);
        let a: Vec<i32> = (0..6).map(|_| undisturbed.modulo(10)).collect();
        let b: Vec<i32> = (0..6).map(|_| disturbed.modulo(10)).collect();
        assert_ne!(a, b);
    }

    /// The recovered scale makes the Gaussian table a **unit** standard normal in
    /// 1024ths. Both halves are worth checking: that the constants combine to
    /// `sqrt(12/n)` scaling, and that the resulting spread is actually normal.
    #[test]
    fn the_gaussian_table_is_a_standard_normal_in_1024ths() {
        let centre = GAUSSIAN_CENTRE_SQUARE.sqrt();
        let scale = GAUSSIAN_NUMERATOR * centre / GAUSSIAN_SUM_LIMIT;
        let expected = (12.0f64 / GAUSSIAN_DRAWS as f64).sqrt() / 32_767.0;
        assert!(
            (scale - expected).abs() < 1e-9,
            "the constants should reduce to sqrt(12/n) over the draw range: \
             {scale} against {expected}"
        );

        let random = ClassicRandom::new();
        let table = random.gaussian_table();
        let mean = table.iter().map(|v| f64::from(*v)).sum::<f64>() / TABLE_LEN as f64;
        let variance = table
            .iter()
            .map(|v| (f64::from(*v) - mean).powi(2))
            .sum::<f64>()
            / TABLE_LEN as f64;
        let deviation = variance.sqrt();
        assert!(
            (deviation - GAUSSIAN_UNIT).abs() < GAUSSIAN_UNIT * 0.15,
            "a unit normal in 1024ths should have a spread near 1024, got {deviation}"
        );
        // Two thirds inside one deviation and almost all inside two, which is what
        // distinguishes this from the uniform table it is built out of.
        let within = |limit: f64| {
            table
                .iter()
                .filter(|v| f64::from(**v).abs() <= limit)
                .count()
        };
        assert!(
            (80..=95).contains(&within(GAUSSIAN_UNIT)),
            "one deviation should hold about 68% of 127, got {}",
            within(GAUSSIAN_UNIT)
        );
        assert!(
            within(2.0 * GAUSSIAN_UNIT) >= 115,
            "two deviations should hold about 95% of 127, got {}",
            within(2.0 * GAUSSIAN_UNIT)
        );
        assert_eq!(table[0], -357, "and the first entry is pinned");
    }

    /// The two tables are built from **one** generator run, uniform first. Building
    /// them independently would give each the same opening draws.
    #[test]
    fn the_two_tables_come_from_one_run_of_the_generator() {
        let random = ClassicRandom::new();
        let mut lcg = Lcg::seeded(TABLE_SEED);
        for _ in 0..TABLE_LEN {
            lcg.draw();
        }
        // The first Gaussian entry consumes the 128th through 157th draws.
        let centre = GAUSSIAN_CENTRE_SQUARE.sqrt();
        let scale = GAUSSIAN_NUMERATOR * centre / GAUSSIAN_SUM_LIMIT;
        let sum: i32 = (0..GAUSSIAN_DRAWS).map(|_| lcg.draw()).sum();
        let expected = ((f64::from(sum) * scale - centre) * GAUSSIAN_UNIT) as i32;
        assert_eq!(random.gaussian_table()[0], expected);
    }

    /// Two tables built independently are identical, because the seed is a constant.
    /// That is the property the whole recovery rests on.
    #[test]
    fn every_run_builds_the_same_tables() {
        assert_eq!(ClassicRandom::new(), ClassicRandom::new());
    }
}
