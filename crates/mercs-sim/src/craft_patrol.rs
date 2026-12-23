//! **A fighter waiting in the air flies a circle until it is sent** (wave
//! 5, R13; the owner's Q5 of stage 10: "the pirate aerotech fighters are
//! floating motionless in space until they move to engage the player
//! presently, we might want to put them on a circular patrol until they move
//! to engage the player since they are now visible at a longer distance";
//! asked "Classic too?": "Yes, classic too").
//!
//! **What both builds do.** An AI actor waits in the state its group's
//! records put it in (idle, rest or shutdown, or the unassigned spawn state
//! nothing runs in) until a live record sends it; while it waits the
//! physical update still runs, and a raw class 2 or 8 craft is held at its
//! height by its class's vertical rule with nothing driving it, so a
//! fighter stands still in the air. The original's draw reach ended at the
//! mission's `VIEW` far (80,000 on most maps); this project draws to the
//! fog, so a pilot now sees them hang there.
//!
//! **The departure, both presets** (`RULE` version 63, a placeholder):
//! under [`CraftPatrol::Circle`] a fighter ([`is_fighter`]) that has
//! stood in a waiting state since its spawn flies a circle of
//! [`RADIUS`] about the point it stood at (a half turn of half the radius
//! out to it first), turning right, at its full-throttle speed, at the
//! height its class's vertical rule holds it at. Nothing of its AI is
//! touched: its state, its records, its power and its orders run as
//! before, so the same trigger sends it and it engages as it did, from
//! where its circle has taken it and with the circle's speed in hand (its
//! velocity is the circle's). A trigger that is a sensor's reach meets it
//! where its circle carries it, up to [`RADIUS`] nearer or farther than
//! where it stood. The circle
//! ends for good the first tick its state is anything else, it runs and
//! its orders give it a throttle (a fighter powered down to wait keeps
//! circling while it starts up, and one whose patrol drives it nowhere
//! keeps circling), it is destroyed, or it stops flying. [`CraftPatrol::Held`] is both builds'
//! wait, the rule every recording made before version 63 replays under.
//!
//! **Which craft**: raw class 2 and 8 alone, the classes both builds fly
//! (class 2's absolute height, class 8's controller). Under
//! [`CraftPatrol::Circle`] not a DropShip (a craft as large as
//! [`DROPSHIP_RADIUS`]), which hovers to land and lift. Path tasks' craft
//! (`crate::path_motion`, among them the held DropShips, `HELD`) are not
//! actors and are untouched under every value.
//!
//! **The DropShips** (the owner, of R13's question whether a DropShip
//! waiting in the air should circle too: "Depends on the dropship type.
//! The large ovaloid type dropships typically land vertically and should
//! not circle. However the dropships that are capable of atmospheric
//! flight (these look more like very large aerotech craft) can run a
//! patrol circle when idle also, yes."). Under [`CraftPatrol::Aerodynes`]
//! a DropShip the assembly names an **aerodyne** (its chassis shaped for
//! atmospheric flight, [`MissionRuntime::craft_aerodynes`]; the archive's
//! names are the assembly's, `mercs_assets::dropships`) circles too, on a
//! circle sized for its speed ([`radius_for`]); an ovaloid one keeps
//! hovering as both builds have it. The two placed DropShip actors,
//! `DROPA` and `DROPZ`, share one mesh, a lifting body with swept wings
//! and fins: both are aerodynes. Every ovaloid in the archive (the
//! spheres `V_BDROPB`, `V_BDROPC`, `V_BDROPD` and the tall `V_BDROPE`)
//! is a structure, flown only by path tasks.
//!
//! **The fighters clear their ring** (wave 5, R18; the owner, asked whether
//! the DropShips' clearance check should keep the fighters off the ground
//! and out of the scenery: "ensuring that they fly above the standing
//! height of the dropshop on the map? if that's what you mean then yes").
//! Under [`CraftPatrol::Clear`] (`RULE` 63's patrol byte's value 3, both
//! columns since version 70, a placeholder) a waiting fighter's circle is
//! looked at once, where it first waits, at the points [`circle_clear`]
//! reads; its floor ([`Circle::floor`]) is the highest ground or scenery
//! top there in the band it flies in ([`band_floor`]: a collider whose foot
//! lies above where it waits, such as big1's DropShip held 500 m over
//! fighter 5's spawn, is over its ring, not under it) and the fighter's own
//! collision radius. A
//! fighter already that high circles at once; one lower (on the ground
//! where it was placed, or under a structure its ring crosses) climbs
//! straight up over where it stands at its climb rate
//! ([`crate::craft_climb::climb_rate`]), level, at its heading, until it
//! is, then circles. While it circles it is held no lower than the floor;
//! above it, its class's rule moves it as before. The DropShips' rule is
//! [`CraftPatrol::Aerodynes`]'s.
//!
//! **The fighters climb out along their circle** (wave 5, R18b; the
//! owner's Q15 of stage 12, of the straight lift-off: "they should probably
//! climb out as they're not VTOL designs"). Under [`CraftPatrol::ClimbOut`]
//! (`RULE` 63's patrol byte's value 4, both columns since version 73, a
//! placeholder) a waiting fighter's ring and floor are [`CraftPatrol::Clear`]'s,
//! but it leaves its field climbing along its circle at its climb rate, a
//! climbing turn, held no lower than that climb ([`Circle::planned`]) until
//! it reaches the floor. The climb is looked at once, tick by tick along the
//! circle, before it begins ([`climb_out_lift`]): at every point it passes,
//! nothing under it (the scenery whose foot lies no higher than it) may
//! stand higher than its own size below it, nor, until it has climbed its
//! own size, higher than the field it lifted from. Where the climb from
//! its field passes through something (dow2's fighter beside its crashed
//! DropShip, a field hemmed in by scenery) it first climbs straight up, as
//! [`CraftPatrol::Clear`] does, only as high as the climbing circle from
//! there clears everything, then climbs out. **A craft held over its ring**
//! (a path task's collider over any point the ring is looked at by, big1's
//! DropShip held 500 m to 639 m over fighter 5's field) raises its band to
//! that craft's top, so the fighter climbs on along its circle until it
//! clears it by its own size (about 647 m), and keeps that height while it
//! waits, the DropShip gone or not: its floor is looked at once.
//!
//! [`MissionRuntime::craft_aerodynes`]: crate::mission_runtime::MissionRuntime::craft_aerodynes

