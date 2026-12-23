//! **All the armour a Mech can still take, placed in one press.** OpenMercs's
//! own; the original places armour a point at a time.
use super::*;
use crate::coop::LabEdit;

/// The sides that end equal where they began equal: the side torsos, the
/// legs, the arms.
const PAIRS: [[usize; 2]; 3] = [[1, 3], [6, 7], [4, 5]];
const CENTRE_TORSO: usize = 2;
const HEAD: usize = 0;

/// `left` points among the front locations that have `room`: one each, round
/// after round. A last round too short for all of them gives an odd point to
/// the centre torso (or a side whose twin is full, or the head), then a point
/// a side to the pairs, then what is left to the rest. A last point only a
/// pair could take goes to its lower side, and to neither where `front` has
/// them equal.
fn share(front: [i32; 8], mut room: [i32; 8], mut left: i32) -> [i32; 8] {
    let mut given = [0; 8];
    let mut give = |room: &mut [i32; 8], section: usize| {
        room[section] -= 1;
        given[section] += 1;
    };
    loop {
        let open: Vec<usize> = (0..8).filter(|&s| room[s] > 0).collect();
        if open.is_empty() || left < open.len() as i32 {
            break;
        }
        left -= open.len() as i32;
        for section in open {
            give(&mut room, section);
        }
    }
    let pairs: Vec<[usize; 2]> = PAIRS
        .into_iter()
        .filter(|pair| pair.iter().all(|&s| room[s] > 0))
        .collect();
    let mut single: Vec<usize> = [CENTRE_TORSO, 1, 3, 6, 7, 4, 5, HEAD]
        .into_iter()
        .filter(|s| room[*s] > 0 && !pairs.iter().flatten().any(|p| p == s))
        .collect();
    if left % 2 == 1 {
        if !single.is_empty() {
            give(&mut room, single.remove(0));
        } else if let Some([a, b]) = pairs.iter().find(|[a, b]| front[*a] != front[*b]) {
            let lower = if front[*a] < front[*b] { *a } else { *b };
            // The pair is not given another point below: `left` is then
            // too short for it only if it was the last one.
            give(&mut room, lower);
        }
        left -= 1;
    }
    for pair in pairs {
        if left >= 2 && pair.iter().all(|&s| room[s] > 0) {
            for section in pair {
                give(&mut room, section);
            }
            left -= 2;
        }
    }
    for section in single.into_iter().take(left.max(0) as usize) {
        give(&mut room, section);
    }
    given
}

