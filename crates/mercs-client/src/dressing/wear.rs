//! **The cover trodden, blasted and burnt** (ADR 0209 sections 10 to 12):
//! the mission's record of what the foliage has been through
//! ([`mercs_dressing::wear`]), fed by the frame's events and handed to the
//! device.
//!
//! Three things write it, each behind its own lever:
//!
//! - **a foot coming down or a vehicle driving over** ([`Worn::trodden`],
//!   [`Worn::rolled`], [`TREAD_LEVER`]): the plants under it lie flat and
//!   rise again over twenty seconds;
//! - **weapons fire** ([`Worn::struck`], [`HITS_LEVER`]): a missile's, a
//!   shell's or a PPC's hit clears the cover about it and throws pieces of
//!   it aside; a laser's or a flamer's hit on the ground sets a disc of it
//!   alight, which burns down over twenty seconds;
//! - **a Mech or a vehicle blowing up** (the same, [`BLASTS_LEVER`]): the
//!   cover nearest is blasted clear and a ring of it round that set alight.
//!
//! Nothing here is read by the simulation, and nothing goes over the wire:
//! each client draws the wear of the events it already draws.

use std::collections::HashMap;

use mercs_dressing::wear::{Look, REACH, Wear};
use mercs_render::device::PlumeKind;

/// **`MERCS_FOLIAGE_TREAD=off`**: the cover is not flattened underfoot.
pub const TREAD_LEVER: &str = "MERCS_FOLIAGE_TREAD";
/// **`MERCS_FOLIAGE_HITS=off`**: weapons fire neither clears nor lights it.
pub const HITS_LEVER: &str = "MERCS_FOLIAGE_HITS";
/// **`MERCS_FOLIAGE_BLASTS=off`**: an exploding Mech or vehicle neither
/// clears nor lights it.
pub const BLASTS_LEVER: &str = "MERCS_FOLIAGE_BLASTS";

fn on(lever: &str) -> bool {
    !std::env::var(lever).is_ok_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "no" | "false"
        )
    })
}

/// Whether feet and vehicles flatten the cover: [`TREAD_LEVER`] not off.
#[must_use]
pub fn tread_chosen() -> bool {
    on(TREAD_LEVER)
}

/// How far past a sole's edge the cover is pressed flat, world units.
const TREAD_MARGIN: f64 = 60.0;
/// How far a vehicle goes between the stamps of its box, world units.
const ROLL_STEP: f64 = 100.0;
/// A crater's clearing over its bowl's radius, and what is added to it
/// (world units).
const CRATER_CLEAR: (f64, f64) = (1.6, 60.0);
/// The disc a laser's hit sets alight, by its size (large, medium, small),
/// and a flamer's, world units.
const LASER_BURN: [f64; 3] = [400.0, 300.0, 220.0];
const FLAMER_BURN: f64 = 300.0;
/// A death's clearing and its burning ring's reach, over its fireball's
/// width.
const DEATH_CLEAR: f64 = 0.5;
const DEATH_BURN: f64 = 1.3;
/// The most flames drawn at once; past it the oldest go out. (On the GTX
/// 960 a flame in view costs about 0.03 ms: 64 of them faced close would
/// be 2 ms of the frame.)
const FLAMES_MOST: usize = 32;
/// One flame to so much burning cover (world units squared), and the
/// fewest and most a fire lights.
const FLAME_AREA: f64 = 90_000.0;
const FLAMES_A_FIRE: (usize, usize) = (2, 12);
/// The places a disc is asked at for its share of standing cover.
const SHARE_PLACES: u32 = 16;
/// The cover's pieces thrown to a square metre of standing cover cleared,
/// and the fewest and most a clearing throws.
const PIECES_A_METRE: f64 = 0.45;
const PIECES: (u32, u32) = (3, 28);

