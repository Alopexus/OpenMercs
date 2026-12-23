//! **MASC, by two rules** (`RULE` versions 147 and 148;
//! `docs/behavior/masc-timing.md`).
//!
//! [`Masc::Original`] is the recovered rule (ADR 0319), in both Windows
//! builds alike but for the malfunction's cost: Classic's column from 148,
//! and Enhanced's at 147. [`Masc::Online`] is MechWarrior Online's (ADR
//! 0320), Enhanced's column from 148: a steady boost and a charge gauge that
//! costs the legs. [`Masc::Absent`] is this project before 147 and Classic's
//! column at it: the equipment weighs and fills its slots and does nothing.
//!
//! # MechWarrior Online's, as built
//!
//! The figures are its patch notes 1.3.405.0 (16 June 2015), by the mark the
//! Mech's weight and technology give ([`tier`]). While MASC is **active**
//! (the switch on, the reactor up):
//!
//! - **Speed**: the drive's target times the mark's factor, forward and in
//!   reverse, on every update: no stride and no roll in it.
//! - **Acceleration and deceleration**: the drive closes on its target at
//!   `(target - speed) / 90.5` a tick. That rate is 2.75 times itself while
//!   the target is the faster ([`ACCELERATION`]), 2.5 times while it is the
//!   slower ([`DECELERATION`]). The throttle's own lever is the pilot's and
//!   keeps its pace. A slope pulls no harder than it did, so with MASC on a
//!   hill takes and gives less speed.
//! - **Turn rate**: the legs' yaw target 1.25 times ([`TURN`]).
//! - **Jets**: a commanded jump leaves all three out, as the original's rule
//!   does (there is no drive to boost), and the gauge goes on filling.
//! - **The gauge** ([`MascState::charge`]): a tenth of it a second while
//!   active, moving or not; a fiftieth back a second while not.
//! - **The legs**: at [`THRESHOLD`] or over while active, a random amount in
//!   the mark's range off the internal structure of each leg, at once and
//!   every half second. The amounts are MechWarrior Online's points, whose
//!   legs hold twice the board game's structure, so each is taken as **its
//!   share of a leg** there ([`leg_share`]) and lands on this Mech's own leg.
//! - **It looks after the Mech** (the owner's, not MechWarrior Online's):
//!   the damage that makes a leg give way switches it off
//!   ([`MascState::held_off`]). Engaged again on purpose, the same rule
//!   applies, at once when the gauge is still past the threshold.
//! - **It is equipment**: with any of its slots destroyed it is gone
//!   ([`intact`]), and with a leg lost, whoever took it, so it can cost a
//!   leg and never the Mech. A shutdown switches it off.
//!
//! # What the original does
//!
//! - **Who has it** (`0x100301E5`): construction walks every section's
//!   critical assignments and sets the Mech's flag `+0xE40 & 0x10` for any
//!   code of family 7,000 (7,000 to 7,049). Nothing ever clears it, so a
//!   lost MASC slot takes nothing from the pilot: [`fitted`].
//! - **The key** (`TOGGLE_MASC`, `v` in `GAMEKEY.MAP`; `0x10027437`) is a
//!   **toggle**, and a request: the handler stores one flag, and the player's
//!   pass spends it only in lifecycle state 2 (`0x1003B97C`), so a press
//!   made while the Mech is down waits for the reactor. It flips the
//!   module's one switch `[0x100AD350]` and plays a sound. Engaging, the
//!   computer says *MASC engaged*; disengaging it is silent, because the
//!   line is posted with suffix 0, on which the poster returns at once
//!   (`0x10010ABD`). Without the equipment the message bar says *Not equipped
//!   with MASC.* and nothing else happens.
//! - **The speed** (`0x1003B137`): the drive's target, after the reverse's
//!   halving, times 1.5. **The local player's Mech alone**: no AI Mech ever
//!   uses its MASC. It is left out while a jump is commanded (`0x1003B01F`),
//!   and it is taken **only while the walk cycle stands on a key flagged
//!   `0x010`** (`actor[+0x80] & 2`, `0x1003B02E`), which is two keys of the
//!   six of a stride, the ones after each footfall. So the drive is pushed
//!   twice a stride and falls back between, and the half-second response
//!   smooths that into about a sixth more speed, not a half.
//! - **The malfunction** (`0x1003B03F`), inside the same block and before
//!   the speed: once more than 181 ticks have passed since the last roll,
//!   `random_mod(60) == 12`. It costs half the heat the Mech carries at that
//!   moment, on top of it (`+0xDCC`; the 8-bit build adds a quarter), and
//!   MASC goes off, with a sound and *MASC malfunction.* on the bar. The
//!   pilot can engage it again at once. One entry of the random table's 127
//!   satisfies the roll, so it comes about once in 127 of them.
//! - **No heat of its own and no timer.** The heat the drive makes follows
//!   the throttle, which MASC does not move. The charge at `+0xDF4` and its
//!   1,810 ticks are the jump jets' alone (`docs/behavior/boost-timer.md`):
//!   a Mech with both spends nothing of its jets on MASC.

