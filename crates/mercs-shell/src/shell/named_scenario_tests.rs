//! Free play's named scenarios: the debrief's mark, entry 14's one
//! exception, and the thirteen entries offered as the contracts that fly
//! their scenes (ADR 0297, `docs/behavior/free-play-named-scenarios.md`).
//! The archive-backed walk of all 23 is `tests/free_play_named.rs`.

use super::deployment_tests::fixture;
use super::tests::NoSource;
use super::*;
use mercs_campaign::career::NAMED_SCENARIOS;
use mercs_formats::campaign::{Definition, Header};

/// A company in the air on a contract flying `scenario` whose selector is
/// `selector`.
fn flying(mode: Mode, scenario: &str, selector: i32) -> Shell {
    let mut s = fixture();
    s.accept_offer(&NoSource);
    assert!(matches!(s.depart(&NoSource), Effect::Saved(_)));
    s.career.as_mut().unwrap().mode = mode;
    s.finish_takeoff();
    assert!(matches!(s.launch(), Effect::Launch(_)));
    let contract = s.contract.as_mut().unwrap();
    contract.scenario = scenario.into();
    contract.campaign_type_selector = selector;
    s
}

fn returned(status: u8, outcome_code: i32) -> MissionReturn {
    MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: MissionResult {
            tag: *b"MRES",
            outcome_code,
            unknown_08: -1,
            unknown_0c: -1,
            objectives: vec![],
        },
        handoff: CareerHandoff {
            status,
            kills_first: 0,
            kills_second: 0,
        },
        damage: vec![],
        recovery: vec![],
    }
}

/// The entries a career has marked done.
fn marked(career: &Career) -> Vec<usize> {
    (0..NAMED_SCENARIOS)
        .filter(|i| career.named_scenario_completion[*i])
        .collect()
}

/// Fly `scenario` on a contract of `selector` to its debrief, every movie
/// finished; the career as the debrief leaves it, or `None` when the session
/// ended, with the autosave's career beside it.
fn fly(
    mode: Mode,
    scenario: &str,
    selector: i32,
    status: u8,
    outcome: i32,
) -> (Option<Career>, Career) {
    let mut s = flying(mode, scenario, selector);
    s.mission_returned(returned(status, outcome));
    while s.cinematic().is_some() {
        s.finish_cinematic();
    }
    let saved = s
        .store
        .load(AUTOSAVE)
        .unwrap_or_else(|e| panic!("{scenario}: no autosave: {e:?}"))
        .career;
    (s.career.clone(), saved)
}

#[test]
fn a_commanders_contract_end_marks_its_entry_won_or_lost() {
    for (scenario, entry) in [
        ("BET3SCN1", 1),
        ("bet5scn1", 1),
        ("LUT4SCN1", 9),
        ("big1scn1", 10),
        ("MASA-is-not-a-scene", usize::MAX),
    ] {
        for selector in [2, 3, 4] {
            for outcome in [0, 2, 3, 4] {
                let (career, saved) = fly(
                    Mode::MercenaryCommander,
                    scenario,
                    selector,
                    PILOT_ALIVE,
                    outcome,
                );
                let career = career.unwrap();
                let want: Vec<usize> = (entry < NAMED_SCENARIOS)
                    .then_some(entry)
                    .into_iter()
                    .collect();
                assert_eq!(
                    marked(&career),
                    want,
                    "{scenario}, selector {selector}, outcome {outcome}"
                );
                // The flag is the career's own field: the autosave written
                // at the debrief carries it and reads it back.
                assert_eq!(
                    saved.named_scenario_completion, career.named_scenario_completion,
                    "{scenario}: the autosave"
                );
            }
        }
    }
}

#[test]
fn an_ejected_commander_marks_as_a_landed_one_does() {
    let (career, saved) = fly(Mode::MercenaryCommander, "sur1scn1", 2, PILOT_EJECTED, 0);
    assert_eq!(marked(&career.unwrap()), [19]);
    assert_eq!(marked(&saved), [19]);
}

#[test]
fn nothing_else_marks_an_entry() {
    // Selectors outside 2 to 4: the contract goes on (or falls through).
    for selector in [0, 1, 5, -1] {
        let (career, _) = fly(
            Mode::MercenaryCommander,
            "bet3scn1",
            selector,
            PILOT_ALIVE,
            2,
        );
        assert!(marked(&career.unwrap()).is_empty(), "selector {selector}");
    }
    // The linear mode never marks, alive or dead.
    for status in [PILOT_ALIVE, PILOT_DEAD, PILOT_EJECTED] {
        let (career, saved) = fly(Mode::Mercenary, "bet3scn1", 2, status, 2);
        assert!(marked(&career.unwrap()).is_empty(), "status {status}");
        assert!(marked(&saved).is_empty());
    }
    // A scene the rule turns into no entry of the table.
    for scene in ["ran1scn1", "rnd0scn1", "camp", "", "be"] {
        let (career, _) = fly(Mode::MercenaryCommander, scene, 2, PILOT_ALIVE, 2);
        assert!(marked(&career.unwrap()).is_empty(), "{scene:?}");
    }
    // A Commander's death ends the session before the debrief: nothing is
    // marked and the pre-flight autosave stands.
    for outcome in [0, 2] {
        let (career, saved) = fly(Mode::MercenaryCommander, "bet3scn1", 2, PILOT_DEAD, outcome);
        assert!(career.is_none());
        assert!(marked(&saved).is_empty());
    }
}