use crate::mission_runtime::AiActor;
use crate::movement::{CLASSIC_THROTTLE_FULL_SCALE, classic_movement_capacity};
use mercs_maths::Maths;

/// **What a fighter, or an aerodyne DropShip, does while it waits.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftPatrol {
    /// Both builds: it stands still in the air.
    #[default]
    Held,
    /// The departure for fighters alone: a fighter flies a circle about
    /// where it stands; every DropShip hovers.
    Circle,
    /// The departure as the owner answered it: a fighter circles, and so
    /// does an aerodyne DropShip (on its own, larger circle); an ovaloid
    /// one hovers.
    Aerodynes,
    /// **And the fighters clear their ring** (R18): as [`Self::Aerodynes`],
    /// and a fighter circles only where it stands its own size over the
    /// ground and scenery under all of its circle ([`ring_floor`]), climbing
    /// straight up at its climb rate until it does and holding that height
    /// while it circles.
    Clear,
    /// **And they climb out along their circle** (R18b): as [`Self::Clear`],
    /// but a fighter climbs along its circle at its climb rate to its floor
    /// instead of straight up, straight up first only as far as that climb
    /// needs to clear what is under it ([`climb_out_lift`]); a craft held
    /// over its ring raises its floor over that craft.
    ClimbOut,
}

impl CraftPatrol {
    /// The lever's word: `held`, `fighters` (fighters alone), `circle`
    /// (`aerodynes`: fighters and aerodyne DropShips), `clear` (and the
    /// fighters clear their ring, climbing straight up to it) or `climb`
    /// (`climb-out`: and climb out along their circle).
    #[must_use]
    pub fn from_lever(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "held" | "classic" | "original" => Some(Self::Held),
            "fighters" => Some(Self::Circle),
            "circle" | "aerodynes" => Some(Self::Aerodynes),
            "clear" => Some(Self::Clear),
            "climb" | "climb-out" => Some(Self::ClimbOut),
            _ => None,
        }
    }

    /// Whether an aerodyne DropShip circles under this rule.
    #[must_use]
    pub fn aerodynes(self) -> bool {
        matches!(self, Self::Aerodynes | Self::Clear | Self::ClimbOut)
    }

    /// Whether a fighter's ring must clear the ground under this rule.
    #[must_use]
    pub fn clears(self) -> bool {
        matches!(self, Self::Clear | Self::ClimbOut)
    }

    /// The words a log line uses.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::Held => "a waiting fighter stands still in the air",
            Self::Circle => "a waiting fighter flies a circle until it is sent",
            Self::Aerodynes => {
                "a waiting fighter or aerodyne DropShip flies a circle until it is sent"
            }
            Self::Clear => {
                "a waiting fighter or aerodyne DropShip flies a circle clear of the ground until it is sent"
            }
            Self::ClimbOut => {
                "a waiting fighter climbs out along a circle clear of the ground until it is sent, an aerodyne DropShip circles"
            }
        }
    }
}

/// The circle's radius, world units: 200 m (a fighter's).
pub const RADIUS: f32 = 20_000.0;

/// **The turn an aerodyne DropShip's circle holds**, radians a tick: the
/// pirate fighters' own on their 200 m circle (`AIRCRFTC`, movement 10,
/// at big1's 0.8 g: 20.7 units a tick, 37.5 m/s), 10.7 degrees a second,
/// a lap in 34 s. Not the limit of either build (a raw class 2 or 8
/// craft's yaw envelope is 180 degrees a second, which at a DropShip's
/// 74 m/s is a 24 m circle, a quarter of its own length): a heading
/// that swings no faster than the fighters' does.
pub const AERODYNE_TURN: f32 = 20.7 / RADIUS;

/// **An aerodyne DropShip's circle**, world units, for its speed in units
/// a tick: the radius that holds [`AERODYNE_TURN`], and never less than a
/// fighter's [`RADIUS`]. `DROPZ` and `DROPA` (movement 20) at 40.9 units
/// a tick, 74 m/s: about 395 m; `rev1scn1`'s `DROPA` (movement 4) the
/// fighters' 200 m.
#[must_use]
pub fn radius_for(speed: f32) -> f32 {
    (speed.abs() / AERODYNE_TURN).max(RADIUS)
}

/// **A DropShip's size**: a class 2 or 8 craft whose collision radius
/// (`MGEO` field 6) reaches this is a DropShip, which hovers to land and
/// lift and is left to wait as both builds have it.
pub const DROPSHIP_RADIUS: f32 = 2_000.0;

/// The AI states an actor waits in: idle, rest, shutdown, dead (which a
/// spawned actor reports before its first record) and the unassigned spawn
/// state.
pub const WAITING_STATES: [i16; 5] = [0, 9, 10, 11, crate::ai::UNASSIGNED_STATE];

/// **Whether a craft of raw `class` and `collision_radius` is a fighter**
/// the circle is for: raw class 2 or 8 and smaller than a DropShip.
#[must_use]
pub fn is_fighter(class: i32, collision_radius: f32) -> bool {
    matches!(class, 2 | 8) && collision_radius < DROPSHIP_RADIUS
}

