//! **The tuning the lab exposes**: every field of the game's
//! [`mercs_assets::gait::walk::Tuning`], each with the folder it sits in
//! and a slider's range. The client reads each from its lever,
//! [`lever`]'s name (`mech_gait::TUNING_LEVERS`). The page builds its
//! panel from this table, so a field added to `Tuning` shows once it is
//! listed here.

use mercs_assets::gait::walk::Tuning;

pub struct Field {
    pub name: &'static str,
    pub folder: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub help: &'static str,
    pub get: fn(&Tuning) -> f32,
    pub set: fn(&mut Tuning, f32),
}

macro_rules! field {
    ($name:ident, $folder:expr, $min:expr, $max:expr, $step:expr, $help:expr) => {
        Field {
            name: stringify!($name),
            folder: $folder,
            min: $min,
            max: $max,
            step: $step,
            help: $help,
            get: |t| t.$name,
            set: |t, v| t.$name = v,
        }
    };
}

/// The lever the client reads a field from: `MERCS_MECH_GAIT_` and its
/// name in capitals.
pub fn lever(name: &str) -> String {
    format!("MERCS_MECH_GAIT_{}", name.to_uppercase())
}

pub const CADENCE: &str = "cadence and stride";
pub const BODY: &str = "body: bob, lean, height";
pub const FEET: &str = "feet: stance, swing, plant";
pub const TURNING: &str = "turning, slopes, stops";
pub const BUMPS: &str = "bumps and shoves";
pub const JETS: &str = "jump jets";
pub const RAMPS: &str = "ramps";

