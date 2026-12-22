//! **A vehicle's death in a net game** (ADR 0114, *As built*, the owner's
//! flight of `4f10b6c6`: "a helicopter he killed simply disappeared and its
//! explosion appeared under where it was").
//!
//! The server steps single player's simulation, so what it does when a
//! vehicle dies is what single player draws: the parts the section handler
//! throws, where the death is lit, where a flyer's wreck falls and comes
//! apart, where its burn goes, what is heard. Measured here on `bet1scn1`'s
//! `AIRCRFTA` (its frame on the ground, its body 100 m up), killed through
//! its centre torso and by its head, and on a ground vehicle: that, what the
//! server sends of it, and what the client's copy of the match draws when
//! it is posed from that alone and its death presented as the client
//! presents it (`mercs_sim::mission_runtime::presented::Deaths`).
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test wrecks -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::interp::Pose;
use mercs_server::world_view::{FLAG_DESTROYED, FLAG_SCATTERED, WorldView};
use mercs_session::Session;
use mercs_sim::ai::TargetHandle;
use mercs_sim::damage::BodyLocation;
use mercs_sim::mech::{MechState, SECTION_COUNT};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::mission_runtime::presented::{DESCENDING, Deaths, Shown, Told};
use mercs_sim::movement::Vector3;
use mercs_sim::random::ClassicRandom;

const SCENE: &str = "bet1scn1";
const MECH: &str = "cat00std";
const CT: usize = BodyLocation::CenterTorso as usize;
const HEAD: usize = BodyLocation::Head as usize;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn settings(bytes: &[u8]) -> mercs_session::net_game::MatchSettings {
    mercs_server::match_settings(bytes, SCENE, MECH, Ruleset::ENHANCED).expect("the configuration")
}

/// The match with two pilots, stepped until pilot 0's Mech has started up
/// (the damage gate opens with it).
fn started(bytes: &[u8]) -> Session {
    let mut session = mercs_session::net_game::assemble_pilots(bytes, &settings(bytes), 2)
        .expect("the match assembles")
        .session;
    let idle = vec![ActionState::default(); 2];
    for _ in 0..2_000 {
        if session.runtime.pilots[0].mech.power.state == mercs_sim::movement::power::RUNNING {
            break;
        }
        session.step_pilots(&idle);
    }
    assert!(session.runtime.damage_live(), "blows land");
    session
}

fn id_of(runtime: &MissionRuntime, slot: usize) -> u32 {
    let handle: TargetHandle =
        runtime.actor_handles[runtime.ai[slot].actor_index].expect("a world actor");
    u32::from(handle.0)
}

/// Every AI actor of the match, and the pilots' throw lists, for the
/// record.
fn census(runtime: &MissionRuntime) {
    for (slot, actor) in runtime.ai.iter().enumerate() {
        let m = &actor.mech;
        let handle = runtime.actor_handles[actor.actor_index];
        println!(
            "  ai {slot}: handle {handle:?} class {} flies {} mech {} at ({:.0}, {:.0}, {:.0}), body origin {:.0} up",
            m.spec.actor_class,
            m.flies(),
            m.is_mech(),
            m.position.x,
            m.position.y,
            m.position.z,
            m.classic_origin().y - m.position.y
        );
    }
    for (p, pilot) in runtime.pilots.iter().enumerate() {
        let own: usize = pilot.section_throws.iter().map(Vec::len).sum();
        let placed: usize = pilot
            .actor_index
            .and_then(|i| runtime.section_throws.get(i))
            .map_or(0, |lists| lists.iter().map(Vec::len).sum());
        println!(
            "  pilot {p}: actor {:?}, its own throw lists {own} nodes, its placement's {placed}",
            pilot.actor_index
        );
    }
}

/// How a test kills an actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kill {
    /// Its centre torso taken to nothing: the handler throws its list, which
    /// on a vehicle is its whole body, and the actor dies.
    CentreTorso,
    /// Its head taken to nothing until the head arm's own draw kills it
    /// with the centre torso standing, as `flyer_wrecks`' test does: a
    /// flyer killed so falls whole.
    Head,
}

fn zero(m: &mut MechState, section: usize) {
    m.sections[section].internal = 0.0;
    m.sections[section].front_armor = 0.0;
    m.sections[section].rear_armor = 0.0;
}

/// One tick of the server's: the step, and its picture of the actor `id`.
fn step(session: &mut Session, world: &mut WorldView, id: u32) -> Pose {
    let idle = vec![ActionState::default(); session.runtime.pilots.len()];
    // His Mech kept whole and out of it.
    for pilot in &mut session.runtime.pilots {
        pilot.mech.sections = pilot.mech.undamaged;
    }
    world.step(session, &idle);
    let picture = world.picture(session);
    Pose::from_state(&picture.actors.get(&id).expect("the actor is sent").public)
}

