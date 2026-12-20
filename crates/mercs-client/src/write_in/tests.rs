//! The write-in against the page as it is drawn today, on a toolkit context
//! with the shell's theme, whose clock the test steps.

use super::*;

/// A context with the shell's fonts: the client's toolkit carries none of
/// its own, and a bare context lays out letters with nothing to draw.
fn fresh() -> egui::Context {
    let context = egui::Context::default();
    crate::ui::install_theme(&context);
    context
}

/// The orders' own amber, opaque.
const INK: Color32 = Color32::from_rgb(232, 160, 48);

/// Long enough to take most of a second: 75 letters, five times over.
fn text() -> String {
    "Proceed to the nav point and destroy the convoy. Expect light resistance. ".repeat(5)
}

fn visit() -> egui::Id {
    egui::Id::new("test visit")
}

/// What one pass drew: its meshes (position, texture and colour of every
/// vertex), the text's letters' colours in order, and whether LAUNCH was
/// clicked.
struct Drawn {
    vertices: Vec<(egui::Pos2, egui::Pos2, Color32)>,
    letters: Vec<Color32>,
    launched: bool,
    launch: egui::Rect,
}

/// A page: a heading and the long paragraph, written in as page `page`
/// when `page` is set and drawn as today when not, and a LAUNCH button
/// below it.
fn pass(
    context: &egui::Context,
    time: f64,
    events: Vec<egui::Event>,
    page: Option<&'static str>,
) -> Drawn {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(480.0, 360.0),
        )),
        time: Some(time),
        events,
        ..egui::RawInput::default()
    };
    let mut launched = false;
    let mut launch = egui::Rect::NOTHING;
    let output = context.run(input, |context| {
        egui::CentralPanel::default().show(context, |ui| {
            let draw = |ui: &mut egui::Ui| {
                ui.label(egui::RichText::new("ORDERS").color(Color32::WHITE));
                ui.add(egui::Label::new(egui::RichText::new(text()).color(INK)).wrap());
            };
            match page {
                Some(name) => {
                    super::page(ui, false, visit(), visit().with(name), name, draw);
                }
                None => draw(ui),
            }
            let button = ui.button("LAUNCH");
            launched = button.clicked();
            launch = button.rect;
        });
    });
    let mut letters = Vec::new();
    for clipped in &output.shapes {
        if let egui::Shape::Text(shape) = &clipped.shape
            && shape.galley.job.text.starts_with("Proceed")
        {
            for row in &shape.galley.rows {
                let mut vertex = row.visuals.glyph_vertex_range.start;
                for glyph in &row.glyphs {
                    if glyph.uv_rect.is_nothing() {
                        letters.push(Color32::TRANSPARENT);
                        continue;
                    }
                    letters.push(row.visuals.mesh.vertices[vertex].color);
                    vertex += 4;
                }
            }
        }
    }
    let primitives = context.tessellate(output.shapes, output.pixels_per_point);
    let mut vertices = Vec::new();
    for primitive in primitives {
        if let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive {
            vertices.extend(mesh.vertices.iter().map(|v| (v.pos, v.uv, v.color)));
        }
    }
    Drawn {
        vertices,
        letters,
        launched,
        launch,
    }
}

/// Today's page, settled: the same passes with no write-in.
fn today() -> Drawn {
    let context = fresh();
    pass(&context, 0.0, Vec::new(), None);
    pass(&context, 0.0, Vec::new(), None)
}

fn press(at: egui::Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(at),
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        },
    ]
}

fn release(at: egui::Pos2) -> Vec<egui::Event> {
    vec![egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    }]
}

fn brightness(colour: Color32) -> u32 {
    u32::from(colour.r()) + u32::from(colour.g()) + u32::from(colour.b())
}

