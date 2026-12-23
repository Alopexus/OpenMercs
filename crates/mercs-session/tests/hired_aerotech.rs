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
use mercs_campaign::ruleset::{EngineLoss, HiredConduct, HiredFighter, HiredModel, Ruleset};
use mercs_campaign::{hired_aerotech, save};
use mercs_maths::Maths;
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
            damaged_parts: Default::default(),
        },
        person: Some(person),
        person_name: format!("Pilot {person}"),
        attributes,
        livery: None,
    }
}

/// A launch with a hired pilot in a Stuka, or in the fighter
/// `MERCS_AERO_FIGHTER` names.
fn launch(bytes: &[u8], scene: &str, wingmen: usize, ruleset: Ruleset) -> Launch {
    let his = std::env::var("MERCS_AERO_FIGHTER").unwrap_or_else(|_| "Stuka".into());
    launch_in(bytes, scene, wingmen, ruleset, &his)
}

/// The same with a pilot whose record names `his`, as `hired_aerotech::seat`
/// names it.
fn launch_in(bytes: &[u8], scene: &str, wingmen: usize, ruleset: Ruleset, his: &str) -> Launch {
    const CREW: [i16; 8] = [1, 500, 300, 400, 1, 0, 0, 0];
    let mut aerotech = slot(bytes, "aro00std", 9, GUTIERREZ);
    aerotech.mech.config.display_name = his.to_owned();
    Launch {
        generated: None,
        crest: None,
        scene: scene.to_owned(),
        player: slot(bytes, "atl00std", 0, CREW),
        lance: (0..wingmen)
            .map(|n| slot(bytes, "cmd00std", n as i32 + 1, CREW))
            .collect(),
        aerotech: Some(aerotech),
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
    let apart = ((at.x - player.x).squared() + (at.z - player.z).squared()).sqrt() / 100.0;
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
    let him = launch.aerotech.as_mut().expect("he flies");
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

/// **Without the rule he stays behind**: a flight at the rule's other value,
/// and a launch that carries nobody.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn without_the_rule_he_stays_behind() {
    let bytes = archive();
    let mut off = Ruleset::ENHANCED;
    off.rules.hired_fighter = HiredFighter::Absent;
    let absent = launch(&bytes, "bet1scn1", 2, off);
    assert!(fighter(&start(&bytes, &absent)).is_none());
    let mut nobody = launch(&bytes, "bet1scn1", 2, Ruleset::ENHANCED);
    nobody.aerotech = None;
    assert!(fighter(&start(&bytes, &nobody)).is_none());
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
            (him.mech.motion_x.velocity.squared() + him.mech.motion_z.velocity.squared()).sqrt(),
        );
        let (state, heading) = (him.rules.state, him.mech.heading_degrees);
        let at = him.mech.position;
        let (apart, over) = standing(&session);
        assert!(
            over >= 15.5,
            "{scene} tick {tick}: {over} m over what is under him, at {at:?}"
        );
        if let Some(before) = before {
            let now: f32 = y - before;
            assert!(
                now.abs() <= per_tick.max(1.0) * 1.01 + 0.5,
                "{scene} tick {tick}: {now} up"
            );
            if let Some(rise) = rise {
                let change: f32 = now - rise;
                assert!(
                    change.abs() <= 1.0,
                    "{scene} tick {tick}: a jump of {change}"
                );
            }
            rise = Some(now);
        }
        before = Some(y);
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
/// him on his way in, armed as it is, for five minutes, and is then brought
/// down. Answering nobody (`RULE` 149) he flies on to the player; answering it
/// (150) he goes back and forth, and so he does getting away from it when he
/// has broken off. The ship rams him as well, and shoves him
/// over a kilometre off, his own course set for the player all the while; under
/// either he is back in his circle within two minutes of its end.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_dropship_after_him_does_not_lead_him_away() {
    let bytes = archive();
    for conduct in [
        HiredConduct::Escort,
        HiredConduct::Defends,
        HiredConduct::Evades,
    ] {
        hunted_by_a_dropship(&bytes, conduct);
    }
}

