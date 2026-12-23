//! **A lancemate comes apart as any other Mech does, and is hit where he is
//! struck** (ADR 0337; found on 23 December 2026 while the launch trailer was
//! filmed: a Mech seated as the career's lance vanished in its explosion,
//! with none of its pieces thrown).
//!
//! The career's lance is seated after the mission's own actors, and the
//! tables of what each Mech throws, turns about and lands on were as long as
//! the mission's own list. An ordinary campaign mission here: the player and
//! two lancemates fly the same chassis, so the player's part boxes are the
//! lancemates' too, and the mission's own first enemy Mech is the control.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test lancemates_come_apart -- --ignored --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::ruleset::Ruleset;
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::damage::BodyLocation;
use mercs_sim::mission_runtime::PartThrow;
use mercs_sim::movement::Vector3;

const SCENE: &str = "bet1scn1";
/// The player's and both lancemates' Mech.
const MECH: &str = "cmd00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn slot(bytes: &[u8], person: i32) -> LanceSlot {
    LanceSlot {
        mech: Mech {
            identity: None,
            chassis_key: MECH[..3].to_owned(),
            designation: MECH.to_owned(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: mercs_assets::mission_runtime::authored_config(bytes, MECH)
                .expect("the configuration is in the archive"),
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

/// A career mission begun with two lancemates.
fn mission(bytes: &[u8], ruleset: Ruleset) -> Session {
    let launch = Launch {
        generated: None,
        crest: None,
        scene: SCENE.to_owned(),
        player: slot(bytes, 0),
        lance: vec![slot(bytes, 1), slot(bytes, 2)],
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
    .expect("the mission assembles")
    .session
}

/// The lancemates, and the first Mech the mission itself sets against them,
/// each by its place among the AI.
fn cast(session: &Session) -> (Vec<usize>, usize) {
    let runtime = &session.runtime;
    let own = runtime.pilots[0].group;
    let of = |mine: bool| {
        (0..runtime.ai.len()).filter(move |&i| {
            (runtime.ai[i].group == own) == mine && runtime.ai[i].mech.spec.actor_class == 1
        })
    };
    (of(true).collect(), of(false).next().expect("an enemy Mech"))
}

/// Takes `section` off a Mech as a shot that spends it does, and counts the
/// drawn pieces thrown off it on that step.
fn lose(session: &mut Session, who: usize, section: BodyLocation) -> usize {
    let actor = session.runtime.ai[who].actor_index;
    let handle = session.runtime.actor_handles[actor].expect("a placed Mech");
    let thrown = |session: &Session| {
        let parts = session.runtime.effects.parts().iter();
        parts
            .filter(|p| p.owner == u32::from(handle.0) && p.part.is_some())
            .count()
    };
    let before = thrown(session);
    let spent = &mut session.runtime.ai[who].mech.sections[section.section_index()];
    spent.front_armor = 0.0;
    spent.rear_armor = 0.0;
    spent.internal = 0.0;
    session.step(&ActionState::default());
    thrown(session) - before
}

/// **A lancemate's arm comes off, and his death throws the rest of him**, as
/// both do for the mission's own Mechs, under both presets.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_lancemate_loses_his_arm_and_comes_apart_when_he_dies() {
    let bytes = archive();
    for (preset, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        let mut session = mission(&bytes, ruleset);
        let (mates, enemy) = cast(&session);
        assert_eq!(mates.len(), 2, "both lancemates fly");
        let mut seen = Vec::new();
        for (what, who) in [
            ("lancemate 1", mates[0]),
            ("lancemate 2", mates[1]),
            ("the mission's own enemy", enemy),
        ] {
            let arm = lose(&mut session, who, BodyLocation::RightArm);
            let death = lose(&mut session, who, BodyLocation::CenterTorso);
            assert!(session.runtime.ai[who].mech.destroyed, "{what} is dead");
            println!("{preset}: {what}: {arm} pieces with the arm, {death} at the death");
            seen.push((what, arm, death));
        }
        for (what, arm, death) in seen {
            assert!(arm > 0, "{preset}: {what}: the arm comes off");
            assert!(death > 1, "{preset}: {what}: the death throws his pieces");
        }
    }
}

/// **A shot on a lancemate's left leg strikes that leg**, whatever the
/// spread's draw: the player's own Mech, of the same chassis, is the control.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_shot_on_a_lancemates_leg_strikes_that_leg() {
    const LEG: usize = BodyLocation::LeftLeg as usize;
    let bytes = archive();
    let session = mission(&bytes, Ruleset::ENHANCED);
    let runtime = &session.runtime;
    let boxes = runtime.pilots[0].section_throws[LEG].iter();
    let leg: PartThrow = *boxes
        .filter(|t| t.part.is_some() && usize::from(t.section) == LEG)
        .max_by(|a, b| a.radius.total_cmp(&b.radius))
        .expect("the leg has a drawn part");
    let outside = if leg.offset.x < 0.0 { 1.0 } else { -1.0 };
    let (mates, _) = cast(&session);
    let player = runtime.pilots[0].actor_index.expect("the player's actor");
    let mut seen = Vec::new();
    for (what, actor, mech) in [
        ("the player", player, &runtime.pilots[0].mech),
        (
            "lancemate 1",
            runtime.ai[mates[0]].actor_index,
            &runtime.ai[mates[0]].mech,
        ),
        (
            "lancemate 2",
            runtime.ai[mates[1]].actor_index,
            &runtime.ai[mates[1]].mech,
        ),
    ] {
        // Level, from outside the leg, at the middle of its largest part.
        let at = |x: f32| {
            let offset = Vector3 {
                x: leg.offset.x + x,
                ..leg.offset
            };
            PartThrow { offset, ..leg }.place(mech.position, mech.heading_degrees)
        };
        let (from, to) = (at(-300.0 * outside), at(0.0));
        let way = Vector3 {
            x: (to.x - from.x) / 300.0,
            y: 0.0,
            z: (to.z - from.z) / 300.0,
        };
        let mut struck = [0; 8];
        for salt in 0..24 {
            let hit = runtime.probe_impact(actor, from, way, salt);
            struck[hit.expect("a placed Mech").location as usize] += 1;
        }
        println!(
            "{what}: 24 shots at the left leg, by section HD LT CT RT LA RA LL RL: {struck:?}"
        );
        seen.push((what, struck[LEG]));
    }
    for (what, struck) in seen {
        assert_eq!(struck, 24, "{what}: every shot strikes the leg");
    }
}
