//! A thirty-minute soak of one original mission's state, at the fixed step.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration soak:: -- --ignored --nocapture
//! ```
//!
//! This is the M4 gate's **stability** criterion, and it is deliberately narrower
//! than the gate's wording. What it is:
//!
//! - a real mission's groups, assembled and placed from original assets;
//! - a real `MTBL` mission table driving the mission clock and star aggregation;
//! - a player Mech built from an original `MEK` and its authored chassis;
//! - the projectile pool firing and landing damage;
//! - stepped 327,630 times, which is thirty minutes at 5,494 µs a tick;
//! - checked for determinism and for every bound that could drift.
//!
//! What it is **not**: a playable client, a renderer, or a mission anyone won. It
//! runs the kernels the slice is made of for the gate's duration and reports the
//! invariants that held. Soak evidence comes from the client's own logging rather
//! than from telemetry captures — the capture instrument's buffer is roughly a
//! third of thirty minutes — and this is that logging.
//!
//! Projectile speed **is** recovered now — weapon record `+0x3C` — so this test
//! no longer chooses one; the shot carries its own velocity. What still stands in
//! is the binding from a chassis's weapon codes to the compiled catalog, and the
//! shape of the hit test. A soak is not a place to settle either.

use crate::common::archive_if_set;
use mercs_app::clock::StepAccumulator;
use mercs_app::geometry::measure_actors;
use mercs_app::input::ActionState;
use mercs_app::replay::Recorder;
use mercs_app::runner::{self, Simulation};
use mercs_app::world;
use mercs_assets::groups::{self, GroupAssembly};
use mercs_assets::mission_runtime;
use mercs_sim::ai::{TargetFamily, TargetHandle};
use mercs_sim::mech::MechInput;
use mercs_sim::mission::TargetOutcome;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::movement::Vector3;
use mercs_sim::objectives::{self};
use mercs_sim::projectiles::POOL_CAPACITY;
use mercs_sim::sensors::ContactFlags;
use mercs_sim::weapons::WeaponClass;

/// Thirty minutes at the fixed step, derived from the step rather than restated,
/// so the two cannot disagree.
const SOAK_TICKS: u64 = (30 * 60 * 1_000_000) / mercs_app::SIMULATION_STEP_MICROSECONDS;

/// **The soak's anchor**, the fingerprint the thirty-minute run must print.
///
/// Until 2026-09-24 nothing asserted it: the test compared a run only with
/// itself, and the anchor lived in the handovers, so an unintended move was
/// silent unless someone read stdout. The fingerprint is **meant** to move
/// when a rule changes. When it does, change this constant in the same
/// commit and add a line below with the date and why; a move nobody can
/// explain is the thing this catches.
///
/// - `0x7ad0bacf2d499445`, 2026-09-12: the include transform. Later anchors
///   (`0xb388…`, then `0x15d1de5f78d425df` by 2026-09-22) moved without a
///   pinned record; the handovers of those days carry them.
/// - `0x34f2504efea29458`, 2026-09-23 (`662db06`): the reactive search's
///   active resolver handle, so wingmen and enemy groups engage.
/// - `0x8253d5c6f34217da`, 2026-10-19 (wave 5's V11, `RULE` version 36): a
///   splash measured from the object's origin, as both builds measure it, so
///   the AI's impacts on the player's Timber Wolf splash it; the splash
///   centre alone moves it (`MERCS_SOAK_SPLASH_CENTRE=position` prints the
///   anchor before, `MERCS_SOAK_WRECK_BURN=at-death` alone this one).
/// - `0x7f6202edb456bef7`, 2026-10-19 (wave 5's D6, `RULE` version 39, a
///   placeholder): the original's difficulty at MEDIUM, the player's Timber
///   Wolf spawning with four times its front and rear armour and the AI's
///   three times. He lives longer under the AI's fire: 39 shots of his own
///   against 19, 180 AI shots against 34, 47 impacts on rear armour against
///   4, destroyed either way. `MERCS_SOAK_DIFFICULTY=none` prints the
///   anchor before.
/// - `0xd6e4b94567691382`, 2026-10-20 (wave 5's G9, `RULE` version 43, a
///   placeholder): every AI actor on its map's gravity and climb divisor,
///   as both builds give every actor. lut4's gravity is 1.0, so what moves
///   it is the climb divisor: `LUT4PLT1` authors 50,000 against the
///   compiled 100,000, which halves an AI jump's terminal climb. 165 AI
///   shots against 180, 37 of the player's against 39, 43 impacts on rear
///   armour against 47, destroyed either way.
///   `MERCS_SOAK_ACTOR_GRAVITY=standard` prints the anchor before, and so
///   does `MERCS_SOAK_ACTOR_CLIMB=compiled` (the map's gravity, the
///   compiled climb divisor).
///
/// G10 (`RULE` version 46, a placeholder: spawns set on their ground) leaves
/// it, 2026-10-20: lut4's eleven raised AI spawns (eight 50 m up, three
/// Elementals 30, 14.5 and 1.6 m) land under the drop on ticks 64 to 575,
/// before any start-up has finished (six to eight seconds), and every
/// counter the run prints is the same either way;
/// `MERCS_SOAK_SPAWN_DROP=fall` is the control.
///
/// - `0x59a0704d2ca632d2`, 2026-10-23 (wave 5's R14, `RULE` version 64, a
///   placeholder): every formation member at its authored side and heading,
///   the slot taken into the scene's frame with its marker, as both builds
///   place it. Seven of lut4's twelve stand elsewhere at the start, each
///   facing half a turn from before: the Mad Cat's two Lokis and the
///   Masakari's two Cauldron-Borns 240 m from where the misread put them
///   (each slot's 120 m mirrored across its group's facing), the Ryoken's
///   Vulture 240 m, two of the three Elementals 170 and 340 m
///   (`corpus_mission_groups::the_formation_mirror_census`). 145 AI shots
///   against 165, 39 of the player's against 37, 30 impacts on rear armour
///   against 43, destroyed either way. `MERCS_SOAK_FORMATION_FRAME=before`
///   prints the anchor before.
const ANCHOR_FINGERPRINT: u64 = 0x59a0_704d_2ca6_32d2;

/// The soak's difficulty: MEDIUM, or `MERCS_SOAK_DIFFICULTY` (`none`,
/// `easy`, `hard`) for a diagnostic.
fn soak_difficulty() -> Option<mercs_sim::difficulty::Difficulty> {
    use mercs_sim::difficulty::Difficulty;
    match std::env::var("MERCS_SOAK_DIFFICULTY").as_deref() {
        Ok("none") => None,
        Ok("easy") => Some(Difficulty::Easy),
        Ok("hard") => Some(Difficulty::Hard),
        _ => Some(Difficulty::Medium),
    }
}