fn hunted_by_a_dropship(bytes: &[u8], conduct: HiredConduct) {
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.rules.hired_conduct = conduct;
    let mut session = start(bytes, &launch(bytes, "gra2scn1", 1, ruleset));
    let slot = session.runtime.hired_fighter.expect("he flies").slot;
    let index = session.runtime.ai[slot].actor_index;
    let him = session.runtime.actor_handles[index].expect("in the world");
    let (mut hunted, mut nearest) = (0, f32::MAX);
    // The farthest from the player once he had been within 800 m of him.
    let mut farthest: Option<f32> = None;
    // What is asked is where he flies, so he is kept whole, in more armour
    // than its volley of 28 to one section, which brings him down at once.
    let mut whole = session.runtime.ai[slot].mech.sections;
    for section in &mut whole {
        (section.internal, section.front_armor, section.rear_armor) = (1e3, 1e3, 1e3);
    }
    let player = session.runtime.pilots[0].mech.sections;
    let mut touched = 0;
    for second in 0..420 {
        if second == 300 {
            for actor in &mut session.runtime.ai {
                if actor.mech.spec.actor_class == 8 {
                    let head = &mut actor.mech.sections[0];
                    (head.internal, head.front_armor, head.rear_armor) = (0.0, 0.0, 0.0);
                }
            }
        }
        for _ in 0..SECOND {
            session.runtime.ai[slot].mech.sections = whole;
            session.runtime.pilots[0].mech.sections = player;
            session.step(&ActionState::default());
            touched += i32::from(session.runtime.ai[slot].collision.collided());
        }
        assert!(
            !session.runtime.ai[slot].mech.destroyed,
            "{conduct:?}: {second}"
        );
        let (apart, over) = standing(&session);
        nearest = nearest.min(apart);
        if apart <= 800.0 || farthest.is_some() {
            farthest = Some(farthest.unwrap_or(0.0).max(apart));
        }
        let hunter = session.runtime.ai.iter().any(|a| {
            a.mech.spec.actor_class == 8 && a.rules.targets.working == him.0 && a.rules.state == 3
        });
        hunted += i32::from(hunter);
        if second % 5 == 4 {
            let state = session.runtime.ai[slot].rules.state;
            println!(
                "HUNT\t{conduct:?}\t{second}\t{apart:.0}\t{over:.1}\tstate {state}\thunted {hunter}"
            );
        }
    }
    assert!(hunted > 0, "the DropShip comes after him");
    println!(
        "{conduct:?}: nearest {nearest:.0} m, farthest after {farthest:?}, hunted {hunted} s, touching {touched} ticks"
    );
    if conduct == HiredConduct::Escort {
        assert!(nearest < 320.0, "he comes to the player: {nearest} m");
    }
    let (apart, _) = standing(&session);
    let rules = &session.runtime.ai[slot].rules;
    assert_eq!(rules.state, FOLLOW, "{conduct:?}");
    assert_eq!(
        rules.targets.working,
        player_handle(&session),
        "{conduct:?}"
    );
    assert!(
        (200.0..320.0).contains(&apart),
        "{conduct:?}: back at {apart} m"
    );
}

