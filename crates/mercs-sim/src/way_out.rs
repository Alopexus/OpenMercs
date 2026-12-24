//! **An AI ground actor that drives and gets nowhere backs off and goes
//! round** (`RULE` 157, ADR 0331; the report: `iva1scn1`'s Savannah Masters
//! "still sometimes get stuck on the relief hills").
//!
//! **What was measured** (`mercs-session`'s `way_out` tests; ten starts,
//! ten minutes each, the relief on and off):
//!
//! - **The unstick drives a hovercraft on into what holds it.** Arm 10
//!   backs away by the reverse byte, which a Mech's walk cycle turns into
//!   its reverse gait (`RULE` 130, [`crate::ai_backoff`]). A hovercraft has
//!   no walk cycle, so in the original it never reverses, and here neither:
//!   it presses on at full throttle for the arm's eight seconds, with the
//!   avoidance off because the byte is set.
//! - **A slope its avoidance takes for ground.** It goes round only a face
//!   past 40 degrees. A hovercraft is low and wide, and meets a gentler one
//!   before it can rise onto it (12.3 degrees for a Savannah Master, over 45
//!   for a Mech). The contact is ground's: the step is cut short, the speed
//!   kept and no collision counted, so nothing forces the unstick, and it
//!   creeps along the hill. In `target` nothing else can free it: the unstick
//!   is `attack`'s alone.
//!
//! **The rule** ([`WayOut::BacksOff`], Enhanced's column), for every AI
//! actor that drives over the ground, whatever its state: one that has been
//! told to drive for [`PRESSED_TICKS`] and made less than [`MADE`] of the way
//! its drive commands backs straight off at full throttle for [`BACK_TICKS`]
//! (one that was reversing drives forward instead: the wall is behind it),
//! then drives [`Leg::Round`] on a heading turned off the one it pressed
//! along, to the side it was already creeping to. Pressed again soon after,
//! it goes round for longer; pressed on the way round, it tries the other
//! side. Then its orders have it back. **Legs only, over the tick's
//! integration**, as the wreck-clearance rule's are (ADR 0036): its state,
//! its targets, its aim and its fire are untouched. No random number is
//! drawn.
//!
//! [`WayOut::Presses`] is the recovered behaviour: Classic's column and
//! every recording made before version 157. `MERCS_WAY_OUT=presses|backs-off`.

use crate::movement::Vector3;
use mercs_maths::Maths;

/// **What an AI ground actor does that drives and gets nowhere.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WayOut {
    /// It presses on until its orders or its manoeuvre change: Classic's
    /// column, and every recording made before `RULE` version 157.
    #[default]
    Presses,
    /// It backs off and goes round: Enhanced's column.
    BacksOff,
}

/// Less of the commanded way than this is getting nowhere.
pub const MADE: f32 = 0.15;
/// How long it presses before it backs off, ticks: three seconds.
pub const PRESSED_TICKS: i32 = 543;
/// **Shaken where it stands** (thrown back by what it presses on, and at it
/// again) it makes some way and gets nowhere: over this long, ticks, less
/// than [`SHAKEN`] of its way from where it began, and turned less than
/// [`SHAKEN_TURN`] degrees, is pressed too. One that circles turns more.
pub const SHAKEN_TICKS: i32 = 905;
pub const SHAKEN: f32 = 0.05;
pub const SHAKEN_TURN: f32 = 90.0;
/// How long it backs off, ticks: a second and a half.
pub const BACK_TICKS: i32 = 272;
/// How long it goes round, ticks, the first time: three seconds; and as much
/// again each further time, up to [`LONGEST_ROUND`] times it.
pub const ROUND_TICKS: i32 = 543;
pub const LONGEST_ROUND: i32 = 4;
/// How long after a way round the next press counts as the same wall, ticks:
/// ten seconds.
pub const SAME_WALL_TICKS: i32 = 1_810;
/// How long a way out itself is pressed before it is given up, ticks: a
/// second, and it starts from rest.
pub const GIVE_UP_TICKS: i32 = 180;
/// The heading it goes round on, degrees off the one it pressed along.
pub const ROUND_DEGREES: f32 = 80.0;
/// A drive commanded slower than this, units a tick, is not one that presses.
pub const LEAST_COMMAND: f32 = 0.5;

/// What the way out asks of the legs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Leg {
    /// Straight back at full throttle.
    Back,
    /// On at full throttle toward this heading, degrees.
    Round(f32),
}

