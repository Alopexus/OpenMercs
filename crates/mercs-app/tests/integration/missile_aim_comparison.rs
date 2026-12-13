#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **The missile rules compared, per missile** (wave 5's MC7; the owner,
//! 2026-10-15: "I'd like a proper comparison breakdown first before
//! deciding").
//!
//! **Ignored by default**; it needs an original archive. The tables in
//! `docs/wave5/missile-aim-comparison.md` are built from its output by
//! `tools/world-review/missile_aim_tables.py`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration missile_aim_comparison:: \
//!   -- --ignored --nocapture --test-threads=1 > comparison.log
//! python tools/world-review/missile_aim_tables.py comparison.log
//! ```
//!
//! Four rules are flown over the same shots: **the original's** (the
//! provisional default, `RULE` 25: steer at the body origin, an arrival
//! within a metre delivers nothing to a Mech), **strike** (the same aim,
//! the arrival striking), **sphere** (this project's earlier seeker: the
//! sphere's centre, no arrival) and **8-bit** (the original's aim and dud
//! arrival under the 8-bit build's seeker law, `SeekerLaw::EightBit`: no
//! near scale, the octagonal estimate). Each under Classic's and Enhanced's
//! simulation columns, on `sig2scn1` at ground detail 20 (recipe 4), the
//! owner's flights'.
//!
//! **Everything else is held still** (memory note
//! `measure-a-rule-per-opportunity.md`): the shooter and the target are
//! pinned every tick, every other actor is disarmed and held out of the
//! way, the target's armour is made too deep to break, and **every salvo
//! starts from the same random stream** (one of [`SEEDS`] saved states), so
//! a rule's different outcome on one salvo cannot re-phase the next. Every
//! count is per missile, summed over many salvos.
//!
//! Each result is one line, `MC7 <case> <preset> <rule> key=value ...`,
//! for the tables script; the lines in between say what was set up.

use std::collections::BTreeMap;

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::relief_install::Recipe;
use mercs_app::world;
use mercs_assets::mission_runtime::{self as assembly, AssemblyReport};
use mercs_sim::ai::{TargetFamily, TargetHandle};
use mercs_sim::convergence::Convergence;
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::missile_let_go::MissileLetGo;
use mercs_sim::mission_runtime::lock_sight::SightBlock;
use mercs_sim::mission_runtime::{FacingHeading, LegLoss, MissionRuntime, StandIns};
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{MissileAim, SeekerLaw};
use mercs_sim::random::ClassicRandom;
use mercs_sim::sensors::ContactOptions;
use mercs_sim::weapons::{WeaponClass, WeaponMount, WeaponSlot};

const SCENE: &str = "sig2scn1";
/// The owner's ground detail in his flights.
const STRENGTH: f32 = 20.0;
/// How far behind the shooter every bystander is held: 300 m, and 30 m more
/// for each after the first (as `lofted_shot`'s harness).
const BEHIND: f32 = 30_000.0;
const BEHIND_STEP: f32 = 3_000.0;
/// Ticks the torso is held at its tilt before the trigger.
const TILT_LEAD: i32 = 400;
/// **A missile hovers** while it flies slower than this, in units a tick:
/// a tenth of an LRM's launch speed. A seeker that overshoots under the
/// 16-bit law slows to about a unit a tick (`lofted_shot`'s trace).
const HOVER_SPEED: f32 = 10.0;
/// Ticks stepped after the last missile is gone, for the splash of its
/// terminal effect to land.
const SETTLE_TICKS: i32 = 60;
/// The saved random states every salvo starts from, one per sample.
const SEEDS: usize = 2;
/// How far the target's ground may stand above or below the shooter's on a
/// line in the open: 5 m.
const LEVEL_UNITS: f32 = 500.0;
/// The target's armour on every face of every section: deep enough that no
/// salvo breaks one, shallow enough that an f32 still counts a point.
const DEEP_ARMOUR: f32 = 100_000.0;
/// A static's hit points while it is the target.
const DEEP_HIT_POINTS: i32 = 1_000_000;

/// **The four target weights, light to assault** (configuration, chassis),
/// and `sig2scn1`'s own Pegasus (35 t, class 1 but a hover hull, long and
/// low, on the `VEHICLEI` chassis as the map places it in the player's
/// lance), the target on which M6 counted the Streaks' duds: each stands
/// in for the target actor in turn.
const WEIGHTS: [(&str, &str, &str); 5] = [
    ("light", "jen00std", "isjenner"),
    ("medium", "hch00std", "hnchback"),
    ("heavy", "tbr00std", "timbrwlf"),
    ("assault", "atl00std", "atlas"),
    ("pegasus", "peg00std", "vehiclei"),
];

/// The owner's Mech, which the AI's missiles are fired at.
const PLAYER_MECH: (&str, &str) = ("cat00std", "catapult");

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn class_named(name: &str) -> WeaponClass {
    catalog(mercs_sim::weapon_catalog::index_of(name).expect("a record")).expect("its class")
}

/// **A rule as this comparison flies it.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    Original,
    Strike,
    Sphere,
    EightBit,
}

impl Rule {
    const ALL: [Self; 4] = [Self::Original, Self::Strike, Self::Sphere, Self::EightBit];

    fn name(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Strike => "strike",
            Self::Sphere => "sphere",
            Self::EightBit => "8-bit",
        }
    }

    fn apply(self, runtime: &mut MissionRuntime) {
        runtime.missile_aim = match self {
            Self::Original | Self::EightBit => MissileAim::Original,
            Self::Strike => MissileAim::Strike,
            Self::Sphere => MissileAim::SphereCentre,
        };
        runtime.projectiles.seeker_law = if self == Self::EightBit {
            SeekerLaw::EightBit
        } else {
            SeekerLaw::SixteenBit
        };
    }
}

/// **A preset's simulation column**, as the client's `stand_ins` hands it
/// to the runtime (`campaign::flight_rules_over`), with the relief on as
/// the owner flies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Preset {
    Classic,
    Enhanced,
}

impl Preset {
    const ALL: [Self; 2] = [Self::Classic, Self::Enhanced];

    fn durability(self) -> f32 {
        match self {
            Self::Classic => 1.0,
            Self::Enhanced => 2.0,
        }
    }

    fn stand_ins(self) -> StandIns {
        let enhanced = self == Self::Enhanced;
        StandIns {
            target_radius: 3_000.0,
            target_range: 10_000.0,
            destruction_threshold: 40.0,
            player_actor: 0,
            muzzle_height: 800.0,
            stand_in_actor: None,
            ai_circle_strafe: false,
            leg_loss: if enhanced {
                LegLoss::TwoStage
            } else {
                LegLoss::ClassicRoll
            },
            facing_heading: if enhanced {
                FacingHeading::Torso
            } else {
                FacingHeading::ClassicLegs
            },
            durability_scale: self.durability(),
            difficulty: None,
            place_player_at_spawn: false,
            spawn_fall_is_harmless: true,
            convergence: if enhanced {
                Convergence::Converged
            } else {
                Convergence::Classic
            },
            convergence_minimum: mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE,
            heat_override_penalty: mercs_sim::mission_runtime::HeatOverridePenalty::CentreTorso,
            heat_override_share: mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE,
            ai_needs_line_of_fire: enhanced,
            ai_clears_wrecks: enhanced,
            flyers_give_way: enhanced,
            ground_relief: true,
            reticle_takes_first_press: enhanced,
            lock_with_any_launcher: enhanced,
            lock_needs_sight: true,
            narc_plants_beacon: true,
            group_volleys: true,
        }
    }
}

/// **What a run of shots did, per missile.**
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Tally {
    salvos: u64,
    fired: u64,
    /// On the target (an arrival that struck included).
    struck: u64,
    /// Arrivals at the target that delivered nothing (the original's).
    duds: u64,
    /// Taken by the seeker's arrival, struck or not.
    arrived: u64,
    /// On a relief tile.
    crest: u64,
    /// On any other scenery or the floor.
    other: u64,
    expired: u64,
    /// Missiles that flew slower than [`HOVER_SPEED`] for a tick or more.
    hovered: u64,
    /// Salvos with a missile that hovered.
    hover_salvos: u64,
    /// Ticks spent hovering, over every hovering missile.
    hover_ticks: u64,
    /// The longest one missile hovered, in ticks.
    hover_max: u64,
    /// Points taken off the target's armour (or a static's hit points).
    damage: f64,
    /// Salvos whose lock was made as the trigger was pulled.
    locked: u64,
    /// Salvos whose every missile carried the target (or let go of it,
    /// under `RULE` 94).
    latched: u64,
    /// **Missiles that let go of their target** (`RULE` 94, Enhanced): its
    /// lock dropped once it was past 90 degrees off the flight.
    let_go: u64,
    /// Of them, those that flew on until their life ended.
    let_go_expired: u64,
    /// Of them, those already slower than [`HOVER_SPEED`] as they let go.
    let_go_slow: u64,
    /// Ticks flown after letting go, over every missile that let go.
    let_go_ticks: u64,
    /// Units flown after letting go, over every missile that let go, and
    /// the longest one flew.
    let_go_units: f64,
    let_go_units_max: f64,
}

