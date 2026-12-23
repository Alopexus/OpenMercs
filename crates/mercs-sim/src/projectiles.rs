//! The projectile pool: what a weapon emits, how long it lives, and what
//! happens where it lands.
//!
//! The pool is **255 entries and does not grow**. That is the recovered
//! capacity, and an implementation that grew instead would diverge exactly when
//! a battle is busiest — the moment the difference matters. A refused spawn is
//! counted rather than silently dropped.
//!
//! **Projectile speed is recovered**, at weapon record `+0x3C`, and so is the
//! per-weapon gravity flag at `+0x38`. Both were listed here as missing for
//! several stages and both are now supplied by [`crate::weapons::WeaponClass`],
//! which is where the record's fields belong; this module takes the velocity and
//! acceleration a caller derives from them. A projectile's **range** is no longer
//! a free choice — it is speed times lifetime, and both factors are authored.
//!
//! **The shape of the hit test is recovered too, and is what a caller supplies.**
//! The original's collider is two-stage — a ray/sphere gate at `0x100047FF`, then
//! a slab test at `0x10017F60` against the six floats of the object's box — and
//! both are reproduced here. A [`Target`] is that box and that sphere.
//!
//! This module swept a caller-supplied **sphere** for several stages, and the one
//! the client supplied had a radius of 3,000 units: a thirty-metre ball centred on
//! an actor's feet, around a Mech eleven and a half metres tall. Adopting the box
//! took the proportion of shots that land on an original scene from about half to
//! between a fourteenth and a quarter. See
//! `docs/behavior/weapons-and-projectiles.md`.

use crate::movement::{AxisMotion, Vector3, integrate_classic_axis};
use mercs_maths::Maths;

/// How near a seeker has to come before it flags its arrival:
/// `[0x10087158]`, `100.0` (the 8-bit build compares `0x64` against its
/// octagonal distance, `0x1000C441`): a metre.
///
/// **Acted on under [`Aim::Position`]** (wave 5's M6, `RULE` version 25):
/// the flag (`projectile[+0x48] |= 0x8000`, `0x10011BBA`) is read at the head
/// of the next update (`0x10010FE0`, 8-bit `0x1000BC06`), which then takes
/// the shot as having struck in place of the world ray; see
/// [`ProjectilePool::update_aimed`].
pub const SEEKER_ARRIVAL_UNITS: f32 = 100.0;

/// **What a seeker steers at, and whether it arrives** (wave 5's M6).
///
/// The original's seeker (`0x10011A5E`, 8-bit `0x1000C370`) steers at the
/// target's own position: an actor object's `+0x50..+0x58`, its body origin,
/// or a static's object position (`0x1005FC4F`); and a shot that ends an
/// update within [`SEEKER_ARRIVAL_UNITS`] of it is taken at the head of the
/// next update without the world ray. This project steered at the centre of
/// the target's sphere and decided every impact by the swept test, which
/// [`Aim::SphereCentre`] keeps for the recordings made before `RULE`
/// version 25.
#[derive(Clone, Copy)]
pub enum Aim<'a> {
    /// The sphere centre, no arrival: this project's rule before version 25.
    SphereCentre,
    /// The original's: the point the caller names for a target id (its
    /// position), the sphere centre where it names none, and the arrival.
    Position(&'a dyn Fn(u32) -> Option<Vector3>),
}

impl std::fmt::Debug for Aim<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::SphereCentre => "SphereCentre",
            Self::Position(_) => "Position",
        })
    }
}

/// **The missiles' aim rule a mission runs under** (`RULE` version 25, a
/// placeholder of wave 5's M6). See [`Aim`] for what the seeker does, and
/// `MissionRuntime::missile_aim` for what an arrival delivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissileAim {
    /// This project's rule before version 25: steer at the sphere centre,
    /// every impact by the swept test. Every recording made before it.
    SphereCentre,
    /// **The original's, as both builds read**: steer at the target's
    /// position; a shot that arrives within a metre of it is spent there
    /// without the world ray. On a static that is a strike (the struck
    /// node is the static's own, flagged `0x200`). On an actor it is **a
    /// burst that delivers nothing**: the node taken as struck is the
    /// chassis's top node, `obj->[0x40]`, whose descriptor is the `DUMMY`
    /// placement's (category `0x70` on 123 of the 124 chassis, `0` on
    /// `WARHAWK`, in both archives), which the hit dispatch does not take
    /// for an actor's (`0x100111CC`), so no damage, heat or beacon is
    /// delivered and only the terminal effect goes up.
    #[default]
    Original,
    /// The original's aim and arrival, **with the arrival striking an actor
    /// outright** as a hit at the shot's place: what wave 5's F6 reported
    /// the original did, which the owner agreed to (his Q8 of stage 2). A
    /// departure, offered by `MERCS_MISSILE_AIM=strike` for him to choose.
    Strike,
}

/// **Which original build's seeker law steers a guided shot**: an
/// instrument for comparing the two builds (wave 5's MC7), set by a harness
/// on [`ProjectilePool::seeker_law`]. No flight, lever or ruleset selects
/// it; every mission flies [`SeekerLaw::SixteenBit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeekerLaw {
    /// The 16-bit build's (`0x10011A5E`), this project's seeker: Euclidean
    /// lengths, the pull toward the target scaled to [`SEEKER_NEAR_SCALE`]
    /// inside [`SEEKER_NEAR_UNITS`], the arrival measured as a Euclidean
    /// distance.
    #[default]
    SixteenBit,
    /// The 8-bit build's (`0x1000C370`): the vector to the target and the
    /// velocity are both divided by the octagonal estimate
    /// [`octagonal_length`] (`0x1000C418`–`0x1000C43E`, and the normaliser
    /// `0x100348D0` the velocity goes through), the pull is never scaled
    /// (there is no near constant), and the arrival compares `0x64` against
    /// the same estimate (`0x1000C441`). Its 16.16 fixed-point rounding is
    /// not reproduced.
    EightBit,
}

impl SeekerLaw {
    /// A vector's length as this law measures it.
    #[must_use]
    pub fn length(self, v: Vector3) -> f32 {
        match self {
            Self::SixteenBit => (v.x * v.x + v.y * v.y + v.z * v.z).sqrt(),
            Self::EightBit => octagonal_length(v),
        }
    }
}

/// **The 8-bit build's length estimate**: the largest of the three
/// magnitudes plus a quarter of the other two, `(4 max + mid + min) >> 2`
/// (`0x1000C418`–`0x1000C43E`, and again in `0x100348D0`). Exact along an
/// axis, about 12 per cent short on a flat diagonal and 13 on a full one.
#[must_use]
pub fn octagonal_length(v: Vector3) -> f32 {
    let mut a = [v.x.abs(), v.y.abs(), v.z.abs()];
    a.sort_by(f32::total_cmp);
    a[2] + (a[1] + a[0]) / 4.0
}

/// Inside this range the seeker's steering is scaled down:
/// `[0x10087180]`, `3,000.0`.
pub const SEEKER_NEAR_UNITS: f32 = 3_000.0;

/// The scale it takes there: `[0x10087184]`, `0.95`.
pub const SEEKER_NEAR_SCALE: f32 = 0.95;

/// Entries in the main projectile pool.
pub const POOL_CAPACITY: usize = 255;

/// One live projectile.
///
/// `elapsed` and `remaining` are both carried because the original carries
/// both: they are advanced in opposite directions by the same delta and are not
/// redundant, since the initial remaining is adjusted for cadence overshoot
/// while elapsed starts at zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projectile {
    pub position: Vector3,
    /// World units per tick, and **it changes** when the projectile falls.
    pub velocity: Vector3,
    /// Constant acceleration, in world units per tick squared.
    ///
    /// Vertical only in practice: the creator writes the horizontal pair as
    /// literal zeroes. Carried as a full vector because the original carries
    /// one, and because the integrator runs per axis regardless.
    pub acceleration: Vector3,
    pub elapsed_ticks: i32,
    pub remaining_ticks: i32,
    /// Damage the dispatcher applies on a valid impact.
    pub damage: f32,
    /// Heat added to the target's input accumulator on a valid impact.
    pub heat_payload: f32,
    /// The actor that fired it, so it cannot strike its own launcher.
    pub source: u32,
    /// **What this projectile is steering at**, or `None` for a shot that
    /// steers at nothing.
    ///
    /// The creator copies the firing slot's latched target onto every
    /// projectile of the cycle (`0x1006C8A2`), and the value is the target
    /// handle's own — the same id [`Target::actor`] carries, so the seeker
    /// finds its target in the very slice the collision pass is given.
    ///
    /// **Cleared, rather than the shot being cancelled, when the target is
    /// gone**: the seeker zeroes the acceleration and drops this, and the
    /// missile carries on ballistically from wherever it had reached.
    pub target: Option<u32>,
    /// The effect the projectile spawns where it dies, from the weapon record's
    /// `+0x14`. `-1` for a round that spawns nothing.
    ///
    /// **Carried on the projectile rather than looked up at impact**, which is
    /// the recovered dataflow: `0x1006C870` copies the weapon record's field
    /// onto the projectile at `+0x08` when it is created, and `0x10011D88` reads
    /// it back on death. Nothing else writes that field, so a projectile's
    /// terminal effect is decided at the muzzle and cannot change in flight.
    pub impact_effect: i32,
    /// The weapon type the slot was allocated for, record `+0x10`; the pool
    /// entry's `+0x00`. It names the authored model the shot flies as and
    /// selects the trail. See [`ProjectilePool::bind`].
    pub weapon_type: i32,
    /// **Whether a Streak fired it** (a record named `SSRM`,
    /// [`crate::weapon_catalog::is_streak`]): the Streaks share the LRMs'
    /// weapon type, so the type cannot say. Nothing the original does reads
    /// it; `RULE` 111 leaves a Streak's seeker as recovered
    /// ([`crate::missile_agility`]).
    pub streak: bool,
    /// Whether the creator registered a point light for this shot
    /// (`0x1006CABC`): the first projectile of its firing cycle carries one,
    /// of [`LIGHT_RADIUS`] and [`LIGHT_GREY`] grey unless its model's first
    /// face is flat-coloured, moved with the shot every update (`0x1001189C`)
    /// and freed at its death (`0x10011D94`). A renderer lights the world
    /// from it; see `docs/reverse-engineering/dynamic-lighting.md`.
    pub carries_light: bool,
    /// The last update's move, `to - from`, for the trail the missile types
    /// shed along it (`0x1001193E`). Zero until the first update.
    pub moved: Vector3,
    /// Ticks since the last trail cloud was shed, towards
    /// [`crate::effects::TRAIL_UPDATE_TICKS`]: the original sheds a missile's
    /// trail once per frame from its per-frame projectile update, and this
    /// paces that to the reference frame as the debris trail is paced, so a
    /// tick-stepped pool sheds a third of the clouds rather than three
    /// times the original's. See [`ProjectilePool::update_in_world`].
    pub trail_ticks: i32,
    /// Where the last trail cloud was shed from, which is where the next
    /// one starts: the cloud spans the whole move since.
    pub trail_start: Vector3,
    /// **The ordnance camera rides it** (`+0x5C`): set when the player's
    /// `ORDINANCE_VIEW` (or the weapon-view pane) acquires it, and gone with
    /// the entry. See [`ProjectilePool::ordnance_tracked`].
    pub ordnance_camera: bool,
    /// **The target this shot arrived at** under [`Aim::Position`]: the
    /// seeker's flag (`+0x48 & 0x8000`), raised at the end of the update that
    /// brought the shot within [`SEEKER_ARRIVAL_UNITS`] of what it steers at,
    /// and spent at the head of the next, which takes the shot where it is.
    pub arrived: Option<u32>,
}

/// **The missile weapon types**, whose newest shot the ordnance camera can
/// take (`0x1006CC3B`–`0x1006CC61`): the SRMs and the infantry Streaks (3),
/// the LRMs and the other Streaks (4), torpedo (9), Arrow IV (10) and NARC
/// (12).
#[must_use]
pub fn is_ordnance(weapon_type: i32) -> bool {
    matches!(weapon_type, 3 | 4 | 9 | 10 | 12)
}

/// The weapon types whose update sheds a trail cloud from the previous
/// position along the move, `0x10011906`–`0x10011968`: the switch on
/// `type - 3` sends `3`, `4`, `9`, `10` and `12` to `0x1004DCC4` and every
/// other type to the return. The same five are the types the creator
/// scatters at the muzzle and the anti-missile system's detector and
/// intercept pass (`0x1000CCE5`, `0x1000D0C8`) look for.
pub const TRAIL_TYPES: [i32; 5] = [3, 4, 9, 10, 12];
/// The one type whose creation registers a tracer puff ahead of the round,
/// `0x1006CA61`: the ballistic type, machine guns and autocannon.
pub const TRACER_TYPE: i32 = 5;

/// **Whether a shot of this weapon type plants a NARC beacon** on the Mech
/// it strikes: the impact tests the projectile's `+0x04`, its class's
/// `+0x08` flags copied whole, for bit `0x80` (16-bit `0x10011204`, 8-bit
/// `0x1000BE06`). That bit is set on `cNARC` and `NARC` and nothing else in
/// the catalog, and those two are exactly the records of type `12`, so the
/// type the projectile already carries answers for it
/// (`weapon_catalog`'s `only_the_narc_records_plant_a_beacon`).
#[must_use]
pub fn plants_beacon(weapon_type: i32) -> bool {
    weapon_type == 12
}
/// How far ahead of the muzzle, in velocities, the tracer puff is placed:
/// `[0x100883F0]` at `0x1006CA81`.
pub const TRACER_LEAD_VELOCITIES: f32 = 2.0;
/// The half-width of the spawn scatter a [`TRAIL_TYPES`] round takes,
/// `0x1006DFE8`: one uniform draw of `0..200` less `100`, applied along
/// the horizontal perpendicular and along a second vector built from it.
pub const SCATTER_UNITS: i32 = 200;
/// The light a projectile registers: radius `0x461C4000` at `0x1006CAED`.
pub const LIGHT_RADIUS: f32 = 10_000.0;
/// Its colour on every channel unless the model gives one, `0x3E4CCCCD`
/// at `0x1006CAF4`.
pub const LIGHT_GREY: f32 = 0.2;
/// The ground mark's half-size, `0x44FA0000` at `0x1005C481`: the kind-`2`
/// mark the creator places at the shot's node `(x, 0, z)` (`0x1006CC1F`),
/// which the mark pool's per-frame update re-reads from the node
/// (`0x1005C1B9`–`0x1005C229`) so the glow travels under the shot, and
/// which the death frees (`0x10011DA4`). A renderer draws it under the
/// projectile's current position.
pub const MARK_SIZE: f32 = 2_000.0;

/// Whether a weapon type sheds the missile trail.
#[must_use]
pub fn sheds_trail(weapon_type: i32) -> bool {
    TRAIL_TYPES.contains(&weapon_type)
}

/// The spawn offset a scattered round takes, `0x1006DFE8`–`0x1006E088`,
/// given the launch direction and the draw `k` in `-100..100`.
///
/// **As read, including what looks like a slip.** The first vector is the
/// horizontal perpendicular `p = normalise(-dz, 0, dx)`; the offset adds
/// `k·p` on X and Z. The second is built as
/// `q = (dy·p.z, dz·p.x + p.z·dx, -(p.x·dy))` — its middle term adds where a
/// cross product would subtract, so for a level shot it is `(dx² − dz²)/|p|`
/// on Y: a full vertical scatter along the axes and none at forty-five
/// degrees. The offset adds `k·q` on all three axes. Reproduced rather than
/// corrected, because it is the spread the original's volleys have.
#[must_use]
pub fn scatter_offset(direction: Vector3, k: f32) -> Vector3 {
    let (dx, dy, dz) = (direction.x, direction.y, direction.z);
    let length = (dz * dz + dx * dx).sqrt();
    if length <= 0.0 {
        return Vector3::default();
    }
    let p = Vector3 {
        x: -dz / length,
        y: 0.0,
        z: dx / length,
    };
    let q = Vector3 {
        x: dy * p.z,
        y: dz * p.x + p.z * dx,
        z: -(p.x * dy),
    };
    Vector3 {
        x: k * p.x + k * q.x,
        y: k * q.y,
        z: k * p.z + k * q.z,
    }
}

/// What a caller asks the pool to create.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawn {
    pub position: Vector3,
    /// Launch velocity, from `WeaponClass::launch_velocity`.
    pub velocity: Vector3,
    /// Constant acceleration, from `WeaponClass::launch_acceleration`.
    pub acceleration: Vector3,
    pub damage: f32,
    pub heat_payload: f32,
    pub source: u32,
    /// The weapon record's `+0x14`; see [`Projectile::impact_effect`].
    pub impact_effect: i32,
    /// The weapon record's lifetime, before the cadence adjustment.
    pub lifetime_ticks: i32,
    /// The slot's cadence remainder at the moment this shot was emitted.
    ///
    /// A shot is emitted *partway* through an update, and this is how far past
    /// its cadence threshold the accumulator had run when it was. Subtracting
    /// it is what stops a projectile emitted early in a long update from
    /// receiving the whole update's worth of extra life.
    pub cadence_remainder: i32,
    /// The record's weapon type, which chooses the slot. See
    /// [`Projectile::weapon_type`].
    pub weapon_type: i32,
    /// Whether a Streak fired it. See [`Projectile::streak`].
    pub streak: bool,
    /// Whether the shot opened its firing cycle, which is what gives it a
    /// light. See [`Projectile::carries_light`].
    pub carries_light: bool,
    /// The target the firing cycle latched, if any. See
    /// [`Projectile::target`].
    pub target: Option<u32>,
}

impl Spawn {
    /// Remaining lifetime at creation: the record's value less the overshoot.
    ///
    /// Floored at zero. A remainder longer than the whole lifetime is only
    /// reachable with a cadence longer than the lifetime, which no shipped
    /// record has, and a negative remaining would read as already expired in a
    /// way an unsigned field could not express.
    #[must_use]
    pub fn initial_remaining(&self) -> i32 {
        (self.lifetime_ticks - self.cadence_remainder).max(0)
    }
}

/// A candidate the pool tests impacts against.
///
/// **An axis-aligned box and a bounding sphere, which is what the original
/// tests.** Its collider is two-stage: `0x10018AD5` gates every candidate on a
/// ray/sphere test at `0x100047FF`, and only a survivor reaches the slab test at
/// `0x10017F60`, which reads the six floats of the object's box. Both stages
/// over-cover the model, and neither can produce a false miss.
///
/// This carried a caller-supplied **sphere** for several stages, and its radius
/// was a stand-in of 3,000 units — a thirty-metre ball centred on an actor's feet,
/// around a Mech eleven and a half metres tall. Nothing missed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub actor: u32,
    /// The box's low corner, in world units.
    pub min: Vector3,
    /// The box's high corner.
    pub max: Vector3,
    /// The broad-phase sphere's centre.
    ///
    /// **Not the box's centre.** The original places it at the midpoint of the
    /// vertex box and takes the radius as the exact greatest distance from there to
    /// any vertex, so the sphere encloses the *model* and not necessarily the box.
    pub sphere_centre: Vector3,
    pub sphere_radius: f32,
    /// The polygons that refine the box, for a candidate whose node kind is `5`.
    ///
    /// **The box is the root of a hierarchy, not the volume.** `0x100183D6` hands
    /// `0x1001AAA0` the object's own box at `+0x4C` as the first node of a
    /// bounding-volume descent, and the descent's leaves are polygons tested
    /// against the mesh's vertex array. So a kind-`5` candidate is a kind-`0`
    /// candidate plus a refinement: sphere, then box, then the surface itself.
    ///
    /// `None` is a kind-`0` or kind-`1` candidate, where the box **is** the
    /// volume. The two must not be conflated — a terrain sheet's box is mostly
    /// air, and treating it as solid stops every shot fired over the valley it
    /// spans.
    pub polygons: Option<PolygonRange>,
    /// Whether this candidate's node kind **contributes a support height**, which
    /// is node kinds `0` and `5` and nothing else.
    ///
    /// Carried because the avoidance dismissal asks it. `0x10018972` phrases the
    /// question as "does this kind have a *third* entry in the collider dispatch
    /// table", and the two kinds with one are exactly the two the support query
    /// keeps a candidate from — so the runtime's own test for "can something stand
    /// on this" is a lookup in the collider table. See
    /// `mercs_sim::steering::WALKABLE_NORMAL_Y`.
    pub contributes_support: bool,
}

/// Where a candidate's polygons sit in the caller's shared array.
///
/// A range rather than an owned list because a `Target` is `Copy` and is built
/// per tick; the polygons are world-space and are built once with the mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolygonRange {
    pub start: u32,
    pub count: u32,
}

impl Target {
    /// A box centred on `centre` with the given half-extents, and the sphere that
    /// encloses it.
    ///
    /// For a caller that has no model to measure. The sphere is the box's
    /// half-diagonal, which is the smallest one that certainly encloses it — larger
    /// than the original's, and therefore still incapable of a false miss.
    #[must_use]
    pub fn boxed(actor: u32, centre: Vector3, half_extents: Vector3) -> Self {
        let half = Vector3 {
            x: half_extents.x.abs(),
            y: half_extents.y.abs(),
            z: half_extents.z.abs(),
        };
        Self {
            actor,
            min: Vector3 {
                x: centre.x - half.x,
                y: centre.y - half.y,
                z: centre.z - half.z,
            },
            max: Vector3 {
                x: centre.x + half.x,
                y: centre.y + half.y,
                z: centre.z + half.z,
            },
            sphere_centre: centre,
            sphere_radius: (half.x * half.x + half.y * half.y + half.z * half.z).sqrt(),
            polygons: None,
            contributes_support: false,
        }
    }

    /// A cube of `radius` about `centre`, which is what a caller with only a
    /// radius can honestly say.
    #[must_use]
    pub fn cube(actor: u32, centre: Vector3, radius: f32) -> Self {
        Self::boxed(
            actor,
            centre,
            Vector3 {
                x: radius,
                y: radius,
                z: radius,
            },
        )
    }

