# The Mech IK lab

A local page for tuning Enhanced's planted walk (design plan), as
Phaethon's Mechlab was for Phaethon's. **The walk on the page is the game's
own**: `mercs_assets::gait` compiled to WebAssembly. three.js only draws what
the module returns, so what is tuned here is what flies.

## Build, serve, open

From the repository root (Git Bash):

```sh
bash tools/ik-lab/build.sh          # the module -> tools/ik-lab/pkg/ik_lab.wasm
node tools/ik-lab/serve.mjs         # http://127.0.0.1:8737/
```

Then open <http://127.0.0.1:8737/>. The page needs the network once for
three.js and lil-gui (pinned on cdn.jsdelivr.net, `three@0.170.0`,
`lil-gui@0.20.0`).

- `build.sh` builds `tools/ik-lab/wasm` (a crate **outside** the Cargo
  workspace, with its own `Cargo.lock`) for `wasm32-unknown-unknown` into
  `CARGO_TARGET_DIR`, default `D:/ik-lab-target`. No bindings generator:
  the module has a small C ABI (`lab-api.js` wraps it). Rebuild after any
  change to `mercs-assets`.
- `serve.mjs` binds to 127.0.0.1 only. `/archive/MW2.PRJ` is read from
  `ref_env/installed-tree/.../MW2.PRJ` (or `MERCS_PRJ`), never copied;
  `/remake/` is `assets/remake/` (or `MERCS_REMAKE`). `--port` picks
  another port.
- Settings and the tuning persist in the browser's localStorage; a query
  string sets any of them for one load (`?chassis=strmcrow&ground=hill`).

## The check

```sh
node tools/ik-lab/check.mjs           # Catapult, Commando, Timber Wolf, Stormcrow
node tools/ik-lab/check.mjs --all     # every walking chassis (63)
node tools/ik-lab/check.mjs --remade  # and the five remade packages, walked
```

It drives each chassis through `corpus_planted_walk.rs`'s `drive` (walk,
run and reverse on flat, walk on the ramp, walk and run on the hill, each
for 8 s then stopped for 3) through the same calls the page makes, and
prints the native test's columns. Compare with:

```sh
MERCS_PRJ="<absolute path to MW2.PRJ>" CARGO_TARGET_DIR=D:/ik-lab-target-native \
  cargo test --release -p mercs-assets --test integration \
  corpus_planted_walk::every_chassis_walks_planted -- --ignored --nocapture
```

## The stress test

```sh
node tools/ik-lab/stress.mjs                   # Catapult, Timber Wolf, Commando (remade)
node tools/ik-lab/stress.mjs timbrwlf --seeds 12 --tuning '{"ease_tempo":0.15}'
node tools/ik-lab/stress.mjs --turn 90         # with A or D held through every schedule
node tools/ik-lab/stress.mjs --turn 90 --lag 0.5   # and driven as the simulation drives
```

Seeded schedules of throttle settings held 0.1 to 2 s, forward and reverse
with sudden flips, through the lab's throttle ramp (0.6 a second) and a
near-instant one (4), 30 s each, on the remade packages. It flags every
frame where a foot snaps rather than being solved (a planted foot that
moves, a kick of the sole on landing, lift-off, in the stance or the swing,
a heading that jumps, a planted sole buried or hanging), against the walk's
own range at steady speeds, and prints the worst of each with its seed, time
and throttle so the frames round it can be read. `--turn` holds a turn
through every schedule; the limits stay the straight walk's, so two
tunings are counted against the same range.

## The simulation's drive and the jets

```sh
node tools/ik-lab/jets.mjs                      # Catapult, Timber Wolf, Commando on flat and hill
node tools/ik-lab/jets.mjs commando --grounds flat,bumps,steps --remade
node tools/ik-lab/jets.mjs catapult --grounds flat --frames   # every frame of the skates
node tools/ik-lab/jets.mjs catapult --grounds flat --trace "jump from a run,hop"   # every frame of those
node tools/ik-lab/jets.mjs catapult --tuning '{"leap":0}'      # the walk before the leap
```