/// **Whether a craft of raw `class` and `collision_radius` is a
/// DropShip**: raw class 2 or 8 and as large as [`DROPSHIP_RADIUS`].
#[must_use]
pub fn is_dropship(class: i32, collision_radius: f32) -> bool {
    matches!(class, 2 | 8) && collision_radius >= DROPSHIP_RADIUS
}

/// One waiting fighter's circle: a half turn of half the radius out from
/// where it stood, onto the circle about that point, then round it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    /// Where it stood, the circle's centre, in plan.
    pub placed: (f32, f32),
    /// The centre of the turn it is on now, in plan.
    pub centre: (f32, f32),
    /// The radius of that turn: half [`Self::full`] on the way out, then
    /// [`Self::full`].
    pub radius: f32,
    /// The circle's radius: [`RADIUS`] for a fighter, [`radius_for`] its
    /// speed for an aerodyne DropShip.
    pub full: f32,
    /// How far it has turned on the way out, degrees (180 there).
    pub turned_out: f32,
    /// Its heading now, degrees.
    pub heading_degrees: f32,
    /// Its speed, units a tick.
    pub speed: f32,
    /// The lowest height it circles at, world units: its ring's floor and
    /// its own size under [`CraftPatrol::Clear`], none (`-inf`) otherwise.
    pub floor: f32,
    /// The height it is held no lower than now: [`Self::floor`], but under
    /// [`CraftPatrol::ClimbOut`] the climb out along its circle, rising
    /// [`Self::rise`] a tick to the floor (R18b). While it climbs straight
    /// up first, the height that climb stops at.
    pub planned: f32,
    /// How far [`Self::planned`] rises a tick as it circles: its climb rate
    /// under [`CraftPatrol::ClimbOut`], none otherwise.
    pub rise: f32,
}

/// The centre of a right-hand turn of `radius` from `(x, z)` at `heading`.
fn right_of(x: f32, z: f32, heading_degrees: f32, radius: f32) -> (f32, f32) {
    let h = heading_degrees.to_radians();
    (x + radius * h.cosine(), z - radius * h.sine())
}

impl Circle {
    /// The patrol of a craft standing at `(x, z)` heading `heading_degrees`,
    /// at `speed`: it turns right (its heading grows) out onto a circle of
    /// `full` about where it stood.
    #[must_use]
    pub fn through(x: f32, z: f32, heading_degrees: f32, speed: f32, full: f32) -> Self {
        let radius = full * 0.5;
        Self {
            placed: (x, z),
            centre: right_of(x, z, heading_degrees, radius),
            radius,
            full,
            turned_out: 0.0,
            heading_degrees,
            speed,
            floor: f32::NEG_INFINITY,
            planned: f32::NEG_INFINITY,
            rise: 0.0,
        }
    }

    /// One tick on: the point and the velocity there.
    pub fn advance(&mut self) -> ((f32, f32), (f32, f32)) {
        let mut turn = (self.speed / self.radius).to_degrees();
        if self.radius < self.full {
            // The half turn out: once it has come round, the circle about
            // where it stood takes over (the same point, the same heading).
            if self.turned_out + turn >= 180.0 {
                turn = 180.0 - self.turned_out;
                self.turned_out = 180.0;
            } else {
                self.turned_out += turn;
            }
        }
        self.heading_degrees = (self.heading_degrees + turn) % 360.0;
        let h = self.heading_degrees.to_radians();
        let point = (
            self.centre.0 - self.radius * h.cosine(),
            self.centre.1 + self.radius * h.sine(),
        );
        if self.radius < self.full && self.turned_out >= 180.0 {
            self.radius = self.full;
            self.centre = self.placed;
        }
        (point, (self.speed * h.sine(), self.speed * h.cosine()))
    }
}

/// Each AI actor's patrol: not yet looked at, waiting for the air its
/// circle needs, circling, or done for good.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Patrol {
    /// Not looked at yet (a new slot).
    #[default]
    Unseen,
    /// An aerodyne DropShip waiting, hovering until its circle is clear:
    /// the ticks until the ground under it is looked at again.
    Hovering(u16),
    /// Flying its circle.
    Flying(Circle),
    /// A fighter climbing straight up over where it stands until its circle
    /// is clear (under [`CraftPatrol::Clear`]), or until its climb out along
    /// it is (under [`CraftPatrol::ClimbOut`], to [`Circle::planned`]): the
    /// circle it will fly, and the height its climb has reached.
    Climbing(Circle, f32),
    /// Sent, destroyed, never a fighter, or never waiting: left alone.
    Done,
}

/// How often a hovering aerodyne DropShip's circle is looked at again,
/// ticks: both builds' cached AI refresh, a second.
pub const LOOK_AGAIN_TICKS: u16 = 181;

/// **Whether a craft at height `y` clears the ground under its circle**:
/// at every one of 64 points round the circle about where it stands and 32
/// along the half turn out to it, the highest scenery top there (`ground`)
/// lies at least `clearance` below it. An aerodyne DropShip's circle is
/// flown only where it does (its collision radius clear, the size the
/// collision pass gives it), so it never circles on its pad or through the
/// hills beside it: it hovers there as both builds leave it.
#[must_use]
pub fn circle_clear(
    circle: &Circle,
    y: f32,
    clearance: f32,
    ground: &impl Fn(f32, f32) -> f32,
) -> bool {
    ring_points(circle).all(|(x, z)| y - ground(x, z) >= clearance)
}