/// **No record of the player's group sends him anywhere**, on any map that
/// lets him come: each is made the live one in turn, and he follows the
/// player on his own rules through all of them.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn no_record_of_the_players_group_sends_him_away() {
    let bytes = archive();
    let (mut scenes, mut records) = (0, 0);
    // Not what comes after him by itself: that he answers.
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.rules.hired_conduct = HiredConduct::Escort;
    for scene in SCENES {
        for wingmen in [0, 1] {
            let mut session = start(&bytes, &launch(&bytes, scene, wingmen, ruleset));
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
        ((at.x - player.x).squared() + (at.z - player.z).squared()) as i64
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
        let to = ((at.x - its.x).squared() + (at.z - its.z).squared()).sqrt() / 100.0;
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
            let far = (at.x - to.x).hypotenuse(at.z - to.z) / 100.0;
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
            ((s.position.x - player.x).squared() + (s.position.z - player.z).squared()) as i64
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

/// How one armed flight went for him, the player never sending him.
#[derive(Debug, Clone, Copy)]
struct Life {
    /// The second he was shot down.
    lost: Option<i32>,
    /// The second he lost his engines, before that.
    engines: Option<i32>,
    /// Seconds he spent in `target` or `attack`.
    answering: i32,
    shots: usize,
    /// The farthest from the player after he had first come up, metres.
    farthest: f32,
    /// Seconds with the player (200 to 320 m) of those after he came up in
    /// which he was answering nobody.
    with_him: i32,
    quiet: i32,
    /// The highest over the ground under him in that time, metres.
    highest: f32,
    /// Seconds of it farther than 320 m from the player, and the longest run.
    away: i32,
    longest_away: i32,
    /// Seconds in which he touched something, getting away and coming back.
    touched: i32,
    /// How far from the player he was last, and what of his armour is left.
    apart: f32,
    left: f32,
}

/// Fly `scene` for four minutes, everybody armed: the player walks for two
/// and stands for two, kept whole where `MERCS_AERO_PLAYER` is `whole`: shot
/// down, he ends the flight, as he does on six of these maps. With
/// `MERCS_AERO_SENT` he is sent at the nearest hostile whenever he is back;
/// `MERCS_AERO_FLIGHT=<n>` is another flight of the same map: a lance of
/// another size, the player off in another direction and half a second later.
fn live(bytes: &[u8], scene: &str, ruleset: Ruleset) -> Life {
    let flight = std::env::var("MERCS_AERO_FLIGHT").map_or(0, |n| n.parse().expect("a number"));
    let wingmen = [1, 0, 2, 3][flight % 4];
    let bend = [0.0, 0.3, -0.3][flight % 3];
    let mut session = start(bytes, &launch(bytes, scene, wingmen, ruleset));
    let slot = session.runtime.hired_fighter.expect("he flies").slot;
    let mut life = Life {
        lost: None,
        engines: None,
        answering: 0,
        shots: 0,
        farthest: 0.0,
        with_him: 0,
        quiet: 0,
        highest: 0.0,
        away: 0,
        longest_away: 0,
        touched: 0,
        apart: 0.0,
        left: 0.0,
    };
    let (mut came_up, mut run) = (false, 0);
    let whole = std::env::var("MERCS_AERO_PLAYER").is_ok_and(|v| v == "whole");
    let sent = std::env::var_os("MERCS_AERO_SENT").is_some();
    for _ in 0..flight * 90 {
        session.step(&ActionState::default());
    }
    let sections = session.runtime.pilots[0].mech.sections;
    for second in 0..240 {
        let drive = ActionState {
            throttle: if second < 120 { 1.0 } else { 0.0 },
            turn: if second < 15 { bend } else { 0.0 },
            ..ActionState::default()
        };
        if sent && session.runtime.ai[slot].rules.state == FOLLOW {
            let hostile = nearest_hostile(&session);
            let hostile = session.runtime.ai[hostile].actor_index;
            session.runtime.pilots[0].lock = session.runtime.actor_handles[hostile];
            order(&mut session, ATTACK);
        }
        let mut touched = false;
        for _ in 0..SECOND {
            session.step(&drive);
            touched |= session.runtime.ai[slot].collision.collided();
            life.shots += session.runtime.ai[slot].mech.last_shots.len();
            if whole {
                let mech = &mut session.runtime.pilots[0].mech;
                mech.sections = sections;
            }
        }
        life.touched += i32::from(touched);
        let him = &session.runtime.ai[slot];
        if him.mech.destroyed {
            life.lost = Some(second + 1);
            break;
        }
        if him.mech.impairment <= 0.0 {
            life.engines.get_or_insert(second + 1);
        }
        let state = him.rules.state;
        let (apart, over) = standing(&session);
        came_up |= apart < 320.0;
        life.answering += i32::from(state != FOLLOW);
        if came_up {
            life.farthest = life.farthest.max(apart);
            life.highest = life.highest.max(over);
            run = if apart > 320.0 { run + 1 } else { 0 };
            life.away += i32::from(run > 0);
            life.longest_away = life.longest_away.max(run);
            if state == FOLLOW {
                life.quiet += 1;
                life.with_him += i32::from((200.0..320.0).contains(&apart));
            }
        }
        (life.apart, life.left) = (apart, standing_armour(him));
        if std::env::var_os("MERCS_AERO_TRACE").is_some() {
            let after: Vec<_> = after_him(&session);
            println!(
                "{scene}\t{}\tstate {state}\tapart {apart:.0}\tover {over:.0}\tshots {}\tleft {:.0}\tafter him {after:?}\tat {:.0} {:.0} {:.0}\tgoing {:.0} {:.0}\tplayer at {:.0} {:.0} heading {:.0} down {}",
                second + 1,
                life.shots,
                standing_armour(him),
                him.mech.position.x / 100.0,
                him.mech.position.y / 100.0,
                him.mech.position.z / 100.0,
                him.mech.motion_x.velocity * SECOND as f32 / 100.0,
                him.mech.motion_z.velocity * SECOND as f32 / 100.0,
                session.runtime.pilots[0].mech.position.x / 100.0,
                session.runtime.pilots[0].mech.position.z / 100.0,
                session.runtime.pilots[0].mech.heading_degrees,
                session.runtime.pilots[0].mech.destroyed,
            );
        }
    }
    life
}

/// Who is after him: each actor's class, state and metres from him.
fn after_him(session: &Session) -> Vec<(i32, i16, i32)> {
    let runtime = &session.runtime;
    let him = fighter(session).expect("he flies");
    let handle = runtime.actor_handles[him.actor_index].expect("in the world");
    let hunters = runtime.ai.iter().filter(|a| {
        !a.mech.destroyed && a.rules.targets.working == handle.0 && matches!(a.rules.state, 2 | 3)
    });
    hunters
        .map(|a| {
            let far = (a.mech.position.x - him.mech.position.x)
                .hypotenuse(a.mech.position.z - him.mech.position.z);
            (a.mech.spec.actor_class, a.rules.state, (far / 100.0) as i32)
        })
        .collect()
}

/// The maps an unsent fighter was shot down on in four minutes at `RULE` 149,
/// soonest first, and one where nothing is wrong.
const LOST_AT_149: [&str; 8] = [
    "gra2scn1", "wol1scn1", "lut3scn1", "wol4scn1", "mcc1scn1", "lut6scn1", "mcc5scn1", "bet1scn1",
];

/// The preset `MERCS_AERO_PRESET` names (`classic`, else Enhanced's), with the
/// conduct `MERCS_AERO_CONDUCT` names, else its own, and with
/// `MERCS_AERO_MODEL=stuka` the Stuka as every flight before `RULE` 150 had
/// it.
fn asked_ruleset() -> Ruleset {
    let mut ruleset = match std::env::var("MERCS_AERO_PRESET").as_deref() {
        Ok("classic") => Ruleset::CLASSIC,
        _ => Ruleset::ENHANCED,
    };
    match std::env::var("MERCS_AERO_CONDUCT").as_deref() {
        Ok("escort") => ruleset.rules.hired_conduct = HiredConduct::Escort,
        Ok("defends") => ruleset.rules.hired_conduct = HiredConduct::Defends,
        Ok("evades") => ruleset.rules.hired_conduct = HiredConduct::Evades,
        Ok("direct") => ruleset.rules.hired_conduct = HiredConduct::Direct,
        _ => {}
    }
    if std::env::var("MERCS_AERO_MODEL").is_ok_and(|model| model == "stuka") {
        ruleset.rules.hired_model = HiredModel::Stuka;
    }
    ruleset
}

/// **What he touches beside the player**, a line a map: nobody shoots, the
/// player walks for 80 seconds, turns for 40 and stands for 120.
/// `MERCS_AERO_PRESET` and `MERCS_AERO_CONDUCT` choose how he flies.
#[test]
#[ignore = "needs the archive (MERCS_PRJ); a census"]
fn what_he_touches_beside_the_player() {
    let bytes = archive();
    let only = std::env::var("MERCS_AERO_SCENE").ok();
    let mut touched = 0;
    for scene in SCENES
        .into_iter()
        .filter(|scene| only.as_deref().is_none_or(|one| one == *scene))
    {
        let mut session = start(&bytes, &launch(&bytes, scene, 1, asked_ruleset()));
        disarm(&mut session);
        let slot = session.runtime.hired_fighter.expect("he flies").slot;
        let whole = standing_armour(&session.runtime.ai[slot]);
        let (mut least, mut nearest, mut first) = (f32::MAX, f32::MAX, None);
        let mut speeds = Vec::new();
        // The seconds he touched something in: an actor's class, or the world.
        let mut contacts: Vec<(i32, Option<i32>)> = Vec::new();
        for second in 0..240 {
            let drive = match second {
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
            };
            for _ in 0..SECOND {
                session.step(&drive);
                if session.runtime.ai[slot].mech.destroyed {
                    break;
                }
                least = least.min(standing(&session).1);
                let contact = &session.runtime.ai[slot].collision;
                if contact.collided() && contacts.last().is_none_or(|(at, _)| *at != second) {
                    let ai = session.runtime.ai.iter();
                    let class = contact.partner.map(|with| {
                        let mut with = ai.filter(|a| a.actor_index == with);
                        with.next().map_or(0, |a| a.mech.spec.actor_class)
                    });
                    contacts.push((second, class));
                }
            }
            let him = &session.runtime.ai[slot].mech;
            if him.destroyed {
                break;
            }
            let (at, player) = (him.position, session.runtime.pilots[0].mech.position);
            if second >= 120 {
                let far = (at.x - player.x)
                    .hypotenuse(at.z - player.z)
                    .hypotenuse(at.y - player.y);
                nearest = nearest.min(far / 100.0);
                speeds.push(
                    him.motion_x.velocity.hypotenuse(him.motion_z.velocity) * SECOND as f32 / 100.0,
                );
            }
            if standing_armour(&session.runtime.ai[slot]) < whole {
                first.get_or_insert(second + 1);
            }
        }
        speeds.sort_by(f32::total_cmp);
        let left = standing_armour(&session.runtime.ai[slot]);
        touched += i32::from(left < whole);
        println!(
            "TOUCH\t{scene}\tleft {left:.0} of {whole:.0}\tfirst {first:?}\tleast over {least:.1}\tnearest {nearest:.0}\tspeed {:.0} to {:.0}\tcontacts {} {:?}",
            speeds.first().copied().unwrap_or_default(),
            speeds.last().copied().unwrap_or_default(),
            contacts.len(),
            &contacts[..contacts.len().min(6)],
        );
    }
    println!("{touched} maps touched him");
}

/// **How long he lives unsent**: a print, a line a map.
/// `MERCS_AERO_SCENE` names one map, or `all`.
#[test]
#[ignore = "needs the archive (MERCS_PRJ); a census"]
fn how_long_he_lives_unsent() {
    let bytes = archive();
    let only = std::env::var("MERCS_AERO_SCENE").ok();
    let scenes: Vec<&str> = match only.as_deref() {
        Some("all") => SCENES.to_vec(),
        Some(one) => SCENES.into_iter().filter(|s| *s == one).collect(),
        None => LOST_AT_149.to_vec(),
    };
    let ruleset = asked_ruleset();
    for scene in scenes {
        println!("LIFE\t{scene}\t{:?}", live(&bytes, scene, ruleset));
    }
}

/// **He turns on a DropShip that comes after him, and is back with the player
/// once it is gone** (`RULE` 150): `gra2scn1`'s, on his way in, nobody else
/// shooting. He is kept whole, and the DropShip is brought down three minutes
/// in.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn he_answers_a_dropship_and_comes_back() {
    let bytes = archive();
    let mut session = start(&bytes, &launch(&bytes, "gra2scn1", 1, Ruleset::ENHANCED));
    let slot = session.runtime.hired_fighter.expect("he flies").slot;
    for (index, actor) in session.runtime.ai.iter_mut().enumerate() {
        if index != slot && actor.mech.spec.actor_class != 8 {
            actor.mech.slots.clear();
        }
    }
    let (mut answered, mut shots) = (0, 0);
    let mut hunter = None;
    let mut farthest = 0.0f32;
    for second in 0..360 {
        for _ in 0..SECOND {
            session.step(&ActionState::default());
            shots += session.runtime.ai[slot].mech.last_shots.len();
            let sections = |mech: &mut mercs_sim::mech::MechState, left: f32| {
                for section in &mut mech.sections {
                    section.internal = left;
                    section.front_armor = left;
                    section.rear_armor = left;
                }
            };
            sections(&mut session.runtime.ai[slot].mech, 60.0);
            if second == 180 {
                let ship: usize = hunter.expect("the DropShip came after him");
                sections(&mut session.runtime.ai[ship].mech, 0.0);
            }
        }
        let him = &session.runtime.ai[slot];
        let state = him.rules.state;
        let (apart, _) = standing(&session);
        if state != FOLLOW {
            answered += 1;
            farthest = farthest.max(apart);
            let at = him.rules.targets.working;
            let target = session.runtime.ai.iter().position(|a| {
                session.runtime.actor_handles[a.actor_index].is_some_and(|h| h.0 == at)
            });
            let target = target.expect("he answers an actor");
            assert_eq!(session.runtime.ai[target].mech.spec.actor_class, 8);
            hunter = Some(target);
        }
        if second % 5 == 4 {
            println!("gra2scn1\t{second}\tstate {state}\tapart {apart:.0}\tshots {shots}");
        }
        if second > 320 {
            assert_eq!(state, FOLLOW, "{second}");
            assert!((200.0..320.0).contains(&apart), "{second}: {apart} m");
        }
    }
    println!("answered {answered} seconds, {shots} shots, to {farthest:.0} m");
    assert!(answered > 0 && shots > 0);
    assert!(farthest < 850.0, "he does not chase it: {farthest} m");
}

/// **Shot at by Mechs, he gets away from them** (`RULE` 150): beside a player
/// who has walked in among them on `wol4scn1`, unsent, he climbs, opens the
/// distance and lives, where circling at 45 m he was shot down at the 119th
/// second; and he is never far from the player.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn shot_at_by_mechs_he_gets_away_and_lives() {
    let life = live(&archive(), "wol4scn1", Ruleset::ENHANCED);
    println!("{life:?}");
    assert_eq!(life.lost, None, "{life:?}");
    assert!(life.highest > 100.0 && life.farthest > 320.0, "{life:?}");
}

