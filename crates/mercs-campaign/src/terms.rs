//! A contract's terms **as it declares them**, for the screens before a
//! mission is flown (tester feedback item 25).
//!
//! An authored contract states its terms in the *ComStar contract
//! evaluation* at the foot of its body (`Maximum Pay:`, `Minimum Pay:` and
//! `Salvage Rights:`), and a mission's briefing states its `Mission Pay:`
//! beside the codename and the planet. Those labelled fields are what the
//! original shows the player before a mission. What the debrief settles is
//! another matter: the definition's `contract_award_a` and `_b`
//! ([`crate::settlement`]) and the salvage gate compiled into the debrief
//! ([`crate::salvage::allowed`]). The two do not always agree, and on some
//! contracts the difference is the story (the Jandex contract, `MASBCAM1`,
//! promises 5,000,000 C-Bills and pays nothing). So the shell shows the
//! declaration before the mission and the settlement after it, and this
//! module never touches the pay. One declaration does reach the debrief, by
//! the owner's decision: a salvage promise the original's table keeps on
//! none of its contract's missions is kept on the first
//! ([`promises_salvage`], [`AUDITED_SALVAGE_KEPT`], ADR 0294).
//!
//! **Each value is the field's own text**, whitespace runs closed up, and
//! never a figure read out of it. A field is read only where its label is
//! a whole field of its line, as [`crate::calendar::window`] reads the
//! evaluation's dates; prose is never read. [`AUDITED`] is every
//! declaration of the Titanium archive, held to it both ways by
//! `mercs-shell`'s `terms_table` test (`docs/behavior/contract-terms.md`).
//!
//! A generated contract declares nothing here: its offer and its briefing
//! are generated from the terms it settles, so the screens keep printing
//! those.

/// What a contract's evaluation declares: each field's text, or `None`
/// where the evaluation has no such line (or no evaluation at all).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Declared {
    pub maximum_pay: Option<String>,
    pub minimum_pay: Option<String>,
    pub salvage_rights: Option<String>,
}

impl Declared {
    /// Nothing is declared.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.maximum_pay.is_none() && self.minimum_pay.is_none() && self.salvage_rights.is_none()
    }
}

/// The lines of authored text, each split into its tab-separated fields,
/// trimmed and with whitespace runs closed up. The text keeps the archive's
/// own escapes (`\n`, `\t`), as [`crate::authored::decode`] returns it.
fn fielded_lines(text: &str) -> impl Iterator<Item = Vec<String>> + '_ {
    text.split("\\n").map(|line| {
        line.replace(['\r', '\n'], " ")
            .split("\\t")
            .map(|part| part.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|part| !part.is_empty())
            .collect()
    })
}

/// **The evaluation's three terms** of a contract's body. Only a line that
/// is the label, a tab run and a value, after the evaluation's own heading,
/// counts; a label met twice declares nothing for that line.
#[must_use]
pub fn declared(body: &str) -> Declared {
    let mut in_evaluation = false;
    let mut declared = Declared::default();
    let mut twice = [false; 3];
    for fields in fielded_lines(body) {
        match fields.as_slice() {
            [heading] if heading.eq_ignore_ascii_case("COMSTAR CONTRACT EVALUATION") => {
                in_evaluation = true;
            }
            [label, value] if in_evaluation => {
                let (slot, index) = if label.eq_ignore_ascii_case("Maximum Pay:") {
                    (&mut declared.maximum_pay, 0)
                } else if label.eq_ignore_ascii_case("Minimum Pay:") {
                    (&mut declared.minimum_pay, 1)
                } else if label.eq_ignore_ascii_case("Salvage Rights:") {
                    (&mut declared.salvage_rights, 2)
                } else {
                    continue;
                };
                if slot.is_some() {
                    twice[index] = true;
                }
                *slot = Some(value.clone());
            }
            _ => {}
        }
    }
    for (slot, twice) in [
        &mut declared.maximum_pay,
        &mut declared.minimum_pay,
        &mut declared.salvage_rights,
    ]
    .into_iter()
    .zip(twice)
    {
        if twice {
            *slot = None;
        }
    }
    declared
}