/// **The points a circle is looked at by**, in plan: 64 round the circle
/// about where the craft stood, then 33 along the half turn out to it, the
/// first where it stands.
pub fn ring_points(circle: &Circle) -> impl Iterator<Item = (f32, f32)> + '_ {
    let h = circle.heading_degrees.to_radians();
    let (px, pz) = circle.placed;
    let ring = (0..64).map(move |k| {
        let a = k as f32 * std::f32::consts::TAU / 64.0;
        (px + circle.full * a.cosine(), pz + circle.full * a.sine())
    });
    let out = (0..=32).map(move |k| {
        // The half turn out, from where it stands round to the far side.
        let a = h + k as f32 * std::f32::consts::PI / 32.0;
        (
            circle.centre.0 - circle.radius * a.cosine(),
            circle.centre.1 + circle.radius * a.sine(),
        )
    });
    ring.chain(out)
}

/// **The height a fighter's ring must clear** under [`CraftPatrol::Clear`]:
/// the highest top under it of the scenery in the band it flies in, and its
/// own `clearance`. The band reaches `cruise` (where its class's rule holds
/// it while it waits: its height and its resting height over its support)
/// and up through every collider it would then meet: a collider whose foot
/// lies above the band is over the ring, not under it (big1's DropShip,
/// held 500 m over fighter 5's spawn, is not cleared; a building or a
/// mountain is, whatever its height). `under(x, z, ceiling)` is the highest
/// top at a point of the colliders whose foot is no higher than `ceiling`.
#[must_use]
pub fn band_floor(
    circle: &Circle,
    cruise: f32,
    clearance: f32,
    under: &impl Fn(f32, f32, f32) -> f32,
) -> f32 {
    let mut ceiling = cruise;
    let mut floor = f32::NEG_INFINITY;
    // A collider found reaches the band up to its top and its clearance;
    // anything whose foot that reaches is in it too. Eight rounds bound
    // a stack of overhangs; the corpus needs one.
    for _ in 0..8 {
        floor = ring_points(circle)
            .map(|(x, z)| under(x, z, ceiling))
            .fold(f32::NEG_INFINITY, f32::max)
            + clearance;
        if floor <= ceiling {
            break;
        }
        ceiling = floor;
    }
    floor
}

/// **The highest top over `(x, z)` of the scenery whose foot lies no higher
/// than `ceiling`**, world units: a segment cast straight down from far
/// above every collider (10 km; [`scenery_top`] casts from 600 m, which a
/// collider reaching above it answers with 600 m) onto every collider whose
/// box starts at or below `ceiling`; the floor plane at 0.
#[must_use]
pub fn scenery_top_under(
    scenery: &[crate::projectiles::Target],
    polygons: &[[crate::movement::Vector3; 3]],
    x: f32,
    z: f32,
    ceiling: f32,
) -> f32 {
    use crate::movement::Vector3;
    let top = 1_000_000.0;
    let from = Vector3 { x, y: top, z };
    let to = Vector3 { x, y: -20_000.0, z };
    scenery
        .iter()
        .filter(|t| t.min.y <= ceiling)
        .filter_map(|t| crate::projectiles::segment_hit(from, to, t, polygons))
        .map(|hit| top - hit.distance)
        .fold(0.0f32, f32::max)
}

/// **The world a climb out is looked at against** (R18b): the scenery's
/// colliders and polygons, and the path tasks, whose colliders are the craft
/// they carry (big1's held DropShip among them).
#[derive(Clone, Copy)]
pub struct Scenery<'a> {
    pub targets: &'a [crate::projectiles::Target],
    pub polygons: &'a [[crate::movement::Vector3; 3]],
    pub tasks: &'a [crate::path_motion::MovingPlacement],
}

/// A cast straight down from far above every collider (10 km), as
/// [`scenery_top_under`]'s: the top it meets on `target`, if any.
fn top_on(
    scenery: &Scenery<'_>,
    target: &crate::projectiles::Target,
    x: f32,
    z: f32,
) -> Option<f32> {
    use crate::movement::Vector3;
    let top = 1_000_000.0;
    let from = Vector3 { x, y: top, z };
    let to = Vector3 { x, y: -20_000.0, z };
    crate::projectiles::segment_hit(from, to, target, scenery.polygons)
        .map(|hit| top - hit.distance)
}

/// **The highest top over `(x, z)` of a craft a path task carries**, world
/// units, whatever its foot; `-inf` where none is over it (R18b: big1's
/// DropShip, held 500 m to 639 m over fighter 5's field).
#[must_use]
pub fn held_top(scenery: &Scenery<'_>, x: f32, z: f32) -> f32 {
    scenery
        .tasks
        .iter()
        .flat_map(|task| task.colliders.iter())
        .filter_map(|collider| scenery.targets.get(collider.scenery))
        .filter_map(|target| top_on(scenery, target, x, z))
        .fold(f32::NEG_INFINITY, f32::max)
}

/// **Where a climb out along `circle` first meets something** (R18b), if
/// it does: from `from` (where its straight climb, if any, stopped), its
/// height rising `rise` a tick to `circle.floor` as it flies the circle tick
/// by tick, exactly as [`fly`] flies it; at each point the highest top under
/// it of the colliders in `candidates` whose foot lies no higher than it
/// (and the floor plane) must lie at least its `clearance` below it, or,
/// until it has climbed `clearance` over `field` (the height it lifted
/// from), no higher than `field`. None once it reaches its floor, from
/// which [`band_floor`]'s ring holds it, as [`CraftPatrol::Clear`]'s.
#[must_use]
pub fn climb_meets(
    circle: &Circle,
    from: f32,
    field: f32,
    clearance: f32,
    scenery: &Scenery<'_>,
    candidates: &[usize],
) -> Option<Meeting> {
    let meeting = |tick, at, height, collider| Meeting {
        tick,
        at,
        height,
        collider,
    };
    if circle.rise <= 0.0 {
        return (from < circle.floor).then_some(meeting(0, circle.placed, from, None));
    }
    let mut flown = *circle;
    let mut height = from;
    // A bound past any climb in the corpus (big1's 647 m at 3.6 units a
    // tick is 18,000 ticks).
    for tick in 1..1_000_000u32 {
        if height >= circle.floor {
            return None;
        }
        height = (height + circle.rise).min(circle.floor);
        let ((x, z), _) = flown.advance();
        let margin = clearance.min(height - field);
        let limit = height - margin;
        if 0.0 > limit {
            return Some(meeting(tick, (x, z), height, None));
        }
        let met = candidates.iter().copied().find(|&index| {
            scenery.targets.get(index).is_some_and(|t| {
                t.min.y <= height
                    && t.max.y > limit
                    && top_on(scenery, t, x, z).is_some_and(|top| top > limit)
            })
        });
        if met.is_some() {
            return Some(meeting(tick, (x, z), height, met));
        }
    }
    None
}

