//! **Nobody starts inside another Mech** (ADR 0330): every scene of the
//! archive launched with the largest lance it takes, and with three, which is
//! what a co-op crew of four puts there whatever the mission's limit.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test lance_starts -- --ignored --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_assets::mission_runtime as built;
use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::lance_limit;
use mercs_campaign::ruleset::{Ruleset, SceneFormations};
use mercs_formats::starmates;
use mercs_maths::Maths;
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechState;
use std::collections::BTreeMap;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn slot(bytes: &[u8], designation: &str, person: i32) -> LanceSlot {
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
            config: built::authored_config(bytes, designation).expect("it is in the archive"),
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
        },
        person: Some(person),
        person_name: format!("Pilot {person}"),
        attributes: [1, 500, 300, 400, 1, 0, 0, 0],
        livery: None,
    }
}

/// `scene` started with `mates` in Atlases beside an Atlas.
fn start(bytes: &[u8], scene: &str, mates: usize, ruleset: Ruleset) -> Session {
    let launch = Launch {
        generated: None,
        crest: None,
        scene: scene.to_owned(),
        player: slot(bytes, "atl00std", 0),
        lance: (0..mates)
            .map(|n| slot(bytes, "atl00std", n as i32 + 1))
            .collect(),
        aerotech: None,
        star_index: 0,
        ruleset,
    };
    let rules = FlightRules::of(ruleset);
    assembly::assemble(
        bytes,
        &[],
        None,
        Some(&launch),
        &rules,
        mercs_session::world_repair::options(&rules),
    )
    .unwrap_or_else(|| panic!("{scene} assembles"))
    .session
}

/// The scenes of the archive with the lancemates each takes.
fn scenes(bytes: &[u8]) -> BTreeMap<String, usize> {
    let resources = built::bwd_resources(bytes);
    let resources: BTreeMap<String, Vec<u8>> = resources
        .into_iter()
        .map(|(name, content)| (name.to_ascii_lowercase(), content))
        .collect();
    resources
        .keys()
        .filter(|name| name.len() == 8 && &name[4..7] == "scn")
        .map(|scene| {
            let briefing = resources.get(&starmates::resource_of(scene));
            let limit = briefing.and_then(|content| starmates::limit(content));
            (scene.clone(), lance_limit::lancemates(limit))
        })
        .collect()
}

/// Metres between two Mechs' bodies in plan, negative inside one another;
/// `None` where one is over the other.
fn gap(a: &MechState, b: &MechState) -> Option<f32> {
    let (p, q) = (a.position, b.position);
    let plan = (p.x - q.x).hypotenuse(p.z - q.z);
    let level = (p.y - q.y).abs() < 1_000.0;
    level.then_some((plan - a.spec.collision_radius - b.spec.collision_radius) / 100.0)
}

/// Every pair of the player's group that starts inside one another, and
/// every member of it inside another group's actor on the ground.
fn overlaps(session: &Session, scene: &str) -> Vec<String> {
    let runtime = &session.runtime;
    let group = runtime.pilots[0].group;
    let mut ours: Vec<(String, &MechState)> = vec![("player".into(), &runtime.pilots[0].mech)];
    let mut others = Vec::new();
    for actor in runtime.ai.iter().filter(|a| !a.mech.flies()) {
        if actor.group == group {
            ours.push((format!("mate {}", actor.formation_slot), &actor.mech));
        } else {
            let name = format!("group {} slot {}", actor.group, actor.formation_slot);
            others.push((name, &actor.mech));
        }
    }
    let mut found = Vec::new();
    for (at, (name, mech)) in ours.iter().enumerate() {
        for (other, there) in ours[at + 1..].iter().chain(&others) {
            if let Some(gap) = gap(mech, there)
                && gap < 0.0
            {
                found.push(format!("{scene}: {name} and {other}, {gap:.1} m"));
            }
        }
    }
    found
}

