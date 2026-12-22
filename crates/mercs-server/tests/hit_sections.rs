//! **Which section a shot on another pilot's Mech damages** (ADR 0129; the
//! owner's flight of `df30113c` on FRE2: "firing only at a bot mech's leg
//! ... the damage seemed to be applying sometimes to one leg, sometimes to
//! the other leg ... and frequently also to the cockpit (not being struck at
//! all)").
//!
//! The match as the server assembles it for `Fly-Fleet.ps1 -Net -Map FRE2`
//! (`find_map`, `map_seats`, `assemble_match`; four seats, every one a
//! `cat00std`), stepped as the server steps it. One Mech stands still; another
//! stands 20 to 30 m from it (the first bearing in its front and left arcs
//! with a clear line) and fires one torso weapon at the drawn centre of its
//! left leg's largest part: the part box the client draws there, the
//! placement's own throw list, lifted onto the feet as the chassis is drawn.
//! Per shot, counted: where the shot entered (in the target's own frame),
//! the section the server damaged, the section the drawn Mech has on that
//! line (the resolver asked with the placement's part boxes and pivot), and
//! the sections the wire then calls damaged (the snapshot's two bits a
//! section, which the client's doll and pane read). The target is restored
//! whole before every tick, so each shot meets the whole Mech.
//!
//! Three targets: **another pilot** (pilot 1, a bot's seat: the owner's
//! case), **pilot 0** (the seat the assembly always gave his chassis's part
//! boxes), and **an AI actor in a bot's seat** (`assemble_match`'s bots:
//! single player's resolver, on the same map and chassis). A second pair
//! twists the target's torso 60 degrees and aims at its cockpit.
//!
//! Archive tests: `MERCS_PRJ` names the archive, the MercNet maps beside it.
//!
//! ```text
//! cargo test --release -p mercs-server --test hit_sections -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_campaign::ruleset::Ruleset;
use mercs_net::interp::Pose;
use mercs_server::world_view::WorldView;
use mercs_session::Session;
use mercs_sim::damage::BodyLocation;
use mercs_sim::mech::{MechInput, MechState, SECTION_COUNT};
use mercs_sim::mission_runtime::{MissionRuntime, PartThrow, TorsoTwist};
use mercs_sim::movement::Vector3;

const MAP: &str = "FRE2";
const MECH: &str = "cat00std";
const SEATS: usize = 4;
/// How long the trigger is held once a line is found, ticks (20 s).
const FIRING: u32 = 3_620;
/// How long a stand is tried for a first shot on the target, ticks.
const TRYING: u32 = 700;

const NAMES: [&str; SECTION_COUNT] = ["HD", "LT", "CT", "RT", "LA", "RA", "LL", "RL"];

fn archive() -> (String, Vec<u8>) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive");
    (path, bytes)
}

/// The match as `mercs-server --map FRE2 --pilots 4` assembles it, with the
/// seats `bots` names an AI actor's.
fn assembled(path: &str, bytes: &[u8], bots: &[usize]) -> Session {
    let (map, _) = mercs_server::find_map(std::path::Path::new(path), MAP).expect("the map");
    let settings = mercs_server::match_settings(bytes, &map.scene(), MECH, Ruleset::ENHANCED)
        .expect("the configuration");
    let seats = mercs_server::map_seats(bytes, &map, SEATS, &[MECH.to_owned()]).expect("the seats");
    mercs_session::net_game::assemble_match(bytes, &settings, &map, &seats, bots)
        .expect("the match assembles")
        .session
}

/// A Mech of the match: a pilot's or an AI actor's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Pilot(usize),
    Ai(usize),
}

fn mech(runtime: &MissionRuntime, who: Who) -> &MechState {
    match who {
        Who::Pilot(p) => &runtime.pilots[p].mech,
        Who::Ai(a) => &runtime.ai[a].mech,
    }
}

fn mech_mut(runtime: &mut MissionRuntime, who: Who) -> &mut MechState {
    match who {
        Who::Pilot(p) => &mut runtime.pilots[p].mech,
        Who::Ai(a) => &mut runtime.ai[a].mech,
    }
}

fn actor_index(runtime: &MissionRuntime, who: Who) -> usize {
    match who {
        Who::Pilot(p) => runtime.pilots[p].actor_index.expect("a placed pilot"),
        Who::Ai(a) => runtime.ai[a].actor_index,
    }
}

