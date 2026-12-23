//! **The lance a mission takes** (ADR 0330): who flies, what the screens
//! before it say, and that who stays keeps his Mech and his place.
use super::deployment_tests::fixture;
use super::*;
use mercs_campaign::career::Launch;

/// An archive whose missions allow `limit` starmates.
struct Allows(Option<i32>);
impl ResourceSource for Allows {
    fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
        None
    }
    fn mek(&self, _: &str) -> Option<MekConfig> {
        None
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
    fn starmate_limit(&self, _: &str) -> Option<i32> {
        self.0
    }
}

const CREW: [&str; 4] = ["Ann", "Bo", "Cy", "Di"];

/// A company in the field, four hired pilots each in a Mech.
fn company() -> Shell {
    let mut shell = fixture();
    let career = shell.career.as_mut().unwrap();
    for name in CREW {
        let crew = career.allocate_identity();
        career.crew.push(Person {
            resource: None,
            name: name.into(),
            identity: Some(crew),
            assigned_mech: None,
            attributes: [-1; mercs_campaign::career::ATTRIBUTE_SLOTS],
            salary: 1_000,
            text_a: String::new(),
            text_b: String::new(),
            biography: String::new(),
            is_player: false,
        });
        let mech = career.allocate_identity();
        career.hangar.push(Mech {
            identity: Some(mech),
            assigned_crew: None,
            ..super::tests::mech("jnr00std")
        });
        mercs_campaign::personnel::assign(career, crew, mech).unwrap();
    }
    shell.accept_offer(&Allows(None));
    assert!(matches!(shell.depart(&Allows(None)), Effect::Saved(_)));
    shell.finish_takeoff();
    shell
}

fn launched(shell: &mut Shell, limit: Option<i32>) -> Launch {
    match shell.launch_from(&Allows(limit)) {
        Effect::Launch(launch) => *launch,
        other => panic!("{other:?} {:?}", shell.notice),
    }
}

/// **A full lance still launches, with the first the mission takes**, in
/// crew order; the rest keep their Mechs and are not marked as flown.
#[test]
fn the_lance_is_cut_to_what_the_mission_takes() {
    for ruleset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
        for (limit, flying) in [(Some(0), 0), (Some(1), 1), (Some(3), 3), (None, 3)] {
            let mut shell = company();
            shell.ruleset = ruleset;
            let before = shell.career.clone().unwrap();
            let launch = launched(&mut shell, limit);
            let names: Vec<&str> = launch
                .lance
                .iter()
                .map(|s| s.person_name.as_str())
                .collect();
            assert_eq!(names, CREW[..flying], "{limit:?}");
            assert!(launch.player.mech.identity.is_some(), "his own Mech");
            let career = shell.career.as_ref().unwrap();
            assert_eq!(career.crew, before.crew);
            assert_eq!(career.hangar, before.hangar);
            assert_eq!(career.deployment.launched.len(), flying + 1);
        }
    }
}

/// A generated contract has no briefing resource: its scene's name is the
/// generator's.
#[test]
fn a_generated_contract_takes_the_whole_lance() {
    let mut shell = company();
    shell.contract.as_mut().unwrap().generated = Some(mercs_campaign::random_contract::Generated {
        seed: 1,
        year: 3050,
        faction: String::new(),
        briefing: String::new(),
        resources: Default::default(),
    });
    assert_eq!(launched(&mut shell, Some(0)).lance.len(), 3);
}

/// **The briefing and the roster say who flies and who stays**, and the
/// contract's terms how many.
#[test]
fn the_screens_say_who_stays() {
    let shell = company();
    let said = |limit| {
        let source = Allows(limit);
        let briefing = shell.briefing_view(&source);
        let roster = shell.personnel_view(&source);
        assert!(briefing.can_launch, "no dead end");
        assert_eq!(briefing.lance, roster.deployment);
        assert_eq!(briefing.lance_limit, roster.lance_limit);
        let terms = briefing.detail.terms.declared_lines();
        let term = terms.iter().find(|(label, _)| *label == "Lancemates");
        (
            briefing.lance.len(),
            briefing.lance_limit,
            term.map(|(_, value)| (*value).to_owned()),
        )
    };
    assert_eq!(
        said(Some(0)),
        (
            1,
            Some("This mission allows no lancemates: Ann, Bo, Cy and Di stay behind.".into()),
            Some("none".into())
        )
    );
    assert_eq!(
        said(Some(1)),
        (
            2,
            Some("This mission allows one lancemate: Bo, Cy and Di stay behind.".into()),
            Some("one".into())
        )
    );
    assert_eq!(said(Some(3)), (4, None, None));
    assert_eq!(said(None), (4, None, None));
}
