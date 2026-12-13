//! **The looping sound task's rules**: how both Titanium builds place, level,
//! pitch and let go of the sound a mission's `TSK\0` of type 4 loops, and how
//! the scripted blocks' emitters are moved about the listener.
//!
//! Read in the 16-bit `mercsw.dll` and the unpacked 8-bit `MERCSW.DLL`; the
//! two agree in every rule here (the 8-bit build in fixed point). Addresses
//! are the 16-bit build's unless marked. See `docs/behavior/sound-tasks.md`.
//!
//! The handler `0x1000E68F` (8-bit `0x10009E30`) runs as a task on its
//! node's object: once at load, which parses the text and looks the sound up
//! by name, then on every pass of the task walk (once a frame), where it
//! skips its first pass and then calls the update `0x100072D8` (8-bit
//! `0x100047E0`). What that update does is what this module holds:
//!
//! - the node's world position against the camera's ([`classic_audible`]);
//! - a voice from its own eight slots, `8..16`, never the one-shots' first
//!   eight ([`EMITTER_SLOTS`]); none free, it tries again next pass;
//! - the level by the distance in **world units**, quartered
//!   ([`classic_emitter_volume`]); the pan by the one-shots' law; the rate a
//!   fresh draw from the pitch table **every pass** ([`classic_emitter_rate`]);
//! - and out of range, or at a level of nothing, the voice is ended and its
//!   slot freed, to be taken again from the start when it comes back.
//!
//! Nothing here touches the simulation. The original draws the pitch from
//! the simulation's shared random table (`0x1005169C`), so every pass of
//! every emitter moves that stream on; this project draws it from the
//! runner's own generator, which leaves the simulation's stream, and so every
//! replay, as it was.

pub use mercs_sim::audio::{DEFAULT_PLAYBACK_RATE, PITCH_TABLE};

/// The voices the sound tasks hold: the original's slots `8` to `15`, which
/// the update scans for an idle one (`0x100073A2`–`0x100073B4`; 8-bit
/// `0x10004893`–`0x100048A8`). The one-shot pool is opened at eight
/// (`0x1000FBDA` passes `8` to `0x100060E0`; 8-bit `0x1000ACF0` to
/// `0x10003B70`), so the two never share a slot.
pub const EMITTER_SLOTS: usize = 8;

/// Beyond this many **world units** the level is zero and the voice let go:
/// `[0x1008708C]`, `50,000.0`, against the distance the update passes
/// unscaled (`0x100074E8`). A one-shot's builder passes the distance over a
/// hundred to the same law (`0x100070AB`), so for an emitter the law's
/// cutoff is five hundred metres where for a one-shot it is fifty
/// kilometres. 8-bit `0x10004A70`, `cmp ecx, 0xC350`.
pub const EMITTER_CUTOFF_UNITS: f32 = 50_000.0;

/// The effects level at full, in the 16.16 fixed point `[0x1008B89C]` holds
/// (the *Audio Ctrl* effects slider; 8-bit `[0x1006AAF4]`).
pub const FULL_EFFECTS_LEVEL: i32 = 0x1_0000;

/// The level `0x10007648` gives a distance, as the update calls it: `0`
/// past [`EMITTER_CUTOFF_UNITS`], else `100 − ⌊(d/100)²⌋ × 100 / 250,000`
/// with `d` in world units, so `100 − m²/2,500` for `m` metres: 96 at a
/// hundred metres, 75 at 250, 36 at 400, nothing at 500.
#[must_use]
pub fn classic_emitter_law(distance_units: f32) -> i32 {
    if distance_units.is_nan() || distance_units > EMITTER_CUTOFF_UNITS {
        return 0;
    }
    let hundredths = distance_units / 100.0;
    #[allow(clippy::cast_possible_truncation)]
    let squared = (hundredths * hundredths).trunc() as i32;
    100 - squared * 100 / 250_000
}

/// The volume the update sets on the voice (`0x100074EC`–`0x1000754B`):
/// the law, `None` where it is nothing (the voice is let go), scaled by the
/// effects level (`0x100076A0`, a 16.16 multiply rounding its last bit) and
/// then **quartered** (`sar edx, 2`; 8-bit `sar ebx, 2` at `0x10004991`).
/// At full effects it is at most 25, a quarter of a one-shot's 100 at the
/// same place.
#[must_use]
pub fn classic_emitter_volume(distance_units: f32, effects_level: i32) -> Option<i32> {
    let law = classic_emitter_law(distance_units);
    if law <= 0 {
        return None;
    }
    let product = i64::from(law) * i64::from(effects_level);
    let rounded = (product >> 16) + ((product >> 15) & 1);
    #[allow(clippy::cast_possible_truncation)]
    Some((rounded as i32) >> 2)
}

