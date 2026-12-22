// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]
#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **Can a Mech juke guided missiles on its jump jets?** (the missiles lane,
//! session 1; the owner, 2026-12-04: "reducing missile maneuverability just
//! enough that a mech using it's jump jets can successfully juke an incoming
//! stream of LRMs or an ARROW IV warhead").
//!
//! **Ignored by default**; it needs an original archive:
//!
//! ```text
//! tools/archive-one.sh <out> mercs-session --test missile_juke -- --nocapture
//! ```
//!
//! **The instrument.** The mission is assembled as `locked_lrms` assembles it
//! (`sig2scn1`, each column's whole rules, a jump-capable stand-in chassis in
//! the target actor's place), the player armed with one guided launcher (an
//! `LRM20` or an `ArrowIV`) with a bin that never runs dry, every other actor
//! disarmed and held behind the shooter. The player earns the missile lock
//! over [`DWELL`] ticks with the crosshair held on the target, as a pilot
//! does, and pulls the trigger once.
//!
//! **The target flies a real Mech's path.** Each motion is recorded first on
//! a standalone [`MechState`] of the target's own chassis on flat ground
//! (its own drive, jets, fuel and gravity, one tick a step), from
//! [`DWELL`] ticks before the trigger to the end of the flight, and the
//! target actor is then pinned every tick on that path laid along the line
//! (its feet on the scene's ground under it, plus the recorded height), with
//! its velocity set to the path's own step, the triple `RULE` 100's lead
//! reads. The motions:
//!
//! - `stand`: still, facing the shooter;
//! - `walk-toward`: full throttle, facing the shooter; `walk-across-50`,
//!   `walk-across-100`: half and full throttle across the line; each from a
//!   walk already under way;
//! - `skate-right@s`, `hop-right@s`: facing the shooter, standing, the jets
//!   fired `s` seconds before the salvo's expected arrival (the range over
//!   the shot's speed): a skate is jump with the right jet held (a push
//!   across the line, no lift), a hop is jump straight up for half a second,
//!   then the right jet held; either for one second, then released;
//! - `run-skate@s`: walking toward the shooter at full throttle, the right
//!   jet fired `s` seconds before arrival for one second.
//!
//! **What is counted.** A missile that strikes the target (or arrives at it,
//! the seeker's metre) is a hit; the rest end in the ground, the scenery or
//! their expiry. The target's armour loss over the salvo (direct and splash)
//! is reported beside it, since an Arrow IV's burst reaches past a miss.
//!
//! One line a result:
//! `JUKE <weapon> range=<m> <column> <motion> fired=.. hits=.. ground=.. scenery=.. expired=.. damage=..`.

use mercs_campaign::ruleset::Ruleset;
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::missile_agility::{MissileAgility, SLUGGISH, Sluggish};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::{JumpJetControls, Vector3};
use mercs_sim::random::ClassicRandom;
use mercs_sim::target_lock::TargetLock;
use mercs_sim::weapons::{WeaponMount, WeaponSlot};

const SCENE: &str = "sig2scn1";
/// **The target**: a light Mech with jump jets (configuration, chassis).
const TARGET: (&str, &str) = ("jen00std", "isjenner");
/// Ticks the crosshair dwells on the target before the trigger: the lock
/// is made inside it.
const DWELL: i32 = 450;
/// Ticks a salvo is followed after its last missile and burst end.
const SETTLE: i32 = 20;
/// Ticks a second.
const SECOND: f32 = 181.0;
/// Other actors are held this far behind the shooter, a step apart.
const BEHIND: f32 = 30_000.0;
const BEHIND_STEP: f32 = 3_000.0;
/// The armour each section is set to before a salvo: none breaks.
const ARMOUR: f32 = 1_000.0;
/// A line's ground may rise or fall this far between shooter and target.
const LEVEL_UNITS: f32 = 500.0;
/// Saved random states a case is flown from.
const SEEDS: usize = 2;

/// The launchers (catalog name, section) and the ranges each is flown at:
/// inside each one's lock band (an LRM's 630 m, NARC's and a Streak's
/// 270 m), so a target walking in from a little further is locked too. The
/// Streak is the control: the rule leaves it as recovered.
const WEAPONS: [(&str, u8, [f32; 2]); 4] = [
    ("LRM20", 1, [30_000.0, 50_000.0]),
    ("ArrowIV", 1, [50_000.0, 80_000.0]),
    ("NARC", 1, [15_000.0, 25_000.0]),
    ("SSRM2", 1, [15_000.0, 25_000.0]),
];
/// Lines in the open a case is flown down.
const LINES: usize = 2;
/// How far either side of a line its ground must be clear: a target
/// walking across or jetting sideways leaves it.
const SIDE_CLEAR: f32 = 4_000.0;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|e| panic!("MERCS_PRJ {path:?} could not be read: {e}"))
}

/// **One column of rules**: a preset's whole column, with whatever the
/// column's name says turned off, and `RULE` 111's agility and gain where
/// it names them (written on the runtime after assembly, so a sweep needs
/// no lever).
#[derive(Debug, Clone)]
struct Column {
    name: String,
    ruleset: Ruleset,
    /// `RULE` 100's lead off (`MERCS_MISSILE_LEAD=pursuit`).
    pursuit: bool,
    agility: Option<(MissileAgility, Sluggish)>,
}

/// The gains `JUKE_GAINS` lists (comma-separated), else the rule's.
fn gains() -> Vec<f32> {
    std::env::var("JUKE_GAINS").map_or_else(
        |_| vec![SLUGGISH.gain],
        |v| {
            v.split(',')
                .map(|g| g.trim().parse().expect("a gain"))
                .collect()
        },
    )
}