/// **Let go, he comes back**: shot at by `lut3scn1`'s Mechs for four minutes
/// in more armour than they can take from him, the player walking for two of
/// them, he is never a kilometre from him; and once their weapons are out he
/// is in his circle and at his height within two minutes.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn once_nothing_shoots_at_him_he_comes_back() {
    let bytes = archive();
    let mut session = start(&bytes, &launch(&bytes, "lut3scn1", 1, Ruleset::ENHANCED));
    let slot = session.runtime.hired_fighter.expect("he flies").slot;
    let mut whole = session.runtime.ai[slot].mech.sections;
    for section in &mut whole {
        (section.internal, section.front_armor, section.rear_armor) = (1e3, 1e3, 1e3);
    }
    let player = session.runtime.pilots[0].mech.sections;
    let (mut away, mut farthest, mut came_up) = (0, 0.0f32, false);
    for second in 0..360 {
        if second == 240 {
            disarm(&mut session);
        }
        let drive = ActionState {
            throttle: if second < 120 { 1.0 } else { 0.0 },
            ..ActionState::default()
        };
        for _ in 0..SECOND {
            session.runtime.ai[slot].mech.sections = whole;
            session.runtime.pilots[0].mech.sections = player;
            session.step(&drive);
        }
        let (apart, over) = standing(&session);
        came_up |= apart < 320.0;
        if came_up {
            farthest = farthest.max(apart);
            away += i32::from(second < 240 && apart > 320.0);
        }
        if second % 5 == 4 {
            println!("BACK\t{second}\t{apart:.0}\t{over:.0}");
        }
        if second >= 355 {
            assert!((200.0..320.0).contains(&apart), "{second}: {apart} m");
            assert!(over < 200.0, "{second}: {over} m up");
        }
    }
    println!("away {away} s, to {farthest:.0} m");
    assert!(away > 20, "he got away from them: {away} s");
    assert!(farthest < 1_000.0, "{farthest} m from the player");
}

