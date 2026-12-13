//! **Who a death with no shot behind it is credited to**: a landing's, a
//! wreck's blast's, a collision's with the world (wave 5's D7 and D8) and
//! an ammunition explosion's (G12).
//!
//! **A landing** (D7; the owner's Q5 of stage 7: "The last to damage it,
//! else no one seems fair to me. We'll go with your recommendation.").
//!
//! **What both original builds do.** A hard landing's damage goes through
//! the dispatcher twice, location 8 and then 7, and **the attacker passed is
//! the local player's index, whoever landed**: 16-bit `0x100396F0` and
//! `0x1003970C` push `[0x100AEA48]`; 8-bit `0x10029C47` and `0x10029C59` push
//! `[0x1008B9D0]`, the same index (the dispatcher's invulnerability guard
//! compares the victim against it, 16-bit `0x10037BCE`, 8-bit `0x100288B2`).
//! **Neither build keeps a last attacker.** The dispatcher (16-bit
//! `0x10037B59`, 8-bit `0x10028890`) stores its attacker argument nowhere: it
//! only hands it on to the section's destruction (`0x100365B8`) and the
//! critical handler (`0x10036AA9`). The one lasting store is the death's,
//! `[obj+0x13C]` (16-bit `0x10035FA5`, 8-bit `0x100276C0`), written once from
//! whatever call killed. So in both builds a unit that dies of a fall, or
//! of a landing after a cage's climb or a walk-off, is the player's kill:
//! his tally, his salvage, his pilot's record.
//!
//! **This project followed it** (the owner's choice of 2026-10-02) until G8
//! replayed his spa2 flight and found the three Merc Mechs' landing deaths
//! credited to him, nothing of his having reached them. The owner's answer
//! is a correction, in both presets: [`LandingCredit::LastDamager`] credits
//! the last unit whose damage reached the Mech (`MechState::last_damaged_by`),
//! and nobody when none did. [`LandingCredit::Player`] is the original's
//! rule, under `MERCS_LANDING_CREDIT=player`, the control.
//!
//! **What the credit feeds**: the player's confirmed kills (his pilot's
//! record and the mission's result), a lancemate's kills, and whether a
//! hostile Mech is a salvage candidate (the local player's kill). Not the
//! pay: the career handoff's two kill counts take every enemy destroyed,
//! whoever killed it. Nothing in the simulation reads it, so a recording
//! replays the same with either rule; it is not stored in a career.
//!
//! **A wreck's blast and its pops** (wave 5's D8; the owner's Q4 of stage
//! 8: "yes, both presets"), a recovery. Both builds' burn (16-bit
//! `0x1003292E`, 8-bit `0x100247B0`), run on every update of a dead Mech
//! (and of a dead emplacement, whose class 3 arm calls the same burn),
//! spawns the death blast (effect 13) and every pop (effect 3, or the burst
//! of four `0x10B`) with **the wreck's killer**, `[obj+0x13C]`, as the
//! effect's owner (16-bit `0x10032980`, `0x10032A01`, `0x10032A34`; 8-bit
//! `0x100247CE`, `0x1002482B`, `0x10024847`), which the spawner writes to
//! the pool entry's `+0x28` (16-bit `0x100122FE`, 8-bit `0x1000C92C`) and the
//! effect update hands the sweep as the attacker (16-bit `0x10012995`, 8-bit
//! `0x1000CF35`). The death handler writes `[obj+0x13C]` once, from the
//! attacker of the call that killed (16-bit `0x10035FA5`, 8-bit
//! `0x100276C0`, behind the lifecycle guard); nothing else writes it in a
//! single-player game (the network replication handler, 16-bit
//! `0x100214A8`, 8-bit `0x1001766A`, does). So a Mech killed by a wreck's
//! blast is its killer's kill, its own `[obj+0x13C]` names that killer, and
//! its own blast carries the same owner: a chain credits the first killer
//! all the way. [`BlastCredit::Killer`]; this project's rule before,
//! [`BlastCredit::Wreck`] (the wreck's own handle, so nobody's tally), is the
//! control under `MERCS_BLAST_CREDIT=wreck`.
//!
//! **A collision with the world** (the owner's Q5 of stage 8: "yes, for
//! consistency with falls"), a correction. Both builds' world entry (16-bit
//! `0x100353AF`, 8-bit at `0x10026F1D`) calls the contact resolver with no
//! other actor (`push 0`, 16-bit `0x100354C1`, 8-bit `0x10026F1E`), and the
//! resolver then takes `-2`, nobody, as the attacker of every blow (16-bit
//! `0x100351B7`, 8-bit `0x10026CB4`), a wall's and a building's alike.
//! [`CollisionCredit::LastDamager`] credits such a death as a landing's, to
//! the last unit whose damage reached the Mech, else nobody;
//! [`CollisionCredit::Nobody`], both builds' rule, is the control under
//! `MERCS_COLLISION_CREDIT=nobody`. A collision with another actor still
//! credits that actor, as both builds do (16-bit `0x100351AF`, 8-bit
//! `0x10026CAF`).
//!
//! **An ammunition explosion's blast** (wave 5's G12; the owner's Q7 of
//! stage 9: "Yes."), a recovery. The critical handler (16-bit
//! `0x10036AA9`, 8-bit `0x10027D60`) takes the attacker as its first
//! argument, and its ammunition arm spawns effect 7 with **that attacker**
//! as the owner: 16-bit `0x10036FD4` pushes `[ebp+8]` before `push 7` and
//! the call to the spawner `0x10011E0B`; 8-bit `0x1002818F` reads
//! `[esp+0x40]`, six pushes over the body's frame (`sub esp, 0x14` and four
//! registers at `0x10027D60`), which is `[esp+0x28]` there, the first
//! argument, the same one the overflow's recursive call at `0x10028241`
//! hands on (`[esp+0x30]` with one push on the stack). So a neighbour the
//! blast's splash kills is the kill of whoever's blow set the bin off: the
//! shot's, a splash's or a collision's attacker, carried in through the
//! critical. The heat override's cook-off passes its own Mech as the
//! attacker in both builds (`0x10035A4B` pushes its own first argument);
//! this project's override band carries none, so a cook-off it sets off
//! keeps the Mech's own handle as the owner, as both builds have it.
//! [`AmmunitionCredit::Attacker`]; this project's rule before,
//! [`AmmunitionCredit::Victim`] (the exploding Mech's own handle, so nobody's
//! tally), is the control under `MERCS_AMMUNITION_CREDIT=victim`.
//!
//! None of them moves anything a recording replays: the credit feeds the
//! same three consumers a landing's does, and no rule of the simulation
//! reads it.