/// Radius of the stand-in target the soak fires at.
///
/// Generous on purpose: **the shape of the projectile hit test is not recovered**,
/// only what happens on a valid impact, so a tight radius would be inventing the
/// geometry. `render_cockpit` uses the same figure for the same reason.
const STAND_IN_TARGET_RADIUS: f32 = 3_000.0;

/// The player's actor id, kept apart from every target's so the sweep does not
/// exclude the shots it fires.
const PLAYER_ACTOR: u32 = 0;

/// Damage a placed actor absorbs before the harness marks it destroyed.
///
/// **Not recovered.** Actor structure comes from the chassis each spawn names, and
/// this soak builds one Mech rather than twelve. The threshold stands in so a
/// destruction objective can resolve; it is not a claim about Mech durability.
const ACTOR_DESTRUCTION_THRESHOLD: f32 = 40.0;

/// How far ahead of the Mech the stand-in target sits. Far enough that a
/// projectile spends several ticks in flight, so the sweep is exercised rather
/// than a spawn landing on the frame it was created.
const STAND_IN_TARGET_RANGE: f32 = 10_000.0;

/// The chassis's own weapons, from the compiled catalog.
///
/// **No longer a stand-in.** This carried one representative energy weapon for
/// every class while binding the authored codes to the catalog was outstanding.
/// It is bound, so the soak now fights with the loadouts the archive authors —
/// which is the point of a regression instrument built on an original mission.
fn stand_in_catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The soak's harness around a [`MissionRuntime`].
///
/// The mission state itself moved to `mercs_sim::mission_runtime` under
/// [ADR 0009](../../../docs/decisions/0009-mission-aggregate-ownership.md). What
/// stays here is what a soak owns and a mission does not: a scripted pilot, and
/// the measurements the gate reports.
struct MissionSoak {
    runtime: MissionRuntime,
    /// The scripted pilot's intent, carried across steps because the script sets
    /// six of its fields and leaves the rest as `build` left them.
    ///
    /// **This is the controller seam.** A human's `ActionState` arrives at exactly
    /// this point; the soak simply supplies a script instead, which is why the run
    /// is reproducible.
    input: MechInput,
    /// Objectives the mission recorded as complete, and stars that became terminal.
    completed: u64,
    stars_resolved: u64,
    /// Highest live projectile count the run reached, against the pool's 255.
    peak_projectiles: usize,
    /// Projectile-ticks spent steering at a latched target, and shots the
    /// seeker's arrival took (`MissionRuntime::missile_aim`): whether the
    /// run reaches the missiles' aim rule at all.
    guided_ticks: u64,
    arrivals: u64,
    /// Effects that were spawned, and spawns the world had no appearance for.
    ///
    /// **Not folded into the fingerprint**, on the rule that keeps the effect
    /// pool out of it. They are reported so that binding the pool from the
    /// world is a visible change rather than a silent one: an index the scene
    /// bound nothing to can never spawn, and nine of the thirty-six are in
    /// that state on shipped data.
    effects_spawned: u64,
    effects_unbound: u64,
    /// Highest heat the run reached. The end-of-run value says only that the Mech
    /// cooled down, which it always does.
    peak_heat: f32,
    /// Times thermal shutdown engaged, so the gate can see the heat model reached
    /// its thresholds rather than merely accumulating.
    shutdowns: u64,
    was_shut_down: bool,
    fired: u64,
    /// Aim rays cast over the run; see `StepReport::aim_casts`.
    aim_casts: u64,
    /// Alpha-strike selections over the run; see `StepReport::alpha_strikes`.
    alpha_strikes: u64,
    /// Manoeuvre steps over the run, per arm, and how many of them declined to
    /// write a drive.
    ///
    /// **Not folded into the fingerprint** — it is a census of what the AI
    /// chose, not a fact about the world — but printed, because *does this soak
    /// exercise that arm at all* is otherwise a question only a fresh
    /// instrument can answer. See `manoeuvre_diagnostic`.
    manoeuvre_steps: [u64; mercs_sim::manoeuvre::ARM_COUNT],
    manoeuvre_holds: u64,
    /// Patrol legs and returns over the run, the other arm whose substance is
    /// what it does *instead of* ending. Printed beside the census for the same
    /// reason and folded into nothing.
    manoeuvre_patrol: (u64, u64),
    /// The last resort's ledger over the run: opportunities, withdrawals,
    /// suicide runs, and Mechs their own arm destroyed.
    ///
    /// **The soak is the only instrument long enough to see this.** A Mech has
    /// to run dry before the block is reached at all, which a twenty-thousand
    /// tick diagnostic never manages.
    manoeuvre_last_resort: (u64, u64, u64, u64),
    /// Shots the AI's actors fired, kept apart from the player's so the reported
    /// figure still means what it says.
    ai_fired: u64,
    /// Impacts that met **rear** armour, which is much thinner than front. Nonzero
    /// is the evidence that facing is computed rather than assumed frontal.
    rear_hits: u64,
    /// Spawns the pool refused. The pool refuses rather than growing, so this is
    /// the pressure the run put on it.
    refused_spawns: u64,
    landed: u64,
    /// Of `landed`, the ones that stopped on a building rather than a Mech.
    stopped_by_the_world: u64,
    /// Static objects whose hit points a shot, a splash or a collision took
    /// to zero, blown up and removed; see `MissionRuntime::damage_static`.
    objects_destroyed: u64,
    /// How many static objects stood behind a collider with hit points to
    /// lose when the run began.
    destructible_at_start: usize,
    /// Every AI state any actor was in at any point, in state order.
    ///
    /// The single most useful thing to know about a wired state machine: an actor
    /// that never left the state it spawned in is a mission whose orders never
    /// arrived, and a shot count cannot tell the two apart.
    states_visited: std::collections::BTreeSet<&'static str>,
}

/// A state's diagnostic name, as the original's own transition logger indexes them.
fn state_name(state: i16) -> &'static str {
    match mercs_sim::ai::AiState::from_legacy(state as u16) {
        Some(mercs_sim::ai::AiState::Idle) => "idle",
        Some(mercs_sim::ai::AiState::Avoid) => "avoid",
        Some(mercs_sim::ai::AiState::Target) => "target",
        Some(mercs_sim::ai::AiState::Attack) => "attack",
        Some(mercs_sim::ai::AiState::Flee) => "flee",
        Some(mercs_sim::ai::AiState::Follow) => "follow",
        Some(mercs_sim::ai::AiState::Recon) => "recon",
        Some(mercs_sim::ai::AiState::Patrol) => "patrol",
        Some(mercs_sim::ai::AiState::GoDirect) => "go-direct",
        Some(mercs_sim::ai::AiState::Rest) => "rest",
        Some(mercs_sim::ai::AiState::Shutdown) => "shutdown",
        Some(mercs_sim::ai::AiState::Dead) => "dead",
        Some(mercs_sim::ai::AiState::Unassigned) => "unassigned",
        None => "unnamed",
    }
}

