//! **A hired aerotech pilot flies with the lance** (`RULE` 149, ADR 0321;
//! the owner, 23 December 2026: "Build the original's fighter with its faults
//! fixed, single player first").
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test hired_aerotech -- --ignored --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::ruleset::{HiredFighter, Ruleset};
use mercs_campaign::{hired_aerotech, save};
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::flight_record::SimInput;
use mercs_session::rules::FlightRules;
use mercs_sim::mission_runtime::AiActor;

/// The campaign's maps whose briefing lets him come (`SDSC`, three starmates).
const SCENES: [&str; 38] = [
    "bet1scn1", "bet2scn1", "bet3scn1", "bet4scn1", "bet5scn1", "gra1scn1", "gra2scn1", "gra3scn1",
    "gra4scn1", "gra5scn1", "iva1scn1", "iva2scn1", "iva3scn1", "iva4scn1", "lut1scn1", "lut2scn1",
    "lut3scn1", "lut4scn1", "lut5scn1", "lut6scn1", "mcc1scn1", "mcc2scn1", "mcc3scn1", "mcc5scn1",
    "mcc6scn1", "mcc7scn1", "sig1scn1", "spa1scn1", "spa2scn1", "tra1scn1", "tra2scn1", "tra3scn1",
    "tra4scn1", "wol1scn1", "wol2scn1", "wol3scn1", "wol4scn1", "wol5scn1",
];
/// Ticks a second.
const SECOND: i32 = 181;
/// John Gutierrez's block (`aerotec5`): his own, and no lance member's.
const GUTIERREZ: [i16; 8] = [3, 2000, 500, 500, 1, 0, 5, 0];
/// *Attack My Target* and *Join Formation* in the command table.
const ATTACK: usize = 2;
const JOIN: usize = 3;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn slot(bytes: &[u8], designation: &str, person: i32, attributes: [i16; 8]) -> LanceSlot {
    LanceSlot {
        mech: Mech {
            identity: None,
            chassis_key: designation[..3].to_owned(),
            designation: designation.to_owned(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: mercs_assets::mission_runtime::authored_config(bytes, designation)
                .expect("the configuration is in the archive"),
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
        },
        person: Some(person),
        person_name: format!("Pilot {person}"),
        attributes,
        livery: None,
    }
}

fn launch(bytes: &[u8], scene: &str, wingmen: usize, ruleset: Ruleset) -> Launch {
    const CREW: [i16; 8] = [1, 500, 300, 400, 1, 0, 0, 0];
    Launch {
        generated: None,
        crest: None,
        scene: scene.to_owned(),
        player: slot(bytes, "atl00std", 0, CREW),
        lance: (0..wingmen)
            .map(|n| slot(bytes, "cmd00std", n as i32 + 1, CREW))
            .collect(),
        aerotech: Some(slot(bytes, "aro00std", 9, GUTIERREZ)),
        star_index: 0,
        ruleset,
    }
}

/// The mission started from `launch`, read back from its codec first.
fn start(bytes: &[u8], launch: &Launch) -> Session {
    let restored = save::decode_launch(&save::encode_launch(launch)).expect("the launch reads");
    let rules = FlightRules::of(restored.ruleset);
    assembly::assemble(
        bytes,
        &[],
        None,
        Some(&restored),
        &rules,
        mercs_session::world_repair::options(&rules),
    )
    .expect("the mission assembles")
    .session
}

/// The player's group's actor at the aerotech's slot.
fn fighter(session: &Session) -> Option<&AiActor> {
    let runtime = &session.runtime;
    let group = runtime.pilots[0].group;
    runtime
        .ai
        .iter()
        .find(|a| a.group == group && a.formation_slot == hired_aerotech::FORMATION_SLOT)
}

/// How the fighter stands to the player: metres apart in plan, and metres
/// over the highest ground or roof under him.
fn standing(session: &Session) -> (f32, f32) {
    let runtime = &session.runtime;
    let at = fighter(session).expect("he flies").mech.position;
    let player = runtime.pilots[0].mech.position;
    let apart = ((at.x - player.x).powi(2) + (at.z - player.z).powi(2)).sqrt() / 100.0;
    let top = mercs_sim::craft_patrol::scenery_top_under(
        &runtime.scenery,
        &runtime.scenery_polygons,
        at.x,
        at.z,
        at.y,
    );
    (apart, (at.y - top) / 100.0)
}

/// Nobody shoots: every actor's weapons are out but the fighter's.
fn disarm(session: &mut Session) {
    let his = session.runtime.hired_fighter.expect("he flies").slot;
    for (slot, actor) in session.runtime.ai.iter_mut().enumerate() {
        if slot != his {
            actor.mech.slots.clear();
        }
    }
}

/// `MERCS_AEROTECH_LAUNCH=<file>` writes one of these launches for the client's
/// self-test (`MERCS_SELFTEST_LAUNCH`), on the scene
/// `MERCS_AEROTECH_SCENE` names.
#[test]
#[ignore = "needs the archive (MERCS_PRJ); writes a launch where MERCS_AEROTECH_LAUNCH says"]
fn a_launch_for_the_self_test() {
    let Some(file) = std::env::var_os("MERCS_AEROTECH_LAUNCH") else {
        return;
    };
    let scene = std::env::var("MERCS_AEROTECH_SCENE").unwrap_or_else(|_| "bet1scn1".into());
    let mut launch = launch(&archive(), &scene, 2, Ruleset::ENHANCED);
    // As `hired_aerotech::seat` names him.
    let him = launch.aerotech.as_mut().expect("he flies");
    him.mech.config.display_name = "Stuka".into();
    him.person_name = "Gutierrez".into();
    std::fs::write(file, save::encode_launch(&launch)).expect("the launch is written");
}

/// **He stands in slot 4 beside no, one, two and three wingmen**, 2 km
/// behind the player, on his own attributes, and the wingmen keep theirs.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn he_takes_the_leaders_slot_whatever_the_lance() {
    let bytes = archive();
    for wingmen in 0..=3 {
        let launch = launch(&bytes, "bet1scn1", wingmen, Ruleset::ENHANCED);
        let session = start(&bytes, &launch);
        let runtime = &session.runtime;
        let him = fighter(&session).expect("he flies");
        assert_eq!(him.mech.spec.actor_class, 2, "an aircraft");
        assert!(!him.engage_at_will, "he holds fire until he is sent");
        assert_eq!(
            him.config,
            mercs_sim::ai::AiConfiguration::from_serialized_state(GUTIERREZ),
            "his own block"
        );
        let (apart, _) = standing(&session);
        assert!((apart - 2_000.0).abs() < 1.0, "{wingmen}: {apart} m behind");
        let mut slots: Vec<i32> = runtime
            .ai
            .iter()
            .filter(|a| a.group == runtime.pilots[0].group)
            .map(|a| a.formation_slot)
            .collect();
        slots.sort_unstable();
        let mut wanted: Vec<i32> = (1..=wingmen as i32).collect();
        wanted.push(4);
        assert_eq!(slots, wanted);
    }
}

