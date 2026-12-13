//! **The tests' GPU gate**, shared and exclusive (wr10, the timers' wait
//! test): every test that brings a device up takes the gate *shared* where
//! it does (`Hardware::headless_with`, the hardware module's `instance()`,
//! the VR stand-in's start), and holds it until its thread ends; the one
//! test that measures a wall time against the GPU's own (`a_flights_timers_
//! never_wait_on_a_busy_gpu`) takes it *exclusive*, so it never has a
//! neighbour on the GPU. The others are not slowed by each other: only by
//! that one test's few seconds.
//!
//! No writer is preferred (a test that spawns a thread which brings a device
//! up could otherwise wait on a thread the gate holds back), and a panic
//! cannot poison the gate: the counters are changed under the lock and
//! nowhere else, and a thread's hold is released when the thread ends,
//! which a test that panics does too.

use std::cell::Cell;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a test waits for the gate before it says so and fails, rather
/// than hang: the tests it waits on each hold a watchdog of two minutes.
const WAIT: Duration = Duration::from_secs(300);

struct State {
    /// The threads holding the gate shared.
    shared: usize,
    /// Whether a thread holds it exclusive.
    exclusive: bool,
}

/// A gate: the counters and the wait for them to change.
struct Gate {
    state: Mutex<State>,
    changed: Condvar,
}

static GATE: Gate = Gate::new();

impl Gate {
    const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                shared: 0,
                exclusive: false,
            }),
            changed: Condvar::new(),
        }
    }

    fn release(&self, held: Held) {
        if held == Held::Nothing {
            return;
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match held {
            Held::Shared => state.shared -= 1,
            Held::Exclusive => state.exclusive = false,
            Held::Nothing => {}
        }
        drop(state);
        self.changed.notify_all();
    }

    /// Waits until `free` holds of the state, then `take`s it.
    fn wait_then(&self, what: &str, free: impl Fn(&State) -> bool, take: impl FnOnce(&mut State)) {
        let until = Instant::now() + WAIT;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        while !free(&state) {
            let left = until.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "the GPU gate did not clear in {WAIT:?} ({what}): {} shared, exclusive {}",
                state.shared,
                state.exclusive
            );
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        take(&mut state);
    }

    fn take_shared(&self) {
        self.wait_then("shared", |s| !s.exclusive, |s| s.shared += 1);
    }

    fn take_exclusive(&self) {
        self.wait_then(
            "exclusive",
            |s| s.shared == 0 && !s.exclusive,
            |s| s.exclusive = true,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Nothing,
    Shared,
    Exclusive,
}

/// What this thread holds, released when the thread ends.
struct Hold(Cell<Held>);

impl Drop for Hold {
    fn drop(&mut self) {
        GATE.release(self.0.replace(Held::Nothing));
    }
}

thread_local! {
    static HELD: Hold = const { Hold(Cell::new(Held::Nothing)) };
}

/// **The gate shared**, for this thread until it ends: waits while a test
/// holds it exclusive. A thread that holds it already (shared or exclusive)
/// takes nothing more.
pub fn share() {
    HELD.with(|held| {
        if held.0.get() != Held::Nothing {
            return;
        }
        GATE.take_shared();
        held.0.set(Held::Shared);
    });
}

/// The exclusive hold of [`exclusive`], released when it is dropped (a panic
/// unwinding through the test drops it).
pub struct Exclusive(());

impl Drop for Exclusive {
    fn drop(&mut self) {
        HELD.with(|held| GATE.release(held.0.replace(Held::Nothing)));
    }
}

/// **The gate exclusive**: waits until no other thread holds it, shared or
/// exclusive, and keeps every other test's device from coming up until the
/// returned hold is dropped. A shared hold of this thread's own is given up
/// first (a test that brought a device up before asking).
pub fn exclusive() -> Exclusive {
    HELD.with(|held| {
        GATE.release(held.0.replace(Held::Nothing));
        GATE.take_exclusive();
        held.0.set(Held::Exclusive);
    });
    Exclusive(())
}

/// **`MERCS_TEST_TIMER_GATE=shared`**: the wait test takes the gate shared
/// like any other, as it ran before the gate (the proof's "off" way, with
/// one binary). Unset: exclusive.
pub const LEVER: &str = "MERCS_TEST_TIMER_GATE";

/// What the wait test holds: the gate exclusive, or, where [`LEVER`] says
/// `shared`, the shared hold of any device test.
pub fn for_the_wait_test() -> Option<Exclusive> {
    if std::env::var(LEVER).is_ok_and(|word| word.trim().eq_ignore_ascii_case("shared")) {
        share();
        None
    } else {
        Some(exclusive())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::mpsc::channel;

    /// An exclusive hold on a gate of the test's own, released when dropped
    /// (a panic unwinding drops it), as a thread's [`Hold`] is.
    struct Free(Arc<Gate>);

    impl Drop for Free {
        fn drop(&mut self) {
            self.0.release(Held::Exclusive);
        }
    }

    /// **The gate's rules**, on a gate of the test's own (the suite's is in
    /// use beside it): the exclusive waits for every shared hold to be
    /// released, a thread that panics holding it frees it, and a shared hold
    /// and an exclusive one come after.
    #[test]
    fn exclusive_waits_for_the_shared_and_a_panic_frees_it() {
        let gate = Arc::new(Gate::new());
        gate.take_shared();
        gate.take_shared();
        let (up, up_seen) = channel();
        let waiter = {
            let gate = Arc::clone(&gate);
            std::thread::spawn(move || {
                gate.take_exclusive();
                let _free = Free(Arc::clone(&gate));
                up.send(()).unwrap();
                panic!("a test that panics holding the gate");
            })
        };
        std::thread::sleep(Duration::from_millis(100));
        assert!(up_seen.try_recv().is_err(), "the exclusive waits for both");
        gate.release(Held::Shared);
        std::thread::sleep(Duration::from_millis(50));
        assert!(up_seen.try_recv().is_err(), "and for the second");
        gate.release(Held::Shared);
        up_seen.recv().unwrap();
        assert!(waiter.join().is_err(), "the panic came through");
        gate.take_shared();
        gate.release(Held::Shared);
        gate.take_exclusive();
        gate.release(Held::Exclusive);
        let state = gate.state.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(
            state.shared == 0 && !state.exclusive,
            "nothing is left held"
        );
    }
}