/// **A briefing's `Mission Pay:` field**: the label, a tab run and a value,
/// once in the orders. A briefing that does not have it, or has it twice,
/// declares no mission pay.
#[must_use]
pub fn mission_pay(orders: &str) -> Option<String> {
    let mut found = None;
    for fields in fielded_lines(orders) {
        if let [label, value] = fields.as_slice()
            && label.eq_ignore_ascii_case("Mission Pay:")
        {
            if found.is_some() {
                return None;
            }
            found = Some(value.clone());
        }
    }
    found
}

/// One audited evaluation: a definition and its `Maximum Pay`, `Minimum
/// Pay` and `Salvage Rights` fields as [`declared`] reads them.
pub type AuditedTerms = (
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);

/// **The declared terms of the Titanium archive**, audited on 2026-12-17
/// (`docs/behavior/contract-terms.md`): every definition whose body carries
/// a *ComStar contract evaluation* with any of the three fields. They are
/// the 29 definitions the calendar dates (`crate::calendar::AUDITED`), each
/// the first definition of a contract. `mercs-shell`'s `terms_table` test
/// reads the archive and holds this table to it, both ways.
///
/// The screens read a contract's own text ([`declared`]), so another
/// edition's or an add-on's terms are its own; the table is the record.
pub const AUDITED: [AuditedTerms; 29] = [
    (
        "bet1cam1",
        Some("1,500,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Excellent"),
    ),
    (
        "betvcam1",
        Some("1,500,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Excellent"),
    ),
    (
        "gra1cam1",
        Some("3,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Good"),
    ),
    (
        "iva1cam1",
        Some("2,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Poor"),
    ),
    (
        "lut1cam1",
        Some("10,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Excellent"),
    ),
    (
        "mas1cam1",
        Some("400,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        None,
    ),
    (
        "mas2cam1",
        Some("450,000 C-Bills plus bounty."),
        Some("100,000 C-Bills plus bounty."),
        None,
    ),
    (
        "mas3cam1",
        Some("500,000 C-Bills plus bounty and bonus."),
        Some("150,000 C-Bills plus bounty."),
        None,
    ),
    (
        "mas4cam1",
        Some("600,000 C-Bills plus bounty."),
        Some("Bounty"),
        None,
    ),
    (
        "mas5cam1",
        Some("750,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        None,
    ),
    (
        "mas6cam1",
        Some("1,000,000 C-Bills plus bounty and bonus."),
        Some("200,000 C-Bills plus bounty."),
        None,
    ),
    (
        "mas7cam1",
        Some("1,000,000 C-Bills plus bounty and equipment."),
        Some("Bounty"),
        None,
    ),
    (
        "mas8cam1",
        Some("1,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        None,
    ),
    (
        "masacam1",
        Some("350,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        None,
    ),
    (
        "masbcam1",
        Some("5,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        None,
    ),
    (
        "masccam1",
        Some("750,000 C-Bills plus bounty."),
        Some("100,000 C-Bills plus bounty."),
        None,
    ),
    (
        "masdcam1",
        Some("500,000 C-Bills plus bounty and bonus."),
        Some("100,000 plus bounty."),
        None,
    ),
    (
        "masecam1",
        Some("1,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        None,
    ),
    ("masfcam1", Some("700,000 C-Bills."), Some("100,000"), None),
    (
        "masgcam1",
        Some("1,500,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        None,
    ),
    (
        "mcc1cam1",
        Some("1,500,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Poor"),
    ),
    (
        "out1cam1",
        Some("4,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Unknown"),
    ),
    ("ranvcam1", Some("700,000 C-Bills."), Some("100,000"), None),
    (
        "sig1cam1",
        Some("3,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Excellent"),
    ),
    (
        "sol1cam1",
        Some("4,000,000 C-Bills plus bounty."),
        Some("200,000 plus Bounty"),
        Some("Excellent"),
    ),
    (
        "spa1cam1",
        Some("2,500,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Poor"),
    ),
    (
        "tra1cam1",
        Some("300,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Poor"),
    ),
    (
        "trawcam1",
        Some("300,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Poor"),
    ),
    (
        "wol1cam1",
        Some("8,000,000 C-Bills plus bounty and bonus."),
        Some("Bounty"),
        Some("Good"),
    ),
];

/// **The mission pay the Titanium briefings declare**, audited with
/// [`AUDITED`]: every briefing resource whose orders carry a `Mission Pay:`
/// field, and the field as [`mission_pay`] reads it. The 47 are the
/// briefings of the BET, GRA, IVA, LUT, MCC, OUT, SIG, SPA, TRA and WOL
/// stories (`IVA5BRF1` among them, though no definition flies its scene);
/// the Mercenary contracts' briefings (`BIG1BRF1`, `DOU1BRF1` and the rest)
/// have none.
pub const AUDITED_MISSION_PAY: [(&str, &str); 47] = [
    ("bet1brf1", "250,000 C-Bills plus bounty and bonus."),
    ("bet2brf1", "250,000 plus bounty and bonus."),
    ("bet3brf1", "500,000 plus bounty at 100,000 per enemy."),
    ("bet4brf1", "250,000 plus bounty."),
    ("bet5brf1", "500,000 plus bounty."),
    ("gra1brf1", "500,00 plus bounty and bonus."),
    ("gra2brf1", "500,000 plus bounty and bonus."),
    ("gra3brf1", "1,000,000 plus bounty."),
    ("gra4brf1", "100,000 plus bounty."),
    ("gra5brf1", "None."),
    ("iva1brf1", "Bounty only."),
    ("iva2brf1", "Bounty only."),
    ("iva3brf1", "3,000,000 plus bounty."),
    ("iva4brf1", "Bounty only."),
    ("iva5brf1", "Bounty only."),
    ("lut1brf1", "Bounty only."),
    ("lut3brf1", "Bounty only."),
    ("lut4brf1", "10,000,000 plus bounty."),
    ("lut5brf1", "Bounty only."),
    ("lut6brf1", "Bounty Only."),
    ("mcc1brf1", "Bounty only."),
    ("mcc2brf1", "Bounty only."),
    ("mcc3brf1", "Bounty only."),
    ("mcc4brf1", "1,500,000 plus Bounty."),
    ("mcc5brf1", "Bounty."),
    ("mcc6brf1", "Bounty."),
    ("mcc7brf1", "1,500,000 plus Bounty."),
    ("out1brf1", "Bounty plus bonus."),
    ("out2brf1", "Bounty only."),
    ("out3brf1", "4,000,000 plus bounty."),
    ("out4brf1", "2,000,000 plus bounty."),
    ("sig1brf1", "Bounty only."),
    ("sig2brf1", "None."),
    ("sig3brf1", "None."),
    ("sig4brf1", "None."),
    ("spa1brf1", "500,000 plus Bounty."),
    ("spa2brf1", "500,000 plus Bounty."),
    ("spa3brf1", "750,000 plus Bounty."),
    ("tra1brf1", "None."),
    ("tra2brf1", "None."),
    ("tra3brf1", "None."),
    ("tra4brf1", "300,000 plus bounty."),
    ("wol1brf1", "Bounty plus Bonus."),
    ("wol2brf1", "Bounty plus Bonus."),
    ("wol3brf1", "5,000,000 plus bounty."),
    ("wol4brf1", "Bounty."),
    ("wol5brf1", "5,000,000 plus bounty."),
];

/// One audited contract-long maximum: a definition of [`AUDITED`], the
/// missions of its contract and the sum of their awards.
pub type WholeContract = (&'static str, usize, i32);

/// **The evaluations whose maximum pay is the whole contract's**, audited on
/// 2026-12-19 (`docs/behavior/contract-terms.md`): the contract runs several
/// missions, and their awards on the way that succeeds every time (career
/// mode's selector: a definition of selector 0, 1 or 3 loads its first
/// success successor) add up to the evaluation's maximum exactly. GRA1's
/// 3,000,000 is GRA1 500,000, GRA2 500,000 and GRA3 2,000,000. A contract of
/// one mission, whose maximum is that mission's pay, is not here, nor is
/// one whose awards do not add up to its maximum (`OUT1CAM1`, `WOL1CAM1`).
/// `mercs-shell`'s `terms_table` test derives this table from the archive.
pub const AUDITED_WHOLE_CONTRACT: [WholeContract; 11] = [
    ("bet1cam1", 3, 1_500_000),
    ("betvcam1", 3, 1_500_000),
    ("gra1cam1", 3, 3_000_000),
    ("iva1cam1", 3, 2_000_000),
    ("lut1cam1", 4, 10_000_000),
    ("mcc1cam1", 4, 1_500_000),
    ("sig1cam1", 3, 3_000_000),
    ("sol1cam1", 3, 4_000_000),
    ("spa1cam1", 3, 2_500_000),
    ("tra1cam1", 4, 300_000),
    ("trawcam1", 4, 300_000),
];

/// Whether `maximum`, the maximum pay `definition`'s evaluation declares, is
/// the whole contract's ([`AUDITED_WHOLE_CONTRACT`]). The text must be the
/// audited one: another edition's or an add-on's evaluation under the same
/// name is its own, and is not labelled.
#[must_use]
pub fn maximum_is_whole_contract(definition: &str, maximum: &str) -> bool {
    AUDITED_WHOLE_CONTRACT
        .iter()
        .any(|row| row.0.eq_ignore_ascii_case(definition))
        && AUDITED
            .iter()
            .any(|row| row.0.eq_ignore_ascii_case(definition) && row.1 == Some(maximum))
}

/// Whether `definition`'s evaluation, which declares `salvage_rights`,
/// **promises salvage** as [`AUDITED`] records it: the definition is a row
/// that declares `Salvage Rights:`, and the text is the audited one.
/// Another edition's or an add-on's evaluation under the same name is its
/// own, and promises nothing here. What the rights say ("Excellent",
/// "Poor") is not weighed: the original reads the word for nothing (ADR
/// 0294). Whether the gate keeps the promise is
/// [`promise_kept_on_no_mission`]'s question too.
#[must_use]
pub fn promises_salvage(definition: &str, salvage_rights: Option<&str>) -> bool {
    salvage_rights.is_some()
        && AUDITED
            .iter()
            .any(|row| row.0.eq_ignore_ascii_case(definition) && row.3 == salvage_rights)
}

/// One audited salvage promise: a definition of [`AUDITED`] that declares
/// `Salvage Rights:`, the missions of its contract and how many of them the
/// original's table (`crate::salvage::allowed`, read with each mission's
/// scene) offers salvage on.
pub type SalvageKept = (&'static str, usize, usize);

/// **Where the original's table keeps each salvage promise**, audited on
/// 2026-12-19 (ADR 0294): the 13 evaluations that declare salvage rights,
/// each with its contract's missions (every definition its success and
/// failure successors reach until the contract ends) and how many of them
/// the table allows. The TRA contract's promise is kept on `TRA4`, the MCC
/// contract's on `MCC3`, 4, 6 and 7; Sigurd's (`SIG1CAM1`) on none.
/// `mercs-shell`'s `terms_table` test derives this table from the archive.
pub const AUDITED_SALVAGE_KEPT: [SalvageKept; 13] = [
    ("bet1cam1", 5, 4),
    ("betvcam1", 5, 4),
    ("gra1cam1", 5, 4),
    ("iva1cam1", 5, 1),
    ("lut1cam1", 6, 5),
    ("mcc1cam1", 7, 4),
    ("out1cam1", 4, 4),
    ("sig1cam1", 5, 0),
    ("sol1cam1", 6, 6),
    ("spa1cam1", 3, 3),
    ("tra1cam1", 4, 1),
    ("trawcam1", 4, 1),
    ("wol1cam1", 5, 5),
];

/// Whether the original's table keeps `definition`'s salvage promise on
/// **none** of its contract's missions ([`AUDITED_SALVAGE_KEPT`]). A
/// definition the table does not hold is not such a promise.
#[must_use]
pub fn promise_kept_on_no_mission(definition: &str) -> bool {
    AUDITED_SALVAGE_KEPT
        .iter()
        .any(|row| row.0.eq_ignore_ascii_case(definition) && row.2 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table keeps one promise on no mission, Sigurd's; every row is a
    /// promise [`promises_salvage`] reads.
    #[test]
    fn the_table_keeps_one_promise_on_no_mission() {
        let nowhere: Vec<&str> = AUDITED_SALVAGE_KEPT
            .iter()
            .filter(|row| promise_kept_on_no_mission(row.0))
            .map(|row| row.0)
            .collect();
        assert_eq!(nowhere, ["sig1cam1"]);
        assert!(promise_kept_on_no_mission("SIG1CAM1"));
        assert!(!promise_kept_on_no_mission("mcc1cam1"));
        assert!(!promise_kept_on_no_mission("tra1cam1"));
        assert!(!promise_kept_on_no_mission("trawcam1"));
        assert!(!promise_kept_on_no_mission("sig2cam1"));
        for row in AUDITED_SALVAGE_KEPT {
            let audited = AUDITED.iter().find(|a| a.0 == row.0).expect("audited");
            assert!(promises_salvage(row.0, audited.3), "{}", row.0);
            assert!(row.2 <= row.1, "{}", row.0);
        }
        assert_eq!(
            AUDITED
                .iter()
                .filter(|row| promises_salvage(row.0, row.3))
                .count(),
            AUDITED_SALVAGE_KEPT.len()
        );
    }

    /// The salvage promise is the audited declaration: 13 evaluations make
    /// one, each by its own text and name.
    #[test]
    fn promises_salvage_is_the_audited_declaration() {
        assert!(promises_salvage("sig1cam1", Some("Excellent")));
        assert!(promises_salvage("TRAWCAM1", Some("Poor")));
        // Another text under the name, or none, promises nothing.
        assert!(!promises_salvage("sig1cam1", Some("Poor")));
        assert!(!promises_salvage("sig1cam1", None));
        // A definition whose evaluation has no salvage line, and one with no
        // evaluation at all.
        assert!(!promises_salvage("masbcam1", None));
        assert!(!promises_salvage("sig2cam1", Some("Excellent")));
        let promising: Vec<&str> = AUDITED
            .iter()
            .filter(|row| promises_salvage(row.0, row.3))
            .map(|row| row.0)
            .collect();
        assert_eq!(
            promising,
            [
                "bet1cam1", "betvcam1", "gra1cam1", "iva1cam1", "lut1cam1", "mcc1cam1", "out1cam1",
                "sig1cam1", "sol1cam1", "spa1cam1", "tra1cam1", "trawcam1", "wol1cam1",
            ]
        );
    }

    #[test]
    fn a_whole_contract_maximum_is_named_by_its_definition_and_its_own_text() {
        let gra1 = "3,000,000 C-Bills plus bounty and bonus.";
        assert!(maximum_is_whole_contract("gra1cam1", gra1));
        assert!(maximum_is_whole_contract("GRA1cam1", gra1));
        assert!(maximum_is_whole_contract(
            "sol1cam1",
            "4,000,000 C-Bills plus bounty."
        ));
        // Another text under the same name is another contract's.
        assert!(!maximum_is_whole_contract("gra1cam1", "500,000 C-Bills."));
        // A contract of one mission: its maximum is that mission's pay.
        assert!(!maximum_is_whole_contract(
            "mas1cam1",
            "400,000 C-Bills plus bounty and bonus."
        ));
        assert!(!maximum_is_whole_contract(
            "masbcam1",
            "5,000,000 C-Bills plus bounty and bonus."
        ));
        // Awards that do not add up to the maximum.
        assert!(!maximum_is_whole_contract(
            "wol1cam1",
            "8,000,000 C-Bills plus bounty and bonus."
        ));
        for row in AUDITED_WHOLE_CONTRACT {
            let audited = AUDITED.iter().find(|a| a.0 == row.0).expect("audited");
            assert!(audited.1.is_some(), "{row:?}");
            assert!(row.1 > 1 && row.2 > 0, "{row:?}");
        }
    }

    /// The Jandex contract's evaluation as `MASBCAM1` writes it, in the
    /// archive's escapes.
    const JANDEX: &str = "\\c\\lJANDEX MERCENTILE CORPORATION - MERCENARY CONTRACT\\n\r\n\\tJob pays 5,000,000 C-Bills.\\n\r\nCOMSTAR CONTRACT EVALUATION\\n\r\n\\tWorld:\\t\\t\\tMultiple Worlds\\n\r\n\\tMaximum Pay:\\t5,000,000 C-Bills plus bounty and bonus.\\n\r\n\\tMinimum Pay:\\t\\tBounty\\n\r\n";

    #[test]
    fn the_evaluation_declares_its_fields_and_nothing_else() {
        let terms = declared(JANDEX);
        assert_eq!(
            terms.maximum_pay.as_deref(),
            Some("5,000,000 C-Bills plus bounty and bonus.")
        );
        assert_eq!(terms.minimum_pay.as_deref(), Some("Bounty"));
        // No Salvage Rights line: nothing declared, never "none".
        assert_eq!(terms.salvage_rights, None);
        assert!(!terms.is_empty());
    }

    #[test]
    fn prose_and_fields_before_the_evaluation_are_not_read() {
        // "Job pays" in the offer's sentence is prose; a field above the
        // evaluation's heading is not the evaluation's.
        let text = "\\tMaximum Pay:\\t9 C-Bills\\nThe job pays 5,000,000.\\n";
        assert!(declared(text).is_empty());
        assert!(declared("").is_empty());
    }

    #[test]
    fn a_field_written_twice_declares_nothing() {
        let text = "COMSTAR CONTRACT EVALUATION\\n\\tSalvage Rights:\\tGood\\n\\tSalvage Rights:\\tPoor\\n\\tMinimum Pay:\\tBounty\\n";
        let terms = declared(text);
        assert_eq!(terms.salvage_rights, None);
        assert_eq!(terms.minimum_pay.as_deref(), Some("Bounty"));
    }

    #[test]
    fn a_briefing_declares_its_mission_pay_once() {
        let orders = "Codename:\\t\\tWarning Shot\\n\r\nMission Pay:\\t\\tBounty only.\\n\r\nYour Call-Sign:\\t\\tWarhound\\n";
        assert_eq!(mission_pay(orders).as_deref(), Some("Bounty only."));
        assert_eq!(mission_pay("The mission pays well.\\n"), None);
        let twice = "Mission Pay:\\tNone.\\nMission Pay:\\t5.\\n";
        assert_eq!(mission_pay(twice), None);
    }

    #[test]
    fn the_tables_name_each_resource_once() {
        let mut names: Vec<&str> = AUDITED.iter().map(|row| row.0).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), AUDITED.len());
        assert!(
            AUDITED
                .iter()
                .all(|row| row.1.is_some() || row.2.is_some() || row.3.is_some())
        );
        let mut briefings: Vec<&str> = AUDITED_MISSION_PAY.iter().map(|row| row.0).collect();
        briefings.sort_unstable();
        briefings.dedup();
        assert_eq!(briefings.len(), AUDITED_MISSION_PAY.len());
        let mut whole: Vec<&str> = AUDITED_WHOLE_CONTRACT.iter().map(|row| row.0).collect();
        whole.sort_unstable();
        whole.dedup();
        assert_eq!(whole.len(), AUDITED_WHOLE_CONTRACT.len());
    }
}
