//! **Shots at a walking Mech, as the shooter's client drew it, against what
//! the server damaged** (ADR 0135, lag compensation; the multiplayer gaps'
//! item 4: "Others are drawn about 100 ms behind the server while his input
//! leads it by half a round trip, so a laser aimed at the edge of a walking
//! Mech misses on the server").
//!
//! The match as `mercs-server --map FRE2 --pilots 4` assembles it (ADR
//! 0129's `hit_sections` test, whose idea this extends to a moving target),
//! stepped as the server steps it, with **the shooter's client modelled
//! from the client's own parts** on a link of a fixed one-way delay, in
//! simulated time: its [`ServerClock`] (the input lead, from the round trip
//! and the snapshots) and its [`Interpolator`] (the others drawn behind the
//! snapshots, 30 a second), each frame (60 a second) stamping the ticks the
//! input clock has reached and, for each, sampling the others at that
//! step's moment, as `net_play` does. The shooter (pilot 0) stands; the
//! target (pilot 1) walks across his line of fire at full throttle, or
//! walks a circle (full throttle, full turn). Each stamped input aims his
//! torso laser at the drawn target's left leg, led by its drawn velocity
//! over the shot's flight, and holds the trigger. Per shot:
//!
//! - **drawn**: the section of the Mech as his client drew it that his own
//!   drawn shot entered first (each step's move of the shot, the server's
//!   own, against the target as drawn for that step: its measured volume
//!   at the drawn place and heading, then the hit resolver at that pose);
//! - **server**: the section the server took armour or structure from, or
//!   a miss (the shot struck something else, the ground, or expired).
//!
//! Each case runs twice: with the server's rewind off (every shot meets the
//! present, the behaviour before ADR 0135) and on (the shooter's view lag
//! as his input would say it, within the 200 ms cap). One-way delays 0, 25,
//! 50 and 100 ms: round trips of 0, 50, 100 and 200 ms.
//!
//! Archive tests: `MERCS_PRJ` names the archive, the MercNet maps beside it.
//!
//! ```text
//! cargo test --release -p mercs-server --test lag_hits -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use mercs_campaign::ruleset::Ruleset;
use mercs_net::clock::{ClockConfig, ServerClock, TICK};
use mercs_net::delta::View;
use mercs_net::interp::{Interpolator, Pose};
use mercs_net::msg::{InputPacket, Tick};
use mercs_server::rewind::{DEFAULT_REWIND_CAP, ShotHistory};
use mercs_server::world_view::WorldView;
use mercs_session::Session;
use mercs_sim::mech::{MechInput, MechState, SECTION_COUNT};
use mercs_sim::mission_runtime::{HitPose, MissionRuntime, TorsoTwist};
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles;

const MAP: &str = "FRE2";
const MECH: &str = "cat00std";
const SEATS: usize = 4;
const NAMES: [&str; SECTION_COUNT] = ["HD", "LT", "CT", "RT", "LA", "RA", "LL", "RL"];
/// The left leg, aimed at.
const LEG: usize = 6;

/// **A section as the shot's line decides it**: the three torsos are one,
/// because a line that meets the body (the hips and head parts every
/// chassis tags to the centre torso) takes its torso by a roll salted with
/// the server's tick (`resolve_impact`'s cluster), the same roll in single
/// player; the drawn answer here rolls with no salt.
fn group(section: usize) -> usize {
    match section {
        1..=3 => 2,
        other => other,
    }
}
/// Snapshots: one every six ticks (30 a second, the host's default).
const SNAPSHOT_EVERY: Tick = 6;
/// The client's frame.
const FRAME: f64 = 1.0 / 60.0;
/// The measured run of each case, ticks (40 s), after the settling.
const RUN: Tick = 7_280;
/// Ticks for the clocks to settle and the Mechs to start up.
const SETTLE: Tick = 1_820;
/// A pass across the line of fire, ticks (3 s at full throttle, about 45
/// m): the crossing target walks on, and the shooter is stood square to
/// the middle of its next pass at the end of each (he stands; the target's
/// own motion, which the client draws, is never broken).
const PASS: Tick = 546;
/// How far the shooter stands off the target's path, units.
const STAND_OFF: f32 = 4_000.0;

fn archive() -> (String, Vec<u8>) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive");
    (path, bytes)
}

