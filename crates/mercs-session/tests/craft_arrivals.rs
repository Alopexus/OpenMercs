//! **`SIG1CAM1` can be won whatever becomes of its DropShips** (`RULE` 152,
//! ADR 0324, `mercs_sim::craft_arrivals`; a player's report: "players may
//! choose to hunt and destroy them, which then makes the mission
//! unwinnable").
//!
//! The scene is flown with nothing drawn: the airfield's buildings are
//! destroyed 30 s in, the DropShips are left alone, shot down or crippled,
//! and a released Clan star is destroyed, which is what ends the mission.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test craft_arrivals -- --ignored --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::assembly::{self, Assembled};
use mercs_session::rules::FlightRules;
use mercs_sim::damage::BodyLocation;
use mercs_sim::mission::{Status, kind};

/// Ticks a second.
const SECOND: i32 = 181;
/// The airfield destroyed, seconds into the flight.
const AIRFIELD: i32 = 30;
/// The player's records: "destroy the airfield", and one for each star.
const AIRFIELD_RECORD: usize = 2;
/// Each DropShip's group and the star's group its arrival releases.
const DELIVERIES: [(i32, i32); 2] = [(5, 3), (6, 4)];
/// The star's order to attack, which waits for its DropShip.
const ORDER: usize = 1;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn start(bytes: &[u8], scene: &str, ruleset: Ruleset) -> Option<Assembled> {
    let rules = FlightRules::of(ruleset);
    assembly::assemble(
        bytes,
        &[scene.to_owned()],
        None,
        None,
        &rules,
        mercs_session::world_repair::options(&rules),
    )
}

/// What becomes of the two DropShips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// Nothing: they deliver.
    Spared,
    /// Both are shot down where they wait, 10 s in.
    ShotDown,
    /// Both lose their engines where they wait, 10 s in, and hang there.
    Crippled,
    /// Both are shot down on their way, 60 s in.
    ShotDownOnTheWay,
}

/// What a flight saw, in seconds: when each star was released, and how the
/// player's own star ended.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Flown {
    released: [Option<i32>; 2],
    ended: Option<Status>,
}

fn status(flight: &Assembled, group: i32, record: usize) -> Status {
    let mission = &flight.session.runtime.mission;
    let star = mission
        .spec
        .stars
        .iter()
        .position(|star| star.group_index == group)
        .expect("the group");
    mission.objectives[star][record].status
}

/// Empty `section` of every actor of `group`; the next step's handler takes
/// it from there.
fn empty(flight: &mut Assembled, group: i32, section: BodyLocation) {
    for actor in &mut flight.session.runtime.ai {
        if i32::from(actor.group) == group {
            let section = &mut actor.mech.sections[section.section_index()];
            (section.internal, section.front_armor) = (0.0, 0.0);
        }
    }
}

fn destroy_the_airfield(flight: &mut Assembled) {
    let runtime = &mut flight.session.runtime;
    let star = runtime.mission.player_star().expect("the player's star");
    let wanted: Vec<_> = runtime.bound[star][AIRFIELD_RECORD].handles().to_vec();
    for piece in 0..runtime.scenery.len() {
        if runtime.scenery_statics[piece].is_some_and(|link| wanted.contains(&link.handle)) {
            runtime.destroy_static_for_review(piece);
        }
    }
}

