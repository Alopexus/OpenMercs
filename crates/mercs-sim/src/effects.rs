//! The effect table, and what a live effect does to what it overlaps.
//!
//! **An effect is not decoration in this engine.** Two of the thirty-six records
//! carry a per-tick splash that damages and heats everything inside a radius, and
//! that is what makes a nuke a nuke rather than a large sprite. The table is
//! therefore simulation state and lives here, beside the damage it applies,
//! rather than in a renderer.
//!
//! Everything below is specified in `docs/behavior/effect-records.md`, which
//! reads the table's two consumers instruction by instruction and establishes
//! that they are the *only* two: a byte scan of the whole `.text` for the table's
//! address returns exactly two hits, and in neither does the record pointer
//! escape into a call. So the statements about which fields are read are an
//! enumeration over the whole image rather than a sample.
//!
//! # What is transcribed and what is left out
//!
//! Eight of the record's eleven fields are here. The other three are omitted
//! rather than carried, for the reason [`crate::weapon_catalog`] omits what it
//! omits: a field with no dataflow *into this crate* is a field a caller can
//! only misuse.
//!
//! - `+0x08` and `+0x0C` are a sound identifier and its percentage chance, read
//!   at the spawner's tail and handed to the audio request path. Sound is not
//!   this crate's, so they are left to the specification;
//! - `+0x14` is a spawner gate compiled `1` in all thirty-six records, so it
//!   decides nothing.
//!
//! # Every damaging effect splashes, and where that was settled
//!
//! The splash test at `0x10012953` is two tests: **`[0x100AEA44]+2` non-zero
//! lets every damaging effect sweep**, and only when it is zero does the test
//! fall through to the two indices 22 (`cNUKE`) and 35 (`ArrowIV`). An earlier
//! reading here modelled the index pair, because nothing then named the byte.
//!
//! **It is named now (2026-09-06).** `0x100AEA44` is the **difficulty
//! record**: `0x10046987` loads `MW2NET.CFG` into it for a network game and
//! **`mw2dif.cfg`** for single-player, both through `0x10024CF0`, which
//! allocates 23 bytes and reads the file over them. The shipped `mw2dif.cfg`
//! is exactly those 23 bytes and holds **`+02 = 1`**; single-player then
//! forces `+2`, `+3` and `+9` to 1 anyway (`0x10024DA9`–`0x10024DC3`). So in
//! the shipped game **every record whose damage gate `+0x18` is set
//! splashes**, which is what this module now does, and the player's own
//! missile landing at their feet reaches them — [`crate::mission_runtime`]'s
//! sweep never excluded the owner.
//!
//! [`SPLASH_INDICES`] is kept for what it still names: the pair the sweep
//! falls back to when the byte is clear, which is a network game whose
//! `MW2NET.CFG` clears it. This project does not model a network game.
//!
//! # The splash radius is the effect's own model
//!
//! `0x100128DF` picks the radius three ways: index 22 grows it by 28 units a
//! tick and index 35 by 24, and **everything else takes its node's
//! bounding-sphere radius** (`[[effect]+0x6C]+0x40`, `0x10012945`) — a fixed
//! reach, not a growing pulse. **That sphere is the loader's, about the middle
//! of the box round the model's vertices** (`0x10003EFA`), which is what the
//! pool reaches by since `RULE` version 40 ([`crate::splash_sphere`], wave 5's
//! D7); before it the reach was the farthest corner from the model's origin,
//! the figure the app hands each slot for the debris mover's ground contact,
//! 893 units for a missile's impact against the stored 564.

use crate::cosmetic_draws::CosmeticDraws;
use crate::debris_gravity::DebrisGravity;
use crate::debris_roof::{DebrisRoof, ROOF_CLEARANCE, RoofHit, RoofTally, reflect};
use crate::movement::{AxisMotion, ClassicGravity, Vector3, integrate_classic_axis};
use crate::random::ClassicRandom;
use crate::splash_sphere::SplashSphere;
use mercs_maths::Maths;

/// How many records the compiled table holds.
pub const TABLE_LEN: usize = 36;

/// The record's stride in the module's `.data`, kept because it is what makes
/// the transcription checkable against the image.
pub const RECORD_STRIDE: usize = 0x2C;

/// The table's address in the simulation module, for the same reason.
pub const TABLE_ADDRESS: u32 = 0x1009_BB08;

/// Live effects the original's pool holds.
///
/// `0x102434A0`, 255 entries of `0x2C` bytes, walked in full every tick by the
/// update at `0x1001280E`. The walk is over all 255 whether they are live or
/// not, so the count is part of the behaviour and not an implementation size.
pub const POOL_CAPACITY: usize = 255;

/// The two indices the splash sweep falls back to when the bypass byte is
/// clear.
///
/// **Not what ships.** `mw2dif.cfg` holds `+02 = 1` and single-player forces
/// it, so every damaging effect sweeps and this pair is never the test; see
/// the module note. It is kept because it is still the behaviour of a network
/// game whose `MW2NET.CFG` clears the byte, and because these two are the only
/// indices whose radius grows with age.
pub const SPLASH_INDICES: [usize; 2] = [22, 35];

/// Image-registry playback mode that repeats the frame set.
pub const LOOPING_PLAYBACK_MODE: i16 = 1;
/// Image-registry playback mode that runs the frame set once and stops.
pub const PLAY_ONCE_PLAYBACK_MODE: i16 = 2;

/// One effect type.
///
/// The lifetime is in ticks and doubles as the palette fade's duration; see
/// [`EffectRecord::palette_slot_offset`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectRecord {
    /// `+0x00`, the effect's life in ticks and the fade's duration with it.
    ///
    /// Fourteen distinct values across the table and **every one is
    /// `trunc(181 * s)` for `s` a tenth of a second** — the tick-family check
    /// this project applies to every recovered duration. `181 * 0.5` is `90.5`
    /// and the record holds `90`.
    pub lifetime_ticks: i32,
    /// `+0x04`, a **`PALG` palette-slot offset** against the world's current
    /// base slot, or `-1` for no screen flash.
    ///
    /// **Not a chained effect index**, which is how it was once read; that
    /// reading spawns a second effect from twelve records and loses every flash.
    /// Nothing is spawned from this field.
    pub palette_slot_offset: i32,
    /// `+0x10`, the **camera-effect gate**. A spawn of a record carrying it
    /// takes the spawner's camera block at `0x10012558`: the scene's light
    /// moved to the spawn (not a camera shake; `docs/behavior/effect-records.md`),
    /// and **the palette flash**, which is issued
    /// from inside that block and nowhere else. So a record flashes only when
    /// this is set *and* [`EffectRecord::palette_slot_offset`] is not `-1`,
    /// which is eleven records; the nuke flashes an absolute slot from the pool
    /// update instead. This was recorded as a spawner gate before the block
    /// was read.
    pub camera_effect: bool,
    /// `+0x18`, the damage gate. False skips the whole damage block, and
    /// twenty-two of the thirty-six records are in that state — their `1/256` in
    /// [`EffectRecord::damage_per_tick`] is inert.
    pub damages: bool,
    /// `+0x20`, damage applied **per tick**, multiplied by the frame's tick
    /// delta before use.
    pub damage_per_tick: f32,
    /// `+0x24`, heat applied **per tick**, on the same terms.
    ///
    /// Two records author a non-zero value, 10 (the flamer's and the
    /// infernos' persistent fire) and 22 (the nuke's blast), and **neither
    /// heats a Mech**: the sweep is the field's only reader and both builds'
    /// sweep adds it to the struck Mech's `+0xDC8`, which nothing reads
    /// (corrected 2026-10-22, wave 5's D9: this said 10 never reaches the
    /// sweep, which is a network game's rule). The splash carries it;
    /// [`crate::splash_heat::SplashHeat`] decides whether it reaches the
    /// Mech's heat, which it did here before `RULE` version 59.
    pub heat_per_tick: f32,
    /// `+0x1C`, the **playback mode** the spawner gives the effect's animated
    /// frame set, at `0x10012550`.
    ///
    /// `2` in thirty-five records and `1` in record 10. The image registry
    /// fixes what those mean — mode 2 plays once, mode 1 loops — so the single
    /// exception is the flamer's and inferno's persistent fire, which is
    /// exactly the effect that should still be burning five seconds later. The
    /// field is inert for a record whose binding names no frame set. See
    /// `docs/formats/bwd-effect-bindings.md`.
    pub image_playback_mode: i16,
    /// `+0x28`, flags. Bit 0 makes the effect track its emitter.
    pub flags: i32,
}

impl EffectRecord {
    /// Whether a spawn of this record flashes the palette: the camera-effect
    /// gate is set and the record names a slot offset. Eleven records.
    #[must_use]
    pub const fn flashes(&self) -> bool {
        self.camera_effect && self.palette_slot_offset > -1
    }

    /// Whether the effect follows the actor that spawned it rather than staying
    /// where it was spawned. `+0x28` bit 0.
    #[must_use]
    pub const fn tracks_emitter(&self) -> bool {
        self.flags & 1 != 0
    }

    /// Whether the effect's frame set loops rather than playing once.
    ///
    /// The registry's frame-advance gate zeroes a mode-2 identifier's mode when
    /// it wraps to frame 0, which is what makes 2 a play-once mode.
    #[must_use]
    pub const fn image_loops(&self) -> bool {
        self.image_playback_mode == LOOPING_PLAYBACK_MODE
    }

    /// Whether this record's damage reaches the splash sweep.
    ///
    /// **The damage gate `+0x18` alone** (`0x100128B1`), because the bypass
    /// byte `[0x100AEA44]+2` is set in the shipped game and lets every
    /// damaging record through the index test; see the module note.
    #[must_use]
    pub const fn splashes(&self) -> bool {
        self.damages
    }
}

// One argument per transcribed field, in the record's own order; a builder
// would hide which column a row's value came from.
#[allow(clippy::too_many_arguments)]
const fn record(
    lifetime_ticks: i32,
    palette_slot_offset: i32,
    camera_effect: bool,
    damages: bool,
    damage_per_tick: f32,
    heat_per_tick: f32,
    image_playback_mode: i16,
    flags: i32,
) -> EffectRecord {
    EffectRecord {
        lifetime_ticks,
        palette_slot_offset,
        camera_effect,
        damages,
        damage_per_tick,
        heat_per_tick,
        image_playback_mode,
        flags,
    }
}