/// **Without the rule he stays behind**: Classic, a flight at the rule's
/// other value, and a launch that carries nobody.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn without_the_rule_he_stays_behind() {
    let bytes = archive();
    let mut off = Ruleset::ENHANCED;
    off.rules.hired_fighter = HiredFighter::Absent;
    for ruleset in [Ruleset::CLASSIC, off] {
        let launch = launch(&bytes, "bet1scn1", 2, ruleset);
        assert!(fighter(&start(&bytes, &launch)).is_none());
    }
    let mut nobody = launch(&bytes, "bet1scn1", 2, Ruleset::ENHANCED);
    nobody.aerotech = None;
    assert!(fighter(&start(&bytes, &nobody)).is_none());
}

fn near(session: &Session, at: mercs_sim::movement::Vector3) {
    let runtime = &session.runtime;
    for (n, t) in runtime.scenery.iter().enumerate() {
        let gap = |a: f32, lo: f32, hi: f32| (lo - a).max(a - hi).max(0.0);
        let d = gap(at.x, t.min.x, t.max.x)
            .max(gap(at.y, t.min.y, t.max.y))
            .max(gap(at.z, t.min.z, t.max.z));
        if d < 5_000.0 {
            let task = runtime
                .path_tasks
                .iter()
                .position(|p| p.colliders.iter().any(|c| c.scenery == n));
            println!(
                "   scenery {n} gap {:.0} m task {task:?} box {:?} {:?}",
                d / 100.0,
                t.min,
                t.max
            );
        }
    }
    for (n, a) in runtime.ai.iter().enumerate() {
        let p = a.mech.position;
        let d = ((p.x - at.x).powi(2) + (p.y - at.y).powi(2) + (p.z - at.z).powi(2)).sqrt();
        if d < 10_000.0 {
            println!(
                "   ai {n} {:.0} m class {} state {}",
                d / 100.0,
                a.mech.spec.actor_class,
                a.rules.state
            );
        }
    }
}