/// The flights of `RULE` 149 are as they were: a recording's rule, he
/// answers nobody.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn under_the_rule_before_he_answers_nobody() {
    let mut before = Ruleset::ENHANCED;
    before.rules.hired_conduct = HiredConduct::Escort;
    before.rules.hired_model = HiredModel::Stuka;
    let life = live(&archive(), "gra2scn1", before);
    assert_eq!((life.lost, life.answering, life.shots), (Some(48), 0, 0));
}

/// **His engines shot out while he answers a DropShip, he comes down**
/// (`RULE` 153 with 150): nothing of his defence holds him up, and nobody
/// flies on in his slot. With the engines' rule at the original's he hangs.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn without_his_engines_he_comes_down_though_he_defends_himself() {
    let bytes = archive();
    // Seconds to the ground, and metres over what is under him at the end.
    let fly = |engine_loss: EngineLoss| -> (Option<f32>, f32) {
        let mut ruleset = Ruleset::ENHANCED;
        ruleset.rules.engine_loss = engine_loss;
        let mut session = start(&bytes, &launch(&bytes, "gra2scn1", 1, ruleset));
        session.runtime.open_damage_gate();
        let slot = session.runtime.hired_fighter.expect("he flies").slot;
        let whole = session.runtime.ai[slot].mech.undamaged;
        let mut answering = 0;
        for _ in 0..120 * SECOND {
            session.step(&ActionState::default());
            session.runtime.ai[slot].mech.sections = whole;
            answering += i32::from(session.runtime.ai[slot].rules.state != FOLLOW);
            if answering > SECOND {
                break;
            }
        }
        assert!(answering > SECOND, "a DropShip came after him");
        let up = standing(&session).1;
        assert!(up > 20.0, "he is in the air: {up} m");
        // The DropShip out of his way: he flies at it, and falling into it is
        // the end of him too.
        let runtime = &mut session.runtime;
        let hunter = runtime.ai[slot].rules.targets.working;
        for actor in &mut runtime.ai {
            if runtime.actor_handles[actor.actor_index].is_some_and(|h| h.0 == hunter) {
                actor.mech.position.x += 300_000.0;
                actor.mech.motion_x.position = actor.mech.position.x;
            }
        }
        let mech = &mut session.runtime.ai[slot].mech;
        let engine = &mut mech.sections[mercs_sim::damage::BodyLocation::LeftLeg.section_index()];
        (engine.internal, engine.front_armor) = (0.0, 0.0);
        let mut down = None;
        for tick in 0..60 * SECOND {
            session.step(&ActionState::default());
            let mech = &session.runtime.ai[slot].mech;
            if mech.destroyed && down.is_none() {
                down = Some(tick as f32 / SECOND as f32);
            }
            // The DropShip's shots do not end him: the ground does.
            let mech = &mut session.runtime.ai[slot].mech;
            if !mech.destroyed {
                for (now, whole) in mech.sections.iter_mut().zip(whole).skip(1) {
                    if now.internal > 0.0 {
                        *now = whole;
                    }
                }
                mech.sections[0] = whole[0];
            }
        }
        let over = standing(&session).1;
        println!("{engine_loss:?}: from {up:.0} m, down after {down:?} s, {over:.0} m at the end");
        if down.is_some() {
            assert!(session.runtime.ai[slot].mech.scattered, "he comes apart");
            assert!(session.runtime.hired_fighter.is_none(), "nobody flies on");
        }
        (down, over)
    };
    let (down, over) = fly(EngineLoss::Crashes);
    assert!(down.is_some_and(|seconds| seconds < 25.0), "{down:?}");
    assert!(over < 20.0, "on the ground, within his own size: {over} m");
    assert_eq!(fly(EngineLoss::Hovers).0, None, "the original's hangs");
}

