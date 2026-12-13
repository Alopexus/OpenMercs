//! **An AI pilot whose record has a mode fires through the group trigger**
//! (both presets, `RULE` version 119, ADR 0241; the owner's checklist 3 of
//! tra3scn1: Dead-Eye "never fires his medium lasers"): a recovery.
//!
//! # What the original does
//!
//! Both of the original's aim routines (`0x100053AF`, the leading one, and
//! `0x10005633`) test the pilot record's mode, copied to the actor's
//! `+0x192`, and on a shot write control byte **`+0x27`** where it is set
//! (`0x10005540`, `0x100057BE`) and `+0x25` where it is not (`0x1000554C`,
//! `0x100057CA`). The attack handler zeroes both bytes every update before
//! the aim routine runs (`0x10009D40`). The 8-bit build agrees (`0x10003258`).
//!
//! In the weapon update (`0x1006BC57`), `+0x27` is the current group's
//! trigger (`0x1006BD79`): with the fire latch (`mech+0xE40` bit 0) clear it
//! sets the latch and calls **`0x1006D4F2`**, which
//!
//! ```text
//! saved = cursor
//! 0x1006CC81(mech, 0)                  ; advance within the cursor's group
//! first = cursor
//! loop:
//!     if slot[cursor]+0x08 == 1:       ; ready
//!         open its cycle               ; state 2, the class's count, the lock's latch
//!     0x1006CC81(mech, 0)
//!     until cursor == first
//! cursor = saved
//! ```
//!
//! so every ready weapon of the cursor's group opens its cycle on that
//! update, and the cursor is put back where it stood. No heat, range or
//! ammunition test: the mode routine's marking of group 1 (`0x10005A23`,
//! [`crate::mission_runtime::MissionRuntime`]'s `alpha_strike_weapons`) is
//! what budgeted them. The 8-bit build's `0x10061570` is the same loop.
//!
//! **The latch clears on an update with no command held**, the no-command
//! branch at `0x1006C021`, which also advances the cursor one step within
//! its group (`0x1006CC81(mech, 0)`). For an AI pilot that is every update
//! its attack handler did not shoot on, since `0x10009D40` zeroed the bytes:
//! **a press is a fire tick after a tick without one**, and fire held on
//! consecutive ticks (a decision draw of zero twice running) sweeps once.
//! The advance on release is not reproduced: the mode routine reseats the
//! cursor in group 1 on every decision, and the sweep visits the whole group
//! from whichever member the cursor stands on, so where in the group the
//! cursor sits is not observable in what fires.
//!
//! Every recording made before 119 and `MERCS_AI_GROUP_FIRE=cursor` fire the
//! cursor's slot only ([`AiGroupFire::Cursor`], the runtime's default).

use crate::weapons::{SlotPhase, WeaponSlot};

/// Whether an AI pilot whose record has a mode fires through the group
/// trigger (`RULE` version 119).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiGroupFire {
    /// Every AI pilot fires the cursor's slot only: every recording made
    /// before `RULE` version 119, and the runtime's default (harnesses, the
    /// soak).
    #[default]
    Cursor,
    /// A pilot whose record has a mode fires every ready weapon of the
    /// cursor's group, as `0x1006D4F2` does. Both columns.
    Group,
}

/// **The slots `0x1006D4F2` stands on, in its order**: the advance from the
/// cursor, then each advance after it, until the cursor is back where the
/// first advance landed. `advance` is `0x1006CC81(mech, 0)` from a slot
/// (`MechState::advance_from` within the cursor's group): `None` where the
/// group holds nothing else, and the cursor then stays where it is.
///
/// So a group of one is its one slot, the cursor's, whatever it is; and a
/// group of several is every member the advance accepts (a weapon, in the
/// group, not destroyed, selectable), the cursor's among them when it is
/// one, starting with the one after the cursor.
#[must_use]
pub fn visited(
    cursor: usize,
    count: usize,
    advance: impl Fn(usize) -> Option<usize>,
) -> Vec<usize> {
    let first = advance(cursor).unwrap_or(cursor);
    let mut at = first;
    let mut out = Vec::new();
    // The original's loop ends when the advance comes back to `first`, which
    // a cyclic walk over a fixed set always does; `count` only bounds it.
    for _ in 0..count.max(1) {
        out.push(at);
        at = advance(at).unwrap_or(at);
        if at == first {
            break;
        }
    }
    out
}

/// **`0x1006D4F2`'s sweep**: open the cycle of every slot of `visited` that is
/// ready (`slot+0x08 == 1`; a destroyed slot carries `-1` there and a parked
/// anti-missile system `4`), the same opening the cursor's trigger and the
/// alpha strike make. Returns how many it opened.
pub fn sweep(
    slots: &mut [WeaponSlot],
    visited: &[usize],
    missile_lock: Option<u32>,
    aim_point: Option<crate::movement::Vector3>,
) -> usize {
    let mut opened = 0;
    for &index in visited {
        let Some(slot) = slots.get_mut(index) else {
            continue;
        };
        if slot.phase != SlotPhase::Ready || slot.destroyed || slot.parked {
            continue;
        }
        crate::weapons::open_cycle(slot, missile_lock, aim_point);
        opened += 1;
    }
    opened
}
