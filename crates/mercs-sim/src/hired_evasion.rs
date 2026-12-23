//! **How a hired fighter gets away from what shoots at him** (`RULE` version
//! 150, ADR 0322; Enhanced's column,
//! [`crate::hired_fighter::HiredConduct::Evades`]).
//!
//! He answers an aircraft or a DropShip that comes after him
//! ([`crate::hired_fighter::Defence`]), and nothing else. From anything else
//! that shoots at him, and from a craft he is not answering at that moment,
//! he gets away: he climbs, turns from it and weaves, and once nothing has
//! shot at him for a while he comes back to his circle and height. Sent by
//! the player he does none of this, and while he gets away from a Mech he
//! answers no craft.
//!
//! - **What shoots at him** is what the simulation knows
//!   (`MissionRuntime::step_hired_evasion`): an actor of another side
//!   attacking him within its guns' reach, one whose shot in the air will
//!   pass near him, and one whose blow has landed.
//! - **Height does the most.** An AI actor opens fire inside 350 m, measured
//!   up as well as along, and raises its guns 45 degrees: at [`CLIMB`] over
//!   his own height one under him neither comes within it nor can aim at him.
//! - **He never leaves the player for good**: at [`LIMIT`] from him he turns
//!   along it, and past it back in. From a craft alone he gets away toward the
//!   player ([`CRAFT_LIMIT`]), beside whom he answers it.

use mercs_maths::Maths;

/// How much higher than his own height he climbs, world units: 350 m, so
/// 395 m over the ground, and over the 350 m an AI actor opens fire inside.
pub const CLIMB: f32 = 35_000.0;

/// How far from the player he goes, world units: 800 m, as far as he goes
/// after a craft ([`crate::hired_fighter::LEASH`]).
pub const LIMIT: f32 = crate::hired_fighter::LEASH;

/// The band before a limit he turns along it in, and past it the one he
/// turns back in within, world units: 100 m.
pub const BAND: f32 = 10_000.0;

/// How far from the player he goes from a craft alone, world units: 400 m, so
/// that he comes back to where he answers it
/// ([`crate::hired_fighter::BACK_WITHIN`]) and is not kept out by it.
pub const CRAFT_LIMIT: f32 = crate::hired_fighter::BACK_WITHIN - BAND;

/// How far to either side of his way out he weaves, degrees.
pub const WEAVE: f32 = 40.0;

/// How long he holds each side, ticks: three seconds.
pub const WEAVE_TICKS: i32 = 543;

/// How long nothing must have shot at him before he comes back, ticks: five
/// seconds.
pub const QUIET_TICKS: i32 = 905;

/// How near him a shot in the air must pass to count, world units: 30 m.
pub const NEAR_SHOT: f32 = 3_000.0;

/// How far ahead a shot's way is read, ticks: a second.
pub const SHOT_AHEAD: f32 = 181.0;

/// Nearer than this everything that shoots at him turns him alike, world
/// units: 50 m.
const NEAREST: f32 = 5_000.0;

/// One that shoots at him.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Threat {
    /// The way from it to him, in plan.
    pub out: (f32, f32),
    /// Whether it is an aircraft or a DropShip, which he may answer.
    pub craft: bool,
}

/// **One hired fighter's evasion.**
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Evasion {
    /// Ticks left until he comes back; 0 while he is not getting away.
    left: i32,
    /// How long he has been at it, ticks: his weave's clock.
    clock: i32,
    /// Who struck him since the last tick, by its shots' source.
    pub struck_by: Option<u32>,
    /// Whether something he never answers has shot at him since he began: he
    /// answers no craft until he is done with it.
    pub from_others: bool,
    /// The heading he gets away on, degrees.
    pub heading: Option<f32>,
}

impl Evasion {
    /// How much higher he is to fly now, world units.
    #[must_use]
    pub fn climb(&self) -> f32 {
        if self.heading.is_some() { CLIMB } else { 0.0 }
    }

    /// **One tick of it**: `from` the player to him in plan, `heading` his,
    /// and `threats` what shoots at him.
    pub fn step(&mut self, from: (f32, f32), heading: f32, threats: &[Threat]) {
        self.struck_by = None;
        if !threats.is_empty() {
            self.left = QUIET_TICKS;
        }
        if self.left <= 0 {
            *self = Self::default();
            return;
        }
        self.left -= 1;
        self.from_others |= threats.iter().any(|threat| !threat.craft);
        let side = if (self.clock / WEAVE_TICKS) % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        self.clock += 1;
        // Nothing at him this moment: on the way he was going.
        let last = self.heading.unwrap_or(heading);
        let limit = if self.from_others { LIMIT } else { CRAFT_LIMIT };
        self.heading = Some(way_out(from, last, threats, side, limit));
    }
}

/// `degrees` as a turn, -180 to 180.
fn signed(degrees: f32) -> f32 {
    (degrees + 540.0).rem_euclid(360.0) - 180.0
}

