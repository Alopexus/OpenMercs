use mercs_maths::Maths;

pub const CLASSIC_MOVEMENT_SCALE: f64 = 105.49;

/// The **control** ramps' duration: throttle, leg yaw, torso pan and tilt.
///
/// **Not the drive's** — that is [`SIGNED_SPEED_RAMP_TICKS`], and conflating the
/// two made a Mech turn its speed around twice as fast as the original does.
/// This figure is a *minimum* and it has never been measured: reference run 0003
/// lists "drive response >= 45 ticks" under **Not measured**, because the
/// throttle segment it would have come from was compromised by the marker key.
pub const DRIVE_RESPONSE_TICKS: u32 = 45;

/// The signed-speed ramp's duration, `90.5` ticks — **half a second** at 181.
///
/// The compiled `0x42B50000` written to movement `+0x30` at `0x1003B124` and
/// `0x1003B130`, and the duration the ramp law at `+0x24`/`+0x28`/`+0x2C` runs
/// on. It is what carries a Mech's speed toward the commanded one, so it is the
/// whole of how much momentum a Mech appears to have.
///
/// **Measured, and it corrected two things at once.** Reference run 0005 logged
/// the field directly: `36.2` from spawn until the first drive command, then
/// `90.5` for the remaining 6,556 records. The project owner flew the reverse
/// and reported the transition from full forward carrying *less* momentum than
/// they expected, and the capture says by how much — the original took **58
/// ticks** to cross zero where a 90.5-tick ramp predicts **56.1** and this
/// project's 45 predicts **27.9**.
///
/// **It is not a MASC quantity**, which `docs/behavior/mech-movement.md`
/// previously implied by naming only MASC-active control as setting it. The
/// capture never engaged MASC — the charge held `1810` and the control byte `0`
/// for all 8,145 records — and `90.5` governed every metre of the driving.
pub const SIGNED_SPEED_RAMP_TICKS: f32 = 90.5;

/// What the ramp duration is constructed with, before the drive first runs.
///
/// `36.2` ticks, a fifth of a second. Measured over the first 1,589 records of
/// reference run 0005 and replaced by [`SIGNED_SPEED_RAMP_TICKS`] once the Mech
/// was driven. **What swaps it is not established** — it is not the lifecycle
/// state, which reached 2 at tick 1,129 while this held until tick 5,311 — so it
/// is recorded rather than implemented.
pub const SIGNED_SPEED_RAMP_TICKS_INITIAL: f32 = 36.2;
pub const HORIZONTAL_SPEED_DEAD_ZONE: f32 = 0.000_488_281_25;
/// What a horizontal velocity is snapped to zero below, **after** integrating,
/// `0x10087f5c` and `0x10087f60`.
///
/// Not the same rule as [`HORIZONTAL_SPEED_DEAD_ZONE`] and not the same number:
/// that one centres the *commanded* speed before the drive is formed, this one
/// stops a Mech that has been told to halt from creeping for ever on a residual.
/// Both edges are strict, so exactly a sixteenth survives, and it is applied to
/// `X` and `Z` only — a vertical velocity that small is a Mech resting on the
/// ground and the suppression is what handles it.
pub const HORIZONTAL_VELOCITY_SNAP: f32 = 0.0625;
pub const HEADING_TICKS_PER_SECOND: f32 = 181.0;

/// How far a Mech's feet may be **above** the surface and still count as standing
/// on it, `0x10087f94`.
///
/// # This is a labelled divergence, and the label is the important part
///
/// **The supported flag's own threshold is exactly zero and that has been
/// checked.** `0x10087f38` is `0.0`, the test at `0x10039613` is
/// `feet_above_ground <= 0`, and the snap at `0x1003971b` is reached only through
/// a strict `< 0`, so the original catches a Mech from below and never plants one
/// from above. Applying a band to *that* test is not what the original does.
///
/// **A one-metre ground band is nonetheless a real quantity in the original.**
/// `0x10039983` computes `|y - support - clearance|` after the position is
/// written back and runs its block when the actor is supported **or** that is
/// `<= 100.0`.
///
/// **That block has since been traced, and it is not a band on the drive — it is
/// the mechanism this constant stands in for.** It resolves the two body nodes
/// at `+0xd90` and `+0xd94`, asks the ground query under each, and when neither
/// is down it displaces the body and **rewrites the clearance at `+0xe00`** from
/// `0x100317cf`.
///
/// **Those two nodes are the torso and the arm mount, not the feet** — decoded
/// from the `THNG` registration across roughly seventy shipped chassis. This
/// comment called it "the foot-contact pass" and that was wrong; see
/// [`GroundContactNode`]. The arithmetic and the conclusion below are unaffected,
/// because both turn on the clearance rewrite rather than on whose node it is. The
/// clearance is the term every support test subtracts, and this project holds it
/// fixed at `MGEO` field 0. It has exactly three writers: construction at
/// `0x10021554`, and `0x10039e46` and `0x1003a113` in this pass.
///
/// **That is a contributor and not the mechanism, which was measured rather than
/// assumed.** The clearance is derived from `+0xe44`, an angle the same block
/// integrates and clamps to **±5 degrees** at `0x10087f98` and `0x10087f9c` — a
/// body lean, not a translation. Five degrees on a Mech 1,150 units tall is a
/// swing of 4 units with no lever arm and 57 with a generous one, against the
/// roughly 70-unit gap a 25% grade opens; the right order of magnitude, and it
/// **saturates**, so it cannot follow a descent that keeps going.
///
/// So this band still stands in for something not fully accounted for, and the
/// candidate it used to name is gone: this pass does **not** buy per-foot ground
/// contact, because it does not read the feet.
///
/// **What could still retire it is the walk cycle**, which turns out to exist —
/// every chassis carries a keyframe animation resource that drives both leg
/// chains, and a posed foot has a real position to query the ground under. That
/// is now a recovery thread rather than a wish; see
/// [the walk cycle](../../../docs/behavior/animation.md) and
/// `docs/behavior/mech-movement.md`.
///
/// # Why it is applied here anyway
///
/// Without it a Mech cannot walk down a hill. The vertical suppression freezes a
/// supported actor's `Y`; a decline then drops the surface out from under it
/// inside one update; gravity re-accelerates from an exact zero; and the drive at
/// `0x10038965` is gated off for the whole of the flight. On `lut4scn1`, whose
/// ground plates have a median `|normal.y|` of `0.971` — a 25% grade — that is a
/// hop of about **11.5 metres** each time, which is what the project owner
/// reported flying it: "moon-skipping every 10 to 15 metres with a very brief
/// touch against the ground each time".
///
/// With the band the snap tracks the surface instead of gravity doing it: each
/// update the feet are within a metre of the ground, the actor stays supported,
/// and the snap puts it back on the surface. The drive runs every update.
///
/// The band bounds the descent it can follow — the surface may drop by up to this
/// much per update, which at a walking step of about eight units is far steeper
/// than anything walkable. A genuine cliff still drops the actor: `lut4scn1`'s
/// plate edges are ten-metre steps, a hundred times this.
pub const GROUND_FOLLOW_BAND: f32 = 100.0;

/// Whether an actor's feet are on the surface under them.
///
/// `feet_above_ground` is `candidate_y - clearance - support`; this project puts
/// an actor's origin at its feet, so the clearance is zero and the term is
/// `position.y - support`.
///
/// **The original's rule is `feet_above_ground <= 0` and nothing else.** See
/// [`GROUND_FOLLOW_BAND`] for why this carries a tolerance and what has and has
/// not been established about it.
///
/// **A rising actor gets the original's rule, not the band**, and that is not a
/// refinement — it is the whole thing that makes the band safe. The band lets the
/// snap plant an actor from *above*, and a Mech on the first tick of a jump is
/// exactly that: a few units up, under thrust, with the ground still within a
/// metre. Banding it unconditionally plants the Mech straight back down and zeroes
/// the velocity that had just left the ground, so **a jump never happens at all**
/// — which is what this cost before a test caught it.
///
/// So the tolerance is for coming *down* onto a surface or travelling along one,
/// which is the case it exists for. Going up is the original's exact zero.
#[must_use]
pub fn classic_actor_is_supported(feet_above_ground: f32, vertical_velocity: f32) -> bool {
    let ceiling = if vertical_velocity > 0.0 {
        0.0
    } else {
        GROUND_FOLLOW_BAND
    };
    feet_above_ground <= ceiling
}
/// The compiled vertical-acceleration factor the loader multiplies the authored
/// per-map value by.
///
/// It is also the magnitude at a multiplier of exactly one, which is why it was
/// long mistaken for a universal constant. It is correct for only 21 of the 68
/// shipped maps. **Use [`ClassicGravity`] rather than this value** unless you
/// specifically mean the compiled factor.
///
/// See `docs/formats/bwd-environment-records.md` and
/// `docs/behavior/mech-movement.md`.
pub const CLASSIC_GRAVITY_MAGNITUDE: f32 = 0.0296;
/// Signed magnitude at a multiplier of one. See [`CLASSIC_GRAVITY_MAGNITUDE`].
pub const GRAVITY_PER_TICK: f32 = -CLASSIC_GRAVITY_MAGNITUDE;
/// The `2^-16` scale the loader applies to the authored `16.16` gravity value.
pub const AUTHORED_GRAVITY_SCALE: f32 = 1.0 / 65_536.0;

/// Per-map vertical acceleration, as a magnitude in world units per tick
/// squared.
///
/// Gravity is **authored per map**, not compiled. The planet record carries a
/// `16.16` multiplier and the loader forms the magnitude as
///
/// ```text
/// magnitude = f32(stored) * 2^-16 * 0.0296
/// ```
///
/// in that order, in `f32`. Across the shipped archive the multiplier takes six
/// values from 0.3 to 1.2 and equals one in only 21 of 68 maps.
///
/// **The order and the type matter.** Every authored value is
/// `floor(intended * 65536)`, so recovering a decimal multiplier first — or
/// rounding rather than truncating — produces a slightly different acceleration
/// on 47 of the 68 maps. Constructing through [`ClassicGravity::from_authored`]
/// carries the stored integer and reproduces the loader exactly.
///
/// Two authored values are confirmed against a running game: multiplier 0.8
/// measured `0.02367973` per tick against `0.02367964` authored, and multiplier
/// 1.1 measured `0.03255971` against `0.03255973`, both ratios 1.0000. See
/// `docs/reference-runs/0003-instrumented-capture-session.md`.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct ClassicGravity {
    magnitude: f32,
}

impl ClassicGravity {
    /// The multiplier-one case. Correct for 21 of the 68 shipped maps, and the
    /// right choice only when the map is unknown or deliberately neutral.
    pub const MULTIPLIER_ONE: Self = Self {
        magnitude: CLASSIC_GRAVITY_MAGNITUDE,
    };

    /// Build from the authored `16.16` value at planet-record `+0x08`,
    /// reproducing the loader's arithmetic and its ordering exactly.
    #[must_use]
    pub fn from_authored(stored: i32) -> Self {
        Self {
            magnitude: (stored as f32) * AUTHORED_GRAVITY_SCALE * CLASSIC_GRAVITY_MAGNITUDE,
        }
    }

    /// Build from an already-derived magnitude, for a caller that obtained one
    /// from somewhere other than a planet record — the runtime global, for
    /// instance, which an override record can pre-empt.
    #[must_use]
    pub fn from_magnitude(magnitude: f32) -> Self {
        Self { magnitude }
    }

    /// Downward acceleration as a positive quantity.
    #[must_use]
    pub fn magnitude(self) -> f32 {
        self.magnitude
    }

    /// Downward acceleration as the negative value the integrator consumes.
    #[must_use]
    pub fn signed(self) -> f32 {
        -self.magnitude
    }

    /// The authored multiplier itself, recovered as `magnitude / 0.0296`.
    ///
    /// The engine keeps this as its own global, computed once at environment
    /// setup, and **it scales movement as well as falling** — see
    /// [`classic_movement_capacity`]. Across the archive it takes six values from
    /// 0.3 to 1.2.
    #[must_use]
    pub fn multiplier(self) -> f32 {
        self.magnitude / CLASSIC_GRAVITY_MAGNITUDE
    }
}

impl Default for ClassicGravity {
    fn default() -> Self {
        Self::MULTIPLIER_ONE
    }
}

/// The horizontal forward basis the movement update maintains and refreshes
/// from the heading after each yaw step.
///
/// The two components are one quantity and are always supplied together; the
/// vertical axis is deliberately absent because the directional jump-thrust
/// rules are horizontal-only.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ForwardBasis {
    pub x: f32,
    pub z: f32,
}

/// The actor lifecycle state at movement-object `+0xDD4`.
///
/// **Not a "movement mode", and not the field the drive reverses on.** Those are
/// two different fields on two different objects and this project called both of
/// them the movement mode for a long time: the halve-and-negate is guarded at
/// `0x1003AFF2` by the *actor's* `+0x84`, while this one lives on the movement
/// object and is what the collision solver's eligibility gate and the jump
/// block's third guard test. See the ground-contact analysis.
///
/// The control update dispatches on it eight ways at `0x1003B41E` through a
/// table at `0x1003B7BD`. **All eight are attributed now**: `5` and `7` were
/// recorded as untraced and are the pilot leaving the Mech — see
/// [`power::EJECTED`] and [`power::SELF_DESTRUCTING`], and
/// `docs/behavior/mission-end.md` for what the two of them then end.
pub mod power {
    /// Powered down. What the spawn path writes, at `0x10038271`.
    pub const OFF: i32 = 0;
    /// Starting up, waiting on [`super::PowerState::timer_tick`].
    pub const STARTING: i32 = 1;
    /// Running. **The state nearly everything asks about**, and the one an actor
    /// spends a mission in.
    pub const RUNNING: i32 = 2;
    /// Shutting down. Named by `docs/behavior/heat.md`, which found it first.
    pub const SHUTDOWN: i32 = 3;
    /// Destroyed. Named by `docs/behavior/actor-collision.md`.
    ///
    /// **The pilot is still aboard.** The destruction handler writes it at
    /// `0x10036417` for every victim, and the one exception is a local player
    /// already at [`EJECTED`] (`0x100363FB`), which it leaves alone.
    pub const DESTROYED: i32 = 4;
    /// Ejected: the pilot is out and the Mech is a wreck.
    ///
    /// Written by `0x10038018` — the eject action, `0x100271B8`, through
    /// `0x10037FD6(mech, 1)`, which plays `MECBEJXX` (214) and then runs the
    /// destruction handler — and by `0x10037168`, the **ammunition
    /// explosion** with the auto-eject option `[0x10099FB4]` set, which is
    /// how a pilot gets out without asking.
    ///
    /// **A hostile atmosphere refuses it** (`0x1003800C`): the pilot is told
    /// *Atmosphere hostile : ejection aborted*
    /// ([`crate::messages::computer::EJECTION_ABORTED`]) and the Mech is
    /// destroyed with them in it.
    pub const EJECTED: i32 = 5;
    /// The self-destruct is counting down.
    ///
    /// `0x1003A5B1`, on the command block's `SELF_DESTRUCT` byte `+0x44`,
    /// which also arms `+0xDBC = now + 0x16A`. Two seconds later `0x1003B425`
    /// runs `0x10037FD6(mech, 0)` — *Self-destruct sequence initiated*, then
    /// the destruction handler, so the state the wreck settles at is
    /// [`DESTROYED`] and not this one.
    pub const SELF_DESTRUCTING: i32 = 7;
    /// How long the self-destruct takes: `0x16A`, two seconds.
    pub const SELF_DESTRUCT_TICKS: i32 = 0x16A;
}