/// The compiled table, transcribed from the module's `.data`.
///
/// The comment on each row is which weapon classes select it, read out of the
/// 66-record weapon catalog's own `+0x14`/`+0x18`/`+0x1C` rather than copied
/// from the specification — so the two transcriptions check each other. Fourteen
/// records are selected by nothing and are kept because the table is a table.
pub const TABLE: [EffectRecord; TABLE_LEN] = [
    //  0  impact, 5 classes
    record(271, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    //  1  impact, 4 classes
    record(271, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    //  2  impact, 4 classes
    record(271, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    //  3  impact, 18 classes
    record(253, 1, true, true, 1.0 / 256.0, 0.0, 2, 0),
    //  4  no weapon selects it
    record(253, 1, true, true, 1.0 / 256.0, 0.0, 2, 0),
    //  5  impact, 4 classes
    record(90, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    //  6  impact, 3 classes (cerPPC, erPPC, PPC)
    record(579, 2, true, true, 1.0 / 256.0, 0.0, 2, 0),
    //  7  no weapon selects it
    record(398, 1, false, true, 1.0 / 256.0, 0.0, 2, 0),
    //  8  no weapon selects it
    record(90, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    //  9  no weapon selects it
    record(162, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 10  impact, 6 classes
    record(905, -1, true, true, 0.0, 1.0 / 64.0, 1, 3),
    // 11  impact, 16 classes
    record(1810, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 12  no weapon selects it
    record(398, 1, true, true, 1.0 / 256.0, 0.0, 2, 0),
    // 13  no weapon selects it
    record(579, 1, true, true, 1.0 / 256.0, 0.0, 2, 0),
    // 14  no weapon selects it
    record(72, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 15  no weapon selects it
    record(72, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 16  no weapon selects it
    record(72, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 17  no weapon selects it
    record(108, 1, true, true, 1.0 / 256.0, 0.0, 2, 0),
    // 18  no weapon selects it
    record(144, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 19  no weapon selects it
    record(362, 1, true, true, 1.0 / 256.0, 0.0, 2, 0),
    // 20  no weapon selects it
    record(362, 1, true, true, 1.0 / 256.0, 0.0, 2, 0),
    // 21  no weapon selects it
    record(579, 2, true, true, 1.0 / 256.0, 0.0, 2, 0),
    // 22  impact, 1 class (cNUKE)
    record(1810, -1, true, true, 1.0 / 8.0, 1.0 / 64.0, 2, 2),
    // 23  muzzle A, 22 classes
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 24  muzzle B, 22 classes
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 25  no weapon selects it
    record(72, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 26  muzzle A, 24 classes
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 27  muzzle B, 24 classes
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 28  muzzle A, 13 classes
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 29  muzzle B, 13 classes
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 30  muzzle A, 3 classes (cerPPC, erPPC, PPC)
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 31  muzzle B, 3 classes (cerPPC, erPPC, PPC)
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 32  muzzle A, 1 class (cTorpedo)
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 33  muzzle B, 1 class (cTorpedo)
    record(36, -1, false, false, 1.0 / 256.0, 0.0, 2, 0),
    // 34  impact, 1 class (cTorpedo)
    record(181, 1, true, true, 1.0 / 64.0, 0.0, 2, 0),
    // 35  impact, 2 classes (cArrowIV, ArrowIV)
    record(181, 1, true, true, 1.0 / 8.0, 0.0, 2, 2),
];

/// The record an index selects, or `None` past the end of the table.
///
/// `None` rather than a default, for the reason [`crate::weapon_catalog::class`]
/// gives: an unauthored index that silently became a working effect would apply
/// damage no weapon asked for. A weapon that selects no effect authors `-1`,
/// which is not a valid index and reaches here as `None`.
#[must_use]
pub fn record_at(index: i32) -> Option<&'static EffectRecord> {
    usize::try_from(index).ok().and_then(|i| TABLE.get(i))
}

/// `+0x08` and `+0x0C` of each record: the sound the spawner's tail asks
/// for at the spawn, and its percentage chance — `-1` plays always, and
/// only record 9 rolls, at one in ten. Zero is no sound: the muzzle
/// flashes and the ballistic impact author none.
///
/// Kept beside the table rather than in the record because sound is not
/// this crate's business; the runtime reads it at the spawn and hands it
/// to the audio request path. From `docs/behavior/effect-records.md`.
pub const SOUNDS: [(i32, i32); TABLE_LEN] = [
    (272, -1),
    (272, -1),
    (272, -1),
    (227, -1),
    (227, -1),
    (271, -1),
    (256, -1),
    (205, -1),
    (269, -1),
    (260, 10),
    (95, -1),
    (0, -1),
    (227, -1),
    (267, -1),
    (270, -1),
    (270, -1),
    (270, -1),
    (277, -1),
    (273, -1),
    (227, -1),
    (227, -1),
    (256, -1),
    (226, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (0, -1),
    (362, -1),
    (285, -1),
];

/// The sound and chance for an effect index; `None` off the table.
#[must_use]
pub fn sound_at(index: i32) -> Option<(i32, i32)> {
    usize::try_from(index)
        .ok()
        .and_then(|i| SOUNDS.get(i).copied())
}

/// How fast effect 22, the `cNUKE` blast, grows its splash radius.
///
/// World units per tick, `0x10087194`. Over the record's 1,810-tick life that
/// reaches **50,680 units**, which is about half a kilometre.
pub const NUKE_RADIUS_PER_TICK: f32 = 28.0;

/// How fast effect 35, the `ArrowIV` blast, grows its splash radius.
///
/// `0x10087198`. Over its 181-tick life that reaches 4,344 units.
pub const ARROW_RADIUS_PER_TICK: f32 = 24.0;

/// How far a splashing effect reaches after `elapsed_ticks` of life, given its
/// model's bounding radius.
///
/// `0x100128DF` splits three ways. **For 22 and 35 the radius grows with
/// age**, which is what makes those two an expanding pulse rather than a
/// sphere that appears at full size: the elapsed ticks times a per-index
/// constant. **Every other damaging effect takes `model_radius`**, its own
/// scene node's bounding-sphere radius (`[[effect]+0x6C]+0x40`,
/// `0x10012945`), fixed for the effect's life — the figure the app hands each
/// slot through [`EffectPool::set_slot_sphere`] (or before `RULE` version 40,
/// [`EffectPool::set_slot_radius`]'s; see [`crate::splash_sphere`]).
#[must_use]
pub fn splash_radius(index: usize, elapsed_ticks: i32, model_radius: f32) -> f32 {
    match index {
        22 => elapsed_ticks.max(0) as f32 * NUKE_RADIUS_PER_TICK,
        35 => elapsed_ticks.max(0) as f32 * ARROW_RADIUS_PER_TICK,
        _ => model_radius.max(0.0),
    }
}

/// Index 11, the ballistic impact, whose spawn is a burst rather than a card.
pub const BURST_INDEX: usize = 11;
/// The spawn code's flag byte, above the index: `0x1000` asks for sixteen
/// cards, `0x100` or `0x200` for four, and nothing for eight
/// (`0x100120E9`).
pub const BURST_OF_SIXTEEN_FLAG: i32 = 0x1000;
pub const BURST_OF_FOUR_FLAGS: i32 = 0x300;
/// `0x10B`: index 11 with the four-card bit, which the missile and index-4
/// placements spawn after their own card (`0x10011E0B`).
pub const BURST_OF_FOUR: i32 = (BURST_INDEX as i32) | 0x100;
/// The indices whose placement is followed by a burst of four: the three
/// missile impacts and index 4 (`0x10011F96`, `0x10011FEF`).
pub const BURST_FOLLOWERS: [usize; 4] = [3, 4, 34, 35];
/// How many index-11 slots the shipped library binds, and so how many cards
/// can be in the air at once.
pub const BURST_SLOTS_SHIPPED: usize = 32;

/// The mover's gravity, `-[0x10090148]` per tick, stamped at `0x10014BCA`,
/// on a map of multiplier one. `[0x10090148]` is the map's own gravity, and
/// under [`DebrisGravity::Map`] (`RULE` version 74) the mover takes the
/// map's; see [`crate::debris_gravity`].
pub const MOVER_GRAVITY: f32 = -0.029_6;
/// A thrown velocity is a Gaussian deviate in 1024ths times `4 / 1024`
/// (`0x10014BDF`): four units a tick per standard deviation, on a map of
/// multiplier one. The original divides the deviate by `1024 ×
/// [0x1009014C]`, the map's multiplier, before the four: see
/// [`thrown_velocity`].
pub const MOVER_VELOCITY_PER_UNIT: f32 = 4.0 / 1024.0;
/// The deviate's scale, `[0x100871A8] = 1024`, and the throw's,
/// `[0x100871AC] = 4` (`0x10014C09`-`0x10014C1A`).
const MOVER_DEVIATE_SCALE: f64 = 1024.0;
const MOVER_THROW_SCALE: f64 = 4.0;

/// One thrown velocity component from its Gaussian deviate (already biased
/// for the vertical), on a map of multiplier `multiplier`: `deviate / (1024 ×
/// multiplier) × 4` (16-bit `0x10014C09`-`0x10014C23`). The original works
/// in the FPU's extended precision and stores a float; this works in double
/// and rounds once to a float, which at multiplier one is exactly
/// `deviate × 4 / 1024`, [`MOVER_VELOCITY_PER_UNIT`]'s product.
#[must_use]
pub fn thrown_velocity(deviate: i32, multiplier: f32) -> f32 {
    (f64::from(deviate) / (MOVER_DEVIATE_SCALE * f64::from(multiplier)) * MOVER_THROW_SCALE) as f32
}
/// Added to the vertical deviate before scaling, so the card is thrown up.
pub const MOVER_UPWARD_BIAS: i32 = 1024;
/// An angular rate is a deviate times `0.5 / 1024`, in degrees a tick.
pub const MOVER_SPIN_PER_UNIT: f32 = 0.5 / 1024.0;
/// What a bounce divides a velocity or a spin by, `[0x100871B8]`.
pub const MOVER_BOUNCE_DIVISOR: f32 = 2.0;
/// A card landing slower than this, downward, is done (`[0x100871BC]`).
pub const MOVER_BOUNCE_FLOOR: f32 = -0.552_486_2;

/// The spawner refuses a fourth live effect of one index within this many
/// units of the spawn point (`[0x10087190]`, `0x10012218`).
pub const CROWD_RADIUS: f32 = 500.0;
/// How many may already be inside that radius before the refusal.
pub const CROWD_LIMIT: usize = 3;
/// The eleven muzzle records, exempt from the crowd test (`0x100121FC`).
pub const MUZZLE_INDICES: std::ops::RangeInclusive<usize> = 23..=33;
/// Bit `0x2` of record `+0x28`, which also exempts a record. Only `ArrowIV`
/// carries it.
pub const CROWD_EXEMPT_FLAG: i32 = 0x2;

/// How many cards a burst throws, from a spawn code's flag byte.
#[must_use]
pub const fn burst_count(flags: i32) -> usize {
    if flags & BURST_OF_SIXTEEN_FLAG != 0 {
        16
    } else if flags & BURST_OF_FOUR_FLAGS != 0 {
        4
    } else {
        8
    }
}

/// A debris card's orientation, as the scene node's local rotation.
///
/// **A matrix rather than three angles**, because that is what the node
/// holds and how the mover changes it: `0x1005AB08` *concatenates* a small
/// rotation onto the local transform each tick, and concatenating per-tick
/// rotations about three axes is not the same as summing angles and building
/// one rotation from the sums. Row-major, applied to a column vector.
///
/// The concatenation order for a three-axis call is not read — the
/// animation evaluator only ever reaches the single-axis branches of
/// `0x10031EC9` — so this composes X, then Y, then Z, in the local frame,
/// and says so. See `docs/behavior/animation.md`, *The rotation unit is
/// degrees*, for the unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orientation(pub [[f32; 3]; 3]);

impl Default for Orientation {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Orientation {
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    /// Concatenate a local rotation of `(x, y, z)` degrees about the three
    /// axes, X first.
    pub fn rotate_by_degrees(&mut self, x: f32, y: f32, z: f32) {
        let (sx, cx) = x.to_radians().sine_cosine();
        let (sy, cy) = y.to_radians().sine_cosine();
        let (sz, cz) = z.to_radians().sine_cosine();
        let about_x = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
        let about_y = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
        let about_z = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
        let local = multiply(multiply(about_x, about_y), about_z);
        self.0 = multiply(self.0, local);
    }

    /// The orientation a projectile's node takes at its creation,
    /// `0x1006DFA9`–`0x1006DFC3`: `0x1005AACC(node, -pitch, yaw, 0, 0)`,
    /// the model's `+Z` turned onto the launch direction — the pitch about X
    /// first, then the yaw about Y — so a bolt authored along Z flies along
    /// its own length. Pitch and yaw in degrees, as
    /// `crate::projectiles::aim_degrees` gives them.
    #[must_use]
    pub fn aimed(pitch_degrees: f32, yaw_degrees: f32) -> Self {
        let (sp, cp) = pitch_degrees.to_radians().sine_cosine();
        let (sy, cy) = yaw_degrees.to_radians().sine_cosine();
        // `about_y(yaw) · about_x(-pitch)`, so that `(0, 0, 1)` maps to
        // `(sin yaw · cos pitch, sin pitch, cos yaw · cos pitch)`.
        let about_x = [[1.0, 0.0, 0.0], [0.0, cp, sp], [0.0, -sp, cp]];
        let about_y = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
        Self(multiply(about_y, about_x))
    }

    /// Rotate a model-space point.
    #[must_use]
    pub fn apply(&self, v: Vector3) -> Vector3 {
        let m = self.0;
        Vector3 {
            x: m[0][0] * v.x + m[0][1] * v.y + m[0][2] * v.z,
            y: m[1][0] * v.x + m[1][1] * v.y + m[1][2] * v.z,
            z: m[2][0] * v.x + m[2][1] * v.y + m[2][2] * v.z,
        }
    }
}

fn multiply(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for (row, out_row) in out.iter_mut().enumerate() {
        for (column, cell) in out_row.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    out
}

/// The debris mover a burst gives each of its cards: the 128-entry table at
/// `0x10263360`, in mode 1.
///
/// `0x10014BDF` throws it — a Gaussian deviate per axis scaled by
/// [`MOVER_VELOCITY_PER_UNIT`], the vertical one biased upward by
/// [`MOVER_UPWARD_BIAS`], and a deviate per axis for the spin — and
/// `0x100150C7` ticks it: the vertical velocity integrates under
/// [`MOVER_GRAVITY`] through the shared axis integrator, the node is
/// translated by the velocity and rotated by the spin, and on reaching the
/// support height the card bounces. See [`EffectPool::advance`].
///
/// **The six draws are taken at the mover's first tick, not at the fill.**
/// The original draws at the fill. Nothing but movers consumes the Gaussian
/// stream, and bursts fill slots in ascending order, so the sequence each
/// card receives is the same either way; taking them at the tick keeps the
/// random source out of [`EffectPool::spawn`]'s signature.
///
/// **The gravity is the pool's** ([`EffectPool::set_debris_gravity`]):
/// multiplier one unless both builds' rule hands it the map's, `RULE`
/// version 74 ([`crate::debris_gravity`]). The throw divides the velocity
/// draws by its multiplier and stamps its fall into [`Mover::gravity`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mover {
    /// Units a tick, per axis.
    pub velocity: Vector3,
    /// Degrees a tick, per axis.
    pub spin: Vector3,
    /// Where the card was before this tick's move.
    pub previous: Vector3,
    /// Whether the six draws have been taken.
    pub thrown: bool,
    /// Where the card was when its last cloud was shed, and the ticks since:
    /// a cloud is shed every [`TRAIL_UPDATE_TICKS`] along the move from here.
    pub trail_start: Vector3,
    pub trail_ticks: i32,
    /// The vertical acceleration it falls by, units a tick a tick and
    /// negative: the mover's `+0x20`, stamped when it is taken
    /// (`0x10014BCA`). [`MOVER_GRAVITY`] until thrown.
    pub gravity: f32,
}

impl Mover {
    /// A mover waiting for its throw.
    #[must_use]
    pub fn pending(at: Vector3) -> Self {
        Self {
            velocity: Vector3::default(),
            spin: Vector3::default(),
            previous: at,
            thrown: false,
            trail_start: at,
            trail_ticks: 0,
            gravity: MOVER_GRAVITY,
        }
    }

    /// `0x10014BDF`: six Gaussian draws, in the order the original takes
    /// them — X velocity, Z velocity, Y velocity with the upward bias, then
    /// the X, Y and Z spins — on a map of multiplier one.
    pub fn throw(&mut self, random: &mut ClassicRandom) {
        self.throw_under(random, ClassicGravity::MULTIPLIER_ONE);
    }

    /// `0x10014BDF` under `gravity`: each velocity draw divided by `1024 ×`
    /// its multiplier before the four ([`thrown_velocity`]), the spins not,
    /// and the fall stamped as the gravity's own (`0x10014BCA`).
    pub fn throw_under(&mut self, random: &mut ClassicRandom, gravity: ClassicGravity) {
        let multiplier = gravity.multiplier();
        let spin = |draw: i32| draw as f32 * MOVER_SPIN_PER_UNIT;
        self.velocity.x = thrown_velocity(random.gaussian(), multiplier);
        self.velocity.z = thrown_velocity(random.gaussian(), multiplier);
        self.velocity.y = thrown_velocity(random.gaussian() + MOVER_UPWARD_BIAS, multiplier);
        self.spin.x = spin(random.gaussian());
        self.spin.y = spin(random.gaussian());
        self.spin.z = spin(random.gaussian());
        self.gravity = gravity.signed();
        self.thrown = true;
    }
}

/// **A card's mover carrying on after its slot has expired**, as both
/// builds' does (`RULE` version 74, [`DebrisGravity::Map`]): the card is
/// hidden, the mover goes on moving it, bouncing on the shared coin and
/// shedding its smoke, until it lands too slowly to bounce or its slot takes
/// a new card. See [`crate::debris_gravity`].
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ghost {
    position: Vector3,
    orientation: Orientation,
    mover: Option<Mover>,
}

/// Particles in a debris card's trail cloud: the twenty entries of fourteen
/// bytes at the particle object's `+0x12` (`0x1004E627`).
pub const TRAIL_PARTICLES: usize = 20;
/// Particle objects the start-up allocates, one scene node each, at
/// `0x1004CDB9`; a trail that would be the last one is not spawned.
pub const TRAIL_CAPACITY: usize = 1000;
/// Ticks a cloud lives, `[0x100881B0]`, tested at `0x1004DF62`.
pub const TRAIL_LIFETIME_TICKS: i32 = 45;
/// The cloud's own velocity is the card's move over this, `[0x100881A0]`.
pub const TRAIL_VELOCITY_DIVISOR: f32 = 2.0;
/// The particles are spaced a twentieth of the move apart, `[0x100881BC]`.
pub const TRAIL_SPACING_DIVISOR: f32 = 20.0;
/// Each particle is jittered by `random_mod(4) - 2` across and
/// `random_mod(50) - 25` up, in that order X, Y, Z.
pub const TRAIL_JITTER_ACROSS: i32 = 4;
pub const TRAIL_JITTER_UP: i32 = 50;
/// Each update adds `random_mod(10)` to the cloud's vertical drift, so
/// smoke rises.
pub const TRAIL_RISE: i32 = 10;
/// The trail's cadence in ticks: the original spawns a cloud and updates
/// every cloud **once per frame**, and the reference machine's frame on the
/// shipped DirectDraw device was three ticks (ADR 0008's table). Running the
/// trail per tick instead spawned three times the clouds and rose three
/// times as fast, which the owner saw as smoke billowing rather than
/// trailing; this is the frame-rate dependence ADR 0007 has Classic remove,
/// pinned to the reference rate.
pub const TRAIL_UPDATE_TICKS: i32 = REFERENCE_FRAME_TICKS;
/// The reference machine's frame on the shipped DirectDraw device, in ticks
/// (ADR 0008's table): what a per-frame rule of the original's is paced to
/// here, so that it neither speeds up nor slows down with this client's
/// frame rate.
pub const REFERENCE_FRAME_TICKS: i32 = 3;

/// The effect a Mech's death spawns at its node, once (`0x1003292E` with
/// `+0xDBC` clear).
pub const DEATH_INDEX: i32 = 13;

/// The point light every effect spawn registers while dynamic lighting is
/// on (`0x1001230B`–`0x10012395`): radius `0x469C4000`, twenty thousand
/// units, at the spawn position, for the record's lifetime.
pub const EFFECT_LIGHT_RADIUS: f32 = 20_000.0;
/// Its colour, `(0x3F19999A, 0x3F19999A, 0x3E4CCCCD)`: six tenths on red
/// and green, two tenths on blue.
pub const EFFECT_LIGHT_COLOUR: [f32; 3] = [0.6, 0.6, 0.2];
/// The ground glow the same spawn places (`0x10012398`–`0x100123EA`, mark
/// kind `6` at the support height under the spawn): its **full** half-size,
/// `0x459C4000`, which the mark reaches at the middle of the record's
/// lifetime. See [`effect_glow_size`].
pub const EFFECT_GLOW_SIZE: f32 = 5_000.0;

/// The kind-`6` mark's size at `elapsed` ticks of a `lifetime`, from the
/// mark pool's per-frame update (`0x1005C22E`–`0x1005C2AA`, run from
/// `SimMain` at `0x10047356`): the elapsed count grows by the frame's
/// ticks, the mark is freed once it reaches the lifetime, and otherwise
///
/// ```text
/// size = 5000 - |(lifetime - 2 * elapsed) * 5000 / lifetime|
/// ```
///
/// — nothing at the spawn, the full size at half the life, nothing again at
/// the end. A non-positive lifetime draws nothing.
#[must_use]
pub fn effect_glow_size(elapsed_ticks: i32, lifetime_ticks: i32) -> f32 {
    if lifetime_ticks <= 0 || elapsed_ticks >= lifetime_ticks {
        return 0.0;
    }
    let swing =
        (lifetime_ticks - 2 * elapsed_ticks) as f32 * EFFECT_GLOW_SIZE / lifetime_ticks as f32;
    EFFECT_GLOW_SIZE - swing.abs()
}
/// The glow's colour word for an eight-bit device, `0x8096` at
/// `0x1005C7B7`, which the pack `b << 16 | g << 8 | r` reads as an orange;
/// the sixteen-bit devices take `0x6496`, a luminance pair.
pub const EFFECT_GLOW_COLOUR: [u8; 3] = [0x96, 0x80, 0x00];
/// How long a wreck burns after its death: `now + 0x712` into `+0xDBC`
/// (`0x1003B6A4`, `0x1001D70E`).
pub const WRECK_BURN_TICKS: i32 = 0x712;
/// Each frame of the burn, `random_mod(100) <= 20` pops (`0x1003299E`).
pub const WRECK_POP_CHANCE_LIMIT: i32 = 20;
/// A pop is effect 3 when `random_mod(100) < 60`, else a burst of four.
pub const WRECK_SMALL_POP_LIMIT: i32 = 60;
pub const WRECK_SMALL_POP_INDEX: i32 = 3;

/// A burning wreck: what `0x1003292E` does for a Mech whose `+0xDBC` deadline
/// has not passed, once per frame of the Mech update.
///
/// Its position is the node's at death, and the runtime moves it with a
/// wreck that moves after its death ([`EffectPool::burn_at`];
/// `crate::wreck_burn`), as the original's burn reads the node on every
/// update. The pop's
/// point is the position jittered by half a Gaussian deviate in X and Z
/// (`0x100516E9`, `cdq; sub; sar 1`: the signed halving of a deviate in
/// 1024ths), and the draws are, in order, the chance, the two jitters and
/// the choice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wreck {
    pub position: Vector3,
    /// **The wreck it burns on**, its world handle: what
    /// [`EffectPool::burn_at`] and [`EffectPool::hold_burn`] find it by, so
    /// the burn rides its wreck. Not the owner (wave 5's D8).
    pub of: Option<u32>,
    /// **Who its pops are credited to**: the wreck's killer, both builds'
    /// `[obj+0x13C]` (`0x10032A01`, `0x10032A34`; 8-bit `0x1002482B`,
    /// `0x10024847`), as the death blast's is
    /// ([`crate::kill_credit::BlastCredit`]).
    pub owner: Option<u32>,
    /// Ticks of burn left.
    pub remaining_ticks: i32,
    /// Ticks since the last frame of the burn, towards
    /// [`REFERENCE_FRAME_TICKS`].
    pub pending_ticks: i32,
}

/// The colour ramp: eight palette indices from `0xDE` down, one per
/// seventh of the lifetime (`0x1004D1AD`, `[0x100881B4]`).
pub const TRAIL_RAMP_TOP: u8 = 0xDE;
pub const TRAIL_RAMP_STEPS: f32 = 7.0;

/// The trail a debris card sheds each tick its mover lives: a cloud of
/// [`TRAIL_PARTICLES`] particles spaced along the card's last move, drifting
/// at half the card's speed and rising, for [`TRAIL_LIFETIME_TICKS`].
///
/// `0x1004E460`, which the specification once called a trail quad, is the
/// particle system's spawner. It places a scene node at the card's previous
/// position, fills twenty entries at two to twenty-one twentieths of the
/// move from it, each jittered, and gives the object an update (`0x1004DF4A`)
/// that translates the node by its velocity plus a random rise and ages it,
/// and a draw (`0x1004E018`) that submits each particle as a small
/// screen-space square in a palette colour chosen by age. See
/// `docs/behavior/effect-records.md`, *The burst, and the debris mover*.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cloud {
    /// Which of the three particle systems this is, which fixes its
    /// constants and its colour.
    pub kind: CloudKind,
    /// The node's position: the card's previous position, drifting.
    pub origin: Vector3,
    /// Each particle's offset from the origin, fixed at the spawn.
    pub offsets: [Vector3; TRAIL_PARTICLES],
    /// Half the card's move, per tick.
    pub velocity: Vector3,
    /// Ticks lived; the cloud dies when this passes the lifetime.
    pub age_ticks: i32,
    /// Ticks since the last update, towards [`TRAIL_UPDATE_TICKS`].
    pub pending_ticks: i32,
}

/// The three particle spawners that share one record, one draw and one
/// capacity (`0x1004D1C9`), and differ in their update and their constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudKind {
    /// A debris card's trail, `0x1004E460`: the one this module built first.
    Card,
    /// A missile's trail, `0x1004DCC4`, shed by the projectile update every
    /// update — once a frame, paced here to the reference frame as the
    /// card's is — for the five missile types: particles a sixteenth of the move
    /// apart, jittered ten across and fifty up, drifting at an eighth of the
    /// move with the card's rise, for ninety ticks, coloured from a ramp
    /// table built at run time (`0x10112440`, read by `0x1004D53F`) whose
    /// contents were not recovered — the card's ramp stands in.
    Missile,
    /// A ballistic round's tracer puff, `0x1004E783`, placed once at the
    /// creation two velocities ahead of the muzzle: particles a twentieth of
    /// the velocity apart with no jitter, drifting straight at a sixteenth
    /// of it with no rise, for forty-five ticks, in palette entry `3`
    /// (`0x1004E747`).
    Tracer,
}

/// [`CloudKind::Missile`]'s lifetime, `0x5A` at `0x1004D4C4`.
pub const MISSILE_TRAIL_LIFETIME_TICKS: i32 = 90;
/// Its particle spacing along the move, `[0x100881A8]` at `0x1004DDF9`.
pub const MISSILE_TRAIL_SPACING_DIVISOR: f32 = 16.0;
/// Its drift per frame as a fraction of the move, `[0x100881A4]` at
/// `0x1004DDC3`.
pub const MISSILE_TRAIL_VELOCITY_DIVISOR: f32 = 8.0;
/// Its jitter across, `0x1004DEDB`: a draw of ten less `[0x1008819C]`, five.
pub const MISSILE_TRAIL_JITTER_ACROSS: i32 = 10;
/// Its jitter up, `0x1004DEF9`: a draw of fifty less `[0x100881AC]`,
/// twenty-five.
pub const MISSILE_TRAIL_JITTER_UP: i32 = 50;
/// [`CloudKind::Tracer`]'s lifetime, `0x2D` at `0x1004E6FC`.
pub const TRACER_LIFETIME_TICKS: i32 = 45;
/// Its particle spacing along the velocity, `[0x100881BC]` at `0x1004E87F`.
pub const TRACER_SPACING_DIVISOR: f32 = 20.0;
/// Its drift per frame as a fraction of the velocity, `[0x100881A8]` at
/// `0x1004E849`.
pub const TRACER_VELOCITY_DIVISOR: f32 = 16.0;
/// The palette entry a tracer particle draws in, `0x1004E747`.
pub const TRACER_PALETTE_INDEX: u8 = 3;

impl CloudKind {
    /// Ticks a cloud of this kind lives.
    #[must_use]
    pub const fn lifetime_ticks(self) -> i32 {
        match self {
            Self::Card => TRAIL_LIFETIME_TICKS,
            Self::Missile => MISSILE_TRAIL_LIFETIME_TICKS,
            Self::Tracer => TRACER_LIFETIME_TICKS,
        }
    }
}

impl Cloud {
    /// `0x1004E460`: the node at `previous`, twenty particles along `moved`.
    ///
    /// Sixty uniform draws, three per particle, in X, Y, Z order — from the
    /// same stream every AI decision draws from.
    pub fn spawn(previous: Vector3, moved: Vector3, random: &mut ClassicRandom) -> Self {
        Self::jittered(
            CloudKind::Card,
            previous,
            moved,
            TRAIL_SPACING_DIVISOR,
            TRAIL_VELOCITY_DIVISOR,
            TRAIL_JITTER_ACROSS,
            TRAIL_JITTER_UP,
            random,
        )
    }

    /// `0x1004DCC4`: a missile's trail, on the same shape with its own
    /// constants. Sixty draws, as the card's.
    pub fn spawn_missile(previous: Vector3, moved: Vector3, random: &mut ClassicRandom) -> Self {
        Self::jittered(
            CloudKind::Missile,
            previous,
            moved,
            MISSILE_TRAIL_SPACING_DIVISOR,
            MISSILE_TRAIL_VELOCITY_DIVISOR,
            MISSILE_TRAIL_JITTER_ACROSS,
            MISSILE_TRAIL_JITTER_UP,
            random,
        )
    }

    /// `0x1004E783`: a tracer puff at `position`, twenty particles along
    /// `velocity` with no jitter and no draw.
    #[must_use]
    pub fn spawn_tracer(position: Vector3, velocity: Vector3) -> Self {
        let step = Vector3 {
            x: velocity.x / TRACER_SPACING_DIVISOR,
            y: velocity.y / TRACER_SPACING_DIVISOR,
            z: velocity.z / TRACER_SPACING_DIVISOR,
        };
        let mut along = step;
        let mut offsets = [Vector3::default(); TRAIL_PARTICLES];
        for offset in &mut offsets {
            along.x += step.x;
            along.y += step.y;
            along.z += step.z;
            *offset = along;
        }
        Self {
            kind: CloudKind::Tracer,
            origin: position,
            offsets,
            velocity: Vector3 {
                x: velocity.x / TRACER_VELOCITY_DIVISOR,
                y: velocity.y / TRACER_VELOCITY_DIVISOR,
                z: velocity.z / TRACER_VELOCITY_DIVISOR,
            },
            age_ticks: 0,
            pending_ticks: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn jittered(
        kind: CloudKind,
        previous: Vector3,
        moved: Vector3,
        spacing: f32,
        drift: f32,
        jitter_across: i32,
        jitter_up: i32,
        random: &mut ClassicRandom,
    ) -> Self {
        let step = Vector3 {
            x: moved.x / spacing,
            y: moved.y / spacing,
            z: moved.z / spacing,
        };
        let mut along = step;
        let mut offsets = [Vector3::default(); TRAIL_PARTICLES];
        let half_across = jitter_across as f32 / 2.0;
        let half_up = jitter_up as f32 / 2.0;
        for offset in &mut offsets {
            along.x += step.x;
            along.y += step.y;
            along.z += step.z;
            offset.x = random.modulo(jitter_across) as f32 + along.x - half_across;
            offset.y = random.modulo(jitter_up) as f32 + along.y - half_up;
            offset.z = random.modulo(jitter_across) as f32 + along.z - half_across;
        }
        Self {
            kind,
            origin: previous,
            offsets,
            velocity: Vector3 {
                x: moved.x / drift,
                y: moved.y / drift,
                z: moved.z / drift,
            },
            age_ticks: 0,
            pending_ticks: 0,
        }
    }

    /// `0x1004DF4A`: age by the ticks, and unless dead drift by the velocity
    /// with a random rise once per [`TRAIL_UPDATE_TICKS`]. One uniform draw
    /// per update, as the original's per-frame update takes. Returns whether
    /// the cloud is still alive.
    ///
    /// A missile trail's update (`0x1004D4AC`) is the same with its own
    /// lifetime; a tracer's (`0x1004E6E6`) drifts straight, with no rise and
    /// no draw.
    pub fn update(&mut self, ticks: i32, random: &mut ClassicRandom) -> bool {
        self.age_ticks += ticks.max(0);
        if self.age_ticks > self.kind.lifetime_ticks() {
            return false;
        }
        self.pending_ticks += ticks.max(0);
        while self.pending_ticks >= TRAIL_UPDATE_TICKS {
            self.pending_ticks -= TRAIL_UPDATE_TICKS;
            let rise = match self.kind {
                CloudKind::Card | CloudKind::Missile => random.modulo(TRAIL_RISE) as f32,
                CloudKind::Tracer => 0.0,
            };
            self.origin.x += self.velocity.x;
            self.origin.y += self.velocity.y + rise;
            self.origin.z += self.velocity.z;
        }
        true
    }

    /// The palette index the cloud draws in: `0xDE` less the seventh of its
    /// lifetime it has lived, truncated as the original's float-to-integer
    /// call truncates. A tracer draws in entry `3` throughout; a missile
    /// trail's own ramp table is unrecovered and takes the card's.
    #[must_use]
    pub fn palette_index(&self) -> u8 {
        if self.kind == CloudKind::Tracer {
            return TRACER_PALETTE_INDEX;
        }
        let step =
            (self.age_ticks as f32 / self.kind.lifetime_ticks() as f32 * TRAIL_RAMP_STEPS) as i32;
        TRAIL_RAMP_TOP.saturating_sub(step.clamp(0, i32::from(u8::MAX)) as u8)
    }
}

/// Entries in the thrown-part table at `0x10264560`.
pub const THROWN_PART_CAPACITY: usize = 0x80;
/// A thrown part's hit points at the throw, `0x41800000` at `0x10014DE1`.
pub const THROWN_PART_HIT_POINTS: f32 = 16.0;
/// Ticks a thrown part lies about before the per-frame sweep finishes it
/// (`0x10014F67`).
pub const THROWN_PART_LIFETIME_TICKS: i32 = 0x712;
/// The effect a part spawns when its hit points are exhausted (`0x1001501E`),
/// with no owner.
pub const THROWN_PART_EXPLOSION_INDEX: i32 = 7;

/// A destroyed section's geometry, detached and thrown: an entry of the
/// second mover table, in the debris mover's **mode 2**.
///
/// `0x10014CD0` gives the node a debris mover with the same random throw and
/// spin as a burst card and the same tumbling bounce, without the trail, and
/// records it with sixteen hit points and the tick. The per-frame sweep
/// finishes it quietly after [`THROWN_PART_LIFETIME_TICKS`]; a shot on its
/// category (`0x50`) or a splash sweep that reaches it (`0x100155F6`) takes
/// hit points through `0x10015082`, and below zero `0x10014FBA` spawns
/// [`THROWN_PART_EXPLOSION_INDEX`] at the node and frees it. See
/// `docs/behavior/effect-records.md`, *A thrown part*.
///
/// **One body per node, as the original.** The section-destruction thrower
/// throws every node of the destroyed section's subtree separately, each with
/// its own mover and its own six Gaussian draws, descendants first; the
/// runtime asks the chassis for that order and throws them in it. A node
/// with no geometry at the drawn level — a muzzle marker — is a body too,
/// with no part for a renderer to draw, because the original gives it a mover
/// and the draws it costs come off the same stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThrownPart {
    /// The actor it came off, as a target handle, for the renderer to find
    /// the chassis whose faces it draws.
    pub owner: u32,
    /// Which section's destruction threw it, zero-based over the eight body
    /// locations. The node's own tag can differ: a child comes off with its
    /// parent.
    pub section: u8,
    /// The node's instance key on the chassis.
    pub node: i32,
    /// The node's geometry, as the chassis's part index, or `None` for a body
    /// that draws nothing.
    pub part: Option<usize>,
    /// Where the part's centre is now.
    pub position: Vector3,
    /// The heading the actor stood at when the section came off, so the
    /// faces start oriented as they were and turn from there.
    pub heading_degrees: f32,
    pub orientation: Orientation,
    pub mover: Option<Mover>,
    /// The mover lands the part on its underside, half this below its
    /// centre, as it does a card.
    pub radius: f32,
    pub hit_points: f32,
    pub remaining_ticks: i32,
    /// **Thrown off a wreck after its death**, so drawn with the wreck's
    /// model: the death rebuilds every part still on the actor from its
    /// second model state (`0x1001E9DF(slot, 1)`), skipping only the parts
    /// already thrown (`0x1001EB6D`), so what the killing blow throws keeps
    /// the first and what comes off later — a scatter, a splash on the wreck
    /// — carries the second. A renderer finds the part in that model by
    /// [`Self::node`].
    pub wreck_model: bool,
}

/// The owner a thrown part of a wreck carries, where a Mech's part carries
/// its actor's handle: nothing owns a wreck's pieces, and a renderer finds
/// one's faces by its [`ThrownPart::node`], the piece's id.
pub const WRECK_PIECE_OWNER: u32 = u32::MAX;

/// One live effect in the pool.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
    /// Which record it is, and what the splash test compares against.
    pub index: usize,
    /// Where it is, in simulation world axes.
    pub position: Vector3,
    /// Ticks left before it expires. Decremented by the frame's tick delta.
    pub remaining_ticks: i32,
    /// The actor the damage is attributed to, from the instance's `+0x28`.
    pub owner: Option<u32>,
    /// **The Mech a tracking effect is set on**, which it follows.
    ///
    /// The spawner `0x10011EA8` parents a tracking record's node to the node
    /// of the object the shot struck (`0x1005B0A8`, at zero offset) when that
    /// object is an actor, and the pool update reads the position back off
    /// the node (`0x1005A74F`). So the flamer's fire rides on the Mech it
    /// hit. It is not the owner: the owner is only who the damage is
    /// credited to. `None` for everything that does not track, and for a
    /// fire that landed on anything but a Mech. See [`EffectPool::spawn_on`].
    pub anchor: Option<u32>,
    /// **Where on its [`Self::anchor`] the shot struck**, in that Mech's
    /// own frame ([`into_body`]: the hit point less the Mech's position,
    /// turned back by its heading, at the spawn).
    ///
    /// **For a renderer, not for the fight** (ADR 0122's amendment of
    /// 2026-11-05). The original throws the hit point away: the spawner
    /// zeroes its position arguments before it parents the fire to the
    /// struck actor's root node (`0x1001244F`), so its card and its damage
    /// pulse sit at the Mech's origin, its feet, and this pool's
    /// [`Self::position`] does the same. Enhanced draws the fire where the
    /// shot struck ([`out_of_body`]). Nothing here reads it, and it is
    /// outside the soak fingerprint with the rest of the pool. `None` off a
    /// Mech, and where the caller knew no pose ([`EffectPool::set_struck_place`]).
    pub struck_place: Option<Vector3>,
    /// Which spawn this is, counting every spawn the pool has made.
    ///
    /// **For a renderer, not for the fight.** The spawner rewinds the slot's
    /// frame set and sets its playback mode at `0x10012538` and `0x10012550`,
    /// once, at the spawn; a renderer that polls the pool between frames needs
    /// to tell a slot that was recycled from one that is still the same
    /// instance, and the count is what tells them apart. It is outside the
    /// soak fingerprint with the rest of the pool.
    pub generation: u32,
    /// The card's local rotation. Identity for everything the spawner places
    /// — it writes a zero rotation — and turned each tick by a mover.
    pub orientation: Orientation,
    /// The debris mover, on a burst's cards only, until its last bounce.
    pub mover: Option<Mover>,
    /// Whether the spawn registered a point light and a ground glow: true
    /// for the four impact indices in [`LIT_INDICES`] and no other. See
    /// [`registers_light`].
    pub lit: bool,
    /// **The launcher whose splash this card's is** (`RULE` version 101,
    /// ADR 0204; [`crate::splash_crowd`]): set only by
    /// [`EffectPool::spawn_from`] under the per-launcher crowd, when the
    /// launcher's own ledger carries the splash. Such a card is drawn and
    /// splashes nothing itself. `None` for every card the original's rule
    /// placed, which splashes as it always did.
    pub launcher: Option<crate::splash_crowd::Launcher>,
    /// **Whether its splash is withheld** (`RULE` version 146, ADR 0309;
    /// [`crate::trap_markers`]): set only by [`EffectPool::withhold_splash`],
    /// for the scripted nukes of `lut1scn1`'s trap set on its bait, whose
    /// sweep alone deals damage there. Such an effect is drawn and heard as
    /// any other and splashes nothing. `false` for every other effect.
    pub splash_withheld: bool,
    /// **What is left of its splash** (`RULE` version 160, ADR 0335;
    /// [`crate::range_falloff`]): under 1 only for a PPC's impact past the
    /// weapon's listed range. See [`EffectPool::fade_next`].
    pub fade: f32,
}

/// The requested effect indices whose spawn registers a point light and a
/// ground glow: **3, 6, 34 and 35** — the missile impact, the PPC impact,
/// the torpedo impact and the Arrow IV impact — and no other.
///
/// **Read at the spawner's switch, 2026-09-05.** `0x10011F25`–`0x10011F40`
/// dispatch the requested index through the byte table at `0x100127EA`
/// and the arm table at `0x100127C2`; the local the light-and-glow
/// registration is gated on (`cmp [ebp-0x44], 0` at `0x10012301`, skipping
/// both `0x1001230B` and `0x1001239C`) is set to one in exactly two arms:
/// `0x10011FE3`, which indices 3, 34 and 35 reach, and `0x100120E0`, which
/// index 6 reaches. The laser impacts (0–2), the ballistic impact (11, the
/// burst), the muzzle flashes (23–33), the death (13), the burning wreck's
/// smoke and everything else register neither. An earlier reading of the
/// spawner's tail took the registration as every spawn's; the client then
/// lit and glowed under every muzzle flash and every laser hit, which the
/// owner saw as an olive wash over the whole ground.
pub const LIT_INDICES: [usize; 4] = [3, 6, 34, 35];

/// Whether a spawn of `index` registers a light and a glow.
#[must_use]
pub fn registers_light(index: usize) -> bool {
    LIT_INDICES.contains(&index)
}

impl Effect {
    /// The record this instance is an instance of.
    #[must_use]
    pub fn record(&self) -> Option<&'static EffectRecord> {
        TABLE.get(self.index)
    }

    /// How long it has been alive, which is what the radius grows with.
    #[must_use]
    pub fn elapsed_ticks(&self) -> i32 {
        self.record()
            .map_or(0, |record| record.lifetime_ticks - self.remaining_ticks)
    }
}

/// How a spawn was answered.
///
/// Shaped like [`crate::projectiles::SpawnOutcome`] and for the same reason: a
/// pool that silently drops a request looks like a weapon that stopped working.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnOutcome {
    Created(usize),
    /// A burst: this many index-11 cards placed at the point, each with a
    /// mover. Fewer than asked for when the index's slots ran out.
    Burst(usize),
    /// Refused because [`CROWD_LIMIT`] effects of the index were already live
    /// within [`CROWD_RADIUS`] of the point (`0x10012218`).
    Crowded,
    /// Every slot **bound to this index** was in use.
    ///
    /// Not every slot in the pool: the original's slots each carry one effect
    /// index from world load and the spawner only ever considers its own, so the
    /// concurrency limit is per index. See [`EffectPool::bind`].
    PoolFull,
    /// **No slot carries this index at all**, so it can never spawn.
    ///
    /// The world data bound no appearance to it. Nine of the thirty-six indices
    /// are in this state in the shipped effect library, eight of them muzzle
    /// records; see
    /// `docs/formats/bwd-effect-bindings.md`. Distinguished from a full pool
    /// because it is a property of the world rather than of the moment.
    Unbound,
    /// The index selects no record: the `-1` a `NARC` authors, or an index past
    /// the table. Distinguished from a full pool because it is not a failure --
    /// a tagging round is *supposed* to spawn nothing.
    NoRecord,
}

/// How long a tracking effect burns when it lands on anything but a Mech,
/// `0xB5` ticks, one legacy second: the spawner's other arm at `0x10011EA8`
/// writes it over the record's own lifetime when there is no actor to set the
/// fire on.
pub const UNANCHORED_FIRE_TICKS: i32 = 0xB5;

/// **A world point in the frame of a Mech** standing at `position` facing
/// `heading_degrees`: the point less the position, turned back about Y by
/// the heading. The inverse of [`out_of_body`], which places a chassis
/// offset as the client places the chassis (`PartThrow::place`).
#[must_use]
pub fn into_body(at: Vector3, position: Vector3, heading_degrees: f32) -> Vector3 {
    let (sin, cos) = heading_degrees.to_radians().sine_cosine();
    let (x, z) = (at.x - position.x, at.z - position.z);
    Vector3 {
        x: x * cos - z * sin,
        y: at.y - position.y,
        z: x * sin + z * cos,
    }
}

/// **A point in a Mech's own frame placed in the world** by the Mech's
/// position and heading: turned about Y by the heading, then translated.
#[must_use]
pub fn out_of_body(local: Vector3, position: Vector3, heading_degrees: f32) -> Vector3 {
    let (sin, cos) = heading_degrees.to_radians().sine_cosine();
    Vector3 {
        x: position.x + local.x * cos + local.z * sin,
        y: position.y + local.y,
        z: position.z - local.x * sin + local.z * cos,
    }
}

/// What one splashing effect does to everything inside its radius this tick.
///
/// The amounts are already multiplied by the tick delta. `0x10012C13` does that
/// inside the sweep, which is what makes the record's two fields rates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Splash {
    pub index: usize,
    pub position: Vector3,
    /// How far it reaches this tick, grown from the effect's age.
    pub radius: f32,
    /// How far it would reach under the other [`SplashSphere`] rule, for the
    /// splash census alone (`MissionRuntime::splash_sphere_census`); nothing
    /// that decides anything reads it.
    pub other_radius: f32,
    /// Damage for **one** dispatcher call. The eight locations take it in fixed
    /// shares; see [`SPLASH_LOCATION_SHARES`].
    pub damage: f32,
    /// Heat added to the target directly.
    pub heat: f32,
    /// The actor the damage is attributed to.
    pub owner: Option<u32>,
}

/// What each of the eight location codes takes, as a multiple of
/// [`Splash::damage`].
///
/// **The head takes half and everything else takes one**, so a splash delivers
/// [`SPLASH_TOTAL_SHARE`] times its per-call damage. The static read is that the
/// sweep calls the dispatcher with `damage / 2.0` for location 1 and `damage`
/// for 2 through 8; the dynamic measurement in
/// `docs/behavior/damage-resolution.md` recorded the same shares from four
/// instrumented splash events, with the head at **exactly** one half in every
/// one.
///
/// Locations 2, 3 and 4 all resolve through location code 3, which the hit
/// resolver draws across the three torso sections -- which is why the measured
/// torso split varies between events while summing to exactly three.
pub const SPLASH_LOCATION_SHARES: [f32; 8] = [0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];

/// Everything one pulse delivers to one target, as a multiple of its per-call
/// damage.
pub const SPLASH_TOTAL_SHARE: f32 = 7.5;

/// One slot of the pool: what it may hold, and what it holds now.
#[derive(Debug, Clone, PartialEq)]
struct Slot {
    /// The effect index the world data bound this slot to, or `None` for a slot
    /// nothing bound.
    bound: Option<usize>,
    effect: Option<Effect>,
    /// The bound model's bounding radius, which the mover's ground contact
    /// uses: the card's underside is taken as half a radius below its origin
    /// (`0x10003C5E`, `0x10015129`). Zero until a caller that has the model
    /// sets it; see [`EffectPool::set_slot_radius`].
    radius: f32,
    /// **The bound model's stored sphere**, `[[node]+0x6C]+0x40`: the
    /// farthest vertex from the middle of the box round its vertices, which
    /// is what a splash reaches by under [`SplashSphere::BoxCentre`] (wave
    /// 5's D7; [`crate::splash_sphere`]). Zero until a caller that has the
    /// model sets it; see [`EffectPool::set_slot_sphere`].
    sphere: f32,
    /// The mover of the card this slot last held, still carrying it hidden
    /// after the slot expired (`RULE` version 74; see [`Ghost`]). Always
    /// `None` under [`DebrisGravity::OneG`].
    ghost: Option<Ghost>,
}

/// The 255-entry pool the update walks every tick.
///
/// **A slot is not general-purpose.** The original fills this pool once, at
/// world load, from the `XPLO` records of the effect library the scene includes:
/// each record gives a slot a scene node to draw and stamps the effect index
/// that node serves into the slot. The spawner then walks all 255 and skips
/// every slot whose index is not the one it wants, so what looks like a shared
/// pool of 255 is really a set of per-index pools whose sizes an author chose.
///
/// Two consequences a caller must not lose. **An index with no slot can never
/// spawn** — nine of the thirty-six are in that state in the shipped library.
/// And the concurrency limit is per index: thirty-two ballistic impacts may be
/// alive at once and only two of index 13, no matter how empty the rest of the
/// pool is.
///
/// A pool built with [`EffectPool::new`] is bound to nothing and therefore
/// spawns nothing, which is what the original does in a scene that includes no
/// effect library. See `docs/formats/bwd-effect-bindings.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectPool {
    slots: Vec<Slot>,
    refused: usize,
    unbound: usize,
    /// Every spawn the pool has made, which stamps [`Effect::generation`].
    spawns: u32,
    /// Every burst card placed, direct or following a missile's card.
    burst_cards: usize,
    /// The trail clouds alive, at most [`TRAIL_CAPACITY`] less one.
    clouds: Vec<Cloud>,
    /// The wrecks burning.
    wrecks: Vec<Wreck>,
    /// The parts thrown off destroyed sections, at most
    /// [`THROWN_PART_CAPACITY`].
    parts: Vec<ThrownPart>,
    /// Where the viewer is and how far it sees, for the trail's range test at
    /// `0x1004E4BA`: a card farther from the camera than its `+0x40` sheds
    /// nothing. `None` spawns everywhere, which is what a runtime with no
    /// camera does.
    viewer: Option<(Vector3, f32)>,
    /// Spawns the pool made itself, waiting for the caller to ask their
    /// sounds. See [`EffectPool::take_pending_sounds`].
    pending_sounds: Vec<(i32, Vector3)>,
    /// **Which of a slot's two radii its splash reaches by** (wave 5's D7,
    /// `RULE` version 40, a placeholder): the model's stored sphere, as both
    /// builds have it, unless a recording made before says the farthest
    /// corner from its origin. See [`crate::splash_sphere`].
    pub splash_sphere: SplashSphere,
    /// **Which gravity the debris movers throw and fall by** (wave 5, R17b,
    /// `RULE` version 74, a placeholder), and the gravity that gives them:
    /// multiplier one under [`DebrisGravity::OneG`], the rule before and the
    /// default, and the map's under both builds' rule. See
    /// [`EffectPool::set_debris_gravity`].
    debris_gravity: DebrisGravity,
    mover_gravity: ClassicGravity,
    /// **The difficulty record's splash byte `+2`** (`0x10012953`): set,
    /// every damaging record sweeps, single player's always; clear, a net
    /// game's splash option off, only [`SPLASH_INDICES`] do. See
    /// [`EffectPool::set_splash_bypass`].
    splash_bypass: bool,
    /// **Whether a rising mover bounces off the underside of scenery**
    /// (wave 5, R17c, `RULE` version 78, a placeholder): through it, both
    /// builds' and the default, unless the owner's departure in both
    /// presets says bounce. See [`EffectPool::set_debris_roof`].
    debris_roof: DebrisRoof,
    /// Every roof cast a rising mover made and every bounce, since the pool
    /// was made.
    roof_tally: RoofTally,
    /// **Whose stream the trail clouds draw from** (`RULE` version 84, ADR
    /// 0111): the simulation's, both builds' and a new pool's, or the
    /// presentation's own, a net game's. See
    /// [`EffectPool::set_cosmetic_draws`].
    cosmetic_draws: CosmeticDraws,
    /// The presentation's own stream, which the clouds draw from under
    /// [`CosmeticDraws::Presentation`]: this pool's, so each player's.
    presentation_random: ClassicRandom,
    /// **Each launcher's splashes** (`RULE` version 101, ADR 0204): placed
    /// by [`EffectPool::spawn_from`] under the per-launcher crowd, splashing
    /// in [`EffectPool::advance`] beside the cards'. Always empty under the
    /// original's rule. See [`crate::splash_crowd`].
    launched: Vec<LaunchedSplash>,
    /// What is left of the next impact's splash: [`EffectPool::fade_next`].
    next_fade: f32,
}

/// **One launcher's splash** under the per-launcher crowd (`RULE` version
/// 101, ADR 0204; [`crate::splash_crowd`]): what the launcher's burst would
/// be had it fired alone, whether or not its card was drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaunchedSplash {
    pub launcher: crate::splash_crowd::Launcher,
    /// The effect index, a crowd-tested splashing record's.
    pub index: usize,
    /// The slot the launcher would hold alone: the first bound to the index
    /// that none of its own live splashes holds. Its model's radii are the
    /// splash's reach, and its place in slot order is the splash's turn.
    pub slot: usize,
    pub position: Vector3,
    /// Ticks left, as a card's: the record's lifetime at the spawn.
    pub remaining_ticks: i32,
    /// The actor the damage is attributed to.
    pub owner: Option<u32>,
    /// What is left of it, as [`Effect::fade`].
    pub fade: f32,
}

/// **What a rising mover's move meets above it**: the segment its top
/// sweeps this tick, from and to, answered with where it first meets the
/// underside of scenery (the fraction of the segment and the face's
/// normal), or `None`. See [`crate::debris_roof::underside`] and
/// [`EffectPool::advance_under`].
pub type Roof<'a> = &'a dyn Fn(Vector3, Vector3) -> Option<RoofHit>;

impl Default for EffectPool {
    fn default() -> Self {
        Self::new()
    }
}

impl EffectPool {
    /// An unbound pool: 255 slots, none of which can hold anything.
    ///
    /// Faithful rather than inert. A scene that includes no effect library gets
    /// exactly this, and the original draws and spawns nothing for it.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slots: vec![
                Slot {
                    bound: None,
                    effect: None,
                    radius: 0.0,
                    sphere: 0.0,
                    ghost: None,
                };
                POOL_CAPACITY
            ],
            refused: 0,
            unbound: 0,
            spawns: 0,
            burst_cards: 0,
            clouds: Vec::new(),
            wrecks: Vec::new(),
            parts: Vec::new(),
            viewer: None,
            pending_sounds: Vec::new(),
            splash_sphere: SplashSphere::default(),
            debris_gravity: DebrisGravity::OneG,
            mover_gravity: ClassicGravity::MULTIPLIER_ONE,
            splash_bypass: true,
            debris_roof: DebrisRoof::Through,
            roof_tally: RoofTally::default(),
            cosmetic_draws: CosmeticDraws::Simulation,
            presentation_random: ClassicRandom::new(),
            launched: Vec::new(),
            next_fade: 1.0,
        }
    }

    /// **Whose stream the trail clouds draw from** (`RULE` version 84, ADR
    /// 0111; see [`crate::cosmetic_draws`]). Under
    /// [`CosmeticDraws::Simulation`], both builds' rule and a new pool's, a
    /// trail cloud is placed within the viewer's range (everywhere with
    /// none) and its draws come from the stream the caller hands the pool,
    /// the simulation's. Under [`CosmeticDraws::Presentation`], a net
    /// game's, they come from the pool's own stream, and a pool with no
    /// viewer places no cloud, a tracer's included. The recovered spawns
    /// and updates are handed that stream and are not otherwise changed.
    pub fn set_cosmetic_draws(&mut self, rule: CosmeticDraws) {
        self.cosmetic_draws = rule;
    }

    /// The cosmetic draws' rule.
    #[must_use]
    pub fn cosmetic_draws(&self) -> CosmeticDraws {
        self.cosmetic_draws
    }

    /// **Bounce a rising mover off the underside of scenery, or not** (wave
    /// 5, R17c, `RULE` version 78, a placeholder; see
    /// [`crate::debris_roof`]). Under [`DebrisRoof::Bounces`], the owner's
    /// departure in both presets, [`Self::advance_under`] casts each rising
    /// mover's move against its roof query and reflects the mover off the
    /// face where it meets one; under
    /// [`DebrisRoof::Through`], both builds' rule and a new pool's, nothing
    /// is cast and a card rises through anything above it.
    pub fn set_debris_roof(&mut self, rule: DebrisRoof) {
        self.debris_roof = rule;
    }

    /// The roof rule.
    #[must_use]
    pub fn debris_roof(&self) -> DebrisRoof {
        self.debris_roof
    }

    /// Every roof cast a rising mover made and every one that bounced it,
    /// since the pool was made: nought under [`DebrisRoof::Through`].
    #[must_use]
    pub fn roof_tally(&self) -> RoofTally {
        self.roof_tally
    }

    /// **Throw and drop the debris by `rule` on a map whose gravity is
    /// `map`** (wave 5, R17b, `RULE` version 74, a placeholder; see
    /// [`crate::debris_gravity`]). Under [`DebrisGravity::Map`], both
    /// builds', a mover thrown from now on leaves `1/m` as fast and falls at
    /// `map`, and a card's mover carries on after its slot expires; under
    /// [`DebrisGravity::OneG`], the rule before and a new pool's, every map
    /// throws and drops as at multiplier one. A 1 g map is the same either
    /// way but for a card still in the air when its slot expires.
    pub fn set_debris_gravity(&mut self, rule: DebrisGravity, map: ClassicGravity) {
        self.debris_gravity = rule;
        self.mover_gravity = rule.mover_gravity(map);
    }

    /// **Whether every damaging record splashes** (the difficulty record's
    /// `+2`, `0x10012953`): single player's `true`; a net game's splash
    /// option sets it ([`crate::match_options::MatchOptions::splash`]), and
    /// clear only the indices 22 and 35 sweep.
    pub fn set_splash_bypass(&mut self, bypass: bool) {
        self.splash_bypass = bypass;
    }

    /// The debris rule and the gravity it gives the movers.
    #[must_use]
    pub fn debris_gravity(&self) -> (DebrisGravity, ClassicGravity) {
        (self.debris_gravity, self.mover_gravity)
    }

    /// How many debris movers are carrying a card the player no longer sees,
    /// its slot expired (always nought under [`DebrisGravity::OneG`]).
    #[must_use]
    pub fn hidden_movers(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| {
                slot.ghost
                    .as_ref()
                    .is_some_and(|ghost| ghost.mover.is_some())
            })
            .count()
    }

    /// Every hidden card still moving, by its slot, and where it is: for a
    /// census or a debug view, since nothing draws it.
    pub fn hidden_cards(&self) -> impl Iterator<Item = (usize, Vector3)> + '_ {
        self.slots.iter().enumerate().filter_map(|(index, slot)| {
            slot.ghost
                .as_ref()
                .filter(|ghost| ghost.mover.is_some())
                .map(|ghost| (index, ghost.position))
        })
    }

    /// How many debris movers are still moving: every live card's, every
    /// hidden card's and every thrown part's.
    #[must_use]
    pub fn moving(&self) -> usize {
        let cards = self.live().filter(|effect| effect.mover.is_some()).count();
        let parts = self
            .parts
            .iter()
            .filter(|part| part.mover.is_some())
            .count();
        cards + self.hidden_movers() + parts
    }

    /// A section of `owner` was destroyed: throw one of its nodes from
    /// `position` with a mover, sixteen hit points and ten seconds
    /// (`0x10014CD0`). Returns whether a part was thrown; a full table throws
    /// nothing, as the original detaches and finishes the node at once.
    #[expect(
        clippy::too_many_arguments,
        reason = "the table entry's fields, and a caller names each"
    )]
    pub fn throw_part(
        &mut self,
        owner: u32,
        section: u8,
        node: i32,
        part: Option<usize>,
        position: Vector3,
        heading_degrees: f32,
        radius: f32,
    ) -> bool {
        if self.parts.len() >= THROWN_PART_CAPACITY {
            return false;
        }
        self.parts.push(ThrownPart {
            owner,
            section,
            node,
            part,
            position,
            heading_degrees,
            orientation: Orientation::IDENTITY,
            mover: Some(Mover::pending(position)),
            radius,
            hit_points: THROWN_PART_HIT_POINTS,
            remaining_ticks: THROWN_PART_LIFETIME_TICKS,
            wreck_model: false,
        });
        true
    }

    /// Mark the part thrown last as carrying its wreck's model; see
    /// [`ThrownPart::wreck_model`].
    pub fn mark_last_part_wreck_model(&mut self) {
        if let Some(part) = self.parts.last_mut() {
            part.wreck_model = true;
        }
    }

    /// A part of a wreck thrown apart by a removal (`0x10014CD0` with
    /// section 0): a body like a Mech's part, owned by nothing, named by the
    /// piece's `id`, starting at the orientation its wreck was carried to.
    /// Returns whether it was thrown; a full table throws nothing.
    pub fn throw_wreck_piece(
        &mut self,
        id: usize,
        position: Vector3,
        orientation: Orientation,
        radius: f32,
    ) -> bool {
        if !self.throw_part(
            WRECK_PIECE_OWNER,
            0,
            i32::try_from(id).unwrap_or(i32::MAX),
            Some(id),
            position,
            0.0,
            radius,
        ) {
            return false;
        }
        if let Some(part) = self.parts.last_mut() {
            part.orientation = orientation;
        }
        true
    }

    /// The parts thrown and not yet finished, for a renderer, and for the
    /// projectile sweep, which targets them by index into this slice.
    #[must_use]
    pub fn parts(&self) -> &[ThrownPart] {
        &self.parts
    }

    /// A projectile struck the thrown part at `index` (`0x10011690`): its
    /// damage comes off the part's hit points through `0x10015082`, and
    /// [`Self::advance`] explodes a part below zero. Returns whether a part
    /// was there to take it. The index is only good until the next
    /// [`Self::advance`], which is what retires parts.
    pub fn damage_part(&mut self, index: usize, damage: f32) -> bool {
        match self.parts.get_mut(index) {
            Some(part) => {
                part.hit_points -= damage;
                true
            }
            None => false,
        }
    }

    /// `0x10014EFC` and `0x100155F6`: tick every thrown part's mover, finish
    /// the ones whose ten seconds are up, and take each splash off the hit
    /// points of every part it reaches — sphere against sphere, as the
    /// actor sweep compares — exploding the ones that run out.
    fn step_parts(
        &mut self,
        ticks: i32,
        support: &dyn Fn(Vector3) -> f32,
        roof: Option<Roof<'_>>,
        random: &mut ClassicRandom,
        splashes: &[Splash],
    ) {
        let mut explode = Vec::new();
        let gravity = self.mover_gravity;
        let tally = &mut self.roof_tally;
        for part in &mut self.parts {
            part.remaining_ticks -= ticks.max(0);
            if part.remaining_ticks <= 0 {
                continue;
            }
            if let Some(mover) = part.mover.as_mut() {
                let mut position = part.position;
                let mut orientation = part.orientation;
                let living = step_mover_state(
                    &mut position,
                    &mut orientation,
                    mover,
                    part.radius,
                    ticks,
                    gravity,
                    support,
                    roof,
                    tally,
                    random,
                );
                part.position = position;
                part.orientation = orientation;
                if !living {
                    part.mover = None;
                }
            }
            for splash in splashes {
                if distance(splash.position, part.position) < splash.radius + part.radius {
                    part.hit_points -= splash.damage;
                }
            }
            if part.hit_points < 0.0 {
                explode.push(part.position);
                part.remaining_ticks = 0;
            }
        }
        self.parts.retain(|part| part.remaining_ticks > 0);
        for at in explode {
            let _ = self.spawn(THROWN_PART_EXPLOSION_INDEX, at, None);
            self.pending_sounds.push((THROWN_PART_EXPLOSION_INDEX, at));
        }
    }

    /// `0x100155F6`: one pulse against every thrown part, outside the pool's
    /// own update — the scripted nuke's third sweep. Sphere against sphere,
    /// the damage off the hit points, and a part that runs out explodes.
    pub fn splash_parts(&mut self, splash: &Splash) {
        let mut explode = Vec::new();
        for part in &mut self.parts {
            if part.remaining_ticks <= 0 {
                continue;
            }
            if distance(splash.position, part.position) < splash.radius + part.radius {
                part.hit_points -= splash.damage;
            }
            if part.hit_points < 0.0 {
                explode.push(part.position);
                part.remaining_ticks = 0;
            }
        }
        self.parts.retain(|part| part.remaining_ticks > 0);
        for at in explode {
            let _ = self.spawn(THROWN_PART_EXPLOSION_INDEX, at, None);
            self.pending_sounds.push((THROWN_PART_EXPLOSION_INDEX, at));
        }
    }

    /// The spawns the pool made on its own this step, for the caller to ask
    /// their sounds for.
    ///
    /// **The spawner's tail plays a sound on every spawn** (`0x10012753`), and
    /// three of this project's spawns do not go through the runtime's copy of
    /// that tail because the pool makes them itself: the death
    /// ([`DEATH_INDEX`], `267`), a thrown part exploding
    /// ([`THROWN_PART_EXPLOSION_INDEX`], `205`) and a wreck's small pop
    /// ([`WRECK_SMALL_POP_INDEX`], `227`). Those were silent until 2026-09-06,
    /// which is most of what the owner reported as missing explosion sounds —
    /// they are the loud ones. The pool cannot ask for a sound itself (audio
    /// is not this crate's business, which is why [`SOUNDS`] sits beside the
    /// table rather than in it), so it records them and the runtime drains
    /// this at the end of its step.
    ///
    /// The burst of four a pop can take instead authors no sound, and neither
    /// does the burst index generally, so nothing is recorded for those.
    #[must_use]
    pub fn take_pending_sounds(&mut self) -> Vec<(i32, Vector3)> {
        std::mem::take(&mut self.pending_sounds)
    }

    /// A Mech has died at `position`: spawn [`DEATH_INDEX`] there once and
    /// set the wreck burning for [`WRECK_BURN_TICKS`] (`0x1003B677`).
    ///
    /// The original's death frame also runs the burn's first chance in the
    /// same frame; here the first chance comes at the first frame of
    /// [`EffectPool::advance`] after this, which is a labelled difference of
    /// one frame.
    ///
    /// **`of` is the wreck, `owner` who the blast and the pops are credited
    /// to** (wave 5's D8): both builds spawn both with the wreck's killer,
    /// `[obj+0x13C]` (`0x1003292E`; see [`crate::kill_credit`]), while the
    /// burn rides the wreck itself ([`Self::burn_at`] finds it by `of`).
    pub fn ignite(
        &mut self,
        position: Vector3,
        of: Option<u32>,
        owner: Option<u32>,
    ) -> SpawnOutcome {
        let outcome = self.spawn(DEATH_INDEX, position, owner);
        self.pending_sounds.push((DEATH_INDEX, position));
        self.wrecks.push(Wreck {
            position,
            of,
            owner,
            remaining_ticks: WRECK_BURN_TICKS,
            pending_ticks: 0,
        });
        outcome
    }

    /// An emplacement has died at `position`: its wreck burns for
    /// [`WRECK_BURN_TICKS`] as a Mech's does, with no [`DEATH_INDEX`] (the
    /// class 3 destroyed arm, `0x10058DB9`), and its pops credited as
    /// [`Self::ignite`]'s (the arm calls the same burn, `0x10058DF1`).
    pub fn smoulder(&mut self, position: Vector3, of: Option<u32>, owner: Option<u32>) {
        self.wrecks.push(Wreck {
            position,
            of,
            owner,
            remaining_ticks: WRECK_BURN_TICKS,
            pending_ticks: 0,
        });
    }

    /// **Let the wreck `of` names go of its burn** (phase 2's D5): the actor
    /// is seated again by a regeneration, so the burn stays where it fell
    /// rather than following him. **And of the fires set on it**
    /// ([`Effect::anchor`]; ADR 0122, part three's third amendment): a
    /// flamer's fire on the wreck burns on where the wreck was, as its
    /// burn does, rather than riding the whole Mech to his start. A net
    /// game's alone (a regeneration and a newcomer's seat).
    pub fn release_wreck(&mut self, of: u32) {
        for wreck in &mut self.wrecks {
            if wreck.of == Some(of) {
                wreck.of = None;
            }
        }
        for effect in self
            .slots
            .iter_mut()
            .filter_map(|slot| slot.effect.as_mut())
            .filter(|effect| effect.anchor == Some(of))
        {
            effect.anchor = None;
            effect.struck_place = None;
        }
    }

    /// **Move the burn of the wreck `of` names to `position`**: both
    /// builds' burn spawns at the object's position as it is on each update
    /// (`0x1003292E` reads `+0x50..+0x58`; 8-bit `0x100247B0`), so a wreck
    /// that moves takes its burn with it. The runtime moves every wreck's
    /// under `crate::wreck_burn::WreckBurn::Follows` (V11) and only a flyer's
    /// falling wreck's under `AtDeath` (V10, every recording before `RULE`
    /// version 36).
    pub fn burn_at(&mut self, of: u32, position: Vector3) {
        for wreck in &mut self.wrecks {
            if wreck.of == Some(of) {
                wreck.position = position;
            }
        }
    }

    /// **Hold the burn of the wreck `of` names open** for this update: its
    /// ticks left set back to [`WRECK_BURN_TICKS`], so it cannot lapse while
    /// the runtime holds it and runs its own `0x712` ticks from the last
    /// update it was held. The runtime holds a flyer's wreck while it falls
    /// (V11, `crate::wreck_burn`, the owner's "burn until it lands"); nothing
    /// in the original holds one, since its flyer never falls.
    pub fn hold_burn(&mut self, of: u32) {
        for wreck in &mut self.wrecks {
            if wreck.of == Some(of) {
                wreck.remaining_ticks = WRECK_BURN_TICKS;
            }
        }
    }

    /// The wrecks burning, for a report.
    #[must_use]
    pub fn wrecks(&self) -> &[Wreck] {
        &self.wrecks
    }

    /// `0x10032994`: one frame of every wreck's burn, then the death of the
    /// ones whose deadline has passed.
    fn burn_wrecks(&mut self, ticks: i32, random: &mut ClassicRandom) {
        let mut pops = Vec::new();
        for wreck in &mut self.wrecks {
            wreck.remaining_ticks -= ticks.max(0);
            if wreck.remaining_ticks <= 0 {
                continue;
            }
            wreck.pending_ticks += ticks.max(0);
            while wreck.pending_ticks >= REFERENCE_FRAME_TICKS {
                wreck.pending_ticks -= REFERENCE_FRAME_TICKS;
                if random.modulo(100) > WRECK_POP_CHANCE_LIMIT {
                    continue;
                }
                let jitter_x = random.gaussian() / 2;
                let jitter_z = random.gaussian() / 2;
                let at = Vector3 {
                    x: wreck.position.x + jitter_x as f32,
                    y: wreck.position.y,
                    z: wreck.position.z + jitter_z as f32,
                };
                let code = if random.modulo(100) < WRECK_SMALL_POP_LIMIT {
                    WRECK_SMALL_POP_INDEX
                } else {
                    BURST_OF_FOUR
                };
                pops.push((code, at, wreck.owner));
            }
        }
        self.wrecks.retain(|wreck| wreck.remaining_ticks > 0);
        for (code, at, owner) in pops {
            let _ = self.spawn(code, at, owner);
            self.pending_sounds.push((code, at));
        }
    }

    /// Tell the pool where the camera is and how far it sees, for the
    /// trail's range test. The client sets it each frame; the soak never
    /// does.
    pub fn set_viewer(&mut self, position: Vector3, range: f32) {
        self.viewer = Some((position, range));
    }

    /// The trail clouds alive, for a renderer.
    #[must_use]
    pub fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    /// Shed a missile's trail cloud from `previous` along `moved`, as the
    /// projectile update's tail does through `0x1004DCC4`: within the
    /// viewer's reach and under the cap, and only then the sixty draws.
    /// Returns whether a cloud was placed.
    pub fn shed_missile_trail(
        &mut self,
        previous: Vector3,
        moved: Vector3,
        random: &mut ClassicRandom,
    ) -> bool {
        let in_range = self.cosmetic_draws.in_range(
            self.viewer
                .map(|(eye, range)| (distance(previous, eye), range)),
        );
        if !in_range || self.clouds.len() + 1 >= TRAIL_CAPACITY {
            return false;
        }
        // RULE 84: a net game's clouds draw from the presentation's stream.
        let random = match self.cosmetic_draws {
            CosmeticDraws::Simulation => random,
            CosmeticDraws::Presentation => &mut self.presentation_random,
        };
        self.clouds
            .push(Cloud::spawn_missile(previous, moved, random));
        true
    }

    /// Place a ballistic round's tracer puff at its creation, `0x1006CA61`:
    /// for a [`crate::projectiles::TRACER_TYPE`] spawn, a cloud
    /// [`crate::projectiles::TRACER_LEAD_VELOCITIES`] velocities ahead of the
    /// muzzle along the velocity, under the cap and with no range test —
    /// `0x1004E783` has none. Any other type places nothing.
    pub fn place_tracer(&mut self, spawn: &crate::projectiles::Spawn) {
        if spawn.weapon_type != crate::projectiles::TRACER_TYPE
            || self.clouds.len() + 1 >= TRAIL_CAPACITY
        {
            return;
        }
        // RULE 84: a pool with no viewer under a net game's rule, a
        // server's, places no cloud at all.
        if self.cosmetic_draws == CosmeticDraws::Presentation && self.viewer.is_none() {
            return;
        }
        let lead = crate::projectiles::TRACER_LEAD_VELOCITIES;
        let at = Vector3 {
            x: spawn.position.x + spawn.velocity.x * lead,
            y: spawn.position.y + spawn.velocity.y * lead,
            z: spawn.position.z + spawn.velocity.z * lead,
        };
        self.clouds.push(Cloud::spawn_tracer(at, spawn.velocity));
    }

    /// Give a slot its model's bounding radius, for the mover's ground
    /// contact. A renderer that assembled the models knows it; the pool does
    /// not.
    pub fn set_slot_radius(&mut self, slot: usize, radius: f32) {
        if let Some(entry) = self.slots.get_mut(slot) {
            entry.radius = radius;
        }
    }

    /// Give a slot its model's stored sphere, the farthest vertex from the
    /// middle of the box round its vertices (`[[node]+0x6C]+0x40`; see
    /// [`crate::splash_sphere`]), which a splash reaches by under
    /// [`SplashSphere::BoxCentre`]. A renderer that assembled the models knows
    /// it; the pool does not.
    pub fn set_slot_sphere(&mut self, slot: usize, radius: f32) {
        if let Some(entry) = self.slots.get_mut(slot) {
            entry.sphere = radius;
        }
    }

    /// **How far effect `index` splashes on this map**: the largest radius,
    /// under [`Self::splash_sphere`], among the slots the world bound to it,
    /// which is a splash's fixed reach for every record but the nuke and Arrow
    /// IV ([`splash_radius`]). Zero where nothing bound the index or no model
    /// radius was given.
    #[must_use]
    pub fn reach_of(&self, index: usize) -> f32 {
        let rule = self.splash_sphere;
        self.slots
            .iter()
            .filter(|slot| slot.bound == Some(index))
            .map(|slot| rule.radius(slot.radius, slot.sphere))
            .fold(0.0, f32::max)
    }

    /// How many burst cards the pool has placed altogether.
    #[must_use]
    pub fn burst_cards(&self) -> usize {
        self.burst_cards
    }

    /// A pool bound from a world's `XPLO` records, in the order the loader
    /// visits them.
    ///
    /// The loader takes slots from a running counter and **stops at 255**, so
    /// bindings past the capacity are dropped rather than wrapping. No shipped
    /// library authors more than 226.
    #[must_use]
    pub fn bind<I: IntoIterator<Item = usize>>(indices: I) -> Self {
        let mut pool = Self::new();
        for (slot, index) in pool.slots.iter_mut().zip(indices) {
            if index < TABLE_LEN {
                slot.bound = Some(index);
            }
        }
        pool
    }

    /// How many slots carry one effect index, which is that index's concurrency
    /// limit.
    #[must_use]
    pub fn bound_slots(&self, index: usize) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.bound == Some(index))
            .count()
    }

    /// Whether anything at all bound this index, and so whether it can spawn.
    #[must_use]
    pub fn can_spawn(&self, index: usize) -> bool {
        self.slots.iter().any(|slot| slot.bound == Some(index))
    }

    /// Spawn an effect from a **spawn code**: the index in the low byte and
    /// flags above it, which is what `0x10011EA8` takes (`& 0xFF` and
    /// `& 0xFF00` at its head). A plain index is a code with no flags.
    ///
    /// The spawner's first act is a jump table on the index, and three
    /// families take different paths:
    ///
    /// - **index 11 is a burst**: [`burst_count`] cards filled into dead
    ///   index-11 slots at the point, each with a [`Mover`], and no placement
    ///   or crowd test at all (`0x100120E9`, `0x1001314A`);
    /// - **the missile impacts and index 4** place their card and then spawn
    ///   [`BURST_OF_FOUR`] on top (`0x10011F96`, `0x10011FEF`). The same
    ///   arms remap the index by surface bits `0x400`, `0x2000` and `0x200`,
    ///   and those bits have no shipped writer, so the remaps are dead code
    ///   and not modelled — see
    ///   `docs/reverse-engineering/dead-ends-and-unreachable-code.md`;
    /// - **everything else** is one card in the first free slot bound to the
    ///   index, after the crowd test (`0x10012218`): a fourth live effect of
    ///   the index within [`CROWD_RADIUS`] is refused, unless the record is a
    ///   muzzle or carries [`CROWD_EXEMPT_FLAG`].
    ///
    /// The lifetime comes from the record rather than from the caller, because
    /// it is the record's: a caller that could choose it could outlive the fade
    /// the same field drives.
    pub fn spawn(&mut self, code: i32, position: Vector3, owner: Option<u32>) -> SpawnOutcome {
        if code < 0 {
            return SpawnOutcome::NoRecord;
        }
        let flags = code & 0xFF00;
        let index = code & 0xFF;
        let Some(record) = record_at(index) else {
            return SpawnOutcome::NoRecord;
        };
        let index = index as usize;
        if index == BURST_INDEX {
            return self.burst(position, owner, burst_count(flags));
        }
        if !self.can_spawn(index) {
            self.unbound += 1;
            return SpawnOutcome::Unbound;
        }
        let exempt = MUZZLE_INDICES.contains(&index) || record.flags & CROWD_EXEMPT_FLAG != 0;
        if !exempt {
            let crowd = self
                .live()
                .filter(|live| live.index == index)
                .filter(|live| distance(live.position, position) < CROWD_RADIUS)
                .count();
            if crowd >= CROWD_LIMIT {
                self.refused += 1;
                return SpawnOutcome::Crowded;
            }
        }
        let free = self
            .slots
            .iter()
            .position(|slot| slot.bound == Some(index) && slot.effect.is_none());
        let Some(slot) = free else {
            self.refused += 1;
            return SpawnOutcome::PoolFull;
        };
        self.spawns += 1;
        self.slots[slot].effect = Some(Effect {
            index,
            position,
            remaining_ticks: record.lifetime_ticks,
            owner,
            anchor: None,
            struck_place: None,
            generation: self.spawns,
            orientation: Orientation::IDENTITY,
            mover: None,
            lit: registers_light(index),
            launcher: None,
            splash_withheld: false,
            fade: 1.0,
        });
        if BURST_FOLLOWERS.contains(&index) {
            // The second effect, after the card is placed; its own outcome
            // is folded into the pool's counts.
            let _ = self.spawn(BURST_OF_FOUR, position, owner);
        }
        SpawnOutcome::Created(slot)
    }

    /// **Withhold the splash of the effect in `slot`** (`RULE` version 146,
    /// ADR 0309; [`crate::trap_markers`]): it is drawn, heard and aged as
    /// before, and its pool splash damages nothing. Only the scripted nukes
    /// of `lut1scn1`'s trap set on its bait ask it. An empty slot is left
    /// alone.
    pub fn withhold_splash(&mut self, slot: usize) {
        if let Some(effect) = self.slots.get_mut(slot).and_then(|s| s.effect.as_mut()) {
            effect.splash_withheld = true;
        }
    }

    /// **Spawn an effect where a shot struck**, knowing what it struck.
    ///
    /// The same as [`Self::spawn`] for every record but a tracking one. For
    /// that, the spawner `0x10011EA8` looks at the struck object: an actor
    /// with a node gets the effect parented to it, and anything else, the
    /// ground or a building, gets the effect where it landed with its
    /// lifetime cut to [`UNANCHORED_FIRE_TICKS`]. `struck` is the struck
    /// Mech's world handle, in the numbering the shot sources use, or `None`.
    pub fn spawn_on(
        &mut self,
        code: i32,
        position: Vector3,
        owner: Option<u32>,
        struck: Option<u32>,
    ) -> SpawnOutcome {
        let outcome = self.spawn(code, position, owner);
        if let SpawnOutcome::Created(slot) = outcome
            && let Some(effect) = self.slots[slot].effect.as_mut()
            && TABLE
                .get(effect.index)
                .is_some_and(EffectRecord::tracks_emitter)
        {
            match struck {
                Some(anchor) => effect.anchor = Some(anchor),
                None => effect.remaining_ticks = UNANCHORED_FIRE_TICKS,
            }
        }
        outcome
    }

    /// **The next shot's impact splashes `left` of what it would** (`RULE`
    /// version 160, ADR 0335): told before [`Self::spawn_from`], which spends
    /// it. A PPC's alone is asked; at nothing it splashes nothing.
    pub fn fade_next(&mut self, left: f32) {
        self.next_fade = left;
    }

    /// **Spawn a shot's impact effect, knowing its launcher** (`RULE`
    /// version 101, ADR 0204; see [`crate::splash_crowd`]).
    ///
    /// The card is [`Self::spawn_on`]'s, the original spawner's, in every
    /// case: what is drawn, lit, heard and drawn from the stream does not
    /// change, and the outcome returned is the card's. With no launcher
    /// (the original's rule, and every spawn no launcher fires) that is all.
    /// With one, a record that splashes and that the crowd test governs
    /// ([`Self::carried_by_launcher`]) takes its splash from the launcher's
    /// own ledger instead: the spawn is put to the spawner's two tests
    /// against that launcher's live splashes alone (a fourth of the index
    /// within [`CROWD_RADIUS`] is refused; it takes the first slot bound to
    /// the index that none of them holds, or is refused), and where both
    /// pass a [`LaunchedSplash`] is placed, drawn card or not. A card placed
    /// for such a spawn carries the launcher and splashes nothing itself.
    pub fn spawn_from(
        &mut self,
        code: i32,
        position: Vector3,
        owner: Option<u32>,
        struck: Option<u32>,
        launcher: Option<crate::splash_crowd::Launcher>,
    ) -> SpawnOutcome {
        let fade = std::mem::replace(&mut self.next_fade, 1.0);
        let outcome = self.spawn_on(code, position, owner, struck);
        if let SpawnOutcome::Created(slot) = outcome
            && let Some(card) = self.slots[slot].effect.as_mut()
        {
            card.fade = fade;
        }
        let Some(launcher) = launcher else {
            return outcome;
        };
        let Some(index) = Self::carried_by_launcher(code) else {
            return outcome;
        };
        if let SpawnOutcome::Created(slot) = outcome
            && let Some(card) = self.slots[slot].effect.as_mut()
        {
            card.launcher = Some(launcher);
        }
        let own = |splash: &&LaunchedSplash| splash.launcher == launcher && splash.index == index;
        let crowd = self
            .launched
            .iter()
            .filter(own)
            .filter(|splash| distance(splash.position, position) < CROWD_RADIUS)
            .count();
        if crowd >= CROWD_LIMIT {
            return outcome;
        }
        let held = |slot: usize| self.launched.iter().filter(own).any(|s| s.slot == slot);
        let Some(slot) = (0..self.slots.len())
            .find(|slot| self.slots[*slot].bound == Some(index) && !held(*slot))
        else {
            return outcome;
        };
        let Some(record) = TABLE.get(index) else {
            return outcome;
        };
        self.launched.push(LaunchedSplash {
            launcher,
            index,
            slot,
            position,
            remaining_ticks: record.lifetime_ticks,
            owner,
            fade,
        });
        outcome
    }

    /// **The index whose splash a launcher carries** under the per-launcher
    /// crowd (`RULE` version 101), from a spawn code: a record that splashes
    /// and that the crowd test governs, so not a burst (index 11, which
    /// splashes nothing and is never crowd-tested), a muzzle, a record with
    /// [`CROWD_EXEMPT_FLAG`] or one that tracks the Mech it struck.
    #[must_use]
    pub fn carried_by_launcher(code: i32) -> Option<usize> {
        if code < 0 {
            return None;
        }
        let record = record_at(code & 0xFF)?;
        let index = (code & 0xFF) as usize;
        let exempt = index == BURST_INDEX
            || MUZZLE_INDICES.contains(&index)
            || record.flags & CROWD_EXEMPT_FLAG != 0
            || record.tracks_emitter();
        (record.splashes() && !exempt).then_some(index)
    }

    /// Every launcher's live splash (`RULE` version 101), for a report or a
    /// harness waiting for a salvo's splash to end: a refused card's splash
    /// is not in [`Self::live`].
    pub fn launched(&self) -> impl Iterator<Item = &LaunchedSplash> {
        self.launched.iter()
    }

    /// **Age every launcher's splash by `ticks`** and report what each
    /// delivers this tick, with the slot that orders it, as
    /// [`Self::advance`] reports a card's: the pulse sized by the age before
    /// the decrement, the damage gate and the bypass byte as the card's.
    fn advance_launched(
        &mut self,
        ticks: i32,
        bypass: bool,
        sphere: SplashSphere,
    ) -> Vec<(usize, Splash)> {
        let slots = &self.slots;
        let mut carried = Vec::new();
        self.launched.retain_mut(|splash| {
            let Some(record) = TABLE.get(splash.index) else {
                return false;
            };
            if record.splashes()
                && splash.fade > 0.0
                && (bypass || SPLASH_INDICES.contains(&splash.index))
            {
                let elapsed = record.lifetime_ticks - splash.remaining_ticks;
                let slot = &slots[splash.slot];
                let under = |rule: SplashSphere| {
                    splash_radius(splash.index, elapsed, rule.radius(slot.radius, slot.sphere))
                };
                let scale = ticks.max(0) as f32;
                carried.push((
                    splash.slot,
                    Splash {
                        index: splash.index,
                        position: splash.position,
                        radius: under(sphere),
                        other_radius: under(sphere.other()),
                        damage: record.damage_per_tick * scale * splash.fade,
                        heat: record.heat_per_tick * scale * splash.fade,
                        owner: splash.owner,
                    },
                ));
            }
            splash.remaining_ticks -= ticks;
            splash.remaining_ticks > 0
        });
        // Stable: two launchers' splashes in one slot keep their order.
        carried.sort_by_key(|(slot, _)| *slot);
        carried
    }

    /// **Note where on its Mech the effect in `slot` was set**
    /// ([`Effect::struck_place`]): `local`, in the struck Mech's own frame
    /// ([`into_body`]). Only an effect set on a Mech ([`Effect::anchor`])
    /// takes it. For a renderer: the pool never reads it.
    pub fn set_struck_place(&mut self, slot: usize, local: Vector3) {
        if let Some(effect) = self.slots.get_mut(slot).and_then(|s| s.effect.as_mut())
            && effect.anchor.is_some()
        {
            effect.struck_place = Some(local);
        }
    }

    /// `0x1001314A`: fill `count` dead index-11 slots at the point, in slot
    /// order, each with a pending mover and the record's lifetime. A count of
    /// zero means every slot, which is the original's own default.
    fn burst(&mut self, position: Vector3, owner: Option<u32>, count: usize) -> SpawnOutcome {
        if !self.can_spawn(BURST_INDEX) {
            self.unbound += 1;
            return SpawnOutcome::Unbound;
        }
        let Some(record) = TABLE.get(BURST_INDEX) else {
            return SpawnOutcome::NoRecord;
        };
        let wanted = if count == 0 { POOL_CAPACITY } else { count };
        let mut placed = 0;
        for slot in &mut self.slots {
            if placed == wanted {
                break;
            }
            if slot.bound != Some(BURST_INDEX) || slot.effect.is_some() {
                continue;
            }
            // A hidden card's mover still carrying it is found by the
            // slot's node and reset for the new card (`0x10014B26`-
            // `0x10014B89`).
            slot.ghost = None;
            self.spawns += 1;
            slot.effect = Some(Effect {
                index: BURST_INDEX,
                position,
                remaining_ticks: record.lifetime_ticks,
                owner,
                anchor: None,
                struck_place: None,
                generation: self.spawns,
                orientation: Orientation::IDENTITY,
                mover: Some(Mover::pending(position)),
                lit: false,
                launcher: None,
                splash_withheld: false,
                fade: 1.0,
            });
            placed += 1;
        }
        if placed == 0 {
            self.refused += 1;
            return SpawnOutcome::PoolFull;
        }
        self.burst_cards += placed;
        SpawnOutcome::Burst(placed)
    }

    /// Move every effect that tracks to where the Mech it is set on now is.
    ///
    /// **Called before [`EffectPool::advance`]**, which is the order the update
    /// runs in: `0x10012881` tests the tracking bit and rewrites the instance's
    /// position before the damage block reads it. Only the flamer's persistent
    /// fire carries the bit, so on shipped data this moves very few entries.
    ///
    /// **It follows its [`Effect::anchor`], the Mech it struck, and not its
    /// owner.** The rewrite reads the effect's own node (`0x1005A74F`), which
    /// the spawner parented to the struck actor. Following the owner, as this
    /// did until 2026-09-23, moved every flamer's fire onto the Mech that
    /// fired it: an enemy flaming a building at close range burned itself to
    /// death.
    pub fn follow<F>(&mut self, locate: F)
    where
        F: Fn(u32) -> Option<Vector3>,
    {
        for effect in self
            .slots
            .iter_mut()
            .filter_map(|slot| slot.effect.as_mut())
        {
            let tracks = TABLE
                .get(effect.index)
                .is_some_and(EffectRecord::tracks_emitter);
            if !tracks {
                continue;
            }
            if let Some(anchor) = effect.anchor
                && let Some(position) = locate(anchor)
            {
                effect.position = position;
            }
        }
    }

    /// Advance every live effect by one frame's ticks, and report what splashed.
    ///
    /// **The order is the original's and it decides the first tick.** The damage
    /// block runs against the *pre-decrement* remaining lifetime, so a freshly
    /// spawned effect has an elapsed age of zero and therefore a radius of zero:
    /// the pulse starts as a point and grows. Decrementing first would give it a
    /// tick's worth of reach the moment it appeared.
    ///
    /// **Two sweeps are not reproduced.** Beside the splash, the update runs
    /// `0x10012D1A` and `0x100155F6` over two further object tables with the same
    /// per-tick damage, so in the original a burning wreck also damages what it
    /// overlaps. This project models neither table, and the gap is recorded
    /// rather than approximated.
    ///
    /// **The movers tick here too**, before the lifetime decrement, each
    /// against `support` — the surface height under a point, the same query
    /// the Mech stands on — and `random`, whose uniform stream the bounce's
    /// coin toss shares with every AI decision, as the original's does.
    pub fn advance(
        &mut self,
        ticks: i32,
        support: &dyn Fn(Vector3) -> f32,
        random: &mut ClassicRandom,
    ) -> Vec<Splash> {
        self.advance_movers(ticks, support, None, random)
    }

    /// [`Self::advance`], with **the roof a rising mover meets** (wave 5,
    /// R17c, `RULE` version 78, a placeholder): under
    /// [`DebrisRoof::Bounces`] each mover that rises this tick, a card's, a
    /// hidden card's or a thrown part's, asks `roof` once what its top's
    /// move meets above it and is reflected off it there
    /// ([`crate::debris_roof`]); under [`DebrisRoof::Through`] `roof` is
    /// never asked and this is [`Self::advance`] exactly.
    pub fn advance_under(
        &mut self,
        ticks: i32,
        support: &dyn Fn(Vector3) -> f32,
        roof: Roof<'_>,
        random: &mut ClassicRandom,
    ) -> Vec<Splash> {
        let roof = self.debris_roof.bounces().then_some(roof);
        self.advance_movers(ticks, support, roof, random)
    }

    fn advance_movers(
        &mut self,
        ticks: i32,
        support: &dyn Fn(Vector3) -> f32,
        roof: Option<Roof<'_>>,
        random: &mut ClassicRandom,
    ) -> Vec<Splash> {
        let mut splashes = Vec::new();
        // The wrecks burn in the Mech update, which runs before the effect
        // pool's; the clouds already in the air age and drift next, and where
        // the original runs its particle update relative to the mover pass
        // is not read, so that order is a choice.
        self.burn_wrecks(ticks, random);
        // RULE 84: a net game's clouds draw from the presentation's stream.
        let rule = self.cosmetic_draws;
        let cosmetic = &mut self.presentation_random;
        match rule {
            CosmeticDraws::Simulation => {
                self.clouds.retain_mut(|cloud| cloud.update(ticks, random));
            }
            CosmeticDraws::Presentation => {
                self.clouds
                    .retain_mut(|cloud| cloud.update(ticks, cosmetic));
            }
        }
        let sphere = self.splash_sphere;
        let gravity = self.mover_gravity;
        let outlives = self.debris_gravity.mover_outlives_slot();
        // `0x1004E460`: the trail, after the move, while the mover lives,
        // every three ticks, within the viewer's range, and under the cap.
        let viewer = self.viewer;
        let bypass = self.splash_bypass;
        let tally = &mut self.roof_tally;
        let clouds = &mut self.clouds;
        let mut shed = |trail: Option<(Vector3, Vector3)>, random: &mut ClassicRandom| {
            if let Some((previous, moved)) = trail {
                let in_range =
                    rule.in_range(viewer.map(|(eye, range)| (distance(previous, eye), range)));
                if in_range && clouds.len() + 1 < TRAIL_CAPACITY {
                    let random = match rule {
                        CosmeticDraws::Simulation => random,
                        CosmeticDraws::Presentation => &mut *cosmetic,
                    };
                    clouds.push(Cloud::spawn(previous, moved, random));
                }
            }
        };
        // The slot each card's splash came from, for RULE 101's merge below.
        let mut turns: Vec<usize> = Vec::new();
        for (turn, slot) in self.slots.iter_mut().enumerate() {
            let Some(effect) = slot.effect.as_mut() else {
                // Both builds' mover carrying a card its slot no longer
                // holds (`RULE` 74): it moves, bounces and sheds in the
                // slot's turn, as it did while the card was live.
                if let Some(ghost) = slot.ghost.as_mut() {
                    let trail = step_card(
                        &mut ghost.position,
                        &mut ghost.orientation,
                        &mut ghost.mover,
                        slot.radius,
                        ticks,
                        gravity,
                        support,
                        roof,
                        tally,
                        random,
                    );
                    if ghost.mover.is_none() {
                        slot.ghost = None;
                    }
                    shed(trail, random);
                }
                continue;
            };
            let Some(record) = TABLE.get(effect.index) else {
                slot.effect = None;
                continue;
            };
            if effect.mover.is_some() {
                let trail = step_card(
                    &mut effect.position,
                    &mut effect.orientation,
                    &mut effect.mover,
                    slot.radius,
                    ticks,
                    gravity,
                    support,
                    roof,
                    tally,
                    random,
                );
                shed(trail, random);
            }
            // The splash test's two halves (`0x10012953`): the record's damage
            // gate, then the bypass byte or the index pair. A card whose
            // launcher's ledger carries its splash (RULE 101) only draws, and
            // so does one whose splash is withheld (RULE 146, lut1's trap).
            let carried = effect.launcher.is_some();
            if !carried
                && !effect.splash_withheld
                && effect.fade > 0.0
                && record.splashes()
                && (bypass || SPLASH_INDICES.contains(&effect.index))
            {
                // **The model's radius by the pool's rule** (D7): its stored
                // sphere, both builds' `[[node]+0x6C]+0x40`, or before `RULE`
                // version 40 the farthest corner from its origin.
                let elapsed = effect.elapsed_ticks();
                let under = |rule: SplashSphere| {
                    splash_radius(effect.index, elapsed, rule.radius(slot.radius, slot.sphere))
                };
                let scale = ticks.max(0) as f32;
                splashes.push(Splash {
                    index: effect.index,
                    position: effect.position,
                    radius: under(sphere),
                    other_radius: under(sphere.other()),
                    damage: record.damage_per_tick * scale * effect.fade,
                    heat: record.heat_per_tick * scale * effect.fade,
                    owner: effect.owner,
                });
                turns.push(turn);
            }
            effect.remaining_ticks -= ticks;
            if effect.remaining_ticks <= 0 {
                // The slot is freed and the card hidden (`0x10012AE1`-
                // `0x10012B48`); both builds leave its mover running.
                if outlives && effect.mover.is_some() {
                    slot.ghost = Some(Ghost {
                        position: effect.position,
                        orientation: effect.orientation,
                        mover: effect.mover,
                    });
                }
                slot.effect = None;
            }
        }
        // **Each launcher's splashes** (RULE 101), in among the cards' by the
        // slot each would hold alone: where one launcher fires alone, its
        // splashes come in the turns its cards' did. Nothing under the
        // original's rule, whose ledger is empty.
        if !self.launched.is_empty() {
            let carried = self.advance_launched(ticks, bypass, sphere);
            splashes = merge_by_turn(splashes, &turns, carried);
        }
        self.step_parts(ticks, support, roof, random, &splashes);
        splashes
    }

    /// Every live effect, for a renderer or a report.
    pub fn live(&self) -> impl Iterator<Item = &Effect> {
        self.slots.iter().filter_map(|slot| slot.effect.as_ref())
    }

    /// Every live effect with the slot it occupies.
    ///
    /// **A renderer wants the slot, not the index.** The index says which record
    /// the effect is; the slot says which of that index's authored appearances
    /// it got, and those differ. [`EffectPool::bind`] fills slot `n` from the
    /// world's `n`th binding, so a caller that built the pool from an
    /// `EffectLibrary` can use this to reach the model that binding named.
    pub fn live_slots(&self) -> impl Iterator<Item = (usize, &Effect)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(slot, entry)| entry.effect.as_ref().map(|effect| (slot, effect)))
    }

    /// How many slots are in use.
    #[must_use]
    pub fn live_count(&self) -> usize {
        self.live().count()
    }

    /// How many spawns the pool has refused because every slot bound to the
    /// requested index was already live.
    #[must_use]
    pub fn refused(&self) -> usize {
        self.refused
    }

    /// How many spawns asked for an index nothing bound.
    ///
    /// Counted apart from [`EffectPool::refused`] because it means something
    /// different: a refusal is a busy moment, and this is a world that has no
    /// appearance for the effect at all and never will.
    #[must_use]
    pub fn unbound(&self) -> usize {
        self.unbound
    }
}

