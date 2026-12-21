// **The Starport page's three columns** (Company, The lance, Needs
// attention) on a career that fills them: every bay of the hangar taken,
// a lance of four with two damaged and eight spares with no pilot, so
// twelve lines need attention, and three more unread dispatches. Each
// column scrolls by itself under its heading when its content is taller
// than its panel (the wheel over it, a finger's drag, the pad's walk and
// its right stick), and its type is the ramp's dense-list steps. Drawn through `screens::draw`;
// included beside `controller_traps_tests.rs`, whose rig it uses.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --bin mercs-client --release starport_columns -- --ignored --test-threads=1 --nocapture
// ```
//
// `starport_columns_review` prints each column's place, the height its
// content wants and the type steps it uses, and with
// `MERCS_STARPORT_STILLS` set to a folder writes the page's stills there.

/// The columns' headings as drawn.
const STARPORT_TITLES: [&str; 3] = ["COMPANY", "THE LANCE", "NEEDS ATTENTION"];

/// **The MacBook's default display**, 1512 x 982 points at scale 2. The
/// desktop shell lays out on 1080 lines whatever the display's scale, so
/// its frame in pixels is the whole of it.
const MACBOOK: Display = Display::Desktop(3024, 1964);

const STARPORT_DISPLAYS: [Display; 5] = [
    MACBOOK,
    Display::Desktop(1280, 720),
    Display::Desktop(1920, 1080),
    Display::Desktop(2560, 1440),
    Display::Touch,
];

/// **A career that fills the page**, on the rig's (`prepare_store_review`:
/// the commander's Mech with its left arm shot away): three lance mates
/// seated in copies of it, one of them as damaged and two mended; eight
/// spares with no pilot, so every bay is taken, each Mech named; three
/// more unread dispatches.
fn fill_starport(shell: &mut Shell) {
    for wing in 1..=3 {
        stand_up_a_lance_mate(shell, wing);
    }
    let career = shell.career.as_mut().unwrap();
    let levels = career.hangar[0]
        .repair_levels
        .expect("the fixture's repair levels");
    let mend = |mech: &mut mercs_campaign::career::Mech| {
        for (piece, level) in mech.config.pieces.iter_mut().zip(levels) {
            piece.armor = level[0];
            piece.rear_armor = level[1];
            piece.internal = level[2];
        }
    };
    mend(&mut career.hangar[2]);
    mend(&mut career.hangar[3]);
    while career.hangar.len() < mercs_campaign::career::HANGAR_CAPACITY {
        let mut spare = career.hangar[2].clone();
        spare.identity = Some(career.allocate_identity());
        spare.assigned_crew = None;
        career.hangar.push(spare);
    }
    // Each Mech named, so each line needing attention is its own.
    let identities: Vec<_> = career.hangar.iter().filter_map(|m| m.identity).collect();
    let names = [
        "Kestrel", "Hound", "Vixen", "Bramble", "Sable", "Thistle", "Quarry", "Lantern", "Marrow",
        "Juniper", "Wren", "Cinder",
    ];
    for (identity, name) in identities.into_iter().zip(names) {
        career.rename_mech(identity, name).unwrap();
    }
    for (index, news) in [
        "Davion raiders strike the Kurita supply depot on Kessel.",
        "House Steiner posts new garrison contracts along the border.",
        "A mercenary unit is reported missing after a night drop.",
    ]
    .into_iter()
    .enumerate()
    {
        career
            .records
            .dispatches
            .push(mercs_campaign::records::Dispatch {
                definition: format!("REVIEW{index}"),
                campaign_year: 3044,
                faction: "Steiner".into(),
                news: news.into(),
                body: String::new(),
                read: false,
            });
    }
}

/// A rig on the Starport page of the filled career.
fn starport_rig<'a>(archive: &'a Archive, display: Display, tag: &str) -> Rig<'a> {
    let mut rig = Rig::new(archive, display, &format!("starport-{tag}"));
    fill_starport(&mut rig.shell);
    rig.shell.select_tab(mercs_shell::Tab::Bridge);
    rig
}