impl MissionSoak {
    /// The soak's stand-in quantities.
    ///
    /// **This is why the run's 1,150 of 1,150 is a harness figure.** It is also
    /// why an intermediate measurement of 731 was meaningless: that was taken
    /// while the Mech was 6.4× too fast and was dragging the stand-in target away
    /// faster than its own shots could follow. See reference run 0004.
    fn stand_ins() -> StandIns {
        StandIns {
            target_radius: STAND_IN_TARGET_RADIUS,
            target_range: STAND_IN_TARGET_RANGE,
            destruction_threshold: ACTOR_DESTRUCTION_THRESHOLD,
            player_actor: PLAYER_ACTOR,
            // **A fallback now, not the muzzle.** Every actor's shots leave from
            // the fire origin its own chassis authors for the body location the
            // weapon is mounted in; this is what is left for an actor whose chassis
            // authors none, and on this mission nothing takes it. A shot leaving an
            // actor's feet is a shot travelling along the ground, so it is not zero.
            muzzle_height: 800.0,
            // **No phantom, for the same reason the client has none.** It exists so
            // a harness with no opposition still runs the damage path; this one has
            // eleven actors with measured hit boxes. Left on it is a thirty-metre
            // cube a hundred metres in front of the player, and it was absorbing the
            // AI's fire as well as the player's — which is the harness measuring
            // itself rather than the mission.
            stand_in_actor: None,
            // **Off in the soak, on in the client**, and deliberately not the same
            // choice. The soak is a regression instrument, and the obstacle probe is
            // the least recovered part of the AI — what it hits and what it dismisses
            // are both this project's answers. Leaving it out keeps the fingerprint
            // measuring recovered behaviour rather than a choice that will change.
            // Not recovered; the field the selection reads is not populated here.
            // `false` suppresses manoeuvre 5 rather than inventing a jump.
            // Off; the recovered yaw is 28,800 times full deflection against an
            // unclamped consumer, and the arm is gated behind a field nothing writes.
            ai_circle_strafe: false,
            // The shipped setting: a leg holds once and goes the second
            // time. See ADR 0013.
            leg_loss: mercs_sim::mission_runtime::LegLoss::TwoStage,
            facing_heading: mercs_sim::mission_runtime::FacingHeading::Torso,
            // The archive's own numbers: a test measures what it
            // authored, not the shipped balance. See ADR 0014.
            durability_scale: 1.0,
            // **The original's difficulty at its shipped level** (D6, `RULE`
            // version 39): the player x4, the friendly x3, the opposing x3 on
            // front and rear armour. `MERCS_SOAK_DIFFICULTY=none` flies this
            // project's rule before it, `easy` and `hard` the other two.
            difficulty: soak_difficulty(),
            place_player_at_spawn: false,
            spawn_fall_is_harmless: false,
            // **The shipped setting**, as the leg rule above is: a volley
            // converges on what the crosshair is over. This is a change to
            // where shots land, so it moves the fingerprint and is meant to.
            // See ADR 0018.
            convergence: mercs_sim::convergence::Convergence::Converged,
            convergence_minimum: mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE,
            heat_override_penalty: mercs_sim::mission_runtime::HeatOverridePenalty::CentreTorso,
            heat_override_share: mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE,
            ai_needs_line_of_fire: false,
            ai_clears_wrecks: false,
            flyers_give_way: false,
            ground_relief: false,
            reticle_takes_first_press: false,
            lock_with_any_launcher: false,
            lock_needs_sight: false,
            narc_plants_beacon: true,
            group_volleys: true,
        }
    }
}

/// One closure's resources, as `(authored name, bytes)` in ingest order.
type Closure = Vec<(String, Vec<u8>)>;

impl Simulation for MissionSoak {
    fn step(&mut self, actions: &ActionState) {
        // A scripted pilot rather than a random one: the soak must be
        // reproducible, and a seeded generator would add a second thing to keep
        // deterministic for no gain. Throttle and steering swing slowly so the
        // ramps, the heat model and the jump timer all stay exercised, and firing
        // is held long enough to reach thermal shutdown and recover from it.
        let tick = self.runtime.tick;
        let phase = (tick % 3_600) as f32 / 3_600.0;
        self.input.throttle = actions.throttle * 0.5 + (phase * std::f32::consts::TAU).sin() * 0.5;
        self.input.turn = (phase * std::f32::consts::TAU * 3.0).cos();
        self.input.jump = tick % 1_800 < 60;
        self.input.torso_pan = (phase * std::f32::consts::TAU * 5.0).sin() * 55.0;
        self.input.selected_weapon = Some(0);
        self.input.fire = tick % 900 < 600;

        let report = self.runtime.step(&self.input);

        self.fired += report.fired;
        self.aim_casts += report.aim_casts;
        self.alpha_strikes += report.alpha_strikes;
        for (arm, count) in report.manoeuvre_steps.iter().enumerate() {
            self.manoeuvre_steps[arm] += count;
        }
        self.manoeuvre_holds += report.manoeuvre_drives_held;
        self.manoeuvre_patrol.0 += report.manoeuvre_patrol_legs;
        self.manoeuvre_patrol.1 += report.manoeuvre_patrol_returns;
        self.manoeuvre_last_resort.0 += report.manoeuvre_last_resorts;
        self.manoeuvre_last_resort.1 += report.manoeuvre_withdrawals;
        self.manoeuvre_last_resort.2 += report.manoeuvre_suicide_runs;
        self.manoeuvre_last_resort.3 += report.self_destructs;
        self.ai_fired += report.ai_fired;
        self.rear_hits += report.rear_hits;
        self.refused_spawns += report.refused_spawns;
        self.effects_spawned += report.effects_spawned;
        self.effects_unbound += report.effects_unbound;
        self.landed += report.impacts;
        self.stopped_by_the_world += report.scenery_impacts;
        self.objects_destroyed += report.scenery_destroyed;
        for actor in &self.runtime.ai {
            self.states_visited.insert(state_name(actor.state()));
        }
        self.peak_projectiles = self.peak_projectiles.max(report.live_projectiles);
        self.guided_ticks += self
            .runtime
            .projectiles
            .iter()
            .filter(|shot| shot.target.is_some())
            .count() as u64;
        self.arrivals += report.missile_arrivals;
        self.peak_heat = self.peak_heat.max(self.runtime.pilots[0].mech.heat.current);
        if report.shut_down && !self.was_shut_down {
            self.shutdowns += 1;
        }
        self.was_shut_down = report.shut_down;
        self.completed += report.completed;
        self.stars_resolved += report.stars_completed;
    }

