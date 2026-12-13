//! **An AI Mech in the charge or the unstick backs away as the original's
//! does** (both presets, `RULE` version 124, ADR 0246; the owner of sig2scn1
//! on checklist 4: "the kit fox seems to charge directly into the player's
//! mech"): a recovery.
//!
//! Arms 8 and 10 set the drive record's reverse byte `+0x30` at
//! initialisation (16-bit `0x10062FDF`, `0x100630BC`; 8-bit `0x10049544`,
//! `0x100495F6`) and their shared teardown clears it (`0x10063294`). The
//! class-1 control update `0x1003A449` hands the byte to the gait selector
//! every update (`0x10028BA5`), and once the walk cycle reaches its reverse
//! node the drive halves and negates the speed (`0x1003AFF2`; the 8-bit's
//! `0x1002AB49`) while the legs keep steering at the target: the Mech walks
//! backward from it at half speed, still facing it. This project kept the
//! byte on the manoeuvre ([`crate::manoeuvre::ManoeuvreState::reverse_direction`])
//! for the avoidance pass and the forced unstick and never set the AI's
//! reverse input, so the two arms drove forward flat out at their target.
//!
//! **The gait's delay is recovered from `RULE` 130** (ADR 0256; the owner on
//! checklist 5, D3: "Seems to be good, but we should recover that if we can
//! also"). The original's Mech keeps driving forward until its walk cycle
//! reaches the reverse node (a Kit Fox 66 to 364 ticks at full throttle, an
//! Atlas 141 to 505), and keeps reversing after the teardown until the
//! reverse loop exits. Under [`AiBackoff::Cycle`] each AI Mech steps its
//! chassis's cycle ([`crate::animation::GaitCycle`], on
//! [`crate::mech::MechState::gait_cycle`]) and the drive reverses on its
//! gait; an actor whose resource has no reverse node (a vehicle's or an
//! aircraft's) never reverses, as the original's does not. Under
//! [`AiBackoff::Reverse`] (`RULE` 124 as built, every recording made at 124
//! to 129, `MERCS_AI_BACKOFF=at-once`) the drive reverses on the update the
//! byte is set and stops on the update it is cleared, as the player's
//! reverse still does ([`crate::movement::classic_reverse_command`]).
//!
//! Arm 10's second attempt against world geometry sets no byte
//! ([`crate::manoeuvre::initialise`]), so it still drives forward, as both
//! builds' does. A charge or an unstick at a ground vehicle walks to the
//! place beside its path (`RULE` 116, [`crate::path_keep_off`]), a departure
//! above the recovery: it does not reverse there.
//!
//! Every recording made before 124 and `MERCS_AI_BACKOFF=forward` drive
//! forward ([`AiBackoff::Forward`], the runtime's default).

/// Whether an AI actor's drive reverses while its manoeuvre holds the reverse
/// byte (`RULE` version 124).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiBackoff {
    /// The reverse byte reaches no drive: every recording made before `RULE`
    /// version 124, and the runtime's default (harnesses, the soak).
    #[default]
    Forward,
    /// `RULE` 124 as built: the drive reverses on the update the byte is set
    /// and stops on the update it clears. Every recording made at 124 to 129
    /// and `MERCS_AI_BACKOFF=at-once`.
    Reverse,
    /// **The original's: the drive reverses once the Mech's walk cycle
    /// reaches its reverse node** (`RULE` version 130, ADR 0256), and keeps
    /// reversing after the byte clears until the reverse loop exits. Both
    /// columns.
    Cycle,
}

impl AiBackoff {
    /// Whether the drive's reverse input (the byte) is held this update, from
    /// the manoeuvre's reverse byte. Under [`Self::Cycle`] the drive reads
    /// the walk cycle's gait instead ([`Self::follows_cycle`]), which the
    /// byte asks for.
    #[must_use]
    pub fn reverses(self, reverse_direction: bool) -> bool {
        matches!(self, Self::Reverse | Self::Cycle) && reverse_direction
    }

    /// Whether the drive reverses on the walk cycle's gait
    /// ([`crate::mech::MechState::reverse_by_cycle`]): `RULE` 130.
    #[must_use]
    pub fn follows_cycle(self) -> bool {
        self == Self::Cycle
    }
}
