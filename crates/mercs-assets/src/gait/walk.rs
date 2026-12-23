//! **The planted walk**: the clock, the step planner, the body and the leg
//! solve, one actor's state advanced a presented frame at a time
//! (`docs/PLAN_MECH_IK.md`, M1). Presentation only: nothing here is read by
//! the simulation, and Classic never calls it.
//!
//! # A frame
//!
//! 1. **The clock** (Phaethon's `strideHz`, `gaitBlend`, `blendedDuty`): the
//!    phase advances by the distance travelled over the stride the seed's
//!    own loop measures ([`super::cycle`]), floored at a creep cadence (half
//!    the original's walk tempo) while the Mech moves or a foot is still
//!    away from home, and frozen once every foot has settled. Walk and run
//!    mix near the selector's threshold; turning in place drives the cadence
//!    through a turning radius of half a stride (Phaethon's
//!    `TURN_STEP_RADIUS` against its stride).
//! 2. **The seed**: the walk, run and reverse loops at that phase, mixed,
//!    and faded toward the authored stance as the Mech slows. The hips'
//!    own tracks are left out: the body is this module's.
//! 3. **The planner**: each foot's foothold locks in the world at
//!    touch-down and holds through the stance, its height re-read from the
//!    ground every frame; a swing runs from where the foot lifted to the
//!    *moving* neutral (the foot's home, led half a stride's stance ahead)
//!    under a raised-cosine lift, over the ground beneath it.
//! 4. **The body**: the pelvis stands over the lower of the feet's grounds,
//!    never under the centre; the original's mean carriage is kept and its
//!    bob kept in part, as a smooth dip after each footfall; the hips yaw
//!    and roll on the step under a torso that takes most of it back, and
//!    the body pitches with the dip; the slope leans it, a tap past a
//!    ledge read as level. A stance foot past the leg's reach lowers the
//!    body rather than hanging.
//! 5. **The solve** ([`super::solve`]) per leg in its bend plane, written
//!    back as a turn about the hinge for each segment, and the foot turned
//!    to the ground's slope through the stance, back to the seed's own angle
//!    at the swing's apex.
//!
//! Every easing is `1 - exp(-dt/τ)`, never a per-frame lerp.

use mercs_formats::bwd_scene::Matrix4;

use crate::chassis_animation::ChassisAnimation;
use crate::chassis_model::{ChassisModel, PartNode};
use crate::pose::{self, Channel, Pose};

use super::cycle::{self, LoopTiming};
use super::seed::{self, SeedLoop, Segment};
use super::solve::{self, P2};
use super::{KneeSide, LegRig, RigUnread, posed, read_knee_side, read_legs};

/// **The review's levers**, each with the default M1 ships: what shapes the
/// cadence and stride, the body, the feet, and the turns, slopes and stops.
/// The defaults are the numbers the walk was built and measured with
/// (`corpus_planted_walk`); the Mech IK lab (`tools/ik-lab`) tunes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    // Cadence and stride.
    /// The stride over the one the seed measures: below one steps quicker
    /// and shorter.
    pub stride: f32,
    /// How long the walk-run mix takes to follow the selector, seconds (the
    /// time constant of its easing).
    pub ease_run: f32,
    /// How long a change between forward and reverse takes to turn the
    /// loops over, seconds.
    pub ease_direction: f32,
    /// How quickly the clock's tempo follows the speed, seconds (zero: at
    /// once). Eased, a speed passing through zero cannot surge it.
    pub ease_tempo: f32,

    // The body.
    /// The share of the original's hip bob kept (answer 2 asked for a
    /// calmer bob; the lab review of 2026-10-31 set 0.8 on the Catapult).
    pub bob: f32,
    /// The share of the ground's slope the body leans by, going up it.
    pub lean: f32,
    /// The share of the slope the body leans by going down it: below
    /// `lean`, the body stays nearer level than the ground (a walker does
    /// not tip down a hill with it); negative, it leans back. The run's
    /// forward lean fades as the descent steepens.
    pub lean_down: f32,
    /// Going down, how much shorter the stride is: over `1 + this` at a 45
    /// degree descent (by the slope's tangent). The short, braking step:
    /// both ends of the stance come in toward the hips, so the front foot
    /// does not reach past its leg for a landing far below. (Moving the
    /// footholds back instead moved the stance's end back as far, out of a
    /// long-striding leg's reach: the Kodiak's feet dragged 106 down the
    /// hill.)
    pub descent_shift: f32,
    /// Going down, how far the body crouches, a share of the leg at a 45
    /// degree descent (by the slope's tangent).
    pub descent_crouch: f32,
    /// Going down, the share of the swing's lift taken off while the foot is
    /// still behind and uphill of the body, back to all of it at the
    /// landing, at a 45 degree descent (by the slope's tangent): lifted
    /// fully there, the rear leg folded tight.
    pub descent_lift: f32,
    /// How quickly the body's height follows its target, seconds.
    pub ease_height: f32,
    /// How quickly the body's lean follows the slope, seconds.
    pub ease_lean: f32,
    /// The pelvis stands over the lower foot's ground and this share of the
    /// way toward the higher's.
    pub toward_higher: f32,
    /// The most the body drops or rises for its feet, a share of the leg.
    pub height_reach: f32,
    /// The hips' yaw on the step, degrees either way: the swing leg's hip
    /// leads, most at its touch-down, once a stride.
    pub hip_yaw: f32,
    /// The hips' roll on the step, degrees either way: the body dips over
    /// the stance leg, most at its mid-stance, once a stride.
    pub hip_roll: f32,
    /// The body's pitch on the step, degrees either way: the nose dips at
    /// the bob's low and rises at its high, twice a stride.
    pub step_pitch: f32,
    /// The share of the step's yaw and roll the upper body (the torso's
    /// parts) takes back, so the hips work under it.
    pub stabilize: f32,
    /// The share of `bob` kept at a full run, where the run's arc takes
    /// over (Phaethon's run keeps 0.3 of its footfall bob; the owner set
    /// 0.7 on 2026-11-01).
    pub run_bob: f32,
    /// The run's arc: how far the body rises while both feet are off the
    /// ground, a share of the leg ...
    pub run_rise: f32,
    /// ... and how far it drops at each mid-stance. Both come in with the
    /// square of the run share, so a jog stays level.
    pub run_compress: f32,
    /// How far the body leans forward at a full run, degrees (Phaethon's
    /// Longbow 9), coming in with the square of the run share.
    pub run_lean: f32,
    /// **How fast the body goes for the whole of `run_lean`**, units a second:
    /// slower, it leans as much less as it is slower (0: the whole at any
    /// speed, as before 2026-11-22). The owner on the Atlas: "The tilt-forward
    /// ... might be a bit too much of an incline, we may want to reduce that
    /// angle for the slower moving mechs". By the run share alone every Mech
    /// at a full run leant about 11 degrees, the Atlas at 1,118 a second as the
    /// Commando at 2,209; at 2,200 the Commando keeps its lean and the Atlas
    /// takes half.
    pub run_lean_speed: f32,
    /// **How far the body is carried under the walk's own height**, a share
    /// of the leg, walking and running alike (zero standing): lower, a leg
    /// reaches a longer step still bent. For a remade Mech whose own hips the
    /// original's walk carries too high for a stride of its size
    /// (2026-12-23: the Summoner, the Assassin and the Javelin took "lots of
    /// short small footsteps", 0.6 s a stride, to keep their legs from
    /// straightening). Zero for every other.
    pub crouch: f32,
    /// **Above zero, the hips are fastened to the torso**: drawn as one piece
    /// with it, whatever turns either (the torso's twist and tilt, the step's
    /// sway, the turn toward the way the body goes, [`Self::drift_hips`]),
    /// each leg turning in its own hip joint instead. For a Mech whose arms
    /// hang outside its legs on the hips' axle (the owner of the Nova,
    /// 2026-12-23: "the hip pivot needs to be locked to the torso for this
    /// mech and instead the thighs of the legs need to be able to pivot on
    /// their ball joints"). Given the torso's twist alone, the hips still
    /// swung with the legs in a turn at speed, "clipping out of the body and
    /// exposing the connecting points of the arms". Zero for every other.
    pub hips_lock: f32,

    // The feet.
    /// The least stance share at a creep, where the seed's own duty is
    /// mixed in as the Mech gets under way (a creeping walker keeps a foot
    /// down longer).
    pub duty_floor: f32,
    /// The share of the original's swing lift kept (each loop's foot over
    /// the stance foot at the swing's top).
    pub lift: f32,
    /// The least swing lift, a share of the leg.
    pub lift_floor: f32,
    /// The most stance share at a full run, mixed in with the run share:
    /// below a half, both feet are off the ground for part of each
    /// stride. The seed's own where it is lower.
    pub run_duty: f32,
    /// The swing's lift at a full run, times the walk's (Phaethon's run
    /// lifts 1.4 times its walk), coming in with the square of the run share.
    pub run_lift: f32,
    /// How far a run's swing holds its lift (see `swing_lift`): zero the
    /// raised cosine, one a plateau.
    pub run_lift_hold: f32,
    /// The stride at a full run, times the walk's, mixed in with the run
    /// share: above one a run steps longer and less often.
    pub run_stride: f32,
    /// Above the run the lab was tuned at (the original's walk tempo's
    /// speed times 1.6), the stride lengthens by the speed's ratio to it
    /// raised to this, and the cadence takes the rest: zero, the cadence
    /// alone (the Commando's 1,800 a second, its stock top speed, three
    /// times that run, stepped three times as often); one holds the
    /// cadence at that run's. A half since the lab review of 2026-11-01
    /// (the Commando at 1,800: 4.5 steps a second to 2.3), with
    /// `stretch_duty` and `run_carry`.
    pub stretch: f32,
    /// How much of the longer sweep past the hip a stretched stride gives
    /// back by a shorter stance (one: the legs sweep as far as at the run
    /// the lab was tuned at, and the run spends longer off the ground; zero
    /// keeps the stance's share, and the legs reach further). One.
    pub stretch_duty: f32,
    /// How far a run's swing is kept within reach: one lets the place it
    /// swings from recede behind the hip only as far as the leg reaches,
    /// and carries it on with the body from there; zero leaves it where
    /// the foot lifted, so over a long swing the body ran on and left the
    /// foot behind the hip, out of reach. Mixed in with the run, taken up
    /// over the swing's first tenth. One.
    pub run_carry: f32,
    /// The share of the swing's lift kept at a creep, rising to all of it at
    /// a walk.
    pub creep_lift: f32,
    /// How far the two legs are evened: one gives both the mean of their
    /// stance middles and lands the second foot half a loop after the
    /// first; zero keeps the original's loops as they are, lopsided.
    pub symmetry: f32,
    /// The most a leg swings out sideways at its hip, radians, to reach a
    /// foothold off its bend plane that the hip's yaw cannot bring back
    /// (one under the hip as the body turns over it). Zero keeps the leg
    /// in its plane, the foot dragged across.
    pub abduct_limit: f32,
    /// How much of the heading a foot came down with it keeps through the
    /// stance, against its leg's: one holds it, so a turning Mech's foot
    /// stays as it was planted and the leg turns above it; zero lays it
    /// along the leg, turning on the spot. The swing turns it to its leg's.
    pub foot_hold: f32,
    /// The share of the seed's tip of the foot kept through the swing (its
    /// toe-down swing; zero keeps the foot laid as it lands). Never so far
    /// that a tip of the sole goes below the ground: there the tip is
    /// scaled back to the room under the foot.
    pub swing_tilt: f32,
    /// How far ahead of its home a foot's moving neutral is led, a share of
    /// a stride's stance (half: the stance straddles the hip).
    pub lead: f32,

    // Going backwards. The walk's stride and lead were tuned going forward
    // and taken into the reverse as they were (the owner, 2026-12-23: "The
    // summoner bobs up and down strangely when reversing"): its reverse loop
    // stands behind the hip already, so led by 0.9 of a stance the Summoner's
    // foot went from 91 to 371 behind the hip on a leg of 422, and the body
    // sank 281 every stride to reach it. Each is 1 for a Mech that names
    // none, its reverse as it was.
    /// The stride in reverse, times the walk's.
    pub reverse_stride: f32,
    /// The lead in reverse, times [`Self::lead`]: with
    /// [`Self::reverse_centre`] at 0, the one that makes it a half has the
    /// stance straddle the foot's home.
    pub reverse_lead: f32,
    /// The share of the reverse loop's own stance middle kept, which stands
    /// behind the foot's home.
    pub reverse_centre: f32,
    /// The most stance share in reverse: below a half, both feet are off the
    /// ground for part of each stride, a backward trot.
    pub reverse_duty: f32,
    /// The share of [`Self::bob`] kept in reverse.
    pub reverse_bob: f32,
    /// **How far a change between forward and reverse is stepped through**
    /// (the owner, 2026-12-23, of rapid switches at full speed: "the legs seem
    /// to sometimes get a bit confused and hop around a bit unnaturally and the
    /// torso sometimes dips for a moment as it recovers"). While the throttle
    /// asks for the other way, and until the walk has turned over: a swinging
    /// foot is kept within its leg's reach and to a swing's own pace, one foot
    /// stays down at low speed, and the body sinks no further than
    /// [`TURNABOUT_DROP`] for a foot left behind, which steps instead. Zero
    /// turns about as before; a walk that keeps its way is the same to the bit.
    pub turnabout: f32,

    // Turning, slopes and stops.
    /// The radius a turn in place steps through, a share of the walk's
    /// stride (Phaethon's `TURN_STEP_RADIUS` against its stride).
    pub turn_radius: f32,
    /// The most a hip turns its leg about the vertical, radians. Zero since
    /// the lab review of 2026-11-01 (it was 0.9): the held foot and the
    /// swing out (`foot_hold`, `abduct_limit`) keep a turning Mech's feet,
    /// and the yaw, ill-posed with the foot under the hip, slid them.
    pub hip_yaw_limit: f32,
    /// How far a swing is carried round with the body's turn: the place it
    /// swings from recedes straight behind the body, as in a straight run,
    /// rather than staying where the foot lifted while the body turns away
    /// over it (the Timber Wolf's outer foot, running at the simulation's
    /// 90 degrees a second, was swept across behind the body to 43 past its
    /// middle). Taken up over the swing's first quarter, so the lift-off
    /// does not kick. One since the lab review of 2026-11-01, with
    /// `turn_lead`.
    pub turn_carry: f32,
    /// How far each foot's lead follows its own speed round a turn: the
    /// outer foot, going round faster (the Timber Wolf's run at 90 degrees
    /// a second: 1,890 against the body's 1,500), lands further ahead and
    /// the inner nearer, so each stance straddles its hip. Led alike, the
    /// outer foot lifted 409 behind (a straight run's 234) and its leg was
    /// out of reach through a third of its swing.
    pub turn_lead: f32,
    /// How much a turn shortens the step: the stride over `1 + this` times
    /// the heading the body turns in a stride, radians, so a hard turn
    /// takes quicker, shorter steps (that run turned 73 degrees in one
    /// swing). None in place, where `turn_radius` steps the turn. This and
    /// the two after it are zero: `turn_carry` and `turn_lead` were all
    /// the turn needed (the lab review of 2026-11-01).
    pub turn_stride: f32,
    /// The hips and legs turned into a turn, seconds of the turn rate: they
    /// face where the body will that far ahead, the torso held on its
    /// heading.
    pub turn_hips: f32,
    /// The body's bank into a turn, a share of the lean a runner takes
    /// against its pull (the arctangent of the speed times the turn rate
    /// over gravity), the hips' and as much of it in the torso as the
    /// step's roll (`stabilize`).
    pub turn_bank: f32,
    /// How far the steps follow the body's motion across its heading
    /// ([`GaitInput::drift`]): one leads each foothold, carries each swing
    /// and paces the cadence by the way the body really goes, so a Mech
    /// sliding outward through a hard turn does not slide over its planted
    /// feet (900 units a second sideways, the Timber Wolf's). Zero: as if it
    /// went along its heading. One since the owner's flight of 2026-11-01
    /// (the turn the lab had fixed still sidestepped: the lab drove along
    /// the heading), with `drift_hips`.
    pub drift_step: f32,
    /// The share of the angle between the heading and the way the body goes
    /// that the hips and legs turn toward it, the torso held on its heading:
    /// the legs then step along the motion rather than across it. One.
    pub drift_hips: f32,
    /// How much a slope shortens the step: the stride over `1 + this *
    /// tan(slope)`.
    pub slope_step: f32,
    /// Where the body reads the slope from, a share of the leg either side.
    pub slope_reach: f32,

    // Ramps (round nine, ADR 0168): the owner's "lower themselves a bit
    // and take longer more steady strides". Each grows from nothing at
    // `ramp_from` to its full at `ramp_full`, by the slope's steepness
    // either way, eased as the stride's slope is; below `ramp_from` the
    // walk is as it was, to the bit.
    /// **The stride given back on a ramp**: the share of the way from the
    /// stride a slope shortens ([`Self::slope_step`], and going down
    /// [`Self::descent_shift`]) back to the flat walk's at the same speed,
    /// so the cadence (the speed over the stride) comes back with it. Zero:
    /// the short, quick steps of before (a 20 degree ramp walked at 1.6 to
    /// 1.9 times flat's cadence); one: flat's stride and cadence.
    pub ramp_stride: f32,
    /// **The stance moved uphill on a ramp**, a share of the way to the
    /// point on the slope nearest the hip (the hip's height times the
    /// slope's sine and cosine uphill of it), where the leg's reach meets
    /// the slope evenly ahead and behind: under the hip, a longer stride's
    /// downhill end ran out of reach (the Commando's planted foot straight
    /// behind and the body pumped 200 every step, 30 degrees up).
    pub ramp_shift: f32,
    /// **The body over the ground under it on a ramp**, walking: the share
    /// of the slope's own plane taken out of each foot's ground before the
    /// body stands over its feet, so on a plane it stands as high over the
    /// ground under it as on the level, and reads only what departs from
    /// the plane. Zero: over its feet as before, where a swinging foot
    /// reads its landing ahead, so the body stood lower going down and
    /// higher going up.
    pub ramp_level: f32,
    /// **The body lowered on a ramp**, a share of the leg, walking (faded
    /// with the seed's swing as a stop fades it), going up or down.
    pub ramp_crouch: f32,
    /// The slope, degrees, at which the ramp's stride, shift and crouch
    /// begin ...
    pub ramp_from: f32,
    /// ... and at which they are full (a smoothstep between).
    pub ramp_full: f32,
    /// **The stance moved uphill going down**, a share of
    /// [`Self::ramp_shift`]'s. Going down, uphill is behind, where the walk's
    /// stance already sits (its loops' middle behind the hip): moved the
    /// whole way, the trailing foot lifted from high behind the hip and its
    /// leg swung up to 75 degrees from the vertical at its reach (the remade
    /// Commando at half throttle, 22 degrees down, against 46 on the level;
    /// its foot tipped with it), and the descent's clamped frames were
    /// those. Going up the whole shift stands.
    pub ramp_shift_down: f32,
    /// **The swing held clear of a ramp going down** (ADR 0181): going
    /// down, a swinging foot's lowest tip is held this share of how far the
    /// ramp rises under its sole's heel over the ground under its middle
    /// (the heel's reach back times the slope's tangent) clear of the
    /// ground, by the swing's lift: the foot raised by what it lacks, where
    /// its leg reaches that without clamping. Zero swings as on the level.
    pub ramp_lift_down: f32,
    /// **The swing's tip eased down a ramp** (ADR 0181): going down, the
    /// share of [`Self::swing_tilt`] a swinging foot gives up, so it swings
    /// nearer laid to the ground.
    pub ramp_tilt_down: f32,
    /// The deepest a foothold's ground may lie below the body's own (the
    /// surface the simulation stands it on), a share of the leg: deeper is
    /// a ledge, and the foothold is drawn in toward the body to the edge.
    /// Zero reads no ledge: a foot reached for the street a storey below a
    /// roof's edge and the body sank into the roof after it.
    pub ledge_step: f32,

    // Bumps and shoves.
    /// Seconds a shove (the speed fed changing faster than any drive does:
    /// a collision replaces the velocity) holds the walk as if the body had
    /// stopped: a swinging foot set down at once, the feet stepped home
    /// under the body as it is thrown, a turn stepped in place; held on
    /// while it pushes against what stopped it. Zero reads no shove: a run
    /// thrown back read as a reverse. A half since the lab review of
    /// 2026-11-01, with the three after it.
    pub shove_hold: f32,
    /// The body's recoil from a shove, degrees of pitch (and roll, across)
    /// away from the hit per 1,000 units a second of it.
    pub shove_pitch: f32,
    /// The recoil's dip, a share of the leg per 1,000 units a second.
    pub shove_dip: f32,
    /// Degrees the body leans into what it pushes against: through a
    /// shove's hold, the throttle asking for a speed the body goes under a
    /// quarter of.
    pub brace_lean: f32,

    // The jump jets.
    /// **The skate** (round four's item 1): the jump jets firing with a
    /// direction held push a grounded Mech along, the drive off and the
    /// throttle moving nothing, to two and a half times its top speed. The
    /// walk is held as a shove holds it and its legs stand braced: each
    /// planted foot dragged with the body and slid home under the hips,
    /// never lifted, its height and tilt still read from the ground under
    /// it; held after the jets stop until the body has slowed to what the
    /// throttle asks. This is the seconds a dragged foot takes to slide
    /// home (an easing's time constant). Zero reads no skate: the walk read
    /// the skate's speed as a run and stepped ever faster (the owner's
    /// report).
    pub skate: f32,
    /// Through a skate, the body crouched by this share of the leg.
    pub skate_crouch: f32,
    /// Through a skate, degrees the body leans back against the way it is
    /// pushed (the feet dragged behind it).
    pub skate_lean: f32,
    /// Through a skate, each foot set out from the body's middle by this
    /// share of its hip's distance out.
    pub skate_spread: f32,
    /// **The leap** (round four's item 2, M2 of the plan): a Mech off its
    /// ground (the simulation's `supported` false: a jump on the jets, a
    /// walk off a ledge, a glide) is drawn in the air, Phaethon's leap set:
    /// the walk held, the launch (a lift-off rising holds its planted feet
    /// where they pushed off, [`Tuning::leap_launch`]), the tuck (the feet
    /// drawn up and gathered under the body, one leading), the brace (the
    /// legs reaching for the ground as it nears), and the landing (each
    /// foot set down where it comes to the ground, the hips sunk by the
    /// impact, then the walk or a stop). This is the seconds the feet take
    /// to go into each pose (an easing's time constant). Zero reads no leap:
    /// the walk under a rising or falling body until the client lets it go
    /// more than 60 over the ground to the recovered cycle, and started
    /// afresh when it lands.
    pub leap: f32,
    /// A lift-off with the body rising holds each planted foot where it
    /// pushed off for this many seconds, its leg straightening as the body
    /// rises (the launch; none for a fall).
    pub leap_launch: f32,
    /// In the air, the feet drawn up toward the hips by this share of the
    /// leg (the tuck; the leading foot by half of it) ...
    pub leap_tuck: f32,
    /// ... the foot that would have come down next led forward and the
    /// other held back by this share of the leg.
    pub leap_lead: f32,
    /// Coming down, the legs reach for the ground once it is this many
    /// seconds away at the descent's speed (the brace), ...
    pub leap_brace: f32,
    /// ... each foot reaching this many units below where it stands (never
    /// into the ground, nor past its leg's reach): the simulation catches a
    /// jump's landing within 100 over its ground and stands it there in a
    /// tick, so a foot that has not reached the ground by then is set down
    /// that far in a frame.
    pub leap_reach: f32,
    /// On landing the hips sink by this share of the leg at a hard landing
    /// (2,000 u/s down), ...
    pub leap_sink: f32,
    /// ... by the descent's speed over that to this power (no slower than
    /// 600 u/s: a hop's sinks as a landing at 600), so a faster fall sinks
    /// further (1: a sink in step with the speed, as round four drew it;
    /// 2: by the energy the legs take up) ...
    pub leap_sink_power: f32,
    /// ... and by this share of the leg at the most ...
    pub leap_sink_most: f32,
    /// ... over this many seconds, down quickly and back slowly.
    pub leap_land: f32,
    /// Degrees each foot's toe points down in the air, levelled as the legs
    /// brace.
    pub leap_toe: f32,
    /// **The topple** (round four's item 3): a Mech walked off an edge (off
    /// its ground falling, neither launched by the jets nor held on them)
    /// tips toward the drop as its centre goes over, its legs tucked with
    /// it, and is righted as its legs brace for the landing: the
    /// simulation drops it and lands it upright (`mercs_sim::walk_off`, one
    /// support point under the centre; no knockdown). This is the most it
    /// tips, degrees, toward the way it went off. Zero reads no topple: the
    /// body held level in the air.
    pub topple: f32,
    /// The seconds the topple takes to tip (a critically damped spring's
    /// time constant), righted twice as fast. Zero reads no topple.
    pub topple_time: f32,
    /// **The carry off a wall** (the owner's look of round four): walked off
    /// a sheer face (a roof's edge), the simulation drops the Mech the tick
    /// its centre crosses the edge and keeps its walking speed, so a slow
    /// walk-off falls down the face with the body and the legs behind the
    /// centre drawn inside the building. Drawn, the Mech is carried out
    /// along the way it went off as far as its geometry under the roof's
    /// top (looked ahead by the descent over `topple_time`) reaches behind
    /// the face, eased at half `topple_time`, and let back over `leap_land`
    /// from the touchdown, the feet set down where they came down. This is
    /// the share of that clearance it is carried by. Zero reads no carry:
    /// the body drawn where the simulation has it.
    pub topple_carry: f32,
    /// How quickly the seed's swing fades in as the Mech starts and out as
    /// it stops, seconds.
    pub ease_motion: f32,
    /// Settling home steps at the original's walk tempo times this, ...
    pub settle_tempo: f32,
    /// ... and at least this many cycles a second.
    pub settle_hz: f32,
    /// A foot within this share of the walk's stride of its home is home:
    /// every foot home freezes the clock.
    pub home_tolerance: f32,
    /// A foot down further than this many strides from where it belongs (or
    /// half that with its leg out of reach) is stepped home at once.
    pub rush_strides: f32,
    /// How long that quick step takes, seconds.
    pub rush_seconds: f32,
    /// How far a **named sole** (a remade Mech's) is laid to the ground
    /// under it as an archive sole is, a share of the roll: pitched along
    /// the heading the foot holds and rolled to the ground's normal. `0`
    /// lays it as its leg lays it, as before 2026-11-02.
    pub named_lay: f32,
    /// Above `0`, a swinging **named sole**'s tips are each part's points
    /// that stand lowest as it is tipped and rolled, which the tip check
    /// keeps over the ground, as an archive sole's footprint corners are.
    /// `0` reads only each part's points furthest back and forward, as
    /// before 2026-11-02.
    pub named_tips: f32,
    /// How far a laid foot's leg reaches back by the move of its sole as
    /// the foot of a leg swung out is levelled sideways about its ankle, a
    /// share: the sole's middle, across from the ankle, rises or sinks by
    /// that offset times the swing's sine. `0` leaves it, as before
    /// 2026-11-03 (the Catapult's soles 6 under flat ground in a turn).
    pub level_shift: f32,
    /// Through a turn, the most a planted foot's reach lowers the body
    /// below its height, a share of the leg's length: past it the leg is
    /// left at its reach (clamped) and the foot steps. Faded in as the turn
    /// passes 20 to 40 degrees a second; walking straight the body is
    /// lowered as far as the reach needs (capped there too, the legs of the
    /// Mechs whose stride outreaches them hung off their soles). `0` lowers
    /// it as far as the reach needs in a turn too, as before 2026-11-03
    /// (the remade IS Jenner's body 295 down late in a stance, turning from
    /// standing).
    pub reach_drop: f32,
    /// How far the height a planted sole stands at ([`sole_ground`]) reads
    /// the ground across a laid sole as well as along it, a share: the
    /// ground under its footprint's corners, the slope and the roll between
    /// its sides taken out, so a hollow across the foot stands it on its
    /// sides. `0` reads along it
    /// only, as before 2026-11-03.
    pub sole_across: f32,
    /// Out of a skate ([`Tuning::skate`]), until each foot has stepped in
    /// its turn, how far from its hip a planted foot is let stand, a share
    /// of the leg's length: left further behind, it slides after the body
    /// along the ground (no faster than the body goes), as the skate drags
    /// it, and lifts at its stance's end. The walk is given the body's speed
    /// back after a skate over `RELEASE_EASE` from standing, while the body
    /// goes at a run from the first frame. `0` leaves the foot where it
    /// stands, as before 2026-11-04: the leg's reach lowered the body (the
    /// remade IS Jenner's 340 in a fifth of a second, its 514 leg at 2,190
    /// u/s) and its foot stood until the body left it a stance behind.
    pub skate_reach: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            stride: 1.0,
            ease_run: EASE_RUN,
            ease_direction: EASE_DIRECTION,
            ease_tempo: 0.0,
            bob: 0.8,
            lean: 0.35,
            lean_down: 0.0,
            descent_shift: 0.5,
            descent_crouch: 0.0,
            crouch: 0.0,
            hips_lock: 0.0,
            descent_lift: 0.6,
            ease_height: EASE_HEIGHT,
            ease_lean: EASE_LEAN,
            toward_higher: 0.35,
            height_reach: 0.6,
            hip_yaw: 8.0,
            hip_roll: 3.0,
            step_pitch: 1.5,
            stabilize: 0.8,
            run_bob: 0.7,
            run_rise: 0.14,
            run_compress: 0.04,
            run_lean: 9.0,
            run_lean_speed: 2200.0,
            duty_floor: 0.78,
            lift: 0.45,
            lift_floor: 0.05,
            run_duty: 0.3,
            run_lift: 1.4,
            run_lift_hold: 0.85,
            run_stride: 1.5,
            stretch: 0.5,
            stretch_duty: 1.0,
            run_carry: 1.0,
            symmetry: 1.0,
            foot_hold: 1.0,
            swing_tilt: 1.0,
            abduct_limit: 0.6,
            creep_lift: 0.4,
            lead: 0.5,
            reverse_stride: 1.0,
            reverse_lead: 1.0,
            reverse_centre: 1.0,
            reverse_duty: 1.0,
            reverse_bob: 1.0,
            turnabout: 1.0,
            turn_radius: 0.5,
            hip_yaw_limit: 0.0,
            turn_carry: 1.0,
            turn_lead: 1.0,
            turn_stride: 0.0,
            turn_hips: 0.0,
            turn_bank: 0.0,
            drift_step: 1.0,
            drift_hips: 1.0,
            slope_step: 1.5,
            ledge_step: 0.3,
            shove_hold: 0.5,
            shove_pitch: 3.0,
            shove_dip: 0.03,
            brace_lean: 6.0,
            skate: 0.3,
            skate_crouch: 0.06,
            skate_lean: 6.0,
            skate_spread: 0.25,
            leap: 0.12,
            leap_launch: 0.22,
            leap_tuck: 0.12,
            leap_lead: 0.1,
            leap_brace: 0.7,
            leap_reach: 100.0,
            leap_sink: 0.2,
            leap_sink_power: 1.5,
            leap_sink_most: 0.3,
            leap_land: 0.45,
            leap_toe: 20.0,
            topple: 20.0,
            topple_time: 0.2,
            topple_carry: 1.0,
            slope_reach: 0.5,
            ramp_stride: 1.0,
            ramp_shift: 1.0,
            ramp_level: 1.0,
            ramp_crouch: 0.06,
            ramp_from: 4.0,
            ramp_full: 14.0,
            ramp_shift_down: 0.5,
            ramp_lift_down: 0.0,
            ramp_tilt_down: 0.0,
            ease_motion: EASE_MOTION,
            settle_tempo: 3.0,
            settle_hz: 1.0,
            home_tolerance: 0.05,
            rush_strides: RUSH_STRIDES,
            rush_seconds: RUSH_SECONDS,
            named_lay: 1.0,
            named_tips: 1.0,
            level_shift: 1.0,
            reach_drop: 0.25,
            sole_across: 1.0,
            skate_reach: 0.9,
        }
    }
}

