//! Personnel: hiring, releasing, assigning, and the attribute block that
//! crosses to the simulation.
//!
//! [The personnel specification](../../../docs/behavior/campaign-personnel.md).
//! The two families are independent collections with their own gates, and
//! nothing here pairs them. Hiring and releasing move a record between the
//! offered and owned collections and touch no money: a person costs the
//! career only through the periodic salary sum at settlement. Nothing a
//! mission does writes a personnel field; deletion is the settlement's.
//!
//! **The deploy chain is reproduced in its recovered order**, seed, then
//! the person's whole block over it, then the strictly-negative
//! substitution, even though the middle step makes the first one
//! unobservable on shipped data. The tables are emitted verbatim,
//! including the last difficulty row's step back.

use crate::career::{ATTRIBUTE_SLOTS, CREW_CAPACITY, Career, Identity, Offered, SUPPORT_CAPACITY};

/// The default table at `0x100B78B0`, applied per slot only when the
/// stored value is strictly negative. The player's own record is all `-1`
/// and deploys with exactly this vector.
pub const DEFAULT_ATTRIBUTES: [i16; ATTRIBUTE_SLOTS] = [1, 500, 300, 400, 1, 0, 0, 0];

/// The difficulty seed table at `0x100B7850`: nine rows of five, seeding
/// slots 0 through 4, the row the star index clamped to 1 through 8 and row
/// 0 for the player's own star. The last row's slot 0 steps back from 6 to
/// 5 and is emitted as tabulated.
pub const DIFFICULTY_SEED: [[i16; 5]; 9] = [
    [0, 0, 0, 0, 0],
    [1, 850, 1, 850, 1],
    [2, 700, 1, 700, 2],
    [3, 650, 1, 650, 2],
    [3, 550, 1, 550, 3],
    [4, 450, 1, 450, 3],
    [5, 350, 1, 350, 4],
    [6, 300, 1, 300, 6],
    [5, 250, 1, 250, 6],
];

/// Why a hire was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HireRefusal {
    /// Family A is at its capacity of eight.
    CrewFull,
    /// Family B is at its capacity of one.
    SupportFull,
    /// No such offered record.
    NotOffered,
}

/// Hire a crew member from the offered half, `0x1002CE0E`: the gate is
/// `count < 8`, an identity is allocated, the record moves without being
/// rebuilt, and its assignment is forced clear.
pub fn hire_crew(
    career: &mut Career,
    offered: &mut Offered,
    index: usize,
) -> Result<Identity, HireRefusal> {
    if career.crew.len() >= CREW_CAPACITY {
        return Err(HireRefusal::CrewFull);
    }
    if index >= offered.crew.len() {
        return Err(HireRefusal::NotOffered);
    }
    let identity = career.allocate_identity();
    let mut person = offered.crew.remove(index);
    person.identity = Some(identity);
    person.assigned_mech = None;
    career.crew.push(person);
    Ok(identity)
}

/// Hire a family B record, the gate `count < 1`.
pub fn hire_support(
    career: &mut Career,
    offered: &mut Offered,
    index: usize,
) -> Result<Identity, HireRefusal> {
    if career.support.len() >= SUPPORT_CAPACITY {
        return Err(HireRefusal::SupportFull);
    }
    if index >= offered.support.len() {
        return Err(HireRefusal::NotOffered);
    }
    let identity = career.allocate_identity();
    let mut record = offered.support.remove(index);
    record.identity = Some(identity);
    career.support.push(record);
    Ok(identity)
}

/// Release a crew member back to the offered half: the same move in
/// reverse, nothing freed, nothing paid. The player's own record cannot be
/// released. The Mech it crewed is left unassigned.
pub fn release_crew(career: &mut Career, offered: &mut Offered, identity: Identity) -> bool {
    let Some(index) = career
        .crew
        .iter()
        .position(|p| p.identity == Some(identity) && !p.is_player)
    else {
        return false;
    };
    let mut person = career.crew.remove(index);
    for mech in &mut career.hangar {
        if mech.assigned_crew == Some(identity) {
            mech.assigned_crew = None;
        }
    }
    person.assigned_mech = None;
    offered.crew.push(person);
    true
}

/// Release a family B record back to the offered half.
pub fn release_support(career: &mut Career, offered: &mut Offered, identity: Identity) -> bool {
    let Some(index) = career
        .support
        .iter()
        .position(|s| s.identity == Some(identity))
    else {
        return false;
    };
    offered.support.push(career.support.remove(index));
    true
}

