//! **A burning wreck's pops, drawn where its parts are** (ADR 0254; the
//! owner: "after a Mech dies and falls, the explosions keep popping in the
//! air where its body was"; the picture only).
//!
//! The simulation places each pop of a burning wreck at the wreck's position
//! (the classic origin: about the hips, 440 to 890 units over the soles)
//! jittered in `x` and `z`. A wreck that falls or lies down is still burning
//! there ten seconds later, so the pops hang at hip height over a body that
//! is no longer there. **Nothing of that moves**: the burn's position, its
//! damage, its cards and its pool stay where they are. Only where the
//! client draws a pop changes, from the pop's own spawn point to:
//!
//! - **a part**, while the wreck's thrown parts still fly: one of those
//!   within [`PART_REACH`] of the wreck (in three axes), chosen by the pop's identity (the
//!   step and the wreck: [`key`], an integer mix, the same on every machine
//!   and every replay);
//! - **the ground under the wreck** once none flies, at the simulation's own
//!   jitter in `x` and `z`.
//!
//! A pop is a small explosion (effect 3) and the burst of four on top of it
//! ([`super::BURST_INDEX`]): both are moved, by the same key, so the flare
//! and its pieces agree.
//!
//! `MERCS_WRECK_POPS=fixed` (or `original`) draws them where the simulation
//! put them, as before. Classic keeps the cards (its debris is off), so its
//! picture is not changed by this.

use mercs_sim::effects::{Effect, ThrownPart, Wreck};
use mercs_sim::mission_runtime::MissionRuntime;

/// The lever's name.
pub const LEVER: &str = "MERCS_WRECK_POPS";

/// How far over the ground (simulation units) a pop that lands is drawn,
/// so its flare does not sit in the surface.
pub const LIFT: f64 = 20.0;

/// How far from the wreck (simulation units, in all three axes: 30 m) a
/// flying part may be to carry one of its pops. Measured on a recorded
/// flight's deaths (ADR 0254): a Mech's parts fly 50 m and more away and
/// 80 m up, and the last to land would take every late pop of the burn far
/// from the damage; past this reach a part carries none, so a pop is never
/// drawn more than this from the burn's own place, its jitter aside, while
/// parts fly (on the ground it is as far as the hips are high).
pub const PART_REACH: f32 = 3_000.0;

/// How far from a step's impact (simulation units) a card is that impact's,
/// not a wreck's pop: a burst's cards stand about the impact.
const IMPACT_REACH: f32 = 200.0;

/// Whether the pops are drawn at the parts and the ground: unless the lever
/// says `fixed` or `original`.
#[must_use]
pub fn chosen() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| {
        let v = v.trim();
        v.eq_ignore_ascii_case("fixed") || v.eq_ignore_ascii_case("original")
    })
}

/// The identity of a pop: a 32-bit integer mix of the step and the wreck's
/// handle, so every card of one pop agrees and every machine and replay
/// picks the same part (never a float function: memory
/// `shader-hash-integer`).
#[must_use]
#[allow(clippy::cast_sign_loss)]
pub fn key(tick: i32, wreck: Option<u32>) -> u32 {
    let mut h = (tick as u32) ^ wreck.unwrap_or(0).wrapping_mul(0x9E37_79B9);
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

fn across(a: mercs_sim::movement::Vector3, b: mercs_sim::movement::Vector3) -> f32 {
    (a.x - b.x).hypot(a.z - b.z)
}

/// **The burning wreck a new card is a pop of**: the effect is a small
/// explosion (index 3) or a burst card, stands within `reach` of a wreck
/// still burning, and no impact of this step is its own (a missile's card
/// stands at the impact; a burst's about it).
#[must_use]
pub fn wreck_of<'a>(runtime: &'a MissionRuntime, effect: &Effect, reach: f32) -> Option<&'a Wreck> {
    if effect.index != 3 && effect.index != super::BURST_INDEX {
        return None;
    }
    let p = effect.position;
    let struck = runtime.step_impacts.iter().any(|impact| {
        let at = impact.position;
        let near = (at.x - p.x).hypot(at.z - p.z).hypot(at.y - p.y);
        near < if effect.index == 3 { 1.0 } else { IMPACT_REACH }
    });
    if struck {
        return None;
    }
    runtime
        .effects
        .wrecks()
        .iter()
        .filter(|wreck| wreck.remaining_ticks > 0 && across(wreck.position, p) < reach)
        .min_by(|a, b| across(a.position, p).total_cmp(&across(b.position, p)))
}

/// **The thrown parts of a wreck that still fly**: those within
/// [`PART_REACH`] of it, in the pool's order.
pub fn flying<'a>(
    runtime: &'a MissionRuntime,
    wreck: &Wreck,
) -> impl Iterator<Item = &'a ThrownPart> {
    let at = wreck.position;
    runtime.effects.parts().iter().filter(move |part| {
        let p = part.position;
        part.mover.is_some() && across(p, at).hypot(p.y - at.y) < PART_REACH
    })
}

/// **Where a wreck's pop is drawn**: `[x, y, z]`, and whether that is a
/// part's place (`true`) or the ground's (`false`); `None` if the card is
/// no wreck's pop. `ground(x, z, y)` is the surface under a point.
pub fn place(
    runtime: &MissionRuntime,
    effect: &Effect,
    reach: f32,
    ground: impl Fn(f32, f32, f32) -> f32,
) -> Option<([f64; 3], bool)> {
    let wreck = wreck_of(runtime, effect, reach)?;
    let parts: Vec<&ThrownPart> = flying(runtime, wreck).collect();
    if !parts.is_empty() {
        let pick = key(runtime.tick, wreck.of) as usize % parts.len();
        let p = parts[pick].position;
        return Some(([f64::from(p.x), f64::from(p.y), f64::from(p.z)], true));
    }
    let p = effect.position;
    let under = ground(p.x, p.z, p.y + 200.0);
    Some((
        [f64::from(p.x), f64::from(under) + LIFT, f64::from(p.z)],
        false,
    ))
}