/// One loop and what it does.
#[derive(Debug, Clone)]
struct Loop {
    seed: SeedLoop,
    timing: LoopTiming,
}

/// The parts each piece of a leg carries.
#[derive(Debug, Clone)]
struct LegParts {
    /// Per joint, the parts that turn with that joint's segment and no
    /// lower joint's.
    segments: Vec<Vec<usize>>,
    /// The foot's parts, each with its pivot at rest and the foot part it
    /// hangs off (an index into this list), parents first.
    foot: Vec<FootPart>,
}

#[derive(Debug, Clone)]
struct FootPart {
    part: usize,
    pivot: [f32; 3],
    parent: Option<usize>,
}

/// Why a chassis cannot walk planted.
#[derive(Debug, Clone, PartialEq)]
pub enum GaitUnread {
    Legs(RigUnread),
    /// The cycle never settles into a walk loop.
    NoWalkLoop,
}

/// **A chassis's planted-walk rig**, built once per chassis.
#[derive(Debug, Clone)]
pub struct GaitRig {
    pub legs: [LegRig; 2],
    walk: Loop,
    run: Option<Loop>,
    reverse: Option<Loop>,
    /// Per track: whether it drives the hips (left out of the seed).
    hips_track: Vec<bool>,
    hips_part: Option<usize>,
    /// The hips' rest place: the mean of the two hip joints.
    pelvis: [f32; 3],
    parts: [LegParts; 2],
    /// The sole's middle at rest, at its lowest point's height, model space.
    sole: [[f32; 3]; 2],
    /// The shin's end from the sole's middle at rest, `(forward, up)`.
    foot_offset: [P2; 2],
    /// Half the sole's length, model units: the foot's slope taps.
    /// The sole's heel and toe along the forward from its middle (heel
    /// negative), model units: where the foot reads the ground.
    foot_span: [[f32; 2]; 2],
    /// An archive sole's sides across from its middle (its points' least and
    /// greatest `x` less the middle's), model units, where a planted foot
    /// reads the ground's roll and is laid to it ([`solve_leg`]'s `lay`);
    /// `[0, 0]` for a named sole, laid as its leg lays it.
    foot_width: [[f32; 2]; 2],
    /// A named sole's sides across from its middle, as `foot_width` reads
    /// an archive sole's, where [`Tuning::named_lay`] lays it; `[0, 0]`
    /// for an archive sole.
    named_width: [[f32; 2]; 2],
    /// A named sole's tips where [`Tuning::named_tips`] reads them: each
    /// part's points that stand lowest as it is tipped and rolled
    /// ([`resting_tips`]); empty for an archive sole.
    named_tips: [Vec<(usize, [f32; 3])>; 2],
    /// Each sole part's tips, rest points by part: its points furthest back
    /// and furthest forward, and, where the sole names no parts (an archive
    /// chassis), furthest to either side too, from every part's lowest
    /// vertices.
    sole_tips: [Vec<(usize, [f32; 3])>; 2],
    /// Each sole's footprint corners (its parts' [`archive_tips`], a named
    /// sole's too) from its middle at rest, `(across, along)`: where
    /// [`sole_ground`] reads the ground under a laid sole.
    ground_tips: [Vec<[f32; 2]>; 2],
    /// The nearest the end comes to the hip over the cycle, less a margin.
    least_reach: [f32; 2],
    /// Which way each knee bends, from the cycle (never a table).
    knee: [KneeSide; 2],
    /// **Each knee on the seed's side, frame by frame** ([`Self::set_knee_follows_seed`]),
    /// not `knee`'s one side for the cycle.
    knee_follows_seed: bool,
    /// **A first step from standing set to its feet** ([`Self::set_first_step_to_feet`]).
    first_step_to_feet: bool,
    /// Each knee's side of its hip-to-ankle line at rest, `+1` ahead or `-1`
    /// behind: the stance's side where the knee follows the seed.
    knee_rest: [f32; 2],
    /// Whether the torso twist turns the legs (the Cicada).
    body_root: bool,
    /// Per part, whether it is the upper body: the torso's parts, less the
    /// legs' and the hips'.
    upper: Vec<bool>,
    /// The torso's own part, which [`Tuning::hips_lock`] fastens the hips to.
    torso_part: Option<usize>,
    /// Per part, the leg it belongs to, if any.
    leg_of: Vec<Option<usize>>,
    /// The creep cadence, cycles a second: half the original's walk tempo.
    pub hz_floor: f32,
}

impl GaitRig {
    /// Build the rig from the chassis's node tree and its cycle.
    ///
    /// # Errors
    ///
    /// [`GaitUnread`] when the legs cannot be read or the cycle has no walk
    /// loop.
    pub fn new(model: &ChassisModel, animation: &ChassisAnimation) -> Result<Self, GaitUnread> {
        Self::with_soles(model, animation, None)
    }

    /// [`Self::new`], with **the soles a caller names**, each a rest point
    /// on a part (a remade Mech's own soles, ADR 0043, on the model
    /// [`super::pivoted`] moved to its hinges); a leg none of whose parts
    /// carries one keeps the archive's.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_soles(
        model: &ChassisModel,
        animation: &ChassisAnimation,
        soles: Option<&[(usize, [f32; 3])]>,
    ) -> Result<Self, GaitUnread> {
        Self::with_hinges(model, model, animation, soles)
    }

    /// [`Self::with_soles`] on `model` (the archive's moved to a remade
    /// Mech's hinges, [`super::pivoted`]), **its loops timed on `timed_on`**
    /// (the archive's own): the stride, duty, touch-downs, sweep, foot homes
    /// and hips each loop is measured for are the original's walk, whose
    /// ground speed the simulation keeps, while the legs the walk solves
    /// are the remade ones. Timed on the moved hinges, the original's knee
    /// angles turned about a hinge 62.6 behind its own swing the foot on a
    /// path the original never drew: the Panther's stride read 388 for
    /// 853 at a walk and 197 for 844 at a run, and it stepped three times as
    /// often as the original (the owner's flight, checklist 23: "lots of
    /// little tiny steps while running").
    ///
    /// # Errors
    ///
    /// As [`Self::new`], for either model.
    pub fn with_hinges(
        timed_on: &ChassisModel,
        model: &ChassisModel,
        animation: &ChassisAnimation,
        soles: Option<&[(usize, [f32; 3])]>,
    ) -> Result<Self, GaitUnread> {
        let legs = read_legs(model).map_err(GaitUnread::Legs)?;
        let timing_legs = read_legs(timed_on).map_err(GaitUnread::Legs)?;
        let read = |segment| {
            SeedLoop::read(animation, segment).map(|seed| Loop {
                timing: cycle::measure(timed_on, &timing_legs, animation, &seed),
                seed,
            })
        };
        let walk = read(Segment::Walk).ok_or(GaitUnread::NoWalkLoop)?;
        let run = read(Segment::Run);
        let reverse = read(Segment::Reverse);
        let hips_key = model.node_namespace_base + 1;
        let hips_track = animation
            .tracks
            .iter()
            .map(|track| model.node_key_for_binding(track.node_key) == hips_key)
            .collect();
        let hips_part = model
            .part_nodes
            .iter()
            .position(|node| node.node_key == hips_key);
        let pelvis = mid(legs[0].joints[0].rest, legs[1].joints[0].rest);
        let parts = [leg_parts(model, &legs[0]), leg_parts(model, &legs[1])];
        let mut sole = [[0.0; 3]; 2];
        let mut foot_offset = [[0.0; 2]; 2];
        let mut foot_span = [[0.0; 2]; 2];
        let mut foot_width = [[0.0; 2]; 2];
        let mut named_width = [[0.0; 2]; 2];
        let mut named_tips: [Vec<(usize, [f32; 3])>; 2] = [Vec::new(), Vec::new()];
        let mut sole_tips: [Vec<(usize, [f32; 3])>; 2] = [Vec::new(), Vec::new()];
        let mut ground_tips: [Vec<[f32; 2]>; 2] = [Vec::new(), Vec::new()];
        let mut least_reach = [0.0; 2];
        let mut cycle_poses = Vec::new();
        for l in [Some(&walk), run.as_ref(), reverse.as_ref()]
            .into_iter()
            .flatten()
        {
            for k in 0..16 {
                cycle_poses.push(cycle::pose_at(model, animation, &l.seed, k as f32 / 16.0));
            }
        }
        // The two knees of a chassis bend the same way (the census), so the
        // side is read from both together: one leg's reading alone can tip
        // on a knee that sits near straight for most of the cycle.
        let readings = [
            read_knee_side(&legs[0], &cycle_poses),
            read_knee_side(&legs[1], &cycle_poses),
        ];
        let most = readings[0].most + readings[1].most;
        let least = readings[0].least + readings[1].least;
        let side = if most >= -least {
            KneeSide::Forward
        } else {
            KneeSide::Reverse
        };
        let knee = [side, side];
        let rest_pose = Pose::rest(model);
        let knee_rest = [0, 1].map(|i| {
            if legs[i].knee_offset(&rest_pose) < 0.0 {
                -1.0
            } else {
                1.0
            }
        });
        for (i, leg) in legs.iter().enumerate() {
            let named_parts: Vec<(usize, [f32; 3])> = soles
                .unwrap_or(&[])
                .iter()
                .filter(|(part, _)| leg.below_knee.contains(part))
                .copied()
                .collect();
            let mut parts_named: Vec<usize> = named_parts.iter().map(|&(part, _)| part).collect();
            parts_named.sort_unstable();
            parts_named.dedup();
            for part in parts_named {
                let on = || named_parts.iter().filter(move |(p, _)| *p == part);
                let by_z =
                    |a: &&(usize, [f32; 3]), b: &&(usize, [f32; 3])| a.1[2].total_cmp(&b.1[2]);
                sole_tips[i].extend(on().min_by(by_z).copied());
                sole_tips[i].extend(on().max_by(by_z).copied());
            }
            // An archive sole names no parts: its tips are every part's
            // lowest vertices' extremes, across as well as along, each
            // carried by its own part. Read on the main foot part's middle
            // line alone, a splayed toe tipped or rolled under the ground
            // unseen (the Crab's toe corners, a metre out and 1.4 ahead:
            // 40% of its moving leg-frames more than 5 cm under, 2026-11-02).
            if named_parts.is_empty() {
                sole_tips[i] = archive_tips(&archive_sole(model, leg, 3.0));
            } else {
                named_tips[i] = resting_tips(&named_parts);
            }
            let named: Vec<[f32; 3]> = named_parts.iter().map(|&(_, point)| point).collect();
            let points = if named.is_empty() {
                leg.sole_points(model, 3.0)
            } else {
                named
            };
            // The middle across, at the lowest point's height: a remade
            // sole is a band of each foot part's lowest vertices, several
            // units deep, and planting its mean height buried the rest.
            let n = points.len().max(1) as f32;
            let mut s = points.iter().fold([0.0; 3], |a, p| {
                [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]
            });
            s[1] = points.iter().map(|p| p[1]).fold(s[1], f32::min);
            sole[i] = s;
            let corners = if named_parts.is_empty() {
                sole_tips[i].clone()
            } else {
                archive_tips(&named_parts)
            };
            ground_tips[i] = corners
                .iter()
                .map(|&(_, p)| [p[0] - s[0], p[2] - s[2]])
                .collect();
            let end = leg.rest_end();
            foot_offset[i] = [end[2] - s[2], end[1] - s[1]];
            let heel = points.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
            let toe = points.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
            let least = leg.chain_length() * 0.05;
            foot_span[i] = [(heel - s[2]).min(-least), (toe - s[2]).max(least)];
            let side = |p: &[f32; 3]| p[0] - s[0];
            let width = [
                points.iter().map(side).fold(0.0, f32::min),
                points.iter().map(side).fold(0.0, f32::max),
            ];
            if named_parts.is_empty() {
                foot_width[i] = width;
            } else {
                named_width[i] = width;
            }
            // The most folded reach over every loop.
            let mut least = f32::MAX;
            for pose in &cycle_poses {
                let p = leg.posed_points(pose);
                least = least.min(distance(p[0], p[p.len() - 1]));
            }
            least_reach[i] = (least * 0.75).min(leg.chain_length() * 0.5);
        }
        let body_root = model.torso_node() == Some(1);
        let mut leg_of = vec![None; model.part_nodes.len()];
        for (i, leg) in parts.iter().enumerate() {
            let feet = leg.foot.iter().map(|f| f.part);
            for p in leg.segments.iter().flatten().copied().chain(feet) {
                leg_of[p] = Some(i);
            }
        }
        let torso_part = model.torso_node().and_then(|node| {
            let of = |n: &PartNode| n.node_key - model.node_namespace_base == node;
            model.part_nodes.iter().position(of)
        });
        let mut upper = vec![false; model.part_nodes.len()];
        for p in model
            .torso_node()
            .map(|node| model.parts_moved_by_binding(node))
            .unwrap_or_default()
        {
            if Some(p) != hips_part && leg_of[p].is_none() {
                upper[p] = true;
            }
        }
        let hz_floor = 0.5 / walk.seed.seconds.max(0.1);
        Ok(Self {
            legs,
            walk,
            run,
            reverse,
            hips_track,
            hips_part,
            pelvis,
            parts,
            sole,
            foot_offset,
            foot_span,
            foot_width,
            named_width,
            named_tips,
            sole_tips,
            ground_tips,
            least_reach,
            knee,
            knee_follows_seed: false,
            first_step_to_feet: false,
            knee_rest,
            body_root,
            upper,
            torso_part,
            leg_of,
            hz_floor,
        })
    }

    /// **Each knee takes the side of the hip-to-ankle line the seed's own
    /// knee has at that moment**, where `on`, instead of one side for the
    /// cycle. A remade leg whose knee hinge moved far behind the original's
    /// (the Panther's, 62.6 onto its shins' cylinders) rests bent *back*,
    /// its knee 72 behind the line, and the original's walk played on it
    /// keeps the knee behind through the stance (10 of 16 phases) and ahead
    /// only in the swing; held to the cycle's one side (forward), the solve
    /// mirrored it, a 37-degree squat standing and through every stance
    /// (the owner, 2026-11-16: "Should the Panther be standing up straight
    /// while stationary"). The seed's side flips where its leg is nearly
    /// straight. The client sets it where the loops are timed on the
    /// archive's hinges (`mech_gait::timed_on_archive`).
    pub fn set_knee_follows_seed(&mut self, on: bool) {
        self.knee_follows_seed = on;
    }

    /// Whether each knee takes the seed's side ([`Self::set_knee_follows_seed`]).
    #[must_use]
    pub fn knee_follows_seed(&self) -> bool {
        self.knee_follows_seed
    }

    /// **How far a knee rests across its line from the cycle's side**: the
    /// most, over the legs, that a knee stands at rest past its hip-to-ankle
    /// line on the side its cycle does not take (along the walk, model
    /// units; 0 where every knee rests on its cycle's side). Following the
    /// seed is for a leg that rests bent the other way ([`KNEE_FOLLOWS_ACROSS`]):
    /// the Panther's knees 62.9 behind on a forward cycle. The Atlas's (10.7)
    /// and the Crab's (7.3) rest near straight, a hair behind, and following,
    /// each shook at rest (the owner: the Atlas's "can sometime shake back and
    /// forth rapidly", 2026-11-22; the Crab's "seem to jitter a bit at rest",
    /// 2026-12-02), the Crab's stop lifting a planted foot 14.
    #[must_use]
    pub fn knee_rests_across(&self) -> f32 {
        self.legs
            .iter()
            .zip(self.knee)
            .filter_map(|(leg, side)| {
                // The ankle, or where a leg has none (the Panther's) the
                // foot's own node, hanging off the knee.
                let ankle = leg.joints.get(2).or_else(|| leg.foot.first())?.rest;
                Some((
                    leg.joints.first()?.rest,
                    leg.joints.get(1)?.rest,
                    ankle,
                    side,
                ))
            })
            .map(|(hip, knee, ankle, side)| {
                let t = (knee[1] - hip[1]) / (ankle[1] - hip[1]);
                let ahead = knee[2] - (hip[2] + (ankle[2] - hip[2]) * t);
                match side {
                    KneeSide::Forward => (-ahead).max(0.0),
                    KneeSide::Reverse => ahead.max(0.0),
                }
            })
            .fold(0.0, f32::max)
    }

    /// **A first step from standing taken from where the feet stand**, where
    /// `on`. Standing, both feet are home, where a stance has its middle, but
    /// the clock went on from where it stopped: the Panther's left took a
    /// whole stance from home, trailed 367 behind for a steady 272, and the
    /// body sank 117 to reach it (the Jenner's 443 and 155). So setting off
    /// (from settled, something commanded) the clock is set to the feet, the
    /// left at its stance's middle and the right at its swing's; until a
    /// foot comes down it runs at the body's own pace, not the tempo's
    /// floor; a swing comes down no further ahead than its leg reaches from
    /// the hip as the body stands (`FIRST_STEP_REACH`); and the clock goes
    /// on by what that left short. With [`Self::set_knee_follows_seed`], the
    /// knees come forward without the body rising: its crouch, bob and arc
    /// held off while a knee stands on its rest side, a trailing leg passing
    /// straight as the body goes over it, a lifted one kicked out straight
    /// (`KNEE_KICK`) (the owner, 2026-11-16: "it starts with a bit of an odd
    /// hop and the right knee seemingly bending back for a moment").
    pub fn set_first_step_to_feet(&mut self, on: bool) {
        self.first_step_to_feet = on;
    }

    /// Whether a first step is set to the feet ([`Self::set_first_step_to_feet`]).
    #[must_use]
    pub fn first_step_to_feet(&self) -> bool {
        self.first_step_to_feet
    }

    /// The walk loop's stride, model units.
    #[must_use]
    pub fn walk_stride(&self) -> f32 {
        self.walk.timing.stride
    }

    /// Each loop's timing, walk first, for a review.
    #[must_use]
    pub fn timings(&self) -> Vec<&LoopTiming> {
        [Some(&self.walk), self.run.as_ref(), self.reverse.as_ref()]
            .into_iter()
            .flatten()
            .map(|l| &l.timing)
            .collect()
    }

    /// The sole's middle at rest, at its lowest point's height, model
    /// space: what the planner plants.
    #[must_use]
    pub fn sole(&self, leg: usize) -> [f32; 3] {
        self.sole[leg]
    }

    /// The shin's end from the sole's middle at rest, `(forward, up)`.
    #[must_use]
    pub fn foot_offset(&self, leg: usize) -> [f32; 2] {
        self.foot_offset[leg]
    }

    /// A sole's sides across from its middle and its tips where
    /// [`sole_ground`] reads the ground across it: a laid sole's (an archive sole's, a named one's
    /// under [`Tuning::named_lay`]), `[0, 0]` for one laid as its leg lays
    /// it or with [`Tuning::sole_across`] at `0`.
    fn ground_width(&self, leg: usize, tuning: &Tuning) -> ([f32; 2], &[[f32; 2]]) {
        let tips = &self.ground_tips[leg][..];
        if tuning.sole_across <= 0.0 {
            ([0.0; 2], &[])
        } else if tuning.named_lay > 0.0 && self.named_width[leg] != [0.0; 2] {
            (self.named_width[leg], tips)
        } else if self.foot_width[leg] != [0.0; 2] {
            (self.foot_width[leg], tips)
        } else {
            ([0.0; 2], &[])
        }
    }
}

/// **An archive sole by part**: every vertex below the knee within `band`
/// of the lowest (the points [`LegRig::sole_points`] reads), each with the
/// part that carries it.
fn archive_sole(model: &ChassisModel, leg: &LegRig, band: f32) -> Vec<(usize, [f32; 3])> {
    let vertices = |part: usize| {
        model.triangles[model.part_nodes[part].triangles.clone()]
            .iter()
            .flatten()
            .map(|vertex| [vertex.x, vertex.y, vertex.z])
    };
    let lowest = leg
        .below_knee
        .iter()
        .flat_map(|&part| vertices(part))
        .map(|v| v[1])
        .fold(f32::MAX, f32::min);
    leg.below_knee
        .iter()
        .flat_map(|&part| {
            vertices(part)
                .filter(move |v| v[1] <= lowest + band)
                .map(move |v| (part, v))
        })
        .collect()
}

/// **The tips of a sole by part**: the corners of each part's footprint
/// (the convex hull of its points seen from above). However the part tips
/// or rolls, its lowest sole point is one of them: its points furthest
/// along and across alone missed a toe's front corners, which a tipped and
/// rolled toe put under first (the Crab's, the Sentinel's, 2026-11-02).
fn archive_tips(sole: &[(usize, [f32; 3])]) -> Vec<(usize, [f32; 3])> {
    let mut parts: Vec<usize> = sole.iter().map(|&(part, _)| part).collect();
    parts.sort_unstable();
    parts.dedup();
    let mut tips: Vec<(usize, [f32; 3])> = Vec::new();
    for part in parts {
        let mut points: Vec<[f32; 3]> = sole
            .iter()
            .filter(|(p, _)| *p == part)
            .map(|&(_, point)| point)
            .collect();
        // By `x`, then `z`, the lowest first: one point at each place, its
        // lowest.
        points.sort_by(|a, b| {
            a[0].total_cmp(&b[0])
                .then(a[2].total_cmp(&b[2]))
                .then(a[1].total_cmp(&b[1]))
        });
        points.dedup_by(|a, b| a[0] == b[0] && a[2] == b[2]);
        tips.extend(footprint_hull(&points).into_iter().map(|p| (part, p)));
    }
    tips
}

/// The pitches and rolls, degrees, at which [`resting_tips`] reads each
/// part's lowest point: as far as a swing tips a toe and a slope or a turn
/// rolls a foot.
const RESTING_PITCHES: [f32; 7] = [-60.0, -40.0, -20.0, 0.0, 20.0, 40.0, 60.0];
const RESTING_ROLLS: [f32; 5] = [-40.0, -20.0, 0.0, 20.0, 40.0];

/// **The tips of a named sole by part**: each part's points that stand
/// lowest with the part pitched and rolled through [`RESTING_PITCHES`] and
/// [`RESTING_ROLLS`]. A remade sole is a band of its foot parts' lowest
/// vertices several units deep; its points furthest back and forward
/// alone missed its sides, and a footprint's corners may sit up a flared
/// side above the bottom edge that goes under first.
fn resting_tips(sole: &[(usize, [f32; 3])]) -> Vec<(usize, [f32; 3])> {
    let mut parts: Vec<usize> = sole.iter().map(|&(part, _)| part).collect();
    parts.sort_unstable();
    parts.dedup();
    let mut tips: Vec<(usize, [f32; 3])> = Vec::new();
    for part in parts {
        let start = tips.len();
        for pitch in RESTING_PITCHES {
            for roll in RESTING_ROLLS {
                let (sp, cp) = pitch.to_radians().sin_cos();
                let (sr, cr) = roll.to_radians().sin_cos();
                // The world's up in the part, so tipped and rolled.
                let up = [sr, cr * cp, cr * sp];
                let lowest = sole
                    .iter()
                    .filter(|(p, _)| *p == part)
                    .map(|&(_, point)| point)
                    .min_by(|a, b| dot3(*a, up).total_cmp(&dot3(*b, up)));
                if let Some(point) = lowest
                    && !tips[start..].iter().any(|&(_, t)| t == point)
                {
                    tips.push((part, point));
                }
            }
        }
    }
    tips
}

/// The convex hull of `points` in `(x, z)`, sorted by `x` then `z` and
/// none repeated (the monotone chain); fewer than three come back as they
/// are.
fn footprint_hull(points: &[[f32; 3]]) -> Vec<[f32; 3]> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let turn = |o: [f32; 3], a: [f32; 3], b: [f32; 3]| {
        (a[0] - o[0]) * (b[2] - o[2]) - (a[2] - o[2]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f32; 3]> = Vec::with_capacity(points.len() * 2);
    for pass in [true, false] {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &[f32; 3]>> = if pass {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for &p in ordered {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        // Each chain's last point is the next one's first.
        hull.pop();
    }
    hull
}

/// The parts each segment of `leg` carries, and its foot's.
fn leg_parts(model: &ChassisModel, leg: &LegRig) -> LegParts {
    let moved = |node: i32| model.parts_moved_by_binding(node);
    let mut foot: Vec<usize> = leg.foot.iter().flat_map(|j| moved(j.node)).collect();
    foot.sort_unstable();
    foot.dedup();
    // Each foot part's depth below the shin, so parents come first.
    let depth = |part: usize| {
        let mut key = model.part_nodes[part].node_key;
        let mut d = 0;
        while d < 16
            && !leg
                .foot
                .iter()
                .any(|j| model.part_nodes[j.part].node_key == key)
        {
            match model.node_parents.get(&key) {
                Some(&parent) if parent != key => key = parent,
                _ => break,
            }
            d += 1;
        }
        d
    };
    let mut ordered = foot.clone();
    ordered.sort_by_key(|&p| depth(p));
    let mut foot_parts: Vec<FootPart> = Vec::new();
    for &part in &ordered {
        let key = model.part_nodes[part].node_key;
        let pivot = model.node_origin(key).unwrap_or([0.0; 3]);
        let parent_key = model.node_parents.get(&key).copied();
        let parent = parent_key.and_then(|pk| {
            foot_parts
                .iter()
                .position(|f| model.part_nodes[f.part].node_key == pk)
        });
        foot_parts.push(FootPart {
            part,
            pivot,
            parent,
        });
    }
    let mut segments = Vec::new();
    for (k, joint) in leg.joints.iter().enumerate() {
        let below: Vec<usize> = match leg.joints.get(k + 1) {
            Some(next) => moved(next.node),
            None => foot.clone(),
        };
        segments.push(
            moved(joint.node)
                .into_iter()
                .filter(|part| !below.contains(part))
                .collect(),
        );
    }
    LegParts {
        segments,
        foot: foot_parts,
    }
}

/// What the client tells the gait each frame.
#[derive(Debug, Clone, Copy)]
pub struct GaitInput<'a> {
    /// Seconds since the last frame.
    pub dt: f32,
    /// Where the Mech's model origin stands in the world (the placement the
    /// draw applies), and its heading in degrees: a model point `p` sits at
    /// `position + Ry(heading) p`, `Ry` as `Matrix4::rotation_y`.
    pub position: [f32; 3],
    pub heading_degrees: f32,
    /// Speed along the heading, signed (negative in reverse), units a
    /// second.
    pub speed: f32,
    /// Speed across the heading, toward the model's +x, units a second.
    /// The simulation's velocity follows a turning heading through its
    /// speed ramp's half second, so a Mech turning hard goes off the way it
    /// faces: the Timber Wolf at full throttle and a full turn, 1,162 along
    /// its heading and 900 outward, 38 degrees off.
    pub drift: f32,
    /// Turning, degrees a second. Zero for an actor whose turn in place the
    /// gait does not step (the AI: the owner's answer 3).
    pub turn_rate: f32,
    /// How far toward the run the selector is, `0..=1`, mixed near its
    /// threshold.
    pub run_share: f32,
    /// The speed the throttle commands along the heading, units a second,
    /// negative in reverse ([`mercs_sim::mech::MechState::commanded_speed`]),
    /// which a collision's shove or a wall does not change: what tells a
    /// Mech pushing against what stopped it from one standing still. Not a
    /// number where unknown.
    pub commanded: f32,
    /// The jump jets firing ([`mercs_sim::mech::MechState::jets_firing`]):
    /// with a direction held on the ground they push the Mech along, the
    /// drive off (a skate, [`Tuning::skate`]).
    pub jets: bool,
    /// On its ground, as the simulation stands it
    /// ([`mercs_sim::mech::MechState::supported`]).
    pub supported: bool,
    /// The body's vertical speed, units a second, up positive: the
    /// simulation's, zero while it stands on its ground (a skate's, every
    /// tick) and rising from the first tick of a take-off.
    pub climb: f32,
    /// The torso's twist and tilt, as [`pose::torso_channels`] gives them:
    /// kept exactly, as the simulation's hit boxes and muzzles use them.
    pub torso: &'a [Channel],
}

/// One foot's planner state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct FootState {
    planted: bool,
    /// The locked foothold (the sole's middle), world; its height is
    /// re-read every frame.
    lock: [f32; 3],
    /// Where the swing began, world.
    swing_from: [f32; 3],
    /// Where it began in the model's frame (x, z) at the lift-off, and how
    /// far the body has gone across and along its forward since: the place
    /// a swing carried with the turn swings from ([`Tuning::turn_carry`]).
    lift_model: [f32; 2],
    travelled: [f32; 2],
    /// How far short of the steady lead a first step from standing was set
    /// down, model units (`FIRST_STEP_REACH`): the clock goes on by it as
    /// the foot lands.
    first_short: f32,
    /// Where the foot is meant to be this frame, world.
    target: [f32; 3],
    /// A quick step's progress, `0..1`, where the body left a stance foot
    /// more than [`Tuning::rush_strides`] behind ([`Gait::step`]).
    rush: Option<f32>,
    /// The swing's progress, `0..1`: it only goes on, and the foot lands
    /// when it is done.
    swing: f32,
    /// The leg's phase at the last frame.
    leg_phase: f32,
    /// The leg's phase has come round to its touch-down since the foot
    /// landed: it may lift at the stance's end.
    armed: bool,
    /// The angle gaps the solve blended across at the last frame, radians:
    /// the toe segment's first, then each foot part's (zero, the short way,
    /// before the first); and, at [`KNEE_SIDE`] and [`KNEE_WANTED`], the side
    /// the knee is held on where it follows the seed and the side it wants
    /// (zero before the first).
    branch: [f32; BRANCHES + 6],
    /// The foot's heading as drawn, world radians, and as its leg alone
    /// would lay it, from the last solve.
    yaw: Option<f32>,
    free: Option<f32>,
    /// The heading it came down with, held through the stance.
    yaw_lock: Option<f32>,
    /// The heading it lifted off with, which the swing turns from.
    yaw_from: f32,
    /// The ankle from the sole's middle, world, as the leg alone laid the
    /// foot at the last solve.
    ankle: Option<[f32; 3]>,
    /// How far laying the foot to the ground's roll moved its sole's middle
    /// at the last solve, world ([`solve_leg`]'s `lay`): the leg reaches
    /// that much the other way, so the sole stays where it came down.
    roll_shift: [f32; 3],
    /// How high over the ground a foot set down at a skate's start was
    /// swinging, and how far into its lift (the share its tilt follows):
    /// its quick step comes down from there.
    rush_lift: f32,
    rush_tilt: f32,
    /// Down as a jump left the ground: held where it pushed off through
    /// the launch ([`Tuning::leap_launch`]).
    pushing: bool,
    /// Where its target stood in the body's frame at the last frame, and
    /// how fast it moved there, units a second: a foot in the air goes on
    /// from it.
    model_at: Option<[f32; 3]>,
    rate: [f32; 3],
    /// The share of its swing out it was allowed as it left the ground:
    /// in the air it is allowed all of it, over `LEAP_TURN`; and how far
    /// it was tipped as the seed tips it, untipped over that time.
    air_abduct: f32,
    air_bump: f32,
}

