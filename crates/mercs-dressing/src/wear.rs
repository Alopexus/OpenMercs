//! **What the cover has been through** (ADR 0209 sections 10 to 12): where
//! it was trodden, blasted clear and set alight this mission, and when.
//!
//! A plant has no state a frame can change (its cell is made once and held
//! on the device), so the state lies over the ground instead, in the
//! foliage field's own texels (half a metre, [`crate::foliage::SIDE`] a
//! side over [`crate::foliage::WRAP`]), **as times, not amounts**: a texel
//! holds when it was last trodden and when it caught fire or was cleared.
//! The plants' vertex stage reads the texel under a plant's foot and turns
//! the times into a pose from the frame's clock (flat, then rising; alight,
//! then burnt down), so nothing is written while a plant springs back or
//! burns. Only an event writes: the few blocks a footprint, a crater or a
//! blast's ring touches.
//!
//! **Kept by place, shown by window.** The record is kept by the ground's
//! true blocks ([`BLOCK`] texels a side) for the whole mission. The device
//! holds a torus of [`SLOTS`] by [`SLOTS`] blocks about the eye; a slot
//! shows the one true block of its residue nearest the eye, and is written
//! again when the eye's walk brings another into its place. So a stamp is
//! never seen 640 m from where it was made, and a place burnt and left is
//! burnt when the player comes back.
//!
//! Two layouts leave here: the plants' ([`Wear::plants`], two `u16` a
//! texel, never filtered) and the ground's ([`Wear::ground`], the field's
//! byte with how bare and how charred the ground is beside it, with its
//! levels, in the window the ground's shader already reads).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::foliage::{SIDE, WRAP};

/// A block's texels a side, and the window's blocks a side.
pub const BLOCK: usize = 32;
pub const SLOTS: usize = SIDE / BLOCK;
/// A texel's side, world units.
pub const TEXEL: f64 = WRAP / SIDE as f64;
/// A block's side, world units.
const SPAN: f64 = TEXEL * BLOCK as f64;
const TEXELS: usize = BLOCK * BLOCK;

/// **How far from the eye the window is read**, world units: the window
/// reaches half the wrap either way from the eye's block, less a block
/// (the slots change when the eye crosses one). Past it the plants stand
/// and the ground is as it grew.
pub const REACH: f64 = 29_000.0;

/// The seconds one step of a stamp is.
pub const STEP: f64 = 0.1;
/// The second stamp's top bit: cleared at its time, not alight from it.
pub const CLEARED: u16 = 0x8000;
/// The seconds the stamps' zero may fall behind the clock before it is
/// moved up (a 15-bit stamp holds 3,276 s), and how far behind the clock
/// it is put: anything older is long over.
const EPOCH_MOST: f64 = 3_000.0;
const EPOCH_BEHIND: f64 = 120.0;

/// **How long each lasts**, seconds: a trodden plant's spring back, a
/// burning plant's burn, and how fast a fire's edge runs out from where it
/// was lit (world units a second). And the looks beside them: the share of
/// its height a trodden plant loses (the owner, 2026-11-16: "leave them
/// about a quarter of their height"), and the fires' and the clearings'
/// radii over the built. Looks, not derivations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub spring: f64,
    pub burn: f64,
    pub spread: f64,
    pub flat: f64,
    pub fire: f64,
    pub clear: f64,
}

impl Look {
    pub const BUILT: Look = Look {
        spring: 20.0,
        burn: 20.0,
        spread: 150.0,
        flat: 0.75,
        fire: 1.0,
        clear: 1.0,
    };

    /// The look with [`crate::foliage::TUNE_LEVER`]'s words over it:
    /// `spring=` and `burn=` (seconds), `spread=` (metres a second),
    /// `flat=` (0 to 1), `fire=` and `clear=` (the radii's scales); the
    /// rest are the ground's and the plants'.
    #[must_use]
    pub fn with(mut self, text: &str) -> Look {
        for part in text.split(',') {
            let Some((key, value)) = part.split_once('=') else {
                continue;
            };
            let Ok(v) = value.trim().parse::<f64>() else {
                continue;
            };
            match key.trim() {
                "spring" => self.spring = v.clamp(1.0, 300.0),
                "burn" => self.burn = v.clamp(1.0, 300.0),
                "spread" => self.spread = v.clamp(0.1, 50.0) * 100.0,
                "flat" => self.flat = v.clamp(0.0, 1.0),
                "fire" => self.fire = v.clamp(0.0, 4.0),
                "clear" => self.clear = v.clamp(0.0, 4.0),
                _ => {}
            }
        }
        self
    }
}