/// **Where a climb out first meets something** ([`climb_meets`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meeting {
    /// The tick of the climb out, from 1.
    pub tick: u32,
    /// The point, in plan.
    pub at: (f32, f32),
    /// Its height there.
    pub height: f32,
    /// The collider it meets; `None` the floor plane.
    pub collider: Option<usize>,
}

/// Whether a climb out passes clear ([`climb_meets`] none).
fn climb_clear(
    circle: &Circle,
    from: f32,
    field: f32,
    clearance: f32,
    scenery: &Scenery<'_>,
    candidates: &[usize],
) -> bool {
    climb_meets(circle, from, field, clearance, scenery, candidates).is_none()
}

/// **The colliders a climb out is looked at against** (R18b): those whose
/// box lies within `circle`'s reach and its `clearance`, and between
/// `field` and its floor.
#[must_use]
pub fn climb_candidates(
    circle: &Circle,
    field: f32,
    clearance: f32,
    scenery: &Scenery<'_>,
) -> Vec<usize> {
    let reach = circle.full + clearance;
    let (px, pz) = circle.placed;
    scenery
        .targets
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.max.x >= px - reach
                && t.min.x <= px + reach
                && t.max.z >= pz - reach
                && t.min.z <= pz + reach
                && t.min.y <= circle.floor
                && t.max.y > field
        })
        .map(|(index, _)| index)
        .collect()
}

/// **How high a fighter climbs straight up before it climbs out along its
/// circle** (R18b), standing at `field`: `field` itself where the climb out
/// from there passes clear ([`climb_clear`]); else the lowest height a
/// whole tick's climb (`circle.rise`) at a time from which it does, found
/// by halving; else its floor, where it then circles at once as
/// [`CraftPatrol::Clear`] has it. Only the colliders whose box lies within
/// its circle's reach and between its field and its floor are looked at.
#[must_use]
pub fn climb_out_lift(circle: &Circle, field: f32, clearance: f32, scenery: &Scenery<'_>) -> f32 {
    let candidates = climb_candidates(circle, field, clearance, scenery);
    let clear_from = |from: f32| climb_clear(circle, from, field, clearance, scenery, &candidates);
    if circle.rise <= 0.0 || field >= circle.floor {
        return field.max(circle.floor);
    }
    if clear_from(field) {
        return field;
    }
    let ticks = ((circle.floor - field) / circle.rise).ceil() as u32;
    let lift = |n: u32| (field + n as f32 * circle.rise).min(circle.floor);
    // The lowest whole tick of straight climb that clears: clear at `high`
    // (at the floor at worst, where it circles at once), not at `low`.
    let (mut low, mut high) = (0u32, ticks);
    while high - low > 1 {
        let mid = low + (high - low) / 2;
        if clear_from(lift(mid)) {
            high = mid;
        } else {
            low = mid;
        }
    }
    lift(high)
}

/// **The highest ground or scenery top under a circle** ([`ring_points`];
/// `ground` the highest top at a point): a fighter under
/// [`CraftPatrol::Clear`] circles no lower than this and its own size.
#[must_use]
pub fn ring_floor(circle: &Circle, ground: &impl Fn(f32, f32) -> f32) -> f32 {
    ring_points(circle)
        .map(|(x, z)| ground(x, z))
        .fold(f32::NEG_INFINITY, f32::max)
}

