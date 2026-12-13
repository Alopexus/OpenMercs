//! **Smoke rising from the craters and the building holes** (ADR 0152;
//! the owner, 2026-11-05: "add a small column of rising smoke particle
//! effects to most craters left by impacts on ground surfaces or the sides
//! of buildings ... These effects can last for up to a minute after the
//! crater/hole is made, randomly ending between 30 and 60 seconds after it
//! is made". Enhanced only, drawn only).
//!
//! Every crater but the smallest class's (an LRM's, [`smokes`]) and every
//! building hole leaves a [`Column`]: a thin grey puff
//! ([`super::PUFF_GREY`], covering [`COVER`] at its thickest) left every
//! [`STEP`] seconds at the bowl, or a metre out of the hole along its
//! face's outward normal ([`OUT`]), each rising and swelling as it thins
//! over [`LIFE`] seconds, about [`RISE`] a second once it is under way, a
//! column some 12 m tall leaning a little down the props' wind. Its end
//! falls between [`SHORTEST`] and [`LONGEST`] seconds after it was made,
//! drawn from a hash of its crater's or hole's own seed ([`ends_after`]),
//! never the simulation's random stream (shared with the AI: drawing from
//! it would move the replays); its puffs thin over its last [`FADE`]
//! seconds and the last of them rise away. At most [`MOST`] smoke at once:
//! past them the oldest ends, thinning away over [`CUT`] seconds.
//!
//! Nothing is stepped: a column is its crater's place, its birth, its end
//! and its seed, and its puffs at a moment are worked out from them
//! ([`Column::puffs`]), each a one-billboard [`PlumeKind::Puff`] among the
//! plume pass's leading run (memory: a puff after a full plume costs the
//! vertex stage 48 times). `MERCS_CRATER_SMOKE=off` is the control.
//!
//! [`PlumeKind::Puff`]: mercs_render::device::PlumeKind::Puff

use super::STEPS_PER_SECOND;
use super::chunks::Class;

/// **`MERCS_CRATER_SMOKE=off`**: no smoke over the craters and the holes
/// (the control).
pub const LEVER: &str = "MERCS_CRATER_SMOKE";
/// **`MERCS_CRATER_SMOKE_STEP=<seconds>`**: the puffs left that often
/// rather than every [`STEP`] (how many a column needs to read as one).
pub const STEP_LEVER: &str = "MERCS_CRATER_SMOKE_STEP";
/// **`MERCS_CRATER_SMOKE_COVER=<share>`**: each puff covering that at its
/// thickest rather than [`COVER`] (at most 1; with the step, the column's
/// density against its cost).
pub const COVER_LEVER: &str = "MERCS_CRATER_SMOKE_COVER";
/// **`MERCS_CRATER_SMOKE_ENDS=<seconds>`**: every column's end that long
/// after it was made, rather than its own between [`SHORTEST`] and
/// [`LONGEST`] (the stills' instrument: its end known).
pub const ENDS_LEVER: &str = "MERCS_CRATER_SMOKE_ENDS";
/// **`MERCS_CRATER_SMOKE_AGED=<seconds>`**: every column made as though
/// its crater had been made that long before (the cost runs' instrument:
/// the stress's columns grown at once).
pub const AGED_LEVER: &str = "MERCS_CRATER_SMOKE_AGED";
/// **`MERCS_CRATER_SMOKE_STRESS=<n>`**: n columns made at the mission's
/// first step on the ground ahead of the player ([`stress_places`]), with
/// no crater under them (the cost runs' instrument: the columns' cost
/// alone).
pub const STRESS_LEVER: &str = "MERCS_CRATER_SMOKE_STRESS";
/// **`MERCS_CRATER_SMOKE_TRACE=1`**: a line for every column made, its
/// place and its end (an instrument).
pub const TRACE_LEVER: &str = "MERCS_CRATER_SMOKE_TRACE";