/// **One actor's way out**: how long it has pressed, and the leg it is on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Way {
    /// Ticks it has pressed, less those it has moved.
    pressed: i32,
    /// Where it started to press.
    from: Vector3,
    /// Where it stood last tick.
    at: Option<Vector3>,
    leg: Option<Leg>,
    /// The tick the leg ends on.
    until: i32,
    /// The heading it pressed along, and the side it goes round, 1 or -1.
    heading: f32,
    side: f32,
    /// The stretch it is judged over for being shaken: its ticks, where it
    /// began, the way its drive commanded, and the degrees it turned.
    stretch: i32,
    began: Vector3,
    way: f32,
    turned: f32,
    faced: f32,
    /// How many times it has gone round this wall, and until when the next
    /// is counted as the same.
    times: i32,
    same_wall_until: i32,
}

impl Way {
    /// Whether it is on its way out.
    #[must_use]
    pub fn leg(&self) -> Option<Leg> {
        self.leg
    }

    /// **One tick**: `at` where the actor stands after the last, `heading`
    /// the way it faces, `commanded` the speed its drive asked for on the
    /// last tick (units a tick, under 0 in reverse; 0 where it was not told
    /// to drive, or cannot). Returns the leg to drive this tick.
    pub fn step(&mut self, tick: i32, at: Vector3, heading: f32, commanded: f32) -> Option<Leg> {
        let reversing = commanded < 0.0;
        let commanded = commanded.abs();
        let last = self.at.replace(at).unwrap_or(at);
        let made = (at.x - last.x).hypotenuse(at.z - last.z);
        if commanded < LEAST_COMMAND {
            self.pressed = 0;
        } else if made < MADE * commanded {
            if self.pressed == 0 {
                self.from = last;
            }
            self.pressed += 1;
        } else {
            // Shaken loose for a moment, it is still there; driving, it
            // forgets the wall as fast as it learnt it.
            self.pressed = (self.pressed - 2).max(0);
        }
        if self.shaken(at, heading, commanded) {
            self.from = self.began;
            self.pressed = PRESSED_TICKS;
        }
        match self.leg {
            None if self.pressed >= PRESSED_TICKS => {
                if tick >= self.same_wall_until {
                    self.times = 0;
                    self.side = self.creeping(at, heading);
                }
                self.heading = heading;
                if reversing {
                    self.ahead(tick);
                } else {
                    self.back(tick);
                }
            }
            None => {}
            Some(Leg::Back) if tick >= self.until || self.pressed >= GIVE_UP_TICKS => {
                self.pressed = 0;
                self.times += 1;
                self.leg = Some(Leg::Round(
                    (self.heading + self.side * ROUND_DEGREES).rem_euclid(360.0),
                ));
                self.until = tick + ROUND_TICKS * self.times.min(LONGEST_ROUND);
            }
            Some(Leg::Round(_)) if self.pressed >= GIVE_UP_TICKS => {
                self.side = -self.side;
                self.back(tick);
            }
            Some(Leg::Round(_)) if tick >= self.until => {
                self.pressed = 0;
                self.leg = None;
                self.same_wall_until = tick + SAME_WALL_TICKS;
            }
            Some(_) => {}
        }
        self.leg
    }

    /// Whether the stretch that ends on this tick was all shaking.
    fn shaken(&mut self, at: Vector3, heading: f32, commanded: f32) -> bool {
        if commanded < LEAST_COMMAND || self.leg.is_some() || self.stretch == 0 {
            (self.stretch, self.began, self.way, self.turned) = (0, at, 0.0, 0.0);
        } else {
            self.way += commanded;
            self.turned += ((heading - self.faced + 180.0).rem_euclid(360.0) - 180.0).abs();
        }
        self.faced = heading;
        self.stretch += 1;
        if self.stretch <= SHAKEN_TICKS {
            return false;
        }
        self.stretch = 0;
        let far = (at.x - self.began.x).hypotenuse(at.z - self.began.z);
        far < SHAKEN * self.way && self.turned < SHAKEN_TURN
    }

    fn back(&mut self, tick: i32) {
        self.pressed = 0;
        self.leg = Some(Leg::Back);
        self.until = tick + BACK_TICKS;
    }

    /// **What holds it is behind it** (a Mech's own unstick reverses, `RULE`
    /// 130, and backs it against a wall): it drives on the way it faces for
    /// as long as it would have backed off.
    fn ahead(&mut self, tick: i32) {
        self.pressed = 0;
        self.leg = Some(Leg::Round(self.heading.rem_euclid(360.0)));
        self.until = tick + BACK_TICKS;
    }