/// A text drawn, its place, its clip and its font.
struct Typed {
    text: String,
    rect: egui::Rect,
    clip: egui::Rect,
    font: egui::FontId,
}

fn typed_texts(context: &egui::Context) -> Vec<Typed> {
    fn walk(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Typed>) {
        match shape {
            egui::Shape::Text(text) => {
                if let Some(section) = text.galley.job.sections.first() {
                    out.push(Typed {
                        text: text.galley.text().to_owned(),
                        rect: egui::Rect::from_min_size(text.pos, text.galley.size()),
                        clip,
                        font: section.format.font_id.clone(),
                    });
                }
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
    context.graphics(|graphics| {
        for layer in layers {
            if let Some(list) = graphics.get(layer) {
                for clipped in list.all_entries() {
                    walk(&clipped.shape, clipped.clip_rect, &mut out);
                }
            }
        }
    });
    out
}

/// One settled look at the page: its texts with their fonts, the three
/// columns' records, the screen and the paint.
struct PageLook {
    typed: Vec<Typed>,
    columns: Vec<Option<screens::ColumnDrawn>>,
    screen: egui::Rect,
    paint: Option<crate::ui::UiPaint>,
}

impl PageLook {
    /// The texts drawn whole and unclipped in column `index`'s panel.
    fn in_column(&self, index: usize) -> Vec<&Typed> {
        let Some(drawn) = self.columns[index] else {
            return Vec::new();
        };
        let shown = drawn.panel.intersect(self.screen);
        self.typed
            .iter()
            .filter(|t| shown.contains(t.rect.center()) && t.clip.contains(t.rect.center()))
            .collect()
    }

    /// Where `text` is drawn whole on the screen, inside its clip.
    fn whole(&self, text: &str) -> Option<egui::Rect> {
        self.typed
            .iter()
            .find(|t| {
                t.text == text
                    && self.screen.contains_rect(t.rect)
                    && t.clip.expand(0.5).contains_rect(t.rect)
            })
            .map(|t| t.rect)
    }
}

fn page_look(rig: &mut Rig) -> PageLook {
    let mut out = PageLook {
        typed: Vec::new(),
        columns: Vec::new(),
        screen: egui::Rect::NOTHING,
        paint: None,
    };
    for _ in 0..2 {
        let mut effect = None;
        let mut notice = None;
        let (shell, archive) = (&mut rig.shell, rig.archive);
        let (mut typed, mut screen) = (Vec::new(), egui::Rect::NOTHING);
        let (paint, _) = rig.host.run(rig.size, |context| {
            screens::draw(context, shell, archive, &mut notice, &mut effect);
            typed = typed_texts(context);
            screen = context.screen_rect();
        });
        out.typed = typed;
        out.screen = screen;
        out.paint = Some(paint);
    }
    out.columns = (0..3)
        .map(|index| screens::column_drawn(rig.host.context(), index))
        .collect();
    out
}

/// The look after `ms` of passes, for a scroll the clock eases.
fn page_rest(rig: &mut Rig, ms: u64) -> PageLook {
    let until = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    let mut seen = page_look(rig);
    while std::time::Instant::now() < until {
        seen = page_look(rig);
    }
    seen
}

/// A column's height on screen and the height its panel wants to show
/// everything, heading and padding included.
fn shows_and_wants(drawn: &screens::ColumnDrawn) -> (f32, f32) {
    if drawn.scrolls {
        (
            drawn.panel.height(),
            (drawn.view.top() - drawn.panel.top())
                + drawn.content
                + (drawn.panel.bottom() - drawn.view.bottom()),
        )
    } else {
        (drawn.view.height(), drawn.panel.height())
    }
}

/// The ramp's steps by name.
fn ramp_steps() -> Vec<(&'static str, theme::TypeStyle)> {
    use theme::type_ramp as t;
    vec![
        ("DISPLAY", t::DISPLAY),
        ("HEADLINE", t::HEADLINE),
        ("SCREEN_TITLE", t::SCREEN_TITLE),
        ("PANEL_TITLE", t::PANEL_TITLE),
        ("TAB", t::TAB),
        ("BUTTON", t::BUTTON),
        ("BUTTON_SMALL", t::BUTTON_SMALL),
        ("BUTTON_INLINE", t::BUTTON_INLINE),
        ("SECTION_LABEL", t::SECTION_LABEL),
        ("COLUMN_HEADER", t::COLUMN_HEADER),
        ("STATUS_BADGE", t::STATUS_BADGE),
        ("LIST_TITLE", t::LIST_TITLE),
        ("BODY_READ", t::BODY_READ),
        ("BODY", t::BODY),
        ("BODY_SMALL", t::BODY_SMALL),
        ("LIST_SUB", t::LIST_SUB),
        ("DATA", t::DATA),
        ("DATA_SMALL", t::DATA_SMALL),
        ("DATA_DENSE", t::DATA_DENSE),
        ("LIST_SUB_DENSE", t::LIST_SUB_DENSE),
        ("READOUT", t::READOUT),
        ("READOUT_BALANCE", t::READOUT_BALANCE),
        ("FOOTNOTE", t::FOOTNOTE),
        ("READING_TITLE", t::READING_TITLE),
        ("READING_HEADING", t::READING_HEADING),
        ("READING_LABEL", t::READING_LABEL),
    ]
}

/// The ramp's step a font is, by its family and size (steps that differ
/// only in their line height are named together), or what it is when it
/// is none of them.
fn step_of(font: &egui::FontId) -> String {
    let names: Vec<&str> = ramp_steps()
        .into_iter()
        .filter(|(_, style)| ui::font_id(style) == *font)
        .map(|(name, _)| name)
        .collect();
    if names.is_empty() {
        format!("none ({} {})", font.family, font.size)
    } else {
        format!("{} {}", names.join("/"), font.size)
    }
}

/// Each step a column's texts use, with the first text drawn in it, in
/// the order first seen.
fn steps_in(seen: &PageLook, index: usize) -> Vec<(String, String)> {
    let mut steps: Vec<(String, String)> = Vec::new();
    for typed in seen.in_column(index) {
        let step = step_of(&typed.font);
        if !steps.iter().any(|(s, _)| *s == step) {
            steps.push((step, typed.text.chars().take(40).collect()));
        }
    }
    steps
}

/// A tall rig of `display`'s width in points, three times its height, so
/// every line of every column is drawn (the desktop only).
fn tall(rig: &mut Rig, display: Display) {
    if let Display::Desktop(width, height) = display {
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(3.0 * theme::frame::HEIGHT);
        rig.host = host;
        rig.size = (width, 3 * height);
    }
}

fn write_still(paint: Option<&crate::ui::UiPaint>, size: (u32, u32), name: &str) {
    let Some(out) = std::env::var_os("MERCS_STARPORT_STILLS") else {
        return;
    };
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let mut frame = Framebuffer::new(size.0, size.1);
    for texel in &mut frame.colour {
        *texel = palette::FIELD_BLACK.array();
    }
    if let Some(paint) = paint {
        paint.paint(&mut frame);
    }
    let path = out.join(format!("{name}.png"));
    std::fs::write(
        &path,
        mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
    )
    .unwrap();
    println!("starport-columns: wrote {}", path.display());
}

/// The wheel turned `by` points over `at` (down the page is negative) and
/// the scroll come to rest.
fn page_wheel(rig: &mut Rig, at: egui::Pos2, by: f32) -> PageLook {
    rig.host.push_event(egui::Event::PointerMoved(at));
    rig.host.push_event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, by),
        modifiers: egui::Modifiers::default(),
    });
    let seen = page_rest(rig, 400);
    rig.host.push_event(egui::Event::PointerGone);
    seen
}