impl std::ops::AddAssign for Tally {
    fn add_assign(&mut self, o: Self) {
        self.salvos += o.salvos;
        self.fired += o.fired;
        self.struck += o.struck;
        self.duds += o.duds;
        self.arrived += o.arrived;
        self.crest += o.crest;
        self.other += o.other;
        self.expired += o.expired;
        self.hovered += o.hovered;
        self.hover_salvos += o.hover_salvos;
        self.hover_ticks += o.hover_ticks;
        self.hover_max = self.hover_max.max(o.hover_max);
        self.damage += o.damage;
        self.locked += o.locked;
        self.latched += o.latched;
        self.let_go += o.let_go;
        self.let_go_expired += o.let_go_expired;
        self.let_go_slow += o.let_go_slow;
        self.let_go_ticks += o.let_go_ticks;
        self.let_go_units += o.let_go_units;
        self.let_go_units_max = self.let_go_units_max.max(o.let_go_units_max);
    }
}

impl Tally {
    fn line(&self) -> String {
        // The let-go's counts only where a missile let go, so a run under
        // the crawl prints the line it always printed.
        let let_go = if self.let_go == 0 {
            String::new()
        } else {
            #[allow(clippy::cast_precision_loss)]
            let mean = self.let_go_units / self.let_go as f64 / 100.0;
            format!(
                " let_go={} let_go_expired={} let_go_slow={} let_go_ticks={} let_go_mean_m={mean:.0} let_go_max_m={:.0}",
                self.let_go,
                self.let_go_expired,
                self.let_go_slow,
                self.let_go_ticks,
                self.let_go_units_max / 100.0
            )
        };
        format!(
            "salvos={} fired={} struck={} dud={} arrived={} crest={} other={} expired={} hovered={} hover_salvos={} hover_ticks={} hover_max={} damage={:.1} locked={} latched={}{let_go}",
            self.salvos,
            self.fired,
            self.struck,
            self.duds,
            self.arrived,
            self.crest,
            self.other,
            self.expired,
            self.hovered,
            self.hover_salvos,
            self.hover_ticks,
            self.hover_max,
            self.damage,
            self.locked,
            self.latched
        )
    }
}

fn result(case: &str, preset: Preset, rule: Rule, keys: &str, tally: &Tally) {
    println!(
        "MC7 {case} {} {} {keys} {}",
        match preset {
            Preset::Classic => "classic",
            Preset::Enhanced => "enhanced",
        },
        rule.name(),
        tally.line()
    );
}

/// One missile followed through its flight, by its pool entry.
#[derive(Debug, Default, Clone, Copy)]
struct Flight {
    elapsed: i32,
    hover_ticks: u64,
    /// Whether it carried a target.
    had_target: bool,
    /// **Where it let go of it** (`RULE` 94): the position it stood at
    /// when it dropped the lock (before that update's straight move), its
    /// speed then, and the tick of its life.
    released: Option<(Vector3, f32, i32)>,
    /// Where it was last seen, and its life left then.
    last: Vector3,
    last_remaining: i32,
}

/// The missiles of one source, followed tick by tick for how long each
/// hovered.
#[derive(Debug, Default)]
struct Follow {
    live: BTreeMap<usize, Flight>,
    done: Vec<Flight>,
    /// **The target whose distance a trace measures**, when the salvo is
    /// traced (missile-hang): each missile's speed, life left and distance
    /// to the target's seek point, tick by tick, by its pool entry.
    trace_target: Option<u32>,
    traces: BTreeMap<usize, Vec<(i32, f32, i32, f32)>>,
}

impl Follow {
    /// One tick's live shots from `source`; returns how many there were and
    /// whether every one carried a target.
    fn tick(&mut self, runtime: &MissionRuntime, source: u32) -> (usize, bool) {
        let mut seen = Vec::new();
        let mut all_latched = true;
        for (slot, shot) in runtime.projectiles.live_entries() {
            if shot.source != source {
                continue;
            }
            seen.push(slot);
            let flight = self.live.entry(slot).or_default();
            if shot.elapsed_ticks < flight.elapsed {
                // A new shot in an entry the last one left.
                self.done.push(*flight);
                *flight = Flight::default();
            }
            flight.elapsed = shot.elapsed_ticks;
            let v = shot.velocity;
            let speed = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
            // **A lock dropped in flight**: the target is held alive and in
            // the slice, so only the let-go drops it (`RULE` 94).
            if shot.target.is_some() {
                flight.had_target = true;
            } else if flight.had_target && flight.released.is_none() {
                let m = shot.moved;
                let at = Vector3 {
                    x: shot.position.x - m.x,
                    y: shot.position.y - m.y,
                    z: shot.position.z - m.z,
                };
                flight.released = Some((at, speed, shot.elapsed_ticks));
            }
            all_latched &= shot.target.is_some() || flight.released.is_some();
            flight.last = shot.position;
            flight.last_remaining = shot.remaining_ticks;
            if speed < HOVER_SPEED {
                flight.hover_ticks += 1;
            }
            if let Some(id) = self.trace_target {
                let gap = runtime.seek_point(id).map_or(f32::NAN, |at| {
                    let d = Vector3 {
                        x: at.x - shot.position.x,
                        y: at.y - shot.position.y,
                        z: at.z - shot.position.z,
                    };
                    (d.x * d.x + d.y * d.y + d.z * d.z).sqrt()
                });
                self.traces.entry(slot).or_default().push((
                    shot.elapsed_ticks,
                    speed,
                    shot.remaining_ticks,
                    gap,
                ));
            }
        }
        let gone: Vec<usize> = self
            .live
            .keys()
            .copied()
            .filter(|slot| !seen.contains(slot))
            .collect();
        for slot in gone {
            if let Some(flight) = self.live.remove(&slot) {
                self.done.push(flight);
            }
        }
        (seen.len(), all_latched)
    }

    /// Fold the hover counts into `tally`.
    fn finish(mut self, tally: &mut Tally) {
        // The first traced missile that hovered, every tenth tick, from
        // launch to removal: `elapsed:speed:life left:distance`.
        if let Some((slot, rows)) = self
            .traces
            .iter()
            .find(|(_, rows)| rows.iter().any(|row| row.1 < HOVER_SPEED))
        {
            let last = rows.len() - 1;
            let line: Vec<String> = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| i % 10 == 0 || *i == last)
                .map(|(_, (e, s, r, d))| format!("{e}:{s:.1}:{r}:{d:.0}"))
                .collect();
            println!("MC7 trace entry={slot} {}", line.join(" "));
        }
        self.done.extend(self.live.into_values());
        let mut any = false;
        for flight in &self.done {
            if flight.hover_ticks > 0 {
                any = true;
                tally.hovered += 1;
                tally.hover_ticks += flight.hover_ticks;
                tally.hover_max = tally.hover_max.max(flight.hover_ticks);
            }
            if let Some((at, speed, tick)) = flight.released {
                let d = Vector3 {
                    x: flight.last.x - at.x,
                    y: flight.last.y - at.y,
                    z: flight.last.z - at.z,
                };
                let units = f64::from((d.x * d.x + d.y * d.y + d.z * d.z).sqrt());
                tally.let_go += 1;
                // Last seen with a tick of life left: the expiry took it.
                tally.let_go_expired += u64::from(flight.last_remaining <= 1);
                tally.let_go_slow += u64::from(speed < HOVER_SPEED);
                tally.let_go_ticks += u64::try_from(flight.elapsed - tick + 1).unwrap_or(0);
                tally.let_go_units += units;
                tally.let_go_units_max = tally.let_go_units_max.max(units);
            }
        }
        tally.hover_salvos += u64::from(any);
    }
}

/// **Every actor that is not a Mech**, its contact flags and whether it is
/// dead, at a stage of the set-up: why a vehicle can or cannot be held.
fn vehicle_states(runtime: &MissionRuntime, report: &AssemblyReport, stage: &str) {
    for actor in &runtime.ai {
        if actor.mech.spec.actor_class == 1 {
            continue;
        }
        let handle = runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten();
        let sections: Vec<(f32, f32, f32)> = actor
            .mech
            .sections
            .iter()
            .map(|s| (s.front_armor, s.rear_armor, s.internal))
            .collect();
        println!(
            "vehicle {stage}: actor {} sections (front, rear, structure) {sections:?}, at ({:.0}, {:.0}, {:.0})",
            actor.actor_index, actor.mech.position.x, actor.mech.position.y, actor.mech.position.z
        );
        println!(
            "vehicle {stage} at tick {}: actor {} ({}), class {}, destroyed {}, power {:?}, flags {:?}",
            runtime.tick,
            actor.actor_index,
            report
                .actor_chassis
                .get(actor.actor_index)
                .map_or("?", String::as_str),
            actor.mech.spec.actor_class,
            actor.mech.destroyed,
            actor.mech.power,
            handle.and_then(|h| runtime.world.flags(h)),
        );
    }
}