/// A foot down further than this many strides from where it belongs (its
/// moving neutral), or half that with its leg out of reach the frame
/// before, is stepped home at once rather than held: the change
/// between reverse and forward left a foot's stance running on while the
/// body walked off it, the leg stretched past its reach (the bench's
/// second fault, 238 units on the Dire Wolf). A walk's stance ends within
/// its duty of a stride (0.78 at the most). [`Tuning::rush_strides`]'s
/// default.
const RUSH_STRIDES: f32 = 1.0;
/// How long a change of way takes to come on, seconds ([`Tuning::turnabout`]).
const TURNABOUT_IN: f32 = 0.2;
/// How long it takes to go, once the walk has turned over and each foot has
/// stepped, seconds.
const TURNABOUT_OUT: f32 = 0.4;
/// Less of the walk's motion shown than this, with both feet home, is standing.
const TURNABOUT_STANDS: f32 = 0.05;
/// The furthest from its hip a foot is sent through one, a share of the leg.
const TURNABOUT_REACH: f32 = 0.95;
/// The fastest a swinging foot goes over the body through one, legs a second,
/// besides the body's own speed.
const TURNABOUT_PACE: f32 = 4.5;
/// The least stance share through one while the body is slow: one foot down.
const TURNABOUT_DUTY: f32 = 0.6;
/// The furthest the body sinks through one for a planted foot it backs away
/// from, a share of the leg.
const TURNABOUT_DROP: f32 = 0.05;
/// How long that quick step takes, seconds: [`Tuning::rush_seconds`]'s
/// default.
const RUSH_SECONDS: f32 = 0.25;

/// What a frame raised and measured.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GaitFrame {
    /// A foot came down this frame: the footstep (sound, splash, rumble).
    pub plants: [bool; 2],
    /// Every foot down and home: the clock is frozen.
    pub settled: bool,
    /// A leg's target was past its reach or inside its fold.
    pub clamped: [bool; 2],
    /// Each foot's foothold (the sole's middle) as planned, world.
    pub footholds: [[f32; 3]; 2],
    /// Whether each foot is in its stance.
    pub down: [bool; 2],
    /// The walk held for a skate ([`Tuning::skate`]): its feet dragged and
    /// its legs braced.
    pub skating: bool,
    /// The walk drawn in the air ([`Tuning::leap`]): its feet off the
    /// ground, set down where they come to it on landing (both feet's
    /// `plants` raised that frame).
    pub airborne: bool,
}

/// **One actor's planted walk.**
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gait {
    /// How far the body is raised for a knee to change sides through a
    /// straight leg ([`GaitRig::set_knee_follows_seed`]), model units.
    knee_rise: f32,
    /// A knee waits to change sides with its leg within `KNEE_NEAR` of
    /// straight: the body rises no faster than `KNEE_RISE_RATE`.
    knee_near: bool,
    /// A knee waits to change sides: every leg is let go straight, not
    /// reached for.
    knee_pending: bool,
    /// Every knee has changed and the body sinks back: the legs are still
    /// let go, and the body does not rise.
    knee_release: bool,
    /// The body's height target at the last frame less the rise, model units.
    knee_base: f32,
    /// The share of the walk's crouch held off setting off, one while a knee
    /// stands on its rest side with the throttle open ([`KNEE_CROUCH_IN`]).
    knee_hold: f32,
    /// A knee waits to come forward setting off: it is not reached for, and
    /// the body does not rise for it.
    knee_setoff: bool,
    /// Set off from standing (a knee that follows the seed) and no foot down
    /// again since: the clock runs at the body's own pace.
    first_step: bool,
    /// **Standing settled, the most height a planted leg reaches** (model
    /// units): set where one was short and the body was let down for it,
    /// cleared once the walk moves. The body eases toward its target no
    /// higher. The Atlas stands on legs all but straight (545.8 wanted of the
    /// 545.4 the solve reaches): eased back over its reach each frame and let
    /// down again, the body went up and down half a unit on a 2-frame cycle
    /// and its knees 2.3 with it (2026-11-22). Not where the knees follow the
    /// seed: their stand-up raises the body over its legs' reach on purpose.
    stand_reach: Option<f32>,
    /// The canonical phase: the left foot comes down at zero.
    phase: f32,
    run: f32,
    /// One going forward, zero in reverse.
    forward: f32,
    /// The way it last went: 1 forward, -1 in reverse, zero from standing.
    way: f32,
    /// How far it is in a change of way ([`Tuning::turnabout`]): one through
    /// it, let go over [`TURNABOUT_OUT`] once the walk has turned over.
    turnabout: f32,
    /// Each foot not yet stepped by the clock since it.
    unstepped: [bool; 2],
    /// How much of the seed's swing is shown: zero standing.
    motion: f32,
    feet: [FootState; 2],
    height: f32,
    /// The origin's height at the last frame: the eased height is carried
    /// across a jump of it.
    origin_y: Option<f32>,
    /// The slope the stride is shortened by, degrees, eased as the lean is.
    stride_slope: Option<f32>,
    /// How far the ground a leg's length ahead and behind bends from the
    /// slope through the body, a share of the leg, eased as the lean is
    /// ([`RAMP_BEND`]).
    ramp_bend: Option<f32>,
    /// The clock's tempo at the last frame, cycles a second.
    tempo: Option<f32>,
    /// How much of the loops' stance middle the footholds keep: one moving,
    /// eased to zero over [`STANCE_MIDDLE_EASE`] once stopped.
    stance_middle: f32,
    pitch: f32,
    roll: f32,
    /// The turn rate the stride, the hips and the bank follow, degrees a
    /// second, eased as the lean is.
    turning: f32,
    /// The angle between the heading and the way the body goes, degrees,
    /// eased as the lean is.
    crab: f32,
    settled: bool,
    started: bool,
    /// Each leg's target was out of its reach at the last frame.
    clamped: [bool; 2],
    /// Each planted leg was left short of its foot at the last frame, the
    /// body lowered as far as [`Tuning::reach_drop`] lets it: it steps.
    over_reach: [bool; 2],
    /// The speed along and across the heading at the last frame, as fed,
    /// and the speed commanded (not a number where unknown): a change
    /// faster than any drive's that the command does not explain is a shove.
    motion_was: Option<[f32; 3]>,
    /// Seconds left of a shove's hold ([`Tuning::shove_hold`]).
    shove: f32,
    /// The body's recoil along and across the heading, thousands of units a
    /// second of shove, and how fast it moves: a critically damped spring
    /// each shove kicks, so a second shove adds to the first's motion (an
    /// envelope restarted at each, the Catapult held into another Mech
    /// snapped upright at every bounce).
    recoil: [f32; 2],
    recoil_rate: [f32; 2],
    /// How far the body leans braced against what stopped it, `0..=1`.
    brace: f32,
    /// Each foot not yet stepped by the clock since a shove's hold: still
    /// recovering, caught up at once should its leg run out of reach.
    recovering: [bool; 2],
    /// How much of the body's speed the walk is not told, `0..=1`: all of it
    /// through a shove's hold, given back after.
    held: f32,
    /// A shove's hold held at the last frame.
    was_holding: bool,
    /// A skate held at the last frame ([`Tuning::skate`]).
    skating: bool,
    /// Skating, or out of a skate with a foot not yet stepped in its turn
    /// since ([`Tuning::skate_reach`]).
    skated: bool,
    /// How far the legs stand braced for a skate, `0..=1`.
    skate_brace: f32,
    /// Where the model's origin stood at the last frame and its heading,
    /// degrees: a dragged foot is carried from where it was drawn there.
    last_place: Option<([f32; 3], f32)>,
    /// In the air at the last frame ([`Tuning::leap`]), the seconds since it
    /// left the ground, whether it left rising (a jump, its launch), which
    /// foot leads, and the vertical speed at the last frame in the air,
    /// units a second.
    air: bool,
    air_time: f32,
    launching: bool,
    lead: usize,
    air_climb: f32,
    /// How far the legs are tucked and braced in the air, `0..=1`.
    tuck: f32,
    air_brace: f32,
    /// The origin's height over the ground under it at the last frame the
    /// Mech stood on its ground: where its feet are in the air.
    stand_gap: Option<f32>,
    /// Since a landing, seconds, and how deep its sink, units.
    land: Option<(f32, f32)>,
    /// Seconds since the simulation caught it, its feet still coming down,
    /// and the pace the body is let down at from where it was caught, units
    /// a second.
    touching: Option<f32>,
    letdown: f32,
    /// The step's own rise and tip at the last frame (the hips' bob and
    /// the run's arc, units; its pitch, degrees): faded in the air.
    step_was: [f32; 2],
    /// The body's pitch and roll as drawn at the last frame, degrees
    /// ([`Gait::tip`]).
    tip: [f32; 2],
    /// The topple ([`Tuning::topple`]): the way the body went off its edge
    /// in the model's frame (along and across the heading, at most one
    /// each way), and its tip toward it, pitch and roll in degrees, and how
    /// fast it tips, degrees a second.
    topple_way: [f32; 2],
    topple: [f32; 2],
    topple_rate: [f32; 2],
    /// The carry off a wall ([`Tuning::topple_carry`]): the face walked off,
    /// and how far the drawn Mech is carried out from where the simulation
    /// has it along the way off it, units, and how fast, units a second.
    face: Option<Face>,
    carry: f32,
    carry_rate: f32,
}

/// **A sheer face a Mech walked off** ([`Tuning::topple_carry`]): a point on
/// it (world `x` and `z`), the way off it (level, outward, a unit), and the
/// height of the ground it left.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Face {
    point: [f32; 2],
    way: [f32; 2],
    top: f32,
}

/// Easing time constants, seconds: the defaults of [`Tuning`]'s `ease_*`.
const EASE_RUN: f32 = 0.35;
const EASE_DIRECTION: f32 = 0.25;
const EASE_MOTION: f32 = 0.3;
const EASE_HEIGHT: f32 = 0.12;
const EASE_LEAN: f32 = 0.3;

/// The simulation's gravity, units a second squared: its 0.0296 units a
/// tick squared (`mercs_sim::movement::CLASSIC_GRAVITY_MAGNITUDE`) at 181
/// ticks a second, 9.7 metres at a hundred units a metre. The pull a bank
/// leans against is read over it.
const GRAVITY: f32 = 0.0296 * 181.0 * 181.0;

/// The share of a swing over which [`Tuning::turn_carry`] is taken up:
/// whole at once, the foot left its lift-off sideways at the turn rate
/// times its distance from the body (700 units a second, the Timber Wolf's
/// run at 90 degrees a second).
const CARRY_IN: f32 = 0.25;

/// The share of a swing over which [`Tuning::run_carry`] is taken up: over
/// [`CARRY_IN`], a long swing's foot was left another 50 behind the hip,
/// out of reach, before the carry caught it (the Commando at its stock
/// 1,800 with a stretched stride).
const RUN_CARRY_IN: f32 = 0.1;

/// How far behind its hip [`Tuning::run_carry`] lets a swing's start
/// recede, a share of the leg's length from the hip.
const RUN_CARRY_REACH: f32 = 0.9;

/// Halvings of the way in from a foothold over a ledge to the body's
/// centre that find the edge ([`Tuning::ledge_step`]): within a 256th.
const LEDGE_BISECTIONS: usize = 8;

/// How far past the edge a foothold drawn in from a ledge stands, a share
/// of the sole's length (about half a sole's width).
const LEDGE_MARGIN: f32 = 0.25;

/// The run [`Tuning::stretch`] lengthens the stride above, times the
/// original's walk tempo's speed: the corpus's run, the speed the lab's
/// run was tuned and approved at until 2026-11-01.
const STRETCH_FROM: f32 = 1.6;

/// **A ramp is a steady slope** (ADR 0168): the ground under the body and
/// halfway either side departing by this share of the leg from the chord
/// between the ground a leg's length ahead and behind (a crest, a trough, a
/// staircase's risers, a ledge) lets the ramp's stride, shift, level and
/// crouch go, faded in a smoothstep from none.
const RAMP_BEND: f32 = 0.12;

/// The shortest stance [`Tuning::stretch_duty`] leaves, a share of the
/// loop.
const STRETCH_DUTY_FLOOR: f32 = 0.12;

/// **A shove**: the speed fed changing faster than this, units a second
/// squared. The drive changes it at most about 9,000 (a full run to a full
/// reverse at movement 10 over its half-second ramp); a collision replaces
/// the velocity in one update (the Commando running into another Mech at
/// 1,790 was thrown back at -1,735 in a frame, 200,000).
const SHOVE_ACCEL: f32 = 20_000.0;

/// When the shove's recoil is fullest, seconds after it; it is gone by about
/// five times this.
const RECOIL_PEAK: f32 = 0.12;

/// The most of a shove the recoil takes, thousands of units a second.
const RECOIL_MOST: f32 = 3.0;

/// Braced against what stopped it: the body going at under this share of
/// the speed the throttle commands, during a shove's hold.
const BRACE_SHARE: f32 = 0.25;

/// How quickly the brace's lean comes and goes, seconds.
const BRACE_EASE: f32 = 0.15;

/// How quickly the body's speed is given back to the walk after a shove's
/// hold, seconds (an easing's time constant).
const RELEASE_EASE: f32 = 0.15;

/// Through a shove's hold, a planted foot further than this share of the
/// walk's stride from where it belongs is caught up, its leg in reach or
/// not: thrown back by another Mech, the Catapult stood its front foot 500
/// ahead of its hips for 0.7 s.
const CATCH_AWAY: f32 = 0.3;

/// A turn faster than this, degrees a second, ends a shove's brace: the
/// way out of what stopped it.
const HOLD_TURN: f32 = 20.0;

/// **A skate's rise**: the jets firing and the body climbing faster than
/// this, units a second, is a take-off, not a skate. A skate stands on its
/// ground every tick, its vertical speed exactly zero; a take-off leaves it
/// after one tick, 543 units a second by the 60 units the client lets the
/// walk go at (the IK lab's census, M1). Off a step on its jets a Mech
/// glides level (zero) and falls no faster than when it left: still a
/// skate, its speed no run.
const SKATE_RISE: f32 = 50.0;

/// After the jets stop, the skate is held until the body has slowed to
/// this share over the speed the throttle commands: the drive takes about
/// 1.7 s from a skate's 2.5 times the top speed to within it at full
/// throttle (the census).
const SKATE_SLOWED: f32 = 1.05;

/// How quickly the skate's brace comes and goes, seconds.
const SKATE_BRACE_EASE: f32 = 0.25;

/// **The leap's** fixed shares (Phaethon's `LEAP_DEFAULTS` where it has
/// one). The tuck gathers the feet in by this share of each hip's distance
/// out (Phaethon's `airWidth` 0.65 of the stance) ...
const LEAP_GATHER: f32 = 0.35;
/// ... and the leading foot tucks this share of the other's.
const LEAP_LEAD_TUCK: f32 = 0.5;
/// The brace comes in over this share of [`Tuning::leap_brace`]'s window
/// (Phaethon's `braceRamp`), and at once within this share of the leg of
/// the ground (its `braceDist`, a floor under the time rule).
const LEAP_BRACE_RAMP: f32 = 0.5;
const LEAP_BRACE_FLOOR: f32 = 0.25;
/// The simulation catches a falling Mech this far over its ground and
/// stands it there in a tick (`mercs_sim::movement::GROUND_FOLLOW_BAND`),
/// but for one that walked off an edge, which lands on reaching it.
const LEAP_CATCH: f32 = 100.0;
/// Caught, the most seconds the feet take to come down before they are set
/// down where they are, and how near the ground a foot comes down.
const LEAP_TOUCH: f32 = 0.3;
const LEAP_TOUCH_NEAR: f32 = 2.0;
/// The descent of [`Tuning::leap_sink`]'s sink, units a second, and the
/// least share of it a descent is taken at (Phaethon's `landRefSpeed` and
/// `landMinFrac`): the lab's hop lands at 581, the end of a glide at
/// 1,022, a jump from a run at 1,263, the fall from 1,000 at 1,318, a 1 s
/// burn's jump at 2,178.
const LEAP_IMPACT: f32 = 2_000.0;
const LEAP_SINK_LEAST: f32 = 0.3;
/// The share of [`Tuning::leap_land`] the hips take to go down (Phaethon's
/// `1 - landRecover`); the rest is the way back up.
const LEAP_SINK_DOWN: f32 = 0.4;
/// The most of its leg a foot in the air reaches for (a straight leg's
/// knee flips).
const LEAP_REACH_MOST: f32 = 0.97;
const LEAP_REACH_STRAIGHT: f32 = 0.98;
/// Caught, the body is let down past its standing by up to this share of
/// the leg while its feet are still coming down.
const LEAP_SETTLE: f32 = 0.05;
/// Seconds a foot in the air turns from the heading it stood at to its
/// leg's.
const LEAP_TURN: f32 = 0.2;
/// A foot in the air follows its pose as a critically damped spring of
/// this many over [`Tuning::leap`] radians a second: 95% of the way in
/// about three times `leap`, as an easing of that time constant.
const LEAP_SPRING: f32 = 1.6;
/// The topple is righted at this share of [`Tuning::topple_time`]: at its
/// own pace, the Catapult off the lab's ledge (a 1,000 drop) landed tipped
/// 7 degrees; at half, under 2.
const TOPPLE_RIGHT: f32 = 0.5;
/// A topple and its pace under this, degrees and degrees a second, with
/// nothing to tip toward, is gone.
const TOPPLE_GONE: f32 = 1e-3;
/// The carry off a wall ([`Tuning::topple_carry`]): the face is looked for
/// behind the centre at the lift-off this far apart, units, this many
/// times (to 1,000 behind), as the first point whose ground is within the
/// band of the ground left; it is sheer when the ground this far out from
/// it lies more than the drop below (steeper than about 80 degrees: the
/// relief's cliffs slope, and a step's riser is too low to stand in).
const CARRY_LOOK_STEP: f32 = 5.0;
const CARRY_LOOK_STEPS: u16 = 200;
const CARRY_ROOF_BAND: f32 = 50.0;
const CARRY_SHEER_RUN: f32 = 30.0;
const CARRY_SHEER_DROP: f32 = 150.0;
/// The way off it is the topple's, at least this much of it (a Mech
/// dropped standing has none).
const CARRY_WAY_LEAST: f32 = 0.05;
/// A corner counts once it is this far under the roof's top (a sole
/// standing on it is not in the wall), and is kept this far clear of the
/// face, units.
const CARRY_BAND: f32 = 10.0;
const CARRY_CLEAR: f32 = 10.0;
/// A corner counts as soon as the descent's speed would take it under the
/// roof's top in this many [`Tuning::topple_time`]s (a level fall's pace,
/// so not before it falls): at the lookahead of one, a leg's part still
/// went 70 into the lab's ledge as it came under, the carry a spring
/// behind it.
const CARRY_LOOK: f32 = 2.5;
/// The carry eases at this share of [`Tuning::topple_time`] in the air (no
/// quicker than the floor, seconds), and is let back from the touchdown at
/// this share of [`Tuning::leap_land`]: 95% of the way in it.
const CARRY_PACE: f32 = 0.5;
const CARRY_PACE_FLOOR: f32 = 0.05;
const CARRY_BACK: f32 = 1.0 / 3.0;
/// A carry and its pace under this, units and units a second, on the
/// ground, is gone.
const CARRY_GONE: f32 = 0.1;

fn ease(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt / tau.max(1e-4)).exp()
}

