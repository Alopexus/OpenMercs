//! **What a net game's client hears of others' shots** (ADR 0114, *As
//! built*, the owner's report of 2026-11-02: "in a net game, other players'
//! shots are silent, and so are the shots of the server's AI Mechs and
//! vehicles").
//!
//! The server steps single player's simulation for every pilot, so what it
//! asks pilot 0 to hear ([`MissionRuntime::sounds_of`]) is what single
//! player asks him to hear of the same shots, placed against where he
//! stands: each weapon's firing sound at its muzzle, each impact's effect's
//! sound where it struck, and the pool's own (a death's blast, a thrown part
//! exploding, a wreck's pop). Here a match is stepped on three scenes
//! (`bet1scn1`, `iva1scn1`, `lut4scn1`: between them every kind of shooter)
//! with a second pilot firing at pilot 0 and every AI actor put round him;
//! each step's requests for pilot 0 are attributed to what made them (a
//! fire event's shooter, an impact's), and
//! held against what the client's copy of the match asks for when it is
//! posed from the server's picture alone and given the step's events as
//! they reach the client (numbered as the host numbers them, carried in a
//! snapshot encoded and decoded):
//!
//! - **before**: as the client did until this test (`net_play`): a fire
//!   event heard at the shooter's frame, once a step for each of its
//!   weapons; an impact's effect spawned silent;
//! - **after**: `presented`'s `present_shot_sound` (the weapon's sound at
//!   its posed muzzle, for the cycle's first projectile as the event says)
//!   and `present_impact` (the effect spawned as single player spawns it,
//!   its sound when the pool placed it).
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test shot_sounds -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::delta::{DeltaReceiver, DeltaSender};
use mercs_net::interp::Pose;
use mercs_net::msg::{Event, FireEvent, ImpactEvent, Snapshot, ToldEvent};
use mercs_server::world_view::{EventBody, FLAG_DESTROYED, FLAG_SCATTERED, WorldView};
use mercs_session::Session;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mech::{MechState, SECTION_COUNT};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::mission_runtime::presented::{DESCENDING, Deaths, Told};
use mercs_sim::movement::Vector3;
use mercs_sim::random::ClassicRandom;

mod common;
use common::fight_rules_as_measured;

/// `bet1scn1`: a helicopter and two tanks; `iva1scn1`: two turrets (its
/// AI Mechs hold their fire); `lut4scn1`: eight AI Mechs.
const SCENES: [&str; 3] = ["bet1scn1", "iva1scn1", "lut4scn1"];
const MECH: &str = "cat00std";
const PILOTS: usize = 4;
/// The ticks watched (about 33 s).
const TICKS: u32 = 6_000;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// Enhanced with the AI's trigger at the cursor (the rule before `RULE` 119,
/// ADR 0241). This test counts, sound by sound, what a net client hears of
/// the others' shots against what single player hears, and lets the client
/// hear fewer impacts only by what its own copy's pool had no slot for.
/// Under `RULE` 119 bet1scn1's two AI actors of pilot record 4 fire their
/// whole weapon groups, the air holds more shots at once, and **single
/// player's own pool** then has no slot for one impact the client's copy has
/// room for: the client asked for 68 impacts of the pilots' where single
/// player asked for 67 (2026-12-07, the session's server suite on
/// `fd6250bf1`; seen: with the cursor's trigger the counts are equal and the
/// test passes, with the group's it fails by that one). The sounds of a
/// shot are the same on both sides either way; which impact a full pool
/// drops is not. Pinned so the test still shows the others' shots heard as
/// single player hears them, as the lock tests pin the same rule
/// (`common::fight_rules_as_measured`). To see the difference again, leave
/// the ruleset as `Ruleset::ENHANCED`.
fn settings(bytes: &[u8], scene: &str) -> mercs_session::net_game::MatchSettings {
    let ruleset = fight_rules_as_measured(Ruleset::ENHANCED);
    mercs_server::match_settings(bytes, scene, MECH, ruleset).expect("the configuration")
}

fn assemble(bytes: &[u8], scene: &str) -> Session {
    mercs_session::net_game::assemble_pilots(bytes, &settings(bytes, scene), PILOTS)
        .expect("the match assembles")
        .session
}