fn assembled(path: &str, bytes: &[u8]) -> Session {
    let (map, _) = mercs_server::find_map(std::path::Path::new(path), MAP).expect("the map");
    let settings = mercs_server::match_settings(bytes, &map.scene(), MECH, Ruleset::ENHANCED)
        .expect("the configuration");
    let seats = mercs_server::map_seats(bytes, &map, SEATS, &[MECH.to_owned()]).expect("the seats");
    mercs_session::net_game::assemble_match(bytes, &settings, &map, &seats, &[])
        .expect("the match assembles")
        .session
}

fn total(m: &MechState, s: usize) -> f32 {
    m.sections[s].front_armor + m.sections[s].rear_armor + m.sections[s].internal
}

fn whole(m: &mut MechState) {
    m.sections = m.undamaged;
    m.destroyed_marks = [false; SECTION_COUNT];
    m.heat.current = 0.0;
}

fn id_of(runtime: &MissionRuntime, p: usize) -> u32 {
    runtime.shot_source(p)
}

fn index_of(runtime: &MissionRuntime, p: usize) -> usize {
    runtime.pilots[p].actor_index.expect("a placed pilot")
}

/// Pilot `p` put at `at`, facing `heading`, standing.
fn place(runtime: &mut MissionRuntime, p: usize, at: Vector3, heading: f32) {
    {
        let m = &mut runtime.pilots[p].mech;
        m.position = at;
        m.integrated_position = at;
        m.heading_degrees = heading;
        runtime.pilots[p].previous_position = at;
    }
    let index = index_of(runtime, p);
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = at.x;
        placement.y = at.y;
        placement.z = at.z;
        placement.heading_degrees = heading;
    }
    if let Some(handle) = runtime.actor_handles[index] {
        runtime.world.set_position(handle, at);
    }
}

/// How the target moves.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Motion {
    /// Across the line of fire at full throttle, straight on, the shooter
    /// moved up beside it every [`PASS`].
    Crossing,
    /// A circle at full throttle and full turn.
    Circling,
}

/// The target's drawn pose as the resolver places its part boxes: the
/// drawn place and heading, its torso at the drawn angles about the
/// chassis's own pivot, upright (the wire carries no body pitch).
fn drawn_pose(runtime: &MissionRuntime, index: usize, id: u32, pose: &Pose) -> Option<HitPose> {
    let volume = runtime.actor_volumes.get(index).copied().flatten()?;
    let position = Vector3 {
        x: pose.position[0] as f32,
        y: pose.position[1] as f32,
        z: pose.position[2] as f32,
    };
    let heading = pose.heading.to_degrees();
    Some(HitPose {
        actor: id,
        target: volume.in_world(id, position, heading, 0.0),
        position,
        heading_degrees: heading,
        facing_heading_degrees: heading + pose.torso_yaw.to_degrees(),
        pitch_degrees: 0.0,
        twist: TorsoTwist {
            pivot: runtime.torso_pivots.get(index).copied().flatten(),
            pan_degrees: pose.torso_yaw.to_degrees(),
            tilt_degrees: pose.torso_pitch.to_degrees(),
            tilt_pivot: None,
        },
    })
}

/// `moment` of `net_play`: the instant the input clock reaches `tick`.
fn moment(now: Instant, input_tick: f64, tick: f64) -> Instant {
    let seconds = (tick - input_tick) * TICK.as_secs_f64();
    if seconds >= 0.0 {
        now + Duration::from_secs_f64(seconds)
    } else {
        now.checked_sub(Duration::from_secs_f64(-seconds))
            .unwrap_or(now)
    }
}

/// What the shooter's client did for one stamped tick.
#[derive(Debug, Clone, Copy)]
struct Stamped {
    input: MechInput,
    /// The packet's view lag ([`InputPacket::view_lag_of`]).
    view_lag: u16,
    /// The render tick, exactly.
    render: f64,
    /// The target as drawn for this tick's step, if drawn.
    target: Option<Pose>,
    /// When the input reaches the server, seconds.
    arrives: f64,
}

/// The shooter's client, modelled.
struct Model {
    one_way: f64,
    base: Instant,
    clock: ServerClock,
    interp: Interpolator,
    /// Snapshots on the way: arrival, tick, view.
    down: VecDeque<(f64, Tick, View)>,
    stamped: BTreeMap<Tick, Stamped>,
    last_stamped: Option<Tick>,
    next_frame: f64,
    next_rtt: f64,
    /// The drawn target at the last stamp, for its velocity.
    last_drawn: Option<(Tick, [f64; 3])>,
}

impl Model {
    fn new(one_way: f64) -> Self {
        Self {
            one_way,
            base: Instant::now(),
            clock: ServerClock::new(ClockConfig::default()),
            interp: Interpolator::default(),
            down: VecDeque::new(),
            stamped: BTreeMap::new(),
            last_stamped: None,
            next_frame: 0.0,
            next_rtt: 0.0,
            last_drawn: None,
        }
    }