/// **What struck the cover**, as the debris reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Struck {
    /// A heavy hit's crater (or a small shell's burst), its bowl's radius
    /// (world units).
    Crater { radius: f64 },
    /// A laser's hit on the ground: 0 large, 1 medium, 2 small.
    Laser { size: usize },
    /// A flamer's or an inferno's fire on the ground.
    Flamer,
    /// A Mech or a vehicle blowing up, its fireball across.
    Death { width: f64 },
}

/// **One strike on the cover**: where on the ground, what, and the tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    pub at: [f64; 3],
    pub what: Struck,
    pub tick: i32,
}

/// **The cover's pieces a clearing throws** (ADR 0209 section 11), for
/// the debris to fly: from within `reach` of `at`, so many, in the
/// leaves' colour there (sRGB, 0 to 1), at the strike's tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thrown {
    pub at: [f64; 3],
    pub reach: f64,
    pub count: u32,
    pub leaf: [f32; 3],
    pub tick: i32,
}

/// **What a strike is told of the ground**: its height at `(x, z)` (the
/// highest under the third), whether a plant may stand at a place (the
/// scatter's mask: not on a road, a pad or a structure), and the leaves'
/// colour there.
pub struct Ground<'a> {
    pub height: &'a dyn Fn(f64, f64, f64) -> f64,
    pub stands: &'a dyn Fn(f64, f64) -> bool,
    pub leaf: &'a dyn Fn(f64, f64) -> [f32; 3],
}

/// One flame over burning cover: its foot, when it catches and goes out
/// (seconds of the mission), and its seed.
#[derive(Debug, Clone, Copy)]
struct Flame {
    at: [f64; 3],
    from: f64,
    until: f64,
    seed: u32,
}

/// **The mission's wear**, and the fires burning in it.
pub(super) struct Worn {
    wear: Wear,
    flames: Vec<Flame>,
    /// Where each vehicle's box was last stamped.
    rolled: HashMap<usize, [f64; 2]>,
    tread: bool,
    hits: bool,
    blasts: bool,
    /// The clock at the last upkeep.
    last: f64,
    /// Events taken, by kind, for the run's line: footfalls, vehicles'
    /// stamps, clearings, lasers' and flamers' fires, deaths, and the
    /// pieces thrown.
    tally: [u64; 6],
    /// The most flames burning at one frame.
    most: usize,
}

impl Default for Worn {
    fn default() -> Self {
        Worn {
            wear: Wear::new(mercs_dressing::wear::look()),
            flames: Vec::new(),
            rolled: HashMap::new(),
            tread: on(TREAD_LEVER),
            hits: on(HITS_LEVER),
            blasts: on(BLASTS_LEVER),
            last: f64::NEG_INFINITY,
            tally: [0; 6],
            most: 0,
        }
    }
}

