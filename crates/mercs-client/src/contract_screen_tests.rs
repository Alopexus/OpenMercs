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
    company_as(
        archive,
        offers,
        tag,
        mercs_campaign::career::Mode::MercenaryCommander,
        mercs_campaign::ruleset::Preset::Enhanced,
    )
}

/// The save folder of the company made with `tag`.
fn store_of(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "mercs-contract-screens-{tag}-{}",
        std::process::id()
    ))
}

/// A new company of this career mode and preset, docked at a board that
/// offers `offers`.
fn company_as(
    archive: &Archive,
    offers: &[&str],
    tag: &str,
    mode: mercs_campaign::career::Mode,
    preset: mercs_campaign::ruleset::Preset,
) -> Shell {
    let root = store_of(tag);
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.mode = mode;
    shell.form.preset = preset;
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
    drawn_still(shell, archive, touch, flags, None)
}

/// [`drawn`], and the settled pass painted to the PNG `still` names.
fn drawn_still(
    shell: &mut Shell,
    archive: &Archive,
    touch: bool,
    flags: &[(&str, bool)],
    still: Option<&std::path::Path>,
) -> Vec<String> {
    drawn_prepared(shell, archive, touch, flags, still, &|_| {})
}

/// [`drawn_still`], with `prepare` run on the context before each pass
/// draws (to scroll a region, say).
fn drawn_prepared(
    shell: &mut Shell,
    archive: &Archive,
    touch: bool,
    flags: &[(&str, bool)],
    still: Option<&std::path::Path>,
    prepare: &dyn Fn(&egui::Context),
) -> Vec<String> {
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
        // A picture is painted at the size the screen is flown at.
        let size = if still.is_some() {
            (1920, 1080)
        } else {
            (960, 600)
        };
        (host, size)
    };
    let mut out = Vec::new();
    // The notice stays up from pass to pass, as the client keeps it.
    let mut notice = None;
    for pass in 0..2 {
        let (paint, _) = host.run(size, |context| {
            for (key, value) in flags {
                context.data_mut(|d| d.insert_temp(egui::Id::new(*key), *value));
            }
            prepare(context);
            screens::draw(context, shell, archive, &mut notice, &mut None);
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
        if pass == 1
            && let Some(path) = still
        {
            let mut layer = Framebuffer::new(size.0, size.1);
            paint.paint_changed(None, &mut layer);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(
                path,
                mercs_render::png::encode_rgba(size.0, size.1, &layer.colour),
            )
            .unwrap();
        }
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

/// The touch Briefing's right column on its LANCE page, where the terms are.
const LANCE: &[(&str, bool)] = &[(screens::TOUCH_BRIEFING_LANCE, true)];

/// Every text the four screens before a mission draw for offer `index`,
/// screen by screen, desktop then touch: the board (its offer line and the
/// contract page beside it), the departure review, the contract page once
/// deployed and the dropship's briefing. The company is deployed after.
fn before_the_mission(
    shell: &mut Shell,
    archive: &Archive,
    index: usize,
) -> Vec<(&'static str, bool, Vec<String>)> {
    before_the_mission_stills(shell, archive, index, None)
}

/// [`before_the_mission`], each screen also painted into `stills` where it
/// is given: `board-desktop.png`, `departure-touch.png` and so on.
fn before_the_mission_stills(
    shell: &mut Shell,
    archive: &Archive,
    index: usize,
    stills: Option<&std::path::Path>,
) -> Vec<(&'static str, bool, Vec<String>)> {
    let mut out = Vec::new();
    let mut shoot = |shell: &mut Shell, name: &'static str, flags: &[(&str, bool)]| {
        for touch in [false, true] {
            let still = stills.map(|folder| {
                folder.join(format!(
                    "{}-{}.png",
                    name.replace(' ', "-"),
                    if touch { "touch" } else { "desktop" }
                ))
            });
            out.push((
                name,
                touch,
                drawn_still(shell, archive, touch, flags, still.as_deref()),
            ));
        }
    };
    shell.select_tab(Tab::Contracts);
    shell.select_offer(index);
    shoot(shell, "board", &[]);
    shell.accept_offer(archive);
    assert_eq!(shell.screen, Screen::Departure, "{:?}", shell.notice);
    shoot(shell, "departure", &[]);
    assert!(
        matches!(shell.depart(archive), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    shell.finish_takeoff();
    shell.select_tab(Tab::Contracts);
    shoot(shell, "contract page", &[]);
    seat(shell);
    shell.select_tab(Tab::Bridge);
    shell.accept_offer(archive);
    assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
    shoot(shell, "dropship", LANCE);
    out
}

/// Seat the player in the company's first Mech, if unseated.
fn seat(shell: &mut Shell) {
    let career = shell.career.as_ref().unwrap();
    let player = career.player().unwrap();
    if player.assigned_mech.is_none()
        && let (Some(person), Some(mech)) = (
            player.identity,
            career.hangar.first().and_then(|m| m.identity),
        )
    {
        shell.assign(person, mech);
    }
}

/// A computed term the screens must not show before a mission: a pay of 0
/// or a salvage of none.
fn computed(text: &str) -> bool {
    let words: Vec<String> = text
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    words.windows(2).any(|pair| {
        matches!(
            (pair[0].as_str(), pair[1].as_str()),
            ("pays" | "pay", "0") | ("salvage", "none")
        )
    })
}

/// **Item 25: the Jandex contract reads as it declares until it is flown.**
/// `MASBCAM1` promises 5,000,000 C-Bills and declares no salvage rights;
/// its award fields are 0 and the salvage gate answers no. On the board,
/// the departure review, the contract page and the dropship, on the desktop
/// and on touch, under both presets and both career modes, the screens show
/// the 5,000,000 and nothing that says 0 or none. `SIG1CAM1` shows its
/// declared "Excellent" salvage rights the same way.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn jandex_reads_as_it_declares_before_it_is_flown() {
    use mercs_campaign::career::Mode;
    use mercs_campaign::ruleset::Preset;
    let archive = archive();
    for mode in [Mode::MercenaryCommander, Mode::Mercenary] {
        for preset in [Preset::Classic, Preset::Enhanced] {
            for (index, name, must) in [(0, "masbcam1", "5,000,000"), (1, "sig1cam1", "Excellent")]
            {
                let tag = format!("terms-{name}-{mode:?}-{preset:?}");
                let mut shell = company_as(&archive, &["masbcam1", "sig1cam1"], &tag, mode, preset);
                for (screen, touch, texts) in before_the_mission(&mut shell, &archive, index) {
                    let at = format!("{name} {mode:?} {preset:?} {screen} touch {touch}");
                    assert!(
                        texts.iter().any(|t| t.contains(must)),
                        "{at}: no {must}: {texts:?}"
                    );
                    if name == "masbcam1" {
                        assert!(
                            texts
                                .iter()
                                .any(|t| t.contains("5,000,000 C-Bills plus bounty and bonus.")),
                            "{at}: {texts:?}"
                        );
                    }
                    let shown: Vec<&String> = texts.iter().filter(|t| computed(t)).collect();
                    assert!(shown.is_empty(), "{at}: a computed term: {shown:?}");
                }
            }
        }
    }
}

/// **Item 47b: GRA1's 3,000,000 is the whole contract's.** The evaluation's
/// maximum is the six-month contract (GRA1 500,000, GRA2 500,000, GRA3
/// 2,000,000) and the first mission pays 500,000, which its briefing writes
/// "500,00". On the board, the departure review, the contract page and the
/// dropship, on the desktop and on touch, under both presets and both career
/// modes: the maximum reads "Maximum pay (whole contract)", the offer line
/// "... over the whole contract", and the mission pay its whole figure. A contract
/// of one mission (`MAS1CAM1`) keeps "Maximum pay". With `MERCS_TERMS_STILLS`
/// set to a folder, the Commander company's GRA1 screens are painted there.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn gra1_reads_its_whole_contract_and_its_mission_pay() {
    use mercs_campaign::career::Mode;
    use mercs_campaign::ruleset::Preset;
    let archive = archive();
    let stills = std::env::var_os("MERCS_TERMS_STILLS").map(std::path::PathBuf::from);
    for mode in [Mode::MercenaryCommander, Mode::Mercenary] {
        // Enhanced first: its stills are painted before any assertion.
        for preset in [Preset::Enhanced, Preset::Classic] {
            for (index, name) in [(0, "gra1cam1"), (1, "mas1cam1")] {
                let tag = format!("whole-{name}-{mode:?}-{preset:?}");
                let mut shell = company_as(&archive, &["gra1cam1", "mas1cam1"], &tag, mode, preset);
                let folder = stills.as_ref().filter(|_| {
                    name == "gra1cam1"
                        && mode == Mode::MercenaryCommander
                        && preset == Preset::Enhanced
                });
                for (screen, touch, texts) in before_the_mission_stills(
                    &mut shell,
                    &archive,
                    index,
                    folder.map(|f| f.as_path()),
                ) {
                    let at = format!("{name} {mode:?} {preset:?} {screen} touch {touch}");
                    let has = |words: &str| texts.iter().any(|t| t.contains(words));
                    if name == "mas1cam1" {
                        // Its own lines; the board also lists GRA1's offer.
                        assert!(has("Maximum pay     400,000"), "{at}: {texts:?}");
                        assert!(!has("Maximum pay (whole contract)"), "{at}: {texts:?}");
                        assert!(
                            !texts
                                .iter()
                                .any(|t| t.contains("400,000") && t.contains("whole contract")),
                            "{at}: {texts:?}"
                        );
                        continue;
                    }
                    // The label on its own line, the value in the values'
                    // column under it.
                    let at_label = texts
                        .iter()
                        .position(|t| t == "Maximum pay (whole contract)");
                    assert!(
                        at_label.is_some_and(|i| texts.get(i + 1).map(String::as_str)
                            == Some("                3,000,000 C-Bills plus bounty and bonus.")),
                        "{at}: {texts:?}"
                    );
                    assert!(has("500,000 plus bounty and bonus."), "{at}: {texts:?}");
                    assert!(!has("500,00 plus"), "{at}: the typo: {texts:?}");
                    if screen == "board" {
                        assert!(
                            has(
                                "· pays 3,000,000 C-Bills plus bounty and bonus over the whole contract ·"
                            ),
                            "{at}: the offer line: {texts:?}"
                        );
                    }
                }
            }
        }
    }
}

/// Where the pictures of the board and of the departure go, if anywhere.
fn board_stills() -> Option<std::path::PathBuf> {
    std::env::var_os("MERCS_BOARD_STILLS").map(std::path::PathBuf::from)
}

/// Every text the shell's screen draws, desktop then touch, each also
/// painted as `<name>-desktop.png` and `<name>-touch.png`.
fn both(shell: &mut Shell, archive: &Archive, name: &str) -> [Vec<String>; 2] {
    let notice = shell.notice.clone();
    [false, true].map(|touch| {
        shell.notice.clone_from(&notice);
        let still = board_stills().map(|folder| {
            let kind = if touch { "touch" } else { "desktop" };
            folder.join(format!("{name}-{kind}.png"))
        });
        drawn_still(shell, archive, touch, &[], still.as_deref())
    })
}

/// **A loaded career's board has nothing picked** (desktop and touch, both
/// presets): the board asks for a contract, Starport's REVIEW DEPARTURE
/// opens none and says the same, and the contract the player then picks is
/// the one the departure shows. A contract he has departed on loads as
/// itself.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn a_loaded_careers_board_waits_for_a_pick() {
    use mercs_campaign::career::Mode;
    use mercs_campaign::ruleset::Preset;
    let archive = archive();
    for preset in [Preset::Classic, Preset::Enhanced] {
        let tag = format!("no-pick-{preset:?}");
        let offers = ["gra1cam1", "bet1cam1", "mas1cam1"];
        let mut shell = company_as(&archive, &offers, &tag, Mode::MercenaryCommander, preset);
        let load = |shell: &mut Shell| {
            shell.set_slot_name("Picked");
            assert!(matches!(shell.save_here(), Effect::Saved(_)));
            let mut loaded = Shell::new(SaveStore::new(store_of(&tag)));
            loaded.open_saves();
            let slots = SaveStore::new(store_of(&tag)).slots();
            loaded.select_slot(slots.iter().position(|s| s.slot == "Picked").unwrap());
            assert!(matches!(loaded.load_selected(), Effect::Loaded(_)));
            loaded.notice = None;
            loaded
        };
        shell.select_offer(2);
        let mut loaded = load(&mut shell);
        loaded.select_tab(Tab::Contracts);
        let board = both(&mut loaded, &archive, "board-after-a-load");
        loaded.select_tab(Tab::Bridge);
        both(&mut loaded, &archive, "starport-after-a-load");
        loaded.accept_offer(&archive);
        let pressed = both(&mut loaded, &archive, "review-departure-pressed");
        assert_eq!(loaded.screen, Screen::Bridge, "{:?}", loaded.notice);
        for (touch, texts) in board.iter().chain(&pressed).enumerate() {
            assert!(
                texts.iter().any(|t| t == "Choose a contract."),
                "{preset:?} {touch}: {texts:?}"
            );
        }
        loaded.select_tab(Tab::Contracts);
        loaded.select_offer(2);
        for texts in both(&mut loaded, &archive, "board-picked") {
            assert!(
                !texts.iter().any(|t| t == "Choose a contract."),
                "{texts:?}"
            );
        }
        deploy(&mut loaded, &archive, 2);
        let mut aboard = load(&mut loaded);
        assert!(aboard.deployed());
        assert_eq!(aboard.contract.as_ref().unwrap().definition, "mas1cam1");
        aboard.accept_offer(&archive);
        assert_eq!(aboard.screen, Screen::Briefing, "{:?}", aboard.notice);
    }
}

/// **The ring starts on the board's first row and picks nothing by it**, the
/// pad's step and the keyboard's arrow alike, on the desktop and on touch;
/// it starts on the picked row once there is one.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn the_ring_starts_on_the_first_row_and_picks_nothing() {
    use crate::pad_bindings::MenuNav;
    let archive = archive();
    let mut shell = company(&archive, &["gra1cam1", "bet1cam1", "mas1cam1"], "ring");
    shell.select_tab(Tab::Contracts);
    // The height of the control the first step lands on; with `press`, A
    // is pressed on it.
    let start = |touch: bool, key: bool, press: bool, shell: &mut Shell| {
        let (mut host, size) = if touch {
            let (size, density) = crate::ui::touch::kit::DISPLAYS[0];
            (crate::ui::touch::kit::test_host(720.0, density), size)
        } else {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(theme::frame::HEIGHT);
            (host, (960, 600))
        };
        for pass in 0..5 {
            match pass {
                2 if key => host.push_window_key(egui::Key::ArrowDown, true, false),
                2 => host.push_pad_step(MenuNav::Down),
                3 if press => host.push_pad_step(MenuNav::Accept),
                _ => {}
            }
            host.run(size, |context| {
                screens::draw(context, shell, &archive, &mut None, &mut None);
            });
        }
        let id = host.context().memory(egui::Memory::focused).unwrap();
        host.context().read_response(id).unwrap().rect.center().y
    };
    for (touch, key) in [(false, false), (false, true), (true, false), (true, true)] {
        shell.select_tab(Tab::Bridge);
        shell.select_tab(Tab::Contracts);
        let first = start(touch, key, false, &mut shell);
        assert_eq!(shell.picked_offer(), None);
        start(touch, key, true, &mut shell);
        assert_eq!(shell.picked_offer(), Some(0), "the first row's own press");
        shell.select_offer(2);
        let third = start(touch, key, false, &mut shell);
        assert_eq!(shell.picked_offer(), Some(2));
        assert!(third > first + 40.0, "{touch} {key}: {first} {third}");
        let mut again = Shell::new(shell.store().clone());
        shell.set_slot_name("Ring");
        assert!(matches!(shell.save_here(), Effect::Saved(_)));
        again.open_saves();
        let slots = again.store().slots();
        again.select_slot(slots.iter().position(|s| s.slot == "Ring").unwrap());
        assert!(matches!(again.load_selected(), Effect::Loaded(_)));
        shell = again;
    }
}