    /// A sphere of `radius` about `centre`: the broad-phase sphere is exactly
    /// that, and the box is the cube it fits in, so a segment that reaches the
    /// box has already met the sphere and the volume tested is the sphere's.
    /// For a body known only by a centre and a reach — a thrown part.
    #[must_use]
    pub fn sphere(actor: u32, centre: Vector3, radius: f32) -> Self {
        Self {
            sphere_radius: radius.abs(),
            ..Self::cube(actor, centre, radius)
        }
    }
}

/// A chassis's hit volume in its own frame, for a caller that has measured one.
///
/// **The original recomputes the box from world-space vertices on every
/// transform**, so a Mech's box changes shape as it turns. Reproducing that
/// exactly would put the vertex array inside the simulation loop, which this
/// crate cannot see. What it takes instead is the model's own box and sphere, and
/// [`ActorVolume::in_world`] turns them by the actor's body pitch and heading.
///
/// **That over-covers, by a bounded and small amount.** Rotating the box and then
/// re-axis-aligning it gives the box of the rotated *box*, where the original
/// gives the box of the rotated *vertices*, and the first contains the second. For
/// a roughly Mech-shaped hull the difference is a few per cent of the footprint;
/// against the thirty-metre sphere this replaces it is nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorVolume {
    /// The box's centre, relative to the actor's origin — which is its feet.
    pub centre: Vector3,
    /// Half the box's size on each axis, in the chassis's own frame.
    pub half_extents: Vector3,
    /// The broad-phase sphere's centre, relative to the actor's origin.
    pub sphere_centre: Vector3,
    /// Its radius, which the original measures to the furthest vertex.
    pub sphere_radius: f32,
}

impl ActorVolume {
    /// Place the volume at a world position, heading and body pitch.
    ///
    /// **The pitch first, about the feet on the chassis's `X`**, the way a
    /// toppled body is drawn and the way `MechState::body_point` places a
    /// point on it — the original re-measures the box from world-space
    /// vertices whenever the node transforms, so a body lying at ninety
    /// degrees is swept as it lies, along its length and not above it.
    /// Positive pitch tips the top forward, toward `+Z`. Then the heading
    /// about `Y`. Each turn mixes one pair of half-extents: a box pitched by
    /// `p` spans `|hy cos p| + |hz sin p|` on `y` and the mirror on `z`, and
    /// turned by `t` spans `|hx cos t| + |hz sin t|` on `x` and the mirror
    /// on `z`; the box of the turned box, which contains the box of the
    /// turned vertices.
    #[must_use]
    pub fn in_world(
        &self,
        actor: u32,
        position: Vector3,
        heading_degrees: f32,
        pitch_degrees: f32,
    ) -> Target {
        let (pitch_sin, pitch_cos) = pitch_degrees.to_radians().sine_cosine();
        let pitch = |y: f32, z: f32| (y * pitch_cos - z * pitch_sin, y * pitch_sin + z * pitch_cos);
        let (centre_y, centre_z) = pitch(self.centre.y, self.centre.z);
        let half_y =
            (self.half_extents.y * pitch_cos).abs() + (self.half_extents.z * pitch_sin).abs();
        let half_z =
            (self.half_extents.y * pitch_sin).abs() + (self.half_extents.z * pitch_cos).abs();
        let (sphere_y, sphere_z) = pitch(self.sphere_centre.y, self.sphere_centre.z);

        let radians = heading_degrees.to_radians();
        let (sin, cos) = (radians.sine(), radians.cosine());
        let turn = |x: f32, z: f32| (x * cos + z * sin, -x * sin + z * cos);

        let (centre_x, centre_z) = turn(self.centre.x, centre_z);
        let half_x = (self.half_extents.x * cos).abs() + (half_z * sin).abs();
        let half_z = (self.half_extents.x * sin).abs() + (half_z * cos).abs();
        let (sphere_x, sphere_z) = turn(self.sphere_centre.x, sphere_z);

        let centre = Vector3 {
            x: position.x + centre_x,
            y: position.y + centre_y,
            z: position.z + centre_z,
        };
        Target {
            actor,
            min: Vector3 {
                x: centre.x - half_x,
                y: centre.y - half_y,
                z: centre.z - half_z,
            },
            max: Vector3 {
                x: centre.x + half_x,
                y: centre.y + half_y,
                z: centre.z + half_z,
            },
            sphere_centre: Vector3 {
                x: position.x + sphere_x,
                y: position.y + sphere_y,
                z: position.z + sphere_z,
            },
            sphere_radius: self.sphere_radius,
            // An actor is a box; only world geometry authors a hierarchy, and
            // nothing stands on a Mech.
            polygons: None,
            contributes_support: false,
        }
    }
}

/// Where a chassis's shots leave it, per body location, in its own frame.
///
/// **Authored, not derived.** A chassis carries one fire-origin node per body
/// location and the original hands the node's world position to the projectile
/// creator as the shot's origin — so an arm weapon fires from the arm and a head
/// weapon from the head. `None` for a location the chassis authors nothing for,
/// which falls back to the caller's
/// [`StandIns::muzzle_height`](crate::mission_runtime::StandIns::muzzle_height).
///
/// Indexed zero-based in the `MEK` record's own order: head, left torso, centre
/// torso, right torso, left arm, right arm, left leg, right leg — the same order
/// [`crate::weapons::WeaponMount::location`] carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FireOrigins {
    pub locations: [Option<Vector3>; crate::mech::SECTION_COUNT],
    /// Where the torso node sits in the chassis's frame: the pivot an
    /// origin that hangs off the torso turns about. `None` where the caller
    /// measured no torso, which turns every non-leg origin about the feet
    /// by the torso heading, as before the skeleton was read.
    pub torso_pivot: Option<Vector3>,
    /// Which origins hang off the torso node — the head, the three torsos
    /// and, through the shoulder line, the arms on every shipped Mech —
    /// and so compose the torso's pan and tilt about the pivot. The legs
    /// hang off the root and turn with the leg heading alone.
    pub torso_hung: [bool; crate::mech::SECTION_COUNT],
    /// **The aim node**, in the chassis's frame relative to the feet, where
    /// the caller measured one.
    ///
    /// It is not a body location and so cannot live in [`Self::locations`]:
    /// the `EYEO` marker names one node per chassis, the loader stores it on
    /// the actor's object at `+0x44`, and the direction helper reads every
    /// shot's facing off it while the view fill positions the cockpit camera
    /// at the same node. **So the eye and the fire's centre line are one
    /// node**, which is what makes it the right place to cast a convergence
    /// ray from: ADR 0018 asked whether the eye should reach this crate or
    /// whether a couple of hundred units of parallax should be accepted, and
    /// the answer is that there is no parallax to accept. See
    /// `mercs_app::geometry::CockpitEye`.
    ///
    /// It hangs off the torso like the head and the arms do on every shipped
    /// chassis, so it composes through [`Self::aim_offset`] rather than
    /// through the section path.
    pub aim_origin: Option<Vector3>,
    /// Whether it hangs off the torso node, as [`Self::torso_hung`] says for
    /// a body location. Where it does not, it turns about the feet by the
    /// torso heading alone and takes no tilt, which is what a muzzle with no
    /// pivot does.
    pub aim_hung: bool,
    /// **An emplacement's tilt node**, in the chassis's frame, where the tilt
    /// turns an origin that hangs off it. `None` for every other chassis,
    /// whose tilt is applied with the pan about [`Self::torso_pivot`].
    ///
    /// The class 3 physical update turns the pan node about `Y` and the tilt
    /// node, a child of it, about `X` (`0x10058A82`–`0x10058AFA`), so a gun's
    /// muzzle tilts about the tilt node and the whole mount pans about the pan
    /// node. See `docs/behavior/class-3-emplacements.md`.
    pub tilt_pivot: Option<Vector3>,
    /// Which origins hang off the tilt node. The rest of the mount pans and
    /// does not tilt.
    pub tilt_hung: [bool; crate::mech::SECTION_COUNT],
    /// Whether the aim node hangs off the tilt node.
    pub aim_tilt_hung: bool,
    /// **The second aim node**, the chassis's second `THNG` registration, in
    /// the chassis's frame: the bare node a Mech's arms hang off, a tank's
    /// barrel. The shared family's physical update elevates it toward a point
    /// on the aim ray (`0x1003A1DF`); see [`crate::aim_distance`]. `None` for
    /// a chassis with no second node and for an emplacement, whose tilt node
    /// is the same registration and is turned by the tilt instead.
    pub elevation_origin: Option<Vector3>,
    /// Whether it hangs off the torso node, as [`Self::aim_hung`] says for the
    /// aim node.
    pub elevation_hung: bool,
    /// **Which origins hang off the second aim node** — a Mech's arms — and
    /// so turn with its elevation about [`Self::elevation_origin`] before the
    /// torso carries them. The original reads a muzzle off the posed tree,
    /// so an arm's muzzle follows the arm; see [`Self::offset_elevated`].
    pub elevation_sections: [bool; crate::mech::SECTION_COUNT],
}

impl FireOrigins {
    /// No authored origin for any location.
    #[must_use]
    pub fn none() -> Self {
        Self {
            locations: [None; crate::mech::SECTION_COUNT],
            torso_pivot: None,
            torso_hung: [false; crate::mech::SECTION_COUNT],
            aim_origin: None,
            aim_hung: false,
            tilt_pivot: None,
            tilt_hung: [false; crate::mech::SECTION_COUNT],
            aim_tilt_hung: false,
            elevation_origin: None,
            elevation_hung: false,
            elevation_sections: [false; crate::mech::SECTION_COUNT],
        }
    }

    /// The world offset of one location's origin, composed through its
    /// parent chain as the chassis authors it.
    ///
    /// **The facing is the torso's, not the legs'.** Every fire origin except the
    /// two leg ones hangs off a node the torso carries, so it swings with the
    /// torso pan; taking the leg heading instead puts an arm weapon's muzzle on
    /// the wrong side of the Mech whenever the torso is turned, which is most of
    /// a fight. The legs take the leg heading, which is what a caller passes as
    /// `heading_degrees`.
    ///
    /// **And the tilt, about the pivot.** An origin that hangs off the torso
    /// (`torso_hung`, with a `torso_pivot` measured) is taken relative to the
    /// pivot, pitched by the torso's presentation tilt about the chassis's
    /// `X` — positive raising what is ahead of the pivot — then turned by the
    /// torso heading, and put back on the pivot, which itself turns with the
    /// legs. That is the pose the torso node is drawn in (`pose::torso_channels`,
    /// yaw then pitch about the node), so a muzzle sits where the barrel is
    /// when the torso is pitched. Arm articulation is not in the animation, so
    /// the shoulder line composes the pan and the tilt only. An origin with no
    /// pivot to turn about is turned about the feet by the torso heading, with
    /// no tilt, as before.
    ///
    /// Returns `None` for a location with no authored origin, and for `None`
    /// itself — a weapon whose mount did not resolve — so a caller can tell those
    /// apart from an origin of zero, which is a real answer meaning "at the feet".
    #[must_use]
    pub fn offset(
        &self,
        location: Option<u8>,
        torso_heading_degrees: f32,
        heading_degrees: f32,
        torso_pitch_degrees: f32,
    ) -> Option<Vector3> {
        self.offset_elevated(
            location,
            torso_heading_degrees,
            heading_degrees,
            torso_pitch_degrees,
            0.0,
        )
    }

    /// [`Self::offset`] with the **second aim node's elevation**: an origin
    /// that hangs off it (a Mech's arm) is first turned about the node by
    /// `elevation_degrees` on the chassis's `X`, positive pitching it down —
    /// the pose channel's sense, `crate::aim_distance::elevation_channel_degrees`
    /// — and then carried by the torso as ever.
    #[must_use]
    pub fn offset_elevated(
        &self,
        location: Option<u8>,
        torso_heading_degrees: f32,
        heading_degrees: f32,
        torso_pitch_degrees: f32,
        elevation_degrees: f32,
    ) -> Option<Vector3> {
        let index = usize::from(location?);
        let origin = (*self.locations.get(index)?)?;
        let origin = match self.elevation_origin {
            Some(node)
                if elevation_degrees != 0.0
                    && self.elevation_sections.get(index).copied().unwrap_or(false) =>
            {
                pitch_about(origin, node, -elevation_degrees)
            }
            _ => origin,
        };
        let turn = |point: Vector3, degrees: f32| {
            let radians = degrees.to_radians();
            let (sin, cos) = (radians.sine(), radians.cosine());
            Vector3 {
                x: point.x * cos + point.z * sin,
                y: point.y,
                z: -point.x * sin + point.z * cos,
            }
        };
        if matches!(index, LEFT_LEG | RIGHT_LEG) {
            return Some(turn(origin, heading_degrees));
        }
        let hung = self.torso_hung.get(index).copied().unwrap_or(false);
        let tilted = self.tilt_hung.get(index).copied().unwrap_or(false);
        Some(self.carried(
            origin,
            self.torso_pivot.filter(|_| hung),
            tilted,
            torso_heading_degrees,
            heading_degrees,
            torso_pitch_degrees,
        ))
    }

    /// One point of the chassis carried into the world by the torso it hangs
    /// off, or by the torso heading alone where there is no pivot to turn
    /// about.
    ///
    /// **The composition both callers share**, so the aim node and a
    /// torso-hung muzzle cannot drift apart. They were written twice for one
    /// commit and it was already one line from being wrong: the pivot turns
    /// with the **legs** and the offset about it with the **torso**, which is
    /// the pose the torso node is drawn in.
    ///
    /// **With a tilt pivot** (an emplacement) the tilt is taken about the tilt
    /// node, for an origin that hangs off it, before the pan swings the result
    /// about the pan node; an origin on the mount alone is panned and not
    /// tilted.
    fn carried(
        &self,
        origin: Vector3,
        pivot: Option<Vector3>,
        tilted: bool,
        torso_heading_degrees: f32,
        heading_degrees: f32,
        torso_pitch_degrees: f32,
    ) -> Vector3 {
        if let (Some(tilt), Some(_)) = (self.tilt_pivot, pivot) {
            let origin = if tilted {
                pitch_about(origin, tilt, torso_pitch_degrees)
            } else {
                origin
            };
            return Self {
                tilt_pivot: None,
                ..*self
            }
            .carried(
                origin,
                pivot,
                false,
                torso_heading_degrees,
                heading_degrees,
                0.0,
            );
        }
        let turn = |point: Vector3, degrees: f32| {
            let radians = degrees.to_radians();
            let (sin, cos) = (radians.sine(), radians.cosine());
            Vector3 {
                x: point.x * cos + point.z * sin,
                y: point.y,
                z: -point.x * sin + point.z * cos,
            }
        };
        let Some(pivot) = pivot else {
            return turn(origin, torso_heading_degrees);
        };
        let (pitch_sin, pitch_cos) = torso_pitch_degrees.to_radians().sine_cosine();
        let about_pivot = Vector3 {
            x: origin.x - pivot.x,
            y: origin.y - pivot.y,
            z: origin.z - pivot.z,
        };
        let pitched = Vector3 {
            x: about_pivot.x,
            y: about_pivot.y * pitch_cos + about_pivot.z * pitch_sin,
            z: -about_pivot.y * pitch_sin + about_pivot.z * pitch_cos,
        };
        let swung = turn(pitched, torso_heading_degrees);
        let pivot = turn(pivot, heading_degrees);
        Vector3 {
            x: pivot.x + swung.x,
            y: pivot.y + swung.y,
            z: pivot.z + swung.z,
        }
    }
}

/// A point pitched about a pivot by `degrees` on the chassis's `X`, positive
/// raising what is ahead of the pivot: the tilt [`FireOrigins::carried`]
/// applies.
fn pitch_about(point: Vector3, pivot: Vector3, degrees: f32) -> Vector3 {
    let (sin, cos) = degrees.to_radians().sine_cosine();
    let (y, z) = (point.y - pivot.y, point.z - pivot.z);
    Vector3 {
        x: point.x,
        y: pivot.y + y * cos + z * sin,
        z: pivot.z - y * sin + z * cos,
    }
}

impl FireOrigins {
    /// **Which muzzle a weapon in `location` fires from** under `rule`
    /// (`RULE` version 97, [`crate::missing_muzzles`]): its own location's
    /// authored origin, else its side pair's, else the aim node, by what
    /// this chassis authors.
    #[must_use]
    pub fn muzzle_source(
        &self,
        location: Option<u8>,
        rule: crate::missing_muzzles::MissingMuzzles,
    ) -> crate::missing_muzzles::MuzzleSource {
        crate::missing_muzzles::source(
            rule,
            location,
            |l| {
                self.locations
                    .get(usize::from(l))
                    .is_some_and(Option::is_some)
            },
            self.aim_origin.is_some(),
        )
    }

    /// The world offset of the muzzle `source` names, composed as that node
    /// is: a location's (its own or its side pair's) by
    /// [`Self::offset_elevated`], with that location's skeleton; the aim
    /// node by [`Self::aim_offset`]. `None` for the stand-in, which the
    /// caller places.
    #[must_use]
    pub fn source_offset(
        &self,
        source: crate::missing_muzzles::MuzzleSource,
        torso_heading_degrees: f32,
        heading_degrees: f32,
        torso_pitch_degrees: f32,
        elevation_degrees: f32,
    ) -> Option<Vector3> {
        use crate::missing_muzzles::MuzzleSource;
        match source {
            MuzzleSource::Own(location) | MuzzleSource::SidePair(location) => self.offset_elevated(
                Some(location),
                torso_heading_degrees,
                heading_degrees,
                torso_pitch_degrees,
                elevation_degrees,
            ),
            MuzzleSource::AimNode => {
                self.aim_offset(torso_heading_degrees, heading_degrees, torso_pitch_degrees)
            }
            MuzzleSource::StandIn => None,
        }
    }

    /// The world offset of the aim node, composed exactly as a torso-hung
    /// muzzle is.
    ///
    /// `None` where the chassis authored no aim node, which is every model
    /// with no `EYEO` — scenery, and a vehicle. A caller with none casts from
    /// wherever it would have fired from instead.
    #[must_use]
    pub fn aim_offset(
        &self,
        torso_heading_degrees: f32,
        heading_degrees: f32,
        torso_pitch_degrees: f32,
    ) -> Option<Vector3> {
        Some(self.carried(
            self.aim_origin?,
            self.torso_pivot.filter(|_| self.aim_hung),
            self.aim_tilt_hung,
            torso_heading_degrees,
            heading_degrees,
            torso_pitch_degrees,
        ))
    }

    /// The world offset of the second aim node, composed as the aim node is.
    /// `None` where the chassis has none.
    #[must_use]
    pub fn elevation_offset(
        &self,
        torso_heading_degrees: f32,
        heading_degrees: f32,
        torso_pitch_degrees: f32,
    ) -> Option<Vector3> {
        Some(self.carried(
            self.elevation_origin?,
            self.torso_pivot.filter(|_| self.elevation_hung),
            false,
            torso_heading_degrees,
            heading_degrees,
            torso_pitch_degrees,
        ))
    }
}

/// A world-space offset or direction, turned by the **body's own pitch** —
/// the topple a stuck leg loss starts.
///
/// **The original never composes this; it re-measures.** A muzzle is the world
/// position of the node at object `+0x48` and a shot's direction comes from the
/// world *rotation* of the aim node at `+0x44` (`0x1006DEFD`, `0x1006DE54`),
/// and both are read out of the transform tree after the physical update has
/// turned the body. So a toppled Mech's barrels are where the fallen barrels
/// are and its fire goes where they point. This project composes each from the
/// chassis's own frame instead, and until 2026-09-06 composed only the torso's
/// pan and tilt and the legs' heading — nothing carried the body's `+0x5C`, so
/// a Mech lying on its face fired from the height and along the line of one
/// standing up.
///
/// The turn is about the **body's** `X` at the feet, which is the axis the
/// renderer and [`crate::mech::MechState::body_point`] pitch about: back out
/// of the heading, pitch, and turn back into it. A Mech on its feet has a
/// pitch of exactly zero and is returned untouched, which is what keeps every
/// standing shot's arithmetic — and the soak's fingerprint — as it was.
#[must_use]
pub fn body_pitched(point: Vector3, heading_degrees: f32, body_pitch_degrees: f32) -> Vector3 {
    if body_pitch_degrees == 0.0 {
        return point;
    }
    let turn = |point: Vector3, degrees: f32| {
        let radians = degrees.to_radians();
        let (sin, cos) = (radians.sine(), radians.cosine());
        Vector3 {
            x: point.x * cos + point.z * sin,
            y: point.y,
            z: -point.x * sin + point.z * cos,
        }
    };
    let body = turn(point, -heading_degrees);
    let (sin, cos) = body_pitch_degrees.to_radians().sine_cosine();
    let pitched = Vector3 {
        x: body.x,
        y: body.y * cos - body.z * sin,
        z: body.y * sin + body.z * cos,
    };
    turn(pitched, heading_degrees)
}

/// Body-location index of the left leg, which turns with the legs and not the torso.
pub const LEFT_LEG: usize = 6;
/// Body-location index of the right leg.
pub const RIGHT_LEG: usize = 7;