/// **The measurement**: on each display, each column's panel, the height
/// its content wants, what overflows and the type steps it uses; the
/// page's stills with `MERCS_STARPORT_STILLS` set (the scrolled ones when
/// the page scrolls).
#[test]
#[ignore = "needs original MW2.PRJ"]
fn starport_columns_review() {
    let archive = archive();
    for display in STARPORT_DISPLAYS {
        let mut rig = starport_rig(&archive, display, &format!("review-{}", display.name()));
        // The other pages that write the date: the Contracts tab and the
        // departure review, each with the date as it writes it.
        if display == MACBOOK || display == Display::Touch {
            rig.shell.select_tab(mercs_shell::Tab::Contracts);
            let board = page_rest(&mut rig, 300);
            write_still(
                board.paint.as_ref(),
                rig.size,
                &format!("contracts-{}", display.name()),
            );
            let _ = rig.shell.accept_offer(&archive);
            let departure = page_rest(&mut rig, 300);
            write_still(
                departure.paint.as_ref(),
                rig.size,
                &format!("departure-{}", display.name()),
            );
            for seen in [&board, &departure] {
                let dated = |t: &&Typed| {
                    ["Current date", "return", "Runs ", "waits"]
                        .iter()
                        .any(|w| t.text.contains(w))
                };
                for typed in seen.typed.iter().filter(dated) {
                    println!("starport-columns: {} dated: {}", display.name(), typed.text);
                }
            }
            let _ = rig.shell.stand_down();
            rig.shell.select_tab(mercs_shell::Tab::Bridge);
        }
        let seen = page_rest(&mut rig, 300);
        write_still(
            seen.paint.as_ref(),
            rig.size,
            &format!("starport-{}", display.name()),
        );
        for (index, title) in STARPORT_TITLES.iter().enumerate() {
            let drawn = seen.columns[index].expect("the column's record");
            let (shows, wants) = shows_and_wants(&drawn);
            println!(
                "starport-columns: {} {title}: panel {:?} view {:?} shows {shows:.0} wants {wants:.0} overflow {:.0} scrolls {} content {:.0}",
                display.name(),
                drawn.panel,
                drawn.view,
                (wants - shows).max(0.0),
                drawn.scrolls,
                drawn.content,
            );
        }
        // Every line drawn: a tall frame on the desktop, the visible part
        // on the touch frame.
        let mut every = starport_rig(&archive, display, &format!("tall-{}", display.name()));
        tall(&mut every, display);
        let whole = page_rest(&mut every, 300);
        for (index, title) in STARPORT_TITLES.iter().enumerate() {
            for (step, sample) in steps_in(&whole, index) {
                println!(
                    "starport-columns: {} {title}: step {step}  \"{sample}\"",
                    display.name()
                );
            }
        }
        // The end of each column that scrolls, by the wheel over it.
        for index in 0..3 {
            let Some(drawn) = seen.columns[index].filter(|d| d.scrolls) else {
                continue;
            };
            if drawn.content <= drawn.view.height() + 0.5 {
                continue;
            }
            let ended = page_wheel(&mut rig, drawn.view.center(), -10_000.0);
            write_still(
                ended.paint.as_ref(),
                rig.size,
                &format!("starport-{}-end-{index}", display.name()),
            );
            let _ = page_wheel(&mut rig, drawn.view.center(), 10_000.0);
        }
    }
}