/// **An actor that dies while the harness sets up**, said when it does,
/// with the scripted nukes of that step and where the player stands.
fn watch_deaths(runtime: &MissionRuntime, report: &AssemblyReport, dead: &mut [bool], nukes: u64) {
    for (k, actor) in runtime.ai.iter().enumerate() {
        if actor.mech.destroyed && !dead[k] {
            dead[k] = true;
            let at = actor.mech.position;
            let me = runtime.pilots[0].mech.position;
            println!(
                "set-up: actor {} ({}, class {}) destroyed at tick {}, at ({:.0}, {:.0}, {:.0}); {} scripted nukes this step, {} so far; the player at ({:.0}, {:.0}, {:.0})",
                actor.actor_index,
                report
                    .actor_chassis
                    .get(actor.actor_index)
                    .map_or("?", String::as_str),
                actor.mech.spec.actor_class,
                runtime.tick,
                at.x,
                at.y,
                at.z,
                nukes,
                runtime.nukes_fired,
                me.x,
                me.y,
                me.z
            );
        }
    }
}

/// Every point of armour and structure a Mech has left.
fn armour(mech: &MechState) -> f64 {
    mech.sections
        .iter()
        .map(|s| f64::from(s.front_armor) + f64::from(s.rear_armor) + f64::from(s.internal))
        .sum()
}

fn make_deep(mech: &mut MechState) {
    for section in &mut mech.sections {
        section.front_armor = DEEP_ARMOUR;
        section.rear_armor = DEEP_ARMOUR;
    }
}

/// The ground under `(x, z)`.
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

/// One shooting line: where the shooter stands and which way it faces.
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

/// One crest spot (as `lofted_shot`'s): the target behind the relief, and
/// the last clear spot in front of it on the same line.
#[derive(Debug, Clone, Copy)]
struct Crest {
    line: Line,
    behind: Vector3,
    open: Option<Vector3>,
    range_m: f32,
}

/// **The mission, cleared**: every AI disarmed, the target's armour too
/// deep to break, the player started up and holding the nearest hostile.
struct Range {
    bytes: Vec<u8>,
    preset: Preset,
    runtime: MissionRuntime,
    report: AssemblyReport,
    target: TargetHandle,
    target_ai: usize,
    others: Vec<TargetHandle>,
    seeds: Vec<ClassicRandom>,
    /// **The target's move each tick from the trigger**, along the ground
    /// (missile-hang's crossing target); zero for every earlier case.
    drift: Vector3,
    /// Whether [`Self::salvo`] prints the first hovering missile's trace.
    trace: bool,
}

impl Range {
    fn new(bytes: &[u8], preset: Preset, player: Option<(&str, &str)>) -> Self {
        Self::new_in(bytes, preset, player, SCENE)
    }

    fn new_in(bytes: &[u8], preset: Preset, player: Option<(&str, &str)>, scene: &str) -> Self {
        let resources = assembly::bwd_resources(bytes);
        let closure = assembly::closure_of(&resources, scene);
        assert!(!closure.is_empty(), "{scene} resolved to nothing");
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let (mut runtime, mut report) =
            assembly::assemble(bytes, &closure, &groups, &catalog, preset.stand_ins())
                .expect("the scene assembles");
        vehicle_states(&runtime, &report, "assembled");
        if let Some((configuration, chassis)) = player {
            let mut mech = assembly::mech_from_pair(
                bytes,
                chassis,
                configuration,
                &catalog,
                preset.durability(),
            )
            .expect("the player's Mech decodes");
            mech.position = runtime.pilots[0].mech.position;
            mech.heading_degrees = runtime.pilots[0].mech.heading_degrees;
            mech.power = runtime.pilots[0].mech.power;
            runtime.pilots[0].mech = mech;
            if let Some(index) = runtime.pilots[0].actor_index
                && let Some(slot) = report.actor_chassis.get_mut(index)
            {
                *slot = chassis.to_owned();
            }
            report.player_chassis = chassis.to_owned();
        }
        measure_actors(bytes, &mut runtime, &report);
        let scene_world = world::assemble(bytes, &closure);
        scene_world.install(&mut runtime, &report.statics);
        let (installed, _) = mercs_app::relief_install::install_sharing_under(
            &scene_world,
            &mut runtime,
            scene,
            [],
            STRENGTH,
            Recipe::V4,
        )
        .unwrap_or_else(|why| panic!("{scene}: no relief: {why:?}"));
        println!("{installed}");
        vehicle_states(&runtime, &report, "measured");
        println!(
            "{preset:?}: the player flies {} ({} t)",
            report.player_chassis, runtime.pilots[0].mech.spec.tonnage
        );
        runtime.pilots[0].mech.spec.weapons = ["LRM20", "NARC", "cSSRM6", "SSRM2", "SRM6"]
            .into_iter()
            .map(|name| WeaponMount::ungrouped(class_named(name)))
            .collect();
        runtime.pilots[0].mech.slots = runtime.pilots[0]
            .mech
            .spec
            .weapons
            .iter()
            .map(|mount| WeaponSlot::new(*mount))
            .collect();
        for actor in &mut runtime.ai {
            actor.mech.slots.clear();
            make_deep(&mut actor.mech);
        }
        let mut target = None;
        let mut dead: Vec<bool> = runtime.ai.iter().map(|a| a.mech.destroyed).collect();
        for _ in 0..20_000 {
            target = runtime.target_nearest_enemy(0);
            if target.is_some() {
                break;
            }
            let step = runtime.step(&MechInput::default());
            watch_deaths(&runtime, &report, &mut dead, step.nukes_fired);
        }
        let target = target.expect("a hostile");
        runtime.pilots[0].restriction_bypass = true;
        for _ in 0..5_000 {
            if runtime.pilots[0].mech.power.running() {
                break;
            }
            let step = runtime.step(&MechInput::default());
            watch_deaths(&runtime, &report, &mut dead, step.nukes_fired);
        }
        assert!(
            runtime.pilots[0].mech.power.running(),
            "the player's Mech starts up"
        );
        vehicle_states(&runtime, &report, "started");
        let target_ai = runtime
            .ai
            .iter()
            .position(|actor| runtime.actor_handles[actor.actor_index] == Some(target))
            .expect("the target is an AI Mech");
        // The saved streams: the stream as it stands, and again a thousand
        // draws on.
        let mut seeds = vec![runtime.random.clone()];
        let mut stream = runtime.random.clone();
        while seeds.len() < SEEDS {
            for _ in 0..1_000 {
                stream.modulo(100);
            }
            seeds.push(stream.clone());
        }
        let mut range = Self {
            bytes: bytes.to_vec(),
            preset,
            runtime,
            report,
            target,
            target_ai,
            others: Vec::new(),
            seeds,
            drift: Vector3::default(),
            trace: false,
        };
        range.retarget(target_ai);
        range
    }

    /// Make AI actor `ai` the target: the player's lock on it, every other
    /// actor a bystander.
    fn retarget(&mut self, ai: usize) {
        let handle = |runtime: &MissionRuntime, k: usize| {
            runtime.actor_handles[runtime.ai[k].actor_index].expect("a handle")
        };
        self.target = handle(&self.runtime, ai);
        self.target_ai = ai;
        self.others = (0..self.runtime.ai.len())
            .filter(|k| *k != ai)
            .map(|k| handle(&self.runtime, k))
            .collect();
        self.runtime.pilots[0].lock = Some(self.target);
    }

    /// **Stand another chassis in for the target actor**, measured as the
    /// mission measures its own: its hit volume, its body origin and its
    /// extent from its model.
    fn stand_in(&mut self, configuration: &str, chassis: &str) {
        let k = self.target_ai;
        let mut mech = assembly::mech_from_pair(
            &self.bytes,
            chassis,
            configuration,
            &catalog,
            self.preset.durability(),
        )
        .unwrap_or_else(|| panic!("{configuration} on {chassis} decodes"));
        let old = &self.runtime.ai[k].mech;
        mech.position = old.position;
        mech.heading_degrees = old.heading_degrees;
        mech.power = old.power;
        mech.slots.clear();
        make_deep(&mut mech);
        self.runtime.ai[k].mech = mech;
        let index = self.runtime.ai[k].actor_index;
        self.report.actor_chassis[index] = chassis.to_owned();
        measure_actors(&self.bytes, &mut self.runtime, &self.report);
        self.describe_target(configuration);
    }