/// **Over high ground too**: circling the player on `gra4scn1`, whose start
/// is 240 m up, he is held that much higher by his lift over the ground, and
/// it goes with his engines.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn without_his_engines_he_comes_down_over_high_ground() {
    let bytes = archive();
    let mut session = start(&bytes, &launch(&bytes, "gra4scn1", 1, Ruleset::ENHANCED));
    session.runtime.open_damage_gate();
    disarm(&mut session);
    let slot = session.runtime.hired_fighter.expect("he flies").slot;
    for _ in 0..60 * SECOND {
        session.step(&ActionState::default());
    }
    let lift = session.runtime.ai[slot].mech.craft_lift / 100.0;
    let up = standing(&session).1;
    let engine = mercs_sim::damage::BodyLocation::LeftLeg.section_index();
    let engine = &mut session.runtime.ai[slot].mech.sections[engine];
    (engine.internal, engine.front_armor) = (0.0, 0.0);
    let mut down = None;
    for tick in 0..60 * SECOND {
        session.step(&ActionState::default());
        if session.runtime.ai[slot].mech.destroyed && down.is_none() {
            down = Some(tick as f32 / SECOND as f32);
        }
    }
    let over = standing(&session).1;
    println!("gra4scn1: lift {lift:.0} m, from {up:.0} m, down after {down:?} s, {over:.0} m over");
    assert!(lift > 100.0, "{lift} m");
    assert!(down.is_some_and(|seconds| seconds < 25.0), "{down:?}");
    assert!(over < 20.0, "on the ground, within his own size: {over} m");
}

/// **Without his engines he gets away from nothing** (`RULE` 153 with 150):
/// shot at, he has climbed and turned away; the engines gone, neither his
/// evasion nor his lift over the ground holds him up, on two high maps.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn without_his_engines_he_comes_down_though_he_is_getting_away() {
    let bytes = archive();
    for scene in ["lut6scn1", "gra4scn1"] {
        let mut session = start(&bytes, &launch(&bytes, scene, 1, Ruleset::ENHANCED));
        session.runtime.open_damage_gate();
        disarm(&mut session);
        let slot = session.runtime.hired_fighter.expect("he flies").slot;
        let hostile = nearest_hostile(&session);
        let index = session.runtime.ai[hostile].actor_index;
        let by = u32::from(
            session.runtime.actor_handles[index]
                .expect("in the world")
                .0,
        );
        // A Mech whose every shot strikes him and takes nothing, for half a
        // minute and on until he is down.
        let shot_at = |session: &mut Session| {
            if let Some(fighter) = &mut session.runtime.hired_fighter {
                fighter.evasion.struck_by = Some(by);
            }
            session.step(&ActionState::default());
        };
        for _ in 0..30 * SECOND {
            session.step(&ActionState::default());
        }
        let circling = standing(&session).1;
        for _ in 0..30 * SECOND {
            shot_at(&mut session);
        }
        let fighter = session.runtime.hired_fighter.expect("he flies");
        assert!(fighter.evasion.heading.is_some(), "{scene}: he gets away");
        let up = standing(&session).1;
        assert!(up > circling + 50.0, "{scene}: {circling} m, then {up} m");
        let engine = mercs_sim::damage::BodyLocation::LeftLeg.section_index();
        let engine = &mut session.runtime.ai[slot].mech.sections[engine];
        (engine.internal, engine.front_armor) = (0.0, 0.0);
        let mut down = None;
        let mut highest = up;
        for tick in 0..60 * SECOND {
            shot_at(&mut session);
            highest = highest.max(standing(&session).1);
            if session.runtime.ai[slot].mech.destroyed && down.is_none() {
                down = Some(tick as f32 / SECOND as f32);
            }
        }
        let over = standing(&session).1;
        println!(
            "{scene}: circling at {circling:.0} m, getting away at {up:.0} m, {highest:.0} m at the most, down after {down:?} s, {over:.0} m over"
        );
        assert!(session.runtime.hired_fighter.is_none(), "nobody flies on");
        assert!(down.is_some_and(|seconds| seconds < 25.0), "{down:?}");
        assert!(over < 20.0, "on the ground, within his own size: {over} m");
    }
}