/// The windows `JUKE_WITHIN` lists, in seconds (`inf` the whole flight),
/// else the rule's.
fn windows() -> Vec<f32> {
    std::env::var("JUKE_WITHIN").map_or_else(
        |_| vec![SLUGGISH.within_ticks],
        |v| {
            v.split(',')
                .map(|w| w.trim().parse::<f32>().expect("seconds") * SECOND)
                .collect()
        },
    )
}

/// A sluggish column's name: its gain and, where it has one, its window.
fn sluggish_name(pursuit: bool, s: Sluggish) -> String {
    let window = if s.within_ticks.is_finite() {
        format!("-w{:.1}", s.within_ticks / SECOND)
    } else {
        String::new()
    };
    format!(
        "enhanced{}-sluggish{:.2}{window}",
        if pursuit { "-pursuit" } else { "" },
        s.gain
    )
}

/// **The columns**: Classic, Enhanced with the lead off, Enhanced with the
/// seeker as recovered, and Enhanced's lead under the sluggish rule at each
/// gain `JUKE_GAINS` lists within each window `JUKE_WITHIN` lists ([`gains`],
/// [`windows`]), and the same under the original's pursuit;
/// `JUKE_COLUMNS` narrows them by name.
fn columns() -> Vec<Column> {
    let recovered = Some((MissileAgility::Recovered, SLUGGISH));
    let mut all = vec![
        Column {
            name: "classic".to_owned(),
            ruleset: Ruleset::CLASSIC,
            pursuit: false,
            agility: None,
        },
        Column {
            name: "enhanced-pursuit".to_owned(),
            ruleset: Ruleset::ENHANCED,
            pursuit: true,
            agility: recovered,
        },
        Column {
            name: "enhanced-lead".to_owned(),
            ruleset: Ruleset::ENHANCED,
            pursuit: false,
            agility: recovered,
        },
        // Enhanced as it flies: the rule from its plumbing, its numbers the
        // pool's own.
        Column {
            name: "enhanced".to_owned(),
            ruleset: Ruleset::ENHANCED,
            pursuit: false,
            agility: None,
        },
    ];
    for pursuit in [false, true] {
        for gain in gains() {
            for within_ticks in windows() {
                let s = Sluggish { gain, within_ticks };
                all.push(Column {
                    name: sluggish_name(pursuit, s),
                    ruleset: Ruleset::ENHANCED,
                    pursuit,
                    agility: Some((MissileAgility::Sluggish, s)),
                });
            }
        }
    }
    // `JUKE_COLUMNS` (names, comma-separated) flies those alone.
    if let Ok(only) = std::env::var("JUKE_COLUMNS") {
        all.retain(|c| only.split(',').any(|n| n.trim() == c.name));
    }
    all
}

impl Column {
    fn rules(&self) -> FlightRules {
        let mut rules = FlightRules::of(self.ruleset);
        if self.pursuit {
            rules.missile_lead = mercs_sim::missile_lead::MissileLead::Pursuit;
        }
        rules
    }
}

/// **How the target moves**, in its own frame: what it is doing before the
/// jets, and the jets' moment (seconds before the salvo's arrival).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Motion {
    Stand,
    WalkToward,
    /// At this throttle.
    WalkAcross(f32),
    Skate(f32),
    Hop(f32),
    RunSkate(f32),
}

const JUKE_MOMENTS: [f32; 5] = [1.5, 1.0, 0.75, 0.5, 0.3];

impl Motion {
    fn all() -> Vec<Self> {
        let mut all = vec![
            Self::Stand,
            Self::WalkToward,
            Self::WalkAcross(0.5),
            Self::WalkAcross(1.0),
        ];
        for s in JUKE_MOMENTS {
            all.push(Self::Skate(s));
        }
        for s in JUKE_MOMENTS {
            all.push(Self::Hop(s));
        }
        for s in JUKE_MOMENTS {
            all.push(Self::RunSkate(s));
        }
        all
    }

    fn name(self) -> String {
        match self {
            Self::Stand => "stand".to_owned(),
            Self::WalkToward => "walk-toward".to_owned(),
            Self::WalkAcross(t) => format!("walk-across-{:.0}", t * 100.0),
            Self::Skate(s) => format!("skate-right@{s:.1}"),
            Self::Hop(s) => format!("hop-right@{s:.1}"),
            Self::RunSkate(s) => format!("run-skate@{s:.1}"),
        }
    }

    /// Whether the target faces across the line (its forward along the
    /// line's perpendicular) rather than at the shooter.
    fn across(self) -> bool {
        matches!(self, Self::WalkAcross(_))
    }

    /// **The input at tick `t`** (0 the trigger), for a salvo expected to
    /// arrive at tick `arrival`.
    fn input(self, t: i32, arrival: i32) -> MechInput {
        #[allow(clippy::cast_possible_truncation)]
        let at = |s: f32| arrival - (s * SECOND) as i32;
        #[allow(clippy::cast_possible_truncation)]
        let second = SECOND as i32;
        let half = second / 2;
        let right = JumpJetControls {
            right: true,
            ..JumpJetControls::default()
        };
        let walk = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        match self {
            Self::Stand => MechInput::default(),
            Self::WalkToward => walk,
            Self::WalkAcross(throttle) => MechInput {
                throttle,
                ..MechInput::default()
            },
            Self::Skate(s) => {
                let from = at(s);
                if (from..from + second).contains(&t) {
                    MechInput {
                        jump: true,
                        jump_direction: right,
                        ..MechInput::default()
                    }
                } else {
                    MechInput::default()
                }
            }
            Self::Hop(s) => {
                let from = at(s);
                if (from..from + half).contains(&t) {
                    MechInput {
                        jump: true,
                        ..MechInput::default()
                    }
                } else if (from + half..from + half + second).contains(&t) {
                    MechInput {
                        jump: true,
                        jump_direction: right,
                        ..MechInput::default()
                    }
                } else {
                    MechInput::default()
                }
            }
            Self::RunSkate(s) => {
                let from = at(s);
                if (from..from + second).contains(&t) {
                    MechInput {
                        jump: true,
                        jump_direction: right,
                        ..walk
                    }
                } else {
                    walk
                }
            }
        }
    }
}