/// Where a point that hangs off the torso sits **in the chassis's frame**
/// once the torso is panned and tilted: taken relative to the pivot,
/// pitched about the chassis's `X` — positive raising what is ahead of the
/// pivot — turned by the pan, and put back on the pivot. The leg heading
/// and the body's own pitch are the caller's to apply after, in that order,
/// as [`crate::mech::MechState::body_point`] does.
///
/// **The same composition [`FireOrigins::offset`] gives a torso-hung muzzle**,
/// and the one the cockpit eye takes: the original's aim node hangs off the
/// torso like the muzzles do, and the view is positioned at it. Kept apart
/// from `offset` rather than shared with it so the muzzle path's arithmetic —
/// and with it the soak's fingerprint — stays byte for byte what it was.
#[must_use]
pub fn torso_hung_point(
    origin: Vector3,
    pivot: Vector3,
    pan_degrees: f32,
    pitch_degrees: f32,
) -> Vector3 {
    let (pitch_sin, pitch_cos) = pitch_degrees.to_radians().sine_cosine();
    let about_pivot = Vector3 {
        x: origin.x - pivot.x,
        y: origin.y - pivot.y,
        z: origin.z - pivot.z,
    };
    let pitched = Vector3 {
        x: about_pivot.x,
        y: about_pivot.y * pitch_cos + about_pivot.z * pitch_sin,
        z: -about_pivot.y * pitch_sin + about_pivot.z * pitch_cos,
    };
    let (pan_sin, pan_cos) = pan_degrees.to_radians().sine_cosine();
    Vector3 {
        x: pivot.x + pitched.x * pan_cos + pitched.z * pan_sin,
        y: pivot.y + pitched.y,
        z: pivot.z - pitched.x * pan_sin + pitched.z * pan_cos,
    }
}

/// The height below which the projectile update asks what is under the
/// shot, `[0x10087170]` at `0x100116F8`: zero, the ground plane's own
/// height. A shot above it is not tested against the ground at all.
pub const GROUND_TEST_BELOW: f32 = 0.0;
/// How far under its support a shot has to be before it has struck the
/// ground, `[0x10087174]` at `0x10011723`: twenty-five units.
pub const GROUND_PENETRATION_UNITS: f32 = 25.0;
/// The target an impact on the ground reports. Nothing stands behind it to
/// damage; the terminal effect is the whole of what it does. Above every
/// scenery and thrown-part identifier and no actor's.
pub const GROUND_TARGET: u32 = 0xFFFF_FFFE;

/// Where a step that ends under its support met the ground: the segment's
/// crossing of the support height, or its end if it began below.
///
/// The original hands `0x10051C77` the end position and the support height
/// and places the death there; whether that routine walks back along the
/// step is not read, so the crossing is this project's choice of the same
/// point to within a tick's travel.
fn ground_point(from: Vector3, to: Vector3, support: f32) -> Vector3 {
    let drop = from.y - to.y;
    let along = if drop > 0.0 {
        ((from.y - support) / drop).clamp(0.0, 1.0)
    } else {
        1.0
    };
    Vector3 {
        x: from.x + (to.x - from.x) * along,
        y: support,
        z: from.z + (to.z - from.z) * along,
    }
}

/// One projectile reaching one target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Impact {
    pub target: u32,
    pub source: u32,
    /// The effect to spawn where this landed; see
    /// [`Projectile::impact_effect`].
    pub impact_effect: i32,
    pub damage: f32,
    /// Added to the target's heat input **before** the damage dispatcher runs,
    /// which is the recovered order.
    pub heat_payload: f32,
    /// Where the projectile was when it struck: where its step's segment
    /// entered the target.
    pub position: Vector3,
    /// The unit direction the projectile was travelling in that step, so a
    /// resolver can ask what the shot's line meets past the entry, as the
    /// original's node test does with the model.
    pub direction: Vector3,
    /// The projectile's weapon type, [`Projectile::weapon_type`]: what tells
    /// a NARC's impact ([`plants_beacon`]).
    pub weapon_type: i32,
    /// **The seeker's arrival, not the swept test**, took the shot
    /// ([`Projectile::arrived`]): `position` is where it was, within a metre
    /// of what it steered at, and `target` what it steered at. What that
    /// delivers is the caller's rule ([`MissileAim`]).
    pub arrival: bool,
    /// **An anti-missile system shot it down** (`RULE` 112,
    /// [`crate::anti_missile`]): it ended where it was, its terminal effect
    /// played, and it delivers nothing to what it was locked on. `target` is
    /// what it was locked on, else [`GROUND_TARGET`].
    pub shot_down: bool,
    /// The pool entry the shot occupied, as [`SpawnOutcome::Created`] gave
    /// it: what lets a caller tie an impact back to the tick it was fired
    /// on (the player's attack instrument, [`crate::player_attack`]).
    pub entry: usize,
}

/// What one pool update produced.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PoolUpdate {
    pub impacts: Vec<Impact>,
    /// Projectiles whose remaining lifetime ran out without striking anything.
    pub expired: usize,
    /// The trails the surviving [`TRAIL_TYPES`] projectiles shed this update,
    /// each from where the shot was along how far it moved. The update's tail
    /// reaches the trail only for a shot that lived through the step
    /// (`0x100117C2` jumps past it on either death).
    pub trails: Vec<Trail>,
    /// The impacts (by their place in [`Self::impacts`]) met on an actor as
    /// its shooter saw it ([`ProjectilePool::update_seen`]); empty in single
    /// player.
    pub rewound: Vec<usize>,
}

/// **The actors as one shooter saw them** (ADR 0135): the boxes a shot of
/// his that [`rewinds`] meets them at, each the [`Target`] of that actor's
/// own id. A net game's server gives these; single player gives none.
#[derive(Debug, Clone, Copy)]
pub struct SeenTargets<'a> {
    /// The shooter: the [`Projectile::source`] his shots carry.
    pub source: u32,
    pub targets: &'a [Target],
}

/// **The weapon types a net game's server rewinds** (ADR 0135, lag
/// compensation): the direct-fire rounds that fly straight at what their
/// pilot aimed at, the lasers (`0`, `1`, `2`), the ballistic rounds of the
/// machine guns and autocannon (`5`), the PPC (`6`) and the Gauss rifle
/// (`7`). Not the missiles ([`TRAIL_TYPES`]: SRM, LRM, torpedo, Arrow IV and
/// NARC, which steer at the server's own target or scatter), nor the
/// flamer (`8`), whose fire crawls out at 20 units a tick; and never a shot
/// that steers at a target.
pub const REWOUND_TYPES: [i32; 6] = [0, 1, 2, 5, 6, 7];

/// Whether a net game's server tests this shot against the actors as its
/// shooter saw them ([`REWOUND_TYPES`], and no seeker target).
#[must_use]
pub fn rewinds(projectile: &Projectile) -> bool {
    projectile.target.is_none() && REWOUND_TYPES.contains(&projectile.weapon_type)
}

/// One missile trail shed: a cloud to place at `previous`, twenty particles
/// along `moved`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trail {
    pub previous: Vector3,
    pub moved: Vector3,
}

/// How a spawn was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnOutcome {
    Created(usize),
    /// Every entry was in use. Counted rather than ignored, because a pool
    /// silently dropping shots looks like a weapon that stopped working.
    PoolFull,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectilePool {
    entries: Vec<Option<Projectile>>,
    /// The weapon type each entry is bound to, or `None` for an unbound
    /// pool, which takes any type in any entry. See [`ProjectilePool::bind`].
    bound: Vec<Option<i32>>,
    /// Spawns refused for want of an entry, over the pool's whole life.
    pub refused_spawns: usize,
    /// **The seeker law its guided shots steer by**: the 16-bit build's in
    /// every flight. A harness comparing the two builds sets
    /// [`SeekerLaw::EightBit`] (wave 5's MC7); nothing else writes it.
    pub seeker_law: SeekerLaw,
    /// **Whether a guided shot that has passed its target lets go of it**
    /// (`RULE` version 94, ADR 0163): both builds' crawl by default, so
    /// every harness flies it; `MissionRuntime` hands its own
    /// `missile_let_go` here before each update. See
    /// [`crate::missile_let_go`].
    pub let_go: crate::missile_let_go::MissileLetGo,
    /// **How sharply a guided shot turns** (`RULE` version 111, ADR 0226):
    /// both builds' seeker by default, so every harness flies it;
    /// `MissionRuntime` hands its own `missile_agility` here before each
    /// update. See [`crate::missile_agility`].
    pub agility: crate::missile_agility::MissileAgility,
    /// **The gain and the window
    /// [`crate::missile_agility::MissileAgility::Sluggish`] scales the
    /// seeker's pull by**: the rule's
    /// [`crate::missile_agility::SLUGGISH`] in every flight. A harness
    /// sweeping them (`mercs-session`'s `missile_juke`) writes it; nothing
    /// else does.
    pub sluggish: crate::missile_agility::Sluggish,
    /// **What a shot under the floor plane meets where nothing is in the
    /// support's band** (`RULE` version 104, ADR 0210): both builds' plane
    /// by default, so every harness flies it; `MissionRuntime` hands its
    /// own `shot_ground` here before each update. See
    /// [`crate::shot_ground`].
    pub shot_ground: crate::shot_ground::ShotGround,
    /// **The weapon slot each entry's shot left from**, where its creator
    /// said ([`Self::spawn_from`]), else `None`: what names a launcher for
    /// `RULE` version 101's per-launcher crowd ([`crate::splash_crowd`]).
    /// The creator's bookkeeping, beside the entries; nothing the pool does
    /// reads it.
    launchers: Vec<Option<u16>>,
    /// Beside `launchers`: where each entry's shot left from and its weapon's
    /// listed range, under `RULE` 160 alone. See [`Self::damage_left`].
    muzzles: Vec<Option<(Vector3, f32)>>,
    /// **Each entry's kill distance** (`RULE` 112, the original's pool
    /// `+0x60`): [`crate::anti_missile::UNROLLED`] until an anti-missile
    /// system rolls it, then the distance inside which any AMS shoots it
    /// down (0, immune). Reset with every entry made.
    kill_distances: Vec<f32>,
    /// **Each entry shot down by an anti-missile system** (the original's
    /// `+0x48 | 0x8000`), ended where it is at the head of the next update.
    shot_down: Vec<bool>,
}

impl Default for ProjectilePool {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectilePool {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: vec![None; POOL_CAPACITY],
            bound: Vec::new(),
            refused_spawns: 0,
            seeker_law: SeekerLaw::SixteenBit,
            let_go: crate::missile_let_go::MissileLetGo::Crawl,
            agility: crate::missile_agility::MissileAgility::Recovered,
            sluggish: crate::missile_agility::SLUGGISH,
            shot_ground: crate::shot_ground::ShotGround::Plane,
            launchers: vec![None; POOL_CAPACITY],
            muzzles: vec![None; POOL_CAPACITY],
            kill_distances: vec![crate::anti_missile::UNROLLED; POOL_CAPACITY],
            shot_down: vec![false; POOL_CAPACITY],
        }
    }

    /// Bind the pool as the world loader does, one entry per `BTHG` record
    /// in loader order, each to the weapon type the record's halfword names.
    ///
    /// **The original's projectile pool is per type, as its effect pool is
    /// per index.** The loader at `0x100727BD` writes each binding's
    /// halfword into the next entry's `+0x00` and the placement's node into
    /// its `+0x3C`; the creator at `0x1006C7D7`–`0x1006C81A` walks the 255
    /// entries for the first that is not live, whose `+0x00` equals the
    /// class's `+0x10` and whose node is set, and **returns without a
    /// projectile** when there is none (`0x1006C820`). So a weapon type the
    /// world bound nothing to fires nothing, and a type whose slots are all
    /// in flight drops the shot. The shipped library binds 207 entries: 11
    /// per laser type, 32 SRM, 48 LRM, 32 ballistic, 8 PPC, 6 gauss, 32
    /// flamer, 8 torpedo, 5 `ArrowIV`, 3 `NARC`, and none for type `11`,
    /// which no record uses.
    ///
    /// An unbound pool — one this was never called on — keeps its earlier
    /// behaviour of one entry for any type, so a caller with no world loses
    /// nothing; that is the state every unit test and the replay contract
    /// were written against.
    pub fn bind(&mut self, types: impl IntoIterator<Item = i32>) {
        self.bound = types.into_iter().map(Some).take(POOL_CAPACITY).collect();
        self.bound.resize(POOL_CAPACITY, None);
    }

    /// Whether [`ProjectilePool::bind`] has been called.
    #[must_use]
    pub fn is_bound(&self) -> bool {
        !self.bound.is_empty()
    }

    /// How many entries are bound to one weapon type: its concurrency limit.
    #[must_use]
    pub fn bound_slots(&self, weapon_type: i32) -> usize {
        self.bound
            .iter()
            .filter(|bound| **bound == Some(weapon_type))
            .count()
    }

    /// The weapon type an entry is bound to, for a renderer choosing the
    /// entry's model.
    #[must_use]
    pub fn entry_type(&self, index: usize) -> Option<i32> {
        self.bound.get(index).copied().flatten()
    }

    /// Every live projectile with the entry it occupies, which is the slot a
    /// renderer finds its model through.
    pub fn live_entries(&self) -> impl Iterator<Item = (usize, &Projectile)> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| entry.as_ref().map(|projectile| (index, projectile)))
    }

    #[must_use]
    pub fn live(&self) -> usize {
        self.entries.iter().filter(|e| e.is_some()).count()
    }

    /// **Put the ordnance camera on entry `index`** (`0x10012E37`'s write
    /// of `+0x5C`), if it is live; whether it was.
    pub fn flag_ordnance(&mut self, index: usize) -> bool {
        match self.entries.get_mut(index).and_then(Option::as_mut) {
            Some(projectile) => {
                projectile.ordnance_camera = true;
                true
            }
            None => false,
        }
    }

    /// **The shot the ordnance camera rides** (`[0x1008EB74]`, which every
    /// flagged entry's update rewrites in pool order, so the highest such
    /// entry holds it), while one lives.
    #[must_use]
    pub fn ordnance_tracked(&self) -> Option<(usize, &Projectile)> {
        self.live_entries()
            .filter(|(_, p)| p.ordnance_camera)
            .last()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Projectile> {
        self.entries.iter().flatten()
    }

    /// **Entry `index` emptied**, and what it held. For a presentation that
    /// draws a copy of a pool: a net game's client takes out of its copy of
    /// the prediction's pool a shot it has seen strike another pilot's Mech,
    /// which the prediction never holds (ADR 0114). No simulation calls it.
    pub fn take(&mut self, index: usize) -> Option<Projectile> {
        self.entries.get_mut(index).and_then(Option::take)
    }

    /// **`projectile` put, as it stands, in the lowest free entry of its
    /// weapon type** (any entry, unbound), as [`Self::spawn`] finds one; a
    /// full pool refuses it without counting a refused spawn. For a
    /// presentation: a net game's client draws the shots the server says
    /// others fired beside the prediction's own (ADR 0114). No simulation
    /// calls it.
    pub fn place(&mut self, projectile: Projectile) -> SpawnOutcome {
        let free = self.entries.iter().enumerate().position(|(index, entry)| {
            entry.is_none()
                && (self.bound.is_empty()
                    || self.bound.get(index).copied().flatten() == Some(projectile.weapon_type))
        });
        match free {
            Some(index) => {
                self.entries[index] = Some(projectile);
                self.launchers[index] = None;
                self.muzzles[index] = None;
                self.kill_distances[index] = crate::anti_missile::UNROLLED;
                self.shot_down[index] = false;
                SpawnOutcome::Created(index)
            }
            None => SpawnOutcome::PoolFull,
        }
    }

    /// [`Self::place`], **noting the weapon slot the shot left from**, as
    /// [`Self::spawn_from`] does, so that a presentation can draw it from
    /// that weapon's barrel. No simulation calls it.
    pub fn place_from(&mut self, projectile: Projectile, slot: usize) -> SpawnOutcome {
        let outcome = self.place(projectile);
        if let SpawnOutcome::Created(index) = outcome {
            self.launchers[index] = u16::try_from(slot).ok();
        }
        outcome
    }

    /// [`Self::spawn`], **noting the weapon slot the shot left from**
    /// (`RULE` version 101; see [`Self::launcher`]). The shot itself is
    /// [`Self::spawn`]'s, entry and all.
    pub fn spawn_from(&mut self, spawn: Spawn, slot: usize) -> SpawnOutcome {
        let outcome = self.spawn(spawn);
        if let SpawnOutcome::Created(index) = outcome {
            self.launchers[index] = u16::try_from(slot).ok();
        }
        outcome
    }

    /// **Where the shot in `entry` left from and its weapon's listed range**,
    /// for a rule that has its damage fall off (`RULE` version 160;
    /// [`crate::range_falloff`]). A shot nobody notes keeps all of it.
    pub fn note_muzzle(&mut self, entry: usize, at: Vector3, listed: f32) {
        if let Some(muzzle) = self.muzzles.get_mut(entry) {
            *muzzle = Some((at, listed));
        }
    }

    /// **What is left of the damage of the shot in `entry`** where it struck,
    /// `at`: 1 for one [`Self::note_muzzle`] was not told of. Read as
    /// [`Self::launcher`] is, on the update it struck.
    #[must_use]
    pub fn damage_left(&self, entry: usize, at: Vector3) -> f32 {
        let Some((from, listed)) = self.muzzles.get(entry).copied().flatten() else {
            return 1.0;
        };
        let flown = (at.x - from.x)
            .hypotenuse(at.z - from.z)
            .hypotenuse(at.y - from.y);
        crate::range_falloff::damage_left(flown, listed)
    }

    /// **The weapon slot the shot in `entry` left from**, as
    /// [`Self::spawn_from`] noted it, or `None` for a shot spawned without
    /// one. An impact's [`Impact::entry`] reads it on the update the shot
    /// struck, before any later spawn takes the entry.
    #[must_use]
    pub fn launcher(&self, entry: usize) -> Option<u16> {
        self.launchers.get(entry).copied().flatten()
    }

    /// Create a projectile in the lowest free entry — of its weapon type,
    /// once the pool is bound.
    ///
    /// Lowest-free rather than round-robin so that the same sequence of spawns
    /// always occupies the same entries, which the replay contract needs; it
    /// is also the creator's own walk, first entry upward.
    pub fn spawn(&mut self, spawn: Spawn) -> SpawnOutcome {
        let remaining = spawn.initial_remaining();
        let free = self.entries.iter().enumerate().position(|(index, entry)| {
            entry.is_none()
                && (self.bound.is_empty()
                    || self.bound.get(index).copied().flatten() == Some(spawn.weapon_type))
        });
        match free {
            Some(index) => {
                self.entries[index] = Some(Projectile {
                    target: spawn.target,
                    position: spawn.position,
                    velocity: spawn.velocity,
                    acceleration: spawn.acceleration,
                    elapsed_ticks: 0,
                    remaining_ticks: remaining,
                    damage: spawn.damage,
                    heat_payload: spawn.heat_payload,
                    source: spawn.source,
                    impact_effect: spawn.impact_effect,
                    weapon_type: spawn.weapon_type,
                    streak: spawn.streak,
                    carries_light: spawn.carries_light,
                    moved: Vector3::default(),
                    trail_ticks: 0,
                    trail_start: spawn.position,
                    ordnance_camera: false,
                    arrived: None,
                });
                self.launchers[index] = None;
                self.muzzles[index] = None;
                self.kill_distances[index] = crate::anti_missile::UNROLLED;
                self.shot_down[index] = false;
                SpawnOutcome::Created(index)
            }
            None => {
                self.refused_spawns += 1;
                SpawnOutcome::PoolFull
            }
        }
    }

    /// Advance every live projectile by `delta_ticks` and report what it hit.
    ///
    /// The timers move first and in opposite directions, then position
    /// integrates on the same raw delta. A projectile that expires on the same
    /// update it would have struck is resolved as an impact: it was still live
    /// when the update began, and the alternative would make a projectile's
    /// last update the one where it passes through its target.
    ///
    /// **Position and velocity both integrate, through the same per-axis helper
    /// the Mech's own movement uses.** The original calls one routine three
    /// times per projectile, once per axis, passing the axis's acceleration and
    /// writing the velocity back — and it is the same routine the movement code
    /// calls, so [`integrate_classic_axis`] is reused here rather than a second
    /// integrator being written beside it. That matters beyond tidiness: the
    /// helper's form carries the `0.5 * a * dt²` term, which makes it exact for
    /// constant acceleration and therefore step-invariant, as ADR 0008 requires.
    pub fn update(&mut self, delta_ticks: u32, targets: &[Target]) -> PoolUpdate {
        self.update_against(delta_ticks, targets, &[])
    }

    /// The same update, with the world-space polygons a kind-`5` candidate's
    /// [`Target::polygons`] range indexes.
    ///
    /// Separate rather than a changed signature for the same reason
    /// `MechState::step` is: a caller with no scene has no polygons and is not
    /// approximating anything by saying so, and an empty slice is what an actor,
    /// a building and every unit test already are.
    pub fn update_against(
        &mut self,
        delta_ticks: u32,
        targets: &[Target],
        polygons: &[[Vector3; 3]],
    ) -> PoolUpdate {
        self.update_in_world(delta_ticks, targets, polygons, None)
    }
}