fn smoother(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// **How far into a ramp the walk is**, by the slope's steepness either
/// way (`degrees`): nothing below [`Tuning::ramp_from`], all of it past
/// [`Tuning::ramp_full`], a smoothstep between.
fn ramp_share(degrees: f32, tuning: &Tuning) -> f32 {
    let span = tuning.ramp_full - tuning.ramp_from;
    if !degrees.is_finite() {
        0.0
    } else if span > 1e-3 {
        smoother((degrees - tuning.ramp_from) / span)
    } else if degrees >= tuning.ramp_from {
        1.0
    } else {
        0.0
    }
}

/// **The phase a step's motion is timed by** when its stance is `duty` of
/// the loop where it was `was`: within each half loop (a step, the second
/// foot landing half a loop after the first), the stance's share mapped
/// onto the old stance's and the rest onto the rest, so the body does at
/// each lift-off what it did there before. The phase as it is where either
/// stance is a half loop or more.
fn stance_warp(phase: f32, duty: f32, was: f32) -> f32 {
    let (d, w) = (2.0 * duty, 2.0 * was);
    if !(d > 0.0 && d < 1.0 && w > 0.0 && w < 1.0) {
        return phase;
    }
    let half = (phase * 2.0).floor();
    let u = phase * 2.0 - half;
    let u = if u < d {
        u * w / d
    } else {
        w + (u - d) * (1.0 - w) / (1.0 - d)
    };
    (half + u) * 0.5
}

/// The three loops' weights and their timings mixed.
struct Mix {
    weights: [f32; 3],
    stride: f32,
    duty: f32,
    lift: f32,
    /// Each foot's stance middle from its home, along the forward.
    centre: [f32; 2],
    right_down: f32,
    hips_mean: f32,
    hips_bob: f32,
    hips_low: f32,
    hips_pitch: f32,
}

impl Gait {
    #[must_use]
    pub fn new() -> Self {
        Self {
            forward: 1.0,
            settled: true,
            ..Self::default()
        }
    }

    /// The canonical phase, `0..1`.
    #[must_use]
    pub fn phase(&self) -> f32 {
        self.phase
    }

    /// **The leap's stage at the last frame** ([`Tuning::leap`]), for a
    /// log or a diagnostic: `"launch"` (a lift-off rising, its pushing
    /// feet held), `"tuck"` or `"brace"` (whichever weight leads), `"touch"`
    /// (caught by the simulation, its feet still coming down), `"sink"`
    /// (landed, the hips sinking), or `""` on the ground; and how far the
    /// legs are tucked and braced, `0..=1`.
    #[must_use]
    pub fn leap_stage(&self, tuning: &Tuning) -> (&'static str, [f32; 2]) {
        let stage = if self.air {
            if self.touching.is_some() {
                "touch"
            } else if self.launching && self.air_time < tuning.leap_launch {
                "launch"
            } else if self.air_brace > self.tuck {
                "brace"
            } else {
                "tuck"
            }
        } else if self.land.is_some() {
            "sink"
        } else {
            ""
        };
        (stage, [self.tuck, self.air_brace])
    }

    /// **The body's pitch and roll as drawn at the last frame**, degrees,
    /// for a log or a diagnostic: a positive pitch tips the nose down, a
    /// positive roll the top toward the model's -x.
    #[must_use]
    pub fn tip(&self) -> [f32; 2] {
        self.tip
    }

    /// **The knees' stand-up and the standing cap at the last frame**, for a
    /// log or a diagnostic (the IK lab's readout): whether a knee waits to
    /// change sides, the body's rise for it, whether that rise is being let
    /// go, and the height the settled body is held to (`stand_reach`).
    #[must_use]
    pub fn standing(&self) -> (bool, f32, bool, Option<f32>) {
        (
            self.knee_pending,
            self.knee_rise,
            self.knee_release,
            self.stand_reach,
        )
    }

    fn mix(&self, rig: &GaitRig) -> Mix {
        let run = rig.run.as_ref().unwrap_or(&rig.walk);
        let reverse = rig.reverse.as_ref().unwrap_or(&rig.walk);
        let weights = [
            self.forward * (1.0 - self.run),
            self.forward * self.run,
            1.0 - self.forward,
        ];
        let loops = [&rig.walk, run, reverse];
        let sum = |f: &dyn Fn(&LoopTiming) -> f32| -> f32 {
            loops
                .iter()
                .zip(weights)
                .map(|(l, w)| f(&l.timing) * w)
                .sum()
        };
        let circular = |f: &dyn Fn(&LoopTiming) -> f32| -> f32 {
            let (mut s, mut c) = (0.0_f32, 0.0_f32);
            for (l, w) in loops.iter().zip(weights) {
                let a = f(&l.timing) * std::f32::consts::TAU;
                s += a.sin() * w;
                c += a.cos() * w;
            }
            seed::wrap(s.atan2(c) / std::f32::consts::TAU)
        };
        Mix {
            weights,
            stride: sum(&|t| t.stride),
            duty: sum(&|t| t.duty),
            lift: sum(&|t| (t.feet[0].lift + t.feet[1].lift) * 0.5),
            centre: [sum(&|t| t.feet[0].centre), sum(&|t| t.feet[1].centre)],
            right_down: circular(&|t| t.right_touch_down()),
            hips_mean: sum(&|t| t.hips_mean),
            hips_bob: sum(&|t| t.hips_bob),
            hips_low: circular(&|t| seed::wrap(t.hips_low - t.feet[0].touch_down)),
            hips_pitch: sum(&|t| t.hips_pitch),
        }
    }

    /// **Advance one frame** and pose the Mech: the returned pose is in the
    /// model's frame at `input.position` and `input.heading_degrees`, the
    /// body's height included, so the draw places it as it places today's
    /// pose and drops the contact lift.
    ///
    /// `ground(x, z)` is the ground's height at a world point.
    pub fn step(
        &mut self,
        rig: &GaitRig,
        model: &ChassisModel,
        animation: &ChassisAnimation,
        input: &GaitInput<'_>,
        ground: &dyn Fn(f32, f32) -> f32,
        tuning: &Tuning,
    ) -> (Pose, GaitFrame) {
        let dt = if input.dt.is_finite() {
            input.dt.clamp(0.0, 0.1)
        } else {
            0.0
        };
        let ground = |x: f32, z: f32| {
            let h = ground(x, z);
            if h.is_finite() { h } else { input.position[1] }
        };
        // Carried off a wall, the walk draws from the carried place, and the
        // pose is moved back by as much at the end.
        let carried = match self.face {
            Some(face) if self.carry != 0.0 => {
                Some([face.way[0] * self.carry, face.way[1] * self.carry])
            }
            _ => None,
        };
        let place = Placement::new(
            carried.map_or(input.position, |c| {
                [
                    input.position[0] + c[0],
                    input.position[1],
                    input.position[2] + c[1],
                ]
            }),
            input.heading_degrees,
        );
        let mut frame = GaitFrame::default();
        let first = !self.started;

        // 1. The clock.
        let speed = if input.speed.is_finite() {
            input.speed
        } else {
            0.0
        };
        let walk_stride = rig.walk.timing.stride * tuning.stride.max(0.05);
        let creep = walk_stride * rig.hz_floor;
        // A shove: the speed along and across the heading changed faster than
        // any drive changes it (a collision replaces the velocity). Through
        // its hold the walk is told the body stopped, and does what a Mech
        // that stops does (its feet stepped home under the body as it goes,
        // a turn stepped in place), rather than reading the shove as a
        // change of throttle (a run thrown back read as a reverse, the loops
        // flipped, a foot dragged and then over-reached).
        let fed_drift = if input.drift.is_finite() {
            input.drift
        } else {
            0.0
        };
        // The command explains a change it makes with it: a drive stopped or
        // reversed at once (the corpus's) is no shove; nor is a throttle sent
        // to its end at once, the speed following over its ramp. A collision
        // changes the speed and leaves the command.
        let mut shoved = false;
        if tuning.shove_hold > 0.0 && dt > 0.0 {
            if let Some([was_speed, was_drift, was_commanded]) = self.motion_was {
                let change = [speed - was_speed, fed_drift - was_drift];
                let commanded_change = if input.commanded.is_finite() && was_commanded.is_finite() {
                    input.commanded - was_commanded
                } else {
                    0.0
                };
                let unexplained = (change[0] - commanded_change).hypot(change[1]);
                if change[0].hypot(change[1]) / dt > SHOVE_ACCEL && unexplained / dt > SHOVE_ACCEL {
                    shoved = true;
                    self.shove = tuning.shove_hold;
                    // A kick that alone peaks at the shove's size after
                    // `RECOIL_PEAK`: `size e t / peak exp(-t / peak)`.
                    for (rate, v) in self.recoil_rate.iter_mut().zip(change) {
                        *rate += (v / 1_000.0).clamp(-RECOIL_MOST, RECOIL_MOST)
                            * std::f32::consts::E
                            / RECOIL_PEAK;
                    }
                }
            }
        }
        self.motion_was = Some([speed, fed_drift, input.commanded]);
        // Pushing against what stopped it: the throttle asking for a way the
        // body barely goes. The hold lasts while it pushes, and not through a
        // turn, which is the way out.
        let turning = input.turn_rate.is_finite() && input.turn_rate.abs() > HOLD_TURN;
        let pushing = self.shove > 0.0
            && !turning
            && input.commanded.is_finite()
            && input.commanded.abs() > creep
            && speed.abs() < input.commanded.abs() * BRACE_SHARE;
        if pushing {
            self.shove = self.shove.max(tuning.shove_hold);
        }
        self.brace += (if pushing { 1.0 } else { 0.0 } - self.brace) * ease(dt, BRACE_EASE);
        // A skate: the jets push the Mech along its ground, the drive off
        // (the simulation's jump jets with a direction held), to two and a
        // half times its top speed. The walk is held as a shove holds it,
        // told the body stopped, its planted feet dragged with the body and
        // its legs braced (below); held on after the jets stop while the
        // drive slows the body to what the throttle asks. A rise is a
        // take-off, not a skate.
        let (fed_speed, fed_going) = (speed, speed.hypot(fed_drift));
        let rising = input.climb.is_finite() && input.climb > SKATE_RISE;
        // The leap: off its ground, the walk is drawn in the air (the feet
        // below, in section 3), and a glide on the jets is no skate. Caught
        // by the simulation it stays in the air until its feet are down,
        // each set down as it comes to the ground while the body is let
        // down from where it was caught (`LEAP_TOUCH` at the most): a light
        // Mech's legs do not reach the 100 below it the catch stands it, and
        // set down at the catch, the Commando's feet dropped 111 in a frame
        // and its body with them.
        let caught = self.air && input.supported;
        let touchdown = caught && self.touching.is_none();
        self.touching = caught.then(|| self.touching.map_or(0.0, |t| t + dt));
        let down = self.feet.iter().all(|f| f.planted);
        let air = tuning.leap > 0.0
            && (!input.supported
                || (caught && !down && self.touching.is_some_and(|t| t < LEAP_TOUCH)));
        let lifted = air && !self.air;
        let landed = self.air && !air;
        self.air = air;
        // Caught: what the catch dropped the origin past the descent's own
        // pace is carried, and the body let down from where it was at that
        // pace (section 4), its feet with it: eased down, the body slowed
        // at once from the fall.
        if touchdown {
            if let Some(was) = self.origin_y {
                let moved = input.position[1] - was;
                self.height -= (moved - self.air_climb.min(0.0) * dt).min(0.0);
            }
            self.letdown = (-self.air_climb).max(0.0);
        } else if lifted {
            self.letdown = 0.0;
        }
        let climb = if input.climb.is_finite() {
            input.climb
        } else {
            0.0
        };
        if input.supported {
            self.stand_gap = Some(input.position[1] - ground(input.position[0], input.position[2]));
        }
        // How far over its ground the simulation's feet are, and the
        // poses' weights: the launch held after a lift-off rising, then the
        // tuck; the brace once the ground is `leap_brace` away at the
        // descent's speed (or within a quarter leg).
        let chain = rig.legs[0].chain_length();
        if lifted {
            self.air_time = 0.0;
            // Rising at all is a launch: the jets add about 15 u/s a tick
            // (the Catapult's), so the first frame off the ground climbs 47
            // after the client's three ticks at 60 frames a second and less
            // at a faster rate, under a skate's rise (`SKATE_RISE`, which
            // the lab's four-tick frames passed and the client's never
            // did); a walk off an edge leaves at zero and falls, and a glide
            // off a step on the jets leaves level.
            self.launching = climb > 0.0;
            // Off an edge (falling, the jets off) it topples the way it went
            // off, held from here: along and across the heading, faded in
            // from a standstill below the creep.
            self.topple_way = if self.launching || input.jets {
                [0.0; 2]
            } else {
                let k = 1.0 / fed_going.max(creep).max(1e-3);
                [fed_speed * k, fed_drift * k]
            };
            // And off a sheer face, the face: the first ground of the height
            // it left behind the centre along the way it went off (a carry
            // still being let back keeps its own).
            let way = self.topple_way[0].hypot(self.topple_way[1]);
            if self.carry == 0.0 {
                self.face = None;
            }
            if self.carry == 0.0 && tuning.topple_carry > 0.0 && way > CARRY_WAY_LEAST {
                let off =
                    place.turn_to_world([self.topple_way[1] / way, 0.0, self.topple_way[0] / way]);
                let off = [off[0], off[2]];
                let top = input.position[1] - self.stand_gap.unwrap_or(0.0);
                let at = |s: f32| {
                    [
                        input.position[0] - off[0] * s,
                        input.position[2] - off[1] * s,
                    ]
                };
                self.face = (0..=CARRY_LOOK_STEPS)
                    .map(|k| at(f32::from(k) * CARRY_LOOK_STEP))
                    .find(|q| ground(q[0], q[1]) >= top - CARRY_ROOF_BAND)
                    .filter(|q| {
                        let out = [
                            q[0] + off[0] * CARRY_SHEER_RUN,
                            q[1] + off[1] * CARRY_SHEER_RUN,
                        ];
                        top - ground(out[0], out[1]) > CARRY_SHEER_DROP
                    })
                    .map(|point| Face {
                        point,
                        way: off,
                        top,
                    });
            }
            // The foot that would come down next leads: the one in its
            // swing, or with both alike the one further forward.
            self.lead = match (self.feet[0].planted, self.feet[1].planted) {
                (true, false) => 1,
                (false, true) => 0,
                _ => {
                    let ahead = |f: &FootState| place.to_model(f.target)[2];
                    usize::from(ahead(&self.feet[1]) > ahead(&self.feet[0]))
                }
            };
            let running_was = (self.forward * self.run).powi(2);
            for foot in &mut self.feet {
                foot.pushing = self.launching && foot.planted && foot.rush.is_none();
                let s = if foot.planted {
                    0.0
                } else {
                    foot.rush.unwrap_or(foot.swing)
                };
                foot.air_abduct = 1.0 - swing_lift(s, 0.0);
                // And how far it was tipped as the seed tips it.
                foot.air_bump = if foot.planted {
                    0.0
                } else if foot.rush.is_some() && foot.rush_tilt > 0.0 {
                    (foot.rush_tilt * (1.0 - smoother(s)))
                        .max(swing_lift(s, tuning.run_lift_hold * running_was))
                } else {
                    swing_lift(s, tuning.run_lift_hold * running_was)
                };
                if foot.planted {
                    foot.swing = 0.0;
                }
                foot.planted = false;
                foot.rush = None;
                (foot.rush_lift, foot.rush_tilt) = (0.0, 0.0);
            }
        }
        let mut topple_to = 0.0;
        if air {
            self.air_time += dt;
            if !input.supported {
                self.air_climb = climb;
            }
            // How far the feet have to come down: a jump's landing is caught
            // within the simulation's band over its ground, a Mech off an
            // edge lands on reaching it.
            let catch = if self.launching { LEAP_CATCH } else { 0.0 };
            let above = (input.position[1]
                - ground(input.position[0], input.position[2])
                - self.stand_gap.unwrap_or(0.0)
                - catch)
                .max(0.0);
            let launch = self.launching && self.air_time < tuning.leap_launch;
            let brace = if launch || climb > 0.0 {
                0.0
            } else if above < LEAP_BRACE_FLOOR * chain {
                1.0
            } else {
                // The time it has to come down: falling under the standard
                // gravity, or at its pace on the jets (a glide holds it). At
                // the pace alone, a hop's brace began 0.2 s before the
                // landing, its feet 100 over the ground at the catch.
                let down = -climb;
                let away = if input.jets {
                    above / down.max(1e-3)
                } else {
                    ((down * down + 2.0 * GRAVITY * above).sqrt() - down) / GRAVITY
                };
                ((tuning.leap_brace - away) / (tuning.leap_brace * LEAP_BRACE_RAMP).max(1e-3))
                    .clamp(0.0, 1.0)
            };
            let tuck = if launch { 0.0 } else { 1.0 - brace };
            // Tipped toward the drop until the legs brace, righted as they
            // do, and at once should the jets fire or the simulation catch
            // it.
            if !input.jets && !input.supported {
                topple_to = 1.0 - brace;
            }
            let k = ease(dt, tuning.leap);
            self.tuck += (tuck - self.tuck) * k;
            self.air_brace += (brace - self.air_brace) * k;
        } else {
            (self.tuck, self.air_brace) = (0.0, 0.0);
        }
        frame.airborne = air;
        // The topple: a critically damped spring toward its tip, stepped
        // exactly, and on after the landing until it is righted.
        if tuning.topple > 0.0
            && tuning.topple_time > 0.0
            && (topple_to > 0.0 || self.topple != [0.0; 2])
        {
            let target = [
                tuning.topple * self.topple_way[0] * topple_to,
                -tuning.topple * self.topple_way[1] * topple_to,
            ];
            let spring = self.topple.iter_mut().zip(self.topple_rate.iter_mut());
            for ((x, rate), target) in spring.zip(target) {
                let y = *x - target;
                let righting = target.abs() < x.abs();
                let omega = 1.0 / (tuning.topple_time * if righting { TOPPLE_RIGHT } else { 1.0 });
                let fade = (-omega * dt).exp();
                let carried = *rate + omega * y;
                *x = target + (y + carried * dt) * fade;
                *rate = (*rate - omega * carried * dt) * fade;
            }
            let gone = |v: &f32| v.abs() < TOPPLE_GONE;
            if topple_to == 0.0 && self.topple.iter().chain(&self.topple_rate).all(gone) {
                (self.topple, self.topple_rate) = ([0.0; 2], [0.0; 2]);
            }
        } else {
            (self.topple, self.topple_rate) = ([0.0; 2], [0.0; 2]);
        }
        // The landing's sink, by the descent it came down at: deeper the
        // faster it fell, to its power, and no deeper than its most (at a
        // power of 1 and the most at `leap_sink`, the sink as round four
        // drew it, to the bit).
        if landed {
            let impact = (-self.air_climb).max(0.0);
            let scale = (impact / LEAP_IMPACT)
                .max(LEAP_SINK_LEAST)
                .powf(tuning.leap_sink_power);
            let depth = (tuning.leap_sink * chain * scale).min(tuning.leap_sink_most * chain);
            self.land = Some((0.0, depth));
        } else if let Some((t, depth)) = self.land.filter(|_| !air) {
            self.land = (t + dt < tuning.leap_land).then_some((t + dt, depth));
        } else {
            self.land = None;
        }
        // Landed faster than the throttle asks (a glide on the jets), it
        // skates until the drive has slowed it, as after a skate: walked at
        // once, the Commando landed from a glide at 3,300 u/s ran its legs
        // out (a kick of 109).
        let slowing = (self.skating || landed)
            && input.supported
            && !rising
            && fed_going > (input.commanded.abs() * SKATE_SLOWED).max(creep);
        let skating =
            tuning.skate > 0.0 && !air && ((input.jets && (input.supported || !rising)) || slowing);
        let skate_began = skating && !self.skating;
        self.skating = skating;
        if skating || self.skate_brace > 0.0 {
            self.skate_brace +=
                (if skating { 1.0 } else { 0.0 } - self.skate_brace) * ease(dt, SKATE_BRACE_EASE);
            if !skating && self.skate_brace < 1e-3 {
                self.skate_brace = 0.0;
            }
        }
        frame.skating = skating;
        // The dragged feet turn with the body, and in the air nothing
        // steps: no turn stepped in place. The air holds the walk as a
        // skate does, and its landing is the hold's release.
        let turn_rate = if skating || air { 0.0 } else { input.turn_rate };
        let holding = self.shove > 0.0 || skating || air;
        let released = self.was_holding && !holding;
        self.was_holding = holding;
        self.shove = (self.shove - dt).max(0.0);
        if holding {
            self.recovering = [true; 2];
        }
        // Out of a skate until each foot has stepped in its turn; a leap
        // ends it (its landing is the leap's).
        self.skated = skating || (self.skated && !air && self.recovering.contains(&true));
        // Told the body stopped at once, and given its speed back over
        // `RELEASE_EASE` once the hold ends: given back in a frame (0 to 791
        // a second), every foothold leapt ahead and the Catapult's swinging
        // foot with them, 200 in a frame, out of reach.
        if holding {
            self.held = 1.0;
        } else {
            self.held -= self.held * ease(dt, RELEASE_EASE);
        }
        let told = 1.0 - self.held;
        let speed = speed * told;
        if speed < -creep * 0.05 {
            self.forward += (0.0 - self.forward) * ease(dt, tuning.ease_direction);
        } else if speed > creep * 0.05 {
            self.forward += (1.0 - self.forward) * ease(dt, tuning.ease_direction);
        }
        // A change of way: the throttle asks against the way it goes, or it
        // came to go the other way without having stood.
        let going_way = if speed.abs() > creep * 0.05 {
            speed.signum()
        } else {
            0.0
        };
        let flipped = going_way != 0.0 && self.way != 0.0 && going_way != self.way;
        let against = input.commanded.is_finite()
            && input.commanded.abs() > creep * 0.05
            && going_way != 0.0
            && input.commanded.signum() != going_way;
        // Both feet home as it passes through a stop is no standing.
        let standing = self.settled && self.motion < TURNABOUT_STANDS;
        if standing || holding {
            self.way = 0.0;
            self.turnabout = 0.0;
            self.unstepped = [false; 2];
        }
        if going_way != 0.0 {
            self.way = going_way;
        }
        let over = if self.way < 0.0 {
            self.forward
        } else {
            1.0 - self.forward
        };
        if tuning.turnabout > 0.0 && !holding && self.started {
            let turning = flipped || (against && !standing);
            if turning {
                self.unstepped = [true; 2];
            }
            // Eased in as the throttle turns, all of it by the time the body
            // goes the other way, and kept until each foot has stepped in its
            // turn that way: one that came down on the way through stands at
            // the wrong end of its stance, and the body ran on off it.
            let through = over > 0.05 || self.unstepped.contains(&true);
            if flipped {
                self.turnabout = 1.0;
            } else if turning || (self.turnabout > 0.0 && through) {
                self.turnabout = (self.turnabout + dt / TURNABOUT_IN).min(1.0);
            } else {
                self.turnabout = (self.turnabout - dt / TURNABOUT_OUT).max(0.0);
            }
        }
        let turnabout = smoother(self.turnabout) * tuning.turnabout.min(1.0);
        let run_target = if speed > 0.0 {
            input.run_share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.run += (run_target - self.run) * ease(dt, tuning.ease_run);
        let turn = turn_rate.to_radians().abs() * walk_stride * tuning.turn_radius;
        // Across the heading, as far as the steps follow it: the cadence is
        // paced by the way the body really goes.
        let drift = if input.drift.is_finite() {
            input.drift * tuning.drift_step * told
        } else {
            0.0
        };
        let going = if drift != 0.0 {
            speed.hypot(drift)
        } else {
            speed.abs()
        };
        let loco = going.max(if turn.is_finite() { turn } else { 0.0 });
        let mut mix = self.mix(rig);
        // The original's loops are lopsided (the Catapult's run stands its
        // left stance 145 ahead of its right, and lands the right at 0.45 of
        // the loop): `symmetry` evens the two legs, so neither limps.
        let even = (mix.centre[0] + mix.centre[1]) * 0.5;
        mix.centre = mix.centre.map(|c| lerp(c, even, tuning.symmetry));
        mix.right_down = lerp(mix.right_down, 0.5, tuning.symmetry);
        // A slope shortens the step, as a walker's does: two feet a stride
        // apart up a hillside stand too far apart in height for one leg to
        // reach while the other folds. In the air the body comes level.
        let (slope_pitch, slope_roll) = if air {
            (0.0, 0.0)
        } else {
            body_slope(&place, input.position, chain, tuning.slope_reach, &ground)
        };
        // Eased: the slope is read from taps either side, and over steps it
        // jumped whenever a tap crossed a riser, and with it the stride, the
        // tempo and the lead (a swing's travel stalled for a frame, 34, 34,
        // 10, 35).
        let eased = match self.stride_slope {
            Some(was) if was.is_finite() => was + (slope_pitch - was) * ease(dt, tuning.ease_lean),
            _ => slope_pitch,
        };
        self.stride_slope = Some(eased);
        let steep = eased.to_radians().tan().abs();
        // How steeply the way ahead falls, by the slope's tangent: zero on
        // the level or going up, one at 45 degrees down. The slope's pitch
        // is positive where the ground ahead is lower.
        let travel = 2.0 * self.forward - 1.0;
        // How far it goes backwards, 0 to 1, and the stride's share of that.
        let backing = 1.0 - self.forward;
        let backward_stride = lerp(1.0, tuning.reverse_stride.max(0.05), backing);
        let down = (eased * travel).max(0.0).to_radians().tan().min(1.0);
        let stride = (mix.stride
            * tuning.stride.max(0.05)
            * lerp(1.0, tuning.run_stride.max(0.05), self.forward * self.run)
            * backward_stride
            / (1.0 + tuning.slope_step * steep)
            / (1.0 + tuning.descent_shift * down))
            .max(1.0);
        // On a ramp the stride is given back toward the flat walk's at the
        // same speed, and the cadence with it (ADR 0168): the stance moved
        // uphill below keeps the longer stride within the legs' reach. The
        // share by the eased slope, so it comes and goes with the lean.
        let ramp = if air {
            0.0
        } else {
            ramp_share(eased.abs(), tuning)
        };
        // A ramp is a steady slope: where the ground a leg's length ahead
        // and behind bends away from the slope through the body (a crest, a
        // trough, a step's riser, a ledge), the ramp is let go by
        // [`RAMP_BEND`]. Over a crest a flat walk's stride landed past the
        // leg (the Thug's on the bench's hill: the body dropped 340 to reach
        // it, and the leg behind folded through its least and buried its
        // foot 131); there the step stays the slope's short one.
        let ramp = if ramp > 0.0 {
            let tap = |d: f32| {
                let w = place.to_world([0.0, 0.0, d]);
                ground(w[0], w[2])
            };
            // The most the ground halfway either side and under the body
            // departs from the chord between a leg's length ahead and behind.
            let (behind, ahead) = (tap(-chain), tap(chain));
            let bend = [-0.5_f32, 0.0, 0.5]
                .iter()
                .map(|&t| {
                    (tap(t * chain) - (behind + ahead) * 0.5 - (ahead - behind) * 0.5 * t).abs()
                })
                .fold(0.0_f32, f32::max)
                / chain;
            let bend = match self.ramp_bend {
                Some(was) if was.is_finite() && bend.is_finite() => {
                    was + (bend - was) * ease(dt, tuning.ease_lean)
                }
                _ => bend,
            };
            self.ramp_bend = Some(bend);
            ramp * (1.0 - smoother(bend / RAMP_BEND))
        } else {
            self.ramp_bend = None;
            ramp
        };
        let stride = if ramp > 0.0 && tuning.ramp_stride != 0.0 {
            let flat = (mix.stride
                * tuning.stride.max(0.05)
                * lerp(1.0, tuning.run_stride.max(0.05), self.forward * self.run)
                * backward_stride)
                .max(1.0);
            lerp(stride, flat, tuning.ramp_stride * ramp).max(1.0)
        } else {
            stride
        };
        // The stance moved uphill, model units along the heading (ahead
        // positive), toward the point on the slope nearest the hips (the
        // legs reach from the hips to the ankles, which stand the foot's
        // height over the ground): the hips' height over the ankles at rest
        // times the slope's sine and cosine. The slope's pitch is positive
        // where the ground ahead is lower, so uphill is ahead where it is
        // negative. Faded with the stance's middle at a stop.
        let ramp_shift = if ramp > 0.0 && tuning.ramp_shift != 0.0 {
            let ankles = 0.5
                * (rig.sole[0][1] + rig.foot_offset[0][1] + rig.sole[1][1] + rig.foot_offset[1][1]);
            let hips = (rig.pelvis[1] - ankles).max(0.0);
            let (sin, cos) = eased.to_radians().sin_cos();
            // Going down (the way it travels falls), by `ramp_shift_down`.
            let downhill = (eased.signum() * travel).clamp(0.0, 1.0);
            let share = lerp(1.0, tuning.ramp_shift_down, downhill);
            -tuning.ramp_shift * share * ramp * hips * sin * cos
        } else {
            0.0
        };
        // Going down a ramp (the way it travels falls): one going down, zero
        // going up or off a ramp (`ramp_lift_down`, `ramp_tilt_down`), and
        // how far the ramp rises over a sole's length back, its tangent.
        let descending = if ramp > 0.0 {
            (eased.signum() * travel).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ramp_rise = eased.abs().min(60.0).to_radians().tan();
        // The turn, eased for what follows it (the stride, the hips, the
        // bank).
        let turn_target = if turn_rate.is_finite() {
            turn_rate
        } else {
            0.0
        };
        self.turning = if self.started && self.turning.is_finite() {
            self.turning + (turn_target - self.turning) * ease(dt, tuning.ease_lean)
        } else {
            turn_target
        };
        // The line the body goes along against its heading, either way
        // along it (a reverse's too), the most 60 degrees; faded out as the
        // speed along the heading falls below the walk's, where the line
        // turns across and flips from one side to the other as the speed
        // passes through zero (a change to reverse swung the hips 120
        // degrees under planted feet).
        let crab_target = if input.drift.is_finite() && speed.abs() > 1e-3 {
            (input.drift / speed).atan().to_degrees().clamp(-60.0, 60.0)
                * smoother(speed.abs() / creep.max(1e-3))
        } else {
            0.0
        };
        self.crab = if self.started && self.crab.is_finite() {
            self.crab + (crab_target - self.crab) * ease(dt, tuning.ease_lean)
        } else {
            crab_target
        };
        // The hips and legs into a turn and along the way the body goes,
        // the torso held on its heading.
        let turn_yaw = tuning.turn_hips * self.turning + tuning.drift_hips * self.crab;
        // A hard turn steps shorter and quicker, by the heading the body
        // turns in a stride at the speed it travels: none in place.
        let stride = if tuning.turn_stride > 0.0 {
            let travelling = speed.abs() / loco.max(1e-3);
            let turned = self.turning.to_radians().abs() * stride / loco.max(1e-3) * travelling;
            (stride / (1.0 + tuning.turn_stride * turned)).max(1.0)
        } else {
            stride
        };
        // Faster than the run the lab was tuned at, the stride lengthens and
        // the cadence takes only the rest.
        let paced = rig.walk.timing.stride * rig.hz_floor * 2.0 * STRETCH_FROM;
        let stretch = if tuning.stretch > 0.0 && paced > 0.0 && loco > paced {
            (loco / paced).powf(tuning.stretch)
        } else {
            1.0
        };
        let stride = stride * stretch;
        let moving = loco > creep * 0.05;
        // Setting off from standing (`GaitRig::set_first_step_to_feet`): the
        // clock is set to the feet below, and until a foot comes down again
        // it runs at the body's own pace, not the tempo's floor: on the floor
        // the Panther's first step landed 300 ahead of a body that had hardly
        // moved, which dropped 62 in four frames to reach it.
        let set_off = rig.first_step_to_feet
            && self.started
            && self.settled
            && moving
            && !air
            && !skating
            && !holding
            && turnabout == 0.0;
        if set_off {
            self.first_step = true;
        } else if !moving || self.feet.iter().all(|f| f.planted) {
            self.first_step = false;
        }
        // A first step turned about is a step like any other: on the body's
        // own pace it leads by a whole stride's stance however slow the body,
        // and the foot leapt from one side of the hip to the other as the
        // speed passed through zero (the Summoner's, 1.5 legs in a frame).
        if turnabout > 0.0 {
            self.first_step = false;
        }
        let mut hz = if self.first_step {
            loco / stride
        } else {
            (loco / stride).max(rig.hz_floor)
        };
        if !moving && !self.settled {
            // Settling home steps at the original's own walk tempo and a
            // half, so a stop is still within about a second.
            hz = hz.max((rig.hz_floor * tuning.settle_tempo).max(tuning.settle_hz));
        }
        // The tempo eased: a speed passing through zero (a sudden change to
        // reverse) took the settling tempo for a frame or two and surged the
        // clock, lurching every swing (the remade Catapult's, 179 in a frame).
        if tuning.ease_tempo > 0.0 && !self.first_step {
            hz = match self.tempo {
                Some(was) if was.is_finite() => was + (hz - was) * ease(dt, tuning.ease_tempo),
                _ => hz,
            };
        }
        self.tempo = Some(hz);
        // A skate's feet go by the drag, not the clock: held where it was,
        // the hips' bob and the run's arc fade with the seed's swing where
        // they stood (run on at the settling tempo, the run's arc dropped
        // the Catapult's pelvis 80 in four frames), and the release sets it
        // to the feet. Nor does the clock run in the air.
        if (moving || !self.settled) && !skating && !air {
            self.phase = seed::wrap(self.phase + hz * dt);
        }
        let motion_target = smoother(loco / creep.max(1e-3));
        self.motion += (motion_target - self.motion) * ease(dt, tuning.ease_motion);
        // A knee that follows the seed wants the cycle's side moving and its
        // rest side standing, its feet home (waiting for the simulation's
        // speed, or its command, to trickle under the creep as well, the
        // Panther stood up 1.6 s after its feet were home: the owner, "That
        // delay seems a bit long"); while one waits on the other side, the body
        // rises until its leg is straight and the knee changes there (in
        // `solve_leg`), then sinks back: the Panther stands up straight as
        // it stops. Setting off it does not rise (the owner, 2026-11-16: "it
        // starts with a bit of an odd hop and the right knee seemingly bending
        // back for a moment"): its crouch is held off while a knee still
        // stands on its rest side, a leg trailing passes straight as the body
        // goes on over it, and a leg that lifts on its rest side is kicked out
        // straight early in its swing (`KNEE_KICK`), so its knee comes
        // forward there.
        if rig.knee_follows_seed {
            let mut pending = false;
            let mut stuck = false;
            let mut setting_off = false;
            let mut holding = false;
            // Stopped as the eye sees it: nothing commanded, both feet down,
            // the body slower than a quarter of the creep (the client's
            // Panther: both feet down 1 s after its throttle was let go, its
            // walk settled a second later, after a last small step).
            let stopped = input.commanded.is_finite()
                && input.commanded.abs() < 1.0
                && self.feet.iter().all(|f| f.planted)
                && loco < creep * 0.25;
            // Going as the throttle has it: something commanded (not known,
            // the walk's motion alone says), where a first step is set to the
            // feet (otherwise the knees change as before, the body rising).
            let going = rig.first_step_to_feet
                && input.commanded.is_finite()
                && input.commanded.abs() >= 1.0;
            // The nearest a leg came to straight at the last frame.
            let gap = self
                .feet
                .iter()
                .map(|f| f.branch[KNEE_GAP])
                .fold(f32::MAX, f32::min);
            let most = rig.legs[0].chain_length() * KNEE_RISE_MOST;
            for (i, foot) in self.feet.iter_mut().enumerate() {
                // The drawn solve of the last frame left the leg straight:
                // both sides are the same knee there, so it takes the side
                // it wants.
                if foot.branch[KNEE_STRAIGHT] == 1.0 && foot.branch[KNEE_WANTED] != 0.0 {
                    foot.branch[KNEE_SIDE] = foot.branch[KNEE_WANTED];
                }
                let held = foot.branch[KNEE_SIDE];
                let cycle = match rig.knee[i] {
                    KneeSide::Forward => 1.0,
                    KneeSide::Reverse => -1.0,
                };
                // The first step from standing (`first_step`) wants it as its
                // foot leaves the ground: waiting for the motion, the
                // Panther's first swing lifted under a knee on its rest side,
                // bent back to 104.
                let wanted = if self.motion > KNEE_MOTION
                    || (going && self.motion > KNEE_GO_MOTION && !self.settled)
                    || (going && self.first_step && !foot.planted)
                {
                    cycle
                } else if self.motion < KNEE_STAND_MOTION || held == 0.0 || self.settled || stopped
                {
                    rig.knee_rest[i]
                } else {
                    held
                };
                foot.branch[KNEE_WANTED] = wanted;
                // On its rest side with the throttle open: setting off.
                let rest_side = held != 0.0 && held == rig.knee_rest[i] && held != cycle;
                holding |= going && rest_side;
                let waits_to_go = going && rest_side && wanted == cycle;
                if waits_to_go {
                    setting_off = true;
                } else if held != 0.0 && held != wanted {
                    pending = true;
                    // Risen all it may and still bent: change where it is.
                    if self.knee_rise >= most {
                        foot.branch[KNEE_SIDE] = wanted;
                        stuck = true;
                    }
                }
                // A leg lifted on its rest side, setting off, is kicked out
                // straight; changed (or down), let back to the swing's path.
                let kick = foot.branch[KNEE_KICK];
                foot.branch[KNEE_KICK] = if foot.planted {
                    0.0
                } else if waits_to_go {
                    (kick + dt / KNEE_KICK_IN).min(1.0)
                } else {
                    (kick - dt / KNEE_KICK_OUT).max(0.0)
                };
                // Let go, the kick's way is chosen afresh next time.
                if foot.branch[KNEE_KICK] == 0.0 {
                    foot.branch[KNEE_KICK_WAY] = 0.0;
                }
            }
            // The crouch held off while a knee stands on its rest side setting
            // off, and let in after (`KNEE_CROUCH_IN`).
            self.knee_hold = if holding {
                1.0
            } else {
                (self.knee_hold - dt / KNEE_CROUCH_IN).max(0.0)
            };
            self.knee_setoff = setting_off;
            self.knee_near = pending && gap <= KNEE_NEAR;
            self.knee_pending = pending;
            // Changed: the rise is no more than the body stands over its
            // target (it had climbed to its most while the body was held, and
            // took over a second to sink back at the near rate).
            if !pending {
                self.knee_rise = self.knee_rise.min((self.height - self.knee_base).max(0.0));
            }
            self.knee_release = !pending && self.knee_rise > 0.0;
            let step = if gap > KNEE_NEAR {
                KNEE_RISE_FAST
            } else {
                KNEE_RISE_RATE
            } * dt;
            self.knee_rise = if pending && !stuck {
                (self.knee_rise + step).min(most)
            } else {
                (self.knee_rise - step).max(0.0)
            };
        }
        // The creep's share of the stance and the lift, eased as the seed's
        // swing is: read from the speed at once, a sudden stop raised the
        // stance share and dropped the lift in one frame under a foot in
        // the air (a knee folded the wrong way, the Warhawk's, 27 frames).
        let low = self.motion;
        let running = (self.forward * self.run).powi(2);
        let gait_duty = lerp(
            mix.duty,
            mix.duty.min(tuning.run_duty),
            self.forward * self.run,
        );
        let gait_duty = lerp(gait_duty, gait_duty.min(tuning.reverse_duty), backing);
        let unstretched = lerp(tuning.duty_floor.max(gait_duty), gait_duty, low);
        // Turned about, a run's short stance is a walk's while the body is
        // slow: both feet hung in the air over a body all but standing.
        let unstretched = if turnabout > 0.0 {
            let slow = 1.0 - smoother(loco / paced.max(1e-3));
            lerp(
                unstretched,
                unstretched.max(TURNABOUT_DUTY),
                turnabout * slow,
            )
        } else {
            unstretched
        };
        // A stretched stride's stance shortened, so its sweep past the hip
        // (the stance's share of the stride) stays as long as at the run the
        // lab was tuned at.
        let duty = if stretch > 1.0 && tuning.stretch_duty > 0.0 {
            (unstretched / stretch.powf(tuning.stretch_duty))
                .max(STRETCH_DUTY_FLOOR.min(unstretched))
        } else {
            unstretched
        };
        // The lift is measured against the stance foot, so the hips' bob is
        // already out of it: less twice the bob as well, a run's swing came
        // to nothing (the Catapult's 338 to 28) and dragged through the floor.
        let lift = (mix.lift * tuning.lift * lerp(1.0, tuning.run_lift, running))
            .max(chain * tuning.lift_floor)
            * lerp(tuning.creep_lift, 1.0, low);

        // 2. The seed, the hips' own tracks left out.
        let mut raw = vec![0.0_f32; animation.tracks.len()];
        let mut one = Vec::new();
        let run_loop = rig.run.as_ref().unwrap_or(&rig.walk);
        let reverse_loop = rig.reverse.as_ref().unwrap_or(&rig.walk);
        for (l, w) in [&rig.walk, run_loop, reverse_loop].iter().zip(mix.weights) {
            if w <= 1e-4 {
                continue;
            }
            l.seed.raw_at(l.timing.loop_phase(self.phase), &mut one);
            for (r, v) in raw.iter_mut().zip(&one) {
                *r += v * w * self.motion;
            }
        }
        let mut channels = seed::channels(animation, &raw, |i| !rig.hips_track[i]);
        channels.extend_from_slice(input.torso);
        let seed_pose = pose::compose(model, &channels);
        let home_pose = if rig.body_root {
            pose::compose(model, input.torso)
        } else {
            Pose::rest(model)
        };

        // 3. The planner. Each sole's sides where the ground is read
        // across it, and how far.
        let widths = [0, 1].map(|i| {
            let (width, tips) = rig.ground_width(i, tuning);
            (width, tips, tuning.sole_across)
        });
        let middle_target = if moving { 1.0 } else { 0.0 };
        self.stance_middle = if self.started {
            self.stance_middle + (middle_target - self.stance_middle) * ease(dt, STANCE_MIDDLE_EASE)
        } else {
            middle_target
        };
        let lead_share = tuning.lead * lerp(1.0, tuning.reverse_lead, backing);
        let centre_share = lerp(1.0, tuning.reverse_centre, backing);
        let lead = lead_share * (speed / hz) * duty;
        // The torso as drawn, which the hips are fastened to (`hips_lock`),
        // and how far ahead it carries each hip: walking, the leg's stance
        // goes with its hip; standing, the feet stay and the legs reach.
        let locked = rig
            .torso_part
            .filter(|_| tuning.hips_lock > 0.0 && !rig.body_root)
            .map(|part| seed_pose.transforms[part]);
        let hip_ahead = [0, 1].map(|i| {
            let hip = rig.legs[i].joints[0].rest;
            locked.map_or(0.0, |torso| point(&torso, hip)[2] - hip[2])
        });
        let mut neutral = [[0.0_f32; 3]; 2];
        // Landed: each foot set down as it came to the ground (a footstep
        // each, below), or where it is should it not have come to it in
        // time; the hold's release below sets the clock to them.
        if landed {
            for (i, foot) in self.feet.iter_mut().enumerate() {
                if foot.planted {
                    continue;
                }
                let [x, _, z] = foot.target;
                foot.lock = [
                    x,
                    sole_ground(&place, x, z, rig.foot_span[i], widths[i], &ground),
                    z,
                ];
                foot.target = foot.lock;
                foot.planted = true;
                foot.pushing = false;
                foot.swing = 1.0;
                foot.armed = false;
                frame.plants[i] = true;
            }
        }
        // One foot caught up at a time: both at once skipped out together.
        // Released from a shove's hold, the clock set to the feet: its quick
        // steps set them down when they came down, and the clock's own count
        // had a foot that landed in its swing lift again at once while the
        // other stood through an 80 degree turn (the Catapult turning away
        // from another Mech). A foot down alone stands at its stance's middle;
        // both down, the one further behind at its stance's end, stepped
        // first.
        if released {
            let offsets = [0.0, mix.right_down];
            let down = self.feet.map(|f| f.planted && f.rush.is_none());
            let first = match down {
                [true, false] => Some((0, duty * 0.5)),
                [false, true] => Some((1, duty * 0.5)),
                [true, true] => {
                    let back = |f: &FootState| place.to_model(f.lock)[2];
                    let behind = usize::from(back(&self.feet[1]) < back(&self.feet[0]));
                    Some((behind, duty * 0.95))
                }
                [false, false] => None,
            };
            if let Some((leg, at)) = first {
                self.phase = seed::wrap(at + offsets[leg]);
                for (k, foot) in self.feet.iter_mut().enumerate() {
                    foot.leg_phase = seed::wrap(self.phase - offsets[k]);
                    if k == leg {
                        foot.armed = true;
                    }
                }
            }
        }
        // Setting off from standing, a knee that follows the seed has the
        // clock set to its feet: both stand at home, where a stance has its
        // middle, so the left takes up its stance's middle and the right its
        // swing's, stepping first. Started where the clock stood, the left
        // took a whole stance from home and trailed 367 behind its hip for a
        // stance's end of 272, the body let down 84 under its crouch to reach
        // it (the Panther's first step, 2026-11-16; the knee's fixed side
        // likewise, so not the knee's doing).
        if set_off {
            self.phase = seed::wrap(duty * 0.5);
            let offsets = [0.0, mix.right_down];
            for (k, foot) in self.feet.iter_mut().enumerate() {
                foot.leg_phase = seed::wrap(self.phase - offsets[k]);
                foot.armed = true;
            }
        }
        let mut catching = self.feet.iter().any(|f| f.rush.is_some());
        // Where the body stood at the last frame, and how far it has turned
        // since, radians: a skate's feet are carried from where they were
        // drawn there.
        let last = self
            .last_place
            .filter(|_| skating || air)
            .map(|(at, heading)| {
                (
                    Placement::new(at, heading),
                    wrap_angle((input.heading_degrees - heading).to_radians()),
                )
            });
        let placed_height = self.height;
        let topple = self.topple;
        let first_step = self.first_step;
        let mut first_skip = 0.0_f32;
        // Turned about and slow, a foot waits for the other to come down
        // before it lifts: stepped on their own (one by the clock, one caught
        // up), both hung in the air.
        let waits = turnabout > 0.0 && loco < paced;
        let mut on_ground = self.feet.map(|f| f.planted);
        for (i, foot) in self.feet.iter_mut().enumerate() {
            let home = posed(&home_pose, rig.legs[i].foot[0].part, rig.sole[i]);
            // In the air: each foot carried with the body from where it was
            // drawn at the last frame and eased toward its pose's place
            // under the hips, the leg as it stands home: drawn up and
            // gathered in for the tuck, the leading foot forward and the
            // other back, reaching down for the brace. Through the launch a
            // foot that was down holds where it pushed off, its leg
            // straightening as the body rises. Never past its leg's reach
            // (from the hip as the body stood at the last frame, the leg's
            // end its foot offset above the sole), nor into the ground.
            if air {
                let under = |x: f32, z: f32| {
                    sole_ground(&place, x, z, rig.foot_span[i], widths[i], &ground)
                };
                // Caught, a foot already down stays down; off the ground
                // again, it is in the air again.
                if foot.planted && input.supported {
                    foot.lock[1] = under(foot.lock[0], foot.lock[2]);
                    foot.target = foot.lock;
                    neutral[i] = foot.lock;
                    frame.footholds[i] = foot.lock;
                    frame.down[i] = true;
                    continue;
                }
                foot.planted = false;
                let out = rig.legs[i].joints[0].rest[0] - rig.pelvis[0];
                let leads = i == self.lead;
                let tuck =
                    self.tuck * tuning.leap_tuck * chain * if leads { LEAP_LEAD_TUCK } else { 1.0 };
                let along = self.tuck * tuning.leap_lead * chain * if leads { 1.0 } else { -1.0 };
                // In the body's frame (the model's, its height taken off).
                let goal = [
                    home[0] - out * LEAP_GATHER * self.tuck,
                    home[1] + tuck - self.air_brace * tuning.leap_reach,
                    home[2] + along,
                ];
                // Toppled, the legs tip with the body, and brace for the
                // ground under it: tipped whole, the Catapult's feet came
                // down 60 behind a level fall's off the lab's ledge at a
                // run (the righting not yet done in their spring), and the
                // Timber Wolf's stance ran out of reach after it.
                let goal = if topple == [0.0; 2] {
                    goal
                } else {
                    let tip = topple.map(|v| v * (1.0 - self.air_brace));
                    tipped(rig.pelvis, tip, goal)
                };
                let launch = self.launching && self.air_time < tuning.leap_launch && foot.pushing;
                let mut at = match foot.model_at.filter(|_| !launch && !first) {
                    // A critically damped spring from where it was drawn
                    // against the body and as it was moving there: eased
                    // from rest, a run's swing jumped 107 in the first
                    // frame; at the launch's end a foot still on the ground
                    // goes on from its own pace, not the body's.
                    Some(from) => {
                        let omega = LEAP_SPRING / tuning.leap.max(1e-3);
                        let fade = (-omega * dt).exp();
                        let mut m = goal;
                        for (k, m) in m.iter_mut().enumerate() {
                            let y = from[k] - goal[k];
                            *m += (y + (foot.rate[k] + omega * y) * dt) * fade;
                        }
                        place.to_world([m[0], m[1] + self.height, m[2]])
                    }
                    None if launch => foot.lock,
                    None => place.to_world([goal[0], goal[1] + self.height, goal[2]]),
                };
                let rest = rig.legs[i].joints[0].rest;
                let rest = if topple == [0.0; 2] {
                    rest
                } else {
                    tipped(rig.pelvis, topple, rest)
                };
                let hip = place.to_world([rest[0], rest[1] + self.height, rest[2]]);
                let lift = rig.foot_offset[i][1];
                let d = [at[0] - hip[0], at[1] + lift - hip[1], at[2] - hip[2]];
                let far = d[0].hypot(d[1]).hypot(d[2]);
                // A leg as it stands home may stand straighter than that (the
                // Commando's does), but not quite straight: held at its
                // standing, the Commando's legs were out of reach in the air
                // 72 frames of a jump.
                let standing = [
                    home[0] - rest[0],
                    home[1] + lift - rest[1],
                    home[2] - rest[2],
                ];
                let chain_i = rig.legs[i].chain_length();
                let most = (chain_i * LEAP_REACH_MOST)
                    .max(standing[0].hypot(standing[1]).hypot(standing[2]))
                    .min(chain_i * LEAP_REACH_STRAIGHT);
                if far > most {
                    let k = most / far;
                    at = [
                        hip[0] + d[0] * k,
                        hip[1] + d[1] * k - lift,
                        hip[2] + d[2] * k,
                    ];
                }
                at[1] = at[1].max(under(at[0], at[2]));
                foot.swing = (foot.swing + dt / LEAP_TURN).min(1.0);
                foot.target = at;
                // Caught, a foot come to the ground is set down there.
                if input.supported && at[1] <= under(at[0], at[2]) + LEAP_TOUCH_NEAR {
                    foot.lock = [at[0], under(at[0], at[2]), at[2]];
                    foot.target = foot.lock;
                    foot.planted = true;
                    foot.pushing = false;
                    foot.swing = 1.0;
                    foot.armed = false;
                    frame.plants[i] = true;
                }
                neutral[i] = foot.target;
                frame.footholds[i] = foot.target;
                frame.down[i] = foot.planted;
                continue;
            }
            // The stance's middle, gone quickly once the Mech stops, so a stop
            // steps home at once (faded with the seed's swing instead, the
            // feet stepped after a moving home for over a second); quickly,
            // not at once: dropped in a frame as the speed fell under the
            // moving threshold, it jumped a swinging foot's foothold (the
            // Catapult's reverse loop stands 137 back: 50 in a frame).
            let centre = mix.centre[i] * centre_share * self.motion * self.stance_middle;
            // Home and the stance's middle turned with the hips about the
            // pelvis.
            let (mut x, mut z) = (home[0], home[2] + centre);
            // On a ramp, the stance moved uphill, where the leg reaches as
            // far ahead as behind (ADR 0168).
            if ramp_shift != 0.0 {
                z += ramp_shift * self.motion * self.stance_middle;
            }
            // Braced for a skate, the feet set wider.
            if self.skate_brace > 0.0 && tuning.skate_spread > 0.0 {
                let out = rig.legs[i].joints[0].rest[0] - rig.pelvis[0];
                x += out * tuning.skate_spread * self.skate_brace;
            }
            if turn_yaw != 0.0 {
                let (sin, cos) = turn_yaw.to_radians().sin_cos();
                // Its hips fastened to the torso, a leg turns about its hip.
                let about = match locked {
                    Some(_) => rig.legs[i].joints[0].rest,
                    None => rig.pelvis,
                };
                let (dx, dz) = (x - about[0], z - about[2]);
                x = about[0] + dx * cos + dz * sin;
                z = about[2] - dx * sin + dz * cos;
            }
            if hip_ahead[i] != 0.0 {
                z += hip_ahead[i] * self.motion * self.stance_middle;
            }
            // Led by the way the foot goes back past the body: round a turn
            // at its own speed (the turn's centre out on model +x for a
            // positive turn), and across as far as the steps follow the
            // body's drift.
            let omega = self.turning.to_radians() * tuning.turn_lead;
            let lead = if tuning.turn_lead > 0.0 {
                lead_share * ((speed - omega * x) / hz) * duty
            } else {
                lead
            };
            if drift != 0.0 {
                x += lead_share * ((drift + tuning.drift_step * omega * z) / hz) * duty;
            }
            let mut local = [x, z + lead];
            // Setting off from standing (`first_step`), a swing comes down no
            // further ahead than its leg reaches from the hip as the body
            // stands: on the steady lead the Panther's first step came down
            // 290 ahead, the body sank 28 in four frames to reach it, and the
            // other leg, still planted on its rest side, bent back from 72
            // behind its line to 119 (the owner, 2026-11-16).
            if first_step && !foot.planted {
                let rest = rig.legs[i].joints[0].rest;
                let [along, up] = rig.foot_offset[i];
                let h = rest[1] + placed_height - up;
                let r = rig.legs[i].chain_length() * FIRST_STEP_REACH;
                let ahead = (r * r - h * h).max(0.0).sqrt();
                let capped = local[1].min(rest[2] + ahead - along);
                foot.first_short = local[1] - capped;
                local[1] = capped;
            }
            // Turned about, no foothold is further from its hip than the leg
            // reaches as the body stands.
            let within = (turnabout > 0.0).then(|| {
                let rest = rig.legs[i].joints[0].rest;
                let [along, up] = rig.foot_offset[i];
                let h = rest[1] + placed_height.min(self.knee_base) - up;
                let r = rig.legs[i].chain_length() * TURNABOUT_REACH;
                let out = (r * r - h * h).max(0.0).sqrt();
                [rest[2] - along - out, rest[2] - along + out]
            });
            if let Some([back, ahead]) = within {
                local[1] = lerp(local[1], local[1].clamp(back, ahead), turnabout);
            }
            let mut n = place.to_world([local[0], 0.0, local[1]]);
            let span = rig.foot_span[i];
            let under = |x: f32, z: f32| sole_ground(&place, x, z, span, widths[i], &ground);
            n[1] = under(n[0], n[2]);
            // Over a drop deeper than a leg steps down, the foothold is
            // drawn in toward the body's centre, which the simulation stands
            // on its ground, to the edge and a little on: reaching for the
            // street a storey below, the Catapult on a building's edge sank
            // into the roof.
            let floor = input.position[1] - chain * tuning.ledge_step;
            if tuning.ledge_step > 0.0 && n[1] < floor {
                let at = |t: f32| {
                    let p = place.to_world([local[0] * (1.0 - t), 0.0, local[1] * (1.0 - t)]);
                    (p, under(p[0], p[2]))
                };
                if at(1.0).1 >= floor {
                    let (mut over, mut on) = (0.0_f32, 1.0_f32);
                    for _ in 0..LEDGE_BISECTIONS {
                        let t = 0.5 * (over + on);
                        if at(t).1 >= floor {
                            on = t;
                        } else {
                            over = t;
                        }
                    }
                    let reach = local[0].hypot(local[1]).max(1e-3);
                    let t = (on + LEDGE_MARGIN * (span[1] - span[0]) / reach).min(1.0);
                    let (p, h) = at(t);
                    n = [p[0], h, p[2]];
                    local = [local[0] * (1.0 - t), local[1] * (1.0 - t)];
                }
            }
            neutral[i] = n;
            let offset = if i == 0 { 0.0 } else { mix.right_down };
            let leg_phase = seed::wrap(self.phase - offset);
            // The clock's say: down while the leg's phase is in its stance.
            let stance = leg_phase < duty;
            if !self.started {
                foot.planted = stance;
                foot.lock = n;
                foot.swing_from = n;
                foot.lift_model = local;
                foot.leg_phase = leg_phase;
                foot.swing = if stance {
                    0.0
                } else {
                    ((leg_phase - duty) / (1.0 - duty).max(1e-4)).clamp(0.0, 1.0)
                };
                foot.armed = stance;
            }
            // The phase only goes on: how far this leg's went this frame,
            // and whether it came round to its touch-down.
            let advance = seed::wrap(leg_phase - foot.leg_phase);
            if leg_phase < foot.leg_phase {
                foot.armed = true;
            }
            foot.leg_phase = leg_phase;
            // A skate drags each planted foot with the body: carried from
            // where it was drawn at the last frame (its place and heading
            // against the body kept, through a turn too) and slid home under
            // the hips over `skate`, never lifted, its height re-read from
            // the ground under it as a planted foot's is. A quick step's
            // start is carried too: a foot set down as the skate begins lands
            // under the body, not reaching back for where it lifted (750
            // behind after a quarter second at a skate's speed).
            let dragged = skating && foot.planted && foot.rush.is_none();
            if let Some((last, turned)) = &last {
                let carry = |w: [f32; 3]| place.to_world(last.to_model(w));
                if dragged {
                    let at = carry(foot.lock);
                    let k = ease(dt, tuning.skate);
                    foot.lock = [lerp(at[0], n[0], k), at[1], lerp(at[2], n[2], k)];
                    if let Some(lock) = foot.yaw_lock.as_mut() {
                        let free = foot.free.map_or(*lock, |f| f + turned);
                        *lock = lerp_angle(*lock + turned, free, k);
                    }
                } else if foot.rush.is_some() {
                    foot.swing_from = carry(foot.swing_from);
                }
            }
            // Out of a skate, a planted foot left further from its hip than
            // `skate_reach` of the leg slides after the body, no faster than
            // the body went this frame (where the leg stands straighter
            // than that under its hip, the foot was snapped under it, 250
            // in a frame), and lifts at its stance's end: the walk is given
            // the body's speed back from standing, the body at a run.
            let mut slid = false;
            if tuning.skate_reach > 0.0
                && self.skated
                && !holding
                && foot.planted
                && foot.rush.is_none()
            {
                let rest = rig.legs[i].joints[0].rest;
                let hip = place.to_world([rest[0], rest[1] + self.height, rest[2]]);
                let h = hip[1] - foot.lock[1] - rig.foot_offset[i][1];
                let r = rig.legs[i].chain_length() * tuning.skate_reach;
                let (dx, dz) = (foot.lock[0] - hip[0], foot.lock[2] - hip[2]);
                let d = dx.hypot(dz);
                let back = (r * r - h * h).max(0.0).sqrt();
                if r > h && d > back {
                    let went = self.last_place.map_or(0.0, |(at, _)| {
                        (input.position[0] - at[0]).hypot(input.position[2] - at[2])
                    });
                    let k = (d - (d - back).min(went)) / d;
                    foot.lock = [hip[0] + dx * k, foot.lock[1], hip[2] + dz * k];
                    slid = true;
                }
            }
            let away = (foot.lock[0] - n[0]).hypot(foot.lock[2] - n[2]);
            // Through a shove's hold, and until it has stepped in its turn
            // since, a planted foot its leg cannot reach is caught up at once:
            // held planted while the bounce carried the body back and then
            // forward past it, the Commando's legs ran out of reach and its
            // body sank from 430 to 154 (a stride, the rule outside, is 1,500
            // at its run); started from the hold into a running turn, the
            // Timber Wolf's first stance lasted 1.2 s, its leg out of reach.
            // Through the hold, one far from where it belongs is caught too.
            let caught = tuning.shove_hold > 0.0
                && !catching
                && ((holding && (self.clamped[i] || away > walk_stride * CATCH_AWAY))
                    || (self.recovering[i] && self.clamped[i]))
                && away > walk_stride * tuning.home_tolerance;
            let stretched = foot.planted
                && !dragged
                && (away > stride * tuning.rush_strides
                    || (self.clamped[i] && away > stride * tuning.rush_strides * 0.5)
                    || self.over_reach[i]
                    || caught);
            if stretched && foot.rush.is_none() {
                foot.swing_from = foot.lock;
                foot.planted = false;
                foot.rush = Some(0.0);
                catching = true;
            }
            // A planted foot lifts when its phase leaves the stance, once it
            // has come round since it landed; or, landed out of step (a
            // quick step home), once the body has left it as far behind as a
            // stance's end does: waiting for its turn alone, it was dragged
            // half a stride behind a Mech that sped off.
            let behind = away >= stride * duty;
            if !foot.planted {
                foot.travelled[0] += drift * dt;
                foot.travelled[1] += speed * dt;
            }
            // A shove sets a swinging foot down at once (a quick step), and
            // so does a skate's start.
            if (shoved || skate_began) && !foot.planted && foot.rush.is_none() {
                foot.swing_from = match &last {
                    Some((last, _)) => place.to_world(last.to_model(foot.target)),
                    None => foot.target,
                };
                // Set down from the height it swung at: from the ground
                // under it (as a shove's), a run's swing dropped 75 in a
                // frame, into the ground.
                (foot.rush_lift, foot.rush_tilt) = if skate_began {
                    let [x, y, z] = foot.swing_from;
                    (
                        (y - under(x, z)).max(0.0),
                        swing_lift(foot.swing, tuning.run_lift_hold * running),
                    )
                } else {
                    (0.0, 0.0)
                };
                foot.rush = Some(0.0);
            }
            if foot.planted
                && !dragged
                && foot.rush.is_none()
                && !stance
                && (foot.armed || behind || slid)
                && (!waits || on_ground[1 - i])
            {
                on_ground[i] = false;
                if !holding {
                    self.recovering[i] = false;
                }
                if over <= 0.05 {
                    self.unstepped[i] = false;
                }
                foot.swing_from = foot.lock;
                let at = place.to_model(foot.lock);
                foot.lift_model = [at[0], at[2]];
                foot.travelled = [0.0; 2];
                foot.planted = false;
                foot.swing = 0.0;
            }
            if let Some(r) = foot.rush {
                let r = r + dt / tuning.rush_seconds;
                if r >= 1.0 {
                    foot.rush = None;
                    (foot.rush_lift, foot.rush_tilt) = (0.0, 0.0);
                    foot.lock = n;
                    foot.planted = true;
                    foot.armed = stance;
                    frame.plants[i] = true;
                    foot.target = foot.lock;
                } else {
                    foot.rush = Some(r);
                    let k = smoother(r);
                    let bump = 0.5 - 0.5 * (std::f32::consts::TAU * r).cos();
                    let x = lerp(foot.swing_from[0], n[0], k);
                    let z = lerp(foot.swing_from[2], n[2], k);
                    let y = swing_path(foot.swing_from, n, k, &under).max(under(x, z));
                    let lift = lift * (1.0 - tuning.descent_lift * down * (1.0 - k));
                    let raised = if foot.rush_lift > 0.0 {
                        (foot.rush_lift * (1.0 - k)).max(lift * bump)
                    } else {
                        lift * bump
                    };
                    foot.target = [x, y + raised, z];
                }
            } else if foot.planted {
                foot.lock[1] = under(foot.lock[0], foot.lock[2]);
                foot.target = foot.lock;
            } else {
                // The swing's own progress, never back, coming down at the
                // clock's touch-down: what is left of it covered in step with
                // what is left of the leg's phase to its touch-down, and where
                // the clock is already there, over a quick step's time. Read
                // as a share of the swing's share of the loop, a stance share
                // that grew as the Mech braked from a run ran a swing
                // backwards and landed it at once on the foothold ahead (the
                // remade Catapult's, 900 units in a frame); one that grew
                // through a stop finished it early, out of step.
                let to_touch = if stance { 0.0 } else { 1.0 - leg_phase };
                let quickest = (hz * tuning.rush_seconds).max(1e-3);
                let rate = ((1.0 - foot.swing) / to_touch.max(1e-6)).min(1.0 / quickest);
                foot.swing = (foot.swing + rate * advance).min(1.0);
                let s = foot.swing;
                if s >= 1.0 {
                    foot.lock = n;
                    // Turned about, it comes down as near its foothold as its
                    // pace has brought it.
                    if let Some(was) = foot.model_at.filter(|_| turnabout > 0.0) {
                        let to = place.to_model(n);
                        let most = (chain * TURNABOUT_PACE + speed.abs()) * dt;
                        let (dx, dz) = (to[0] - was[0], to[2] - was[2]);
                        let far = dx.hypot(dz);
                        if far > most {
                            let at = [was[0] + dx * most / far, 0.0, was[2] + dz * most / far];
                            foot.lock = place.to_world(at);
                        }
                    }
                    foot.planted = true;
                    foot.armed = stance;
                    frame.plants[i] = true;
                    foot.lock[1] = under(foot.lock[0], foot.lock[2]);
                    foot.target = foot.lock;
                    // A first step set down short: the clock goes on by as
                    // much of a stride, so the foot stands where its stance
                    // has got to (held to its own count, the Panther's first
                    // stance ran on to 314 behind for a steady 240, the body
                    // let down 59).
                    if first_step && foot.first_short > 0.0 && stride > 0.0 {
                        first_skip = first_skip.max(foot.first_short / stride);
                    }
                    foot.first_short = 0.0;
                } else {
                    let k = smoother(s);
                    let bump = swing_lift(s, tuning.run_lift_hold * running);
                    // Carried with the turn, the place it swings from is
                    // where the lift-off would stand had the body gone
                    // straight: behind it by as far as it has gone (and
                    // across, as far as the steps follow its drift). At a
                    // run, by `run_carry`, it recedes no further behind the
                    // hip than the leg reaches, and is carried on with the
                    // body from there: left where it lifted, a long swing's
                    // foot was out of reach behind the hip while the body
                    // ran on (the Commando's at its stock 1,800); carried
                    // whole, a swing that never needed it came forward
                    // under the hip at the top of its lift, nearer than the
                    // leg folds (the Dire Wolf's knee flipped running up
                    // the hill).
                    let carry = tuning.run_carry * running;
                    let from = if tuning.turn_carry > 0.0 || carry > 0.0 {
                        let [ax, az] = foot.lift_model;
                        let [across, along] = foot.travelled;
                        let straight = place.to_world([ax - across, 0.0, az - along]);
                        let w = tuning.turn_carry * smoother(s / CARRY_IN);
                        let held = if carry > 0.0 {
                            let rest = rig.legs[i].joints[0].rest;
                            let hip = place.to_world([rest[0], rest[1] + self.height, rest[2]]);
                            // Below the hip as the foot stands now (lifted,
                            // over the ground it has come to): against the
                            // place it lifted from, a climb's hip rose away
                            // from it and held a swing that was in reach.
                            let h = hip[1] - foot.target[1] - rig.foot_offset[i][1];
                            let r = rig.legs[i].chain_length() * RUN_CARRY_REACH;
                            // On a slope the ground a trailing foot stands
                            // on falls away behind (or rises, going down), so
                            // how far back it may be and how far below the hip
                            // it then is are found together. Read off the
                            // last frame's height alone, each frame's answer
                            // undid the one before: running up 22 degrees the
                            // Stalker's trailing foot jumped 100 to and fro
                            // every frame and its thigh shook by 18 degrees
                            // (the owner, 2026-12-23: "a small wobble in each
                            // of it's thighs while walking up-hill").
                            let rises = -eased.to_radians().tan();
                            let back = if rises == 0.0 {
                                (r * r - h * h).max(0.0).sqrt()
                            } else {
                                let now = rest[2] - place.to_model(foot.target)[2];
                                carry_back(r, h - rises * now, rises)
                            };
                            // The travel that leaves it `back` behind the
                            // hip; none where it lifted further back.
                            let most = (az - rest[2] + back).max(0.0);
                            let c = carry.min(1.0) * smoother(s / RUN_CARRY_IN);
                            lerp(along, along.min(most), c)
                        } else {
                            along
                        };
                        let carried = place.to_world([ax - across, 0.0, az - held]);
                        [
                            lerp(foot.swing_from[0], straight[0], w) + carried[0] - straight[0],
                            foot.swing_from[1],
                            lerp(foot.swing_from[2], straight[2], w) + carried[2] - straight[2],
                        ]
                    } else {
                        foot.swing_from
                    };
                    // Turned about, the place it swings from is held in reach
                    // too: the run's own hold ([`Tuning::run_carry`]) goes
                    // with the run, and the foot was swept back to where it
                    // had lifted, long behind.
                    let from = match within {
                        Some([back, ahead]) => {
                            let m = place.to_model(from);
                            let held = place.to_world([m[0], 0.0, m[2].clamp(back, ahead)]);
                            [
                                lerp(from[0], held[0], turnabout),
                                from[1],
                                lerp(from[2], held[2], turnabout),
                            ]
                        }
                        None => from,
                    };
                    let x = lerp(from[0], n[0], k);
                    let z = lerp(from[2], n[2], k);
                    // No faster over the body than a swing goes.
                    let (x, z) = match foot.model_at.filter(|_| turnabout > 0.0) {
                        Some(was) => {
                            let to = place.to_model([x, 0.0, z]);
                            let most = (chain * TURNABOUT_PACE + speed.abs()) * dt;
                            let (dx, dz) = (to[0] - was[0], to[2] - was[2]);
                            let far = dx.hypot(dz);
                            if far > most {
                                let w = place.to_world([
                                    was[0] + dx * most / far,
                                    0.0,
                                    was[2] + dz * most / far,
                                ]);
                                (w[0], w[2])
                            } else {
                                (x, z)
                            }
                        }
                        None => (x, z),
                    };
                    // To the foothold's height where it is now. (Read ahead
                    // where it would be at touch-down, a run up a hill climbed
                    // the swing early, high behind the hip, and folded the
                    // Warhawk's knee the wrong way; it did nothing for the
                    // steps, whose stutter was the stride's slope.)
                    let y = swing_path(from, n, k, &under).max(under(x, z));
                    let lift = lift * (1.0 - tuning.descent_lift * down * (1.0 - k));
                    // Never aimed nearer the hip than the leg folds: a high
                    // swing under a hip the body had just lowered buckled the
                    // knee the wrong way (the Dire Wolf's and the Warhawk's,
                    // running up the hill). The hip as the body stood at the
                    // last frame; the leg's end stands its foot offset above
                    // the sole.
                    let rest = rig.legs[i].joints[0].rest;
                    let hip = place.to_world([rest[0], rest[1] + self.height, rest[2]]);
                    let across = (x - hip[0]).hypot(z - hip[2]);
                    let fold = rig.least_reach[i] * 1.1;
                    let under_hip = (fold * fold - across * across).max(0.0).sqrt();
                    let highest = hip[1] - under_hip - rig.foot_offset[i][1];
                    let y = (y + lift * bump).min(highest).max(under(x, z));
                    foot.target = [x, y, z];
                }
            }
            frame.footholds[i] = foot.target;
            frame.down[i] = foot.planted;
        }
        if first_skip > 0.0 {
            self.phase = seed::wrap(self.phase + first_skip);
            for foot in &mut self.feet {
                foot.leg_phase = seed::wrap(foot.leg_phase + first_skip);
            }
        }
        self.started = true;
        let home_tolerance = walk_stride * tuning.home_tolerance;
        self.settled = self.feet.iter().zip(&neutral).all(|(foot, n)| {
            foot.planted && (foot.lock[0] - n[0]).hypot(foot.lock[2] - n[2]) <= home_tolerance
        });
        frame.settled = self.settled;

        // 4. The body.
        let support = |i: usize| -> f32 {
            let foot = &self.feet[i];
            let at = if foot.planted {
                ground(foot.lock[0], foot.lock[2])
            } else {
                ground(foot.target[0], foot.target[2]).min(neutral[i][1])
            };
            at - input.position[1]
        };
        // Over the lower foot, a little toward the higher: the solve below
        // lowers it for a foot out of reach and raises it for one folded
        // too tight.
        let (s0, s1) = (support(0), support(1));
        // On a ramp, walking, the slope's own plane through the origin taken
        // out of each foot's ground first (ADR 0168), so on a plane the body
        // stands over the ground under it as on the level, and reads only
        // what departs from the plane (a bump, a step). Read over its feet,
        // a swinging foot's ground is its landing's, always ahead: going
        // down the body stood over the lower ground ahead (the Catapult's
        // pelvis 620 against flat's 730, 30 degrees down), going up over
        // the higher (786), and the stance moved uphill raised it more.
        let level = ramp * tuning.ramp_level * self.motion;
        let (s0, s1) = if level > 0.0 {
            let fall = eased.to_radians().tan();
            let off = |w: [f32; 3]| level * fall * place.to_model(w)[2];
            let flat = |i: usize| -> f32 {
                let foot = &self.feet[i];
                let at = if foot.planted {
                    ground(foot.lock[0], foot.lock[2]) + off(foot.lock)
                } else {
                    (ground(foot.target[0], foot.target[2]) + off(foot.target))
                        .min(neutral[i][1] + off(neutral[i]))
                };
                at - input.position[1]
            };
            (flat(0), flat(1))
        } else {
            (s0, s1)
        };
        let reach = chain * tuning.height_reach;
        let lowest = (s0.min(s1) + tuning.toward_higher * (s0 - s1).abs()).clamp(-reach, reach);
        // In the air, over the feet as the Mech stands on its ground.
        let lowest = if air {
            -self.stand_gap.unwrap_or(0.0)
        } else {
            lowest
        };
        // A stance a stretched stride shortened keeps the body's step motion
        // in its time against the footfalls: risen to its top late in the
        // stance, a shorter stance lifted the foot at the top with its leg
        // straight (the Timber Wolf's at its stock 1,500, 23 frames out of
        // reach).
        let bob_phase = if duty < unstretched {
            stance_warp(self.phase, duty, unstretched)
        } else {
            self.phase
        };
        let dip = 0.5 + 0.5 * (std::f32::consts::TAU * 2.0 * (bob_phase - mix.hips_low)).cos();
        // Setting off, the body's crouch, bob and arc held off while a knee
        // stands on its rest side (`knee_hold`, zero but for a knee that
        // follows the seed): the bob alone let the Panther's hips down 22 on
        // its first step, bending its waiting leg back from 72 to 98.
        let walked = 1.0 - smoother(self.knee_hold);
        let bob = walked
            * self.motion
            * tuning.bob
            * lerp(1.0, tuning.run_bob, running)
            * lerp(1.0, tuning.reverse_bob, backing)
            * mix.hips_bob
            * 2.0
            * (0.5 - dip);
        // The run's arc (Phaethon's run): lowest at each foot's mid-stance,
        // highest between, where a run under a half's stance is off the
        // ground.
        let hump = 0.5 - 0.5 * (std::f32::consts::TAU * (2.0 * self.phase - duty)).cos();
        let arc =
            walked * self.motion * running * chain * (tuning.run_rise * hump - tuning.run_compress);
        let crouch = walked * self.motion * (mix.hips_mean - tuning.crouch * chain);
        self.knee_base = lowest + crouch;
        let height_target =
            lowest + self.knee_rise + crouch - self.motion * tuning.descent_crouch * chain * down;
        // On a ramp, walking, the body lowered (ADR 0168).
        let height_target = if ramp > 0.0 && tuning.ramp_crouch != 0.0 {
            height_target - self.motion * tuning.ramp_crouch * chain * ramp
        } else {
            height_target
        };
        // Braced for a skate: crouched, and leaning back against the way
        // the body is pushed, its feet dragged behind it (a positive pitch
        // tips the nose down, a positive roll the top toward -x); the lean
        // read from the speed fed, faded in below the creep.
        let skate_brace = (self.skate_brace > 0.0).then(|| {
            let lean = tuning.skate_lean * self.skate_brace / fed_going.max(creep).max(1e-3);
            (
                -lean * fed_speed,
                lean * fed_drift,
                tuning.skate_crouch * chain * self.skate_brace,
            )
        });
        let height_target = match skate_brace {
            Some((_, _, crouch)) => height_target - crouch,
            None => height_target,
        };
        let lean = if slope_pitch * travel > 0.0 {
            tuning.lean_down
        } else {
            tuning.lean
        };
        // The origin stands on the ground under the centre, which a step's
        // riser raises at once, and a height eased against it jumped the
        // body with it (the remade Catapult's walk over the bench's steps:
        // 81 in a frame): what the origin moves faster than a slope does
        // is carried, so the body crosses a riser smoothly. Carried whole,
        // the body trailed a steady climb by the easing's lag, and a run up
        // a hill folded its legs too tight. In the air the body goes with
        // the origin, and the catch's drop was carried in section 1.
        if let Some(was) = self.origin_y.replace(input.position[1]) {
            let moved = input.position[1] - was;
            if !air && !touchdown {
                // The slope it stands on (eased, read either side) rises
                // this fast at its speed, with a little to spare; a riser
                // jumps far past it.
                let slope_most = input.speed.abs() * (steep + 0.1) * dt;
                self.height -= moved - moved.clamp(-slope_most, slope_most);
            }
        }
        if first || !self.height.is_finite() || !self.pitch.is_finite() || !self.roll.is_finite() {
            self.height = height_target;
            self.pitch = slope_pitch * lean;
            self.roll = slope_roll * tuning.lean;
        }
        // Let down at the descent's pace from where it was caught: while its
        // feet are still coming down, on past its standing by up to
        // `LEAP_SETTLE` of the leg (a leg that stands straight reaches the
        // ground no sooner), then eased back.
        let floor = if air && input.supported {
            height_target - chain * LEAP_SETTLE
        } else {
            height_target
        };
        if self.letdown > 0.0 && self.height > floor {
            self.height = (self.height - self.letdown * dt).max(floor);
        } else {
            self.letdown = 0.0;
            let was = self.height;
            // Standing settled, no higher than its legs reached (`stand_reach`).
            if !self.settled || rig.knee_follows_seed {
                self.stand_reach = None;
            }
            let height_target = self
                .stand_reach
                .map_or(height_target, |r| height_target.min(r));
            self.height += (height_target - self.height) * ease(dt, tuning.ease_height);
            // Near straight, whatever lifts the body (the rise, the walk's
            // own crouch easing out as it stops: 3 a frame) lifts it no
            // faster than `KNEE_RISE_RATE`: the knee passed straight in one
            // frame either side, 24.
            if self.knee_near {
                self.height = self.height.min(was + KNEE_RISE_RATE * dt);
            }
            // Sinking back after the change, the legs let go: it does not
            // rise (the walk's crouch easing out lifted it 16 on straight
            // legs, its feet off the ground).
            if self.knee_release {
                self.height = self.height.min(was);
            }
        }
        self.pitch += (slope_pitch * lean - self.pitch) * ease(dt, tuning.ease_lean);
        self.roll += (slope_roll * tuning.lean - self.roll) * ease(dt, tuning.ease_lean);
        // The step's own motion: the hips yaw, the swing hip leading, and
        // roll over the stance leg, once a stride; the body pitches with the
        // bob's dip, twice. Leg 0 comes down at phase 0, and `side` is its
        // side, so each turns the right way whichever leg it is.
        let side = rig.legs[0].joints[0].rest[0].signum();
        let turn = std::f32::consts::TAU * self.phase;
        // The swing hip leads the way the Mech goes: in reverse a foot lands
        // behind, and a hip led forward pulled away from it (the Rakshasa's
        // reverse, its legs at their reach, slid 6.6).
        let step_yaw = -side * travel * self.motion * tuning.hip_yaw * turn.cos();
        // Into a turn the body banks toward the turn's centre (model +x for
        // a positive turn; a positive roll tips the top toward -x).
        let step_roll =
            -side * self.motion * tuning.hip_roll * (turn - std::f32::consts::PI * duty).cos();
        let step_roll = if tuning.turn_bank > 0.0 {
            let pull = speed * self.turning.to_radians() / GRAVITY;
            step_roll - tuning.turn_bank * pull.atan().to_degrees()
        } else {
            step_roll
        };
        // A shove's recoil: the body thrown away from the hit over its
        // planted feet (pitched back by a shove back, rolled away from one
        // across; a positive pitch tips the nose down), and dipped, fullest
        // `RECOIL_PEAK` after it and gone in about half a second. The spring
        // stepped exactly, at any frame's time.
        let omega = 1.0 / RECOIL_PEAK;
        let fade = (-omega * dt).exp();
        for (x, v) in self.recoil.iter_mut().zip(self.recoil_rate.iter_mut()) {
            let carried = *v + omega * *x;
            let at = (*x + carried * dt) * fade;
            *v = (*v - omega * carried * dt) * fade;
            *x = at.clamp(-RECOIL_MOST, RECOIL_MOST);
        }
        let kick = self.recoil;
        let step_roll = step_roll - tuning.shove_pitch * kick[1];
        // Braced, leaning into what it pushes against.
        let brace_lean =
            tuning.brace_lean * self.brace * if input.commanded < 0.0 { -1.0 } else { 1.0 };
        // The step's own rise and tip: in the air, faded from where they
        // stood as it left the ground. Told the body stopped at once, the
        // stance share a run had stretched came back in a frame and moved
        // the run's arc with it (the Commando's pelvis 40 in a frame).
        // (On its ground, summed as before the leap, to the last bit.)
        // The run's lean, as much less as the body goes slower than
        // `run_lean_speed` (the owner, 2026-11-22: less for the slower Mechs).
        let lean_share = if tuning.run_lean_speed > 0.0 {
            (speed.abs() / tuning.run_lean_speed).min(1.0)
        } else {
            1.0
        };
        let run_lean = self.motion * running * tuning.run_lean * lean_share * (1.0 - down);
        let step_tip =
            self.motion * (mix.hips_pitch + tuning.step_pitch * (2.0 * dip - 1.0)) + run_lean;
        let pitch = if air {
            self.step_was = self.step_was.map(|v| v * (1.0 - ease(dt, tuning.leap)));
            self.pitch + self.step_was[1] + tuning.shove_pitch * kick[0] + brace_lean
        } else {
            self.step_was = [bob + arc, step_tip];
            self.pitch
                + self.motion * (mix.hips_pitch + tuning.step_pitch * (2.0 * dip - 1.0))
                + run_lean
                + tuning.shove_pitch * kick[0]
                + brace_lean
        };
        // The lean across rolls the hips and the body as the step's roll
        // does, the legs' planes left upright: rolled with the body, the
        // planted feet rolled onto their edges (the Catapult's, 21 into the
        // ground skating sideways).
        let (pitch, lean_roll) = match skate_brace {
            Some((skate_pitch, skate_roll, _)) => (pitch + skate_pitch, Some(skate_roll)),
            None => (pitch, None),
        };
        // The bob rides on the eased height: eased with it, the dip was
        // low-passed away at a run's tempo. A landing sinks the hips over
        // the planted feet: down as a quarter sine (so they go on down at
        // the touchdown, not from rest) and back up eased.
        let sink = self.land.map_or(0.0, |(t, depth)| {
            let down = (tuning.leap_land * LEAP_SINK_DOWN).max(1e-3);
            if t < down {
                depth * (std::f32::consts::FRAC_PI_2 * t / down).sin()
            } else {
                depth * (1.0 - smoother((t - down) / (tuning.leap_land - down).max(1e-3)))
            }
        });
        let mut height = if air {
            self.height + self.step_was[0]
        } else {
            self.height + bob + arc
        } - tuning.shove_dip * chain * kick[0].hypot(kick[1])
            - sink;
        let held = 1.0 - tuning.stabilize;

        // 5. The solve; a stance foot past its reach lowers the body and
        // the legs are solved again.
        // Each foot laid level along its legs' forward: along the model's
        // with the legs turned, its part across their bend plane tipped
        // into it as a leg swung out, and pitched the foot onto its heel or
        // toe (the Timber Wolf's outer sole, 32 into the ground in a turn
        // with its legs along its drift).
        let level = if turn_yaw != 0.0 {
            let (sin, cos) = turn_yaw.to_radians().sin_cos();
            [sin, 0.0, cos]
        } else {
            place.forward()
        };
        // Toppled: tipped toward the drop, the legs with it.
        let (pitch, body_roll) = if self.topple == [0.0; 2] {
            (pitch, self.roll)
        } else {
            (pitch + self.topple[0], self.roll + self.topple[1])
        };
        self.tip = [
            pitch,
            body_roll + lean_roll.map_or(step_roll, |r| step_roll + r),
        ];
        let mut out = Pose::rest(model);
        // Each planted leg's shortfall at the last pass, and whether the
        // body's floor held it short (`reach_drop`).
        let mut leg_shorts = [0.0_f32; 2];
        let mut bound = false;
        // Whether the body was let down for a short leg this frame.
        let mut let_down = false;
        let knee_pending = rig.knee_follows_seed && (self.knee_pending || self.knee_release);
        let knee_setoff = rig.knee_follows_seed && self.knee_setoff;
        for _ in 0..3 {
            let leg_roll = lean_roll.map_or(step_roll, |r| step_roll + r);
            let upper_roll = lean_roll.map_or(held * step_roll, |r| held * step_roll + r);
            let body = body_matrix(rig.pelvis, height, [pitch, body_roll + leg_roll, step_yaw]);
            let upper = body_matrix(
                rig.pelvis,
                height,
                [pitch, body_roll + upper_roll, held * step_yaw],
            );
            // Each leg hangs from its hip as the pelvis turns over it: its
            // hip rides the step's yaw and roll, its bend plane does not.
            // Rolled with the pelvis, the plane tipped off the foothold and
            // the foot slid and rolled onto its edge.
            // The yaw and roll also carry each hip a little across (its
            // distance out times one less the cosine), and the upright
            // plane would carry the planted foot with it: the leg rolls out
            // about its hip by as much, so the plane meets the ground where
            // it did.
            let base = body_matrix(rig.pelvis, height, [pitch, body_roll, 0.0]);
            let across = [
                base.rows[0][0] as f32,
                base.rows[1][0] as f32,
                base.rows[2][0] as f32,
            ];
            let legs = [0, 1].map(|i| {
                let hip = rig.legs[i].joints[0].rest;
                let moved = sub3(point(&body, hip), point(&base, hip));
                let drop = (hip[1] - rig.sole[i][1]).max(1.0);
                let out = (-dot3(moved, across) / drop)
                    .clamp(-1.0, 1.0)
                    .asin()
                    .to_degrees();
                body.multiply(&unturned(hip, [pitch, leg_roll - out, step_yaw]))
            });
            // The turn's yaw over the pelvis and the legs together, about
            // the pelvis's vertical, outside the step's: the legs' planes
            // turn with it, and the torso stays on the heading.
            let (body, legs) = if turn_yaw != 0.0 {
                let pivot = [rig.pelvis[0], rig.pelvis[1] + height, rig.pelvis[2]];
                let into = turn_matrix([0.0, 1.0, 0.0], turn_yaw.to_radians(), pivot, pivot);
                (into.multiply(&body), legs.map(|l| into.multiply(&l)))
            } else {
                (body, legs)
            };
            // Its hips fastened to the torso (`hips_lock`): one piece with it,
            // each leg hung from the hip where that leaves it, upright as
            // above and turned about it by the turn's yaw.
            let (body, legs) = match &locked {
                None => (body, legs),
                Some(torso) => {
                    let body = upper.multiply(torso);
                    let (sin, cos) = turn_yaw.to_radians().sin_cos();
                    let legs = [0, 1].map(|i| {
                        let hip = rig.legs[i].joints[0].rest;
                        let at = point(&body, hip);
                        let moved = sub3(at, point(&base, hip));
                        // Across the leg's own plane, less what its foothold
                        // goes ahead with it (`hip_ahead`).
                        let aside = (moved[0] * across[0] + moved[1] * across[1]) * cos
                            - (moved[2] - hip_ahead[i]) * sin;
                        let drop = (hip[1] - rig.sole[i][1]).max(1.0);
                        let out = (-aside / drop).clamp(-1.0, 1.0).asin().to_degrees();
                        Matrix4::translation(to_f64(at))
                            .multiply(&Matrix4::rotation_y(f64::from(turn_yaw)))
                            .multiply(&Matrix4::rotation_z(f64::from(body_roll + out)))
                            .multiply(&Matrix4::rotation_x(f64::from(pitch)))
                            .multiply(&Matrix4::translation(to_f64(scale3(hip, -1.0))))
                    });
                    (body, legs)
                }
            };
            out = Pose {
                transforms: seed_pose
                    .transforms
                    .iter()
                    .enumerate()
                    .map(|(part, t)| match rig.leg_of.get(part).copied().flatten() {
                        Some(i) => legs[i].multiply(t),
                        None if rig.upper.get(part) == Some(&true) => upper.multiply(t),
                        None => body.multiply(t),
                    })
                    .collect(),
            };
            let mut short = 0.0_f32;
            let mut swing_short = 0.0_f32;
            leg_shorts = [0.0; 2];
            let mut rise = 0.0_f32;
            for (i, leg) in rig.legs.iter().enumerate() {
                let foot = &mut self.feet[i];
                let s = if foot.planted {
                    0.0
                } else if let Some(rush) = foot.rush {
                    rush
                } else {
                    foot.swing
                };
                let bump = if foot.planted {
                    0.0
                } else if air {
                    // Untipped from its swing's, laid as the air lays it.
                    foot.air_bump * (1.0 - smoother(self.air_time / LEAP_TURN))
                } else if foot.rush.is_some() && foot.rush_tilt > 0.0 {
                    // A skate's set-down untips from where its swing stood.
                    (foot.rush_tilt * (1.0 - smoother(s)))
                        .max(swing_lift(s, tuning.run_lift_hold * running))
                } else {
                    swing_lift(s, tuning.run_lift_hold * running)
                };
                // The foot's heading: held as it came down through the
                // stance, turned from where it lifted to its leg's through
                // the swing. Laid along the leg, a planted foot turned on the
                // spot as the body turned over it (the remade Catapult's,
                // walking a 40 degree a second turn, 79 degrees in a stance).
                if foot.planted {
                    if foot.yaw_lock.is_none() {
                        foot.yaw_lock = foot.yaw.or(foot.free);
                    }
                } else if let Some(lock) = foot.yaw_lock.take() {
                    foot.yaw_from = foot.yaw.unwrap_or(lock);
                }
                let held = foot.free.map(|free| {
                    if foot.planted {
                        let lock = foot.yaw_lock.unwrap_or(free);
                        lerp_angle(free, lock, tuning.foot_hold)
                    } else {
                        lerp_angle(foot.yaw_from, free, smoother(s))
                    }
                });
                // The leg reaches for the ankle of a foot so turned: the
                // sole's middle less the ankle's offset as the leg lays the
                // foot, plus the offset turned to the held heading.
                let mut reach_for = foot.target;
                if let (Some(h), Some(f), Some(u)) = (held, foot.free, foot.ankle) {
                    let (sin, cos) = wrap_angle(h - f).sin_cos();
                    reach_for[0] += u[0] * cos + u[2] * sin - u[0];
                    reach_for[2] += -u[0] * sin + u[2] * cos - u[2];
                }
                let heading = input.heading_degrees.to_radians();
                // An archive foot is laid to the ground under it: pitched
                // along the heading it holds and rolled across it. Pitched
                // along the body's and rolled only as its leg's plane is
                // (0.35 of the slope's roll, and the hip's carry out), a
                // Crab's planted foot across a 10 degree slope buried its
                // uphill side 13, and its long toe 40 in a turn there; the
                // Stormcrow's 37 and 77, and 26 turning on the flat
                // (2026-11-02). A named sole (a remade Mech's) is laid the
                // same way by `named_lay`'s share of the roll: laid as its
                // leg lays it, the four remade chassis buried theirs as the
                // archive's had, 8 to 22 across a 10 degree slope and 34 to
                // 59 turning there.
                let (width, laid) = if tuning.named_lay > 0.0 && rig.named_width[i] != [0.0; 2] {
                    (rig.named_width[i], tuning.named_lay.min(1.0))
                } else {
                    (rig.foot_width[i], 1.0)
                };
                let along = (width[1] - width[0] > 1.0)
                    .then(|| Placement::new(foot.target, held.unwrap_or(heading).to_degrees()));
                let slope = foot_slope(
                    along.as_ref().unwrap_or(&place),
                    foot.target,
                    rig.foot_span[i],
                    &ground,
                );
                // The ground's normal under it, model space: its rise
                // ahead along that heading and across it.
                let lay = along.map(|along| {
                    let ahead = along.turn_to_world([0.0, 0.0, 1.0]);
                    let side = along.turn_to_world([1.0, 0.0, 0.0]);
                    let rise = foot_roll(&along, foot.target, width, &ground);
                    let normal =
                        cross3([ahead[0], slope.tan(), ahead[2]], [side[0], rise, side[2]]);
                    (
                        place.turn_to_model(normal),
                        laid * if air { self.air_brace } else { 1.0 },
                        tuning.level_shift,
                    )
                });
                // In the air the foot is laid toe down by `leap_toe` (less
                // within half its length of the ground, so the toe does not
                // dig in), and levelled to the ground under it as it braces.
                let slope = if air {
                    let span = rig.foot_span[i];
                    let room = foot.target[1]
                        - sole_ground(
                            &place,
                            foot.target[0],
                            foot.target[2],
                            span,
                            widths[i],
                            &ground,
                        );
                    let toe = tuning.leap_toe.to_radians()
                        * (1.0 - self.air_brace)
                        * smoother(room / ((span[1] - span[0]) * 0.5).max(1.0));
                    let slope = slope * self.air_brace - toe;
                    // Toppled, tipped with the body (a pitch nose down tips
                    // the toe down), levelled as the legs brace.
                    if self.topple[0] == 0.0 {
                        slope
                    } else {
                        slope - (self.topple[0] * (1.0 - self.air_brace)).to_radians()
                    }
                } else {
                    slope
                };
                // How far the foot tips as the seed tips it: by the swing's
                // progress, or, with `droop_height`, by how high it is off
                // the ground. The seed tips its toe down hardest at push-off,
                // low over the ground, and a long foot's toe dug in there
                // whatever the lift at the top.
                let tilt = if foot.planted {
                    0.0
                } else if tuning.ramp_tilt_down != 0.0 && !air {
                    bump * tuning.swing_tilt
                        * (1.0 - tuning.ramp_tilt_down * ramp * descending).max(0.0)
                } else {
                    bump * tuning.swing_tilt
                };
                // Going down a ramp, how clear of it a swinging foot's
                // lowest tip is held (ADR 0181): the share `ramp_lift_down`
                // of how far the ramp rises under its heel over under its
                // middle (the heel's reach back times the slope's tangent),
                // by the swing's lift (none at the lift-off and the landing)
                // and its progress: the heel meets the slope behind it as
                // the foot comes down to it, over the swing's second half;
                // held as clear through its middle, the swing passing under
                // the hip was raised into its fold and dropped (the remade
                // Catapult's, 72 in a frame).
                let heel_clear = if foot.planted || air || tuning.ramp_lift_down <= 0.0 {
                    0.0
                } else {
                    tuning.ramp_lift_down
                        * ramp
                        * descending
                        * (-rig.foot_span[i][0]).max(0.0)
                        * ramp_rise
                        * bump
                        * smoother(s)
                };
                let leg_parts: Vec<usize> = rig.parts[i]
                    .segments
                    .iter()
                    .flatten()
                    .copied()
                    .chain(rig.parts[i].foot.iter().map(|f| f.part))
                    .collect();
                let before: Vec<Matrix4> = if tilt > 1e-3 || lay.is_some() || heel_clear > 0.5 {
                    leg_parts.iter().map(|&p| out.transforms[p]).collect()
                } else {
                    Vec::new()
                };
                let solve = |out: &mut Pose,
                             tilt: f32,
                             branch: &mut [f32; BRANCHES + 6],
                             shift: [f32; 3]| {
                    solve_leg(
                        out,
                        rig,
                        i,
                        leg,
                        place.to_model(sub3(reach_for, shift)),
                        level,
                        slope,
                        tilt,
                        // The swing out is for a foothold off the bend plane
                        // (a planted foot the body turns away from; a turn's
                        // or a drift's lead): least in the middle of the
                        // swing, so a lift does not drop it at once and a
                        // landing reaches its foothold before it comes down.
                        // Faded out by the landing, the foot snapped across
                        // as it planted (the remade Catapult's, 53 in a
                        // frame, running a turn as the simulation drives).
                        // In the air, from what it was allowed as it left the
                        // ground to all of it: by its swing's progress there,
                        // the Catapult's foot over a ledge swung across 66 in
                        // a frame, and back.
                        [
                            tuning.hip_yaw_limit,
                            tuning.abduct_limit
                                * if air && !foot.planted {
                                    lerp(foot.air_abduct, 1.0, smoother(self.air_time / LEAP_TURN))
                                } else {
                                    1.0 - swing_lift(s, 0.0)
                                },
                        ],
                        held.map(|h| h - heading),
                        lay,
                        branch,
                    )
                };
                let mut solved = solve(&mut out, tilt, &mut foot.branch, foot.roll_shift);
                // Laid to the ground's roll about its ankle, the sole moves
                // across: the leg reaches the other way by as much as at the
                // last frame, and again by this frame's where they differ.
                if lay.is_some() {
                    let moved = place.turn_to_world(solved.5);
                    if distance(moved, foot.roll_shift) > ROLL_SHIFT_SLACK {
                        for (&p, m) in leg_parts.iter().zip(&before) {
                            out.transforms[p] = *m;
                        }
                        foot.roll_shift = moved;
                        solved = solve(&mut out, tilt, &mut foot.branch, foot.roll_shift);
                    }
                }
                // Tipped as the seed tips it, a sole's tip may hang below
                // the ground (the seed tips its toe down hardest at push-off,
                // low over the ground): the tip scaled back to the room under
                // the foot, its clearance taken as falling evenly from the
                // sole's height untipped to its tip's tipped.
                let mut tipped = tilt;
                if tilt > 1e-3 {
                    let named_tips = tuning.named_tips > 0.0;
                    let room = foot.target[1]
                        - sole_ground(
                            &place,
                            foot.target[0],
                            foot.target[2],
                            rig.foot_span[i],
                            widths[i],
                            &ground,
                        );
                    let lowest = tip_clearance(&out, rig, i, named_tips, &place, &ground);
                    // Scaled back inside a bracket: untipped the foot stands its
                    // room clear, tipped as far as `tilt` its lowest tip stands
                    // `lowest`; each try by false position between the two
                    // (the first as though the clearance fell evenly), the
                    // end kept twice halving the other's clearance (Illinois)
                    // so one end does not stall; drawn at the most tip found
                    // clear. By the line through the last two tries instead, a
                    // try past the root clamped to none and stood clear, so
                    // the Jenner's run swung its foot between level and tipped
                    // from frame to frame (0.47, 0, 0, 0.29, 0: 22 to 30
                    // degrees a frame mid-swing, 2026-11-16). The clearance
                    // falls faster than evenly (a long toe tipped far down):
                    // two steps by the room alone left a running Crab's toe 5
                    // to 7 under, from 49 (2026-11-02).
                    let mut at = tilt;
                    if lowest < 0.0 && room > lowest + 1e-3 {
                        let mut clear = (0.0_f32, room.max(0.0));
                        let mut under = (tilt, lowest);
                        let mut kept = 0_i8;
                        let mut drawn_clear = false;
                        for _ in 0..TIP_STEPS {
                            for (&p, m) in leg_parts.iter().zip(&before) {
                                out.transforms[p] = *m;
                            }
                            let share = (clear.1 / (clear.1 - under.1)).clamp(0.0, 1.0);
                            let next = clear.0 + (under.0 - clear.0) * share;
                            solved = solve(&mut out, next, &mut foot.branch, foot.roll_shift);
                            let found = tip_clearance(&out, rig, i, named_tips, &place, &ground);
                            if found >= 0.0 {
                                clear = (next, found);
                                drawn_clear = true;
                                if kept == 1 {
                                    under.1 *= 0.5;
                                }
                                kept = 1;
                            } else {
                                under = (next, found);
                                drawn_clear = false;
                                if kept == -1 {
                                    clear.1 *= 0.5;
                                }
                                kept = -1;
                            }
                            if under.0 - clear.0 < TIP_CLOSE {
                                break;
                            }
                        }
                        at = clear.0;
                        if !drawn_clear {
                            for (&p, m) in leg_parts.iter().zip(&before) {
                                out.transforms[p] = *m;
                            }
                            solved = solve(&mut out, at, &mut foot.branch, foot.roll_shift);
                        }
                    }
                    tipped = at;
                }
                // Going down a ramp, a swinging foot whose lowest tip comes
                // nearer the ground than `heel_clear` is raised by the rest
                // (ADR 0181): swung as on the level, the remade Catapult's
                // heel rode the slope behind it for a third of every swing,
                // the tip check above holding its lowest tip on the ground.
                // Raised only where the leg then reaches without clamping:
                // a raise added to every swing folded the swing passing
                // under the hip into its fold, the Catapult's and 60 of the
                // archive's chassis's cases.
                if heel_clear > 0.5 {
                    let named_tips = tuning.named_tips > 0.0;
                    let lowest = tip_clearance(&out, rig, i, named_tips, &place, &ground);
                    let short = heel_clear - lowest;
                    // Raised no nearer the hip than the solve folds it (with
                    // a margin), measured where the solve measures its fold
                    // (`solve::fold_room`): raised whole and dropped where
                    // the raise then clamped, the foot passing under the hip
                    // jumped by the raise between frames; capped by the drawn
                    // leg's end, a stub chain's (the remade TW's) still did,
                    // its fold the knee's, at the ankle. Still the room falls
                    // fast as a low hip's swing nears its fold from the side
                    // (the remade Catapult's raise 51 to 8 in a frame running
                    // down 30 degrees): the jerk ADR 0181 leaves open.
                    let raise = short.min(solved.6);
                    if raise > 0.5 {
                        let kept: Vec<Matrix4> =
                            leg_parts.iter().map(|&p| out.transforms[p]).collect();
                        for (&p, m) in leg_parts.iter().zip(&before) {
                            out.transforms[p] = *m;
                        }
                        let [x, y, z] = foot.roll_shift;
                        let raised = solve(&mut out, tipped, &mut foot.branch, [x, y - raise, z]);
                        if raised.0 && !solved.0 {
                            for (&p, m) in leg_parts.iter().zip(&kept) {
                                out.transforms[p] = *m;
                            }
                        } else {
                            solved = raised;
                        }
                    }
                }
                let (clamped, leg_short, leg_rise, free, ankle, moved, _) = solved;
                if lay.is_some() {
                    foot.roll_shift = place.turn_to_world(moved);
                }
                let free = free + heading;
                foot.yaw = Some(held.unwrap_or(free));
                foot.free = Some(free);
                foot.ankle = Some(place.turn_to_world(ankle));
                frame.clamped[i] = clamped;
                // A swing reaching for a landing past its leg lowers the body
                // over its second half, so the foot comes down on its
                // foothold: lowered only once it had landed, the foot was
                // stretched below the ground and snapped up onto it (the
                // remade Commando's, 107 in a frame). In the air the body
                // goes where the simulation has it.
                let reaching = if foot.planted {
                    1.0
                } else if foot.rush.is_some() || air {
                    0.0
                } else {
                    smoother(2.0 * s - 1.0)
                };
                // While a knee waits to change sides (`set_knee_follows_seed`)
                // the legs are let go straight as the body rises, not
                // reached for: lowered for one, it stood half a unit inside
                // its reach, 20 off its line, and changed sides there anyway
                // (risen all it may), 40 in a frame; lowered for the leg that
                // had already changed, the other never came straight. Once
                // both have changed they are reached for again: left free as
                // the body sank back, the walk's own crouch easing out lifted
                // it 16 on straight legs, its feet off the ground. Setting
                // off, only a leg still on its rest side is let go: trailing,
                // it passes straight as the body goes on over it.
                let waits_to_go = knee_setoff
                    && foot.branch[KNEE_SIDE] != 0.0
                    && foot.branch[KNEE_SIDE] != foot.branch[KNEE_WANTED];
                if leg_short.is_finite() && !knee_pending && !waits_to_go {
                    short = short.max(leg_short * reaching);
                    if foot.planted {
                        leg_shorts[i] = leg_short;
                    } else {
                        swing_short = swing_short.max(leg_short * reaching);
                    }
                }
                if foot.planted && leg_rise.is_finite() {
                    rise = rise.max(leg_rise);
                }
            }
            // Reach first: a foot hanging is worse than a knee folded tight.
            // A planted foot is reached for by lowering the body no further
            // than `reach_drop` of the leg below its height: past it the leg
            // is left at its reach (clamped), and the foot steps. Reached for
            // as far as it needed, a planted foot left behind by a turn on
            // the spot took the body down until it stood past the leg's reach
            // straight out (the remade IS Jenner's, 295 of its 569, and 127
            // with its sole not laid; the Sentinel's 302, 2026-11-03). Only
            // through a turn, the floor rising from far below as the turn
            // passes `HOLD_TURN` to its full at twice that: walking straight
            // a planted foot is not left behind, and capped there the legs
            // of the Mechs whose stride outreaches them hung off their soles
            // (the corpus's every chassis, 44 cases, the Kodiak's 54 up a
            // hill).
            let turn_share = (self.turning.abs() / HOLD_TURN - 1.0).clamp(0.0, 1.0);
            let turned = tuning.reach_drop > 0.0 && turn_share > 0.0;
            let capped = (turned || turnabout > 0.0) && !air && short > swing_short;
            let correction = if short > 0.01 {
                let most = if capped {
                    let floor = if turned {
                        height_target - tuning.reach_drop * chain / turn_share
                    } else {
                        f32::MIN
                    };
                    // Turned about, a foot the body backs away from is left
                    // and steps, the body hardly sinking for it.
                    let floor = if turnabout > 0.0 {
                        floor.max(height_target - TURNABOUT_DROP * chain / turnabout)
                    } else {
                        floor
                    };
                    (self.height - floor).max(0.0).max(swing_short)
                } else {
                    short
                };
                bound = capped && short > most;
                if most > 0.01 {
                    -(short.min(most) + 0.5)
                } else {
                    0.0
                }
            } else if rise > 0.01 {
                rise + 0.5
            } else {
                0.0
            };
            if correction != 0.0 {
                height += correction;
                self.height += correction;
                let_down |= correction < 0.0;
            } else {
                break;
            }
        }
        // Let down standing settled: no higher than this from now on, half
        // its margin given back (`stand_reach`). Given all of it the body
        // stood at its reach again, which moves with the body's pose: the
        // Crab's legs, all but straight, came 0.1 short there, were let down
        // 0.6 and capped that much lower each time, each knee snapping 11 on
        // a 0.4 s cycle for 2.4 s before it held.
        if let_down && self.settled && !rig.knee_follows_seed && self.feet.iter().all(|f| f.planted)
        {
            let reached = self.height + STAND_MARGIN_BACK;
            self.stand_reach = Some(self.stand_reach.map_or(reached, |r| r.min(reached)));
        }
        self.clamped = frame.clamped;
        self.over_reach = [0, 1].map(|i| bound && leg_shorts[i] > 0.01);
        // Each foot's place against the body (the model's frame, the
        // body's height as the feet were placed taken off) and its pace
        // there: a foot in the air goes on from it.
        for foot in &mut self.feet {
            let m = place.to_model(foot.target);
            let m = [m[0], m[1] - placed_height, m[2]];
            foot.rate = match foot.model_at {
                Some(was) if dt > 0.0 => [0, 1, 2].map(|k| (m[k] - was[k]) / dt),
                Some(_) => foot.rate,
                None => [0.0; 3],
            };
            foot.model_at = Some(m);
        }
        self.last_place = Some((place.position, input.heading_degrees));
        self.carry_off(model, &out, &place, air, input.jets, climb, dt, tuning);
        // Carried, the pose moved back to where the simulation has it.
        if let Some(c) = carried {
            let c = place.turn_to_model([c[0], 0.0, c[1]]);
            let shift = Matrix4::translation([f64::from(c[0]), 0.0, f64::from(c[2])]);
            for transform in &mut out.transforms {
                *transform = shift.multiply(transform);
            }
        }
        (out, frame)
    }

    /// **The carry off a wall** ([`Tuning::topple_carry`]), for the next
    /// frame: in the air, toward the clearance the drawn model needs from
    /// the face it walked off (its corners under the roof's top, looked
    /// ahead by the descent over `topple_time`, kept `CARRY_CLEAR` out of
    /// it), at half `topple_time`; on the ground, back to nothing over
    /// `leap_land`, and the face forgotten once it is. `out` is this frame's
    /// pose from the carried `place`.
    #[allow(clippy::too_many_arguments)]
    fn carry_off(
        &mut self,
        model: &ChassisModel,
        out: &Pose,
        place: &Placement,
        air: bool,
        jets: bool,
        climb: f32,
        dt: f32,
        tuning: &Tuning,
    ) {
        let Some(face) = self.face else {
            return;
        };
        let falling = air && !jets && tuning.topple_carry > 0.0;
        let target = if falling {
            let under = face.top - CARRY_BAND + (-climb).max(0.0) * tuning.topple_time * CARRY_LOOK;
            let mut behind = f32::NEG_INFINITY;
            for (part, node) in model.part_nodes.iter().enumerate() {
                let corners = model.triangles.get(node.triangles.clone()).unwrap_or(&[]);
                for corner in corners.iter().flatten() {
                    let w = place.to_world(posed(out, part, [corner.x, corner.y, corner.z]));
                    if w[1] < under {
                        behind = behind.max(
                            (face.point[0] - w[0]) * face.way[0]
                                + (face.point[1] - w[2]) * face.way[1],
                        );
                    }
                }
            }
            // Measured from the carried place: the carry added back.
            (behind + self.carry + CARRY_CLEAR).max(0.0) * tuning.topple_carry
        } else {
            0.0
        };
        let pace = if falling {
            (tuning.topple_time * CARRY_PACE).max(CARRY_PACE_FLOOR)
        } else {
            (tuning.leap_land * CARRY_BACK).max(CARRY_PACE_FLOOR)
        };
        let omega = 1.0 / pace;
        let y = self.carry - target;
        let fade = (-omega * dt).exp();
        let carried = self.carry_rate + omega * y;
        self.carry = (target + (y + carried * dt) * fade).max(0.0);
        self.carry_rate = (self.carry_rate - omega * carried * dt) * fade;
        if !air && self.carry < CARRY_GONE && self.carry_rate.abs() < CARRY_GONE {
            (self.face, self.carry, self.carry_rate) = (None, 0.0, 0.0);
        }
    }
}

/// The model's frame in the world: a model point `p` sits at
/// `position + Ry(heading) p`.
struct Placement {
    position: [f32; 3],
    sin: f32,
    cos: f32,
}

impl Placement {
    fn new(position: [f32; 3], heading_degrees: f32) -> Self {
        let (sin, cos) = heading_degrees.to_radians().sin_cos();
        Self { position, sin, cos }
    }

    /// A model direction turned into the world (no translation).
    fn turn_to_world(&self, d: [f32; 3]) -> [f32; 3] {
        [
            d[0] * self.cos + d[2] * self.sin,
            d[1],
            -d[0] * self.sin + d[2] * self.cos,
        ]
    }

    fn to_world(&self, p: [f32; 3]) -> [f32; 3] {
        [
            self.position[0] + p[0] * self.cos + p[2] * self.sin,
            self.position[1] + p[1],
            self.position[2] - p[0] * self.sin + p[2] * self.cos,
        ]
    }

    /// A world direction turned into the model (no translation).
    fn turn_to_model(&self, d: [f32; 3]) -> [f32; 3] {
        [
            d[0] * self.cos - d[2] * self.sin,
            d[1],
            d[0] * self.sin + d[2] * self.cos,
        ]
    }

    fn to_model(&self, w: [f32; 3]) -> [f32; 3] {
        let d = [
            w[0] - self.position[0],
            w[1] - self.position[1],
            w[2] - self.position[2],
        ];
        [
            d[0] * self.cos - d[2] * self.sin,
            d[1],
            d[0] * self.sin + d[2] * self.cos,
        ]
    }

    /// The model's forward, in the model's own frame: level.
    fn forward(&self) -> [f32; 3] {
        [0.0, 0.0, 1.0]
    }
}

/// The body's slope under the Mech: pitch (nose down positive) and roll
/// (left up positive), degrees, from taps half a leg either side; a tap more
/// than a leg off the centre's height is a ledge and reads as level.
fn body_slope(
    place: &Placement,
    centre: [f32; 3],
    chain: f32,
    reach: f32,
    ground: &dyn Fn(f32, f32) -> f32,
) -> (f32, f32) {
    let e = (chain * reach).max(1.0);
    let middle = ground(centre[0], centre[2]);
    let tap = |p: [f32; 3]| {
        let w = place.to_world(p);
        let h = ground(w[0], w[2]);
        if (h - middle).abs() > chain {
            middle
        } else {
            h
        }
    };
    let ahead = tap([0.0, 0.0, e]);
    let behind = tap([0.0, 0.0, -e]);
    let left = tap([e, 0.0, 0.0]);
    let right = tap([-e, 0.0, 0.0]);
    let pitch = -((ahead - behind) / (2.0 * e)).atan().to_degrees();
    let roll = ((left - right) / (2.0 * e)).atan().to_degrees();
    (pitch, roll)
}

/// The ground under a sole's heel, middle and toe, with `(x, z)` its middle
/// and `span` its heel and toe from there; a tap past a ledge (more than the
/// foot's length off the middle's height) reads as the middle.
fn sole_taps(
    place: &Placement,
    x: f32,
    z: f32,
    span: [f32; 2],
    ground: &dyn Fn(f32, f32) -> f32,
) -> [f32; 3] {
    let middle = ground(x, z);
    let length = span[1] - span[0];
    let tap = |d: f32| {
        let h = ground(x + place.sin * d, z + place.cos * d);
        if (h - middle).abs() > length {
            middle
        } else {
            h
        }
    };
    [tap(span[0]), middle, tap(span[1])]
}

/// Taps along a sole between its heel, middle and toe, each side
/// ([`sole_ground`]): enough that a step's edge under the foot is found.
const SOLE_TAPS_BETWEEN: usize = 3;

/// **The height a flat sole stands at** with its middle over `(x, z)`: laid
/// at the slope from its heel's ground to its toe's ([`foot_slope`]), as
/// high as any tap along it needs, so a long foot in a hollow stands on its
/// heel and toe, on a crest on its middle, and across a step's edge on the
/// edge rather than burying it (the bench's third fault: three taps missed
/// an edge between them and buried the sole 30 to 76 units). A laid sole
/// (`width`, its sides across from its middle; `[0, 0]` reads along only)
/// is read across too, `across` of the way: laid at the roll from one
/// side's ground to the other's ([`foot_roll`]), as high as the ground
/// under any of its tips (`tips`, its footprint's corners) needs. Read along alone, a hollow across a foot buried its sides (the
/// Crab's toes 11 into bumps 60 high, 2026-11-03).
fn sole_ground(
    place: &Placement,
    x: f32,
    z: f32,
    span: [f32; 2],
    (width, tips, across): ([f32; 2], &[[f32; 2]], f32),
    ground: &dyn Fn(f32, f32) -> f32,
) -> f32 {
    let [heel, middle, toe] = sole_taps(place, x, z, span, ground);
    let length = span[1] - span[0];
    let slope = (toe - heel) / length;
    let along = -span[0] / length;
    let mut height = middle.max(heel + (toe - heel) * along);
    for end in span {
        for k in 1..=SOLE_TAPS_BETWEEN {
            #[allow(clippy::cast_precision_loss)]
            let d = end * k as f32 / (SOLE_TAPS_BETWEEN + 1) as f32;
            let h = ground(x + place.sin * d, z + place.cos * d);
            // A tap past a ledge reads as the middle, as `sole_taps`'s do.
            let h = if (h - middle).abs() > length {
                middle
            } else {
                h
            };
            height = height.max(h - slope * d);
        }
    }
    let wide = width[1] - width[0];
    if across <= 0.0 || wide <= 1.0 {
        return height;
    }
    // Across: the roll from the taps at its sides, as `foot_roll` reads
    // them, and the ground under each of its tips (a tip past a ledge reads
    // as the middle, as the taps do) with the slope and the roll taken out.
    let tap = |a: f32, c: f32, far: f32| {
        let h = ground(
            x + place.sin * a + place.cos * c,
            z + place.cos * a - place.sin * c,
        );
        if (h - middle).abs() > far { middle } else { h }
    };
    let (left, right) = (tap(0.0, width[0], wide), tap(0.0, width[1], wide));
    let roll = (right - left) / wide;
    let mut laid = height.max(left + (right - left) * (-width[0] / wide));
    let far = length.max(wide);
    for &[c, a] in tips {
        laid = laid.max(tap(a, c, far) - slope * a - roll * c);
    }
    height + (laid - height) * across.min(1.0)
}

/// The ground's slope along the heading under a foot, radians (rising ahead
/// positive), from its heel to its toe.
fn foot_slope(
    place: &Placement,
    at: [f32; 3],
    span: [f32; 2],
    ground: &dyn Fn(f32, f32) -> f32,
) -> f32 {
    let [heel, _, toe] = sole_taps(place, at[0], at[2], span, ground);
    ((toe - heel) / (span[1] - span[0])).atan()
}

/// `p` tipped about `pivot` as [`body_matrix`] pitches and rolls the body,
/// degrees.
fn tipped(pivot: [f32; 3], [pitch, roll]: [f32; 2], p: [f32; 3]) -> [f32; 3] {
    let (sp, cp) = pitch.to_radians().sin_cos();
    let (sr, cr) = roll.to_radians().sin_cos();
    let d = sub3(p, pivot);
    let d = [d[0], cp * d[1] - sp * d[2], sp * d[1] + cp * d[2]];
    let d = [cr * d[0] - sr * d[1], sr * d[0] + cr * d[1], d[2]];
    add3(pivot, d)
}

/// The ground's rise across a foot toward its side (`place`'s model `+X`),
/// per unit, from taps at its sides (`width`, from its middle); a tap past a
/// ledge (more than the foot's width off the middle's height) reads as the
/// middle, as [`sole_taps`]'s do.
fn foot_roll(
    place: &Placement,
    at: [f32; 3],
    width: [f32; 2],
    ground: &dyn Fn(f32, f32) -> f32,
) -> f32 {
    let middle = ground(at[0], at[2]);
    let across = width[1] - width[0];
    let tap = |w: f32| {
        let h = ground(at[0] + place.cos * w, at[2] - place.sin * w);
        if (h - middle).abs() > across {
            middle
        } else {
            h
        }
    };
    (tap(width[1]) - tap(width[0])) / across
}

/// How far the sole's middle may stand from where laying the foot to the
/// ground's roll at the last frame left it before the leg is solved again
/// for this frame's, model units ([`solve_leg`]'s `lay`).
const ROLL_SHIFT_SLACK: f32 = 0.25;

/// The body's transform: raised by `height`, pitched and rolled about the
/// pelvis.
fn body_matrix(pelvis: [f32; 3], height: f32, [pitch, roll, yaw]: [f32; 3]) -> Matrix4 {
    let p = [
        f64::from(pelvis[0]),
        f64::from(pelvis[1]),
        f64::from(pelvis[2]),
    ];
    Matrix4::translation([p[0], p[1] + f64::from(height), p[2]])
        .multiply(&Matrix4::rotation_z(f64::from(roll)))
        .multiply(&Matrix4::rotation_x(f64::from(pitch)))
        .multiply(&Matrix4::rotation_y(f64::from(yaw)))
        .multiply(&Matrix4::translation([-p[0], -p[1], -p[2]]))
}

/// How quickly the footholds give up the loops' stance middle once the Mech
/// stops (and take it back as it moves), seconds.
const STANCE_MIDDLE_EASE: f32 = 0.03;

/// How many places along a swing's path the ground is read at.
const SWING_SAMPLES: usize = 7;

/// How many times a swinging foot's tip is scaled back toward the room
/// under it at most ([`tip_clearance`]): each a solve of the leg.
const TIP_STEPS: usize = 4;
/// The bracket's width (in the share of the swing's tip) below which its search stops.
const TIP_CLOSE: f32 = 0.01;

/// How much wider than the fold a descending swing's heel raise keeps its
/// leg's end from the hip ([`solve::fold_room`], ADR 0181): a share.
const RAISE_FOLD_MARGIN: f32 = 1.05;

/// **The swing's path height** at its progress `k` (`0..1`), before the
/// lift: the line from the ground where the foot lifted to `to`'s (the
/// landing's) height, raised over any ground between that stands above it,
/// each rise full within an eighth of the path of where it stands and eased
/// out over a quarter more. Snapped up to the ground under it instead, a
/// foot crossing a step's riser leapt onto the edge in one frame (the
/// remade Catapult's walk over the bench's steps: 46 past its travel).
fn swing_path(from: [f32; 3], to: [f32; 3], k: f32, under: &dyn Fn(f32, f32) -> f32) -> f32 {
    let from_y = under(from[0], from[2]);
    let line = |t: f32| lerp(from_y, to[1], t);
    let mut raise = 0.0_f32;
    for j in 1..=SWING_SAMPLES {
        #[allow(clippy::cast_precision_loss)]
        let t = j as f32 / (SWING_SAMPLES + 1) as f32;
        let over = under(lerp(from[0], to[0], t), lerp(from[2], to[2], t)) - line(t);
        if over > 0.0 {
            let near = smoother(1.0 - ((k - t).abs() - 0.125).max(0.0) / 0.25);
            raise = raise.max(over * near);
        }
    }
    line(k) + raise
}

/// **The swing's lift**, `0..1` over the swing's share `s`: a raised cosine,
/// held toward a plateau by `hold` (Phaethon's run: up within the first
/// 22% of the swing, down over the last 25%), so a run's foot stays clear
/// while both are off the ground.
fn swing_lift(s: f32, hold: f32) -> f32 {
    let bump = 0.5 - 0.5 * (std::f32::consts::TAU * s).cos();
    if hold <= 1e-3 {
        return bump;
    }
    let plateau =
        smoother((s / 0.22).clamp(0.0, 1.0)) * smoother(((1.0 - s) / 0.25).clamp(0.0, 1.0));
    lerp(bump, plateau, hold.min(1.0))
}

/// **How far the foot's lowest tip stands over the ground**, world units
/// (negative below): every sole part's tips as `pose` places them; a named
/// sole's resting tips with `named` ([`Tuning::named_tips`]).
fn tip_clearance(
    pose: &Pose,
    rig: &GaitRig,
    leg: usize,
    named: bool,
    place: &Placement,
    ground: &dyn Fn(f32, f32) -> f32,
) -> f32 {
    let part = rig.legs[leg].foot[0].part;
    let sole = rig.sole[leg];
    let heel_toe = rig.foot_span[leg].map(|along| (part, [sole[0], sole[1], sole[2] + along]));
    let tips: &[(usize, [f32; 3])] = if named && !rig.named_tips[leg].is_empty() {
        &rig.named_tips[leg]
    } else if rig.sole_tips[leg].is_empty() {
        &heel_toe
    } else {
        &rig.sole_tips[leg]
    };
    tips.iter()
        .map(|&(part, rest)| {
            let end = place.to_world(posed(pose, part, rest));
            end[1] - ground(end[0], end[2])
        })
        .fold(f32::MAX, f32::min)
}

/// **How far behind its hip a foot on a slope is at the leg's reach**: the
/// ground rising ahead by `rises` a unit, a foot `b` behind stands
/// `under + rises * b` below the hip, and `r` from it. None where no place
/// on the slope is in reach.
fn carry_back(r: f32, under: f32, rises: f32) -> f32 {
    let a = 1.0 + rises * rises;
    let half = under * rises;
    let within = half * half - a * (under * under - r * r);
    ((within.max(0.0).sqrt() - half) / a).max(0.0)
}

/// `matrix` applied to the model point `p`.
fn point(matrix: &Matrix4, p: [f32; 3]) -> [f32; 3] {
    #[allow(clippy::cast_possible_truncation)]
    matrix.transform_point(p.map(f64::from)).map(|v| v as f32)
}

/// **The turn that takes the step's roll and yaw back out of a leg**,
/// about its hip (`pivot`, model space), degrees: after [`body_matrix`]'s
/// `Rz(roll) Rx(pitch) Ry(yaw)`, this leaves the leg turned by the slope's
/// roll and the pitch alone.
fn unturned(pivot: [f32; 3], [pitch, step_roll, step_yaw]: [f32; 3]) -> Matrix4 {
    let p = pivot.map(f64::from);
    let pitch = f64::from(pitch);
    Matrix4::translation(p)
        .multiply(&Matrix4::rotation_y(-f64::from(step_yaw)))
        .multiply(&Matrix4::rotation_x(-pitch))
        .multiply(&Matrix4::rotation_z(-f64::from(step_roll)))
        .multiply(&Matrix4::rotation_x(pitch))
        .multiply(&Matrix4::translation([-p[0], -p[1], -p[2]]))
}

/// The linear part of `pose`'s transform of `part` applied to `v`.
fn turned(pose: &Pose, part: usize, v: [f32; 3]) -> [f32; 3] {
    let a = posed(pose, part, [0.0, 0.0, 0.0]);
    let b = posed(pose, part, v);
    sub3(b, a)
}

/// **Solve one leg** into `out` (the body and the seed already in it).
/// Returns whether the target was clamped.
#[allow(clippy::too_many_arguments)]
fn solve_leg(
    out: &mut Pose,
    rig: &GaitRig,
    index: usize,
    leg: &LegRig,
    target: [f32; 3],
    level: [f32; 3],
    slope: f32,
    bump: f32,
    [yaw_limit, abduct_limit]: [f32; 2],
    held: Option<f32>,
    lay: Option<([f32; 3], f32, f32)>,
    branch: &mut [f32; BRANCHES + 6],
) -> (bool, f32, f32, f32, [f32; 3], [f32; 3], f32) {
    let hip_part = leg.joints[0].part;
    hip_yaw(out, rig, index, leg, target, yaw_limit);
    // Twice: the swing out is found by a small-angle step.
    let abducted = [0, 1]
        .into_iter()
        .filter_map(|_| abduct(out, rig, index, leg, target, abduct_limit))
        .reduce(|a, b| (b.0, a.1 + b.1));
    let hinge = normalize3(turned(out, hip_part, leg.hinge));
    // The body's forward in the bend plane: the hips' (or the body's) own.
    let frame_part = rig.hips_part.unwrap_or(hip_part);
    let ahead = turned(out, frame_part, [0.0, 0.0, 1.0]);
    let e1 = normalize3(sub3(ahead, scale3(hinge, dot3(ahead, hinge))));
    let e2 = cross3(e1, hinge);
    let axis = cross3(e1, e2);
    if !finite3(e1) || !finite3(e2) || dot3(e1, e1) < 0.5 {
        return (true, 0.0, 0.0, foot_yaw(out, leg), [0.0; 3], [0.0; 3], 0.0);
    }
    let seed3: Vec<[f32; 3]> = leg.posed_points(out);
    let hip = seed3[0];
    let to2 = |p: [f32; 3]| -> P2 {
        let d = sub3(p, hip);
        [dot3(d, e1), dot3(d, e2)]
    };
    let seed2: Vec<P2> = seed3.iter().map(|&p| to2(p)).collect();

    // The foot's angle in the plane: level, and as the ground wants it.
    let level_angle = solve::angle([dot3(level, e1), dot3(level, e2)]);
    let wanted = level_angle + slope;
    let offset = solve::rotate(rig.foot_offset[index], wanted);
    let end_target = solve::add(to2(target), offset);
    let knee_sign = match rig.knee[index] {
        KneeSide::Forward => 1.0,
        KneeSide::Reverse => -1.0,
    };
    // Where the knee follows the seed it is held on a side, and changes it
    // only as the leg passes straight: reaching its whole length (not
    // `REACH_SHARE`), a leg pulled out of reach is straight, both sides are
    // the same knee, and the side changes there without a jump. Taken
    // wherever the seed crossed its line, the knee jumped 236 in a frame at
    // a walk and 382 at a run (the planted body is lower than the
    // original's, so its leg is still bent where the seed's is straight).
    // Straight, it takes the side the walk wants (`Gait::step`: the cycle's
    // moving, the rest side standing, changed there for the next frame),
    // which the walk raises the body to reach: the Panther's seed crosses its line just after its lift-off
    // and touch-down, where the planted leg (its body carried lower than the
    // original's) is already bent again, so the seed's own side at a
    // straight leg kept the knee behind through every swing.
    let seed_side = solve::ahead_of_line(seed2[0], seed2[1], seed2[2]).signum();
    let knee_sign = if rig.knee_follows_seed {
        match branch[KNEE_SIDE] {
            held if held != 0.0 => held,
            _ if seed_side != 0.0 => seed_side,
            _ => knee_sign,
        }
    } else {
        knee_sign
    };
    let mut ahead = vec![Some(knee_sign)];
    for joint in 2..seed2.len() - 1 {
        // An ankle keeps the seed's bend where the seed has a clear one.
        let offset = solve::ahead_of_line(seed2[joint - 1], seed2[joint], seed2[joint + 1]);
        ahead.push(Some(if offset.abs() > leg.chain_length() * 0.03 {
            offset.signum()
        } else {
            0.0
        }));
    }
    // A three-segment leg's last segment (ankle to toe) lies as it rests,
    // turned to the ground, through the stance, and as the seed has it at
    // the swing's apex.
    let stub = (seed2.len() == 4).then(|| {
        let rest = leg.rest_points();
        let rest_angle = solve::angle([rest[3][2] - rest[2][2], rest[3][1] - rest[2][1]]);
        let seed_angle = solve::angle(solve::sub(seed2[3], seed2[2]));
        let gap = blend_gap(rest_angle + wanted - seed_angle, branch[0], bump);
        branch[0] = gap;
        seed_angle + (1.0 - bump) * gap
    });
    // Kicked out straight (`KNEE_KICK`, a leg lifted on its rest side setting
    // off): the target pushed along the plane's forward, out from the hip,
    // never in, the way the foot lay from it as the kick began
    // (`KNEE_KICK_WAY`), until the leg is `KNEE_KICK_PAST` past its reach,
    // its height kept so the foot never goes into the ground.
    let end_target = match branch[KNEE_KICK] {
        kick if rig.knee_follows_seed && kick > 0.0 => {
            let lengths: Vec<f32> = seed2.windows(2).map(|w| solve::dist(w[0], w[1])).collect();
            // What the solve reaches for: on a three-segment chain, the ankle a
            // stub back from the target.
            let (aim, reach) = match (seed2.len(), stub) {
                (4, Some(angle)) => (
                    solve::sub(
                        end_target,
                        solve::scale(solve::rotate([1.0, 0.0], angle), lengths[2]),
                    ),
                    lengths[0] + lengths[1],
                ),
                _ => (end_target, lengths.iter().sum()),
            };
            if branch[KNEE_KICK_WAY] == 0.0 {
                branch[KNEE_KICK_WAY] = if aim[0] > 0.0 { 1.0 } else { -1.0 };
            }
            let way = branch[KNEE_KICK_WAY];
            let out = reach + KNEE_KICK_PAST;
            let along = out * out - aim[1] * aim[1];
            if along > 0.0 {
                // Out the kick's way only: a target already further out is
                // left where it is.
                let push = way * (along.sqrt() - way * aim[0]).max(0.0);
                [end_target[0] + smoother(kick) * push, end_target[1]]
            } else {
                end_target
            }
        }
        _ => end_target,
    };
    // How far the target may rise (the model's up, in the plane) before the
    // solve folds it: a descending swing's heel raise stops there (ADR 0181).
    let up = [0.0, 1.0, 0.0];
    let room = solve::fold_room(
        &seed2,
        end_target,
        rig.least_reach[index],
        stub,
        [dot3(up, e1), dot3(up, e2)],
        RAISE_FOLD_MARGIN,
    );
    let share = if rig.knee_follows_seed {
        1.0
    } else {
        solve::REACH_SHARE
    };
    let mut solved = solve::solve_reaching(
        &seed2,
        end_target,
        rig.least_reach[index],
        &ahead,
        stub,
        share,
    );
    if rig.knee_follows_seed {
        // Held from the first solve; out of reach (not folded too near) is
        // straight, where `Gait::step` changes the side for the next frame.
        branch[KNEE_SIDE] = knee_sign;
        branch[KNEE_STRAIGHT] = if solved.short > 0.0 { 1.0 } else { 0.0 };
        let length: f32 = seed2.windows(2).map(|w| solve::dist(w[0], w[1])).sum();
        let last = solved.points.len() - 1;
        branch[KNEE_GAP] = length - solve::dist(solved.points[0], solved.points[last]);
    }
    if rig.hips_part.is_none() {
        knee_to_its_side(&mut solved.points, hinge, e1, e2, knee_sign);
    }

    // Write back: each segment's turn about the hinge, carrying it from the
    // seed's place to the solve's.
    let m = leg.joints.len();
    let to3 = |p: P2, along: f32| -> [f32; 3] {
        add3(
            hip,
            add3(
                add3(scale3(e1, p[0]), scale3(e2, p[1])),
                scale3(axis, along),
            ),
        )
    };
    let mut last = Matrix4::IDENTITY;
    for k in 0..m {
        let before = solve::angle(solve::sub(seed2[k + 1], seed2[k]));
        let after = solve::angle(solve::sub(solved.points[k + 1], solved.points[k]));
        let delta = wrap_angle(after - before);
        let along = dot3(sub3(seed3[k], hip), axis);
        let motion = turn_matrix(axis, delta, seed3[k], to3(solved.points[k], along));
        for &part in &rig.parts[index].segments[k] {
            out.transforms[part] = motion.multiply(&out.transforms[part]);
        }
        last = motion;
    }
    // The foot: the last segment's motion, then every part of it turned to
    // the ground through the stance, about its own pivot and carried by the
    // foot part it hangs off, and left at the seed's angle at the swing's
    // apex.
    let feet = &rig.parts[index].foot;
    let rest_end = leg.rest_end();
    let mut finals: Vec<Matrix4> = Vec::with_capacity(feet.len());
    for (k, f) in feet.iter().enumerate() {
        let moved = last.multiply(&out.transforms[f.part]);
        let posed_pivot = to_f32(moved.transform_point(to_f64(f.pivot)));
        let goal_pivot = match f.parent {
            Some(parent) => to_f32(finals[parent].transform_point(to_f64(f.pivot))),
            None => {
                // A toe beside another: where it sits on a foot laid as it
                // rests, turned to the ground, from the solved end.
                let r = sub3(f.pivot, rest_end);
                let flat = solve::rotate([r[2], r[1]], wanted);
                let along = dot3(sub3(posed_pivot, hip), axis);
                let laid = to3(solve::add(solved.points[m], flat), along);
                add3(posed_pivot, scale3(sub3(laid, posed_pivot), 1.0 - bump))
            }
        };
        let a = to_f32(moved.transform_point([0.0, 0.0, 0.0]));
        let b = to_f32(moved.transform_point([0.0, 0.0, 1.0]));
        let forward = sub3(b, a);
        let now = solve::angle([dot3(forward, e1), dot3(forward, e2)]);
        let gap = match branch[..BRANCHES].get_mut(k + 1) {
            Some(was) => {
                *was = blend_gap(wanted - now, *was, bump);
                *was
            }
            None => wrap_angle(wanted - now),
        };
        let correction = (1.0 - bump) * gap;
        let fin = turn_matrix(axis, correction, posed_pivot, goal_pivot).multiply(&moved);
        out.transforms[f.part] = fin;
        finals.push(fin);
    }
    // Where the sole is read from: a three-segment leg's last segment laid
    // to the ground (`lay`, below) carries it, any other leg's foot.
    let last = &rig.parts[index].segments[m - 1];
    let segment = last
        .first()
        .copied()
        .filter(|_| stub.is_some() && lay.is_some());
    let carrier = segment.unwrap_or(leg.foot[0].part);
    // A leg swung out: its foot levelled sideways again, about the ankle.
    // Its sole's middle, beside the ankle as well as below it, moves up or
    // down by its offset across times the swing's sine: the caller has the
    // leg reach back by that too (`lay`'s third share), as by the lay's.
    // Left there, the Catapult's planted soles (their middle 70 or so
    // across from the ankle) stood 6 under flat ground through a turn and
    // 9 across a 30 degree slope (2026-11-03).
    let mut levelled = [0.0; 3];
    if let Some((axis, angle)) = abducted {
        let points = leg.posed_points(out);
        let ankle = points[points.len() - 1];
        let back = turn_matrix(axis, -angle, ankle, ankle);
        let sole = posed(out, carrier, rig.sole[index]);
        for f in feet {
            out.transforms[f.part] = back.multiply(&out.transforms[f.part]);
        }
        levelled = sub3(posed(out, carrier, rig.sole[index]), sole);
    }
    // The foot turned about its ankle to the heading it holds (the leg
    // reached for that ankle), so its sole stays where it came down. A
    // three-segment leg's last segment laid to the ground (`lay`, below) is
    // turned with its foot, about its upper joint: left on its leg's
    // heading, its sole (most of the foot's) swept round under the turning
    // body, 190 to 230 in a 90 degree a second turn (the Stormcrow's, the
    // Dire Wolf's, the Warhawk's, 2026-11-02).
    let free = foot_yaw(out, leg);
    let points = leg.posed_points(out);
    let mut ankle_at = points[points.len() - 1];
    let pivot = if segment.is_some() {
        points[m - 1]
    } else {
        ankle_at
    };
    let mut ankle = sub3(pivot, posed(out, carrier, rig.sole[index]));
    ankle[1] = 0.0;
    if let Some(held) = held {
        let d = wrap_angle(held - free);
        if d.abs() > 1e-4 && d.is_finite() {
            let turn = turn_matrix([0.0, 1.0, 0.0], d, pivot, pivot);
            let carried = if segment.is_some() {
                &last[..]
            } else {
                &[][..]
            };
            for p in carried.iter().copied().chain(feet.iter().map(|f| f.part)) {
                out.transforms[p] = turn.multiply(&out.transforms[p]);
            }
            ankle_at = point(&turn, ankle_at);
            levelled = sub3(point(&turn, levelled), point(&turn, [0.0; 3]));
        }
    }
    // The foot rolled about its own length through the ankle, its sole
    // turned to the ground's (`lay`: the ground's normal, model space, the
    // share of the turn, less the swing's tip as the pitch is, and the share
    // of the levelling's move above the leg reaches back by): its sole's
    // middle moves across by the ankle's height times the roll's sine, which
    // the caller has the leg reach back by. A three-segment leg's last
    // segment lies on the ground too and carries most of its sole (the
    // Stormcrow's, the Dire Wolf's and the Warhawk's ankle parts): it is
    // laid first, turned about its upper joint the least way that brings its
    // up to the ground's normal (rolled about its own line instead, its long
    // heel was left 30 under across a 30 degree slope and 84 in a turn on a
    // 10 degree one, pitched along the heading the foot holds), and its
    // sole's middle is read from it. The foot is carried to the segment's
    // end unturned: turned with it, a foot turned off its line to the
    // heading it holds was pitched instead (a Dire Wolf's toe, 85 into the
    // ground in a turn on the flat).
    let mut moved = [0.0; 3];
    if let Some((normal, share, level)) = lay {
        let share = share * (1.0 - bump);
        let part = leg.foot[0].part;
        let sole = posed(out, carrier, rig.sole[index]);
        if let Some(turn) =
            segment.and_then(|first| ground_turn(out, first, None, points[m - 1], normal, share))
        {
            for &p in last {
                out.transforms[p] = turn.multiply(&out.transforms[p]);
            }
            let end = point(&turn, ankle_at);
            let carry = Matrix4::translation(to_f64(sub3(end, ankle_at)));
            for f in feet {
                out.transforms[f.part] = carry.multiply(&out.transforms[f.part]);
            }
            ankle_at = end;
        }
        let length = normalize3(turned(out, part, [0.0, 0.0, 1.0]));
        if let Some(turn) = ground_turn(out, part, Some(length), ankle_at, normal, share) {
            for f in feet {
                out.transforms[f.part] = turn.multiply(&out.transforms[f.part]);
            }
        }
        moved = add3(
            sub3(posed(out, carrier, rig.sole[index]), sole),
            scale3(levelled, level * (1.0 - bump)),
        );
    }
    (
        solved.clamped,
        solved.short,
        solved.rise,
        free,
        ankle,
        moved,
        room,
    )
}

/// **The turn that lays a part to the ground** through `pivot`: `share` of
/// the turn that brings `read`'s up (its sole's normal at rest) nearest the
/// ground's `normal`, about `axis` (a roll), or about whichever axis turns it
/// least (`None`); `None` where it is next to none.
fn ground_turn(
    out: &Pose,
    read: usize,
    axis: Option<[f32; 3]>,
    pivot: [f32; 3],
    normal: [f32; 3],
    share: f32,
) -> Option<Matrix4> {
    let up = normalize3(turned(out, read, [0.0, 1.0, 0.0]));
    let normal = normalize3(normal);
    let (axis, angle) = match axis {
        Some(axis) => {
            let across = |v: [f32; 3]| normalize3(sub3(v, scale3(axis, dot3(v, axis))));
            let (up, to) = (across(up), across(normal));
            (axis, dot3(cross3(up, to), axis).atan2(dot3(up, to)))
        }
        None => {
            let axis = cross3(up, normal);
            let sin = dot3(axis, axis).sqrt();
            if sin < 1e-6 {
                return None;
            }
            (scale3(axis, 1.0 / sin), sin.atan2(dot3(up, normal)))
        }
    };
    let angle = angle * share;
    (angle.abs() > 1e-5 && angle.is_finite() && finite3(axis))
        .then(|| turn_matrix(axis, angle, pivot, pivot))
}

/// The foot's heading in the model, radians, `0` along `+Z`: read from its
/// side (the model's `+X` at rest), which the foot tips its toe about, so
/// it holds however far the toe tips. Read from its forward laid flat, it
/// spun wildly as a running foot's toe tipped down toward the vertical.
/// **The knee kept on its side of the body**: a solved knee standing the
/// wrong way along the body's forward (the model's `+Z` laid into the bend
/// plane, as the knee's side is read from the seed, [`super::read_knee_side`])
/// mirrored back across the line from the hip to the joint below it.
///
/// A chassis without a hips part solves in its thigh's own frame, which the
/// seed swings with the cycle, and the solve puts the knee on its side along
/// that frame's forward. The Kit Fox's thigh, running, turns that forward to
/// within a few degrees of the line from the hip to the foot on every step,
/// where the side is a coin's toss: on the bench's hill, at the ramp's
/// longer stride (ADR 0168), the line crossed it by a degree for one frame
/// and the knee was thrown ahead by 0.36 of the leg. Along the body's
/// forward the side stays clear while the leg is upright (it is in doubt
/// only for a leg lying level), so where it already holds nothing moves.
fn knee_to_its_side(points: &mut [P2], hinge: [f32; 3], e1: [f32; 3], e2: [f32; 3], sign: f32) {
    if points.len() < 3 {
        return;
    }
    let body = [0.0_f32, 0.0, 1.0];
    let forward = sub3(body, scale3(hinge, dot3(body, hinge)));
    let forward = [dot3(forward, e1), dot3(forward, e2)];
    let length = solve::len(forward);
    if !length.is_finite() || length <= 0.5 {
        return;
    }
    let forward = solve::scale(forward, 1.0 / length);
    let (hip, knee, below) = (points[0], points[1], points[2]);
    let line = solve::sub(below, hip);
    let l2 = line[0] * line[0] + line[1] * line[1];
    if l2 <= 0.0 {
        return;
    }
    let to = solve::sub(knee, hip);
    let t = (to[0] * line[0] + to[1] * line[1]) / l2;
    let foot = solve::add(hip, solve::scale(line, t));
    let off = solve::sub(knee, foot);
    if (off[0] * forward[0] + off[1] * forward[1]) * sign < 0.0 {
        points[1] = solve::sub(foot, off);
    }
}

fn foot_yaw(pose: &Pose, leg: &LegRig) -> f32 {
    let side = turned(pose, leg.foot[0].part, [1.0, 0.0, 0.0]);
    (-side[2]).atan2(side[0])
}

/// How many angle gaps a leg remembers: its toe segment's and its foot
/// parts' (a foot of more parts blends the rest the short way).
const BRANCHES: usize = 8;

/// The least a knee must rest across its line from its cycle's side for the
/// knees to follow the seed ([`GaitRig::knee_rests_across`]): between the
/// Atlas's 10.7 and the Crab's 7.3, which stand near straight, and the
/// Panther's 62.9, bent back.
pub const KNEE_FOLLOWS_ACROSS: f32 = 30.0;

/// What of the let-down's margin (0.5) a settled body is given back when it is
/// capped at its legs' reach (`stand_reach`): half, so it stands a quarter of a
/// unit under the reach measured.
const STAND_MARGIN_BACK: f32 = 0.25;

/// Where a leg keeps the side its knee is held on, past its angle gaps:
/// `+1` ahead of the hip-to-ankle line, `-1` behind, zero unset
/// ([`GaitRig::set_knee_follows_seed`]).
const KNEE_SIDE: usize = BRANCHES;
/// And the side the walk wants it on: the cycle's moving, its rest side
/// standing.
const KNEE_WANTED: usize = BRANCHES + 1;
/// Whether the leg's last solve left it straight (out of reach), `1` or `0`:
/// the walk changes the knee's side there, once a frame, after the solve
/// that is drawn (a later solve of the same frame, its tilt's, solved the
/// new side 17 off the line).
const KNEE_STRAIGHT: usize = BRANCHES + 2;
/// How far the leg's last solve fell short of straight, model units.
const KNEE_GAP: usize = BRANCHES + 3;
/// How far a swinging leg's target is pushed out to straight, `0..=1`: a leg
/// lifted on its rest side setting off ([`Gait::step`]), so its knee passes
/// straight and comes forward early in the swing. Left on its rest side, the
/// Panther's first swing folded its knee back 131 behind its line (157 at a
/// run) and changed it in a frame, 164 (the owner, 2026-11-16: "the right
/// knee seemingly bending back for a moment").
const KNEE_KICK: usize = BRANCHES + 4;
/// The way a kick pushes, `+1` ahead of the hip or `-1` behind, zero unset:
/// the way the foot lay from the hip as it began, kept until it lets go.
/// Kicked out on whichever side the foot lay at each frame, a run's swing
/// passing under the hip as the kick let go flipped its target 200 in a
/// frame; kicked always behind, the first swing (lifting from ahead of the
/// hip) was dragged back, its knee 94 in a frame.
const KNEE_KICK_WAY: usize = BRANCHES + 5;
/// How long the kick takes to push the target out, and to let it back,
/// seconds: let back over 0.2 s, a run's swing came under the hip still
/// kicked.
const KNEE_KICK_IN: f32 = 0.1;
const KNEE_KICK_OUT: f32 = 0.1;
/// The share of its leg's length a first step from standing may reach ahead
/// of its hip with ([`Gait::step`]'s `first_step`): short of straight, so the
/// knee lands a little bent and the body need not sink to reach it.
const FIRST_STEP_REACH: f32 = 0.98;
/// How far past its reach a kicked leg's target is pushed, model units: out
/// of reach, so its solve leaves it straight.
const KNEE_KICK_PAST: f32 = 2.0;
/// Setting off (something commanded), a knee wants the cycle's side above
/// this motion, under `KNEE_MOTION`: lower than `KNEE_STAND_MOTION`'s
/// hysteresis would let a creep's knee change and change back.
const KNEE_GO_MOTION: f32 = 0.2;
/// How long the walk's crouch takes to come in once every knee has come
/// forward setting off, seconds. Crouched while a knee stood on its rest
/// side, the Panther's planted legs folded further back (72 behind their
/// lines to 93), and the rise for the change took the body 57 up.
const KNEE_CROUCH_IN: f32 = 0.5;
/// Within this of straight the body rises (and sinks back) at
/// `KNEE_RISE_RATE`; further off, at `KNEE_RISE_FAST`.
const KNEE_NEAR: f32 = 10.0;
const KNEE_RISE_FAST: f32 = 200.0;
/// The motion above which a knee that follows the seed wants the cycle's
/// side, and below which (the walk all but settled) its rest side; between,
/// the side it has.
const KNEE_MOTION: f32 = 0.5;
const KNEE_STAND_MOTION: f32 = 0.1;
/// How fast the body rises, and sinks back, while a knee waits to change
/// sides, within `KNEE_NEAR` of straight: model units a second. Near
/// straight a knee moves fast for a small rise (about `sqrt(238 x the
/// shortfall)` on the Panther's leg): rising at 150 on top of the walk's own
/// crouch easing out, its knee snapped 40 in a frame or two as it stopped;
/// at 50, about 14. Further off it rises at `KNEE_RISE_FAST`: at 50 all the
/// way, and waiting for the walk's motion to fade, it stood up a second and
/// a half after it stopped (the owner, 2026-11-16: "That delay seems a bit
/// long").
const KNEE_RISE_RATE: f32 = 50.0;
/// The most it rises, a share of the leg's length; past it the knee changes
/// sides where it is.
const KNEE_RISE_MOST: f32 = 0.12;

/// **An angle gap taken the way round nearest `was`**, radians: the short
/// way where there is no `was` (`NaN`, or zero, the short way already). Blending the seed's toe segment or
/// foot to its rest angle the short way, a gap crossing half a turn (a
/// running Mech's toe flicked far back) flipped it over in one frame.
fn unwrap_near(gap: f32, was: f32) -> f32 {
    let short = wrap_angle(gap);
    if was.is_finite() {
        let tau = std::f32::consts::TAU;
        short + tau * ((was - short) / tau).round()
    } else {
        short
    }
}

/// **The gap a part is blended across**, `bump` of the way back from it:
/// the way round nearest the last frame's while the blend is part-way, so
/// it cannot flip; the short way while the part is laid all the way (no
/// bump), where either way is the same pose. Kept the far way after a jump
/// (a ground switched under a long walk), the memory spun the foot through
/// part of a turn on every swing after (the Zeus's left foot, every step).
fn blend_gap(gap: f32, was: f32, bump: f32) -> f32 {
    if bump <= 1e-4 {
        wrap_angle(gap)
    } else {
        unwrap_near(gap, was)
    }
}

/// From angle `a` toward `b` by `t`, the short way round, radians.
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    a + wrap_angle(b - a) * t
}

/// **The hip's yaw** (M1b): the whole leg turned about the vertical through
/// its hip so that `target` (the sole's middle, model space) stands as far
/// across the bend plane as the seed's own sole does. The leg bends only in
/// its plane, so a foot planted ahead of or behind the hip while the body
/// turns in place was carried round with the body (the bench's 80 to 280
/// units of slide); a walk straight ahead asks for no yaw. The turn fades
/// out as the target comes under the hip, where a yaw cannot reach across,
/// is held within `limit` ([`Tuning::hip_yaw_limit`]), and is kept only
/// where it brings the target nearer the plane.
fn hip_yaw(
    out: &mut Pose,
    rig: &GaitRig,
    index: usize,
    leg: &LegRig,
    target: [f32; 3],
    limit: f32,
) {
    let up = [0.0_f32, 1.0, 0.0];
    let hip_part = leg.joints[0].part;
    let hip = posed(out, hip_part, leg.joints[0].rest);
    let hinge = turned(out, hip_part, leg.hinge);
    let h = normalize3([hinge[0], 0.0, hinge[2]]);
    if !finite3(h) || dot3(h, h) < 0.5 {
        return;
    }
    let d = cross3(up, h);
    let sole = posed(out, leg.foot[0].part, rig.sole[index]);
    let v = sub3(target, hip);
    let (l_t, a) = (dot3(v, h), dot3(v, d));
    let l_f = dot3(sub3(sole, hip), h);
    let reach = (l_t * l_t + a * a).sqrt();
    let chain = leg.chain_length();
    if !reach.is_finite() || reach < 1e-3 || l_f.abs() >= reach {
        return;
    }
    // l_t cos(θ) + a sin(θ) = l_f, the nearer root.
    let psi = a.atan2(l_t);
    let spread = (l_f / reach).acos();
    let theta = [psi - spread, psi + spread]
        .into_iter()
        .map(wrap_angle)
        .min_by(|x, y| x.abs().total_cmp(&y.abs()))
        .unwrap_or(0.0);
    let fade = ((a.abs() - 0.02 * chain) / (0.1 * chain)).clamp(0.0, 1.0);
    let theta = (theta * fade).clamp(-limit, limit);
    if theta.abs() < 1e-4 || !theta.is_finite() {
        return;
    }
    let turn = turn_matrix(up, theta, hip, hip);
    let turned_hinge = to_f32(turn.transform_point(to_f64(add3(hip, h))));
    let after = dot3(v, sub3(turned_hinge, hip));
    if (after - l_f).abs() >= (l_t - l_f).abs() {
        return;
    }
    let parts = &rig.parts[index];
    for &part in parts
        .segments
        .iter()
        .flatten()
        .chain(parts.foot.iter().map(|f| &f.part))
    {
        out.transforms[part] = turn.multiply(&out.transforms[part]);
    }
}

/// **The hip's swing out**: after [`hip_yaw`], the whole leg turned about
/// the body's forward through its hip so that `target` stands as far across
/// the bend plane as the seed's own sole does, within `limit` radians. The
/// yaw cannot reach across a foothold under the hip; a turning body leaves
/// its planted feet there. Returns the axis and the angle turned, for the
/// foot to be levelled back.
fn abduct(
    out: &mut Pose,
    rig: &GaitRig,
    index: usize,
    leg: &LegRig,
    target: [f32; 3],
    limit: f32,
) -> Option<([f32; 3], f32)> {
    if limit <= 0.0 {
        return None;
    }
    let hip_part = leg.joints[0].part;
    let hip = posed(out, hip_part, leg.joints[0].rest);
    let hinge = normalize3(turned(out, hip_part, leg.hinge));
    let frame_part = rig.hips_part.unwrap_or(hip_part);
    let ahead = turned(out, frame_part, [0.0, 0.0, 1.0]);
    let e1 = normalize3(sub3(ahead, scale3(hinge, dot3(ahead, hinge))));
    let e2 = cross3(e1, hinge);
    if !finite3(e1) || !finite3(e2) {
        return None;
    }
    let sole = posed(out, leg.foot[0].part, rig.sole[index]);
    let v = sub3(target, hip);
    let across = dot3(v, hinge) - dot3(sub3(sole, hip), hinge);
    let below = dot3(v, e2);
    // Faded as the target comes up toward the hip's height, where the turn
    // that reaches across grows without bound (a running Mech's rear foot,
    // lifted behind it, swung out to the limit and back in two frames).
    let chain = leg.chain_length();
    let deep = ((below.abs() / chain - 0.25) / 0.25).clamp(0.0, 1.0);
    if deep <= 0.0 {
        return None;
    }
    // Turning by `phi` about `e1` takes `hinge` to `hinge cos + e2 sin`, so
    // the target's place across rises by about `below * phi` (the sole's,
    // turned with the leg, stays where it was against the plane).
    let phi = (-across / below).atan().clamp(-limit, limit) * smoother(deep);
    if phi.abs() < 1e-4 || !phi.is_finite() {
        return None;
    }
    let turn = turn_matrix(e1, phi, hip, hip);
    let parts = &rig.parts[index];
    for &part in parts
        .segments
        .iter()
        .flatten()
        .chain(parts.foot.iter().map(|f| &f.part))
    {
        out.transforms[part] = turn.multiply(&out.transforms[part]);
    }
    Some((e1, phi))
}

/// The rigid motion turning by `radians` about `axis` that carries `from`
/// to `to`: `x' = R (x - from) + to`.
fn turn_matrix(axis: [f32; 3], radians: f32, from: [f32; 3], to: [f32; 3]) -> Matrix4 {
    let a = to_f64(normalize3(axis));
    let (s, c) = f64::from(radians).sin_cos();
    let t = 1.0 - c;
    let r = [
        [
            c + a[0] * a[0] * t,
            a[0] * a[1] * t - a[2] * s,
            a[0] * a[2] * t + a[1] * s,
        ],
        [
            a[1] * a[0] * t + a[2] * s,
            c + a[1] * a[1] * t,
            a[1] * a[2] * t - a[0] * s,
        ],
        [
            a[2] * a[0] * t - a[1] * s,
            a[2] * a[1] * t + a[0] * s,
            c + a[2] * a[2] * t,
        ],
    ];
    let f = to_f64(from);
    let q = to_f64(to);
    let mut m = Matrix4::IDENTITY;
    for row in 0..3 {
        m.rows[row][..3].copy_from_slice(&r[row]);
        m.rows[row][3] = q[row] - (r[row][0] * f[0] + r[row][1] * f[1] + r[row][2] * f[2]);
    }
    m
}

fn wrap_angle(a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let mut a = a.rem_euclid(tau);
    if a > std::f32::consts::PI {
        a -= tau;
    }
    if a.is_finite() { a } else { 0.0 }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mid(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        (a[0] + b[0]) * 0.5,
        (a[1] + b[1]) * 0.5,
        (a[2] + b[2]) * 0.5,
    ]
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = sub3(a, b);
    dot3(d, d).sqrt()
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = dot3(v, v).sqrt();
    if l > 1e-9 {
        scale3(v, 1.0 / l)
    } else {
        [0.0, 0.0, 0.0]
    }
}

fn finite3(v: [f32; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

fn to_f64(p: [f32; 3]) -> [f64; 3] {
    [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]
}

#[allow(clippy::cast_possible_truncation)]
fn to_f32(p: [f64; 3]) -> [f32; 3] {
    [p[0] as f32, p[1] as f32, p[2] as f32]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A trailing foot's place on a slope is its leg's reach from the
    /// hip**, on the level the plain one, and the same answer however the
    /// foot stood the frame before: read off that frame's height, a run up a
    /// steep slope threw the foot to and fro (2026-12-23, the Stalker).
    #[test]
    fn a_trailing_foot_on_a_slope_settles_at_its_reach() {
        let (r, under) = (700.0_f32, 620.0_f32);
        let flat = (r * r - under * under).sqrt();
        assert!((carry_back(r, under, 0.0) - flat).abs() < 1e-2);
        for degrees in [-22.0_f32, -8.0, 8.0, 15.0, 22.0, 30.0] {
            let rises = degrees.to_radians().tan();
            let b = carry_back(r, under, rises);
            let below = under + rises * b;
            assert!(
                b > 0.0 && (b.hypot(below) - r).abs() < 0.1,
                "{degrees}: {b}"
            );
            // The old way, from two places the foot might have stood.
            let old = |b: f32| (r * r - (under + rises * b).powi(2)).max(0.0).sqrt();
            assert!((old(b) - b).abs() < 1.0, "{degrees}: the same place");
        }
        // Up 22 degrees the old way never settled there.
        let rises = 22.0_f32.to_radians().tan();
        let old = |b: f32| (r * r - (under + rises * b).powi(2)).max(0.0).sqrt();
        let b = carry_back(r, under, rises);
        let mut at = b + 5.0;
        for _ in 0..20 {
            at = old(at);
        }
        assert!((at - b).abs() > 40.0, "the control: {at} against {b}");
        // Out of reach altogether: under the hip.
        assert_eq!(carry_back(500.0, 620.0, 0.2), 0.0);
    }

    #[test]
    fn a_turn_matrix_carries_from_to_to_and_turns_about_its_axis() {
        let m = turn_matrix(
            [1.0, 0.0, 0.0],
            std::f32::consts::FRAC_PI_2,
            [0.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
        );
        let p = m.transform_point([0.0, 0.0, 0.0]);
        assert!((p[0] - 5.0).abs() < 1e-6);
        // A quarter turn about +X takes +Y to +Z.
        let q = m.transform_point([0.0, 1.0, 0.0]);
        assert!((q[2] - 1.0).abs() < 1e-6 && q[1].abs() < 1e-6, "{q:?}");
    }

    /// An archive sole's tips are its parts' footprint corners: a square
    /// toe's four corners, its edges' and middle's points left out, each
    /// place's lowest point kept; a second part's own.
    #[test]
    fn an_archive_soles_tips_are_its_parts_corners() {
        let mut sole = Vec::new();
        for x in [-100.0, 0.0, 100.0] {
            for z in [0.0, 50.0, 140.0] {
                sole.push((7, [x, 2.0, z]));
                sole.push((7, [x, 0.0, z]));
            }
        }
        sole.push((3, [0.0, 0.0, -100.0]));
        sole.push((3, [10.0, 0.0, -90.0]));
        let mut tips = archive_tips(&sole);
        tips.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            tips,
            vec![
                (3, [0.0, 0.0, -100.0]),
                (3, [10.0, 0.0, -90.0]),
                (7, [-100.0, 0.0, 0.0]),
                (7, [-100.0, 0.0, 140.0]),
                (7, [100.0, 0.0, 0.0]),
                (7, [100.0, 0.0, 140.0]),
            ]
        );
    }

    #[test]
    fn the_placement_round_trips_and_faces_its_heading() {
        let place = Placement::new([100.0, 5.0, -50.0], 30.0);
        let w = place.to_world([12.0, 3.0, -40.0]);
        let back = place.to_model(w);
        assert!((back[0] - 12.0).abs() < 1e-3 && (back[2] + 40.0).abs() < 1e-3);
        // Forward at heading 90 is world +X.
        let east = Placement::new([0.0; 3], 90.0).to_world([0.0, 0.0, 1.0]);
        assert!((east[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_body_slope_reads_a_ledge_as_level() {
        let place = Placement::new([0.0; 3], 0.0);
        let ramp = |_x: f32, z: f32| z * 0.25;
        let (pitch, roll) = body_slope(&place, [0.0; 3], 400.0, 0.5, &ramp);
        assert!(
            (pitch + 14.04).abs() < 0.1 && roll.abs() < 1e-3,
            "{pitch} {roll}"
        );
        let cliff = |_x: f32, z: f32| if z > 50.0 { 5_000.0 } else { 0.0 };
        let (pitch, _) = body_slope(&place, [0.0; 3], 400.0, 0.5, &cliff);
        assert!(pitch.abs() < 1e-3, "{pitch}");
    }
}