use crate::mech::{MechInput, MechState};

/// **How a pilot's MASC works** (`RULE` versions 147 and 148, ADRs 0319 and
/// 0320).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Masc {
    /// The equipment does nothing and the key is dead: this project before
    /// 147, every recording made before it, and Classic's column at it.
    #[default]
    Absent,
    /// The original's, as recovered: Classic's column from 148, Enhanced's
    /// at 147.
    Original,
    /// MechWarrior Online's: Enhanced's column from 148.
    Online,
}

impl Masc {
    /// Whether the key does anything.
    #[must_use]
    pub fn works(self) -> bool {
        self != Self::Absent
    }
}

/// **One mark of MechWarrior Online's MASC** ([`tier`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tier {
    /// I to V, which is also its tonnes and its slots.
    pub mark: u8,
    /// What the top speed is multiplied by.
    pub speed: f32,
    /// The least and the most of a half second's damage to each leg, in its
    /// own points.
    pub damage: (f32, f32),
}

const fn mark(mark: u8, speed: f32, least: f32, most: f32) -> Tier {
    Tier {
        mark,
        speed,
        damage: (least, most),
    }
}

/// The Inner Sphere's five marks and the heaviest Mech each is for.
pub const INNER_SPHERE: [(i32, Tier); 5] = [
    (25, mark(1, 1.10, 0.72, 0.88)),
    (45, mark(2, 1.10, 1.08, 1.32)),
    (65, mark(3, 1.12, 1.98, 2.42)),
    (85, mark(4, 1.17, 2.70, 3.30)),
    (i32::MAX, mark(5, 1.20, 3.24, 3.96)),
];

/// The Clans' four.
pub const CLAN: [(i32, Tier); 4] = [
    (35, mark(1, 1.10, 0.72, 0.88)),
    (60, mark(2, 1.10, 1.26, 1.54)),
    (85, mark(3, 1.155, 2.34, 2.86)),
    (i32::MAX, mark(4, 1.185, 3.06, 3.74)),
];

/// **The mark a Mech of `tonnage` carries.** The bounds are where the
/// equipment's own weight steps (a twentieth of an Inner Sphere Mech, a
/// twenty-fifth of a Clan one, rounded), which the Mechlab charges.
#[must_use]
pub fn tier(tonnage: i32, clan: bool) -> Tier {
    let marks: &[(i32, Tier)] = if clan { &CLAN } else { &INNER_SPHERE };
    marks
        .iter()
        .find(|(heaviest, _)| tonnage <= *heaviest)
        .map_or(marks[marks.len() - 1].1, |(_, tier)| *tier)
}

/// Acceleration 175 % up and deceleration 150 % up, on the drive's rate.
pub const ACCELERATION: f32 = 2.75;
/// See [`ACCELERATION`].
pub const DECELERATION: f32 = 2.5;
/// The turn rate 25 % up.
pub const TURN: f32 = 1.25;

/// **What the drive's rate is multiplied by** while MASC boosts it, for a
/// Mech moving at `along` and asked for `target`, both along its heading:
/// [`ACCELERATION`] when the target is the faster the same way,
/// [`DECELERATION`] when it is slower or the other way.
#[must_use]
pub fn drive_rate(along: f32, target: f32) -> f32 {
    if target * along >= 0.0 && target.abs() >= along.abs() {
        ACCELERATION
    } else {
        DECELERATION
    }
}