    fn describe_target(&self, name: &str) {
        let k = self.target_ai;
        let mech = &self.runtime.ai[k].mech;
        let index = self.runtime.ai[k].actor_index;
        let volume = self.runtime.actor_volumes.get(index).copied().flatten();
        println!(
            "target {name}: {} on {}, class {}, {} t, body origin {:.0} over the feet, volume {volume:?}",
            name,
            self.report.actor_chassis[index],
            mech.spec.actor_class,
            mech.spec.tonnage,
            mech.spec.vertical_extent - mech.spec.rest_height,
        );
    }

    fn place_player(&mut self, at: Vector3, heading: f32) {
        let player = self.runtime.actor_handles
            [self.runtime.pilots[0].actor_index.expect("player")]
        .expect("the player's handle");
        self.runtime.place_actor(player, at);
        self.runtime.pilots[0].mech.heading_degrees = heading;
    }

    /// Hold every bystander `beyond` the shooter at `from`, down the line
    /// away from the shots.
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

    /// Pin the target actor at `at`, facing `heading`.
    fn pin_target(&mut self, at: Vector3, heading: f32) {
        let k = self.target_ai;
        self.runtime.place_actor(self.target, at);
        self.runtime.ai[k].mech.heading_degrees = heading;
        let index = self.runtime.ai[k].actor_index;
        if let Some(placement) = self.runtime.actors.get_mut(index) {
            placement.heading_degrees = heading;
        }
    }

    /// **Lines in the open** from the player's spawn and two rings round
    /// it: headings whose sight line to the target is clear at every one of
    /// `ranges`, and whose ground is level with the shooter's at every one
    /// (`Ground::Level`) or stands more than 10 m above or below it at one
    /// at least (`Ground::Sloped`); one a spot, up to `wanted`.
    fn open_lines(&mut self, ranges: &[f32], wanted: usize, ground: Ground) -> Vec<Line> {
        let spawn = self.runtime.pilots[0].mech.position;
        let mut origins = vec![spawn];
        for ring in [40_000.0_f32, 80_000.0] {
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
                for d in ranges {
                    let at = line.point(&self.runtime, *d);
                    self.runtime.place_actor(self.target, at);
                    steepest = steepest.max((at.y - from.y).abs());
                    clear &= self.runtime.lock_sight_blocked(0, self.target).is_none();
                    if !clear {
                        break;
                    }
                }
                // **Level**: the target's ground within 5 m of the
                // shooter's at every range, so a level torso holds the
                // lock's cone. **Sloped**: more than 10 m off at one range
                // at least, the torso tilted onto it (`aim_tilt`).
                clear &= match ground {
                    Ground::Level => steepest < LEVEL_UNITS,
                    Ground::Sloped => steepest > 2.0 * LEVEL_UNITS,
                };
                if clear {
                    found.push(line);
                    if found.len() >= wanted {
                        return found;
                    }
                    // One line per origin, for variety of ground.
                    break;
                }
            }
        }
        found
    }

    /// **The crest spots**, as `lofted_shot`'s search finds them: down the
    /// aim from the spawn and two rings round it, the middle of the first
    /// run of spots a relief tile hides from 100 m out, within 450 m.
    fn crests(&mut self, wanted: usize) -> Vec<Crest> {
        let spawn = self.runtime.pilots[0].mech.position;
        let mut origins = vec![spawn];
        for ring in [40_000.0_f32, 80_000.0] {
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
                let flat = (aim.x * aim.x + aim.z * aim.z).sqrt().max(1e-6);
                let (dx, dz) = (aim.x / flat, aim.z / flat);
                let point = |runtime: &MissionRuntime, d: f32| {
                    at_ground(runtime, from.x + dx * d, from.z + dz * d)
                };
                let mut run: Vec<f32> = Vec::new();
                let mut last_clear = None;
                for d in (4_000..=45_000).step_by(200) {
                    #[allow(clippy::cast_precision_loss)]
                    let d = d as f32;
                    let at = point(&self.runtime, d);
                    self.runtime.place_actor(self.target, at);
                    let blocked = self.runtime.lock_sight_blocked(0, self.target);
                    let relief = matches!(blocked, Some(SightBlock::Scenery(index))
                        if self.runtime.relief.as_ref().is_some_and(|r| r.is_relief(index)));
                    if relief && d >= 10_000.0 {
                        run.push(d);
                    } else if !run.is_empty() {
                        break;
                    } else if blocked.is_none() {
                        last_clear = Some(d);
                    }
                }
                if run.is_empty() {
                    continue;
                }
                let middle = run[run.len() / 2];
                found.push(Crest {
                    line: Line { from, heading },
                    behind: point(&self.runtime, middle),
                    open: last_clear
                        .filter(|d| *d >= 4_000.0)
                        .map(|d| point(&self.runtime, d)),
                    range_m: middle / 100.0,
                });
                if found.len() >= wanted {
                    return found;
                }
            }
        }
        found
    }

    fn rearm(&mut self) {
        let weapons = self.runtime.pilots[0].mech.spec.weapons.clone();
        self.runtime.pilots[0].mech.slots = weapons.iter().map(|m| WeaponSlot::new(*m)).collect();
    }

    /// **One salvo at the target actor**: the player at `line`, the target
    /// pinned at `at` facing `facing` (then at `after` from the trigger, when
    /// given), the torso at `tilt` from `tilt_from` ticks after the trigger
    /// (negative: before it), slot `slot` fired once, every missile followed
    /// to its end; from saved stream `seed`.
    #[allow(clippy::too_many_arguments)]
    fn salvo(
        &mut self,
        line: Line,
        at: Vector3,
        facing: f32,
        after: Option<Vector3>,
        slot: usize,
        tilt: f32,
        tilt_from: i32,
        seed: usize,
    ) -> Tally {
        self.rearm();
        self.place_player(line.from, line.heading);
        let away = line.heading + 180.0;
        let hold = |tick: i32| MechInput {
            selected_weapon: Some(slot),
            torso_tilt: if tick >= tilt_from { tilt } else { 0.0 },
            ..MechInput::default()
        };
        // Long enough for the torso's ramp to arrive and the dwell to run.
        let lead = TILT_LEAD.max(mercs_sim::target_lock::LOCK_DWELL_TICKS) + 50;
        for tick in -lead..0 {
            self.clear_the_field(line.from, away);
            self.pin_target(at, facing);
            self.runtime.pilots[0].mech.heading_degrees = line.heading;
            self.runtime.step(&hold(tick));
        }
        self.runtime.random = self.seeds[seed % self.seeds.len()].clone();
        let source = self.runtime.player_shot_source();
        let before = armour(&self.runtime.ai[self.target_ai].mech);
        let mut tally = Tally {
            salvos: 1,
            locked: u64::from(self.runtime.pilots[0].missile_lock.locked),
            ..Tally::default()
        };
        let mut follow = Follow {
            trace_target: self.trace.then_some(u32::from(self.target.0)),
            ..Follow::default()
        };
        let mut latched = true;
        let mut pinned = at;
        let mut quiet = 0;
        for tick in 0..4_000 {
            self.clear_the_field(line.from, away);
            self.pin_target(pinned, facing);
            self.runtime.pilots[0].mech.heading_degrees = line.heading;
            let report = self.runtime.step(&MechInput {
                fire: tick == 0,
                ..hold(tick)
            });
            if tick == 0
                && let Some(moved) = after
            {
                pinned = moved;
            }
            if self.drift.x != 0.0 || self.drift.z != 0.0 {
                pinned = at_ground(
                    &self.runtime,
                    pinned.x + self.drift.x,
                    pinned.z + self.drift.z,
                );
            }
            tally.fired += report.fired;
            tally.struck += report.impacts
                - report.ground_impacts
                - report.scenery_impacts
                - report.parts_shot
                - report.missile_arrival_duds;
            tally.arrived += report.missile_arrivals;
            tally.duds += report.missile_arrival_duds;
            tally.crest += report.relief_impacts;
            tally.other += report.scenery_impacts + report.ground_impacts - report.relief_impacts;
            let (live, all) = follow.tick(&self.runtime, source);
            if live > 0 {
                latched &= all;
            }
            if tick > 300 && live == 0 {
                quiet += 1;
                if quiet > SETTLE_TICKS {
                    break;
                }
            }
        }
        assert!(tally.fired > 0, "the launcher fired nothing: slot {slot}");
        tally.expired = tally.fired - tally.struck - tally.crest - tally.other - tally.duds;
        tally.latched = u64::from(latched);
        tally.damage = before - armour(&self.runtime.ai[self.target_ai].mech);
        follow.finish(&mut tally);
        tally
    }
}

/// **The weapons' slots** on the player's Mech, as [`Range::new`] arms it.
const LRM20: usize = 0;
const STREAK6: usize = 2;
const STREAK2: usize = 3;
const SRM6: usize = 4;
/// The target's four facings to the shot: its front, its right, its rear,
/// its left.
const FACINGS: [f32; 4] = [0.0, 90.0, 180.0, 270.0];