/// **A motion's path**, recorded on a standalone Mech of the target's
/// chassis on flat ground facing `+Z`: the offset from where it stands at
/// the trigger, one a tick from `-DWELL` to `ticks`, in its own frame
/// (`x` its left, `y` up, `z` forward).
fn record(
    bytes: &[u8],
    rules: &FlightRules,
    motion: Motion,
    arrival: i32,
    ticks: i32,
) -> Vec<Vector3> {
    let (configuration, chassis) = TARGET;
    let mut mech = mercs_assets::mission_runtime::mech_from_pair(
        bytes,
        chassis,
        configuration,
        &assembly::catalog,
        rules.durability,
    )
    .expect("the target decodes");
    assert!(mech.jump_capable(), "{chassis} has no jump jets");
    mech.position = Vector3::default();
    mech.heading_degrees = 0.0;
    mech.power.state = mercs_sim::movement::power::RUNNING;
    mech.supported = true;
    // A walk under way before the dwell starts.
    let before = motion.input(-DWELL, arrival);
    for _ in 0..(2 * 181) {
        mech.step_supported_by(
            &MechInput {
                jump: false,
                ..before
            },
            1,
            0.0,
        );
    }
    let mut path = Vec::new();
    for t in -DWELL..=ticks {
        mech.step_supported_by(&motion.input(t, arrival), 1, 0.0);
        path.push(mech.position);
    }
    let zero = path[usize::try_from(DWELL).expect("dwell")];
    path.iter()
        .map(|p| Vector3 {
            x: p.x - zero.x,
            y: p.y,
            z: p.z - zero.z,
        })
        .collect()
}

#[derive(Debug, Default, Clone, Copy)]
struct Tally {
    salvos: u64,
    locked: u64,
    fired: u64,
    hits: u64,
    ground: u64,
    scenery: u64,
    expired: u64,
    damage: f64,
    /// Missiles an anti-missile system shot down (`RULE` 112), and its fire
    /// calls.
    shot_down: u64,
    ams_calls: u64,
    /// The largest sideways (across the line) and upward offset the target
    /// reached over the salvo, in metres.
    side_m: f64,
    up_m: f64,
}

impl std::ops::AddAssign for Tally {
    fn add_assign(&mut self, o: Self) {
        self.salvos += o.salvos;
        self.locked += o.locked;
        self.fired += o.fired;
        self.hits += o.hits;
        self.ground += o.ground;
        self.scenery += o.scenery;
        self.expired += o.expired;
        self.damage += o.damage;
        self.shot_down += o.shot_down;
        self.ams_calls += o.ams_calls;
        self.side_m = self.side_m.max(o.side_m);
        self.up_m = self.up_m.max(o.up_m);
    }
}

impl Tally {
    fn line(&self) -> String {
        #[allow(clippy::cast_precision_loss)]
        let rate = if self.fired > 0 {
            100.0 * self.hits as f64 / self.fired as f64
        } else {
            0.0
        };
        format!(
            "salvos={} locked={} fired={} hits={} hit_pct={rate:.0} ground={} scenery={} expired={} shot_down={} ams_calls={} damage={:.1} side_m={:.1} up_m={:.1}",
            self.salvos,
            self.locked,
            self.fired,
            self.hits,
            self.ground,
            self.scenery,
            self.expired,
            self.shot_down,
            self.ams_calls,
            self.damage,
            self.side_m,
            self.up_m
        )
    }
}

fn ground(runtime: &MissionRuntime, x: f32, z: f32) -> f32 {
    runtime.support.height_below(x, z, 100_000.0)
}

fn at_ground(runtime: &MissionRuntime, x: f32, z: f32) -> Vector3 {
    Vector3 {
        x,
        y: ground(runtime, x, z),
        z,
    }
}

#[derive(Debug, Clone, Copy)]
struct Line {
    from: Vector3,
    heading: f32,
}

impl Line {
    fn point(&self, runtime: &MissionRuntime, d: f32) -> Vector3 {
        let h = self.heading.to_radians();
        at_ground(
            runtime,
            self.from.x + h.sin() * d,
            self.from.z + h.cos() * d,
        )
    }
}

fn sections(mech: &MechState) -> f64 {
    mech.sections
        .iter()
        .map(|s| f64::from(s.front_armor) + f64::from(s.rear_armor) + f64::from(s.internal))
        .sum()
}

/// The mission, assembled as `locked_lrms`' `Range` assembles it.
struct Range {
    runtime: MissionRuntime,
    target: TargetHandle,
    target_ai: usize,
    others: Vec<TargetHandle>,
    seeds: Vec<ClassicRandom>,
    /// The target's anti-missile bins as it starts (bin, rounds), refilled
    /// before every salvo.
    ams_bins: Vec<(usize, i32)>,
}

impl Range {
    fn new(
        bytes: &[u8],
        rules: &FlightRules,
        stand_in: Option<usize>,
        launcher: (&str, u8),
    ) -> Self {
        Self::with_target(bytes, rules, stand_in, launcher, TARGET)
    }