/// A place's hash, 0 to 1.
fn unit(seed: u32, k: u32, channel: u32) -> f64 {
    let mut h = seed
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(k.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(channel.wrapping_mul(0xC2B2_AE35));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    f64::from(h & 0xFFFF) / 65_536.0
}

impl Worn {
    /// Whether anything writes the wear (any of the three levers on).
    pub fn any(&self) -> bool {
        self.tread || self.hits || self.blasts
    }

    /// The looks' scales ([`Look`]).
    fn look(&self) -> Look {
        self.wear.look()
    }

    /// **A foot came down** at `at` (world `x`, `z`) at `seconds` of the
    /// mission: its sole's length along `along`, `half` its half length
    /// and half width.
    pub fn trodden(&mut self, at: [f64; 2], along: [f32; 2], half: [f32; 2], seconds: f64) {
        if !self.tread {
            return;
        }
        self.tally[0] += 1;
        self.wear.tread(
            at,
            along.map(f64::from),
            half.map(|h| f64::from(h) + TREAD_MARGIN),
            seconds,
        );
    }

    /// **A vehicle on the ground** at `at`, its box's length along `along`
    /// and `half` its half length and half width: the cover under it lies
    /// flat, stamped again each [`ROLL_STEP`] it goes.
    pub fn rolled(
        &mut self,
        actor: usize,
        at: [f64; 2],
        along: [f64; 2],
        half: [f64; 2],
        seconds: f64,
    ) {
        if !self.tread {
            return;
        }
        if self
            .rolled
            .get(&actor)
            .is_some_and(|last| (last[0] - at[0]).hypot(last[1] - at[1]) < ROLL_STEP)
        {
            return;
        }
        // Where it stood when the mission began is not stamped: only where
        // it has driven.
        if self.rolled.insert(actor, at).is_some() {
            self.tally[1] += 1;
            self.wear.tread(at, along, half, seconds);
        }
    }

    /// **The share of a disc that standing cover fills**, `inner` to
    /// `radius` out from `at` at `seconds`: where the field grows cover,
    /// a plant may stand and nothing has cleared or burnt it.
    fn standing(
        &self,
        at: [f64; 3],
        inner: f64,
        radius: f64,
        seconds: f64,
        seed: u32,
        ground: &Ground<'_>,
    ) -> f64 {
        let stood = (0..SHARE_PLACES)
            .filter(|&k| {
                let out = inner + (radius - inner).max(0.0) * unit(seed, k, 11).sqrt();
                let turn = unit(seed, k, 12) * std::f64::consts::TAU;
                let (x, z) = (at[0] + out * turn.cos(), at[2] + out * turn.sin());
                mercs_dressing::foliage::cover(x, z) >= 0.5
                    && !self.wear.spent(x, z, seconds)
                    && (ground.stands)(x, z)
            })
            .count();
        #[allow(clippy::cast_precision_loss)]
        {
            stood as f64 / f64::from(SHARE_PLACES)
        }
    }

    /// **The cover blasted clear** within `radius` of `at` at `tick`: the
    /// record, and the pieces of what stood there to throw.
    #[allow(clippy::too_many_arguments)]
    fn blast(
        &mut self,
        at: [f64; 3],
        radius: f64,
        tick: i32,
        seconds: f64,
        seed: u32,
        scorched: bool,
        ground: &Ground<'_>,
    ) -> Option<Thrown> {
        let share = self.standing(at, 0.0, radius, seconds, seed, ground);
        self.wear.clear([at[0], at[2]], radius, seconds, scorched);
        let metres = std::f64::consts::PI * radius * radius / 1.0e4 * share;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = (metres * PIECES_A_METRE).round() as u32;
        (share > 0.1).then(|| {
            let count = count.clamp(PIECES.0, PIECES.1);
            self.tally[5] += u64::from(count);
            Thrown {
                at,
                reach: radius,
                count,
                leaf: (ground.leaf)(at[0], at[2]),
                tick,
            }
        })
    }

    /// **The cover set alight** from `inner` to `radius` out from `at` at
    /// `seconds`: the record, and flames over the cover that catches.
    fn light(
        &mut self,
        at: [f64; 3],
        inner: f64,
        radius: f64,
        seconds: f64,
        seed: u32,
        ground: &Ground<'_>,
    ) {
        let look = self.look();
        let area = std::f64::consts::PI * (radius * radius - inner * inner);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted = ((area / FLAME_AREA) as usize).clamp(FLAMES_A_FIRE.0, FLAMES_A_FIRE.1);
        let mut lit = 0usize;
        // More places than flames: only where cover stands and has not gone.
        #[allow(clippy::cast_possible_truncation)]
        for k in 0..(wanted * 4) as u32 {
            if lit >= wanted {
                break;
            }
            let out = inner + (radius * 0.85 - inner).max(0.0) * unit(seed, k, 1).sqrt();
            let turn = unit(seed, k, 2) * std::f64::consts::TAU;
            let (x, z) = (at[0] + out * turn.cos(), at[2] + out * turn.sin());
            if mercs_dressing::foliage::cover(x, z) < 0.5
                || self.wear.spent(x, z, seconds)
                || !(ground.stands)(x, z)
            {
                continue;
            }
            let from = seconds + (out - inner).max(0.0) / look.spread + 0.4 + unit(seed, k, 3);
            self.flames.push(Flame {
                at: [x, (ground.height)(x, z, at[1] + 400.0), z],
                from,
                until: from + look.burn * (0.6 + 0.25 * unit(seed, k, 4)),
                seed: seed ^ k.wrapping_mul(0x00F0_11A6),
            });
            lit += 1;
        }
        let excess = self.flames.len().saturating_sub(FLAMES_MOST);
        self.flames.drain(..excess);
        self.wear.burn([at[0], at[2]], inner, radius, seconds);
    }

    /// **The step's strikes on the cover**, each at its tick's seconds
    /// (`per_second` ticks a second). The pieces of cover its clearings
    /// throw are handed back for the debris to fly.
    pub fn struck(
        &mut self,
        strikes: &[Strike],
        per_second: f64,
        ground: &Ground<'_>,
    ) -> Vec<Thrown> {
        let look = self.look();
        let mut thrown = Vec::new();
        for strike in strikes {
            let seconds = f64::from(strike.tick) / per_second;
            let at = strike.at;
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            let seed = (strike.tick as u32).wrapping_mul(0x9E37_79B9)
                ^ (at[0] as i64 as u32).wrapping_mul(0x85EB_CA6B)
                ^ (at[2] as i64 as u32);
            match strike.what {
                Struck::Crater { radius } if self.hits => {
                    self.tally[2] += 1;
                    let radius = (radius * CRATER_CLEAR.0 + CRATER_CLEAR.1) * look.clear;
                    thrown.extend(self.blast(
                        at,
                        radius,
                        strike.tick,
                        seconds,
                        seed,
                        false,
                        ground,
                    ));
                }
                Struck::Laser { size } if self.hits => {
                    self.tally[3] += 1;
                    let radius = LASER_BURN[size.min(2)] * look.fire;
                    self.light(at, 0.0, radius, seconds, seed, ground);
                }
                Struck::Flamer if self.hits => {
                    self.tally[3] += 1;
                    self.light(at, 0.0, FLAMER_BURN * look.fire, seconds, seed, ground);
                }
                Struck::Death { width } if self.blasts => {
                    self.tally[4] += 1;
                    let clear = width * DEATH_CLEAR * look.clear;
                    thrown.extend(self.blast(at, clear, strike.tick, seconds, seed, true, ground));
                    let ring = (width * DEATH_BURN * look.fire).max(clear);
                    self.light(at, clear * 0.9, ring, seconds, seed, ground);
                }
                _ => {}
            }
        }
        thrown
    }

    /// **A frame's upkeep** at `seconds`, the camera's eye at `eye`
    /// ([`Wear::frame`]); a mission begun again puts every fire out.
    pub fn upkeep(&mut self, seconds: f64, eye: [f64; 3]) {
        if seconds + 1.0 < self.last {
            self.flames.clear();
            self.rolled.clear();
        }
        self.last = seconds;
        self.flames.retain(|f| f.until > seconds);
        self.most = self.most.max(self.burning(seconds));
        self.wear.frame(seconds, [eye[0], eye[2]]);
    }

    /// The device's window was made anew.
    pub fn forget_plants(&mut self) {
        self.wear.forget_plants();
    }

    /// The plants' slots to write this frame.
    pub fn plants(&mut self) -> Vec<([u32; 2], Vec<u16>)> {
        self.wear.plants()
    }

    /// The ground's slots to write this frame.
    pub fn ground(&mut self) -> Vec<([u32; 2], Vec<u8>)> {
        self.wear.ground()
    }

    /// **The plants' terms** at `seconds` ([`mercs_render::device::FoliageTerms::wear`]):
    /// the clock past the stamps' zero, the spring's and the burn's
    /// seconds, and the reach; none (a reach of 0) with every lever off.
    pub fn terms(&self, seconds: f64) -> [f32; 4] {
        if !self.any() {
            return [0.0; 4];
        }
        let look = self.look();
        #[allow(clippy::cast_possible_truncation)]
        [
            (seconds - self.wear.epoch()) as f32,
            look.spring as f32,
            look.burn as f32,
            REACH as f32,
        ]
    }

    /// The flames burning at `seconds` (an instrument's count).
    pub fn burning(&self, seconds: f64) -> usize {
        self.flames
            .iter()
            .filter(|f| f.from <= seconds && f.until > seconds)
            .count()
    }

    /// **The fires' plumes** at `seconds`, world axes, unplaced:
    /// `(base, width, height, kind, seed)`, as the trees' are
    /// ([`super::Dressing::fires`]). A flame catches over a second and a
    /// half and dies down over its last four; its smoke is its plume's own.
    pub fn fires(&self, seconds: f64) -> Vec<([f64; 3], f32, f32, PlumeKind, u32)> {
        let mut out = Vec::new();
        for flame in &self.flames {
            if seconds < flame.from {
                continue;
            }
            let size = ((seconds - flame.from) / 1.5).min(1.0)
                * ((flame.until - seconds) / 4.0).clamp(0.0, 1.0);
            if size <= 0.02 {
                continue;
            }
            let height = (260.0 + 160.0 * unit(flame.seed, 0, 7)) * size;
            #[allow(clippy::cast_possible_truncation)]
            out.push((
                [flame.at[0], flame.at[1] - height * 0.1, flame.at[2]],
                ((170.0 + 90.0 * unit(flame.seed, 0, 8)) * size) as f32,
                height as f32,
                PlumeKind::Fire,
                flame.seed,
            ));
        }
        out
    }

    /// The run's line.
    pub fn census(&self) -> Option<String> {
        let [tread, rolled, clearings, fires, deaths, pieces] = self.tally;
        (self.tally.iter().sum::<u64>() > 0).then(|| {
            format!(
                "dressing: the foliage's wear: {tread} footfalls, {rolled} vehicles' stamps, {clearings} clearings throwing {pieces} pieces, {fires} lasers' and flamers' fires, {deaths} deaths' blasts; at most {} flames at one frame; {} blocks recorded at the end",
                self.most,
                self.wear.blocks()
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground that is flat, with a plant wherever the field grows cover.
    fn open() -> Ground<'static> {
        Ground {
            height: &|_, _, _| 0.0,
            stands: &|_, _| true,
            leaf: &|_, _| [0.2, 0.4, 0.1],
        }
    }

    /// The same ground paved: no plant may stand anywhere.
    fn paved() -> Ground<'static> {
        Ground {
            stands: &|_, _| false,
            ..open()
        }
    }

    /// A place the field covers, well inside its patch, found by walking.
    fn covered() -> [f64; 3] {
        let round = [
            (0.0, 0.0),
            (300.0, 0.0),
            (-300.0, 0.0),
            (0.0, 300.0),
            (0.0, -300.0),
        ];
        for k in 0..4_000 {
            let (x, z) = (f64::from(k % 64) * 500.0, f64::from(k / 64) * 500.0);
            if round
                .iter()
                .all(|(dx, dz)| mercs_dressing::foliage::cover(x + dx, z + dz) > 0.9)
            {
                return [x, 0.0, z];
            }
        }
        panic!("no covered place found");
    }

    fn worn() -> Worn {
        Worn {
            wear: Wear::new(Look::BUILT),
            flames: Vec::new(),
            rolled: HashMap::new(),
            tread: true,
            hits: true,
            blasts: true,
            last: f64::NEG_INFINITY,
            tally: [0; 6],
            most: 0,
        }
    }

    #[test]
    fn a_crater_in_cover_clears_it_and_throws_its_pieces_once() {
        let mut worn = worn();
        let at = covered();
        let strike = Strike {
            at,
            what: Struck::Crater { radius: 120.0 },
            tick: 1_810,
        };
        let thrown = worn.struck(&[strike], 181.0, &open());
        assert_eq!(thrown.len(), 1);
        assert!(thrown[0].count >= PIECES.0 && thrown[0].count <= PIECES.1);
        assert_eq!(thrown[0].leaf, [0.2, 0.4, 0.1]);
        assert!(worn.wear.spent(at[0], at[2], 10.0));
        // A smaller hit inside the cleared place has nothing left to throw.
        let again = Strike {
            what: Struck::Crater { radius: 40.0 },
            tick: 2_000,
            ..strike
        };
        assert!(worn.struck(&[again], 181.0, &open()).is_empty());
        // And none where no plant may stand (a road, a pad).
        let mut bare = self::worn();
        assert!(bare.struck(&[strike], 181.0, &paved()).is_empty());
    }

    #[test]
    fn a_laser_lights_flames_only_where_cover_stands_and_they_go_out() {
        let mut worn = worn();
        let at = covered();
        let strike = Strike {
            at,
            what: Struck::Laser { size: 0 },
            tick: 1_810,
        };
        assert!(worn.struck(&[strike], 181.0, &open()).is_empty());
        // Every flame has caught by six seconds on (the fire's edge, then a
        // moment each), and none is out before twelve.
        assert!(worn.burning(16.0) >= FLAMES_A_FIRE.0);
        assert!(!worn.fires(16.0).is_empty());
        // Burnt down: no flame is left, and the place is spent.
        worn.upkeep(60.0, at);
        assert_eq!(worn.burning(60.0), 0);
        assert!(worn.wear.spent(at[0], at[2], 60.0));
        // On a pad the same hit lights nothing.
        let mut bare = self::worn();
        bare.struck(&[strike], 181.0, &paved());
        assert_eq!(bare.burning(16.0), 0);
    }

    #[test]
    fn each_lever_off_takes_only_its_own() {
        let at = covered();
        let strikes = [
            Strike {
                at,
                what: Struck::Death { width: 1_400.0 },
                tick: 181,
            },
            Strike {
                at: [at[0] + 5_000.0, 0.0, at[2]],
                what: Struck::Crater { radius: 120.0 },
                tick: 181,
            },
        ];
        let mut no_hits = Worn {
            hits: false,
            ..worn()
        };
        no_hits.struck(&strikes, 181.0, &open());
        assert_eq!([no_hits.tally[2], no_hits.tally[4]], [0, 1]);
        let mut no_blasts = Worn {
            blasts: false,
            ..worn()
        };
        no_blasts.struck(&strikes, 181.0, &open());
        assert_eq!([no_blasts.tally[2], no_blasts.tally[4]], [1, 0]);
        let mut no_tread = Worn {
            tread: false,
            ..worn()
        };
        no_tread.trodden([0.0, 0.0], [0.0, 1.0], [200.0, 100.0], 1.0);
        no_tread.rolled(3, [0.0, 0.0], [0.0, 1.0], [300.0, 150.0], 1.0);
        no_tread.rolled(3, [500.0, 0.0], [0.0, 1.0], [300.0, 150.0], 2.0);
        assert_eq!(no_tread.wear.blocks(), 0);
    }

    #[test]
    fn a_vehicle_flattens_where_it_drives_not_where_it_stood() {
        let mut worn = worn();
        worn.rolled(7, [800.0, 800.0], [0.0, 1.0], [300.0, 150.0], 1.0);
        assert_eq!(worn.wear.blocks(), 0);
        // Not until it has gone a stamp's step.
        worn.rolled(7, [800.0, 850.0], [0.0, 1.0], [300.0, 150.0], 1.2);
        assert_eq!(worn.tally[1], 0);
        worn.rolled(7, [800.0, 950.0], [0.0, 1.0], [300.0, 150.0], 1.5);
        assert_eq!(worn.tally[1], 1);
        assert_eq!(worn.wear.blocks(), 1);
    }
}