/// **Each column is reachable at the smallest size**: at 1280 x 720, on
/// the MacBook's display and on the touch frame, every column's panel
/// lies on the screen with its heading above a scroll area, and a column
/// whose content is taller than its view scrolls to its end by the wheel
/// over it, the other columns staying where they were. At 1280 x 720 at
/// least one column overflows, so the scroll is shown, not assumed.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn starport_columns_scroll_to_their_ends() {
    let archive = archive();
    for display in [Display::Desktop(1280, 720), MACBOOK, Display::Touch] {
        let mut rig = starport_rig(&archive, display, &format!("reach-{}", display.name()));
        let seen = page_rest(&mut rig, 300);
        let mut overflowing = 0;
        for (index, title) in STARPORT_TITLES.iter().enumerate() {
            let drawn = seen.columns[index]
                .unwrap_or_else(|| panic!("{}: no record of {title}", display.name()));
            assert!(
                drawn.scrolls,
                "{}: {title} has no scroll area: panel {:?}, content wants {:.0} and {:.0} shows",
                display.name(),
                drawn.panel,
                drawn.panel.height(),
                drawn.view.height(),
            );
            assert!(
                seen.screen.expand(0.5).contains_rect(drawn.panel),
                "{}: {title}'s panel {:?} runs off the screen {:?}",
                display.name(),
                drawn.panel,
                seen.screen
            );
            let heading = seen
                .whole(title)
                .unwrap_or_else(|| panic!("{}: {title}'s heading not shown", display.name()));
            assert!(
                heading.bottom() <= drawn.view.top() + 0.5,
                "{}: {title}'s heading {heading:?} is not above its scroll {:?}",
                display.name(),
                drawn.view
            );
            if drawn.content > drawn.view.height() + 0.5 {
                overflowing += 1;
                let others: Vec<f32> = (0..3)
                    .filter(|&i| i != index)
                    .map(|i| seen.columns[i].unwrap().offset)
                    .collect();
                let ended = page_wheel(&mut rig, drawn.view.center(), -10_000.0);
                let after = ended.columns[index].unwrap();
                let end = after.content - after.view.height();
                assert!(
                    (after.offset - end).abs() < 1.0,
                    "{}: the wheel over {title} reached {:.0} of {end:.0}",
                    display.name(),
                    after.offset
                );
                let moved: Vec<f32> = (0..3)
                    .filter(|&i| i != index)
                    .map(|i| ended.columns[i].unwrap().offset)
                    .collect();
                assert_eq!(
                    moved,
                    others,
                    "{}: the wheel over {title} scrolled another column",
                    display.name()
                );
                let back = page_wheel(&mut rig, drawn.view.center(), 10_000.0);
                assert!(back.columns[index].unwrap().offset.abs() < 1.0);
            }
        }
        if display == Display::Desktop(1280, 720) {
            assert!(
                overflowing > 0,
                "1280x720: no column overflows, so its scroll is not shown"
            );
        }
    }
}