/// Whether the node is within the task's range (`0x10007375`: the stored
/// range against the distance; past it the voice is let go). The range is
/// the authored one times a hundred, in world units.
#[must_use]
pub fn classic_audible(range_units: i64, distance_units: f32) -> bool {
    #[allow(clippy::cast_precision_loss)]
    let range = range_units as f32;
    distance_units <= range
}

/// The rate a pass sets: the pitch table's entry at a draw of `0..10`
/// (`0x10007243`, `[0x10089208 + rand(10)*4]`; 8-bit `0x10004760`). The
/// draw is the caller's.
#[must_use]
pub fn classic_emitter_rate(draw: u32) -> i32 {
    PITCH_TABLE[(draw % 10) as usize]
}

/// Where a type 2 task has carried its node after `seconds`, from where it
/// was placed, in the node's parent's axes as authored: a circle of
/// `radius` run once every `period` seconds.
///
/// The handler steps the node's local translation by `2πr/period` a second
/// along its heading `θ`, `(cos θ, 0, −sin θ)`, and turns `θ` by
/// `360/period` degrees a second (`0x1000E589`–`0x1000E683`), from `θ = 0`
/// at load; integrated, that is `r (sin θ, 0, cos θ − 1)`.
///
/// **Taken exactly, not stepped.** The original steps it once a pass, and a
/// step along the tangent lands a little outside the circle, so its
/// circles widen with every pass, by an amount that depends on the frame
/// rate: at a period of ten seconds and about seventy passes a second, five
/// times the radius in ten minutes. This keeps the radius authored.
#[must_use]
pub fn orbit_offset(radius: f32, period: f32, seconds: f32) -> [f32; 3] {
    if period == 0.0 || !period.is_finite() {
        return [0.0; 3];
    }
    let turns = (seconds / period).rem_euclid(1.0);
    let theta = turns * std::f32::consts::TAU;
    [radius * theta.sin(), 0.0, radius * (theta.cos() - 1.0)]
}

/// The tile a scripted block's anchor follows the listener by, set once at
/// load from the anchor's model (`0x1005A040`; 8-bit `0x10043100`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollTile {
    /// The tile's side, a multiple of 16,384 units.
    pub tile: i32,
    /// How far the listener may stray from the anchor before it is moved:
    /// nine sixteenths of the tile, `(tile + tile/8) / 2`.
    pub reach: i32,
    /// Whether the anchor has children: then it moves to the **nearest**
    /// corner once the listener strays past [`Self::reach`]; without, to the
    /// tile the listener stands in, at once, on a tile a third the size.
    pub nearest: bool,
}

impl ScrollTile {
    /// From the anchor model's vertices' extent across `x` and `z`, in
    /// world units, and whether the anchor has a child. `None` for a model
    /// of no extent, which the setup leaves unset.
    #[must_use]
    pub fn classic(extent_x: f32, extent_z: f32, has_children: bool) -> Option<Self> {
        #[allow(clippy::cast_possible_truncation)]
        let size = (extent_x.trunc() as i32).max(extent_z.trunc() as i32);
        if size <= 0 {
            return None;
        }
        let round_up = |value: i32| ((value / 0x4000) + 1) * 0x4000;
        let tile = if has_children {
            round_up(size)
        } else {
            round_up(size / 3)
        };
        Some(Self {
            tile,
            reach: (tile + (tile >> 3)) >> 1,
            nearest: has_children,
        })
    }
}

/// A scripted block's anchor as it follows the listener (`0x1005A24C`, from
/// the frame at `0x1002330A`; 8-bit after `0x10043220`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Scroll {
    /// The tile the anchor stands on, in tiles.
    pub cell: [i32; 2],
    /// Where the anchor was last moved to, in units; the origin until then.
    pub at: [i32; 2],
    /// Whether it has been moved at all. Until it is, the anchor stands
    /// where it was placed; once it is, at `(at.x, 0, at.z)`.
    pub moved: bool,
}