/// **Every start is clear of every other**, after the first update has put
/// clear whoever began inside a building or a hill.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn no_member_of_the_lance_starts_inside_another() {
    let bytes = archive();
    let scenes = scenes(&bytes);
    assert_eq!(scenes.len(), 108);
    let none = scenes.values().filter(|takes| **takes == 0).count();
    let one = scenes.values().filter(|takes| **takes == 1).count();
    assert_eq!((none, one), (14, 15));
    let mut found = Vec::new();
    for ruleset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
        for (scene, takes) in &scenes {
            for mates in [*takes, 3] {
                let mut session = start(&bytes, scene, mates, ruleset);
                session.step(&ActionState::default());
                for pair in overlaps(&session, scene) {
                    let line = format!("{mates} mates ({takes} allowed), {pair}");
                    println!("{line}");
                    found.push(line);
                }
            }
        }
    }
    assert!(found.is_empty(), "{} pairs", found.len());
}

/// **`wou1scn1` names a formation it does not load** (`RULE` 156): under the
/// rule before, both builds' and an older recording's, each mate starts on
/// the player's own spot; with it he stands in the star, 120 m from him. No
/// other scene's lance moves.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn wou1s_lance_stands_in_the_formation_its_scene_names() {
    let bytes = archive();
    let mut before = Ruleset::ENHANCED;
    before.rules.scene_formations = SceneFormations::Authored;
    // Each mate's metres from the player at the start.
    let apart = |scene: &str, ruleset| -> Vec<f32> {
        let session = start(&bytes, scene, 3, ruleset);
        let runtime = &session.runtime;
        let player = &runtime.pilots[0];
        let mates = runtime.ai.iter().filter(|a| a.group == player.group);
        mates
            .map(|mate| {
                let (p, q) = (mate.mech.position, player.mech.position);
                ((p.x - q.x).hypotenuse(p.z - q.z) / 100.0).round()
            })
            .collect()
    };
    assert_eq!(apart("wou1scn1", before), [0.0, 0.0, 0.0]);
    for ruleset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
        assert_eq!(apart("wou1scn1", ruleset), [120.0, 120.0, 240.0]);
    }
    for (scene, takes) in scenes(&bytes) {
        if takes > 0 && scene != "wou1scn1" {
            let (old, new) = (apart(&scene, before), apart(&scene, Ruleset::ENHANCED));
            assert_eq!(old, new, "{scene}");
        }
    }
}

/// **`wou1scn1`, `MAS7CAM1`'s: with the lancemate it takes, and with a crew
/// of four, the player walks off and so does the mate.**
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn on_wou1_everybody_can_move() {
    const SECOND: usize = 181;
    let bytes = archive();
    for mates in [1, 3] {
        let mut session = start(&bytes, "wou1scn1", mates, Ruleset::ENHANCED);
        let group = session.runtime.pilots[0].group;
        let mut at = Vec::new();
        let positions = |session: &Session| -> Vec<(f32, f32)> {
            let runtime = &session.runtime;
            std::iter::once(&runtime.pilots[0].mech)
                .chain(
                    runtime
                        .ai
                        .iter()
                        .filter(|a| a.group == group)
                        .map(|a| &a.mech),
                )
                .map(|mech| (mech.position.x, mech.position.z))
                .collect()
        };
        for second in 0..40 {
            for _ in 0..SECOND {
                session.step(&ActionState {
                    throttle: 1.0,
                    ..Default::default()
                });
            }
            if second == 0 {
                at = positions(&session);
            }
        }
        let now = positions(&session);
        assert_eq!(now.len(), mates + 1);
        for (who, (from, to)) in at.iter().zip(&now).enumerate() {
            let walked = (from.0 - to.0).hypotenuse(from.1 - to.1) / 100.0;
            println!("wou1scn1, {mates} mates: member {who} from {from:?} walked {walked:.0} m");
            assert!(walked > 100.0, "member {who} of {mates} mates: {walked} m");
        }
    }
}
