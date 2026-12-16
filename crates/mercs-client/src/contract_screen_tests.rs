// **What the screens show for an authored contract**, read off the pictures'
// own text on the desktop (960 x 600) and the touch frame: a real career
// walked to the contract through the shell, with the Titanium archive.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release contract_screen_tests -- --ignored --test-threads=1
// ```

use super::*;
use mercs_shell::shell::View;
use mercs_shell::{Screen, Tab};

fn archive() -> Archive {
    Archive::open(std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap()).unwrap()
}

/// A new Commander company docked at a board that offers `offers`.
fn company(archive: &Archive, offers: &[&str], tag: &str) -> Shell {
    let root = std::env::temp_dir().join(format!(
        "mercs-contract-screens-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.mode = mercs_campaign::career::Mode::MercenaryCommander;
    shell.form.unit_name = "Screen Walk".into();
    shell.form.player_name = "Pilot".into();
    assert!(matches!(shell.found_company(archive), Effect::Saved(_)));
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    let mut board = shell.contract.clone().unwrap();
    board.board_open = true;
    board.last_mission_success = true;
    board.success_successors = offers.iter().map(|s| (*s).to_owned()).collect();
    board.offers =
        mercs_campaign::progression::offers(shell.career.as_ref().unwrap(), &board, archive);
    shell.contract = Some(board);
    shell
}

/// Take offer `index` and depart: the company is deployed on it.
fn deploy(shell: &mut Shell, archive: &Archive, index: usize) {
    shell.select_tab(Tab::Contracts);
    shell.select_offer(index);
    shell.accept_offer(archive);
    assert_eq!(shell.screen, Screen::Departure, "{:?}", shell.notice);
    assert!(
        matches!(shell.depart(archive), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    shell.finish_takeoff();
}

/// MercNet with the dispatch of `definition` selected.
fn dispatch(shell: &mut Shell, archive: &Archive, definition: &str) {
    shell.select_tab(Tab::MercNet);
    let View::MercNet(news) = shell.view(archive) else {
        panic!("not MercNet: {:?}", shell.screen);
    };
    let at = news
        .dispatches
        .iter()
        .position(|d| d.definition.eq_ignore_ascii_case(definition))
        .unwrap_or_else(|| panic!("no dispatch of {definition}: {:?}", news.dispatches));
    shell.select_dispatch(at);
}

/// Every text one settled pass of the shell's screen draws: on the desktop
/// at 960 x 600, or on the touch frame of the owner's phone, with the
/// context's `flags` set (a touch page's own switches).
fn drawn(shell: &mut Shell, archive: &Archive, touch: bool, flags: &[(&str, bool)]) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let (mut host, size) = if touch {
        let (size, density) = crate::ui::touch::kit::DISPLAYS[0];
        (crate::ui::touch::kit::test_host(720.0, density), size)
    } else {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(theme::frame::HEIGHT);
        (host, (960, 600))
    };
    let mut out = Vec::new();
    for _ in 0..2 {
        host.run(size, |context| {
            for (key, value) in flags {
                context.data_mut(|d| d.insert_temp(egui::Id::new(*key), *value));
            }
            screens::draw(context, shell, archive, &mut None, &mut None);
            // What this pass laid down, read before it ends.
            out.clear();
            let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
            if !layers.contains(&egui::LayerId::background()) {
                layers.push(egui::LayerId::background());
            }
            context.graphics(|graphics| {
                for layer in layers {
                    if let Some(list) = graphics.get(layer) {
                        for clipped in list.all_entries() {
                            walk(&clipped.shape, &mut out);
                        }
                    }
                }
            });
        });
    }
    out
}

/// **Item 28: a contract that carries no news says so.** `SIG1CAM1`'s news
/// is the developers' placeholder, which the dispatch drops (item 15); the
/// pane then says there is no news, above the contract, on the desktop and
/// on touch. `BET1CAM1`'s real news shows, and the line does not.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn a_dispatch_with_no_news_says_so() {
    let archive = archive();
    let mut shell = company(&archive, &["sig1cam1", "bet1cam1"], "no-news");
    deploy(&mut shell, &archive, 0);
    dispatch(&mut shell, &archive, "sig1cam1");
    let View::MercNet(news) = shell.view(&archive) else {
        panic!("not MercNet");
    };
    assert!(news.news.is_empty(), "SIG1's placeholder news is dropped");
    assert!(!news.body.is_empty(), "SIG1's contract is on the dispatch");
    for touch in [false, true] {
        let texts = drawn(&mut shell, &archive, touch, &[]);
        assert!(
            texts.iter().any(|t| t == "No news with this contract."),
            "touch {touch}: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("PERIPHERY RAID")),
            "touch {touch}: the contract still shows: {texts:?}"
        );
    }
    // A contract with news: the news, and no such line.
    let mut shell = company(&archive, &["bet1cam1"], "with-news");
    deploy(&mut shell, &archive, 0);
    dispatch(&mut shell, &archive, "bet1cam1");
    for touch in [false, true] {
        let texts = drawn(&mut shell, &archive, touch, &[]);
        assert!(
            !texts.iter().any(|t| t == "No news with this contract."),
            "touch {touch}: {texts:?}"
        );
    }
}