    fn fingerprint(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut fold = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(0x100_0000_01b3);
        };
        // The fold order is load-bearing: ADR 0009 rests on this fingerprint
        // being bit-identical across the move to `MissionRuntime`, so the values
        // and their order are exactly what they were before it.
        fold(self.runtime.tick as u64);
        fold(u64::from(self.runtime.pilots[0].mech.position.x.to_bits()));
        fold(u64::from(self.runtime.pilots[0].mech.position.z.to_bits()));
        fold(u64::from(
            self.runtime.pilots[0].mech.heat.current.to_bits(),
        ));
        fold(self.runtime.projectiles.live() as u64);
        fold(self.landed);
        // `stopped_by_the_world` is deliberately **not** folded: it is a report of
        // what happened, not a state the mission carries, and folding it would
        // make every previously published fingerprint incomparable.
        fold(self.refused_spawns);
        fold(self.fired);
        fold(u64::from(self.peak_heat.to_bits()));
        fold(self.shutdowns);
        fold(u64::from(self.runtime.aim.x.to_bits()));
        fold(u64::from(self.runtime.aim.z.to_bits()));
        fold(u64::from(self.runtime.mission.complete()));
        for actor in &self.runtime.actors {
            fold(u64::from(actor.x.to_bits()));
            fold(u64::from(actor.z.to_bits()));
            fold(u64::from(actor.heading_degrees.to_bits()));
        }
        hash
    }
}

/// Build the soak's starting state from original assets.
fn build(bytes: &[u8]) -> (String, MissionSoak, GroupAssembly) {
    let resources = mission_runtime::bwd_resources(bytes);

    // The scene with the most members standing in resolved multi-member groups,
    // so the soak carries a real lance rather than a lone actor. **This is the
    // soak's own reason**, which is why `mission_runtime::assemble` does not
    // choose a mission and this does.
    let mut best: Option<(String, GroupAssembly, Closure, usize)> = None;
    for name in mission_runtime::mission_scenes(&resources) {
        let closure = mission_runtime::closure_of(&resources, &name);
        let assembly = groups::assemble(&closure, |_| None);
        let score: usize = assembly
            .groups
            .iter()
            .filter(|group| group.members.len() > 1 && group.formation.is_some())
            .map(|group| group.members.len())
            .sum();
        if score > best.as_ref().map_or(0, |(_, _, _, s)| *s) {
            best = Some((name, assembly, closure, score));
        }
    }
    let (scene, mut assembly, closure, _) = best.expect("a scene with a populated group");
    // `MERCS_SOAK_FORMATION_FRAME=before` places every formation member as
    // before `RULE` version 64 (R14), the slot unconverted: the control.
    if std::env::var("MERCS_SOAK_FORMATION_FRAME").is_ok_and(|v| v == "before") {
        assembly.formation_frame = mercs_sim::formation::FormationFrame::Unconverted;
    }

    // Everything from here is `mercs_assets::mission_runtime::assemble`, under
    // ADR 0009. What stays in this test is choosing *which* scene, above, and
    // reporting what assembly found, below — a soak's reasons, not general ones.
    let (mut runtime, report) = mission_runtime::assemble(
        bytes,
        &closure,
        &assembly,
        &stand_in_catalog,
        MissionSoak::stand_ins(),
    )
    .expect("a spawn should name a buildable Mech");

    // **Every actor is hit in its own chassis box and fires from its own barrels.**
    // Neither is a soak choice: both shapes are recovered and both are in the
    // archive the soak is already reading, so a fallback cube or a shared muzzle
    // height would be measuring a fight no player has. Each moved the fingerprint
    // when it went in.
    measure_actors(bytes, &mut runtime, &report);
    println!(
        "hit volumes: {} of {} actors measured from their chassis, fire origins: {}",
        runtime.actor_volumes.iter().flatten().count(),
        runtime.actor_volumes.len(),
        runtime.actor_muzzles.iter().flatten().count()
    );

    // **And every actor stands on the mission's own world**, on the same argument
    // as the two above: the support query is recovered, its input is in the
    // archive this test already reads, and a soak run on a flat plane where the
    // mission has ground is measuring a fight no player has. It moved the
    // fingerprint when it went in, which is the expected shape — an actor that
    // stands 900 units higher shoots from 900 units higher.
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    // **The rules before `RULE` version 36, one at a time, for a diagnostic**
    // (V11): `MERCS_SOAK_SPLASH_CENTRE=position` measures a splash from the
    // actor's position, `MERCS_SOAK_WRECK_BURN=at-death` leaves a wreck's fire
    // where the death lit it, so a moved fingerprint can be put down to one.
    if std::env::var("MERCS_SOAK_SPLASH_CENTRE").is_ok_and(|v| v == "position") {
        runtime.splash_centre = mercs_sim::splash_centre::SplashCentre::Position;
    }
    if std::env::var("MERCS_SOAK_WRECK_BURN").is_ok_and(|v| v == "at-death") {
        runtime.wreck_burn = mercs_sim::wreck_burn::WreckBurn::AtDeath;
    }
    // **And before `RULE` version 43** (G9): `MERCS_SOAK_ACTOR_GRAVITY=standard`
    // leaves every AI actor on the compiled 1.0, as this project ran them.
    if std::env::var("MERCS_SOAK_ACTOR_GRAVITY").is_ok_and(|v| v == "standard") {
        runtime.actor_gravity = mercs_sim::actor_gravity::ActorGravity::Standard;
    }
    // `MERCS_SOAK_ACTOR_CLIMB=compiled` hands them the map's gravity with the
    // compiled climb divisor, so a move can be put down to one half.
    if std::env::var("MERCS_SOAK_ACTOR_CLIMB").is_ok_and(|v| v == "compiled") {
        runtime.climb_divisor = mercs_sim::movement::CLIMB_CORRECTION_DIVISOR;
    }
    // **And before `RULE` version 46** (G10): `MERCS_SOAK_SPAWN_DROP=fall`
    // leaves every spawn at its marker's height to fall, both builds' drop.
    if std::env::var("MERCS_SOAK_SPAWN_DROP").is_ok_and(|v| v == "fall") {
        runtime.spawn_drop = mercs_sim::spawn_drop::SpawnDrop::Fall;
    }
    // **R11's three rules** (`RULE` 54 and 56), a diagnostic: the soak runs the
    // runtime's default, both builds' turn toward a new obstacle's centre
    // and hand-back and the authored start; `MERCS_SOAK_AI_SIDE=clear`,
    // `MERCS_SOAK_AI_HOLD=held` and `MERCS_SOAK_SPAWN_PLACEMENT=beside` take
    // the flights' corrections.
    if std::env::var("MERCS_SOAK_AI_SIDE").is_ok_and(|v| v == "clear") {
        runtime.relief_ai.obstacle_side =
            mercs_sim::mission_runtime::steer_round::ObstacleSide::Clear;
    }
    if std::env::var("MERCS_SOAK_AI_HOLD").is_ok_and(|v| v == "held") {
        runtime.relief_ai.hold = mercs_sim::mission_runtime::steer_round::AiHold::Held;
    }
    if std::env::var("MERCS_SOAK_AI_REACH").is_ok_and(|v| v == "short") {
        runtime.relief_ai.reach =
            mercs_sim::mission_runtime::steer_round::AiReach::PastSizeWhereShort;
    }
    if std::env::var("MERCS_SOAK_SPAWN_PLACEMENT").is_ok_and(|v| v == "beside") {
        runtime.spawn_placement = mercs_sim::spawn_beside::SpawnPlacement::Beside;
    }
    println!(
        "splash centre {:?}, wreck burn {:?}, difficulty {:?}, actor gravity {:?} (the map's {:.2}), spawn drop {:?}, AI side {:?}, spawn placement {:?}",
        runtime.splash_centre,
        runtime.wreck_burn,
        runtime.stand_ins().difficulty,
        runtime.actor_gravity,
        runtime.gravity.multiplier(),
        runtime.spawn_drop,
        runtime.relief_ai.obstacle_side,
        runtime.spawn_placement
    );
    // The splash centre's census (a diagnostic: it reads, never moves, the
    // fight), so a moved fingerprint can be counted per opportunity.
    runtime.splash_census = Some(mercs_sim::splash_centre::SplashCensus::default());
    println!(
        "support: {} boxes and {} polygons, {} colliders, under {} drawn triangles",
        runtime.support.boxes().len(),
        runtime.support.polygons().len(),
        runtime.scenery.len(),
        scene_world.triangles.len()
    );

    println!(
        "mission from {} tables: {} stars, report clean {}",
        report.tables, report.stars, report.tables_clean
    );
    println!(
        "world: {} markers, {} actors, {} refused, {} unplaced",
        report.markers_live, report.actors_live, report.refused, report.unplaced
    );
    println!(
        "{} handles bound across every objective",
        report.bound_handles
    );
    println!(
        "{} of {} stars have a resolvable formation anchor",
        report.anchors_resolved, report.stars
    );
    println!(
        "player Mech {} from configuration {}",
        report.player_chassis, report.player_configuration
    );
    println!("the player's star is group {}", report.player_group);

    // Forward along +Z before the first shot sets it. Stated here rather than
    // defaulted inside the runtime, because it is the soak's choice of where an
    // unaimed stand-in target sits, not a property of a mission.
    runtime.aim = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };
    // `MERCS_SOAK_PLAYER_ATTACK=aimed`: the stand-in before `RULE` 71 (R19),
    // the control for the anchor before.
    if std::env::var("MERCS_SOAK_PLAYER_ATTACK").is_ok_and(|v| v == "aimed") {
        runtime.player_attack = mercs_sim::player_attack::PlayerAttack::Aimed;
    }
    // `MERCS_SOAK_ENTRY_FLAGS=before`: the state entry's order flags as
    // before `RULE` 77 (R19s), the control for the anchor before.
    if std::env::var("MERCS_SOAK_ENTRY_FLAGS").is_ok_and(|v| v == "before") {
        runtime.entry_flags = mercs_sim::entry_flags::EntryFlags::Before;
    }
    let destructible_at_start = runtime
        .scenery_statics
        .iter()
        .flatten()
        .filter(|link| {
            runtime
                .world
                .statics
                .get(i32::from(link.handle.slot()))
                .is_some_and(|object| object.hit_points > 0)
        })
        .count();
    let soak = MissionSoak {
        runtime,
        input: MechInput::default(),
        completed: 0,
        stars_resolved: 0,
        peak_projectiles: 0,
        guided_ticks: 0,
        arrivals: 0,
        effects_spawned: 0,
        effects_unbound: 0,
        peak_heat: 0.0,
        shutdowns: 0,
        was_shut_down: false,
        fired: 0,
        aim_casts: 0,
        alpha_strikes: 0,
        manoeuvre_steps: [0; mercs_sim::manoeuvre::ARM_COUNT],
        manoeuvre_holds: 0,
        manoeuvre_patrol: (0, 0),
        manoeuvre_last_resort: (0, 0, 0, 0),
        ai_fired: 0,
        rear_hits: 0,
        refused_spawns: 0,
        landed: 0,
        stopped_by_the_world: 0,
        objects_destroyed: 0,
        destructible_at_start,
        states_visited: std::collections::BTreeSet::new(),
    };
    (scene, soak, assembly)
}