/// Steer one projectile toward what it latched, `0x10011A5E`.
///
/// **An acceleration, not a turn.** The seeker writes the same triple the
/// integrator reads a moment later, so a missile curves rather than
/// snapping onto its target, and its speed is whatever the integration
/// makes of the steering.
///
/// The law is pure pursuit with a damping term: the unit vector to the
/// target less the unit vector the projectile is already flying along,
/// which is zero when it is already pointed at the target and at most `2`
/// when it is flying directly away.
///
/// **A target that is gone drops the lock, not the shot.** The original
/// tests the target's own lifecycle bits and, when they are set, zeroes the
/// acceleration and clears the handle. Here a target that has left the
/// slice is dropped below, and one that is dead but still in it — a wreck
/// stays a target so that shots can strike it — is dropped by the caller
/// through [`ProjectilePool::release_locks`]. The missile carries on
/// ballistically from wherever it had reached.
///
/// **The lagged arm is not built.** The original has a second arm behind
/// the projectile's `+0x04` bit `0x10`, which the catalog sets on
/// `cTorpedo` and on nothing else; see
/// `docs/behavior/weapons-and-projectiles.md`. Every LRM and every Streak
/// takes the arm below.
///
/// **Returns the point it steered at**, which [`Aim::Position`]'s arrival
/// measures from; `None` for a shot that steers at nothing.
///
/// `law` is the 16-bit build's in every flight; [`SeekerLaw::EightBit`] is
/// a harness's instrument for the other build.
///
/// **A shot that has passed its target lets go of it** under
/// [`crate::missile_let_go::MissileLetGo::LetGo`] (Enhanced, `RULE` 94):
/// see [`guide`].
///
/// **A shot leads a target `velocity` names** (Enhanced, `RULE` 100,
/// [`crate::missile_lead`]): the point is moved on by the target's velocity
/// times the shot's time to go before the pull and the let-go see it. A
/// target it names none for, and every target under the original's
/// pursuit, is steered at where it is.
///
/// **A shot that is not a Streak turns less sharply** under
/// [`crate::missile_agility::MissileAgility::Sluggish`] (Enhanced, `RULE`
/// 111): the acceleration [`guide`] has just written is scaled by the
/// pool's gain within its window ([`crate::missile_agility::damp`]).
/// `agility` is the rule and its numbers.
fn steer(
    projectile: &mut Projectile,
    targets: &[Target],
    aim: Aim<'_>,
    (law, let_go): (SeekerLaw, crate::missile_let_go::MissileLetGo),
    agility: (
        crate::missile_agility::MissileAgility,
        crate::missile_agility::Sluggish,
    ),
    velocity: &dyn Fn(u32) -> Option<Vector3>,
) -> Option<Vector3> {
    let id = projectile.target?;
    let Some(target) = targets.iter().find(|target| target.actor == id) else {
        drop_lock(projectile);
        return None;
    };
    // **The target's position under the original's rule** (`0x10011AEB`:
    // the actor object's `+0x50..+0x58`; `0x10011B66`, a static's through
    // `0x1005FC4F`); the sphere's centre where the caller names no point,
    // and under this project's earlier rule.
    let at = match aim {
        Aim::SphereCentre => target.sphere_centre,
        Aim::Position(point) => point(id).unwrap_or(target.sphere_centre),
    };
    // **Where it will be when the shot arrives**, under `RULE` 100.
    let at = velocity(id).map_or(at, |v| crate::missile_lead::led(projectile, at, v));
    let guided = guide(projectile, at, law, let_go);
    // **Less sharply under `RULE` 111**, after the seeker, which is left as
    // recovered.
    crate::missile_agility::damp(projectile, at, agility.0, agility.1);
    guided.then_some(at)
}

/// **A lock dropped, the shot kept**: its acceleration zeroed and its
/// target cleared, as both builds leave a missile whose target is gone, so
/// it flies on straight from wherever it had reached.
fn drop_lock(projectile: &mut Projectile) {
    projectile.acceleration = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    projectile.target = None;
}

/// **One update's guidance toward `at`**: the seeker's pull ([`seek`]), or,
/// under [`crate::missile_let_go::MissileLetGo::LetGo`], for a shot whose
/// target is more than 90 degrees off its flight
/// ([`crate::missile_let_go::passed`]), the lock dropped as a dead
/// target's is ([`ProjectilePool::release_locks`]), so it flies on
/// straight at the velocity it had. Returns whether the shot is still
/// guided. Public for a net game's client, whose drawn copies of others'
/// guided shots let go as the server's do.
pub fn guide(
    projectile: &mut Projectile,
    at: Vector3,
    law: SeekerLaw,
    let_go: crate::missile_let_go::MissileLetGo,
) -> bool {
    if let_go == crate::missile_let_go::MissileLetGo::LetGo {
        let to = Vector3 {
            x: at.x - projectile.position.x,
            y: at.y - projectile.position.y,
            z: at.z - projectile.position.z,
        };
        if crate::missile_let_go::passed(projectile.velocity, to) {
            drop_lock(projectile);
            return false;
        }
    }
    seek(projectile, at, law);
    true
}

/// **The seeker's pull toward `at`**, [`steer`]'s arm once it has the
/// point: the shot's acceleration replaced by the unit vector to the point
/// (scaled up inside [`SEEKER_NEAR_UNITS`] under the 16-bit law) less the
/// unit vector along its velocity. Public for a net game's client, which
/// draws another's guided shot steering at the target as it is drawn.
pub fn seek(projectile: &mut Projectile, at: Vector3, law: SeekerLaw) {
    let mut to = Vector3 {
        x: at.x - projectile.position.x,
        y: at.y - projectile.position.y,
        z: at.z - projectile.position.z,
    };
    let distance = law.length(to);
    if distance <= 0.0 {
        return;
    }
    // The arrival the original flags here is measured after the move, by
    // the caller ([`ProjectilePool::update_aimed`]), from the point this
    // returns.
    let scale = if law == SeekerLaw::SixteenBit && distance < SEEKER_NEAR_UNITS {
        SEEKER_NEAR_SCALE / distance
    } else {
        1.0 / distance
    };
    to = Vector3 {
        x: to.x * scale,
        y: to.y * scale,
        z: to.z * scale,
    };
    let speed = law.length(projectile.velocity);
    let along = if speed > 0.0 {
        Vector3 {
            x: projectile.velocity.x / speed,
            y: projectile.velocity.y / speed,
            z: projectile.velocity.z / speed,
        }
    } else {
        Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    };
    // **This replaces the acceleration rather than adding to it**, which is
    // what the original's plain arm does — so a guided weapon whose record
    // sets the fall flag (the clan Streaks, and `SSRM2`) stops falling the
    // moment it starts steering. That is the code as read.
    projectile.acceleration = Vector3 {
        x: to.x - along.x,
        y: to.y - along.y,
        z: to.z - along.z,
    };
}

impl ProjectilePool {
    /// The same update over a scene's support surface, which is what the
    /// ground test asks under a shot; `None` is the ground plane at `Y = 0`,
    /// the support query's own answer for an empty scene.
    ///
    /// **The ground is a death, as read.** At `0x100116F5` the projectile
    /// update tests a shot whose new height is under
    /// [`GROUND_TEST_BELOW`] against the support query `0x100186B1` under
    /// it, and one more than [`GROUND_PENETRATION_UNITS`] below that
    /// support has struck: the death routine `0x10011D40` is called with
    /// its spawn flag set (`0x100117B0`), and the terminal effect goes up
    /// where it hit — the same death a target gives it, and the one a
    /// lifetime's expiry does **not** give (`0x100117E8` passes `0`). A
    /// target met on the same step wins, since the update jumps past the
    /// ground test once a hit is set (`0x100116F0`).
    /// Drop every lock held on a target `gone` answers for: the missile's
    /// acceleration is zeroed and its handle cleared, and it flies on
    /// ballistically, exactly as [`steer`] leaves one whose target has left
    /// the slice.
    ///
    /// **For a target that is dead but still in the slice.** A wreck stays a
    /// target so that shots can strike it, so its absence cannot be what
    /// tells a seeker it died; the original reads the target's own lifecycle
    /// bits, and the caller that owns those asks here.
    /// **Entry `index`'s kill distance** (`RULE` 112): see
    /// [`crate::anti_missile`]. [`crate::anti_missile::UNROLLED`] past the
    /// pool.
    #[must_use]
    pub fn kill_distance(&self, index: usize) -> f32 {
        self.kill_distances
            .get(index)
            .copied()
            .unwrap_or(crate::anti_missile::UNROLLED)
    }

    /// Set entry `index`'s kill distance, as an anti-missile system's roll.
    pub fn set_kill_distance(&mut self, index: usize, kill: f32) {
        if let Some(k) = self.kill_distances.get_mut(index) {
            *k = kill;
        }
    }

    /// **Shoot entry `index` down**: it ends where it is at the head of the
    /// next update, as [`Impact::shot_down`].
    pub fn shoot_down(&mut self, index: usize) {
        if self.entries.get(index).is_some_and(Option::is_some)
            && let Some(flag) = self.shot_down.get_mut(index)
        {
            *flag = true;
        }
    }

    pub fn release_locks(&mut self, gone: impl Fn(u32) -> bool) {
        for projectile in self.entries.iter_mut().flatten() {
            if projectile.target.is_some_and(&gone) {
                drop_lock(projectile);
            }
        }
    }

    pub fn update_in_world(
        &mut self,
        delta_ticks: u32,
        targets: &[Target],
        polygons: &[[Vector3; 3]],
        support: Option<&crate::support::SupportSurface>,
    ) -> PoolUpdate {
        self.update_aimed(delta_ticks, targets, polygons, support, Aim::SphereCentre)
    }

    /// The same update, its seekers steering as `aim` says.
    ///
    /// **Under [`Aim::Position`] a seeker arrives** as the original's does.
    /// The original's update (`0x10010F40`) tests the *previous* move with
    /// the world ray at its head, then moves, tests the ground and the
    /// expiry, and calls the seeker last (`0x10011821`) with the new
    /// position, which flags the arrival within [`SEEKER_ARRIVAL_UNITS`];
    /// the next update's head, finding the flag, takes the shot where it
    /// stands **in place of** the world ray (`0x10010FE0`–`0x10011070`), so
    /// the move that brought it there is never tested. This pool tests a
    /// move in the update that makes it, so the same order is: steer, move;
    /// a move that ends within the radius of the point steered at is not
    /// swept; the ground and the expiry as ever; and a shot that lives
    /// through them carries [`Projectile::arrived`] into the next update,
    /// whose head reports it as an [`Impact`] with `arrival` set.
    ///
    /// **The seeker's gate on `+0x30` never shuts here.** The original calls
    /// the seeker only while `+0x30 > 0` (`0x1001180B`, 8-bit `0x1000C14D`);
    /// `+0x30` is the shot's elapsed ticks, seeded with the cadence remainder
    /// (`0x1006C855`) and advanced by the frame's delta before every update
    /// (the walk at `0x10010EFC`, 8-bit `0x1000BAEC`), so it is above zero
    /// at every update but a zero-tick frame's. This pool steps one tick.
    pub fn update_aimed(
        &mut self,
        delta_ticks: u32,
        targets: &[Target],
        polygons: &[[Vector3; 3]],
        support: Option<&crate::support::SupportSurface>,
        aim: Aim<'_>,
    ) -> PoolUpdate {
        self.update_seen(delta_ticks, targets, polygons, support, aim, &[])
    }