/// The wear's look, [`crate::foliage::TUNE_LEVER`] read once.
#[must_use]
pub fn look() -> Look {
    static LOOK: std::sync::OnceLock<Look> = std::sync::OnceLock::new();
    *LOOK.get_or_init(|| {
        std::env::var(crate::foliage::TUNE_LEVER)
            .map_or(Look::BUILT, |text| Look::BUILT.with(&text))
    })
}

/// What a texel's second time is of.
const NONE: u8 = 0;
const ALIGHT: u8 = 1;
const GONE: u8 = 2;
/// Cleared by a blast that scorched the ground it bared.
const SCORCHED: u8 = 3;

/// One true block's record: each texel's tread, its fire's or its
/// clearing's time (seconds of the mission), and which the second is.
struct Block {
    tread: Box<[f32; TEXELS]>,
    fire: Box<[f32; TEXELS]>,
    kind: Box<[u8; TEXELS]>,
}

impl Block {
    fn new() -> Block {
        Block {
            tread: Box::new([f32::NEG_INFINITY; TEXELS]),
            fire: Box::new([0.0; TEXELS]),
            kind: Box::new([NONE; TEXELS]),
        }
    }
}

type Key = (i64, i64);

/// **The mission's record**, and what of it the device holds.
pub struct Wear {
    look: Look,
    blocks: HashMap<Key, Block>,
    /// The blocks changed since they were last laid out for the device.
    dirty: HashSet<Key>,
    /// The blocks with a fire still burning, each until when: their ground
    /// is laid out again as it chars.
    burning: HashMap<Key, f64>,
    /// The true block each slot of the device's window holds; none, blank.
    slots: Vec<Option<Key>>,
    /// The eye's block at the last frame.
    eye: Option<Key>,
    epoch: f64,
    /// When the burning ground was last laid out, and the clock at the
    /// last frame.
    charred: f64,
    last: f64,
    /// The slots to hand the device, by their place in the window.
    plants: BTreeMap<usize, Vec<u16>>,
    ground: BTreeMap<usize, Vec<u8>>,
}