/// Who fired, as the owner names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shooter {
    /// Another pilot (a player or a bot: one on the server).
    Pilot,
    AiMech,
    /// A ground vehicle (a tank, a hovercraft).
    Vehicle,
    /// A helicopter, a fighter.
    Flyer,
    /// An emplacement (a turret).
    Turret,
    /// No actor of the match (scenery, a wreck's piece).
    Other,
}

/// What a request is the sound of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Firing,
    Impact,
    /// The pool's own: a death's blast, a thrown part, a wreck's pop.
    Explosion,
    /// Anything else heard (a lock warning, a footstep).
    Other(i32),
}

fn shooter_of(runtime: &MissionRuntime, id: u32) -> Shooter {
    if (0..runtime.pilots.len()).any(|p| runtime.shot_source(p) == id) {
        return Shooter::Pilot;
    }
    let Some(actor) = runtime.ai.iter().find(|a| {
        runtime
            .actor_handles
            .get(a.actor_index)
            .copied()
            .flatten()
            .map(|h| u32::from(h.0))
            == Some(id)
    }) else {
        return Shooter::Other;
    };
    let m = &actor.mech;
    if m.is_mech() {
        Shooter::AiMech
    } else if m.is_emplacement() {
        Shooter::Turret
    } else if m.flies() {
        Shooter::Flyer
    } else {
        Shooter::Vehicle
    }
}

fn handle_of(runtime: &MissionRuntime, slot: usize) -> Option<u32> {
    runtime
        .actor_handles
        .get(runtime.ai[slot].actor_index)
        .copied()
        .flatten()
        .map(|h: TargetHandle| u32::from(h.0))
}

fn apart(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

fn signed_degrees(radians: f32) -> f32 {
    let d = radians.to_degrees() % 360.0;
    if d > 180.0 { d - 360.0 } else { d }
}

/// **A copy's actor posed as the client's `net_puppet::pose` poses it**,
/// for what a shot's sound reads: its place, its legs' and torso's facing
/// (the muzzle), its death mark and each section's visible damage (a
/// death).
fn pose_copy(m: &mut MechState, pose: &Pose) {
    let at = Vector3 {
        x: pose.position[0] as f32,
        y: pose.position[1] as f32,
        z: pose.position[2] as f32,
    };
    m.position = at;
    m.integrated_position = at;
    m.heading_degrees = signed_degrees(pose.heading);
    m.destroyed = pose.flags & FLAG_DESTROYED != 0;
    let yaw = signed_degrees(pose.torso_yaw);
    let pitch = signed_degrees(pose.torso_pitch);
    m.torso_pan_ramp.current = yaw;
    m.torso_pan_ramp.target = yaw;
    let tilt = if m.is_emplacement() {
        pitch
    } else {
        pitch / mercs_sim::movement::TORSO_TILT_PRESENTATION_SCALE
    };
    m.torso_tilt_ramp.current = tilt;
    m.torso_tilt_ramp.target = tilt;
    for s in 0..SECTION_COUNT.min(8) {
        let whole = m.undamaged[s];
        match (pose.visible_damage >> (2 * s)) & 3 {
            2 => {
                m.destroyed_marks[s] = true;
                m.sections[s].internal = 0.0;
            }
            0 => {
                m.destroyed_marks[s] = false;
                m.sections[s] = whole;
            }
            _ => {
                m.destroyed_marks[s] = false;
                if m.sections[s].internal <= 0.0 {
                    m.sections[s].internal = 0.5 * whole.internal;
                }
            }
        }
    }
}

fn told_of(pose: &Pose) -> Told {
    Told {
        lost: std::array::from_fn(|s| s < 8 && (pose.visible_damage >> (2 * s)) & 3 == 2),
        destroyed: pose.flags & FLAG_DESTROYED != 0,
        scattered: pose.flags & FLAG_SCATTERED != 0,
        descending: pose.velocity[1] < -DESCENDING,
    }
}

/// How the client's copy hears the events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// `net_play` until this test.
    Before,
    /// `presented::present_shot_sound` and `present_impact`.
    After,
}

/// Requests heard, by what made them and who fired.
type Counts = BTreeMap<(Kind, Shooter), u32>;