#[test]
#[ignore = "requires MERCS_PRJ"]
fn one_original_mission_survives_a_thirty_minute_soak() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let (scene, mut soak, assembly) = build(&bytes);
    println!(
        "scene {scene}: {} actors placed, soaking {SOAK_TICKS} ticks",
        soak.runtime.actors.len()
    );
    let placed_at_start = soak.runtime.actors.clone();

    // One frame per tick, so the clock consumes exactly one step each time and the
    // run's length is the tick count rather than a function of frame pacing. Frame
    // pacing has its own test; this one is about duration.
    let mut clock = StepAccumulator::new(mercs_app::SIMULATION_STEP_MICROSECONDS, 8);
    let mut recorder = Recorder::new(0);
    let outcome = runner::run_live(
        &mut soak,
        &mut clock,
        &mut recorder,
        (0..SOAK_TICKS).map(|_| {
            (
                mercs_app::SIMULATION_STEP_MICROSECONDS,
                ActionState::default(),
            )
        }),
    );

    println!(
        "{} steps, {} dropped, fingerprint {:#018x}",
        outcome.steps, outcome.dropped_steps, outcome.fingerprint
    );
    // **When the player counted as attacking an actor** (R19, `RULE` 71):
    // both rules per opportunity, under the one in force.
    println!(
        "player attack: {:?}; {}",
        soak.runtime.player_attack,
        soak.runtime.pilots[0].attack_marks.tally.describe()
    );
    // **The state entry's two other writes of the order flags** (R19s,
    // `RULE` 77): both per opportunity, under the rule in force.
    println!(
        "entry flags: {:?}; {}",
        soak.runtime.entry_flags,
        soak.runtime.entry_flag_marks.summary()
    );
    // **What the first step set on its ground** (G10, `RULE` 46): none under
    // `MERCS_SOAK_SPAWN_DROP=fall`.
    println!(
        "spawns set down at the start: {} ({:?})",
        soak.runtime.spawns_set_down.len(),
        soak.runtime
            .spawns_set_down
            .iter()
            .map(|set| (set.slot, set.drop()))
            .collect::<Vec<_>>()
    );
    println!(
        "projectiles: peak {} of {POOL_CAPACITY} live, {} refused, {} impacts, {} stopped by the world",
        soak.peak_projectiles, soak.refused_spawns, soak.landed, soak.stopped_by_the_world
    );
    println!(
        "guided: {} projectile-ticks steering at a latched target, {} arrivals",
        soak.guided_ticks, soak.arrivals
    );
    println!(
        "statics: {} destroyed, of {} with hit points behind a collider at the start",
        soak.objects_destroyed, soak.destructible_at_start
    );
    println!(
        "effects: {} spawned, {} refused for want of an appearance the world never bound",
        soak.effects_spawned, soak.effects_unbound
    );
    println!(
        "mission complete: {}, outcome {:?}",
        soak.runtime.mission.complete(),
        soak.runtime.mission.outcome()
    );
    println!(
        "mission end: {:?}, over {}",
        soak.runtime.mission_end.reason(),
        soak.runtime.mission_over()
    );
    // **This run is the reported fault.** The player's Mech is destroyed part
    // way through thirty minutes and the objectives stay pending for the rest
    // of it, so before the end latch existed the soak flew a corpse for
    // twenty-odd minutes and called the mission unfinished. The objectives
    // still are; the mission is not.
    if soak.runtime.pilots[0].mech.destroyed {
        assert!(
            soak.runtime.mission_over(),
            "the player is a wreck and the mission never ended"
        );
        assert_eq!(soak.runtime.mission.outcome(), None, "and no star resolved");
    }
    println!(
        "mech: {} shots fired, peak heat {:.2}, {} thermal shutdowns, ended at {:.2}, destroyed {}",
        soak.fired,
        soak.peak_heat,
        soak.shutdowns,
        soak.runtime.pilots[0].mech.heat.current,
        soak.runtime.pilots[0].mech.destroyed
    );
    println!(
        "convergence: {} aim rays cast over the run, one at most per tick and          only on a tick a firing cycle could open on",
        soak.aim_casts
    );
    // **Which pilot records the mission actually places**, and therefore
    // whether the alpha strike is exercised at all: slot 6 of the `GPS`
    // record indexes the nine-entry pilot table, and only records 2, 3 and 4
    // carry a non-zero `mode`. A run in which every actor is a mode-0 pilot
    // measures the common selection and nothing else.
    let mut pilots: std::collections::BTreeMap<u8, (i32, Vec<String>)> =
        std::collections::BTreeMap::new();
    for actor in &soak.runtime.ai {
        let index = actor.config.pilot_index;
        let entry = pilots
            .entry(index)
            .or_insert((mercs_sim::pilot::record(index).mode, Vec::new()));
        entry.1.push(state_name(actor.state()).to_string());
    }
    println!("pilots: (record, mode, states) {pilots:?}");
    let regrouped = soak
        .runtime
        .ai
        .iter()
        .filter(|actor| actor.mech.slots.iter().any(|slot| slot.mount.group != 0))
        .count();
    println!(
        "pilots: {} alpha-strike selections over the run, {regrouped} actors carrying a \n         rewritten weapon group at the end",
        soak.alpha_strikes
    );
    let arms: Vec<String> = soak
        .manoeuvre_steps
        .iter()
        .enumerate()
        .filter(|(_, count)| **count > 0)
        .map(|(arm, count)| format!("{arm}: {count}"))
        .collect();
    println!(
        "ai manoeuvres: {{{}}}, {} steps holding their drive, {} patrol legs and {} returns",
        arms.join(", "),
        soak.manoeuvre_holds,
        soak.manoeuvre_patrol.0,
        soak.manoeuvre_patrol.1
    );
    let (opportunities, withdrawals, rams, destroyed) = soak.manoeuvre_last_resort;
    println!(
        "ai last resort: {opportunities} dry-Mech opportunities, {withdrawals} withdrew, \
{rams} rammed, {destroyed} blew themselves up"
    );
    println!(
        "ai: {} actors, {} shots fired, {} destroyed",
        soak.runtime.ai.len(),
        soak.ai_fired,
        soak.runtime.ai.iter().filter(|a| a.mech.destroyed).count()
    );
    // **Which states the lance spent the run in.** The state machine's whole point
    // is that an actor is somewhere specific, and a shot count cannot tell a lance
    // that engaged from one actor that did everything. `Unassigned` here would mean
    // the orders never reached anybody; `Dead` means parked on a bootstrap record.
    let mut occupancy: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    for actor in &soak.runtime.ai {
        *occupancy.entry(state_name(actor.state())).or_default() += 1;
    }
    println!("ai states at the end: {occupancy:?}");
    println!("ai states visited: {:?}", soak.states_visited);
    println!("damage: {} impacts met rear armour", soak.rear_hits);
    if let Some(census) = &soak.runtime.splash_census {
        println!(
            "splash census [tests, both, the position alone, the origin alone]: Mech {:?}, ground vehicle {:?}, flyer {:?}",
            census.by_kind[0], census.by_kind[1], census.by_kind[2]
        );
    }

    // The gate's duration, exactly. A soak that quietly ran fewer steps than it
    // claimed would be the easiest way for this test to be worthless.
    assert_eq!(
        outcome.steps, SOAK_TICKS,
        "the run must be the full thirty minutes"
    );
    assert_eq!(
        outcome.dropped_steps, 0,
        "one frame per tick should never drop a step"
    );

    // Nothing unbounded. The pool refuses rather than growing, so its live count is
    // the bound that matters, and the actor list is fixed at placement.
    assert!(
        soak.peak_projectiles <= POOL_CAPACITY,
        "the pool reached {} live projectiles",
        soak.peak_projectiles
    );
    assert_eq!(
        soak.runtime.actors.len(),
        placed_at_start.len(),
        "the actor list changed length during the run"
    );

    // Every value the mission depends on stays finite. A soak's real failure mode
    // is not a panic but a quantity that drifted to infinity or to NaN some
    // thousands of ticks in and then stayed there looking plausible.
    assert!(
        soak.runtime.pilots[0].mech.heat.current.is_finite(),
        "heat left the reals: {}",
        soak.runtime.pilots[0].mech.heat.current
    );
    assert!(
        soak.runtime.pilots[0].mech.position.x.is_finite()
            && soak.runtime.pilots[0].mech.position.y.is_finite()
            && soak.runtime.pilots[0].mech.position.z.is_finite(),
        "the Mech's position left the reals: {:?}",
        soak.runtime.pilots[0].mech.position
    );
    assert!(
        soak.fired > 0,
        "the weapon cycle never emitted a shot, so firing went unexercised"
    );
    assert!(
        soak.landed > 0,
        "no projectile ever landed, so the damage path went unexercised"
    );
    // Heat is the quantity most likely to drift over 327,630 ticks, and its end
    // value proves nothing because a Mech always cools down. The peak is what says
    // the model ran, and a shutdown says it reached its thresholds and recovered.
    assert!(
        soak.peak_heat > 0.0,
        "heat never rose, so the thermal model went unexercised"
    );
    assert!(
        soak.peak_heat.is_finite(),
        "peak heat left the reals: {}",
        soak.peak_heat
    );

    // And it has to be the *same* thirty minutes twice, or the soak proves
    // stability of something that is not reproducible.
    let (_, mut second, _) = build(&bytes);
    let mut clock = StepAccumulator::new(mercs_app::SIMULATION_STEP_MICROSECONDS, 8);
    let mut recorder = Recorder::new(0);
    let repeat = runner::run_live(
        &mut second,
        &mut clock,
        &mut recorder,
        (0..SOAK_TICKS).map(|_| {
            (
                mercs_app::SIMULATION_STEP_MICROSECONDS,
                ActionState::default(),
            )
        }),
    );
    assert_eq!(
        outcome.fingerprint, repeat.fingerprint,
        "two soaks of the same mission diverged"
    );
    // Last, so every diagnostic above has printed before a moved anchor
    // stops the run.
    assert_eq!(
        outcome.fingerprint, ANCHOR_FINGERPRINT,
        "the soak's fingerprint moved from its anchor ({ANCHOR_FINGERPRINT:#018x} to {:#018x}); \
         if a rule changed on purpose, update ANCHOR_FINGERPRINT with the date and why",
        outcome.fingerprint
    );

    let _ = assembly;
}