*Drive* (Drive) chooses the lab's own drive (the default: the throttle
ramp, top speed and speed ramp below) or **the simulation's**: a real
`MechState` built from the chassis's stock configuration
(`wasm/src/drive.rs`, `lab_set_drive`), stepped on the mission's 181
ticks a second over the lab's ground, read from the throttle, the turn
stick (+1 turns 90 degrees a second, about 32 while the jets fire) and the
jets (`lab_controls`). Under it: *jets held* (off, up, forward, back,
left, right), *jump* (jets up for *jump: seconds*), *gravity* (the map's
multiplier, which scales the top speed as well as the fall) and *jump
rating* (0: the chassis's own; 42 of the 62 have none, and the lab gives
them their movement, the archive's median thrust, 4 g). There is no stop
at the ledge: the Mech walks off and falls as the simulation drops it
under Enhanced's rule (a slow walk-off pushed out until its collision
radius clears the wall by its landing, `mercs_sim::walkoff_push`, `RULE`
93; `drive::tests::ledge_push` prints where each chassis lands), and
off its ground the walk draws it in the air (the leap, below); with
`leap` 0, more than 60 units over the ground (the client's
`AIRBORNE_UNITS`) its walk is let go and it is drawn on the recovered cycle
at its height, the walk started afresh on landing, as in flight before the
leap. The walk is fed as the
client feeds it: the speed along and across the heading and the turn from
where the origin went, the command (`commanded_speed`), the run share from
the simulation's throttle ramp. The readouts add the drive (supported, the
feet over the ground, the climb, the speed against the command, the walk's
state) and the jets (held, firing, the fuel); the chart adds the feet over
the ground (magenta). `jets.mjs` runs a walk, a skate (forward from a run,
from standing, in a turn, sideways), a jump (walking, from a run, a hop of
a quarter second's jets from standing, a jump that glides on the jets
forward) and a walk and a run off the ledge under it, per chassis and
ground, and prints per segment the plants, the frames out of reach, the
sole gaps, the pelvis, a planted foot's slide in the world and against the
body, the sharpest kick, and the walk's state (walking, skating, airborne,
let go); and for a segment off the ground a second line: the frames in the
air, the pelvis's sharpest jolt (its second difference in the world) and
its sharpest move against the origin in a frame, the sole's sharpest kick
counted through the let-go too, the lowest a foot in the air came over
the ground, and the body's pitch and roll as drawn from the air on (its
least and most pitch, nose down positive, and when; `Gait::tip`).
`--trace a,b` prints every frame of the scenarios named (the soles, the
pelvis, the drive, the body's tip), `--tuning '{...}'` changes tuning
fields for the run.

What the simulation does, measured (`drive::tests::jets_census`, ignored,
`MERCS_PRJ=... cargo test --release --manifest-path
tools/ik-lab/wasm/Cargo.toml -- --ignored --nocapture jets`): a take-off
leaves the ground in one tick and passes 60 units at 0.21 s; a skate (a
direction held on the ground) stays supported with no vertical speed, the
throttle ignored, to 2.5 times the top speed within 0.7 to 4.7 s; off a
step or a ledge on the jets it glides level while the fuel lasts; released
on the ground the drive slows it within 5% of the command in about 1.7 s.

**The skate** (round four's item 1, `Tuning::skate` and the *jump jets*
folder): the walk is told the jets, the support and the vertical speed
(`GaitInput::jets`, `supported`, `climb`), and while the jets push it along
its ground it holds the walk and drags the feet (the walk's state reads
*skating*). `jets.mjs --tuning '{"skate":0}'` is the walk before it.

**The leap** (round four's item 2, `Tuning::leap` and the `leap_*` sliders
in the *jump jets* folder): while the simulation has the Mech off its
ground (a jump, a walk off the ledge, a glide), the walk draws it in the
air, Phaethon's leap set, held as a skate holds it (the clock stopped,
nothing steps): the launch (a lift-off rising holds each planted foot where
it pushed off, its leg straightening), the tuck (the feet drawn up and
gathered under the hips, the one that would come down next leading, toes
down), the brace (the legs reaching for the ground once it is
`leap_brace` away at the descent's pace) and the landing (each foot set
down as it comes to the ground, a footstep each, then the hips sink by the
impact and the walk or a stop takes over). The walk's state reads
*airborne*; `jets.mjs --tuning '{"leap":0}'` is the let-go at 60 units
before it, byte for byte. The client's diagnostic is
`mech_gait::tests::what_the_walk_is_fed_through_a_leap` (ignored, the
archive): the player's Catapult on `bet1scn1` jumping from a run and
jumping then gliding, each against `leap` 0, with the stage of each frame
(`Gait::leap_stage`), and walks off the first cliff's top or roof's edge
out along 72 rays within 4 km of the start (on `bet1scn1` a relief cliff
3.5 km out, 16 m down in 15 m), against `topple` 0 too, and walks off a
roof's sheer edge 8 to 30 m up (on `bet1scn1` 30 m) at a tenth, a quarter
and half throttle against `topple_carry` 0, measuring the drawn model in
the building; the jumps and the edge against round four's sink and none;
`MERCS_LEAP_SCENARIO=edge` (or `roof`) runs those alone.