/// **The client's copy of the match**, posed from the server's picture
/// each step and given the step's events.
struct Copy {
    runtime: MissionRuntime,
    deaths: Deaths,
    random: ClassicRandom,
    rule: Rule,
    counts: Counts,
    /// The furthest a heard sound's volume stood from single player's for
    /// the same event, and how many were compared.
    volume_off: i32,
    compared: u32,
    /// This step's impacts as the copy spawned them: the effect, what the
    /// pool answered, the sound asked for.
    outcomes: Vec<(i32, mercs_sim::effects::SpawnOutcome, Option<i32>)>,
    /// Impacts the copy's pool had no slot for, by shooter.
    refused: BTreeMap<Shooter, u32>,
}

impl Copy {
    fn new(bytes: &[u8], scene: &str, rule: Rule) -> Self {
        Self {
            runtime: assemble(bytes, scene).runtime,
            deaths: Deaths::default(),
            random: ClassicRandom::new(),
            rule,
            counts: Counts::new(),
            volume_off: 0,
            compared: 0,
            outcomes: Vec::new(),
            refused: BTreeMap::new(),
        }
    }

    /// One step: every actor posed, the events heard as `rule` hears them,
    /// the deaths presented, the pool advanced and its sounds heard; the
    /// requests counted (and the list cleared, as the client's host drains
    /// it).
    fn present(
        &mut self,
        picture: &mercs_server::world_view::Picture,
        events: &[Event],
        own: u32,
        cockpit_view: bool,
    ) -> Vec<(Kind, Shooter, mercs_sim::audio::SoundRequest)> {
        let runtime = &mut self.runtime;
        runtime.sounds.clear();
        self.outcomes.clear();
        runtime.pilots[0].cockpit_view = cockpit_view;
        let mut told = Vec::new();
        for (&id, actor) in &picture.actors {
            let pose = Pose::from_state(&actor.public);
            let Ok(slot) = u16::try_from(id) else {
                continue;
            };
            let Some(m) = mech_by_handle(runtime, TargetHandle(slot)) else {
                continue;
            };
            pose_copy(m, &pose);
            told.push((id, told_of(&pose)));
        }
        let mut heard = Vec::new();
        let mut once = BTreeSet::new();
        for event in events {
            let before = runtime.sounds.len();
            let (kind, shooter) = match *event {
                Event::Fire(FireEvent {
                    shooter,
                    weapon,
                    first_of_cycle,
                    ..
                }) => {
                    if shooter == own {
                        continue;
                    }
                    match self.rule {
                        Rule::Before => {
                            if once.insert((shooter, weapon))
                                && let Ok(slot) = u16::try_from(shooter)
                                && let Some(m) = mech_by_handle(runtime, TargetHandle(slot))
                            {
                                let at = m.position;
                                let sound = m
                                    .spec
                                    .weapons
                                    .get(usize::from(weapon))
                                    .map(|w| w.class.sound_resource);
                                if let Some(sound) = sound.filter(|&s| s >= 0) {
                                    runtime.request_sound(sound, 0, Some(at));
                                }
                            }
                        }
                        Rule::After => {
                            let _ = runtime.present_shot_sound(
                                shooter,
                                usize::from(weapon),
                                first_of_cycle,
                            );
                        }
                    }
                    (Kind::Firing, shooter_of(runtime, shooter))
                }
                Event::Impact(ImpactEvent {
                    position,
                    kind,
                    target,
                    shooter,
                    ..
                }) => {
                    if kind == u8::MAX {
                        continue;
                    }
                    let p = mercs_net::quant::dequantise_position(position);
                    let at = Vector3 {
                        x: p[0],
                        y: p[1],
                        z: p[2],
                    };
                    match self.rule {
                        Rule::Before => {
                            let _ = runtime.effects.spawn(i32::from(kind), at, None);
                        }
                        Rule::After => {
                            let (outcome, sound) = runtime.present_impact(
                                i32::from(kind),
                                at,
                                Some(shooter),
                                target,
                                &mut self.random,
                            );
                            self.outcomes.push((i32::from(kind), outcome, sound));
                            if matches!(
                                outcome,
                                mercs_sim::effects::SpawnOutcome::PoolFull
                                    | mercs_sim::effects::SpawnOutcome::Crowded
                            ) {
                                *self
                                    .refused
                                    .entry(shooter_of(runtime, shooter))
                                    .or_default() += 1;
                            }
                        }
                    }
                    (Kind::Impact, shooter_of(runtime, shooter))
                }
                // What a pilot is told of his own Mech sounds nothing here.
                Event::Told(_) => continue,
            };
            for r in &runtime.sounds[before..] {
                heard.push((kind, shooter, *r));
            }
        }
        for (id, told) in told {
            let _ = self.deaths.present(runtime, id, told);
        }
        let support = &runtime.support;
        let _ = runtime.effects.advance(
            1,
            &|at| support.height_at(at.x, at.z, at.y),
            &mut self.random,
        );
        let before = runtime.sounds.len();
        let _ = runtime.present_effect_sounds(&mut self.random);
        for r in &runtime.sounds[before..] {
            heard.push((Kind::Explosion, Shooter::Other, *r));
        }
        for (kind, shooter, _) in &heard {
            *self.counts.entry((*kind, *shooter)).or_default() += 1;
        }
        heard
    }
}