/// **Fly every waiting fighter's circle one tick**, and under
/// [`CraftPatrol::Aerodynes`] every waiting aerodyne DropShip's (an actor
/// whose `actor_index` is in `aerodynes`) whose circle is clear of the
/// ground (`ground` the highest scenery top at a point; [`circle_clear`]),
/// after the actors have integrated and before the collision pass, under
/// `rule`. Under [`CraftPatrol::Clear`] a fighter's ring is read by
/// `under`, the highest top at a point of the scenery whose foot lies no
/// higher than a ceiling ([`scenery_top_under`], [`band_floor`]). A DropShip's circle ends the tick its state leaves the waiting
/// ones (a fighter's runs on through its start-up). Nothing happens under
/// [`CraftPatrol::Held`]. Under [`CraftPatrol::ClimbOut`] a fighter's climb
/// out is looked at against `scenery` ([`climb_out_lift`], [`held_top`]).
pub fn fly(
    rule: CraftPatrol,
    patrols: &mut Vec<Patrol>,
    ai: &mut [AiActor],
    aerodynes: &[usize],
    ground: impl Fn(f32, f32) -> f32,
    under: impl Fn(f32, f32, f32) -> f32,
    scenery: Scenery<'_>,
) {
    if rule == CraftPatrol::Held {
        return;
    }
    if patrols.len() < ai.len() {
        patrols.resize(ai.len(), Patrol::Unseen);
    }
    for (slot, actor) in ai.iter_mut().enumerate() {
        // One on its way down without its engines (`RULE` 153) circles no
        // more.
        let alive = !actor.mech.destroyed && !actor.mech.wreck_falls && actor.mech.flies();
        let waiting = alive && WAITING_STATES.contains(&actor.rules.state);
        let spec = &actor.mech.spec;
        let fighter = is_fighter(spec.actor_class, spec.collision_radius);
        // Sent, a fighter keeps its circle while it starts up (an actor
        // powered down to wait drives nothing until it runs) and while its
        // orders drive it nowhere (a patrol with no throttle stands still
        // too); a DropShip leaves it at once.
        let circling = alive
            && (waiting
                || (fighter && (!actor.mech.power.running() || actor.input.throttle <= 0.0)));
        let speed = classic_movement_capacity(spec.movement, actor.mech.pace_gravity())
            * CLASSIC_THROTTLE_FULL_SCALE;
        let clearance = spec.collision_radius;
        let mech = &actor.mech;
        let circle = |full| {
            Circle::through(
                mech.position.x,
                mech.position.z,
                mech.heading_degrees,
                speed.abs(),
                full,
            )
        };
        match patrols[slot] {
            Patrol::Done => {}
            Patrol::Unseen => {
                let aerodyne = rule.aerodynes()
                    && is_dropship(spec.actor_class, spec.collision_radius)
                    && aerodynes.contains(&actor.actor_index);
                patrols[slot] = if waiting && fighter && rule == CraftPatrol::Clear {
                    // **Its ring clear of the ground by its own size** (R18):
                    // it circles at once where it already is, and climbs
                    // straight up to it first where it is not.
                    let mut start = circle(RADIUS);
                    start.floor = band_floor(
                        &start,
                        mech.position.y + spec.rest_height.max(0.0),
                        clearance,
                        &under,
                    );
                    start.planned = start.floor;
                    if mech.position.y >= start.floor {
                        Patrol::Flying(start)
                    } else {
                        Patrol::Climbing(start, mech.position.y)
                    }
                } else if waiting && fighter && rule == CraftPatrol::ClimbOut {
                    // **Out along its circle** (R18b): Clear's ring, its band
                    // raised over any craft held over it, climbed along the
                    // circle at its climb rate, straight up first only as
                    // far as that climb needs.
                    let mut start = circle(RADIUS);
                    let hanging = ring_points(&start)
                        .map(|(x, z)| held_top(&scenery, x, z))
                        .fold(f32::NEG_INFINITY, f32::max);
                    start.floor = band_floor(
                        &start,
                        (mech.position.y + spec.rest_height.max(0.0)).max(hanging),
                        clearance,
                        &under,
                    );
                    start.rise = crate::craft_climb::climb_rate(spec.movement, mech.pace_gravity());
                    let field = mech.position.y;
                    start.planned = climb_out_lift(&start, field, clearance, &scenery);
                    if field >= start.planned {
                        start.planned = field.min(start.floor);
                        Patrol::Flying(start)
                    } else {
                        Patrol::Climbing(start, field)
                    }
                } else if waiting && fighter {
                    Patrol::Flying(circle(RADIUS))
                } else if waiting && aerodyne {
                    Patrol::Hovering(0)
                } else {
                    Patrol::Done
                };
                if patrols[slot] == Patrol::Hovering(0) {
                    let start = circle(radius_for(speed));
                    patrols[slot] = if circle_clear(&start, mech.position.y, clearance, &ground) {
                        Patrol::Flying(start)
                    } else {
                        Patrol::Hovering(LOOK_AGAIN_TICKS)
                    };
                }
            }
            Patrol::Hovering(ticks) => {
                patrols[slot] = if !waiting {
                    Patrol::Done
                } else if ticks > 1 {
                    Patrol::Hovering(ticks - 1)
                } else {
                    let start = circle(radius_for(speed));
                    if circle_clear(&start, mech.position.y, clearance, &ground) {
                        Patrol::Flying(start)
                    } else {
                        Patrol::Hovering(LOOK_AGAIN_TICKS)
                    }
                };
            }
            Patrol::Climbing(circle, reached) => {
                if !circling {
                    patrols[slot] = Patrol::Done;
                    continue;
                }
                // Straight up over where it stood, at its climb rate, at its
                // heading, level; its controller may lift it faster. The rate
                // is a movement capacity's, so it takes the pace's gravity
                // (R17's `MechState::pace_gravity`, the map's off spa3), as
                // the class 8 climb does.
                let rate = crate::craft_climb::climb_rate(spec.movement, actor.mech.pace_gravity());
                // It stops at its floor under Clear, where its climb out
                // clears under ClimbOut ([`Circle::planned`]).
                let reached = (reached + rate).min(circle.planned);
                let mech = &mut actor.mech;
                let (x, z) = circle.placed;
                mech.previous_heading_degrees = mech.heading_degrees;
                mech.heading_degrees = circle.heading_degrees;
                mech.position.x = x;
                mech.position.z = z;
                mech.motion_x.position = x;
                mech.motion_z.position = z;
                mech.motion_x.velocity = 0.0;
                mech.motion_z.velocity = 0.0;
                hold_at_least(mech, reached);
                patrols[slot] = if mech.position.y >= circle.planned {
                    Patrol::Flying(circle)
                } else {
                    Patrol::Climbing(circle, reached)
                };
            }
            Patrol::Flying(mut circle) => {
                if !circling {
                    patrols[slot] = Patrol::Done;
                    continue;
                }
                if circle.rise > 0.0 {
                    // Climbing out along it (R18b): a tick's climb on.
                    circle.planned = (circle.planned + circle.rise).min(circle.floor);
                }
                let ((x, z), (vx, vz)) = circle.advance();
                let mech = &mut actor.mech;
                mech.previous_heading_degrees = mech.heading_degrees;
                mech.heading_degrees = circle.heading_degrees;
                mech.position.x = x;
                mech.position.z = z;
                mech.motion_x.position = x;
                mech.motion_z.position = z;
                mech.motion_x.velocity = vx;
                mech.motion_z.velocity = vz;
                // Its floor under Clear; the climb out to it under ClimbOut.
                if circle.planned.is_finite() {
                    hold_at_least(mech, circle.planned);
                }
                patrols[slot] = Patrol::Flying(circle);
            }
        }
    }
}

