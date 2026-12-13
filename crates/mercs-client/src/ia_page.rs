// **Instant Action's setup page** (ADR 0274; lane wr12-iapage), beside the
// title in its wide pane, what INSTANT ACTION opens by default in both
// presets (`MERCS_INSTANT_ACTION=bet1scn1` the button's old flight): your lance, the
// enemy lance, the mission, the difficulty, the planet and the seed, and
// LAUNCH. The record and its presses are the shell's
// (`mercs_shell::instant_action`); this draws them in the menu pages' own
// controls. A first cut for the owner to fly and mark up: no board yet.
//
// Each point row draws its glass with no sense of its own and puts its
// buttons on it, so the row covers none of them (the personnel screen's
// HIRE fault); its name area senses the pointer alone, to show the point in
// the preview, and is no stop for the pad.

use super::menu_pages::{Kind, action, claim_focus, lit, note, paint_glass, section, segments};
use super::title_screen::{Part, ink, mix, tracked};
use super::*;
use mercs_shell::instant_action::{
    DIFFICULTIES, MISSIONS, Point, SEED_NOTE, SetupPage, difficulty_note,
};

/// A point row's height, and its arrow cells' width.
const ROW: f32 = 46.0;
const ARROW: f32 = 40.0;
/// The preview's column.
const PREVIEW_WIDTH: f32 = 400.0;
const GUTTER: f32 = 28.0;
/// The six rows' captions: the original's labels, yours first.
const CAPTIONS: [&str; 6] = [
    "YOU", "FRIEND 1", "FRIEND 2", "ENEMY 1", "ENEMY 2", "ENEMY 3",
];

/// A new seed for ROLL and a first visit: the clock's, in six digits (the
/// seed is mixed before use, so a small one flies as well as any).
pub(crate) fn clock_seed() -> u32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (now.subsec_nanos() ^ (now.as_secs() as u32).wrapping_mul(2_654_435_761)) % 1_000_000
}

/// A configuration's chassis by its own name (`Timber Wolf`).
fn chassis_name(configuration: &str) -> Option<String> {
    if let Some(variant) = mercs_addons::active()
        .ok()
        .and_then(|a| a.variant(configuration))
    {
        return Some(format!("Custom {}", variant.title()));
    }
    crate::designations::chassis_name(configuration).map(str::to_owned)
}

pub(super) fn apply_scenario(page: &mut SetupPage, scenario: &mercs_addons::Scenario) {
    page.roll(scenario.seed);
    page.set_mission(scenario.mission);
    page.set_difficulty(scenario.difficulty);
    for (i, point) in page.enemy.iter_mut().enumerate() {
        *point = if i < usize::from(scenario.enemy_count) {
            Point::Random
        } else {
            Point::Empty
        };
    }
}

#[cfg(test)]
fn empty_setup() -> SetupPage {
    SetupPage {
        open: true,
        roster: Vec::new(),
        planets: Vec::new(),
        player: [Point::Empty; 3],
        enemy: [Point::Random; 3],
        mission: 0,
        difficulty: 1,
        planet: None,
        seed: 0,
        seed_text: String::new(),
        selected: 0,
        refusal: None,
        built: None,
    }
}

#[cfg(test)]
#[test]
fn touch_instant_action_variant_arrows_fit_and_step() {
    use crate::ui::touch::kit;
    use winit::event::{DeviceId, Touch, TouchPhase, WindowEvent};
    for (size, density) in kit::DISPLAYS {
        let mut host = kit::test_host(theme::frame::HEIGHT, density);
        let mut page = empty_setup();
        page.roster
            .push(mercs_shell::instant_action::ChassisChoice {
                key: "abc".into(),
                name: "Fixture".into(),
                tonnage: 50,
                variants: vec!["abc00std".into(), "abc01std".into()],
            });
        page.player[0] = Point::Mech {
            chassis: 0,
            variant: 0,
        };
        let run = |host: &mut ui::UiHost, page: &mut SetupPage| {
            let mut id = egui::Id::NULL;
            host.run(size, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(620.);
                    id = ui.id().with(("ia-point", 0_usize)).with("variant-next");
                    point_row(ui, page, 0);
                });
            });
            host.context().read_response(id).unwrap().rect
        };
        run(&mut host, &mut page);
        let rect = run(&mut host, &mut page);
        assert_eq!(rect.size(), egui::vec2(48., 48.));
        assert!(
            kit::Frame::of(host.context())
                .nopress()
                .contains(rect.center())
        );
        let at = rect.center().to_vec2() * host.scale();
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            host.window_event(&WindowEvent::Touch(Touch {
                device_id: DeviceId::dummy(),
                phase,
                location: winit::dpi::PhysicalPosition::new(f64::from(at.x), f64::from(at.y)),
                id: 8,
                force: None,
            }));
            run(&mut host, &mut page);
        }
        assert_eq!(
            page.player[0],
            Point::Mech {
                chassis: 0,
                variant: 1
            }
        );
    }
}