fn id_of(runtime: &MissionRuntime, who: Who) -> u32 {
    let handle = runtime.actor_handles[actor_index(runtime, who)].expect("a world actor");
    u32::from(handle.0)
}

fn total(m: &MechState, s: usize) -> f32 {
    m.sections[s].front_armor + m.sections[s].rear_armor + m.sections[s].internal
}

fn whole(m: &mut MechState) {
    m.sections = m.undamaged;
    m.destroyed_marks = [false; SECTION_COUNT];
}

/// What the target is shot at, and how it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Aim {
    /// The section whose largest part is aimed at.
    section: BodyLocation,
    /// The target's own torso pan, degrees (its pilot's, or its AI's input).
    twist: f32,
}

/// Every AI actor parked, as the leg diagnostic parks them (nothing moves
/// or shoots back), an AI target's torso held at `twist` (its ramp set, as
/// the client's puppet sets it; a parked AI does not turn its own).
fn park(runtime: &mut MissionRuntime, target: Who, twist: f32) {
    for (a, actor) in runtime.ai.iter_mut().enumerate() {
        actor.rules.state = mercs_sim::ai::UNASSIGNED_STATE;
        actor.input = MechInput::default();
        if target == Who::Ai(a) {
            actor.mech.torso_pan_ramp.current = twist;
            actor.mech.torso_pan_ramp.target = twist;
        }
    }
}

fn step(runtime: &mut MissionRuntime, inputs: &[MechInput], target: Who, twist: f32) {
    park(runtime, target, twist);
    let mut inputs = inputs.to_vec();
    if let Who::Pilot(p) = target {
        inputs[p].torso_pan = twist;
    }
    let _ = runtime.step_pilots(&inputs);
}

/// Into the Mech's own frame by its heading (the inverse of
/// [`PartThrow::place`]).
fn local(m: &MechState, at: Vector3) -> Vector3 {
    let (sin, cos) = m.heading_degrees.to_radians().sin_cos();
    let (dx, dy, dz) = (
        at.x - m.position.x,
        at.y - m.position.y,
        at.z - m.position.z,
    );
    Vector3 {
        x: dx * cos - dz * sin,
        y: dy,
        z: dx * sin + dz * cos,
    }
}

/// One shot as measured.
#[derive(Debug, Clone, Copy)]
struct Shot {
    at: Vector3,
    direction: Vector3,
    /// The sections the server took armour or structure from on the shot's
    /// tick.
    damaged: [bool; SECTION_COUNT],
    /// The sections the wire then called damaged or destroyed.
    told: [bool; SECTION_COUNT],
}

/// What the shots at one target came to.
#[derive(Debug, Default)]
struct Tally {
    shots: usize,
    /// Per section: the shots the server damaged it with, the shots whose
    /// line the drawn Mech meets it on, and the shots the wire called it
    /// damaged after.
    server: [u32; SECTION_COUNT],
    drawn: [u32; SECTION_COUNT],
    told: [u32; SECTION_COUNT],
    /// The shots whose server section was the drawn one, and whose wire
    /// sections were the server's.
    server_is_drawn: u32,
    told_is_server: u32,
}

