//! **A player's Mechlab edits on the wire** (ADR 0222 §5): the career's
//! [`LabEdit`] as the lobby's [`WireEdit`], and back. A wire edit that names
//! no edit, or a negative index, is refused whole.

use mercs_campaign::coop::LabEdit;
use mercs_campaign::lab::ArmourSide;
use mercs_net::coop::WireEdit;

#[must_use]
pub fn to_wire(edit: LabEdit) -> WireEdit {
    let w = |kind: u8, a: i32, b: i32, c: i32| WireEdit { kind, a, b, c };
    let i = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    match edit {
        LabEdit::ArmourAllowance { delta } => w(0, delta, 0, 0),
        LabEdit::Armour {
            section,
            side,
            delta,
        } => w(
            1,
            i(section),
            match side {
                ArmourSide::Front => 0,
                ArmourSide::Rear => 1,
            },
            delta,
        ),
        LabEdit::Movement { movement } => w(2, movement, 0, 0),
        LabEdit::Remove { section, slot } => w(3, i(section), i(slot), 0),
        LabEdit::Place {
            inventory_index,
            section,
        } => w(4, i(inventory_index), i(section), 0),
        LabEdit::AssignRefit { section } => w(5, i(section), 0, 0),
        LabEdit::AlternateEngine { alternate } => w(6, i32::from(alternate), 0, 0),
        LabEdit::WeaponGroup { weapon, group } => w(7, i(weapon), i(group), 0),
        LabEdit::GroupFire { group, group_fire } => w(8, i(group), i32::from(group_fire), 0),
        // A weapon's groups (item 29, `RULE` 142).
        LabEdit::WeaponGroups { weapon, set } => w(9, i(weapon), i32::from(set), 0),
        // A design's heat sinks set to double or single (ADR 0285).
        LabEdit::HeatSinks { double } => w(10, i32::from(double), 0, 0),
        // A design's armour and structure switches (ADR 0286).
        LabEdit::FerroFibrous { on } => w(11, i32::from(on), 0, 0),
        LabEdit::EndoSteel { on } => w(12, i32::from(on), 0, 0),
    }
}

/// The career's edit a wire edit names; `None` for an unknown kind, a
/// negative index or a side that is neither.
#[must_use]
pub fn from_wire(edit: WireEdit) -> Option<LabEdit> {
    let index = |n: i32| usize::try_from(n).ok();
    // A switch's word: 1 on, 0 off, anything else no edit.
    let switch = |n: i32| match n {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    Some(match edit.kind {
        0 => LabEdit::ArmourAllowance { delta: edit.a },
        1 => LabEdit::Armour {
            section: index(edit.a)?,
            side: match edit.b {
                0 => ArmourSide::Front,
                1 => ArmourSide::Rear,
                _ => return None,
            },
            delta: edit.c,
        },
        2 => LabEdit::Movement { movement: edit.a },
        3 => LabEdit::Remove {
            section: index(edit.a)?,
            slot: index(edit.b)?,
        },
        4 => LabEdit::Place {
            inventory_index: index(edit.a)?,
            section: index(edit.b)?,
        },
        5 => LabEdit::AssignRefit {
            section: index(edit.a)?,
        },
        6 => LabEdit::AlternateEngine {
            alternate: match edit.a {
                0 => false,
                1 => true,
                _ => return None,
            },
        },
        7 => LabEdit::WeaponGroup {
            weapon: index(edit.a)?,
            group: index(edit.b)?,
        },
        8 => LabEdit::GroupFire {
            group: index(edit.a)?,
            group_fire: match edit.b {
                0 => false,
                1 => true,
                _ => return None,
            },
        },
        9 => LabEdit::WeaponGroups {
            weapon: index(edit.a)?,
            set: u8::try_from(edit.b).ok().filter(|set| *set < 32)?,
        },
        10 => LabEdit::HeatSinks {
            double: match edit.a {
                0 => false,
                1 => true,
                _ => return None,
            },
        },
        11 => LabEdit::FerroFibrous {
            on: switch(edit.a)?,
        },
        12 => LabEdit::EndoSteel {
            on: switch(edit.a)?,
        },
        _ => return None,
    })
}

/// Every wire edit as the career's, or `None` when any is malformed.
#[must_use]
pub fn all_from_wire(edits: &[WireEdit]) -> Option<Vec<LabEdit>> {
    edits.iter().map(|&e| from_wire(e)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_edit_crosses_the_wire_and_back() {
        let edits = [
            LabEdit::ArmourAllowance { delta: -50 },
            LabEdit::Armour {
                section: 3,
                side: ArmourSide::Rear,
                delta: 2,
            },
            LabEdit::Armour {
                section: 0,
                side: ArmourSide::Front,
                delta: -1,
            },
            LabEdit::Movement { movement: 6 },
            LabEdit::Remove {
                section: 4,
                slot: 11,
            },
            LabEdit::Place {
                inventory_index: 17,
                section: 2,
            },
            LabEdit::AssignRefit { section: 7 },
            LabEdit::AlternateEngine { alternate: true },
            LabEdit::AlternateEngine { alternate: false },
            LabEdit::WeaponGroup {
                weapon: 13,
                group: 4,
            },
            LabEdit::GroupFire {
                group: 2,
                group_fire: true,
            },
            LabEdit::GroupFire {
                group: 0,
                group_fire: false,
            },
            LabEdit::WeaponGroups {
                weapon: 2,
                set: 0b1_0101,
            },
            LabEdit::WeaponGroups { weapon: 0, set: 0 },
            LabEdit::HeatSinks { double: true },
            LabEdit::HeatSinks { double: false },
            LabEdit::FerroFibrous { on: true },
            LabEdit::FerroFibrous { on: false },
            LabEdit::EndoSteel { on: true },
            LabEdit::EndoSteel { on: false },
        ];
        for edit in edits {
            assert_eq!(from_wire(to_wire(edit)), Some(edit));
        }
    }

    #[test]
    fn a_malformed_edit_is_refused_and_spoils_the_refit() {
        let bad = [
            WireEdit {
                kind: 13,
                a: 0,
                b: 0,
                c: 0,
            },
            // An armour or a structure that is neither (ADR 0286).
            WireEdit {
                kind: 11,
                a: 2,
                b: 0,
                c: 0,
            },
            WireEdit {
                kind: 12,
                a: -1,
                b: 0,
                c: 0,
            },
            // A heat-sink kind that is neither (ADR 0285).
            WireEdit {
                kind: 10,
                a: 2,
                b: 0,
                c: 0,
            },
            // A weapon's set past the five groups (item 29).
            WireEdit {
                kind: 9,
                a: 0,
                b: 32,
                c: 0,
            },
            WireEdit {
                kind: 3,
                a: -1,
                b: 0,
                c: 0,
            },
            WireEdit {
                kind: 1,
                a: 0,
                b: 2,
                c: 0,
            },
            WireEdit {
                kind: 6,
                a: 2,
                b: 0,
                c: 0,
            },
        ];
        for edit in bad {
            assert_eq!(from_wire(edit), None, "{edit:?}");
        }
        let good = to_wire(LabEdit::Movement { movement: 5 });
        assert!(all_from_wire(&[good]).is_some());
        assert!(all_from_wire(&[good, bad[0]]).is_none());
    }
}