/// **The cards' splashes and the launchers' in one list by slot** (`RULE`
/// 101): `cards` in their slots' order (`turns[k]` the slot of `cards[k]`),
/// each of `carried` (sorted by slot) before the first card of a later slot,
/// after a card of its own.
fn merge_by_turn(
    cards: Vec<Splash>,
    turns: &[usize],
    carried: Vec<(usize, Splash)>,
) -> Vec<Splash> {
    let mut merged = Vec::with_capacity(cards.len() + carried.len());
    let mut carried = carried.into_iter().peekable();
    for (card, turn) in cards.into_iter().zip(turns) {
        while let Some((_, splash)) = carried.next_if(|(slot, _)| slot < turn) {
            merged.push(splash);
        }
        merged.push(card);
    }
    merged.extend(carried.map(|(_, splash)| splash));
    merged
}

fn distance(a: Vector3, b: Vector3) -> f32 {
    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// `0x100150C7`: one frame of a debris card's flight.
///
/// The vertical axis integrates under the mover's own gravity
/// ([`Mover::gravity`]: [`MOVER_GRAVITY`] at multiplier one) on the card's
/// **underside**, half a radius below its origin, and the support height is
/// queried at that underside's position before the move. A card that is
/// falling and ends the frame at or below the surface has landed: it is put
/// on the surface, its vertical velocity is reversed and halved, on half the
/// landings (`random_mod(2)`) the vertical is halved again and the
/// horizontal velocity reversed and halved, and the spin is reversed and
/// halved. A landing too slow to bounce — slower downward than
/// [`MOVER_BOUNCE_FLOOR`], or one that was still rising when it met the
/// surface — frees the mover, and the card rests where it lies. Then the
/// card moves by its velocity and turns by its spin, both per tick.
///
/// The original calls `0x1001572E` on the node when a rising card meets the
/// surface; what that does is not read.
///
/// Over a card's position, orientation and mover, whether the card is live
/// or hidden past its slot's life ([`Ghost`]); returns the trail's span when
/// a cloud is due.
#[expect(
    clippy::too_many_arguments,
    reason = "the card's three fields apart, so a live card and a hidden one share it"
)]
fn step_card(
    position: &mut Vector3,
    orientation: &mut Orientation,
    slot_mover: &mut Option<Mover>,
    radius: f32,
    ticks: i32,
    gravity: ClassicGravity,
    support: &dyn Fn(Vector3) -> f32,
    roof: Option<Roof<'_>>,
    tally: &mut RoofTally,
    random: &mut ClassicRandom,
) -> Option<(Vector3, Vector3)> {
    let mover = slot_mover.as_mut()?;
    let living = step_mover_state(
        position,
        orientation,
        mover,
        radius,
        ticks,
        gravity,
        support,
        roof,
        tally,
        random,
    );
    if !living {
        *slot_mover = None;
        return None;
    }
    // The trail, on the original's frame cadence: the cloud spans the move
    // since the last one was shed. A card's mover is mode 1; a thrown part's
    // is mode 2 and sheds nothing, which is why the trail is decided here
    // and not in the state step.
    mover.trail_ticks += ticks.max(0);
    if mover.trail_ticks < TRAIL_UPDATE_TICKS {
        return None;
    }
    mover.trail_ticks = 0;
    let start = mover.trail_start;
    mover.trail_start = *position;
    let moved = Vector3 {
        x: position.x - start.x,
        y: position.y - start.y,
        z: position.z - start.z,
    };
    Some((start, moved))
}