/// **The departure screen speaks of the contract being signed alone**: no
/// other offer's name and nothing about how boards work, on the desktop and
/// on touch, for `OUT1CAM1` from a board that also offers `MAS7CAM1`.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn the_departure_screen_names_no_other_contract() {
    let archive = archive();
    let mut shell = company(&archive, &["out1cam1", "mas7cam1", "ran4cam1"], "out1");
    shell.select_tab(Tab::Contracts);
    shell.select_offer(0);
    // The board names the offer it takes away and says nothing of boards; on
    // touch those lines are under the pane's fold, so it is scrolled to them.
    let [desktop, _] = both(&mut shell, &archive, "out1-board");
    let down = |context: &egui::Context| {
        let next = egui::Id::new("touch-scroll-next").with("touch-offer");
        context.data_mut(|d| d.insert_temp(next, Some(200.0_f32)));
    };
    let still = board_stills().map(|folder| folder.join("out1-board-touch-scrolled.png"));
    let touch = drawn_prepared(&mut shell, &archive, true, &[], still.as_deref(), &down);
    for texts in [desktop, touch] {
        let says = |words: &str| texts.iter().any(|t| t.contains(words));
        assert!(
            says("leaves the board when this job is taken."),
            "{texts:?}"
        );
        for general in ["replaces this board", "drawn afresh"] {
            assert!(!says(general), "{general}: {texts:?}");
        }
    }
    shell.accept_offer(&archive);
    assert_eq!(shell.screen, Screen::Departure, "{:?}", shell.notice);
    let departure = both(&mut shell, &archive, "out1-departure");
    for texts in departure {
        for own in ["OUT1CAM1", "Runs ", "Projected return"] {
            assert!(texts.iter().any(|t| t.contains(own)), "{own}: {texts:?}");
        }
        for other in [
            "EXTRACTION",
            "the board",
            "this board",
            "next board",
            "planning date",
        ] {
            assert!(
                !texts.iter().any(|t| t.contains(other)),
                "{other}: {texts:?}"
            );
        }
    }
    // A contract's own two lines beside its dates.
    for (name, own) in [
        ("lut1cam1", "leads on to the story's last mission"),
        ("gra1cam1", "ends the career"),
    ] {
        let mut shell = company(&archive, &[name, "mas8cam1"], name);
        shell.select_offer(0);
        shell.accept_offer(&archive);
        for texts in both(&mut shell, &archive, &format!("{name}-departure")) {
            assert!(texts.iter().any(|t| t.contains(own)), "{own}: {texts:?}");
        }
    }
}