#[cfg(test)]
#[test]
fn addons_ridge_populates_the_editable_instant_action_setup() {
    use mercs_campaign::instant_action::EnemyPick;
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/addons/samples/ridge");
    let addons =
        mercs_addons::Resolved::resolve(vec![mercs_addons::Package::open(&folder).unwrap()])
            .unwrap();
    let mut page = empty_setup();
    apply_scenario(&mut page, addons.scenario().unwrap());
    let setup = page.setup();
    assert_eq!(
        (setup.seed, setup.mission, setup.difficulty),
        (271828, 3, 2)
    );
    assert_eq!(
        setup.enemy,
        [EnemyPick::Random, EnemyPick::Empty, EnemyPick::Empty]
    );
    page.roll(444);
    assert_eq!(page.setup().seed, 444);
}

/// One part of the page.
pub(super) fn page(
    ui: &mut Ui,
    shell: &mut Shell,
    archive: &Archive,
    part: Part,
    effect: &mut Option<Effect>,
) {
    match part {
        Part::Body => {
            let Some(page) = shell.instant_action.as_mut() else {
                return;
            };
            if ui::touch::kit::fitted(ui.ctx()) {
                touch_body(ui, page, archive);
            } else {
                body(ui, page, archive);
            }
        }
        Part::Footer => {
            if let Some(page) = &shell.instant_action {
                ui.add_space(16.0);
                let (text, tone) = match (&page.refusal, &page.built) {
                    (Some(refusal), _) => (refusal.clone(), palette::AMBER_BRIGHT),
                    (None, Some(built)) => (
                        format!(
                            "Last launched: seed {}, {}, {}",
                            built.seed, built.year, built.briefing
                        ),
                        palette::TEXT_MUTED,
                    ),
                    (None, None) => {
                        let mut notes = Vec::new();
                        if let Ok(addons) = mercs_addons::active() {
                            if let Some(scenario) = addons.scenario() {
                                notes.push(format!("Setup based on {}", scenario.title));
                            }
                            if let Some(scale) = addons.durability_scale() {
                                notes.push(format!("Custom durability x{scale} (Enhanced only)"));
                            }
                        }
                        (notes.join(" / "), palette::TEXT_MUTED)
                    }
                };
                if ui::touch::kit::fitted(ui.ctx()) {
                    if !text.is_empty() {
                        ui.add_sized(
                            [ui.available_width() - 210., 48.],
                            egui::Label::new(RichText::new(text).color(colour(tone))).truncate(),
                        );
                    }
                } else if !text.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(text)
                                .font(ui::font_id(&type_ramp::BODY))
                                .color(colour(tone)),
                        )
                        .truncate(),
                    );
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action(ui, "LAUNCH", Kind::Primary) {
                    let produced = shell.launch_instant_action(archive);
                    if !matches!(produced, Effect::None) {
                        *effect = Some(produced);
                    }
                }
            });
        }
    }
}