/// Complete one original mission's star from original assets.
///
/// This is the gate's **completability** criterion, and the division of labour is
/// deliberate: what is being tested is that the recovered rules resolve a star when
/// the world reaches the state they describe. What puts the world in that state is
/// gameplay — an AI to fight and a pilot to fly — and inventing either inside this
/// test would be testing the invention.
///
/// So the world is driven directly: every actor a destruction objective of the
/// star binds is marked destroyed. Nothing else is touched — nothing is moved,
/// and no clock is skipped. Everything after that is the mission's own authored
/// machinery: the control records that key off those completions, and the star
/// aggregation that keys off the controls.
///
/// **Optional destruction objectives are driven too, and they have to be.** The
/// star's first control record depends on three destruction objectives, one of
/// which is authored optional — so "only drive what is mandatory" would leave a
/// mandatory control record waiting on an optional one forever. Whether an
/// objective counts toward the result and whether something depends on it are
/// different questions about the same record.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn one_original_mission_resolves_when_its_objectives_are_met() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let (scene, mut soak, _) = build(&bytes);
    println!("scene {scene}");

    // Report what each star asks before touching anything, so a star that resolves
    // for the wrong reason is visible.
    let mut resolvable = Vec::new();
    for (star_index, star_kinds) in soak.runtime.kinds.iter().enumerate() {
        let mandatory = mandatory_indices(&soak, star_index);
        println!(
            "star {star_index}: {} objectives, {} mandatory",
            star_kinds.len(),
            mandatory.len()
        );
        for (objective_index, kind_mask) in star_kinds.iter().enumerate() {
            let bound = soak.runtime.bound[star_index][objective_index].len();
            println!(
                "  objective {objective_index}: kind {kind_mask:#06x}, question {:?}, {bound} bound{}",
                objectives::question(*kind_mask),
                if mandatory.contains(&objective_index) {
                    ", mandatory"
                } else {
                    ""
                }
            );
        }
        if mandatory.iter().any(|index| {
            objectives::question(star_kinds[*index]).is_some()
                && !soak.runtime.bound[star_index][*index].is_empty()
        }) {
            resolvable.push(star_index);
        }
    }
    println!("stars with at least one answerable mandatory objective: {resolvable:?}");

    // **A star's mandatory set is not all answerable, and it does not have to be.**
    // The one driven below carries six mandatory records: a bootstrap, three
    // destruction objectives, a protect objective bound to nothing this harness
    // places, and two control records. Only the destruction objectives take a
    // world answer. The rest is authored scripting — the bootstrap succeeds on its
    // first evaluation, the first control fires when the three destructions have
    // succeeded, and the second fires on the first and marks the protect objective
    // successful. That chain is the mission, and driving it by hand would be
    // testing the harness rather than the kernel.
    let star_index = *resolvable
        .first()
        .expect("a shipped mission should have at least one answerable mandatory objective");

    let mut driven = Vec::new();
    let mut destroyed = 0;
    for objective_index in 0..soak.runtime.kinds[star_index].len() {
        let kind_mask = soak.runtime.kinds[star_index][objective_index];
        if objectives::question(kind_mask) != Some(objectives::Question::Destroyed) {
            continue;
        }
        // Protect asks the destruction question too, and satisfying it would
        // **violate** the objective, so those are left alone. That asymmetry is
        // why the quantifier is separate from the question.
        if matches!(
            mercs_sim::targets::quantifier(kind_mask),
            Some(mercs_sim::targets::Quantifier::NoneMayPass)
        ) {
            continue;
        }
        let handles: Vec<TargetHandle> = soak.runtime.bound[star_index][objective_index]
            .handles()
            .to_vec();
        if handles.is_empty() {
            continue;
        }
        for handle in handles {
            if let Some(flags) = soak.runtime.world.flags(handle) {
                soak.runtime
                    .world
                    .set_flags(handle, flags | ContactFlags::DESTRUCTION_B);
                destroyed += 1;
            }
        }
        driven.push(objective_index);
    }
    println!("drove objectives {driven:?}: {destroyed} targets destroyed");
    assert!(
        !driven.is_empty(),
        "nothing was driven, so the test would prove nothing"
    );

    // Far enough for activation and the mission clock to catch up. The chain is
    // several passes deep and each pass is one step.
    for _ in 0..4_000 {
        soak.step(&ActionState::default());
    }

    for objective_index in 0..soak.runtime.kinds[star_index].len() {
        println!(
            "  objective {objective_index}: kind {:#06x}, status {:?}",
            soak.runtime.kinds[star_index][objective_index],
            soak.runtime.mission.objectives[star_index][objective_index].status
        );
    }
    for (index, star) in soak.runtime.mission.stars.iter().enumerate() {
        println!("star {index} status {:?}", star.status);
    }

    // The claim: **the star is won**, from original assets, by destroying what its
    // destruction objectives name and nothing else.
    assert_eq!(
        soak.runtime.mission.stars[star_index].status,
        mercs_sim::mission::Status::Succeeded,
        "the star should have resolved successfully"
    );

    // And the **mission** is over, because the star that finished is the
    // player's. The four enemy stars are still running and always will be — each
    // one's mandatory objective is to destroy the player's star — which is
    // exactly why the end of a mission is the player's group resolving rather
    // than every group resolving.
    //
    // Which group is the player's is the harness's choice here: it is the group
    // of the first spawn whose authored chassis-and-configuration pair built a
    // Mech. The original reads it from a global this trace did not follow to its
    // writer, so the join is stated rather than recovered.
    println!(
        "mission complete {}, outcome {:?}",
        soak.runtime.mission.complete(),
        soak.runtime.mission.outcome()
    );
    if soak.runtime.mission.player_group
        == Some(soak.runtime.mission.spec.stars[star_index].group_index)
    {
        assert!(
            soak.runtime.mission.complete(),
            "the player's star finished, so the mission has"
        );
        assert_eq!(
            soak.runtime.mission.outcome(),
            Some(mercs_sim::mission::Status::Succeeded),
            "and the mission is won"
        );
        assert!(
            soak.runtime
                .mission
                .stars
                .iter()
                .skip(1)
                .any(|star| !star.status.is_terminal()),
            "if every star had finished anyway, this would prove nothing about \
             which one ends the mission"
        );
    }
    for objective_index in mandatory_indices(&soak, star_index) {
        assert!(
            soak.runtime.mission.objectives[star_index][objective_index]
                .status
                .is_success(),
            "mandatory objective {objective_index} did not succeed, so the star \
             resolved on something other than its own aggregation"
        );
    }

    // And it is worth asserting *how*, because two of those six were completed by
    // records rather than by the world. A control record completes with success as
    // it applies, so both the source and its target are terminal.
    let controls: Vec<usize> = (0..soak.runtime.kinds[star_index].len())
        .filter(|index| {
            soak.runtime.kinds[star_index][*index] & mercs_sim::mission::kind::CONTROL_MASK != 0
        })
        .collect();
    assert!(
        !controls.is_empty(),
        "this star's chain runs through control records; the fixture changed"
    );
    for index in &controls {
        let state = soak.runtime.mission.objectives[star_index][*index];
        if state.status.is_success() {
            let target =
                soak.runtime.mission.spec.stars[star_index].objectives[*index].control_target;
            println!("control record {index} applied to {target:?}");
        }
    }
    assert!(
        controls
            .iter()
            .any(|index| soak.runtime.mission.objectives[star_index][*index]
                .status
                .is_success()),
        "no control record ever applied, so the chain did not run"
    );

    // The bootstrap is what makes any of it possible, so assert it directly.
    let bootstrap = soak.runtime.kinds[star_index]
        .iter()
        .position(|kind_mask| *kind_mask == mercs_sim::mission::kind::BOOTSTRAP);
    if let Some(index) = bootstrap {
        assert!(
            soak.runtime.mission.objectives[star_index][index]
                .status
                .is_success(),
            "the group's bootstrap should have succeeded immediately"
        );
    }
    assert!(
        soak.runtime.world.live_count(TargetFamily::Actor) > 0,
        "the world should hold the mission's actors"
    );
}

