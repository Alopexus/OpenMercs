//! **A section a loadout authors empty stands until something strikes it**
//! (wave 5, A7; the owner's Q24 of stage 2b: "the sig2 turrets are not
//! supposed to blow up on the frst tick, they remain until the player fires
//! upon them").
//!
//! sig2scn1's two Clan turrets (`TURRETB` flying `TUR00MLA`, the only two of
//! the corpus's 572 spawns whose `MEK` authors an empty section) carry no
//! armour, rear armour or structure in both side torsos and both legs. This
//! project's catch-all settle (`MissionRuntime::settle_every_mech`) runs the
//! section handler for every section at or below zero structure whose mark
//! is clear, so on the first tick it took both empty legs, the second leg
//! took the centre torso, and the turrets were wrecks before the player saw
//! them.
//!
//! **Neither original build has that sweep.** Read in both
//! (`docs/behavior/damage-resolution.md`, *Sections a loadout authors
//! empty*), the section handler (16-bit `0x100365D3` through its wrapper
//! `0x100365B8`; 8-bit `0x10027AB0` through `0x10027A90`) is entered only
//!
//! - from the damage dispatcher, when a hit's breach leaves the struck
//!   section's structure at or below zero (`0x10037E6D`; `0x10028A36`);
//! - from a breach critical's draw of 12 (`0x10037EE3`; `0x10028B3B`);
//! - from an ammunition explosion (`0x10037052`; `0x100281D8`);
//! - from the shared family's start-of-mission method (`0x100380D0` at
//!   `0x10038750`; `0x10028C20` at `0x10029048`), which sweeps **the
//!   player's side alone** (`0x1003855C`; `0x10028EF8`) and which class 3's
//!   own construction (`0x100587E0`; `0x100422A0`) does not run;
//! - and from a network packet and two cheat keys, none of them in a
//!   single-player game.
//!
//! So an opposing emplacement's empty section is not lost until a shot or a
//! splash lands on it: a hit on an empty leg breaches nothing and leaves the
//! structure below zero, and the handler takes the leg then; the area
//! effect strikes all eight locations (`0x10012B59`), so a splash takes the
//! empty legs and side torsos in one blow and the second leg the centre
//! torso with it.
//!
//! **Built as a recovery in both presets**, RULE version 27 (placeholder):
//! [`EmptySections::Standing`]. A recording or career from before it keeps
//! [`EmptySections::Lost`], today's turrets, so every committed flight
//! replays as it was flown.

/// What becomes of a section its loadout authors empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmptySections {
    /// The original's, in both presets: it stands until a damage path takes
    /// its structure below zero, or the handler reaches it by a cascade.
    #[default]
    Standing,
    /// This project's before RULE version 27: the catch-all settle takes it
    /// on the first tick, as if a shot had.
    Lost,
}

/// Whether a section's undamaged figures are empty: no armour, no rear
/// armour and no structure, as `TUR00MLA` authors four of its eight.
#[must_use]
pub fn authored_empty(front_armor: f32, rear_armor: f32, internal: f32) -> bool {
    front_armor == 0.0 && rear_armor == 0.0 && internal <= 0.0
}

/// **Whether an empty section still stands**, and whether it is still
/// unstruck after this look: `unstruck` is the section's mark that nothing
/// has reached it since the spawn, `internal` its structure now.
///
/// Any damage to an empty section breaches its armour of nothing and adds
/// the whole of it to the structure, so the structure goes **below** zero
/// (`docs/behavior/damage-resolution.md`, *Armor and internal arithmetic*);
/// a section still at exactly zero has not been struck. Under
/// [`EmptySections::Lost`] nothing stands.
#[must_use]
pub fn stands(rule: EmptySections, unstruck: bool, internal: f32) -> (bool, bool) {
    if rule == EmptySections::Lost || !unstruck {
        return (false, unstruck);
    }
    if internal < 0.0 {
        return (false, false);
    }
    (true, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_section_is_one_with_nothing_in_it() {
        assert!(authored_empty(0.0, 0.0, 0.0));
        assert!(!authored_empty(15.0, 0.0, 0.0), "armour over no structure");
        assert!(!authored_empty(0.0, 3.0, 0.0), "rear armour");
        assert!(!authored_empty(0.0, 0.0, 8.0), "structure");
    }

    /// An unstruck empty section stands; a strike (structure below zero)
    /// ends that for good; the old rule never lets one stand.
    #[test]
    fn an_empty_section_stands_until_struck() {
        use EmptySections::{Lost, Standing};
        assert_eq!(stands(Standing, true, 0.0), (true, true));
        assert_eq!(stands(Standing, true, -12.5), (false, false), "struck");
        assert_eq!(stands(Standing, false, 0.0), (false, false), "once struck");
        assert_eq!(stands(Lost, true, 0.0), (false, true));
        assert_eq!(EmptySections::default(), Standing);
    }
}