/// What a second of a trace read.
#[derive(Debug, Clone, Copy)]
struct Read {
    second: i32,
    /// Metres from the player, in plan.
    apart: f32,
    /// Metres over what is under him.
    over: f32,
    state: i16,
    /// Metres a second.
    speed: f32,
}

/// *In Formation*.
const FOLLOW: i16 = 5;

/// Fly `scene` for `seconds` under `drive`, reading him every second. On
/// every tick he stays clear of everything under him by his collision radius,
/// his height moves no faster than he can climb and never jumps, and nothing
/// has touched him by the end.
fn trace(
    bytes: &[u8],
    scene: &str,
    seconds: i32,
    drive: impl Fn(i32) -> ActionState,
) -> (Session, Vec<Read>) {
    let mut session = start(bytes, &launch(bytes, scene, 1, Ruleset::ENHANCED));
    disarm(&mut session);
    let whole = standing_armour(fighter(&session).expect("he flies"));
    let mut hurt = whole;
    let mut read = Vec::new();
    let (mut before, mut rise) = (None, None);
    println!(
        "{scene}\tsecond\tapart_m\tover_m\theight_m\tstate\tspeed_mps\theading\tplayer_x\tplayer_z\tx\tz"
    );
    for tick in 0..seconds * SECOND {
        session.step(&drive(tick / SECOND));
        let him = fighter(&session).expect("he flies");
        let (y, per_tick) = (
            him.mech.position.y,
            (him.mech.motion_x.velocity.powi(2) + him.mech.motion_z.velocity.powi(2)).sqrt(),
        );
        let (state, heading) = (him.rules.state, him.mech.heading_degrees);
        let at = him.mech.position;
        let (apart, over) = standing(&session);
        if over < 15.5 {
            println!("LOW {scene} tick {tick}: {over} m over what is under him");
            near(&session, at);
        }
        if let Some(before) = before {
            let now: f32 = y - before;
            assert!(
                now.abs() <= per_tick.max(1.0) * 1.01 + 0.5,
                "{scene} tick {tick}: {now} up"
            );
            if let Some(rise) = rise {
                let change: f32 = now - rise;
                if change.abs() > 1.0 {
                    println!("JUMP {scene} tick {tick}: {change} now {now} over {over}");
                    near(&session, at);
                }
            }
            rise = Some(now);
        }
        before = Some(y);
        let left = standing_armour(fighter(&session).expect("he flies"));
        if left < hurt {
            println!(
                "HURT {scene} tick {tick}: {hurt} to {left} at {at:?} over {over} state {state}"
            );
            hurt = left;
            near(&session, at);
        }
        if tick % SECOND == SECOND - 1 {
            let second = tick / SECOND + 1;
            let speed = per_tick * SECOND as f32 / 100.0;
            let player = session.runtime.pilots[0].mech.position;
            println!(
                "{scene}\t{second}\t{apart:.0}\t{over:.1}\t{:.1}\t{state}\t{speed:.1}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}",
                y / 100.0,
                heading.rem_euclid(360.0),
                player.x / 100.0,
                player.z / 100.0,
                at.x / 100.0,
                at.z / 100.0,
            );
            read.push(Read {
                second,
                apart,
                over,
                state,
                speed,
            });
        }
    }
    let left = standing_armour(fighter(&session).expect("he flies"));
    assert_eq!(left, whole, "{scene}: he met something");
    (session, read)
}

/// The player's handle, as an AI actor's target.
fn player_handle(session: &Session) -> u16 {
    let runtime = &session.runtime;
    let index = runtime.pilots[0].actor_index.expect("he is an actor");
    runtime.actor_handles[index].expect("he is in the world").0
}