fn preview(ui: &mut Ui, page: &SetupPage, archive: &Archive, size: egui::Vec2) {
    let point = page.point(page.selected);
    section(
        ui,
        &format!(
            "{}: {}",
            CAPTIONS[page.selected],
            page.label(point, chassis_name)
        ),
    );
    match (page.configuration(point), point) {
        (Some(configuration), Point::Mech { chassis, .. }) => {
            let choice = &page.roster[chassis];
            let row = mercs_shell::shell::HangarRow {
                list: mercs_shell::shell::BayList::ForSale,
                index: 0,
                mech: mercs_shell::shell::MechLine {
                    identity: None,
                    designation: configuration.to_owned(),
                    display_name: chassis_name(configuration)
                        .unwrap_or_else(|| choice.name.clone()),
                    chassis_key: choice.key.clone(),
                    tonnage: choice.tonnage,
                    era_year: 0,
                    value: 0,
                    repair_cost: 0,
                    damaged: false,
                    pilot: None,
                    sections: Vec::new(),
                },
                loadout: Default::default(),
                price: 0,
                affordable: true,
            };
            super::bay_detail::preview(ui, archive, Some(&row), size);
        }
        (_, Point::Random) => note(
            ui,
            "Random enemy from the first group. This slot may be empty.",
        ),
        _ => note(ui, "No Mech at this point."),
    }
}

// The title already supplies the scrolling body and a pinned action row.
// Keep the selected point beside its preview and stack mission settings below.
fn touch_body(ui: &mut Ui, page: &mut SetupPage, archive: &Archive) {
    if let Some(why) = &page.refusal {
        ui.colored_label(colour(palette::AMBER_BRIGHT), why);
    }
    let width = ui.available_width();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(width - 240., 0.),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(width - 240.);
                for i in 0..6 {
                    point_row(ui, page, i);
                }
            },
        );
        ui.allocate_ui_with_layout(egui::vec2(220., 0.), Layout::top_down(Align::Min), |ui| {
            ui.set_width(220.);
            preview(ui, page, archive, egui::vec2(220., 210.));
        });
    });
    section(ui, "Mission");
    if let Some(mission) = segments(ui, &MISSIONS, page.mission) {
        page.set_mission(mission);
    }
    section(ui, "Difficulty");
    if let Some(level) = segments(ui, &DIFFICULTIES, page.difficulty) {
        page.set_difficulty(level);
    }
    note(ui, difficulty_note());
    section(ui, "Planet");
    if let Some(step) = cycler(ui, "planet", &page.planet_label()) {
        page.cycle_planet(step);
    }
    if page.planets.is_empty() {
        note(
            ui,
            "No planet list. A planet will be chosen at random.",
        );
    }
    section(ui, "Seed");
    seed_row(ui, page);
    note(ui, SEED_NOTE);
}

fn body(ui: &mut Ui, page: &mut SetupPage, archive: &Archive) {
    let width = ui.available_width();
    let left = (width - PREVIEW_WIDTH - GUTTER).max(400.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(left, 0.0), Layout::top_down(Align::Min), |ui| {
            let half = (left - GUTTER) * 0.5;
            ui.horizontal_top(|ui| {
                for (heading, points) in [("Your lance", 0..3), ("Enemy lance", 3..6)] {
                    ui.allocate_ui_with_layout(
                        egui::vec2(half, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(half);
                            section(ui, heading);
                            for index in points {
                                point_row(ui, page, index);
                            }
                        },
                    );
                    ui.add_space(GUTTER);
                }
            });
            ui.add_space(22.0);
            let wide = (left - GUTTER) * 0.58;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(wide, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(wide);
                        section(ui, "Mission");
                        if let Some(mission) = segments(ui, &MISSIONS, page.mission) {
                            page.set_mission(mission);
                        }
                        ui.add_space(14.0);
                        section(ui, "Difficulty");
                        if let Some(level) = segments(ui, &DIFFICULTIES, page.difficulty) {
                            page.set_difficulty(level);
                        }
                        ui.add_space(4.0);
                        note(ui, difficulty_note());
                    },
                );
                ui.add_space(GUTTER);
                let rest = (left - GUTTER - wide - GUTTER).max(260.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(rest, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(rest);
                        section(ui, "Planet");
                        let label = page.planet_label();
                        if let Some(step) = cycler(ui, "planet", &label) {
                            page.cycle_planet(step);
                        }
                        if page.planets.is_empty() {
                            note(ui, "No planet list. A planet will be chosen at random.");
                        }
                        ui.add_space(14.0);
                        section(ui, "Seed");
                        seed_row(ui, page);
                        ui.add_space(4.0);
                        note(ui, SEED_NOTE);
                    },
                );
            });
        });
        ui.add_space(GUTTER);
        ui.allocate_ui_with_layout(
            egui::vec2(PREVIEW_WIDTH, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(PREVIEW_WIDTH);
                preview(ui, page, archive, egui::vec2(PREVIEW_WIDTH, 470.0));
            },
        );
    });
}