fn row(counts: &[u32; SECTION_COUNT]) -> String {
    NAMES
        .iter()
        .zip(counts)
        .filter(|(_, n)| **n > 0)
        .map(|(name, n)| format!("{name} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The target's part to aim at: the largest of `section`'s own parts on the
/// placement's list, placed as the client draws it (its twist carried for a
/// part the torso turns).
fn aim_point(placed: &PartThrow, m: &MechState, twist: TorsoTwist) -> Vector3 {
    let offset = if placed.turns_with_torso {
        twist.place(placed.offset)
    } else {
        placed.offset
    };
    PartThrow { offset, ..*placed }.place(m.position, m.heading_degrees)
}

/// The shooter stood `range` from the target on `bearing` (degrees off its
/// nose; negative toward its left), facing it, settled; its torso aimed at
/// the part; the inputs that hold the aim and fire.
#[allow(clippy::too_many_arguments)]
fn stand_and_aim(
    runtime: &mut MissionRuntime,
    shooter: usize,
    target: Who,
    part: &PartThrow,
    aim: Aim,
    bearing: f32,
    range: f32,
    idle: &[MechInput],
) -> (Vec<MechInput>, String) {
    let t = mech(runtime, target).clone();
    let (fx, fz) = (t.heading_degrees + bearing).to_radians().sin_cos();
    let stand = Vector3 {
        x: t.position.x + fx * range,
        y: t.position.y,
        z: t.position.z + fz * range,
    };
    let facing = (t.position.x - stand.x)
        .atan2(t.position.z - stand.z)
        .to_degrees();
    {
        let m = &mut runtime.pilots[shooter].mech;
        m.position = stand;
        m.integrated_position = stand;
        m.heading_degrees = facing;
        runtime.pilots[shooter].previous_position = stand;
    }
    if let Some(index) = runtime.pilots[shooter].actor_index {
        if let Some(placement) = runtime.actors.get_mut(index) {
            placement.x = stand.x;
            placement.y = stand.y;
            placement.z = stand.z;
            placement.heading_degrees = facing;
        }
        if let Some(handle) = runtime.actor_handles[index] {
            runtime.world.set_position(handle, stand);
        }
    }
    for _ in 0..120 {
        step(runtime, idle, target, aim.twist);
    }
    let t = mech(runtime, target).clone();
    // The twist as drawn: the server's angles about the chassis's own
    // pivot (the placement's, which the client poses the model by).
    let index = actor_index(runtime, target);
    let twist = TorsoTwist {
        pivot: runtime.torso_pivots[index],
        ..runtime.torso_twist_of_actor(index)
    };
    let aim_at = aim_point(part, &t, twist);
    let s = runtime.pilots[shooter].mech.clone();
    let (slot, location, damage) = s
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
        .map(|(slot, m)| (slot, m.location, m.class.damage_per_projectile))
        .expect("a torso weapon");
    let muzzle = runtime
        .actor_muzzles
        .get(runtime.pilots[shooter].actor_index.unwrap_or(usize::MAX))
        .copied()
        .flatten()
        .and_then(|o| {
            o.offset(
                location,
                s.heading_degrees,
                s.heading_degrees,
                s.torso_articulation().pitch,
            )
        })
        .map_or(
            Vector3 {
                x: s.position.x,
                y: s.position.y + 800.0,
                z: s.position.z,
            },
            |o| Vector3 {
                x: s.position.x + o.x,
                y: s.position.y + o.y,
                z: s.position.z + o.z,
            },
        );
    let to = Vector3 {
        x: aim_at.x - muzzle.x,
        y: aim_at.y - muzzle.y,
        z: aim_at.z - muzzle.z,
    };
    let flat = (to.x * to.x + to.z * to.z).sqrt();
    let pitch = to.y.atan2(flat).to_degrees();
    let mut pan = to.x.atan2(to.z).to_degrees() - s.heading_degrees;
    while pan > 180.0 {
        pan -= 360.0;
    }
    while pan < -180.0 {
        pan += 360.0;
    }
    let aim_local = local(&t, aim_at);
    let said = format!(
        "shooter pilot {shooter} {range:.0} away on bearing {bearing:.0} at y {:.0}, target at ({:.0}, {:.0}, {:.0}) heading {:.1} twist {:.1}; weapon slot {slot} ({location:?}, {damage} damage); aim at {:?}'s part (node {}, r {:.0}) local ({:.0}, {:.0}, {:.0}); pan {pan:.2} pitch {pitch:.2}",
        s.position.y,
        t.position.x,
        t.position.y,
        t.position.z,
        t.heading_degrees,
        twist.pan_degrees,
        aim.section,
        part.node,
        part.radius,
        aim_local.x,
        aim_local.y,
        aim_local.z,
    );
    let hold = MechInput {
        torso_pan: pan,
        torso_tilt: pitch * 2.0,
        selected_weapon: Some(slot),
        ..MechInput::default()
    };
    let mut inputs = idle.to_vec();
    inputs[shooter] = hold;
    for _ in 0..180 {
        step(runtime, &inputs, target, aim.twist);
    }
    inputs[shooter] = MechInput { fire: true, ..hold };
    (inputs, said)
}

/// The trigger held `ticks`: every shot that struck the target, and how
/// many struck something else.
fn fire(
    session: &mut Session,
    inputs: &[MechInput],
    shooter: usize,
    target: Who,
    twist: f32,
    ticks: u32,
) -> (Vec<Shot>, u32) {
    let id = id_of(&session.runtime, target);
    let mut shots: Vec<Shot> = Vec::new();
    let mut elsewhere = 0u32;
    let world = WorldView::default();
    for _ in 0..ticks {
        whole(mech_mut(&mut session.runtime, target));
        whole(&mut session.runtime.pilots[shooter].mech);
        let before: Vec<f32> = (0..SECTION_COUNT)
            .map(|s| total(mech(&session.runtime, target), s))
            .collect();
        step(&mut session.runtime, inputs, target, twist);
        let impacts: Vec<_> = session
            .runtime
            .step_impacts
            .iter()
            .filter(|i| i.target == id)
            .copied()
            .collect();
        elsewhere += session
            .runtime
            .step_impacts
            .iter()
            .filter(|i| i.target != id)
            .count() as u32;
        if impacts.is_empty() {
            continue;
        }
        let m = mech(&session.runtime, target);
        let damaged: [bool; SECTION_COUNT] =
            std::array::from_fn(|s| total(m, s) < before[s] - 1e-3);
        let picture = world.picture(session);
        let pose = Pose::from_state(&picture.actors.get(&id).expect("the target is sent").public);
        let told: [bool; SECTION_COUNT] =
            std::array::from_fn(|s| (pose.visible_damage >> (2 * s)) & 3 != 0);
        for impact in impacts {
            shots.push(Shot {
                at: impact.position,
                direction: impact.direction,
                damaged,
                told,
            });
        }
    }
    (shots, elsewhere)
}

/// **`shooter` fires at `target`'s part** from the first stand with a line.
fn fire_at(session: &mut Session, shooter: usize, target: Who, aim: Aim, label: &str) -> Tally {
    let pilots = session.runtime.pilots.len();
    let idle = vec![MechInput::default(); pilots];
    let running = mercs_sim::movement::power::RUNNING;
    for _ in 0..3_000 {
        if session
            .runtime
            .pilots
            .iter()
            .all(|p| p.mech.power.state == running)
            && session.runtime.damage_live()
        {
            break;
        }
        step(&mut session.runtime, &idle, target, 0.0);
    }
    assert!(session.runtime.damage_live(), "{label}: blows land");
    let runtime = &mut session.runtime;
    let target_index = actor_index(runtime, target);
    let id = id_of(runtime, target);
    // The drawn Mech: the placement's part boxes, which the client draws.
    let placed = runtime.section_throws[target_index].clone();
    let section = aim.section as usize;
    let part: PartThrow = placed[section]
        .iter()
        .filter(|t| t.part.is_some() && usize::from(t.section) == section)
        .max_by(|a, b| a.radius.total_cmp(&b.radius))
        .copied()
        .unwrap_or_else(|| panic!("{label}: the placement has a part in {:?}", aim.section));
    let live: usize = match target {
        Who::Pilot(p) => runtime.pilots[p].section_throws.iter().map(Vec::len).sum(),
        Who::Ai(a) => runtime.section_throws[runtime.ai[a].actor_index]
            .iter()
            .map(Vec::len)
            .sum(),
    };
    let placed_nodes: usize = placed.iter().map(Vec::len).sum();
    let pivot = match target {
        Who::Pilot(p) => runtime.pilots[p].torso_pivot,
        Who::Ai(a) => runtime.torso_pivots[runtime.ai[a].actor_index],
    };
    println!(
        "{label}: target {target:?} (id {id}); the server's part boxes for it {live} nodes, its placement's {placed_nodes}; its torso pivot {pivot:?}"
    );

    // The first stand from which a shot strikes it: its front, then its
    // left (where the left leg is not behind the right), then its right.
    let mut found = None;
    'stands: for range in [3_000.0, 2_000.0] {
        for bearing in [0.0, -30.0, -60.0, -90.0, 30.0, 60.0, 90.0] {
            let (inputs, said) = stand_and_aim(
                &mut session.runtime,
                shooter,
                target,
                &part,
                aim,
                bearing,
                range,
                &idle,
            );
            let (tried, _) = fire(session, &inputs, shooter, target, aim.twist, TRYING);
            if !tried.is_empty() {
                found = Some((inputs, said));
                break 'stands;
            }
            println!("{label}: no shot struck it from {range:.0} on bearing {bearing:.0}");
        }
    }
    let (inputs, said) = found.unwrap_or_else(|| panic!("{label}: no stand had a line"));
    println!("{label}: {said}");
    let (shots, elsewhere) = fire(session, &inputs, shooter, target, aim.twist, FIRING);

    // **What the drawn Mech has on each shot's line**: the resolver asked
    // with the placement's part boxes and pivot (the target stood still, so
    // its pose is the pose it was shot in).
    let runtime = &mut session.runtime;
    let kept = if let Who::Pilot(p) = target {
        let kept = (
            runtime.pilots[p].section_throws.clone(),
            runtime.pilots[p].torso_pivot,
        );
        runtime.pilots[p].section_throws = placed.clone();
        runtime.pilots[p].torso_pivot = runtime.torso_pivots[target_index];
        Some(kept)
    } else {
        None
    };
    let t = mech(runtime, target).clone();
    let mut tally = Tally {
        shots: shots.len(),
        ..Tally::default()
    };
    for (n, shot) in shots.iter().enumerate() {
        let drawn = runtime
            .probe_impact(target_index, shot.at, shot.direction, 0)
            .map(|hit| hit.location as usize);
        let server: Vec<usize> = (0..SECTION_COUNT).filter(|&s| shot.damaged[s]).collect();
        let told: Vec<usize> = (0..SECTION_COUNT).filter(|&s| shot.told[s]).collect();
        for &s in &server {
            tally.server[s] += 1;
        }
        for &s in &told {
            tally.told[s] += 1;
        }
        if let Some(d) = drawn {
            tally.drawn[d] += 1;
        }
        if server.len() == 1 && drawn == Some(server[0]) {
            tally.server_is_drawn += 1;
        }
        if told == server {
            tally.told_is_server += 1;
        }
        if n < 8 {
            let at = local(&t, shot.at);
            println!(
                "  shot {n}: entered at local ({:.0}, {:.0}, {:.0}); server damaged {:?}, drawn {:?}, wire {:?}",
                at.x,
                at.y,
                at.z,
                server.iter().map(|&s| NAMES[s]).collect::<Vec<_>>(),
                drawn.map(|s| NAMES[s]),
                told.iter().map(|&s| NAMES[s]).collect::<Vec<_>>(),
            );
        }
    }
    if let (Who::Pilot(p), Some((throws, pivot))) = (target, kept) {
        runtime.pilots[p].section_throws = throws;
        runtime.pilots[p].torso_pivot = pivot;
    }
    println!(
        "{label}: {} shots on it ({elsewhere} struck something else): server [{}], drawn [{}], wire [{}]; server = drawn on {}, wire = server on {}",
        tally.shots,
        row(&tally.server),
        row(&tally.drawn),
        row(&tally.told),
        tally.server_is_drawn,
        tally.told_is_server,
    );
    tally
}

/// The three targets shot at `aim`: another pilot, pilot 0, an AI actor in
/// a bot's seat.
fn three(path: &str, bytes: &[u8], aim: Aim) -> [(&'static str, Tally); 3] {
    let what = format!("{:?}, twist {}", aim.section, aim.twist);
    let mut pilots = assembled(path, bytes, &[]);
    let other = fire_at(
        &mut pilots,
        0,
        Who::Pilot(1),
        aim,
        &format!("another pilot (pilot 1), {what}"),
    );
    let mut pilots = assembled(path, bytes, &[]);
    let first = fire_at(
        &mut pilots,
        1,
        Who::Pilot(0),
        aim,
        &format!("pilot 0, {what}"),
    );
    let mut with_bot = assembled(path, bytes, &[1]);
    let ai = with_bot.runtime.bots[0].ai;
    let bot = fire_at(
        &mut with_bot,
        0,
        Who::Ai(ai),
        aim,
        &format!("an AI actor in seat 1, {what}"),
    );
    [
        ("another pilot", other),
        ("pilot 0", first),
        ("an AI actor", bot),
    ]
}

fn report(aim: Aim, tallies: &[(&'static str, Tally); 3]) {
    let s = aim.section as usize;
    for (label, tally) in tallies {
        println!(
            "{:?} twist {}: {label}: {} shots, {} {} by the server, {} drawn, the wire as the server on {}",
            aim.section,
            aim.twist,
            tally.shots,
            tally.server[s],
            NAMES[s],
            tally.drawn[s],
            tally.told_is_server
        );
    }
}

/// **What every target holds**: enough shots struck it, every one damaged
/// the one section the drawn Mech has on its line, and the wire then said
/// the server's sections, no more and no fewer.
fn judge(aim: Aim, tallies: &[(&'static str, Tally); 3]) {
    for (label, tally) in tallies {
        assert!(
            tally.shots >= 10,
            "{label}: {} shots struck it",
            tally.shots
        );
        assert_eq!(
            tally.server_is_drawn as usize,
            tally.shots,
            "{label}, {aim:?}: the server damaged the drawn section on every shot: server [{}], drawn [{}]",
            row(&tally.server),
            row(&tally.drawn)
        );
        assert_eq!(
            tally.told_is_server as usize, tally.shots,
            "{label}, {aim:?}: the wire told the server's sections"
        );
    }
}

/// **Shots at another pilot's leg damage the leg the client draws**, as
/// shots at pilot 0's and at an AI actor's do (the first row, was
/// `a_shot_at_another_pilots_leg_damages_the_leg_the_client_draws`).
///
/// **And a shot at a twisted pilot's cockpit meets the part the client
/// draws on its line** (the second row, was
/// `a_shot_at_a_twisted_pilots_cockpit_damages_his_head`): the boxes the
/// torso carries turn about his own pivot, as an AI's do. (From the AI's
/// stand, square to its left, its twisted cockpit is behind its left arm, and
/// the arm takes the shots, so that row asks the first two tallies only.)
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn a_shot_at_another_pilot_damages_the_section_the_client_draws() {
    let (path, bytes) = archive();
    for (section, twist, asked, what) in [
        (
            BodyLocation::LeftLeg,
            0.0,
            3,
            "every shot at the left leg damaged the left leg",
        ),
        (
            BodyLocation::Head,
            60.0,
            2,
            "every shot at the twisted cockpit damaged the head",
        ),
    ] {
        let aim = Aim { section, twist };
        let tallies = three(&path, &bytes, aim);
        report(aim, &tallies);
        judge(aim, &tallies);
        for (label, tally) in &tallies[..asked] {
            assert_eq!(
                tally.server[section as usize] as usize, tally.shots,
                "{label}: {what}"
            );
        }
    }
}

/// **Single player's own case, the control**: bet1scn1 assembled as a
/// single-player flight assembles it (one pilot, the launch's `cat00std`,
/// no net game), the player standing 20 to 30 m from the first AI Mech and
/// firing at the drawn centre of its left leg's largest part.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn in_single_player_a_shot_at_an_ai_mechs_leg_damages_that_leg() {
    let (_, bytes) = archive();
    let settings = mercs_server::match_settings(&bytes, "bet1scn1", MECH, Ruleset::ENHANCED)
        .expect("the configuration");
    let rules = mercs_session::rules::FlightRules::of(settings.launch.ruleset);
    let mut session = mercs_session::assembly::assemble(
        &bytes,
        &[],
        None,
        Some(&settings.launch),
        &rules,
        mercs_session::world_repair::options(&rules),
    )
    .expect("the mission assembles")
    .session;
    assert_eq!(session.runtime.pilots.len(), 1, "single player's one pilot");
    let leg = BodyLocation::LeftLeg as usize;
    let ai = (0..session.runtime.ai.len())
        .find(|&a| {
            let runtime = &session.runtime;
            let actor = &runtime.ai[a];
            actor.mech.is_mech()
                && !actor.mech.destroyed
                && runtime.actor_handles[actor.actor_index].is_some()
                && runtime.section_throws[actor.actor_index][leg]
                    .iter()
                    .any(|t| t.part.is_some() && usize::from(t.section) == leg)
        })
        .expect("an AI Mech");
    let aim = Aim {
        section: BodyLocation::LeftLeg,
        twist: 0.0,
    };
    let label = "single player, an AI Mech";
    let tally = fire_at(&mut session, 0, Who::Ai(ai), aim, label);
    let tallies = [(label, tally)];
    for (label, tally) in &tallies {
        assert!(
            tally.shots >= 10,
            "{label}: {} shots struck it",
            tally.shots
        );
        assert_eq!(
            tally.server_is_drawn as usize, tally.shots,
            "{label}: the drawn section on every shot"
        );
        assert_eq!(
            tally.server[leg] as usize, tally.shots,
            "{label}: every shot at the left leg damaged the left leg"
        );
    }
}