/// **The heading that takes him away from `threats`**, the nearest the most,
/// off to `side` of it, and held inside `limit` of the player; `from` is the
/// player to him, and `last` stands where nothing turns him.
#[must_use]
pub fn way_out(from: (f32, f32), last: f32, threats: &[Threat], side: f32, limit: f32) -> f32 {
    let push = threats.iter().fold((0.0, 0.0), |sum: (f32, f32), threat| {
        let (x, z) = threat.out;
        let far = x.hypotenuse(z).max(NEAREST);
        (sum.0 + x / (far * far), sum.1 + z / (far * far))
    });
    let wanted = if push.0.hypotenuse(push.1) > 1.0e-7 {
        push.0.arctangent2(push.1).to_degrees() + side * WEAVE
    } else {
        last
    };
    let far = from.0.hypotenuse(from.1);
    if far <= limit - BAND {
        return wanted.rem_euclid(360.0);
    }
    let home = from.0.arctangent2(from.1).to_degrees() + 180.0;
    if far > limit + BAND {
        return (home + side * WEAVE).rem_euclid(360.0);
    }
    let widest = 90.0 + 90.0 * (limit - far) / BAND;
    let widest = widest.max(WEAVE);
    (home + signed(wanted - home).clamp(-widest, widest)).rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 16.5 units a tick, 30 m a second.
    const SPEED: f32 = 16.5;

    fn at_him(out: (f32, f32)) -> Threat {
        Threat { out, craft: false }
    }

    /// From a Mech close by he heads away from it, now to one side and now to
    /// the other; at the limit he goes no farther out, and past it back in.
    #[test]
    fn he_heads_away_and_is_held_inside_the_limit() {
        let north = [at_him((0.0, -10_000.0))];
        let one = way_out((0.0, -10_000.0), 0.0, &north, 1.0, LIMIT);
        let other = way_out((0.0, -10_000.0), 0.0, &north, -1.0, LIMIT);
        assert!((one - 180.0 - WEAVE).abs() < 0.01, "{one}");
        assert!((other - 180.0 + WEAVE).abs() < 0.01, "{other}");
        for side in [1.0, -1.0] {
            let at_it = way_out((0.0, -LIMIT), 0.0, &north, side, LIMIT);
            assert!(signed(at_it).abs() <= 90.01, "{at_it}");
            let past = way_out((0.0, -LIMIT - 2.0 * BAND), 0.0, &north, side, LIMIT);
            assert!(signed(past).abs() <= WEAVE + 0.01, "{past}");
        }
    }

    /// **Hunted for five minutes, he is never far past the limit, and let go
    /// he is done with it**: a Mech walks after him as fast as one does, from
    /// each side, the player standing and walking.
    #[test]
    fn hunted_for_minutes_he_never_leaves_the_player() {
        for walk in [0.0, 6.0] {
            for (hx, hz) in [
                (20_000.0f32, 0.0f32),
                (-15_000.0, 30_000.0),
                (0.0, -40_000.0),
            ] {
                let mut evasion = Evasion::default();
                let (mut x, mut z, mut heading) = (0.0f32, 25_000.0f32, 90.0f32);
                let (mut hx, mut hz, mut player) = (hx, hz, 0.0f32);
                let mut farthest = 0.0f32;
                for _ in 0..300 * 181 {
                    evasion.step((x, z - player), heading, &[at_him((x - hx, z - hz))]);
                    let wanted = evasion.heading.expect("he gets away");
                    heading += signed(wanted - heading).clamp(-60.0 / 181.0, 60.0 / 181.0);
                    let h = heading.to_radians();
                    x += SPEED * h.sine();
                    z += SPEED * h.cosine();
                    let far = (x - hx).hypotenuse(z - hz).max(1.0);
                    hx += 11.0 * (x - hx) / far;
                    hz += 11.0 * (z - hz) / far;
                    player += walk;
                    farthest = farthest.max(x.hypotenuse(z - player));
                }
                assert!(farthest < LIMIT + 2.0 * BAND, "walk {walk}: {farthest}");
                for _ in 0..QUIET_TICKS {
                    evasion.step((x, z - player), heading, &[]);
                }
                assert_eq!(evasion, Evasion::default());
            }
        }
    }

    /// While a Mech is what he gets away from he answers no craft; from a
    /// craft alone he may.
    #[test]
    fn it_says_what_he_gets_away_from() {
        let mut evasion = Evasion::default();
        let craft = Threat {
            craft: true,
            ..at_him((0.0, 10_000.0))
        };
        evasion.step((0.0, 0.0), 0.0, &[craft]);
        assert!(evasion.heading.is_some() && !evasion.from_others);
        evasion.step((0.0, 0.0), 0.0, &[craft, at_him((9_000.0, 0.0))]);
        evasion.step((0.0, 0.0), 0.0, &[craft]);
        assert!(evasion.from_others, "until he is done with it");
    }

    /// **From a craft alone he makes for the player**: 700 m off, the craft
    /// between them, he heads in past it and not farther out.
    #[test]
    fn from_a_craft_alone_he_makes_for_the_player() {
        for (craft, inward) in [(true, true), (false, false)] {
            let mut evasion = Evasion::default();
            let threat = Threat {
                out: (0.0, 20_000.0),
                craft,
            };
            evasion.step((0.0, 65_000.0), 0.0, &[threat]);
            let heading = evasion.heading.expect("he gets away");
            assert_eq!(signed(heading - 180.0).abs() < 90.0, inward, "{heading}");
        }
    }
}