/// **Finished, the page is today's**: every vertex of every mesh, its
/// position, its texture coordinate and its colour, once the letters have
/// all cooled; and partway it is not (the control).
#[test]
fn the_finished_page_is_todays_page() {
    let today = today();
    let context = fresh();
    pass(&context, 10.0, Vec::new(), Some("orders"));
    let partway = pass(&context, 10.2, Vec::new(), Some("orders"));
    assert_ne!(partway.vertices, today.vertices, "partway is not today's");
    let letters = text().chars().count() + "ORDERS".len();
    let done = 10.0 + seconds_for(letters) + 0.01;
    let finished = pass(&context, done, Vec::new(), Some("orders"));
    assert_eq!(finished.vertices.len(), today.vertices.len());
    assert!(
        finished.vertices == today.vertices,
        "the finished page differs from today's"
    );
    assert!(!writing(&context));
}

/// **Partway, a prefix and the newest brightest**, nothing moved: the
/// letters reached show, the rest are unseen, the oldest have cooled to
/// their own colour and the newest are near white; and every vertex sits
/// where today's does.
#[test]
fn partway_shows_a_prefix_with_the_newest_brightest() {
    let today = today();
    let context = fresh();
    pass(&context, 3.0, Vec::new(), Some("orders"));
    // 0.4 s in: 240 letters reached, the heading's 6 first.
    let drawn = pass(&context, 3.4, Vec::new(), Some("orders"));
    let reached = (0.4 * LETTERS_PER_SECOND) as usize - "ORDERS".len();
    let shown: Vec<usize> = (0..drawn.letters.len())
        .filter(|&i| drawn.letters[i] != Color32::TRANSPARENT)
        .collect();
    assert!(!shown.is_empty());
    assert!(
        shown.iter().all(|&i| i < reached),
        "a letter past the {reached}th shows: {:?}",
        shown.last()
    );
    let spaces = text().chars().take(reached).filter(|c| *c == ' ').count();
    assert_eq!(shown.len(), reached - spaces, "every letter reached shows");
    // The first cooled to its own colour; the newest well above it.
    assert_eq!(drawn.letters[0], INK);
    let newest = *shown.last().unwrap();
    assert!(
        brightness(drawn.letters[newest]) > brightness(INK) + 150,
        "the newest letter {:?} is not lit",
        drawn.letters[newest]
    );
    assert!(brightness(drawn.letters[newest]) > brightness(drawn.letters[shown[shown.len() / 2]]));
    // Nothing moved: the same vertices, in the same places, as today's.
    assert_eq!(drawn.vertices.len(), today.vertices.len());
    for (a, b) in drawn.vertices.iter().zip(&today.vertices) {
        assert_eq!((a.0, a.1), (b.0, b.1), "a vertex moved");
    }
    assert!(writing(&context));
}

/// **A press finishes it and still acts**: a click on LAUNCH partway
/// finishes the text on its press (the page is today's from that pass) and
/// LAUNCH is clicked on its release.
#[test]
fn a_press_finishes_it_and_still_acts() {
    let today = today();
    let context = fresh();
    pass(&context, 1.0, Vec::new(), Some("orders"));
    let partway = pass(&context, 1.05, Vec::new(), Some("orders"));
    assert_ne!(partway.letters, today.letters);
    let at = partway.launch.center();
    assert!(writing(&context));
    let pressed = pass(&context, 1.06, press(at), Some("orders"));
    assert!(!writing(&context), "the press finishes the text");
    assert_eq!(
        pressed.letters, today.letters,
        "finished on the press's pass"
    );
    let released = pass(&context, 1.07, release(at), Some("orders"));
    assert!(released.launched, "the press still launches");
    // A key finishes it too (a pad's buttons arrive as keys).
    let context = fresh();
    pass(&context, 1.0, Vec::new(), Some("orders"));
    assert!(writing(&context));
    let key = egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    };
    pass(&context, 1.01, vec![key], Some("orders"));
    assert!(!writing(&context), "a key finishes the text");
    // A pointer moving over the page does not.
    let context = fresh();
    pass(&context, 1.0, Vec::new(), Some("orders"));
    pass(
        &context,
        1.01,
        vec![egui::Event::PointerMoved(at)],
        Some("orders"),
    );
    assert!(writing(&context), "a hover leaves it writing");
}