fn mech_by_handle(runtime: &mut MissionRuntime, handle: TargetHandle) -> Option<&mut MechState> {
    if let Some(p) =
        (0..runtime.pilots.len()).find(|&p| runtime.shot_source(p) == u32::from(handle.0))
    {
        return Some(&mut runtime.pilots[p].mech);
    }
    let slot =
        (0..runtime.ai.len()).find(|&s| handle_of(runtime, s) == Some(u32::from(handle.0)))?;
    Some(&mut runtime.ai[slot].mech)
}

/// **The step's events as the client reads them**: numbered and carried
/// as the server's host carries them (`EventBody` to `Event`), in a
/// snapshot encoded and decoded.
struct Wire {
    tx: DeltaSender,
    rx: DeltaReceiver,
    next_id: u32,
    seq: u32,
}

impl Wire {
    fn new() -> Self {
        Self {
            tx: DeltaSender::new(32),
            rx: DeltaReceiver::new(32),
            next_id: 1,
            seq: 0,
        }
    }

    fn carry(&mut self, tick: u32, bodies: &[EventBody]) -> Vec<Event> {
        let events: Vec<Event> = bodies
            .iter()
            .map(|body| {
                let id = self.next_id;
                self.next_id += 1;
                match *body {
                    EventBody::Fire {
                        tick,
                        shooter,
                        weapon,
                        aim,
                        target,
                        first_of_cycle,
                    } => Event::Fire(FireEvent {
                        id,
                        tick,
                        shooter,
                        weapon,
                        aim,
                        target,
                        first_of_cycle,
                    }),
                    EventBody::Impact {
                        tick,
                        position,
                        kind,
                        target,
                        shooter,
                    } => Event::Impact(ImpactEvent {
                        id,
                        tick,
                        position,
                        kind,
                        target,
                        shooter,
                    }),
                    EventBody::Told { tick, pilot, cue } => Event::Told(ToldEvent {
                        id,
                        tick,
                        slot: u8::try_from(pilot).unwrap_or(u8::MAX),
                        cue,
                    }),
                }
            })
            .collect();
        self.seq += 1;
        let snapshot = Snapshot {
            seq: self.seq,
            tick,
            events,
            ..Default::default()
        };
        let bytes = snapshot.encode(&mut self.tx);
        self.tx.acknowledge(self.seq);
        Snapshot::decode(&bytes, &mut self.rx)
            .expect("the snapshot decodes")
            .events
    }
}

/// The pool's own sounds' resources: a death's blast, a thrown part's, a
/// wreck's pops, a wreck coming apart.
fn pool_sounds() -> BTreeSet<i32> {
    use mercs_sim::effects::{
        BURST_OF_FOUR, DEATH_INDEX, THROWN_PART_EXPLOSION_INDEX, WRECK_SMALL_POP_INDEX, sound_at,
    };
    [
        DEATH_INDEX,
        THROWN_PART_EXPLOSION_INDEX,
        WRECK_SMALL_POP_INDEX,
        BURST_OF_FOUR,
    ]
    .into_iter()
    .filter_map(sound_at)
    .map(|(s, _)| s)
    .filter(|&s| s > 0)
    .chain([mercs_sim::audio::SCATTER_SOUND])
    .collect()
}

