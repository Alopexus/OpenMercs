//! Item 18 on the shell's own screens: the board, the briefing, a delivered
//! dispatch and the saved history show the corrected words, and nothing the
//! career stores is rewritten.
use super::deployment_tests::fixture;
use super::*;
use mercs_formats::campaign::{Definition, Header};

const BODY: &[u8] = b"\\lDraconis Combine Counter-Insurgency Countract\\n\n\\n\nThe Draconis Combine requires an small but experienced Mercenary unit. The ideal canidate asks: who's there? \\p of \\m \x93knows\x94 \x97 caf\xE9.\\n\n";
const NEWS: &[u8] =
    b"\\cComstar News Service\\n\n\\tNew Ivaarsen is home to covert opperations.\\n\n";

struct Source;
impl ResourceSource for Source {
    fn definition(&self, name: &str) -> Option<Definition> {
        // Two definitions with the same text: the archive's BET4CAM1 has the
        // body's slips on file and BET1CAM1 the news's.
        (name.eq_ignore_ascii_case("bet4cam1") || name.eq_ignore_ascii_case("bet1cam1")).then(
            || Definition {
                header: Some(Header {
                    campaign_type_selector: 2,
                    campaign_year: 3044,
                    scalar_126: 0,
                    scenario: "bet4scn1".into(),
                    presentation_names: Default::default(),
                    award_a: 500,
                    award_b: 0,
                    expense_period_multiplier: 1,
                    objective_rates: [0; 3],
                }),
                news: NEWS.to_vec(),
                body: BODY.to_vec(),
                ..Default::default()
            },
        )
    }
    fn mek(&self, _: &str) -> Option<MekConfig> {
        None
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
    fn briefing_orders(&self, name: &str) -> Option<String> {
        name.eq_ignore_ascii_case("mcc7brf1")
            .then(|| "\\lORDERS\\n\nThey must be stopped .  You will escort a platoon.\\n".into())
    }
}

fn text(blocks: &[Block]) -> String {
    authored::plain(blocks)
}

#[test]
fn the_board_the_briefing_the_dispatch_and_the_history_agree() {
    let mut shell = fixture();
    shell.career.as_mut().unwrap().unit_name = "Grey Wolves".into();
    let contract = shell.contract.as_mut().unwrap();
    contract.board_open = true;
    let offer = |definition: &str| Offer {
        generated: None,
        generation_error: None,
        definition: definition.into(),
        faction: String::new(),
        random: false,
        launchable: true,
    };
    contract.offers = vec![offer("bet4cam1"), offer("bet1cam1")];
    shell.screen = Screen::Contracts;
    shell.select_offer(0);
    let View::Contracts(board) = shell.view(&Source) else {
        panic!("not the board");
    };
    let detail = board.detail.unwrap();
    let shown = text(&detail.body_blocks);
    assert!(shown.contains("Counter-Insurgency Contract"), "{shown}");
    assert!(
        shown.contains("requires a small but experienced"),
        "{shown}"
    );
    // `canidate` is corrected in the six offers that carry it; this one has
    // no such row, so here it is another text's word and stays.
    assert!(
        shown.contains("The ideal canidate asks: who's there?"),
        "{shown}"
    );
    // A real question mark, a straight apostrophe, curly quotes, a dash, an
    // accent, the player's name and the company's are all as written.
    assert!(
        shown.contains("p of Grey Wolves “knows” — café."),
        "{shown}"
    );
    assert!(detail.body.contains("Counter-Insurgency Contract"));
    assert!(
        detail.news.contains("covert opperations"),
        "no such row for this news"
    );
    // The other offer: the news's slip is on file for it, the body's is not.
    shell.select_offer(1);
    let View::Contracts(other) = shell.view(&Source) else {
        panic!("not the board");
    };
    let other = other.detail.unwrap();
    assert!(other.news.contains("covert operations"), "{}", other.news);
    assert!(other.body.contains("Countract"), "{}", other.body);
    shell.select_offer(0);

    // Signed and departed: the contract and the dispatch store the archive's
    // words; every screen that shows them shows the corrected ones.
    shell.accept_offer(&Source);
    assert!(
        matches!(shell.depart(&Source), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    shell.finish_takeoff();
    let stored = shell.contract.as_ref().unwrap();
    assert!(stored.body_text.contains("Countract") && stored.body_text.contains("an small"));
    assert!(stored.news_text.contains("opperations"));
    let dispatch = shell.dispatches().last().unwrap().clone();
    assert!(
        dispatch.body.contains("Countract"),
        "the record is as delivered"
    );
    shell.screen = Screen::Briefing;
    let View::Briefing(briefing) = shell.view(&Source) else {
        panic!("not the briefing");
    };
    assert_eq!(
        text(&briefing.orders_page),
        shown,
        "the briefing reads as the board did"
    );
    shell.screen = Screen::MercNet;
    let View::MercNet(mail) = shell.view(&Source) else {
        panic!("not MercNet");
    };
    assert_eq!(text(&mail.body), shown, "and so does the dispatch");
    assert!(
        mail.dispatches
            .last()
            .unwrap()
            .headline
            .contains("Comstar News Service")
    );
    // The saved history, reopened with no archive behind it: the dispatch's
    // own flattened text, corrected the same way.
    let file = shell.store.load(AUTOSAVE).unwrap();
    let mut reopened = Shell::new(shell.store.clone());
    reopened.install(file);
    reopened.screen = Screen::MercNet;
    let View::MercNet(saved) = reopened.view(&super::tests::NoSource) else {
        panic!("not MercNet");
    };
    let history = text(&saved.body);
    assert!(history.contains("Counter-Insurgency Contract"), "{history}");
    assert!(history.contains("requires a small but"), "{history}");
    assert_eq!(
        reopened.dispatches().last().unwrap().body,
        dispatch.body,
        "the save holds what was delivered"
    );

    // A briefing's orders by its own resource, and a second pass is nothing.
    let orders = Source.briefing_orders("MCC7BRF1").unwrap();
    let once = proofread::correct("mcc7brf1", Field::Orders, &orders).into_owned();
    assert!(once.contains("They must be stopped.  You will escort"));
    assert_eq!(proofread::correct("mcc7brf1", Field::Orders, &once), once);
    // An objective is corrected where the debrief lists it.
    assert_eq!(
        proofread::objective("See Rebel Command safetly to Nav Delta"),
        "See Rebel Command safely to Nav Delta"
    );
}

/// **"ALIEN INVASION?" names the player in both places.** `RANQCAM1`'s news
/// writes one of its two `\p` marks as `/p`. The dispatch is a random
/// contract's, so MercNet shows the text the career saved, in a career that
/// already holds it too.
#[test]
fn the_alien_invasion_dispatch_names_the_player_twice() {
    const NEWS: &str = "\\cALIEN INVASION?\\n\n\\n\n\\tAccording to \\p, the invaders are divided into Clans.\\n\n\\n\n\\tThat was the story months ago.  Now it is clear that /p was telling the truth.\\n\n";
    let mut shell = fixture();
    let player = shell.player_name();
    let mut contract = shell.contract.clone().unwrap();
    contract.definition = "RANQCAM1".into();
    contract.news_text = NEWS.into();
    mercs_campaign::records::push_dispatch(
        &mut shell.career.as_mut().unwrap().records.dispatches,
        &contract,
        &player,
    );
    let delivered = shell.dispatches().last().unwrap().clone();
    assert!(delivered.news.contains("/p"), "as the archive writes it");
    shell.selection.dispatch = shell.dispatches().len() - 1;
    shell.screen = Screen::MercNet;
    let View::MercNet(mail) = shell.view(&Source) else {
        panic!("not MercNet");
    };
    let shown = text(&mail.news);
    assert!(
        shown.contains(&format!("clear that {player} was telling the truth.")),
        "{shown}"
    );
    assert_eq!(shown.matches(&player).count(), 2, "{shown}");
    assert_eq!(shell.dispatches().last(), Some(&delivered), "kept as sent");
}
