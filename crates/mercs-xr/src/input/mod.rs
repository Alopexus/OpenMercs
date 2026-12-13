//! **The VR controllers as a gamepad** (V6 and V6b of
//! [the plan](../../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md)).
//!
//! The client has one gamepad reader, `pad.rs`, which fills a `PadState`;
//! everything after it (the bindings, the menus, the Command Computer)
//! reads only that. So the controllers are read through one OpenXR action
//! set whose actions are a pad's controls (and the few a VR controller has
//! besides), and their state is turned into a pad's: the controllers inherit
//! every binding and every menu, and nothing here decides what a button does
//! in the game.
//!
//! - [`actions`]: the action set, as data;
//! - [`profiles`]: each controller's suggested bindings, with the source of
//!   every path, and its [`Family`];
//! - [`scheme`]: how a family's controls press the pad's buttons, View and
//!   the D-pad composed where a controller has none, as data behind the
//!   lever [`SCHEME_ENV`];
//! - [`mapping`]: one frame's action state and the pad state it becomes;
//! - [`stub`]: the reader the session implements
//!   (`session::controllers::SessionReader`), and a scripted stand-in for
//!   it, so all of this is tested without a headset.
//!
//! `docs/vr-controllers.md` is the owner's guide to the schemes.

pub mod actions;
pub mod mapping;
pub mod profiles;
#[cfg(test)]
mod registry;
pub mod scheme;
pub mod stub;

pub use actions::{ACTION_COUNT, ACTION_SET, Action, ActionKind, ActionSet};
pub use mapping::{
    ActionSnapshot, ActionValue, GAMEPAD_BUTTON_COUNT, GamepadButton, GamepadState, KindMismatch,
    to_gamepad,
};
pub use profiles::{EXTENSIONS, Family, Gap, PROFILES, Profile, Requirement, Slot, profile};
pub use scheme::{CHORD_ENV, Mapper, SCHEME_ENV, Scheme, Settings};
pub use stub::{ActionReader, ScriptedReader};