    fn at(&self, seconds: f64) -> Instant {
        self.base + Duration::from_secs_f64(seconds)
    }

    /// Every frame up to `until` seconds: snapshots taken in, ticks
    /// stamped, each with its aim from what is drawn.
    fn frames(
        &mut self,
        until: f64,
        aim: &mut impl FnMut(Option<&Pose>, Option<[f64; 3]>) -> MechInput,
        target_id: u32,
    ) {
        while self.next_frame <= until {
            let f = self.next_frame;
            self.next_frame += FRAME;
            let now = self.at(f);
            while self
                .down
                .front()
                .is_some_and(|(arrives, _, _)| *arrives <= f)
            {
                let (_, tick, view) = self.down.pop_front().expect("a snapshot");
                self.clock.observe_snapshot(now, tick, 0);
                self.interp.push(now, tick, 0, &view);
            }
            if f >= self.next_rtt {
                let rtt = (2.0 * self.one_way).max(0.0005);
                self.clock.observe_rtt(now, Duration::from_secs_f64(rtt));
                self.next_rtt = f + 0.1;
            }
            if !self.clock.is_synced() {
                continue;
            }
            let target = self.clock.input_tick_floor(now);
            let input_tick = self.clock.input_tick(now);
            let from = self.last_stamped.map_or(target, |l| l + 1);
            for t in from..=target {
                let at = moment(now, input_tick, f64::from(t) + 1.0);
                let drawn = self.interp.sample(at);
                let render = self.interp.render_tick(at).unwrap_or(0.0);
                let pose = drawn.iter().find(|d| d.id == target_id).map(|d| d.pose);
                // The drawn velocity, units a tick, from the last stamp.
                let velocity = match (pose, self.last_drawn) {
                    (Some(p), Some((last, was))) if t > last => {
                        let dt = f64::from(t - last);
                        Some([
                            (p.position[0] - was[0]) / dt,
                            (p.position[1] - was[1]) / dt,
                            (p.position[2] - was[2]) / dt,
                        ])
                    }
                    _ => None,
                };
                if let Some(p) = pose {
                    self.last_drawn = Some((t, p.position));
                }
                let input = aim(pose.as_ref(), velocity);
                self.stamped.insert(
                    t,
                    Stamped {
                        input,
                        view_lag: InputPacket::view_lag_of(t, render),
                        render,
                        target: pose,
                        arrives: f + self.one_way,
                    },
                );
            }
            if target >= from {
                self.last_stamped = Some(target);
            }
        }
    }
}

/// One shot as measured.
#[derive(Debug, Clone, Copy, Default)]
struct Shot {
    /// The section his drawn shot entered first, once it has.
    drawn: Option<usize>,
    /// The section the server damaged; `None` a miss.
    server: Option<usize>,
    /// The server met it on the target as he saw it.
    rewound: bool,
}

/// A shot of his in flight.
#[derive(Debug, Clone, Copy)]
struct Flying {
    last: Vector3,
    velocity: Vector3,
    drawn: Option<usize>,
    counted: bool,
}

/// What the shots of one run came to.
#[derive(Debug, Default)]
struct Tally {
    shots: Vec<Shot>,
    view_lags: Vec<f64>,
    late_inputs: u64,
    /// Shots his weapon fired while measuring.
    fired: u64,
}

impl Tally {
    fn line(&self) -> String {
        let n = |f: &dyn Fn(&Shot) -> bool| self.shots.iter().filter(|s| f(s)).count();
        let drawn_hit = n(&|s| s.drawn.is_some());
        let as_drawn = n(&|s| s.drawn.is_some() && s.server.map(group) == s.drawn.map(group));
        let other = n(&|s| {
            s.drawn.is_some() && s.server.is_some() && s.server.map(group) != s.drawn.map(group)
        });
        let missed = n(&|s| s.drawn.is_some() && s.server.is_none());
        let phantom = n(&|s| s.drawn.is_none() && s.server.is_some());
        let drawn_leg = n(&|s| s.drawn == Some(LEG));
        let rewound = n(&|s| s.rewound);
        let mut by_drawn = [[0u32; SECTION_COUNT + 1]; SECTION_COUNT];
        for s in &self.shots {
            if let Some(d) = s.drawn {
                by_drawn[d][s.server.unwrap_or(SECTION_COUNT)] += 1;
            }
        }
        let detail: Vec<String> = (0..SECTION_COUNT)
            .filter(|&d| by_drawn[d].iter().any(|&c| c > 0))
            .map(|d| {
                let to: Vec<String> = (0..=SECTION_COUNT)
                    .filter(|&s| by_drawn[d][s] > 0)
                    .map(|s| {
                        format!(
                            "{} {}",
                            if s == SECTION_COUNT { "miss" } else { NAMES[s] },
                            by_drawn[d][s]
                        )
                    })
                    .collect();
                format!("{} -> {}", NAMES[d], to.join(" "))
            })
            .collect();
        let lag = self.mean_lag();
        format!(
            "{} shots ({} fired), {drawn_hit} struck the drawn Mech ({drawn_leg} its left leg): as drawn {as_drawn} (the torsos as one), another section {other}, missed {missed}; struck where it missed as drawn {phantom}; rewound {rewound}; view lag {lag:.1} ticks ({:.0} ms); late inputs {} | drawn -> server: {}",
            self.shots.len(),
            self.fired,
            lag * TICK.as_secs_f64() * 1000.0,
            self.late_inputs,
            detail.join("; ")
        )
    }