/// **The sound's request starts and stops with the letters**: none before
/// the page, held while letters draw, dropped once the last has cooled.
#[test]
fn the_sound_is_wanted_while_letters_draw() {
    let context = fresh();
    assert!(!writing(&context));
    pass(&context, 5.0, Vec::new(), None);
    assert!(!writing(&context), "no page, no sound");
    pass(&context, 5.1, Vec::new(), Some("orders"));
    assert!(writing(&context), "the letters start the sound");
    let letters = text().chars().count() + "ORDERS".len();
    pass(
        &context,
        5.1 + seconds_for(letters) - 0.05,
        Vec::new(),
        Some("orders"),
    );
    assert!(writing(&context), "still cooling");
    pass(
        &context,
        5.1 + seconds_for(letters) + 0.01,
        Vec::new(),
        Some("orders"),
    );
    assert!(!writing(&context), "the last letter cooled stops it");
}

/// **The sound's request follows the page on screen**: the page writing in
/// while the last pass drew it; nothing once a pass draws no such page (the
/// screen left or another opened mid-write), once a press finishes it, once
/// it is written, or when the page is held still.
#[test]
fn the_sound_follows_the_page_on_screen() {
    let context = fresh();
    assert_eq!(sounding(&context), None);
    pass(&context, 4.0, Vec::new(), Some("orders"));
    assert_eq!(
        sounding(&context),
        Some(visit().with("orders")),
        "the letters drawing ask for it"
    );
    pass(&context, 4.05, Vec::new(), Some("journal"));
    assert_eq!(sounding(&context), Some(visit().with("journal")));
    // Left mid-write: the next pass draws another screen.
    pass(&context, 4.1, Vec::new(), None);
    assert!(writing(&context), "the record still holds the page");
    assert_eq!(sounding(&context), None, "but nothing is asked for");
    // A new visit asks again; a press ends it.
    pass(&context, 4.2, Vec::new(), Some("orders"));
    assert!(sounding(&context).is_some());
    let key = egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    };
    pass(&context, 4.21, vec![key], Some("orders"));
    assert_eq!(sounding(&context), None, "a press ends it");
    // Written to the end.
    let context = fresh();
    pass(&context, 1.0, Vec::new(), Some("orders"));
    let letters = text().chars().count() + "ORDERS".len();
    pass(
        &context,
        1.0 + seconds_for(letters) + 0.01,
        Vec::new(),
        Some("orders"),
    );
    assert_eq!(sounding(&context), None, "the written text ends it");
    // Held still: never asked for.
    let context = fresh();
    for time in [0.0, 0.01] {
        let _ = context.run(
            egui::RawInput {
                time: Some(time),
                ..egui::RawInput::default()
            },
            |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    super::page(ui, true, visit(), visit().with("orders"), "orders", |ui| {
                        ui.label(text());
                    });
                });
            },
        );
        assert_eq!(sounding(&context), None, "a still page is silent");
    }
}

/// **Once a visit**: the other tab writes in on its first showing, the
/// first is finished on coming back, and a new visit writes it again.
#[test]
fn a_page_writes_in_once_a_visit() {
    let today = today();
    let context = fresh();
    pass(&context, 1.0, Vec::new(), Some("orders"));
    pass(&context, 1.1, Vec::new(), Some("journal"));
    assert!(writing(&context), "the journal's first showing writes in");
    let back = pass(&context, 1.2, Vec::new(), Some("orders"));
    assert!(
        !writing(&context),
        "the orders, shown already, are finished"
    );
    assert!(back.vertices == today.vertices);
    // A pass with no page ends the visit; the next writes in again.
    pass(&context, 1.3, Vec::new(), None);
    pass(&context, 1.4, Vec::new(), Some("orders"));
    assert!(writing(&context), "a new visit writes in again");
}