    /// [`Self::new`] with `target` (configuration, chassis) put in AI actor
    /// `stand_in`'s place; its anti-missile slots are kept, every other
    /// weapon on the field cleared.
    fn with_target(
        bytes: &[u8],
        rules: &FlightRules,
        stand_in: Option<usize>,
        launcher: (&str, u8),
        target: (&str, &str),
    ) -> Self {
        let repairs = mercs_session::world_repair::options(rules);
        let arguments = vec![SCENE.to_owned()];
        let assembly::Started {
            mut runtime,
            mut report,
            world,
            scene,
            closure,
            ..
        } = assembly::start(bytes, &arguments, None, rules, repairs, &mut ())
            .expect("the scene assembles");
        if let Some(k) = stand_in {
            let (configuration, chassis) = target;
            let mut mech = mercs_assets::mission_runtime::mech_from_pair(
                bytes,
                chassis,
                configuration,
                &assembly::catalog,
                rules.durability,
            )
            .expect("the target decodes");
            let old = &runtime.ai[k].mech;
            mech.position = old.position;
            mech.heading_degrees = old.heading_degrees;
            mech.power = old.power;
            runtime.ai[k].mech = mech;
            let index = runtime.ai[k].actor_index;
            report.actor_chassis[index] = chassis.to_owned();
        }
        let effects = assembly::bind_effects(bytes, &closure, &world);
        let _ = assembly::configure(
            bytes,
            &mut runtime,
            &mut report,
            &closure,
            &scene,
            &None,
            rules,
            &effects,
        );
        let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, rules);
        let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, rules);
        assembly::review_levers(&mut runtime);

        let (name, location) = launcher;
        let index = mercs_sim::weapon_catalog::index_of(name).expect("a record");
        let mount = WeaponMount {
            catalog_index: Some(index),
            location: Some(location),
            original_location: Some(location),
            ..WeaponMount::ungrouped(mercs_sim::weapon_catalog::class(index).expect("its class"))
        };
        let player = &mut runtime.pilots[0].mech;
        player.spec.weapons = vec![mount];
        player.slots = vec![WeaponSlot::new(mount)];
        player.ammunition = vec![mercs_sim::ammunition::Bin {
            class_index: index,
            rounds: mercs_sim::ammunition::UNLIMITED,
        }];
        runtime.set_weapon_pace(rules.weapon_pace);
        // **Only the salvo's damage**: no collision or landing damage on a
        // target pinned along a jump.
        runtime.match_options.collision_damage = false;
        for (k, actor) in runtime.ai.iter_mut().enumerate() {
            if Some(k) == stand_in {
                actor.mech.slots.retain(|slot| {
                    slot.mount
                        .catalog_index
                        .is_some_and(mercs_sim::weapon_catalog::is_ams)
                });
            } else {
                actor.mech.slots.clear();
            }
        }

        let mut target =
            stand_in.map(|k| runtime.actor_handles[runtime.ai[k].actor_index].expect("a handle"));
        for _ in 0..20_000 {
            if target.is_some() {
                break;
            }
            target = runtime.target_nearest_enemy(0);
            if target.is_none() {
                runtime.step(&MechInput::default());
            }
        }
        let target = target.expect("a hostile");
        runtime.pilots[0].restriction_bypass = true;
        for _ in 0..5_000 {
            if runtime.pilots[0].mech.power.running() {
                break;
            }
            runtime.step(&MechInput::default());
        }
        assert!(
            runtime.pilots[0].mech.power.running(),
            "the player starts up"
        );
        let target_ai = runtime
            .ai
            .iter()
            .position(|actor| runtime.actor_handles[actor.actor_index] == Some(target))
            .expect("the target is an AI Mech");
        let mut seeds = vec![runtime.random.clone()];
        let mut stream = runtime.random.clone();
        while seeds.len() < SEEDS {
            for _ in 0..1_000 {
                stream.modulo(100);
            }
            seeds.push(stream.clone());
        }
        let others = (0..runtime.ai.len())
            .filter(|k| *k != target_ai)
            .map(|k| runtime.actor_handles[runtime.ai[k].actor_index].expect("a handle"))
            .collect();
        runtime.pilots[0].lock = Some(target);
        let ams_bins = runtime.ai[target_ai]
            .mech
            .ammunition
            .iter()
            .enumerate()
            .filter(|(_, bin)| mercs_sim::weapon_catalog::is_ams(bin.class_index))
            .map(|(k, bin)| (k, bin.rounds))
            .collect();
        Self {
            runtime,
            target,
            target_ai,
            others,
            seeds,
            ams_bins,
        }
    }

    fn place_player(&mut self, at: Vector3, heading: f32) {
        let player = self.runtime.actor_handles
            [self.runtime.pilots[0].actor_index.expect("player")]
        .expect("the player's handle");
        self.runtime.place_actor(player, at);
        self.runtime.pilots[0].mech.heading_degrees = heading;
    }

    fn clear_the_field(&mut self, from: Vector3, away_degrees: f32) {
        let h = away_degrees.to_radians();
        for (k, handle) in self.others.clone().into_iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let back = BEHIND + BEHIND_STEP * k as f32;
            let at = at_ground(
                &self.runtime,
                from.x + h.sin() * back,
                from.z + h.cos() * back,
            );
            self.runtime.place_actor(handle, at);
        }
    }

    fn pin_target(&mut self, at: Vector3, heading: f32, velocity: Vector3) {
        let k = self.target_ai;
        self.runtime.place_actor(self.target, at);
        self.runtime.ai[k].mech.heading_degrees = heading;
        let mech = &mut self.runtime.ai[k].mech;
        mech.motion_x.velocity = velocity.x;
        mech.motion_y.velocity = velocity.y;
        mech.motion_z.velocity = velocity.z;
        let index = self.runtime.ai[k].actor_index;
        if let Some(placement) = self.runtime.actors.get_mut(index) {
            placement.heading_degrees = heading;
        }
    }

    /// Lines in the open, clear and level at each of `ranges`.
    fn open_lines(&mut self, ranges: &[f32], wanted: usize) -> Vec<Line> {
        let spawn = self.runtime.pilots[0].mech.position;
        let mut origins = vec![spawn];
        for ring in [40_000.0_f32, 80_000.0, 120_000.0, 160_000.0] {
            for k in 0..8 {
                #[allow(clippy::cast_precision_loss)]
                let a = (45.0 * k as f32).to_radians();
                origins.push(Vector3 {
                    x: spawn.x + ring * a.sin(),
                    y: 0.0,
                    z: spawn.z + ring * a.cos(),
                });
            }
        }
        let mut found = Vec::new();
        for origin in origins {
            let from = at_ground(&self.runtime, origin.x, origin.z);
            for turn in 0..24 {
                #[allow(clippy::cast_precision_loss)]
                let heading = 15.0 * turn as f32;
                self.place_player(from, heading);
                let aim = self.runtime.pilots[0].mech.aim_direction();
                let line = Line {
                    from,
                    heading: aim.x.atan2(aim.z).to_degrees(),
                };
                let mut clear = true;
                let mut steepest = 0.0_f32;
                let h = line.heading.to_radians();
                'ranges: for &d in ranges {
                    for side in [-SIDE_CLEAR, 0.0, SIDE_CLEAR] {
                        let x = from.x + h.sin() * d + h.cos() * side;
                        let z = from.z + h.cos() * d - h.sin() * side;
                        let at = at_ground(&self.runtime, x, z);
                        self.runtime.place_actor(self.target, at);
                        steepest = steepest.max((at.y - from.y).abs());
                        clear &= self.runtime.lock_sight_blocked(0, self.target).is_none();
                        if !clear {
                            break 'ranges;
                        }
                    }
                }
                if clear && steepest < LEVEL_UNITS {
                    found.push(line);
                    if found.len() >= wanted {
                        return found;
                    }
                    break;
                }
            }
        }
        found
    }

    fn rearm(&mut self) {
        let weapons = self.runtime.pilots[0].mech.spec.weapons.clone();
        self.runtime.pilots[0].mech.slots = weapons.iter().map(|m| WeaponSlot::new(*m)).collect();
        self.runtime.pilots[0].mech.heat.current = 0.0;
        self.runtime.pilots[0].mech.heat.input = 0.0;
        let mech = &mut self.runtime.ai[self.target_ai].mech;
        for section in &mut mech.sections {
            section.front_armor = ARMOUR;
            section.rear_armor = ARMOUR;
        }
        for &(bin, rounds) in &self.ams_bins {
            mech.ammunition[bin].rounds = rounds;
        }
        for slot in &mut mech.slots {
            *slot = WeaponSlot::new(slot.mount);
        }
    }

    /// The heading and torso tilt that hold the crosshair on the target's
    /// body origin, its feet at `at`.
    fn aim_at(&self, at: Vector3) -> (f32, f32) {
        let (origin, _, _) = self.runtime.presentation_aim_ray();
        let target = &self.runtime.ai[self.target_ai].mech;
        let rise = target.classic_origin().y - target.position.y;
        let to = Vector3 {
            x: at.x,
            y: at.y + rise,
            z: at.z,
        };
        let player = self.runtime.pilots[0].mech.position;
        let heading = (to.x - player.x).atan2(to.z - player.z).to_degrees();
        let flat = (to.x - origin.x).hypot(to.z - origin.z).max(1.0);
        let tilt = (2.0 * (to.y - origin.y).atan2(flat).to_degrees()).clamp(-90.0, 90.0);
        (heading, tilt)
    }

    /// **One salvo** at a target `d` down `line` flying `path` (one offset a
    /// tick from `-DWELL`, in its own frame), from saved state `seed`.
    fn salvo(
        &mut self,
        line: Line,
        d: f32,
        motion: Motion,
        path: &[Vector3],
        seed: usize,
    ) -> Tally {
        self.rearm();
        self.place_player(line.from, line.heading);
        let origin = line.point(&self.runtime, d);
        // The target faces the shooter, or across the line (to its right).
        let facing = if motion.across() {
            line.heading + 90.0
        } else {
            line.heading + 180.0
        };
        let h = facing.to_radians();
        let forward = (h.sin(), h.cos());
        let left = (h.cos(), -h.sin());
        let world = |p: Vector3| -> (f32, f32) {
            (
                origin.x + p.z * forward.0 + p.x * left.0,
                origin.z + p.z * forward.1 + p.x * left.1,
            )
        };
        let index = |t: i32| {
            usize::try_from(t + DWELL)
                .expect("in the path")
                .min(path.len() - 1)
        };
        let place = |range: &Self, t: i32| -> (Vector3, Vector3) {
            let p = path[index(t)];
            let q = path[index(t + 1)];
            let (x, z) = world(p);
            let (x1, z1) = world(q);
            let at = Vector3 {
                x,
                y: ground(&range.runtime, x, z) + p.y,
                z,
            };
            let velocity = Vector3 {
                x: x1 - x,
                y: q.y - p.y,
                z: z1 - z,
            };
            (at, velocity)
        };
        let away = line.heading + 180.0;
        self.runtime.pilots[0].lock = Some(self.target);
        self.runtime.pilots[0].lock_told = false;
        self.runtime.pilots[0].missile_lock = TargetLock::default();
        let mut tally = Tally {
            salvos: 1,
            ..Tally::default()
        };
        let source = self.runtime.player_shot_source();
        let target_id = u32::from(self.target.0);
        let mut launched = false;
        let mut quiet = 0;
        let last = i32::try_from(path.len()).expect("path") - DWELL - 2;
        for t in -DWELL..last {
            if t == 0 {
                self.runtime.random = self.seeds[seed % self.seeds.len()].clone();
                tally.locked = u64::from(self.runtime.pilots[0].missile_lock.locked);
            }
            let (at, velocity) = place(self, t);
            self.clear_the_field(line.from, away);
            self.pin_target(at, facing, velocity);
            let (heading, tilt) = self.aim_at(at);
            self.runtime.pilots[0].mech.heading_degrees = heading;
            let before = sections(&self.runtime.ai[self.target_ai].mech);
            let report = self.runtime.step(&MechInput {
                selected_weapon: Some(0),
                torso_tilt: tilt,
                fire: t == 0,
                ..MechInput::default()
            });
            if t < 0 {
                continue;
            }
            let p = path[index(t)];
            tally.side_m = tally.side_m.max(f64::from(p.x.abs()) / 100.0);
            tally.up_m = tally.up_m.max(f64::from(p.y) / 100.0);
            tally.damage += before - sections(&self.runtime.ai[self.target_ai].mech);
            tally.fired += report.fired;
            tally.shot_down += report.missiles_shot_down;
            tally.ams_calls += report.ams_calls;
            tally.ground += report.ground_impacts;
            tally.scenery += report.scenery_impacts;
            tally.hits += self
                .runtime
                .step_impacts
                .iter()
                .filter(|i| i.source == source && i.target == target_id && !i.shot_down)
                .count() as u64;
            let live = self
                .runtime
                .projectiles
                .live_entries()
                .filter(|(_, shot)| shot.source == source)
                .count();
            launched |= live > 0;
            let bursting = self.runtime.effects.live().any(|e| e.owner == Some(source))
                || self
                    .runtime
                    .effects
                    .launched()
                    .any(|s| s.owner == Some(source));
            if launched && live == 0 && !bursting {
                quiet += 1;
                if quiet > SETTLE {
                    break;
                }
            }
        }
        tally.expired = tally
            .fired
            .saturating_sub(tally.hits + tally.ground + tally.scenery + tally.shot_down);
        assert!(tally.fired > 0, "the launcher fired nothing");
        tally
    }
}