    fn mean_lag(&self) -> f64 {
        if self.view_lags.is_empty() {
            return 0.0;
        }
        self.view_lags.iter().sum::<f64>() / self.view_lags.len() as f64
    }

    fn agreement(&self) -> (usize, usize) {
        let hit: Vec<&Shot> = self.shots.iter().filter(|s| s.drawn.is_some()).collect();
        (
            hit.iter()
                .filter(|s| s.server.map(group) == s.drawn.map(group))
                .count(),
            hit.len(),
        )
    }
}

/// **One run**: the target moving as `motion` says, the shooter's client
/// `one_way` seconds from the server each way, the rewind `on` or off.
#[allow(clippy::too_many_lines)]
fn run(path: &str, bytes: &[u8], motion: Motion, one_way: f64, rewind: bool) -> Tally {
    let mut session = assembled(path, bytes);
    let world = WorldView::default();
    let (shooter, target) = (0usize, 1usize);
    let pilots = session.runtime.pilots.len();
    let runtime = &mut session.runtime;
    let target_id = id_of(runtime, target);
    let shooter_id = id_of(runtime, shooter);
    let target_index = index_of(runtime, target);
    // Down on the ground first: the seats stand above it.
    let idle = vec![MechInput::default(); pilots];
    for _ in 0..900 {
        let _ = runtime.step_pilots(&idle);
    }

    // The target's path: from where it stands along its heading; the
    // shooter square to the middle of the pass ahead, on its right.
    let start = runtime.pilots[target].mech.position;
    let heading = runtime.pilots[target].mech.heading_degrees;
    let beside = |from: Vector3| -> (Vector3, f32) {
        let (fx, fz) = heading.to_radians().sin_cos();
        let half = 8.24 * PASS as f32 / 2.0;
        let middle = Vector3 {
            x: from.x + fx * half,
            y: from.y,
            z: from.z + fz * half,
        };
        // Its right: the heading turned a quarter clockwise.
        let (rx, rz) = (heading + 90.0).to_radians().sin_cos();
        let stand = Vector3 {
            x: middle.x + rx * STAND_OFF,
            y: middle.y,
            z: middle.z + rz * STAND_OFF,
        };
        let facing = (middle.x - stand.x).atan2(middle.z - stand.z).to_degrees();
        (stand, facing)
    };
    let (stand, facing) = beside(start);
    place(runtime, shooter, stand, facing);

    // His torso weapon: the most damaging, as `hit_sections` fires.
    let s = runtime.pilots[shooter].mech.clone();
    let (slot, location, kind) = s
        .spec
        .weapons
        .iter()
        .enumerate()
        .filter(|(_, m)| matches!(m.location, Some(1..=3)))
        .max_by(|a, b| {
            a.1.class
                .damage_per_projectile
                .total_cmp(&b.1.class.damage_per_projectile)
        })
        .map(|(slot, m)| (slot, m.location, m.class.weapon_type))
        .expect("a torso weapon");
    let speed = s.spec.weapons[slot].class.projectile_speed;
    let muzzles = runtime.actor_muzzles[index_of(runtime, shooter)];
    let part = runtime.section_throws[target_index][LEG]
        .iter()
        .filter(|t| t.part.is_some() && usize::from(t.section) == LEG)
        .max_by(|a, b| a.radius.total_cmp(&b.radius))
        .copied()
        .expect("a left leg part");
    let label = format!(
        "{motion:?}, one way {:.0} ms, rewind {}",
        one_way * 1000.0,
        if rewind { "on" } else { "off" }
    );
    println!(
        "{label}: weapon slot {slot} ({location:?}, type {kind}, {speed} units a tick, rewound kind {}); target from ({:.0}, {:.0}, {:.0}) heading {heading:.1}; shooter at ({:.0}, {:.0}, {:.0})",
        projectiles::REWOUND_TYPES.contains(&kind),
        start.x,
        start.y,
        start.z,
        stand.x,
        stand.y,
        stand.z,
    );

    let mut model = Model::new(one_way);
    let mut history = ShotHistory::new(
        if rewind {
            DEFAULT_REWIND_CAP
        } else {
            Duration::ZERO
        },
        TICK,
    );
    let mut tally = Tally::default();
    let mut flying: BTreeMap<usize, Flying> = BTreeMap::new();
    let mut last_input = MechInput::default();
    let first = session.runtime.tick.max(0) as Tick;
    let end = first + SETTLE + RUN;

    for tick in first..end {
        let runtime = &mut session.runtime;
        let measuring = tick >= first + SETTLE;
        // The shooter's client, up to the moment this tick is stepped. Its
        // aim reads the server's own Mech for its muzzle (he stands, and
        // his prediction is the server's).
        let me = runtime.pilots[shooter].mech.clone();
        let mut aim = |pose: Option<&Pose>, velocity: Option<[f64; 3]>| -> MechInput {
            let Some(pose) = pose else {
                return MechInput {
                    selected_weapon: Some(slot),
                    ..MechInput::default()
                };
            };
            let drawn = Vector3 {
                x: pose.position[0] as f32,
                y: pose.position[1] as f32,
                z: pose.position[2] as f32,
            };
            let leg = part.place(drawn, pose.heading.to_degrees());
            let muzzle = muzzles
                .and_then(|o| {
                    o.offset(
                        location,
                        me.heading_degrees,
                        me.heading_degrees,
                        me.torso_articulation().pitch,
                    )
                })
                .map_or(
                    Vector3 {
                        x: me.position.x,
                        y: me.position.y + 800.0,
                        z: me.position.z,
                    },
                    |o| Vector3 {
                        x: me.position.x + o.x,
                        y: me.position.y + o.y,
                        z: me.position.z + o.z,
                    },
                );
            // Led by the drawn velocity over the shot's flight.
            let range = ((leg.x - muzzle.x).powi(2) + (leg.z - muzzle.z).powi(2)).sqrt();
            let flight = range / speed;
            let v = velocity.unwrap_or([0.0; 3]);
            let at = Vector3 {
                x: leg.x + v[0] as f32 * flight,
                y: leg.y + v[1] as f32 * flight,
                z: leg.z + v[2] as f32 * flight,
            };
            let to = Vector3 {
                x: at.x - muzzle.x,
                y: at.y - muzzle.y,
                z: at.z - muzzle.z,
            };
            let flat = (to.x * to.x + to.z * to.z).sqrt();
            let pitch = to.y.atan2(flat).to_degrees();
            let mut pan = to.x.atan2(to.z).to_degrees() - me.heading_degrees;
            while pan > 180.0 {
                pan -= 360.0;
            }
            while pan < -180.0 {
                pan += 360.0;
            }
            MechInput {
                torso_pan: pan,
                torso_tilt: pitch * 2.0,
                selected_weapon: Some(slot),
                fire: true,
                ..MechInput::default()
            }
        };
        model.frames(f64::from(tick) * TICK.as_secs_f64(), &mut aim, target_id);

        // The server's step of `tick`: his input if it has come.
        let now = f64::from(tick) * TICK.as_secs_f64();
        let mine = model.stamped.get(&tick).copied();
        let (input, lag) = match mine {
            Some(s) if s.arrives <= now => {
                last_input = s.input;
                (s.input, Some(s.view_lag))
            }
            _ => {
                if measuring {
                    tally.late_inputs += 1;
                }
                (last_input, mine.map(|s| s.view_lag))
            }
        };
        let mut inputs = vec![MechInput::default(); pilots];
        inputs[shooter] = input;
        if measuring {
            inputs[target] = MechInput {
                throttle: 1.0,
                turn: if motion == Motion::Circling { 1.0 } else { 0.0 },
                ..MechInput::default()
            };
        }
        whole(&mut runtime.pilots[target].mech);
        whole(&mut runtime.pilots[shooter].mech);
        let before: Vec<f32> = (0..SECTION_COUNT)
            .map(|s| total(&runtime.pilots[target].mech, s))
            .collect();
        runtime.shot_views = history.views(tick, &[(shooter_id, lag.unwrap_or(0))]);
        let report = runtime.step_pilots(&inputs);
        runtime.shot_views.clear();
        if measuring {
            tally.fired += report.fired;
        }
        let stepped = runtime.tick.max(0) as Tick;
        history.record(stepped, runtime);
        if stepped % SNAPSHOT_EVERY == 0 {
            let picture = world.picture(&session);
            let view: View = picture
                .actors
                .iter()
                .map(|(id, a)| (*id, a.public))
                .collect();
            model.down.push_back((
                f64::from(stepped) * TICK.as_secs_f64() + one_way,
                stepped,
                view,
            ));
        }
        let runtime = &mut session.runtime;

        // What this step did to each of his shots.
        let counting = measuring;
        if counting && let Some(s) = mine {
            tally.view_lags.push(f64::from(tick) - s.render);
        }
        let drawn_now = mine
            .and_then(|s| s.target)
            .and_then(|pose| drawn_pose(runtime, target_index, target_id, &pose));
        let met = |from: Vector3, to: Vector3| -> Option<usize> {
            let pose = drawn_now?;
            let hit = projectiles::segment_hit(from, to, &pose.target, &[])?;
            let length =
                ((to.x - from.x).powi(2) + (to.y - from.y).powi(2) + (to.z - from.z).powi(2))
                    .sqrt()
                    .max(1e-3);
            let along = (hit.distance / length).clamp(0.0, 1.0);
            let entry = Vector3 {
                x: from.x + (to.x - from.x) * along,
                y: from.y + (to.y - from.y) * along,
                z: from.z + (to.z - from.z) * along,
            };
            let direction = Vector3 {
                x: (to.x - from.x) / length,
                y: (to.y - from.y) / length,
                z: (to.z - from.z) / length,
            };
            runtime
                .resolve_at_pose(target_index, &pose, entry, direction, 0)
                .map(|r| r.location as usize)
        };
        let damaged: Vec<usize> = (0..SECTION_COUNT)
            .filter(|&s| total(&runtime.pilots[target].mech, s) < before[s] - 1e-3)
            .collect();
        let impacts: Vec<_> = runtime
            .step_impacts
            .iter()
            .filter(|i| i.source == shooter_id)
            .copied()
            .collect();
        for impact in &impacts {
            let Some(shot) = flying.remove(&impact.entry) else {
                continue;
            };
            let to = Vector3 {
                x: shot.last.x + shot.velocity.x,
                y: shot.last.y + shot.velocity.y,
                z: shot.last.z + shot.velocity.z,
            };
            let drawn = shot.drawn.or_else(|| met(shot.last, to));
            let server = (impact.target == target_id)
                .then(|| damaged.first().copied())
                .flatten();
            if shot.counted {
                tally.shots.push(Shot {
                    drawn,
                    server,
                    rewound: impact.target == target_id && report.rewound_impacts > 0,
                });
            }
        }
        let live: Vec<(usize, projectiles::Projectile)> = runtime
            .projectiles
            .live_entries()
            .filter(|(_, p)| p.source == shooter_id)
            .map(|(slot, p)| (slot, *p))
            .collect();
        // Expired: gone with no impact.
        let gone: Vec<usize> = flying
            .keys()
            .copied()
            .filter(|slot| !live.iter().any(|(s, _)| s == slot))
            .collect();
        for slot in gone {
            let shot = flying.remove(&slot).expect("a shot in flight");
            if shot.counted {
                tally.shots.push(Shot {
                    drawn: shot.drawn,
                    server: None,
                    rewound: false,
                });
            }
        }
        for (slot, p) in live {
            let from = Vector3 {
                x: p.position.x - p.moved.x,
                y: p.position.y - p.moved.y,
                z: p.position.z - p.moved.z,
            };
            let shot = flying.entry(slot).or_insert(Flying {
                last: from,
                velocity: p.velocity,
                drawn: None,
                counted: counting,
            });
            if shot.drawn.is_none() {
                shot.drawn = met(shot.last, p.position);
            }
            shot.last = p.position;
            shot.velocity = p.velocity;
        }

        // The shooter beside the crossing target's next pass.
        if motion == Motion::Crossing && measuring && (tick - first - SETTLE) % PASS == PASS - 1 {
            let (stand, facing) = beside(runtime.pilots[target].mech.position);
            place(runtime, shooter, stand, facing);
        }
    }
    let runtime = &session.runtime;
    let t = &runtime.pilots[target].mech;
    println!(
        "{label}: target ended at ({:.0}, {:.0}, {:.0}) heading {:.1}; {}",
        t.position.x,
        t.position.y,
        t.position.z,
        t.heading_degrees,
        tally.line()
    );
    tally
}