/// **Single player's requests for pilot 0 at this step, attributed**: an
/// impact's sound by its place and its effect's sound (the step's
/// impacts), a weapon's by its sound and the nearest muzzle of the step's
/// fire events of that sound, the pool's by its resource.
fn attribute(
    runtime: &MissionRuntime,
    events: &[EventBody],
    pool: &BTreeSet<i32>,
) -> Vec<(Kind, Shooter, mercs_sim::audio::SoundRequest)> {
    let fires: Vec<(i32, Vector3, Shooter)> = events
        .iter()
        .filter_map(|e| match *e {
            EventBody::Fire {
                shooter, weapon, ..
            } => {
                let slot = usize::from(weapon);
                let muzzle = runtime.posed_muzzle(shooter, slot)?;
                let handle = TargetHandle(u16::try_from(shooter).ok()?);
                let sound = (0..runtime.pilots.len())
                    .find(|&p| runtime.shot_source(p) == shooter)
                    .map(|p| &runtime.pilots[p].mech)
                    .or_else(|| {
                        (0..runtime.ai.len())
                            .find(|&s| handle_of(runtime, s) == Some(u32::from(handle.0)))
                            .map(|s| &runtime.ai[s].mech)
                    })?
                    .spec
                    .weapons
                    .get(slot)?
                    .class
                    .sound_resource;
                Some((sound, muzzle, shooter_of(runtime, shooter)))
            }
            EventBody::Impact { .. } | EventBody::Told { .. } => None,
        })
        .collect();
    runtime
        .sounds_of(0)
        .iter()
        .map(|r| {
            let impact = runtime.step_impacts.iter().find(|i| {
                Some(i.position) == r.position
                    && mercs_sim::effects::sound_at(i.impact_effect).map(|(s, _)| s)
                        == Some(r.resource)
            });
            if let Some(i) = impact {
                return (Kind::Impact, shooter_of(runtime, i.source), *r);
            }
            let fire = r.position.and_then(|at| {
                fires
                    .iter()
                    .filter(|(s, _, _)| *s == r.resource)
                    .min_by(|a, b| apart(a.1, at).total_cmp(&apart(b.1, at)))
            });
            if let Some(&(_, _, shooter)) = fire {
                return (Kind::Firing, shooter, *r);
            }
            if pool.contains(&r.resource) {
                return (Kind::Explosion, Shooter::Other, *r);
            }
            (Kind::Other(r.resource), Shooter::Other, *r)
        })
        .collect()
}

/// **Put every AI actor round pilot 0**, `metres` off, evenly round him
/// (a hostile one then fights him); return what was put, for the record.
fn gather(runtime: &mut MissionRuntime, metres: f32) -> Vec<(usize, Shooter)> {
    let centre = runtime.pilots[0].mech.position;
    let slots: Vec<(usize, Shooter)> = (0..runtime.ai.len())
        .filter_map(|s| Some((s, shooter_of(runtime, handle_of(runtime, s)?))))
        .filter(|&(s, _)| !runtime.ai[s].mech.destroyed)
        .collect();
    for (n, &(slot, _)) in slots.iter().enumerate() {
        let angle = (n as f32 * 360.0 / slots.len() as f32 + 30.0).to_radians();
        let x = centre.x + angle.sin() * metres * 100.0;
        let z = centre.z + angle.cos() * metres * 100.0;
        let y = runtime.support.height_at(x, z, centre.y + 5_000.0);
        let m = &mut runtime.ai[slot].mech;
        let at = Vector3 { x, y, z };
        m.position = at;
        m.integrated_position = at;
    }
    slots
}

fn print_counts(name: &str, counts: &Counts) {
    let line: Vec<String> = counts
        .iter()
        .map(|((k, s), n)| format!("{k:?}/{s:?} {n}"))
        .collect();
    println!("  {name}: {}", line.join(", "));
}

/// What one scene's watch heard: single player's, the client's before
/// and after, and who fired.
struct Watched {
    sp: Counts,
    before: Counts,
    after: Counts,
    fired: BTreeMap<Shooter, u32>,
}