/// The most columns smoking at once; past them the oldest ends.
pub const MOST: usize = 32;
/// A column's end falls this many seconds after its crater, at the
/// earliest and the latest.
pub const SHORTEST: f64 = 30.0;
pub const LONGEST: f64 = 60.0;
/// The puffs thin over a column's last seconds before its end.
pub const FADE: f64 = 6.0;
/// A new column within this of one still smoking is not made: that one
/// stands for both (world units, 2 m; a salvo's rounds on one spot).
pub const NEAR: f64 = 200.0;
/// A column ended early (past [`MOST`]) thins away over this long.
pub const CUT: f64 = 2.0;
/// A puff left every so many seconds. Measured (ADR 0152): a puff every
/// 0.4 s covering 0.9 reads as one every 0.2 s covering 0.5 does, at half
/// the puffs (the 960's plume pass 0.82 ms for 32 grown columns, against
/// 1.58).
pub const STEP: f64 = 0.4;
/// Each puff lives this long, rising and thinning.
pub const LIFE: f64 = 8.0;
/// Its rise once under way, world units a second; it gathers it over
/// [`GATHER`] seconds (from a hole, it drifts [`OUT`] out of the face over
/// the same).
pub const RISE: f64 = 150.0;
pub const GATHER: f64 = 0.6;
pub const OUT: f64 = 100.0;
/// A new puff's across, world units, swelling to [`SWELL`] times that.
pub const SIZE: f64 = 90.0;
pub const SWELL: f64 = 3.5;
/// Its cover at its thickest.
pub const COVER: f64 = 0.9;
/// How far the props' wind carries a puff, units a second at its top.
pub const DRIFT: f64 = 40.0;
/// How far a puff wanders aside as it rises, at the column's top.
pub const WANDER: f64 = 60.0;

/// **Whether a crater of `class` smokes**: every class but the smallest's
/// (an LRM's).
#[must_use]
pub fn smokes(class: Class) -> bool {
    class != Class::Lrm
}

/// **A 32-bit integer hash** (`lowbias32`), for each column's own end and
/// wander.
#[must_use]
pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^ (x >> 16)
}

/// `hash(x)` as a share from 0 to just under 1.
fn share(x: u32) -> f64 {
    f64::from(hash(x)) / 4_294_967_296.0
}

/// **How long a column smokes** whose crater's or hole's seed is `seed`:
/// from [`SHORTEST`] to [`LONGEST`] seconds by its hash.
#[must_use]
pub fn ends_after(seed: u32) -> f64 {
    SHORTEST + (LONGEST - SHORTEST) * share(seed ^ 0x5340_4B00)
}

/// **One column of smoke**: where its puffs are left (world), the way out
/// of its hole (a unit normal; none over a crater), the tick it was made
/// on, the tick it ends on, its seed, and the piece of scenery its hole
/// is in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    pub at: [f64; 3],
    pub out: Option<[f32; 3]>,
    pub born: i32,
    pub ends: i32,
    /// Ended early (past [`MOST`]) on that tick: it thins away over
    /// [`CUT`] seconds from it.
    pub cut: Option<i32>,
    pub seed: u32,
    pub piece: Option<usize>,
}

/// The levers' choices: the puffs' step and cover, a fixed end, and the
/// age a column is made at (seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub step: f64,
    pub cover: f64,
    pub ends: Option<f64>,
    pub aged: f64,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            step: STEP,
            cover: COVER,
            ends: None,
            aged: 0.0,
        }
    }
}

impl Choice {
    /// From the levers, each a finite number above zero (the age at or
    /// above); the default's where one is unset or unread.
    #[must_use]
    pub fn from_env() -> Self {
        let read = |name: &str| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
        };
        Self {
            step: read(STEP_LEVER).filter(|s| *s >= 0.01).unwrap_or(STEP),
            cover: read(COVER_LEVER).map_or(COVER, |c| c.min(1.0)),
            ends: read(ENDS_LEVER).filter(|s| *s > 0.0),
            aged: read(AGED_LEVER).unwrap_or(0.0),
        }
    }
}

/// Seconds as ticks.
#[allow(clippy::cast_possible_truncation)]
fn ticks(seconds: f64) -> i32 {
    (seconds * STEPS_PER_SECOND).round() as i32
}