/// The family-B roster toggle, reachable at roster_size_limit >= 3. This
/// selection is not a Mech identity and does not add a lance pilot.
pub fn toggle_support(career: &mut Career, identity: Identity) -> Result<bool, &'static str> {
    if career.roster_size_limit < 3 {
        return Err("The roster limit does not allow support selection.");
    }
    let support = career
        .support
        .iter_mut()
        .find(|s| s.identity == Some(identity))
        .ok_or("No such support member.")?;
    support.selected = !support.selected;
    Ok(support.selected)
}

/// The novice mode's bulk hire at career start, `0x10049399`: the whole
/// offered family A, the per-record gate stopping it at eight.
pub fn bulk_hire_novice(career: &mut Career, offered: &mut Offered) -> usize {
    let mut hired = 0;
    while !offered.crew.is_empty() {
        match hire_crew(career, offered, 0) {
            Ok(_) => hired += 1,
            Err(_) => break,
        }
    }
    hired
}

/// Why an assignment was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignRefusal {
    NoSuchPerson,
    NoSuchMech,
}

/// Seat a crew member in a Mech: the person's assignment holds the Mech's
/// identity and the Mech's handle holds the person's, resolved by identity
/// and never by position. Whoever held either seat before is unseated.
pub fn assign(career: &mut Career, person: Identity, mech: Identity) -> Result<(), AssignRefusal> {
    if !career.crew.iter().any(|p| p.identity == Some(person)) {
        return Err(AssignRefusal::NoSuchPerson);
    }
    if !career.hangar.iter().any(|m| m.identity == Some(mech)) {
        return Err(AssignRefusal::NoSuchMech);
    }
    for p in &mut career.crew {
        if p.assigned_mech == Some(mech) {
            p.assigned_mech = None;
        }
        if p.identity == Some(person) {
            p.assigned_mech = Some(mech);
        }
    }
    for m in &mut career.hangar {
        if m.assigned_crew == Some(person) {
            m.assigned_crew = None;
        }
        if m.identity == Some(mech) {
            m.assigned_crew = Some(person);
        }
    }
    Ok(())
}

/// Unseat a crew member from whatever they crew.
pub fn unassign(career: &mut Career, person: Identity) {
    for p in &mut career.crew {
        if p.identity == Some(person) {
            p.assigned_mech = None;
        }
    }
    for m in &mut career.hangar {
        if m.assigned_crew == Some(person) {
            m.assigned_crew = None;
        }
    }
}