    /// [`Self::update_aimed`], with **the actors as some shooters saw
    /// them** (ADR 0135, a net game's lag compensation): a shot of a
    /// [`rewinds`] kind fired by a source in `seen` meets the actors that
    /// source's entry lists at the boxes it gives them, in place of their
    /// boxes in `targets`, and everything else (the world, the parts, an
    /// actor its entry does not list) where `targets` has it. The impacts
    /// met so are listed in [`PoolUpdate::rewound`]. Empty `seen` is
    /// [`Self::update_aimed`] exactly, which is single player's.
    pub fn update_seen(
        &mut self,
        delta_ticks: u32,
        targets: &[Target],
        polygons: &[[Vector3; 3]],
        support: Option<&crate::support::SupportSurface>,
        aim: Aim<'_>,
        seen: &[SeenTargets<'_>],
    ) -> PoolUpdate {
        // The original's pursuit: no target is led.
        let pursuit = |_: u32| None::<Vector3>;
        self.update_led(
            delta_ticks,
            targets,
            polygons,
            None,
            support,
            aim,
            seen,
            &pursuit,
        )
    }

    /// [`Self::update_seen`], its seekers **leading each target `velocity`
    /// names** by that velocity (world units a tick) times the shot's time
    /// to go (Enhanced, `RULE` 100, [`crate::missile_lead`]). A `velocity`
    /// that names none is [`Self::update_seen`] exactly, the original's
    /// pursuit.
    #[allow(clippy::too_many_arguments)]
    pub fn update_led(
        &mut self,
        delta_ticks: u32,
        targets: &[Target],
        polygons: &[[Vector3; 3]],
        grids: Option<&crate::polygon_grid::PolygonGrids>,
        support: Option<&crate::support::SupportSurface>,
        aim: Aim<'_>,
        seen: &[SeenTargets<'_>],
        velocity: &dyn Fn(u32) -> Option<Vector3>,
    ) -> PoolUpdate {
        let index = if self.entries.iter().any(Option::is_some) {
            crate::scenery_search::TargetIndex::new(targets)
        } else {
            crate::scenery_search::TargetIndex::default()
        };
        let mut result = PoolUpdate::default();
        let law = self.seeker_law;
        let let_go = self.let_go;
        let agility = (self.agility, self.sluggish);
        let shot_ground = self.shot_ground;
        let shot_down = &mut self.shot_down;
        for (slot, entry) in self.entries.iter_mut().enumerate() {
            let Some(projectile) = entry else { continue };

            projectile.elapsed_ticks += delta_ticks as i32;
            projectile.remaining_ticks -= delta_ticks as i32;

            // **The arrival the last update flagged**, taken where the shot
            // stands, before it moves again (`0x10010FE0`); and **a shot an
            // anti-missile system marked** (`RULE` 112), which the original
            // takes by the same flag, delivering nothing to its target.
            let down = shot_down.get(slot).copied().unwrap_or(false);
            let arrived = if down {
                Some(projectile.target.unwrap_or(GROUND_TARGET))
            } else {
                projectile.arrived
            };
            if let Some(target) = arrived {
                let v = projectile.velocity;
                let speed = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
                let direction = if speed > 0.0 {
                    Vector3 {
                        x: v.x / speed,
                        y: v.y / speed,
                        z: v.z / speed,
                    }
                } else {
                    Vector3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    }
                };
                result.impacts.push(Impact {
                    target,
                    source: projectile.source,
                    impact_effect: projectile.impact_effect,
                    damage: projectile.damage,
                    heat_payload: projectile.heat_payload,
                    position: projectile.position,
                    direction,
                    weapon_type: projectile.weapon_type,
                    arrival: !down,
                    shot_down: down,
                    entry: slot,
                });
                if let Some(flag) = shot_down.get_mut(slot) {
                    *flag = false;
                }
                *entry = None;
                continue;
            }

            // **The seeker, before the integration.** It writes the
            // acceleration the integrator is about to apply, which is how
            // the original steers: `0x10011A5E` runs per projectile per
            // update and the ordinary pass does the rest.
            let steered_at = steer(projectile, targets, aim, (law, let_go), agility, velocity);

            let from = projectile.position;
            let axis = |position: f32, velocity: f32, acceleration: f32| {
                let mut motion = AxisMotion { position, velocity };
                integrate_classic_axis(&mut motion, acceleration, delta_ticks);
                (motion.position, motion.velocity)
            };
            let (x, vx) = axis(from.x, projectile.velocity.x, projectile.acceleration.x);
            let (y, vy) = axis(from.y, projectile.velocity.y, projectile.acceleration.y);
            let (z, vz) = axis(from.z, projectile.velocity.z, projectile.acceleration.z);
            let to = Vector3 { x, y, z };
            projectile.velocity = Vector3 {
                x: vx,
                y: vy,
                z: vz,
            };
            projectile.position = to;
            projectile.moved = Vector3 {
                x: to.x - from.x,
                y: to.y - from.y,
                z: to.z - from.z,
            };

            // A projectile can cross a whole target in one update at any
            // plausible speed, so the segment is tested rather than the
            // endpoint. Testing the endpoint alone would make hits depend on
            // the frame rate, which ADR 0008 decouples the simulation from.
            // **The arrival** (the original's seeker, called last with the
            // new position, `0x10011B9C`–`0x10011BC0`): a move that ends
            // within a metre of the point steered at is never swept, and the
            // next update takes the shot where it stands.
            let arriving = matches!(aim, Aim::Position(_))
                && steered_at.is_some_and(|at| {
                    let gap = Vector3 {
                        x: at.x - to.x,
                        y: at.y - to.y,
                        z: at.z - to.z,
                    };
                    law.length(gap) <= SEEKER_ARRIVAL_UNITS
                });
            // **The actors as its shooter saw them**, for a shot that is
            // rewound: those its entry lists are met there, not here.
            let seen_by = if seen.is_empty() || !rewinds(projectile) {
                None
            } else {
                seen.iter()
                    .find(|view| view.source == projectile.source)
                    .map(|view| view.targets)
            };
            let replaced = |actor: u32| seen_by.is_some_and(|v| v.iter().any(|t| t.actor == actor));
            let struck = (!arriving)
                .then(|| {
                    index
                        .candidates(from, to, targets.len())
                        .map(|slot| &targets[slot])
                        .filter(|target| !replaced(target.actor))
                        .chain(seen_by.unwrap_or(&[]))
                        .filter(|target| target.actor != projectile.source)
                        .filter_map(|target| {
                            sweep_target(from, to, target, polygons, grids)
                                .map(|entry| (target, entry))
                        })
                        .min_by(|a, b| a.1.distance.total_cmp(&b.1.distance))
                })
                .flatten();
            let met_as_seen = struck.is_some_and(|(target, _)| {
                seen_by.is_some_and(|v| v.iter().any(|t| std::ptr::eq(t, target)))
            });

            let length =
                ((to.x - from.x).squared() + (to.y - from.y).squared() + (to.z - from.z).squared())
                    .sqrt();
            let direction = if length > 0.0 {
                Vector3 {
                    x: (to.x - from.x) / length,
                    y: (to.y - from.y) / length,
                    z: (to.z - from.z) / length,
                }
            } else {
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                }
            };
            // The ground under a shot that has gone below the test height,
            // asked of the support the way the physical update asks under a
            // foot; struck when the shot is more than the penetration under
            // it. **Under `RULE` 104's relief** (Enhanced), with nothing in
            // the support's band, the relief's own height under it rather
            // than the plane ([`crate::shot_ground`]).
            let ground = if to.y < GROUND_TEST_BELOW {
                let height = support.map_or(crate::support::GROUND_PLANE, |surface| {
                    surface.shot_ground_at(to.x, to.z, to.y, shot_ground)
                });
                (to.y < height - GROUND_PENETRATION_UNITS).then_some(height)
            } else {
                None
            };

            if let Some((target, hit)) = struck {
                // **Where the segment entered the target, not where the step
                // ended.** A shot crosses hundreds of units a tick, so its
                // endpoint can lie deep inside a Mech or beyond it, and the
                // hit resolver reads the section off this point; the entry
                // is where the original's node test met the model.
                let along = if length > 0.0 {
                    (hit.distance / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let position = Vector3 {
                    x: from.x + (to.x - from.x) * along,
                    y: from.y + (to.y - from.y) * along,
                    z: from.z + (to.z - from.z) * along,
                };
                if met_as_seen {
                    result.rewound.push(result.impacts.len());
                }
                result.impacts.push(Impact {
                    target: target.actor,
                    source: projectile.source,
                    impact_effect: projectile.impact_effect,
                    damage: projectile.damage,
                    heat_payload: projectile.heat_payload,
                    position,
                    direction,
                    weapon_type: projectile.weapon_type,
                    arrival: false,
                    shot_down: false,
                    entry: slot,
                });
                *entry = None;
            } else if let Some(height) = ground {
                result.impacts.push(Impact {
                    target: GROUND_TARGET,
                    source: projectile.source,
                    impact_effect: projectile.impact_effect,
                    damage: projectile.damage,
                    heat_payload: projectile.heat_payload,
                    position: ground_point(from, to, height),
                    direction,
                    weapon_type: projectile.weapon_type,
                    arrival: false,
                    shot_down: false,
                    entry: slot,
                });
                *entry = None;
            } else if projectile.remaining_ticks <= 0 {
                result.expired += 1;
                *entry = None;
            } else if arriving {
                projectile.arrived = projectile.target;
            }
            // The trail's tail runs after the seeker for a shot that lived
            // through the update (`0x10011906`), arrived or not.
            if let Some(projectile) = entry.as_mut().filter(|p| sheds_trail(p.weapon_type)) {
                // **Once per reference frame, along the whole move since.**
                // The original's projectile update runs once per frame and
                // sheds the cloud from the frame's previous position along
                // the frame's move; stepped per tick this pool would shed
                // three clouds where the original's frame sheds one, which
                // is the frame-rate dependence ADR 0007 has Classic remove,
                // pinned to the reference rate as the debris trail's is.
                projectile.trail_ticks += delta_ticks as i32;
                if projectile.trail_ticks >= crate::effects::TRAIL_UPDATE_TICKS {
                    projectile.trail_ticks = 0;
                    let start = projectile.trail_start;
                    projectile.trail_start = to;
                    result.trails.push(Trail {
                        previous: start,
                        moved: Vector3 {
                            x: to.x - start.x,
                            y: to.y - start.y,
                            z: to.z - start.z,
                        },
                    });
                }
            }
        }
        result
    }
}

impl Projectile {
    /// The node's orientation as the creator sets it, `0x1006DF79`–
    /// `0x1006DFC3`: the model's `+Z` along the launch direction, from a yaw
    /// of `atan2(dx, dz)` and a pitch of `asin(dy)`, in degrees.
    #[must_use]
    pub fn aim_degrees(&self) -> (f32, f32) {
        aim_degrees(self.velocity)
    }
}

/// `(pitch, yaw)` in degrees for a direction, as `0x1006DF79` computes them
/// for a projectile's node: the yaw from `0x10045FD8(dx, dz)` and the pitch
/// as `asin(dy / |d|)` scaled by `[0x10088420]`, the degrees per radian.
#[must_use]
pub fn aim_degrees(direction: Vector3) -> (f32, f32) {
    let length =
        (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();
    if length <= 0.0 {
        return (0.0, 0.0);
    }
    let yaw = direction.x.arctangent2(direction.z).to_degrees();
    let pitch = (direction.y / length)
        .clamp(-1.0, 1.0)
        .arcsine()
        .to_degrees();
    (pitch, yaw)
}

/// Where along `from`..`to` a segment first enters `target`, if it does.
///
/// **Public because a shot is not the only thing that casts one.** The avoidance
/// pass at `0x100643E1` calls `0x10018AD5` — the same candidate walker the
/// projectile update calls — so a probe and a shot ask one question of one
/// collider. Exposing this is what lets them keep doing that here instead of
/// growing a second test that drifts from this one.
///
/// `polygons` is the array a kind-`5` candidate's [`Target::polygons`] indexes,
/// and an empty slice is correct for every candidate that has none.
#[must_use]
pub fn segment_hit(
    from: Vector3,
    to: Vector3,
    target: &Target,
    polygons: &[[Vector3; 3]],
) -> Option<SegmentHit> {
    sweep_target(from, to, target, polygons, None)
}

/// [`segment_hit`] with the mission's polygon grids ([`crate::polygon_grid`]):
/// the same answer, a gridded target's polygons tested only where the
/// segment passes.
#[must_use]
pub fn segment_hit_indexed(
    from: Vector3,
    to: Vector3,
    target: &Target,
    polygons: &[[Vector3; 3]],
    grids: &crate::polygon_grid::PolygonGrids,
) -> Option<SegmentHit> {
    sweep_target(from, to, target, polygons, Some(grids))
}

/// Where a segment met a candidate, and the face it met it by.
///
/// **The normal is carried because the avoidance dismissal reads it**, and the
/// original carries it for the same reason and by the same means: the slab test
/// "retains the axis that produced `t_enter`, which is how the impact face and
/// normal are known without further work". It reaches a global the collision code
/// bands, and `docs/behavior/collision-damage.md` names that global as the
/// collision normal's `Y`.
///
/// **A segment that starts inside a volume still has a face.** This said the
/// opposite — that there was none and the normal was zero "rather than
/// invented" — and it was wrong about the original rather than cautious about
/// it. `0x10017F60` lets the entry parameter go negative, records the axis that
/// produced it exactly as it does for an ordinary crossing, and only then clamps
/// the parameter to zero. So the reported face is the one the segment would have
/// entered by, and it is an axis-aligned unit vector in every case.
///
/// The difference is not cosmetic: two rules read this normal and neither can
/// work without it. The walkable-surface dismissal bands its `Y`, and the
/// collision solver's ground test asks whether a contact points upwards — an
/// actor standing inside a box at ground level is dismissed by both when the
/// face is the box's top, and displaced by both when the face is missing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentHit {
    /// Distance along the segment to the entry point.
    pub distance: f32,
    /// The unit normal of the face entered by, opposing the segment.
    pub normal: Vector3,
}

/// [`sweep_target`]'s walk through a grid, kept between queries (no
/// allocation a query): the cells met with their entries, and a stamp a
/// polygon so each is tested once (`seen[offset] == pass` this query).
#[derive(Default)]
struct GridWalk {
    cells: Vec<(f32, u32)>,
    seen: Vec<u32>,
    pass: u32,
}

thread_local! {
    static GRID_WALK: std::cell::RefCell<GridWalk> = std::cell::RefCell::new(GridWalk::default());
}

/// Where along `from`..`to` the segment first enters `target`, if it does.
///
/// The original's two stages, in its order: the broad-phase sphere first, then the
/// slab test. The sphere cannot admit anything the box would reject *and matter* —
/// it is a gate, not a refinement — but it can reject something the box would
/// admit, because it encloses the model rather than the box. Running it is what
/// keeps the tested volume the original's rather than a superset of it.
fn sweep_target(
    from: Vector3,
    to: Vector3,
    target: &Target,
    polygons: &[[Vector3; 3]],
    grids: Option<&crate::polygon_grid::PolygonGrids>,
) -> Option<SegmentHit> {
    let direction = Vector3 {
        x: to.x - from.x,
        y: to.y - from.y,
        z: to.z - from.z,
    };
    if direction.x * direction.x + direction.y * direction.y + direction.z * direction.z
        <= f32::EPSILON
    {
        // A projectile that has not moved has swept through nothing.
        return None;
    }
    if !segment_meets_sphere(from, direction, target.sphere_centre, target.sphere_radius) {
        return None;
    }
    let entry = slab_entry(from, direction, target)?;
    let Some(range) = target.polygons else {
        return Some(entry);
    };
    // **The box was the root of a hierarchy, so it gates rather than answers.**
    // Reaching here means the segment is inside the volume the descent starts
    // from; what it hit is decided by the surface. Testing every polygon rather
    // than descending is the same answer at a different cost, and the two gates
    // above are what keep that cost off the common path — a projectile nowhere
    // near a terrain sheet never reaches this line.
    let start = range.start as usize;
    let end = start + range.count as usize;
    let mut nearest: Option<SegmentHit> = None;
    let slice = polygons.get(start..end).unwrap_or_default();
    // Where the segment meets `polygon`, whose winding normal is `facing`.
    let meets = |polygon: &[Vector3; 3], facing: Vector3| -> Option<f32> {
        // **Every polygon in the game is tested by one routine, and it culls.**
        // `0x10019109` refuses a face before doing any other work when
        // `N · direction >= 0`, and it is reached from both directions: kinds 2
        // and 7 call it per face from `0x1001855C`, and kind 5 reaches it as the
        // leaf of its bounding-volume descent — `0x100183D6` into `0x1001AAA0`,
        // which recurses and calls the same function at `0x1001AC7B`.
        //
        // So terrain is hollow in exactly the way a face set is: approached from
        // underneath it is not there. Which is right, because the only thing that
        // can approach a hillside from underneath has already gone wrong.
        if facing.x * direction.x + facing.y * direction.y + facing.z * direction.z >= 0.0 {
            return None;
        }
        segment_meets_polygon(from, direction, polygon)
    };
    // **The face's own normal, unflipped**, goes with the hit. The cull has
    // already settled which side the segment is on, so there is nothing to
    // orient against — and turning it to oppose the segment, which this
    // project used to do, inverts the normal for anything climbing a slope.
    // Two rules read this: the walkable-surface dismissal and the collision
    // solver's ground test, and an inverted normal defeats both.
    match grids
        .and_then(|g| g.get(&range.start))
        .filter(|grid| grid.count == slice.len())
    {
        // **A large target's own index** (`crate::polygon_grid`, fixes-35 and
        // -36): the cells the segment passes through, nearest entry first,
        // each polygon tested once, and no further once the nearest hit is
        // nearer than the next cell's entry (every polygon not yet tested is
        // met, if at all, no nearer than the entry of a cell still to come). The scan keeps the first
        // polygon in order at the least distance; the walk keeps the least
        // (distance, order), the same polygon: the scan's answer exactly.
        Some(grid) => GRID_WALK.with(|walk| {
            let mut walk = walk.borrow_mut();
            let GridWalk { cells, seen, pass } = &mut *walk;
            grid.cells_along(from, to, cells);
            cells.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            if seen.len() < slice.len() {
                seen.resize(slice.len(), 0);
            }
            if *pass == u32::MAX {
                seen.fill(0);
                *pass = 0;
            }
            *pass += 1;
            let length =
                (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z)
                    .sqrt();
            let mut best: Option<(SegmentHit, u32)> = None;
            for &(entry, cell) in cells.iter() {
                if best.is_some_and(|(hit, _)| hit.distance < entry * length) {
                    break;
                }
                for &offset in grid.cell(cell) {
                    let mark = &mut seen[offset as usize];
                    if *mark == *pass {
                        continue;
                    }
                    *mark = *pass;
                    let facing = winding_normal(&slice[offset as usize]);
                    let Some(distance) = meets(&slice[offset as usize], facing) else {
                        continue;
                    };
                    if best.is_some_and(|(hit, first)| {
                        hit.distance < distance || (hit.distance == distance && first < offset)
                    }) {
                        continue;
                    }
                    best = Some((
                        SegmentHit {
                            distance,
                            normal: facing,
                        },
                        offset,
                    ));
                }
            }
            nearest = best.map(|(hit, _)| hit);
        }),
        None => {
            for polygon in slice {
                let facing = winding_normal(polygon);
                let Some(distance) = meets(polygon, facing) else {
                    continue;
                };
                if nearest.is_some_and(|best| best.distance <= distance) {
                    continue;
                }
                nearest = Some(SegmentHit {
                    distance,
                    normal: facing,
                });
            }
        }
    }
    nearest
}

/// A triangle's unit normal, oriented against `direction`.
/// A triangle's unit normal from its winding, with no reference to any segment.
///
/// This is the face's own plane normal, which is what the face-set collider
/// publishes as the contact normal and what its back-face cull tests against.
fn winding_normal(polygon: &[Vector3; 3]) -> Vector3 {
    let [a, b, c] = polygon;
    let normal = Vector3 {
        x: (b.y - a.y) * (c.z - a.z) - (b.z - a.z) * (c.y - a.y),
        y: (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z),
        z: (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x),
    };
    let length = (normal.x * normal.x + normal.y * normal.y + normal.z * normal.z).sqrt();
    if length <= f32::EPSILON {
        return Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
    }
    Vector3 {
        x: normal.x / length,
        y: normal.y / length,
        z: normal.z / length,
    }
}

/// Where a segment first crosses a triangle, as a distance along it.
///
/// Möller–Trumbore, and **two-sided deliberately**: a surface is a surface from
/// underneath, and a shot fired up at a bridge deck should stop on it. A
/// one-sided test would make half the archive's terrain transparent from one
/// side and nothing in the authored data says which side that would be.
fn segment_meets_polygon(from: Vector3, direction: Vector3, polygon: &[Vector3; 3]) -> Option<f32> {
    let [a, b, c] = polygon;
    let edge1 = Vector3 {
        x: b.x - a.x,
        y: b.y - a.y,
        z: b.z - a.z,
    };
    let edge2 = Vector3 {
        x: c.x - a.x,
        y: c.y - a.y,
        z: c.z - a.z,
    };
    let cross = |u: Vector3, v: Vector3| Vector3 {
        x: u.y * v.z - u.z * v.y,
        y: u.z * v.x - u.x * v.z,
        z: u.x * v.y - u.y * v.x,
    };
    let dot = |u: Vector3, v: Vector3| u.x * v.x + u.y * v.y + u.z * v.z;
    let pitch = cross(direction, edge2);
    let determinant = dot(edge1, pitch);
    // Parallel to the plane. A segment that grazes an edge exactly contributes
    // nothing, which is the same answer the slab test gives a zero-area face.
    if determinant.abs() < 1e-12 {
        return None;
    }
    let inverse = 1.0 / determinant;
    let offset = Vector3 {
        x: from.x - a.x,
        y: from.y - a.y,
        z: from.z - a.z,
    };
    let u = dot(offset, pitch) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let yaw = cross(offset, edge1);
    let v = dot(direction, yaw) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(edge2, yaw) * inverse;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    Some(
        t * (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z)
            .sqrt(),
    )
}

/// Whether the segment comes within `radius` of `centre`.
///
/// The original returns `t_ca - r` and compares it against the best distance so
/// far, which underestimates the true entry and so is conservative. Only the
/// hit-or-miss half is needed here, because the ordering is done on the slab
/// entry.
fn segment_meets_sphere(from: Vector3, direction: Vector3, centre: Vector3, radius: f32) -> bool {
    let offset = Vector3 {
        x: centre.x - from.x,
        y: centre.y - from.y,
        z: centre.z - from.z,
    };
    let length_squared =
        direction.x * direction.x + direction.y * direction.y + direction.z * direction.z;
    let projection =
        (offset.x * direction.x + offset.y * direction.y + offset.z * direction.z) / length_squared;
    let nearest = projection.clamp(0.0, 1.0);
    let closest = Vector3 {
        x: from.x + direction.x * nearest - centre.x,
        y: from.y + direction.y * nearest - centre.y,
        z: from.z + direction.z * nearest - centre.z,
    };
    closest.x * closest.x + closest.y * closest.y + closest.z * closest.z <= radius * radius
}

/// The slab test: the fraction at which the segment enters the box.
///
/// ```text
/// for each axis:
///     intersect the segment with that axis's slab -> (t_near, t_far)
///     t_enter = max(t_enter, t_near)
///     t_exit  = min(t_exit,  t_far)
/// hit if t_enter <= t_exit
/// ```
///
/// A segment that starts inside the box enters at zero, which is what makes a
/// projectile created inside its own launcher strike it — and why the pool excludes
/// a projectile's source rather than relying on geometry to.
fn slab_entry(from: Vector3, direction: Vector3, target: &Target) -> Option<SegmentHit> {
    let axes = [
        (from.x, direction.x, target.min.x, target.max.x),
        (from.y, direction.y, target.min.y, target.max.y),
        (from.z, direction.z, target.min.z, target.max.z),
    ];
    // **Negative infinity, not zero.** The original lets the entry parameter go
    // negative and clamps it to zero only at the very end, at `0x100180B0`,
    // after it has already recorded which axis produced it. Starting the
    // accumulator at zero instead loses the face for every segment that begins
    // inside the volume, because no axis can then exceed it — and the face is
    // the whole output as far as two rules that read the normal are concerned.
    let mut enter = f32::NEG_INFINITY;
    let mut exit = 1.0f32;
    // Which axis produced the entry, and from which side. The original retains
    // exactly this and calls the result the impact face.
    let mut face: Option<(usize, f32)> = None;
    for (axis, (origin, delta, low, high)) in axes.into_iter().enumerate() {
        if delta.abs() <= f32::EPSILON {
            // Parallel to this slab: inside it or nowhere.
            if origin < low || origin > high {
                return None;
            }
            continue;
        }
        let inverse = 1.0 / delta;
        let (near, far, sign) = if delta > 0.0 {
            ((low - origin) * inverse, (high - origin) * inverse, -1.0)
        } else {
            ((high - origin) * inverse, (low - origin) * inverse, 1.0)
        };
        if near > enter {
            enter = near;
            face = Some((axis, sign));
        }
        exit = exit.min(far);
        if enter > exit {
            return None;
        }
    }
    let normal = match face {
        Some((0, sign)) => Vector3 {
            x: sign,
            y: 0.0,
            z: 0.0,
        },
        Some((1, sign)) => Vector3 {
            x: 0.0,
            y: sign,
            z: 0.0,
        },
        Some((2, sign)) => Vector3 {
            x: 0.0,
            y: 0.0,
            z: sign,
        },
        // Every axis was parallel to the segment and inside the slab, which a
        // non-degenerate box cannot manage — the caller has already refused a
        // zero-length segment.
        _ => Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
    };
    // `0x100180B0`: a negative entry is clamped to zero and the face it came
    // from is kept, so a segment that begins inside a volume is struck **where
    // it stands**, by the face it would have come in through.
    let distance = enter.max(0.0);
    // **And then the interval is tested again**, at `0x100180E2`. That second
    // comparison is the whole of what separates "inside it" from "past it": a
    // volume entirely behind the segment also has a negative entry, and only
    // after the clamp does its exit fall below the entry and give it away.
    // Without this every box behind an actor is struck at distance zero.
    if distance > exit {
        return None;
    }
    // **In world units, like every other hit.** `enter` and `exit` are fractions
    // of the segment, because the slab arithmetic divides by the segment vector
    // rather than by a unit direction — but `SegmentHit::distance` is a distance,
    // and the polygon test already returns one. Leaving this as a fraction makes
    // a box's hit compare unequally against a polygon's when a caller keeps the
    // nearest, and makes it meaningless to anything that measures with it.
    let length =
        (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();
    Some(SegmentHit {
        distance: distance * length,
        normal,
    })
}

impl ProjectilePool {
    /// The seeker alone, so its arithmetic can be exercised without an
    /// update. See [`steer`].
    #[cfg(test)]
    fn steer_for_test(projectile: &mut Projectile, targets: &[Target]) {
        steer(
            projectile,
            targets,
            Aim::SphereCentre,
            (
                SeekerLaw::SixteenBit,
                crate::missile_let_go::MissileLetGo::Crawl,
            ),
            (
                crate::missile_agility::MissileAgility::Recovered,
                crate::missile_agility::SLUGGISH,
            ),
            &|_| None,
        );
    }
}

#[cfg(test)]
mod tests {
    /// **A toppled Mech is swept where it lies, not where it stood.**
    ///
    /// Pinned because a flight asked whether the hit volume stays upright
    /// when a Mech loses a leg, and the measurement is the answer: at a
    /// quarter turn the box's height and its depth **swap**, so the sweep
    /// follows the body down. The draw applies the same rotation about the
    /// same origin (`Client::place`), so the model and the box agree.
    ///
    /// What the numbers also show, and what the handover records as open: the
    /// body pivots about its **feet** and nothing lifts it onto the landing
    /// node afterwards, so a fallen Mech's box straddles the ground plane —
    /// here `-400..400` rather than `0..800`.
    #[test]
    fn a_toppled_box_lies_down_with_the_body() {
        let volume = ActorVolume {
            centre: Vector3 {
                x: 0.0,
                y: 800.0,
                z: 0.0,
            },
            half_extents: Vector3 {
                x: 400.0,
                y: 800.0,
                z: 400.0,
            },
            sphere_centre: Vector3 {
                x: 0.0,
                y: 800.0,
                z: 0.0,
            },
            sphere_radius: 1_000.0,
        };
        let at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };

        let standing = volume.in_world(1, at, 0.0, 0.0);
        assert_eq!(standing.max.y - standing.min.y, 1_600.0, "tall");
        assert_eq!(standing.max.z - standing.min.z, 800.0, "and shallow");
        assert_eq!(standing.min.y, 0.0, "stood on the ground");

        let fallen = volume.in_world(1, at, 0.0, 90.0);
        let close = |value: f32, want: f32, what: &str| {
            assert!(
                (value - want).abs() < 0.01,
                "{what}: {value} against {want}"
            );
        };
        close(fallen.max.y - fallen.min.y, 800.0, "no longer tall");
        close(
            fallen.max.z - fallen.min.z,
            1_600.0,
            "and long along the fall instead",
        );
        // Straddling the ground: the topple turns about the feet.
        close(fallen.min.y, -400.0, "half of it under the ground");
        close(fallen.max.y, 400.0, "and half above");
    }
    use super::*;

    mod seeker {
        use super::*;

        /// Fly one shot from the origin along +Z at 100 a tick, steering at
        /// a sphere of `radius` about `(0, 0, 1000)`, until it is spent;
        /// the impact and the update it came on.
        fn fly_at_sphere(radius: f32, aim: Aim<'_>) -> (Impact, u32) {
            let mut pool = pool_with_shot(
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 100.0,
                },
                Some(9),
            );
            let targets = [Target::sphere(
                9,
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1_000.0,
                },
                radius,
            )];
            for tick in 1..=40 {
                let update = pool.update_aimed(1, &targets, &[], None, aim);
                if let Some(impact) = update.impacts.first() {
                    return (*impact, tick);
                }
            }
            panic!("the shot was never spent");
        }

        /// **The original's arrival** (`RULE` version 25): a move that ends
        /// within a metre of the point steered at is not swept, and the next
        /// update takes the shot where it stands; under this project's
        /// earlier rule the same shot strikes the sphere where it enters it.
        /// A target whose surface the sweep meets more than a metre out is
        /// struck as before.
        #[test]
        fn a_shot_within_a_metre_of_its_point_arrives_at_the_next_update() {
            let point = |_: u32| {
                Some(Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1_000.0,
                })
            };
            let (swept, swept_at) = fly_at_sphere(50.0, Aim::SphereCentre);
            assert!(!swept.arrival, "{swept:?}");
            assert!((swept.position.z - 950.0).abs() < 1e-2, "{swept:?}");
            let (arrived, arrived_at) = fly_at_sphere(50.0, Aim::Position(&point));
            assert!(arrived.arrival, "{arrived:?}");
            assert_eq!(arrived.target, 9);
            // The move that crossed the sphere ended within the metre, so it
            // was not swept; the shot is taken one update later, where it
            // ended, past the sphere's face.
            assert_eq!(arrived_at, swept_at + 1, "the next update");
            assert!(
                (arrived.position.z - 1_000.0).abs() <= SEEKER_ARRIVAL_UNITS
                    && arrived.position.z > 950.0,
                "{arrived:?}"
            );

            // A large target is struck by the sweep long before the metre.
            let (big, _) = fly_at_sphere(400.0, Aim::Position(&point));
            assert!(!big.arrival, "{big:?}");
            assert!((big.position.z - 600.0).abs() < 1e-2, "{big:?}");
        }

        /// **The point is the caller's under the original's rule**: a shot
        /// steers at the point named, not at the sphere, and at the sphere
        /// where none is named.
        #[test]
        fn the_original_rule_steers_at_the_point_it_is_given() {
            let along_z = Vector3 {
                x: 0.0,
                y: 0.0,
                z: 100.0,
            };
            let targets = [target_at(9, 10_000.0, 0.0)];
            let above = |_: u32| {
                Some(Vector3 {
                    x: 0.0,
                    y: 10_000.0,
                    z: 0.0,
                })
            };
            let mut pool = pool_with_shot(along_z, Some(9));
            pool.update_aimed(1, &targets, &[], None, Aim::Position(&above));
            let shot = *pool.iter().next().expect("the shot");
            assert!(shot.acceleration.y > 0.5, "toward the point: {shot:?}");
            assert!(shot.acceleration.x.abs() < 1e-3, "not the sphere: {shot:?}");
            let none = |_: u32| None;
            let mut pool = pool_with_shot(along_z, Some(9));
            pool.update_aimed(1, &targets, &[], None, Aim::Position(&none));
            let shot = *pool.iter().next().expect("the shot");
            assert!(shot.acceleration.x > 0.5, "toward the sphere: {shot:?}");
        }

        fn shot_at(velocity: Vector3, target: Option<u32>) -> Projectile {
            *pool_with_shot(velocity, target)
                .iter()
                .next()
                .expect("the shot")
        }

        fn pool_with_shot(velocity: Vector3, target: Option<u32>) -> ProjectilePool {
            let mut pool = ProjectilePool::new();
            pool.spawn(Spawn {
                target,
                position: Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                velocity,
                acceleration: Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                damage: 1.0,
                heat_payload: 0.0,
                source: 7,
                impact_effect: -1,
                lifetime_ticks: 10_000,
                cadence_remainder: 0,
                weapon_type: 4,
                streak: false,
                carries_light: false,
            });
            pool
        }