/// **The baseline**: every motion under a locked `LRM20` at 400 and 600 m
/// and an `ArrowIV` at 500 and 800 m, under Classic, Enhanced with the
/// lead off, and Enhanced.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn guided_salvos_against_a_juking_mech() {
    let bytes = archive();
    let only = std::env::var("JUKE_WEAPONS").ok();
    for column in columns() {
        fly_column(&bytes, &column, only.as_deref());
    }
}

fn fly_column(bytes: &[u8], column: &Column, only: Option<&str>) {
    let rules = column.rules();
    for (weapon, location, ranges) in WEAPONS {
        if only.is_some_and(|o| !o.split(',').any(|w| w == weapon)) {
            continue;
        }
        let mut first = Range::new(bytes, &rules, None, (weapon, location));
        let k = first.target_ai;
        let lines = first.open_lines(&ranges, LINES);
        if lines.is_empty() {
            println!("JUKE-NO-LINE {weapon} {}", column.name);
            continue;
        }
        drop(first);
        let mut range = Range::new(bytes, &rules, Some(k), (weapon, location));
        if let Some((agility, sluggish)) = column.agility {
            range.runtime.missile_agility = agility;
            range.runtime.projectiles.sluggish = sluggish;
        }
        let class = range.runtime.pilots[0].mech.slots[0].mount.class;
        println!(
            "{}: {weapon} speed {} life {} guided {}; lead {:?}, let-go {:?}, agility {:?} {:?}; lines {lines:?}",
            column.name,
            class.projectile_speed,
            class.lifetime_ticks,
            class.guided,
            range.runtime.missile_lead,
            range.runtime.missile_let_go,
            range.runtime.missile_agility,
            range.runtime.projectiles.sluggish,
        );
        for d in ranges {
            #[allow(clippy::cast_possible_truncation)]
            let arrival = (d / class.projectile_speed) as i32;
            let ticks = class.lifetime_ticks + 200;
            for motion in Motion::all() {
                let path = record(bytes, &rules, motion, arrival, ticks);
                let mut cell = Tally::default();
                for line in &lines {
                    for seed in 0..SEEDS {
                        cell += range.salvo(*line, d, motion, &path, seed);
                    }
                }
                if cell.locked < cell.salvos {
                    println!("JUKE-UNLOCKED {weapon} {} {}", column.name, motion.name());
                }
                #[allow(clippy::cast_possible_truncation)]
                let metres = (d / 100.0) as i32;
                let at_arrival = path[usize::try_from(DWELL + arrival).expect("in the path")];
                println!(
                    "JUKE {weapon} range={metres} {} {} {} side_at_arrival_m={:.1}",
                    column.name,
                    motion.name(),
                    cell.line(),
                    f64::from(at_arrival.x.abs()) / 100.0
                );
            }
        }
    }
}

