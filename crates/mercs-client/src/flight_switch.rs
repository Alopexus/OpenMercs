//! **A switch a flight sets as its mission is built and reads while it
//! flies** (wave 3, H2): the pinned ruleset of a replay, the Enhanced HUD,
//! the career's Mech models and its world fan.
//!
//! The client flies one flight at a time, on the window's thread, and each
//! of these is the process's: set by `build_mission` (or the shell) and read
//! by the frames that follow. **Under `cargo test` many flights are built at
//! once**, one a test thread, and a process-wide switch let one test's
//! flight read another's: V3's eye test failed once in a mixed batch beside
//! the standard run's replays, which pin their recordings' rulesets, and
//! the HUD's switch is set by every mission built. So in a test build each
//! switch is its thread's: a test sees only what it set, or what the
//! mission it built set, and never another test's. Nothing changes in the
//! client itself.
//!
//! A switch is declared with [`flight_switch!`]; a test that needs a
//! process-wide value it cannot keep on its thread takes
//! [`crate::test_switches`]' lock instead.

#[cfg(test)]
use std::cell::Cell;
#[cfg(not(test))]
use std::sync::Mutex;
#[cfg(test)]
use std::thread::LocalKey;

/// One flight's switch: the process's in the client, the thread's under
/// test. See the module's account.
pub struct FlightSwitch<T: Copy + 'static> {
    #[cfg(not(test))]
    value: Mutex<T>,
    #[cfg(test)]
    value: &'static LocalKey<Cell<T>>,
}

impl<T: Copy + 'static> FlightSwitch<T> {
    #[cfg(not(test))]
    #[doc(hidden)]
    pub const fn new(initial: T) -> Self {
        Self {
            value: Mutex::new(initial),
        }
    }

    #[cfg(test)]
    #[doc(hidden)]
    pub const fn new(value: &'static LocalKey<Cell<T>>) -> Self {
        Self { value }
    }

    /// The switch's value.
    #[cfg(not(test))]
    pub fn get(&self) -> T {
        *self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Set the switch.
    #[cfg(not(test))]
    pub fn set(&self, value: T) {
        *self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = value;
    }

    /// The switch's value on this thread.
    #[cfg(test)]
    pub fn get(&self) -> T {
        self.value.with(Cell::get)
    }

    /// Set the switch on this thread.
    #[cfg(test)]
    pub fn set(&self, value: T) {
        self.value.with(|cell| cell.set(value));
    }
}

/// **Declare a flight's switch**: `flight_switch!(static NAME: Type =
/// initial;)`, a [`FlightSwitch`] that is the process's in the client and
/// each test thread's own under test.
macro_rules! flight_switch {
    ($(#[$meta:meta])* $vis:vis static $name:ident: $ty:ty = $initial:expr;) => {
        $(#[$meta])*
        #[cfg(not(test))]
        $vis static $name: $crate::flight_switch::FlightSwitch<$ty> =
            $crate::flight_switch::FlightSwitch::new($initial);
        $(#[$meta])*
        #[cfg(test)]
        $vis static $name: $crate::flight_switch::FlightSwitch<$ty> = {
            ::std::thread_local! {
                static VALUE: ::std::cell::Cell<$ty> = const { ::std::cell::Cell::new($initial) };
            }
            $crate::flight_switch::FlightSwitch::new(&VALUE)
        };
    };
}
pub(crate) use flight_switch;

#[cfg(test)]
mod tests {
    flight_switch! {
        static PROBE: u32 = 7;
    }

    /// **A test's switch is its own**: another thread setting it changes
    /// nothing here, and starts from the initial value itself.
    #[test]
    fn each_test_thread_keeps_its_own_switch() {
        assert_eq!(PROBE.get(), 7);
        PROBE.set(11);
        let other = std::thread::spawn(|| {
            let seen = PROBE.get();
            PROBE.set(99);
            seen
        })
        .join()
        .unwrap();
        assert_eq!(other, 7, "a new thread starts from the initial value");
        assert_eq!(PROBE.get(), 11, "another thread's set is not seen here");
    }
}
