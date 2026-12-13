//! **The prediction's relief built ahead of it**: the single-player
//! client's `relief_ahead` (2026-10-12, `mercs-client/src/relief_ahead.rs`),
//! for the predictor's sandbox.
//!
//! With the ground relief on, the simulation builds each 64 m tile the
//! first time a tick's queries can reach it, and a step that builds many
//! stalls: in the bot, predicted steps of up to 21 to 29 ms on bet1scn1,
//! each holding back the next frame's input until the server repeated some
//! of it on a clear loopback. A tile is a pure function of where it is and
//! the simulation's field shares its cache with every copy of itself, so a
//! thread here builds the tiles round the predicted Mech, nearest first,
//! and the step finds them built. **No answer changes**, only when a tile
//! is made.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use mercs_sim::relief::{ReliefField, TILE_SIZE, tile_of};

/// World units in a metre.
const UNITS_PER_METRE: f64 = 100.0;

/// How long the thread sleeps when it has built everything asked of it.
const IDLE: Duration = Duration::from_millis(50);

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
    /// Mech. `None` when the thread cannot be started.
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
            .name("prediction's relief ahead".to_owned())
            .spawn(move || run(&field, &worker, &offsets))
            .ok()?;
        Some(Self {
            ask,
            thread: Some(thread),
        })
    }

    /// Build round `(x, z)` from now: once a tile, when the Mech has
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

    #[test]
    fn the_offsets_are_a_disc_nearest_first() {
        let offsets = offsets_within(1_000.0);
        assert_eq!(offsets[0], (0, 0));
        let distances: Vec<i64> = offsets.iter().map(|(x, z)| x * x + z * z).collect();
        assert!(distances.windows(2).all(|w| w[0] <= w[1]), "nearest first");
    }
}
