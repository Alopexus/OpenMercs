//! **The simulation's relief built ahead of it** (2026-10-12).
//!
//! With the ground relief on, the simulation builds each 64 m tile of its
//! relief the first time a tick's queries can reach it: a ring round every
//! actor and shot, and the tiles along each long ray, the player's reticle
//! ray every tick among them. Turning sweeps that ray over ground not yet
//! built, and a step that builds twenty or more tiles stalls: 5 to 8 ms on
//! the standard run's replay, up to 98 ms in the owner's headset flight of
//! 2026-10-12 (`docs/perf/owner-flight-2026-10-11.md`).
//!
//! A tile is a pure function of where it is, and the simulation's field
//! shares its cache with every copy of itself
//! ([`mercs_sim::relief::ReliefField`]). So a thread here builds the tiles
//! round the player, nearest first, out to a radius, and follows the player
//! as it moves; the simulation then finds them built and only adds their
//! triangles to its scenery. **No answer changes**, only when a tile is
//! made. `MERCS_RELIEF_AHEAD=<metres>` sets the radius (4,000 by default)
//! and `off` leaves every tile to the simulation, as before.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use mercs_sim::relief::{ReliefField, TILE_SIZE, tile_of};

/// The lever.
pub const LEVER: &str = "MERCS_RELIEF_AHEAD";

/// The radius built round the player by default, metres.
const DEFAULT_RADIUS_METRES: f64 = 4_000.0;

/// World units in a metre.
const UNITS_PER_METRE: f64 = 100.0;

/// How long the thread sleeps when it has built everything asked of it.
const IDLE: Duration = Duration::from_millis(50);

/// The radius `MERCS_RELIEF_AHEAD` asks for, metres; `None` for `off`.
#[must_use]
pub fn radius_asked() -> Option<f64> {
    match std::env::var(LEVER) {
        Err(_) => Some(DEFAULT_RADIUS_METRES),
        Ok(value) => {
            let value = value.trim();
            if value.eq_ignore_ascii_case("off") || value == "0" {
                None
            } else {
                value
                    .parse::<f64>()
                    .ok()
                    .filter(|metres| metres.is_finite() && *metres > 0.0)
                    .or(Some(DEFAULT_RADIUS_METRES))
            }
        }
    }
}

/// What the thread is asked to build round, and when it last changed.
struct Ask {
    centre: Mutex<Option<(i64, i64)>>,
    generation: AtomicU64,
    stop: AtomicBool,
}

/// **The thread building the relief ahead**, and the tile it builds round.
/// Dropped, it stops and is joined.
pub struct ReliefAhead {
    ask: Arc<Ask>,
    thread: Option<JoinHandle<()>>,
}

impl ReliefAhead {
    /// Start building round nothing yet; [`Self::follow`] gives it the
    /// player. `None` when the thread cannot be started.
    #[must_use]
    pub fn start(field: ReliefField, radius_metres: f64) -> Option<Self> {
        let ask = Arc::new(Ask {
            centre: Mutex::new(None),
            generation: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        });
        let offsets = offsets_within(radius_metres);
        let worker = Arc::clone(&ask);
        let thread = std::thread::Builder::new()
            .name("relief ahead".to_owned())
            .spawn(move || run(&field, &worker, &offsets))
            .ok()?;
        Some(Self {
            ask,
            thread: Some(thread),
        })
    }

    /// Build round `(x, z)` from now: once a tile, when the player has
    /// crossed into another.
    pub fn follow(&self, x: f32, z: f32) {
        let tile = tile_of(f64::from(x), f64::from(z));
        let mut centre = self
            .ask
            .centre
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *centre != Some(tile) {
            *centre = Some(tile);
            self.ask.generation.fetch_add(1, Ordering::Release);
        }
    }
}

impl Drop for ReliefAhead {
    fn drop(&mut self) {
        self.ask.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Every tile offset within `radius_metres` of a tile's own, nearest first.
fn offsets_within(radius_metres: f64) -> Vec<(i64, i64)> {
    let tiles = (radius_metres * UNITS_PER_METRE / TILE_SIZE as f64).ceil() as i64;
    let mut offsets: Vec<(i64, i64)> = (-tiles..=tiles)
        .flat_map(|dz| (-tiles..=tiles).map(move |dx| (dx, dz)))
        .filter(|(dx, dz)| dx * dx + dz * dz <= tiles * tiles)
        .collect();
    offsets.sort_by_key(|(dx, dz)| (dx * dx + dz * dz, *dz, *dx));
    offsets
}

/// The thread: build round the latest centre, nearest first; start again
/// round a new one as soon as it is asked; idle when all is built.
fn run(field: &ReliefField, ask: &Ask, offsets: &[(i64, i64)]) {
    let mut done: Option<u64> = None;
    loop {
        if ask.stop.load(Ordering::Acquire) {
            return;
        }
        let generation = ask.generation.load(Ordering::Acquire);
        let centre = *ask
            .centre
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some((cx, cz)) = centre.filter(|_| done != Some(generation)) else {
            std::thread::sleep(IDLE);
            continue;
        };
        let tiles = offsets.iter().map(|(dx, dz)| (cx + dx, cz + dz));
        let interrupted = || {
            ask.stop.load(Ordering::Acquire) || ask.generation.load(Ordering::Acquire) != generation
        };
        field.build_ahead(tiles, &interrupted);
        if !interrupted() {
            done = Some(generation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The offsets are a disc, nearest first, its own tile first.
    #[test]
    fn the_offsets_are_a_disc_nearest_first() {
        let offsets = offsets_within(1_000.0);
        assert_eq!(offsets[0], (0, 0));
        let distances: Vec<i64> = offsets.iter().map(|(x, z)| x * x + z * z).collect();
        assert!(distances.windows(2).all(|w| w[0] <= w[1]), "nearest first");
        let tiles = (1_000.0 * UNITS_PER_METRE / TILE_SIZE as f64).ceil() as i64;
        assert!(offsets.iter().all(|(x, z)| x * x + z * z <= tiles * tiles));
        assert!(offsets.contains(&(tiles, 0)) && offsets.contains(&(0, -tiles)));
    }
}