/// **The gauge's full charge**, in the fiftieth part of a second's drain a
/// tick gives back: 50 seconds of ticks at 5,494 microseconds.
pub const FULL_CHARGE: i32 = 9_101;
/// What a tick adds while active, a tenth a second against the drain's
/// fiftieth.
pub const CHARGE_A_TICK: i32 = 5;
/// **Three quarters of it**, where the legs begin to pay.
pub const THRESHOLD: i32 = 6_826;
/// Half a second, between one damage and the next.
pub const DAMAGE_TICKS: i32 = 91;
/// **How long a press is not taken after MASC has switched itself off**: a
/// second. A pilot reaching for the key as a leg gives way means to switch it
/// off, and the same press a moment late would switch it on again. Ours, a
/// stand-in for how long a hand takes.
pub const HELD_OFF_TICKS: i32 = 182;
/// How finely a damage is drawn across its range, off the shared stream.
const DAMAGE_STEPS: i32 = 101;

/// **A leg's internal structure in MechWarrior Online's points**: twice the
/// board game's, by weight in five-ton steps from 20.
#[must_use]
pub fn online_leg(tonnage: i32) -> f32 {
    const BOARD: [i32; 17] = [
        4, 6, 7, 8, 10, 11, 12, 13, 14, 15, 15, 16, 17, 18, 19, 20, 21,
    ];
    let step = ((tonnage - 20) / 5).clamp(0, BOARD.len() as i32 - 1);
    BOARD[step as usize] as f32 * 2.0
}

/// **One damage as a share of a leg's whole structure**, for a draw of
/// `0..`[`DAMAGE_STEPS`]` - 1`.
#[must_use]
pub fn leg_share(tier: Tier, tonnage: i32, draw: i32) -> f32 {
    let (least, most) = tier.damage;
    let across = draw as f32 / (DAMAGE_STEPS - 1) as f32;
    (least + (most - least) * across) / online_leg(tonnage)
}

/// One draw for [`leg_share`].
pub fn draw_damage(random: &mut crate::random::ClassicRandom) -> i32 {
    random.modulo(DAMAGE_STEPS)
}

/// The equipment family's first code, and one past its last: construction's
/// own bounds (`0x100301E5`, `0x100301FF`).
const FAMILY: std::ops::Range<u16> = 7_000..7_050;

/// What the drive's target takes while MASC pushes (`0x1003B15C`: the target
/// over two, added to itself).
pub const SPEED_FACTOR: f32 = 1.5;

/// A roll is made once **more than** this many ticks have passed since the
/// last (`0x1003B062`, `jle`): a second.
pub const ROLL_TICKS: i32 = 0xB5;

/// The malfunction's roll, `random_mod(60) == 12` (`0x1003B07A`).
pub const ROLL_BOUND: i32 = 0x3C;
/// See [`ROLL_BOUND`].
pub const ROLL_FAILS_ON: i32 = 0xC;

/// What a malfunction multiplies the Mech's current heat by (`0x1003B0E6`:
/// half of it added; the 8-bit build's `sar 2` adds a quarter).
pub const MALFUNCTION_HEAT_FACTOR: f32 = 1.5;

/// The message bar's words for a malfunction (`0x10099FFC`).
pub const MALFUNCTION_TEXT: &str = "MASC malfunction.";
/// And for the key on a Mech without the equipment (`0x1009A010`).
pub const NOT_EQUIPPED_TEXT: &str = "Not equipped with MASC.";
/// How long each stands there: `0x10042D4E(text, 1, 0x16A, 0x32)`.
pub const TEXT_TICKS: i32 = 0x16A;

/// **Whether a chassis was built with MASC**: any critical assignment of the
/// family in any section, as its configuration authors them. The Mech's
/// later losses are not asked, as the original's flag is never cleared.
#[must_use]
pub fn fitted(critical_slots: &[Vec<u16>]) -> bool {
    critical_slots
        .iter()
        .flatten()
        .any(|code| FAMILY.contains(code))
}

/// **Whether every slot of the MASC a chassis was built with still stands**
/// (`left` against `built`): under [`Masc::Online`] it is one piece of
/// equipment, and a critical hit on any of its slots, or its section gone,
/// ends it.
#[must_use]
pub fn intact(built: &[Vec<u16>], left: &[Vec<u16>]) -> bool {
    let count = |slots: &[Vec<u16>]| {
        slots
            .iter()
            .flatten()
            .filter(|code| FAMILY.contains(code))
            .count()
    };
    count(built) > 0 && count(left) >= count(built)
}

