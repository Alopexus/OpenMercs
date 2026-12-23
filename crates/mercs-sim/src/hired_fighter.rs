//! **A hired aerotech pilot's fighter over the ground** (`RULE` version 149,
//! ADR 0321; Enhanced's column, and Classic's from 150; the owner, 23
//! December 2026: "Build the original's fighter with its faults fixed, single
//! player first").
//!
//! **What both builds do.** The shell seats the support pilot assigned to a
//! mission as a class 2 craft at formation slot 4 of the player's group
//! (`docs/behavior/hired-aerotechs.md`). A class 2 craft's height is its
//! chassis's first `MGEO` value, 45 m for all eight fighters, **over the
//! map's zero** (`0x10039817`), so on a map whose ground stands higher he
//! flies inside it.
//!
//! **The correction**: his height is held over the ground under him instead.
//! What moves is [`crate::mech::MechState::craft_lift`], the height his
//! class's rule and the floor he is held up by are both raised by, so the
//! rule itself is untouched and at a lift of 0 he flies as the original's.
//!
//! - **The lift he wants** ([`lift_over`]) is the ground's height round him:
//!   the middle one of the tops at his place and at eight points 150 m out,
//!   so a plateau or a valley raises or lowers him and one tower does not.
//!   Where something ahead along his course or beside him stands higher, it
//!   is the lift from which an ordinary climb still clears it, so he starts
//!   up for a cliff as he comes to it and not before.
//! - **He is eased toward it** ([`Fighter::step`]): he climbs as steeply as he
//!   must, sinks gently, and his vertical speed itself changes gradually.
//!
//! Over a void (ground far below the player's own, off the edge of spa1's and
//! spa2's decks) the ground is the player's, where he last stood.
//!
//! **Beside the player he circles** ([`circle`]). Both builds send a following
//! craft at the player and never slow it, so it reaches him and then turns
//! about over his head, 20 m out, for as long as he stands. Within
//! [`Orbit::reach`] of him the fighter flies round him instead, at full
//! speed, 250 m out, and goes on so while he walks.
//!
//! **He goes round a craft in the air** ([`round_craft`]): one hanging over
//! him is no ground of his to climb over. `spa2scn1`'s carrier, 800 m long
//! over the station's deck, threw him about where he rose into its keel.
//!
//! **He leaves the player only when he is sent.** A lancemate turns on whoever
//! aims at him, and the rules' way back from a strike names the leader's
//! selector, which reads as world slot 1. Both took him off the player on
//! `wol2scn1`; `MissionRuntime::keep_hired_fighter_on_the_player` holds him.
//!
//! **Under Enhanced he answers a craft that comes after him** ([`Defence`],
//! `RULE` version 150, ADR 0322): an aircraft or a DropShip, never a Mech, a
//! vehicle or a turret. He does not chase it, and the player's two orders
//! come before it. Under Classic he does not ([`HiredConduct`]). **From
//! anything else that shoots at him he gets away** ([`crate::hired_evasion`]),
//! unless the player sent him.
//!
//! His two orders and his guns are every AI actor's.

use crate::hired_evasion::Evasion;
use crate::movement::Vector3;
use mercs_maths::Maths;

/// **Whether a hired aerotech pilot flies** (`RULE` version 149).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HiredFighter {
    /// He stays behind: every recording made before version 149, and Classic's
    /// column at it.
    #[default]
    Absent,
    /// He flies: both columns.
    Flown,
}

/// **What he does while he has no order** (`RULE` version 150, ADR 0322).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HiredConduct {
    /// He circles the player and answers nobody: `RULE` version 149's, and
    /// Classic's column.
    #[default]
    Escort,
    /// He circles the player and answers an aircraft or a DropShip that comes
    /// after him ([`Defence`]).
    Defends,
    /// He flies at the player and turns about over his head, as both builds'
    /// follower does, and answers nobody.
    Direct,
    /// He answers as [`Self::Defends`] does, and gets away from anything else
    /// that shoots at him ([`crate::hired_evasion`]): Enhanced's column.
    Evades,
}

impl HiredConduct {
    /// Whether he answers a craft that comes after him.
    #[must_use]
    pub fn answers(self) -> bool {
        matches!(self, Self::Defends | Self::Evades)
    }
}