/// The mover's tick on any body — a debris card or a thrown part — over the
/// body's position and orientation. Returns whether the mover still lives.
/// An unthrown mover is thrown under `gravity` first (`0x10014BDF`).
///
/// **The roof** (wave 5, R17c, `RULE` version 78; `Some` only under
/// [`DebrisRoof::Bounces`]): a body that has not landed this tick and whose
/// underside rises asks `roof` once what its top, half a radius above its
/// origin, meets on this tick's move; where it meets the underside of
/// scenery the move is cut there and the body set
/// [`ROOF_CLEARANCE`] clear of the face along its normal, and its velocity
/// is reflected about the normal, halved along it ([`reflect`]), the spin
/// kept and nothing drawn; it falls at the map's gravity from there. Every
/// ask and every bounce is counted in `tally`.
#[expect(
    clippy::too_many_arguments,
    reason = "the body's fields and the pool's gravity, which a card and a part share"
)]
fn step_mover_state(
    position: &mut Vector3,
    orientation: &mut Orientation,
    mover: &mut Mover,
    radius: f32,
    ticks: i32,
    gravity: ClassicGravity,
    support: &dyn Fn(Vector3) -> f32,
    roof: Option<Roof<'_>>,
    tally: &mut RoofTally,
    random: &mut ClassicRandom,
) -> bool {
    if !mover.thrown {
        mover.throw_under(random, gravity);
    }
    mover.previous = *position;
    let underside = position.y - radius / MOVER_BOUNCE_DIVISOR;
    let rising = mover.velocity.y > 0.0;
    let mut vertical = AxisMotion {
        position: underside,
        velocity: mover.velocity.y,
    };
    integrate_classic_axis(&mut vertical, mover.gravity, ticks.max(0) as u32);
    let mut freed = false;
    let mut landed = false;
    if vertical.velocity <= 0.0 {
        let ground = support(Vector3 {
            x: position.x,
            y: underside,
            z: position.z,
        });
        if vertical.position <= ground {
            landed = true;
            if rising {
                freed = true;
            }
            if vertical.velocity > MOVER_BOUNCE_FLOOR {
                freed = true;
            }
            vertical.position = ground;
            vertical.velocity = -(vertical.velocity / MOVER_BOUNCE_DIVISOR);
            if random.modulo(2) != 0 {
                vertical.velocity /= MOVER_BOUNCE_DIVISOR;
                mover.velocity.x = -(mover.velocity.x / MOVER_BOUNCE_DIVISOR);
                mover.velocity.z = -(mover.velocity.z / MOVER_BOUNCE_DIVISOR);
            }
            mover.spin.x = -(mover.spin.x / MOVER_BOUNCE_DIVISOR);
            mover.spin.y = -(mover.spin.y / MOVER_BOUNCE_DIVISOR);
            mover.spin.z = -(mover.spin.z / MOVER_BOUNCE_DIVISOR);
        }
    }
    let delta = ticks.max(0) as f32;
    let mut moved = Vector3 {
        x: delta * mover.velocity.x,
        y: vertical.position - underside,
        z: delta * mover.velocity.z,
    };
    // The roof (R17c, `RULE` 78): cast only while rising, never on a
    // landing's tick.
    if let Some(roof) = roof
        && !landed
        && moved.y > 0.0
    {
        tally.casts += 1;
        let top = radius / MOVER_BOUNCE_DIVISOR;
        let from = Vector3 {
            x: position.x,
            y: position.y + top,
            z: position.z,
        };
        let to = Vector3 {
            x: from.x + moved.x,
            y: from.y + moved.y,
            z: from.z + moved.z,
        };
        if let Some(hit) = roof(from, to) {
            tally.bounces += 1;
            // To where the top meets the face, then a centimetre clear of
            // it along its normal, so the next move starts off it.
            let n = hit.normal;
            moved = Vector3 {
                x: moved.x * hit.fraction + n.x * ROOF_CLEARANCE,
                y: moved.y * hit.fraction + n.y * ROOF_CLEARANCE,
                z: moved.z * hit.fraction + n.z * ROOF_CLEARANCE,
            };
            // The velocity mirrored about the normal, halved along it, as
            // the 16-bit landing halves the vertical it reverses; no coin.
            let bounced = reflect(
                Vector3 {
                    x: mover.velocity.x,
                    y: vertical.velocity,
                    z: mover.velocity.z,
                },
                n,
            );
            mover.velocity.x = bounced.x;
            mover.velocity.z = bounced.z;
            vertical.velocity = bounced.y;
        }
    }
    mover.velocity.y = vertical.velocity;
    position.x += moved.x;
    position.y += moved.y;
    position.z += moved.z;
    let spin = mover.spin;
    orientation.rotate_by_degrees(delta * spin.x, delta * spin.y, delta * spin.z);
    !freed
}