/// **He follows**: a player walking for 80 seconds, turning for 40 and
/// standing for two minutes, over level ground, on a map whose own records
/// order an attack, and over hills. Once he has caught up he circles him at
/// 250 m and at speed: he neither hovers nor turns about over his head.
/// `wol2scn1` is where he left for a Mech that aimed at him, and after it
/// circled the actor in world slot 1.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn he_follows_a_player_who_walks_turns_and_stands() {
    let bytes = archive();
    let only = std::env::var("MERCS_AERO_SCENE").ok();
    for scene in ["bet1scn1", "wol2scn1", "gra4scn1"]
        .into_iter()
        .filter(|scene| only.as_deref().is_none_or(|one| one == *scene))
    {
        let (session, read) = trace(&bytes, scene, 240, |second| match second {
            0..80 => ActionState {
                throttle: 1.0,
                ..ActionState::default()
            },
            80..120 => ActionState {
                throttle: 0.6,
                turn: 0.5,
                ..ActionState::default()
            },
            _ => ActionState::default(),
        });
        let player = player_handle(&session);
        let targets = fighter(&session).unwrap().rules.targets;
        assert_eq!((targets.persistent, targets.working), (player, player));
        assert!(read.iter().all(|r| r.state == FOLLOW), "{scene}: he left");
        let caught = read.iter().find(|r| r.apart < 320.0).expect("he comes up");
        println!("{scene}: with him from second {}", caught.second);
        assert!(caught.second < 120, "{scene}: {caught:?}");
        for r in read.iter().filter(|r| r.second > caught.second + 10) {
            assert!((200.0..320.0).contains(&r.apart), "{scene}: {r:?}");
            assert!(r.speed > 25.0, "{scene}: {r:?}");
        }
        let mut heights: Vec<f32> = read.iter().map(|r| r.over).collect();
        heights.sort_by(f32::total_cmp);
        println!("{scene}: middle height {:.1} m", heights[heights.len() / 2]);
    }
}

/// **A DropShip that hunts him does not lead him off**: `gra2scn1`'s attacks
/// him on his way in, armed as it is, and he flies on to the player.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_dropship_after_him_does_not_lead_him_away() {
    let bytes = archive();
    let mut session = start(&bytes, &launch(&bytes, "gra2scn1", 1, Ruleset::ENHANCED));
    let slot = session.runtime.hired_fighter.expect("he flies").slot;
    let index = session.runtime.ai[slot].actor_index;
    let him = session.runtime.actor_handles[index].expect("in the world");
    let (mut hunted, mut nearest) = (0, f32::MAX);
    for second in 0..150 {
        for _ in 0..SECOND {
            session.step(&ActionState::default());
            // He is kept whole: what is asked is where he flies.
            for section in &mut session.runtime.ai[slot].mech.sections {
                section.internal = section.internal.max(10.0);
                section.front_armor = section.front_armor.max(10.0);
                section.rear_armor = section.rear_armor.max(10.0);
            }
        }
        let (apart, over) = standing(&session);
        nearest = nearest.min(apart);
        let hunter = session.runtime.ai.iter().any(|a| {
            a.mech.spec.actor_class == 8 && a.rules.targets.working == him.0 && a.rules.state == 3
        });
        hunted += i32::from(hunter);
        if second % 5 == 4 {
            println!("gra2scn1\t{second}\t{apart:.0}\t{over:.1}\thunted {hunter}");
        }
    }
    assert!(hunted > 0, "the DropShip comes after him");
    assert!(nearest < 320.0, "he comes to the player: {nearest} m");
}

/// **No record of the player's group sends him anywhere**, on any map that
/// lets him come: each is made the live one in turn, and he follows the
/// player on his own rules through all of them.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn no_record_of_the_players_group_sends_him_away() {
    let bytes = archive();
    let (mut scenes, mut records) = (0, 0);
    for scene in SCENES {
        for wingmen in [0, 1] {
            let mut session = start(&bytes, &launch(&bytes, scene, wingmen, Ruleset::ENHANCED));
            let player = player_handle(&session);
            let group = session.runtime.pilots[0].group;
            let star = session.runtime.mission.spec.stars.iter();
            let star = star.clone().position(|s| s.group_index == i32::from(group));
            let Some(star) = star else { continue };
            let count = session.runtime.mission.spec.stars[star].objectives.len();
            for record in 0..count {
                session.runtime.mission.current_objective[star] = Some(record);
                for _ in 0..SECOND {
                    session.step(&ActionState::default());
                }
                let rules = &fighter(&session).expect("he flies").rules;
                assert_eq!(rules.state, FOLLOW, "{scene} record {record}");
                assert_eq!(rules.targets.working, player, "{scene} record {record}");
            }
            records += count;
        }
        scenes += 1;
    }
    println!("{scenes} scenes, {records} records");
    assert!(scenes > 30);
}