/// **The fighter he flies** (`RULE` version 150, ADR 0322). Every pilot's
/// configuration is the same `aro00std`, and the original's launch finds the
/// chassis by its first three letters, which is the Stuka's row for all of
/// them; the one each is said to fly is only in his record's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HiredModel {
    /// The Stuka, whoever flies, and his hits spread over his eight sections
    /// wherever they land: every recording made before version 150.
    #[default]
    Stuka,
    /// The one his record names, with its own box, parts and muzzles: struck
    /// where he is hit, he comes apart in his own pieces. Both columns.
    Own,
}

/// **How far he keeps from what he may touch, whichever fighter he flies**,
/// world units: 15.5 m, the radius the Stuka's chassis and five of the others
/// author. The Thrush's and the Sholagar's author 40 m, the two smallest,
/// which is more than his clearance over a roof.
pub const COLLISION_RADIUS: f32 = 1_550.0;

/// How near a craft after him must be for him to answer it, world units:
/// 500 m. An AI actor opens fire inside 350 m.
pub const ANSWER_WITHIN: f32 = 50_000.0;

/// How far from the player he goes after one, and is when he answers one at
/// all, world units: 800 m. On his way in, 2 km behind, he flies on: turning
/// on `gra2scn1`'s DropShip there brought him down at the 41st second and
/// not the 48th.
pub const LEASH: f32 = 80_000.0;

/// How near the player he must be back before he answers another, once he
/// has broken off for the distance, world units: 500 m.
pub const BACK_WITHIN: f32 = 50_000.0;

/// How long a craft may have let him go before he lets it go, ticks: three
/// seconds.
pub const LET_GO_TICKS: i32 = 543;

/// What keeps him from answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kept {
    #[default]
    No,
    /// He broke off for the distance, and is on his way back.
    TooFar,
    /// The player called him back: until nothing is after him.
    Recalled,
}

/// **How he defends himself**: the craft he has turned on by himself, if any.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Defence {
    /// Its handle.
    pub answering: Option<u16>,
    /// How long it has not been after him, ticks.
    quiet: i32,
    pub kept: Kept,
}

/// What [`Defence::step`] asks of him.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// He goes on as he is.
    Stay,
    /// He turns on this craft.
    Answer(u16),
    /// He goes back to the player.
    Return,
}

impl Defence {
    /// **One tick of it**, he being on no order of the player's: `after` is
    /// the nearest craft after him within [`ANSWER_WITHIN`], `still` whether
    /// the one he is answering is after him yet, and `apart` how far the
    /// player is.
    pub fn step(&mut self, after: Option<u16>, still: bool, apart: f32) -> Turn {
        if self.answering.is_some() {
            self.quiet = if still { 0 } else { self.quiet + 1 };
            let far = apart > LEASH;
            if far || self.quiet > LET_GO_TICKS {
                self.answering = None;
                self.kept = if far { Kept::TooFar } else { Kept::No };
                return Turn::Return;
            }
            return Turn::Stay;
        }
        let over = match self.kept {
            Kept::No => true,
            Kept::TooFar => apart <= BACK_WITHIN,
            Kept::Recalled => after.is_none(),
        };
        if over {
            self.kept = Kept::No;
        }
        match after {
            Some(craft) if over && apart <= LEASH => {
                self.answering = Some(craft);
                self.quiet = 0;
                Turn::Answer(craft)
            }
            _ => Turn::Stay,
        }
    }

    /// **The player has given him an order**: it stands over his own answer,
    /// and called back, he leaves whatever is after him alone.
    pub fn ordered(&mut self, back: bool) {
        *self = Self {
            kept: if back { Kept::Recalled } else { Kept::No },
            ..Self::default()
        };
    }
}

/// How far over a top he passes it at the least, world units: 25 m, his
/// collision radius (15.5 m) and room.
pub const CLEARANCE: f32 = 2_500.0;

/// What a climb is begun earlier by, world units, for the time his vertical
/// speed takes to come: 10 m.
pub const EARLY: f32 = 1_000.0;

/// The ring the ground round him is read on, world units: 150 m.
pub const RING: f32 = 15_000.0;