        /// **A target that died is let go though it is still in the slice.**
        /// The wreck stays a target, so the steer alone would home on it;
        /// the release leaves the missile flying straight, and leaves a
        /// missile locked on anything else alone.
        #[test]
        fn a_released_lock_flies_on_without_steering() {
            let along_z = Vector3 {
                x: 0.0,
                y: 0.0,
                z: 100.0,
            };
            let targets = [target_at(9, 10_000.0, 0.0)];
            let mut pool = pool_with_shot(along_z, Some(9));
            pool.update(1, &targets);
            let steered = *pool.iter().next().expect("the shot");
            assert!(steered.acceleration.x > 0.5, "it was homing: {steered:?}");

            pool.release_locks(|id| id == 8);
            assert_eq!(pool.iter().next().expect("the shot").target, Some(9));

            pool.release_locks(|id| id == 9);
            pool.update(1, &targets);
            let released = *pool.iter().next().expect("the shot");
            assert_eq!(released.target, None);
            assert_eq!(released.acceleration.x, 0.0, "{released:?}");
        }

        fn target_at(id: u32, x: f32, z: f32) -> Target {
            Target::sphere(id, Vector3 { x, y: 0.0, z }, 100.0)
        }

        /// **A missile that passes its target lets go of it under `RULE`
        /// 94, and crawls without it** ([`crate::missile_let_go`]). A
        /// Streak-like shot at 40 units a tick, fired 20 degrees off a small
        /// target 850 units away, cannot turn onto it and passes it. Under both builds' crawl it is braked as it
        /// turns round and is still turning, under a few units a tick, a
        /// hundred ticks after; under the let-go it flies on straight at the
        /// speed it had from the update the target fell behind it, with no
        /// target and no acceleration, until it ends as any unguided shot.
        #[test]
        fn a_missile_that_passes_its_target_lets_go_and_flies_on_straight() {
            use crate::missile_let_go::MissileLetGo;
            let flight = Vector3 {
                x: 0.0,
                y: 0.0,
                z: 40.0,
            };
            let (x, z) = (300.0, 800.0);
            let targets = [Target::sphere(9, Vector3 { x, y: 0.0, z }, 10.0)];
            let speed = |p: &Projectile| {
                (p.velocity.x.powi(2) + p.velocity.y.powi(2) + p.velocity.z.powi(2)).sqrt()
            };
            for rule in [MissileLetGo::Crawl, MissileLetGo::LetGo] {
                let mut pool = pool_with_shot(flight, Some(9));
                pool.let_go = rule;
                let mut released = None;
                let mut was_behind = false;
                for tick in 0..400 {
                    let before = *pool.iter().next().expect("the shot");
                    pool.update(1, &targets);
                    let after = *pool.iter().next().expect("the shot lives on");
                    let to = Vector3 {
                        x: x - before.position.x,
                        y: -before.position.y,
                        z: z - before.position.z,
                    };
                    let behind = crate::missile_let_go::passed(before.velocity, to);
                    was_behind |= behind;
                    if released.is_none() && after.target.is_none() {
                        assert!(behind, "{rule:?}: let go only once passed, tick {tick}");
                        released = Some((tick, before, after));
                    }
                    if let Some((_, _, at)) = released {
                        assert_eq!(after.acceleration, Vector3::default());
                        assert_eq!(after.velocity, at.velocity, "straight on, unchanged");
                        assert_eq!(after.target, None, "the lock is never taken again");
                    }
                }
                let last = *pool.iter().next().expect("the shot");
                assert!(was_behind, "{rule:?}: the shot passed its target");
                match rule {
                    MissileLetGo::Crawl => {
                        assert_eq!(released.map(|r| r.0), None, "the crawl keeps the lock");
                        assert_eq!(last.target, Some(9));
                        assert!(speed(&last) < 10.0, "turned round and slowed: {last:?}");
                    }
                    MissileLetGo::LetGo => {
                        let (tick, before, after) = released.expect("let go");
                        assert!(
                            speed(&after) > 30.0,
                            "let go near its full speed at tick {tick}: {after:?}"
                        );
                        // The update that let go flew the velocity it had.
                        assert_eq!(after.velocity, before.velocity);
                        // And every update since, straight along it.
                        let ticks = f32::from(u16::try_from(399 - tick).expect("in range"));
                        let expected = Vector3 {
                            x: after.position.x + after.velocity.x * ticks,
                            y: after.position.y + after.velocity.y * ticks,
                            z: after.position.z + after.velocity.z * ticks,
                        };
                        let off = (last.position.x - expected.x).abs()
                            + (last.position.y - expected.y).abs()
                            + (last.position.z - expected.z).abs();
                        assert!(off < 1.0, "straight on: {last:?} against {expected:?}");
                    }
                }
            }
        }