/// **What the server's state says of the actor**, as the client's
/// `net_puppet::told` reads it off the wire: its sections destroyed
/// (visible damage code 2), dead, come apart, coming down.
fn told_of(pose: &Pose) -> Told {
    Told {
        lost: std::array::from_fn(|s| s < 8 && (pose.visible_damage >> (2 * s)) & 3 == 2),
        destroyed: pose.flags & FLAG_DESTROYED != 0,
        scattered: pose.flags & FLAG_SCATTERED != 0,
        descending: pose.velocity[1] < -DESCENDING,
    }
}

/// **The copy's actor posed as the client's `net_puppet::pose` poses it**,
/// for what a death reads: its place, its heading, its death mark, and each
/// section's visible damage (destroyed: marked, its structure gone; intact:
/// whole; damaged: half).
fn pose_copy(m: &mut MechState, pose: &Pose) {
    let at = Vector3 {
        x: pose.position[0] as f32,
        y: pose.position[1] as f32,
        z: pose.position[2] as f32,
    };
    m.position = at;
    m.integrated_position = at;
    let mut heading = pose.heading.to_degrees() % 360.0;
    if heading > 180.0 {
        heading -= 360.0;
    }
    m.heading_degrees = heading;
    m.destroyed = pose.flags & FLAG_DESTROYED != 0;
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

/// **The client's copy of the match**: assembled as the server's, never
/// stepped, its actor posed from the server's picture each tick and its
/// death presented as `net_play` presents it (then the effects advanced and
/// their sounds heard).
struct Copy {
    runtime: MissionRuntime,
    deaths: Deaths,
    random: ClassicRandom,
}

impl Copy {
    fn new(bytes: &[u8]) -> Self {
        Self {
            runtime: mercs_session::net_game::assemble_pilots(bytes, &settings(bytes), 2)
                .expect("the match assembles")
                .session
                .runtime,
            deaths: Deaths::default(),
            random: ClassicRandom::new(),
        }
    }

    fn present(&mut self, slot: usize, id: u32, pose: &Pose) -> (Shown, usize) {
        pose_copy(&mut self.runtime.ai[slot].mech, pose);
        let shown = self.deaths.present(&mut self.runtime, id, told_of(pose));
        let runtime = &mut self.runtime;
        let support = &runtime.support;
        let _ = runtime.effects.advance(
            1,
            &|at| support.height_at(at.x, at.z, at.y),
            &mut self.random,
        );
        let heard = runtime.present_effect_sounds(&mut self.random);
        (shown, heard)
    }
}

/// A thrown part as compared: its node, the section that threw it, and
/// whether it carries the wreck's model.
type Part = (i32, u8, bool);

fn parts_of(runtime: &MissionRuntime, id: u32) -> Vec<Part> {
    let mut parts: Vec<Part> = runtime
        .effects
        .parts()
        .iter()
        .filter(|p| p.owner == id)
        .map(|p| (p.node, p.section, p.wreck_model))
        .collect();
    parts.sort_unstable();
    parts
}

fn count_parts(runtime: &MissionRuntime, id: u32) -> usize {
    runtime
        .effects
        .parts()
        .iter()
        .filter(|p| p.owner == id)
        .count()
}

fn burn_of(runtime: &MissionRuntime, id: u32) -> Option<Vector3> {
    runtime
        .effects
        .wrecks()
        .iter()
        .find(|w| w.of == Some(id))
        .map(|w| w.position)
}

fn apart(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// What became of one vehicle killed on the server, tick by tick, and of
/// its copy.
#[derive(Debug, Default)]
#[allow(dead_code, reason = "printed with the result")]
struct Death {
    /// The ticks the kill took.
    died_after: u32,
    /// Where single player lit the death (its burn's place on the death's
    /// tick), the model's frame there (what the client lit it at before),
    /// and where the copy lit it.
    lit: Option<Vector3>,
    frame: Vector3,
    copy_lit: Option<Vector3>,
    /// The parts single player threw on the death's tick, and the copy.
    thrown_at_death: Vec<Part>,
    copy_thrown_at_death: Vec<Part>,
    /// The ticks after the death of its wreck's first supported tick and of
    /// its coming apart, the parts the scatter threw, and the copy's.
    landed: Option<u32>,
    scattered: Option<u32>,
    thrown_by_scatter: usize,
    copy_scattered: Option<u32>,
    copy_thrown_by_scatter: u64,
    /// The tick after the death the server's picture said it had come
    /// apart, and every flag sent.
    told_scattered: Option<u32>,
    flags_sent: std::collections::BTreeSet<u8>,
    /// Its frame's drop and its burn's, world units, and the copy's burn's.
    frame_drop: f32,
    burn_drop: f32,
    copy_burn_drop: f32,
    /// The furthest the copy's burn stood from single player's, world units.
    burn_apart: f32,
    /// The sounds the copy asked for of its effects, and whether the death's
    /// blast was among them.
    copy_heard: usize,
    copy_heard_the_blast: bool,
}

/// **Kill the AI actor at `slot` on the server** and step `ticks` more,
/// saying what single player did, what the server sent, and what the
/// client's copy drew from it.
fn kill_and_watch(bytes: &[u8], slot: usize, kill: Kill, ticks: u32) -> Death {
    let mut session = started(bytes);
    let mut copy = Copy::new(bytes);
    let mut world = WorldView::default();
    let id = id_of(&session.runtime, slot);
    assert_eq!(
        id_of(&copy.runtime, slot),
        id,
        "the copy names it as the server"
    );
    let blast = mercs_sim::effects::sound_at(mercs_sim::effects::DEATH_INDEX)
        .map(|(sound, _)| sound)
        .expect("the death's blast has a sound");
    let mut death = Death::default();
    let mut pose = step(&mut session, &mut world, id);
    copy.present(slot, id, &pose);
    while !session.runtime.ai[slot].mech.destroyed {
        death.died_after += 1;
        assert!(
            death.died_after < 4_000,
            "no kill in {} ticks",
            death.died_after
        );
        let m = &mut session.runtime.ai[slot].mech;
        match kill {
            Kill::CentreTorso => zero(m, CT),
            Kill::Head => {
                if !m.destroyed_marks[HEAD] {
                    zero(m, HEAD);
                }
            }
        }
        pose = step(&mut session, &mut world, id);
        if !session.runtime.ai[slot].mech.destroyed {
            copy.present(slot, id, &pose);
        }
    }
    if kill == Kill::Head {
        assert!(
            session.runtime.ai[slot].mech.sections[CT].internal > 0.0,
            "a head kill leaves the centre torso"
        );
    }
    let sounds_before = copy.runtime.sounds.len();
    let (shown, heard) = copy.present(slot, id, &pose);
    assert!(shown.died, "the copy drew the death: {shown:?}");
    death.copy_heard += heard;
    death.copy_heard_the_blast = copy.runtime.sounds[sounds_before..]
        .iter()
        .any(|s| s.resource == blast);
    death.lit = burn_of(&session.runtime, id);
    death.copy_lit = burn_of(&copy.runtime, id);
    death.frame = session.runtime.ai[slot].mech.position;
    death.thrown_at_death = parts_of(&session.runtime, id);
    death.copy_thrown_at_death = parts_of(&copy.runtime, id);
    death.flags_sent.insert(pose.flags);
    let (frame_then, burn_then) = (death.frame.y, death.lit.map_or(0.0, |b| b.y));
    let copy_burn_then = death.copy_lit.map_or(0.0, |b| b.y);
    let (mut frame_low, mut burn_low, mut copy_burn_low) = (frame_then, burn_then, copy_burn_then);
    for t in 1..=ticks {
        let before = count_parts(&session.runtime, id);
        pose = step(&mut session, &mut world, id);
        let (shown, heard) = copy.present(slot, id, &pose);
        death.copy_heard += heard;
        let m = &session.runtime.ai[slot].mech;
        if death.landed.is_none() && m.supported {
            death.landed = Some(t);
        }
        if death.scattered.is_none() && m.scattered {
            death.scattered = Some(t);
            death.thrown_by_scatter = count_parts(&session.runtime, id).saturating_sub(before);
        }
        if death.told_scattered.is_none() && pose.flags & FLAG_SCATTERED != 0 {
            death.told_scattered = Some(t);
        }
        if shown.scattered {
            death.copy_scattered = Some(t);
            death.copy_thrown_by_scatter = shown.thrown;
        }
        death.flags_sent.insert(pose.flags);
        frame_low = frame_low.min(m.position.y);
        if let Some(b) = burn_of(&session.runtime, id) {
            burn_low = burn_low.min(b.y);
            if let Some(c) = burn_of(&copy.runtime, id) {
                death.burn_apart = death.burn_apart.max(apart(b, c));
                copy_burn_low = copy_burn_low.min(c.y);
            }
        }
    }
    death.frame_drop = frame_then - frame_low;
    death.burn_drop = burn_then - burn_low;
    death.copy_burn_drop = copy_burn_then - copy_burn_low;
    death
}

fn flyer(runtime: &MissionRuntime) -> usize {
    (0..runtime.ai.len())
        .find(|&s| {
            runtime.ai[s].mech.flies() && runtime.actor_handles[runtime.ai[s].actor_index].is_some()
        })
        .expect("a flyer")
}

fn ground_vehicle(runtime: &MissionRuntime) -> Option<usize> {
    (0..runtime.ai.len()).find(|&s| {
        let m = &runtime.ai[s].mech;
        m.is_shared_family_vehicle()
            && !m.flies()
            && !m.is_emplacement()
            && runtime.actor_handles[runtime.ai[s].actor_index].is_some()
    })
}

/// What every case holds: the copy threw what single player threw when the
/// actor died, lit its death where single player lit it (to the wire's
/// quantum), carried its burn as single player's went, and heard the
/// blast.
fn judge_common(name: &str, death: &Death) {
    println!("{name}: {death:?}");
    assert!(
        !death.thrown_at_death.is_empty(),
        "{name}: single player threw its parts"
    );
    assert_eq!(
        death.copy_thrown_at_death, death.thrown_at_death,
        "{name}: the copy threw the same parts, from the same sections, of the same model"
    );
    let (lit, copy_lit) = (
        death.lit.expect("single player lit it"),
        death.copy_lit.expect("the copy lit it"),
    );
    assert!(
        apart(lit, copy_lit) < 50.0,
        "{name}: lit where single player lit it: {copy_lit:?} against {lit:?}"
    );
    assert!(
        death.burn_apart < 50.0,
        "{name}: the burn went where single player's went: {} apart at most",
        death.burn_apart
    );
    assert!(death.copy_heard_the_blast, "{name}: the blast heard");
}

/// **A helicopter killed through its centre torso is thrown whole where it
/// flew**, as single player throws it: the copy throws the same parts,
/// lights the death at its body 100 m up (not its frame on the ground),
/// hears the blast, and its burn stays where it died.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_helicopter_killed_through_its_centre_torso_is_thrown_whole_where_it_flew() {
    let bytes = archive();
    let air = {
        let session = started(&bytes);
        census(&session.runtime);
        flyer(&session.runtime)
    };
    let death = kill_and_watch(&bytes, air, Kill::CentreTorso, 600);
    judge_common("a helicopter killed through its centre torso", &death);
    let lit = death.lit.expect("lit");
    assert!(
        lit.y - death.frame.y > 5_000.0,
        "single player lit it at its body, far above its frame: {lit:?} against {:?}",
        death.frame
    );
    assert!(
        death.frame_drop.abs() < 1.0,
        "it did not fall: {}",
        death.frame_drop
    );
    assert!(death.scattered.is_none() && death.copy_scattered.is_none());
}

/// **A helicopter killed by its head falls whole and comes apart where it
/// lands**, as single player's does (V10): the server's picture says when
/// it comes apart, the copy throws the scatter's parts then, and its burn
/// comes down with it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_helicopter_killed_by_its_head_falls_and_comes_apart_where_it_lands() {
    let bytes = archive();
    let air = {
        let session = started(&bytes);
        flyer(&session.runtime)
    };
    let death = kill_and_watch(&bytes, air, Kill::Head, 1_200);
    let name = "a helicopter killed by its head";
    println!("{name}: {death:?}");
    assert!(
        death.frame_drop > 1_000.0,
        "{name}: it fell: {}",
        death.frame_drop
    );
    assert!(death.burn_drop > 1_000.0, "{name}: its burn came down");
    assert!(
        (death.copy_burn_drop - death.burn_drop).abs() < 50.0,
        "{name}: the copy's burn came down as far: {} against {}",
        death.copy_burn_drop,
        death.burn_drop
    );
    assert!(
        death.burn_apart < 50.0,
        "{name}: {} apart",
        death.burn_apart
    );
    let scattered = death.scattered.expect("it came apart where it landed");
    assert_eq!(
        death.told_scattered,
        Some(scattered),
        "{name}: the server said so that tick"
    );
    assert_eq!(
        death.copy_scattered,
        Some(scattered),
        "{name}: the copy came apart then"
    );
    assert!(
        death.thrown_by_scatter > 0,
        "{name}: the scatter threw parts"
    );
    assert_eq!(
        death.copy_thrown_by_scatter as usize, death.thrown_by_scatter,
        "{name}: the copy threw as many"
    );
    assert!(death.copy_heard_the_blast, "{name}: the blast heard");
}

/// **A ground vehicle's death is drawn where it died**, its parts thrown
/// and its death lit as single player's.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_ground_vehicles_death_is_drawn_where_it_died() {
    let bytes = archive();
    let ground = {
        let session = started(&bytes);
        ground_vehicle(&session.runtime)
    };
    let Some(ground) = ground else {
        panic!("{SCENE} has no ground vehicle");
    };
    let death = kill_and_watch(&bytes, ground, Kill::CentreTorso, 600);
    judge_common("a ground vehicle killed through its centre torso", &death);
    assert!(
        death.frame_drop.abs() < 1.0,
        "it did not move: {}",
        death.frame_drop
    );
}