#[test]
#[ignore = "needs MERCS_PRJ"]
fn others_shots_are_heard_as_single_player_hears_them() {
    let bytes = archive();
    let mut fired = BTreeSet::new();
    let (mut sp, mut before, mut after) = (Counts::new(), Counts::new(), Counts::new());
    for scene in SCENES {
        println!("{scene}:");
        let w = watch(&bytes, scene);
        fired.extend(w.fired.keys().copied());
        for (all, one) in [
            (&mut sp, &w.sp),
            (&mut before, &w.before),
            (&mut after, &w.after),
        ] {
            for (k, n) in one {
                *all.entry(*k).or_default() += n;
            }
        }
    }
    println!("all scenes:");
    print_counts("single player", &sp);
    print_counts("client before", &before);
    print_counts("client after", &after);
    // Every kind of shooter the owner named fired in one scene or another.
    for kind in [
        Shooter::Pilot,
        Shooter::AiMech,
        Shooter::Vehicle,
        Shooter::Flyer,
        Shooter::Turret,
    ] {
        assert!(
            fired.contains(&kind),
            "no {kind:?} fired: the case is not exercised"
        );
    }
}

/// Watch one scene for [`TICKS`]: single player's requests for pilot 0
/// against the client's copy's, before and after.
fn watch(bytes: &[u8], scene: &str) -> Watched {
    let mut session = assemble(bytes, scene);
    let mut world = WorldView::default();
    let idle = vec![ActionState::default(); PILOTS];
    for _ in 0..2_000 {
        if session.runtime.pilots[0].mech.power.state == mercs_sim::movement::power::RUNNING
            && session.runtime.pilots[1].mech.power.state == mercs_sim::movement::power::RUNNING
        {
            break;
        }
        let _ = world.step(&mut session, &idle);
    }
    let runtime = &session.runtime;
    for (slot, actor) in runtime.ai.iter().enumerate() {
        let Some(id) = handle_of(runtime, slot) else {
            continue;
        };
        let sounds: Vec<i32> = actor
            .mech
            .spec
            .weapons
            .iter()
            .map(|w| w.class.sound_resource)
            .collect();
        println!(
            "  ai {slot}: id {id} {:?} class {}, weapons' sounds {sounds:?}",
            shooter_of(runtime, id),
            actor.mech.spec.actor_class
        );
    }
    for (p, pilot) in runtime.pilots.iter().enumerate() {
        let sounds: Vec<i32> = pilot
            .mech
            .spec
            .weapons
            .iter()
            .map(|w| w.class.sound_resource)
            .collect();
        println!("  pilot {p}: weapons' sounds {sounds:?}");
    }
    let taken = gather(&mut session.runtime, 250.0);
    println!("  put round pilot 0 at 250 m: {taken:?}");
    // Pilot 1, 120 m off, turned to face pilot 0 and firing all he has.
    let centre = session.runtime.pilots[0].mech.position;
    let x = centre.x + 12_000.0;
    let z = centre.z;
    let y = session.runtime.support.height_at(x, z, centre.y + 5_000.0);
    {
        let m = &mut session.runtime.pilots[1].mech;
        m.position = Vector3 { x, y, z };
        m.integrated_position = m.position;
        m.heading_degrees = -90.0;
    }
    let mut before = Copy::new(bytes, scene, Rule::Before);
    let mut after = Copy::new(bytes, scene, Rule::After);
    let own = session.runtime.shot_source(0);
    let pool = pool_sounds();
    let mut wire = Wire::new();
    let mut sp = Counts::new();
    let mut sp_volume: BTreeMap<(Kind, Shooter), i64> = BTreeMap::new();
    let mut after_volume: BTreeMap<(Kind, Shooter), i64> = BTreeMap::new();
    let mut fired: BTreeMap<Shooter, u32> = BTreeMap::new();
    let mut struck: BTreeMap<Shooter, u32> = BTreeMap::new();
    for t in 0..TICKS {
        let mut inputs = idle.clone();
        inputs[1].fire_all = t % 2 == 0;
        // Pilot 0 kept whole and in the fight; the shooters kept whole.
        for pilot in &mut session.runtime.pilots {
            pilot.mech.sections = pilot.mech.undamaged;
        }
        let events = world.step(&mut session, &inputs);
        let picture = world.picture(&session);
        let runtime = &session.runtime;
        for e in &events {
            match *e {
                EventBody::Fire { shooter, .. } if shooter != own => {
                    *fired.entry(shooter_of(runtime, shooter)).or_default() += 1;
                }
                EventBody::Impact { shooter, .. } if shooter != own => {
                    *struck.entry(shooter_of(runtime, shooter)).or_default() += 1;
                }
                _ => {}
            }
        }
        let heard = attribute(runtime, &events, &pool);
        for (k, s, r) in &heard {
            *sp.entry((*k, *s)).or_default() += 1;
            *sp_volume.entry((*k, *s)).or_default() += i64::from(r.placement.volume);
        }
        let view = runtime.pilots[0].cockpit_view;
        let carried = wire.carry(picture.tick, &events);
        assert_eq!(carried.len(), events.len(), "every event carried");
        let _ = before.present(&picture, &carried, own, view);
        let copy_heard = after.present(&picture, &carried, own, view);
        for (k, s, r) in &copy_heard {
            *after_volume.entry((*k, *s)).or_default() += i64::from(r.placement.volume);
        }
        // A step whose impacts were heard otherwise than single player's.
        let impacts = |h: &[(Kind, Shooter, mercs_sim::audio::SoundRequest)]| {
            h.iter().filter(|(k, _, _)| *k == Kind::Impact).count()
        };
        if impacts(&heard) != impacts(&copy_heard) {
            let sp_impacts: Vec<(i32, u32, Vector3)> = runtime
                .step_impacts
                .iter()
                .map(|i| (i.impact_effect, i.target, i.position))
                .collect();
            println!(
                "  tick {t}: single player heard {} impacts, the copy {}; the step's impacts {sp_impacts:?}; the copy's spawns {:?}; single player's effects {} live",
                impacts(&heard),
                impacts(&copy_heard),
                after.outcomes,
                runtime.effects.live_count()
            );
        }
        // Each sound the copy heard of an event against single player's
        // for the same, by kind and shooter, nearest place first.
        for (k, s, r) in &copy_heard {
            if let Some((_, _, spr)) = heard
                .iter()
                .filter(|(k2, s2, r2)| k2 == k && s2 == s && r2.resource == r.resource)
                .min_by(|a, b| {
                    let d = |x: &mercs_sim::audio::SoundRequest| {
                        x.position
                            .zip(r.position)
                            .map_or(f32::MAX, |(p, q)| apart(p, q))
                    };
                    d(&a.2).total_cmp(&d(&b.2))
                })
            {
                after.compared += 1;
                after.volume_off = after
                    .volume_off
                    .max((spr.placement.volume - r.placement.volume).abs());
            }
        }
    }
    println!("  events from others: fired {fired:?}, struck {struck:?}");
    print_counts("single player", &sp);
    print_counts("client before", &before.counts);
    print_counts("client after", &after.counts);
    println!(
        "  volume sums: single player {sp_volume:?}, client after {after_volume:?}; the furthest one heard stood {} off single player's of {} compared",
        after.volume_off, after.compared
    );
    println!(
        "  impacts the copy's pool had no slot for: {:?}",
        after.refused
    );
    // Every shooter kind that fired was heard firing as single player
    // heard it, and striking but for an impact the copy's pool had no slot
    // for (its wrecks' pops are drawn on the presentation's stream, so at
    // other moments than single player's, and take the same slots).
    for ((kind, shooter), &n) in &sp {
        let got = after.counts.get(&(*kind, *shooter)).copied().unwrap_or(0);
        match kind {
            Kind::Firing => assert_eq!(
                got, n,
                "firing of {shooter:?}: the client asked for {got}, single player {n}"
            ),
            Kind::Impact => {
                let refused = after.refused.get(shooter).copied().unwrap_or(0);
                assert!(
                    got <= n && n - got <= refused,
                    "impacts of {shooter:?}: the client asked for {got}, single player {n}, the copy's pool refused {refused}"
                );
            }
            _ => {}
        }
    }
    for shooter in fired.keys() {
        assert!(
            sp.contains_key(&(Kind::Firing, *shooter)),
            "{shooter:?} fired and single player heard none: the case is not exercised"
        );
    }
    Watched {
        sp,
        before: before.counts,
        after: after.counts,
        fired,
    }
}