/// **One point**: its caption, the chassis between its arrows, the variant
/// between its own.
fn point_row(ui: &mut Ui, page: &mut SetupPage, index: usize) {
    let touch = ui::touch::kit::fitted(ui.ctx());
    let (row, arrow_size) = if touch { (52., 48.) } else { (ROW, ARROW) };
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, row), egui::Sense::hover());
    let point = page.point(index);
    let selected = page.selected == index;
    paint_glass(
        ui.painter(),
        rect,
        if selected { 0.7 } else { 0.0 },
        if selected {
            palette::AMBER
        } else {
            palette::AMBER_DIM
        },
    );
    let caption = tracked(ui.painter(), CAPTIONS[index], 12.0, 0.16, false);
    ui.painter().galley(
        egui::pos2(rect.left() + 18.0, rect.center().y - caption.size().y * 0.5),
        caption,
        colour(palette::AMBER_DIM),
    );
    // The variant's arrows at the right, the chassis's before them.
    let cy = rect.center().y;
    let height = if touch { 48.0 } else { ROW - 12.0 };
    // Eight configuration characters plus padding. Keep the touch targets intact.
    let variant_width = if touch { 118.0 } else { 104.0 };
    let right = rect.right() - 8.0;
    let variant_next = egui::Rect::from_min_size(
        egui::pos2(right - arrow_size, cy - height * 0.5),
        egui::vec2(arrow_size, height),
    );
    let variant_text = egui::Rect::from_min_max(
        egui::pos2(variant_next.left() - variant_width, variant_next.top()),
        egui::pos2(variant_next.left(), variant_next.bottom()),
    );
    let variant_prev = variant_text.translate(egui::vec2(-arrow_size, 0.0));
    let variant_prev = egui::Rect::from_min_size(variant_prev.min, egui::vec2(arrow_size, height));
    let chassis_prev = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 104.0, cy - height * 0.5),
        egui::vec2(arrow_size, height),
    );
    let chassis_next = egui::Rect::from_min_size(
        egui::pos2(variant_prev.left() - 10.0 - arrow_size, cy - height * 0.5),
        egui::vec2(arrow_size, height),
    );
    let name = egui::Rect::from_min_max(
        egui::pos2(chassis_prev.right(), chassis_prev.top()),
        egui::pos2(chassis_next.left(), chassis_next.bottom()),
    );
    let id = ui.id().with(("ia-point", index));
    if arrow(ui, chassis_prev, id.with("chassis-prev"), "<") {
        page.cycle_chassis(index, -1);
    }
    // The name shows this point in the preview: the pointer's alone.
    let shown = ui.interact(name, id.with("name"), ui::POINTER_ONLY);
    if shown.clicked() {
        page.select(index);
    }
    let label = page.label(page.point(index), chassis_name);
    let galley = chassis_label(ui.painter(), &label, (name.width() - 8.0).max(1.0));
    let ink_of = match point {
        Point::Mech { .. } => mix(palette::TEXT, palette::TEXT_TITLE, lit(ui, &shown), 1.0),
        _ => colour(palette::TEXT_MUTED),
    };
    ui.painter().with_clip_rect(name).galley(
        egui::pos2(
            name.center().x - galley.size().x * 0.5,
            cy - galley.size().y * 0.5,
        ),
        galley,
        ink_of,
    );
    if arrow(ui, chassis_next, id.with("chassis-next"), ">") {
        page.cycle_chassis(index, 1);
    }
    if let Some(configuration) = page.configuration(page.point(index)).map(str::to_uppercase) {
        if arrow(ui, variant_prev, id.with("variant-prev"), "<") {
            page.cycle_variant(index, -1);
        }
        let galley = tracked(ui.painter(), &configuration, 14.0, 0.08, false);
        ui.painter().galley(
            variant_text.center() - galley.size() * 0.5,
            galley,
            colour(palette::TEXT),
        );
        if arrow(ui, variant_next, id.with("variant-next"), ">") {
            page.cycle_variant(index, 1);
        }
    }
    ui.add_space(4.0);
}

