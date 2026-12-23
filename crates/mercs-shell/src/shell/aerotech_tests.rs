//! **A hired aerotech pilot from the roster to the debrief** (`RULE` 149,
//! ADR 0321): who flies, what is said of him, what he costs and how he is
//! lost.
use super::deployment_tests::fixture;
use super::*;
use mercs_campaign::career::{Launch, Support};
use mercs_campaign::ruleset::HiredFighter;

const SALARY: i32 = 60_000;

/// An archive whose missions allow `limit` starmates.
struct Allows(Option<i32>);
impl ResourceSource for Allows {
    fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
        None
    }
    fn mek(&self, name: &str) -> Option<MekConfig> {
        (name == "aro00std").then(|| super::tests::mech("aro00std").config)
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
    fn starmate_limit(&self, _: &str) -> Option<i32> {
        self.0
    }
}

/// A company in the field with one aerotech pilot, selected.
fn company() -> Shell {
    let mut shell = fixture();
    shell.accept_offer(&Allows(Some(3)));
    assert!(matches!(shell.depart(&Allows(Some(3))), Effect::Saved(_)));
    shell.finish_takeoff();
    let contract = shell.contract.as_mut().unwrap();
    contract.campaign_type_selector = 2;
    contract.expense_period_multiplier = 1;
    contract.scenario = "bet1scn1".into();
    let career = shell.career.as_mut().unwrap();
    let identity = Some(career.allocate_identity());
    career.support.push(Support {
        resource: Some("aerotec5".into()),
        name: "John Gutierrez".into(),
        identity,
        salary: SALARY,
        selected: true,
        attributes: [3, 2000, 500, 500, 1, 0, 5, 0],
        text: "Stingray".into(),
        chassis_key: "aro00std".into(),
        removal: false,
        biography: String::new(),
    });
    shell
}

fn pilot(shell: &Shell) -> Option<&Support> {
    shell.career.as_ref().unwrap().support.first()
}

fn launched(shell: &mut Shell, source: &Allows) -> Launch {
    match shell.launch_from(source) {
        Effect::Launch(launch) => *launch,
        other => panic!("{other:?} {:?}", shell.notice),
    }
}

/// The mission over, won, with `lost` shot down: what it cost.
fn returned(shell: &mut Shell, lost: Option<Identity>) -> i32 {
    let before = shell.career.as_ref().unwrap().balance;
    let effect = shell.mission_returned(MissionReturn {
        aerotech_lost: lost,
        launched_under: Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: MissionResult {
            tag: *b"MRES",
            outcome_code: mercs_sim::result::OUTCOME_SUCCESS,
            unknown_08: -1,
            unknown_0c: -1,
            objectives: vec![],
        },
        handoff: CareerHandoff {
            status: 1,
            kills_first: 0,
            kills_second: 0,
        },
        damage: vec![],
        recovery: vec![],
    });
    assert!(matches!(effect, Effect::Saved(_)), "{effect:?}");
    before - shell.career.as_ref().unwrap().balance
}

/// **He flies where three starmates are allowed, or no limit is authored, on
/// his own block, whole, beside the lance and not in it**; and nowhere else.
#[test]
fn he_flies_where_the_mission_allows_him() {
    for (limit, flies) in [
        (Some(0), false),
        (Some(1), false),
        (Some(2), false),
        (Some(3), true),
        (None, true),
    ] {
        let mut shell = company();
        let id = pilot(&shell).unwrap().identity;
        let launch = launched(&mut shell, &Allows(limit));
        assert!(launch.lance.is_empty());
        assert_eq!(launch.aerotech.is_some(), flies, "{limit:?}");
        if let Some(seat) = launch.aerotech {
            assert_eq!(seat.person, id);
            assert_eq!(seat.person_name, "John Gutierrez");
            assert_eq!(seat.attributes, [3, 2000, 500, 500, 1, 0, 5, 0]);
            assert_eq!(seat.mech.chassis_key, "aro");
            assert_eq!(seat.mech.config.display_name, "Stingray", "his own");
            assert_eq!(seat.mech.identity, None, "no Mech of the company's");
        }
    }
}

/// A generated contract reads no briefing resource: its scene's name is the
/// generator's.
#[test]
fn he_flies_a_generated_contract() {
    let mut shell = company();
    shell.contract.as_mut().unwrap().generated = Some(mercs_campaign::random_contract::Generated {
        seed: 1,
        year: 3050,
        faction: String::new(),
        briefing: String::new(),
        resources: Default::default(),
    });
    assert!(launched(&mut shell, &Allows(Some(0))).aerotech.is_some());
}

/// Under Classic he flies as under Enhanced (`RULE` 150).
#[test]
fn he_flies_under_classic_too() {
    let mut shell = company();
    shell.ruleset = Ruleset::CLASSIC;
    let launch = launched(&mut shell, &Allows(Some(3)));
    assert!(launch.aerotech.is_some());
    assert_eq!(launch.ruleset.rules, Ruleset::CLASSIC.rules);
}

