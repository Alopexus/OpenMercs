//! The debrief's own text: the scene's `DBFS` or `DBFF`, its two pages, and
//! the objectives table where it says `\q`. See
//! docs/behavior/campaign-mission-result.md, *The debrief's text*.
use super::*;
use mercs_campaign::debrief;

/// The text the debrief shows for its outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebriefText {
    /// The resource, as the shell names it: `GRA3DBFF`.
    pub name: String,
    /// Whether the text was on file. The original shows the box *No
    /// briefing/debriefing on file for: NAME* and then a panel with no text
    /// in it, so no table either (`0x100076EB`); this screen shows that
    /// line in the pane.
    pub on_file: bool,
    /// The page before the first `\s`, [`Block::Table`] where the
    /// objectives go.
    pub report: Vec<Block>,
    /// The page after it (the news, in all but two of the archive's).
    pub news: Option<Vec<Block>>,
}

impl Shell {
    /// Show the debrief's news page, or its report. The original's one
    /// toggle between its two panels (`0x100206BB` case 2).
    pub fn debrief_page(&mut self, news: bool) -> Effect {
        self.selection.debrief_news = news;
        Effect::None
    }

    pub(super) fn debrief_view(&self, source: &impl ResourceSource) -> DebriefView {
        let record = self.debrief.clone();
        let text = record
            .as_ref()
            .map(|record| self.debrief_text(record, source));
        DebriefView {
            news_open: self.selection.debrief_news
                && text.as_ref().is_some_and(|t| t.news.is_some()),
            text,
            record,
            balance: self.career.as_ref().map_or(0, |c| c.balance),
            awards: self
                .career
                .as_ref()
                .map(|career| awards::lines(career, &self.awards(source)))
                .unwrap_or_default(),
        }
    }

    fn debrief_text(&self, record: &DebriefRecord, source: &impl ResourceSource) -> DebriefText {
        let raw = match record.random_award {
            // A random contract's texts are the generator's, from two
            // strings in the shell (0x1004F490).
            Some(award) => source
                .random_catalog()
                .and_then(|catalog| debrief::random_text(catalog, record.success, award)),
            // The archive's, with the table its authors left out restored
            // (`debrief::TABLE_REPAIRS`) unless the lever keeps it as
            // authored.
            None => source
                .briefing_orders(&record.text_name)
                .map(|raw| debrief::with_table(&record.text_name, raw, self.debrief_table))
                .map(|raw| proofread::correct(&record.text_name, Field::Orders, &raw).into_owned()),
        };
        let (player, company) = (self.player_name(), self.company_name());
        let names = authored::Names {
            player: &player,
            company: &company,
        };
        let (report, news) = raw
            .as_deref()
            .map(|raw| authored::debrief(raw, names))
            .unwrap_or_default();
        DebriefText {
            name: record.text_name.to_ascii_uppercase(),
            on_file: raw.is_some(),
            report,
            news,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::{deployment_tests::fixture, tests::NoSource};
    use mercs_campaign::random_contract::{Catalog, Generated};
    use mercs_sim::result::ObjectiveResult;

    /// An archive with one scene's two texts and the shell's two random
    /// strings.
    struct Texts {
        catalog: Catalog,
    }
    impl Texts {
        fn new() -> Self {
            Self {
                catalog: Catalog {
                    environments: Vec::new(),
                    planets: Vec::new(),
                    planet_homes: Vec::new(),
                    factions: Vec::new(),
                    pilots: Vec::new(),
                    chassis: Vec::new(),
                    debrief_success: "\\lPAID\\n\\tYou earned %s.\\n\\q\\n".into(),
                    debrief_failure: "\\lNOT PAID\\n\\q\\n".into(),
                },
            }
        }
    }
    impl ResourceSource for Texts {
        fn random_catalog(&self) -> Option<&Catalog> {
            Some(&self.catalog)
        }
        fn briefing_orders(&self, name: &str) -> Option<String> {
            match name {
                "gra3dbfs" => Some("\\l\\cMISSION SUCCESSFUL\\n\\q\\n\\s\\c\\lNews\\n".into()),
                "gra3dbff" => Some(
                    "\\l\\cMISSION FAILED\\n\\tThe bribe, \\p.\\n\\q\\n\\s\\c\\lNews\\n\\tGone.\\n"
                        .into(),
                ),
                "bet4dbff" => Some("\\l\\cMISSION FAILED\\n\\tNo table.\\n\\n\\s\\cNews\\n".into()),
                _ => None,
            }
        }
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            None
        }
        fn mek(&self, _: &str) -> Option<MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
            None
        }
    }