impl WorkingCopy {
    /// **The edits that put all the armour the Mech can still take on its
    /// front** (ALLOCATE REMAINING): the points its armour space already
    /// allows and that wait to be placed, then what its free tonnage still
    /// buys, one point at a time round every front location below its
    /// maximum ([`share`]). Rear armour is neither raised nor lowered, a
    /// destroyed section gets none, and the armour space grows only as far
    /// as the points need. They are the lab's own two armour edits, so a
    /// co-op refit and a stored design hold what they always held.
    pub fn fill_armour(&self) -> Result<Vec<LabEdit>, EditRefusal> {
        if self.distribution.is_some() {
            return Err(EditRefusal::IncompleteRefit);
        }
        let config = &self.mech.config;
        let mut front = [0; 8];
        let mut room = [0; 8];
        for (section, piece) in config.pieces.iter().enumerate().take(8) {
            if piece.armor < 0 || piece.internal <= 0 {
                continue;
            }
            let most = armour_ceiling(config.tonnage, section).unwrap_or(0);
            front[section] = piece.armor;
            room[section] = (most - piece.armor - piece.rear_armor.max(0)).max(0);
        }
        let room_left: i32 = room.iter().sum();
        if room_left == 0 {
            return Err(EditRefusal::ArmourFull);
        }
        let now = self.armour_points();
        let mass = tonnage(config, self.mech.technology_base);
        let free = config.tonnage * 100 - (mass.consumed() - mass.armour);
        let left = (self.points_in(free.max(0) / 50 * 50) - now).min(room_left);
        if left <= 0 {
            return Err(EditRefusal::NoArmourTonnage);
        }
        let given = share(front, room, left);
        let points = now + given.iter().sum::<i32>();
        if points == now {
            return Err(EditRefusal::OddArmourPoint);
        }
        let mut edits = Vec::new();
        if points > self.armour_point_allowance {
            let steps = (0..)
                .find(|steps| self.points_in(self.armour_allowance + steps * 50) >= points)
                .unwrap_or(0);
            // The lab counts what the space allows only when it is changed,
            // so a half ton already paid for is opened by a step up and back.
            let deltas = if steps == 0 {
                vec![1, -1]
            } else {
                vec![1; steps as usize]
            };
            edits.extend(
                deltas
                    .into_iter()
                    .map(|delta| LabEdit::ArmourAllowance { delta }),
            );
        }
        for (section, points) in given.into_iter().enumerate() {
            edits.extend((0..points).map(|_| LabEdit::Armour {
                section,
                side: ArmourSide::Front,
                delta: 1,
            }));
        }
        Ok(edits)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::mech;
    use super::*;

    /// A Mech of `tonnage` whose sections hold `front` and `rear`, with
    /// `spare` hundredths of a ton free.
    fn of(tonnage: i32, front: [i32; 8], rear: [i32; 3], spare: i32) -> WorkingCopy {
        let mut mech = mech("cmd", 3039);
        mech.config.tonnage = tonnage;
        // The lightest engine and no weapons, so its tonnage is `spare`'s.
        mech.config.movement = 1;
        mech.config.weapons.clear();
        for (section, piece) in mech.config.pieces.iter_mut().enumerate().take(8) {
            piece.armor = front[section];
            piece.rear_armor = -1;
            piece.internal = 5;
        }
        for (section, points) in (1..4).zip(rear) {
            mech.config.pieces[section].rear_armor = points;
        }
        // Ammunition, a ton a bin, stands in for its other mass.
        let mut copy = WorkingCopy::new(&mech, &[], Mode::MercenaryCommander);
        let mass = |copy: &WorkingCopy| remaining_tonnage(&copy.mech.config, 1);
        copy.mech.technology_base = 1;
        copy.mech.config.ammunition.clear();
        while mass(&copy) - spare >= 100 {
            copy.mech.config.ammunition.push(MekAmmunition {
                ammunition_code: 10_001,
                weapon_code: 1,
            });
        }
        copy.baseline = copy.mech.clone();
        copy
    }

    /// The button, and what it must hold whatever the Mech: nothing over a
    /// maximum or the tonnage, the rear as it was, and no pair parted.
    fn pressed(copy: &WorkingCopy) -> Result<[i32; 8], EditRefusal> {
        let edits = copy.fill_armour()?;
        let mut after = copy.clone();
        for edit in edits {
            edit.apply(&mut after).unwrap();
        }
        let config = &after.mech.config;
        let mut front = [0; 8];
        for (section, piece) in config.pieces.iter().enumerate().take(8) {
            let before = &copy.mech.config.pieces[section];
            let most = armour_ceiling(config.tonnage, section).unwrap();
            assert_eq!(piece.rear_armor, before.rear_armor, "rear of {section}");
            assert!(piece.armor >= before.armor, "{section} was lowered");
            assert!(
                piece.armor + piece.rear_armor.max(0) <= most,
                "{section} over"
            );
            front[section] = piece.armor;
        }
        for [a, b] in PAIRS {
            let was = &copy.mech.config.pieces;
            if was[a].armor == was[b].armor && was[a].rear_armor == was[b].rear_armor {
                assert_eq!(front[a], front[b], "{a} and {b}");
            }
        }
        assert!(after.armour_points() <= after.armour_points_allowed());
        if remaining_tonnage(&copy.mech.config, 1) >= 0 {
            assert!(remaining_tonnage(config, 1) >= 0);
        }
        Ok(front)
    }

    /// Room for everything: every section at its maximum, less its rear.
    #[test]
    fn a_light_load_fills_every_front_location() {
        for tonnage in [20, 35, 55, 75, 100] {
            let copy = of(tonnage, [1; 8], [2, 3, 2], 100_000);
            let front = pressed(&copy).unwrap();
            for (section, points) in front.into_iter().enumerate() {
                let rear = [0, 2, 3, 2, 0, 0, 0, 0][section];
                assert_eq!(points, armour_ceiling(tonnage, section).unwrap() - rear);
            }
        }
    }

    /// The free tonnage is what is bought, in half tons of eight points, and
    /// eight points are one each to the eight front locations.
    #[test]
    fn free_tonnage_is_shared_a_point_each() {
        assert_eq!(share([4; 8], [9; 8], 8), [1; 8]);
        let copy = of(50, [4; 8], [0; 3], 50);
        let free = remaining_tonnage(&copy.mech.config, 1);
        assert!((50..150).contains(&free), "{free}");
        // 32 points are two tons.
        let bought = copy.points_in(200 + free / 50 * 50) - 32;
        let front = pressed(&copy).unwrap();
        assert_eq!(front.iter().sum::<i32>() - 32, bought);
        assert!(front.iter().max().unwrap() - front.iter().min().unwrap() <= 1);
    }

    /// The last round: an odd point to the centre torso, then a point a
    /// side, and a single point no pair can share is not spent.
    #[test]
    fn a_short_round_keeps_the_sides_equal() {
        let room = [5; 8];
        let even = [3; 8];
        assert_eq!(share(even, room, 1), [0, 0, 1, 0, 0, 0, 0, 0]);
        assert_eq!(share(even, room, 2), [0, 1, 0, 1, 0, 0, 0, 0]);
        assert_eq!(share(even, room, 3), [0, 1, 1, 1, 0, 0, 0, 0]);
        assert_eq!(share(even, room, 5), [0, 1, 1, 1, 0, 0, 1, 1]);
        assert_eq!(share(even, room, 7), [0, 1, 1, 1, 1, 1, 1, 1]);
        assert_eq!(share(even, room, 11), [1, 2, 2, 2, 1, 1, 1, 1]);
        // Only the arms have room: three points are one each.
        let arms = [0, 0, 0, 0, 5, 5, 0, 0];
        assert_eq!(share(even, arms, 3), [0, 0, 0, 0, 1, 1, 0, 0]);
        assert_eq!(share(even, arms, 1), [0; 8]);
        // Where they began apart the lower takes the last one.
        let apart = [3, 3, 3, 3, 4, 2, 3, 3];
        assert_eq!(share(apart, arms, 3), [0, 0, 0, 0, 1, 2, 0, 0]);
        // A side whose twin is full stands alone.
        assert_eq!(
            share(even, [0, 0, 0, 0, 5, 0, 0, 0], 3),
            [0, 0, 0, 0, 3, 0, 0, 0]
        );
    }

    /// Unequal starts keep their difference; a nearly full Mech gets only
    /// what it can hold; a destroyed section gets nothing.
    #[test]
    fn unequal_full_and_destroyed_sections() {
        let front = [3, 10, 12, 6, 5, 5, 8, 8];
        let after = pressed(&of(50, front, [1, 1, 1], 200)).unwrap();
        assert!(after[1] > 10 && after[1] - 10 == after[3] - 6, "{after:?}");

        let mut full = of(50, [9, 24, 32, 24, 16, 16, 24, 24], [0; 3], 5_000);
        assert_eq!(full.fill_armour(), Err(EditRefusal::ArmourFull));
        full.mech.config.pieces[4].armor = 14;
        let after = pressed(&full).unwrap();
        assert_eq!(after, [9, 24, 32, 24, 16, 16, 24, 24]);

        let mut gone = of(50, [4; 8], [0; 3], 5_000);
        gone.mech.config.pieces[4].internal = 0;
        gone.mech.config.pieces[4].armor = 0;
        assert_eq!(pressed(&gone).unwrap()[4], 0);
    }

    /// No tonnage left, and a refit half assigned: refused, nothing done.
    #[test]
    fn a_mech_at_its_tonnage_is_refused() {
        let mut copy = of(50, [4; 8], [0; 3], 0);
        while remaining_tonnage(&copy.mech.config, 1) >= 50 {
            copy.mech.config.ammunition.push(MekAmmunition {
                ammunition_code: 10_001,
                weapon_code: 1,
            });
        }
        assert_eq!(copy.fill_armour(), Err(EditRefusal::NoArmourTonnage));
        copy.distribution = Some(DistributedRefit {
            code: 9000,
            remaining: 3,
            total: 14,
        });
        assert_eq!(copy.fill_armour(), Err(EditRefusal::IncompleteRefit));
    }

    /// Points the armour space allows already are placed without more
    /// space, and a half ton already paid for is opened before another.
    #[test]
    fn waiting_points_are_placed_first() {
        let mut copy = of(50, [4; 8], [0; 3], 5_000);
        copy.adjust_armour_allowance(1).unwrap();
        let space = copy.armour_allowance;
        let waiting = copy.armour_points_allowed() - copy.armour_points();
        assert!(waiting > 0);
        // The Mech filled up to just what waits.
        copy.mech.config.ammunition.clear();
        while remaining_tonnage(&copy.mech.config, 1) >= 150 {
            copy.mech.config.ammunition.push(MekAmmunition {
                ammunition_code: 10_001,
                weapon_code: 1,
            });
        }
        let edits = copy.fill_armour().unwrap();
        let mut after = copy.clone();
        for edit in edits {
            edit.apply(&mut after).unwrap();
        }
        assert!(after.armour_allowance >= space);
        assert!(after.armour_points() - copy.armour_points() >= waiting);
    }
}