fn result(success: bool) -> MissionReturn {
    MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: MissionResult {
            tag: *b"MRES",
            outcome_code: if success {
                mercs_sim::result::OUTCOME_SUCCESS
            } else {
                3
            },
            unknown_08: -1,
            unknown_0c: -1,
            objectives: Vec::new(),
        },
        handoff: CareerHandoff {
            status: 1,
            kills_first: 0,
            kills_second: 0,
        },
        damage: Vec::new(),
        recovery: Vec::new(),
    }
}

/// **Item 25: what Jandex settles is unchanged, and a save taken before
/// launch shows the same screens.** `MASBCAM1`'s award fields are 0 and 0,
/// so flown to either outcome it pays no compensation. The salvage gate
/// reads its scene, `DOU1SCN1`, whose row allows every mission: won, the
/// debrief offers recovery; lost, none; and the debrief says so. The
/// contract page and the dropship read the same, desktop and touch, after
/// the company is saved at the Bridge before launch and the save is loaded
/// into a fresh shell.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn jandex_settles_as_before_and_a_save_before_launch_reads_the_same() {
    let archive = archive();
    for success in [true, false] {
        let tag = format!("settle-{success}");
        let mut shell = company(&archive, &["masbcam1"], &tag);
        deploy(&mut shell, &archive, 0);
        seat(&mut shell);
        let screens = |shell: &mut Shell| {
            let mut texts = Vec::new();
            shell.select_tab(Tab::Contracts);
            for touch in [false, true] {
                texts.push(drawn(shell, &archive, touch, &[]));
            }
            shell.select_tab(Tab::Bridge);
            shell.accept_offer(&archive);
            assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
            for touch in [false, true] {
                texts.push(drawn(shell, &archive, touch, LANCE));
            }
            shell.stand_down();
            texts
        };
        shell.notice = None;
        let before = screens(&mut shell);
        shell.set_slot_name("Before_Jandex");
        assert!(
            matches!(shell.save_here(), Effect::Saved(_)),
            "{:?}",
            shell.notice
        );
        let mut loaded = Shell::new(SaveStore::new(store_of(&tag)));
        loaded.open_saves();
        let slot = SaveStore::new(store_of(&tag))
            .slots()
            .iter()
            .position(|s| s.slot == "Before_Jandex")
            .expect("the save before launch");
        loaded.select_slot(slot);
        assert!(
            matches!(loaded.load_selected(), Effect::Loaded(_)),
            "{:?}",
            loaded.notice
        );
        loaded.screen = Screen::Bridge;
        loaded.notice = None;
        assert_eq!(screens(&mut loaded), before, "the loaded save's screens");
        // Flown: today's settlement.
        let contract = loaded.contract.clone().unwrap();
        assert_eq!((contract.award_a, contract.award_b), (0, 0));
        let balance = loaded.career.as_ref().unwrap().balance;
        loaded.accept_offer(&archive);
        let Effect::Launch(_) = loaded.launch() else {
            panic!("the launch was refused: {:?}", loaded.notice);
        };
        loaded.mission_returned(result(success));
        while loaded.cinematic().is_some() {
            loaded.finish_cinematic();
        }
        let View::Debrief(debrief) = loaded.view(&archive) else {
            panic!("not the debrief: {:?}", loaded.screen);
        };
        let record = debrief.record.expect("the debrief's record");
        assert_eq!(record.success, success);
        assert_eq!(record.settlement.compensation, 0, "the award fields");
        assert_eq!(record.settlement.gross_payment, 0, "no objectives flown");
        assert_eq!(record.salvage_allowed, success, "the gate, by the scene");
        assert!(loaded.career.as_ref().unwrap().pending_salvage.is_empty());
        assert_eq!(
            record.settlement.balance_before, balance,
            "the settlement starts from the balance"
        );
        assert_eq!(
            record.settlement.balance_after,
            balance - record.settlement.expenses,
            "only the running costs move the balance"
        );
        let texts = drawn(&mut loaded, &archive, false, &[]);
        let salvage_line = if success {
            "Salvage: this contract allows recovery. Continue to review any candidate wrecks."
        } else {
            "Salvage: none on this contract."
        };
        assert!(texts.iter().any(|t| t == salvage_line), "{texts:?}");
        println!(
            "JANDEX {}: compensation {}, expenses {}, balance {} -> {}",
            if success { "won" } else { "lost" },
            record.settlement.compensation,
            record.settlement.expenses,
            record.settlement.balance_before,
            record.settlement.balance_after
        );
    }
}