/// Whether a line in the open is level or climbs or falls to its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ground {
    Level,
    Sloped,
}

/// **The torso tilt that points the aim at `at` from `from`**, in the
/// controller's units (half of it is the aim's pitch), as a pilot tilts
/// onto a target above or below him to hold the lock's cone.
fn aim_tilt(from: Vector3, at: Vector3) -> f32 {
    let flat = (at.x - from.x).hypot(at.z - from.z).max(1.0);
    (2.0 * (at.y - from.y).atan2(flat).to_degrees()).clamp(-90.0, 90.0)
}

/// The target's heading for a facing to a shooter looking down `line`.
fn facing_heading(line: Line, facing: f32) -> f32 {
    (line.heading + 180.0 + facing).rem_euclid(360.0)
}

/// **Cases 1 and 2: LRMs and short-range missiles in the open**, at each
/// target weight, range and facing, per rule and preset.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn missiles_in_the_open_by_weight_range_and_facing() {
    let bytes = archive();
    let lrm_ranges = [20_000.0_f32, 40_000.0, 60_000.0];
    let short_ranges = [9_000.0_f32, 18_000.0, 26_000.0];
    for preset in Preset::ALL {
        let mut range = Range::new(&bytes, preset, None);
        let mut every: Vec<f32> = lrm_ranges.to_vec();
        every.extend(short_ranges);
        let lines = range.open_lines(&every, 2, Ground::Level);
        println!("{preset:?}: {} open lines: {lines:?}", lines.len());
        assert!(!lines.is_empty(), "a line in the open");
        for (weight, configuration, chassis) in WEIGHTS {
            range.stand_in(configuration, chassis);
            for rule in Rule::ALL {
                rule.apply(&mut range.runtime);
                for (weapon, slot, ranges) in [
                    ("lrm20", LRM20, &lrm_ranges[..]),
                    ("streak6", STREAK6, &short_ranges[..]),
                    ("streak2", STREAK2, &short_ranges[..]),
                    ("srm6", SRM6, &short_ranges[..]),
                ] {
                    for d in ranges {
                        let mut by_range = Tally::default();
                        for facing in FACINGS {
                            let mut by_facing = Tally::default();
                            for line in &lines {
                                for seed in 0..SEEDS {
                                    let at = line.point(&range.runtime, *d);
                                    let heading = facing_heading(*line, facing);
                                    by_facing +=
                                        range.salvo(*line, at, heading, None, slot, 0.0, 0, seed);
                                }
                            }
                            #[allow(clippy::cast_possible_truncation)]
                            let keys = format!(
                                "weapon={weapon} weight={weight} range={} facing={facing:.0}",
                                (*d / 100.0) as i32
                            );
                            result("open-facing", preset, rule, &keys, &by_facing);
                            by_range += by_facing;
                        }
                        #[allow(clippy::cast_possible_truncation)]
                        let keys = format!(
                            "weapon={weapon} weight={weight} range={}",
                            (*d / 100.0) as i32
                        );
                        result("open", preset, rule, &keys, &by_range);
                    }
                }
            }
        }
    }
}

/// **Cases 1 and 2 on sloped ground**: the same shots down lines whose
/// target stands more than 10 m above or below the shooter at one range at
/// least, the torso tilted onto the target from before the trigger (a
/// pilot's way to hold the lock), from one saved stream.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn missiles_on_sloped_ground_by_weight_range_and_facing() {
    let bytes = archive();
    let lrm_ranges = [20_000.0_f32, 40_000.0, 60_000.0];
    let short_ranges = [9_000.0_f32, 18_000.0, 26_000.0];
    for preset in Preset::ALL {
        let mut range = Range::new(&bytes, preset, None);
        let mut every: Vec<f32> = lrm_ranges.to_vec();
        every.extend(short_ranges);
        let lines = range.open_lines(&every, 2, Ground::Sloped);
        println!("{preset:?}: {} sloped lines: {lines:?}", lines.len());
        for line in &lines {
            let heights: Vec<f32> = every
                .iter()
                .map(|d| (line.point(&range.runtime, *d).y - line.from.y) / 100.0)
                .collect();
            println!(
                "{preset:?}: sloped line {line:?}, the target's ground over the shooter's (m) {heights:?}"
            );
        }
        assert!(!lines.is_empty(), "a sloped line");
        for (weight, configuration, chassis) in WEIGHTS {
            range.stand_in(configuration, chassis);
            for rule in Rule::ALL {
                rule.apply(&mut range.runtime);
                for (weapon, slot, ranges) in [
                    ("lrm20", LRM20, &lrm_ranges[..]),
                    ("streak6", STREAK6, &short_ranges[..]),
                    ("streak2", STREAK2, &short_ranges[..]),
                    ("srm6", SRM6, &short_ranges[..]),
                ] {
                    for d in ranges {
                        let mut by_range = Tally::default();
                        for facing in FACINGS {
                            for line in &lines {
                                let at = line.point(&range.runtime, *d);
                                let tilt = aim_tilt(line.from, at);
                                let heading = facing_heading(*line, facing);
                                by_range += range
                                    .salvo(*line, at, heading, None, slot, tilt, -TILT_LEAD, 0);
                            }
                        }
                        #[allow(clippy::cast_possible_truncation)]
                        let keys = format!(
                            "weapon={weapon} weight={weight} range={}",
                            (*d / 100.0) as i32
                        );
                        result("slope", preset, rule, &keys, &by_range);
                    }
                }
            }
        }
    }
}

/// **Case 3: the lofted shot over `sig2scn1`'s crests**, at five tilts,
/// with a NARC beacon (the target behind the crest from the start, the
/// torso tilted before the trigger) and without (the lock earned in the
/// open, the target behind the crest as the salvo leaves, the torso tilted
/// from the trigger: the owner's "lock first, then as you launch, aim your
/// mech's torso upwards aggressively").
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_lofted_shot_over_the_crests_by_tilt_and_beacon() {
    let bytes = archive();
    let tilts = [0.0_f32, 20.0, 40.0, 60.0, 90.0];
    for preset in Preset::ALL {
        let mut range = Range::new(&bytes, preset, None);
        // The map's own nearest hostile first (a 30 t Kit Fox, which a
        // self-test holds), so a clip can fly one of its spots.
        range.describe_target("kitfox");
        lofted_at_one_weight(&mut range, preset, "kitfox", &tilts);
        for (weight, configuration, chassis) in WEIGHTS {
            range.stand_in(configuration, chassis);
            lofted_at_one_weight(&mut range, preset, weight, &tilts);
        }
    }
}

/// [`the_lofted_shot_over_the_crests_by_tilt_and_beacon`] on the target
/// standing in: its own crest spots (the sight line runs to its own aim
/// point), every rule, both beacons, every tilt.
fn lofted_at_one_weight(range: &mut Range, preset: Preset, weight: &str, tilts: &[f32]) {
    {
        let crests = range.crests(8);
        println!("{preset:?} {weight}: {} crest spots", crests.len());
        assert!(crests.len() >= 4, "crests to shoot over");
        for crest in &crests {
            println!(
                "{preset:?} {weight}: crest at {:.0} m from ({:.0}, {:.0}, {:.0}) heading {:.0}, behind at ({:.0}, {:.0}, {:.0}), open spot {:?}",
                crest.range_m,
                crest.line.from.x,
                crest.line.from.y,
                crest.line.from.z,
                crest.line.heading,
                crest.behind.x,
                crest.behind.y,
                crest.behind.z,
                crest.open,
            );
        }
        for rule in Rule::ALL {
            rule.apply(&mut range.runtime);
            for beacon in [true, false] {
                for tilt in tilts.iter().copied() {
                    let mut total = Tally::default();
                    for (spot, crest) in crests.iter().enumerate() {
                        let facing = facing_heading(crest.line, 0.0);
                        range.runtime.ai[range.target_ai].mech.beacon = beacon;
                        let salvo = if beacon {
                            range.salvo(
                                crest.line,
                                crest.behind,
                                facing,
                                None,
                                LRM20,
                                tilt,
                                -TILT_LEAD,
                                0,
                            )
                        } else {
                            let Some(open) = crest.open else { continue };
                            range.salvo(
                                crest.line,
                                open,
                                facing,
                                Some(crest.behind),
                                LRM20,
                                tilt,
                                1,
                                0,
                            )
                        };
                        let keys = format!(
                            "weight={weight} beacon={} tilt={tilt:.0} spot={spot} at={:.0}",
                            u8::from(beacon),
                            crest.range_m
                        );
                        result("lofted-spot", preset, rule, &keys, &salvo);
                        total += salvo;
                    }
                    let keys =
                        format!("weight={weight} beacon={} tilt={tilt:.0}", u8::from(beacon));
                    result("lofted", preset, rule, &keys, &total);
                }
            }
        }
        range.runtime.ai[range.target_ai].mech.beacon = false;
    }
}