/// The actor-spawn chunk builder at `0x10052540`, in its recovered order:
/// the seed row for the star into slots 0 through 4, zero into 5 and 6,
/// the lance slot into 7; then **every** slot overwritten by the person's
/// own; then each strictly negative slot replaced from the default table.
/// Zero is not negative and survives.
#[must_use]
pub fn deploy_attributes(
    stored: &[i16; ATTRIBUTE_SLOTS],
    star_index: i32,
    lance_slot: i32,
) -> [i16; ATTRIBUTE_SLOTS] {
    let row = if star_index <= 0 {
        0
    } else {
        star_index.clamp(1, 8) as usize
    };
    let mut block = [0i16; ATTRIBUTE_SLOTS];
    block[..5].copy_from_slice(&DIFFICULTY_SEED[row]);
    block[5] = 0;
    block[6] = 0;
    block[7] = i16::try_from(lance_slot).unwrap_or(0);
    block.copy_from_slice(stored);
    for (slot, fallback) in block.iter_mut().zip(DEFAULT_ATTRIBUTES) {
        if *slot < 0 {
            *slot = fallback;
        }
    }
    block
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{Mech, Mode, Person, Support};
    use mercs_formats::mek::MekConfig;

    fn person(name: &str) -> Person {
        Person {
            resource: Some(name.to_owned()),
            name: name.to_owned(),
            identity: None,
            assigned_mech: Some(99),
            attributes: [2, 300, 500, 500, 3, 0, 4, 4],
            salary: 1000,
            text_a: String::new(),
            text_b: String::new(),
            biography: String::new(),
            is_player: false,
        }
    }

    fn support() -> Support {
        Support {
            resource: None,
            name: "t".into(),
            identity: None,
            salary: 400,
            selected: false,
            attributes: [-1; 8],
            text: String::new(),
            chassis_key: "tbr00".into(),
            removal: false,
            biography: String::new(),
        }
    }

    fn mech(identity: i32) -> Mech {
        Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(identity),
            chassis_key: "tbr".into(),
            designation: "tbr00std".into(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: MekConfig {
                tonnage: 75,
                movement: 4,
                jump: 0,
                base_cooling: 10,
                weapon_count: 0,
                ammunition_count: 0,
                pieces: vec![],
                weapons: vec![],
                ammunition: vec![],
                display_name: String::new(),
                trailer_unknown: [0; 5],
                trailing_bytes: 0,
            },
        }
    }

    /// Hiring moves the record, allocates from the shared counter, clears
    /// the assignment, and touches no money; the gates are eight and one.
    #[test]
    fn hiring_moves_records_under_the_gates_and_costs_nothing() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 5_000);
        let mut offered = Offered::default();
        for i in 0..9 {
            offered.crew.push(person(&format!("p{i}")));
        }
        offered.support.push(support());
        offered.support.push(support());
        let first = hire_crew(&mut career, &mut offered, 0).unwrap();
        assert_eq!(first, 1, "the player's record took identity 0");
        assert_eq!(career.crew[1].assigned_mech, None);
        assert_eq!(career.balance, 5_000);
        for _ in 0..6 {
            hire_crew(&mut career, &mut offered, 0).unwrap();
        }
        assert_eq!(career.crew.len(), 8);
        assert_eq!(
            hire_crew(&mut career, &mut offered, 0),
            Err(HireRefusal::CrewFull)
        );
        assert_eq!(offered.crew.len(), 2);
        let tech = hire_support(&mut career, &mut offered, 0).unwrap();
        assert_eq!(tech, 8);
        assert_eq!(
            hire_support(&mut career, &mut offered, 0),
            Err(HireRefusal::SupportFull)
        );
        assert_eq!(
            hire_crew(&mut career, &mut offered, 5),
            Err(HireRefusal::CrewFull),
            "the gate runs before the lookup"
        );
        // Release returns the record and unseats it; the player cannot go.
        assert!(release_crew(&mut career, &mut offered, first));
        assert_eq!(career.crew.len(), 7);
        assert_eq!(offered.crew.len(), 3);
        assert_eq!(
            hire_crew(&mut career, &mut offered, 5),
            Err(HireRefusal::NotOffered)
        );
        assert!(!release_crew(&mut career, &mut offered, 0));
        assert!(release_support(&mut career, &mut offered, tech));
        assert!(career.support.is_empty());
    }

    #[test]
    fn the_novice_bulk_hire_stops_at_the_capacity() {
        let mut career = Career::new(Mode::Mercenary, "s", "u", "p", 0);
        let mut offered = Offered::default();
        for i in 0..10 {
            offered.crew.push(person(&format!("p{i}")));
        }
        assert_eq!(bulk_hire_novice(&mut career, &mut offered), 7);
        assert_eq!(career.crew.len(), 8);
        assert_eq!(offered.crew.len(), 3);
    }

    #[test]
    fn assignment_is_by_identity_on_both_sides() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        let mut offered = Offered::default();
        offered.crew.push(person("a"));
        offered.crew.push(person("b"));
        let a = hire_crew(&mut career, &mut offered, 0).unwrap();
        let b = hire_crew(&mut career, &mut offered, 0).unwrap();
        career.hangar.push(mech(10));
        career.hangar.push(mech(11));
        assign(&mut career, a, 10).unwrap();
        assign(&mut career, b, 10).unwrap();
        let seat = |career: &Career, id| {
            career
                .crew
                .iter()
                .find(|p| p.identity == Some(id))
                .unwrap()
                .assigned_mech
        };
        assert_eq!(seat(&career, a), None, "unseated by b");
        assert_eq!(seat(&career, b), Some(10));
        assert_eq!(career.hangar[0].assigned_crew, Some(b));
        assert_eq!(
            assign(&mut career, 77, 10),
            Err(AssignRefusal::NoSuchPerson)
        );
        assert_eq!(assign(&mut career, a, 77), Err(AssignRefusal::NoSuchMech));
        unassign(&mut career, b);
        assert_eq!(career.hangar[0].assigned_crew, None);
    }

    /// The seed is overwritten wholesale, so only the negative substitution
    /// shows: the player's all `-1` deploys as the default vector, a zero
    /// survives, and slot 7 is the person's, never the lance slot.
    #[test]
    fn the_deploy_chain_overwrites_the_seed_and_substitutes_negatives() {
        assert_eq!(deploy_attributes(&[-1; 8], 3, 2), DEFAULT_ATTRIBUTES);
        let stored = [2, 0, -1, 500, 3, -1, 4, 30];
        assert_eq!(
            deploy_attributes(&stored, 8, 1),
            [2, 0, 300, 500, 3, 0, 4, 30]
        );
        assert_eq!(
            deploy_attributes(&stored, 0, 0),
            deploy_attributes(&stored, 99, 2)
        );
        assert_eq!(
            DIFFICULTY_SEED[8][0], 5,
            "the step back is emitted as tabulated"
        );
        assert_eq!(DIFFICULTY_SEED[7][0], 6);
    }
}