/// The nearest living hostile to the player: its AI slot.
fn nearest_hostile(session: &Session) -> usize {
    let runtime = &session.runtime;
    let player = runtime.pilots[0].mech.position;
    let far = |slot: &usize| {
        let at = runtime.ai[*slot].mech.position;
        ((at.x - player.x).powi(2) + (at.z - player.z).powi(2)) as i64
    };
    (0..runtime.ai.len())
        .filter(|&slot| {
            let actor = &runtime.ai[slot];
            let hostile = runtime.actor_handles[actor.actor_index]
                .and_then(|handle| runtime.world.actors.get(i32::from(handle.slot())))
                .is_some_and(|object| {
                    object.allegiance == Some(mercs_sim::ai::ActorAllegiance::Opposing)
                });
            hostile && !actor.mech.destroyed && actor.mech.spec.actor_class == 1
        })
        .min_by_key(far)
        .expect("a hostile Mech")
}

/// A Mech's armour and structure left.
fn standing_armour(actor: &AiActor) -> f32 {
    let sections = actor.mech.sections.iter();
    sections
        .map(|s| s.front_armor + s.rear_armor + s.internal)
        .sum()
}

fn order(session: &mut Session, command: usize) {
    session.sim_input(SimInput::IssueOrder {
        addressee: hired_aerotech::FORMATION_SLOT,
        command,
    });
}

/// **He strikes the player's target and comes back**, and with no target he
/// is sent nowhere.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn he_strikes_the_players_target_and_comes_back() {
    let bytes = archive();
    let mut session = start(&bytes, &launch(&bytes, "bet1scn1", 1, Ruleset::ENHANCED));
    disarm(&mut session);
    let idle = ActionState::default();
    for _ in 0..100 * SECOND {
        session.step(&idle);
    }
    let state = |session: &Session| fighter(session).unwrap().rules.state;
    let following = state(&session);
    session.runtime.pilots[0].lock = None;
    order(&mut session, ATTACK);
    session.step(&idle);
    assert_eq!(state(&session), following, "no target, no strike");

    let target = nearest_hostile(&session);
    let index = session.runtime.ai[target].actor_index;
    let handle = session.runtime.actor_handles[index].expect("it is in the world");
    let before = standing_armour(&session.runtime.ai[target]);
    session.runtime.pilots[0].lock = Some(handle);
    order(&mut session, ATTACK);
    let read = |session: &Session, second: i32, what: &str| {
        let him = fighter(session).expect("he flies");
        let at = him.mech.position;
        let its = session.runtime.ai[target].mech.position;
        let to = ((at.x - its.x).powi(2) + (at.z - its.z).powi(2)).sqrt() / 100.0;
        let (apart, over) = standing(session);
        let left = standing_armour(&session.runtime.ai[target]);
        println!(
            "{what}\t{second}\tstate {}\tto_target {to:.0}\tto_player {apart:.0}\tover {over:.1}\ttarget {left:.1}\theat {:.0}",
            him.rules.state, him.mech.heat.current
        );
        (to, apart, left)
    };
    let mut shots = 0;
    let mut nearest = f32::MAX;
    for second in 1..=180 {
        for _ in 0..SECOND {
            session.step(&idle);
            shots += fighter(&session).unwrap().mech.last_shots.len();
        }
        nearest = nearest.min(read(&session, second, "strike").0);
    }
    let after = standing_armour(&session.runtime.ai[target]);
    println!("shots {shots}, nearest {nearest:.0} m, target {before:.1} to {after:.1}");
    assert!(shots > 0, "he fires");
    assert!(after < before, "he hits");
    order(&mut session, JOIN);
    let mut apart = f32::MAX;
    let mut shots = 0;
    for second in 1..=120 {
        for _ in 0..SECOND {
            session.step(&idle);
            shots += fighter(&session).unwrap().mech.last_shots.len();
        }
        apart = read(&session, second, "recall").1;
    }
    println!("recalled: {apart:.0} m, {shots} shots");
    assert_eq!(state(&session), following);
}