    fn flown(scenario: &str, random: bool, outcome_code: i32) -> Shell {
        let mut s = fixture();
        if !s.deployed() {
            s.accept_offer(&NoSource);
            assert!(matches!(s.depart(&NoSource), Effect::Saved(_)));
            s.finish_takeoff();
        }
        let contract = s.contract.as_mut().unwrap();
        contract.scenario = scenario.into();
        contract.award_a = 2_000_000;
        contract.objective_rates = [100_000, 0, 25_000];
        contract.generated = random.then(|| Generated {
            seed: 1,
            year: 3050,
            faction: String::new(),
            briefing: String::new(),
            resources: Default::default(),
        });
        assert!(matches!(s.launch(), Effect::Launch(_)));
        s.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: vec![],
            damage: vec![],
            recovery: vec![],
            handoff: CareerHandoff {
                status: PILOT_ALIVE,
                kills_first: 1,
                kills_second: 0,
            },
            result: MissionResult {
                tag: *b"MRES",
                outcome_code,
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![ObjectiveResult {
                    succeeded: outcome_code == 2,
                    kind: 1,
                    unknown_08: -1,
                    elapsed_seconds: if outcome_code == 2 { 95 } else { -1 },
                    mandatory: true,
                    description: "Clear the ship".into(),
                }],
            },
        });
        assert_eq!(s.screen, Screen::Debrief);
        s
    }

    fn debrief(s: &Shell, source: &impl ResourceSource) -> DebriefView {
        match s.view(source) {
            View::Debrief(view) => view,
            other => panic!("not the debrief: {other:?}"),
        }
    }

    /// The scene's `DBFF` on a failure (code 3, gra3's bribe), its `DBFS`
    /// on a success; the report carries the table where it said `\q`, and
    /// the toggle shows the news.
    #[test]
    fn the_debrief_shows_the_scenes_text_for_its_outcome() {
        let texts = Texts::new();
        let mut s = flown("gra3scn1", false, 3);
        let view = debrief(&s, &texts);
        let text = view.text.unwrap();
        assert_eq!(text.name, "GRA3DBFF");
        assert!(text.on_file);
        let player = s.player_name();
        assert_eq!(
            text.report,
            vec![
                Block::Title("MISSION FAILED".into()),
                Block::Paragraph(format!("The bribe, {player}.")),
                Block::Table,
            ]
        );
        assert_eq!(text.news.as_ref().map(Vec::len), Some(2));
        assert!(!view.news_open, "the report shows first");
        let table = &view.record.as_ref().unwrap().table;
        assert_eq!(table.rows.len(), 1);
        assert_eq!(
            (
                table.rows[0].status,
                table.rows[0].reward,
                table.rows[0].time
            ),
            ("Failed", Some(0), None)
        );
        s.debrief_page(true);
        assert!(debrief(&s, &texts).news_open);

        let s = flown("gra3scn1", true, 2);
        let view = debrief(&s, &texts);
        assert_eq!(view.text.as_ref().unwrap().name, "GRA3DBFS");
        let table = view.record.unwrap().table;
        assert_eq!(
            (
                table.rows[0].status,
                table.rows[0].reward,
                table.rows[0].time
            ),
            ("Successful", Some(100_000), Some((1, 35)))
        );
        assert_eq!((table.kills, table.bounty), (1, Some(25_000)));
    }

    /// A random contract's text is the generator's, with its award; a
    /// scene with no text on file says so and carries no table.
    #[test]
    fn a_random_contract_and_a_missing_text() {
        let texts = Texts::new();
        let s = flown("ran2scn1", true, 2);
        let text = debrief(&s, &texts).text.unwrap();
        assert_eq!(text.name, "RAN2DBFS");
        assert_eq!(
            text.report,
            vec![
                Block::Title("PAID".into()),
                Block::Paragraph("You earned 2,000,000.".into()),
                Block::Table,
            ]
        );
        assert_eq!(text.news, None);
        let s = flown("ran2scn1", true, 0);
        let text = debrief(&s, &texts).text.unwrap();
        assert_eq!(text.report[0], Block::Title("NOT PAID".into()));

        let s = flown("abcdscn1", false, 2);
        let mut view = debrief(&s, &texts);
        let text = view.text.take().unwrap();
        assert_eq!((text.name.as_str(), text.on_file), ("ABCDDBFS", false));
        assert!(text.report.is_empty() && text.news.is_none());
        // Without the shell's catalog a random contract has no text either.
        let s = flown("ran2scn1", true, 2);
        assert!(!debrief(&s, &NoText).text.unwrap().on_file);
    }

    /// bet4dbff, which its authors left without a `\q`, shows the table at
    /// the end of its report; `MERCS_DEBRIEF_TABLE=authored` shows it as
    /// authored, without one.
    #[test]
    fn bet4s_failure_gets_the_table_its_authors_left_out() {
        let texts = Texts::new();
        let mut s = flown("bet4scn1", false, 0);
        s.debrief_table = mercs_campaign::debrief::DebriefTable::Corrected;
        let text = debrief(&s, &texts).text.unwrap();
        assert_eq!(text.name, "BET4DBFF");
        assert_eq!(
            text.report,
            vec![
                Block::Title("MISSION FAILED".into()),
                Block::Paragraph("No table.".into()),
                Block::Table,
            ]
        );
        assert_eq!(text.news, Some(vec![Block::Heading("News".into())]));
        s.debrief_table = mercs_campaign::debrief::DebriefTable::Authored;
        let text = debrief(&s, &texts).text.unwrap();
        assert!(!text.report.contains(&Block::Table));
    }

    struct NoText;
    impl ResourceSource for NoText {
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            None
        }
        fn mek(&self, _: &str) -> Option<MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
            None
        }
    }
}