/// **Case 4a: why the map's vehicle took no lock in M6's harness**, and
/// a vehicle's LRMs counted where one can be held. Prints, for the vehicle
/// held as the target, what the lock's update is handed tick by tick: on
/// `sig2scn1` its class-3 turret, on `bet2scn1` a class-4 tank (an LBT,
/// `tankb`, `tanks`'s scene).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_vehicle_as_the_target() {
    let bytes = archive();
    for (scene, class) in [
        ("sig2scn1", 3),
        ("bet2scn1", 4),
        ("mcc2scn1", 3),
        ("iva1scn1", 3),
    ] {
        for preset in Preset::ALL {
            vehicle_in(&bytes, preset, scene, class);
        }
    }
}

fn vehicle_in(bytes: &[u8], preset: Preset, scene: &str, class: i32) {
    let lrm_ranges = [20_000.0_f32, 40_000.0, 60_000.0];
    {
        let mut range = Range::new_in(bytes, preset, None, scene);
        let vehicles: Vec<usize> = (0..range.runtime.ai.len())
            .filter(|k| range.runtime.ai[*k].mech.spec.actor_class != 1)
            .collect();
        println!(
            "{preset:?}: {} actors that are not Mechs: {:?}",
            vehicles.len(),
            vehicles
                .iter()
                .map(|k| {
                    let actor = &range.runtime.ai[*k];
                    (
                        actor.actor_index,
                        actor.mech.spec.actor_class,
                        range.report.actor_chassis[actor.actor_index].clone(),
                        actor.mech.spec.tonnage,
                    )
                })
                .collect::<Vec<_>>()
        );
        let me = range.runtime.pilots[0].mech.position;
        let Some(&vehicle) = vehicles
            .iter()
            .filter(|k| range.runtime.ai[**k].mech.spec.actor_class == class)
            .min_by(|a, b| {
                let gap = |k: usize| {
                    let at = range.runtime.ai[k].mech.position;
                    (at.x - me.x).powi(2) + (at.z - me.z).powi(2)
                };
                gap(**a).total_cmp(&gap(**b))
            })
        else {
            println!("{preset:?} {scene}: no class-{class} vehicle");
            return;
        };
        range.retarget(vehicle);
        make_deep(&mut range.runtime.ai[vehicle].mech);
        range.describe_target("the map's vehicle");
        let lines = range.open_lines(&lrm_ranges, 2, Ground::Level);
        println!(
            "{preset:?} {scene}: {} open lines for the vehicle",
            lines.len()
        );
        let Some(line) = lines.first().copied() else {
            return;
        };
        // **The diagnosis**: the lock's inputs for two seconds and a half,
        // the vehicle 200 m down the line, an LRM selected.
        range.place_player(line.from, line.heading);
        let at = line.point(&range.runtime, 20_000.0);
        let handle = range.target;
        for tick in 0..460 {
            range.clear_the_field(line.from, line.heading + 180.0);
            range.pin_target(at, facing_heading(line, 0.0));
            range.runtime.pilots[0].mech.heading_degrees = line.heading;
            range.runtime.step(&MechInput {
                selected_weapon: Some(LRM20),
                ..MechInput::default()
            });
            if tick % 46 == 0 {
                let accepts = range.runtime.player_accepts(0, handle, ContactOptions(0));
                let flags = range.runtime.world.flags(handle);
                println!(
                    "{preset:?} vehicle lock, tick {tick}: held {:?}, accepted {accepts}, flags {flags:?}, conditions {:?}, lock {:?}, target_mech {}",
                    range.runtime.pilots[0].lock,
                    range.runtime.pilots[0].missile_lock_conditions,
                    range.runtime.pilots[0].missile_lock,
                    range.runtime.target_mech(handle).is_some(),
                );
            }
            if range.runtime.pilots[0].lock.is_none() {
                range.runtime.pilots[0].lock = Some(handle);
            }
        }
        for rule in Rule::ALL {
            rule.apply(&mut range.runtime);
            for d in lrm_ranges {
                let mut total = Tally::default();
                for facing in FACINGS {
                    for line in &lines {
                        range.runtime.pilots[0].lock = Some(handle);
                        let at = line.point(&range.runtime, d);
                        total += range.salvo(
                            *line,
                            at,
                            facing_heading(*line, facing),
                            None,
                            LRM20,
                            0.0,
                            0,
                            0,
                        );
                    }
                }
                #[allow(clippy::cast_possible_truncation)]
                let keys = format!(
                    "weapon=lrm20 target={scene}-class{class} range={}",
                    (d / 100.0) as i32
                );
                result("vehicle", preset, rule, &keys, &total);
            }
        }
    }
}

/// **Case 4b: buildings**: LRM salvos at statics in the open (lockable,
/// not blown up at a touch), from 200 and 400 m, per rule. A static's
/// arrival strikes in every rule but the sphere's (which has none).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_building_as_the_target() {
    let bytes = archive();
    let ranges = [20_000.0_f32, 40_000.0];
    for preset in Preset::ALL {
        let mut range = Range::new(&bytes, preset, None);
        // The statics the player may lock, with a collider, not of the
        // category that blows up at once.
        let mut chosen: Vec<(usize, TargetHandle, Vector3, Line)> = Vec::new();
        let statics: Vec<(usize, TargetHandle, u8)> = range
            .runtime
            .scenery_statics
            .iter()
            .enumerate()
            .filter_map(|(index, link)| link.map(|link| (index, link.handle, link.category)))
            .collect();
        for (index, handle, category) in statics {
            if chosen.len() >= 6 {
                break;
            }
            if category == 0xB0 || handle.family() != Some(TargetFamily::StaticWorldObject) {
                continue;
            }
            if !range.runtime.player_accepts(0, handle, ContactOptions(0)) {
                continue;
            }
            let Some(at) = range.runtime.world.position(handle) else {
                continue;
            };
            // **A building**: one that takes damage, at least 5 m tall, and
            // 40 m from any already taken (a building's parts are statics
            // of their own, stacked on one another).
            let hit_points = range
                .runtime
                .world
                .statics
                .get(i32::from(handle.slot()))
                .map_or(0, |object| object.hit_points);
            let Some(collider) = range.runtime.scenery.get(index).copied() else {
                continue;
            };
            if hit_points <= 0
                || collider.max.y - collider.min.y < 500.0
                || chosen
                    .iter()
                    .any(|(_, _, other, _)| (other.x - at.x).hypot(other.z - at.z) < 4_000.0)
            {
                continue;
            }
            let name = range
                .report
                .statics
                .iter()
                .find(|placed| placed.handle == handle)
                .map_or("?", |placed| placed.resource.as_str());
            println!(
                "{preset:?}: building {name} (scenery {index}), {hit_points} hit points, position ({:.0}, {:.0}, {:.0}), box ({:.0}, {:.0}, {:.0}) to ({:.0}, {:.0}, {:.0})",
                at.x,
                at.y,
                at.z,
                collider.min.x,
                collider.min.y,
                collider.min.z,
                collider.max.x,
                collider.max.y,
                collider.max.z
            );
            // A spot that sees it from every one of the ranges, round it.
            'round: for turn in 0..8 {
                #[allow(clippy::cast_precision_loss)]
                let toward = 45.0 * turn as f32;
                let h = toward.to_radians();
                let mut clear = true;
                for d in ranges {
                    let from = at_ground(&range.runtime, at.x - h.sin() * d, at.z - h.cos() * d);
                    range.place_player(from, toward);
                    clear &= match range.runtime.lock_sight_blocked(0, handle) {
                        None => true,
                        Some(SightBlock::Scenery(blocker)) => blocker == index,
                        Some(SightBlock::Floor) => false,
                    };
                }
                if clear {
                    let from = at_ground(
                        &range.runtime,
                        at.x - h.sin() * ranges[0],
                        at.z - h.cos() * ranges[0],
                    );
                    chosen.push((
                        index,
                        handle,
                        at,
                        Line {
                            from,
                            heading: toward,
                        },
                    ));
                    break 'round;
                }
            }
        }
        println!("{preset:?}: {} buildings: {chosen:?}", chosen.len());
        let source = range.runtime.player_shot_source();
        for rule in Rule::ALL {
            rule.apply(&mut range.runtime);
            for d in ranges {
                let mut total = Tally::default();
                for (_, handle, at, line) in &chosen {
                    let h = line.heading.to_radians();
                    let from = at_ground(&range.runtime, at.x - h.sin() * d, at.z - h.cos() * d);
                    let line = Line {
                        from,
                        heading: line.heading,
                    };
                    let slot = i32::from(handle.slot());
                    if let Some(object) = range.runtime.world.statics.get_mut(slot) {
                        object.hit_points = DEEP_HIT_POINTS;
                    }
                    range.rearm();
                    range.place_player(line.from, line.heading);
                    range.runtime.pilots[0].lock = Some(*handle);
                    let hold = MechInput {
                        selected_weapon: Some(LRM20),
                        ..MechInput::default()
                    };
                    let lead = 2 * mercs_sim::target_lock::LOCK_DWELL_TICKS;
                    for _ in 0..lead {
                        range.clear_the_field(line.from, line.heading + 180.0);
                        range.runtime.pilots[0].mech.heading_degrees = line.heading;
                        range.runtime.step(&hold);
                    }
                    range.runtime.random = range.seeds[0].clone();
                    let mut tally = Tally {
                        salvos: 1,
                        locked: u64::from(range.runtime.pilots[0].missile_lock.locked),
                        ..Tally::default()
                    };
                    let mut follow = Follow::default();
                    let mut latched = true;
                    let mut quiet = 0;
                    for tick in 0..4_000 {
                        range.clear_the_field(line.from, line.heading + 180.0);
                        range.runtime.pilots[0].mech.heading_degrees = line.heading;
                        let report = range.runtime.step(&MechInput {
                            fire: tick == 0,
                            ..hold
                        });
                        tally.fired += report.fired;
                        tally.arrived += report.missile_arrivals;
                        tally.duds += report.missile_arrival_duds;
                        tally.crest += report.relief_impacts;
                        // What struck the building is read off its hit
                        // points below; here, everything that stopped a
                        // shot but the relief.
                        tally.other +=
                            report.scenery_impacts + report.ground_impacts - report.relief_impacts;
                        let (live, all) = follow.tick(&range.runtime, source);
                        if live > 0 {
                            latched &= all;
                        }
                        if tick > 300 && live == 0 {
                            quiet += 1;
                            if quiet > SETTLE_TICKS {
                                break;
                            }
                        }
                    }
                    let left = range
                        .runtime
                        .world
                        .statics
                        .get(slot)
                        .map_or(DEEP_HIT_POINTS, |object| object.hit_points);
                    tally.damage = f64::from(DEEP_HIT_POINTS - left);
                    // **An LRM takes one point off a static** (its damage,
                    // truncated, `0x10013010`), so the points are the hits.
                    let hits = u64::try_from(DEEP_HIT_POINTS - left).unwrap_or(0);
                    tally.struck = hits.min(tally.other);
                    tally.other -= tally.struck;
                    tally.expired = tally
                        .fired
                        .saturating_sub(tally.struck + tally.crest + tally.other + tally.duds);
                    tally.latched = u64::from(latched);
                    follow.finish(&mut tally);
                    total += tally;
                }
                #[allow(clippy::cast_possible_truncation)]
                let keys = format!("weapon=lrm20 target=building range={}", (d / 100.0) as i32);
                result("building", preset, rule, &keys, &total);
            }
        }
    }
}