/// Not selected, or under rules without him, he stays behind.
#[test]
fn he_stays_behind_unselected_and_without_the_rule() {
    let mut shell = company();
    shell.career.as_mut().unwrap().support[0].selected = false;
    assert!(launched(&mut shell, &Allows(Some(3))).aerotech.is_none());
    let mut shell = company();
    shell.ruleset.rules.hired_fighter = HiredFighter::Absent;
    assert!(launched(&mut shell, &Allows(Some(3))).aerotech.is_none());
}

/// **What the roster and the briefing say of him is what the launch does.**
#[test]
fn the_roster_says_whether_he_flies() {
    let said = |shell: &Shell, limit| {
        let source = Allows(limit);
        let view = shell.personnel_view(&source);
        let line = view.support_line;
        assert_eq!(view.support_flies, line.contains(" flies this mission"));
        assert_eq!(shell.briefing_view(&source).aerotech.as_ref(), Some(&line));
        line
    };
    let mut shell = company();
    assert_eq!(
        said(&shell, Some(3)),
        "John Gutierrez flies this mission: until you send him he answers only aircraft and DropShips."
    );
    let conduct = shell.ruleset.rules.hired_conduct;
    shell.ruleset.rules.hired_conduct = Ruleset::CLASSIC.rules.hired_conduct;
    assert_eq!(
        said(&shell, Some(3)),
        "John Gutierrez flies this mission and holds his fire until you send him."
    );
    shell.ruleset.rules.hired_conduct = conduct;
    assert_eq!(
        said(&shell, Some(1)),
        "This mission allows one lancemate: John Gutierrez stays behind, and no support salary is charged for it."
    );
    assert!(said(&shell, Some(0)).starts_with("This mission allows no lancemates:"));
    shell.career.as_mut().unwrap().support[0].selected = false;
    assert!(said(&shell, None).ends_with("is not selected and stays behind."));
    shell.ruleset.rules.hired_fighter = HiredFighter::Absent;
    assert_eq!(
        said(&shell, Some(3)),
        "Support pilots do not fly under these rules."
    );
}

/// **No salary for a mission that bars him; otherwise as it was**, selected
/// or not, and without the rule whatever the mission. The figure the roster
/// shows before the launch is the one charged.
#[test]
fn his_salary_is_not_charged_for_a_mission_that_bars_him() {
    let cost = |limit, selected, rule| {
        let mut shell = company();
        shell.career.as_mut().unwrap().support[0].selected = selected;
        shell.ruleset.rules.hired_fighter = rule;
        let source = Allows(limit);
        let shown = shell.personnel_view(&source).settlement_expenses;
        launched(&mut shell, &source);
        let paid = returned(&mut shell, None);
        assert!(pilot(&shell).is_some(), "he is still the company's");
        let record = shell.debrief.as_ref().unwrap();
        assert_eq!(record.settlement.expenses, shown);
        (paid, record.expense_breakdown.support)
    };
    let (flown, support) = cost(Some(3), true, HiredFighter::Flown);
    assert_eq!(support, SALARY);
    assert_eq!(cost(Some(3), false, HiredFighter::Flown), (flown, SALARY));
    for selected in [true, false] {
        let barred = cost(Some(1), selected, HiredFighter::Flown);
        assert_eq!(barred, (flown - SALARY, 0));
        let without = cost(Some(1), selected, HiredFighter::Absent);
        assert_eq!(without, (flown, SALARY));
    }
}

/// **Shot down, he is gone for good, and the debrief names him**; brought
/// home, he is the company's, and the next launch takes him whole. The save
/// between them holds either.
#[test]
fn he_is_lost_with_his_fighter_and_kept_with_it() {
    for down in [false, true] {
        let mut shell = company();
        let id = pilot(&shell).unwrap().identity;
        launched(&mut shell, &Allows(Some(3)));
        returned(&mut shell, id.filter(|_| down));
        let named = shell.debrief.as_ref().unwrap().aerotech_lost.clone();
        assert_eq!(named, down.then(|| "John Gutierrez".to_owned()));
        assert_eq!(pilot(&shell).is_none(), down);
        let saved = shell.store.load(AUTOSAVE).unwrap();
        assert_eq!(saved.career.support, shell.career.as_ref().unwrap().support);
        assert!(
            saved
                .career
                .support
                .iter()
                .all(|p| !p.removal && p.selected)
        );
    }
}

/// **He does not come to co-op**: no seat, and no salary for the mission.
#[test]
fn he_stays_behind_in_co_op() {
    let mut shell = company();
    assert!(shell.aerotech_stays_in_coop());
    let coop = shell
        .coop_launch(&[], None, lance_limit::LANCE)
        .expect("the mission launches");
    assert!(coop.launch.aerotech.is_none());
    returned(&mut shell, None);
    assert_eq!(shell.debrief.as_ref().unwrap().expense_breakdown.support, 0);
}
