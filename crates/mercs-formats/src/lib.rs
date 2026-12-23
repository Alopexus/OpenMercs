//! Bounds-checked readers for original MechWarrior 2: Mercenaries data.
//!
//! Format knowledge in this crate is intentionally conservative. Unknown
//! fields keep neutral names until evidence supports a stronger claim.

// A test may measure by the system's own functions; the crate may not (ADR 0317).
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod ai_rules;
pub mod anim;
pub mod bwd;
pub mod bwd_graph;
pub mod bwd_scene;
pub mod camo;
pub mod campaign;
pub mod cel;
pub mod database;
pub mod face_task;
pub mod font;
pub mod formation;
pub mod hud_layout;
pub mod image_registry;
pub mod mek;
pub mod mgeo;
pub mod mtbl;
pub mod mwm;
pub mod palette;
pub mod path_task;
pub mod pe;
pub mod personnel;
pub mod poly;
pub mod prj;
pub mod prj_directory;
pub mod proofread;
pub mod save;
pub mod skygnd;
pub mod snds;
pub mod sound_task;
pub mod spin_task;
pub mod sprite;
pub mod star;
pub mod starmates;
pub mod tabl;