/// **A pilot's MASC**, on a Mech that has it under a rule that works it
/// ([`MechState::masc`]); `None` everywhere else.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MascState {
    /// `[0x100AD350]`: engaged by the key, disengaged by it or by a
    /// malfunction. A shutdown leaves it as it is.
    pub engaged: bool,
    /// `[0x100AD34C]`: a press not spent yet.
    pub requested: bool,
    /// `[0x100AD374]`: the Mech's tick at the last malfunction roll, `0`
    /// before any.
    pub last_roll: i32,
    /// Whether the last update's drive took the MASC's factor, for what
    /// reads the commanded speed between updates.
    pub pushing: bool,
    /// **The mark**, under [`Masc::Online`] alone: `None` is the original's
    /// rule, and nothing below is then read.
    pub tier: Option<Tier>,
    /// The gauge, `0..=`[`FULL_CHARGE`].
    pub charge: i32,
    /// Ticks until the legs may be damaged again. It runs down whether MASC
    /// is active or not, so switching off and on again saves nothing.
    pub damage_wait: i32,
    /// Ticks until the key is taken again, after MASC switched itself off
    /// ([`HELD_OFF_TICKS`]).
    pub held_off: i32,
}

impl MascState {
    /// The gauge as a share of full.
    #[must_use]
    pub fn charge_share(&self) -> f32 {
        self.charge as f32 / FULL_CHARGE as f32
    }

    /// Whether the gauge stands at the threshold or over it.
    #[must_use]
    pub fn over_threshold(&self) -> bool {
        self.charge >= THRESHOLD
    }

    /// What the drive's target takes while this MASC pushes.
    #[must_use]
    pub fn speed_factor(&self) -> f32 {
        self.tier.map_or(SPEED_FACTOR, |tier| tier.speed)
    }
}

impl MechState {
    /// **Whether MASC pushes on this update.** The original's gates in its
    /// own order: engaged, no jump commanded, and the walk cycle on a key
    /// that raises the event. Read before the update steps the cycle, as the
    /// control update runs before the sequencer's task. Under
    /// [`Masc::Online`] the stride is not asked.
    #[must_use]
    pub fn masc_acts(&self, jump_command: bool) -> bool {
        self.masc.is_some_and(|masc| {
            masc.engaged
                && (masc.tier.is_some()
                    || self
                        .gait_cycle
                        .as_ref()
                        .is_some_and(crate::animation::GaitCycle::raises_actor_bit_1))
        }) && !self.destroyed
            && !jump_command
    }

    /// **Whether the MASC's boost to the drive's response and the turn acts**
    /// ([`Masc::Online`]'s alone).
    #[must_use]
    pub fn masc_boosts(&self, jump_command: bool) -> bool {
        self.masc.is_some_and(|masc| masc.tier.is_some()) && self.masc_acts(jump_command)
    }

    /// **The speed a full throttle settles at on the flat**, units a tick,
    /// with the MASC's factor while it is active under [`Masc::Online`]:
    /// what a speed gauge's scale ends at. The original's rule leaves it,
    /// since its push comes and goes with the stride.
    #[must_use]
    pub fn top_speed(&self) -> f32 {
        let capacity =
            crate::movement::classic_movement_capacity(self.spec.movement, self.pace_gravity());
        let top = crate::movement::classic_commanded_speed(1.0, capacity);
        match self.masc {
            Some(MascState {
                engaged: true,
                tier: Some(tier),
                ..
            }) => top * tier.speed,
            _ => top,
        }
    }

    /// **One tick of the gauge** under [`Masc::Online`]: up while MASC is
    /// active, down while it is not. Whether it reached the threshold on
    /// this tick.
    pub fn step_masc_charge(&mut self) -> bool {
        let runs = self.power.running() && !self.heat.shut_down && !self.destroyed;
        let Some(masc) = self.masc.as_mut().filter(|masc| masc.tier.is_some()) else {
            return false;
        };
        if !runs {
            // A shutdown switches it off, and a press it had not taken goes
            // with it.
            masc.engaged = false;
            masc.requested = false;
        }
        masc.damage_wait = (masc.damage_wait - 1).max(0);
        masc.held_off = (masc.held_off - 1).max(0);
        let below = !masc.over_threshold();
        masc.charge = if masc.engaged {
            (masc.charge + CHARGE_A_TICK).min(FULL_CHARGE)
        } else {
            (masc.charge - 1).max(0)
        };
        below && masc.over_threshold()
    }

    /// **Whether the legs pay on this tick**: active, at the threshold or
    /// over it, and half a second since the last. The time is taken.
    pub fn masc_damage_due(&mut self) -> Option<Tier> {
        let masc = self.masc.as_mut()?;
        let tier = masc.tier?;
        if !masc.engaged || !masc.over_threshold() || masc.damage_wait > 0 {
            return None;
        }
        masc.damage_wait = DAMAGE_TICKS;
        Some(tier)
    }