/// **Held still**: a screen's picture draws today's
/// page from the first pass, and a review still's share holds a moment
/// (all of it is today's page, half is not).
#[test]
fn a_still_page_is_todays_and_a_held_share_is_a_moment() {
    let today = today();
    let context = fresh();
    let input = |time| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(480.0, 360.0),
        )),
        time: Some(time),
        ..egui::RawInput::default()
    };
    let mut drawn = Vec::new();
    for time in [0.0, 0.01] {
        let output = context.run(input(time), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                super::page(ui, true, visit(), visit().with("orders"), "orders", |ui| {
                    ui.label(egui::RichText::new("ORDERS").color(Color32::WHITE));
                    ui.add(egui::Label::new(egui::RichText::new(text()).color(INK)).wrap());
                });
                let _ = ui.button("LAUNCH");
            });
        });
        let primitives = context.tessellate(output.shapes, output.pixels_per_point);
        drawn = primitives
            .into_iter()
            .filter_map(|p| match p.primitive {
                egui::epaint::Primitive::Mesh(mesh) => Some(mesh.vertices),
                _ => None,
            })
            .flatten()
            .map(|v| (v.pos, v.uv, v.color))
            .collect();
    }
    assert!(drawn == today.vertices, "a still page is today's");
    assert!(!writing(&context));
    for (share, same) in [(1.0_f32, true), (0.5, false)] {
        let context = fresh();
        context.data_mut(|d| d.insert_temp(egui::Id::new(HELD), share));
        pass(&context, 0.0, Vec::new(), Some("orders"));
        let held = pass(&context, 0.0, Vec::new(), Some("orders"));
        assert_eq!(held.vertices == today.vertices, same, "held at {share}");
        assert!(!writing(&context), "a held still records nothing");
    }
}

/// A context with the shell's fonts and *Less flashing* on.
fn calm() -> egui::Context {
    let context = fresh();
    context.data_mut(|d| d.insert_temp(egui::Id::new(LESS_FLASHING), true));
    context
}

/// The letters of the paragraph a pass shows.
fn shown(drawn: &Drawn) -> usize {
    drawn
        .letters
        .iter()
        .filter(|c| **c != Color32::TRANSPARENT)
        .count()
}

/// Every vertex where today's is, in today's colour or unseen.
fn no_brighter_than_today(drawn: &Drawn, today: &Drawn, at: f64) {
    assert_eq!(drawn.vertices.len(), today.vertices.len(), "at {at:.2} s");
    for (a, b) in drawn.vertices.iter().zip(&today.vertices) {
        assert_eq!((a.0, a.1), (b.0, b.1), "a vertex moved at {at:.2} s");
        assert!(
            a.2 == b.2 || a.2 == Color32::TRANSPARENT,
            "at {at:.2} s a vertex is {:?} where the finished page's is {:?}",
            a.2,
            b.2
        );
    }
}

/// **Less flashing takes away only the glow** (the owner, 20 December
/// 2026): the text still writes in, at the same speed and with its sound
/// asked for as long, but a letter is its own colour the moment it is
/// reached, and nothing on the page is ever brighter than the finished
/// page. The same moments with the glow are the control.
#[test]
fn less_flashing_writes_in_without_the_glow() {
    let today = today();
    let letters = text().chars().count() + "ORDERS".len();
    let quiet = calm();
    let lit = fresh();
    pass(&quiet, 10.0, Vec::new(), Some("orders"));
    pass(&lit, 10.0, Vec::new(), Some("orders"));
    assert!(writing(&quiet), "the text writes in under less flashing");
    assert_eq!(
        sounding(&quiet),
        Some(visit().with("orders")),
        "and asks for its sound"
    );
    let end = 10.0 + seconds_for(letters);
    let (mut brightest, mut hottest) = (Color32::TRANSPARENT, Color32::TRANSPARENT);
    let mut moments = 0;
    let mut at = 10.02;
    while at < end - 0.005 {
        let calm_page = pass(&quiet, at, Vec::new(), Some("orders"));
        let lit_page = pass(&lit, at, Vec::new(), Some("orders"));
        assert!(writing(&quiet), "still writing at {at:.2} s");
        assert_eq!(
            sounding(&quiet).is_some(),
            sounding(&lit).is_some(),
            "the sound as long at {at:.2} s"
        );
        assert_eq!(
            shown(&calm_page),
            shown(&lit_page),
            "the same speed at {at:.2} s"
        );
        for colour in &calm_page.letters {
            assert!(
                *colour == Color32::TRANSPARENT || *colour == INK,
                "a letter reached is {colour:?} at {at:.2} s, not its own {INK:?}"
            );
        }
        no_brighter_than_today(&calm_page, &today, at);
        for (page, top) in [(&calm_page, &mut brightest), (&lit_page, &mut hottest)] {
            for colour in &page.letters {
                if brightness(*colour) > brightness(*top) {
                    *top = *colour;
                }
            }
        }
        moments += 1;
        at += 0.02;
    }
    println!(
        "less flashing: over {moments} moments the brightest letter is {brightest:?}; with the glow {hottest:?}"
    );
    assert!(moments > 20);
    assert_eq!(brightest, INK, "no letter brighter than its own colour");
    assert!(
        brightness(hottest) > brightness(INK) + 150,
        "the control glows"
    );
    let finished = pass(&quiet, end + 0.01, Vec::new(), Some("orders"));
    assert!(!writing(&quiet), "written at the same moment");
    assert_eq!(sounding(&quiet), None, "and the sound stopped");
    assert!(
        finished.vertices == today.vertices,
        "finished, today's page"
    );
    // A review still held halfway: a prefix in its own colours.
    let context = calm();
    context.data_mut(|d| d.insert_temp(egui::Id::new(HELD), 0.5_f32));
    pass(&context, 0.0, Vec::new(), Some("orders"));
    let held = pass(&context, 0.0, Vec::new(), Some("orders"));
    assert!(held.vertices != today.vertices, "half written");
    no_brighter_than_today(&held, &today, 0.5);
}