/// The four delays, each way.
const ONE_WAY: [f64; 4] = [0.0, 0.025, 0.05, 0.1];

fn measure(motion: Motion) -> Vec<(f64, Tally, Tally)> {
    let (path, bytes) = archive();
    ONE_WAY
        .iter()
        .map(|&one_way| {
            let off = run(&path, &bytes, motion, one_way, false);
            let on = run(&path, &bytes, motion, one_way, true);
            (one_way, off, on)
        })
        .collect()
}

fn report(motion: Motion, rows: &[(f64, Tally, Tally)]) {
    for (one_way, off, on) in rows {
        let (a, n) = off.agreement();
        let (b, m) = on.agreement();
        println!(
            "{motion:?}: round trip {:.0} ms: the server damaged the drawn section, rewind off {a} of {n}, on {b} of {m}",
            one_way * 2000.0
        );
    }
}

/// **What the rewind holds**: enough shots struck the drawn Mech at every
/// delay; with it on, where his view lag is within the cap, at least 95 in
/// 100 of them damaged the section he drew on their line; and at no delay
/// is it worse than with it off.
fn judge(motion: Motion, rows: &[(f64, Tally, Tally)]) {
    let cap = ShotHistory::new(DEFAULT_REWIND_CAP, TICK).cap();
    for (one_way, off, on) in rows {
        let (a, n) = off.agreement();
        let (b, m) = on.agreement();
        let rtt = one_way * 2000.0;
        assert!(
            n >= 10 && m >= 10,
            "{motion:?} {rtt:.0} ms: {n} and {m} shots struck it"
        );
        assert!(
            b * n >= a * m,
            "{motion:?} {rtt:.0} ms: the rewind on, {b} of {m}, is not worse than off, {a} of {n}"
        );
        if on.mean_lag() <= f64::from(cap) {
            assert!(
                b * 100 >= m * 95,
                "{motion:?} {rtt:.0} ms (view lag {:.1} ticks, within the cap): {b} of {m} as drawn",
                on.mean_lag()
            );
        }
    }
}

