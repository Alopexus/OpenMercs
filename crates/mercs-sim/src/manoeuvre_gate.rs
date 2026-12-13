//! **Which actors the manoeuvre selection's jump gate asks about** (wave 5's
//! G11; the owner's Q10 of stage 8, spa2's last two fighters circling the
//! station's engines in their unstick for about a minute and dying "credited
//! to another actor").
//!
//! **What both builds do.** The selector (16-bit `0x10062AA8`, 8-bit
//! `0x10049160`) takes a request first (`+0x1C8`, 16-bit `0x10062AE4`,
//! 8-bit `0x10049182`), for every class. Then it tests the actor's raw class
//! (`[actor+0]`) against `1`, **once, for two blocks** (16-bit `0x10062B46`
//! `cmp dword ptr [ecx], 1; jne 0x10062C12`, 8-bit `0x10049193`
//! `cmp dword ptr [esi], 1; jne 0x100491F3`): the forced unstick
//! (`0x10065453`, 8-bit `0x1004AF90`) and the jump gate behind it, whose
//! first answer is **manoeuvre 0 when the saved enemy is not an actor**
//! (`+0x17A & 0x200`, 16-bit `0x10062B6A`-`0x10062B86`, 8-bit
//! `0x100491A9`-`0x1004935A`). Anything not a Mech jumps past both to the
//! table draw (16-bit `0x10062C12`, 8-bit `0x100491F3`), so an aircraft
//! (classes 2 and 8) draws from its own table, `2, 3` and then `7, 13`
//! ([`crate::manoeuvre::table_for`]), whatever it attacks.
//!
//! **This project asked the jump gate of every class**
//! (`MissionRuntime::run_combat_manoeuvre`; the forced unstick already
//! carried the class test, `unstick_forced`). So an aircraft whose target
//! is a static object took manoeuvre 0, which no aircraft table lists, and
//! arm 0's request (`ARM0_REQUEST_DISTANCE`, inside 4,500 units) sent it
//! into the unstick, 10, and back to 0 again when that ended: spa2's two
//! fighters (`SPA2ENS4`, class 2), sent by their group's record 1 at
//! `SPA2ARE1` #16 on the station's deck, circled it 13,000 units over it in
//! the unstick from tick 35,394, ran into each other on every pass (0.5 to
//! 0.7 a contact, each blow credited to the other), and died of it at
//! 44,500 and 44,796 with the player at his spawn; the second death
//! completed group 0's record 7 (`spa2ens4` destroyed), whose control record
//! 10 sets record 1, "Defend Command Center", succeeded, and the mission was
//! won (`spa2_fighters`, the archive test).
//!
//! **A recovery in both presets** (`RULE` version 49, a placeholder):
//! [`ManoeuvreGate::Mechs`], the jump gate asked of a Mech (raw class `1`)
//! alone, as both builds ask it. [`ManoeuvreGate::Every`] asks it of every
//! class: this project before version 49, every recording made before it,
//! and `MERCS_MANOEUVRE_GATE=every`.

/// **Which actors the jump gate, and its manoeuvre 0 for a target that is
/// not an actor, is asked about.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ManoeuvreGate {
    /// Every class: this project before `RULE` version 49.
    Every,
    /// A Mech alone (raw class `1`), as both builds' selector tests it.
    #[default]
    Mechs,
}

impl ManoeuvreGate {
    /// Whether an actor of this raw class is asked the jump gate before the
    /// table draw.
    #[must_use]
    pub fn asks(self, actor_class: i32) -> bool {
        match self {
            Self::Every => true,
            Self::Mechs => actor_class == 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gate_asks_a_mech_alone_unless_every_class() {
        let recovered = ManoeuvreGate::default();
        assert_eq!(recovered, ManoeuvreGate::Mechs);
        assert!(recovered.asks(1), "a Mech");
        for class in [0, 2, 3, 4, 5, 6, 7, 8] {
            assert!(!recovered.asks(class), "class {class} draws from its table");
            assert!(
                ManoeuvreGate::Every.asks(class),
                "before, class {class} too"
            );
        }
    }
}
