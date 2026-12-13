//! **Instant Action's entry point** (ADR 0274, lane wr12-ia1): a setup
//! record to a launch the session starts. Needs the archive (`MERCS_PRJ`)
//! with `MW2SHELL.DLL` beside it.
//!
//! ```text
//! MERCS_PRJ=<MW2.PRJ> cargo test --release -p mercs-session --test instant_action -- --ignored
//! ```

use std::collections::BTreeMap;

use mercs_campaign::instant_action::{self, EnemyPick, EnemySkill, Setup};
use mercs_campaign::progression::{AuthoredPerson, ResourceSource};
use mercs_campaign::random_contract::{Catalog, Inputs, generate, generate_with};
use mercs_campaign::ruleset::Ruleset;
use mercs_formats::campaign::Definition;
use mercs_formats::mek::{self, MekConfig};
use mercs_formats::prj_directory::{self, PrjResourceEntry};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;

struct Source {
    bytes: Vec<u8>,
    bwd: BTreeMap<String, PrjResourceEntry>,
    mek: BTreeMap<String, PrjResourceEntry>,
    catalog: Catalog,
}

impl Source {
    fn open() -> Self {
        let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
        let bytes = std::fs::read(&path).expect("the archive");
        let shell = std::fs::read(path.with_file_name("MW2SHELL.DLL")).expect("MW2SHELL.DLL");
        let catalog = Catalog::from_shell(&shell).expect("the shell's catalog");
        let index = |tag: &str| {
            let group = prj_directory::parse_group(&bytes, tag).expect("group");
            let names: BTreeMap<u16, String> = group
                .symbols
                .iter()
                .map(|s| (s.resource_id, s.name.to_ascii_lowercase()))
                .collect();
            group
                .resources
                .iter()
                .filter_map(|entry| names.get(&entry.id).map(|n| (n.clone(), entry.clone())))
                .collect::<BTreeMap<_, _>>()
        };
        let (bwd, mek) = (index("BWD"), index("MEK"));
        Self {
            bytes,
            bwd,
            mek,
            catalog,
        }
    }
}