impl Scroll {
    /// One pass, with the listener at `x`, `z` in world units (the camera
    /// record's, truncated). Returns the anchor's new place when it moves.
    pub fn update(&mut self, tile: &ScrollTile, x: i32, z: i32) -> Option<[i32; 2]> {
        let t = tile.tile.max(1);
        let cell = if tile.nearest {
            if (x - self.at[0]).abs() > tile.reach || (z - self.at[1]).abs() > tile.reach {
                let half = |v: i32| if v >= 0 { t >> 1 } else { -(t >> 1) };
                [(x + half(x)) / t, (z + half(z)) / t]
            } else {
                self.cell
            }
        } else {
            [x / t, z / t]
        };
        if cell == self.cell {
            return None;
        }
        self.cell = cell;
        self.at = [cell[0] * t, cell[1] * t];
        self.moved = true;
        Some(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The law against the distance in units: full near, a quarter off at
    /// 250 m, nothing past 500 m.
    #[test]
    fn the_emitters_level_falls_to_nothing_at_five_hundred_metres() {
        assert_eq!(classic_emitter_law(0.0), 100);
        assert_eq!(classic_emitter_law(10_000.0), 96);
        assert_eq!(classic_emitter_law(25_000.0), 75);
        assert_eq!(classic_emitter_law(40_000.0), 36);
        assert_eq!(classic_emitter_law(50_000.0), 0);
        assert_eq!(classic_emitter_law(50_001.0), 0);
        assert_eq!(classic_emitter_volume(0.0, FULL_EFFECTS_LEVEL), Some(25));
        assert_eq!(
            classic_emitter_volume(25_000.0, FULL_EFFECTS_LEVEL),
            Some(18)
        );
        assert_eq!(classic_emitter_volume(50_000.0, FULL_EFFECTS_LEVEL), None);
        assert_eq!(
            classic_emitter_volume(0.0, 0),
            Some(0),
            "a silenced effects level plays at nothing rather than letting go"
        );
    }

    #[test]
    fn the_range_is_inclusive_and_the_rate_is_the_tables() {
        assert!(classic_audible(40_000, 40_000.0));
        assert!(!classic_audible(40_000, 40_000.5));
        assert_eq!(classic_emitter_rate(5), DEFAULT_PLAYBACK_RATE);
        assert_eq!(classic_emitter_rate(10), PITCH_TABLE[0]);
    }

    /// A quarter turn carries the node `r` across and `r` back; half a turn
    /// `2r` back; a whole turn home; and the other way round mirrors it.
    #[test]
    fn a_circle_runs_once_a_period_through_where_it_was_placed() {
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 0.5);
        assert!(close(orbit_offset(100.0, 40.0, 10.0), [100.0, 0.0, -100.0]));
        assert!(close(orbit_offset(100.0, 40.0, 20.0), [0.0, 0.0, -200.0]));
        assert!(close(orbit_offset(100.0, 40.0, 40.0), [0.0, 0.0, 0.0]));
        assert!(close(
            orbit_offset(100.0, -40.0, 10.0),
            [-100.0, 0.0, -100.0]
        ));
    }

    /// `browscr1`'s anchor, which has children: a tile of the extent
    /// rounded up to 16,384, moved to the nearest corner once the listener
    /// strays nine sixteenths of it.
    #[test]
    fn a_scripted_block_follows_the_listener_by_its_tile() {
        let tile = ScrollTile::classic(20_000.0, 5_000.0, true).expect("a tile");
        assert_eq!(tile.tile, 32_768);
        assert_eq!(tile.reach, 18_432);
        let mut scroll = Scroll::default();
        assert_eq!(scroll.update(&tile, 18_000, -18_000), None, "within reach");
        assert!(!scroll.moved);
        assert_eq!(scroll.update(&tile, 18_500, 0), Some([32_768, 0]));
        assert_eq!(scroll.update(&tile, 40_000, 0), None, "near its new place");
        assert_eq!(
            scroll.update(&tile, -20_000, -60_000),
            Some([-32_768, -65_536])
        );
        let lone = ScrollTile::classic(60_000.0, 1.0, false).expect("a tile");
        assert_eq!(lone.tile, 32_768, "a third of the extent, rounded up");
        assert!(!lone.nearest);
        assert_eq!(ScrollTile::classic(0.4, 0.0, true), None);
    }
}