/// **A finger's drag scrolls a column** on the touch frame: dragged up
/// from the middle of the longest column, it shows what was below.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn starport_columns_scroll_by_a_drag() {
    let archive = archive();
    let mut rig = starport_rig(&archive, Display::Touch, "drag");
    let seen = page_rest(&mut rig, 300);
    let (index, drawn) = (0..3)
        .filter_map(|i| seen.columns[i].map(|d| (i, d)))
        .max_by(|a, b| {
            (a.1.content - a.1.view.height()).total_cmp(&(b.1.content - b.1.view.height()))
        })
        .unwrap();
    assert!(drawn.scrolls, "{}: no scroll area", STARPORT_TITLES[index]);
    assert!(
        drawn.content > drawn.view.height() + 0.5,
        "the touch frame's longest column fits"
    );
    let from = drawn.view.center();
    let to = from - egui::vec2(0.0, drawn.view.height() * 0.4);
    let button = |at, pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    rig.host
        .push_events(vec![egui::Event::PointerMoved(from), button(from, true)]);
    page_look(&mut rig);
    for step in 1..=8 {
        let at = from + (to - from) * (step as f32 / 8.0);
        rig.host.push_event(egui::Event::PointerMoved(at));
        page_look(&mut rig);
    }
    rig.host
        .push_events(vec![button(to, false), egui::Event::PointerGone]);
    let after = page_rest(&mut rig, 300);
    let offset = after.columns[index].unwrap().offset;
    assert!(
        offset > drawn.view.height() * 0.2,
        "{}: a drag of {:.0} scrolled {offset:.0}",
        STARPORT_TITLES[index],
        drawn.view.height() * 0.4
    );
}