/// Who a landing's damage, and a death it causes, is credited to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LandingCredit {
    /// **Both original builds**: the local player, whoever landed.
    Player,
    /// **The owner's correction, both presets**: the last unit whose damage
    /// reached the Mech, else nobody.
    #[default]
    LastDamager,
}

impl LandingCredit {
    /// The attacker a landing passes under this rule, given the local
    /// player's shot source and the last unit whose damage reached the Mech.
    #[must_use]
    pub fn attacker(self, player: u32, last_damaged_by: Option<u32>) -> Option<u32> {
        match self {
            Self::Player => Some(player),
            Self::LastDamager => last_damaged_by,
        }
    }
}

/// Who a wreck's blast and its pops, and a death they cause, are credited
/// to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlastCredit {
    /// **This project before D8**: the wreck itself, its own world handle,
    /// which is nobody's tally.
    Wreck,
    /// **Both original builds, both presets**: whoever killed the wreck,
    /// its `[obj+0x13C]`, and nobody when nobody did.
    #[default]
    Killer,
}

impl BlastCredit {
    /// The owner a wreck's blast and pops carry under this rule, given who
    /// killed the wreck and the wreck's own world handle.
    #[must_use]
    pub fn owner(self, killer: Option<u32>, wreck: u32) -> Option<u32> {
        match self {
            Self::Wreck => Some(wreck),
            Self::Killer => killer,
        }
    }
}

/// Who a collision with the world (a wall, a building, the terrain's own
/// faces), and a death it causes, is credited to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CollisionCredit {
    /// **Both original builds**: nobody (`-2`).
    Nobody,
    /// **The owner's correction, both presets**: the last unit whose damage
    /// reached the Mech, else nobody, as a landing is credited.
    #[default]
    LastDamager,
}

impl CollisionCredit {
    /// The attacker a collision with the world passes under this rule,
    /// given the last unit whose damage reached the Mech.
    #[must_use]
    pub fn attacker(self, last_damaged_by: Option<u32>) -> Option<u32> {
        match self {
            Self::Nobody => None,
            Self::LastDamager => last_damaged_by,
        }
    }
}

/// Who an ammunition explosion's blast (effect 7), and a death it causes,
/// is credited to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AmmunitionCredit {
    /// **This project before G12**: the exploding Mech itself, its own
    /// handle, which is nobody's tally.
    Victim,
    /// **Both original builds, both presets**: whoever's blow set the bin
    /// off, the critical's attacker; the Mech itself where the critical
    /// carries none (the heat override's cook-off, its own in both builds).
    #[default]
    Attacker,
}

impl AmmunitionCredit {
    /// The owner effect 7 carries under this rule, given the critical's
    /// attacker and the exploding Mech's own handle.
    #[must_use]
    pub fn owner(self, attacker: Option<u32>, own: u32) -> u32 {
        match self {
            Self::Victim => own,
            Self::Attacker => attacker.unwrap_or(own),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ammunition_explosion_credits_the_blow_that_set_it_off() {
        assert_eq!(AmmunitionCredit::default(), AmmunitionCredit::Attacker);
        assert_eq!(AmmunitionCredit::Attacker.owner(Some(4), 9), 4);
        assert_eq!(AmmunitionCredit::Attacker.owner(None, 9), 9, "a cook-off");
        assert_eq!(AmmunitionCredit::Victim.owner(Some(4), 9), 9);
    }

    #[test]
    fn a_wreck_s_blast_credits_its_killer_and_a_wall_the_last_to_damage_it() {
        assert_eq!(BlastCredit::default(), BlastCredit::Killer);
        assert_eq!(BlastCredit::Killer.owner(Some(4), 9), Some(4));
        assert_eq!(BlastCredit::Killer.owner(None, 9), None);
        assert_eq!(BlastCredit::Wreck.owner(Some(4), 9), Some(9));
        assert_eq!(CollisionCredit::default(), CollisionCredit::LastDamager);
        assert_eq!(CollisionCredit::LastDamager.attacker(Some(3)), Some(3));
        assert_eq!(CollisionCredit::LastDamager.attacker(None), None);
        assert_eq!(CollisionCredit::Nobody.attacker(Some(3)), None);
    }

    #[test]
    fn a_landing_credits_the_last_to_damage_it_else_nobody() {
        let rule = LandingCredit::default();
        assert_eq!(rule, LandingCredit::LastDamager);
        assert_eq!(rule.attacker(7, Some(3)), Some(3));
        assert_eq!(rule.attacker(7, None), None);
        assert_eq!(LandingCredit::Player.attacker(7, None), Some(7));
        assert_eq!(LandingCredit::Player.attacker(7, Some(3)), Some(7));
    }
}