        /// A shot flying past its target is accelerated toward it, and the
        /// term is the recovered one: the unit vector to the target less
        /// the unit vector it is already flying along.
        #[test]
        fn a_seeker_accelerates_toward_its_target() {
            // Flying along +Z with the target square to the right.
            let mut shot = shot_at(
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 100.0,
                },
                Some(9),
            );
            let targets = [target_at(9, 10_000.0, 0.0)];
            ProjectilePool::steer_for_test(&mut shot, &targets);
            // to = (1,0,0) at ten thousand units, along = (0,0,1).
            assert!((shot.acceleration.x - 1.0).abs() < 1e-5, "{shot:?}");
            assert!(shot.acceleration.y.abs() < 1e-5, "{shot:?}");
            assert!((shot.acceleration.z + 1.0).abs() < 1e-5, "{shot:?}");
        }

        /// Already pointed at the target, the steering is nothing.
        #[test]
        fn a_seeker_already_on_line_does_not_steer() {
            let mut shot = shot_at(
                Vector3 {
                    x: 100.0,
                    y: 0.0,
                    z: 0.0,
                },
                Some(9),
            );
            let targets = [target_at(9, 10_000.0, 0.0)];
            ProjectilePool::steer_for_test(&mut shot, &targets);
            assert!(
                shot.acceleration.x.abs() < 1e-5
                    && shot.acceleration.y.abs() < 1e-5
                    && shot.acceleration.z.abs() < 1e-5,
                "{shot:?}"
            );
        }

        /// Inside three thousand units the steering is scaled by 0.95.
        #[test]
        fn the_steering_eases_off_inside_three_thousand_units() {
            let mut shot = shot_at(
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 100.0,
                },
                Some(9),
            );
            let targets = [target_at(9, 1_000.0, 0.0)];
            ProjectilePool::steer_for_test(&mut shot, &targets);
            assert!(
                (shot.acceleration.x - SEEKER_NEAR_SCALE).abs() < 1e-5,
                "{shot:?}"
            );
        }

        /// **The 8-bit build's estimate**: exact along an axis, short on a
        /// diagonal, and the same whatever the order of the axes.
        #[test]
        fn the_octagonal_length_is_the_8_bit_estimate() {
            let v = |x: f32, y: f32, z: f32| Vector3 { x, y, z };
            assert_eq!(octagonal_length(v(0.0, -300.0, 0.0)), 300.0);
            assert_eq!(octagonal_length(v(100.0, 0.0, 100.0)), 125.0);
            assert_eq!(octagonal_length(v(-100.0, 100.0, 100.0)), 150.0);
            assert_eq!(octagonal_length(v(10.0, 40.0, -20.0)), 47.5);
            assert_eq!(
                SeekerLaw::SixteenBit.length(v(3.0, 4.0, 0.0)),
                5.0,
                "the 16-bit law measures as ever"
            );
        }

        /// **The 8-bit law has no near scale**: flying straight at a target
        /// inside three thousand units, the 16-bit seeker brakes by 0.05 a
        /// tick squared and the 8-bit one does not steer at all.
        #[test]
        fn the_8_bit_law_does_not_brake_near_its_target() {
            let along_x = Vector3 {
                x: 100.0,
                y: 0.0,
                z: 0.0,
            };
            let targets = [target_at(9, 1_000.0, 0.0)];
            let point = |_: u32| {
                Some(Vector3 {
                    x: 1_000.0,
                    y: 0.0,
                    z: 0.0,
                })
            };
            let mut sixteen = pool_with_shot(along_x, Some(9));
            sixteen.update_aimed(1, &targets, &[], None, Aim::Position(&point));
            let braked = *sixteen.iter().next().expect("the shot");
            assert!(
                (braked.acceleration.x + (1.0 - SEEKER_NEAR_SCALE)).abs() < 1e-5,
                "{braked:?}"
            );
            let mut eight = pool_with_shot(along_x, Some(9));
            eight.seeker_law = SeekerLaw::EightBit;
            eight.update_aimed(1, &targets, &[], None, Aim::Position(&point));
            let level = *eight.iter().next().expect("the shot");
            assert!(level.acceleration.x.abs() < 1e-6, "{level:?}");
            assert!((level.velocity.x - 100.0).abs() < 1e-6, "{level:?}");
        }

        /// **The 8-bit arrival is measured by its estimate**: a shot that
        /// ends 110 units from its point on a flat diagonal (the estimate
        /// reads about 97) arrives under the 8-bit law and not the 16-bit.
        #[test]
        fn the_8_bit_law_arrives_by_its_own_estimate() {
            let still = Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            };
            let point = |_: u32| {
                Some(Vector3 {
                    x: 77.78,
                    y: 0.0,
                    z: 77.78,
                })
            };
            let targets = [target_at(9, 50_000.0, 50_000.0)];
            for (law, arrives) in [(SeekerLaw::SixteenBit, false), (SeekerLaw::EightBit, true)] {
                let mut pool = pool_with_shot(still, Some(9));
                pool.seeker_law = law;
                pool.update_aimed(1, &targets, &[], None, Aim::Position(&point));
                let shot = *pool.iter().next().expect("the shot");
                assert_eq!(shot.arrived.is_some(), arrives, "{law:?}: {shot:?}");
            }
        }

        /// **Under either build's law a missile that turns round is left
        /// crawling**: the steering is the unit vector to the target less
        /// the unit vector along the flight, so it only ever turns a shot.
        /// Flying straight away at 100 units a tick, the shot is braked by
        /// two a tick squared until it has turned, and then, pointed at its
        /// target, it is not accelerated at all: it creeps on at the speed
        /// it had left, a couple of units a tick. The near scale is not
        /// needed for the hover (wave 5's MC7).
        #[test]
        fn a_missile_that_turns_round_is_left_crawling_under_either_law() {
            let away = Vector3 {
                x: -100.0,
                y: 0.0,
                z: 0.0,
            };
            let point = |_: u32| {
                Some(Vector3 {
                    x: 1_000.0,
                    y: 0.0,
                    z: 0.0,
                })
            };
            let targets = [target_at(9, 50_000.0, 50_000.0)];
            for law in [SeekerLaw::SixteenBit, SeekerLaw::EightBit] {
                let mut pool = pool_with_shot(away, Some(9));
                pool.seeker_law = law;
                for _ in 0..200 {
                    pool.update_aimed(1, &targets, &[], None, Aim::Position(&point));
                }
                let shot = *pool.iter().next().expect("the shot, still flying");
                let v = shot.velocity;
                let speed = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
                assert!(speed < 3.0, "{law:?}: crawling, {shot:?}");
                assert!(v.x > 0.0, "{law:?}: turned toward its target, {shot:?}");
                assert!(
                    shot.position.x < -1_000.0,
                    "{law:?}: still far short of it, {shot:?}"
                );
            }
        }

        /// A target that has left the world drops the lock and not the
        /// shot: the acceleration goes to zero and the missile carries on.
        #[test]
        fn a_lost_target_drops_the_lock_and_leaves_the_shot_flying() {
            let mut shot = shot_at(
                Vector3 {
                    x: 0.0,
                    y: -1.0,
                    z: 100.0,
                },
                Some(9),
            );
            shot.acceleration = Vector3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            };
            ProjectilePool::steer_for_test(&mut shot, &[]);
            assert_eq!(shot.target, None, "the lock is dropped");
            assert!(
                shot.acceleration.x == 0.0
                    && shot.acceleration.y == 0.0
                    && shot.acceleration.z == 0.0
            );
            assert_eq!(shot.velocity.z, 100.0, "and the shot still flies");
        }

        /// **The whole point: a locked missile curves onto a target a
        /// straight shot misses.**
        ///
        /// The same shot is run twice against the same target, once with
        /// the lock latched and once without, and the difference is the
        /// seeker. Fired forty-five degrees off the target, which no
        /// ballistic shot recovers from.
        #[test]
        fn a_locked_missile_curves_onto_a_target_a_straight_shot_misses() {
            let target = target_at(9, 6_000.0, 6_000.0);
            let flown = |latched: Option<u32>| {
                let mut pool = ProjectilePool::new();
                pool.spawn(Spawn {
                    target: latched,
                    position: Vector3 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    // Straight down +Z at an LRM's hundred units a tick,
                    // where the target lies forty-five degrees to the right.
                    velocity: Vector3 {
                        x: 0.0,
                        y: 0.0,
                        z: 100.0,
                    },
                    acceleration: Vector3 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    damage: 1.0,
                    heat_payload: 0.0,
                    source: 7,
                    impact_effect: -1,
                    lifetime_ticks: 724,
                    cadence_remainder: 0,
                    weapon_type: 4,
                    streak: false,
                    carries_light: false,
                });
                let mut impacts = 0;
                let mut nearest = f32::MAX;
                for _ in 0..724 {
                    let update = pool.update(1, std::slice::from_ref(&target));
                    impacts += update.impacts.len();
                    if let Some(shot) = pool.iter().next() {
                        let at = target.sphere_centre;
                        let (dx, dy, dz) = (
                            at.x - shot.position.x,
                            at.y - shot.position.y,
                            at.z - shot.position.z,
                        );
                        nearest = nearest.min((dx * dx + dy * dy + dz * dz).sqrt());
                    }
                }
                (impacts, nearest)
            };

            let (straight_impacts, straight_miss) = flown(None);
            let (homed_impacts, homed_miss) = flown(Some(9));
            assert_eq!(straight_impacts, 0, "the ballistic shot misses");
            assert!(
                straight_miss > 1_000.0,
                "and misses by a long way: {straight_miss}"
            );
            assert!(
                homed_impacts > 0,
                "the locked shot strikes: nearest {homed_miss}"
            );
        }

        /// An unguided shot is never touched.
        #[test]
        fn a_shot_with_no_target_is_left_alone() {
            let mut shot = shot_at(
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 100.0,
                },
                None,
            );
            let before = shot.acceleration;
            ProjectilePool::steer_for_test(&mut shot, &[target_at(9, 10_000.0, 0.0)]);
            assert_eq!(shot.acceleration, before);
        }
    }

    fn spawn_at(x: f32, velocity_x: f32) -> Spawn {
        Spawn {
            target: None,
            position: Vector3 { x, y: 0.0, z: 0.0 },
            velocity: Vector3 {
                x: velocity_x,
                y: 0.0,
                z: 0.0,
            },
            acceleration: Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            damage: 10.0,
            heat_payload: 2.0,
            source: 1,
            impact_effect: -1,
            lifetime_ticks: 100,
            cadence_remainder: 0,
            weapon_type: 0,
            streak: false,
            carries_light: false,
        }
    }

    /// One upright triangle spanning the `X`/`Y` plane at `z = 0`, wound so its
    /// normal points along `-Z` — that is, back at a segment travelling `+Z`.
    fn face() -> [Vector3; 3] {
        [
            Vector3 {
                x: -10.0,
                y: -10.0,
                z: 0.0,
            },
            Vector3 {
                x: 10.0,
                y: -10.0,
                z: 0.0,
            },
            Vector3 {
                x: 0.0,
                y: 10.0,
                z: 0.0,
            },
        ]
    }

    fn face_target() -> Target {
        Target {
            actor: 1,
            min: Vector3 {
                x: -10.0,
                y: -10.0,
                z: -1.0,
            },
            max: Vector3 {
                x: 10.0,
                y: 10.0,
                z: 1.0,
            },
            sphere_centre: Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            sphere_radius: 40.0,
            polygons: Some(PolygonRange { start: 0, count: 1 }),
            contributes_support: false,
        }
    }

    /// **Every polygon in the game is tested by one routine, and it culls.**
    ///
    /// Kinds 2 and 7 reach `0x10019109` per face from `0x1001855C`; kind 5
    /// reaches the same function as the leaf of its bounding-volume descent,
    /// `0x100183D6` into `0x1001AAA0`, which recurses and calls it at
    /// `0x1001AC7B`. So terrain is hollow in exactly the way a face set is.
    #[test]
    fn a_polygon_is_solid_from_the_front_and_hollow_from_behind() {
        let polygons = [face()];
        // The winding puts the normal at +Z, so arriving from +Z is the front.
        let outside = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 20.0,
        };
        let inside = Vector3 {
            x: 0.0,
            y: 0.0,
            z: -20.0,
        };

        let hit = segment_hit(outside, inside, &face_target(), &polygons)
            .expect("a face stops a segment crossing its front");
        assert!((hit.distance - 20.0).abs() < 1e-3);
        assert_eq!(
            hit.normal,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 1.0
            },
            "the face's own normal, unflipped"
        );

        assert!(
            segment_hit(inside, outside, &face_target(), &polygons).is_none(),
            "and passes a segment leaving through its back"
        );
    }

    /// **The normal is never turned to oppose the segment**, which this project
    /// used to do for terrain.
    ///
    /// It matters most for the case that motivated the change: an actor walking
    /// *up* a slope. Turning the normal to oppose its travel points it
    /// downwards, and two rules that read it — the walkable-surface dismissal
    /// and the collision solver's ground test — both ask whether it points up.
    /// Inverted, a hillside stops reading as ground.
    #[test]
    fn a_climbing_segment_still_gets_an_upward_normal() {
        // A flat floor at y = 0, wound so its normal is +Y.
        let floor = [
            Vector3 {
                x: -10.0,
                y: 0.0,
                z: -10.0,
            },
            Vector3 {
                x: -10.0,
                y: 0.0,
                z: 10.0,
            },
            Vector3 {
                x: 10.0,
                y: 0.0,
                z: -10.0,
            },
        ];
        assert_eq!(
            winding_normal(&floor),
            Vector3 {
                x: 0.0,
                y: 1.0,
                z: 0.0
            }
        );
        let target = Target {
            min: Vector3 {
                x: -10.0,
                y: -1.0,
                z: -10.0,
            },
            max: Vector3 {
                x: 10.0,
                y: 1.0,
                z: 10.0,
            },
            ..face_target()
        };
        // Descending on to it: struck, normal up.
        let hit = segment_hit(
            Vector3 {
                x: 0.0,
                y: 5.0,
                z: 0.0,
            },
            Vector3 {
                x: 0.0,
                y: -5.0,
                z: 0.0,
            },
            &target,
            &[floor],
        )
        .expect("a floor stops something falling on to it");
        assert_eq!(
            hit.normal,
            Vector3 {
                x: 0.0,
                y: 1.0,
                z: 0.0
            },
            "up, which is what makes it ground rather than a wall"
        );
    }

    fn target(actor: u32, x: f32) -> Target {
        Target::cube(actor, Vector3 { x, y: 0.0, z: 0.0 }, 5.0)
    }

    /// **A rewound shot meets the actor where its shooter saw it** (ADR
    /// 0135): actor 5 stands at 200 and was seen by source 1 at 50. A laser
    /// of source 1 strikes it at 45, the seen box's face, and the impact is
    /// listed as rewound; the same shot with nothing seen, a flamer's of
    /// source 1, and a laser of source 2 all strike it at 195, where it
    /// stands.
    #[test]
    fn a_rewound_shot_meets_the_actor_where_its_shooter_saw_it() {
        let seen_box = [target(5, 50.0)];
        let seen = [SeenTargets {
            source: 1,
            targets: &seen_box,
        }];
        let strike = |source: u32, weapon_type: i32, seen: &[SeenTargets<'_>]| {
            let mut pool = ProjectilePool::new();
            pool.spawn(Spawn {
                source,
                weapon_type,
                streak: false,
                ..spawn_at(0.0, 10.0)
            });
            for _ in 0..40 {
                let update =
                    pool.update_seen(1, &[target(5, 200.0)], &[], None, Aim::SphereCentre, seen);
                if let Some(impact) = update.impacts.first() {
                    return (impact.target, impact.position.x, !update.rewound.is_empty());
                }
            }
            panic!("no impact");
        };
        assert_eq!(strike(1, 0, &seen), (5, 45.0, true), "the laser, seen");
        assert_eq!(strike(1, 0, &[]), (5, 195.0, false), "nothing seen");
        assert_eq!(
            strike(1, 8, &seen),
            (5, 195.0, false),
            "a flamer's fire in the present"
        );
        assert_eq!(
            strike(2, 0, &seen),
            (5, 195.0, false),
            "another shooter's laser"
        );
    }

    /// **Where PPC bolts go at a Mech, standing and crossing** (the owner,
    /// 2026-09-25: PPCs "sometimes go through their target"). A Mech-sized
    /// box, 8 m across, 11.6 m tall and 5 m deep, at 100 and 300 m; bolts at
    /// the PPC's 88 units a tick and, for comparison, a laser's 280, each
    /// aimed at the box's centre as it stood when fired, with no lead. The
    /// target stands, or crosses the line at 8.24 units a tick, a
    /// movement-5 Mech at full throttle.
    ///
    /// **A standing target is struck by every bolt**: the sweep cannot let
    /// one through. What a crossing one takes is printed, and it is the
    /// flight time's to answer for, not the collider's.
    #[test]
    fn ppc_bolts_strike_a_standing_mech_every_time() {
        let fire = |speed: f32, range: f32, crossing: f32, start_x: f32| -> bool {
            let mut pool = ProjectilePool::new();
            let centre = |x: f32| Vector3 {
                x,
                y: 578.0,
                z: range,
            };
            let aim = centre(start_x);
            let length = (aim.x * aim.x + aim.y * aim.y + aim.z * aim.z).sqrt();
            pool.spawn(Spawn {
                target: None,
                position: Vector3::default(),
                velocity: Vector3 {
                    x: aim.x / length * speed,
                    y: aim.y / length * speed,
                    z: aim.z / length * speed,
                },
                acceleration: Vector3::default(),
                damage: 10.0,
                heat_payload: 0.0,
                source: 1,
                impact_effect: -1,
                lifetime_ticks: 1_705,
                cadence_remainder: 0,
                weapon_type: 6,
                streak: false,
                carries_light: false,
            });
            for tick in 0..1_705 {
                let x = start_x + crossing * tick as f32;
                let mech = Target::boxed(
                    2,
                    centre(x),
                    Vector3 {
                        x: 400.0,
                        y: 578.0,
                        z: 250.0,
                    },
                );
                if !pool.update(1, &[mech]).impacts.is_empty() {
                    return true;
                }
                if pool.live() == 0 {
                    return false;
                }
            }
            false
        };
        let rate = |speed: f32, range: f32, crossing: f32| {
            let shots = 40;
            let hits = (0..shots)
                .filter(|shot| fire(speed, range, crossing, -2_000.0 + 100.0 * *shot as f32))
                .count();
            hits as f32 / shots as f32
        };
        for range in [10_000.0, 30_000.0] {
            for (name, speed) in [("PPC", 88.0), ("laser", 280.0)] {
                let standing = rate(speed, range, 0.0);
                let crossing = rate(speed, range, 8.24);
                println!(
                    "{name} at {} m: {:.0}% standing, {:.0}% crossing at 8.24 units a tick",
                    range / 100.0,
                    standing * 100.0,
                    crossing * 100.0
                );
                assert_eq!(
                    standing, 1.0,
                    "{name} at {range}: the sweep let a bolt through"
                );
            }
        }
    }

    /// **A kind-5 candidate's box is not its volume**, which is the whole of what
    /// the polygon refinement is for. A terrain sheet's box is mostly air: it
    /// spans the sheet's whole extent vertically as well as horizontally, so a
    /// shot fired over the valley it covers is inside the box and must not stop.
    ///
    /// The same box is used twice here with and without its polygons, so the only
    /// thing the two runs differ by is the refinement.
    #[test]
    fn a_mesh_candidate_stops_a_shot_on_its_surface_and_not_in_its_box() {
        // A box a thousand units tall, with a floor across the bottom of it.
        //
        // **Wound so the floor's normal points up**, which used to be arbitrary
        // and is not any more: every polygon is back-face culled now, so a floor
        // wound the other way is one a falling shot drops straight through.
        let floor = [
            [
                Vector3 {
                    x: -500.0,
                    y: 0.0,
                    z: 400.0,
                },
                Vector3 {
                    x: 500.0,
                    y: 0.0,
                    z: 600.0,
                },
                Vector3 {
                    x: 500.0,
                    y: 0.0,
                    z: 400.0,
                },
            ],
            [
                Vector3 {
                    x: -500.0,
                    y: 0.0,
                    z: 400.0,
                },
                Vector3 {
                    x: -500.0,
                    y: 0.0,
                    z: 600.0,
                },
                Vector3 {
                    x: 500.0,
                    y: 0.0,
                    z: 600.0,
                },
            ],
        ];
        let sheet = Target {
            actor: 9,
            min: Vector3 {
                x: -500.0,
                y: 0.0,
                z: 400.0,
            },
            max: Vector3 {
                x: 500.0,
                y: 1_000.0,
                z: 600.0,
            },
            sphere_centre: Vector3 {
                x: 0.0,
                y: 500.0,
                z: 500.0,
            },
            sphere_radius: 2_000.0,
            polygons: Some(PolygonRange { start: 0, count: 2 }),
            contributes_support: true,
        };

        // Both shots start at 500 units and enter the box. One flies level, over
        // the floor; the other descends through it. A level shot *along* the floor
        // is deliberately not the case tested — a segment in the plane of a
        // triangle grazes it, and that is a question about coplanarity rather than
        // about the refinement.
        let shot = |fall: f32, target: Target| {
            let mut pool = ProjectilePool::new();
            pool.spawn(Spawn {
                target: None,
                position: Vector3 {
                    x: 0.0,
                    y: 500.0,
                    z: 0.0,
                },
                velocity: Vector3 {
                    x: 0.0,
                    y: fall,
                    z: 1_000.0,
                },
                acceleration: Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                impact_effect: -1,
                lifetime_ticks: 100,
                damage: 1.0,
                heat_payload: 0.0,
                source: 1,
                cadence_remainder: 0,
                weapon_type: 0,
                streak: false,
                carries_light: false,
            });
            pool.update_against(1, &[target], &floor).impacts.len()
        };

        assert_eq!(
            shot(0.0, sheet),
            0,
            "a level shot over the sheet was stopped by its box"
        );
        assert_eq!(
            shot(-1_000.0, sheet),
            1,
            "a shot descending through the sheet missed its floor"
        );

        // And without the refinement the same box swallows both, which is what
        // says the refinement is doing the work rather than the geometry.
        let solid = Target {
            polygons: None,
            ..sheet
        };
        assert_eq!(shot(0.0, solid), 1);
        assert_eq!(shot(-1_000.0, solid), 1);
    }

    /// **The tested volume is a box, not a sphere.** A shot passing the corner of a
    /// cube is inside it and would be outside the inscribed ball, and the whole
    /// point of adopting the slab test is that the two differ there.
    #[test]
    fn a_corner_of_the_box_is_inside_it() {
        let mut pool = ProjectilePool::new();
        let target = Target::boxed(
            2,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 100.0,
            },
            Vector3 {
                x: 10.0,
                y: 10.0,
                z: 10.0,
            },
        );
        // Straight down +z, offset in x and y so it clips the corner region: inside
        // the box, and 12.7 from the centre against a half-extent of 10.
        pool.spawn(Spawn {
            position: Vector3 {
                x: 9.0,
                y: 9.0,
                z: 0.0,
            },
            velocity: Vector3 {
                x: 0.0,
                y: 0.0,
                z: 200.0,
            },
            ..spawn_at(0.0, 0.0)
        });
        assert_eq!(pool.update(1, &[target]).impacts.len(), 1);
    }

    /// And just outside a face is a miss, which is what says the box has edges at
    /// all rather than being a generous ball.
    #[test]
    fn just_outside_a_face_is_a_miss() {
        let mut pool = ProjectilePool::new();
        let target = Target::boxed(
            2,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 100.0,
            },
            Vector3 {
                x: 10.0,
                y: 10.0,
                z: 10.0,
            },
        );
        pool.spawn(Spawn {
            position: Vector3 {
                x: 10.5,
                y: 0.0,
                z: 0.0,
            },
            velocity: Vector3 {
                x: 0.0,
                y: 0.0,
                z: 200.0,
            },
            ..spawn_at(0.0, 0.0)
        });
        assert!(pool.update(1, &[target]).impacts.is_empty());
        assert_eq!(pool.live(), 1, "and the shot flies on");
    }

    /// **A tall thin box is hit high and missed wide**, which a sphere of the same
    /// height could not express — and a Mech is a tall thin box.
    #[test]
    fn a_tall_box_is_reachable_at_its_top_and_not_beside_it() {
        let mech = Target::boxed(
            2,
            Vector3 {
                x: 0.0,
                y: 578.0,
                z: 100.0,
            },
            Vector3 {
                x: 300.0,
                y: 578.0,
                z: 300.0,
            },
        );
        let fired_at = |x: f32, y: f32| {
            let mut pool = ProjectilePool::new();
            pool.spawn(Spawn {
                position: Vector3 { x, y, z: 0.0 },
                velocity: Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 200.0,
                },
                ..spawn_at(0.0, 0.0)
            });
            !pool.update(1, &[mech]).impacts.is_empty()
        };
        assert!(fired_at(0.0, 1_100.0), "near the head");
        assert!(fired_at(0.0, 50.0), "near the feet");
        assert!(!fired_at(0.0, 1_200.0), "over the top");
        assert!(!fired_at(400.0, 578.0), "wide of the shoulder");
    }

    /// The broad-phase sphere is a gate: a segment that misses it is dropped even
    /// where the box would have admitted it. That is the original's order, and it
    /// is why the sphere is carried rather than derived from the box.
    #[test]
    fn the_sphere_gates_the_slab_test() {
        let mut target = Target::boxed(
            2,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 100.0,
            },
            Vector3 {
                x: 50.0,
                y: 50.0,
                z: 50.0,
            },
        );
        // A sphere far too small to enclose the box, which the original's would not
        // be — but it proves the gate runs before the slab test.
        target.sphere_radius = 1.0;
        let mut pool = ProjectilePool::new();
        pool.spawn(Spawn {
            position: Vector3 {
                x: 40.0,
                y: 0.0,
                z: 0.0,
            },
            velocity: Vector3 {
                x: 0.0,
                y: 0.0,
                z: 200.0,
            },
            ..spawn_at(0.0, 0.0)
        });
        assert!(
            pool.update(1, &[target]).impacts.is_empty(),
            "the sphere should have rejected it before the box was consulted"
        );
    }

    /// A volume placed at a heading turns with it: a box longer than it is wide
    /// presents its long side after a quarter turn.
    #[test]
    fn a_volume_turns_with_its_actor() {
        let volume = ActorVolume {
            centre: Vector3 {
                x: 0.0,
                y: 100.0,
                z: 0.0,
            },
            half_extents: Vector3 {
                x: 100.0,
                y: 100.0,
                z: 400.0,
            },
            sphere_centre: Vector3 {
                x: 0.0,
                y: 100.0,
                z: 0.0,
            },
            sphere_radius: 500.0,
        };
        let origin = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let facing = volume.in_world(1, origin, 0.0, 0.0);
        assert!((facing.max.x - 100.0).abs() < 1e-3);
        assert!((facing.max.z - 400.0).abs() < 1e-3);

        let turned = volume.in_world(1, origin, 90.0, 0.0);
        assert!(
            (turned.max.x - 400.0).abs() < 1e-3,
            "a quarter turn should swap the horizontal extents: {:?}",
            turned.max
        );
        assert!((turned.max.z - 100.0).abs() < 1e-3);
        assert!(
            (turned.max.y - facing.max.y).abs() < 1e-6,
            "and leave the vertical alone"
        );
    }

    /// **A body at ninety degrees is swept along its length, not above it.**
    /// The pitch turns the box about the feet on the chassis's `X` before
    /// the heading: a Mech two thousand tall and six hundred through, tipped
    /// forward flat, lies from its feet two thousand along `+Z` and three
    /// hundred either side of the ground, and a shot at the height of its
    /// standing chest passes over it. Turned to a heading after that, it
    /// lies along the heading.
    #[test]
    fn a_fallen_body_is_swept_as_it_lies() {
        let volume = ActorVolume {
            centre: Vector3 {
                x: 0.0,
                y: 1_000.0,
                z: 0.0,
            },
            half_extents: Vector3 {
                x: 300.0,
                y: 1_000.0,
                z: 300.0,
            },
            sphere_centre: Vector3 {
                x: 0.0,
                y: 1_000.0,
                z: 0.0,
            },
            sphere_radius: 1_100.0,
        };
        let feet = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let upright = volume.in_world(1, feet, 0.0, 0.0);
        assert!((upright.max.y - 2_000.0).abs() < 1e-3 && upright.min.y.abs() < 1e-3);
        assert!((upright.max.z - 300.0).abs() < 1e-3);

        let fallen = volume.in_world(1, feet, 0.0, 90.0);
        assert!(
            (fallen.max.z - 2_000.0).abs() < 1e-2 && fallen.min.z.abs() < 1e-2,
            "flat forward, the body lies from the feet along +Z: {:?}..{:?}",
            fallen.min,
            fallen.max
        );
        assert!(
            (fallen.max.y - 300.0).abs() < 1e-2 && (fallen.min.y + 300.0).abs() < 1e-2,
            "and three hundred either side of the ground: {:?}..{:?}",
            fallen.min,
            fallen.max
        );
        assert!(
            (fallen.sphere_centre.z - 1_000.0).abs() < 1e-2 && fallen.sphere_centre.y.abs() < 1e-2,
            "the sphere goes with it: {:?}",
            fallen.sphere_centre
        );
        let chest_height = Vector3 {
            x: -1_000.0,
            y: 1_500.0,
            z: 0.0,
        };
        let across = Vector3 {
            x: 2_000.0,
            y: 0.0,
            z: 0.0,
        };
        let to = |from: Vector3, step: Vector3| Vector3 {
            x: from.x + step.x,
            y: from.y + step.y,
            z: from.z + step.z,
        };
        assert!(
            sweep_target(chest_height, to(chest_height, across), &upright, &[], None).is_some()
        );
        assert!(
            sweep_target(chest_height, to(chest_height, across), &fallen, &[], None).is_none(),
            "a shot at chest height passes over a body that is down"
        );
        let along_the_ground = Vector3 {
            x: -1_000.0,
            y: 0.0,
            z: 1_500.0,
        };
        assert!(
            sweep_target(
                along_the_ground,
                to(along_the_ground, across),
                &upright,
                &[],
                None
            )
            .is_none()
        );
        assert!(
            sweep_target(
                along_the_ground,
                to(along_the_ground, across),
                &fallen,
                &[],
                None
            )
            .is_some(),
            "and one along the ground through where it lies meets it"
        );

        let backward = volume.in_world(1, feet, 0.0, -90.0);
        assert!(
            (backward.min.z + 2_000.0).abs() < 1e-2,
            "back is -Z: {:?}",
            backward.min
        );
        let turned = volume.in_world(1, feet, 90.0, 90.0);
        assert!(
            (turned.max.x - 2_000.0).abs() < 1e-2 && turned.max.z.abs() - 300.0 < 1e-2,
            "pitched and then turned a quarter, it lies along +X: {:?}..{:?}",
            turned.min,
            turned.max
        );
    }

    /// The pool is a fixed 255 and refuses rather than growing. A pool that
    /// grew would diverge exactly when a battle is busiest.
    #[test]
    fn the_pool_holds_two_hundred_and_fifty_five_and_then_refuses() {
        let mut pool = ProjectilePool::new();
        for index in 0..POOL_CAPACITY {
            assert_eq!(pool.spawn(spawn_at(0.0, 1.0)), SpawnOutcome::Created(index));
        }
        assert_eq!(pool.live(), POOL_CAPACITY);
        assert_eq!(pool.spawn(spawn_at(0.0, 1.0)), SpawnOutcome::PoolFull);
        assert_eq!(pool.refused_spawns, 1, "a refusal must be counted");
        assert_eq!(pool.live(), POOL_CAPACITY, "and must not overwrite one");
    }

    /// The two timers run in opposite directions on the same delta, and both
    /// are kept because their starting points differ.
    #[test]
    fn the_two_timers_advance_in_opposite_directions() {
        let mut pool = ProjectilePool::new();
        pool.spawn(spawn_at(0.0, 1.0));
        pool.update(7, &[]);
        let projectile = *pool.iter().next().expect("should still be live");
        assert_eq!(projectile.elapsed_ticks, 7);
        assert_eq!(projectile.remaining_ticks, 100 - 7);
    }

    /// The cadence overshoot comes off the lifetime at creation. Without it a
    /// projectile emitted early in a long update gets the whole update's worth
    /// of extra life, and range depends on the frame rate.
    #[test]
    fn the_cadence_remainder_is_taken_off_the_lifetime() {
        let plain = Spawn {
            cadence_remainder: 0,
            ..spawn_at(0.0, 1.0)
        };
        let overshot = Spawn {
            cadence_remainder: 9,
            ..spawn_at(0.0, 1.0)
        };
        assert_eq!(plain.initial_remaining(), 100);
        assert_eq!(overshot.initial_remaining(), 91);

        let mut pool = ProjectilePool::new();
        pool.spawn(overshot);
        assert_eq!(pool.iter().next().unwrap().remaining_ticks, 91);
    }

    /// A remainder longer than the lifetime floors at zero rather than going
    /// negative, which no unsigned field could express.
    #[test]
    fn an_overshoot_past_the_whole_lifetime_floors_at_zero() {
        let spawn = Spawn {
            impact_effect: -1,
            lifetime_ticks: 10,
            cadence_remainder: 40,
            ..spawn_at(0.0, 1.0)
        };
        assert_eq!(spawn.initial_remaining(), 0);
    }

    /// **A shot into the ground dies there, with its effect; a shot over it
    /// flies on.** The death is the target's death and not the expiry's,
    /// so the impact carries the terminal effect and lands on the support
    /// at the segment's crossing.
    #[test]
    fn a_shot_that_goes_under_the_ground_dies_there_as_an_impact() {
        let mut pool = ProjectilePool::new();
        let spawn = |y: f32, vy: f32| Spawn {
            target: None,
            position: Vector3 { x: 0.0, y, z: 0.0 },
            velocity: Vector3 {
                x: 0.0,
                y: vy,
                z: 280.0,
            },
            acceleration: Vector3::default(),
            damage: 8.0,
            heat_payload: 0.0,
            source: 7,
            impact_effect: 0,
            lifetime_ticks: 400,
            cadence_remainder: 0,
            weapon_type: 0,
            streak: false,
            carries_light: false,
        };
        pool.spawn(spawn(100.0, -60.0));
        pool.spawn(spawn(100.0, 0.0));
        let mut ground = Vec::new();
        for _ in 0..10 {
            let update = pool.update(1, &[]);
            ground.extend(update.impacts);
        }
        assert_eq!(ground.len(), 1, "the level shot flies on: {ground:?}");
        let hit = ground[0];
        assert_eq!(hit.target, GROUND_TARGET);
        assert_eq!(
            hit.impact_effect, 0,
            "the terminal effect, as a target's death"
        );
        assert!((hit.position.y - crate::support::GROUND_PLANE).abs() < 1e-3);
        assert!(
            hit.position.z > 0.0 && hit.position.z < 280.0 * 3.0,
            "at the crossing, not the step's end: {:?}",
            hit.position
        );
        assert_eq!(pool.live(), 1, "the ground shot's entry is freed");
    }

    #[test]
    fn a_projectile_that_strikes_nothing_expires_and_frees_its_entry() {
        let mut pool = ProjectilePool::new();
        pool.spawn(spawn_at(0.0, 1.0));
        let mut expired = 0;
        for _ in 0..200 {
            expired += pool.update(1, &[]).expired;
        }
        assert_eq!(expired, 1);
        assert_eq!(pool.live(), 0);
        assert_eq!(pool.spawn(spawn_at(0.0, 1.0)), SpawnOutcome::Created(0));
    }

    #[test]
    fn an_impact_carries_the_damage_and_the_heat_payload() {
        let mut pool = ProjectilePool::new();
        pool.spawn(spawn_at(0.0, 10.0));
        let update = pool.update(3, &[target(2, 25.0)]);
        assert_eq!(update.impacts.len(), 1);
        let impact = update.impacts[0];
        assert_eq!(impact.target, 2);
        assert_eq!(impact.source, 1);
        assert_eq!(impact.damage, 10.0);
        assert_eq!(impact.heat_payload, 2.0);
        assert_eq!(pool.live(), 0, "an impact consumes the projectile");
    }

    /// The sweep is what makes a hit independent of the frame rate. At any
    /// plausible speed a projectile crosses a target inside one update, so a
    /// test of the endpoint alone would miss it — and miss it differently at a
    /// different step size, which is what ADR 0008 decouples.
    #[test]
    fn a_projectile_that_passes_through_a_target_in_one_update_still_strikes_it() {
        let mut pool = ProjectilePool::new();
        // Travels from 0 to 200 in a single update; the target sits at 100 and
        // neither endpoint is inside it.
        pool.spawn(spawn_at(0.0, 200.0));
        let update = pool.update(1, &[target(2, 100.0)]);
        assert_eq!(update.impacts.len(), 1, "the sweep should have caught it");
    }

    /// The same flight, taken in different numbers of steps, must produce the
    /// same impact. This is the frame-rate independence claim itself.
    #[test]
    fn the_same_flight_hits_the_same_target_at_any_step_size() {
        let fired = |steps: u32, per_step: u32| {
            let mut pool = ProjectilePool::new();
            pool.spawn(spawn_at(0.0, 4.0));
            let mut hits = Vec::new();
            for _ in 0..steps {
                hits.extend(pool.update(per_step, &[target(2, 100.0)]).impacts);
            }
            hits.len()
        };
        assert_eq!(fired(60, 1), 1);
        assert_eq!(fired(12, 5), 1);
        assert_eq!(fired(2, 30), 1);
    }

    /// A projectile cannot strike its own launcher, which it would otherwise do
    /// on the update it is created.
    #[test]
    fn a_projectile_passes_through_the_actor_that_fired_it() {
        let mut pool = ProjectilePool::new();
        pool.spawn(spawn_at(0.0, 10.0));
        let update = pool.update(1, &[target(1, 0.0)]);
        assert!(update.impacts.is_empty(), "it struck its own launcher");
        assert_eq!(pool.live(), 1);
    }

    /// With two targets on the flight path the nearer one is struck. Picking by
    /// list order instead would make the result depend on target ordering.
    #[test]
    fn the_nearest_target_along_the_path_is_the_one_struck() {
        let hit = |targets: [Target; 2]| {
            let mut pool = ProjectilePool::new();
            pool.spawn(spawn_at(0.0, 100.0));
            pool.update(1, &targets).impacts[0].target
        };
        let near = target(2, 30.0);
        let far = target(3, 70.0);
        assert_eq!(hit([near, far]), 2);
        assert_eq!(hit([far, near]), 2, "list order changed the result");
    }

    /// A projectile whose lifetime runs out on the update it would have struck
    /// is resolved as an impact. It was live when the update began, and the
    /// alternative makes a projectile's final update the one where it passes
    /// through its target.
    #[test]
    fn a_projectile_expiring_on_the_update_it_lands_still_lands() {
        let mut pool = ProjectilePool::new();
        pool.spawn(Spawn {
            lifetime_ticks: 1,
            ..spawn_at(0.0, 10.0)
        });
        let update = pool.update(1, &[target(2, 8.0)]);
        assert_eq!(update.impacts.len(), 1);
        assert_eq!(update.expired, 0);
    }

    /// The lowest free entry is reused, so the same sequence of spawns always
    /// occupies the same entries. The replay contract depends on it.
    #[test]
    fn entries_are_reused_lowest_first_so_a_replay_reproduces_them() {
        let mut pool = ProjectilePool::new();
        for _ in 0..3 {
            pool.spawn(spawn_at(0.0, 1.0));
        }
        // Retire the middle one by striking it.
        pool.update(1, &[]);
        let update = pool.update(1, &[target(2, 3.0)]);
        assert_eq!(update.impacts.len(), 3, "all three are on the same path");
        assert_eq!(pool.live(), 0);
        assert_eq!(pool.spawn(spawn_at(0.0, 1.0)), SpawnOutcome::Created(0));
        assert_eq!(pool.spawn(spawn_at(0.0, 1.0)), SpawnOutcome::Created(1));
    }

    /// A projectile with no acceleration holds its velocity exactly, which is
    /// every weapon but ten. Worth asserting because the integrator now runs for
    /// all of them and a stray term would show up here first.
    #[test]
    fn a_projectile_that_does_not_fall_keeps_its_velocity() {
        let mut pool = ProjectilePool::new();
        pool.spawn(spawn_at(0.0, 10.0));
        for _ in 0..20 {
            pool.update(1, &[]);
        }
        let shot = pool.iter().next().expect("still in flight");
        assert_eq!(shot.velocity.x, 10.0);
        assert_eq!(shot.position.x, 200.0, "20 ticks at 10 units a tick");
        assert_eq!(shot.position.y, 0.0);
    }

    /// **A falling projectile drops, and the drop is step-invariant.**
    ///
    /// The recovered integrator carries the `0.5 * a * dt²` term, which makes it
    /// exact for constant acceleration — so one update of twenty ticks lands in
    /// the same place as twenty updates of one. That is what ADR 0008 requires of
    /// the fixed step, and an integrator missing the term would disagree by a
    /// factor that grows with the step: at these values it would drop 5.62
    /// instead of 5.92, which is a five percent error rather than a rounding one.
    ///
    /// **The agreement is analytic, not bit-exact.** Twenty `f32` steps
    /// accumulate rounding that one step does not, and the two land 4e-7 apart.
    /// The bound asserted is the one the arithmetic implies; equality would be
    /// asserting the absence of floating-point error, which is a different and
    /// false claim. The conformance suite records the same distinction for the
    /// axis integrator it shares.
    #[test]
    fn a_falling_projectile_drops_the_same_amount_however_it_is_stepped() {
        let falling = || Spawn {
            acceleration: Vector3 {
                x: 0.0,
                y: -0.0296,
                z: 0.0,
            },
            ..spawn_at(0.0, 10.0)
        };

        let mut fine = ProjectilePool::new();
        fine.spawn(falling());
        for _ in 0..20 {
            fine.update(1, &[]);
        }

        let mut coarse = ProjectilePool::new();
        coarse.spawn(falling());
        coarse.update(20, &[]);

        let a = *fine.iter().next().expect("still in flight");
        let b = *coarse.iter().next().expect("still in flight");
        let relative = ((a.position.y - b.position.y) / b.position.y).abs();
        assert!(
            relative < 1e-6,
            "{} against {}, relative {relative}",
            a.position.y,
            b.position.y
        );
        assert!((a.velocity.y - b.velocity.y).abs() < 1e-6);

        assert!(a.position.y < 0.0, "it fell: {}", a.position.y);
        // Exact constant-acceleration drop: 0.5 * a * t².
        assert!(
            (a.position.y - (0.5 * -0.0296 * 20.0 * 20.0)).abs() < 1e-4,
            "{}",
            a.position.y
        );
        // The horizontal axis is untouched by the vertical acceleration.
        assert_eq!(a.position.x, 200.0);
    }

    /// A chassis's authored origins with a distinct value per location, so a test
    /// can tell which one was picked.
    fn origins() -> FireOrigins {
        let mut origins = FireOrigins::none();
        for (index, slot) in origins.locations.iter_mut().enumerate() {
            *slot = Some(Vector3 {
                x: index as f32,
                y: 100.0 * index as f32,
                z: 0.0,
            });
        }
        origins
    }

    /// **An emplacement's gun tilts about its tilt node and pans about its
    /// mount.** A muzzle that hangs off the tilt node, raised ninety degrees,
    /// swings up about the tilt node rather than about the pan node; an origin
    /// on the mount alone does not tilt at all; and the pan then carries both
    /// about the mount.
    /// **An arm's muzzle follows the elevation**: under the second aim node it
    /// turns about the node, positive pitching down, before the torso carries
    /// it; a torso muzzle beside it does not move.
    #[test]
    fn an_arm_muzzle_turns_with_the_elevation() {
        let mut origins = FireOrigins::none();
        origins.locations[4] = Some(Vector3 {
            x: -300.0,
            y: 500.0,
            z: 400.0,
        });
        origins.locations[2] = Some(Vector3 {
            x: 0.0,
            y: 500.0,
            z: 400.0,
        });
        origins.elevation_origin = Some(Vector3 {
            x: 0.0,
            y: 500.0,
            z: 0.0,
        });
        origins.elevation_sections[4] = true;
        let arm = origins
            .offset_elevated(Some(4), 0.0, 0.0, 0.0, 90.0)
            .expect("the arm");
        assert!(
            (arm.x + 300.0).abs() < 0.01 && (arm.y - 100.0).abs() < 0.01 && arm.z.abs() < 0.01,
            "pitched a quarter turn down about the node: {arm:?}"
        );
        let level = origins.offset(Some(4), 0.0, 0.0, 0.0).expect("the arm");
        assert!((level.y - 500.0).abs() < 0.01 && (level.z - 400.0).abs() < 0.01);
        let torso = origins
            .offset_elevated(Some(2), 0.0, 0.0, 0.0, 90.0)
            .expect("the torso");
        assert!((torso.y - 500.0).abs() < 0.01 && (torso.z - 400.0).abs() < 0.01);
    }

    #[test]
    fn an_emplacement_tilts_about_its_tilt_node() {
        let mut origins = FireOrigins::none();
        origins.locations[4] = Some(Vector3 {
            x: 0.0,
            y: 300.0,
            z: 800.0,
        });
        origins.locations[2] = Some(Vector3 {
            x: 0.0,
            y: 150.0,
            z: 400.0,
        });
        origins.torso_pivot = Some(Vector3 {
            x: 0.0,
            y: 100.0,
            z: 0.0,
        });
        origins.torso_hung = [true; crate::mech::SECTION_COUNT];
        origins.tilt_pivot = Some(Vector3 {
            x: 0.0,
            y: 300.0,
            z: 200.0,
        });
        origins.tilt_hung[4] = true;

        let close = |a: Vector3, b: [f32; 3]| {
            (a.x - b[0]).abs() < 0.01 && (a.y - b[1]).abs() < 0.01 && (a.z - b[2]).abs() < 0.01
        };
        let raised = origins.offset(Some(4), 0.0, 0.0, 90.0).expect("the gun");
        assert!(close(raised, [0.0, 900.0, 200.0]), "{raised:?}");
        let mount = origins.offset(Some(2), 0.0, 0.0, 90.0).expect("the mount");
        assert!(close(mount, [0.0, 150.0, 400.0]), "{mount:?}");
        let panned = origins.offset(Some(4), 90.0, 0.0, 0.0).expect("the gun");
        assert!(close(panned, [800.0, 300.0, 0.0]), "{panned:?}");
    }

    /// The mount picks the origin, and the eight are not interchangeable: an arm
    /// weapon has to reach the arm's entry and not the head's.
    #[test]
    fn a_mount_reaches_its_own_body_locations_origin() {
        let origins = origins();
        for location in 0..crate::mech::SECTION_COUNT {
            let offset = origins
                .offset(Some(location as u8), 0.0, 0.0, 0.0)
                .expect("every location is authored here");
            assert_eq!(
                offset.y,
                100.0 * location as f32,
                "location {location} reached the wrong origin"
            );
        }
    }

    /// **A location with no authored origin is not an origin of zero.** Zero is a
    /// real answer meaning "at the feet", and a caller that cannot tell them apart
    /// silently puts a shot on the floor instead of taking its own fallback.
    #[test]
    fn an_unauthored_location_and_an_unresolved_mount_both_decline() {
        let mut origins = FireOrigins::none();
        origins.locations[4] = Some(Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        });
        assert!(
            origins.offset(Some(4), 0.0, 0.0, 0.0).is_some(),
            "an authored origin at the origin is still an answer"
        );
        assert!(
            origins.offset(Some(5), 0.0, 0.0, 0.0).is_none(),
            "not authored"
        );
        assert!(
            origins.offset(None, 0.0, 0.0, 0.0).is_none(),
            "no mount location"
        );
        assert!(
            origins.offset(Some(200), 0.0, 0.0, 0.0).is_none(),
            "past the eight"
        );
    }

    /// **Everything but the legs swings with the torso.** A fire origin hangs off
    /// the node its body location owns, and six of the eight are carried by the
    /// torso — so taking the leg heading for an arm puts its muzzle on the wrong
    /// side of the Mech whenever the torso is turned, which is most of a fight.
    #[test]
    fn the_torso_turns_six_origins_and_the_legs_turn_two() {
        let mut origins = FireOrigins::none();
        let forward = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 100.0,
        };
        for slot in &mut origins.locations {
            *slot = Some(forward);
        }
        // A quarter turn of the torso against legs that have not moved.
        for location in 0..crate::mech::SECTION_COUNT {
            let offset = origins
                .offset(Some(location as u8), 90.0, 0.0, 0.0)
                .expect("authored");
            let turned = offset.x.abs() > 99.0;
            let straight = offset.z > 99.0;
            if matches!(location, LEFT_LEG | RIGHT_LEG) {
                assert!(
                    straight,
                    "location {location} is a leg and followed the torso: {offset:?}"
                );
            } else {
                assert!(
                    turned,
                    "location {location} is carried by the torso and did not turn: {offset:?}"
                );
            }
        }
    }

    /// **A Mech on its feet is untouched, bit for bit.** The standing case is
    /// every shot in the game, and the whole reason the body's pitch is a
    /// separate step rather than a fourth angle inside the composition.
    #[test]
    fn a_standing_body_returns_its_offset_unchanged() {
        let point = Vector3 {
            x: 368.0,
            y: 535.0,
            z: -470.0,
        };
        for heading in [0.0, 37.0, 90.0, -125.0, 180.0] {
            let same = body_pitched(point, heading, 0.0);
            assert_eq!(same.x.to_bits(), point.x.to_bits(), "at {heading} degrees");
            assert_eq!(same.y.to_bits(), point.y.to_bits(), "at {heading} degrees");
            assert_eq!(same.z.to_bits(), point.z.to_bits(), "at {heading} degrees");
        }
    }

    /// **A Mech on its face fires from the ground, and forward.** A muzzle a
    /// thousand units up on a body pitched flat is a thousand units *ahead* of
    /// the feet at head height nothing — the turn is about the body's own `X`,
    /// so it follows the heading.
    #[test]
    fn a_toppled_body_lays_its_muzzle_down_along_its_own_facing() {
        let up = Vector3 {
            x: 0.0,
            y: 1000.0,
            z: 0.0,
        };
        let north = body_pitched(up, 0.0, 90.0);
        assert!(
            north.y.abs() < 1e-3,
            "the muzzle is on the ground: {north:?}"
        );
        assert!(
            (north.z - 1000.0).abs() < 1e-3 && north.x.abs() < 1e-3,
            "and a thousand units along +Z: {north:?}"
        );
        // Facing +X, the same fall puts it a thousand units along +X.
        let east = body_pitched(up, 90.0, 90.0);
        assert!(east.y.abs() < 1e-3, "still on the ground: {east:?}");
        assert!(
            (east.x - 1000.0).abs() < 1e-3 && east.z.abs() < 1e-3,
            "and along +X: {east:?}"
        );
        // Half the fall puts it half way over, and the height is the cosine.
        let half = body_pitched(up, 0.0, 45.0);
        assert!((half.y - 1000.0 * 0.5_f32.sqrt()).abs() < 1e-2, "{half:?}");
        assert!((half.z - 1000.0 * 0.5_f32.sqrt()).abs() < 1e-2, "{half:?}");
    }

    /// **And its fire goes into the dirt.** The aim direction takes the same
    /// turn, so a body pitched flat points its guns straight down rather than
    /// level at whatever it was shooting at while it stood.
    #[test]
    fn a_toppled_body_aims_where_its_barrels_point() {
        let level = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        let down = body_pitched(level, 0.0, 90.0);
        assert!(
            (down.y + 1.0).abs() < 1e-3 && down.z.abs() < 1e-3 && down.x.abs() < 1e-3,
            "a Mech on its face fires down, not forward: {down:?}"
        );
        // A backward topple points it up by as much.
        let up = body_pitched(level, 0.0, -90.0);
        assert!((up.y - 1.0).abs() < 1e-3, "and a backward fall up: {up:?}");
    }

    /// The turn is the one [`ActorVolume::in_world`] applies, because a muzzle and
    /// the box around it are placed on the same actor by the same facing. Two
    /// rotations of one quantity is how the two come apart.
    #[test]
    fn a_fire_origin_turns_the_way_a_hit_volume_does() {
        let point = Vector3 {
            x: 300.0,
            y: 0.0,
            z: 400.0,
        };
        let mut origins = FireOrigins::none();
        origins.locations[0] = Some(point);
        let volume = ActorVolume {
            centre: point,
            half_extents: Vector3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
            sphere_centre: point,
            sphere_radius: 1.0,
        };
        for degrees in [0.0, 37.0, 90.0, 180.0, -125.0] {
            let offset = origins
                .offset(Some(0), degrees, degrees, 0.0)
                .expect("authored");
            let target = volume.in_world(
                0,
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                degrees,
                0.0,
            );
            assert!(
                (offset.x - target.sphere_centre.x).abs() < 1e-3
                    && (offset.z - target.sphere_centre.z).abs() < 1e-3,
                "at {degrees} degrees the muzzle went to {offset:?} and the volume to                  {:?}",
                target.sphere_centre
            );
        }
    }

    fn typed(x: f32, weapon_type: i32) -> Spawn {
        Spawn {
            weapon_type,
            streak: false,
            ..spawn_at(x, 10.0)
        }
    }

    /// The creator takes the first dead entry of the class's type
    /// (`0x1006C7FC`) and returns without a projectile when there is none
    /// (`0x1006C820`).
    #[test]
    fn a_bound_pool_allocates_by_weapon_type_and_refuses_a_type_it_did_not_bind() {
        let mut pool = ProjectilePool::new();
        pool.bind([4, 4, 0, 5]);
        assert!(pool.is_bound());
        assert_eq!(pool.bound_slots(4), 2);
        assert_eq!(pool.bound_slots(0), 1);
        assert_eq!(pool.bound_slots(11), 0);
        assert_eq!(pool.entry_type(2), Some(0));
        assert_eq!(pool.entry_type(200), None);

        // A laser skips the two LRM entries for its own.
        assert_eq!(pool.spawn(typed(0.0, 0)), SpawnOutcome::Created(2));
        // Two LRMs fill theirs, in order, and a third is refused with the
        // laser's entry still taken and the ballistic's still free.
        assert_eq!(pool.spawn(typed(0.0, 4)), SpawnOutcome::Created(0));
        assert_eq!(pool.spawn(typed(0.0, 4)), SpawnOutcome::Created(1));
        assert_eq!(pool.spawn(typed(0.0, 4)), SpawnOutcome::PoolFull);
        assert_eq!(pool.refused_spawns, 1);
        // A type the world bound nothing to never fires.
        assert_eq!(pool.spawn(typed(0.0, 11)), SpawnOutcome::PoolFull);
        assert_eq!(pool.live(), 3);
        assert_eq!(
            pool.live_entries()
                .map(|(slot, _)| slot)
                .collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    /// An unbound pool keeps the earlier rule: any type in the lowest free
    /// entry.
    #[test]
    fn an_unbound_pool_takes_any_type_in_the_lowest_free_entry() {
        let mut pool = ProjectilePool::new();
        assert!(!pool.is_bound());
        assert_eq!(pool.spawn(typed(0.0, 11)), SpawnOutcome::Created(0));
        assert_eq!(pool.spawn(typed(0.0, 4)), SpawnOutcome::Created(1));
        assert_eq!(pool.entry_type(0), None);
    }

    /// The update's tail sheds a trail for the five missile types and for a
    /// shot that lived through the step, from where it was along its move.
    #[test]
    fn the_missile_types_shed_a_trail_along_their_move_and_the_others_do_not() {
        let mut pool = ProjectilePool::new();
        pool.spawn(typed(0.0, 4));
        pool.spawn(typed(1_000.0, 0));
        pool.spawn(typed(2_000.0, 5));
        let update = pool.update(3, &[]);
        assert_eq!(update.trails.len(), 1, "only the LRM");
        assert_eq!(update.trails[0].previous.x, 0.0);
        assert_eq!(update.trails[0].moved.x, 30.0);
        let lrm = pool.iter().find(|p| p.weapon_type == 4).expect("the LRM");
        assert_eq!(lrm.moved.x, 30.0);
        for weapon_type in TRAIL_TYPES {
            assert!(sheds_trail(weapon_type));
        }
        for weapon_type in [0, 1, 2, 5, 6, 7, 8, 11] {
            assert!(!sheds_trail(weapon_type));
        }
    }

    /// **The trail's cadence, for the missile kind**: a pool stepped one tick
    /// at a time sheds a cloud every reference frame, from where the last
    /// was shed along the whole move since, and never in between; a pool
    /// stepped a frame at a time sheds one per step, the same clouds.
    #[test]
    fn a_missile_trail_is_paced_to_the_reference_frame_and_spans_the_move() {
        let frame = crate::effects::TRAIL_UPDATE_TICKS;
        let mut by_tick = ProjectilePool::new();
        by_tick.spawn(typed(0.0, 4));
        let mut shed = Vec::new();
        for tick in 1..=frame * 3 {
            let update = by_tick.update(1, &[]);
            if tick % frame == 0 {
                assert_eq!(update.trails.len(), 1, "one cloud a frame, tick {tick}");
                shed.push(update.trails[0]);
            } else {
                assert!(update.trails.is_empty(), "none between, tick {tick}");
            }
        }
        assert_eq!(shed.len(), 3);
        assert_eq!(shed[0].previous.x, 0.0);
        assert_eq!(
            shed[0].moved.x,
            10.0 * frame as f32,
            "the whole frame's move"
        );
        assert_eq!(
            shed[1].previous.x,
            10.0 * frame as f32,
            "from where the last was shed"
        );
        assert_eq!(shed[2].previous.x, 20.0 * frame as f32);

        let mut by_frame = ProjectilePool::new();
        by_frame.spawn(typed(0.0, 4));
        for cloud in &shed {
            let update = by_frame.update(frame as u32, &[]);
            assert_eq!(update.trails.len(), 1);
            assert_eq!(update.trails[0].previous.x, cloud.previous.x);
            assert_eq!(update.trails[0].moved.x, cloud.moved.x);
        }
    }

    /// A shot that dies this step sheds nothing: the tail is jumped past on
    /// either death.
    #[test]
    fn a_missile_that_dies_on_the_step_sheds_no_trail() {
        let mut pool = ProjectilePool::new();
        pool.spawn(Spawn {
            lifetime_ticks: 2,
            ..typed(0.0, 3)
        });
        let update = pool.update(3, &[]);
        assert_eq!(update.expired, 1);
        assert!(update.trails.is_empty());
    }

    /// The scatter as read: the horizontal perpendicular on X and Z, and the
    /// second vector whose middle term adds where a cross product would
    /// subtract — a full vertical spread along the axes and none at
    /// forty-five degrees.
    #[test]
    fn the_spawn_scatter_is_the_original_s_including_its_slip() {
        let along_z = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        let offset = scatter_offset(along_z, 100.0);
        assert!((offset.x - -100.0).abs() < 1e-4, "{offset:?}");
        assert!((offset.y - -100.0).abs() < 1e-4, "{offset:?}");
        assert!(offset.z.abs() < 1e-4, "{offset:?}");

        let diagonal = Vector3 {
            x: std::f32::consts::FRAC_1_SQRT_2,
            y: 0.0,
            z: std::f32::consts::FRAC_1_SQRT_2,
        };
        let offset = scatter_offset(diagonal, 100.0);
        assert!(
            offset.y.abs() < 1e-4,
            "no vertical scatter at 45°: {offset:?}"
        );
        assert!((offset.x * offset.x + offset.z * offset.z).sqrt() - 100.0 < 1e-3);

        let straight_up = Vector3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        };
        assert_eq!(scatter_offset(straight_up, 100.0), Vector3::default());
    }

    /// The node's angles: yaw from `atan2(dx, dz)`, pitch from `asin(dy)`.
    #[test]
    fn the_aim_angles_read_off_the_velocity() {
        let (pitch, yaw) = aim_degrees(Vector3 {
            x: 1.0,
            y: 0.0,
            z: 1.0,
        });
        assert!((yaw - 45.0).abs() < 1e-3);
        assert!(pitch.abs() < 1e-3);
        let (pitch, yaw) = aim_degrees(Vector3 {
            x: 0.0,
            y: 1.0,
            z: 1.0,
        });
        assert!((pitch - 45.0).abs() < 1e-3);
        assert!(yaw.abs() < 1e-3);
        assert_eq!(aim_degrees(Vector3::default()), (0.0, 0.0));
    }
}