/// **Case 5: the AI's missiles at the player**, per missile, in a held
/// encounter: the player's Mech the owner's Catapult, idle, pinned and too
/// deeply armoured to break; one hostile armed with one launcher, pinned
/// down an open line facing the player, firing as its own rules decide;
/// every other actor disarmed and held behind it. Ten minutes of the
/// mission per launcher and range, from the same saved stream for every
/// rule; with the lock as the actor's pilot rolls it, and with a made lock
/// held (`lock=forced`), so every guided cycle carries the player. **The
/// actor decides when to fire**, so the salvo counts differ between the
/// rules once one shot lands differently (a diverged random stream): read
/// the counts per missile.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_ai_s_missiles_at_the_player() {
    let bytes = archive();
    let seconds = 600;
    for preset in Preset::ALL {
        let mut range = Range::new(&bytes, preset, Some(PLAYER_MECH));
        make_deep(&mut range.runtime.pilots[0].mech);
        range.runtime.pilots[0].mech.slots.clear();
        range.runtime.pilots[0].mech.spec.weapons.clear();
        range.runtime.pilots[0].lock = None;
        let lines = range.open_lines(&[15_000.0, 20_000.0, 30_000.0], 1, Ground::Level);
        let Some(line) = lines.first().copied() else {
            println!("{preset:?}: no open line");
            continue;
        };
        let shooter = range.target_ai;
        range.describe_target("the shooter");
        for (weapon, name, d) in [
            ("lrm20", "LRM20", 20_000.0_f32),
            ("lrm20", "LRM20", 30_000.0),
            ("streak6", "cSSRM6", 15_000.0),
        ] {
            for (forced, rule) in [false, true]
                .into_iter()
                .flat_map(|forced| Rule::ALL.map(|rule| (forced, rule)))
            {
                rule.apply(&mut range.runtime);
                let mount = WeaponMount::ungrouped(class_named(name));
                range.runtime.ai[shooter].mech.spec.weapons = vec![mount];
                range.runtime.ai[shooter].mech.slots = vec![WeaponSlot::new(mount)];
                let at = line.point(&range.runtime, d);
                range.place_player(line.from, line.heading);
                let before = armour(&range.runtime.pilots[0].mech);
                range.runtime.random = range.seeds[0].clone();
                let source = range.runtime.actor_handles[range.runtime.ai[shooter].actor_index]
                    .map_or(u32::MAX, |handle| u32::from(handle.0));
                let mut tally = Tally::default();
                let mut follow = Follow::default();
                let mut guided = 0u64;
                let mut seen_guided: BTreeMap<usize, i32> = BTreeMap::new();
                let away = line.heading;
                for _ in 0..seconds * 181 {
                    // The bystanders beyond the shooter, away from the player.
                    let h = away.to_radians();
                    for (k, handle) in range.others.clone().into_iter().enumerate() {
                        #[allow(clippy::cast_precision_loss)]
                        let back = d + BEHIND + BEHIND_STEP * k as f32;
                        let p = at_ground(
                            &range.runtime,
                            line.from.x + h.sin() * back,
                            line.from.z + h.cos() * back,
                        );
                        range.runtime.place_actor(handle, p);
                    }
                    range.runtime.place_actor(range.target, at);
                    range.place_player(line.from, line.heading);
                    // **A made lock, held**: every guided cycle the actor
                    // opens latches the player, its pilot's roll aside.
                    if forced {
                        range.runtime.ai[shooter].missile_locked = true;
                    }
                    let report = range.runtime.step(&MechInput::default());
                    tally.fired += report.ai_fired;
                    tally.struck += report.impacts
                        - report.ground_impacts
                        - report.scenery_impacts
                        - report.parts_shot
                        - report.missile_arrival_duds;
                    tally.arrived += report.missile_arrivals;
                    tally.duds += report.missile_arrival_duds;
                    tally.crest += report.relief_impacts;
                    tally.other +=
                        report.scenery_impacts + report.ground_impacts - report.relief_impacts;
                    follow.tick(&range.runtime, source);
                    for (slot, shot) in range.runtime.projectiles.live_entries() {
                        if shot.source == source {
                            let first = seen_guided
                                .get(&slot)
                                .is_none_or(|e| shot.elapsed_ticks < *e);
                            if first && shot.target.is_some() {
                                guided += 1;
                            }
                            seen_guided.insert(slot, shot.elapsed_ticks);
                        }
                    }
                }
                let per_cycle =
                    u64::try_from(class_named(name).projectiles_per_cycle.max(1)).unwrap_or(1);
                tally.salvos = tally.fired.div_ceil(per_cycle);
                tally.expired = tally
                    .fired
                    .saturating_sub(tally.struck + tally.crest + tally.other + tally.duds);
                tally.latched = guided;
                tally.damage = before - armour(&range.runtime.pilots[0].mech);
                follow.finish(&mut tally);
                #[allow(clippy::cast_possible_truncation)]
                let keys = format!(
                    "weapon={weapon} target=player range={} lock={} seconds={seconds}",
                    (d / 100.0) as i32,
                    if forced { "forced" } else { "rolled" }
                );
                result("ai", preset, rule, &keys, &tally);
            }
        }
    }
}

/// **The targets' shapes**: each weight's body origin against its hit
/// box, which is what decides whether a seeker steering at the body origin
/// meets a face first or arrives.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_target_weights_measured() {
    let bytes = archive();
    let mut range = Range::new(&bytes, Preset::Enhanced, None);
    for k in 0..range.runtime.ai.len() {
        let actor = &range.runtime.ai[k];
        let mech = &actor.mech;
        let volume = range
            .runtime
            .actor_volumes
            .get(actor.actor_index)
            .copied()
            .flatten();
        println!(
            "{SCENE} actor {} ({}): class {}, {} t, group {}, body origin {:.0} over the feet, volume {volume:?}",
            actor.actor_index,
            range.report.actor_chassis[actor.actor_index],
            mech.spec.actor_class,
            mech.spec.tonnage,
            actor.group,
            mech.spec.vertical_extent - mech.spec.rest_height,
        );
    }
    range.describe_target("the mission's own");
    for (_, configuration, chassis) in WEIGHTS {
        range.stand_in(configuration, chassis);
    }
}