/// **Less flashing keeps the rest**: a press finishes the text (and the
/// sound) and still acts, the other tab writes in on its first showing,
/// a page shown already comes back finished, and a new visit writes again.
#[test]
fn less_flashing_keeps_the_press_and_the_once_a_visit_rule() {
    let today = today();
    let context = calm();
    pass(&context, 1.0, Vec::new(), Some("orders"));
    let partway = pass(&context, 1.05, Vec::new(), Some("orders"));
    assert!(writing(&context), "writing under less flashing");
    assert_ne!(partway.letters, today.letters, "partway");
    let at = partway.launch.center();
    let pressed = pass(&context, 1.06, press(at), Some("orders"));
    assert!(!writing(&context), "the press finishes the text");
    assert_eq!(sounding(&context), None, "and stops the sound");
    // The letters, not the meshes: LAUNCH is drawn pressed.
    assert_eq!(pressed.letters, today.letters, "today's text on the press");
    let released = pass(&context, 1.07, release(at), Some("orders"));
    assert!(released.launched, "the press still launches");
    pass(&context, 1.1, Vec::new(), Some("journal"));
    assert!(writing(&context), "the journal's first showing writes in");
    let back = pass(&context, 1.2, Vec::new(), Some("orders"));
    assert!(
        !writing(&context),
        "the orders, shown already, are finished"
    );
    assert_eq!(back.letters, today.letters);
    pass(&context, 1.3, Vec::new(), None);
    pass(&context, 1.4, Vec::new(), Some("orders"));
    assert!(writing(&context), "a new visit writes in again");
}

/// **By the clock, not by passes**: twenty passes at one instant reveal no
/// more than one; [`CLOCK`] stands in for the input's time.
#[test]
fn the_clock_not_the_passes_moves_it() {
    let context = fresh();
    pass(&context, 2.0, Vec::new(), Some("orders"));
    let mut drawn = pass(&context, 2.1, Vec::new(), Some("orders"));
    let once = drawn
        .letters
        .iter()
        .filter(|c| **c != Color32::TRANSPARENT)
        .count();
    for _ in 0..20 {
        drawn = pass(&context, 2.1, Vec::new(), Some("orders"));
    }
    let after = drawn
        .letters
        .iter()
        .filter(|c| **c != Color32::TRANSPARENT)
        .count();
    assert_eq!(once, after);
    // The test's clock: held at the start, nothing shows yet.
    let context = fresh();
    context.data_mut(|d| d.insert_temp(egui::Id::new(CLOCK), 7.0_f64));
    pass(&context, 0.0, Vec::new(), Some("orders"));
    let drawn = pass(&context, 100.0, Vec::new(), Some("orders"));
    assert!(drawn.letters.iter().all(|c| *c == Color32::TRANSPARENT));
    assert!(writing(&context));
}
