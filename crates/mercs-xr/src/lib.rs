//! VR through OpenXR: the session, its frame loop, and the controllers'
//! action sets.
//!
//! Stream V of [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md).
//! OpenXR only, with no Windows-only, SteamVR-only or vendor-SDK calls, so a
//! standalone build can take the same code later. The simulation never sees a
//! head pose; its effects viewer stays the untracked cockpit eye.

pub mod gpu_wait;
pub mod input;
pub mod session;