/// `bet1scn1` begun with a pilot of `his` fighter, as `model` has him fly.
fn flown_in(bytes: &[u8], his: &str, model: HiredModel, preset: Ruleset) -> assembly::Assembled {
    let mut ruleset = preset;
    ruleset.rules.hired_model = model;
    let launch = launch_in(bytes, "bet1scn1", 1, ruleset, his);
    let rules = FlightRules::of(launch.ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    assembly::assemble(bytes, &[], None, Some(&launch), &rules, repairs)
        .expect("the mission assembles")
}

/// The fighter called `stem`, as the archive draws him.
fn drawn(bytes: &[u8], stem: &str) -> mercs_assets::chassis_model::ChassisModel {
    use mercs_assets::chassis_model::{NEAREST_DETAIL_LEVEL, geometry};
    geometry(bytes, stem, NEAREST_DETAIL_LEVEL)
}

/// **Each pilot flies the fighter his record names** (`RULE` 150), in both
/// presets: its chassis, its name on the HUD, its own box, height and muzzles
/// and its own parts. His weapons, armour, speed and turn are the Stuka's, for
/// every pilot's configuration is the same, and so is the distance he keeps
/// from what he may touch. Under the rule before, all of it is the Stuka's and
/// he has no parts.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn each_pilot_flies_his_own_fighter() {
    let bytes = archive();
    for preset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
        let read = |his: &str, model| {
            let flown = flown_in(&bytes, his, model, preset);
            let runtime = &flown.session.runtime;
            let slot = runtime.hired_fighter.expect("he flies").slot;
            let (mech, index) = (&runtime.ai[slot].mech, runtime.ai[slot].actor_index);
            let parts = runtime.section_throws[index].iter().map(Vec::len).sum();
            (
                flown.report.actor_chassis[index].clone(),
                flown.report.actor_labels[index].clone(),
                runtime.actor_volumes[index].expect("a box"),
                runtime.actor_muzzles[index].expect("his muzzles"),
                mech.clone(),
                parts,
            )
        };
        let (_, _, box_before, muzzles_before, stuka, _) = read("Stuka", HiredModel::Own);
        for (name, stem) in hired_aerotech::FIGHTERS {
            let model = drawn(&bytes, stem);
            let (chassis, label, volume, muzzles, mech, parts): (_, _, _, _, _, usize) =
                read(name, HiredModel::Own);
            assert_eq!((chassis.as_str(), label.as_str()), (stem, name));
            assert_eq!(Some(volume), mercs_app::geometry::actor_volume(&model));
            assert_eq!(Some(muzzles), mercs_app::geometry::fire_origins(&model));
            assert!(parts > 0, "{name}: his parts");
            println!(
                "{name}: {:.1} x {:.1} x {:.1} m, {parts} parts, rest {:.0} of {:.0}, muzzles {:?}",
                volume.half_extents.x / 50.0,
                volume.half_extents.y / 50.0,
                volume.half_extents.z / 50.0,
                mech.spec.rest_height,
                mech.spec.vertical_extent,
                muzzles.locations,
            );
            let same = |mech: &mercs_sim::mech::MechState| {
                let spec = &mech.spec;
                (
                    (spec.tonnage, spec.movement, spec.jump, spec.base_cooling),
                    (spec.actor_class, spec.torso_pan_limit_degrees),
                    (spec.collision_radius, spec.vertical_extent),
                    (spec.sections, spec.weapons.clone(), spec.ammunition.clone()),
                )
            };
            assert_eq!(same(&mech), same(&stuka), "{name}");
            assert_eq!(
                mech.spec.collision_radius,
                mercs_sim::hired_fighter::COLLISION_RADIUS
            );

            let (chassis, label, volume, muzzles, mech, parts) = read(name, HiredModel::Stuka);
            assert_eq!((chassis.as_str(), label.as_str()), ("stuka", "Stuka"));
            assert_eq!((volume, muzzles), (box_before, muzzles_before));
            assert_eq!((same(&mech), parts), (same(&stuka), 0), "{name}");
        }
    }
}

/// One laser bolt straight down through a point of `his` fighter, given in
/// his own axes, his nose to the map's north: what each section lost.
fn shot_down_through(bytes: &[u8], his: &str, model: HiredModel, x: f32, z: f32) -> [f32; 8] {
    use mercs_sim::movement::Vector3;
    let mut session = flown_in(bytes, his, model, Ruleset::ENHANCED).session;
    disarm(&mut session);
    // Nothing takes damage before a Mech is running.
    for _ in 0..15 * SECOND {
        session.step(&ActionState::default());
    }
    let runtime = &mut session.runtime;
    let slot = runtime.hired_fighter.expect("he flies").slot;
    let mech = &mut runtime.ai[slot].mech;
    (mech.heading_degrees, mech.previous_heading_degrees) = (0.0, 0.0);
    (mech.motion_x.velocity, mech.motion_z.velocity) = (0.0, 0.0);
    session.step(&ActionState::default());
    let runtime = &mut session.runtime;
    let mech = &runtime.ai[slot].mech;
    let left = |mech: &mercs_sim::mech::MechState| {
        let left = mech.sections;
        left.map(|s| s.front_armor + s.rear_armor + s.internal)
    };
    let before = left(mech);
    let at = mech.body_point(Vector3 { x, y: 0.0, z });
    let class = mercs_sim::weapon_catalog::index_of("MLAS")
        .and_then(mercs_sim::weapon_catalog::class)
        .expect("the laser");
    let source = runtime.player_shot_source();
    let spawned = runtime.projectiles.spawn(mercs_sim::projectiles::Spawn {
        position: Vector3 {
            y: at.y + 1_500.0,
            ..at
        },
        velocity: Vector3 {
            x: 0.0,
            y: -500.0,
            z: 0.0,
        },
        acceleration: Vector3::default(),
        damage: class.damage_per_projectile,
        heat_payload: 0.0,
        source,
        impact_effect: class.impact_effect,
        lifetime_ticks: 200,
        cadence_remainder: 0,
        weapon_type: class.weapon_type,
        streak: false,
        carries_light: false,
        target: None,
    });
    assert!(matches!(
        spawned,
        mercs_sim::projectiles::SpawnOutcome::Created(_)
    ));
    for _ in 0..12 {
        session.step(&ActionState::default());
    }
    let after = left(&session.runtime.ai[slot].mech);
    std::array::from_fn(|n| before[n] - after[n])
}

