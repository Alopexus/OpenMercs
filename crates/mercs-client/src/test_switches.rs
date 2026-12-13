//! **The process-wide state a test sets, serialised** (wave 3, H2).
//!
//! Tests run on threads of one process. A test that changes something every
//! thread reads (an environment variable, a static) can change another
//! test's run: V3's eye test failed once in a mixed batch that way. The
//! census, and what keeps each one to its own test:
//!
//! - **A flight's switches**, set as a mission is built: the pinned ruleset
//!   (`campaign::pin_ruleset`, a replay's and a relief probe's), the Enhanced
//!   HUD (`enhanced_hud::set_enabled`), the career's Mech models
//!   (`remake::set_career_models`) and world fan
//!   (`resident_world::set_career_fan`). Each is a
//!   [`crate::flight_switch::FlightSwitch`]: the thread's own under test.
//! - **The world's materials** (`hardware::world_materials`): T4's registry
//!   and arrivals keep a test's on its thread already (`with_registry`,
//!   `with_arrivals`).
//! - **The interactive start's settings** (`graphics_settings::activate`,
//!   `change`, `hardware::set_machine_defaults`): only the Graphics row's
//!   test sets them, in a child process of its own.
//! - **The environment**: every test that sets a variable holds
//!   [`Environment`], which serialises them and puts each variable back.
//!   Readers are not serialised, so a test sets a variable only when nothing
//!   else lets it reach the code it tests, and only one other tests never
//!   read: the run log's and the shell bed's levers are handed in instead
//!   (`RunLog::open_at`, `shell_sound`'s override), and the remade Mechs'
//!   test pins its ruleset rather than set `MERCS_MECHS`. Two gated reviews
//!   (`world_assets_review`) set `MERCS_INSPECT` and the profile's levers
//!   through it, and run alone.
//!
//! [`no_test_sets_the_environment_unguarded`] holds the line: a new
//! `set_var` or `remove_var` anywhere in the client's sources but here fails
//! it.

use std::ffi::{OsStr, OsString};
use std::sync::{Mutex, MutexGuard};

static ENVIRONMENT: Mutex<()> = Mutex::new(());

/// **The environment, held by one test at a time**: each variable set
/// through it is put back as it was when it is dropped, then the next test
/// waiting for it runs.
pub struct Environment {
    before: Vec<(String, Option<OsString>)>,
    _held: MutexGuard<'static, ()>,
}

impl Environment {
    /// Wait for the environment, and hold it.
    pub fn hold() -> Self {
        Self {
            before: Vec::new(),
            _held: ENVIRONMENT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        }
    }

    fn keep(&mut self, name: &str) {
        if !self.before.iter().any(|(kept, _)| kept == name) {
            self.before.push((name.to_owned(), std::env::var_os(name)));
        }
    }

    /// Set `name` to `value` until this is dropped.
    pub fn set(&mut self, name: &str, value: impl AsRef<OsStr>) {
        self.keep(name);
        // SAFETY: every test that writes the environment holds this lock.
        unsafe { std::env::set_var(name, value) };
    }

    /// Remove `name` until this is dropped.
    pub fn remove(&mut self, name: &str) {
        self.keep(name);
        // SAFETY: as for `set`.
        unsafe { std::env::remove_var(name) };
    }
}

impl Drop for Environment {
    fn drop(&mut self) {
        for (name, value) in self.before.drain(..).rev() {
            // SAFETY: the lock is still held; it is released after this.
            unsafe {
                match value {
                    Some(value) => std::env::set_var(&name, value),
                    None => std::env::remove_var(&name),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_is_put_back_as_it_was() {
        const NAME: &str = "MERCS_TEST_SWITCHES_PROBE";
        {
            let mut held = Environment::hold();
            held.set(NAME, "first");
            assert_eq!(std::env::var(NAME).as_deref(), Ok("first"));
            held.set(NAME, "second");
            held.remove(NAME);
            assert!(std::env::var_os(NAME).is_none());
            held.set(NAME, "third");
        }
        assert!(
            std::env::var_os(NAME).is_none(),
            "unset before, unset after"
        );
    }

    /// **No test sets the environment but through [`Environment`]**: a
    /// `set_var` or `remove_var` in the client's sources outside this file
    /// fails here. One file is let off: `android.rs`, Android's start, sets
    /// the game's own variables (the archive's path and the like) before the
    /// client starts a thread; it is built for Android alone and is no test.
    #[test]
    fn no_test_sets_the_environment_unguarded() {
        const STARTUP: [&str; 1] = ["android.rs"];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        let mut pending = vec![root.clone()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir).expect("the sources list") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs")
                    || path.ends_with("test_switches.rs")
                    || STARTUP.iter().any(|name| {
                        path.strip_prefix(&root)
                            .is_ok_and(|p| p == std::path::Path::new(name))
                    })
                {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("a source reads");
                for (at, line) in text.lines().enumerate() {
                    if line.contains("env::set_var(") || line.contains("env::remove_var(") {
                        found.push(format!(
                            "{}:{}",
                            path.strip_prefix(&root).unwrap_or(&path).display(),
                            at + 1
                        ));
                    }
                }
            }
        }
        assert!(
            found.is_empty(),
            "the environment set outside `test_switches::Environment`: {found:?}"
        );
    }
}