/// The spacing of the points ahead of him, world units: 20 m.
pub const AHEAD_STEP: f32 = 2_000.0;

/// How many points ahead of him are read: 600 m.
pub const AHEAD_POINTS: usize = 30;

/// How far to either side of his course they are read too, world units: his
/// collision radius.
pub const AHEAD_SIDE: f32 = 1_550.0;

/// How far from him the ground is read at all, world units.
pub const REACH: f32 = AHEAD_STEP * AHEAD_POINTS as f32 + AHEAD_SIDE;

/// How often the ground is read, ticks: ten times a second.
pub const LOOK_TICKS: i32 = 18;

/// The slope he plans a climb at: 20 degrees.
pub const CLIMB_SLOPE: f32 = 0.36;

/// The steepest he climbs, as a share of his speed: 45 degrees.
pub const STEEP_SLOPE: f32 = 1.0;

/// The steepest he sinks: ten degrees, the class 8 controller's own attitude.
pub const SINK_SLOPE: f32 = 0.176;

/// How much his vertical speed may change in a tick, as a share of his speed.
pub const EASE: f32 = 0.003;

/// Ground this far below the player's is a void, world units: 400 m.
pub const VOID: f32 = 40_000.0;

/// One hired fighter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fighter {
    /// His AI slot.
    pub slot: usize,
    /// His lift now, world units; `None` before his first look, which puts
    /// him at the lift he wants.
    pub lift: Option<f32>,
    /// How fast his lift changes, units a tick.
    pub rise: f32,
    /// The lift he wants, as last read, and the ticks until it is read again.
    pub wanted: f32,
    pub look_in: i32,
    /// The height of the ground the player last stood on.
    pub home: Option<f32>,
    /// What he does while he has no order.
    pub conduct: HiredConduct,
    /// The fighter he flies.
    pub model: HiredModel,
    /// The craft he answers by himself, where he [`HiredConduct::answers`].
    pub defence: Defence,
    /// His way out from what shoots at him, under [`HiredConduct::Evades`].
    pub evasion: Evasion,
}

impl Fighter {
    /// The fighter in AI slot `slot`, not yet flown.
    #[must_use]
    pub fn new(slot: usize) -> Self {
        Self {
            slot,
            lift: None,
            rise: 0.0,
            wanted: 0.0,
            look_in: 0,
            home: None,
            conduct: HiredConduct::default(),
            model: HiredModel::default(),
            defence: Defence::default(),
            evasion: Evasion::default(),
        }
    }

    /// **Read the ground**, where it is time to: `read` answers with the lift
    /// he wants ([`lift_over`]).
    pub fn look(&mut self, read: impl FnOnce() -> f32) {
        if self.look_in <= 0 {
            self.wanted = read();
            self.look_in = LOOK_TICKS;
            self.lift.get_or_insert(self.wanted);
        }
        self.look_in -= 1;
    }

    /// **One tick of his height**, at `speed` units a tick: the lift he flies
    /// at.
    pub fn step(&mut self, speed: f32) -> f32 {
        let speed = speed.max(1.0);
        let ease = speed * EASE;
        let from = self.lift.unwrap_or(self.wanted);
        let apart = self.wanted + self.evasion.climb() - from;
        // Slower over the last of it, so that he settles on it and does not
        // pass it: a sink the more so, with the floor under it.
        let rate = if apart > 0.0 {
            (2.0 * ease * apart).sqrt().min(speed * STEEP_SLOPE)
        } else {
            -(ease * -apart).sqrt().min(speed * SINK_SLOPE)
        };
        self.rise += (rate - self.rise).clamp(-ease, ease);
        let lift = (from + self.rise).max(0.0);
        self.rise = lift - from;
        self.lift = Some(lift);
        lift
    }
}

/// The points round `at` the ground is read at: his place, then eight on the
/// ring.
fn round(at: Vector3) -> [(f32, f32); 9] {
    const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const OUT: [(f32, f32); 9] = [
        (0.0, 0.0),
        (0.0, 1.0),
        (DIAGONAL, DIAGONAL),
        (1.0, 0.0),
        (DIAGONAL, -DIAGONAL),
        (0.0, -1.0),
        (-DIAGONAL, -DIAGONAL),
        (-1.0, 0.0),
        (-DIAGONAL, DIAGONAL),
    ];
    OUT.map(|(x, z)| (at.x + x * RING, at.z + z * RING))
}