/// The preview keeps the full designation and weight. In a compact row
/// give the name priority, then elide unusually long custom names.
fn chassis_label(painter: &egui::Painter, label: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let full = tracked(painter, label, 16.0, 0.06, true);
    if full.size().x <= width {
        return full;
    }
    let name = label.rsplit_once(" (").map_or(label, |(name, _)| name);
    let mut job = egui::text::LayoutJob::single_section(
        name.to_owned(),
        egui::TextFormat {
            font_id: egui::FontId::new(16.0, egui::FontFamily::Name("condensed-700".into())),
            color: egui::Color32::PLACEHOLDER,
            ..Default::default()
        },
    );
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    painter.layout_job(job)
}

/// An arrow cell on a row; answers whether it was pressed.
fn arrow(ui: &mut Ui, rect: egui::Rect, id: egui::Id, text: &str) -> bool {
    let response = ui
        .interact(rect, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let response = ui::follow_focus(response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    claim_focus(ui, &response);
    let lit = lit(ui, &response);
    let painter = ui.painter();
    paint_glass(painter, rect, lit, palette::AMBER_DIM);
    if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, 0.0, ink(palette::AMBER, 0.35));
    }
    let galley = tracked(painter, text, 18.0, 0.0, true);
    painter.galley(
        rect.center() - galley.size() * 0.5,
        galley,
        mix(palette::TEXT, palette::AMBER_BRIGHT, lit, 1.0),
    );
    response.clicked()
}

/// A value between two arrows across the column; answers the step pressed.
fn cycler(ui: &mut Ui, key: &str, value: &str) -> Option<i32> {
    let touch = ui::touch::kit::fitted(ui.ctx());
    let (row, arrow_size) = if touch { (52., 48.) } else { (ROW, ARROW) };
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, row), egui::Sense::hover());
    paint_glass(ui.painter(), rect, 0.0, palette::AMBER_DIM);
    let height = if touch { 48.0 } else { ROW - 12.0 };
    let cy = rect.center().y;
    let prev = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, cy - height * 0.5),
        egui::vec2(arrow_size, height),
    );
    let next = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 8.0 - arrow_size, cy - height * 0.5),
        egui::vec2(arrow_size, height),
    );
    let id = ui.id().with(("ia-cycle", key));
    let mut step = None;
    if arrow(ui, prev, id.with("prev"), "<") {
        step = Some(-1);
    }
    let galley = tracked(ui.painter(), value, 16.0, 0.08, true);
    ui.painter().galley(
        rect.center() - galley.size() * 0.5,
        galley,
        colour(palette::TEXT_TITLE),
    );
    if arrow(ui, next, id.with("next"), ">") {
        step = Some(1);
    }
    ui.add_space(4.0);
    step
}

/// The seed's field, ROLL and COPY.
fn seed_row(ui: &mut Ui, page: &mut SetupPage) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, ROW), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(96));
        let inner = rect.shrink2(egui::vec2(16.0, 0.0));
        let mut text = page.seed_text.clone();
        let response = ui.put(
            inner,
            egui::TextEdit::singleline(&mut text)
                .frame(false)
                .font(egui::FontId::new(
                    22.0,
                    egui::FontFamily::Name("condensed-700".into()),
                ))
                .text_color(colour(palette::TEXT_TITLE))
                .desired_width(inner.width())
                .char_limit(10)
                .vertical_align(Align::Center),
        );
        let response = ui::follow_focus(response);
        claim_focus(ui, &response);
        crate::osk::offer(ui.ctx(), &response, "Seed", &text, false);
        if text != page.seed_text {
            page.type_seed(&text);
        }
        let lit = lit(ui, &response);
        let painter = ui.painter();
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, ink(palette::STROKE_CONTROL, 1.0)),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(2.0 + 4.0 * lit, rect.height())),
            0.0,
            mix(palette::AMBER_DIM, palette::AMBER_BRIGHT, lit, 1.0),
        );
        if action(ui, "ROLL", Kind::Secondary) {
            page.roll(clock_seed());
        }
        if action(ui, "COPY", Kind::Secondary) {
            let _ = crate::clipboard::set_text(&page.seed.to_string());
        }
    });
}