/// The fixed part of the start-up delay, `0x43E`.
pub const STARTUP_TICKS: i32 = 0x43E;
/// The width of the draw added to it, `0x16A`.
pub const STARTUP_JITTER_TICKS: i32 = 0x16A;

/// One actor's lifecycle state and the timer that steps it.
///
/// The spawn path writes both together — `+0xDD4` at `0x10038271` and the timer
/// `+0xDBC` at `0x1003827E` — which is what says they are one thing.
///
/// **The default is [`power::RUNNING`], not [`power::OFF`].** A `MechState` with
/// no mission around it is a harness's Mech, and a harness wants a Mech that
/// works; only a runtime that actually spawns actors has a start-up to model.
/// This is the same choice [`ClassicGravity::MULTIPLIER_ONE`] makes for a caller
/// with no world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerState {
    pub state: i32,
    /// The absolute tick [`power::STARTING`] waits for. Meaningless in any other
    /// state, and zeroed at spawn beside the state itself.
    pub timer_tick: i32,
}

impl Default for PowerState {
    fn default() -> Self {
        Self {
            state: power::RUNNING,
            timer_tick: 0,
        }
    }
}

impl PowerState {
    /// What the spawn path leaves behind: powered down, with no timer.
    #[must_use]
    pub fn at_spawn() -> Self {
        Self {
            state: power::OFF,
            timer_tick: 0,
        }
    }

    /// Whether this actor is powered up and running.
    #[must_use]
    pub fn running(self) -> bool {
        self.state == power::RUNNING
    }

    /// Advance the two start-up arms of the control update's dispatch.
    ///
    /// `jitter` is a draw from `rand(0x16A)`, taken **only** when the `OFF` arm
    /// runs — the original calls the generator inside that case and nowhere else
    /// in this path, so a caller must not draw speculatively.
    ///
    /// ```text
    /// case OFF:       timer = now + rand(0x16A) + 0x43E;  state = STARTING
    ///                 /* 0x1003B448 */
    /// case STARTING:  if now > timer:  state = RUNNING
    ///                 /* 0x1003B558, and the comparison is strict */
    /// ```
    ///
    /// Every other arm is left alone here. Shutdown, destruction and the two
    /// untraced states are written by paths this function is not part of.
    ///
    /// At 181 ticks a second the two arms together are **six to eight seconds**
    /// from spawn to running.
    pub fn step(&mut self, now: i32, jitter: impl FnOnce() -> i32) {
        match self.state {
            power::OFF => {
                self.timer_tick = now + jitter() + STARTUP_TICKS;
                self.state = power::STARTING;
            }
            // The comparison is strict: `0x1003B567` skips the transition when
            // `now <= timer`, so an actor becomes eligible the tick *after* its
            // timer, not on it.
            power::STARTING if now > self.timer_tick => self.state = power::RUNNING,
            _ => {}
        }
    }
}

/// One of the two body nodes the ground pass reads, at `+0xD90` and `+0xD94`.
///
/// # These are **not** the feet, and this type used to say they were
///
/// The arithmetic below is recovered correctly and none of it moves. What was
/// wrong was its *subject*. The two fields are filled from a per-load
/// registration table at `0x100B1A80`, which the BWD `THNG` chunk fills in
/// order, and decoding that chunk across roughly seventy shipped chassis makes
/// the pair uniform and unambiguous:
///
/// - **`+0xD90` is the torso node** — a child of the model root carrying the
///   hardpoint children and the chassis geometry;
/// - **`+0xD94` is the arm or shoulder mount** — parented to the torso, with
///   exactly two children, the two arms.
///
/// A Jenner's actual feet are instance keys 7 and 11, the lowest nodes in its
/// tree at world `Y` 68, and **`THNG` names neither of them.** Tanks and
/// turrets follow the same shape with hull and turret.
///
/// So this pass asks whether the **torso** and the **arm mount** have reached
/// the surface under them. That reads as a body-versus-ground event — fallen,
/// sunk, or buried — and not as a foot plant. The flag bits it sets in the
/// actor's `+0xE42` were already unattributed and are now more interesting for
/// it.
///
/// **The feet do move, and by something else entirely.** Every chassis carries
/// a keyframe animation resource that drives both leg chains; see
/// [the walk cycle](../../../docs/behavior/animation.md). Per-foot ground
/// contact, if this project ever wants it, comes from there and not from here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundContactNode {
    /// The node's own position, `+0x60`, `+0x64` and `+0x68`. `0x1005A74F`
    /// copies the three straight out and is otherwise a three-line accessor.
    ///
    /// It is the translation row of the node's **world** matrix at `+0x3C`,
    /// which `0x1005AE3C` recomputes as `parent_world x local` whenever the
    /// subtree is refreshed.
    pub position: Vector3,
    /// The **child** node's bounding-sphere radius, `+0x40`.
    ///
    /// The pass calls `0x10003C5E` on `node->[0x6c]` — the node's child — and
    /// keeps only its radius: the same call fills three out-params with the
    /// child's sphere *centre* and the next line overwrites all three with the
    /// node's own position, so the centre is loaded and discarded. Reproduced as
    /// one field because one field is what survives.
    pub child_sphere_radius: f32,
}

impl GroundContactNode {
    /// The node's `Y` less **half** the child's radius.
    ///
    /// **Half a radius is what the code does**, at `0x10039A24`, dividing by the
    /// compiled `2.0` at `0x10087F64`. It is not half a diameter and it is not
    /// the whole radius, and it is written out here because both would look more
    /// natural and neither is what is there.
    #[must_use]
    pub fn sole(self) -> f32 {
        self.position.y - self.child_sphere_radius / 2.0
    }

    /// Whether this node has reached the surface under it.
    ///
    /// `ground` is the height the query answers at the **node's** own `x`/`z`,
    /// which is the whole point of the pass: on a grade the two feet stand over
    /// different ground and a single query at the actor origin cannot say so.
    ///
    /// The comparison is `sole <= ground` — `0x10039A4A`'s `FCOMP` tested
    /// through `C0|C3`, so equality plants.
    #[must_use]
    pub fn planted(self, ground: f32) -> bool {
        self.sole() <= ground
    }
}

/// Whether either body node has reached the ground, `0x100399AD` and
/// `0x10039A9E`.
///
/// **Two independent passes, and an unresolved node is skipped rather than
/// counted.** Each arm gates twice — on the node existing at all, and on
/// its child `+0x6c` existing — and falls straight through when either is
/// absent. So a chassis whose model resolves one node answers on that one, and
/// one that resolves neither answers `false` without asking the ground anything.
///
/// **What the original then does with it is not reproduced here**, because it is
/// not established: the arm clears bit `0x0004` and sets bit `0x0008` in the
/// actor's flag word `+0xE42`, and neither bit has been attributed. What is
/// reproduced is the question, which is the half this project needs — see
/// the ground-contact analysis.
#[must_use]
pub fn classic_any_ground_node_down(
    feet: [Option<GroundContactNode>; 2],
    mut ground_under: impl FnMut(Vector3) -> f32,
) -> bool {
    feet.into_iter()
        .flatten()
        .any(|node| node.planted(ground_under(node.position)))
}

pub const JUMP_FUEL_CAPACITY: i32 = 1810;
pub const JUMP_ACCELERATION_SCALE: f32 = 0.1184;
pub const LEG_PAN_INPUT_RANGE: f32 = 1024.0;
pub const STANDARD_YAW_ENVELOPE: f32 = 90.0;
pub const WIDE_YAW_ENVELOPE: f32 = 180.0;
pub const FEET_TO_TORSO_YAW_RATE: f32 = 55.0;
/// Divisor turning the signed chassis speed into the steering lookup's angle.
pub const YAW_SPEED_ANGLE_DIVISOR: f32 = 10_000.0;
/// Upper clamp on that angle. There is no matching lower clamp.
pub const YAW_SPEED_ANGLE_CLAMP: f32 = 80.0;
pub const FEET_TO_TORSO_DEAD_BAND: f32 = 4.0;
pub const TORSO_TILT_PRESENTATION_SCALE: f32 = 0.5;
pub const MODEL_FIXED_POINT_SCALE: f32 = 1.0 / 65_536.0;
pub const LANDING_DAMAGE_VELOCITY: f32 = -16.15384;
pub const LANDING_DAMAGE_RANGE: f32 = -32.30768;
pub const LANDING_DAMAGE_SCALE: f32 = 50.0;
pub const RAMP_SNAP_EPSILON: f32 = 0.000_000_1;
/// The numerator of the rising-jump correction, `0x10087f58`.
pub const CLIMB_CORRECTION_NUMERATOR: f32 = 3620.0;
/// What the module is **compiled** with as the rising-jump correction's divisor,
/// at `0x10099fe8`.
///
/// **A per-map quantity, and dead on shipped data.** `0x10071029` overwrites this
/// global from `PLNT +0x28` whenever that field is positive, and all sixty-eight
/// shipped planet records author a positive value — fifty-seven of them author
/// `50,000`, and the authored values run from `5,000` to `400,000`. So this
/// constant is what a caller with no world has, in exactly the way
/// [`ClassicGravity::MULTIPLIER_ONE`] is.
///
/// It is worth naming rather than inlining because it sets the **terminal climb**
/// of a jump outright: the correction cancels the net thrust at
/// `divisor / 3620` units a tick, whatever the chassis and whatever the gravity.
/// Taking the compiled figure on a map that authors `50,000` lets a Mech climb
/// exactly twice as fast as its world allows.
pub const CLIMB_CORRECTION_DIVISOR: f32 = 100_000.0;
pub const CLASS8_VERTICAL_THROTTLE_UNIT: f32 = 0.015625;
pub const CLASS8_VERTICAL_DIVISOR: f32 = 2.0;
pub const CLASS8_MAX_VERTICAL_STEP: f32 = 300.0;
pub const CLASS8_PITCH_LIMIT: f32 = 10.0;
pub const CLASS4_ACTIVE_THROTTLE_THRESHOLD: f32 = 0.016113281;
pub const CLASS4_THROTTLE_NEUTRAL: f32 = 0.015625;
pub const CLASS4_MIDDLE_BAND_THRESHOLD: f32 = 0.00390625;
pub const CLASS4_HIGH_BAND_THRESHOLD: f32 = 0.01171875;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassicRamp {
    pub last_tick: i32,
    pub target: f32,
    pub current: f32,
    pub duration_ticks: f32,
}