    /// The side it crept to while it pressed: 1 to a greater heading, -1 to
    /// a lesser.
    fn creeping(&self, at: Vector3, heading: f32) -> f32 {
        let (sin, cos) = heading.to_radians().sine_cosine();
        let across = (at.x - self.from.x) * cos - (at.z - self.from.z) * sin;
        if across < 0.0 { -1.0 } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEED: f32 = 20.0;

    /// An actor at `speed` units a tick against a wall along `x` at `z = 0`,
    /// which it cannot pass and slides along as its heading has it; `corner`
    /// closes the wall's greater `x`. Returns the ticks it was held, and
    /// where it ended.
    fn against(rule: WayOut, ticks: i32, heading: f32, corner: f32) -> (i32, Vector3, Vec<Leg>) {
        let mut way = Way::default();
        let mut at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: -2_000.0,
        };
        let (mut faces, mut held, mut legs) = (heading, 0, Vec::new());
        for tick in 0..ticks {
            let leg = (rule == WayOut::BacksOff)
                .then(|| way.step(tick, at, faces, SPEED))
                .flatten();
            if let Some(leg) = leg
                && legs.last() != Some(&leg)
            {
                legs.push(leg);
            }
            // Its orders turn it back to the wall; a leg turns it off.
            let (toward, speed) = match leg {
                Some(Leg::Back) => (faces, -0.5 * SPEED),
                Some(Leg::Round(way)) => (way, SPEED),
                None => (heading, SPEED),
            };
            let error = (toward - faces + 180.0).rem_euclid(360.0) - 180.0;
            faces += error.clamp(-0.5, 0.5);
            let (sin, cos) = faces.to_radians().sine_cosine();
            let to = Vector3 {
                x: at.x + sin * speed,
                y: 0.0,
                z: at.z + cos * speed,
            };
            held += i32::from(to.z > 0.0 && (to.x - at.x).abs() < MADE * SPEED);
            at = Vector3 {
                x: to.x.min(corner),
                z: to.z.min(0.0),
                ..to
            };
        }
        (held, at, legs)
    }

    /// **Held against a wall it backs off and goes round to the side it was
    /// creeping to, further each time**; before, it stands there for good.
    #[test]
    fn it_backs_off_and_goes_round_the_side_it_crept_to() {
        for (heading, side) in [(3.0, 1.0), (-3.0, -1.0)] {
            let (held, at, legs) = against(WayOut::BacksOff, 10_000, heading, f32::INFINITY);
            let (before, stood, none) = against(WayOut::Presses, 10_000, heading, f32::INFINITY);
            assert!(none.is_empty() && before > 9_800, "{before}");
            assert!(held < 3_500, "{held} of {before}");
            assert_eq!(legs[0], Leg::Back);
            let round = (heading + side * ROUND_DEGREES).rem_euclid(360.0);
            assert_eq!(legs[1], Leg::Round(round));
            assert!(at.x * side > 2.0 * stood.x * side, "{at:?} {stood:?}");
        }
    }

    /// **Backed against a wall by its own unstick, it drives off it**, the
    /// way it faces and no further back (`sol1scn1`'s third champion kept
    /// to his cave's back wall for two minutes).
    #[test]
    fn reversing_into_a_wall_it_drives_forward() {
        let mut way = Way::default();
        let at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let legs: Vec<_> = (0..PRESSED_TICKS + GIVE_UP_TICKS - 2)
            .map(|tick| way.step(tick, at, 176.0, -0.5 * SPEED))
            .collect();
        let first = legs.iter().flatten().next();
        assert_eq!(first, Some(&Leg::Round(176.0)));
        assert!(!legs.contains(&Some(Leg::Back)));
    }

    /// **A corner that holds it on the way round turns it to the other
    /// side.**
    #[test]
    fn a_corner_turns_it_to_the_other_side() {
        let (_, at, legs) = against(WayOut::BacksOff, 10_000, 3.0, 3_000.0);
        assert!(at.x < -5_000.0, "{at:?}");
        let rounds: Vec<_> = legs.iter().filter(|l| **l != Leg::Back).collect();
        assert_ne!(rounds[0], rounds[1], "{legs:?}");
    }

    /// **Thrown back and at it again it backs off too**, though it is never
    /// still.
    #[test]
    fn one_shaken_where_it_stands_backs_off() {
        let mut way = Way::default();
        let legs = (0..2_000).map(|tick| {
            let at = Vector3 {
                x: (tick % 40 - 20_i32).abs() as f32 * 0.5 * SPEED,
                ..Vector3::default()
            };
            way.step(tick, at, 90.0, SPEED)
        });
        let first = legs.enumerate().find_map(|(tick, leg)| leg.map(|_| tick));
        assert_eq!(first, Some(SHAKEN_TICKS as usize));
    }

    /// **One that gets on is never touched**: driving, turning in a circle,
    /// creeping at the speed it was told to, or standing.
    #[test]
    fn one_that_gets_on_is_left_alone() {
        for (speed, turn) in [(20.0, 0.0), (20.0, 1.0), (0.8, 0.0), (0.0, 0.0)] {
            let (mut way, mut at, mut heading) = (Way::default(), Vector3::default(), 0.0f32);
            for tick in 0..5_000 {
                assert_eq!(way.step(tick, at, heading, speed), None);
                heading += turn;
                let (sin, cos) = heading.to_radians().sine_cosine();
                at.x += sin * speed;
                at.z += cos * speed;
            }
        }
    }
}