/// **The arrival at the original's own step**: what share of guided shots
/// would come within the metre if the pool moved them as the original does,
/// once a frame by the frame's ticks (the owner's captures average 2.3 to
/// 2.7 ticks a frame; memory note `a-threshold-is-per-update.md`), where
/// this project's mission moves them one tick an update.
///
/// The pool alone, every rule but the sphere's steering at the body origin:
/// each weight's own hit box and body origin (from its model, as the
/// mission measures it), at its four facings; one missile at a time from 24
/// bearings, level from the muzzle's height at the weapon's ranges and, for
/// the LRM, pitched up 20, 30 and 45 degrees from 300 m; aimed at the box's
/// centre. Counted per missile: struck by the sweep, arrived, the floor,
/// expired; under the 16-bit and the 8-bit laws, a step of 1, 2, 3 ticks and
/// 2 and 3 alternating.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_arrival_at_the_original_s_step() {
    use mercs_sim::projectiles::{Aim, GROUND_TARGET, ProjectilePool, Spawn, SpawnOutcome, Target};
    let bytes = archive();
    let mut range = Range::new(&bytes, Preset::Enhanced, None);
    let lrm = class_named("LRM20");
    let streak = class_named("cSSRM6");
    let steps: [(&str, &[u32]); 4] = [("1", &[1]), ("2", &[2]), ("3", &[3]), ("2.5", &[2, 3])];
    for (weight, configuration, chassis) in WEIGHTS {
        range.stand_in(configuration, chassis);
        let k = range.target_ai;
        let mech = &range.runtime.ai[k].mech;
        let lift = mech.spec.vertical_extent - mech.spec.rest_height;
        let volume = range
            .runtime
            .actor_volumes
            .get(range.runtime.ai[k].actor_index)
            .copied()
            .flatten()
            .expect("the target's volume");
        let origin = Vector3 {
            x: 0.0,
            y: lift,
            z: 0.0,
        };
        for (weapon, class, shots) in [
            (
                "lrm20",
                lrm,
                vec![
                    (20_000.0_f32, 0.0_f32),
                    (40_000.0, 0.0),
                    (60_000.0, 0.0),
                    (30_000.0, 20.0),
                    (30_000.0, 30.0),
                    (30_000.0, 45.0),
                ],
            ),
            (
                "streak6",
                streak,
                vec![(9_000.0, 0.0), (18_000.0, 0.0), (26_000.0, 0.0)],
            ),
        ] {
            for law in [SeekerLaw::SixteenBit, SeekerLaw::EightBit] {
                for (step, deltas) in steps {
                    let (mut fired, mut struck, mut arrived, mut floor, mut expired) =
                        (0u64, 0u64, 0u64, 0u64, 0u64);
                    for facing in FACINGS {
                        let target: Target = volume.in_world(
                            9,
                            Vector3 {
                                x: 0.0,
                                y: 0.0,
                                z: 0.0,
                            },
                            facing,
                            0.0,
                        );
                        let centre = Vector3 {
                            x: (target.min.x + target.max.x) / 2.0,
                            y: (target.min.y + target.max.y) / 2.0,
                            z: (target.min.z + target.max.z) / 2.0,
                        };
                        for (distance, loft) in &shots {
                            for bearing in 0..24 {
                                #[allow(clippy::cast_precision_loss)]
                                let b = (15.0 * bearing as f32).to_radians();
                                let from = Vector3 {
                                    x: b.sin() * distance,
                                    y: 800.0,
                                    z: b.cos() * distance,
                                };
                                let (dx, dy, dz) =
                                    (centre.x - from.x, centre.y - from.y, centre.z - from.z);
                                let flat = (dx * dx + dz * dz).sqrt();
                                let pitch = dy.atan2(flat) + loft.to_radians();
                                let (ux, uz) = (dx / flat, dz / flat);
                                let speed = class.projectile_speed;
                                let velocity = Vector3 {
                                    x: ux * pitch.cos() * speed,
                                    y: pitch.sin() * speed,
                                    z: uz * pitch.cos() * speed,
                                };
                                let mut pool = ProjectilePool::new();
                                pool.seeker_law = law;
                                let outcome = pool.spawn(Spawn {
                                    position: from,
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
                                    lifetime_ticks: class.lifetime_ticks,
                                    cadence_remainder: 0,
                                    weapon_type: class.weapon_type,
                                    streak: false,
                                    carries_light: false,
                                    target: Some(9),
                                });
                                assert!(matches!(outcome, SpawnOutcome::Created(_)), "{outcome:?}");
                                fired += 1;
                                let point = |_: u32| Some(origin);
                                let mut update = 0usize;
                                while pool.live() > 0 {
                                    let delta = deltas[update % deltas.len()];
                                    update += 1;
                                    let report = pool.update_aimed(
                                        delta,
                                        &[target],
                                        &[],
                                        None,
                                        Aim::Position(&point),
                                    );
                                    expired += report.expired as u64;
                                    for impact in &report.impacts {
                                        if impact.target == GROUND_TARGET {
                                            floor += 1;
                                        } else if impact.arrival {
                                            arrived += 1;
                                        } else {
                                            struck += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    println!(
                        "MC7 step enhanced original weapon={weapon} weight={weight} law={} step={step} fired={fired} struck={struck} arrived={arrived} floor={floor} expired={expired}",
                        match law {
                            SeekerLaw::SixteenBit => "16-bit",
                            SeekerLaw::EightBit => "8-bit",
                        },
                    );
                }
            }
        }
    }
}

/// **Case 7 (round nine's missile-hang): Streaks at a target that crosses
/// the line**, the owner's "Streak SRMs will sometimes sit still in space
/// after having just missed a target for multiple seconds before
/// disappearing". The target is pinned for the lock and then walked across
/// the shooter's line at `speed` units a tick (8 is a medium Mech at about
/// 58 km/h, 15 a light one at full run), facing its way; every missile is
/// followed to its end, and the first that hovers in each salvo is traced
/// (`MC7 trace`). Both presets, each under both aims (its own and the
/// other's), so the count says which the hover follows.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn streaks_at_a_crossing_target() {
    crossing(|_| MissileLetGo::Crawl);
}

/// **Case 7 again under each preset's own `RULE` 94** (round nine's
/// missile-let-go, the owner's "a miss lets go"): Classic's column keeps
/// both builds' crawl, so its lines are case 7's to the missile;
/// Enhanced's lets go, and its lines add how many missiles let go, how many
/// of those flew on to the end of their life, how many were already slow,
/// and the ticks and metres they flew straight. [`streaks_at_a_crossing_target`]
/// is the control: every preset under the crawl.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn streaks_let_go_at_a_crossing_target() {
    crossing(|preset| match preset {
        Preset::Classic => MissileLetGo::Crawl,
        Preset::Enhanced => MissileLetGo::LetGo,
    });
}

/// Case 7's body, every missile under `let_go`'s rule for its preset.
fn crossing(let_go: impl Fn(Preset) -> MissileLetGo) {
    let bytes = archive();
    let ranges = [6_000.0_f32, 12_000.0, 20_000.0];
    let speeds = [0.0_f32, 8.0, 15.0];
    for preset in Preset::ALL {
        let mut range = Range::new(&bytes, preset, None);
        range.runtime.missile_let_go = let_go(preset);
        println!(
            "{preset:?}: missile let-go {:?}",
            range.runtime.missile_let_go
        );
        let lines = range.open_lines(&ranges, 2, Ground::Level);
        println!("{preset:?}: {} open lines: {lines:?}", lines.len());
        assert!(!lines.is_empty(), "a line in the open");
        range.trace = true;
        for (weight, configuration, chassis) in [WEIGHTS[0], WEIGHTS[1]] {
            range.stand_in(configuration, chassis);
            for rule in [Rule::Original, Rule::Sphere] {
                rule.apply(&mut range.runtime);
                for (weapon, slot) in [("streak6", STREAK6), ("streak2", STREAK2)] {
                    for d in ranges {
                        for speed in speeds {
                            let mut tally = Tally::default();
                            for side in [1.0_f32, -1.0] {
                                for line in &lines {
                                    let h = line.heading.to_radians();
                                    range.drift = Vector3 {
                                        x: side * speed * h.cos(),
                                        y: 0.0,
                                        z: -side * speed * h.sin(),
                                    };
                                    let at = line.point(&range.runtime, d);
                                    let heading = (line.heading + side * 90.0).rem_euclid(360.0);
                                    tally += range.salvo(*line, at, heading, None, slot, 0.0, 0, 0);
                                }
                            }
                            range.drift = Vector3::default();
                            #[allow(clippy::cast_possible_truncation)]
                            let keys = format!(
                                "weapon={weapon} weight={weight} range={} speed={speed:.0}",
                                (d / 100.0) as i32
                            );
                            result("crossing", preset, rule, &keys, &tally);
                        }
                    }
                }
            }
        }
    }
}