/// **The AI's own guided missiles, before and after `RULE` 111**: in each of
/// [`ai_scenes`], assembled under each column's rules with every AI actor
/// armed and left to its own mind, the player standing (the control) or
/// walking a slow circle (no jets: a pilot who does not juke), its armour
/// topped up every tick so it lives through [`AI_TICKS`]. Counted: each
/// guided shot an AI launches at the player, by weapon type, and each that
/// strikes or arrives at it, followed by its pool entry, and the AI's
/// missiles fired with no lock. One line a scene, column and motion:
/// `AI <scene> <column> <motion> lrm=<hits>/<launched> streak=.. narc=..
/// arrow=.. torpedo=.. unguided=..`, and the totals `AI all <column>
/// <motion> ...`.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_ais_guided_missiles_at_the_player() {
    let bytes = archive();
    let sluggish = Sluggish {
        gain: gains()[0],
        within_ticks: windows()[0],
    };
    println!("AI sluggish {sluggish:?}");
    let columns = [
        ("classic", Ruleset::CLASSIC, MissileAgility::Recovered),
        (
            "enhanced-recovered",
            Ruleset::ENHANCED,
            MissileAgility::Recovered,
        ),
        (
            "enhanced-sluggish",
            Ruleset::ENHANCED,
            MissileAgility::Sluggish,
        ),
    ];
    for (name, ruleset, agility) in columns {
        for circling in [false, true] {
            let motion = if circling { "circle" } else { "stand" };
            let mut all = [(0_u64, 0_u64); 6];
            for scene in ai_scenes() {
                let scene = scene.as_str();
                let Some(count) = ai_fight(&bytes, scene, ruleset, agility, sluggish, circling)
                else {
                    println!("AI {scene} skipped: it does not assemble");
                    continue;
                };
                for (a, c) in all.iter_mut().zip(count) {
                    a.0 += c.0;
                    a.1 += c.1;
                }
                println!("AI {scene} {name} {motion} {}", ai_line(&count));
            }
            println!("AI all {name} {motion} {}", ai_line(&all));
        }
    }
}