impl Column {
    /// A column over a crater at `at` (world, its ground's height) made on
    /// `tick` with `seed`, as `choice` says.
    #[must_use]
    pub fn crater(at: [f64; 3], seed: u32, tick: i32, choice: Choice) -> Self {
        let born = tick - ticks(choice.aged);
        Self {
            at,
            out: None,
            born,
            ends: born + ticks(choice.ends.unwrap_or_else(|| ends_after(seed))),
            cut: None,
            seed,
            piece: None,
        }
    }

    /// A column out of a hole at `at` on a face whose outward normal is
    /// `normal`, in scenery `piece`.
    #[must_use]
    pub fn hole(
        at: [f64; 3],
        normal: [f32; 3],
        piece: usize,
        seed: u32,
        tick: i32,
        choice: Choice,
    ) -> Self {
        Self {
            out: Some(normal),
            piece: Some(piece),
            ..Self::crater(at, seed, tick, choice)
        }
    }

    /// The tick its last puff is left, and the tick its last puff is
    /// gone.
    fn last_left(&self) -> i32 {
        self.cut.map_or(self.ends, |cut| cut.min(self.ends))
    }

    /// Whether any of its puffs can still be drawn at `now`.
    #[must_use]
    pub fn smoking(&self, now: i32) -> bool {
        let gone = self.cut.map_or(self.ends + ticks(LIFE), |cut| {
            (self.ends + ticks(LIFE)).min(cut + ticks(CUT))
        });
        now < gone
    }

    /// **Its puffs at `now`**, each handed to `each` as its place (world),
    /// across, cover and seed, oldest (highest) first; `choice`'s step
    /// between them and its cover at the thickest, `wind` the props' (a
    /// direction in world `x`, `z`).
    pub fn puffs(
        &self,
        now: i32,
        choice: Choice,
        wind: [f32; 2],
        mut each: impl FnMut([f64; 3], f64, f64, u32),
    ) {
        let step_ticks = choice.step * STEPS_PER_SECOND;
        let life = LIFE * STEPS_PER_SECOND;
        let from = (f64::from(now - self.born) - life) / step_ticks;
        let to = f64::from(now.min(self.last_left()) - self.born) / step_ticks;
        if to < 0.0 {
            return;
        }
        #[allow(clippy::cast_possible_truncation)]
        let (from, to) = (from.max(0.0).ceil() as i64, to.floor() as i64);
        let cut = self.cut.map_or(1.0, |c| {
            1.0 - (f64::from(now - c) / STEPS_PER_SECOND / CUT).clamp(0.0, 1.0)
        });
        if cut <= 0.0 {
            return;
        }
        // Its own wander's phases and lean.
        let phase = share(self.seed ^ 0x0057_A4D3) * std::f64::consts::TAU;
        let lean = share(self.seed ^ 0x001E_A400) * std::f64::consts::TAU;
        let ends = f64::from(self.ends);
        for k in from..=to {
            #[allow(clippy::cast_precision_loss)]
            let left = f64::from(self.born) + k as f64 * step_ticks;
            let age = (f64::from(now) - left) / STEPS_PER_SECOND;
            let life_share = age / LIFE;
            if !(0.0..1.0).contains(&life_share) {
                continue;
            }
            // Thinner over the column's last seconds.
            let fading = ((ends - left) / STEPS_PER_SECOND / FADE).clamp(0.0, 1.0);
            let cover =
                choice.cover * cut * fading * (age / 0.3).min(1.0) * (1.0 - life_share).powf(1.5);
            if cover <= 0.004 {
                continue;
            }
            // Gathering its rise (and drifting out of a hole) over its
            // first moments.
            let gathered = GATHER * (1.0 - (-age / GATHER).exp());
            let up = RISE * (age - gathered);
            let away = self.out.map_or([0.0; 3], |n| {
                let out = OUT * gathered / GATHER;
                [
                    f64::from(n[0]) * out,
                    f64::from(n[1]) * out,
                    f64::from(n[2]) * out,
                ]
            });
            let high = life_share * life_share;
            // Its wander turns with its age and, slowly, with the moment it
            // was left, so the column sways rather than standing as one
            // fixed curve.
            let turn = phase + age * 0.6 + left / STEPS_PER_SECOND * 0.25;
            let wander = WANDER * life_share;
            let aside = [
                f64::from(wind[0]) * DRIFT * LIFE * high
                    + wander * turn.cos()
                    + 0.3 * wander * lean.cos(),
                f64::from(wind[1]) * DRIFT * LIFE * high
                    + wander * turn.sin()
                    + 0.3 * wander * lean.sin(),
            ];
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            each(
                [
                    self.at[0] + away[0] + aside[0],
                    self.at[1] + away[1] + up,
                    self.at[2] + away[2] + aside[1],
                ],
                SIZE * (1.0 + (SWELL - 1.0) * life_share.sqrt()),
                cover,
                self.seed ^ (k as u32).wrapping_mul(0x9E37_79B9),
            );
        }
    }
}