/// **The lift he wants at `at`**, over a `cruise` height (his position less
/// his lift), moving along `course` (a unit vector in plan) at `speed`; `top`
/// is the highest top at a point, and `home` the player's ground, which a
/// void is read as.
#[must_use]
pub fn lift_over(
    at: Vector3,
    cruise: f32,
    course: (f32, f32),
    speed: f32,
    home: f32,
    top: &impl Fn(f32, f32) -> f32,
) -> f32 {
    let top = |x: f32, z: f32| {
        let top = top(x, z);
        if home - top > VOID { home } else { top }
    };
    let around = round(at).map(|(x, z)| top(x, z));
    let ring = around.iter().skip(1).map(|top| (RING, *top));
    let ahead = (1..=AHEAD_POINTS).map(|n| {
        let far = n as f32 * AHEAD_STEP;
        let (x, z) = (at.x + course.0 * far, at.z + course.1 * far);
        let highest = [-AHEAD_SIDE, 0.0, AHEAD_SIDE]
            .map(|side| top(x + course.1 * side, z - course.0 * side))
            .into_iter()
            .fold(f32::NEG_INFINITY, f32::max);
        (far, highest)
    });
    // The lift a planned climb clears each from: a top may start anywhere
    // since the point before it, and he flies on until the ground is read
    // again.
    let needed = std::iter::once((0.0, around[0]))
        .chain(ring)
        .chain(ahead)
        .map(|(far, top)| {
            let left = (far - AHEAD_STEP - speed * LOOK_TICKS as f32).max(0.0);
            top + CLEARANCE + EARLY - cruise - CLIMB_SLOPE * left
        })
        .fold(0.0, f32::max);
    let mut sorted = around;
    sorted.sort_by(f32::total_cmp);
    sorted[4].max(needed)
}

/// **The circle he flies round the player**, for his full speed in units a
/// tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    pub radius: f32,
}

impl Orbit {
    /// 250 m at the archive's own gravity: a waiting fighter's circle
    /// ([`crate::craft_patrol::radius_for`]) and a quarter more, so that a
    /// faster craft on a light world turns no harder.
    #[must_use]
    pub fn for_speed(speed: f32) -> Self {
        Self {
            radius: crate::craft_patrol::radius_for(speed) * 1.25,
        }
    }

    /// How near the player he takes it up: twice its radius.
    #[must_use]
    pub fn reach(self) -> f32 {
        self.radius * 2.0
    }
}

/// **The heading that flies `orbit`** clockwise round the player, `from` the
/// player to the fighter in plan, degrees: along the circle on it, up to 70
/// degrees in from outside it and out from inside. `None` out of its reach.
#[must_use]
pub fn circle(orbit: Orbit, from: (f32, f32)) -> Option<f32> {
    let far = from.0.hypotenuse(from.1);
    if far > orbit.reach() {
        return None;
    }
    let bearing = if far > 1.0 {
        from.0.arctangent2(from.1).to_degrees()
    } else {
        0.0
    };
    let off = ((far - orbit.radius) / (orbit.radius * 0.5)).clamp(-1.0, 1.0);
    Some((bearing + 90.0 + off * 70.0).rem_euclid(360.0))
}

/// How far from a craft in the air he keeps, world units: 80 m.
pub const CRAFT_ROOM: f32 = 8_000.0;

/// How far over him a craft is still in his way, world units: 150 m.
pub const CRAFT_ABOVE: f32 = 15_000.0;

/// How far ahead of [`CRAFT_ROOM`] he begins to turn from a craft, ticks of
/// his speed: three seconds, as a flight's craft give way
/// ([`crate::craft_spacing::LOOKAHEAD_TICKS`]).
pub const CRAFT_AHEAD: f32 = crate::craft_spacing::LOOKAHEAD_TICKS;