/// `SIG1CAM1` flown for 200 s under `ruleset`, or to its end.
fn fly(bytes: &[u8], ruleset: Ruleset, fate: Fate) -> Flown {
    let mut flight = start(bytes, "sig1scn1", ruleset).expect("the scene");
    flight.session.runtime.open_damage_gate();
    let mut flown = Flown {
        released: [None; 2],
        ended: None,
    };
    for tick in 0..200 * SECOND {
        let second = tick / SECOND;
        if tick == AIRFIELD * SECOND {
            destroy_the_airfield(&mut flight);
        }
        let blow = match fate {
            Fate::Spared => None,
            Fate::ShotDown => Some((10, BodyLocation::CenterTorso)),
            Fate::Crippled => Some((10, BodyLocation::LeftLeg)),
            Fate::ShotDownOnTheWay => Some((60, BodyLocation::CenterTorso)),
        };
        if let Some((_, section)) = blow.filter(|(at, _)| tick == at * SECOND) {
            for (dropship, _) in DELIVERIES {
                empty(&mut flight, dropship, section);
            }
        }
        flight.session.step(&ActionState::default());
        let player = &mut flight.session.runtime.pilots[0].mech;
        player.sections = player.undamaged;
        for (n, (_, star)) in DELIVERIES.into_iter().enumerate() {
            if flown.released[n].is_none() && status(&flight, star, ORDER) == Status::Active {
                flown.released[n] = Some(second);
                if n == 0 {
                    empty(&mut flight, star, BodyLocation::CenterTorso);
                }
            }
        }
        let runtime = &flight.session.runtime;
        let own = runtime.mission.player_star().expect("the player's star");
        let ended = runtime.mission.stars[own].status;
        if ended.is_terminal() {
            flown.ended = Some(ended);
            break;
        }
    }
    println!("{fate:?}: {flown:?}");
    flown
}

/// **The stars come though their DropShips are lost, and destroying one
/// wins the mission.**
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn sig1cam1_is_won_whatever_becomes_of_its_dropships() {
    let bytes = archive();
    for fate in [
        Fate::Spared,
        Fate::ShotDown,
        Fate::Crippled,
        Fate::ShotDownOnTheWay,
    ] {
        let flown = fly(&bytes, Ruleset::ENHANCED, fate);
        assert!(
            flown.released[0].is_some_and(|at| (90..=125).contains(&at)),
            "{fate:?}: the star comes when its DropShip would have: {flown:?}"
        );
        assert_eq!(flown.ended, Some(Status::Succeeded), "{fate:?}");
    }
}

/// **Classic's waits for good**, as both original builds: the control.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn classic_waits_for_a_dropship_that_never_comes() {
    let flown = fly(&archive(), Ruleset::CLASSIC, Fate::ShotDown);
    assert_eq!((flown.released, flown.ended), ([None; 2], None));
}

/// **`sig1scn1` alone holds another group's order on a DropShip's arrival.**
/// The other three scenes that wait for one wait with controls: the player
/// defends `sig3scn1`'s and `sig4scn1`'s, and `wol1scn1`'s marks a hidden
/// optional record.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_scenes_that_wait_for_a_dropship() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let (mut orders, mut controls) = (Vec::new(), std::collections::BTreeSet::new());
    for scene in mercs_assets::mission_runtime::mission_scenes(&resources) {
        let Some(flight) = start(&bytes, &scene, Ruleset::ENHANCED) else {
            continue;
        };
        let runtime = &flight.session.runtime;
        for star in &runtime.mission.spec.stars {
            let mut members = runtime
                .ai
                .iter()
                .filter(|actor| i32::from(actor.group) == star.group_index)
                .peekable();
            if members.peek().is_none() || !members.all(|actor| actor.mech.flies()) {
                continue;
            }
            for (record, reach) in star.objectives.iter().enumerate() {
                if reach.kind_mask & kind::REACH_TARGET == 0 {
                    continue;
                }
                for other in &runtime.mission.spec.stars {
                    for waiting in &other.objectives {
                        if other.group_index == star.group_index && !waiting.is_control()
                            || !waiting.dependencies.iter().any(|d| {
                                i32::from(d.reference.group) == star.group_index
                                    && usize::from(d.reference.record) == record
                            })
                        {
                            continue;
                        }
                        if waiting.is_control() {
                            controls.insert(scene.clone());
                        } else {
                            orders.push((scene.clone(), star.group_index, other.group_index));
                        }
                    }
                }
            }
        }
    }
    println!("orders {orders:?}\ncontrols {controls:?}");
    let sig1 = |(dropship, star)| ("sig1scn1".to_owned(), dropship, star);
    assert_eq!(orders, DELIVERIES.map(sig1));
    assert_eq!(
        controls.into_iter().collect::<Vec<_>>(),
        ["sig1scn1", "sig3scn1", "sig4scn1", "wol1scn1"]
    );
}