impl ResourceSource for Source {
    fn random_catalog(&self) -> Option<&Catalog> {
        Some(&self.catalog)
    }
    fn random_bwd(&self, name: &str) -> Option<Vec<u8>> {
        let key = name.get(..name.len().min(8))?.to_ascii_lowercase();
        let entry = self.bwd.get(&key)?;
        prj_directory::resource_content(&self.bytes, entry)
            .ok()
            .map(<[u8]>::to_vec)
    }
    fn definition(&self, _: &str) -> Option<Definition> {
        None
    }
    fn mek(&self, name: &str) -> Option<MekConfig> {
        let entry = self.mek.get(&name.to_ascii_lowercase())?;
        mek::parse(prj_directory::resource_content(&self.bytes, entry).ok()?).ok()
    }
    fn person(&self, _: &str) -> Option<AuthoredPerson> {
        None
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ with MW2SHELL.DLL beside it; set MERCS_PRJ"]
#[allow(clippy::too_many_lines)]
fn a_setup_record_builds_and_starts_an_instant_action_mission() {
    let source = Source::open();
    // The departure's mix is fixed: these seeds fly these streams everywhere.
    assert_eq!(
        [0, 1, 2, 100, 32_202].map(instant_action::mix_seed),
        [
            0x92ca_2f0e,
            0x96a0_f96b,
            0xb442_1bbb,
            0x3efe_6b44,
            0xf1f9_2660
        ]
    );
    // A career's call is the generator with its inputs at their zeros.
    assert_eq!(
        generate("RAN1CAM1", 3047, 4321, &source).unwrap(),
        generate_with("RAN1CAM1", &Inputs::career(3047), 4321, &source).unwrap()
    );

    let woodstock = source
        .catalog
        .planets
        .iter()
        .position(|p| p == "Woodstock")
        .expect("Woodstock");
    let setup = Setup {
        player: vec!["tbr00std".into(), "crb00std".into(), "mdg00std".into()],
        enemy: vec![EnemyPick::Mech("lbk00std".into()), EnemyPick::Random],
        mission: 2,
        difficulty: 3,
        planet: Some(woodstock),
        seed: 1,
    };
    // The original's skill (the lever's): the game's HARD, row 5 for every
    // group, whatever the page's difficulty.
    let hard = EnemySkill::Game(2);
    let mission = instant_action::build(&setup, hard, &source, Ruleset::ENHANCED).unwrap();
    assert_eq!(
        mission,
        instant_action::build(&setup, hard, &source, Ruleset::ENHANCED).unwrap(),
        "the same record gives the same mission"
    );
    assert_eq!(mission.stream_seed, instant_action::mix_seed(1));
    let launch = &mission.launch;
    let generated = launch.generated.as_ref().unwrap();
    assert_eq!(generated.seed, instant_action::mix_seed(1));
    assert!((3044..=3054).contains(&generated.year));
    assert_eq!(launch.scene, "ran0scn1");
    assert!(generated.resources.contains_key("ran0scn1"));
    // The chosen type and the named planet: Woodstock is bet1's.
    assert!(generated.briefing.starts_with("Defend \u{2014} Woodstock"));
    let world = &generated.resources["randwld1"];
    assert!(world.windows(8).any(|w| w == b"bet1plt1"));
    // The player's lance: his Mech first, two lance mates, row 0, the point.
    assert_eq!(launch.player.mech.designation, "tbr00std");
    assert_eq!(launch.player.person_name, "MechWarrior");
    assert_eq!(launch.player.attributes, [0; 8]);
    let mates: Vec<&str> = launch
        .lance
        .iter()
        .map(|s| s.mech.designation.as_str())
        .collect();
    assert_eq!(mates, ["crb00std", "mdg00std"]);
    assert_eq!(launch.lance[1].attributes, [0, 0, 0, 0, 0, 0, 0, 2]);
    // Every enemy star the world includes is the picked lance: the
    // LineBacker at point 0 and the generator's first group's first Mech
    // at point 1 (`mission.enemy`), on HARD's row 5, flag 0x400.
    assert_eq!(mission.enemy[0].as_deref(), Some("lbk00std"));
    // A random point the first group leaves empty is no Mech (`0x10053192`).
    let mut expected = vec!["lbk00std".to_owned()];
    expected.extend(mission.enemy[1].clone());
    let stars: Vec<&String> = generated
        .resources
        .keys()
        .filter(|n| n.starts_with("en") && n.ends_with("star"))
        .collect();
    assert!(!stars.is_empty());
    for name in stars {
        let bytes = &generated.resources[name];
        let file = mercs_formats::bwd::parse(bytes).unwrap();
        let records = mercs_formats::bwd::actor_spawn_records(bytes, &file).unwrap();
        let configs: Vec<String> = records
            .iter()
            .map(|r| r.configuration_name.clone())
            .collect();
        assert_eq!(configs, expected, "{name}");
        for (point, r) in records.iter().enumerate() {
            assert_eq!(
                r.serialized_state,
                [4, 450, 1, 450, 3, 0, 0, point as i16],
                "{name}"
            );
            assert_eq!(r.authored_flags, 0x400);
            assert_eq!(r.formation_anchor, point == 0);
            assert_eq!(r.label_a, format!("Enemy {}", point + 1));
        }
    }

    // **The page's difficulty sets the enemy's pilots** (the default; the
    // owner, checklist 10 E3): the generator's rows, MEDIUM 5 (and 0, made
    // 2), HARD 1, and EASY one below the generator's 6 (lane wr13-ia3: 7, the
    // original's own EASY row), each later group one row on, bounded to 8;
    // the game's own gives every group one row. Nothing else of the mission
    // moves: the same seed and choices at the same difficulty are the same
    // mission, and only the enemy stars differ between difficulties.
    for (difficulty, first) in [(0, 5), (1, 7), (2, 5), (3, 1)] {
        assert_eq!(EnemySkill::Page.row(difficulty, 1), first);
        assert_eq!(EnemySkill::Page.row(difficulty, 2), first + 1);
        assert_eq!(EnemySkill::Game(0).row(difficulty, 2), 7);
    }
    assert_eq!(EnemySkill::Page.row(1, 5), 8);
    let at = |difficulty: u8| {
        let record = Setup {
            difficulty,
            ..setup.clone()
        };
        let built =
            instant_action::build(&record, EnemySkill::Page, &source, Ruleset::ENHANCED).unwrap();
        assert_eq!(
            built,
            instant_action::build(&record, EnemySkill::Page, &source, Ruleset::ENHANCED).unwrap()
        );
        built
    };
    let (easy, medium, hardest) = (at(1), at(2), at(3));
    let resources = |m: &instant_action::Mission| m.launch.generated.clone().unwrap().resources;
    for (built, slots) in [
        (&easy, [6_i16, 300, 1, 300, 6]),
        (&medium, [4, 450, 1, 450, 3]),
        (&hardest, [1, 850, 1, 850, 1]),
    ] {
        let first = &resources(built)["en01star"];
        let file = mercs_formats::bwd::parse(first).unwrap();
        for r in mercs_formats::bwd::actor_spawn_records(first, &file).unwrap() {
            assert_eq!(r.serialized_state[..5], slots);
        }
        let others = |m: &instant_action::Mission| {
            let mut r = resources(m);
            r.retain(|name, _| !(name.starts_with("en") && name.ends_with("star")));
            r
        };
        assert_eq!(others(built), others(&mission));
        assert_eq!(built.enemy, mission.enemy);
    }
    assert_ne!(
        resources(&easy)["en01star"],
        resources(&hardest)["en01star"]
    );

    // The session starts it: the scene, his Mech, his two lance mates.
    let rules = FlightRules::of(Ruleset::ENHANCED);
    let repairs = mercs_session::world_repair::options(&rules);
    let started =
        assembly::start(&source.bytes, &[], Some(launch), &rules, repairs, &mut ()).unwrap();
    assert_eq!(started.scene, "ran0scn1");
    assert_eq!(started.report.player_configuration, "tbr00std");
    assert_eq!(started.lance_actors.len(), 2);

    // What the page must refuse, with a reason.
    let refused = |change: &dyn Fn(&mut Setup)| {
        let mut bad = setup.clone();
        change(&mut bad);
        instant_action::build(&bad, hard, &source, Ruleset::ENHANCED).unwrap_err()
    };
    refused(&|s| s.player.clear());
    refused(&|s| s.player.push("tbr00std".into()));
    refused(&|s| s.enemy = Vec::new());
    refused(&|s| s.enemy = vec![EnemyPick::Empty]);
    // An empty point stays empty, and a later random point keeps its own
    // member of the generator's first group.
    let gap = Setup {
        enemy: vec![
            EnemyPick::Mech("lbk00std".into()),
            EnemyPick::Empty,
            EnemyPick::Random,
        ],
        ..setup.clone()
    };
    let gapped = instant_action::build(&gap, hard, &source, Ruleset::ENHANCED).unwrap();
    assert_eq!(gapped.enemy[..2], [Some("lbk00std".to_owned()), None]);
    refused(&|s| s.player[0] = "zzz00std".into());
    refused(&|s| s.enemy[0] = EnemyPick::Mech("stuka".into()));
    refused(&|s| s.mission = 4);
    refused(&|s| s.difficulty = 4);
    refused(&|s| s.planet = Some(15));
}