impl ClassicRamp {
    pub fn update(&mut self, absolute_ticks: i32) -> f32 {
        let difference = self.target - self.current;
        if difference.abs() < RAMP_SNAP_EPSILON {
            self.current = self.target;
        } else {
            let step =
                ((absolute_ticks - self.last_tick) as f32 * difference) / self.duration_ticks;
            let overshot = (difference.is_sign_negative() && step <= difference)
                || (difference > RAMP_SNAP_EPSILON && difference <= step);
            if overshot {
                self.current = self.target;
            } else {
                self.current += step;
            }
        }
        self.last_tick = absolute_ticks;
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisMotion {
    pub position: f32,
    pub velocity: f32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct JumpJetControls {
    pub left: bool,
    pub right: bool,
    pub forward: bool,
    pub backward: bool,
}

/// One of the four exclusive directional-jet arms, named for where it pushes the
/// Mech rather than for the order it is tested in.
///
/// The variants are listed in the arms' own order — bytes `+0x1e` through
/// `+0x21` of the input record — because that order is the tie-break and is
/// worth being able to read off. **It is not left-first**: the arm tested first
/// is the right jet, which is a thing this project had backwards until someone
/// flew it and reported the arrows swapped in mid-air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpDirection {
    /// Byte `+0x1e`, the arm at `0x10038c92`. `(-forward.z, +forward.x)`.
    Right,
    /// Byte `+0x1f`, the arm at `0x10038d10`. `(+forward.z, -forward.x)`.
    Left,
    /// Byte `+0x20`, the arm at `0x10038d8e`. `(+forward.x, +forward.z)`.
    Forward,
    /// Byte `+0x21`, the arm at `0x10038e07`. `(-forward.x, -forward.z)`.
    Backward,
}

impl JumpJetControls {
    /// Which of the four exclusive arms this update selects.
    ///
    /// **The order is the order the arms are tested in, and the first is the
    /// right jet.** `0x10038c92`, `0x10038d10`, `0x10038d8e` and `0x10038e07`
    /// read bytes `+0x1e` through `+0x21` of the input record in that sequence
    /// and each branches to the next when its byte is zero, so a pilot holding
    /// two directions gets `+0x1e` — and `+0x1e` accelerates along `(-forward.z,
    /// +forward.x)`, which is the pilot's **right**. See [`JumpDirection`].
    pub fn selected_direction(self) -> Option<JumpDirection> {
        if self.right {
            Some(JumpDirection::Right)
        } else if self.left {
            Some(JumpDirection::Left)
        } else if self.forward {
            Some(JumpDirection::Forward)
        } else if self.backward {
            Some(JumpDirection::Backward)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TorsoArticulation {
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeetToTorsoStep {
    pub yaw_target: f32,
    pub torso_pan_target: f32,
    pub torso_pan_current: f32,
    pub complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassicVerticalRule {
    Integrated,
    ModelVerticalOffset,
    Class8Controlled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassicVerticalStep {
    pub position_y: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassicClass4State {
    pub throttle_band: i32,
    pub reverse_state: i32,
    pub movement_mode: i32,
}

/// The capacity the chassis constructor writes, **before** the planet rescales it.
///
/// Rarely what a caller wants on its own; see [`classic_movement_capacity`].
pub fn runtime_movement_capacity(serialized_movement: i32) -> f32 {
    serialized_movement as f32 * CLASSIC_MOVEMENT_SCALE as f32
}

/// The movement capacity a mission actually runs on: **divided by the planet's
/// gravity multiplier**.
///
/// Mission setup reloads the capacity the constructor wrote, divides it by the
/// gravity multiplier global and writes it back, so the division happens **once**
/// and every later reader sees the scaled value:
///
/// ```text
/// FLD  float ptr [ECX + 0xDB8]   ; capacity
/// FDIV float ptr [0x1009014C]    ; / gravity multiplier
/// FSTP float ptr [EDX + 0xDB8]
/// ```
///
/// **Low gravity makes a Mech faster, and dramatically so.** The archive authors
/// multipliers as low as `0.3`, which is a 3.33× top speed — a movement-5 chassis
/// reading `82 kph` on a standard world reads `274` there. That is not a rounding
/// effect to be smoothed over; it is a headline gameplay property of low-gravity
/// maps, and it is why a speed measured in one mission cannot be compared with a
/// speed measured in another without knowing both planets.
///
/// A multiplier of zero would divide by zero here exactly as it does in the
/// original. No shipped planet authors one, so the case is left to produce an
/// infinity rather than being special-cased into a different answer.
#[must_use]
pub fn classic_movement_capacity(serialized_movement: i32, gravity: ClassicGravity) -> f32 {
    runtime_movement_capacity(serialized_movement) / gravity.multiplier()
}

/// Neutral value of the normalised throttle control.
///
/// The control update **centres the control before scaling it**:
/// `commanded = (throttle_ramp_current - 1/64) * movement_capacity`. Stopped is
/// `1/64` rather than zero, and the constant is the compiled `f32` at
/// `0x10087F48`.
pub const CLASSIC_THROTTLE_NEUTRAL: f32 = 0.015_625;

/// The **centred** control's magnitude at full throttle: `1/64`.
///
/// The continuous throttle path is four instructions at `0x1003AA34`, and it
/// names its own scale:
///
/// ```text
/// ramp_target = axis[input + 0x8] * impairment[actor + 0xDE4] + 1/64
/// ```
///
/// so the centred control **is** that axis, undivided — `[+0xDE4]` is a damage
/// multiplier the spawn path seeds to `1.0` and the actuator handlers drop to
/// `0.4`, `0.2` or `0`. Three independent readings then agree on how far the axis
/// travels:
///
/// - **The keyboard.** Two "throttle to maximum" shortcuts, forward and reverse,
///   write `1/32` to the ramp target *and* its current at `0x1003A9CC` and
///   `0x1003AA0A`, differing only in the `REVERSE_DIRECTION` byte they set.
///   `1/32 - 1/64 = 1/64`.
/// - **The AI, which writes the same field.** Its throttle rule's fastest demand
///   is exactly `0.015625`, its approach demand `0.0125` — four fifths of it —
///   and its floor `0.0015625`, a tenth. See [`crate::ai::AI_FULL_THROTTLE`].
///   Player and AI share the axis, so the AI's maximum *is* the axis maximum.
/// - **The resulting speed.** `capacity/64` per tick is `movement * 300` world
///   units a second, which at the 100-units-per-metre scale the gravity constant
///   fixes is `movement * 3 m/s` — BattleTech's walking rate of one movement
///   point per 30-metre hex per ten-second turn, exactly.
///
/// **The `5/32` this was is withdrawn.** It rested on two legs and both broke.
/// The compiled `0.15625` at `0x10087FE4` divides a per-chassis accumulator at
/// `+0xDC4` scaled by `+0xDD0`, which is not this control's full scale; and the
/// screen reading it was fitted to assumed the HUD applies no conversion, which
/// [`classic_displayed_speed`] shows is false. `5/32 / (1/64)` is **ten**, and
/// that factor was the whole of the "everything moves several times too fast"
/// fault.
///
/// **The residual, stated rather than smoothed.** These constants predict 78 on
/// the HUD for a movement-5 chassis where the project owner read **82**, and 109
/// for a movement-7 chassis where they read **114** — consistently 4.7 % low
/// across all four reported readings. The ratio is uniform, so it is one missing
/// factor and not noise, and nothing in the compiled path accounts for it. It is
/// an open gap in `docs/behavior/mech-movement.md`, not a reason to prefer the
/// tenfold error it replaces.
///
/// **The residual is now located, and this constant deliberately does not move.**
/// A controlled reading — reference run 0005, flat ground, throttle held to a
/// plateau — measured the axis at `drive + 0x08` reaching **`1082/65536`**, held
/// on 4,170 records: `5.66 %` above `1/64`, which is the whole gap. It predicts
/// the operator's HUD of `60` exactly, where `1/64` predicts `56`.
///
/// It stays at `1/64`, and a **fourth** independent line now says so — the
/// cleanest of them. The throttle is two controls: `throttle_plus`/`_minus` on
/// `=`/`-`, which ramp the axis at `drive + 0x08`, and the discrete
/// `THROTTLE_STOP`..`THROTTLE_FULL` on keys `1`..`0`. The discrete handler at
/// `0x1002765C` computes
///
/// ```text
/// [0x100A7AF0] = f32(step) * [0x100872D4]
/// ```
///
/// and `[0x100872D4]` is `0.0017361111` — exactly **`1/576`**, where
/// **`576 = 64 * 9`**. The step size *is* this constant divided into nine
/// positions, so a nine-step scale tops out at `9/576 = 1/64`.
///
/// The run that measured `1082/65536` held `=`, so it measured the **incremental**
/// path, and `1082/65536` is `9.51/576` — about half a step past the top of the
/// discrete scale. The residual is that overshoot, and the earlier play readings
/// were taken the same way.
///
/// **What is not pinned** is whether `THROTTLE_FULL`'s index is `9` or `10`; the
/// derivation sits where a linear sweep will not resync. One key press settles it:
/// press `0` and read the indicator. `56` confirms this constant, `63` makes it
/// `10/576`, and `60` makes it `1082/65536`.
pub const CLASSIC_THROTTLE_FULL_SCALE: f32 = 0.015_625;

/// Commanded ground speed from a normalised throttle demand.
///
/// `throttle` is this project's boundary contract — a unitless `-1..=1` demand,
/// see `mercs_app::input::ActionState` — rather than the original's raw control
/// value, so the centring is expressed as a scale rather than as a subtraction.
/// The two are the same arithmetic: the original ramps an uncentred control and
/// subtracts a constant, and a linear ramp commutes with a constant offset, so
/// ramping the centred demand and scaling it here is equivalent.
///
/// **The dead zone is one-sided, and this path yields no negative speed.** That
/// is not an approximation: `FCOMP` against `+1/2048` then `TEST AH,0x1`, the
/// less-than flag, with no `fabs` near it. Reverse is a *separate channel* —
/// see [`classic_reverse_command`] — exactly as it is in the original, where the
/// throttle and `REVERSE_DIRECTION` are different controls on different keys.
///
/// **The symmetric reverse this function used to apply is withdrawn**, and it
/// was measured out rather than merely relabelled. Reference run 0005 held the
/// throttle below neutral for 2,266 records and the speed target was exactly
/// `0.0` on every one of them, so the one-sided clamp is what ships. A symmetric
/// reverse was also wrong in two further ways it could not model: reverse is
/// **half** speed, and it requires an **open throttle**.
///
/// The open-throttle precondition needs no separate test here, and that is a
/// recovered coincidence rather than a convenience. The throttle-band helper
/// early-outs at `0x10028AD1` when the *uncentred* command is at or below
/// `0.0161132812`, and that constant minus the helper's own neutral of `1/64` is
/// exactly [`CLASSIC_CENTRED_DEAD_ZONE`]. "Throttle open" and "the command
/// survives the dead zone" are the same condition.
#[must_use]
pub fn classic_commanded_speed(throttle: f32, movement_capacity: f32) -> f32 {
    let centred = throttle * CLASSIC_THROTTLE_FULL_SCALE;
    if centred < CLASSIC_CENTRED_DEAD_ZONE {
        return 0.0;
    }
    centred * movement_capacity
}

/// The dead zone applied to the **centred** control, `1/2048`, at `0x10087F3C`.
///
/// Compared one-sided. Note this is a different quantity from
/// [`HORIZONTAL_SPEED_DEAD_ZONE`], which is the same number applied two-sided to
/// the *commanded speed* in the physical update. Two dead zones, two stages, and
/// sharing a constant between them would be wrong.
pub const CLASSIC_CENTRED_DEAD_ZONE: f32 = 0.000_488_281_25;

/// Reverse: **halve the forward command and negate it**.
///
/// `commanded / 2.0 * -1.0`, in that order, from the compiled `2.0` at
/// `0x10087F64` and `-1.0` at `0x10087FDC`. It is applied only when the command
/// is nonzero and the actor's movement mode is `2`.
///
/// **A Mech does reach it, and that is measured.** Reference run 0005 observed
/// `actor->[0x84] == 2` on 2,601 records of a raw class 1 Mech, and this
/// expression then reproduced the observed speed target to five significant
/// figures on 2,598 of them — against zero error on the 5,544 records where the
/// mode was not 2. Evidence type `dynamic`, confidence `confirmed`.
///
/// ```text
/// (0.0305237 - 0.015625) * 383.60318 / 2.0 * -1.0  =  -2.85767
/// observed                                            -2.85759
/// ```
///
/// **Reverse is half speed**, and that is now measured rather than inherited:
/// the capture's speed target ranged `-3.16665 .. +6.33329`.
///
/// **The gate is now attributed, and it was not what this comment used to say.**
/// The text here claimed `0x10028BCE` was the only instruction module-wide that
/// could write `1` or `2` to `+0x84`, and concluded that `actor->[0x00]` must
/// therefore not be the raw class. Both halves were wrong.
///
/// `actor->[0x00]` **is** the raw class — written once from a register at
/// `0x10071E4A` out of the 9-entry class table at `0x1008F3E0`, indexed by the
/// archive's own class field. The class-4 gate is read correctly and genuinely
/// never passes for a Mech. What was missed is a **second writer**,
/// `0x1000DC68`, inside an animation sequencer, which this project's own
/// enumeration listed and dismissed after reading its context but not tracing
/// its base.
///
/// So `+0x88` is the **requested** gait and `+0x84` the **current** one, and the
/// second follows the first through an animation rather than by assignment.
/// Reference run 0005 settles it: `+0x84` changes 17 times against `+0x88`'s 16,
/// four transitions land on a value neither the current nor the previous `+0x88`
/// held, and every transition passes through an intermediate `0`.
///
/// **The consequence for this kernel is its trigger, not its arithmetic.**
/// Reverse does not engage when the command is given — it engages when the gait
/// reaches the reverse node, measured at between 1 and 445 ticks later and
/// **variable**, so phase-dependent on the animation cycle rather than a timer.
/// A Mech holding reverse with the throttle open keeps accelerating *forward*
/// until then. See `docs/behavior/mech-movement.md`.
///
/// **This project applies it immediately, and that is a labelled divergence.**
/// It used to be an unknown as well — "reproducing the delay faithfully needs
/// the animation entry tables, which live in the model archives behind
/// `0x102846E0`". **Those tables are now read.** They are the `ANIM` resource's
/// 8-byte key array, and it is a state machine: three per-gait segments with
/// loop heads, loop-back conditions and jump keys. A Jenner's only
/// jump-to-reverse sits outside its walk loop, which predicts a delay of about
/// 378 ticks against a measured 1 to 445. So the divergence is now a choice
/// rather than a gap, and closing it needs the evaluator rather than more
/// reading — see `docs/behavior/animation.md`.
///
/// **Applying it needs two things from the caller**: `REVERSE_DIRECTION` set,
/// and a commanded speed that is nonzero. The second is the original's own guard
/// at `0x1003AFE0` and it doubles as the open-throttle precondition — the helper
/// early-outs below the same threshold. A Mech with `REVERSE_DIRECTION` held and
/// the throttle at rest does not move, which the capture shows directly: the
/// operator held reverse for 38 seconds from a standstill and nothing happened.
#[must_use]
// Preserve the recovered expression literally: the original divides, stores, then
// multiplies by a compiled -1.0. Collapsing it to a negation would lose the two
// constants and the order they are applied in.
#[allow(clippy::neg_multiply)]
pub fn classic_reverse_command(commanded_speed: f32) -> f32 {
    commanded_speed / 2.0 * -1.0
}

/// Which gait an actor's walk cycle is being **asked** for, `actor->[0x88]`.
///
/// `actor->[0x84]` holds the *current* gait and it follows this one **through
/// the animation** rather than by assignment — which is the distinction
/// [`classic_reverse_command`] was corrected on, and the reason a Mech holding
/// reverse keeps accelerating forward for between 1 and 445 ticks.
///
/// **The discriminants are the compiled values and they are load-bearing.** The
/// gait-change sound is indexed out of the `4x4` table at `0x10090618` as
/// `base + (current + 1) * 0x10 + (requested + 1) * 4`, which only spans a `4x4`
/// table if both fields range over exactly `-1 ..= 2`. That is the structural
/// check on this enumeration and it is independent of the selector.
///
/// See [the walk cycle](../../../docs/behavior/animation.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Gait {
    /// `-1`, written by `0x10028A5A` together with [`GaitRate::Idle`].
    ///
    /// The idle arm **returns before** the reverse override and before the
    /// class-4 copy, so a stationary actor requests `Idle` even while
    /// `REVERSE_DIRECTION` is held. That is not a simplification; it is the
    /// early `jmp` at `0x10028AEA`.
    Idle = -1,
    /// `0`, the default written at `0x10028B18` before the speed bands are
    /// consulted, and what survives for the slow and normal bands.
    Walk = 0,
    /// `1`, written at `0x10028B70` — **only** in the fast band, alongside
    /// [`GaitRate::Fast`]. Nothing else in the selector produces it.
    Run = 1,
    /// `2`, `REVERSE_DIRECTION`, written at `0x10028BB0`.
    ///
    /// It is the **last** write to the field, so it overrides whatever the speed
    /// bands chose. Reverse at a run is still reverse.
    Reverse = 2,
}

/// The tempo the walk cycle's keyframes advance at, `actor->[0x8C]`.
///
/// Consumed by `0x1000DDF6` together with the chassis's authored period; see
/// [`classic_keyframe_period`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum GaitRate {
    /// `0`, from the idle helper `0x10028A5A`.
    ///
    /// **It is not a stopped animation as far as the tempo function is
    /// concerned.** `0x1000DDF6` matches only `1`, `2` and `3` and returns the
    /// authored period unchanged for anything else, so `0` falls through its
    /// default arm exactly as [`GaitRate::Normal`] does. What stops an idle
    /// actor animating is elsewhere, not here.
    Idle = 0,
    /// `1`, the slowest walking tempo — a **longer** keyframe period.
    Slow = 1,
    /// `2`, the authored period unchanged.
    Normal = 2,
    /// `3`, the fastest — a **shorter** keyframe period.
    Fast = 3,
}

/// What [`classic_select_gait`] writes: `actor->[0x88]` and `actor->[0x8C]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GaitSelection {
    /// The requested gait, `actor->[0x88]`.
    pub gait: Gait,
    /// The keyframe tempo, `actor->[0x8C]`.
    pub rate: GaitRate,
}

/// At or below this forward speed the actor is idle, `0x100872F8`.
///
/// Exactly `33/2048`, which is [`GAIT_SPEED_OFFSET`] **plus `1/2048`** — the
/// drive's own throttle neutral and a hair. The two constants are separate
/// compiled floats and the relationship is arithmetic rather than assumed, but
/// it is what makes the threshold legible: an actor is walking once its speed
/// clears the dead zone by any representable amount at that scale.
///
/// The comparison is `speed <= threshold`, from the `test ah, 0x41` at
/// `0x10028AD9` which takes both the less-than and the equal flags.
// Written as the fraction because it is exactly representable and the decimal
// is not the shortest round-trip form, which strict Clippy rejects. The value is
// bit-identical to the compiled `0x3C840000`.
pub const GAIT_IDLE_SPEED_THRESHOLD: f32 = 33.0 / 2048.0;

/// Subtracted from the forward speed before the bands are applied, `0x100872FC`.
///
/// `1/64`, the same throttle neutral [`CLASSIC_CENTRED_DEAD_ZONE`] centres on,
/// so the bands are measured on the speed's **excess over the dead zone** rather
/// than on the speed. The difference is floored at zero at `0x10028B0E`.
pub const GAIT_SPEED_OFFSET: f32 = 0.015_625;

/// Below this excess the tempo is [`GaitRate::Slow`], `0x10087304`.
///
/// `1/256`, a strict `<` from the `test ah, 1` at `0x10028B2D`.
pub const GAIT_SLOW_BAND_LIMIT: f32 = 0.003_906_25;

/// Below this excess the tempo is [`GaitRate::Normal`], `0x10087308`.
///
/// `3/256`, strict again. So the three bands are `[0, 1/256)`, `[1/256, 3/256)`
/// and `[3/256, ∞)` on the excess — the normal band is twice the width of the
/// slow one, and the fast band is unbounded.
pub const GAIT_NORMAL_BAND_LIMIT: f32 = 0.011_718_75;

/// The raw class whose current gait follows the requested one **immediately**.
///
/// `0x10028BBA` compares `actor->[0x00]` against `4` and, when it matches,
/// copies `+0x88` straight into `+0x84` at `0x10028BCE`. **A Mech is not class
/// 4**, so a Mech's current gait only ever moves when the walk cycle moves it —
/// which is the whole of why reverse is delayed. The constant is carried because
/// the non-Mech actor classes do go through this path and a reimplementation of
/// them needs it; the kernel below deliberately does not apply it, because it
/// writes the requested gait and this is a statement about the current one.
pub const GAIT_IMMEDIATE_FOLLOW_CLASS: i32 = 4;

/// **This project's throttle on the gait selector's scale.** The original's
/// throttle ramp is uncentred: neutral [`GAIT_SPEED_OFFSET`], `1/64`, plus the
/// axis, up to [`CLASSIC_THROTTLE_FULL_SCALE`] more. This project's ramp holds
/// the axis as `0..=1` of full scale and applies the scale in the drive, so a
/// caller feeding [`classic_select_gait`] converts here.
///
/// The bands then fall where the docs put them: idle to `1/32` of throttle,
/// slow below a quarter, walking to three quarters, running above.
#[must_use]
pub fn classic_gait_throttle(throttle: f32) -> f32 {
    GAIT_SPEED_OFFSET + throttle * CLASSIC_THROTTLE_FULL_SCALE
}

/// The gait selector at `0x10028AC8`, whole.
///
/// Forward speed comes from `actor->[0x20]->[0x4C]`; `current_gait` is
/// `actor->[0x84]`; `reverse_requested` is `actor->[0x4C]->[0x30] != 0`, read as
/// a **signed byte** by the `movsx` at `0x10028BA5`.
///
/// ```text
/// if speed <= 33/2048:            return (Idle, Idle)      ; 0x10028A5A
/// excess = max(speed - 1/64, 0)
/// gait = Walk
/// if      excess < 1/256:  rate = Slow
/// else if excess < 3/256:  rate = Normal
/// else:                    rate = Fast;  gait = Run
/// if current == Reverse and rate > Normal:  rate = Normal   ; the reverse clamp
/// if reverse_requested:                     gait = Reverse
/// ```
///
/// **Two orderings in that sequence are the whole behaviour and neither is
/// incidental.**
///
/// The **reverse clamp reads the current gait and writes the rate**, so a Mech
/// that is already reversing cannot run: its tempo is capped at
/// [`GaitRate::Normal`] however fast it is going. It is a clamp on the *rate*
/// and not on the gait, so the fast band still leaves `gait` at
/// [`Gait::Run`] — until the line below overwrites it.
///
/// The **reverse override is last**, so it wins over the band's choice but does
/// not undo the band's rate. A Mech commanded into reverse while running
/// requests `(Reverse, Fast)` on the first tick — the clamp cannot fire yet,
/// because the *current* gait is still forward — and only settles to
/// `(Reverse, Normal)` once the walk cycle has carried `+0x84` to `Reverse`.
/// That two-tick shape falls out of the ordering; it was not designed for.
///
/// The idle arm returns before both, which is why a stationary actor holding
/// reverse requests [`Gait::Idle`] rather than [`Gait::Reverse`] — and it agrees
/// with the capture behind [`classic_reverse_command`], where the operator held
/// reverse from a standstill for 38 seconds and nothing happened.
///
/// `forward_speed` is on the **original's** scale: the throttle ramp's
/// current, neutral `1/64` plus up to `1/64` of throttle. This project's
/// ramp runs `0..=1` of full scale; convert it with [`classic_gait_throttle`].
#[must_use]
pub fn classic_select_gait(
    forward_speed: f32,
    current_gait: Gait,
    reverse_requested: bool,
) -> GaitSelection {
    if forward_speed <= GAIT_IDLE_SPEED_THRESHOLD {
        return GaitSelection {
            gait: Gait::Idle,
            rate: GaitRate::Idle,
        };
    }

    // `max` rather than a comparison: the original zeroes the slot on the
    // unordered result too, and `f32::max` returns the non-NaN operand.
    let excess = (forward_speed - GAIT_SPEED_OFFSET).max(0.0);

    let mut gait = Gait::Walk;
    let rate = if excess < GAIT_SLOW_BAND_LIMIT {
        GaitRate::Slow
    } else if excess < GAIT_NORMAL_BAND_LIMIT {
        GaitRate::Normal
    } else {
        gait = Gait::Run;
        GaitRate::Fast
    };

    let rate = if current_gait == Gait::Reverse && (rate as i32) > (GaitRate::Normal as i32) {
        GaitRate::Normal
    } else {
        rate
    };

    if reverse_requested {
        gait = Gait::Reverse;
    }

    GaitSelection { gait, rate }
}

/// Ticks per keyframe, from the tempo and the chassis's authored period.
///
/// `0x1000DDF6`, and it reaches `owner->[0x94]`, which the evaluator adds to its
/// countdown on every key exhaustion.
///
/// **The arithmetic is integer shifts and this matters.**
/// [the walk cycle](../../../docs/behavior/animation.md) records the three modes
/// as `p * 3/2`, `p` and `p * 3/4`, which is right in spirit and **wrong by a
/// tick on the fast mode for three periods in four**:
///
/// ```text
/// slow    p + (p >> 1)     0x1000DE19    Jenner 42 -> 63    Mad Dog 55 -> 82
/// normal  p                0x1000DE25              -> 42              -> 55
/// fast    p - (p >> 2)     0x1000DE30              -> 32              -> 42
/// ```
///
/// `42 * 3 / 4` truncates to `31` and the original produces `32`; `55 * 3 / 4`
/// truncates to `41` and the original produces `42`. The two agree only when the
/// period is a multiple of four. A one-tick error in the keyframe period is a
/// phase that drifts a whole key every thirty-two of them, so the shift form is
/// reproduced rather than the fraction.
///
/// Any tempo outside `1 ..= 3` — [`GaitRate::Idle`] included — returns the
/// authored period unchanged, from the default arm at `0x1000DE3D`.
#[must_use]
pub fn classic_keyframe_period(rate: GaitRate, authored_period: i32) -> i32 {
    match rate {
        // Wrapping: the period is authored text, and one near `i32::MAX` must
        // not be able to stop the game.
        GaitRate::Slow => authored_period.wrapping_add(authored_period >> 1),
        GaitRate::Fast => authored_period.wrapping_sub(authored_period >> 2),
        GaitRate::Normal | GaitRate::Idle => authored_period,
    }
}

/// The HUD's kph conversion, applied to the velocity magnitude in that order.
///
/// Three x87 operations between the `sqrt` and the `ftol` at `0x10069740`, on
/// three `f32` constants with **one reference each in the whole image** — this
/// one. The product is `9.501_5`.
///
/// They do not survive decompilation: the value is on the FPU stack across all
/// three, so the C output reads `ftol(sqrt(...))` and shows no conversion at all.
/// That is the same hazard `trig_partner`'s missing `fadd` was, and it cost this
/// project a tenfold speed error, because
/// [`CLASSIC_THROTTLE_FULL_SCALE`] had been fitted to an on-screen reading on the
/// strength of the decompiled form.
pub const CLASSIC_DISPLAY_SCALE: f32 = 63_356.0;
/// Divisor of [`CLASSIC_DISPLAY_SCALE`]; see there.
pub const CLASSIC_DISPLAY_DIVISOR: f32 = 10_002.0;
/// Final multiplier of the HUD conversion; see [`CLASSIC_DISPLAY_SCALE`].
pub const CLASSIC_DISPLAY_TRIM: f32 = 1.5;

/// What the HUD puts on screen, from the world velocity.
///
/// ```text
/// ftol(sqrt(vx² + vy² + vz²) * 63356 / 10002 * 1.5)
/// ```
///
/// **The engine's "kph" is a converted figure, not the raw magnitude.** The
/// conversion is [`CLASSIC_DISPLAY_SCALE`] and the two constants beside it, and
/// the order is preserved because it is three separate `f32` roundings.
///
/// So an on-screen reading measures `velocity * 9.5015`, and cannot be equated
/// with a commanded speed the way this project did for most of its life.
///
/// **The figure is a *running* speed.** [`CLASSIC_DISPLAY_TRIM`] is BattleTech's
/// run-to-walk ratio and the recovered ground speed is the canonical walking one,
/// so a Mech the HUD shows at 78 is travelling 54 kph. See
/// `docs/behavior/mech-movement.md` for the unclosed 4.7 % that goes with this.
///
/// The sign the original applies from the signed-speed state is presentation
/// only and is not reproduced here; a caller that needs it has the state.
#[must_use]
pub fn classic_displayed_speed(velocity: Vector3) -> i32 {
    let magnitude =
        (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt();
    (magnitude * CLASSIC_DISPLAY_SCALE / CLASSIC_DISPLAY_DIVISOR * CLASSIC_DISPLAY_TRIM).trunc()
        as i32
}

pub fn classic_jump_acceleration(serialized_movement: i32, jump_rating: i32) -> f32 {
    JUMP_ACCELERATION_SCALE * jump_rating as f32 / serialized_movement as f32
}

pub fn update_classic_jump_fuel(
    fuel: &mut i32,
    jump_enabled: bool,
    active_lifecycle: bool,
    delta_ticks: i32,
    bypass_drain: bool,
) -> bool {
    if *fuel < 0 {
        return false;
    }
    if !jump_enabled || !active_lifecycle {
        if *fuel < JUMP_FUEL_CAPACITY {
            *fuel += delta_ticks / 4;
        } else {
            *fuel = JUMP_FUEL_CAPACITY;
        }
        false
    } else {
        if !bypass_drain {
            *fuel -= delta_ticks;
        }
        if *fuel < 1 {
            *fuel = 0;
        }
        true
    }
}

pub fn classic_approximate_magnitude(vector: Vector3) -> f32 {
    let mut values = [vector.x.abs(), vector.y.abs(), vector.z.abs()];
    values.sort_by(f32::total_cmp);
    values[2] + (values[0] + values[1]) / 4.0
}

// Eight, because the block this mirrors reads eight things: the movement object's
// velocity and capacity, the chassis's jump acceleration, two per-map globals, the
// heading basis, the legs-pan gate and the four-way selector. `gravity` and
// `climb_divisor` are one concept — both are `PLNT` fields the update reads out of
// globals — and grouping them is worth doing when something other than this call
// site wants the pair; today it would mean touching `MechState::gravity` at
// eighty-nine places for a signature.
#[allow(clippy::too_many_arguments)]
pub fn classic_jump_jet_acceleration(
    velocity: Vector3,
    movement_capacity: f32,
    jump_acceleration: f32,
    gravity: ClassicGravity,
    climb_divisor: f32,
    forward: ForwardBasis,
    legs_pan: f32,
    controls: JumpJetControls,
) -> Vector3 {
    let gravity_magnitude = gravity.magnitude();
    // **The seed, and the whole of the answer for a Mech that is not thrusting.**
    // `0x10038940` writes the negated gravity magnitude and *everything* below is
    // the jump block, which the three guards at `0x10038bbf`, `0x10038bcf` and
    // `0x10038bdf` — the jump input byte, a positive charge, and movement mode
    // `2` — each branch straight past.
    //
    // Returning early here rather than letting the block run with a zero thrust is
    // the difference between a jump and a balloon. The rising correction below is
    // proportional to `gravity - thrust`, so with no thrust it is `+g * 3620 * v /
    // divisor`, which at the ceiling **exactly cancels gravity** and above it
    // exceeds it: a Mech that has just spent its charge would coast upward for
    // ever instead of falling back. Nothing else in the game makes a Mech rise
    // without thrust, which is why the shape of the expression hid it.
    let seed = Vector3 {
        x: 0.0,
        y: -gravity_magnitude,
        z: 0.0,
    };
    if jump_acceleration <= RAMP_SNAP_EPSILON {
        return seed;
    }

    let speed = classic_approximate_magnitude(velocity);
    let aerodynamic_capacity = movement_capacity * 0.015625 * 2.5;
    let (drag_x, drag_z) = if speed <= RAMP_SNAP_EPSILON
        || aerodynamic_capacity <= RAMP_SNAP_EPSILON
        || jump_acceleration <= RAMP_SNAP_EPSILON
    {
        (0.0, 0.0)
    } else {
        let capacity_squared = aerodynamic_capacity * aerodynamic_capacity;
        let denominator = capacity_squared - (3.0 * aerodynamic_capacity) / 4.0;
        let quadratic =
            (jump_acceleration - (jump_acceleration / aerodynamic_capacity) / 3.0) / denominator;
        let linear = (jump_acceleration - quadratic * capacity_squared) / aerodynamic_capacity;
        let drag = -((quadratic * speed + linear) * speed);
        (drag * velocity.x / speed, drag * velocity.z / speed)
    };

    // **This is a terminal climb, not a nudge.** The correction is proportional to
    // the rising speed and opposes the thrust, so the net vertical acceleration
    // reaches zero at `climb_divisor / 3620` units a tick — a ceiling the chassis
    // and the gravity both drop out of. The divisor is authored per map; see
    // [`CLIMB_CORRECTION_DIVISOR`].
    let upward_correction = if velocity.y > 0.0 {
        ((gravity_magnitude - jump_acceleration) * CLIMB_CORRECTION_NUMERATOR * velocity.y)
            / climb_divisor
    } else {
        0.0
    };
    // **The horizontal terms belong to the directional arm and to nothing else.**
    // The drag is computed at `0x10038a71` for every airborne update, and the only
    // instructions that read it are inside the four direction arms — `0x10038e4c`
    // and its siblings add it alongside the thrust. A Mech jumping straight up, or
    // simply falling, takes no horizontal acceleration at all: it keeps the
    // velocity it left the ground with. That is what makes a jump ballistic rather
    // than a flight.
    let mut acceleration = Vector3 {
        x: 0.0,
        y: upward_correction + jump_acceleration - gravity_magnitude,
        z: 0.0,
    };

    if legs_pan == 0.0 {
        if let Some(direction) = controls.selected_direction() {
            acceleration.x = drag_x;
            acceleration.z = drag_z;
            acceleration.y = if velocity.y > 0.0 {
                gravity.signed()
            } else {
                0.0
            };
            match direction {
                // **Which perpendicular is which was got wrong once, and only
                // flying it found it.** Heading zero faces `+Z` and a positive
                // yaw rotates toward `+X`, so `+X` is on the pilot's *left* and
                // the left unit vector is `(forward.z, -forward.x)` — the arm at
                // `0x10038d10`, byte `+0x1f`, which is tested **second**. The
                // first arm, `+0x1e`, is its negation and is the right jet. See
                // `mercs_render::math`'s
                // `world_plus_x_is_on_the_pilots_left_when_facing_plus_z`.
                JumpDirection::Right => {
                    acceleration.x += -forward.z * jump_acceleration;
                    acceleration.z += forward.x * jump_acceleration;
                }
                JumpDirection::Left => {
                    acceleration.x += forward.z * jump_acceleration;
                    acceleration.z += -forward.x * jump_acceleration;
                }
                JumpDirection::Forward => {
                    acceleration.x += forward.x * jump_acceleration;
                    acceleration.z += forward.z * jump_acceleration;
                }
                JumpDirection::Backward => {
                    acceleration.x += -forward.x * jump_acceleration;
                    acceleration.z += -forward.z * jump_acceleration;
                }
            }
        }
    }
    acceleration
}

/// Whether this update's vertical acceleration is suppressed outright,
/// `0x10038e7c`.
///
/// **A Mech standing still is not falling and being caught**, which is what an
/// unsuppressed gravity plus a ground snap amounts to. The physical update zeroes
/// the vertical acceleration entirely for an actor that is already resting, so its
/// candidate position for the update equals where it stood.
///
/// Three conditions, and the third is what makes the first two safe:
///
/// - **the vertical velocity is exactly zero**, `0x10038e82`, tested through `C3`
///   and so an exact `f32` equality rather than a band. Only the snap at
///   `0x1003971b` writes that exact zero, so this is really asking "did the ground
///   catch me and has nothing moved me since";
/// - **the actor was supported at the end of the previous update**, the flag at
///   `+0x78` which `0x100395aa` clears and `0x10039645` sets when its feet were at
///   or below the surface;
/// - **the jump block did not run.** This is structural rather than a test: the
///   three guards at `0x10038bbf`, `0x10038bcf` and `0x10038bdf` — the jump input
///   byte, a positive charge, and movement mode `2` — each branch *to* this rule
///   when they fail, and the jump block's own exit at `0x10038e7a` jumps over it.
///   So a Mech under thrust never reaches the suppression, which is what lets one
///   leave the ground at all: on the first tick of a jump the velocity is still
///   exactly zero and the actor is still supported, and both of the other
///   conditions hold.
///
/// **Movement mode `2` is the same unfound path as reverse and the collision
/// gate.** `thrusting` stands in for all three guards here, on the same labelled
/// inference the rest of this crate makes: that a Mech does reach mode `2`. See
/// `docs/behavior/mech-movement.md`.
#[must_use]
pub fn classic_vertical_acceleration_is_suppressed(
    thrusting: bool,
    vertical_velocity: f32,
    supported: bool,
) -> bool {
    !thrusting && vertical_velocity == 0.0 && supported
}

/// The fastest a jump can climb on a map, in units a tick.
///
/// Falls out of [`classic_jump_jet_acceleration`]'s correction: the net vertical
/// acceleration is zero when `(a_jump - g) = (a_jump - g) * 3620 * v / divisor`,
/// which is `v = divisor / 3620` for any thrust above gravity at all. **Neither
/// the chassis nor the gravity appears in it** — a heavier Mech takes longer to
/// reach the ceiling and does not pass it, and a low-gravity world does not raise
/// it.
#[must_use]
pub fn classic_terminal_climb(climb_divisor: f32) -> f32 {
    climb_divisor / CLIMB_CORRECTION_NUMERATOR
}

pub fn classic_yaw_envelope(actor_class: i32) -> f32 {
    if matches!(actor_class, 2 | 8) {
        WIDE_YAW_ENVELOPE
    } else {
        STANDARD_YAW_ENVELOPE
    }
}

pub fn classic_vertical_rule(actor_class: i32) -> ClassicVerticalRule {
    match actor_class {
        2 => ClassicVerticalRule::ModelVerticalOffset,
        8 => ClassicVerticalRule::Class8Controlled,
        _ => ClassicVerticalRule::Integrated,
    }
}

pub fn apply_classic_vertical_rule(
    actor_class: i32,
    class_overrides_enabled: bool,
    current_y: f32,
    candidate_y: f32,
    model_vertical_offset: f32,
    throttle: f32,
    pitch: f32,
) -> ClassicVerticalStep {
    if !class_overrides_enabled {
        return ClassicVerticalStep {
            position_y: candidate_y,
            pitch,
        };
    }
    match classic_vertical_rule(actor_class) {
        ClassicVerticalRule::Integrated => ClassicVerticalStep {
            position_y: candidate_y,
            pitch,
        },
        ClassicVerticalRule::ModelVerticalOffset => ClassicVerticalStep {
            position_y: model_vertical_offset,
            pitch,
        },
        ClassicVerticalRule::Class8Controlled => {
            classic_class8_vertical_step(current_y, candidate_y, throttle, pitch)
        }
    }
}

#[allow(clippy::assign_op_pattern)] // Preserve the recovered f32 expression order literally.
pub fn classic_class8_vertical_step(
    current_y: f32,
    candidate_y: f32,
    throttle: f32,
    pitch: f32,
) -> ClassicVerticalStep {
    let mut position_y = candidate_y
        - throttle * ((candidate_y / CLASS8_VERTICAL_DIVISOR) / CLASS8_VERTICAL_THROTTLE_UNIT);
    let vertical_difference = current_y - position_y;
    if vertical_difference.abs() > CLASS8_MAX_VERTICAL_STEP {
        position_y =
            current_y - classic_epsilon_sign(vertical_difference) * CLASS8_MAX_VERTICAL_STEP;
    }

    let pitch_target = if vertical_difference == 0.0 {
        0.0
    } else {
        classic_ordered_sign(vertical_difference) * CLASS8_PITCH_LIMIT
    };
    let mut next_pitch = pitch;
    if pitch != pitch_target {
        let difference = pitch - pitch_target;
        let step = classic_epsilon_sign(difference);
        next_pitch = pitch - step;
    }
    ClassicVerticalStep {
        position_y,
        pitch: next_pitch,
    }
}

fn classic_ordered_sign(value: f32) -> f32 {
    if value >= 0.0 { 1.0 } else { -1.0 }
}

fn classic_epsilon_sign(value: f32) -> f32 {
    if value.abs() >= RAMP_SNAP_EPSILON {
        if value.is_sign_negative() { -1.0 } else { 1.0 }
    } else {
        0.0
    }
}

pub fn classic_class4_state(
    actor_class: i32,
    throttle_current: f32,
    previous_throttle_band: i32,
    previous_movement_mode: i32,
    reverse_direction: bool,
) -> ClassicClass4State {
    if throttle_current <= CLASS4_ACTIVE_THROTTLE_THRESHOLD {
        return ClassicClass4State {
            throttle_band: 0,
            reverse_state: -1,
            movement_mode: previous_movement_mode,
        };
    }

    let excess = (throttle_current - CLASS4_THROTTLE_NEUTRAL).max(0.0);
    let (mut throttle_band, mut reverse_state) = if excess >= CLASS4_HIGH_BAND_THRESHOLD {
        (3, 1)
    } else if excess >= CLASS4_MIDDLE_BAND_THRESHOLD {
        (2, 0)
    } else {
        (1, 0)
    };
    if previous_throttle_band == 2 && throttle_band > 2 {
        throttle_band = 2;
    }
    if reverse_direction {
        reverse_state = 2;
    }
    ClassicClass4State {
        throttle_band,
        reverse_state,
        movement_mode: if actor_class == 4 {
            reverse_state
        } else {
            previous_movement_mode
        },
    }
}

pub fn classic_ground_yaw_target(actor_class: i32, legs_pan: f32, speed_sine_factor: f32) -> f32 {
    (legs_pan / LEG_PAN_INPUT_RANGE) * classic_yaw_envelope(actor_class) * speed_sine_factor
}

/// The angle the steering factor is looked up at, from the signed chassis speed.
///
/// The upper clamp is the only one: no matching lower clamp was observed, so a
/// reversing chassis produces a negative angle and this does not invent a floor
/// for it.
#[must_use]
pub fn classic_yaw_speed_angle(signed_speed: f32) -> f32 {
    (signed_speed / YAW_SPEED_ANGLE_DIVISOR).min(YAW_SPEED_ANGLE_CLAMP)
}

/// The factor by which speed narrows the steering envelope: `sin(angle + 90)`,
/// which is one at rest and falls as the chassis runs.
///
/// **The lookup argument is truncated to a whole degree**, because the original's
/// sine is a *table*: it folds the angle into a quadrant, calls `ftol`, and
/// indexes a `f32` array by the resulting integer. That truncation is recovered
/// and is reproduced here; the table's own values are not, and this uses the
/// platform sine of the truncated angle instead. The two are not claimed
/// bit-compatible, which is why [`classic_ground_yaw_target`] takes the factor as
/// an argument rather than computing it — an exact table substitutes here without
/// the rule changing shape.
///
/// **The truncation is why this factor is dead for a Mech.** The angle is
/// `speed / 10_000`, so it takes **10,000 units a tick** to move the index by a
/// single degree, against a movement-5 chassis's full-throttle 82.4 — a factor of
/// 121. Every Mech, and every aerospace class too, indexes degree 90 and gets
/// exactly `1.0`. That is not an `f32` rounding accident: it is the table's
/// granularity, and it would hold at any precision.
///
/// The rule is nonetheless reproduced rather than elided. It is recovered, its
/// constants are confirmed, and eliding it would hide that the original carries a
/// speed term the reachable speed range never engages.
#[must_use]
pub fn classic_yaw_speed_factor(signed_speed: f32) -> f32 {
    (classic_yaw_speed_angle(signed_speed) + 90.0)
        .trunc()
        .to_radians()
        .sine()
}

/// Whether the legs may turn the Mech at all this update
/// (`0x1003AC7E`–`0x1003ACA9`, the ground steering arm's own guard).
///
/// **A Mech that is not moving turns only if it is the local player and its
/// legs still work.** The arm reads the signed-speed ramp's current value and,
/// when it is exactly zero, refuses the turn — writing `0.0` into the leg-yaw
/// target — unless *both* the actor is the one at `[0x100AEA48]` and the leg
/// damage multiplier `+0xDE4` is above zero. A moving chassis skips the test
/// entirely; so does a jumping one, which takes the other arm.
///
/// **Two things fall out of it, and the owner reported the first.** A Mech
/// whose legs are gone has `+0xDE4 = 0` and no throttle to move on, so once its
/// speed has run down it cannot turn at all — it lies where it fell and faces
/// where it fell. And an **AI** actor cannot turn on the spot at any damage
/// level: its yaw command reaches the same field through the same write, and
/// the local-player test is in front of it. An AI Mech turns by walking.
///
/// The speed here is this project's commanded speed rather than the original's
/// signed-speed ramp, the same substitution [`classic_yaw_speed_factor`]'s
/// caller already makes and for the same reason.
#[must_use]
pub fn classic_legs_may_turn(
    signed_speed: f32,
    is_local_player: bool,
    damage_impairment: f32,
) -> bool {
    if signed_speed != 0.0 {
        return true;
    }
    is_local_player && damage_impairment > 0.0
}

pub fn classic_jump_yaw_target(legs_pan: f32) -> f32 {
    (legs_pan / LEG_PAN_INPUT_RANGE) * WIDE_YAW_ENVELOPE
}

pub fn classic_torso_articulation(
    torso_tilt: f32,
    torso_pan: f32,
    powered: bool,
) -> TorsoArticulation {
    TorsoArticulation {
        pitch: if powered {
            torso_tilt * TORSO_TILT_PRESENTATION_SCALE
        } else {
            0.0
        },
        yaw: torso_pan,
        roll: 0.0,
    }
}

pub fn classic_model_angle(fixed_point: i32) -> f32 {
    fixed_point as f32 * MODEL_FIXED_POINT_SCALE
}

pub fn classic_feet_to_torso_step(
    heading: f32,
    previous_heading: f32,
    torso_pan_target: f32,
    torso_pan_current: f32,
) -> FeetToTorsoStep {
    if torso_pan_current > -FEET_TO_TORSO_DEAD_BAND && torso_pan_current < FEET_TO_TORSO_DEAD_BAND {
        return FeetToTorsoStep {
            yaw_target: 0.0,
            torso_pan_target: 0.0,
            torso_pan_current: 0.0,
            complete: true,
        };
    }

    let current = classic_signed_heading(heading);
    let previous = classic_signed_heading(previous_heading);
    let unwrapped_current = if previous > 90.0 && current < -90.0 {
        current + 360.0
    } else if current > 90.0 && previous < -90.0 {
        current - 360.0
    } else {
        current
    };
    let heading_delta = unwrapped_current - previous;
    FeetToTorsoStep {
        yaw_target: if torso_pan_current <= 0.0 {
            -FEET_TO_TORSO_YAW_RATE
        } else {
            FEET_TO_TORSO_YAW_RATE
        },
        torso_pan_target: torso_pan_target - heading_delta,
        torso_pan_current: torso_pan_current - heading_delta,
        complete: false,
    }
}

fn classic_signed_heading(heading: f32) -> f32 {
    if heading > 180.0 {
        -(360.0 - heading)
    } else if heading < -180.0 {
        360.0 + heading
    } else {
        heading
    }
}

#[allow(clippy::assign_op_pattern)] // Preserve the recovered f32 expression order literally.
pub fn integrate_classic_axis(motion: &mut AxisMotion, acceleration: f32, delta_ticks: u32) {
    let delta = delta_ticks as f32;
    motion.position = ((delta * acceleration * 0.5 + motion.velocity) * delta) + motion.position;
    motion.velocity += delta * acceleration;
}

pub fn classic_drive_acceleration(
    velocity_x: f32,
    velocity_z: f32,
    commanded_speed: f32,
    forward_x: f32,
    forward_z: f32,
    delta_ticks: u32,
) -> (f32, f32) {
    let speed = if commanded_speed < HORIZONTAL_SPEED_DEAD_ZONE
        && commanded_speed > -HORIZONTAL_SPEED_DEAD_ZONE
    {
        0.0
    } else {
        commanded_speed
    };
    let target_x = speed * forward_x;
    let target_z = speed * forward_z;
    // The **signed-speed** ramp, not a control ramp. A frame longer than the
    // duration would overshoot, so the duration floors it exactly as the ramp
    // law's own overshoot clamp does.
    let response_ticks = (delta_ticks as f32).max(SIGNED_SPEED_RAMP_TICKS);
    (
        (target_x - velocity_x) / response_ticks,
        (target_z - velocity_z) / response_ticks,
    )
}

pub fn integrate_classic_heading(heading_degrees: f32, yaw_rate: f32, delta_ticks: u32) -> f32 {
    (heading_degrees + (delta_ticks as f32 / HEADING_TICKS_PER_SECOND) * yaw_rate) % 360.0
}

pub fn classic_landing_damage(vertical_velocity: f32, enabled: bool) -> Option<f32> {
    if enabled && vertical_velocity < LANDING_DAMAGE_VELOCITY {
        Some(
            ((vertical_velocity - LANDING_DAMAGE_VELOCITY) / LANDING_DAMAGE_RANGE)
                * LANDING_DAMAGE_SCALE,
        )
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.000_01,
            "{actual} != {expected}"
        );
    }

    #[test]
    fn scales_serialized_chassis_movement() {
        assert_close(runtime_movement_capacity(4), 421.96);
        assert_eq!(runtime_movement_capacity(0), 0.0);
    }

    /// **A Timber Wolf at full throttle reads 82 kph**, and this is the assertion
    /// that keeps it there.
    ///
    /// The capacity is not the speed. The control update centres the throttle
    /// before scaling — `(ramp_current - 1/64) * capacity` — and the centred
    /// control travels `1/64`, so a movement-5 chassis commands `527.45 / 64`.
    ///
    /// **The check that matters is the one against the world, not the HUD.** The
    /// HUD applies a conversion, so its figure cannot pin a commanded speed; what
    /// pins it is that `capacity/64` per tick is `movement * 300` world units a
    /// second, and the gravity constant independently fixes a world unit at a
    /// centimetre — so this is `movement * 3 m/s`, BattleTech's walking rate of
    /// one movement point per 30-metre hex per ten-second turn.
    ///
    /// Two errors were live here at once and each hid the other: the control's
    /// full scale was `5/32` rather than `1/64`, ten times too fast, and the
    /// display applied no conversion where the original multiplies by `9.5015`.
    /// The product of the two is `1.05`, so the *displayed* number was very
    /// nearly right while the world was tenfold wrong.
    #[test]
    fn full_throttle_walks_a_chassis_at_three_metres_a_second_per_movement_point() {
        let capacity = runtime_movement_capacity(5);
        assert_close(capacity, 527.45);
        assert_close(classic_commanded_speed(1.0, capacity), 8.241_406);
        assert_close(classic_commanded_speed(0.0, capacity), 0.0);
        assert_close(classic_commanded_speed(0.5, capacity), 4.120_703);

        // The anchor: units a second, against the tick rate the gravity constant
        // shares. 105.49 * 182.0167 / 64 is 300 units — three metres — a second
        // for every movement point, which is the tabletop's own walking rate.
        const TICKS_PER_SECOND: f32 = 182.016_75;
        for movement in [3, 4, 5, 6, 7] {
            let per_second = classic_commanded_speed(1.0, runtime_movement_capacity(movement))
                * TICKS_PER_SECOND;
            let per_movement_point = per_second / movement as f32;
            assert!(
                (per_movement_point - 300.0).abs() < 0.1,
                "movement {movement} gives {per_movement_point} units a second per point"
            );
        }

        // Neutral and full scale are the same number and are still different
        // quantities: one is subtracted, the other is the travel of what is left.
        assert_eq!(CLASSIC_THROTTLE_NEUTRAL, 1.0 / 64.0);
        assert_eq!(CLASSIC_THROTTLE_FULL_SCALE, 1.0 / 64.0);

        // The AI writes the same axis, and its own full demand is the same
        // constant. That is what makes this the axis maximum rather than merely
        // what a keyboard shortcut happens to write.
        assert_eq!(CLASSIC_THROTTLE_FULL_SCALE, crate::ai::AI_FULL_THROTTLE);
    }

    /// **The HUD converts, and the conversion is three separate roundings.**
    ///
    /// This is the fact whose absence produced the tenfold error: the decompiler
    /// drops all three operations because the value never leaves the FPU stack,
    /// so the C output reads as a raw magnitude.
    ///
    /// The predicted readings are recorded against the project owner's reported
    /// ones, **including the 4.7 % gap**, because the gap is uniform across four
    /// observations and is therefore a missing factor rather than noise.
    #[test]
    fn the_hud_multiplies_the_magnitude_by_nine_and_a_half() {
        let shown = |movement| {
            classic_displayed_speed(Vector3 {
                x: 0.0,
                y: 0.0,
                z: classic_commanded_speed(1.0, runtime_movement_capacity(movement)),
            })
        };

        // Predicted, then read. Every row is low by the same 4.7 %.
        assert_eq!(shown(5), 78, "Timber Wolf, movement 5, reported 82");
        assert_eq!(shown(7), 109, "Jenner, movement 7, reported 114");
        assert_eq!(shown(3), 46);
        assert_eq!(shown(4), 62);
        assert_eq!(shown(6), 93);

        // The factor itself, which is what the three constants are for.
        let factor = CLASSIC_DISPLAY_SCALE / CLASSIC_DISPLAY_DIVISOR * CLASSIC_DISPLAY_TRIM;
        assert!((factor - 9.501_5).abs() < 1e-3, "factor {factor}");

        // And it is emphatically not one, which is the whole correction.
        assert_ne!(
            classic_displayed_speed(Vector3 {
                x: 0.0,
                y: 0.0,
                z: 10.0
            }),
            10
        );
    }

    /// The dead zone is **one-sided**, and that is measured rather than argued.
    ///
    /// This test used to pin a symmetric dead zone and label it an invention,
    /// because implementing the recovered rule literally made a Mech unable to
    /// reverse. Reference run 0005 settled it from both ends: the throttle sat
    /// below neutral on 2,266 records and the speed target was exactly `0.0` on
    /// every one of them, so the clamp is one-sided in the shipped build; and
    /// reverse turned out to be a separate channel that halves and negates.
    #[test]
    fn the_dead_zone_threshold_is_one_sided() {
        let capacity = runtime_movement_capacity(5);

        // The threshold is on the centred control, `1/2048`, so on this scale it
        // sits at 1/2048 divided by the 1/64 full scale — a demand of 1/32.
        let threshold = CLASSIC_CENTRED_DEAD_ZONE / CLASSIC_THROTTLE_FULL_SCALE;
        assert_close(threshold, 1.0 / 32.0);
        assert_eq!(classic_commanded_speed(threshold * 0.99, capacity), 0.0);
        assert!(classic_commanded_speed(threshold * 1.01, capacity) > 0.0);

        // **No negative demand yields a negative speed**, however far below
        // neutral it goes. 2,266 captured records agree.
        assert_eq!(classic_commanded_speed(-threshold * 0.99, capacity), 0.0);
        assert_eq!(classic_commanded_speed(-threshold * 1.01, capacity), 0.0);
        assert_eq!(classic_commanded_speed(-1.0, capacity), 0.0);

        // Forward is exact and always was.
        assert_close(classic_commanded_speed(1.0, capacity), 8.241_406);

        // And it is a *different* quantity from the physical update's two-sided
        // dead zone on the commanded speed, which happens to be the same number.
        assert_eq!(CLASSIC_CENTRED_DEAD_ZONE, HORIZONTAL_SPEED_DEAD_ZONE);
    }

    /// The capture's own numbers, reproduced by the kernel.
    ///
    /// Reference run 0005, record 3637: a commanded control of `0.0305237`
    /// against a top-speed scale of `383.60318`, with `REVERSE_DIRECTION` set
    /// and `+0x84` reading `2`. The original wrote `-2.85759` to the speed
    /// target. This pins the whole chain — centring, the one-sided dead zone,
    /// the capacity scale, the halve and the negate — against a measurement
    /// rather than against itself.
    #[test]
    fn the_captured_reverse_record_is_reproduced() {
        // The capture logs the *uncentred* command; this kernel takes the
        // centred demand as a fraction of full scale, which is the same number
        // divided by the 1/64 full scale.
        let centred = 0.030_523_7_f32 - CLASSIC_THROTTLE_NEUTRAL;
        let demand = centred / CLASSIC_THROTTLE_FULL_SCALE;
        let capacity = 383.603_18_f32;

        let forward = classic_commanded_speed(demand, capacity);
        let reversed = classic_reverse_command(forward);
        assert!(
            (reversed - -2.857_59).abs() < 0.001,
            "expected the captured -2.85759, got {reversed}"
        );

        // And the open-throttle precondition: the same reverse with the throttle
        // at rest yields nothing at all, which is what the operator saw when they
        // held reverse for 38 seconds from a standstill.
        let at_rest = classic_commanded_speed(0.0, capacity);
        assert_eq!(at_rest, 0.0);
        assert_eq!(classic_reverse_command(at_rest), 0.0);
    }

    /// **Reverse halves and negates, and a Mech does reach it.**
    ///
    /// The arithmetic is the recovered order — divide by two, then negate — and
    /// the consequence worth keeping is that reversing is half speed. Reference
    /// run 0005 measured both: `+0x84` reached `2` on 2,601 records of a raw
    /// class 1 Mech, and the speed target ranged `-3.16665 .. +6.33329`.
    #[test]
    fn reverse_halves_the_forward_command_and_negates_it() {
        let capacity = runtime_movement_capacity(5);
        let forward = classic_commanded_speed(1.0, capacity);
        assert_close(forward, 8.241_406);
        assert_close(classic_reverse_command(forward), -4.120_703);
        assert_close(classic_reverse_command(0.0), 0.0);

        // Half speed, which is the figure a vehicle actually reverses at.
        assert_close(classic_reverse_command(forward).abs(), forward / 2.0);
    }

    /// **The planet scales the top speed, and a light world scales it a lot.**
    ///
    /// Mission setup divides the stored capacity by the gravity multiplier once,
    /// so a `0.3` world runs a Mech at 3.33 times its standard top speed. This
    /// pins that against the readings it was recovered from.
    ///
    /// The observations are on-screen HUD figures and go through the HUD's own
    /// conversion. Every predicted row is 4.7 % under the reported reading — 78
    /// against 82, 109 against 114, 78 against 79–81 — and that gap is the same
    /// open one [`CLASSIC_THROTTLE_FULL_SCALE`] records. **What this test pins is
    /// the mechanism**: the ratio between worlds, which is unaffected by it.
    #[test]
    fn the_planets_gravity_multiplier_scales_the_top_speed() {
        let full = |movement, stored| {
            let gravity = ClassicGravity::from_authored(stored);
            classic_displayed_speed(Vector3 {
                x: 0.0,
                y: 0.0,
                z: classic_commanded_speed(1.0, classic_movement_capacity(movement, gravity)),
            })
        };
        const G_1_0: i32 = 65_536;
        const G_0_8: i32 = 52_428;
        const G_0_3: i32 = 19_660;

        // A standard world, against readings of 82 and 114.
        assert_eq!(full(5, G_1_0), 78, "Timber Wolf, movement 5, read 82");
        assert_eq!(full(7, G_1_0), 109, "Jenner, movement 7, read 114");

        // The same movement-4 chassis the Zeus and Bombardier share: 62 on a
        // standard world, 78 on the common 0.8 one, against a reported 79-81.
        assert_eq!(full(4, G_1_0), 62);
        assert_eq!(full(4, G_0_8), 78);

        // And the headline: a 0.3 world is 3.33x, which is what "several times
        // the base speed" looks like.
        assert_eq!(full(5, G_0_3), 261);
        assert!(full(5, G_0_3) > 3 * full(5, G_1_0));

        // The multiplier itself round-trips from the authored integer.
        let close = |a: f32, b: f32| (a - b).abs() < 0.001;
        assert!(close(
            ClassicGravity::from_authored(G_1_0).multiplier(),
            1.0
        ));
        assert!(close(
            ClassicGravity::from_authored(G_0_8).multiplier(),
            0.8
        ));
        assert!(close(
            ClassicGravity::from_authored(G_0_3).multiplier(),
            0.3
        ));
    }

    #[test]
    fn derives_jump_acceleration_from_movement_and_rating() {
        assert_close(classic_jump_acceleration(4, 3), 0.0888);
        assert!(classic_jump_acceleration(0, 3).is_infinite());
    }

    #[test]
    fn jump_fuel_recovers_by_truncated_quarters_and_drains_by_raw_ticks() {
        let mut fuel = 100;
        assert!(!update_classic_jump_fuel(&mut fuel, false, true, 7, false));
        assert_eq!(fuel, 101);
        assert!(update_classic_jump_fuel(&mut fuel, true, true, 7, false));
        assert_eq!(fuel, 94);

        fuel = 3;
        assert!(update_classic_jump_fuel(&mut fuel, true, true, 7, false));
        assert_eq!(fuel, 0);
        assert!(update_classic_jump_fuel(&mut fuel, true, true, 7, true));
        assert_eq!(fuel, 0);

        fuel = -1;
        assert!(!update_classic_jump_fuel(&mut fuel, true, true, 7, false));
        assert_eq!(fuel, -1);

        fuel = JUMP_FUEL_CAPACITY - 1;
        update_classic_jump_fuel(&mut fuel, false, true, 8, false);
        assert_eq!(fuel, JUMP_FUEL_CAPACITY + 1);
        update_classic_jump_fuel(&mut fuel, false, true, 1, false);
        assert_eq!(fuel, JUMP_FUEL_CAPACITY);
    }

    #[test]
    fn approximate_magnitude_weights_the_two_smaller_axes_by_one_quarter() {
        assert_eq!(
            classic_approximate_magnitude(Vector3 {
                x: -4.0,
                y: 2.0,
                z: 1.0,
            }),
            4.75
        );
    }

    #[test]
    fn jump_direction_uses_legacy_priority_and_horizontal_only_thrust() {
        let controls = JumpJetControls {
            left: true,
            right: true,
            forward: true,
            backward: true,
        };
        assert_eq!(
            controls.selected_direction(),
            Some(JumpDirection::Right),
            "byte +0x1e is tested first and it is the right jet"
        );
        let acceleration = classic_jump_jet_acceleration(
            Vector3::default(),
            400.0,
            0.1,
            ClassicGravity::MULTIPLIER_ONE,
            CLIMB_CORRECTION_DIVISOR,
            ForwardBasis { x: 1.0, z: 0.0 },
            0.0,
            controls,
        );
        assert_eq!(acceleration.x, 0.0);
        assert_close(acceleration.y, 0.0);
        assert_close(acceleration.z, 0.1);
    }

    /// **The one thing about the four arms a unit test can get wrong quietly.**
    ///
    /// Both perpendicular arms are correct arithmetic and each is the other's
    /// negation, so a test written with `forward` along `+X` — as the priority
    /// test above is — passes whichever way round the two labels are. Facing
    /// `+Z` is what separates them: `+X` is then on the pilot's left, so the
    /// left jet must push toward `+X` and the right jet toward `-X`.
    ///
    /// This is pinned because the labels *were* the wrong way round, and the
    /// only thing that found it was a pilot reporting that the left arrow moved
    /// the Mech right.
    /// The sole is half a radius below the node, and the plant test includes
    /// equality.
    #[test]
    fn a_foot_is_planted_when_its_sole_reaches_the_ground_under_it() {
        let foot = GroundContactNode {
            position: Vector3 {
                x: 0.0,
                y: 100.0,
                z: 0.0,
            },
            child_sphere_radius: 40.0,
        };
        // Half the radius, not the whole one and not half a diameter.
        assert_eq!(foot.sole(), 80.0);
        assert!(foot.planted(80.0), "equality plants");
        assert!(foot.planted(81.0));
        assert!(!foot.planted(79.9));
    }

    /// **The two feet are asked about different ground**, which is the whole
    /// reason the pass exists: a single query at the actor origin cannot tell a
    /// Mech that one foot is on a slope and the other is in the air.
    #[test]
    fn each_foot_is_asked_about_the_ground_beneath_itself() {
        let at = |x: f32, y: f32| {
            Some(GroundContactNode {
                position: Vector3 { x, y, z: 0.0 },
                child_sphere_radius: 0.0,
            })
        };
        // A grade: the ground falls away as x grows.
        let slope = |at: Vector3| -100.0 * at.x;

        // Left foot over high ground and planted; right foot out over the drop.
        assert!(classic_any_ground_node_down(
            [at(-1.0, 100.0), at(1.0, 100.0)],
            slope
        ));
        // Both feet out over the drop, and neither reaches.
        assert!(!classic_any_ground_node_down(
            [at(1.0, 100.0), at(2.0, 100.0)],
            slope
        ));
        // **The error the pass exists to avoid**, stated as a comparison rather
        // than implied: that same second pair, asked once at the actor origin
        // where the ground is `0`, straddles it — one foot's own ground is
        // -100 and the other's is -200, and neither is the origin's answer.
        let origin = slope(Vector3::default());
        assert_eq!(origin, 0.0);
        assert_eq!(
            slope(Vector3 {
                x: 1.0,
                y: 0.0,
                z: 0.0
            }),
            -100.0
        );
        assert_eq!(
            slope(Vector3 {
                x: 2.0,
                y: 0.0,
                z: 0.0
            }),
            -200.0
        );
    }

    /// A foot the model did not resolve is skipped, not counted, and asks the
    /// ground nothing.
    #[test]
    fn an_unresolved_foot_is_skipped_rather_than_planted() {
        let mut asked = 0;
        let ground = |_: Vector3| {
            asked += 1;
            f32::MAX
        };
        assert!(!classic_any_ground_node_down([None, None], ground));
        assert_eq!(asked, 0, "no node, no query");

        let foot = GroundContactNode {
            position: Vector3::default(),
            child_sphere_radius: 0.0,
        };
        assert!(classic_any_ground_node_down([None, Some(foot)], |_| 0.0));
    }

    /// **Six to eight seconds from spawn to running**, and the draw is taken
    /// exactly once.
    ///
    /// The bounds matter more than the shape: `0x43E` alone is 1,086 ticks and
    /// the draw adds up to 361, which at 181 ticks a second is the window the
    /// collision gate and the jump guard both sit behind.
    #[test]
    fn an_actor_takes_six_to_eight_seconds_to_start_up() {
        for jitter in [0, STARTUP_JITTER_TICKS - 1] {
            let mut draws = 0;
            let mut power = PowerState::at_spawn();
            assert_eq!(power.state, power::OFF);

            power.step(0, || {
                draws += 1;
                jitter
            });
            assert_eq!(power.state, power::STARTING, "the OFF arm runs at once");
            assert_eq!(power.timer_tick, jitter + STARTUP_TICKS);

            // On the timer is not past it: the comparison is strict.
            power.step(power.timer_tick, || unreachable!("only the OFF arm draws"));
            assert_eq!(power.state, power::STARTING);

            power.step(power.timer_tick + 1, || unreachable!());
            assert_eq!(power.state, power::RUNNING);
            assert_eq!(draws, 1, "the generator is called in the OFF arm and once");

            let seconds = (power.timer_tick + 1) as f32 / HEADING_TICKS_PER_SECOND;
            assert!((6.0..=8.0).contains(&seconds), "{seconds} seconds");
        }
    }

    /// The states this function must leave alone. Shutdown, destruction and the
    /// two untraced values are written by paths it is not part of, so stepping
    /// one of them must not quietly restart an actor.
    #[test]
    fn the_start_up_arms_touch_no_other_state() {
        for state in [power::RUNNING, power::SHUTDOWN, power::DESTROYED, 5, 7] {
            let mut power = PowerState {
                state,
                timer_tick: 0,
            };
            power.step(1_000_000, || unreachable!("no other arm draws"));
            assert_eq!(power.state, state);
        }
    }

    /// A `MechState` with no mission around it is a harness's Mech, and a
    /// harness wants one that works.
    #[test]
    fn the_default_power_state_is_running_and_the_spawn_state_is_not() {
        assert!(PowerState::default().running());
        assert!(!PowerState::at_spawn().running());
    }

    #[test]
    fn the_left_jet_pushes_toward_plus_x_when_facing_plus_z() {
        let facing_plus_z = ForwardBasis { x: 0.0, z: 1.0 };
        let thrust = |controls| {
            classic_jump_jet_acceleration(
                Vector3::default(),
                400.0,
                0.1,
                ClassicGravity::MULTIPLIER_ONE,
                CLIMB_CORRECTION_DIVISOR,
                facing_plus_z,
                0.0,
                controls,
            )
        };

        let left = thrust(JumpJetControls {
            left: true,
            ..JumpJetControls::default()
        });
        assert_close(left.x, 0.1);
        assert_eq!(left.z, 0.0);

        let right = thrust(JumpJetControls {
            right: true,
            ..JumpJetControls::default()
        });
        assert_close(right.x, -0.1);
        assert_eq!(right.z, 0.0);

        let forward = thrust(JumpJetControls {
            forward: true,
            ..JumpJetControls::default()
        });
        assert_eq!(forward.x, 0.0);
        assert_close(forward.z, 0.1);

        let backward = thrust(JumpJetControls {
            backward: true,
            ..JumpJetControls::default()
        });
        assert_eq!(backward.x, 0.0);
        assert_close(backward.z, -0.1);
    }

    #[test]
    fn legs_pan_suppresses_directional_jump_controls() {
        let acceleration = classic_jump_jet_acceleration(
            Vector3::default(),
            400.0,
            0.1,
            ClassicGravity::MULTIPLIER_ONE,
            CLIMB_CORRECTION_DIVISOR,
            ForwardBasis { x: 1.0, z: 0.0 },
            1.0,
            JumpJetControls {
                forward: true,
                ..JumpJetControls::default()
            },
        );
        assert_eq!(acceleration.x, 0.0);
        assert_close(acceleration.y, 0.1 - CLASSIC_GRAVITY_MAGNITUDE);
        assert_eq!(acceleration.z, 0.0);
    }

    #[test]
    fn rising_directional_jump_thrust_reverts_to_gravity() {
        let acceleration = classic_jump_jet_acceleration(
            Vector3 {
                y: 1.0,
                ..Vector3::default()
            },
            400.0,
            0.1,
            ClassicGravity::MULTIPLIER_ONE,
            CLIMB_CORRECTION_DIVISOR,
            ForwardBasis { x: 1.0, z: 0.0 },
            0.0,
            JumpJetControls {
                forward: true,
                ..JumpJetControls::default()
            },
        );
        assert_close(acceleration.y, GRAVITY_PER_TICK);
    }

    /// The six multipliers the shipped archive authors, and the magnitudes the
    /// loader forms from them. Reproduced from
    /// `docs/formats/bwd-environment-records.md`.
    const AUTHORED_GRAVITY: [(i32, f32); 6] = [
        (19_660, 0.008_879_64),
        (45_875, 0.020_719_91),
        (52_428, 0.023_679_64),
        (65_536, 0.029_6),
        (72_089, 0.032_559_73),
        (78_643, 0.035_519_91),
    ];

    #[test]
    fn authored_gravity_reproduces_every_shipped_multiplier() {
        for (stored, expected) in AUTHORED_GRAVITY {
            let gravity = ClassicGravity::from_authored(stored);
            assert!(
                (gravity.magnitude() - expected).abs() < 1e-7,
                "stored {stored}: got {}, expected {expected}",
                gravity.magnitude()
            );
            assert_close(gravity.signed(), -expected);
        }
    }

    #[test]
    fn a_multiplier_of_one_reproduces_the_compiled_factor_exactly() {
        let authored = ClassicGravity::from_authored(65_536);
        assert_eq!(authored.magnitude(), CLASSIC_GRAVITY_MAGNITUDE);
        assert_eq!(authored, ClassicGravity::MULTIPLIER_ONE);
        assert_eq!(ClassicGravity::default(), ClassicGravity::MULTIPLIER_ONE);
    }

    /// Authored values are `floor(intended * 65536)`, so a reimplementation that
    /// recovers a decimal multiplier first and multiplies by that instead
    /// diverges. This pins the ordering the loader uses rather than merely the
    /// result.
    #[test]
    fn recovering_a_decimal_multiplier_first_diverges_from_the_loader() {
        let mut divergent = 0;
        for (stored, _) in AUTHORED_GRAVITY {
            let loader = ClassicGravity::from_authored(stored).magnitude();
            let rounded_multiplier =
                ((stored as f32) * AUTHORED_GRAVITY_SCALE * 10.0).round() / 10.0;
            let naive = rounded_multiplier * CLASSIC_GRAVITY_MAGNITUDE;
            if loader != naive {
                divergent += 1;
            }
        }
        assert!(
            divergent >= 4,
            "expected the truncated authoring to diverge from a rounded \
             multiplier on most values, diverged on {divergent}"
        );
    }

    #[test]
    fn jump_acceleration_uses_the_injected_gravity() {
        let low = classic_jump_jet_acceleration(
            Vector3::default(),
            400.0,
            0.1,
            ClassicGravity::from_authored(19_660),
            CLIMB_CORRECTION_DIVISOR,
            ForwardBasis { x: 1.0, z: 0.0 },
            1.0,
            JumpJetControls::default(),
        );
        let high = classic_jump_jet_acceleration(
            Vector3::default(),
            400.0,
            0.1,
            ClassicGravity::from_authored(78_643),
            CLIMB_CORRECTION_DIVISOR,
            ForwardBasis { x: 1.0, z: 0.0 },
            1.0,
            JumpJetControls::default(),
        );
        assert_close(low.y, 0.1 - 0.008_879_64);
        assert_close(high.y, 0.1 - 0.035_519_91);
        assert!(
            low.y > high.y,
            "a 0.3 map must lift harder than a 1.2 map: {} vs {}",
            low.y,
            high.y
        );
    }

    /// The rising-velocity correction is scaled by gravity too, so a directional
    /// jump on a light-gravity map must fall more slowly.
    #[test]
    fn the_rising_correction_scales_with_the_injected_gravity() {
        let rising = Vector3 {
            y: 1.0,
            ..Vector3::default()
        };
        let controls = JumpJetControls {
            forward: true,
            ..JumpJetControls::default()
        };
        let low = classic_jump_jet_acceleration(
            rising,
            400.0,
            0.1,
            ClassicGravity::from_authored(19_660),
            CLIMB_CORRECTION_DIVISOR,
            ForwardBasis { x: 1.0, z: 0.0 },
            0.0,
            controls,
        );
        let high = classic_jump_jet_acceleration(
            rising,
            400.0,
            0.1,
            ClassicGravity::from_authored(78_643),
            CLIMB_CORRECTION_DIVISOR,
            ForwardBasis { x: 1.0, z: 0.0 },
            0.0,
            controls,
        );
        assert_close(low.y, -0.008_879_64);
        assert_close(high.y, -0.035_519_91);
    }

    #[test]
    fn gravity_can_be_supplied_as_a_magnitude_for_an_overridden_map() {
        let overridden = ClassicGravity::from_magnitude(0.0123);
        assert_eq!(overridden.magnitude(), 0.0123);
        assert_eq!(overridden.signed(), -0.0123);
    }

    #[test]
    fn raw_actor_classes_two_and_eight_have_the_wide_yaw_envelope() {
        assert_eq!(classic_yaw_envelope(1), 90.0);
        assert_eq!(classic_yaw_envelope(2), 180.0);
        assert_eq!(classic_yaw_envelope(8), 180.0);
        assert_close(classic_ground_yaw_target(2, 512.0, 0.5), 45.0);
        assert_close(classic_jump_yaw_target(512.0), 90.0);
    }

    #[test]
    fn raw_actor_classes_select_literal_vertical_rules() {
        assert_eq!(classic_vertical_rule(1), ClassicVerticalRule::Integrated);
        assert_eq!(
            classic_vertical_rule(2),
            ClassicVerticalRule::ModelVerticalOffset
        );
        assert_eq!(
            classic_vertical_rule(8),
            ClassicVerticalRule::Class8Controlled
        );
        assert_eq!(
            apply_classic_vertical_rule(2, true, 900.0, 850.0, 125.0, 0.0, 4.0),
            ClassicVerticalStep {
                position_y: 125.0,
                pitch: 4.0,
            }
        );
        assert_eq!(
            apply_classic_vertical_rule(5, true, 900.0, 850.0, 125.0, 0.0, 4.0),
            ClassicVerticalStep {
                position_y: 850.0,
                pitch: 4.0,
            }
        );
        assert_eq!(
            apply_classic_vertical_rule(2, false, 900.0, 850.0, 125.0, 0.0, 4.0).position_y,
            850.0
        );
    }

    #[test]
    fn class_eight_vertical_control_clamps_displacement_and_slews_pitch() {
        let descending =
            classic_class8_vertical_step(1_000.0, 1_000.0, CLASS8_VERTICAL_THROTTLE_UNIT, 0.0);
        assert_eq!(descending.position_y, 700.0);
        assert_eq!(descending.pitch, 1.0);

        let level = classic_class8_vertical_step(100.0, 100.0, 0.0, 1.0);
        assert_eq!(level.position_y, 100.0);
        assert_eq!(level.pitch, 0.0);

        let exact_limit = classic_class8_vertical_step(300.0, 0.0, 0.0, -10.0);
        assert_eq!(exact_limit.position_y, 0.0);
        assert_eq!(exact_limit.pitch, -9.0);
    }

    #[test]
    fn class_four_copies_reverse_direction_into_movement_mode() {
        let reversed = classic_class4_state(4, 0.02, 0, 7, true);
        assert_eq!(reversed.throttle_band, 2);
        assert_eq!(reversed.reverse_state, 2);
        assert_eq!(reversed.movement_mode, 2);

        let other_class = classic_class4_state(5, 0.02, 0, 7, true);
        assert_eq!(other_class.reverse_state, 2);
        assert_eq!(other_class.movement_mode, 7);
    }

    #[test]
    fn class_four_state_preserves_strict_boundaries_and_hysteresis() {
        let inactive = classic_class4_state(4, CLASS4_ACTIVE_THROTTLE_THRESHOLD, 3, 6, true);
        assert_eq!(inactive.throttle_band, 0);
        assert_eq!(inactive.reverse_state, -1);
        assert_eq!(inactive.movement_mode, 6);

        let high = classic_class4_state(
            4,
            CLASS4_THROTTLE_NEUTRAL + CLASS4_HIGH_BAND_THRESHOLD,
            0,
            0,
            false,
        );
        assert_eq!(high.throttle_band, 3);
        assert_eq!(high.reverse_state, 1);

        let held_middle = classic_class4_state(
            4,
            CLASS4_THROTTLE_NEUTRAL + CLASS4_HIGH_BAND_THRESHOLD,
            2,
            0,
            false,
        );
        assert_eq!(held_middle.throttle_band, 2);
    }

    #[test]
    fn torso_presentation_halves_tilt_and_obeys_power_state() {
        assert_eq!(
            classic_torso_articulation(20.0, -30.0, true),
            TorsoArticulation {
                pitch: 10.0,
                yaw: -30.0,
                roll: 0.0,
            }
        );
        assert_eq!(classic_torso_articulation(20.0, -30.0, false).pitch, 0.0);
        assert_eq!(classic_model_angle(90 * 65_536), 90.0);
    }

    #[test]
    fn feet_to_torso_preserves_world_facing_torso_during_leg_rotation() {
        let step = classic_feet_to_torso_step(12.0, 10.0, 30.0, 30.0);
        assert_eq!(step.yaw_target, 55.0);
        assert_eq!(step.torso_pan_target, 28.0);
        assert_eq!(step.torso_pan_current, 28.0);
        assert!(!step.complete);

        let seam = classic_feet_to_torso_step(-179.0, 179.0, -20.0, -20.0);
        assert_eq!(seam.yaw_target, -55.0);
        assert_eq!(seam.torso_pan_current, -22.0);
    }

    #[test]
    fn feet_to_torso_completes_only_inside_the_strict_dead_band() {
        assert!(classic_feet_to_torso_step(0.0, 0.0, 3.99, 3.99).complete);
        assert!(!classic_feet_to_torso_step(0.0, 0.0, 4.0, 4.0).complete);
    }

    #[test]
    fn ramps_by_elapsed_ticks_and_clamps_overshoot() {
        let mut ramp = ClassicRamp {
            last_tick: 100,
            target: 10.0,
            current: 0.0,
            duration_ticks: 20.0,
        };
        assert_eq!(ramp.update(105), 2.5);
        assert_eq!(ramp.last_tick, 105);
        assert_eq!(ramp.update(125), 10.0);

        ramp.target = -10.0;
        ramp.duration_ticks = 10.0;
        assert_eq!(ramp.update(135), -10.0);
    }

    #[test]
    fn ramp_snaps_differences_below_the_legacy_epsilon() {
        let mut ramp = ClassicRamp {
            last_tick: 0,
            target: RAMP_SNAP_EPSILON / 2.0,
            current: 0.0,
            duration_ticks: 90.5,
        };
        assert_eq!(ramp.update(1), ramp.target);
    }

    #[test]
    fn integrates_constant_acceleration_in_legacy_order() {
        let mut motion = AxisMotion {
            position: 1.0,
            velocity: 2.0,
        };
        integrate_classic_axis(&mut motion, 3.0, 2);
        assert_eq!(motion.position, 11.0);
        assert_eq!(motion.velocity, 8.0);
    }

    #[test]
    fn the_drive_response_is_the_signed_speed_ramps_own_duration() {
        // 90.5 ticks -- movement `+0x30`, half a second at 181 -- and **not**
        // the 45-tick control-ramp figure this used to assert. The owner flew a
        // reverse and reported the transition carrying too little momentum;
        // reference run 0005 logged the field and it reads 90.5 for every metre
        // of the driving. See `SIGNED_SPEED_RAMP_TICKS`.
        let one_tick = classic_drive_acceleration(0.0, 0.0, 10.0, 1.0, 0.0, 1);
        assert_close(one_tick.0, 10.0 / 90.5);
        assert_eq!(one_tick.1, 0.0);

        // A frame longer than the duration floors it, so a long step lands on
        // the target rather than overshooting past it.
        let two_hundred = classic_drive_acceleration(0.0, 0.0, 10.0, 1.0, 0.0, 200);
        assert_close(two_hundred.0, 10.0 / 200.0);

        // The transition the owner flew, reproduced: from the captured +2.4544
        // toward the captured -2.8576, the original crossed zero in 58 ticks.
        let mut v = 2.454_41_f32;
        let mut ticks = 0;
        while v > 0.0 && ticks < 500 {
            v += classic_drive_acceleration(v, 0.0, -2.857_59, 1.0, 0.0, 1).0;
            ticks += 1;
        }
        assert!(
            (50..=66).contains(&ticks),
            "crossed zero in {ticks} ticks; the capture took 58"
        );
    }

    #[test]
    fn drive_response_preserves_the_strict_dead_zone_edges() {
        assert_eq!(
            classic_drive_acceleration(0.0, 0.0, HORIZONTAL_SPEED_DEAD_ZONE / 2.0, 1.0, 0.0, 1,),
            (0.0, 0.0)
        );
        assert!(
            classic_drive_acceleration(0.0, 0.0, HORIZONTAL_SPEED_DEAD_ZONE, 1.0, 0.0, 1,).0 > 0.0
        );
    }

    #[test]
    fn heading_uses_181_tick_seconds_and_signed_remainder() {
        assert_eq!(integrate_classic_heading(350.0, 20.0, 181), 10.0);
        assert_eq!(integrate_classic_heading(-350.0, -20.0, 181), -10.0);
    }

    #[test]
    fn landing_damage_uses_a_strict_velocity_threshold() {
        assert_eq!(classic_landing_damage(LANDING_DAMAGE_VELOCITY, true), None);
        assert_eq!(classic_landing_damage(-100.0, false), None);
        assert_close(
            classic_landing_damage(LANDING_DAMAGE_VELOCITY + LANDING_DAMAGE_RANGE, true).unwrap(),
            50.0,
        );
    }

    /// **A Mech that is not thrusting takes gravity and nothing else**, whichever
    /// way it is moving. The rising correction is proportional to
    /// `gravity - thrust`, so running the jump block with a zero thrust gives
    /// `+g * 3620 * v / divisor` — which at the climb ceiling exactly cancels
    /// gravity and above it exceeds it. A Mech that had just spent its charge
    /// would coast upward for ever.
    #[test]
    fn a_mech_with_its_jets_off_takes_gravity_and_nothing_else() {
        let gravity = ClassicGravity::MULTIPLIER_ONE;
        for velocity_y in [-5.0, -0.001, 0.0, 0.001, 5.0, 13.81, 100.0] {
            let acceleration = classic_jump_jet_acceleration(
                Vector3 {
                    x: 3.0,
                    y: velocity_y,
                    z: 4.0,
                },
                400.0,
                0.0,
                gravity,
                50_000.0,
                ForwardBasis { x: 1.0, z: 0.0 },
                0.0,
                JumpJetControls {
                    forward: true,
                    ..JumpJetControls::default()
                },
            );
            assert_eq!(
                acceleration,
                Vector3 {
                    x: 0.0,
                    y: -gravity.magnitude(),
                    z: 0.0,
                },
                "rising at {velocity_y} with the jets off"
            );
        }
    }

    /// **The climb ceiling is the map's, and only the map's.** The correction
    /// cancels the net thrust at `divisor / 3620` units a tick, which neither the
    /// chassis nor the gravity appears in — a heavier Mech takes longer to reach it
    /// and does not pass it, and a low-gravity world does not raise it.
    #[test]
    fn the_climb_ceiling_comes_from_the_map_and_not_the_chassis() {
        let climb = |divisor: f32, thrust: f32, gravity: ClassicGravity| {
            let mut velocity_y = 0.0f32;
            for _ in 0..20_000 {
                let acceleration = classic_jump_jet_acceleration(
                    Vector3 {
                        y: velocity_y,
                        ..Vector3::default()
                    },
                    400.0,
                    thrust,
                    gravity,
                    divisor,
                    ForwardBasis { x: 1.0, z: 0.0 },
                    0.0,
                    JumpJetControls::default(),
                );
                velocity_y += acceleration.y;
            }
            velocity_y
        };

        for divisor in [12_000.0, 50_000.0, CLIMB_CORRECTION_DIVISOR] {
            let expected = classic_terminal_climb(divisor);
            for thrust in [0.0947, 0.1184] {
                for gravity in [
                    ClassicGravity::from_authored(19_660),
                    ClassicGravity::MULTIPLIER_ONE,
                    ClassicGravity::from_authored(78_643),
                ] {
                    let reached = climb(divisor, thrust, gravity);
                    assert!(
                        (reached - expected).abs() < 0.01,
                        "divisor {divisor}, thrust {thrust}, gravity {} settled at \
                         {reached} where the ceiling is {expected}",
                        gravity.magnitude()
                    );
                }
            }
        }
    }

    /// The ceiling is the whole of what bounds a climb, so a map that halves the
    /// divisor halves it. `bet3scn1` authors 12,000 against `lut4scn1`'s 50,000,
    /// and fifty-seven of the sixty-eight maps author 50,000.
    #[test]
    fn the_terminal_climb_is_the_divisor_over_the_numerator() {
        assert!((classic_terminal_climb(50_000.0) - 13.812).abs() < 0.001);
        assert!((classic_terminal_climb(12_000.0) - 3.3149).abs() < 0.001);
        assert!(
            classic_terminal_climb(CLIMB_CORRECTION_DIVISOR)
                > classic_terminal_climb(50_000.0) * 1.9,
            "the compiled default should be about twice what most maps author"
        );
    }

    /// The idle boundary is inclusive, and it sits a hair above the dead zone.
    ///
    /// `test ah, 0x41` takes the equal flag as well as the less-than one, so a
    /// Mech travelling at exactly the threshold is idle. The band is `1/2048`
    /// wide against a `1/64` dead zone, so it is the smallest gap that keeps a
    /// Mech sitting on its throttle neutral out of the walk cycle.
    /// This project's `0..=1` throttle reaches the selector's bands where
    /// the original's throttle does: idle to `1/32`, slow below a quarter,
    /// walking to three quarters, running above. Fed unconverted, anything
    /// past three percent ran, which is how a Timber Wolf ran at every speed.
    #[test]
    fn this_projects_throttle_reaches_the_gait_bands_at_the_quarters() {
        let at = |throttle: f32| {
            let selection = classic_select_gait(classic_gait_throttle(throttle), Gait::Walk, false);
            (selection.gait, selection.rate)
        };
        assert_eq!(at(0.0), (Gait::Idle, GaitRate::Idle));
        assert_eq!(at(0.03), (Gait::Idle, GaitRate::Idle));
        assert_eq!(at(0.2), (Gait::Walk, GaitRate::Slow));
        assert_eq!(at(0.5), (Gait::Walk, GaitRate::Normal));
        assert_eq!(at(0.74), (Gait::Walk, GaitRate::Normal));
        assert_eq!(at(0.76), (Gait::Run, GaitRate::Fast));
        assert_eq!(at(1.0), (Gait::Run, GaitRate::Fast));
    }

    #[test]
    fn the_idle_threshold_is_inclusive_and_is_the_dead_zone_plus_a_hair() {
        assert_eq!(
            GAIT_IDLE_SPEED_THRESHOLD - GAIT_SPEED_OFFSET,
            1.0 / 2048.0,
            "the idle threshold should be the throttle neutral plus 1/2048"
        );

        let idle = classic_select_gait(GAIT_IDLE_SPEED_THRESHOLD, Gait::Walk, false);
        assert_eq!(idle.gait, Gait::Idle);
        assert_eq!(idle.rate, GaitRate::Idle);

        // One representable step above, and it is walking.
        let walking = classic_select_gait(
            f32::from_bits(GAIT_IDLE_SPEED_THRESHOLD.to_bits() + 1),
            Gait::Walk,
            false,
        );
        assert_eq!(walking.gait, Gait::Walk);
        assert_eq!(walking.rate, GaitRate::Slow);
    }

    /// The three bands, measured on the **excess** over the dead zone and both
    /// boundaries strict.
    #[test]
    fn the_speed_bands_are_strict_and_measured_on_the_excess() {
        let at = |excess: f32| classic_select_gait(GAIT_SPEED_OFFSET + excess, Gait::Walk, false);

        // Just inside the slow band, then exactly on its limit — which belongs
        // to the normal band, because the comparison is a strict `<`.
        assert_eq!(at(GAIT_SLOW_BAND_LIMIT * 0.5).rate, GaitRate::Slow);
        assert_eq!(at(GAIT_SLOW_BAND_LIMIT).rate, GaitRate::Normal);

        assert_eq!(at(GAIT_NORMAL_BAND_LIMIT * 0.5).rate, GaitRate::Normal);
        assert_eq!(at(GAIT_NORMAL_BAND_LIMIT).rate, GaitRate::Fast);

        // The normal band is twice the width of the slow one.
        assert_eq!(
            GAIT_NORMAL_BAND_LIMIT - GAIT_SLOW_BAND_LIMIT,
            GAIT_SLOW_BAND_LIMIT * 2.0
        );

        // Only the fast band asks for a run, and it always does.
        assert_eq!(at(GAIT_SLOW_BAND_LIMIT * 0.5).gait, Gait::Walk);
        assert_eq!(at(GAIT_NORMAL_BAND_LIMIT * 0.5).gait, Gait::Walk);
        assert_eq!(at(GAIT_NORMAL_BAND_LIMIT).gait, Gait::Run);
        assert_eq!(at(100.0).gait, Gait::Run);
    }

    /// **A reversing Mech cannot run**, and the clamp that stops it reads the
    /// *current* gait while writing the *rate*.
    ///
    /// This is the pair that shows the ordering. Given the same speed, an actor
    /// already reversing is capped at the normal tempo; one that has only just
    /// been commanded into reverse is not, because `+0x84` has not caught up.
    /// The transient is real behaviour and not an artefact of this kernel.
    #[test]
    fn the_reverse_clamp_caps_the_tempo_only_once_the_gait_has_caught_up() {
        let fast = GAIT_SPEED_OFFSET + GAIT_NORMAL_BAND_LIMIT;

        let settled = classic_select_gait(fast, Gait::Reverse, true);
        assert_eq!(settled.gait, Gait::Reverse);
        assert_eq!(
            settled.rate,
            GaitRate::Normal,
            "a reversing Mech cannot run"
        );

        let transient = classic_select_gait(fast, Gait::Run, true);
        assert_eq!(transient.gait, Gait::Reverse);
        assert_eq!(
            transient.rate,
            GaitRate::Fast,
            "the clamp reads the current gait, which has not reached Reverse yet"
        );

        // The clamp is on the rate alone: without the override the fast band
        // still asks for a run even while the current gait is Reverse.
        assert_eq!(
            classic_select_gait(fast, Gait::Reverse, false).gait,
            Gait::Run
        );
    }

    /// Reverse overrides the band's gait, and idle overrides reverse.
    ///
    /// The override is the last write in the routine, so it wins over whatever
    /// the speed chose — but the idle arm returns before reaching it, which is
    /// why the capture behind [`classic_reverse_command`] shows 38 seconds of
    /// held reverse from a standstill producing nothing.
    #[test]
    fn reverse_wins_over_the_bands_and_idle_wins_over_reverse() {
        let running = classic_select_gait(GAIT_SPEED_OFFSET + 1.0, Gait::Walk, true);
        assert_eq!(running.gait, Gait::Reverse);

        let standing = classic_select_gait(0.0, Gait::Walk, true);
        assert_eq!(standing.gait, Gait::Idle);
        assert_eq!(standing.rate, GaitRate::Idle);
    }

    /// The gait values span exactly `-1 ..= 2`, which is what makes the
    /// gait-change sound table `4x4`.
    ///
    /// The table at `0x10090618` is indexed `(current + 1) * 0x10 +
    /// (requested + 1) * 4`. Sixteen distinct offsets, none of them negative and
    /// none past the table, is a structural check on the enumeration that owes
    /// nothing to the selector.
    #[test]
    fn the_four_gaits_index_the_sound_table_exactly() {
        const GAITS: [Gait; 4] = [Gait::Idle, Gait::Walk, Gait::Run, Gait::Reverse];

        let mut offsets = Vec::new();
        for current in GAITS {
            for requested in GAITS {
                let offset = (current as i32 + 1) * 0x10 + (requested as i32 + 1) * 4;
                assert!(
                    (0..0x40).contains(&offset),
                    "{offset} is outside the 4x4 table"
                );
                offsets.push(offset);
            }
        }
        offsets.sort_unstable();
        offsets.dedup();
        assert_eq!(offsets.len(), 16, "the sixteen cells should be distinct");
    }

    /// The keyframe period is integer shifts, and the fast mode is **not**
    /// `p * 3/4`.
    ///
    /// Jenner authors 42 and Mad Dog 55. The fraction truncates to 31 and 41;
    /// the original produces 32 and 42. Reproducing the fraction would drift the
    /// cycle a whole keyframe every thirty-two.
    #[test]
    fn the_fast_keyframe_period_is_a_shift_and_not_three_quarters() {
        for (period, slow, normal, fast) in [(42, 63, 42, 32), (55, 82, 55, 42)] {
            assert_eq!(classic_keyframe_period(GaitRate::Slow, period), slow);
            assert_eq!(classic_keyframe_period(GaitRate::Normal, period), normal);
            assert_eq!(classic_keyframe_period(GaitRate::Fast, period), fast);
        }

        assert_ne!(
            classic_keyframe_period(GaitRate::Fast, 42),
            42 * 3 / 4,
            "the shift form and the fraction must not be conflated"
        );

        // The idle tempo falls through the default arm, unchanged.
        assert_eq!(classic_keyframe_period(GaitRate::Idle, 42), 42);

        // They agree only on multiples of four.
        assert_eq!(classic_keyframe_period(GaitRate::Fast, 40), 40 * 3 / 4);
    }
}
