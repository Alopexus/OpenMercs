//! Item 25 against the archive: the audited declared terms are the
//! archive's, both ways, and the shell's views carry them for every
//! contract a board can offer.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test terms_table -- --ignored --nocapture
//! ```

use mercs_campaign::progression::ResourceSource;
use mercs_campaign::terms::{self, Declared};
use mercs_campaign::{authored, progression};
use mercs_shell::Archive;
use std::collections::BTreeMap;

fn archive() -> Archive {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    Archive::open(std::fs::read(path).expect("the archive should be readable"))
        .expect("the archive should index")
}

fn owned(value: Option<&str>) -> Option<String> {
    value.map(str::to_owned)
}

/// Every evaluation the archive's definitions carry is in
/// `terms::AUDITED` with the same three fields, and the table names
/// nothing else; every briefing's `Mission Pay:` is in
/// `terms::AUDITED_MISSION_PAY`, and that table names nothing else.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_audited_terms_are_the_archives() {
    let source = archive();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut found = BTreeMap::new();
    let mut missions = BTreeMap::new();
    let mut definitions = 0;
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if let Some(orders) = source.briefing_orders(&name)
            && let Some(pay) = terms::mission_pay(&orders)
        {
            missions.insert(name.clone(), pay);
        }
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        if definition.header.is_none() {
            continue;
        }
        definitions += 1;
        let declared = terms::declared(&authored::decode(&definition.body));
        if !declared.is_empty() {
            found.insert(name, declared);
        }
    }
    let audited: BTreeMap<String, Declared> = terms::AUDITED
        .iter()
        .map(|row| {
            (
                row.0.to_owned(),
                Declared {
                    maximum_pay: owned(row.1),
                    minimum_pay: owned(row.2),
                    salvage_rights: owned(row.3),
                },
            )
        })
        .collect();
    assert_eq!(found, audited);
    let audited_missions: BTreeMap<String, String> = terms::AUDITED_MISSION_PAY
        .iter()
        .map(|row| (row.0.to_owned(), row.1.to_owned()))
        .collect();
    assert_eq!(missions, audited_missions);
    assert_eq!(definitions, 173, "the archive's definitions");
    // The evaluations are the dated contracts' (item 17's table).
    let dated: Vec<&str> = mercs_campaign::calendar::AUDITED
        .iter()
        .map(|row| row.0)
        .collect();
    let declaring: Vec<&str> = terms::AUDITED.iter().map(|row| row.0).collect();
    assert_eq!(declaring, dated);
    // Jandex declares no salvage rights; Sigurd declares excellent ones.
    let jandex = &audited["masbcam1"];
    assert_eq!(
        jandex.maximum_pay.as_deref(),
        Some("5,000,000 C-Bills plus bounty and bonus.")
    );
    assert_eq!(jandex.salvage_rights, None);
    assert_eq!(
        audited["sig1cam1"].salvage_rights.as_deref(),
        Some("Excellent")
    );
    println!(
        "{} evaluations and {} briefings with a mission pay, of {definitions} definitions",
        found.len(),
        missions.len()
    );
}

/// **Every contract a board can offer shows its declared terms**: an
/// authored offer's terms in the shell's view are its evaluation's and its
/// scene briefing's, from the audited tables, and carry no computed pay or
/// salvage; a generated offer's are its award and the gate's answer.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_offer_carries_its_declared_terms() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let source = archive()
        .with_random_catalog(
            &std::fs::read(std::path::Path::new(&path).with_file_name("MW2SHELL.DLL"))
                .expect("MW2SHELL.DLL beside it"),
        )
        .expect("the catalogue should bind");
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    // Every name a successor list or free play's list holds.
    let mut offered = std::collections::BTreeSet::new();
    for symbol in &group.symbols {
        if let Some(definition) = source.definition(&symbol.name) {
            for next in definition
                .success_successors
                .iter()
                .chain(&definition.failure_successors)
            {
                offered.insert(next.to_ascii_lowercase());
            }
        }
    }
    for scene in progression::NAMED_SCENARIOS_TABLE {
        offered.insert(format!("{}cam{}", &scene[..4], &scene[7..]).to_ascii_lowercase());
    }
    let audited: BTreeMap<&str, _> = terms::AUDITED.iter().map(|row| (row.0, row)).collect();
    let missions: BTreeMap<&str, &str> = terms::AUDITED_MISSION_PAY.iter().copied().collect();
    let (mut authored_offers, mut generated) = (0, 0);
    for name in &offered {
        let Some(header) = source.definition(name).and_then(|d| d.header) else {
            continue;
        };
        let offer = mercs_campaign::career::Offer {
            generated: None,
            generation_error: None,
            definition: name.clone(),
            faction: header.faction().to_owned(),
            random: progression::is_random(name),
            launchable: true,
        };
        let offer = if offer.random {
            let mut offer = offer;
            offer.generated = Some(
                // A board's year: the generator refuses one before 3044.
                mercs_campaign::random_contract::generate(name, 3050, 7, &source)
                    .expect("a generated mission"),
            );
            offer
        } else {
            offer
        };
        let terms = mercs_shell::shell::terms_of_offer(&offer, &source);
        if offer.random {
            generated += 1;
            assert!(terms.generated.is_some(), "{name}: generated terms");
            assert!(terms.declared.is_empty() && terms.mission_pay.is_none());
            continue;
        }
        authored_offers += 1;
        assert_eq!(terms.generated, None, "{name}: no computed terms");
        let row = audited.get(name.as_str());
        assert_eq!(
            terms.declared,
            Declared {
                maximum_pay: owned(row.and_then(|r| r.1)),
                minimum_pay: owned(row.and_then(|r| r.2)),
                salvage_rights: owned(row.and_then(|r| r.3)),
            },
            "{name}"
        );
        let briefing = format!("{}brf1", &header.scenario[..4]).to_ascii_lowercase();
        assert_eq!(
            terms.mission_pay.as_deref(),
            missions.get(briefing.as_str()).copied(),
            "{name} ({briefing})"
        );
        println!(
            "{name:<9} pays {:?} min {:?} salvage {:?} mission {:?}",
            terms.declared.maximum_pay,
            terms.declared.minimum_pay,
            terms.declared.salvage_rights,
            terms.mission_pay
        );
    }
    println!("{authored_offers} authored offers, {generated} generated");
    assert!(authored_offers > 0 && generated > 0);
}