/// Send him at `handle` from the player's side and fly `seconds`: his state
/// each second, his shots, and the metres he came to it.
fn strike(
    session: &mut Session,
    handle: mercs_sim::ai::TargetHandle,
    seconds: i32,
    mut each: impl FnMut(&mut Session, i32) -> bool,
) -> (Vec<i16>, usize, f32) {
    session.runtime.pilots[0].lock = Some(handle);
    order(session, ATTACK);
    let (mut states, mut shots, mut nearest) = (Vec::new(), 0, f32::MAX);
    for second in 1..=seconds {
        for _ in 0..SECOND {
            session.step(&ActionState::default());
            shots += fighter(session).unwrap().mech.last_shots.len();
        }
        let him = fighter(session).unwrap();
        let (at, state) = (him.mech.position, him.rules.state);
        if let Some(to) = session.runtime.world.position(handle) {
            let far = (at.x - to.x).hypot(at.z - to.z) / 100.0;
            nearest = nearest.min(far);
            if second % 5 == 0 {
                let (apart, over) = standing(session);
                println!(
                    "strike\t{second}\tstate {state}\tto {far:.0}\tapart {apart:.0}\tover {over:.1}\tshots {shots}"
                );
            }
        }
        states.push(state);
        if !each(session, second) {
            break;
        }
    }
    (states, shots, nearest)
}

/// **He strikes a building**, the ground floor of a tower whose other storeys
/// are pieces of their own and stand between him and it, and once it is down he comes back by himself.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn he_strikes_a_building_and_comes_back() {
    let bytes = archive();
    let mut session = start(&bytes, &launch(&bytes, "bet1scn1", 0, Ruleset::ENHANCED));
    disarm(&mut session);
    for _ in 0..90 * SECOND {
        session.step(&ActionState::default());
    }
    let player = session.runtime.pilots[0].mech.position;
    let statics = session.runtime.world.statics.iter().enumerate();
    let (slot, _) = statics
        .filter(|(_, s)| s.present && s.hit_points > 0)
        .min_by_key(|(_, s)| {
            ((s.position.x - player.x).powi(2) + (s.position.z - player.z).powi(2)) as i64
        })
        .expect("a building");
    let building = mercs_sim::ai::TargetHandle::new(
        mercs_sim::ai::TargetFamily::StaticWorldObject,
        slot as u8,
    );
    println!(
        "building {:?}",
        session.runtime.world.statics.get(slot as i32)
    );
    let (states, shots, nearest) = strike(&mut session, building, 420, |_, _| true);
    let back = states.iter().position(|s| *s == FOLLOW);
    println!("{shots} shots, nearest {nearest:.0} m, back from second {back:?}");
    println!(
        "building {:?}",
        session.runtime.world.statics.get(slot as i32)
    );
    assert!(shots > 0, "he fires");
    let (apart, _) = standing(&session);
    assert_eq!(*states.last().unwrap(), FOLLOW, "and comes back");
    assert!(apart < 320.0, "{apart}");
}

/// **His target dies under him**, beside a wingman and without one: he comes
/// back to the player by himself.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn his_target_dies_and_he_comes_back() {
    let bytes = archive();
    for wingmen in [0, 1] {
        let mut session = start(
            &bytes,
            &launch(&bytes, "bet1scn1", wingmen, Ruleset::ENHANCED),
        );
        disarm(&mut session);
        for _ in 0..90 * SECOND {
            session.step(&ActionState::default());
        }
        let target = nearest_hostile(&session);
        let index = session.runtime.ai[target].actor_index;
        let handle = session.runtime.actor_handles[index].expect("it is in the world");
        let (states, _, _) = strike(&mut session, handle, 150, |session, second| {
            if second == 20 {
                let head = &mut session.runtime.ai[target].mech.sections[0];
                (head.internal, head.front_armor, head.rear_armor) = (0.0, 0.0, 0.0);
            }
            true
        });
        assert!(states[..19].iter().all(|s| *s != FOLLOW), "{states:?}");
        assert!(states[22..].iter().all(|s| *s == FOLLOW), "{states:?}");
        let targets = fighter(&session).unwrap().rules.targets;
        assert_eq!(targets.working, player_handle(&session));
        assert!(standing(&session).0 < 320.0);
    }
}