/// A texel's hash, 0 to 1: a disc's ragged rim and a fire's catching.
fn hash(i: i64, j: i64, salt: u64) -> f64 {
    #[allow(clippy::cast_sign_loss)]
    let mut h = (i as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((j as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
        .wrapping_add(salt.wrapping_mul(0x1656_67B1_9E37_79F9));
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    #[allow(clippy::cast_precision_loss)]
    {
        (h & 0xFFFF) as f64 / 65_536.0
    }
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Wear {
    #[must_use]
    pub fn new(look: Look) -> Wear {
        Wear {
            look,
            blocks: HashMap::new(),
            dirty: HashSet::new(),
            burning: HashMap::new(),
            slots: vec![None; SLOTS * SLOTS],
            eye: None,
            epoch: 0.0,
            charred: f64::NEG_INFINITY,
            last: f64::NEG_INFINITY,
            plants: BTreeMap::new(),
            ground: BTreeMap::new(),
        }
    }

    /// The stamps' zero, seconds of the mission: the device's clock is the
    /// mission's less this.
    #[must_use]
    pub fn epoch(&self) -> f64 {
        self.epoch
    }

    #[must_use]
    pub fn look(&self) -> Look {
        self.look
    }

    /// The blocks recorded (an instrument's count).
    #[must_use]
    pub fn blocks(&self) -> usize {
        self.blocks.len()
    }

    /// The device's window was made anew: every slot is blank there.
    pub fn forget_plants(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
        self.eye = None;
        self.plants.clear();
        self.ground.clear();
    }

    /// Every texel whose centre `inside` takes, among those within `reach`
    /// of `at` (world units): its block and index, and its centre.
    fn each(
        &mut self,
        at: [f64; 2],
        reach: f64,
        mut inside: impl FnMut(i64, i64, f64, f64) -> bool,
        mut write: impl FnMut(&mut Block, usize, i64, i64, f64, f64),
    ) {
        #[allow(clippy::cast_possible_truncation)]
        let span =
            |v: f64| ((v - reach) / TEXEL).floor() as i64..=((v + reach) / TEXEL).floor() as i64;
        let side = BLOCK as i64;
        for j in span(at[1]) {
            for i in span(at[0]) {
                #[allow(clippy::cast_precision_loss)]
                let (x, z) = ((i as f64 + 0.5) * TEXEL, (j as f64 + 0.5) * TEXEL);
                if !inside(i, j, x, z) {
                    continue;
                }
                let key = (i.div_euclid(side), j.div_euclid(side));
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let index = (j.rem_euclid(side) * side + i.rem_euclid(side)) as usize;
                let block = self.blocks.entry(key).or_insert_with(Block::new);
                write(block, index, i, j, x, z);
                self.dirty.insert(key);
            }
        }
    }

    /// **A foot came down** at `at` (world `x`, `z`), its sole's length
    /// along `along` (a unit vector) and `half` its half length and half
    /// width (world units), at `seconds` of the mission.
    pub fn tread(&mut self, at: [f64; 2], along: [f64; 2], half: [f64; 2], seconds: f64) {
        let reach = half[0].hypot(half[1]);
        #[allow(clippy::cast_possible_truncation)]
        let stamp = seconds as f32;
        self.each(
            at,
            reach,
            |_, _, x, z| {
                let (dx, dz) = (x - at[0], z - at[1]);
                let (u, v) = (dx * along[0] + dz * along[1], dx * along[1] - dz * along[0]);
                (u / half[0]).powi(2) + (v / half[1]).powi(2) <= 1.0
            },
            |block, index, _, _, _, _| block.tread[index] = block.tread[index].max(stamp),
        );
    }

    /// **A blast cleared the cover** within `radius` of `at` at `seconds`:
    /// its rim ragged by the texel. `scorched`, the ground it bared is
    /// charred too (an explosion's; a crater draws its own scorch).
    pub fn clear(&mut self, at: [f64; 2], radius: f64, seconds: f64, scorched: bool) {
        #[allow(clippy::cast_possible_truncation)]
        let stamp = seconds as f32;
        let burn = self.look.burn;
        self.each(
            at,
            radius * 1.15,
            |i, j, x, z| (x - at[0]).hypot(z - at[1]) < radius * (0.85 + 0.3 * hash(i, j, 1)),
            |block, index, _, _, _, _| {
                // What has burnt to the ground stays burnt.
                if block.kind[index] == ALIGHT && f64::from(block.fire[index]) + burn < seconds {
                    return;
                }
                if block.kind[index] == NONE || block.kind[index] == ALIGHT {
                    block.fire[index] = stamp;
                    block.kind[index] = GONE;
                }
                if scorched {
                    block.kind[index] = SCORCHED;
                }
            },
        );
    }

    /// **The cover caught fire** from `inner` to `radius` out from `at` at
    /// `seconds`: each texel alight when the fire's edge reaches it
    /// ([`Look::spread`]), a little sooner or later by the texel.
    pub fn burn(&mut self, at: [f64; 2], inner: f64, radius: f64, seconds: f64) {
        let look = self.look;
        let mut last = seconds;
        let mut touched = Vec::new();
        self.each(
            at,
            radius * 1.15,
            |i, j, x, z| (x - at[0]).hypot(z - at[1]) < radius * (0.85 + 0.3 * hash(i, j, 2)),
            |block, index, i, j, x, z| {
                let out = ((x - at[0]).hypot(z - at[1]) - inner).max(0.0);
                let catches = seconds + out / look.spread + hash(i, j, 3) * 1.5;
                #[allow(clippy::cast_possible_truncation)]
                let catches32 = catches as f32;
                let free = block.kind[index] == NONE
                    || (block.kind[index] == ALIGHT && block.fire[index] > catches32);
                if free {
                    block.kind[index] = ALIGHT;
                    block.fire[index] = catches32;
                    last = last.max(catches);
                    touched.push((i.div_euclid(BLOCK as i64), j.div_euclid(BLOCK as i64)));
                }
            },
        );
        for key in touched {
            let until = self.burning.entry(key).or_insert(last);
            *until = until.max(last + look.burn + 1.0);
        }
    }

    /// Whether the cover at `(x, z)` is gone or going at `seconds`: cleared,
    /// or alight (burnt or burning).
    #[must_use]
    pub fn spent(&self, x: f64, z: f64, seconds: f64) -> bool {
        #[allow(clippy::cast_possible_truncation)]
        let (i, j) = ((x / TEXEL).floor() as i64, (z / TEXEL).floor() as i64);
        let side = BLOCK as i64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = (j.rem_euclid(side) * side + i.rem_euclid(side)) as usize;
        self.blocks
            .get(&(i.div_euclid(side), j.div_euclid(side)))
            .is_some_and(|b| b.kind[index] != NONE && f64::from(b.fire[index]) <= seconds)
    }

    /// The slot of the window a true block falls in.
    fn slot((bx, bz): Key) -> usize {
        let n = SLOTS as i64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            (bz.rem_euclid(n) * n + bx.rem_euclid(n)) as usize
        }
    }

    /// The true block a slot shows from the eye's block `eye`: of its
    /// residue, the one within half the window of the eye.
    fn shown(slot: usize, eye: Key) -> Key {
        let n = SLOTS as i64;
        let (sx, sz) = ((slot % SLOTS) as i64, (slot / SLOTS) as i64);
        let near = |s: i64, e: i64| e + (s - e + n / 2).rem_euclid(n) - n / 2;
        (near(sx, eye.0), near(sz, eye.1))
    }

    /// A stamp for `seconds`: its steps past the epoch, from 1 (0 is none).
    fn stamp(&self, seconds: f64, most: u16) -> u16 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            (((seconds - self.epoch) / STEP).floor() + 1.0).clamp(1.0, f64::from(most)) as u16
        }
    }

    /// A block as the plants read it: two `u16` a texel, the tread's stamp
    /// and the fire's or the clearing's ([`CLEARED`]).
    fn plants_of(&self, block: &Block, now: f64) -> Vec<u16> {
        let mut out = Vec::with_capacity(TEXELS * 2);
        for k in 0..TEXELS {
            let tread = f64::from(block.tread[k]);
            out.push(if now - tread < self.look.spring + 1.0 {
                self.stamp(tread, u16::MAX)
            } else {
                0
            });
            out.push(match block.kind[k] {
                ALIGHT => self.stamp(f64::from(block.fire[k]), CLEARED - 1),
                GONE | SCORCHED => self.stamp(f64::from(block.fire[k]), CLEARED - 1) | CLEARED,
                _ => 0,
            });
        }
        out
    }

    /// **How bare and how charred** a texel's ground is at `now`, 0 to 1:
    /// a clearing bares it at once; a fire chars it and bares it as the
    /// plants burn down.
    fn ground_of(&self, kind: u8, at: f32, now: f64) -> (f64, f64) {
        let age = now - f64::from(at);
        if kind == NONE || age < 0.0 {
            return (0.0, 0.0);
        }
        if kind == GONE {
            return (1.0, 0.0);
        }
        if kind == SCORCHED {
            return (1.0, 0.65);
        }
        let burn = self.look.burn;
        (
            smoothstep(0.2 * burn, burn, age),
            smoothstep(0.05 * burn, 0.7 * burn, age),
        )
    }

    /// A block as the ground reads it: the field's byte, how bare, how
    /// charred and a spare, with its levels down to one texel. `None` for
    /// `block` is the field alone.
    fn ground_block(&self, key: Key, block: Option<&Block>, now: f64) -> Vec<u8> {
        let table = crate::foliage::texels();
        let n = SLOTS as i64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (bx, bz) = (key.0.rem_euclid(n) as usize, key.1.rem_euclid(n) as usize);
        let mut level: Vec<[u8; 4]> = Vec::with_capacity(TEXELS);
        for y in 0..BLOCK {
            let row = (bz * BLOCK + y) * SIDE + bx * BLOCK;
            for x in 0..BLOCK {
                let k = y * BLOCK + x;
                let (bare, char) =
                    block.map_or((0.0, 0.0), |b| self.ground_of(b.kind[k], b.fire[k], now));
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                level.push([
                    table[row + x],
                    (bare * 255.0).round() as u8,
                    (char * 255.0).round() as u8,
                    255,
                ]);
            }
        }
        let mut bytes = Vec::with_capacity(TEXELS * 4 * 4 / 3 + 4);
        let mut across = BLOCK;
        loop {
            for texel in &level {
                bytes.extend_from_slice(texel);
            }
            if across == 1 {
                break;
            }
            let half = across / 2;
            let mut next = Vec::with_capacity(half * half);
            for y in 0..half {
                for x in 0..half {
                    let mut sum = [2u32; 4];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let texel = level[(y * 2 + dy) * across + x * 2 + dx];
                        for c in 0..4 {
                            sum[c] += u32::from(texel[c]);
                        }
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    next.push(sum.map(|s| (s / 4) as u8));
                }
            }
            level = next;
            across = half;
        }
        bytes
    }

    /// Lay a slot out for the device as it should now be.
    fn lay(&mut self, slot: usize, key: Option<Key>, now: f64, plants: bool) {
        let block = key.and_then(|k| self.blocks.get(&k));
        if plants {
            let texels = block.map_or_else(|| vec![0; TEXELS * 2], |b| self.plants_of(b, now));
            self.plants.insert(slot, texels);
        }
        // A blank slot's ground is the field's alone, by its residue.
        let n = SLOTS as i64;
        let place = key.unwrap_or(((slot % SLOTS) as i64 % n, (slot / SLOTS) as i64));
        let bytes = self.ground_block(place, block, now);
        self.ground.insert(slot, bytes);
    }

    /// **A frame's upkeep** at `seconds` of the mission, the eye at world
    /// `(x, z)`: the slots the eye's walk changed, the blocks the events
    /// changed, the burning ground charring, and now and then the blocks
    /// that have sprung back let go.
    pub fn frame(&mut self, seconds: f64, eye: [f64; 2]) {
        // A clock run back (a mission begun again) keeps nothing.
        if seconds + 1.0 < self.last {
            let look = self.look;
            *self = Wear::new(look);
        }
        let stepped = self.last;
        self.last = seconds;
        if seconds - self.epoch > EPOCH_MOST {
            self.epoch = seconds - EPOCH_BEHIND;
            let held: Vec<Key> = self.slots.iter().flatten().copied().collect();
            self.dirty.extend(held);
        }
        #[allow(clippy::cast_possible_truncation)]
        let at = (
            (eye[0] / SPAN).floor() as i64,
            (eye[1] / SPAN).floor() as i64,
        );
        if self.eye != Some(at) {
            self.eye = Some(at);
            for slot in 0..self.slots.len() {
                let want = Some(Self::shown(slot, at)).filter(|k| self.blocks.contains_key(k));
                if self.slots[slot] != want {
                    self.slots[slot] = want;
                    self.lay(slot, want, seconds, true);
                }
            }
        }
        for key in std::mem::take(&mut self.dirty) {
            let slot = Self::slot(key);
            if Self::shown(slot, at) == key {
                self.slots[slot] = Some(key);
                self.lay(slot, Some(key), seconds, true);
            }
        }
        // The burning ground chars a step at a time.
        if seconds - self.charred >= 0.25 {
            self.charred = seconds;
            // A fire that went out since is laid out once more, burnt down.
            let burning: Vec<Key> = self.burning.keys().copied().collect();
            self.burning.retain(|_, until| *until > seconds);
            for key in burning {
                let slot = Self::slot(key);
                if self.slots[slot] == Some(key) && !self.ground.contains_key(&slot) {
                    let bytes = self.ground_block(key, self.blocks.get(&key), seconds);
                    self.ground.insert(slot, bytes);
                }
            }
        }
        // Every few seconds, a block with nothing but treads long sprung
        // back is let go, and its slot blanked.
        if (seconds / 5.0).floor() > (stepped / 5.0).floor() {
            let spring = self.look.spring + 2.0;
            let mut gone = Vec::new();
            self.blocks.retain(|key, block| {
                let keep = block.kind.iter().any(|k| *k != NONE)
                    || block.tread.iter().any(|t| seconds - f64::from(*t) < spring);
                if !keep {
                    gone.push(*key);
                }
                keep
            });
            for key in gone {
                let slot = Self::slot(key);
                if self.slots[slot] == Some(key) {
                    self.slots[slot] = None;
                    self.lay(slot, None, seconds, true);
                }
            }
        }
    }

    /// **The plants' slots to write**, each its first texel's column and
    /// row in the window and its texels (two `u16` each, row by row).
    pub fn plants(&mut self) -> Vec<([u32; 2], Vec<u16>)> {
        std::mem::take(&mut self.plants)
            .into_iter()
            .map(|(slot, texels)| (Self::origin(slot), texels))
            .collect()
    }

    /// **The ground's slots to write**, as the field's blocks are handed:
    /// each its first texel's column and row and its texels with their
    /// levels.
    pub fn ground(&mut self) -> Vec<([u32; 2], Vec<u8>)> {
        std::mem::take(&mut self.ground)
            .into_iter()
            .map(|(slot, bytes)| (Self::origin(slot), bytes))
            .collect()
    }

    fn origin(slot: usize) -> [u32; 2] {
        #[allow(clippy::cast_possible_truncation)]
        [
            ((slot % SLOTS) * BLOCK) as u32,
            ((slot / SLOTS) * BLOCK) as u32,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stamps under world `(x, z)` in the plants' slots handed, if its
    /// slot was among them.
    fn stamps(slots: &[([u32; 2], Vec<u16>)], x: f64, z: f64) -> Option<[u16; 2]> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (i, j) = (
            (x / TEXEL).floor().rem_euclid(SIDE as f64) as u32,
            (z / TEXEL).floor().rem_euclid(SIDE as f64) as u32,
        );
        let side = BLOCK as u32;
        slots.iter().find_map(|(at, texels)| {
            let inside = i >= at[0] && i < at[0] + side && j >= at[1] && j < at[1] + side;
            inside.then(|| {
                let k = ((j - at[1]) * side + (i - at[0])) as usize * 2;
                [texels[k], texels[k + 1]]
            })
        })
    }

    /// The ground's `[field, bare, charred, spare]` under `(x, z)` in the
    /// slots handed (the first level).
    fn ground(slots: &[([u32; 2], Vec<u8>)], x: f64, z: f64) -> Option<[u8; 4]> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (i, j) = (
            (x / TEXEL).floor().rem_euclid(SIDE as f64) as u32,
            (z / TEXEL).floor().rem_euclid(SIDE as f64) as u32,
        );
        let side = BLOCK as u32;
        slots.iter().find_map(|(at, bytes)| {
            let inside = i >= at[0] && i < at[0] + side && j >= at[1] && j < at[1] + side;
            inside.then(|| {
                let k = ((j - at[1]) * side + (i - at[0])) as usize * 4;
                [bytes[k], bytes[k + 1], bytes[k + 2], bytes[k + 3]]
            })
        })
    }

    #[test]
    fn a_tread_is_stamped_under_the_sole_and_let_go_once_sprung_back() {
        let mut wear = Wear::new(Look::BUILT);
        let at = [10_025.0, 20_025.0];
        wear.tread(at, [0.0, 1.0], [300.0, 150.0], 12.05);
        wear.frame(12.05, at);
        let slots = wear.plants();
        // Under the sole: the stamp for 12.05 s. Along the sole's length it
        // reaches, across it it does not.
        assert_eq!(stamps(&slots, at[0], at[1]), Some([121, 0]));
        assert_eq!(stamps(&slots, at[0], at[1] + 250.0), Some([121, 0]));
        assert_eq!(stamps(&slots, at[0] + 250.0, at[1]), Some([0, 0]));
        // Nothing more is written while it springs back.
        wear.frame(20.0, at);
        assert!(wear.plants().is_empty());
        assert_eq!(wear.blocks(), 1);
        // Long sprung back, the block is let go and its slot blanked.
        wear.frame(40.0, at);
        assert_eq!(wear.blocks(), 0);
        assert_eq!(stamps(&wear.plants(), at[0], at[1]), Some([0, 0]));
    }

    #[test]
    fn a_clearing_bares_the_ground_at_once_and_a_fire_chars_it_as_it_burns() {
        let mut wear = Wear::new(Look::BUILT);
        // Each well inside one block.
        let eye = [5_600.0, 5_600.0];
        wear.clear([5_600.0, 5_600.0], 300.0, 3.05, false);
        wear.burn([8_800.0, 5_600.0], 0.0, 300.0, 3.05);
        wear.frame(3.05, eye);
        let plants = wear.plants();
        let cleared = stamps(&plants, 5_610.0, 5_610.0).expect("the clearing's slot");
        assert_eq!(cleared[1], 31 | CLEARED);
        let alight = stamps(&plants, 8_810.0, 5_610.0).expect("the fire's slot");
        assert!(alight[1] & CLEARED == 0 && alight[1] >= 31, "{alight:?}");
        let first = wear.ground();
        assert_eq!(ground(&first, 5_610.0, 5_610.0).map(|g| g[1]), Some(255));
        assert_eq!(
            ground(&first, 8_810.0, 5_610.0).map(|g| [g[1], g[2]]),
            Some([0, 0])
        );
        // Half way through its burn the ground is charring; burnt down, it
        // is bare and charred, and stays so.
        wear.frame(13.0, eye);
        let half = ground(&wear.ground(), 8_810.0, 5_610.0).expect("laid out again");
        assert!(half[2] > 100 && half[1] < 200, "{half:?}");
        wear.frame(30.0, eye);
        let burnt = ground(&wear.ground(), 8_810.0, 5_610.0).expect("laid out again");
        assert_eq!([burnt[1], burnt[2]], [255, 255]);
        wear.frame(300.0, eye);
        assert!(wear.spent(8_810.0, 5_610.0, 300.0));
        assert_eq!(wear.blocks(), 2);
        // The field's byte rides beside them, untouched.
        let table = crate::foliage::texels();
        assert_eq!(
            burnt[0],
            table[(5_610.0 / TEXEL) as usize * SIDE + (8_810.0 / TEXEL) as usize]
        );
    }

    #[test]
    fn a_stamp_is_never_shown_a_wrap_away_from_where_it_was_made() {
        let mut wear = Wear::new(Look::BUILT);
        let made = [1_000.0, 1_000.0];
        wear.clear(made, 300.0, 1.05, false);
        // Seen from beside it, its slot holds it.
        wear.frame(1.05, made);
        assert!(stamps(&wear.plants(), made[0], made[1]).is_some_and(|s| s[1] != 0));
        // From a wrap away the same slot shows the ground there: blank.
        let far = [made[0] + WRAP, made[1]];
        wear.frame(2.0, far);
        assert_eq!(stamps(&wear.plants(), far[0], far[1]), Some([0, 0]));
        // And back beside it, it is there again.
        wear.frame(3.0, made);
        assert!(stamps(&wear.plants(), made[0], made[1]).is_some_and(|s| s[1] != 0));
    }

    #[test]
    fn the_tune_levers_words_move_only_their_own() {
        let look = Look::BUILT.with("earth=1:1:1,spring=30,flat=0.5,spread=3,fire=2,reach=0.8");
        assert_eq!(
            look,
            Look {
                spring: 30.0,
                flat: 0.5,
                spread: 300.0,
                fire: 2.0,
                ..Look::BUILT
            }
        );
        assert_eq!(
            Look::BUILT.with("flat=9,burn=x"),
            Look {
                flat: 1.0,
                ..Look::BUILT
            }
        );
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_wear_clock_holds() {
        // a_clock_run_back_keeps_nothing
        {
            let mut wear = Wear::new(Look::BUILT);
            wear.clear([800.0, 800.0], 300.0, 50.0, false);
            wear.frame(50.0, [0.0, 0.0]);
            assert_eq!(wear.blocks(), 1, "a_clock_run_back_keeps_nothing");
            wear.frame(2.0, [0.0, 0.0]);
            assert_eq!(wear.blocks(), 0, "a_clock_run_back_keeps_nothing");
        }
        // the_stamps_zero_follows_a_long_mission
        {
            let mut wear = Wear::new(Look::BUILT);
            let at = [0.0, 0.0];
            wear.clear(at, 300.0, 10.05, false);
            wear.frame(10.05, at);
            let _ = wear.plants();
            wear.frame(4_000.0, at);
            assert!(
                wear.epoch() > 3_000.0,
                "the_stamps_zero_follows_a_long_mission"
            );
            // Laid out again against the new zero: cleared long ago.
            assert_eq!(
                stamps(&wear.plants(), 10.0, 10.0),
                Some([0, 1 | CLEARED]),
                "the_stamps_zero_follows_a_long_mission"
            );
        }
    }
}