**The topple** (round four's item 3, `Tuning::topple` and `topple_time` in
the *jump jets* folder): walked off an edge (off its ground falling, the
jets off), the body tips toward the way it went off as its centre goes
over (a critically damped spring of `topple_time`, to `topple` degrees),
its legs tucked with it, and is righted twice as fast as the legs brace
for the landing, so it lands upright as the simulation lands it (no
simulation change). The legs brace for the ground under the body, not the
tipped body's. A jump, a glide and a fall from a destroyed leg do not
topple. `jets.mjs --tuning '{"topple":0}'` is the level fall before it,
byte for byte; its off-the-ledge rows show the tip (`pitch ... to 18`).

**The carry off a wall** (the owner's look at round four, `topple_carry`
in the *jump jets* folder): the simulation drops a Mech the tick its
centre crosses an edge and keeps its walking speed, so a slow walk off a
sheer face (the ledge, a roof) falls down the face with the body and the
legs behind the centre inside the building. Walked off a sheer face (the
ground 30 out from it more than 150 under the ground left), the drawn
Mech is carried out along the way it went off as far as its geometry
under the ground left reaches behind the face (looked ahead by the
descent over 2.5 `topple_time`, kept 10 clear), eased at half
`topple_time`, and let back over `leap_land` from the touchdown, the feet
set down where they came down (the simulation's landing spot is its own:
a slow walk-off still stands in the wall after it, less deep). No
simulation change; `topple_carry` 0 is the fall before it, byte for byte.

## Ramps and descents

```sh
node tools/ik-lab/ramps.mjs catapult,commando --remade --pull          # stride and cadence against the flat
node tools/ik-lab/descent.mjs catapult --remade --pull --angles 0,-20,20 --throttles 0.5,1
node tools/ik-lab/descent.mjs catapult --remade --pull --angles 20 --seconds 2 --trace 20   # every frame
node tools/ik-lab/descent.mjs catapult --remade --pull --tuning '{"ramp_lift_down":1}'       # a candidate of ADR 0181
```

**The slope pull** (`RULE` 99, ADR 0174) under the simulation's drive:
`lab.slopePull(true)` (`lab_slope_pull`), and `--pull` in `ramps.mjs` and
`descent.mjs`, pull the Mech along the lab's ground past 7.2 degrees as
the game has since round eleven (the face's normal read from the ground
10 units either side); off by default, the drive the checks were set on.