#[cfg(test)]
mod burst_tests {
    use super::*;

    fn at(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    fn flat(_: Vector3) -> f32 {
        0.0
    }

    /// Sixteen with the `0x1000` bit, four with `0x100` or `0x200`, else eight.
    #[test]
    fn the_burst_count_follows_the_flag_byte() {
        assert_eq!(burst_count(0x1000), 16);
        assert_eq!(burst_count(0x100), 4);
        assert_eq!(burst_count(0x200), 4);
        assert_eq!(burst_count(0), 8);
        assert_eq!(BURST_OF_FOUR, 0x10B);
    }

    /// A ballistic impact fills eight index-11 slots at the point, each with a
    /// pending mover; a second impact takes the next eight; the thirty-two
    /// the shipped library binds are all it can ever have in the air.
    #[test]
    fn a_ballistic_impact_is_a_burst_of_eight_cards() {
        let mut pool = EffectPool::bind(std::iter::repeat_n(BURST_INDEX, BURST_SLOTS_SHIPPED));
        let here = at(100.0, 50.0, -200.0);
        assert_eq!(pool.spawn(11, here, Some(7)), SpawnOutcome::Burst(8));
        assert_eq!(pool.live_count(), 8);
        for effect in pool.live() {
            assert_eq!(effect.index, BURST_INDEX);
            assert_eq!(effect.position, here);
            assert_eq!(effect.owner, Some(7));
            assert_eq!(effect.remaining_ticks, 1810);
            assert!(effect.mover.is_some_and(|mover| !mover.thrown));
            assert_eq!(effect.orientation, Orientation::IDENTITY);
        }
        for _ in 0..3 {
            assert_eq!(pool.spawn(11, here, None), SpawnOutcome::Burst(8));
        }
        assert_eq!(pool.live_count(), 32);
        assert_eq!(pool.spawn(11, here, None), SpawnOutcome::PoolFull);
        assert_eq!(pool.burst_cards(), 32);
        // A burst of four takes what is left.
        let mut random = ClassicRandom::new();
        pool.advance(2000, &flat, &mut random);
        assert_eq!(pool.live_count(), 0);
        assert_eq!(
            pool.spawn(BURST_OF_FOUR, here, None),
            SpawnOutcome::Burst(4)
        );
        assert_eq!(pool.spawn(11 | 0x1000, here, None), SpawnOutcome::Burst(16));
    }

    /// A missile impact places its own card and then a burst of four; a laser
    /// impact places its card alone.
    #[test]
    fn a_missile_impact_adds_a_burst_of_four() {
        let mut pool = EffectPool::bind(
            [3, 0]
                .into_iter()
                .chain(std::iter::repeat_n(BURST_INDEX, 8)),
        );
        let here = at(0.0, 0.0, 0.0);
        assert_eq!(pool.spawn(3, here, None), SpawnOutcome::Created(0));
        assert_eq!(pool.live_count(), 5);
        assert_eq!(pool.burst_cards(), 4);
        assert_eq!(pool.spawn(0, here, None), SpawnOutcome::Created(1));
        assert_eq!(pool.live_count(), 6);
        // A missile against a world that bound no debris still places its card.
        let mut bare = EffectPool::bind([3]);
        assert_eq!(bare.spawn(3, here, None), SpawnOutcome::Created(0));
        assert_eq!(bare.unbound(), 1, "the burst's refusal is counted");
    }

    /// The fourth live effect of an index within 500 units is refused, one
    /// farther away is not, and a muzzle or `ArrowIV` is never refused.
    #[test]
    fn a_fourth_effect_of_one_index_in_a_crowd_is_refused() {
        let mut pool = EffectPool::bind([0, 0, 0, 0, 0, 28, 28, 28, 28, 35, 35, 35, 35]);
        let here = at(0.0, 0.0, 0.0);
        for _ in 0..3 {
            assert!(matches!(
                pool.spawn(0, here, None),
                SpawnOutcome::Created(_)
            ));
        }
        assert_eq!(
            pool.spawn(0, at(300.0, 0.0, 399.0), None),
            SpawnOutcome::Crowded
        );
        assert_eq!(pool.refused(), 1);
        assert!(matches!(
            pool.spawn(0, at(0.0, 0.0, 600.0), None),
            SpawnOutcome::Created(_)
        ));
        for _ in 0..4 {
            assert!(matches!(
                pool.spawn(28, here, None),
                SpawnOutcome::Created(_)
            ));
        }
        for _ in 0..4 {
            assert!(matches!(
                pool.spawn(35, here, None),
                SpawnOutcome::Created(_)
            ));
        }
        assert_eq!(pool.refused(), 1);
    }

    /// A negative code is nothing; the flag byte does not change a plain
    /// card's record.
    #[test]
    fn a_spawn_code_is_an_index_and_a_flag_byte() {
        let mut pool = EffectPool::bind([0]);
        assert_eq!(
            pool.spawn(-1, at(0.0, 0.0, 0.0), None),
            SpawnOutcome::NoRecord
        );
        assert_eq!(
            pool.spawn(0x100, at(0.0, 0.0, 0.0), None),
            SpawnOutcome::Created(0)
        );
    }

    /// The throw is six Gaussian draws in the table's order: X and Z
    /// velocities, the Y velocity biased upward, then three spins.
    #[test]
    fn a_card_is_thrown_by_six_gaussian_draws_on_its_first_tick() {
        let mut pool = EffectPool::bind([BURST_INDEX]);
        pool.spawn(11, at(0.0, 1000.0, 0.0), None);
        let mut random = ClassicRandom::new();
        let table = *random.gaussian_table();
        pool.advance(1, &flat, &mut random);
        assert_eq!(random.gaussian_cursor(), 6);
        assert_eq!(
            random.cursor(),
            0,
            "no bounce, and no cloud before the third tick"
        );
        let card = pool.live().next().unwrap();
        let mover = card.mover.expect("still flying");
        assert!(mover.thrown);
        let per = |draw: i32| draw as f32 * MOVER_VELOCITY_PER_UNIT;
        assert_eq!(mover.velocity.x, per(table[0]));
        assert_eq!(mover.velocity.z, per(table[1]));
        assert_eq!(
            mover.velocity.y,
            per(table[2] + MOVER_UPWARD_BIAS) + MOVER_GRAVITY,
            "the vertical has taken one tick of gravity"
        );
        assert_eq!(mover.spin.x, table[3] as f32 * MOVER_SPIN_PER_UNIT);
        assert_eq!(mover.spin.y, table[4] as f32 * MOVER_SPIN_PER_UNIT);
        assert_eq!(mover.spin.z, table[5] as f32 * MOVER_SPIN_PER_UNIT);
        assert_eq!(mover.previous, at(0.0, 1000.0, 0.0));
        assert_eq!(card.position.x, mover.velocity.x);
        assert_eq!(card.position.z, mover.velocity.z);
        assert_ne!(card.orientation, Orientation::IDENTITY);
    }

    /// A card thrown up comes down, lands on the surface, bounces with its
    /// vertical velocity reversed and halved, and comes to rest with its
    /// underside on the ground and its mover freed.
    #[test]
    fn a_card_falls_bounces_and_comes_to_rest_on_the_support() {
        let mut pool = EffectPool::bind([BURST_INDEX]);
        pool.set_slot_radius(0, 20.0);
        pool.spawn(11, at(0.0, 10.0, 0.0), None);
        let mut random = ClassicRandom::new();
        let mut peak = 0.0f32;
        let mut bounces = 0;
        let mut last_vertical = 0.0f32;
        for _ in 0..4000 {
            pool.advance(1, &flat, &mut random);
            let card = pool.live().next().unwrap();
            peak = peak.max(card.position.y);
            let Some(mover) = card.mover else {
                break;
            };
            if last_vertical < 0.0 && mover.velocity.y > 0.0 {
                bounces += 1;
                // The landing tick takes its gravity first, then reverses
                // and halves what is left.
                let arriving = last_vertical + MOVER_GRAVITY;
                assert!(
                    mover.velocity.y <= -arriving / MOVER_BOUNCE_DIVISOR + 1e-3,
                    "reversed and at least halved: {arriving} -> {}",
                    mover.velocity.y
                );
            }
            last_vertical = mover.velocity.y;
        }
        let card = pool.live().next().unwrap();
        assert!(card.mover.is_none(), "freed after its last bounce");
        assert!(peak > 10.0, "it went up first");
        assert!(bounces >= 1, "and bounced at least once");
        assert!(
            (card.position.y - 10.0).abs() < 1e-3,
            "resting with its underside on the ground: {}",
            card.position.y
        );
        assert!(
            random.cursor() >= bounces,
            "each landing tossed the shared coin"
        );
    }

    /// A landing on ground the query answers as 300 rests at 300 plus half
    /// the radius, and the query is asked where the underside was: the last
    /// one, made on the tick the card came to rest, is within a slow tick of
    /// the ground and five units under the card's origin.
    #[test]
    fn the_support_is_asked_under_the_cards_underside() {
        let mut pool = EffectPool::bind([BURST_INDEX]);
        pool.set_slot_radius(0, 10.0);
        pool.spawn(11, at(50.0, 400.0, 50.0), None);
        let mut random = ClassicRandom::new();
        let asked = std::cell::RefCell::new(Vec::new());
        let raised = |query: Vector3| {
            asked.borrow_mut().push(query);
            300.0
        };
        for _ in 0..4000 {
            pool.advance(1, &raised, &mut random);
            if pool.live().next().unwrap().mover.is_none() {
                break;
            }
        }
        let card = pool.live().next().unwrap();
        assert!(card.mover.is_none());
        assert!(
            (card.position.y - 305.0).abs() < 1e-3,
            "{}",
            card.position.y
        );
        let last = *asked.borrow().last().expect("the ground was asked");
        assert!(
            (last.y - 300.0).abs() < 1.0,
            "asked at the underside, {last:?}"
        );
        assert!(
            asked.borrow().iter().all(|query| query.y <= 2000.0 + 400.0),
            "never above the throw"
        );
    }

    /// A living mover sheds a cloud of twenty particles along its move every
    /// three ticks, spaced from two to twenty-one twentieths of that move and
    /// jittered by the table's draws, and the cloud takes half the move as
    /// its velocity.
    #[test]
    fn a_living_card_sheds_a_cloud_along_its_move_every_three_ticks() {
        let mut pool = EffectPool::bind([BURST_INDEX]);
        pool.spawn(11, at(0.0, 1000.0, 0.0), None);
        let mut random = ClassicRandom::new();
        let uniform = *random.uniform_table();
        pool.advance(1, &flat, &mut random);
        pool.advance(1, &flat, &mut random);
        assert!(pool.clouds().is_empty(), "nothing before the third tick");
        pool.advance(1, &flat, &mut random);
        assert_eq!(pool.clouds().len(), 1);
        assert_eq!(random.cursor(), 60, "three draws per particle");
        let card = pool.live().next().unwrap();
        let mover = card.mover.expect("flying");
        let cloud = pool.clouds()[0];
        assert_eq!(
            cloud.origin,
            at(0.0, 1000.0, 0.0),
            "the node where the flight began"
        );
        let moved = at(card.position.x, card.position.y - 1000.0, card.position.z);
        assert!((cloud.velocity.x - moved.x / 2.0).abs() < 1e-6);
        assert!((cloud.velocity.y - moved.y / 2.0).abs() < 1e-6);
        assert_eq!(cloud.age_ticks, 0);
        for (i, offset) in cloud.offsets.iter().enumerate() {
            let along = (i + 2) as f32 / 20.0;
            let jitter_x = (uniform[i * 3] % 4) as f32 - 2.0;
            let jitter_y = (uniform[i * 3 + 1] % 50) as f32 - 25.0;
            let jitter_z = (uniform[i * 3 + 2] % 4) as f32 - 2.0;
            assert!(
                (offset.x - (along * moved.x + jitter_x)).abs() < 1e-3,
                "particle {i} x"
            );
            assert!(
                (offset.y - (along * moved.y + jitter_y)).abs() < 1e-3,
                "particle {i} y"
            );
            assert!(
                (offset.z - (along * moved.z + jitter_z)).abs() < 1e-3,
                "particle {i} z"
            );
        }
        assert_eq!(
            mover.trail_start, card.position,
            "the next cloud starts here"
        );
        // Three ticks on, another is shed and the first has drifted once.
        for _ in 0..3 {
            pool.advance(1, &flat, &mut random);
        }
        assert_eq!(pool.clouds().len(), 2);
        assert_eq!(pool.clouds()[0].age_ticks, 3);
        let drifted = pool.clouds()[0].origin;
        assert!(
            (drifted.x - (cloud.origin.x + cloud.velocity.x)).abs() < 1e-3,
            "half the move"
        );
        assert!(
            drifted.y >= cloud.origin.y + cloud.velocity.y - 1e-3
                && drifted.y <= cloud.origin.y + cloud.velocity.y + 9.0 + 1e-3,
            "and a rise of nought to nine"
        );
    }

    /// A cloud drifts at its velocity plus a random rise once per three
    /// ticks, walks its palette ramp from 0xDE down by sevenths of its life,
    /// and dies after 45 ticks.
    #[test]
    fn a_cloud_rises_walks_its_colour_ramp_and_dies_at_forty_five_ticks() {
        let mut random = ClassicRandom::new();
        let mut cloud = Cloud::spawn(at(0.0, 0.0, 0.0), at(20.0, 0.0, 0.0), &mut random);
        assert_eq!(cloud.velocity, at(10.0, 0.0, 0.0));
        assert_eq!(cloud.palette_index(), 0xDE);
        let before = random.cursor();
        assert!(cloud.update(1, &mut random));
        assert_eq!(random.cursor(), before, "no update before three ticks");
        assert_eq!(cloud.origin, at(0.0, 0.0, 0.0));
        assert!(cloud.update(2, &mut random));
        assert_eq!(random.cursor(), before + 1, "one draw an update");
        assert!((cloud.origin.x - 10.0).abs() < 1e-6, "half the move, once");
        assert!(
            cloud.origin.y >= 0.0 && cloud.origin.y <= 9.0,
            "rose by 0 to 9: {}",
            cloud.origin.y
        );
        cloud.age_ticks = 44;
        cloud.pending_ticks = 0;
        assert_eq!(cloud.palette_index(), 0xDE - 6);
        assert!(cloud.update(1, &mut random));
        assert_eq!(cloud.age_ticks, 45);
        assert_eq!(cloud.palette_index(), 0xDE - 7);
        assert!(!cloud.update(1, &mut random), "dead past 45");
    }

    /// A card farther from the viewer than its range sheds nothing, and the
    /// pool never holds the thousandth cloud.
    #[test]
    fn the_trail_keeps_to_the_viewers_range_and_the_cap() {
        let mut far = EffectPool::bind([BURST_INDEX]);
        far.set_viewer(at(100_000.0, 0.0, 0.0), 5_000.0);
        far.spawn(11, at(0.0, 1000.0, 0.0), None);
        let mut random = ClassicRandom::new();
        for _ in 0..6 {
            far.advance(1, &flat, &mut random);
        }
        assert!(far.clouds().is_empty());
        assert_eq!(random.cursor(), 0, "and drew nothing for it");

        // A test pool of 128 cards, four times the shipped library's, so the
        // cap is reachable: 128 cards shedding every three ticks over the
        // clouds' 45-tick life would be 1,920 clouds.
        let mut crowded = EffectPool::bind(std::iter::repeat_n(BURST_INDEX, 128));
        for _ in 0..8 {
            assert_eq!(
                crowded.spawn(11 | BURST_OF_SIXTEEN_FLAG, at(0.0, 5000.0, 0.0), None),
                SpawnOutcome::Burst(16)
            );
        }
        for _ in 0..45 {
            crowded.advance(1, &flat, &mut random);
        }
        assert_eq!(
            crowded.clouds().len(),
            TRAIL_CAPACITY - 1,
            "capped one under the pool"
        );
    }

    /// A death spawns effect 13 once and sets the wreck burning; each frame
    /// of the burn draws its chance, and a pop is a small explosion or a
    /// burst of four at a jittered point, with the owner the wreck's killer
    /// (D8: both builds' `[obj+0x13C]`), while the burn is found by the
    /// wreck's own handle.
    #[test]
    fn a_death_explodes_once_and_the_wreck_pops_while_it_burns() {
        let mut pool = EffectPool::bind(
            [13, 13, 3, 3, 3, 3]
                .into_iter()
                .chain(std::iter::repeat_n(BURST_INDEX, 32)),
        );
        let here = at(1000.0, 0.0, -500.0);
        // Wreck 5, killed by 9.
        assert_eq!(
            pool.ignite(here, Some(5), Some(9)),
            SpawnOutcome::Created(0)
        );
        // The viewer out of range, so the pop's debris sheds no trail and
        // the uniform draws below are the burn's alone.
        pool.set_viewer(at(1.0e7, 0.0, 0.0), 1.0);
        assert_eq!(pool.wrecks().len(), 1);
        assert_eq!(pool.wrecks()[0].remaining_ticks, 0x712);
        assert_eq!(
            (pool.wrecks()[0].of, pool.wrecks()[0].owner),
            (Some(5), Some(9))
        );
        // The burn rides the wreck, not its killer.
        pool.burn_at(9, at(0.0, 0.0, 0.0));
        assert_eq!(pool.wrecks()[0].position, here, "the killer moves nothing");
        let death = pool.live().next().unwrap();
        assert_eq!(
            (death.index, death.position, death.owner),
            (13, here, Some(9))
        );

        let mut random = ClassicRandom::new();
        let uniform = *random.uniform_table();
        let gaussian = *random.gaussian_table();
        // Walk the tables as the burn will, to know which frame pops first
        // and what it should be.
        let (mut cursor, mut gauss, mut frame) = (0usize, 0usize, 0);
        let (pop_frame, pop_code, pop_at) = loop {
            frame += 1;
            let chance = uniform[cursor] % 100;
            cursor += 1;
            if chance <= 20 {
                let jx = gaussian[gauss] / 2;
                let jz = gaussian[gauss + 1] / 2;
                gauss += 2;
                let choice = uniform[cursor] % 100;
                cursor += 1;
                break (
                    frame,
                    if choice < 60 { 3 } else { BURST_OF_FOUR },
                    at(here.x + jx as f32, here.y, here.z + jz as f32),
                );
            }
        };
        assert!(
            pop_frame < 30,
            "the table pops within thirty frames: {pop_frame}"
        );
        for _ in 0..(pop_frame - 1) * 3 {
            pool.advance(1, &flat, &mut random);
            assert_eq!(pool.live_count(), 1, "nothing but the death card yet");
        }
        for _ in 0..3 {
            pool.advance(1, &flat, &mut random);
        }
        let popped: Vec<&Effect> = pool.live().filter(|e| e.index != 13).collect();
        assert!(!popped.is_empty(), "the pop frame spawned something");
        let first = popped[0];
        assert_eq!(first.position, pop_at, "at the jittered point");
        assert_eq!(first.owner, Some(9));
        if pop_code == 3 {
            assert_eq!(first.index, 3);
            assert_eq!(popped.len(), 5, "a missile card and its burst of four");
        } else {
            assert!(popped.iter().all(|e| e.index == BURST_INDEX));
            assert_eq!(popped.len(), 4, "a burst of four");
        }
        assert_eq!(random.cursor(), cursor, "the burn's draws and no others");
        assert_eq!(
            random.gaussian_cursor(),
            gauss + 6 * 4,
            "the jitters, then six throws for each of the four cards"
        );

        // The burn ends with the deadline.
        let mut done = EffectPool::bind([13]);
        done.ignite(here, None, None);
        let mut quiet = ClassicRandom::new();
        for _ in 0..0x712 {
            done.advance(1, &flat, &mut quiet);
        }
        assert!(done.wrecks().is_empty(), "burnt out after 1,810 ticks");
    }

    /// A thrown part flies like a card and sheds no trail, lies where it
    /// lands, and is finished quietly at ten seconds; a splash that reaches
    /// it wears its sixteen hit points down and it explodes as effect 7.
    #[test]
    fn a_thrown_part_flies_lands_and_explodes_only_when_splashed_to_nothing() {
        let mut pool = EffectPool::bind([7, 7]);
        let here = at(0.0, 500.0, 0.0);
        assert!(pool.throw_part(41, 5, 23, Some(14), here, 90.0, 100.0));
        let mut random = ClassicRandom::new();
        pool.advance(3, &flat, &mut random);
        let part = pool.parts()[0];
        assert_eq!((part.owner, part.section), (41, 5));
        assert_eq!((part.node, part.part), (23, Some(14)));
        assert!(part.mover.is_some_and(|m| m.thrown));
        assert_eq!(random.gaussian_cursor(), 6, "the card's throw");
        assert!(pool.clouds().is_empty(), "mode 2 sheds no trail");
        assert_eq!(random.cursor(), 0);
        assert_ne!(
            part.orientation,
            Orientation::IDENTITY,
            "turning as it flies"
        );
        assert_eq!(part.hit_points, THROWN_PART_HIT_POINTS);
        for _ in 0..1500 {
            pool.advance(1, &flat, &mut random);
        }
        let rested = pool.parts()[0];
        assert!(rested.mover.is_none(), "landed and freed");
        assert!(
            (rested.position.y - 50.0).abs() < 1e-2,
            "underside on the ground"
        );
        for _ in 0..(THROWN_PART_LIFETIME_TICKS - 1503) {
            pool.advance(1, &flat, &mut random);
        }
        assert!(pool.parts().is_empty(), "finished at ten seconds");
        assert_eq!(pool.live_count(), 0, "and quietly");

        // Splashed: each tick inside a nuke's sweep takes its damage.
        let mut splashed = EffectPool::bind([7, 22]);
        splashed.throw_part(41, 4, 25, Some(15), at(0.0, 0.0, 0.0), 0.0, 100.0);
        splashed.spawn(22, at(0.0, 0.0, 0.0), None);
        let mut quiet = ClassicRandom::new();
        let mut exploded_at = None;
        for tick in 1..400 {
            splashed.advance(1, &flat, &mut quiet);
            if splashed.parts().is_empty() {
                exploded_at = Some(tick);
                break;
            }
        }
        let tick = exploded_at.expect("the nuke's splash finished it");
        assert!(tick > 1, "not on the first tick, whose radius is nothing");
        assert!(
            splashed.live().any(|e| e.index == 7 && e.owner.is_none()),
            "effect 7 at the part, with no owner"
        );

        // Shot: a projectile's damage comes off the same hit points, and the
        // next advance explodes a part taken below zero.
        let mut shot = EffectPool::bind([7]);
        shot.throw_part(41, 6, 2, Some(1), at(0.0, 0.0, 0.0), 0.0, 100.0);
        assert!(shot.damage_part(0, 8.0));
        assert!(!shot.damage_part(1, 8.0), "no second part");
        shot.advance(1, &flat, &mut quiet);
        assert_eq!(shot.parts()[0].hit_points, 8.0, "sixteen less the shot");
        shot.damage_part(0, 8.0);
        shot.advance(1, &flat, &mut quiet);
        assert_eq!(shot.parts()[0].hit_points, 0.0, "not below zero yet");
        shot.damage_part(0, 8.0);
        shot.advance(1, &flat, &mut quiet);
        assert!(shot.parts().is_empty(), "below zero, exploded");
        assert!(shot.live().any(|e| e.index == 7));
    }

    /// Ninety degrees about X takes Y onto Z; a full turn is the identity.
    #[test]
    fn an_orientation_concatenates_local_rotations_in_degrees() {
        let mut turned = Orientation::IDENTITY;
        turned.rotate_by_degrees(90.0, 0.0, 0.0);
        let up = turned.apply(at(0.0, 1.0, 0.0));
        assert!((up.z - 1.0).abs() < 1e-6 && up.y.abs() < 1e-6, "{up:?}");
        let mut around = Orientation::IDENTITY;
        for _ in 0..4 {
            around.rotate_by_degrees(0.0, 90.0, 0.0);
        }
        let back = around.apply(at(1.0, 2.0, 3.0));
        assert!(
            (back.x - 1.0).abs() < 1e-5 && (back.z - 3.0).abs() < 1e-5,
            "{back:?}"
        );
        assert_eq!(Orientation::default(), Orientation::IDENTITY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The tick-family check, over all fourteen distinct lifetimes.** Every
    /// recovered duration in this project is asserted to be a whole number of
    /// ticks at some tenth of a second, and a table that failed it would be a
    /// table read at the wrong stride.
    #[test]
    fn every_lifetime_is_a_tenth_of_a_second_in_ticks() {
        const TICKS_PER_SECOND: f32 = 181.0;
        let mut distinct: Vec<i32> = TABLE.iter().map(|r| r.lifetime_ticks).collect();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(
            distinct.len(),
            14,
            "fourteen distinct lifetimes: {distinct:?}"
        );
        for ticks in distinct {
            let seconds = f32::from(i16::try_from(ticks).expect("in range")) / TICKS_PER_SECOND;
            let tenths = (seconds * 10.0).round();
            let expected = (TICKS_PER_SECOND * tenths / 10.0) as i32;
            assert_eq!(
                ticks, expected,
                "{ticks} ticks is {seconds} s, which is not a tenth of a second truncated"
            );
        }
    }

    /// Twenty-two records never damage anything, and their authored `1/256` is
    /// inert. A reimplementation that applies it anyway turns every muzzle flash
    /// into a weapon.
    #[test]
    fn the_damage_gate_leaves_twenty_two_records_inert() {
        let damaging: Vec<usize> = (0..TABLE_LEN).filter(|i| TABLE[*i].damages).collect();
        assert_eq!(damaging.len(), 14, "damaging records: {damaging:?}");
        assert_eq!(TABLE_LEN - damaging.len(), 22);
        for (index, record) in TABLE.iter().enumerate() {
            if !record.damages {
                assert_eq!(
                    record.damage_per_tick,
                    1.0 / 256.0,
                    "record {index} is gated off and still authors a rate, which is the \
                     value the gate exists to ignore"
                );
            }
        }
    }

    /// **Every damaging record splashes**, because `mw2dif.cfg`'s `+02` byte
    /// bypasses the index test in the shipped game; see the module note. The
    /// pair that would splash without it is still among them.
    #[test]
    fn every_damaging_record_reaches_the_splash_sweep() {
        let splashing: Vec<usize> = (0..TABLE_LEN).filter(|i| TABLE[*i].splashes()).collect();
        assert_eq!(
            splashing,
            (0..TABLE_LEN)
                .filter(|i| TABLE[*i].damages)
                .collect::<Vec<_>>(),
            "the damage gate is the whole test"
        );
        for index in SPLASH_INDICES {
            assert!(
                splashing.contains(&index),
                "the fallback pair still splashes: {index}"
            );
        }
        // Record 10, the flamer's fire, damages and so now splashes where the
        // index test would have stopped it.
        assert!(
            TABLE[10].damages && TABLE[10].splashes(),
            "record 10 is the flamer's fire and does damage"
        );
        // The gate is not a formality: a record it stops does not splash.
        let stopped = (0..TABLE_LEN)
            .find(|i| !TABLE[*i].damages)
            .expect("some record is gated off");
        assert!(!TABLE[stopped].splashes());
    }

    /// **Only records 10 and 22 author a heat**, and 10 is not one of the two
    /// indices a network game's sweep falls back to. Neither heats a Mech in
    /// either build: the sweep adds it to `+0xDC8`, which nothing reads (D9;
    /// [`crate::splash_heat`], whose test asserts the rule).
    #[test]
    fn the_only_authored_heat_belongs_to_a_record_that_cannot_splash() {
        let with_heat: Vec<usize> = (0..TABLE_LEN)
            .filter(|i| TABLE[*i].heat_per_tick != 0.0)
            .collect();
        assert_eq!(with_heat, vec![10, 22]);
        assert!(
            !SPLASH_INDICES.contains(&10),
            "a network game's fallback leaves record 10 out"
        );
        assert!(SPLASH_INDICES.contains(&22), "and keeps record 22");
    }

    /// The two duplicate pairs the corpus records, kept as a check that the rows
    /// did not shift during transcription.
    #[test]
    fn the_two_duplicate_pairs_are_still_identical() {
        assert_eq!(TABLE[3], TABLE[4]);
        assert_eq!(TABLE[6], TABLE[21]);
    }

    /// A palette flash happens only where damage happens — every record that
    /// carries an offset also passes the damage gate.
    #[test]
    fn a_palette_flash_only_accompanies_damage() {
        for (index, record) in TABLE.iter().enumerate() {
            if record.palette_slot_offset >= 0 {
                assert!(record.damages, "record {index} flashes without damaging");
            }
        }
        // The two damaging records that carry no offset are the persistent fire
        // and the nuke, and the nuke flashes from an absolute slot instead.
        let flashless: Vec<usize> = (0..TABLE_LEN)
            .filter(|i| TABLE[*i].damages && TABLE[*i].palette_slot_offset < 0)
            .collect();
        assert_eq!(flashless, vec![10, 22]);
    }

    /// Bit 0 of the flags is the tracking bit, and exactly the two records the
    /// corpus marks carry it.
    /// The one looping animation belongs to the one persistent effect.
    ///
    /// Thirty-five records play their frame set once. Record 10 is the flamer's
    /// and inferno's fire, and it is both the only looping record and the only
    /// record that tracks its emitter — the same effect, identified twice by
    /// two unrelated columns of the table.
    #[test]
    fn only_the_fire_loops_its_animation() {
        let looping: Vec<usize> = (0..TABLE_LEN).filter(|i| TABLE[*i].image_loops()).collect();
        assert_eq!(looping, vec![10], "looping records: {looping:?}");
        for (index, record) in TABLE.iter().enumerate() {
            let expected = if index == 10 {
                LOOPING_PLAYBACK_MODE
            } else {
                PLAY_ONCE_PLAYBACK_MODE
            };
            assert_eq!(
                record.image_playback_mode, expected,
                "record {index} playback mode"
            );
        }
        assert_eq!(
            looping,
            (0..TABLE_LEN)
                .filter(|i| TABLE[*i].tracks_emitter())
                .collect::<Vec<_>>(),
            "the looping record and the tracking record should be the same one"
        );
    }

    #[test]
    fn only_the_fire_tracks_its_emitter() {
        let tracking: Vec<usize> = (0..TABLE_LEN)
            .filter(|i| TABLE[*i].tracks_emitter())
            .collect();
        assert_eq!(
            tracking,
            vec![10],
            "the flamer's fire follows the Mech it is set on"
        );
    }

    /// An index past the table, and the `-1` a weapon authors for "no effect",
    /// both resolve to nothing rather than to a default.
    #[test]
    fn an_absent_index_selects_no_record() {
        assert!(record_at(-1).is_none(), "cNARC selects no impact effect");
        assert!(record_at(TABLE_LEN as i32).is_none());
        assert_eq!(record_at(22), Some(&TABLE[22]));
    }
}

/// Cross-checks between the effect table and the weapon catalog.
///
/// **Two transcriptions of two different tables, checked against each other.**
/// Both were read out of the module's `.data`, and the distributions below are
/// what `docs/behavior/effect-records.md` recorded from an independent reading
/// — so a row that shifted in either table breaks a count here.
#[cfg(test)]
mod catalog_agreement {
    use super::*;
    use crate::weapon_catalog::{CATALOG_LEN, entry_at};

    fn classes() -> Vec<crate::weapons::WeaponClass> {
        (0..CATALOG_LEN)
            .filter_map(|i| entry_at(i as u32))
            .map(|record| record.class)
            .collect()
    }

    fn selecting(effect: i32) -> usize {
        classes()
            .iter()
            .filter(|class| class.impact_effect == effect)
            .count()
    }

    /// The impact distribution the specification records, weapon family by
    /// weapon family. Each count is a claim about both tables at once.
    #[test]
    fn the_impact_effects_are_distributed_as_the_corpus_records() {
        for (effect, expected, what) in [
            (0, 5, "large lasers"),
            (1, 4, "medium lasers"),
            (2, 4, "small lasers"),
            (3, 18, "missiles"),
            (5, 4, "machine guns and AMS"),
            (6, 3, "PPCs"),
            (10, 6, "the flamer and the infernos"),
            (11, 16, "ballistics"),
            (22, 1, "cNUKE"),
            (34, 1, "cTorpedo"),
            (35, 2, "ArrowIV"),
            (-1, 2, "the two NARCs, which spawn nothing"),
        ] {
            assert_eq!(
                selecting(effect),
                expected,
                "effect {effect} ({what}) is selected by {} classes, not {expected}",
                selecting(effect)
            );
        }
    }

    /// **Every impact index a weapon names resolves to a record**, except the
    /// `-1` that means none. An index that fell off the end would be a weapon
    /// whose shots land with nothing happening.
    #[test]
    fn every_impact_index_resolves() {
        for (index, class) in classes().iter().enumerate() {
            if class.impact_effect < 0 {
                assert_eq!(class.impact_effect, -1, "record {index}");
                continue;
            }
            assert!(
                record_at(class.impact_effect).is_some(),
                "catalog record {index} selects effect {} and the table has {TABLE_LEN}",
                class.impact_effect
            );
        }
    }

    /// The muzzle pairs, which come in A/B and are shared by a family.
    #[test]
    fn the_muzzle_effects_come_in_pairs_a_family_shares() {
        let mut pairs: std::collections::BTreeMap<[i32; 2], usize> =
            std::collections::BTreeMap::new();
        for class in classes() {
            *pairs.entry(class.muzzle_effects).or_default() += 1;
        }
        assert_eq!(
            pairs,
            [
                ([-1, -1], 3),
                ([23, 24], 22),
                ([26, 27], 24),
                ([28, 29], 13),
                ([30, 31], 3),
                ([32, 33], 1),
            ]
            .into_iter()
            .collect()
        );
    }

    /// **No muzzle effect damages anything.** They are visual only, and the
    /// effect table is where that is decided rather than the catalog: every
    /// index a muzzle names is gated off at `+0x18`.
    #[test]
    fn no_muzzle_effect_passes_the_damage_gate() {
        for class in classes() {
            for effect in class.muzzle_effects {
                if let Some(record) = record_at(effect) {
                    assert!(
                        !record.damages,
                        "muzzle effect {effect} damages, which would make a flash a weapon"
                    );
                }
            }
        }
    }

    /// And the two that splash are reachable from a weapon, so the sweep is not
    /// dead code: `cNUKE` selects 22 and `ArrowIV` selects 35.
    #[test]
    fn both_splashing_effects_are_selected_by_a_weapon() {
        for index in SPLASH_INDICES {
            assert!(
                selecting(index as i32) > 0,
                "no weapon selects splashing effect {index}"
            );
        }
    }
}

#[cfg(test)]
mod pool_tests {
    use super::*;

    const NUKE: i32 = 22;
    const ARROW: i32 = 35;
    /// A muzzle flash: gated off at `+0x18`, so it can never splash.
    const FLASH: i32 = 23;

    fn at(x: f32) -> Vector3 {
        Vector3 { x, y: 0.0, z: 0.0 }
    }

    /// A pool bound the way a world binds one: so many slots to each index, in
    /// the order the loader would visit them.
    fn bound(bindings: &[(i32, usize)]) -> EffectPool {
        EffectPool::bind(
            bindings
                .iter()
                .flat_map(|(index, count)| std::iter::repeat_n(*index as usize, *count)),
        )
    }

    /// A spawn takes its lifetime from the record, and an index that selects no
    /// record spawns nothing without that being a failure.
    #[test]
    fn a_spawn_takes_the_records_lifetime_and_minus_one_spawns_nothing() {
        let mut pool = bound(&[(NUKE, 1)]);
        assert_eq!(pool.spawn(NUKE, at(0.0), Some(7)), SpawnOutcome::Created(0));
        let effect = pool.live().next().copied().expect("one live effect");
        assert_eq!(effect.remaining_ticks, TABLE[22].lifetime_ticks);
        assert_eq!(effect.owner, Some(7));

        assert_eq!(pool.spawn(-1, at(0.0), None), SpawnOutcome::NoRecord);
        assert_eq!(
            pool.spawn(TABLE_LEN as i32, at(0.0), None),
            SpawnOutcome::NoRecord
        );
        assert_eq!(pool.live_count(), 1, "neither refusal took a slot");
        assert_eq!(pool.refused(), 0, "and neither counts as a refusal");
    }

    /// **The limit is per index, not per pool.** An index runs out while the rest
    /// of the pool is empty, because a slot bound to another index is no use to
    /// it, and the pool says so rather than dropping the request quietly.
    #[test]
    fn each_index_runs_out_of_its_own_slots_while_the_pool_has_room() {
        let mut pool = bound(&[(FLASH, 2), (NUKE, 200)]);
        for _ in 0..2 {
            assert!(matches!(
                pool.spawn(FLASH, at(0.0), None),
                SpawnOutcome::Created(_)
            ));
        }
        assert_eq!(pool.spawn(FLASH, at(0.0), None), SpawnOutcome::PoolFull);
        assert_eq!(pool.refused(), 1);
        assert_eq!(pool.live_count(), 2, "202 slots and only two are usable");
        assert!(matches!(
            pool.spawn(NUKE, at(0.0), None),
            SpawnOutcome::Created(_)
        ));
    }

    /// The loader stops at 255 rather than wrapping, and a slot past the
    /// capacity is simply not bound.
    #[test]
    fn the_pool_holds_two_hundred_and_fifty_five_and_binds_no_more() {
        let pool = bound(&[(FLASH, POOL_CAPACITY + 40)]);
        assert_eq!(pool.bound_slots(FLASH as usize), POOL_CAPACITY);
        let mut pool = pool;
        for _ in 0..POOL_CAPACITY {
            assert!(matches!(
                pool.spawn(FLASH, at(0.0), None),
                SpawnOutcome::Created(_)
            ));
        }
        assert_eq!(pool.live_count(), POOL_CAPACITY);
        assert_eq!(pool.spawn(FLASH, at(0.0), None), SpawnOutcome::PoolFull);
    }

    /// **An index nothing bound can never spawn**, and that is reported apart
    /// from a busy pool because it is a property of the world.
    #[test]
    fn an_index_with_no_slot_can_never_spawn() {
        let mut pool = bound(&[(NUKE, 4)]);
        assert!(!pool.can_spawn(FLASH as usize));
        assert_eq!(pool.bound_slots(FLASH as usize), 0);
        assert_eq!(pool.spawn(FLASH, at(0.0), None), SpawnOutcome::Unbound);
        assert_eq!(pool.spawn(FLASH, at(0.0), None), SpawnOutcome::Unbound);
        assert_eq!(pool.unbound(), 2);
        assert_eq!(pool.refused(), 0, "an unbound index is not a refusal");
        assert_eq!(pool.live_count(), 0);

        assert!(pool.can_spawn(NUKE as usize));
        assert_eq!(pool.bound_slots(NUKE as usize), 4);
    }

    /// **Slot `n` is the world's `n`th binding**, which is the invariant a
    /// renderer reaches a model through. A pool that reordered its slots would
    /// draw the wrong explosion for the right index, and nothing else would
    /// notice.
    #[test]
    fn a_live_effect_reports_the_slot_its_binding_gave_it() {
        let mut pool = bound(&[(NUKE, 1), (FLASH, 2), (NUKE, 1)]);
        assert_eq!(pool.spawn(FLASH, at(1.0), None), SpawnOutcome::Created(1));
        assert_eq!(pool.spawn(NUKE, at(2.0), None), SpawnOutcome::Created(0));
        assert_eq!(pool.spawn(FLASH, at(3.0), None), SpawnOutcome::Created(2));
        assert_eq!(pool.spawn(NUKE, at(4.0), None), SpawnOutcome::Created(3));

        let seen: Vec<(usize, usize, f32)> = pool
            .live_slots()
            .map(|(slot, effect)| (slot, effect.index, effect.position.x))
            .collect();
        assert_eq!(
            seen,
            vec![
                (0, NUKE as usize, 2.0),
                (1, FLASH as usize, 1.0),
                (2, FLASH as usize, 3.0),
                (3, NUKE as usize, 4.0),
            ],
            "slots ascend and each carries the index its binding gave it"
        );
        assert_eq!(pool.live().count(), seen.len());
    }

    /// A pool nobody bound spawns nothing at all, which is what a scene with no
    /// effect library gets.
    #[test]
    fn an_unbound_pool_spawns_nothing() {
        let mut pool = EffectPool::new();
        for index in 0..TABLE_LEN {
            assert_eq!(
                pool.spawn(index as i32, at(0.0), None),
                SpawnOutcome::Unbound,
                "index {index}"
            );
        }
        assert_eq!(pool.live_count(), 0);
        assert_eq!(pool.unbound(), TABLE_LEN);
    }

    /// **The pulse starts as a point.** The damage block runs before the
    /// decrement, so a freshly spawned effect has zero elapsed age and therefore
    /// zero radius. Decrementing first would give it a tick of reach on the frame
    /// it appears, which is the ordering mistake this asserts against.
    #[test]
    fn the_first_tick_splashes_with_no_radius() {
        let mut pool = bound(&[(NUKE, 1)]);
        pool.spawn(NUKE, at(0.0), None);
        let first = pool.advance(1, &|_| 0.0, &mut ClassicRandom::new());
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].radius, 0.0);

        let second = pool.advance(1, &|_| 0.0, &mut ClassicRandom::new());
        assert_eq!(second[0].radius, NUKE_RADIUS_PER_TICK);
    }

    /// The two pulsing indices grow with age at their own rates, and every
    /// other damaging effect stands at its model's radius instead.
    #[test]
    fn each_splashing_index_grows_at_its_own_rate() {
        assert_eq!(splash_radius(NUKE as usize, 10, 7.0), 280.0);
        assert_eq!(splash_radius(ARROW as usize, 10, 7.0), 240.0);
        assert_eq!(
            splash_radius(3, 10, 7.0),
            7.0,
            "an ordinary impact does not pulse: it reaches as far as its card"
        );
        assert_eq!(
            splash_radius(3, 500, 7.0),
            7.0,
            "and its reach does not grow with age"
        );
        // Over its whole life the nuke reaches about half a kilometre.
        assert_eq!(splash_radius(22, TABLE[22].lifetime_ticks, 0.0), 50_680.0);
        assert_eq!(splash_radius(35, TABLE[35].lifetime_ticks, 0.0), 4_344.0);
    }

    /// **A splash reaches by the model's stored sphere** (D7, both builds'
    /// `[[node]+0x6C]+0x40`), and by the farthest corner from its origin only
    /// under the rule before `RULE` version 40; the wreck rule's reach and
    /// the census's other radius follow the same choice.
    #[test]
    fn a_splash_reaches_by_the_stored_sphere_unless_the_rule_says_the_origin() {
        for (rule, reach, other) in [
            (SplashSphere::BoxCentre, 564.0, 893.0),
            (SplashSphere::Origin, 893.0, 564.0),
        ] {
            let mut pool = bound(&[(3, 1)]);
            pool.set_slot_radius(0, 893.0);
            pool.set_slot_sphere(0, 564.0);
            pool.splash_sphere = rule;
            assert_eq!(pool.reach_of(3), reach, "{rule:?}");
            pool.spawn(3, at(0.0), None);
            let splash = pool
                .advance(1, &|_| -1.0e9, &mut ClassicRandom::new())
                .pop()
                .expect("effect 3 splashes");
            assert_eq!(splash.radius, reach, "{rule:?}");
            assert_eq!(splash.other_radius, other, "{rule:?}");
        }
        // The pulses grow with age whichever sphere the model has.
        let mut pool = bound(&[(NUKE, 1)]);
        pool.set_slot_radius(0, 893.0);
        pool.set_slot_sphere(0, 564.0);
        pool.spawn(NUKE, at(0.0), None);
        pool.advance(1, &|_| 0.0, &mut ClassicRandom::new());
        let pulse = pool
            .advance(1, &|_| 0.0, &mut ClassicRandom::new())
            .pop()
            .expect("alive");
        assert_eq!(pulse.radius, NUKE_RADIUS_PER_TICK);
        assert_eq!(pulse.other_radius, NUKE_RADIUS_PER_TICK);
    }

    /// **The record's fields are rates**, so a frame of several ticks delivers
    /// several ticks' worth in one splash.
    #[test]
    fn the_damage_is_a_rate_multiplied_by_the_frames_ticks() {
        let mut pool = bound(&[(NUKE, 1)]);
        pool.spawn(NUKE, at(0.0), None);
        pool.advance(1, &|_| 0.0, &mut ClassicRandom::new());
        let splash = pool
            .advance(4, &|_| 0.0, &mut ClassicRandom::new())
            .pop()
            .expect("still alive");
        assert_eq!(splash.damage, TABLE[22].damage_per_tick * 4.0);
        assert_eq!(splash.heat, TABLE[22].heat_per_tick * 4.0);
    }

    /// **The damage gate is what splashes and what does not.** A muzzle flash
    /// advances and expires without ever reporting one; the flamer's fire,
    /// which the gate lets through, reports one every tick at its card's own
    /// radius — the index test that used to stop it is bypassed in the
    /// shipped game.
    #[test]
    fn a_gated_record_never_splashes_however_long_it_lives() {
        let mut pool = bound(&[(FLASH, 1)]);
        pool.spawn(FLASH, at(0.0), None);
        for _ in 0..40 {
            assert!(
                pool.advance(1, &|_| 0.0, &mut ClassicRandom::new())
                    .is_empty(),
                "a muzzle flash does not damage and so does not splash"
            );
        }

        let mut pool = bound(&[(10, 1)]);
        // The card's stored sphere (D7), which a splash reaches by; the
        // corner from its origin is the mover's.
        pool.set_slot_radius(0, 20.0);
        pool.set_slot_sphere(0, 12.0);
        pool.spawn(10, at(0.0), None);
        for _ in 0..40 {
            let splashes = pool.advance(1, &|_| 0.0, &mut ClassicRandom::new());
            assert_eq!(splashes.len(), 1, "the flamer's fire damages, so it sweeps");
            assert_eq!(
                splashes[0].radius, 12.0,
                "at its card's radius, which does not grow"
            );
        }
    }

    /// An effect expires when its lifetime runs out and frees its slot, and a
    /// long frame cannot leave it alive past the end.
    #[test]
    fn an_effect_expires_and_frees_its_slot() {
        let mut pool = bound(&[(FLASH, 1)]);
        pool.spawn(FLASH, at(0.0), None);
        let life = TABLE[23].lifetime_ticks;
        pool.advance(life - 1, &|_| 0.0, &mut ClassicRandom::new());
        assert_eq!(pool.live_count(), 1, "one tick left");
        pool.advance(1, &|_| 0.0, &mut ClassicRandom::new());
        assert_eq!(pool.live_count(), 0);

        pool.spawn(FLASH, at(0.0), None);
        pool.advance(life * 10, &|_| 0.0, &mut ClassicRandom::new());
        assert_eq!(
            pool.live_count(),
            0,
            "a long frame does not overshoot into life"
        );
    }

    /// **Only the tracking record follows, and it follows the Mech it struck**,
    /// taking that Mech's position rather than an offset from it.
    #[test]
    fn only_a_tracking_effect_follows_the_mech_it_struck() {
        let mut pool = bound(&[(10, 1), (NUKE, 1)]);
        pool.spawn_on(10, at(0.0), Some(1), Some(2)); // the flamer's fire tracks
        pool.spawn_on(NUKE, at(0.0), Some(1), Some(2)); // the nuke does not
        pool.follow(|mech| (mech == 2).then_some(at(500.0)));
        let moved: Vec<f32> = pool.live().map(|e| e.position.x).collect();
        assert_eq!(moved, vec![500.0, 0.0]);
    }

    /// **The owner is not followed.** Until 2026-09-23 the fire moved to its
    /// owner, the Mech that fired it, so every flamer set its own Mech alight
    /// and an enemy flaming a building burned itself to death.
    #[test]
    fn a_fire_does_not_follow_the_mech_that_fired_it() {
        let mut pool = bound(&[(10, 1)]);
        pool.spawn_on(10, at(300.0), Some(1), Some(2));
        pool.follow(|mech| (mech == 1).then_some(at(0.0)));
        let fire = pool.live().next().expect("alive");
        assert_eq!(fire.position.x, 300.0, "the firer's position is not read");
        assert_eq!(fire.owner, Some(1), "the firer is still credited");
    }

    /// A fire that lands on anything but a Mech burns where it fell for one
    /// legacy second, the spawner's other arm, instead of the record's life.
    #[test]
    fn a_fire_on_no_mech_stays_put_for_one_second() {
        let mut pool = bound(&[(10, 1)]);
        pool.spawn_on(10, at(300.0), Some(1), None);
        pool.follow(|_| Some(at(0.0)));
        let fire = pool.live().next().expect("alive");
        assert_eq!(fire.position.x, 300.0);
        assert_eq!(fire.anchor, None);
        assert_eq!(fire.remaining_ticks, UNANCHORED_FIRE_TICKS);
        assert_ne!(
            record_at(10).expect("record 10").lifetime_ticks,
            UNANCHORED_FIRE_TICKS,
            "the case is only a case if the record's own life differs"
        );
    }

    /// **A reseated actor's fires stay where they burn** (ADR 0122, part
    /// three's third amendment): `release_wreck` lets go of the fires set
    /// on him, as of his burn, and of no other Mech's.
    #[test]
    fn a_reseat_lets_go_of_the_fires_on_him_alone() {
        let mut pool = bound(&[(10, 2)]);
        let on_him = pool.spawn_on(10, at(300.0), Some(1), Some(2));
        let on_another = pool.spawn_on(10, at(300.0), Some(1), Some(3));
        for outcome in [on_him, on_another] {
            let SpawnOutcome::Created(slot) = outcome else {
                panic!("{outcome:?}");
            };
            pool.set_struck_place(slot, at(50.0));
        }
        pool.release_wreck(2);
        pool.follow(|_| Some(at(0.0)));
        let fires: Vec<(Option<u32>, f32, bool)> = pool
            .live()
            .map(|e| (e.anchor, e.position.x, e.struck_place.is_some()))
            .collect();
        assert_eq!(fires, vec![(None, 300.0, false), (Some(3), 0.0, true)]);
    }

    /// A tracking effect whose Mech has gone stays where it was rather than
    /// jumping to the origin.
    #[test]
    fn a_tracking_effect_with_no_mech_left_stays_put() {
        let mut pool = bound(&[(10, 1)]);
        pool.spawn_on(10, at(300.0), Some(1), Some(2));
        pool.follow(|_| None);
        assert_eq!(pool.live().next().expect("alive").position.x, 300.0);
    }

    /// **The struck place rides the Mech's frame and moves nothing**
    /// (ADR 0122's amendment): set on a fire on a Mech, refused off one,
    /// and the fire's own position still follows the Mech's feet.
    #[test]
    fn a_struck_place_is_kept_in_the_mech_s_frame_and_not_followed() {
        let mut pool = bound(&[(10, 2)]);
        let feet = Vector3 {
            x: 1_000.0,
            y: 50.0,
            z: -400.0,
        };
        let hit = Vector3 {
            x: 1_000.0 + 120.0,
            y: 50.0 + 600.0,
            z: -400.0 - 80.0,
        };
        let on = pool.spawn_on(10, hit, Some(1), Some(2));
        let off = pool.spawn_on(10, hit, Some(1), None);
        for (outcome, mech) in [(on, true), (off, false)] {
            let SpawnOutcome::Created(slot) = outcome else {
                panic!("{outcome:?}");
            };
            pool.set_struck_place(slot, into_body(hit, feet, 30.0));
            let fire = pool.slots[slot].effect.expect("alive");
            assert_eq!(fire.struck_place.is_some(), mech);
        }
        pool.follow(|mech| (mech == 2).then_some(feet));
        let fire = pool.live().next().expect("alive");
        assert_eq!(fire.position, feet, "the pulse stays at the feet");
        let local = fire.struck_place.expect("on a Mech");
        let back = out_of_body(local, feet, 30.0);
        for (a, b) in [(back.x, hit.x), (back.y, hit.y), (back.z, hit.z)] {
            assert!((a - b).abs() < 1e-3, "{back:?} against {hit:?}");
        }
        // Facing the other way, the place is on the other side of the feet.
        let turned = out_of_body(local, feet, 210.0);
        assert!((turned.x - (feet.x - 120.0)).abs() < 1e-3, "{turned:?}");
        assert!((turned.z - (feet.z + 80.0)).abs() < 1e-3, "{turned:?}");
    }

    /// The eight shares sum to the total the dynamic capture measured, and the
    /// head is exactly half.
    #[test]
    fn the_location_shares_sum_to_seven_and_a_half() {
        assert_eq!(SPLASH_LOCATION_SHARES[0], 0.5);
        assert_eq!(
            SPLASH_LOCATION_SHARES.iter().sum::<f32>(),
            SPLASH_TOTAL_SHARE
        );
    }

    fn v3(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// The three kinds share the spawner's shape and differ by their
    /// constants: the missile trail's spacing, drift and lifetime, and the
    /// tracer's straight drift, fixed colour and no draws.
    #[test]
    fn a_missile_trail_and_a_tracer_take_their_own_constants() {
        let mut random = ClassicRandom::default();
        let before = random.cursor();
        let missile = Cloud::spawn_missile(v3(0.0, 0.0, 0.0), v3(160.0, 0.0, 0.0), &mut random);
        assert_eq!(random.cursor() - before, 60, "sixty jitter draws");
        assert_eq!(missile.kind, CloudKind::Missile);
        assert_eq!(missile.velocity.x, 20.0, "an eighth of the move");
        // The particles sit at two to twenty-one sixteenths along, as the
        // card's at two to twenty-one twentieths, each within its jitter.
        assert!(
            (missile.offsets[0].x - 20.0).abs() <= 5.0,
            "{:?}",
            missile.offsets[0]
        );
        assert!(
            (missile.offsets[19].x - 210.0).abs() <= 5.0,
            "{:?}",
            missile.offsets[19]
        );
        assert_eq!(missile.palette_index(), TRAIL_RAMP_TOP);

        let before = random.cursor();
        let tracer = Cloud::spawn_tracer(v3(0.0, 0.0, 0.0), v3(240.0, 0.0, 0.0));
        assert_eq!(random.cursor(), before, "no draws");
        assert_eq!(tracer.kind, CloudKind::Tracer);
        assert_eq!(tracer.velocity.x, 15.0, "a sixteenth of the velocity");
        assert_eq!(
            tracer.offsets[0].x, 24.0,
            "a twentieth apart from two, no jitter"
        );
        assert_eq!(tracer.offsets[19].x, 252.0);
        assert_eq!(tracer.offsets[7].y, 0.0);
        assert_eq!(tracer.palette_index(), TRACER_PALETTE_INDEX);

        // The tracer drifts straight for forty-five ticks and draws nothing;
        // the missile trail rises like a card's and lives ninety.
        let mut tracer = tracer;
        let mut missile = missile;
        let before = random.cursor();
        for _ in 0..15 {
            assert!(tracer.update(3, &mut random));
        }
        assert_eq!(random.cursor(), before);
        assert_eq!(tracer.origin.y, 0.0);
        assert_eq!(tracer.origin.x, 15.0 * 15.0);
        assert!(!tracer.update(1, &mut random), "dead past forty-five");
        for _ in 0..29 {
            assert!(missile.update(3, &mut random));
        }
        assert!(missile.update(3, &mut random), "alive at ninety");
        assert!(!missile.update(1, &mut random), "dead past ninety");
        assert!(random.cursor() > before, "the rise draws");
    }

    /// The pool sheds a missile trail within the viewer's range and under the
    /// cap, and places a tracer for the ballistic type only.
    #[test]
    fn the_pool_sheds_missile_trails_in_range_and_places_tracers_for_ballistics() {
        let mut pool = EffectPool::new();
        let mut random = ClassicRandom::default();
        pool.set_viewer(v3(0.0, 0.0, 0.0), 1_000.0);
        assert!(pool.shed_missile_trail(v3(500.0, 0.0, 0.0), v3(10.0, 0.0, 0.0), &mut random));
        assert!(!pool.shed_missile_trail(v3(5_000.0, 0.0, 0.0), v3(10.0, 0.0, 0.0), &mut random));
        assert_eq!(pool.clouds().len(), 1);

        let spawn = |weapon_type| crate::projectiles::Spawn {
            target: None,
            position: v3(0.0, 0.0, 0.0),
            velocity: v3(0.0, 0.0, 100.0),
            acceleration: Vector3::default(),
            damage: 0.0,
            heat_payload: 0.0,
            source: 1,
            impact_effect: -1,
            lifetime_ticks: 10,
            cadence_remainder: 0,
            weapon_type,
            streak: false,
            carries_light: false,
        };
        pool.place_tracer(&spawn(0));
        assert_eq!(pool.clouds().len(), 1, "a laser places none");
        pool.place_tracer(&spawn(crate::projectiles::TRACER_TYPE));
        assert_eq!(pool.clouds().len(), 2);
        let tracer = pool.clouds()[1];
        assert_eq!(tracer.kind, CloudKind::Tracer);
        assert_eq!(tracer.origin.z, 200.0, "two velocities ahead");
    }

    /// Only the four impact indices light and glow: a missile impact spawns
    /// lit, a laser impact, a muzzle flash and the burst's cards do not.
    #[test]
    fn only_the_four_impact_indices_register_a_light_and_a_glow() {
        for index in 0..36 {
            assert_eq!(
                registers_light(index),
                [3, 6, 34, 35].contains(&index),
                "{index}"
            );
        }
        let mut pool = EffectPool::bind([0, 3, 23, 11, 11, 11, 11]);
        assert!(matches!(
            pool.spawn(3, v3(0.0, 0.0, 0.0), None),
            SpawnOutcome::Created(_)
        ));
        assert!(matches!(
            pool.spawn(0, v3(5_000.0, 0.0, 0.0), None),
            SpawnOutcome::Created(_)
        ));
        assert!(matches!(
            pool.spawn(23, v3(9_000.0, 0.0, 0.0), None),
            SpawnOutcome::Created(_)
        ));
        let lit: Vec<(usize, bool)> = pool.live().map(|e| (e.index, e.lit)).collect();
        assert!(lit.contains(&(3, true)), "{lit:?}");
        assert!(
            lit.contains(&(0, false)) && lit.contains(&(23, false)),
            "{lit:?}"
        );
        assert!(
            lit.iter().filter(|(i, _)| *i == 11).all(|(_, l)| !l),
            "the burst's cards: {lit:?}"
        );
    }

    /// The effect glow's envelope: nothing at the spawn, the full size at
    /// half the life, nothing at the end, and nothing past it.
    #[test]
    fn the_effect_glow_swells_to_full_at_half_life_and_fades_to_nothing() {
        assert_eq!(effect_glow_size(0, 400), 0.0);
        assert_eq!(effect_glow_size(100, 400), 2_500.0);
        assert_eq!(effect_glow_size(200, 400), EFFECT_GLOW_SIZE);
        assert_eq!(effect_glow_size(300, 400), 2_500.0);
        assert_eq!(effect_glow_size(400, 400), 0.0);
        assert_eq!(effect_glow_size(500, 400), 0.0);
        assert_eq!(effect_glow_size(10, 0), 0.0);
    }
}

/// **Debris thrown and falling at the map's gravity** (wave 5, R17b,
/// `RULE` version 74; [`crate::debris_gravity`]).
#[cfg(test)]
mod debris_gravity_tests {
    use super::*;

    fn at(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    fn flat(_: Vector3) -> f32 {
        0.0
    }

    /// The three stations' authored 19,660: multiplier 0.299988.
    fn station() -> ClassicGravity {
        ClassicGravity::from_authored(19_660)
    }

    fn burst_pool(rule: DebrisGravity, map: ClassicGravity) -> EffectPool {
        let mut pool = EffectPool::bind(std::iter::repeat_n(BURST_INDEX, BURST_SLOTS_SHIPPED));
        pool.set_debris_gravity(rule, map);
        for slot in 0..BURST_SLOTS_SHIPPED {
            pool.set_slot_radius(slot, 20.0);
        }
        pool
    }

    /// At multiplier one the throw is `deviate × 4 / 1024` exactly, as
    /// before, and the fall the compiled `-0.0296`.
    #[test]
    fn at_multiplier_one_the_throw_is_the_compiled_one() {
        for deviate in [-3_000, -1_024, -1, 0, 1, 517, 1_024, 2_048, 4_095] {
            assert_eq!(
                thrown_velocity(deviate, 1.0),
                deviate as f32 * MOVER_VELOCITY_PER_UNIT
            );
        }
        assert_eq!(ClassicGravity::MULTIPLIER_ONE.signed(), MOVER_GRAVITY);
        assert_eq!(ClassicGravity::MULTIPLIER_ONE.multiplier(), 1.0);
    }

    /// **A 1 g map is the same under both rules**: every card at every tick,
    /// the clouds and the random stream's two cursors, for a burst of
    /// sixteen thrown from 10 units up, every card at rest long before its
    /// slot expires.
    #[test]
    fn a_one_g_map_throws_and_drops_alike_under_both_rules() {
        let one = ClassicGravity::from_authored(65_536);
        let mut before = burst_pool(DebrisGravity::OneG, one);
        let mut after = burst_pool(DebrisGravity::Map, one);
        let (mut a, mut b) = (ClassicRandom::new(), ClassicRandom::new());
        before.spawn(11 | BURST_OF_SIXTEEN_FLAG, at(0.0, 10.0, 0.0), None);
        after.spawn(11 | BURST_OF_SIXTEEN_FLAG, at(0.0, 10.0, 0.0), None);
        for _ in 0..2_000 {
            before.advance(1, &flat, &mut a);
            after.advance(1, &flat, &mut b);
            assert_eq!(
                before.live().collect::<Vec<_>>(),
                after.live().collect::<Vec<_>>()
            );
            assert_eq!(before.clouds(), after.clouds());
        }
        assert_eq!(a.cursors(), b.cursors());
        assert_eq!(after.hidden_movers(), 0);
        assert_eq!(after.moving(), 0);
    }

    /// **On a station a card leaves `1/m` as fast and falls at the map's
    /// gravity**: each velocity draw over `1024 × 0.299988`, the spins as at
    /// 1 g, the mover's fall the map's `0.0296 × 0.299988`.
    #[test]
    fn on_a_station_a_card_is_thrown_faster_and_falls_slower() {
        let mut pool = burst_pool(DebrisGravity::Map, station());
        pool.spawn(11, at(0.0, 1_000.0, 0.0), None);
        let mut random = ClassicRandom::new();
        let table = *random.gaussian_table();
        pool.advance(1, &flat, &mut random);
        let card = pool.live().next().unwrap();
        let mover = card.mover.expect("flying");
        let m = station().multiplier();
        assert!((m - 0.299_988).abs() < 1e-6, "{m}");
        assert_eq!(mover.velocity.x, thrown_velocity(table[0], m));
        assert_eq!(mover.velocity.z, thrown_velocity(table[1], m));
        assert_eq!(
            mover.velocity.y,
            thrown_velocity(table[2] + MOVER_UPWARD_BIAS, m) + station().signed()
        );
        let one = table[0] as f32 * MOVER_VELOCITY_PER_UNIT;
        assert!((mover.velocity.x / one - 1.0 / m).abs() < 1e-4);
        assert_eq!(mover.spin.x, table[3] as f32 * MOVER_SPIN_PER_UNIT);
        assert_eq!(mover.gravity, station().signed());
        assert!((mover.gravity / MOVER_GRAVITY - m).abs() < 1e-6);
        // The rule before throws as at 1 g on the same map.
        let mut before = burst_pool(DebrisGravity::OneG, station());
        before.spawn(11, at(0.0, 1_000.0, 0.0), None);
        let mut random = ClassicRandom::new();
        before.advance(1, &flat, &mut random);
        let old = before.live().next().unwrap().mover.unwrap();
        assert_eq!(old.velocity.x, one);
        assert_eq!(old.gravity, MOVER_GRAVITY);
    }

    /// The first arc of the mean card (deviate nought, thrown straight up
    /// from the ground) lasts `1/m²` as long and rises `1/m³` as high as at
    /// 1 g.
    #[test]
    fn the_mean_card_hangs_one_over_m_squared_as_long() {
        let flight = |gravity: ClassicGravity| {
            let mut mover = Mover::pending(at(0.0, 0.0, 0.0));
            mover.velocity.y = thrown_velocity(MOVER_UPWARD_BIAS, gravity.multiplier());
            mover.gravity = gravity.signed();
            mover.thrown = true;
            let (mut position, mut orientation) = (at(0.0, 0.0, 0.0), Orientation::IDENTITY);
            let mut random = ClassicRandom::new();
            let (mut ticks, mut peak) = (0u32, 0.0f32);
            loop {
                let rising = mover.velocity.y > 0.0;
                step_mover_state(
                    &mut position,
                    &mut orientation,
                    &mut mover,
                    0.0,
                    1,
                    gravity,
                    &flat,
                    None,
                    &mut RoofTally::default(),
                    &mut random,
                );
                peak = peak.max(position.y);
                ticks += 1;
                // The first landing turns the falling velocity upward.
                if !rising && mover.velocity.y >= 0.0 {
                    break;
                }
                assert!(ticks < 100_000);
            }
            (ticks, peak)
        };
        let (one_ticks, one_peak) = flight(ClassicGravity::MULTIPLIER_ONE);
        let (station_ticks, station_peak) = flight(station());
        let m = station().multiplier();
        let hang = station_ticks as f32 / one_ticks as f32;
        let high = station_peak / one_peak;
        assert!(
            (hang * m * m - 1.0).abs() < 0.02,
            "{one_ticks} -> {station_ticks}"
        );
        assert!(
            (high * m * m * m - 1.0).abs() < 0.02,
            "{one_peak} -> {station_peak}"
        );
    }

    /// **The mover outlives its slot under both builds' rule**: a station
    /// card still in the air when its 1,810 ticks are up is hidden and its
    /// mover carries it on, shedding its smoke, until it comes to rest;
    /// under the rule before it is gone with its slot; a new card in the
    /// slot takes the mover back.
    #[test]
    fn a_station_card_s_mover_carries_on_after_its_slot() {
        let mut after = burst_pool(DebrisGravity::Map, station());
        let mut before = burst_pool(DebrisGravity::OneG, station());
        for pool in [&mut after, &mut before] {
            pool.spawn(11, at(0.0, 10.0, 0.0), None);
        }
        let (mut a, mut b) = (ClassicRandom::new(), ClassicRandom::new());
        let lifetime = TABLE[BURST_INDEX].lifetime_ticks;
        for _ in 0..lifetime {
            after.advance(1, &flat, &mut a);
            before.advance(1, &flat, &mut b);
        }
        assert_eq!(after.live_count(), 0, "every slot expired");
        assert_eq!(before.live_count(), 0);
        let hidden = after.hidden_movers();
        assert!(hidden > 0, "some cards still in the air: {hidden}");
        assert_eq!(before.hidden_movers(), 0, "the rule before drops them");
        assert_eq!(before.moving(), 0);
        let mut ticks = 0;
        let mut shed = 0usize;
        while after.hidden_movers() > 0 {
            let clouds = after.clouds().len();
            after.advance(1, &flat, &mut a);
            if after.clouds().len() > clouds {
                shed += 1;
            }
            ticks += 1;
            assert!(ticks < 40_000, "they come to rest");
        }
        assert!(shed > 0, "a hidden card still sheds its smoke");
        assert_eq!(after.moving(), 0);
        // A new burst into slots whose hidden cards are still flying takes
        // their movers back: the slots hold the new cards alone.
        let mut pool = burst_pool(DebrisGravity::Map, station());
        pool.spawn(11, at(0.0, 10.0, 0.0), None);
        let mut random = ClassicRandom::new();
        for _ in 0..lifetime {
            pool.advance(1, &flat, &mut random);
        }
        assert!(pool.hidden_movers() > 0);
        assert_eq!(
            pool.spawn(11, at(0.0, 10.0, 0.0), None),
            SpawnOutcome::Burst(8)
        );
        assert_eq!(pool.hidden_movers(), 0, "every slot it filled was reset");
        assert_eq!(pool.live_count(), 8);
    }

    /// A thrown part flies by the same gravity as a card.
    #[test]
    fn a_thrown_part_is_thrown_by_the_map_s_gravity_too() {
        let mut pool = EffectPool::new();
        pool.set_debris_gravity(DebrisGravity::Map, station());
        assert!(pool.throw_part(1, 2, 3, None, at(0.0, 500.0, 0.0), 0.0, 10.0));
        let mut random = ClassicRandom::new();
        let table = *random.gaussian_table();
        pool.advance(1, &flat, &mut random);
        let mover = pool.parts()[0].mover.expect("flying");
        let m = station().multiplier();
        assert_eq!(mover.velocity.x, thrown_velocity(table[0], m));
        assert_eq!(mover.gravity, station().signed());
    }
}

/// **A rising mover bounces off the underside of scenery** (wave 5, R17c,
/// `RULE` version 78, a placeholder; [`crate::debris_roof`]).
#[cfg(test)]
mod debris_roof_tests {
    use super::*;

    fn at(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    fn flat(_: Vector3) -> f32 {
        0.0
    }

    fn station() -> ClassicGravity {
        ClassicGravity::from_authored(19_660)
    }

    const DOWN: Vector3 = Vector3 {
        x: 0.0,
        y: -1.0,
        z: 0.0,
    };

    /// A ceiling at `height` over the whole plane, met from below.
    fn ceiling(height: f32) -> impl Fn(Vector3, Vector3) -> Option<RoofHit> {
        move |from: Vector3, to: Vector3| {
            (from.y < height && to.y >= height).then(|| RoofHit {
                fraction: (height - from.y) / (to.y - from.y),
                normal: DOWN,
            })
        }
    }

    /// A plane through `through` whose unit normal `normal` points into the
    /// free space it is met from.
    fn plane(through: Vector3, normal: Vector3) -> impl Fn(Vector3, Vector3) -> Option<RoofHit> {
        move |from: Vector3, to: Vector3| {
            let side = |p: Vector3| {
                (p.x - through.x) * normal.x
                    + (p.y - through.y) * normal.y
                    + (p.z - through.z) * normal.z
            };
            let (a, b) = (side(from), side(to));
            (a > 0.0 && b <= 0.0).then(|| RoofHit {
                fraction: a / (a - b),
                normal,
            })
        }
    }

    const RADIUS: f32 = 20.0;

    fn pool(rule: DebrisRoof) -> EffectPool {
        let mut pool = EffectPool::bind(std::iter::repeat_n(BURST_INDEX, BURST_SLOTS_SHIPPED));
        pool.set_debris_gravity(DebrisGravity::Map, station());
        pool.set_debris_roof(rule);
        for slot in 0..BURST_SLOTS_SHIPPED {
            pool.set_slot_radius(slot, RADIUS);
        }
        pool
    }

    /// Every card's top, live or hidden.
    fn highest_top(pool: &EffectPool) -> f32 {
        pool.live()
            .map(|effect| effect.position.y)
            .chain(pool.hidden_cards().map(|(_, position)| position.y))
            .fold(f32::NEG_INFINITY, f32::max)
            + RADIUS / 2.0
    }

    /// A mover thrown straight up at `up` units a tick from `position`, at
    /// a station's gravity.
    fn rising(up: f32) -> Mover {
        let mut mover = Mover::pending(at(0.0, 0.0, 0.0));
        mover.velocity = at(3.0, up, -2.0);
        mover.spin = at(0.5, -0.25, 0.125);
        mover.gravity = station().signed();
        mover.thrown = true;
        mover
    }

    /// **Under a flat roof the card comes back down at once**: on the tick
    /// it meets the roof its top is put a centimetre under it, its vertical
    /// velocity reversed and halved, its horizontal velocity and spin kept,
    /// and nothing drawn from the stream; it then falls without meeting the
    /// roof again.
    #[test]
    fn a_flat_roof_reverses_and_halves_the_rise_and_draws_nothing() {
        let roof_at = 1_000.0;
        let roof = ceiling(roof_at);
        let top = RADIUS / MOVER_BOUNCE_DIVISOR;
        let mut position = at(0.0, roof_at - top - 5.0, 0.0);
        let mut orientation = Orientation::IDENTITY;
        let mut mover = rising(12.0);
        let mut tally = RoofTally::default();
        let mut random = ClassicRandom::new();
        let cursors = random.cursors();
        let living = step_mover_state(
            &mut position,
            &mut orientation,
            &mut mover,
            RADIUS,
            1,
            station(),
            &flat,
            Some(&roof),
            &mut tally,
            &mut random,
        );
        assert!(living);
        assert_eq!(tally.bounces, 1);
        assert_eq!(random.cursors(), cursors, "no draw at a roof");
        let met = 12.0 + station().signed();
        assert!(
            (mover.velocity.y + met / 2.0).abs() < 1e-5,
            "{:?}",
            mover.velocity
        );
        assert_eq!((mover.velocity.x, mover.velocity.z), (3.0, -2.0));
        assert_eq!(mover.spin, at(0.5, -0.25, 0.125));
        assert!(
            (position.y + top - (roof_at - ROOF_CLEARANCE)).abs() < 1e-3,
            "{position:?}"
        );
        for _ in 0..200 {
            step_mover_state(
                &mut position,
                &mut orientation,
                &mut mover,
                RADIUS,
                1,
                station(),
                &|_| -1.0e9,
                Some(&roof),
                &mut tally,
                &mut random,
            );
            assert!(position.y + top < roof_at, "{position:?}");
        }
        assert_eq!(tally.bounces, 1, "it does not meet the roof again");
    }

    /// **A sloped roof sends the card off at the mirrored angle**: rising
    /// straight up into a face leaning 45 degrees, it leaves with its
    /// velocity reflected about the face's normal, halved along it, so it
    /// moves off sideways and away from the face, and does not meet it again.
    #[test]
    fn a_sloped_roof_mirrors_the_velocity_about_its_normal() {
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let normal = at(s, -s, 0.0);
        let roof = plane(at(0.0, 1_000.0, 0.0), normal);
        let top = RADIUS / MOVER_BOUNCE_DIVISOR;
        let mut position = at(0.0, 1_000.0 - top - 5.0, 0.0);
        let mut orientation = Orientation::IDENTITY;
        let mut mover = rising(12.0);
        mover.velocity.x = 0.0;
        mover.velocity.z = 0.0;
        let mut tally = RoofTally::default();
        let mut random = ClassicRandom::new();
        step_mover_state(
            &mut position,
            &mut orientation,
            &mut mover,
            RADIUS,
            1,
            station(),
            &flat,
            Some(&roof),
            &mut tally,
            &mut random,
        );
        assert_eq!(tally.bounces, 1);
        let met = 12.0 + station().signed();
        let expected = crate::debris_roof::reflect(at(0.0, met, 0.0), normal);
        assert!(
            (mover.velocity.x - expected.x).abs() < 1e-5,
            "{:?}",
            mover.velocity
        );
        assert!(
            (mover.velocity.y - expected.y).abs() < 1e-5,
            "{:?}",
            mover.velocity
        );
        assert!(mover.velocity.x > 0.0, "off sideways, away from the face");
        // Leaving the face: its velocity along the normal is positive.
        let away = mover.velocity.x * normal.x + mover.velocity.y * normal.y;
        assert!(away > 0.0);
        for _ in 0..200 {
            step_mover_state(
                &mut position,
                &mut orientation,
                &mut mover,
                RADIUS,
                1,
                station(),
                &|_| -1.0e9,
                Some(&roof),
                &mut tally,
                &mut random,
            );
        }
        assert_eq!(tally.bounces, 1, "it does not meet the face again");
    }

    /// **On a station, under a ceiling 30 m up, no card's top passes it**
    /// under the bounce, and a card that meets it leaves downward; under
    /// the rule before the same burst rises through it. The casts outnumber
    /// the bounces, the rule before casts nothing, and every card rests.
    #[test]
    fn a_rising_card_bounces_off_a_roof_and_falls_from_it() {
        let roof_at = 3_000.0;
        let roof = ceiling(roof_at);
        let mut bounces = pool(DebrisRoof::Bounces);
        let mut through = pool(DebrisRoof::Through);
        for pool in [&mut bounces, &mut through] {
            pool.spawn(11 | BURST_OF_SIXTEEN_FLAG, at(0.0, 10.0, 0.0), None);
        }
        let (mut a, mut b) = (ClassicRandom::new(), ClassicRandom::new());
        let (mut highest, mut through_highest) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        let mut sent_down = 0;
        for _ in 0..30_000 {
            let before = bounces.roof_tally().bounces;
            bounces.advance_under(1, &flat, &roof, &mut a);
            through.advance_under(1, &flat, &roof, &mut b);
            highest = highest.max(highest_top(&bounces));
            through_highest = through_highest.max(highest_top(&through));
            if bounces.roof_tally().bounces > before {
                // A card just off the roof is moving down.
                sent_down += bounces
                    .live()
                    .filter(|effect| {
                        effect.position.y + RADIUS / 2.0 > roof_at - 2.0 * ROOF_CLEARANCE
                            && effect.mover.is_some_and(|mover| mover.velocity.y < 0.0)
                    })
                    .count();
            }
            if bounces.moving() == 0 && through.moving() == 0 {
                break;
            }
        }
        assert!(
            highest <= roof_at + 0.01,
            "no top above the roof: {highest}"
        );
        assert!(through_highest > roof_at + 1_000.0, "{through_highest}");
        let tally = bounces.roof_tally();
        assert!(
            tally.bounces > 0 && tally.casts > tally.bounces,
            "{tally:?}"
        );
        assert!(sent_down > 0);
        assert_eq!(through.roof_tally(), RoofTally::default());
        assert_eq!(bounces.moving(), 0, "every card comes to rest");
    }

    /// **With no roof met, the bounce is the rule before tick by tick**: a
    /// sixteen-card station burst under a roof that answers nothing gives
    /// the same cards, clouds and stream cursors under both rules, though
    /// it is asked; and the rule before never asks.
    #[test]
    fn with_no_roof_met_the_bounce_is_the_rule_before() {
        let nothing = |_: Vector3, _: Vector3| None;
        let never = |_: Vector3, _: Vector3| -> Option<RoofHit> { panic!("asked under Through") };
        let mut bounces = pool(DebrisRoof::Bounces);
        let mut through = pool(DebrisRoof::Through);
        for pool in [&mut bounces, &mut through] {
            pool.spawn(11 | BURST_OF_SIXTEEN_FLAG, at(0.0, 10.0, 0.0), None);
        }
        let (mut a, mut b) = (ClassicRandom::new(), ClassicRandom::new());
        for _ in 0..20_000 {
            bounces.advance_under(1, &flat, &nothing, &mut a);
            through.advance_under(1, &flat, &never, &mut b);
            assert_eq!(
                bounces.live().collect::<Vec<_>>(),
                through.live().collect::<Vec<_>>()
            );
            assert_eq!(
                bounces.hidden_cards().collect::<Vec<_>>(),
                through.hidden_cards().collect::<Vec<_>>()
            );
            assert_eq!(bounces.clouds(), through.clouds());
        }
        assert_eq!(a.cursors(), b.cursors());
        assert!(bounces.roof_tally().casts > 0);
        assert_eq!(bounces.roof_tally().bounces, 0);
        assert_eq!(through.roof_tally(), RoofTally::default());
        // `advance` asks no roof at all, whatever the rule.
        let mut plain = pool(DebrisRoof::Bounces);
        plain.spawn(11, at(0.0, 10.0, 0.0), None);
        let mut random = ClassicRandom::new();
        for _ in 0..100 {
            plain.advance(1, &flat, &mut random);
        }
        assert_eq!(plain.roof_tally(), RoofTally::default());
    }

    /// **A thrown part and a wreck's piece bounce by the same mover**, from
    /// their own radius.
    #[test]
    fn a_thrown_part_bounces_off_the_roof_too() {
        let roof_at = 1_500.0;
        let roof = ceiling(roof_at);
        let radius = 10.0;
        let mut highest = [f32::NEG_INFINITY; 2];
        for (index, rule) in [DebrisRoof::Bounces, DebrisRoof::Through]
            .into_iter()
            .enumerate()
        {
            let mut pool = EffectPool::new();
            pool.set_debris_gravity(DebrisGravity::Map, station());
            pool.set_debris_roof(rule);
            assert!(pool.throw_part(1, 2, 3, None, at(0.0, 1_000.0, 0.0), 0.0, radius));
            assert!(pool.throw_wreck_piece(
                4,
                at(0.0, 1_000.0, 0.0),
                Orientation::IDENTITY,
                radius
            ));
            let mut random = ClassicRandom::new();
            for _ in 0..THROWN_PART_LIFETIME_TICKS {
                pool.advance_under(1, &flat, &roof, &mut random);
                for part in pool.parts() {
                    highest[index] = highest[index].max(part.position.y + radius / 2.0);
                }
            }
            if rule == DebrisRoof::Bounces {
                assert!(pool.roof_tally().bounces >= 1, "{:?}", pool.roof_tally());
            }
        }
        assert!(highest[0] <= roof_at + 0.01, "{}", highest[0]);
        assert!(
            highest[1] > roof_at,
            "the rule before rises through: {}",
            highest[1]
        );
    }
}

#[cfg(test)]
mod splash_crowd_tests {
    use super::*;
    use crate::splash_crowd::Launcher;

    fn at(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    fn flat(_: Vector3) -> f32 {
        0.0
    }

    /// The missile impact's eight slots among the bursts' thirty-two, as
    /// the shipped library binds them, each index-3 slot with a reach of its
    /// own so a splash in the wrong slot shows.
    fn pool() -> EffectPool {
        let mut pool = EffectPool::bind((0..8).flat_map(|_| [3, 11, 11, 11, 11]));
        for slot in 0..40 {
            #[allow(clippy::cast_precision_loss)]
            let r = 300.0 + 10.0 * slot as f32;
            pool.set_slot_radius(slot, r);
            pool.set_slot_sphere(slot, r + 50.0);
        }
        pool
    }

    fn launcher(slot: u16) -> Launcher {
        Launcher { source: 7, slot }
    }

    /// One salvo: `count` missiles `cadence` ticks apart from `start`, on
    /// points a little apart within the crowd's 5 m of `near`.
    fn salvo(
        from: Launcher,
        start: i32,
        cadence: i32,
        count: i32,
        near: Vector3,
    ) -> Vec<(i32, Launcher, Vector3)> {
        (0..count)
            .map(|k| {
                #[allow(clippy::cast_precision_loss)]
                let jitter = (k % 4) as f32 * 40.0;
                (
                    start + k * cadence,
                    from,
                    at(near.x + jitter, near.y, near.z - jitter),
                )
            })
            .collect()
    }

    /// Each tick: the impacts due, through [`EffectPool::spawn_from`] with
    /// their launcher under the per-launcher crowd or none under the
    /// original's; then one tick's advance. The splashes a tick, the cards a
    /// tick, and the stream at the end.
    #[allow(clippy::type_complexity)]
    fn fly(
        impacts: &[(i32, Launcher, Vector3)],
        per_launcher: bool,
        ticks: i32,
    ) -> (
        Vec<Vec<Splash>>,
        Vec<Vec<(usize, Vector3, i32)>>,
        ClassicRandom,
    ) {
        let mut pool = pool();
        let mut random = ClassicRandom::new();
        let mut splashes = Vec::new();
        let mut cards = Vec::new();
        for tick in 0..ticks {
            for (when, from, point) in impacts {
                if *when == tick {
                    let launcher = per_launcher.then_some(*from);
                    let _ = pool.spawn_from(3, *point, Some(from.source), None, launcher);
                }
            }
            splashes.push(pool.advance(1, &flat, &mut random));
            cards.push(
                pool.live_slots()
                    .map(|(slot, e)| (slot, e.position, e.remaining_ticks))
                    .collect(),
            );
        }
        (splashes, cards, random)
    }

    fn count(splashes: &[Vec<Splash>]) -> usize {
        splashes.iter().map(Vec::len).sum()
    }

    /// **One launcher alone is the original's, to the bit** (`RULE` 101):
    /// an LRM 20's twenty missiles 11 ticks apart near one point, then
    /// three far off, splash the same pulses in the same order every tick,
    /// draw the same cards and leave the stream where the original's rule
    /// leaves it.
    #[test]
    fn one_launcher_alone_splashes_as_the_original_to_the_bit() {
        let mut impacts = salvo(launcher(0), 0, 11, 20, at(0.0, 0.0, 0.0));
        impacts.extend(salvo(launcher(0), 30, 5, 3, at(9_000.0, 0.0, 0.0)));
        let (original, original_cards, original_stream) = fly(&impacts, false, 700);
        let (own, own_cards, own_stream) = fly(&impacts, true, 700);
        assert_eq!(own, original);
        assert_eq!(own_cards, original_cards);
        assert_eq!(own_stream, original_stream);
        // Three bursts of the twenty near the point, three far off, each
        // for its 253 ticks.
        assert_eq!(count(&original), 6 * 253);
    }

    /// **A volley splashes the sum of its launchers alone**, and draws what
    /// the original's rule draws: two LRM 10s fired together near one point
    /// (ten missiles 45 ticks apart each) splash six bursts each, where the
    /// original's one crowd splashes six for both.
    #[test]
    fn a_volley_splashes_the_sum_of_its_launchers_alone() {
        let a = salvo(launcher(0), 0, 45, 10, at(0.0, 0.0, 0.0));
        let b = salvo(launcher(1), 0, 45, 10, at(60.0, 0.0, 0.0));
        let volley: Vec<_> = a.iter().chain(&b).copied().collect();
        let (alone_a, ..) = fly(&a, true, 900);
        let (alone_b, ..) = fly(&b, true, 900);
        let (shared, shared_cards, _) = fly(&volley, false, 900);
        let (own, own_cards, _) = fly(&volley, true, 900);
        assert_eq!(count(&alone_a), 6 * 253);
        assert_eq!(count(&shared), 6 * 253, "one crowd: the pair's six bursts");
        for tick in 0..900 {
            assert_eq!(
                own[tick].len(),
                alone_a[tick].len() + alone_b[tick].len(),
                "tick {tick}"
            );
        }
        let damage = |s: &[Vec<Splash>]| -> f64 {
            s.iter()
                .flatten()
                .map(|splash| f64::from(splash.damage))
                .sum()
        };
        assert_eq!(damage(&own), damage(&alone_a) + damage(&alone_b));
        // The picture is the original's rule's.
        assert_eq!(own_cards, shared_cards);
    }

    /// **Past the index's eight slots**: five LRM 5s fired together want
    /// fifteen bursts live at once. The original's spawner draws three;
    /// each launcher's ledger splashes its own three, fifteen in all.
    #[test]
    fn five_launchers_add_up_past_the_index_slots() {
        let volley: Vec<_> = (0..5)
            .flat_map(|k| salvo(launcher(k), 0, 45, 5, at(0.0, 0.0, 0.0)))
            .collect();
        let one = salvo(launcher(0), 0, 45, 5, at(0.0, 0.0, 0.0));
        let (alone, ..) = fly(&one, true, 700);
        let (shared, ..) = fly(&volley, false, 700);
        let (own, ..) = fly(&volley, true, 700);
        assert_eq!(count(&alone), 3 * 253);
        assert_eq!(count(&shared), 3 * 253);
        assert_eq!(count(&own), 5 * 3 * 253);
        assert_eq!(own.iter().map(Vec::len).max(), Some(15));
    }

    /// **Only a crowd-tested splashing record is a launcher's**: the
    /// missile, PPC and torpedo impacts; not a burst, a muzzle, a flamer's
    /// fire, the Arrow IV's or the nuke's, or a record that splashes
    /// nothing.
    #[test]
    fn a_launcher_carries_only_the_crowd_tested_splashes() {
        for (code, index) in [(3, 3), (6, 6), (34, 34)] {
            assert_eq!(EffectPool::carried_by_launcher(code), Some(index));
        }
        for code in [0, 1, 2, 5, 10, 11, BURST_OF_FOUR, 22, 23, 28, 35, -1, 200] {
            assert_eq!(EffectPool::carried_by_launcher(code), None, "code {code}");
        }
    }
}