    /// **Whether a malfunction roll is due on the update `input` is about to
    /// make**, and the time of it taken: the gates of [`Self::masc_acts`],
    /// [`ROLL_TICKS`] since the last. The caller draws, from the stream the
    /// whole mission shares.
    pub fn masc_roll_due(&mut self, input: &MechInput) -> bool {
        let jump_command = self.jump_commanded(input);
        if self.masc.is_none_or(|masc| masc.tier.is_some()) || !self.masc_acts(jump_command) {
            return false;
        }
        // The clock the update about to run will read.
        let now = self.ticks + 1;
        let Some(masc) = self.masc.as_mut() else {
            return false;
        };
        if now - masc.last_roll <= ROLL_TICKS {
            return false;
        }
        masc.last_roll = now;
        true
    }

    /// **The malfunction's cost** ([`MALFUNCTION_HEAT_FACTOR`]), and MASC
    /// off.
    pub fn masc_malfunctions(&mut self) {
        self.heat.current *= MALFUNCTION_HEAT_FACTOR;
        if let Some(masc) = self.masc.as_mut() {
            masc.engaged = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The family's bounds are construction's, and any section will do.
    #[test]
    fn a_mech_has_masc_by_any_slot_of_the_family() {
        for (code, has) in [
            (6_999, false),
            (7_000, true),
            (7_049, true),
            (7_050, false),
            (17_000, false),
        ] {
            assert_eq!(fitted(&[vec![], vec![8_000, code]]), has, "{code}");
        }
        assert!(!fitted(&[]));
    }

    /// **Every weight has its mark, and the mark is its tonnes** (the patch
    /// notes' table): the bounds are where a twentieth and a twenty-fifth of
    /// the weight round up.
    #[test]
    fn a_mark_is_the_equipments_own_tonnes() {
        for tonnage in (20..=100).step_by(5) {
            for (clan, part) in [(false, 20), (true, 25)] {
                let tonnes = ((tonnage * 100 / part) + 50) / 100;
                assert_eq!(
                    i32::from(tier(tonnage, clan).mark),
                    tonnes.max(1),
                    "{tonnage} t, Clan {clan}"
                );
            }
        }
        assert_eq!(tier(95, true).speed, 1.185);
        assert_eq!(tier(95, false).speed, 1.20);
        assert_eq!(tier(50, false).damage, (1.98, 2.42));
        assert_eq!(online_leg(95), 40.0);
        assert_eq!((online_leg(20), online_leg(100)), (8.0, 42.0));
    }

    /// **The gauge keeps the clock**: full in ten seconds, three quarters in
    /// seven and a half, empty again in fifty.
    #[test]
    fn the_gauge_fills_in_ten_seconds_and_drains_in_fifty() {
        const TICK: f32 = 5_494.0e-6;
        let near = |ticks: i32, seconds: f32| (ticks as f32 * TICK - seconds).abs() < 0.02;
        assert!(near(FULL_CHARGE / CHARGE_A_TICK, 10.0));
        assert!(near(THRESHOLD / CHARGE_A_TICK, 7.5));
        assert!(near(FULL_CHARGE, 50.0));
        assert!(near(DAMAGE_TICKS, 0.5));
        assert!((THRESHOLD as f32 / FULL_CHARGE as f32 - 0.75).abs() < 1e-4);
    }

    /// One slot of it lost and it is gone; a Mech that never had one has
    /// none.
    #[test]
    fn a_masc_is_whole_or_gone() {
        let built = vec![vec![7_000, 7_000], vec![8_001], vec![7_000]];
        assert!(intact(&built, &built));
        assert!(!intact(&built, &[vec![7_000], vec![8_001], vec![7_000]]));
        assert!(!intact(&built, &[vec![7_000, 7_000], vec![8_001], vec![]]));
        assert!(!intact(&[vec![8_001]], &[vec![8_001]]));
    }

    /// **One entry of the original's 127 fails the roll**, so a malfunction
    /// comes about once in 127 rolls however the cursor stands.
    #[test]
    fn one_draw_in_the_table_is_a_malfunction() {
        let mut random = crate::random::ClassicRandom::new();
        let fails = (0..crate::random::TABLE_LEN)
            .filter(|_| random.modulo(ROLL_BOUND) == ROLL_FAILS_ON)
            .count();
        assert_eq!(fails, 1);
    }
}