/// **A walking target crossing the line of fire** (the first row, was
/// `shots_at_a_crossing_mech_meet_it_as_the_shooter_drew_it`) **and a turning
/// target: a circle at full throttle and full turn** (the second, was
/// `shots_at_a_circling_mech_meet_it_as_the_shooter_drew_it`).
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn shots_at_a_moving_mech_meet_it_as_the_shooter_drew_it() {
    for motion in [Motion::Crossing, Motion::Circling] {
        let rows = measure(motion);
        report(motion, &rows);
        judge(motion, &rows);
    }
}

/// The host on the loopback over a net game on bet1scn1, one pilot slot,
/// recording, its rewind capped at `cap`.
fn host_on_bet1scn1(bytes: &[u8], cap: Duration) -> mercs_server::host::HostHandle {
    use mercs_server::host::{self, HostConfig};
    let settings = mercs_server::match_settings(bytes, "bet1scn1", MECH, Ruleset::ENHANCED)
        .expect("the configuration");
    let session = mercs_session::net_game::assemble_pilots(bytes, &settings, 1)
        .expect("the match assembles")
        .session;
    let terms = mercs_net::msg::HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let mut config = HostConfig::new(std::net::SocketAddr::from(([127, 0, 0, 1], 0)), terms);
    config.map = "bet1scn1".to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.watchers = 0;
    config.record = true;
    config.rewind_cap = cap;
    host::start(config, session).expect("the host starts")
}