/// **The mission's columns**, oldest first, and the levers' choice.
#[derive(Debug, Clone, Default)]
pub struct Columns {
    list: Vec<Column>,
    pub choice: Choice,
}

impl Columns {
    /// None yet, as `choice` says.
    #[must_use]
    pub fn new(choice: Choice) -> Self {
        Self {
            list: Vec::new(),
            choice,
        }
    }

    /// **Add one** at `now`: the ones done let go; none within [`NEAR`] of
    /// one still smoking and not cut; past [`MOST`] still smoking the
    /// oldest of them cut (thinning away over [`CUT`]); past twice that
    /// held, the oldest let go outright.
    pub fn add(&mut self, column: Column, now: i32) {
        self.list.retain(|c| c.smoking(now));
        let near = |c: &Column| {
            c.cut.is_none()
                && (0..3)
                    .map(|i| (c.at[i] - column.at[i]).powi(2))
                    .sum::<f64>()
                    < NEAR * NEAR
                && now < c.ends
        };
        if self.list.iter().any(near) {
            return;
        }
        let uncut = self.list.iter().filter(|c| c.cut.is_none()).count();
        if uncut >= MOST
            && let Some(oldest) = self.list.iter_mut().find(|c| c.cut.is_none())
        {
            oldest.cut = Some(now);
        }
        if self.list.len() >= 2 * MOST {
            self.list.remove(0);
        }
        if traced() {
            println!(
                "crater smoke: a column at ({:.0}, {:.0}, {:.0}){} made at tick {}, ending {:.1} s after ({} held)",
                column.at[0],
                column.at[1],
                column.at[2],
                column
                    .piece
                    .map_or(String::new(), |p| format!(" out of scenery {p}'s hole")),
                column.born,
                f64::from(column.ends - column.born) / STEPS_PER_SECOND,
                self.list.len() + 1,
            );
        }
        self.list.push(column);
    }

    /// **A piece of scenery blown up** takes its holes' columns with it.
    pub fn remove_piece(&mut self, piece: usize) {
        self.list.retain(|c| c.piece != Some(piece));
    }

    /// Every one, from a mission begun again.
    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// Every one held, oldest first (the tests' view).
    #[cfg(test)]
    #[must_use]
    pub fn list(&self) -> &[Column] {
        &self.list
    }

    /// How many are smoking at `now` and not cut.
    #[must_use]
    pub fn smoking(&self, now: i32) -> usize {
        self.list
            .iter()
            .filter(|c| c.cut.is_none() && c.smoking(now))
            .count()
    }

    /// **Every puff at `now`** (see [`Column::puffs`]).
    pub fn puffs(&self, now: i32, wind: [f32; 2], mut each: impl FnMut([f64; 3], f64, f64, u32)) {
        for column in &self.list {
            column.puffs(now, self.choice, wind, &mut each);
        }
    }
}

/// How many columns `MERCS_CRATER_SMOKE_STRESS` asks for; none when unset.
#[must_use]
pub fn stress_count() -> usize {
    std::env::var(STRESS_LEVER)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

/// **The stress's places** (world `x`, `z`): `n` of them ahead of `at`
/// along `ahead` (a unit direction in `x`, `z`), eight a row across 50
/// degrees, the rows from 20 m out and 10 m apart.
#[must_use]
pub fn stress_places(n: usize, at: [f64; 2], ahead: [f64; 2]) -> Vec<[f64; 2]> {
    let heading = ahead[1].atan2(ahead[0]);
    (0..n)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let (i, row) = ((k % 8) as f64, (k / 8) as f64);
            let way = heading + (i / 7.0 - 0.5) * 50f64.to_radians();
            let out = 2_000.0 + row * 1_000.0;
            [at[0] + way.cos() * out, at[1] + way.sin() * out]
        })
        .collect()
}