`descent.mjs` walks each case on the lab's plane (a positive angle falls
along the way) and prints, over a steady stretch: the speed, the cadence,
the stride, the duty, the swing's time, how fast a swinging foot goes
against the body, each leg's reach and its angle from the vertical
(forward positive) as it comes down and lifts off, the knee's least and
most, the sole's pitch against the ground (toe up positive) down and at
the lift-off, the pelvis, its sharpest jolt, the body's pitch, the frames
with no foot down, both down and clamped, the bench's slide, buried and
hanging, the least a swinging sole comes over the ground, and **the skim**:
per swing, the longest a swinging sole stays within 3 of the ground (the
mean over the swings, and the most). `--speed` drives the lab's own drive
at a speed instead, `--fps` steps at another frame rate, `--trace <angle>`
prints that angle's every frame.

## The panels

**Readouts** (top left), per foot as the bench measures them: stance or
swing; *clamped* when the leg's target was past its reach or inside its
fold; the slide through the current stance (the sole's middle, in the
world, from where it came down); the gap under the sole now (its least
contact point against the ground: *buried* below, *hangs* above); the most
slide, burying and hanging since the walk started; the stance share over the
last 3 s; the stride (the distance between the foot's last two plants);
and the ghost's gap. Below: the speed, the throttle ramp and the run share
the gait is fed; the cadence (plants a second) and the speed over the
cycles a second, to hold against the stride; the pelvis's height over the
ground; `Gait::step`'s own time in the module.

**Height chart** (bottom left), the last 10 s: the pelvis over the ground
under the centre (white), each sole's gap (blue left, orange right) and the
ghost's pelvis (cyan).

**Overlays**: each foot's foothold (blue left, orange right; full size and
a ring on the ground when locked, small in the swing, red when its leg is
clamped), a trail of each sole and of the ghost's, and the body's path. The
ground is a 400-unit checker so a sliding foot shows against it.

**Mech**: the chassis (every walking chassis the archive has, the rig
census's names), drawn from the archive's geometry: each face its image's
mean colour from the hangar's registry (`rec1scn1`), or its palette entry
for a class 0 or 1 face; *archive colours* off draws the bench's leg
colours. *Remade package* (Catapult, Commando, Timber Wolf, Jenner,
Panther) draws the `.glb` with its albedo, and walks it on its own hinges
and soles, as the client does (`gait::pivoted`, `GaitRig::with_hinges`):
a package with a hinge moved past the fit's cap (the Panther) has its loops
timed on the archive's hinges (`mech_gait::timed_on_archive`) and its knees
on their rest side standing, changed through a straight leg as it moves
(`mech_gait::knee_follows_seed`).

**Drive**: a throttle (negative is reverse) through a throttle ramp at a
rate, to a speed; the run share is the client's `mech_gait::run_share` of
the ramp. The turn in place is the player's (the gait steps it). *Run the
bench's program* plays `gait_review.rs`'s program: stand, slow walk, walk,
run, stop, reverse, stop, turn in place, settle. *Stop* ends it.

**Time**: pause, a single step of 1/60 s, slow motion. The walk always
steps at 1/60 s, the corpus's frame.

**Ground**: flat, the bench's ramp, steps and hill (the corpus's functions,
along world z), bumps with an amplitude and a wavelength, and a slope: a
plane falling along world z at a set angle (negative rises), which the
Mech walks down at its starting heading; and a ledge: a roof at 0 and a
street a set drop below it past an edge along world z at a set x, so a
Mech walking along x = 0 stands on the roof with a foot over the drop (a
building's edge). The lab has no fall: where the simulation would drop a
Mech whose centre crossed a drop deeper than a leg (`mercs_sim::walk_off`),
its drive stops the body at the edge. The mesh is sampled every 20 units
from the same function the gait reads.

**Recovered ghost**: today's recovered cycle (`ActorAnimation` advanced on
the mission's 181 ticks a second at the same throttle ramp), stood with the
client's contact lift, translucent, beside the planted Mech or over it.

**Tuning**: `Tuning`'s fields in folders by behaviour (cadence and stride;
body: bob, lean, height; feet: stance, swing, plant; turning, slopes,
stops). Hover a slider for what it does, its game default and its lever.
The defaults are the game's (`mercs_assets::gait::walk::Tuning::default`).
Every field has a lever the client reads, `MERCS_MECH_GAIT_` and its name
in capitals (`MERCS_MECH_GAIT_EASE_RUN`; `mech_gait::TUNING_LEVERS`), so a
value tuned here flies before it is committed:

| folder | field | default | what it shapes |
| --- | --- | --- | --- |
| cadence and stride | `stride` | 1.0 | the stride over the seed's |
| | `run_stride` | 1.5 | the stride at a full run, times the walk's |
| | `stretch` | 0.5 (was 0) | above the run the lab was tuned at (1.6 times the walk tempo's speed), the stride grows by the speed's ratio to it to this power and the cadence takes the rest |
| | `stretch_duty` | 1 (was 0) | how much of a stretched stride's longer sweep past the hip a shorter stance gives back (the run spends longer off the ground) |
| | `run_carry` | 1 (was 0) | at a run, how far a swing starts from its lift-off carried with the body, so the foot swings forward under the hips |
| | `ease_run` | 0.35 s | how fast the walk-run mix follows the selector |
| | `ease_tempo` | 0 s | how fast the clock's tempo follows the speed (0: at once) |
| | `ease_direction` | 0.25 s | how fast forward and reverse turn over |
| body | `bob` | 0.8 | the share of the original's hip bob kept |
| | `lean` | 0.35 | the share of the slope the body leans by, going up |
| | `lean_down` | 0 | the share it leans by going down (below `lean`: nearer level; negative: back) |
| | `descent_crouch` | 0 | going down, the body's crouch, a share of the leg at 45 degrees |
| | `ease_height` | 0.12 s | how fast the body's height follows |
| | `ease_lean` | 0.3 s | how fast the lean follows |
| | `toward_higher` | 0.35 | the pelvis over the lower foot, this share toward the higher |
| | `height_reach` | 0.6 | the most the body drops or rises, a share of the leg |
| | `hip_yaw` | 8 deg | the hips' yaw on the step, the swing hip leading, once a stride |
| | `hip_roll` | 3 deg | the hips' roll on the step, the body dipping over the stance leg |
| | `step_pitch` | 1.5 deg | the body's pitch with the bob, nose down at its low, twice a stride |
| | `stabilize` | 0.8 | the share of the step's yaw and roll the torso takes back |
| | `run_bob` | 0.7 (was 0.3) | the share of `bob` kept at a full run |
| | `run_lean` | 9 deg | the forward lean at a full run |
| | `run_rise`, `run_compress` | 0.14, 0.04 | the run's arc: the rise in the flight, the drop at mid-stance, shares of the leg |
| feet | `duty_floor` | 0.78 | the least stance share at a creep |
| | `lift` | 0.45 | the share of the original's swing lift kept |
| | `lift_floor` | 0.05 | the least swing lift, a share of the leg |
| | `run_duty` | 0.3 | the most stance share at a full run (below 0.5, a flight) |
| | `run_lift`, `run_lift_hold` | 1.4, 0.85 | the swing's lift at a full run, times the walk's; how far it holds a plateau |
| | `swing_tilt` | 1 | the share of the seed's tip of the foot kept through the swing, never below the ground |
| | `foot_hold` | 1 | how much of its landing heading a foot keeps through the stance |
| | `named_lay` | 1 (was 0) | a remade Mech's planted foot laid to the ground under it as an archive foot is (pitched along the heading it holds, rolled to the ground's normal), a share of the roll |
| | `named_tips` | 1 (was 0) | above 0, a remade Mech's swinging foot keeps every point that stands lowest as it tips and rolls over the ground, not only each foot part's front and back points |
| | `level_shift` | 1 (was 0) | a laid foot's leg reaches back by its sole's move as a swung-out leg's foot is levelled sideways about its ankle, a share (at 0 the Catapult's soles stood 6 under flat ground in a turn, 9 across 30 degrees) |
| | `reach_drop` | 0.25 (was 0) | through a turn (faded in from 20 to 40 degrees a second), the most a planted foot's reach lowers the body below its height, a share of the leg: past it the foot steps (at 0 the remade IS Jenner's body dropped 295 turning right from standing); walking straight the body goes as low as the reach needs |
| | `sole_across` | 1 (was 0) | how far a laid sole's height reads the ground across it too (under its footprint's corners, the slope and roll taken out), a share: a hollow across a foot stands it on its sides |
| | `symmetry` | 1 | how far the two legs are evened (the original's loops are lopsided) |
| | `creep_lift` | 0.4 | the share of the swing lift kept at a creep |
| | `lead` | 0.5 | the moving neutral's lead, a share of a stride's stance |
| turning, slopes, stops | `turn_radius` | 0.5 | a turn in place's radius, a share of the walk's stride |
| | `descent_shift` | 0.5 | going down, the stride shortened: over `1 + this` at 45 degrees |
| | `descent_lift` | 0.6 | going down, the swing's lift taken off behind the body, at 45 degrees |
| | `abduct_limit` | 0.6 rad | the most a leg swings out sideways at its hip for a foothold off its plane |
| | `hip_yaw_limit` | 0 rad (was 0.9) | the most a hip turns its leg about the vertical |
| | `turn_carry` | 1 (was 0) | how far a swing is carried round with the body's turn: it swings from a place straight behind the body, as in a straight run |
| | `turn_lead` | 1 (was 0) | how far each foot's lead follows its own speed round a turn (the outer foot lands further ahead) |
| | `turn_stride` | 0 | a turn's shorter, quicker steps: the stride over `1 + this` times the heading turned in a stride |
| | `turn_hips` | 0 s | the hips and legs turned into a turn, seconds of the turn rate, the torso held |
| | `turn_bank` | 0 | the body's bank into a turn, a share of `atan(speed * turn rate / gravity)` |
| | `drift_step` | 1 (was 0) | how far the steps follow the body's motion across its heading (`GaitInput::drift`): footholds, swings and cadence by the way it really goes |
| | `drift_hips` | 1 (was 0) | the share of the angle between the heading and the way the body goes that the hips and legs turn toward it, the torso held |
| | `slope_step` | 1.5 | the stride over `1 + this * tan(slope)` |
| | `slope_reach` | 0.5 | where the body reads the slope, a share of the leg |
| | `ledge_step` | 0.3 (was 0) | the deepest a foothold's ground may lie below the body's, a share of the leg: deeper is a ledge, and the foothold is drawn in toward the body to its edge |
| | `ease_motion` | 0.3 s | how fast the seed's swing fades in and out |
| | `settle_tempo`, `settle_hz` | 3.0, 1.0 | settling home's tempo: the walk tempo times this, at least this |
| | `home_tolerance` | 0.05 | a foot this share of a stride from home is home |
| | `rush_strides`, `rush_seconds` | 1.0, 0.25 s | a foot this far from where it belongs steps home this fast |
| bumps and shoves | `shove_hold` | 0.5 (was 0) | seconds a shove (a collision's velocity change, faster than any drive) holds the walk as if the body had stopped: a swinging foot set down at once, the feet stepped home under the body, a turn stepped; held on while it pushes; the clock set to the feet when it ends |
| | `shove_pitch` | 3 (was 0) | the recoil, degrees of pitch (and roll, across) away from the hit per 1,000 u/s of shove, a critically damped spring each shove kicks |
| | `shove_dip` | 0.03 (was 0) | the recoil's dip, a share of the leg per 1,000 u/s |
| | `brace_lean` | 6 (was 0) | degrees the body leans into what it pushes against (the throttle asking for a speed the body goes under a quarter of; not while turning) |
| jump jets | `skate` | 0.3 s (was 0) | the skate (the jets with a direction held pushing a grounded Mech along, the drive off): the walk held as a shove holds it, its clock stopped, each planted foot dragged with the body and slid home under the hips over this time constant, never lifted, its height and tilt read from the ground under it; a swinging foot set down from the height it swung at; held after the jets until the body slows to 1.05 times the throttle's speed (or the creep); a rise (over 50 u/s) is a take-off, not a skate |
| | `skate_crouch` | 0.06 (was 0) | through a skate, the body crouched by this share of the leg |
| | `skate_lean` | 6 (was 0) | through a skate, degrees the body leans back against the way it is pushed (across too, the legs' planes kept upright) |
| | `skate_spread` | 0.25 (was 0) | through a skate, each foot set out by this share of its hip's distance from the body's middle |
| | `skate_reach` | 0.9 (was 0) | out of a skate, until each foot has stepped in its turn, how far from its hip a planted foot is let stand, a share of the leg: left further behind, it slides after the body along the ground (no faster than the body goes) and lifts at its stance's end (at 0 the remade IS Jenner's body dropped 340 as its run came back, the foot left planted under it reaching back) |
| | `leap` | 0.12 s (was 0) | the leap (off its ground: a jump, a walk off a ledge, a glide): the walk drawn in the air, the feet going into each pose over this time constant; 0 lets the walk go more than 60 units over the ground to the recovered cycle, as before |
| | `leap_launch` | 0.22 s | a lift-off rising holds each planted foot where it pushed off this long, its leg straightening (none for a fall) |
| | `leap_tuck` | 0.12 | in the air, the feet drawn up toward the hips by this share of the leg (the leading foot half of it) |
| | `leap_lead` | 0.1 | the foot that would come down next led forward and the other held back by this share of the leg |
| | `leap_brace` | 0.7 s | the legs reach for the ground once it is this far away at the descent's pace (under the standard gravity, or the jets' pace) |
| | `leap_reach` | 100 | how far below where they stand the braced feet reach, units (the simulation catches a jump within 100 over its ground) |
| | `leap_sink` | 0.2 (was 0.1) | on landing the hips sink by this share of the leg at 2,000 u/s down ... |
| | `leap_sink_power` | 1.5 (was 1) | ... by the descent's speed over that to this power, no slower than 600 u/s (in the lab the hop at 581 u/s sinks 0.033 of the leg, the end of a glide at 1,022 0.073, a jump from a run at 1,263 0.100, the fall from 1,000 at 1,318 0.107, a 1 s burn's jump at 2,178 0.227); 1 is in step with the speed, 2 by the energy the legs take up ... |
| | `leap_sink_most` | 0.3 (was `leap_sink`) | ... and by this share of the leg at the most; `leap_sink` 0.1, `leap_sink_power` 1 and `leap_sink_most` 0.1 are round four's sink to the bit |
| | `leap_land` | 0.45 s | ... over this time, down quickly and back slowly |
| | `leap_toe` | 20 | degrees each toe points down in the air, levelled as the legs brace |
| | `topple` | 20 (was 0) | walked off an edge (falling, the jets off), the body tips toward the drop by this many degrees at the most as its centre goes over, its legs with it, righted as the legs brace; 0 holds it level in the air, as before |
| | `topple_time` | 0.2 s | the topple tips over this time constant (a critically damped spring) and is righted at half of it; 0 is no topple |
| | `topple_carry` | 1 (new) | walked off a sheer face, the drawn Mech is carried out from it by this share of the clearance its geometry under the ground it left needs, let back over `leap_land` from the touchdown; 0 draws it where the simulation has it, as before |
| ramps (ADR 0168) | `ramp_stride` | 1 (new) | on a ramp, the stride given back toward the flat walk's at the same speed, and the cadence with it: the share of the way from the stride `slope_step` and `descent_shift` shorten to flat's; 0 is the short, quick steps of before |
| | `ramp_shift` | 1 (new) | on a ramp, the stance moved uphill, a share of the way to the point on the slope nearest the hips (their height over the ankles times the slope's sine and cosine), where the leg reaches as far ahead as behind |
| | `ramp_level` | 1 (new) | on a ramp, walking, the share of the slope's own plane taken out of each foot's ground before the body stands over its feet: it stands as high over the ground under it as on the level (0: over its feet, lower going down and higher going up) |
| | `ramp_crouch` | 0.06 (new) | on a ramp, walking, the body lowered by this share of the leg, up or down |
| | `ramp_from`, `ramp_full` | 4, 14 deg (new) | the slope at which the ramp's stride, shift, level and crouch begin and are full (a smoothstep between); where the ground bends from a straight ramp (a crest, a trough, a staircase, a ledge) by 0.12 of the leg, they are let go |
| | `ramp_shift_down` | 0.5 (new) | going down, `ramp_shift` at this share: uphill is behind, where the stance already sits, and moved the whole way the trailing leg swung up toward level behind the hip at its reach, its foot tipped with it (the remade Commando at half throttle, 22 degrees down: 75 degrees from the vertical against 46 on the level, 12% of its frames clamped; at 0.5, 67 degrees and none); 1 is the whole shift, as going up |

**Export**: copies the tuning as a Rust `Tuning { .. }` literal, and the
changed fields as their levers and as `Fly-City.ps1 -Levers @{ .. }`;
*reset* returns to the game's defaults.

## The remote

The agent tuning with the owner drives the open page from the shell, so a
change is seen as it is made:

```sh
node tools/ik-lab/remote.mjs bob=0.5 stride=0.8          # tuning fields
node tools/ik-lab/remote.mjs chassis=commando ground=hill throttle=0.5
node tools/ik-lab/remote.mjs bench                       # reset, bench, stop, defaults, step, reload
node tools/ik-lab/remote.mjs state                       # the readouts, as the page shows them
node tools/ik-lab/remote.mjs snap still.png              # a still of the 3D view
```

`name=value` sets a `Tuning` field where it names one and a page setting
otherwise; several go in one command. The page listens on
`/control/events` (server-sent events) and shows each change in its status
line a moment; it posts its readouts to `/control/state` four times a
second. A request with another origin's `Origin` is refused, and the
bodies' types need a preflight the server never answers. `?noremote` opens
a page that does not listen.

## What is the lab's, not the game's

- The drive: the top speed is the game's, each chassis's stock top speed
  (its standard configuration's movement times 300: the Catapult's 1,200,
  the Timber Wolf's 1,500, the Commando's 1,800; the slider keeps its share
  of it across chassis; the corpus's run, 1.6 times the walk tempo's speed,
  where the archive names no configuration). It was that run until
  2026-11-01, which tested the Commando at 568 and hid its in-game 1,800.
  The throttle ramp's rate and the reverse share are the lab's stand-ins
  for the simulation's drive.
- **Obstacle ahead** (Drive): a wall or another Mech placed the set distance
  ahead when chosen and at each restart, met as the simulation meets them
  (`lab_obstacle`): a wall clips the Mech its own collision radius short and
  leaves it the incoming direction reflected at a quarter of its speed
  (`classic_world_contact`); a Mech, a column of the chassis's own radius,
  throws it back along the normal at 0.9 of its speed (0.8 and 0.97
  measured, `what_the_walk_is_fed_through_a_collision`). Needs the speed
  ramp, which carries the velocity a collision leaves. A flat face across
  the way: a glancing blow is not modelled. The turn rate at full is the
  simulation's, 90 degrees a second for every Mech at any speed, but the
  lab turns at once where the simulation's yaw ramp takes 0.25 s. *Speed
  ramp* (0.5 s, the simulation's 90.5 ticks; 0 drives along the heading at
  once, as the corpus and `check.mjs` do) makes the velocity follow the
  heading as the simulation's does, so a Mech turning hard goes off the way
  it faces (38 degrees at a full run and a full turn) and the gait is given
  the speed along and across the heading, as the client measures them.
  The gait sees only the speed, the turn
  rate and the run share, as in the client.
- The simulation's drive is the game's own `MechState`, but its Mech is the
  stock configuration with nominal sections and no weapons, its jump
  rating the lab's where the chassis has none, its world a standard one
  (the gravity slider aside, divisor 50,000), and the obstacle meets it
  per frame, not per tick.
- The torso is not twisted (`GaitInput.torso` is empty, as the corpus's).
- A remade package is read by a port of the client's few steps
  (`wasm/src/remade.rs`: the parts placed, the moved hinges, the soles as
  the lowest 15% of each foot part); no maps but the albedo, no livery.