/// **The scenes the AI fights in**: ones whose hostiles fire guided
/// missiles at the player, `incoming_alert`'s four (`med1scn1`, `buz1scn1`,
/// `lut1scn1`, `mcc1scn1`), `wou1scn1` (its Naga's Arrow IVs and LRMs) and
/// `sig3scn1`. Overridable through `JUKE_AI_SCENES`, comma-separated. (Of
/// a first eight, `sig4`, `lut3`, `mcc3`, `myb1`, `dou1` and `out1` fired
/// none at a player standing at his spawn for two minutes.)
const AI_SCENES: [&str; 6] = [
    "med1scn1", "buz1scn1", "lut1scn1", "mcc1scn1", "wou1scn1", "sig3scn1",
];

fn ai_scenes() -> Vec<String> {
    std::env::var("JUKE_AI_SCENES").map_or_else(
        |_| AI_SCENES.iter().map(|s| (*s).to_owned()).collect(),
        |v| v.split(',').map(|s| s.trim().to_owned()).collect(),
    )
}
/// Ticks a fight is flown: two minutes.
const AI_TICKS: u32 = 181 * 120;
/// **The kinds counted**, in the line's order: an AI's guided shot at the
/// player by what fired it (an LRM, a Streak, a NARC, an Arrow IV, a
/// torpedo), and its missiles fired with no lock at all (`unguided`: every
/// missile type, the plain SRMs among them, wherever it was aimed).
const AI_KINDS: [&str; 6] = ["lrm", "streak", "narc", "arrow", "torpedo", "unguided"];

/// A shot's kind, if it is counted: guided at `player`, or an unguided
/// missile.
fn ai_kind(shot: &mercs_sim::projectiles::Projectile, player: u32) -> Option<usize> {
    match shot.target {
        Some(t) if t == player => Some(match shot.weapon_type {
            _ if shot.streak => 1,
            12 => 2,
            10 => 3,
            9 => 4,
            _ => 0,
        }),
        Some(_) => None,
        None => mercs_sim::projectiles::is_ordnance(shot.weapon_type).then_some(5),
    }
}