/// A group's formation anchor reaching an authored marker completes a reach
/// objective.
///
/// Separate from the completion test above because it exercises a different
/// recovered rule: that a proximity question measures from **one** position, the
/// asking group's anchor, against the marker's own authored radius. Driving it
/// against shipped markers is what says the radius scale and the anchor join are
/// both right — a wrong scale would make every marker either unreachable or
/// already reached.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn a_groups_anchor_reaching_an_authored_marker_completes_a_reach_objective() {
    let Some(bytes) = archive_if_set() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let (scene, mut soak, _) = build(&bytes);
    println!("scene {scene}");

    // The first star with a reach objective bound to something, and an anchor to
    // measure from.
    let found = (0..soak.runtime.kinds.len()).find_map(|star| {
        let anchor = soak.runtime.observers.get(star)?.anchor?;
        let objective = (0..soak.runtime.kinds[star].len()).find(|index| {
            soak.runtime.kinds[star][*index] & mercs_sim::mission::kind::REACH_TARGET != 0
                && !soak.runtime.bound[star][*index].is_empty()
        })?;
        Some((star, objective, anchor))
    });
    let Some((star, objective, anchor)) = found else {
        panic!("this scene should carry a bound reach objective");
    };
    let target = soak.runtime.bound[star][objective].handles()[0];
    let centre = soak
        .runtime
        .world
        .position(target)
        .expect("a placed marker");
    let radius = soak.runtime.world.marker_radius(target);
    println!(
        "star {star} objective {objective}: anchor {anchor:?} to {target:?} at {centre:?}, \
         authored radius {radius:?}"
    );

    // Not yet: the anchor stands where its group was placed.
    assert_eq!(
        objectives::outcome(
            &soak.runtime.world,
            soak.runtime.kinds[star][objective],
            &soak.runtime.bound[star][objective],
            soak.runtime.observers[star],
        ),
        TargetOutcome::Pending,
        "the group has not been anywhere yet"
    );

    // Walk the anchor onto the marker. This is the pilot, and it is the whole
    // gameplay content of this test.
    //
    // **Move the Mech, not the world object.** The runtime republishes every
    // actor's position from its Mech each step now, so writing to the world
    // directly is overwritten before the objective is evaluated. `place_actor`
    // moves whichever Mech owns the handle, which is the authority; a handle with
    // no Mech behind it still needs the direct write.
    let moved = soak.runtime.place_actor(anchor, centre);
    println!("  anchor moved through its Mech: {moved}");
    for _ in 0..2_000 {
        soak.step(&ActionState::default());
        if moved {
            soak.runtime.place_actor(anchor, centre);
        } else {
            soak.runtime.world.set_position(anchor, centre);
        }
    }

    println!(
        "  objective {objective} status {:?}",
        soak.runtime.mission.objectives[star][objective].status
    );
    assert!(
        soak.runtime.mission.objectives[star][objective]
            .status
            .is_success(),
        "an anchor standing on the marker should have reached it"
    );
}

/// The mandatory objective indices of one star.
fn mandatory_indices(soak: &MissionSoak, star: usize) -> Vec<usize> {
    soak.runtime.mission.spec.stars[star]
        .objectives
        .iter()
        .enumerate()
        .filter(|(_, objective)| {
            objective.requirement == mercs_sim::mission::Requirement::Mandatory
        })
        .map(|(index, _)| index)
        .collect()
}