/// **A shot meets the wing it is aimed at, and not the air beside a small
/// one** (`RULE` 150). The outermost piece of a Reiver's, a Chippewa's and a
/// Shilone's wing, 8 m past the Stuka's, takes the damage in its own section;
/// 9 m beside a Thrush's middle, inside a Stuka's wing, nothing does. The
/// rule before has both the other way.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_shot_meets_his_own_wings_and_nothing_beside_them() {
    let bytes = archive();
    for (name, stem) in hired_aerotech::FIGHTERS {
        let wide = drawn(&bytes, stem).bounds.half_extents()[0];
        if !["Reiver", "Chippewa", "Shilone"].contains(&name) {
            continue;
        }
        let model = drawn(&bytes, stem);
        for side in [-1.0f32, 1.0] {
            // The middle of the triangle farthest out, seen from above.
            let (out, x, z, section) = model
                .part_nodes
                .iter()
                .enumerate()
                .flat_map(|(part, node)| {
                    model.triangles[node.triangles.clone()]
                        .iter()
                        .map(move |t| (part, t))
                })
                .filter_map(|(part, t)| {
                    let flat = (t[1].x - t[0].x) * (t[2].z - t[0].z)
                        - (t[2].x - t[0].x) * (t[1].z - t[0].z);
                    let x = (t[0].x + t[1].x + t[2].x) / 3.0;
                    let z = (t[0].z + t[1].z + t[2].z) / 3.0;
                    let section = usize::from(model.part_sections[part]?);
                    (flat.abs() > 10_000.0).then_some((x * side, x, z, section))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .expect("a wing");
            assert!(out > 1_500.0, "{name}: {out} of {wide}");
            let lost = shot_down_through(&bytes, name, HiredModel::Own, x, z);
            let before = shot_down_through(&bytes, name, HiredModel::Stuka, x, z);
            println!(
                "{name}: {:.1} m out, section {section}: {lost:?}, before {before:?}",
                x / 100.0
            );
            assert!(lost[section] > 0.0, "{name}: the wing is hit: {lost:?}");
            assert_eq!(lost.iter().filter(|l| **l > 0.0).count(), 1, "{lost:?}");
            assert_eq!(before, [0.0; 8], "{name}: past the Stuka's box");
        }
    }
    let lost = shot_down_through(&bytes, "Thrush", HiredModel::Own, 900.0, 0.0);
    let before = shot_down_through(&bytes, "Thrush", HiredModel::Stuka, 900.0, 0.0);
    println!("Thrush: 9 m beside him {lost:?}, before {before:?}");
    assert_eq!(lost, [0.0; 8], "nothing is drawn there");
    assert!(before.iter().sum::<f32>() > 0.0);
}

/// **Each of the eight has engines to lose, and comes apart in his own
/// pieces.** An aircraft's legs are its engines: the first one lost takes its
/// drive (both builds, `0x1003674F`), the condition a fighter without engines
/// is known by. None of the eight draws a part for them, so they come away
/// with no piece, and a shot reaches them where it enters his box and meets
/// no part of him, by the draw over his eight sections. A wing comes off, and
/// his death throws the rest. In the Stuka of the rule before nothing is
/// thrown.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn each_fighter_loses_his_engines_and_comes_apart() {
    use mercs_sim::damage::BodyLocation;
    let bytes = archive();
    for (name, stem) in hired_aerotech::FIGHTERS {
        let model = drawn(&bytes, stem);
        for engine in [BodyLocation::LeftLeg, BodyLocation::RightLeg] {
            let section = engine.section_index();
            let mut drawn = model.part_sections.iter().flatten();
            assert!(!drawn.any(|s| usize::from(*s) == section), "{name}");
            for rule in [HiredModel::Own, HiredModel::Stuka] {
                let mut session = flown_in(&bytes, name, rule, Ruleset::ENHANCED).session;
                disarm(&mut session);
                let slot = session.runtime.hired_fighter.expect("he flies").slot;
                let index = session.runtime.ai[slot].actor_index;
                let handle = session.runtime.actor_handles[index].expect("in the world");
                let mut lose = |section: usize| {
                    let thrown = |session: &Session| {
                        let parts = session.runtime.effects.parts().iter();
                        let his = parts.filter(|p| p.owner == u32::from(handle.0));
                        his.filter(|p| p.part.is_some()).count()
                    };
                    let before = thrown(&session);
                    let spent = &mut session.runtime.ai[slot].mech.sections[section];
                    (spent.front_armor, spent.rear_armor, spent.internal) = (0.0, 0.0, 0.0);
                    session.step(&ActionState::default());
                    let mech = &session.runtime.ai[slot].mech;
                    (thrown(&session) - before, mech.impairment, mech.destroyed)
                };
                let (wing, whole, _) = lose(BodyLocation::LeftArm.section_index());
                let (engines, drive, dead) = lose(section);
                let (rest, _, destroyed) = lose(BodyLocation::CenterTorso.section_index());
                println!(
                    "{name} {rule:?} {engine:?}: {wing} pieces with the wing, {engines} with the engine, drive {whole} to {drive}, {rest} at his death"
                );
                assert!(
                    whole > 0.0 && drive <= 0.0 && !dead,
                    "{name}: his drive is gone, and he lives"
                );
                assert!(destroyed);
                let own = rule == HiredModel::Own;
                assert_eq!((wing > 0, engines), (own, 0), "{name} {rule:?}");
                assert_eq!(rest > 1, own, "{name} {rule:?}");
            }
        }
    }
}