/// The high maps, a player walking and then standing.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn he_flies_over_the_high_maps() {
    let bytes = archive();
    let only = std::env::var("MERCS_AERO_SCENE").ok();
    for scene in [
        "lut3scn1", "lut4scn1", "lut6scn1", "gra4scn1", "iva3scn1", "mcc3scn1", "spa1scn1",
        "spa2scn1",
    ]
    .into_iter()
    .filter(|scene| only.as_deref().is_none_or(|one| one == *scene))
    {
        let (_, read) = trace(&bytes, scene, 180, |second| ActionState {
            throttle: if second < 90 { 1.0 } else { 0.0 },
            ..ActionState::default()
        });
        let least = read.iter().map(|r| r.over).fold(f32::MAX, f32::min);
        println!("{scene}: at the least {least:.1} m over what is under him");
    }
}

/// **Shot down, he falls, and nothing goes looking for him**: the player's
/// group takes its next orders without him, and an order to him reaches
/// nobody.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn shot_down_he_falls_and_the_group_flies_on() {
    let bytes = archive();
    let mut session = start(&bytes, &launch(&bytes, "bet1scn1", 2, Ruleset::ENHANCED));
    disarm(&mut session);
    let idle = ActionState::default();
    for _ in 0..90 * SECOND {
        session.step(&idle);
    }
    let slot = session.runtime.hired_fighter.expect("he flies").slot;
    let height = |session: &Session| standing(session).1;
    let up = height(&session);
    let mech = &mut session.runtime.ai[slot].mech;
    let head = &mut mech.sections[0];
    (head.internal, head.front_armor, head.rear_armor) = (0.0, 0.0, 0.0);
    session.step(&idle);
    assert!(session.runtime.ai[slot].mech.destroyed, "he is shot down");
    for _ in 0..20 * SECOND {
        session.step(&idle);
    }
    assert!(session.runtime.hired_fighter.is_none());
    println!("from {up:.1} m to {:.1} m", height(&session));
    assert!(height(&session) < 5.0, "his wreck comes down");
    let state = session.runtime.ai[slot].rules.state;
    order(&mut session, JOIN);
    session.sim_input(SimInput::IssueOrder {
        addressee: 0,
        command: JOIN,
    });
    for _ in 0..60 * SECOND {
        session.step(&idle);
    }
    assert_eq!(session.runtime.ai[slot].rules.state, state);
    let mates = session.runtime.ai.iter();
    let mates = mates.filter(|a| a.group == session.runtime.pilots[0].group);
    assert!(mates.filter(|a| !a.mech.destroyed).count() == 2);
}

/// **The mission's records do not count him**, on any map that lets him come:
/// no record of any group is bound to him, and over two idle minutes none of
/// the player's own fails that would not without him. They may come at other
/// times, for enemies fight him as they do a lancemate: `mcc2scn1`'s two
/// scouts turn on him before they reach the marker that raises the alarm,
/// and `wol4scn1`'s first kill is 45 seconds later.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_missions_records_do_not_count_him() {
    let bytes = archive();
    let mut differ = Vec::new();
    for scene in SCENES {
        let run = |with: bool| {
            let mut launch = launch(&bytes, scene, 1, Ruleset::ENHANCED);
            if !with {
                launch.aerotech = None;
            }
            let mut session = start(&bytes, &launch);
            assert_eq!(fighter(&session).is_some(), with);
            let him = fighter(&session)
                .map(|him| session.runtime.actor_handles[him.actor_index].expect("in the world"));
            for second in 0..120 {
                if let Some(him) = him
                    && second % 30 == 0
                {
                    let bound = session.runtime.bound.iter().flatten();
                    assert!(
                        bound.flat_map(|b| b.handles()).all(|h| h.0 != him.0),
                        "{scene}: no record is bound to him"
                    );
                }
                for _ in 0..SECOND {
                    session.step(&ActionState::default());
                }
            }
            let star = session.runtime.mission.player_star().unwrap_or(0);
            let records = session.runtime.mission.objectives[star].iter();
            (
                records.map(|o| o.status).collect::<Vec<_>>(),
                session.runtime.mission.outcome(),
            )
        };
        let (with, without) = (run(true), run(false));
        if with != without {
            println!("DIFFERS {scene}: with {with:?} without {without:?}");
            differ.push(scene);
        }
        let failed = mercs_sim::mission::Status::Failed;
        for (n, (with, without)) in with.0.iter().zip(&without.0).enumerate() {
            assert!(
                *with != failed || *without == failed,
                "{scene}: record {n} fails with him"
            );
        }
        assert!(with.1.is_none() || with.1 == without.1, "{scene}");
    }
    println!("{} scenes differ: {differ:?}", differ.len());
}