fn ai_line(count: &[(u64, u64); 6]) -> String {
    AI_KINDS
        .iter()
        .zip(count)
        .map(|(n, (hits, launched))| format!("{n}={hits}/{launched}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// **One fight**: (struck the player, launched) per [`AI_KINDS`] entry.
/// Each counted shot is followed by its pool entry from the update that
/// made it to the one that ends it, so a hit is that shot's own.
fn ai_fight(
    bytes: &[u8],
    scene: &str,
    ruleset: Ruleset,
    agility: MissileAgility,
    sluggish: Sluggish,
    circling: bool,
) -> Option<[(u64, u64); 6]> {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec![scene.to_owned()];
    // `JUKE_AI_MECH` flies the player in that configuration, as the
    // client's `--mech` does.
    let requested_mech = std::env::var("JUKE_AI_MECH").ok();
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene: started,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ())?;
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &started,
        &requested_mech,
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &started, &rules);
    let _ = assembly::install_roof_tiers(&started, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    runtime.missile_agility = agility;
    runtime.projectiles.sluggish = sluggish;
    runtime.match_options.collision_damage = false;
    let player = runtime.actor_handles[runtime.pilots[0].actor_index?]?;
    let player_id = u32::from(player.0);
    let own = runtime.player_shot_source();
    let input = if circling {
        MechInput {
            throttle: 0.6,
            turn: 0.25,
            ..MechInput::default()
        }
    } else {
        MechInput::default()
    };
    let mut count = [(0_u64, 0_u64); 6];
    let (mut shot_down, mut ams_calls) = (0_u64, 0_u64);
    let capacity = mercs_sim::projectiles::POOL_CAPACITY;
    // Each entry's shot: its source, its elapsed ticks last update, and its
    // kind if it is counted.
    let mut tracked: Vec<Option<(u32, i32, Option<usize>)>> = vec![None; capacity];
    for _ in 0..AI_TICKS {
        for section in &mut runtime.pilots[0].mech.sections {
            section.front_armor = section.front_armor.max(ARMOUR);
            section.rear_armor = section.rear_armor.max(ARMOUR);
        }
        let report = runtime.step(&input);
        shot_down += report.missiles_shot_down;
        ams_calls += report.ams_calls;
        // The shots that ended this update, where they struck.
        for impact in &runtime.step_impacts {
            if let Some(Some((_, _, Some(k)))) = tracked.get(impact.entry).copied() {
                if impact.target == player_id && !impact.shot_down {
                    count[k].0 += 1;
                }
            }
            if let Some(entry) = tracked.get_mut(impact.entry) {
                *entry = None;
            }
        }
        let mut now: Vec<Option<(u32, i32, Option<usize>)>> = vec![None; capacity];
        for (slot, shot) in runtime.projectiles.live_entries() {
            if slot >= capacity {
                continue;
            }
            let same = tracked[slot].filter(|(source, elapsed, _)| {
                *source == shot.source && shot.elapsed_ticks >= *elapsed
            });
            now[slot] = Some(match same {
                Some((_, _, kind)) => (shot.source, shot.elapsed_ticks, kind),
                None => {
                    let kind = (shot.source != own)
                        .then(|| ai_kind(shot, player_id))
                        .flatten();
                    if let Some(k) = kind {
                        count[k].1 += 1;
                    }
                    (shot.source, shot.elapsed_ticks, kind)
                }
            });
        }
        tracked = now;
    }
    if ams_calls > 0 || shot_down > 0 {
        println!("AI-AMS {scene} shot_down={shot_down} ams_calls={ams_calls}");
    }
    Some(count)
}

/// **The anti-missile system against each missile** (`RULE` 112, ADR 0227):
/// the archive's own AS7-K Atlas (`atl01std`, one `AMS` and its 480 rounds)
/// standing on the line, its AMS refilled and ready before every salvo, under
/// the player's locked LRM 20, Arrow IV, SRM 6 and Streak SRM 2 at two ranges
/// each, two lines and two saved random states. Columns: Classic (the
/// original's interceptor), Enhanced (tuned), Enhanced with the AMS absent
/// (the control), and Enhanced with the AMS recovered. `AMS <weapon>
/// range=<m> <column> ...` with `shot_down` beside `hits`.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_anti_missile_system_against_each_missile() {
    use mercs_sim::anti_missile::AntiMissile;
    const ATLAS: (&str, &str) = ("atl01std", "atlas");
    const SHOTS: [(&str, u8, [f32; 2]); 4] = [
        ("LRM20", 1, [30_000.0, 50_000.0]),
        ("ArrowIV", 1, [50_000.0, 80_000.0]),
        ("SRM6", 1, [15_000.0, 25_000.0]),
        ("SSRM2", 1, [15_000.0, 25_000.0]),
    ];
    let bytes = archive();
    let columns = [
        ("classic", Ruleset::CLASSIC, None),
        ("enhanced", Ruleset::ENHANCED, None),
        (
            "enhanced-absent",
            Ruleset::ENHANCED,
            Some(AntiMissile::Absent),
        ),
        (
            "enhanced-recovered",
            Ruleset::ENHANCED,
            Some(AntiMissile::Recovered),
        ),
    ];
    let only = std::env::var("JUKE_COLUMNS").ok();
    for (name, ruleset, ams) in columns {
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|c| c.trim() == name))
        {
            continue;
        }
        let mut rules = FlightRules::of(ruleset);
        if let Some(ams) = ams {
            rules.anti_missile = ams;
        }
        for (weapon, location, ranges) in SHOTS {
            let mut first = Range::new(&bytes, &rules, None, (weapon, location));
            let k = first.target_ai;
            let lines = first.open_lines(&ranges, LINES);
            drop(first);
            if lines.is_empty() {
                println!("AMS-NO-LINE {weapon} {name}");
                continue;
            }
            let mut range = Range::with_target(&bytes, &rules, Some(k), (weapon, location), ATLAS);
            // `AMS_TUNING=arrow,lrm,srm` sweeps Enhanced's odds.
            if let Ok(t) = std::env::var("AMS_TUNING") {
                let t: Vec<i32> = t
                    .split(',')
                    .map(|v| v.trim().parse().expect("odds"))
                    .collect();
                range.runtime.ams_tuning = mercs_sim::anti_missile::Tuning {
                    arrow: t[0],
                    lrm: t[1],
                    srm: t[2],
                };
            }
            let target = &range.runtime.ai[range.target_ai].mech;
            println!(
                "{name}: {weapon}; the target's AMS slots {}, bins {:?}, rule {:?}, {:?}",
                target.slots.len(),
                range.ams_bins,
                range.runtime.anti_missile,
                range.runtime.ams_tuning
            );
            // Eight saved random states, not two: the AMS's rolls are the
            // stream's.
            let mut stream = range.seeds[0].clone();
            while range.seeds.len() < 8 {
                for _ in 0..777 {
                    stream.modulo(100);
                }
                range.seeds.push(stream.clone());
            }
            let class = range.runtime.pilots[0].mech.slots[0].mount.class;
            for d in ranges {
                let ticks = class.lifetime_ticks + 200;
                let still =
                    vec![Vector3::default(); usize::try_from(DWELL + ticks + 1).expect("ticks")];
                let mut cell = Tally::default();
                for line in &lines {
                    for seed in 0..range.seeds.len() {
                        cell += range.salvo(*line, d, Motion::Stand, &still, seed);
                    }
                }
                #[allow(clippy::cast_possible_truncation)]
                let metres = (d / 100.0) as i32;
                println!("AMS {weapon} range={metres} {name} {}", cell.line());
            }
        }
    }
}