/// **The contracts whose evaluation promises salvage settle by the
/// original's table, from a save taken before the mission, and the debrief
/// says why there is none** (ADR 0294, the owner's decisions of 2026-12-19,
/// both presets, desktop and touch). `SIG1CAM1`, `MCC1CAM1`, `TRA1CAM1` and
/// `TRAWCAM1` declare salvage rights where the table refuses the scene they
/// fly. A company deployed on each, saved at the Bridge before launch and
/// loaded into a fresh shell, wins with a wreck on the field: Sigurd's
/// debrief offers recovery and the wreck is on the pile, as the table keeps
/// its promise on no mission; the other three offer none and say why in one
/// line. Lost, `TRA1CAM1` says only that there is none. With
/// `MERCS_SALVAGE_STILLS` set to a folder, each debrief is painted there.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn a_promised_salvage_settles_from_a_save_before_the_mission() {
    use mercs_campaign::ruleset::Preset;
    use mercs_campaign::salvage::Withheld;
    const ALLOWED: &str =
        "Salvage: this contract allows recovery. Continue to review any candidate wrecks.";
    const NONE: &str = "Salvage: none on this contract.";
    let stills = std::env::var_os("MERCS_SALVAGE_STILLS").map(std::path::PathBuf::from);
    let archive = archive();
    let mut wrong = Vec::new();
    for (definition, success, line, pile_wanted) in [
        ("sig1cam1", true, ALLOWED, 1),
        ("mcc1cam1", true, Withheld::Covert.line(), 0),
        ("tra1cam1", true, Withheld::Training.line(), 0),
        ("trawcam1", true, Withheld::Training.line(), 0),
        ("tra1cam1", false, NONE, 0),
    ] {
        for preset in [Preset::Classic, Preset::Enhanced] {
            let tag = format!("promised-{definition}-{success}-{preset:?}");
            let mut shell = company_as(
                &archive,
                &[definition],
                &tag,
                mercs_campaign::career::Mode::MercenaryCommander,
                preset,
            );
            deploy(&mut shell, &archive, 0);
            seat(&mut shell);
            shell.notice = None;
            shell.set_slot_name("Before_Promise");
            assert!(
                matches!(shell.save_here(), Effect::Saved(_)),
                "{:?}",
                shell.notice
            );
            let mut loaded = Shell::new(SaveStore::new(store_of(&tag)));
            loaded.open_saves();
            let slot = SaveStore::new(store_of(&tag))
                .slots()
                .iter()
                .position(|s| s.slot == "Before_Promise")
                .expect("the save before launch");
            loaded.select_slot(slot);
            assert!(
                matches!(loaded.load_selected(), Effect::Loaded(_)),
                "{:?}",
                loaded.notice
            );
            loaded.screen = Screen::Bridge;
            loaded.notice = None;
            assert!(
                loaded
                    .contract
                    .as_ref()
                    .is_some_and(|c| c.definition.eq_ignore_ascii_case(definition)),
                "{definition}: the loaded contract"
            );
            loaded.accept_offer(&archive);
            let Effect::Launch(_) = loaded.launch() else {
                panic!("{definition}: the launch was refused: {:?}", loaded.notice);
            };
            let mut returned = result(success);
            returned.launched_under = loaded.ruleset;
            returned.handoff.kills_first = 1;
            returned.recovery = vec![mercs_campaign::salvage::Recovery {
                chassis: "tbr00".into(),
                label: String::new(),
                sections: [[10, 0, 5]; 8],
                rolls: [99; 96],
                gift: false,
                company: None,
                name: None,
            }];
            loaded.mission_returned(returned);
            while loaded.cinematic().is_some() {
                loaded.finish_cinematic();
            }
            let View::Debrief(debrief) = loaded.view(&archive) else {
                panic!("{definition}: not the debrief: {:?}", loaded.screen);
            };
            let record = debrief.record.expect("the debrief's record");
            let pile = loaded.career.as_ref().unwrap().pending_salvage.len();
            for touch in [false, true] {
                let still = stills.as_ref().map(|folder| {
                    folder.join(format!(
                        "{definition}-{}-{preset:?}-{}.png",
                        if success { "won" } else { "lost" },
                        if touch { "touch" } else { "desktop" }
                    ))
                });
                // Touch reads the report in a region that scrolls, the
                // salvage line at its foot: scroll down until it shows.
                let mut texts = Vec::new();
                for step in 0..if touch { 80 } else { 1 } {
                    let to = |context: &egui::Context| {
                        if touch {
                            let next =
                                egui::Id::new("touch-scroll-next").with(("touch-debrief", false));
                            #[allow(clippy::cast_precision_loss)]
                            let offset = step as f32 * 60.0;
                            context.data_mut(|d| d.insert_temp(next, Some(offset)));
                        }
                    };
                    texts =
                        drawn_prepared(&mut loaded, &archive, touch, &[], still.as_deref(), &to);
                    if texts.iter().any(|t| t.starts_with("Salvage:")) {
                        break;
                    }
                }
                let salvage_lines: Vec<&String> =
                    texts.iter().filter(|t| t.starts_with("Salvage:")).collect();
                println!(
                    "{definition} {preset:?} touch {touch}: won {} salvage {} pile {pile} lines {salvage_lines:?}",
                    record.success, record.salvage_allowed
                );
                if !(record.success == success
                    && record.salvage_allowed == (pile_wanted == 1)
                    && pile == pile_wanted
                    && salvage_lines == [line])
                {
                    wrong.push(format!("{definition} {success} {preset:?} touch {touch}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "settled against the rule: {wrong:?}");
}

/// A text one settled pass drew: its words, size, colour, rect and clip.
#[derive(Clone, Debug)]
struct Placed {
    text: String,
    size: f32,
    colour: egui::Color32,
    rect: egui::Rect,
    clip: egui::Rect,
}

/// Every text one settled pass of the debrief draws (two passes, the
/// count held finished), at a desktop window of `size` or, with no size,
/// on the touch frame of the owner's phone; and the screen's rect.
fn placed(
    shell: &mut Shell,
    archive: &Archive,
    size: Option<(u32, u32)>,
) -> (Vec<Placed>, egui::Rect) {
    fn walk(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Placed>) {
        match shape {
            egui::Shape::Text(text) => {
                let format = text.galley.job.sections.first().map(|s| &s.format);
                let set = format.map_or(egui::Color32::PLACEHOLDER, |f| f.color);
                out.push(Placed {
                    text: text.galley.text().to_owned(),
                    size: format.map_or(0.0, |f| f.font_id.size),
                    colour: text.override_text_color.unwrap_or(
                        if set == egui::Color32::PLACEHOLDER {
                            text.fallback_color
                        } else {
                            set
                        },
                    ),
                    rect: egui::Rect::from_min_size(text.pos, text.galley.size()),
                    clip,
                });
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let (mut host, size) = match size {
        Some(size) => {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(theme::frame::HEIGHT);
            (host, size)
        }
        None => {
            let (size, density) = crate::ui::touch::kit::DISPLAYS[0];
            (crate::ui::touch::kit::test_host(720.0, density), size)
        }
    };
    let mut out = Vec::new();
    let mut screen = egui::Rect::NOTHING;
    for _ in 0..2 {
        host.run(size, |context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(screens::TITLE_STILL), true));
            screens::draw(context, shell, archive, &mut None, &mut None);
            out.clear();
            let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
            if !layers.contains(&egui::LayerId::background()) {
                layers.push(egui::LayerId::background());
            }
            context.graphics(|graphics| {
                for layer in layers {
                    if let Some(list) = graphics.get(layer) {
                        for clipped in list.all_entries() {
                            walk(&clipped.shape, clipped.clip_rect, &mut out);
                        }
                    }
                }
            });
            screen = context.screen_rect();
        });
    }
    (out, screen)
}

/// **The debrief's "no salvage" line sits with the results, in the weight
/// of the cash bounty's** (the owner, 20 December). `MCC1CAM1` (a long
/// report) and `TRA1CAM1` (a short one), won with two kills, offer no
/// salvage and say why. At 1280 x 720, 1920 x 1080 and on the touch frame,
/// in both presets, the reason's line is drawn once, in the "Cash bounty"
/// line's size and colour, whole on the screen without scrolling: on the
/// desktop directly under the bounty and at its left; on touch, whose right
/// column is full, as the report's first line, beside OBJECTIVES and no
/// lower than the bounty's foot. Every other text the page draws stands where it
/// stands when the record carries no reason (the plain line at the foot), or
/// at most the line's own height (and its spacing) lower; the Settlement's
/// figures do not move at all.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn the_no_salvage_line_sits_with_the_results() {
    use mercs_campaign::ruleset::Preset;
    use mercs_campaign::salvage::Withheld;
    let objective = |kind: u8, elapsed: i32, text: &str| mercs_sim::result::ObjectiveResult {
        succeeded: true,
        kind,
        unknown_08: -1,
        elapsed_seconds: elapsed,
        mandatory: kind == 1,
        description: text.into(),
    };
    let archive = archive();
    let mut wrong = Vec::new();
    for (definition, withheld) in [
        ("mcc1cam1", Withheld::Covert),
        ("tra1cam1", Withheld::Training),
    ] {
        for preset in [Preset::Classic, Preset::Enhanced] {
            let tag = format!("no-salvage-line-{definition}-{preset:?}");
            let mut shell = company_as(
                &archive,
                &[definition],
                &tag,
                mercs_campaign::career::Mode::MercenaryCommander,
                preset,
            );
            deploy(&mut shell, &archive, 0);
            seat(&mut shell);
            shell.accept_offer(&archive);
            let Effect::Launch(_) = shell.launch() else {
                panic!("{definition}: the launch was refused: {:?}", shell.notice);
            };
            let mut returned = result(true);
            returned.launched_under = shell.ruleset;
            returned.handoff.kills_first = 2;
            returned.result.objectives = vec![
                objective(1, 372, "Objective 1"),
                objective(8, 543, "Nav Alpha"),
            ];
            shell.mission_returned(returned);
            while shell.cinematic().is_some() {
                shell.finish_cinematic();
            }
            assert_eq!(shell.screen, Screen::Debrief, "{definition}");
            let record = shell.debrief.clone().expect("the debrief's record");
            assert_eq!(record.salvage_withheld, Some(withheld), "{definition}");
            let line = withheld.line();
            for size in [Some((1280, 720)), Some((1920, 1080)), None] {
                let place = size.map_or("touch".to_owned(), |(w, h)| format!("{w}x{h}"));
                let case = format!("{definition} {preset:?} {place}");
                let (drawn, screen) = placed(&mut shell, &archive, size);
                let find = |start: &str| -> Vec<&Placed> {
                    drawn.iter().filter(|p| p.text.starts_with(start)).collect()
                };
                let lines = find("Salvage:");
                let bounty = find("Cash bounty for");
                let (Some(salvage), Some(bounty)) = (lines.first(), bounty.first()) else {
                    wrong.push(format!("{case}: salvage {lines:?} bounty {bounty:?}"));
                    continue;
                };
                let whole =
                    salvage.clip.contains_rect(salvage.rect) && screen.contains_rect(salvage.rect);
                println!(
                    "{case}: salvage {:?} size {} {:?} clip {:?} whole {whole}; bounty {:?} size {} {:?}; screen {screen:?}",
                    salvage.rect,
                    salvage.size,
                    salvage.colour,
                    salvage.clip,
                    bounty.rect,
                    bounty.size,
                    bounty.colour
                );
                if lines.len() != 1 || salvage.text != line {
                    wrong.push(format!("{case}: the lines {lines:?}"));
                }
                if salvage.size != bounty.size || salvage.colour != bounty.colour {
                    wrong.push(format!(
                        "{case}: weight {} {:?}, the bounty's {} {:?}",
                        salvage.size, salvage.colour, bounty.size, bounty.colour
                    ));
                }
                // The desktop: directly under the bounty, at its left. Touch,
                // whose right column is full: the report's first line, beside
                // OBJECTIVES, its top no lower than the bounty's foot.
                let gap = salvage.rect.top() - bounty.rect.bottom();
                let placed_right = if size.is_some() {
                    (-0.5..=bounty.rect.height()).contains(&gap)
                        && (salvage.rect.left() - bounty.rect.left()).abs() <= 0.5
                } else {
                    gap <= 0.0
                        && !drawn.iter().any(|p| {
                            p.clip == salvage.clip && p.rect.top() < salvage.rect.top() - 0.5
                        })
                };
                if !placed_right {
                    wrong.push(format!(
                        "{case}: not with the results: {:?} against the bounty's {:?}",
                        salvage.rect, bounty.rect
                    ));
                }
                if !whole {
                    wrong.push(format!(
                        "{case}: not whole without scrolling: {:?} in {:?}",
                        salvage.rect, salvage.clip
                    ));
                }
                // Against the page with no reason: what moved, and how far.
                let mut plain = record.clone();
                plain.salvage_withheld = None;
                let kept = std::mem::replace(shell.debrief.as_mut().unwrap(), plain);
                let (without, _) = placed(&mut shell, &archive, size);
                *shell.debrief.as_mut().unwrap() = kept;
                let allowed = salvage.rect.height() + 8.0;
                let mut moved = 0.0_f32;
                for other in drawn.iter().filter(|p| !p.text.starts_with("Salvage:")) {
                    let distance = |p: &Placed| (p.rect.min - other.rect.min).length();
                    let nearest = without
                        .iter()
                        .filter(|p| p.text == other.text)
                        .min_by(|a, b| distance(a).total_cmp(&distance(b)));
                    let Some(before) = nearest else {
                        continue;
                    };
                    let shift = other.rect.min - before.rect.min;
                    moved = moved.max(shift.length());
                    let settlement = [
                        "Compensation",
                        "Rates and kills",
                        "Confirmed kills",
                        "Total income",
                        "Balance",
                        "Expenses total",
                        "PAY",
                        "EXPENSES",
                        "BALANCE",
                    ]
                    .iter()
                    .any(|s| other.text.starts_with(s));
                    if shift.x.abs() > 0.5
                        || shift.y < -0.5
                        || shift.y > allowed
                        || (settlement && (shift.length() > 0.0 || other.rect != before.rect))
                    {
                        wrong.push(format!(
                            "{case}: {:?} moved from {:?} to {:?}",
                            other.text, before.rect, other.rect
                        ));
                    }
                }
                println!("{case}: the most any other text moved: {moved}");
            }
        }
    }
    assert!(wrong.is_empty(), "the no-salvage line: {wrong:#?}");
}

/// **The debrief's figures count and leave the books alone** (desktop):
/// a company flies Jandex (`MASBCAM1`, no award and no objectives, so a
/// net loss of its running costs) and returns to the debrief. The
/// settlement was made and saved before the page drew: the career's
/// balance and the autosave's bytes are the same at the first frame, partway
/// through the count and at its end. Partway through the reward the
/// balance after shows its old figure; at the end its new one. CONTINUE,
/// pressed while the figures count, continues.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn the_debriefs_count_leaves_the_books_alone_and_continue_continues() {
    fn frame(
        host: &mut crate::ui::UiHost,
        shell: &mut Shell,
        archive: &Archive,
        clock: f64,
    ) -> Vec<(String, egui::Rect)> {
        fn walk(shape: &egui::Shape, at: egui::Vec2, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(text) => out.push((
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2() + at),
                )),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, at, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        host.run((960, 600), |context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(crate::write_in::CLOCK), clock));
            screens::draw(context, shell, archive, &mut None, &mut None);
            let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
            if !layers.contains(&egui::LayerId::background()) {
                layers.push(egui::LayerId::background());
            }
            context.graphics(|graphics| {
                for layer in layers {
                    if let Some(list) = graphics.get(layer) {
                        for clipped in list.all_entries() {
                            walk(&clipped.shape, egui::Vec2::ZERO, &mut out);
                        }
                    }
                }
            });
        });
        out
    }
    fn desktop() -> crate::ui::UiHost {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(theme::frame::HEIGHT);
        host
    }
    let figure = |drawn: &[(String, egui::Rect)]| {
        let (text, _) = drawn
            .iter()
            .find(|(t, _)| t.starts_with("Balance after"))
            .unwrap_or_else(|| panic!("no balance after: {drawn:?}"));
        let digits = text["Balance after".len()..].trim();
        let (sign, digits) = match digits.strip_prefix("− ") {
            Some(rest) => (-1, rest),
            None => (1, digits),
        };
        sign * digits.replace(',', "").parse::<i32>().unwrap()
    };
    let archive = archive();
    let mut shell = company(&archive, &["masbcam1"], "count-up");
    deploy(&mut shell, &archive, 0);
    seat(&mut shell);
    shell.accept_offer(&archive);
    let Effect::Launch(_) = shell.launch() else {
        panic!("the launch was refused: {:?}", shell.notice);
    };
    let Effect::Saved(autosave) = shell.mission_returned(result(true)) else {
        panic!("the settlement did not save: {:?}", shell.notice);
    };
    assert_eq!(shell.screen, Screen::Debrief);
    let record = shell.debrief.clone().expect("the debrief's record");
    let s = &record.settlement;
    assert!(s.applied);
    assert!(
        s.balance_after < s.balance_before,
        "a net loss: {} -> {}",
        s.balance_before,
        s.balance_after
    );
    let books = |shell: &Shell| {
        (
            shell.career.as_ref().unwrap().balance,
            std::fs::read(&autosave).expect("the autosave"),
        )
    };
    let settled = books(&shell);
    assert_eq!(settled.0, s.balance_after, "settled before the page drew");
    let mut host = desktop();
    let first = frame(&mut host, &mut shell, &archive, 0.0);
    assert_eq!(books(&shell), settled, "the first frame");
    assert_eq!(
        figure(&first),
        s.balance_before,
        "the count starts at the old figure"
    );
    let partway = frame(
        &mut host,
        &mut shell,
        &archive,
        crate::count_up::REWARD_SECONDS * 0.5,
    );
    assert_eq!(
        figure(&partway),
        s.balance_before,
        "the reward is still counting"
    );
    assert!(crate::count_up::counting(host.context()));
    assert_eq!(books(&shell), settled, "partway");
    let last = frame(&mut host, &mut shell, &archive, crate::count_up::SECONDS);
    assert_eq!(figure(&last), s.balance_after);
    assert!(!crate::count_up::counting(host.context()));
    assert_eq!(books(&shell), settled, "the last frame");
    println!(
        "count-up: Jandex balance {} -> {} on the page, career {}, autosave {} bytes unchanged",
        s.balance_before,
        s.balance_after,
        settled.0,
        settled.1.len()
    );
    // CONTINUE, pressed while the figures count, continues.
    let mut host = desktop();
    frame(&mut host, &mut shell, &archive, 0.0);
    let drawn = frame(&mut host, &mut shell, &archive, 0.2);
    assert!(crate::count_up::counting(host.context()));
    let (_, button) = drawn
        .iter()
        .find(|(t, _)| t == "CONTINUE")
        .expect("CONTINUE drawn");
    let at = button.center();
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    host.push_events(vec![egui::Event::PointerMoved(at)]);
    frame(&mut host, &mut shell, &archive, 0.25);
    host.push_events(vec![press(true)]);
    frame(&mut host, &mut shell, &archive, 0.3);
    assert!(
        !crate::count_up::counting(host.context()),
        "the press finished the count"
    );
    assert_eq!(
        shell.screen,
        Screen::Debrief,
        "nothing acts on the press alone"
    );
    host.push_events(vec![press(false)]);
    frame(&mut host, &mut shell, &archive, 0.35);
    assert_ne!(shell.screen, Screen::Debrief, "CONTINUE continued");
}