#[test]
fn entry_14_is_marked_by_its_scene_as_the_one_exception() {
    // The original's rule turns `dow2scn1` into `dow1scn1`, which the table
    // does not hold; the exception marks entry 14 when MASGCAM1's scene is
    // flown, under the same gates as the rule.
    for scene in ["dow2scn1", "DOW2SCN1"] {
        for outcome in [0, 2] {
            let (career, saved) = fly(Mode::MercenaryCommander, scene, 2, PILOT_ALIVE, outcome);
            assert_eq!(marked(&career.unwrap()), [14], "{scene}");
            assert_eq!(marked(&saved), [14]);
        }
    }
    let (career, _) = fly(Mode::MercenaryCommander, "dow2scn1", 1, PILOT_ALIVE, 2);
    assert!(marked(&career.unwrap()).is_empty());
    let (career, _) = fly(Mode::Mercenary, "dow2scn1", 2, PILOT_ALIVE, 2);
    assert!(marked(&career.unwrap()).is_empty());
    let (career, _) = fly(Mode::MercenaryCommander, "dow3scn1", 2, PILOT_ALIVE, 2);
    assert!(marked(&career.unwrap()).is_empty(), "only dow2scn1");
}

/// The thirteen entries whose built name the Titanium archive lacks, each
/// with the one-mission contract that flies its scene there.
const FLOWN_BY: [(&str, &str); 13] = [
    ("big1scn1", "mas1cam1"),
    ("buz1scn1", "mas8cam1"),
    ("dom1scn1", "mas6cam1"),
    ("dou1scn1", "masbcam1"),
    ("dow2scn1", "masgcam1"),
    ("myb1scn1", "masccam1"),
    ("rec1scn1", "mas3cam1"),
    ("rev1scn1", "mas5cam1"),
    ("rog1scn1", "mas4cam1"),
    ("sur1scn1", "mas2cam1"),
    ("wou1scn1", "mas7cam1"),
    ("med1scn1", "masdcam1"),
    ("mou1scn1", "masecam1"),
];

/// A source holding the given definitions, by name and the scene each flies.
struct Holds(Vec<(String, String)>);

impl Holds {
    /// As the Titanium archive is for free play: the first ten built names
    /// and the thirteen contracts that fly the other scenes.
    fn titanium() -> Self {
        let mut held: Vec<(String, String)> = progression::NAMED_SCENARIOS_TABLE[..10]
            .iter()
            .map(|scene| {
                (
                    format!("{}cam{}", &scene[..4], &scene[7..]),
                    (*scene).to_owned(),
                )
            })
            .collect();
        held.extend(
            FLOWN_BY
                .iter()
                .map(|(scene, by)| ((*by).to_owned(), (*scene).to_owned())),
        );
        Self(held)
    }
}

impl ResourceSource for Holds {
    fn definition(&self, name: &str) -> Option<Definition> {
        let (_, scene) = self.0.iter().find(|(n, _)| n.eq_ignore_ascii_case(name))?;
        Some(Definition {
            header: Some(Header {
                campaign_type_selector: 2,
                campaign_year: 3058,
                scalar_126: 0,
                scenario: scene.clone(),
                presentation_names: Default::default(),
                award_a: 1_000_000,
                award_b: 0,
                expense_period_multiplier: 1,
                objective_rates: [0; 3],
            }),
            ..Default::default()
        })
    }
    fn mek(&self, _: &str) -> Option<MekConfig> {
        None
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
}

/// The names a free-play board offers with every entry marked but `open`.
fn board(open: &[usize], source: &impl ResourceSource) -> Vec<String> {
    let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
    career.free_play_unlocked = true;
    career.named_scenario_completion = [true; NAMED_SCENARIOS];
    for i in open {
        career.named_scenario_completion[*i] = false;
    }
    let contract = super::tests::blank_contract();
    progression::offers(&career, &contract, source)
        .into_iter()
        .map(|o| o.definition.to_ascii_lowercase())
        .collect()
}

#[test]
fn the_thirteen_are_offered_as_the_contracts_that_fly_their_scenes() {
    let source = Holds::titanium();
    for (index, (scene, by)) in FLOWN_BY.iter().enumerate() {
        let entry = 10 + index;
        assert!(progression::NAMED_SCENARIOS_TABLE[entry].eq_ignore_ascii_case(scene));
        let names = board(&[entry], &source);
        assert_eq!(names[0], *by, "entry {entry} {scene}");
        assert_eq!(names[1..], ["ran1cam1"; 3]);
    }
    // The first board after a story that marked the first ten.
    let names = board(&(10..NAMED_SCENARIOS).collect::<Vec<_>>(), &source);
    assert_eq!(names[..3], ["mas1cam1", "mas8cam1", "mas6cam1"]);
    // The ten defined entries are offered by their own names.
    let names = board(&[0, 1, 2], &source);
    assert_eq!(names[..3], ["mcc1cam1", "bet1cam1", "spa1cam1"]);
}

#[test]
fn a_stand_in_applies_only_where_the_archive_lacks_the_built_name() {
    // Another edition that holds `big1cam1` plays its own.
    let mut source = Holds::titanium();
    source.0.push(("BIG1CAM1".into(), "big1scn1".into()));
    assert_eq!(board(&[10], &source)[0], "big1cam1");
    // A `mas1cam1` that flies another scene is not offered for entry 10.
    let mut source = Holds::titanium();
    source.0.retain(|(n, _)| n != "mas1cam1");
    source.0.push(("mas1cam1".into(), "bet3scn1".into()));
    assert_eq!(board(&[10], &source)[0], "big1cam1");
    // Nor is one the archive lacks.
    let mut source = Holds::titanium();
    source.0.retain(|(n, _)| n != "mas1cam1");
    assert_eq!(board(&[10], &source)[0], "big1cam1");
}
