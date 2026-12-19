//! A contract-long maximum pay is labelled as the whole contract's, beside
//! the first mission's pay, and `GRA1BRF1`'s mission pay reads its whole
//! figure (the owner's decision of 19 December).
use super::*;
use mercs_formats::campaign::{Definition, Header};

/// GRA1's evaluation and briefing lines as the archive writes them.
const GRA1: &[u8] = b"\\l\\cDRACONIS COMBINE CAMPAIGN - SEARCH AND DESTROY\\n\r\n\\tThis contract pays 3,000,000 C-Bills for six months of service.\\n\r\nCOMSTAR CONTRACT EVALUATION\\n\r\n\\tMaximum Pay:\\t3,000,000 C-Bills plus bounty and bonus.\\n\r\n\\tMinimum Pay:\\t\\tBounty\\n\r\n\\tSalvage Rights:\\t\\tGood\\n\r\n";
const GRA1_ORDERS: &str = "Codename:\\t\\tGlittering Gold\\n\r\nMission Pay:\\t\\t500,00 plus bounty and bonus.\\n \r\nExpected Resistance:\\tDread Legion\\n";
/// A contract of one mission.
const MAS1: &[u8] = b"COMSTAR CONTRACT EVALUATION\\n\r\n\\tMaximum Pay:\\t400,000 C-Bills plus bounty and bonus.\\n\r\n\\tMinimum Pay:\\t\\tBounty\\n\r\n";
/// Another edition's GRA1, whose maximum is not the audited one.
const OTHER_GRA1: &[u8] =
    b"COMSTAR CONTRACT EVALUATION\\n\r\n\\tMaximum Pay:\\t500,000 C-Bills.\\n\r\n";

struct Source(&'static [u8]);
impl ResourceSource for Source {
    fn definition(&self, name: &str) -> Option<Definition> {
        let (body, scenario) = if name.eq_ignore_ascii_case("gra1cam1") {
            (self.0, "gra1scn1")
        } else if name.eq_ignore_ascii_case("mas1cam1") {
            (MAS1, "big1scn1")
        } else {
            return None;
        };
        Some(Definition {
            header: Some(Header {
                campaign_type_selector: 1,
                campaign_year: 3048,
                scalar_126: 0,
                scenario: scenario.into(),
                presentation_names: Default::default(),
                award_a: 500_000,
                award_b: 0,
                expense_period_multiplier: 1,
                objective_rates: [0; 3],
            }),
            body: body.to_vec(),
            ..Default::default()
        })
    }
    fn mek(&self, _: &str) -> Option<MekConfig> {
        None
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
    fn briefing_orders(&self, name: &str) -> Option<String> {
        name.eq_ignore_ascii_case("gra1brf1")
            .then(|| GRA1_ORDERS.into())
    }
}

fn offer(definition: &str) -> Offer {
    Offer {
        generated: None,
        generation_error: None,
        definition: definition.into(),
        faction: String::new(),
        random: false,
        launchable: true,
    }
}

fn money(value: i32) -> String {
    value.to_string()
}

#[test]
fn gra1_names_its_maximum_the_whole_contracts_beside_its_mission_pay() {
    let terms = terms_of_offer(&offer("gra1cam1"), &Source(GRA1));
    assert!(terms.maximum_is_whole_contract);
    assert_eq!(
        terms.declared_lines(),
        [
            (
                "Maximum pay (whole contract)",
                "3,000,000 C-Bills plus bounty and bonus."
            ),
            ("Minimum pay", "Bounty"),
            ("Mission pay", "500,000 plus bounty and bonus."),
            ("Salvage rights", "Good"),
        ]
    );
    assert_eq!(
        terms.offer_pays(money).as_deref(),
        Some("pays 3,000,000 C-Bills plus bounty and bonus over the whole contract")
    );
}

#[test]
fn a_maximum_of_one_mission_or_of_another_text_keeps_its_label() {
    for (source, name) in [(Source(GRA1), "mas1cam1"), (Source(OTHER_GRA1), "gra1cam1")] {
        let terms = terms_of_offer(&offer(name), &source);
        assert!(!terms.maximum_is_whole_contract, "{name}");
        assert_eq!(terms.declared_lines()[0].0, "Maximum pay", "{name}");
        assert!(
            terms
                .offer_pays(money)
                .is_some_and(|line| line.starts_with("pays ")),
            "{name}"
        );
    }
    // A generated contract's pay is its award, and its own.
    let generated = Terms {
        generated: Some((250_000, true)),
        maximum_is_whole_contract: true,
        ..Terms::default()
    };
    assert_eq!(generated.offer_pays(money).as_deref(), Some("pays 250000"));
}