/// **The pad reaches and presses the last line needing attention**: on
/// each display, Down from the first pick walks every pick, the column
/// scrolling to show each one whole, and A on the last (the third unread
/// dispatch's line) opens MercNet; the right stick scrolls the columns to
/// their ends, the MercNet headline under the picks with them.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn starport_columns_pad_reaches_the_last_pick() {
    let archive = archive();
    for display in [Display::Desktop(1280, 720), MACBOOK, Display::Touch] {
        let mut rig = starport_rig(&archive, display, &format!("pad-{}", display.name()));
        let View::Bridge(bridge) = rig.shell.view(&archive) else {
            panic!("{}: not on the Starport page", display.name());
        };
        let attention = bridge.attention;
        assert!(attention.len() >= 12, "{} picks", attention.len());
        let last = attention.last().unwrap().line.clone();
        let first = attention.first().unwrap().line.clone();
        let start = rig
            .stop_of(&first, true)
            .unwrap_or_else(|| panic!("{}: no stop on {first}", display.name()));
        rig.put_focus(start);
        let mut reached = vec![first.clone()];
        for _ in 0..attention.len() + 4 {
            if reached.last() == Some(&last) {
                break;
            }
            rig.pad(&[MenuNav::Down]);
            let seen = rig.settled();
            let Some(focused) = seen.focus.clone() else {
                break;
            };
            let Some(line) = attention
                .iter()
                .find(|a| on(&Some(focused.clone()), &a.line))
            else {
                break;
            };
            let page = page_look(&mut rig);
            assert!(
                page.whole(&line.line).is_some(),
                "{}: the pick {} took the focus unseen",
                display.name(),
                line.line
            );
            reached.push(line.line.clone());
        }
        assert_eq!(
            reached.last(),
            Some(&last),
            "{}: the pad's Down walked {reached:?}",
            display.name()
        );
        rig.pad(&[MenuNav::Accept]);
        rig.look();
        assert_eq!(
            rig.shell.screen.tab(),
            Some(attention.last().unwrap().tab),
            "{}: A on {last}",
            display.name()
        );
        // The right stick, held down, scrolls each column to its end.
        rig.shell.select_tab(mercs_shell::Tab::Bridge);
        let seen = page_rest(&mut rig, 200);
        for _ in 0..40 {
            rig.host.add_pad_look(egui::vec2(0.0, -0.25));
            page_look(&mut rig);
        }
        let ended = page_rest(&mut rig, 200);
        for (index, title) in STARPORT_TITLES.iter().enumerate() {
            let drawn = ended.columns[index].unwrap();
            let end = (drawn.content - drawn.view.height()).max(0.0);
            assert!(
                (drawn.offset - end).abs() < 1.0,
                "{}: the right stick took {title} to {:.0} of {end:.0} (from {:.0})",
                display.name(),
                drawn.offset,
                seen.columns[index].unwrap().offset
            );
        }
        let headline = "A mercenary unit is reported missing after a night drop.";
        assert!(
            ended.whole(headline).is_some(),
            "{}: the latest dispatch's headline is not reached",
            display.name()
        );
    }
}

/// **The columns' type is the ramp's dense steps** (chosen 2026-12-21):
/// the headings as every panel's, a row's title and badge as the Mech
/// bay's list draws them, a section label as the store's, a sentence or a
/// name as the store's details (`BODY_SMALL`, was `BODY`), a figure
/// `DATA_DENSE` (was `DATA`) and a detail line `LIST_SUB_DENSE` (was
/// `LIST_SUB`). The ramp names each step it says; the section label and a
/// row's title share their face and size, so are named together.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn starport_columns_use_the_dense_list_steps() {
    let archive = archive();
    let display = Display::Desktop(1920, 1080);
    let mut rig = starport_rig(&archive, display, "steps");
    tall(&mut rig, display);
    let seen = page_rest(&mut rig, 300);
    let title = "BUTTON/SECTION_LABEL/LIST_TITLE 20";
    let expected: [&[&str]; 3] = [
        &[
            "PANEL_TITLE 28",
            "BODY_SMALL 15",
            "LIST_SUB_DENSE 12",
            "DATA_DENSE 14",
            title,
        ],
        &[
            "PANEL_TITLE 28",
            title,
            "LIST_SUB_DENSE 12",
            "STATUS_BADGE 12",
        ],
        &[
            "PANEL_TITLE 28",
            "BODY_SMALL 15",
            "LIST_SUB_DENSE 12",
            title,
        ],
    ];
    for (index, heading) in STARPORT_TITLES.iter().enumerate() {
        let mut used: Vec<String> = steps_in(&seen, index).into_iter().map(|(s, _)| s).collect();
        used.sort();
        let mut wanted: Vec<String> = expected[index].iter().map(|s| (*s).to_owned()).collect();
        wanted.sort();
        assert_eq!(used, wanted, "{heading}'s type steps");
    }
}