/// **Through a real loopback**: the host and a bot on bet1scn1, the bot
/// flying the standard run's Catapult (its lasers and missiles at the
/// scene's AI, which the bot draws behind the snapshots as it draws any
/// other actor) through a link of 50 ms each way. The view lag its input
/// says reaches the server, tick by tick, and the server builds his view
/// that far back, to the cap; every direct-fire hit of his on an actor is
/// met as he saw it; the control, the cap at nothing, rewinds none.
///
/// **The standard flight lands no direct-fire hit here** (2026-11-03, run
/// m6): its scripted fire (31 to 56 s) put 36 shots out, of which 2 LRMs
/// struck an AI actor and the medium lasers' 4 impacts struck nothing. So
/// this test shows the lag and the view reaching the host, not a rewound
/// hit through it; the rewound hits are `lag_hits`' two measures, which
/// step the session as the host does. A bot that aims at what it draws
/// would close that.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_bots_view_lag_reaches_the_server_and_rewinds_its_shots() {
    let (_, bytes) = archive();
    let flight_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/perf/standard-run/bet1scn1-enhanced.flight.json");
    let flight =
        mercs_session::flight_record::Flight::load(&flight_path).expect("the standard run");
    for cap in [DEFAULT_REWIND_CAP, Duration::ZERO] {
        let host = host_on_bet1scn1(&bytes, cap);
        let mut config = mercs_server::bot::BotConfig::new(
            host.local_addr(),
            "Bot",
            mercs_server::archive_hash(&bytes),
        );
        config.fingerprint = Some(host.fingerprint());
        config.link = "latency=50ms".parse().expect("a link");
        config.flight = Some(flight.clone());
        config.seconds = 60.0;
        let bot = mercs_server::bot::run(&config).expect("the bot flies");
        std::thread::sleep(Duration::from_millis(200));
        let h = host.join();
        let said: Vec<f64> = bot
            .seconds
            .iter()
            .skip(5)
            .filter_map(|s| s.view_lag.map(f64::from))
            .collect();
        let truth = h.truth.as_ref().expect("recorded");
        let taken = truth.view_lags.get(&0).cloned().unwrap_or_default();
        let late: Vec<&(Tick, u16, Tick)> = taken.iter().skip(910).collect();
        let mean = |v: &mut dyn Iterator<Item = f64>| {
            let v: Vec<f64> = v.collect();
            v.iter().sum::<f64>() / v.len().max(1) as f64
        };
        let said_mean = mean(&mut said.iter().copied());
        let taken_mean = mean(&mut late.iter().map(|(_, lag, _)| f64::from(*lag)));
        let by_mean = mean(&mut late.iter().map(|(_, _, by)| f64::from(*by)));
        let impacts = truth
            .events
            .iter()
            .filter(|e| matches!(e, mercs_net::msg::Event::Impact(_)))
            .count();
        // What was fired and what struck: by shooter and weapon, by
        // shooter, whether it struck an actor, and kind.
        let mut fired = std::collections::BTreeMap::<(u32, u8, bool), usize>::new();
        let mut struck = std::collections::BTreeMap::<(u32, bool, u8), usize>::new();
        for e in &truth.events {
            match e {
                mercs_net::msg::Event::Fire(f) => {
                    *fired
                        .entry((f.shooter, f.weapon, f.target.is_some()))
                        .or_default() += 1;
                }
                mercs_net::msg::Event::Impact(i) => {
                    *struck
                        .entry((i.shooter, i.target.is_some(), i.kind))
                        .or_default() += 1;
                }
                mercs_net::msg::Event::Told(_) => {}
            }
        }
        // His direct-fire hits on an actor: the impact effects of the
        // rewound kinds (lasers 0 to 2, machine guns and AMS 5, PPCs 6,
        // ballistics 11; `effects`' census of the impact records).
        let bot = truth.sent.iter().find_map(|s| s.own_of).expect("his Mech");
        let direct: usize = struck
            .iter()
            .filter(|((shooter, on_actor, kind), _)| {
                *shooter == bot && *on_actor && [0, 1, 2, 5, 6, 11].contains(kind)
            })
            .map(|(_, n)| n)
            .sum();
        println!(
            "fired by (shooter, weapon, seeker target): {fired:?}; impacts by (shooter, struck an actor, impact effect): {struck:?}; his direct-fire hits on an actor {direct}"
        );
        println!(
            "cap {} ms, 50 ms each way: the bot said a view lag of {said_mean:.1} ticks (each second's last, from its 6th), the server took {taken_mean:.1} over {} ticks and rewound by {by_mean:.1}; {} shots met as seen, {impacts} impacts in all; {} ticks stepped",
            cap.as_millis(),
            late.len(),
            h.rewound,
            h.ticks,
        );
        assert!(late.len() > 5_000, "the server took his lag on most ticks");
        assert!(
            (said_mean - taken_mean).abs() < 2.0,
            "the server took the lag the bot said"
        );
        if cap.is_zero() {
            assert_eq!(h.rewound, 0, "no cap, nothing rewound");
            assert!(by_mean < 1e-9, "no cap, rewound by nothing");
        } else {
            assert_eq!(
                h.rewound as usize, direct,
                "every direct-fire hit of his on an actor was met as he saw it"
            );
            let cap_ticks = f64::from(ShotHistory::new(cap, TICK).cap());
            assert!(
                (by_mean - taken_mean.min(cap_ticks)).abs() < 1.0,
                "rewound by his lag, to the cap"
            );
        }
    }
}