/// **A craft held no lower than `height`** (its position, its frame): where
/// its class's rule left it lower it is lifted there, its vertical speed
/// spent and its pitch level, so it neither noses down against the hold nor
/// sinks under it.
fn hold_at_least(mech: &mut crate::mech::MechState, height: f32) {
    if mech.position.y < height {
        mech.position.y = height;
        mech.motion_y.position = height;
        mech.motion_y.velocity = 0.0;
        mech.pitch_degrees = 0.0;
    }
}

/// **The highest scenery top over `(x, z)`**, world units: a segment cast
/// straight down from 600 m onto every collider (a terrain sheet's
/// polygons, a box's top), the floor plane at 0.
#[must_use]
pub fn scenery_top(
    scenery: &[crate::projectiles::Target],
    polygons: &[[crate::movement::Vector3; 3]],
    x: f32,
    z: f32,
) -> f32 {
    use crate::movement::Vector3;
    let top = 60_000.0;
    let from = Vector3 { x, y: top, z };
    let to = Vector3 { x, y: -20_000.0, z };
    scenery
        .iter()
        .filter_map(|t| crate::projectiles::segment_hit(from, to, t, polygons))
        .map(|hit| top - hit.distance)
        .fold(0.0f32, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The patrol starts where the craft stands, at its heading, comes out
    /// onto the circle about that point in a half turn, and stays on it,
    /// never farther than [`RADIUS`] from where it stood.
    #[test]
    fn the_patrol_starts_where_it_stands_and_circles_it() {
        let mut still = Circle::through(1_000.0, -2_000.0, 240.0, 0.0, RADIUS);
        let ((x, z), (vx, vz)) = still.advance();
        assert!(
            (x - 1_000.0).abs() < 0.01 && (z + 2_000.0).abs() < 0.01,
            "{x} {z}"
        );
        assert_eq!((vx, vz), (0.0, 0.0));
        let mut circle = Circle::through(1_000.0, -2_000.0, 240.0, 20.0, RADIUS);
        let out = (std::f32::consts::PI * RADIUS * 0.5 / 20.0).ceil() as usize;
        let lap = (std::f32::consts::TAU * RADIUS / 20.0) as usize;
        for tick in 0..out + 2 * lap {
            let (p, v) = circle.advance();
            let r = (p.0 - 1_000.0).hypot(p.1 + 2_000.0);
            assert!(r <= RADIUS + 1.0, "{tick}: {r}");
            if tick > out {
                assert!((r - RADIUS).abs() < 1.0, "{tick}: {r}");
            }
            assert!((v.0.hypot(v.1) - 20.0).abs() < 1e-3);
        }
    }

    /// Each tick's step is along the heading the craft then has, as the
    /// drive would move it.
    #[test]
    fn it_moves_along_its_heading() {
        let mut circle = Circle::through(0.0, 0.0, 30.0, 20.0, RADIUS);
        let (mut px, mut pz) = (0.0f32, 0.0f32);
        for _ in 0..500 {
            let ((x, z), _) = circle.advance();
            let h = circle.heading_degrees.to_radians();
            let (dx, dz) = (x - px, z - pz);
            let along = dx * h.sin() + dz * h.cos();
            assert!((along - 20.0).abs() < 0.05, "{along}");
            (px, pz) = (x, z);
        }
    }

    #[test]
    fn a_fighter_is_class_2_or_8_and_not_a_dropship() {
        assert!(is_fighter(8, 1_000.0));
        assert!(is_fighter(2, 750.0));
        assert!(!is_fighter(8, 3_200.0));
        assert!(!is_fighter(5, 1_000.0));
        assert!(!is_fighter(1, 810.0));
        assert!(is_dropship(8, 3_200.0) && is_dropship(2, 4_000.0));
        let circle = Circle::through(0.0, 0.0, 0.0, 40.9, 40_000.0);
        let flat = |_: f32, _: f32| 0.0;
        assert!(circle_clear(&circle, 33_885.0, 4_000.0, &flat));
        assert!(
            !circle_clear(&circle, 2_600.0, 3_200.0, &flat),
            "on its pad"
        );
        // A ridge 140 m high 300 m east, under the ring: no circle at 60 m.
        let ridge = |x: f32, _: f32| {
            if (25_000.0..35_000.0).contains(&x) {
                14_000.0
            } else {
                0.0
            }
        };
        assert!(!circle_clear(&circle, 6_000.0, 3_200.0, &ridge));
        assert!(circle_clear(&circle, 20_000.0, 3_200.0, &ridge));
        // The ring's floor is the ridge's top, and the craft clears it by
        // its size exactly where circle_clear says it does (R18).
        assert_eq!(ring_floor(&circle, &ridge), 14_000.0);
        assert_eq!(ring_floor(&circle, &flat), 0.0);
        assert!(circle_clear(&circle, 17_200.0, 3_200.0, &ridge));
        assert!(!circle_clear(&circle, 17_199.0, 3_200.0, &ridge));
        assert_eq!(circle.floor, f32::NEG_INFINITY, "no floor but Clear's");
        assert_eq!(CraftPatrol::from_lever("clear"), Some(CraftPatrol::Clear));
        // The band (R18): a box 500 m up over the ring is not under it; a
        // tower from the ground, 140 m tall, is, and so is a deck from 120 m
        // to 160 m the band reaches once the tower lifts it.
        let fighter = Circle::through(0.0, 0.0, 0.0, 20.7, RADIUS);
        let overhead = |x: f32, _: f32, ceiling: f32| {
            if x.abs() < 1_000.0 && ceiling >= 50_000.0 {
                63_900.0
            } else {
                0.0
            }
        };
        assert_eq!(band_floor(&fighter, 9_732.0, 750.0, &overhead), 750.0);
        let tower = |x: f32, _: f32, ceiling: f32| {
            if (19_000.0..21_000.0).contains(&x) {
                14_000.0
            } else if x < -15_000.0 && ceiling >= 50_000.0 {
                63_900.0
            } else if x < -15_000.0 && ceiling >= 12_000.0 {
                16_000.0
            } else {
                0.0
            }
        };
        assert_eq!(band_floor(&fighter, 9_732.0, 750.0, &tower), 16_750.0);
        assert!(CraftPatrol::Clear.aerodynes() && CraftPatrol::Aerodynes.aerodynes());
        assert!(!CraftPatrol::Circle.aerodynes());
        assert!(!is_dropship(8, 1_000.0) && !is_dropship(5, 4_000.0));
        assert_eq!(
            CraftPatrol::from_lever("fighters"),
            Some(CraftPatrol::Circle)
        );
        assert_eq!(
            CraftPatrol::from_lever("circle"),
            Some(CraftPatrol::Aerodynes)
        );
        assert_eq!(CraftPatrol::from_lever("held"), Some(CraftPatrol::Held));
    }

    /// **The climb out** (R18b): on an open field a fighter climbs out along
    /// its circle from where it stands; with a block 50 m tall beside the
    /// start of its half turn out it climbs straight up only as far as the
    /// climbing circle from there passes over the block by its own size, and
    /// no farther; with the block at the field's edge too close to climb
    /// over from any lower start, at its floor.
    #[test]
    fn a_fighter_climbs_out_along_its_circle_and_straight_up_only_as_far_as_it_must() {
        use crate::movement::Vector3;
        let speed = 20.7;
        let rise = 3.6;
        let clearance = 750.0;
        let mut circle = Circle::through(0.0, 0.0, 0.0, speed, RADIUS);
        circle.floor = 5_750.0;
        circle.rise = rise;
        let open = Scenery {
            targets: &[],
            polygons: &[],
            tasks: &[],
        };
        assert_eq!(climb_out_lift(&circle, 0.0, clearance, &open), 0.0);
        // Its half turn out leaves heading +z, turning right (+x) about a
        // point 100 m to its right: a block 50 m tall over that turn, 10 m
        // to 40 m right of where it stands and 40 m to 70 m ahead.
        let block = [crate::projectiles::Target::boxed(
            0,
            Vector3 {
                x: 2_500.0,
                y: 2_500.0,
                z: 5_500.0,
            },
            Vector3 {
                x: 1_500.0,
                y: 2_500.0,
                z: 1_500.0,
            },
        )];
        let hemmed = Scenery {
            targets: &block,
            polygons: &[],
            tasks: &[],
        };
        let lift = climb_out_lift(&circle, 0.0, clearance, &hemmed);
        assert!(lift > 0.0 && lift < circle.floor, "{lift}");
        // It clears from there and not from a tick's climb lower.
        let candidates = [0usize];
        assert!(climb_clear(
            &circle,
            lift,
            0.0,
            clearance,
            &hemmed,
            &candidates
        ));
        assert!(!climb_clear(
            &circle,
            lift - rise,
            0.0,
            clearance,
            &hemmed,
            &candidates
        ));
        // Flown from there, it passes the block its own size over it.
        let mut flown = circle;
        let mut height = lift;
        while height < circle.floor {
            height = (height + rise).min(circle.floor);
            let ((x, z), _) = flown.advance();
            if (1_000.0..=4_000.0).contains(&x) && (4_000.0..=7_000.0).contains(&z) {
                assert!(height - 5_000.0 >= clearance, "{height} over the block");
            }
        }
        // Without a climb rate it is the floor, Clear's.
        let mut flat = circle;
        flat.rise = 0.0;
        assert_eq!(climb_out_lift(&flat, 0.0, clearance, &hemmed), circle.floor);
        assert_eq!(
            CraftPatrol::from_lever("climb"),
            Some(CraftPatrol::ClimbOut)
        );
        assert!(CraftPatrol::ClimbOut.aerodynes() && CraftPatrol::ClimbOut.clears());
        assert!(!CraftPatrol::Aerodynes.clears());
    }

    /// An aerodyne DropShip's circle holds the fighters' turn: `DROPZ`'s
    /// 74 m/s (40.9 units a tick) about 395 m, a slow one a fighter's.
    #[test]
    fn an_aerodynes_circle_holds_the_fighters_turn() {
        let r = radius_for(40.9);
        assert!((39_000.0..40_000.0).contains(&r), "{r}");
        assert!((40.9 / r - 20.7 / RADIUS).abs() < 1e-6);
        assert_eq!(radius_for(8.0), RADIUS);
        let mut circle = Circle::through(0.0, 0.0, 0.0, 40.9, r);
        let out = (std::f32::consts::PI * r * 0.5 / 40.9).ceil() as usize;
        for tick in 0..out + 2_000 {
            let (p, _) = circle.advance();
            let d = p.0.hypot(p.1);
            assert!(d <= r + 1.0, "{tick}: {d}");
            if tick > out {
                assert!((d - r).abs() < 2.0, "{tick}: {d}");
            }
        }
    }
}