pub fn fields() -> Vec<Field> {
    vec![
        // Cadence and stride.
        field!(
            stride,
            CADENCE,
            0.3,
            2.0,
            0.01,
            "the stride over the one the seed measures: below one steps quicker and shorter"
        ),
        field!(
            run_stride,
            CADENCE,
            0.5,
            2.5,
            0.01,
            "the stride at a full run, times the walk's: above 1 a run steps longer and less often"
        ),
        field!(
            stretch,
            CADENCE,
            0.0,
            1.0,
            0.01,
            "above the run the lab was tuned at (1.6 times the walk tempo's speed), the stride grows by the speed's ratio to it to this power and the cadence takes the rest: 0 the cadence alone, 1 the cadence held at that run's"
        ),
        field!(
            stretch_duty,
            CADENCE,
            0.0,
            1.0,
            0.01,
            "how much of a stretched stride's longer sweep past the hip a shorter stance gives back: 1 the legs sweep as far as at the tuned run and the run spends longer off the ground; 0 the legs reach further"
        ),
        field!(
            run_carry,
            CADENCE,
            0.0,
            1.0,
            0.01,
            "at a run, how far a swing starts from its lift-off carried with the body: 1 the foot swings forward under the hips; 0 it starts from where it lifted, left behind the hip as the body runs on over a long swing"
        ),
        field!(
            ease_run,
            CADENCE,
            0.02,
            2.0,
            0.01,
            "seconds the walk-run mix takes to follow the selector (its easing's time constant)"
        ),
        field!(
            ease_direction,
            CADENCE,
            0.02,
            2.0,
            0.01,
            "seconds a change between forward and reverse takes to turn the loops over"
        ),
        // The body.
        field!(
            ease_tempo,
            CADENCE,
            0.0,
            1.0,
            0.01,
            "seconds the clock's tempo takes to follow the speed (0: at once); eased, a speed passing through zero cannot surge it"
        ),
        field!(
            bob,
            BODY,
            0.0,
            1.5,
            0.01,
            "the share of the original's hip bob kept"
        ),
        field!(
            lean,
            BODY,
            0.0,
            1.0,
            0.01,
            "the share of the ground's slope the body leans by"
        ),
        field!(
            lean_down,
            BODY,
            -0.5,
            1.0,
            0.01,
            "the share of the slope the body leans by going down it: below lean it stays nearer level, negative leans back"
        ),
        field!(
            descent_crouch,
            BODY,
            0.0,
            0.6,
            0.01,
            "going down, how far the body crouches, a share of the leg at a 45 degree descent"
        ),
        field!(
            crouch,
            BODY,
            0.0,
            0.3,
            0.005,
            "how far the body is carried under the walk's own height, a share of the leg: lower, a longer step still bends"
        ),
        field!(
            hips_lock,
            BODY,
            0.0,
            1.0,
            1.0,
            "above zero, the hips fastened to the torso, the thighs turning in their own hip joints (the Nova)"
        ),
        field!(
            ease_height,
            BODY,
            0.01,
            1.0,
            0.01,
            "seconds the body's height takes to follow its target"
        ),
        field!(
            ease_lean,
            BODY,
            0.01,
            2.0,
            0.01,
            "seconds the body's lean takes to follow the slope"
        ),
        field!(
            toward_higher,
            BODY,
            0.0,
            1.0,
            0.01,
            "the pelvis stands over the lower foot's ground and this share toward the higher's"
        ),
        field!(
            height_reach,
            BODY,
            0.05,
            1.0,
            0.01,
            "the most the body drops or rises for its feet, a share of the leg"
        ),
        field!(
            hip_yaw,
            BODY,
            0.0,
            20.0,
            0.1,
            "the hips' yaw on the step, degrees either way: the swing leg's hip leads, once a stride"
        ),
        field!(
            hip_roll,
            BODY,
            0.0,
            10.0,
            0.1,
            "the hips' roll on the step, degrees either way: the body dips over the stance leg, once a stride"
        ),
        field!(
            step_pitch,
            BODY,
            0.0,
            8.0,
            0.05,
            "the body's pitch on the step, degrees either way: the nose dips at the bob's low, twice a stride"
        ),
        field!(
            stabilize,
            BODY,
            0.0,
            1.0,
            0.01,
            "the share of the step's yaw and roll the upper body takes back, so the hips work under it"
        ),
        field!(
            run_bob,
            BODY,
            0.0,
            1.5,
            0.01,
            "the share of bob kept at a full run, where the run's arc takes over"
        ),
        field!(
            run_rise,
            BODY,
            0.0,
            0.3,
            0.005,
            "the run's arc: how far the body rises while both feet are off the ground, a share of the leg"
        ),
        field!(
            run_compress,
            BODY,
            0.0,
            0.15,
            0.005,
            "the run's arc: how far the body drops at each mid-stance, a share of the leg"
        ),
        field!(
            run_lean,
            BODY,
            0.0,
            20.0,
            0.1,
            "how far the body leans forward at a full run, degrees"
        ),
        field!(
            run_lean_speed,
            BODY,
            0.0,
            4000.0,
            50.0,
            "how fast the body goes for the whole run lean, units a second (slower leans less; 0: any speed)"
        ),
        // The feet.
        field!(
            duty_floor,
            FEET,
            0.4,
            0.95,
            0.01,
            "the least stance share at a creep (the seed's own duty is mixed in as it gets under way)"
        ),
        field!(
            lift,
            FEET,
            0.0,
            1.5,
            0.01,
            "the share of the original's swing lift kept (the foot over the stance foot at the swing's top)"
        ),
        field!(
            lift_floor,
            FEET,
            0.0,
            0.3,
            0.005,
            "the least swing lift, a share of the leg"
        ),
        field!(
            run_duty,
            FEET,
            0.2,
            0.9,
            0.01,
            "the most stance share at a full run: below 0.5 both feet leave the ground for part of the stride"
        ),
        field!(
            run_lift,
            FEET,
            0.5,
            2.5,
            0.01,
            "the swing's lift at a full run, times the walk's"
        ),
        field!(
            run_lift_hold,
            FEET,
            0.0,
            1.0,
            0.01,
            "how far a run's swing holds its lift: 0 a raised cosine, 1 a plateau"
        ),
        field!(
            symmetry,
            FEET,
            0.0,
            1.0,
            0.01,
            "how far the two legs are evened: 1 gives both the same stance middle and lands them half a loop apart"
        ),
        field!(
            foot_hold,
            FEET,
            0.0,
            1.0,
            0.01,
            "how much of the heading a foot came down with it keeps through the stance: 1 holds it while the leg turns above it, 0 turns it with the leg"
        ),
        field!(
            swing_tilt,
            FEET,
            0.0,
            1.0,
            0.01,
            "the share of the seed's tip of the foot (toe-down) kept through the swing, never so far a tip goes below the ground: 0 keeps it laid as it lands"
        ),
        field!(
            creep_lift,
            FEET,
            0.0,
            1.0,
            0.01,
            "the share of the swing's lift kept at a creep, all of it at a walk"
        ),
        field!(
            lead,
            FEET,
            0.0,
            1.0,
            0.01,
            "how far ahead of home a foot's moving neutral is led, a share of a stride's stance"
        ),
        field!(
            reverse_stride,
            FEET,
            0.3,
            2.5,
            0.01,
            "the stride in reverse, times the walk's"
        ),
        field!(
            reverse_lead,
            FEET,
            0.0,
            2.0,
            0.01,
            "the lead in reverse, times the lead"
        ),
        field!(
            reverse_centre,
            FEET,
            0.0,
            1.0,
            0.01,
            "the share kept of the reverse loop's stance middle, which stands behind the hip"
        ),
        field!(
            reverse_duty,
            FEET,
            0.2,
            1.0,
            0.01,
            "the most stance share in reverse: below a half, both feet leave the ground"
        ),
        field!(
            reverse_bob,
            FEET,
            0.0,
            1.0,
            0.01,
            "the share of the bob kept in reverse"
        ),
        field!(
            turnabout,
            FEET,
            0.0,
            1.0,
            0.01,
            "how far a change between forward and reverse is stepped through (0: as before 2026-12-23)"
        ),
        // Turning, slopes and stops.
        field!(
            turn_radius,
            TURNING,
            0.05,
            2.0,
            0.01,
            "the radius a turn in place steps through, a share of the walk's stride"
        ),
        field!(
            descent_shift,
            TURNING,
            0.0,
            3.0,
            0.01,
            "going down, how much shorter the stride is: over 1 + this at a 45 degree descent (the short, braking step)"
        ),
        field!(
            descent_lift,
            TURNING,
            0.0,
            1.0,
            0.01,
            "going down, the share of the swing's lift taken off while the foot is behind and uphill, at a 45 degree descent"
        ),
        field!(
            abduct_limit,
            TURNING,
            0.0,
            1.0,
            0.01,
            "the most a leg swings out sideways at its hip, radians, to reach a foothold its hip's yaw cannot (one under the hip as the body turns)"
        ),
        field!(
            hip_yaw_limit,
            TURNING,
            0.0,
            1.6,
            0.01,
            "the most a hip turns its leg about the vertical, radians"
        ),
        field!(
            turn_carry,
            TURNING,
            0.0,
            1.0,
            0.01,
            "how far a swing is carried round with the body's turn: the place it swings from recedes straight behind the body, as in a straight run, rather than staying where the foot lifted while the body turns away over it"
        ),
        field!(
            turn_lead,
            TURNING,
            0.0,
            1.0,
            0.01,
            "how far each foot's lead follows its own speed round a turn: the outer foot, going round faster, lands further ahead and the inner nearer, so each stance straddles its hip"
        ),
        field!(
            turn_stride,
            TURNING,
            0.0,
            2.0,
            0.01,
            "how much a turn shortens the step: the stride over 1 + this times the heading turned in a stride, radians (quicker, shorter steps; none in place)"
        ),
        field!(
            turn_hips,
            TURNING,
            0.0,
            0.5,
            0.01,
            "the hips and legs turned into a turn, seconds of the turn rate (they face where the body will that far ahead); the torso stays on its heading"
        ),
        field!(
            turn_bank,
            TURNING,
            0.0,
            0.5,
            0.01,
            "the body's bank into a turn, a share of the lean a runner takes against its pull (atan of speed times turn rate over gravity); the torso keeps as much of it as of the step's roll"
        ),
        field!(
            drift_step,
            TURNING,
            0.0,
            1.0,
            0.01,
            "how far the steps follow the body's motion across its heading (the simulation's velocity trails a turning heading): one leads each foothold, carries each swing and paces the cadence by the way the body really goes"
        ),
        field!(
            drift_hips,
            TURNING,
            0.0,
            1.0,
            0.01,
            "the share of the angle between the heading and the way the body goes that the hips and legs turn toward it, the torso held on its heading"
        ),
        field!(
            slope_step,
            TURNING,
            0.0,
            5.0,
            0.05,
            "how much a slope shortens the step: the stride over 1 + this * tan(slope)"
        ),
        field!(
            slope_reach,
            TURNING,
            0.1,
            1.5,
            0.01,
            "where the body reads the slope from, a share of the leg either side"
        ),
        field!(
            ledge_step,
            TURNING,
            0.0,
            1.0,
            0.01,
            "the deepest a foothold's ground may lie below the body's, a share of the leg: deeper is a ledge, and the foothold is drawn in toward the body to its edge (0: none)"
        ),
        field!(
            shove_hold,
            BUMPS,
            0.0,
            1.5,
            0.01,
            "seconds a shove (a collision's velocity change, faster than any drive) holds the walk: its direction, mix and cadence kept, its clock stopped, a swinging foot set down at once, planted feet kept (0: none, a shove read as a change of throttle)"
        ),
        field!(
            shove_pitch,
            BUMPS,
            0.0,
            10.0,
            0.1,
            "the body's recoil from a shove, degrees of pitch (and roll, across) away from the hit per 1,000 u/s of it"
        ),
        field!(
            shove_dip,
            BUMPS,
            0.0,
            0.2,
            0.005,
            "the recoil's dip, a share of the leg per 1,000 u/s of shove"
        ),
        field!(
            brace_lean,
            BUMPS,
            0.0,
            20.0,
            0.1,
            "degrees the body leans into what it pushes against (through a shove's hold, the throttle asking for a speed the body goes under a quarter of)"
        ),
        field!(
            skate,
            JETS,
            0.0,
            2.0,
            0.01,
            "the skate (the jets pushing a grounded Mech along, the drive off): the walk held, each planted foot dragged with the body and slid home under the hips over this many seconds, never lifted, still on the ground under it; held after the jets until the body slows to the throttle's speed (0: none, the skate's speed read as a run)"
        ),
        field!(
            skate_crouch,
            JETS,
            0.0,
            0.3,
            0.005,
            "through a skate, the body crouched by this share of the leg"
        ),
        field!(
            skate_lean,
            JETS,
            0.0,
            20.0,
            0.1,
            "through a skate, degrees the body leans back against the way it is pushed"
        ),
        field!(
            skate_spread,
            JETS,
            0.0,
            1.0,
            0.01,
            "through a skate, each foot set out by this share of its hip's distance from the body's middle"
        ),
        field!(
            skate_reach,
            JETS,
            0.0,
            1.0,
            0.01,
            "out of a skate, until each foot has stepped in its turn, how far from its hip a planted foot is let stand, a share of the leg: further behind it slides after the body (no faster than the body goes) and lifts at its stance's end (0: left standing, the leg's reach lowering the body)"
        ),
        field!(
            leap,
            JETS,
            0.0,
            1.0,
            0.01,
            "the leap (off its ground: a jump, a walk off a ledge, a glide): the walk drawn in the air, the feet going into each pose over this many seconds (0: none, the walk let go above 60 units to the recovered cycle)"
        ),
        field!(
            leap_launch,
            JETS,
            0.0,
            1.0,
            0.01,
            "a lift-off rising holds each planted foot where it pushed off for this many seconds, its leg straightening as the body rises (0: no launch)"
        ),
        field!(
            leap_tuck,
            JETS,
            0.0,
            0.5,
            0.005,
            "in the air, the feet drawn up toward the hips by this share of the leg (the leading foot by half)"
        ),
        field!(
            leap_lead,
            JETS,
            0.0,
            0.5,
            0.005,
            "in the air, the foot that would come down next led forward and the other held back by this share of the leg"
        ),
        field!(
            leap_brace,
            JETS,
            0.0,
            2.0,
            0.01,
            "coming down, the legs brace (reach for the ground, feet levelled) once it is this many seconds away at the descent's speed"
        ),
        field!(
            leap_reach,
            JETS,
            0.0,
            300.0,
            1.0,
            "bracing, each foot reaches this many units below where it stands (never into the ground, nor past its leg's reach): the simulation catches a jump within 100 over its ground"
        ),
        field!(
            leap_sink,
            JETS,
            0.0,
            0.4,
            0.005,
            "on landing the hips sink by this share of the leg at a hard landing (2,000 u/s down) ..."
        ),
        field!(
            leap_sink_power,
            JETS,
            0.5,
            3.0,
            0.05,
            "... by the descent's speed over that to this power, no slower than 600 u/s (1: in step with the speed, as round four drew it; 2: by the energy the legs take up) ..."
        ),
        field!(
            leap_sink_most,
            JETS,
            0.0,
            0.5,
            0.005,
            "... and by this share of the leg at the most (at 1 and the most at leap_sink, the sink of round four)"
        ),
        field!(
            leap_land,
            JETS,
            0.05,
            2.0,
            0.01,
            "the landing's sink lasts this many seconds, down quickly and back slowly"
        ),
        field!(
            leap_toe,
            JETS,
            0.0,
            60.0,
            0.5,
            "degrees each foot's toe points down in the air, levelled as the legs brace"
        ),
        field!(
            topple,
            JETS,
            0.0,
            60.0,
            0.5,
            "walked off an edge (falling, the jets off), the body tips toward the drop by this many degrees at the most as its centre goes over, its legs with it, and is righted as the legs brace for the landing (0: held level in the air)"
        ),
        field!(
            topple_time,
            JETS,
            0.0,
            1.0,
            0.01,
            "the topple tips over this many seconds (a spring's time constant) and is righted twice as fast (0: no topple)"
        ),
        field!(
            topple_carry,
            JETS,
            0.0,
            1.5,
            0.05,
            "walked off a sheer face (a roof's edge), the drawn Mech is carried out from it by this share of the clearance its geometry under the roof's top needs (looked ahead by the descent over topple_time), eased at half topple_time and let back over leap_land from the touchdown (0: drawn where the simulation has it, as round four drew it)"
        ),
        field!(
            ease_motion,
            TURNING,
            0.02,
            2.0,
            0.01,
            "seconds the seed's swing takes to fade in at a start and out at a stop"
        ),
        field!(
            settle_tempo,
            TURNING,
            0.5,
            8.0,
            0.05,
            "settling home steps at the original's walk tempo times this..."
        ),
        field!(
            settle_hz,
            TURNING,
            0.1,
            4.0,
            0.05,
            "...and at least this many cycles a second"
        ),
        field!(
            home_tolerance,
            TURNING,
            0.005,
            0.5,
            0.005,
            "a foot within this share of the walk's stride of home is home; all home freezes the clock"
        ),
        field!(
            rush_strides,
            TURNING,
            0.2,
            4.0,
            0.05,
            "a foot down further than this many strides from where it belongs is stepped home at once"
        ),
        field!(
            rush_seconds,
            TURNING,
            0.05,
            1.5,
            0.01,
            "how long that quick step home takes, seconds"
        ),
        field!(
            named_lay,
            FEET,
            0.0,
            1.0,
            0.05,
            "a remade Mech's planted foot laid to the ground under it as an archive foot is (pitched along the heading it holds, rolled to the ground's normal), a share of the roll (0: laid as its leg lays it)"
        ),
        field!(
            named_tips,
            FEET,
            0.0,
            1.0,
            1.0,
            "above 0, a remade Mech's swinging foot keeps every point that stands lowest as it tips and rolls over the ground (0: only each foot part's front and back points)"
        ),
        field!(
            level_shift,
            FEET,
            0.0,
            1.0,
            0.05,
            "a laid foot's leg reaches back by its sole's move as a swung-out leg's foot is levelled about its ankle, a share (0: left where the levelling moves it, up or down by its middle's offset across)"
        ),
        field!(
            reach_drop,
            FEET,
            0.0,
            1.0,
            0.01,
            "through a turn (faded in from 20 to 40 degrees a second), the most a planted foot's reach lowers the body below its height, a share of the leg: past it the foot steps (0: as far as the reach needs; walking straight it always is)"
        ),
        field!(
            sole_across,
            FEET,
            0.0,
            1.0,
            0.05,
            "how far a laid sole's height reads the ground across it too, taps at its sides and between, a share (0: along it only)"
        ),
        // Ramps (ADR 0168).
        field!(
            ramp_stride,
            RAMPS,
            0.0,
            1.5,
            0.05,
            "on a ramp, the stride given back toward the flat walk's at the same speed, and the cadence with it: the share of the way from the stride the slope shortens (slope_step, descent_shift) to flat's (0: the short, quick steps of before; 1: flat's stride and cadence)"
        ),
        field!(
            ramp_shift,
            RAMPS,
            0.0,
            1.5,
            0.05,
            "on a ramp, the stance moved uphill, a share of the way to the point on the slope nearest the hip, where the leg reaches as far ahead as behind (0: under the hip, where a longer stride's downhill end runs out of reach)"
        ),
        field!(
            ramp_level,
            RAMPS,
            0.0,
            1.0,
            0.05,
            "on a ramp, walking, the share of the slope's own plane taken out of each foot's ground before the body stands over its feet, so it stands as high over the ground under it as on the level (0: over its feet, lower going down and higher going up, its swinging foot read at its landing ahead)"
        ),
        field!(
            ramp_crouch,
            RAMPS,
            0.0,
            0.3,
            0.005,
            "on a ramp, walking, the body lowered by this share of the leg, going up or down"
        ),
        field!(
            ramp_from,
            RAMPS,
            0.0,
            30.0,
            0.5,
            "the slope, degrees, at which the ramp's stride, shift and crouch begin..."
        ),
        field!(
            ramp_full,
            RAMPS,
            0.0,
            40.0,
            0.5,
            "...and at which they are full (a smoothstep between)"
        ),
        field!(
            ramp_shift_down,
            RAMPS,
            0.0,
            1.0,
            0.05,
            "going down, the ramp's stance shift at this share of ramp_shift: uphill is behind, where the stance already sits, and moved the whole way the trailing leg swung up toward level behind the hip at its reach, its foot tipped with it (1: the whole shift, as going up)"
        ),
        field!(
            ramp_lift_down,
            RAMPS,
            0.0,
            2.0,
            0.05,
            "going down a ramp, a swinging foot's lowest tip held this share of how far the ramp rises under its sole's heel over under its middle clear of the ground (by the swing's lift), raised where its leg reaches it without clamping (0: swung as on the level, its heel riding the slope behind it)"
        ),
        field!(
            ramp_tilt_down,
            RAMPS,
            0.0,
            1.0,
            0.05,
            "going down a ramp, the share of swing_tilt a swinging foot gives up, so it swings nearer laid to the ground (0: the seed's tip, as before)"
        ),
    ]
}