/// **The way out from a craft's box to `at`**, in plan: from the box's
/// nearest point, or from its middle for a place under or over it, and how
/// far that is from the box.
#[must_use]
pub fn out_from(low: Vector3, high: Vector3, at: Vector3) -> ((f32, f32), f32) {
    let off = (
        at.x - at.x.clamp(low.x, high.x),
        at.z - at.z.clamp(low.z, high.z),
    );
    let far = off.0.hypotenuse(off.1);
    if far > 1.0 {
        return (off, far);
    }
    let middle = ((low.x + high.x) * 0.5, (low.z + high.z) * 0.5);
    ((at.x - middle.0, at.z - middle.1), 0.0)
}

/// **The heading that keeps him off a craft in the air**, where `wanted`
/// would take him to it: `out` the way out from it and `far` how far it is
/// ([`out_from`]), `speed` his in units a tick. The nearer it is, the less he
/// may head toward it: not at all at [`CRAFT_ROOM`], and away from it inside
/// that. He turns to the side his `heading` is already on. `None` where
/// `wanted` stands.
#[must_use]
pub fn round_craft(
    wanted: f32,
    heading: f32,
    out: (f32, f32),
    far: f32,
    speed: f32,
) -> Option<f32> {
    let begins = speed * CRAFT_AHEAD;
    if far > CRAFT_ROOM + begins {
        return None;
    }
    let bearing = out.0.arctangent2(out.1).to_degrees();
    let off = |heading: f32| (heading - bearing + 540.0).rem_euclid(360.0) - 180.0;
    let widest = if far > CRAFT_ROOM {
        90.0 + 90.0 * (far - CRAFT_ROOM) / begins.max(1.0)
    } else {
        20.0 + 70.0 * far / CRAFT_ROOM
    };
    (off(wanted).abs() > widest)
        .then(|| (bearing + widest.copysign(off(heading))).rem_euclid(360.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 16.5 units a tick, 30 m a second: the fighter's full speed at 1 g.
    const SPEED: f32 = 16.5;
    const CRUISE: f32 = 4_500.0;

    /// Fly `seconds` along +Z over `top` from a lift of `from`: each tick's
    /// place, height over the zero and lift change.
    fn fly(
        from: Option<f32>,
        seconds: usize,
        top: impl Fn(f32, f32) -> f32,
    ) -> Vec<(f32, f32, f32)> {
        let mut fighter = Fighter::new(0);
        fighter.lift = from;
        let mut z = 0.0;
        let mut out = Vec::new();
        for _ in 0..seconds * 181 {
            let at = Vector3 { x: 0.0, y: 0.0, z };
            fighter.look(|| lift_over(at, CRUISE, (0.0, 1.0), SPEED, 0.0, &top));
            let was = fighter.lift;
            let lift = fighter.step(SPEED);
            z += SPEED;
            out.push((z, CRUISE + lift, was.map_or(0.0, |was| lift - was)));
        }
        out
    }

    /// On the map's own floor he is the original's: 45 m, with no lift.
    #[test]
    fn over_the_floor_he_flies_at_the_originals_height() {
        for (_, height, _) in fly(None, 60, |_, _| 0.0) {
            assert_eq!(height, CRUISE);
        }
    }

    /// **Getting away he climbs, and comes back down after it**, his vertical
    /// speed never jumping.
    #[test]
    fn getting_away_he_climbs_and_comes_back_down() {
        use crate::hired_evasion::{CLIMB, Threat};
        let mut fighter = Fighter::new(0);
        fighter.lift = Some(0.0);
        let at_him = [Threat {
            out: (0.0, 10_000.0),
            craft: false,
        }];
        let (mut before, mut heights) = (0.0f32, Vec::new());
        for second in 0..160 {
            for _ in 0..181 {
                let threats: &[Threat] = if second < 30 { &at_him } else { &[] };
                fighter.evasion.step((0.0, 0.0), 0.0, threats);
                let was = fighter.lift.unwrap();
                let rise = fighter.step(SPEED) - was;
                assert!((rise - before).abs() <= SPEED * EASE + 0.02, "{second}");
                before = rise;
            }
            heights.push(fighter.lift.unwrap());
        }
        assert!((heights[29] - CLIMB).abs() < 200.0, "{}", heights[29]);
        assert!(heights[159] < 200.0, "{}", heights[159]);
    }

    /// He starts at his height over a plateau, not inside it.
    #[test]
    fn over_a_plateau_he_starts_at_his_height_over_it() {
        for (_, height, _) in fly(None, 60, |_, _| 27_000.0) {
            assert!((height - 27_000.0 - CRUISE).abs() < 1.0, "{height}");
        }
    }

    /// **A cliff 100 m high, up and then down**: he is clear of its edge both
    /// ways, never moves faster than he can climb or sink, his vertical speed
    /// never jumps, and he comes to his height over each level.
    #[test]
    fn he_eases_over_a_cliff_without_clipping_it_or_jumping() {
        let top = |_: f32, z: f32| {
            if (200_000.0..500_000.0).contains(&z) {
                10_000.0
            } else {
                0.0
            }
        };
        let flown = fly(None, 300, top);
        let mut before = 0.0;
        for &(z, height, rise) in &flown {
            assert!(height - top(0.0, z) >= CLEARANCE - 1.0, "{z}: {height}");
            assert!(rise.abs() <= SPEED * STEEP_SLOPE, "{z}: {rise}");
            assert!(rise >= -SPEED * SINK_SLOPE - 0.01, "{z}: {rise}");
            assert!(
                (rise - before).abs() <= SPEED * EASE + 0.01,
                "{z}: {rise} from {before}"
            );
            before = rise;
        }
        let at = |z: f32| flown.iter().find(|p| p.0 >= z).unwrap().1;
        assert!(
            (at(450_000.0) - 14_500.0).abs() < 100.0,
            "{}",
            at(450_000.0)
        );
        assert!((at(800_000.0) - CRUISE).abs() < 100.0, "{}", at(800_000.0));
    }

    /// One tower does not raise the ground he flies over, but he clears it.
    #[test]
    fn a_tower_is_cleared_and_not_followed() {
        let top = |x: f32, z: f32| {
            if x.abs() < 1_000.0 && (z - 150_000.0).abs() < 1_000.0 {
                6_000.0
            } else {
                0.0
            }
        };
        let flown = fly(None, 200, top);
        let over = flown.iter().find(|p| p.0 >= 150_000.0).unwrap().1;
        assert!((5_999.0 + CLEARANCE..11_000.0).contains(&over), "{over}");
        assert!((flown.last().unwrap().1 - CRUISE).abs() < 1.0);
    }

    /// Off the edge of a deck he keeps the player's level.
    #[test]
    fn a_void_is_the_players_ground() {
        let at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let deep = lift_over(at, CRUISE, (0.0, 1.0), SPEED, 199_800.0, &|_, _| 0.0);
        assert_eq!(deep, 199_800.0);
    }

    /// **He goes round a craft in his way**, a long one as well, and keeps off
    /// it; one behind him or far off moves him nowhere.
    #[test]
    fn he_goes_round_a_craft_in_the_air() {
        let point = |x: f32, z: f32| Vector3 { x, y: 0.0, z };
        assert_eq!(
            round_craft(0.0, 0.0, (0.0, 1.0), 10_000.0, SPEED),
            None,
            "leaving"
        );
        assert_eq!(
            round_craft(180.0, 180.0, (0.0, 1.0), 20_000.0, SPEED),
            None,
            "far off"
        );
        for (half_x, half_z) in [(4_000.0, 4_000.0), (40_000.0, 6_600.0)] {
            let (low, high) = (point(-half_x, -half_z), point(half_x, half_z));
            for speed in [SPEED, 55.0] {
                let (mut x, mut z, mut heading) = (500.0f32, 90_000.0f32, 180.0f32);
                let mut nearest = f32::MAX;
                for _ in 0..(400_000.0 / speed) as i32 {
                    // Bound for a place on the far side.
                    let to = (0.0 - x).arctangent2(-150_000.0 - z).to_degrees();
                    let (out, far) = out_from(low, high, point(x, z));
                    let wanted = round_craft(to, heading, out, far, speed).unwrap_or(to);
                    let error = (wanted - heading + 540.0).rem_euclid(360.0) - 180.0;
                    heading += error.clamp(-60.0 / 181.0, 60.0 / 181.0);
                    let h = heading.to_radians();
                    x += speed * h.sine();
                    z += speed * h.cosine();
                    nearest = nearest.min(out_from(low, high, point(x, z)).1);
                    if z < -100_000.0 {
                        break;
                    }
                }
                assert!(nearest > 4_000.0, "{half_x} at {speed}: {nearest}");
                assert!(z < -100_000.0, "{half_x} at {speed}: and past it: {z}");
            }
        }
    }

    /// **He answers a craft and lets it go**: once it has left him alone for
    /// three seconds, or once the player is more than 800 m off, and then he
    /// answers nothing until he is back.
    #[test]
    fn he_answers_a_craft_and_does_not_chase_it() {
        let mut defence = Defence::default();
        assert_eq!(defence.step(None, false, 25_000.0), Turn::Stay);
        assert_eq!(defence.step(Some(7), false, 25_000.0), Turn::Answer(7));
        assert_eq!(defence.step(Some(9), true, 70_000.0), Turn::Stay, "one");
        for _ in 0..LET_GO_TICKS {
            assert_eq!(defence.step(None, false, 25_000.0), Turn::Stay);
        }
        assert_eq!(defence.step(None, false, 25_000.0), Turn::Return);
        assert_eq!(defence.step(Some(7), false, 25_000.0), Turn::Answer(7));
        assert_eq!(defence.step(Some(7), true, LEASH + 1.0), Turn::Return);
        assert_eq!(defence.step(Some(7), true, LEASH - 1.0), Turn::Stay);
        assert_eq!(
            defence.step(Some(7), true, BACK_WITHIN),
            Turn::Answer(7),
            "back with the player"
        );
    }

    /// On his way in he flies on, and answers from 800 m of the player.
    #[test]
    fn on_his_way_in_he_flies_on() {
        let mut defence = Defence::default();
        assert_eq!(defence.step(Some(7), false, LEASH + 1.0), Turn::Stay);
        assert_eq!(defence.step(Some(7), false, LEASH), Turn::Answer(7));
    }

    /// **The player's orders come first**: called back, he leaves the craft
    /// after him alone until it has let him go; sent, his own answer is
    /// forgotten.
    #[test]
    fn the_players_orders_come_before_his_own_answer() {
        let mut defence = Defence::default();
        assert_eq!(defence.step(Some(7), false, 25_000.0), Turn::Answer(7));
        defence.ordered(true);
        assert_eq!(defence.answering, None);
        for _ in 0..10 * LET_GO_TICKS {
            assert_eq!(defence.step(Some(7), true, 25_000.0), Turn::Stay);
        }
        assert_eq!(defence.step(None, false, 25_000.0), Turn::Stay);
        assert_eq!(defence.step(Some(7), true, 25_000.0), Turn::Answer(7));
        defence.ordered(false);
        assert_eq!((defence.answering, defence.kept), (None, Kept::No));
    }

    /// **Flown at his speed, his heading trailing by a turn of 60 degrees a
    /// second, the circle holds**: from any side of a standing or a walking
    /// player he comes onto it and stays near it.
    #[test]
    fn he_circles_the_player_and_does_not_hover_over_him() {
        let orbit = Orbit::for_speed(SPEED);
        assert_eq!(orbit.radius, 25_000.0);
        assert_eq!(circle(orbit, (0.0, orbit.reach() + 1.0)), None);
        for walk in [0.0, 6.0] {
            for (mut x, mut z, start) in [(0.0f32, 49_000.0f32, 180.0f32), (100.0, 0.0, 0.0)] {
                let (mut heading, mut player) = (start, 0.0f32);
                for tick in 0..120 * 181 {
                    let wanted = circle(orbit, (x, z - player)).expect("he stays in reach");
                    let error = (wanted - heading + 540.0).rem_euclid(360.0) - 180.0;
                    heading += error.clamp(-60.0 / 181.0, 60.0 / 181.0);
                    let h = heading.to_radians();
                    x += SPEED * h.sine();
                    z += SPEED * h.cosine();
                    player += walk;
                    let far = x.hypotenuse(z - player);
                    if tick > 60 * 181 {
                        assert!((15_000.0..36_000.0).contains(&far), "walk {walk}: {far}");
                    }
                }
            }
        }
    }
}