fn traced() -> bool {
    std::env::var(TRACE_LEVER).is_ok_and(|v| v.trim() == "1")
}

/// **Whether the craters and the holes smoke**: not under
/// `MERCS_CRATER_SMOKE=off`.
#[must_use]
pub fn chosen() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// **[`chosen`], said once on the console** with the levers' choice.
#[must_use]
pub fn announced() -> bool {
    let chosen = chosen();
    if chosen {
        let choice = Choice::from_env();
        let ends = choice.ends.map_or_else(
            || format!("{SHORTEST} to {LONGEST} s after it was made"),
            |e| format!("{e} s after it was made ({ENDS_LEVER})"),
        );
        println!(
            "debris: smoke rising from the craters (all but an LRM's) and the buildings' holes, at most {MOST} at once, each ending {ends}, a puff every {} s covering {} ({STEP_LEVER}, {COVER_LEVER}; ADR 0152; {LEVER}=off for none)",
            choice.step, choice.cover,
        );
    } else {
        println!("debris: no smoke over the craters and the buildings' holes ({LEVER}=off)");
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_tick(seconds: f64) -> i32 {
        ticks(seconds)
    }

    fn puffs(column: &Column, now: i32) -> Vec<([f64; 3], f64, f64, u32)> {
        let mut out = Vec::new();
        column.puffs(
            now,
            Choice::default(),
            [0.0, 0.0],
            |at, across, cover, seed| {
                out.push((at, across, cover, seed));
            },
        );
        out
    }

    /// Every crater but an LRM's smokes.
    #[test]
    fn every_crater_but_the_smallest_smokes() {
        for class in [
            Class::Srm,
            Class::Ac10,
            Class::Ppc,
            Class::Gauss,
            Class::Ac20,
            Class::ArrowIv,
            Class::Torpedo,
        ] {
            assert!(smokes(class), "{class:?}");
        }
        assert!(!smokes(Class::Lrm));
    }

    /// Each end falls between 30 and 60 s, spread across them, the same
    /// for the same seed.
    #[test]
    fn its_end_falls_between_thirty_and_sixty_seconds() {
        let ends: Vec<f64> = (0..2_000u32)
            .map(|s| ends_after(s.wrapping_mul(0x85EB_CA6B)))
            .collect();
        assert!(ends.iter().all(|e| (SHORTEST..LONGEST).contains(e)));
        let early = ends.iter().filter(|e| **e < 40.0).count();
        let late = ends.iter().filter(|e| **e >= 50.0).count();
        assert!((550..780).contains(&early), "{early}");
        assert!((550..780).contains(&late), "{late}");
        assert_eq!(ends_after(77), ends_after(77));
        let column = Column::crater([0.0; 3], 77, 100, Choice::default());
        assert_eq!(column.ends - column.born, ticks(ends_after(77)));
    }

    /// A column rises 10 to 15 m, its puffs left every step for a puff's
    /// life, the oldest highest; thinning over its last seconds and gone a
    /// puff's life after its end.
    #[test]
    fn a_column_rises_and_thins_away_at_its_end() {
        let choice = Choice {
            ends: Some(40.0),
            ..Choice::default()
        };
        let column = Column::crater([0.0, 500.0, 0.0], 9, 0, choice);
        let grown = puffs(&column, at_tick(20.0));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let expected = (LIFE / STEP) as usize;
        assert!(grown.len().abs_diff(expected) <= 3, "{}", grown.len());
        let top = grown.iter().map(|p| p.0[1] - 500.0).fold(0.0, f64::max);
        assert!((1_000.0..1_500.0).contains(&top), "{top}");
        assert!(grown.first().unwrap().0[1] > grown.last().unwrap().0[1]);
        let thickest = |p: &[([f64; 3], f64, f64, u32)]| p.iter().map(|p| p.2).fold(0.0, f64::max);
        let full = thickest(&grown);
        assert!(full > 0.4 && full <= COVER, "{full}");
        // Over its last seconds thinner, and its last puffs rising away
        // after its end.
        let ending = thickest(&puffs(&column, at_tick(39.5)));
        assert!(ending < full * 0.5, "{ending} against {full}");
        let after = puffs(&column, at_tick(42.0));
        assert!(after.iter().all(|p| p.0[1] > 500.0 + 150.0));
        assert!(column.smoking(at_tick(47.0)));
        assert!(!column.smoking(at_tick(48.1)));
        assert!(puffs(&column, at_tick(48.1)).is_empty());
        // None before it was made.
        assert!(puffs(&column, -5).is_empty());
    }

    /// From a hole the puffs drift a metre out along the face's normal,
    /// then rise.
    #[test]
    fn a_holes_smoke_drifts_out_then_rises() {
        let column = Column::hole(
            [0.0, 800.0, 0.0],
            [0.0, 0.0, -1.0],
            3,
            5,
            0,
            Choice::default(),
        );
        let grown = puffs(&column, at_tick(20.0));
        let newest = grown.last().unwrap();
        let oldest = grown.first().unwrap();
        let out = grown[grown.len() - 5];
        assert!(newest.0[2] > -60.0 && newest.0[1] < 820.0, "{newest:?}");
        // Out by a metre (give or take its wander) two seconds on, and
        // high by the end of its life.
        assert!(out.0[2] < -70.0 && out.0[1] > 900.0, "{out:?}");
        assert!(oldest.0[1] > 800.0 + 900.0, "{oldest:?}");
    }

    /// At most 32 smoke at once, the oldest cut first and thinning away;
    /// a piece blown up takes its holes' columns.
    #[test]
    fn at_most_thirty_two_smoke_the_oldest_cut_first() {
        let mut columns = Columns::new(Choice::default());
        for k in 0..40 {
            let now = k * 10;
            columns.add(
                Column::crater(
                    [f64::from(k) * 1_000.0, 0.0, 0.0],
                    1,
                    now,
                    Choice::default(),
                ),
                now,
            );
        }
        assert_eq!(columns.smoking(400), MOST);
        let cut: Vec<_> = columns.list().iter().filter(|c| c.cut.is_some()).collect();
        assert_eq!(cut.len(), 8);
        assert!(cut.iter().all(|c| c.at[0] < 8_000.0));
        // A cut one thins away over two seconds.
        let first = columns.list()[0];
        assert!(!puffs(&first, 300 + at_tick(1.0)).is_empty());
        assert!(!first.smoking(320 + at_tick(CUT)));
        // One within 2 m of one smoking is not made.
        let held = columns.list().len();
        columns.add(
            Column::crater([39_100.0, 0.0, 0.0], 2, 400, Choice::default()),
            400,
        );
        assert_eq!(columns.list().len(), held);
        columns.add(
            Column::crater([39_000.0, 0.0, 300.0], 2, 400, Choice::default()),
            400,
        );
        assert_eq!(columns.list().len(), held + 1);
        let mut holes = Columns::new(Choice::default());
        holes.add(
            Column::hole([0.0; 3], [1.0, 0.0, 0.0], 4, 1, 0, Choice::default()),
            0,
        );
        holes.add(
            Column::hole(
                [0.0, 900.0, 0.0],
                [1.0, 0.0, 0.0],
                5,
                2,
                0,
                Choice::default(),
            ),
            0,
        );
        holes.remove_piece(4);
        assert_eq!(holes.list().len(), 1);
        assert_eq!(holes.list()[0].piece, Some(5));
    }

    /// The levers: a step, a fixed end and an age.
    #[test]
    fn the_aged_lever_grows_a_column_at_once() {
        let choice = Choice {
            aged: 20.0,
            ends: Some(50.0),
            ..Choice::default()
        };
        let column = Column::crater([0.0; 3], 3, 1_000, choice);
        assert_eq!(column.born, 1_000 - ticks(20.0));
        assert_eq!(column.ends, column.born + ticks(50.0));
        assert!(puffs(&column, 1_000).len() >= 18);
    }
}
