//! **The game's report form** (ADR 0195's amendments): the form the launcher
//! also has (`mercs_master::report::form`), held open over the Options page.
//! `menu_pages::report_form` draws it.

use std::path::Path;
use std::sync::Mutex;

use mercs_master::report::form;
pub use mercs_master::report::form::{Form, Stage};
use mercs_master::report::names::Names;

/// The scene a report from the menus names.
const MENU_SCENE: &str = "title";

/// The relay this start sends to, if any.
#[must_use]
pub fn relay() -> Option<String> {
    form::relay(
        crate::campaign::data_dir()
            .map(|dir| dir.join("Mercs"))
            .as_deref(),
    )
}

#[cfg(not(test))]
static FORM: Mutex<Option<Form>> = Mutex::new(None);
// A test's form is its own thread's, as the line under the button is
// (`super::MENU_NOTICE`): a test that opens the Options page puts it away.
#[cfg(test)]
thread_local! {
    static FORM: Mutex<Option<Form>> = const { Mutex::new(None) };
}

fn held<R>(with: impl FnOnce(&mut Option<Form>) -> R) -> Option<R> {
    #[cfg(not(test))]
    {
        FORM.lock().ok().map(|mut form| with(&mut form))
    }
    #[cfg(test)]
    {
        FORM.with(|form| form.lock().ok().map(|mut form| with(&mut form)))
    }
}

/// **The form opened** over the zip just made, for the relay at `relay`.
pub fn open(zip: &Path, relay: String) {
    held(|form| {
        *form = Some(Form::new(zip, relay, MENU_SCENE, Names::of_this_machine()));
    });
}

/// Whether a form is open.
#[must_use]
pub fn is_open() -> bool {
    held(|form| form.is_some()).unwrap_or(false)
}

/// The form, for a moment, when one is open.
pub fn with<R>(f: impl FnOnce(&mut Form) -> R) -> Option<R> {
    held(|form| form.as_mut().map(f)).flatten()
}

/// The form put away (CANCEL, or DONE after a send).
pub fn close() {
    held(|form| *form = None);
}
