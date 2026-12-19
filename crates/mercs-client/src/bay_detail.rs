use super::*;
mod condition {
    include!("bay_condition.rs");
}
use mercs_shell::shell::{LabCategory, LoadoutLine};

const ROTATION_SPEED: f64 = 0.224;

#[derive(Clone, Copy)]
struct PreviewClock {
    turn: f64,
    last_time: f64,
    paused: bool,
    hold_until: f64,
}

impl PreviewClock {
    fn new(now: f64) -> Self {
        Self {
            turn: std::f64::consts::PI + 0.2,
            last_time: now,
            paused: false,
            hold_until: now,
        }
    }

    fn advance(&mut self, now: f64) {
        if !self.paused {
            self.turn = (self.turn
                + (now - self.last_time.max(self.hold_until)).max(0.0) * ROTATION_SPEED)
                .rem_euclid(std::f64::consts::TAU);
        }
        self.last_time = now;
    }
}

fn stat(ui: &mut Ui, name: &str, value: &str) {
    ui.horizontal(|ui| {
        muted(ui, name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            data(ui, value);
        });
    });
}

fn condition_bar(ui: &mut Ui, name: &str, current: i32, maximum: i32) {
    stat(ui, name, &format!("{current} / {maximum}"));
    let fraction = if maximum > 0 {
        current as f32 / maximum as f32
    } else {
        0.0
    };
    let tint = if fraction >= 1.0 {
        palette::MONEY_POS
    } else if fraction <= 0.25 {
        palette::DANGER
    } else {
        palette::AMBER
    };
    ui.add(
        egui::ProgressBar::new(fraction.clamp(0.0, 1.0))
            .desired_height(8.0)
            .fill(colour(tint)),
    );
}

pub(super) fn stats(ui: &mut Ui, entry: &HangarRow) {
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.spacing_mut().interact_size.y = 24.0;
    ui.horizontal(|ui| {
        label(
            ui,
            &type_ramp::READOUT,
            palette::AMBER,
            &format!("{} T", entry.mech.tonnage),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            label(
                ui,
                &type_ramp::BODY_SMALL,
                if entry.mech.damaged {
                    palette::MONEY_NEG
                } else {
                    palette::MONEY_POS
                },
                if entry.mech.damaged {
                    "REPAIR NEEDED"
                } else {
                    "INTACT"
                },
            );
        });
    });
    ui.add_space(8.0);
    ui.columns(2, |columns| {
        stat(
            &mut columns[0],
            "TECH YEAR",
            &entry.mech.era_year.to_string(),
        );
        stat(&mut columns[1], "VALUATION", &money(entry.mech.value));
    });
    if entry.list == BayList::Owned {
        ui.columns(2, |columns| {
            stat(
                &mut columns[0],
                "PILOT",
                entry.mech.pilot.as_deref().unwrap_or("Unassigned"),
            );
            if entry.mech.damaged {
                stat(&mut columns[1], "REPAIRS", &money(entry.mech.repair_cost));
            }
        });
    }
    ui.add_space(12.0);
    section_label(ui, "Condition");
    condition_overview(ui, &entry.mech.sections);
    ui.add_space(8.0);
    section_label(ui, "Configuration");
    let loadout = &entry.loadout;
    ui.columns(2, |columns| {
        stat(
            &mut columns[0],
            "HEAT SINKS",
            &format!(
                "{} {}",
                loadout.heat_sinks,
                if loadout.double_heat_sinks {
                    "double"
                } else {
                    "single"
                }
            ),
        );
        stat(&mut columns[1], "JUMP JETS", &loadout.jump_jets.to_string());
    });
    ui.columns(2, |columns| {
        stat(
            &mut columns[0],
            "ENGINE",
            &format!(
                "{} {}",
                loadout.engine_rating,
                if loadout.alternate_engine {
                    "XL"
                } else {
                    "standard"
                }
            ),
        );
        // Nominal chassis specifications: one movement point is 3 m/s.
        // See docs/behavior/mech-movement.md for the original HUD conversion
        // discrepancy; these are not predictions of the live speedometer.
        let walking_kmh = walking_kmh(loadout);
        for (title, speed) in [("WALKING", walking_kmh), ("RUNNING", walking_kmh * 1.5)] {
            const NOTE: &str = SPEED_NOTE;
            let response = columns[1].scope(|ui| {
                stat(ui, title, &format!("{speed:.1} km/h"));
            }).response;
            ui::explain_on_focus(&mut columns[1], &response, NOTE);
            response.on_hover_text(NOTE);
        }
    });
    ui.add_space(8.0);
    ui.columns(2, |columns| {
        section_label(
            &mut columns[0],
            &format!(
                "Weapons / {}",
                loadout.weapons.iter().map(|w| w.count).sum::<usize>()
            ),
        );
        equipment_rows(&mut columns[0], &loadout.weapons, true, " (destroyed)");
        section_label(
            &mut columns[1],
            &format!(
                "Ammo / {} bins",
                loadout.ammunition.iter().map(|w| w.count).sum::<usize>()
            ),
        );
        equipment_rows(&mut columns[1], &loadout.ammunition, true, " (empty/lost)");
    });
    section_label(ui, "Equipment");
    equipment_rows(ui, &loadout.equipment, false, "");
}

/// **The condition wireframe with the armour and structure bars beside it**,
/// and the legend: the Hangar's *Condition*, which the repair bay shows too.
pub(super) fn condition_overview(ui: &mut Ui, sections: &[mercs_shell::shell::SectionLine]) {
    let bar_width = (ui.available_width() - 168.0 - ui.spacing().item_spacing.x).max(100.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(168.0, 160.0),
            Layout::top_down(Align::Center),
            |ui| {
                condition::draw(ui, sections);
            },
        );
        ui.allocate_ui_with_layout(
            egui::vec2(bar_width, 160.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(bar_width);
                ui.set_max_width(bar_width);
                condition_bar(
                    ui,
                    "Armour",
                    sections
                        .iter()
                        .map(|s| s.front_armor + s.rear_armor.max(0))
                        .sum(),
                    sections
                        .iter()
                        .map(|s| s.front_armor_max + s.rear_armor_max.max(0))
                        .sum(),
                );
                ui.add_space(4.0);
                condition_bar(
                    ui,
                    "Structure",
                    sections.iter().map(|s| s.internal).sum(),
                    sections.iter().map(|s| s.internal_max).sum(),
                );
                ui.add_space(8.0);
                condition::legend(ui);
            },
        );
    });
}

/// What the speed readout's hover says (the touch page shows it as text).
pub(super) const SPEED_NOTE: &str = "Nominal speed for an undamaged chassis at standard gravity, without MASC. Mission conditions and the original HUD conversion can change the live speed reading.";

/// **The nominal walking speed, km/h**: one movement point is 3 m/s (see
/// `stats`).
pub(super) fn walking_kmh(loadout: &mercs_shell::shell::HangarLoadout) -> f64 {
    f64::from(loadout.movement.max(0)) * 10.8
}

fn equipment_rows(ui: &mut Ui, items: &[LoadoutLine], counts: bool, missing_status: &str) {
    if items.is_empty() {
        muted(ui, "None");
    }
    for item in items {
        let (text, tint) = equipment_words(item, counts, missing_status);
        let font = ui::font_id(&type_ramp::BODY_SMALL);
        let response = ui.add(
            egui::Label::new(RichText::new(&text).font(font.clone()).color(colour(tint)))
                .truncate(),
        );
        if ui::was_cut(ui, &response, &text, font) {
            ui::explain_on_focus(ui, &response, &text);
        }
        response.on_hover_text(text);
    }
}

/// **A loadout line's words and tint** as the bay lists it: the count,
/// the name, Clan, and `missing_status` on a destroyed mount or a lost bin.
pub(super) fn equipment_words(
    item: &LoadoutLine,
    counts: bool,
    missing_status: &str,
) -> (String, theme::Colour) {
    {
        let tint = if counts {
            if item.destroyed {
                palette::DANGER
            } else {
                palette::MONEY_POS
            }
        } else {
            match item.category {
                LabCategory::Energy => palette::ENERGY,
                LabCategory::Ballistic => palette::BALLISTIC,
                LabCategory::Missile => palette::MISSILE,
                LabCategory::Equipment => palette::EQUIPMENT,
            }
        };
        let count = if counts || item.count > 1 {
            format!("{} x ", item.count)
        } else {
            String::new()
        };
        let tech = if item.technology == "Clan" {
            " (Clan)"
        } else {
            ""
        };
        let status = if counts && item.destroyed {
            missing_status
        } else {
            ""
        };
        (format!("{count}{}{tech}{status}", item.label), tint)
    }
}

pub(super) fn cash_summary(ui: &mut Ui, middle: &str, funds: i32, price: i32, after: i32) {
    egui::Frame::new()
        .fill(colour(palette::BAR_GLASS))
        .inner_margin(12)
        .show(ui, |ui| {
            ui.columns(3, |columns| {
                for (column, (name, value)) in
                    columns
                        .iter_mut()
                        .zip([("FUNDS", funds), (middle, price), ("AFTER", after)])
                {
                    label(column, &type_ramp::COLUMN_HEADER, palette::TEXT_MUTED, name);
                    label(
                        column,
                        &type_ramp::DATA,
                        if value < 0 {
                            palette::MONEY_NEG
                        } else {
                            palette::AMBER
                        },
                        &money(value),
                    );
                }
            });
        });
}

/// **The bay's model of `entry`**, built once and kept: its chassis key,
/// the crest's fingerprint and the model, or `None` when the archive has
/// no model for it.
#[allow(clippy::type_complexity)]
fn bay_model(
    ui: &Ui,
    archive: &Archive,
    entry: &HangarRow,
    dressed: Option<&crate::remake::Wearing>,
) -> (
    String,
    Option<u64>,
    Option<std::sync::Arc<crate::hangar::MechPreview>>,
    Option<std::sync::Arc<crate::hangar::remade_soft::RemadeSoft>>,
) {
        let chassis = super::super::chassis_of(
            archive.bytes(),
            &entry.mech.chassis_key,
            &entry.mech.designation,
        );
        let crest = if entry.list == BayList::Owned {
            crate::crest::from_context(ui.ctx())
        } else {
            None
        };
        let crest_key = crest.as_ref().map(|c| c.fingerprint());
        // An owned Mech in its livery (ADR 0043); one for sale in the market's;
        // a design's in its own (ADR 0287).
        let worn = if let Some(dressed) = dressed {
            Some(dressed.clone())
        } else if entry.list == BayList::Owned {
            crate::remake::worn(ui.ctx(), entry.mech.identity)
        } else {
            None
        };
        // **The software preview reads no package on the frame** (lane
        // wr13-ia3): it builds the archive's Mech alone and asks
        // `remade_soft` for the remade one off the frame. The room's draw
        // (`shell_environment`) takes the remade Mech from the model, as
        // before; so does `MERCS_MECH_PREVIEW=flown`.
        let software = !crate::shell_environment::active(ui.ctx())
            && !crate::hangar::preview_flown();
        let id = egui::Id::new((
            "bay-preview-model",
            &chassis,
            crest_key,
            &worn,
            software,
            crate::remake::enabled(),
        ));
        let model = ui
            .ctx()
            .data(|d| d.get_temp::<std::sync::Arc<crate::hangar::MechPreview>>(id))
            .or_else(|| {
                let built = if software {
                    crate::hangar::MechPreview::build_archive(archive.bytes(), &chassis)
                } else {
                    crate::hangar::MechPreview::build(archive.bytes(), &chassis)
                };
                built.map(|mut m| {
                    if let Some((scheme, number, visor)) = &worn {
                        m.wear(archive.bytes(), &chassis, scheme.clone(), *number, visor.clone());
                    }
                    if let Some(crest) = &crest {
                        m.apply_insignia(
                            archive.bytes(),
                            &chassis,
                            crate::crest::texture(crest),
                            crate::crest::bind,
                        );
                    }
                    let m = std::sync::Arc::new(m);
                    ui.ctx().data_mut(|d| d.insert_temp(id, m.clone()));
                    m
                })
            });
        // A Mech nobody owns, dressed for the market, or a design in its
        // livery: an owned one's livery and crest are the room's and the
        // archive's here.
        let remade = match &model {
            Some(model)
                if software
                    && entry.list != BayList::Owned
                    && crate::hangar::remade_soft::wanted() =>
            {
                crate::hangar::remade_soft::request_dressed(
                    ui.ctx(),
                    &chassis,
                    model,
                    || mercs_assets::chassis_model::geometry(archive.bytes(), &chassis, 1),
                    dressed.map(|(scheme, number, visor)| {
                        let visor = visor
                            .clone()
                            .unwrap_or_else(|| crate::remake::default_visor_for(&chassis));
                        (
                            format!("{scheme}:{number}:{visor}"),
                            crate::remake::Dress::owned(
                                archive.bytes(),
                                scheme.clone(),
                                *number,
                                visor,
                                None,
                            ),
                        )
                    }),
                )
            }
            _ => None,
        };
        (chassis, crest_key, model, remade)
}

/// The preview clock's key in the context: one clock for the bay's
/// preview, the desktop's or the touch page's.
const CLOCK: &str = "bay-preview-clock";

/// How long the desktop's preview holds its turn after the last press,
/// drag or stick. The touch page's is the kit's
/// [`crate::ui::touch::kit::TURN_RESUME_AFTER`].
const DESKTOP_HOLD: f64 = 1.25;

/// **The preview's clock advanced**: held while `response` is pressed or
/// dragged or the pad's right stick turns it, and for `hold` seconds after,
/// turned by the drag and the stick. Answers the clock, for the caller to
/// store once its own PAUSE (the desktop's) has answered.
fn turn_clock(ui: &Ui, response: &egui::Response, hold: f64) -> PreviewClock {
        let clock_id = egui::Id::new(CLOCK);
        let now = ui.input(|i| i.time);
        let mut clock = ui
            .ctx()
            .data(|d| d.get_temp::<PreviewClock>(clock_id))
            .unwrap_or_else(|| PreviewClock::new(now));
        // The pad's right stick turns it as a drag does.
        let look = ui::pad_look(ui.ctx()).x;
        if response.is_pointer_button_down_on() || response.dragged() || look != 0.0 {
            clock.hold_until = now + hold;
        }
        clock.advance(now);
        if look != 0.0 {
            clock.turn = (clock.turn - f64::from(look * ui::PAD_TURN_PER_SECOND))
                .rem_euclid(std::f64::consts::TAU);
        }
        if response.dragged() {
            clock.turn = (clock.turn - f64::from(response.drag_delta().x) * 0.006)
                .rem_euclid(std::f64::consts::TAU);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if !clock.paused {
            ui.ctx().request_repaint();
        }
        clock
}

/// **The model drawn into `rect` at `angle`**: by the shell's room when it
/// stands one, else rendered at `render_size`.
#[allow(clippy::too_many_arguments)]
fn draw_model(
    ui: &mut Ui,
    entry: &HangarRow,
    chassis: &str,
    crest_key: Option<u64>,
    model: std::sync::Arc<crate::hangar::MechPreview>,
    remade: Option<std::sync::Arc<crate::hangar::remade_soft::RemadeSoft>>,
    rect: egui::Rect,
    angle: f32,
    render_size: (u32, u32),
) {
        let wear: [u8; 8] = std::array::from_fn(|i| {
            entry
                .mech
                .sections
                .get(i)
                .map_or(0, mercs_shell::shell::SectionLine::wear)
        });
        if crate::shell_environment::active(ui.ctx()) {
            crate::shell_environment::submit(ui.ctx(),crate::shell_environment::Request {model:model.clone(),turn:angle,selected:None,wear,rect,click:None,scale:ui.ctx().pixels_per_point()});
        } else {
        let key = format!(
            "{chassis}:{crest_key:?}:{}:{wear:?}:{render_size:?}{}",
            angle.to_bits(),
            if remade.is_some() { ":remade" } else { "" }
        );
        let image_id = egui::Id::new("bay-preview-image");
        let cached = ui
            .ctx()
            .data(|d| d.get_temp::<(String, egui::TextureHandle, egui::Rect)>(image_id));
        let (texture, uv) = match cached {
            Some((k, texture, uv)) if k == key => (texture, uv),
            previous => {
                let frame = match &remade {
                    Some(remade) => remade.render(render_size, angle, usize::MAX, wear),
                    None => model.render(render_size, angle, usize::MAX, wear),
                };
                let pixels: Vec<u8> = frame.image.colour.iter().flatten().copied().collect();
                // Keep the full camera framing, but don't rasterise the large
                // transparent margins as a textured UI quad on every frame.
                // One texel of padding preserves the bilinear silhouette edge.
                let mut min = [render_size.0, render_size.1];
                let mut max = [0, 0];
                for (index, pixel) in frame.image.colour.iter().enumerate() {
                    if pixel[3] == 0 {
                        continue;
                    }
                    let x = index as u32 % render_size.0;
                    let y = index as u32 / render_size.0;
                    min[0] = min[0].min(x);
                    min[1] = min[1].min(y);
                    max[0] = max[0].max(x + 1);
                    max[1] = max[1].max(y + 1);
                }
                let uv = egui::Rect::from_min_max(
                    egui::pos2(
                        min[0].saturating_sub(1) as f32 / render_size.0 as f32,
                        min[1].saturating_sub(1) as f32 / render_size.1 as f32,
                    ),
                    egui::pos2(
                        (max[0] + 1).min(render_size.0) as f32 / render_size.0 as f32,
                        (max[1] + 1).min(render_size.1) as f32 / render_size.1 as f32,
                    ),
                );
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [render_size.0 as usize, render_size.1 as usize],
                    &pixels,
                );
                let texture = if let Some((_, mut texture, _)) = previous {
                    texture.set(image, egui::TextureOptions::LINEAR);
                    texture
                } else {
                    ui.ctx()
                        .load_texture("bay-preview", image, egui::TextureOptions::LINEAR)
                };
                ui.ctx()
                    .data_mut(|d| d.insert_temp(image_id, (key, texture.clone(), uv)));
                (texture, uv)
            }
        };
        if uv.is_positive() {
            ui.painter().image(
                texture.id(),
                egui::Rect::from_min_max(
                    rect.min + uv.min.to_vec2() * rect.size(),
                    rect.min + uv.max.to_vec2() * rect.size(),
                ),
                uv,
                Color32::WHITE,
            );
        }
        }
}

pub(super) fn preview(ui: &mut Ui, archive: &Archive, entry: Option<&HangarRow>, size: egui::Vec2) {
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Center), |ui| {
        let Some(entry) = entry else {
            ui.allocate_space(size);
            return;
        };
        let (chassis, crest_key, model, remade) = bay_model(ui, archive, entry, None);
        let Some(model) = model else {
            muted(ui, "Preview unavailable");
            return;
        };
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(size.x, (size.y - 66.0).max(1.0)),
            ui::POINTER_ONLY,
        );
        let response = response.on_hover_cursor(egui::CursorIcon::Grab);
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("bay-preview-rect"), rect));
        let render_size = (
            480,
            (480.0 * (size.y - 66.0) / size.x.max(1.0)).clamp(320.0, 880.0) as u32,
        );
        let mut clock = turn_clock(ui, &response, DESKTOP_HOLD);
        draw_model(
            ui,
            entry,
            &chassis,
            crest_key,
            model,
            remade,
            rect,
            clock.turn as f32,
            render_size,
        );
        muted(ui, "Drag to rotate");
        let pause = ui.small_button(if clock.paused {
            "RESUME ROTATION"
        } else {
            "PAUSE ROTATION"
        });
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("bay-pause-rect"), pause.rect));
        if pause.clicked() {
            clock.paused = !clock.paused;
        }
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(CLOCK), clock));
    });
}

/// **The touch Hangar's drag lane** (board 3: "a preview you turn is its
/// own drag lane, never inside a scroll area and never a pad stop"): the
/// selected Mech turned and drawn into `rect` as the desktop's preview
/// does, by a finger's drag (`Sense::DRAG` alone: no press target, no pad
/// stop) or the pad's right stick. **A touch stops the turn at once**, a
/// drag turns it, and it turns by itself again
/// [`crate::ui::touch::kit::TURN_RESUME_AFTER`] seconds after the last
/// touch or stick ends (the owner, 2026-12-09: no PAUSE ROTATION on the
/// phone). Answers whether a model was drawn.
pub(super) fn turn_lane(
    ui: &mut Ui,
    archive: Option<&Archive>,
    entry: Option<&HangarRow>,
    rect: egui::Rect,
) -> bool {
    turn_lane_dressed(ui, archive, entry, rect, None)
}

/// **[`turn_lane`] with the Mech in `dressed`** (ADR 0287): a design's own
/// scheme, number and coating, the defaults filled in, where it wears any.
pub(super) fn turn_lane_dressed(
    ui: &mut Ui,
    archive: Option<&Archive>,
    entry: Option<&HangarRow>,
    rect: egui::Rect,
    dressed: Option<&crate::remake::Wearing>,
) -> bool {
    let response = ui.interact(rect, egui::Id::new("touch-bay-lane"), egui::Sense::DRAG);
    let Some(entry) = entry else {
        return false;
    };
    let clock = turn_clock(ui, &response, crate::ui::touch::kit::TURN_RESUME_AFTER);
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(CLOCK), clock));
    let Some(archive) = archive else {
        return false;
    };
    let (chassis, crest_key, model, remade) = bay_model(ui, archive, entry, dressed);
    let Some(model) = model else {
        return false;
    };
    // The software frame is kept by its look: the livery is part of it.
    let chassis = match dressed {
        Some(dressed) => format!("{chassis}:{dressed:?}"),
        None => chassis,
    };
    let render_size = (
        480,
        (480.0 * rect.height() / rect.width().max(1.0)).clamp(320.0, 880.0) as u32,
    );
    draw_model(
        ui,
        entry,
        &chassis,
        crest_key,
        model,
        remade,
        rect,
        clock.turn as f32,
        render_size,
    );
    true
}

/// The bay preview's turn, radians, as its clock last left it.
#[cfg(test)]
pub(super) fn preview_turn(context: &egui::Context) -> Option<f64> {
    context
        .data(|d| d.get_temp::<PreviewClock>(egui::Id::new(CLOCK)))
        .map(|clock| clock.turn)
}

/// **A section's condition** as the desktop's diagram words and tints it.
pub(super) fn section_condition(
    section: &mercs_shell::shell::SectionLine,
) -> (&'static str, theme::Colour) {
    condition::named(section)
}

/// The condition legend's words and tints.
pub(super) fn condition_legend() -> [(&'static str, theme::Colour); 4] {
    condition::legend_words()
}

/// **The condition diagram** (the desktop's wireframe) in `ui`'s width.
pub(super) fn condition_diagram(ui: &mut Ui, sections: &[mercs_shell::shell::SectionLine]) {
    condition::draw(ui, sections);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn rotation_follows_elapsed_time_across_irregular_and_repeated_frames() {
        let mut regular = PreviewClock::new(0.0);
        let start = regular.turn;
        for i in 1..=12 {
            regular.advance(i as f64 / 60.0);
        }
        let mut irregular = PreviewClock::new(0.0);
        for now in [0.003, 0.074, 0.074, 0.11, 0.2] {
            irregular.advance(now);
        }
        assert!((irregular.turn - regular.turn).abs() < 1e-12);
        assert!((irregular.turn - start - 0.0448).abs() < 1e-12);
        irregular.paused = true;
        irregular.advance(4.0);
        assert!((irregular.turn - regular.turn).abs() < 1e-12);
        irregular.paused = false;
        irregular.advance(4.125);
        assert!((irregular.turn - regular.turn - 0.028).abs() < 1e-12);
        let mut held = PreviewClock::new(0.0);
        held.hold_until = 0.75;
        held.advance(0.5);
        assert_eq!(held.turn, start);
        held.advance(1.0);
        assert!(
            (held.turn - start - 0.056).abs() < 1e-12,
            "resuming must not catch up the held time"
        );
    }

    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "release-mode timing instrument; needs original MW2.PRJ via MERCS_PRJ"]
    fn profile_rotating_hangar_cpu_frame() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(SaveStore::new(
            std::env::temp_dir().join("mercs-bay-profile"),
        ));
        shell.new_career();
        shell.form.unit_name = "Profile".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_tab(mercs_shell::Tab::Hangar);
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(1080.0);
        let mut layer = mercs_render::raster::Framebuffer::new(1920, 1080);
        let mut layout = Vec::new();
        let mut paint_times = Vec::new();
        let mut totals = Vec::new();
        let mut previous = None;
        for index in 0..85 {
            let started = std::time::Instant::now();
            let (paint, run) = host.run((1920, 1080), |context| {
                super::super::draw(context, &mut shell, &archive, &mut None, &mut None);
            });
            let painting = std::time::Instant::now();
            paint.paint_changed(previous.as_ref(), &mut layer);
            previous = Some(paint);
            if index >= 5 {
                layout.push(run.run_seconds * 1000.0);
                paint_times.push(painting.elapsed().as_secs_f64() * 1000.0);
                totals.push(started.elapsed().as_secs_f64() * 1000.0);
            }
        }
        for (name, mut times) in [
            ("UI layout + preview", layout),
            ("UI raster", paint_times),
            ("CPU total", totals),
        ] {
            times.sort_by(f64::total_cmp);
            println!(
                "hangar profile {name}: median {:.2} ms, p95 {:.2} ms, max {:.2} ms",
                times[times.len() / 2],
                times[times.len() * 95 / 100],
                times[times.len() - 1]
            );
        }
        for chassis in ["commando", "direwolf"] {
            let model = crate::hangar::MechPreview::build(archive.bytes(), chassis).unwrap();
            let mut times = Vec::new();
            for index in 0..30 {
                let started = std::time::Instant::now();
                std::hint::black_box(model.render(
                    (480, 560),
                    std::f32::consts::PI + index as f32 * 0.02,
                    usize::MAX,
                    [0; 8],
                ));
                times.push(started.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            println!(
                "hangar profile model {chassis}: median {:.2} ms, p95 {:.2} ms",
                times[15], times[28]
            );
        }
    }

    pub(crate) fn incremental_hangar_matches_full_paint_during_rotation_selection_and_resize() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(SaveStore::new(
            std::env::temp_dir().join("mercs-bay-repaint"),
        ));
        shell.new_career();
        shell.form.unit_name = "Repaint test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_tab(mercs_shell::Tab::Hangar);
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(1080.0);
        let mut cached = mercs_render::raster::Framebuffer::new(1920, 1080);
        let mut previous = None;
        for index in 0..12 {
            if index == 4 {
                shell.select_mech(0);
            }
            if index == 6 {
                shell.select_for_sale(1);
            }
            if index == 10 {
                shell.select_tab(mercs_shell::Tab::MechLab);
                shell.choose_lab_mech(shell.selection.mech);
            }
            let size = if index >= 8 { (960, 600) } else { (1920, 1080) };
            if (cached.width, cached.height) != size {
                cached = mercs_render::raster::Framebuffer::new(size.0, size.1);
            }
            let (paint, _) = host.run(size, |context| {
                super::super::draw(context, &mut shell, &archive, &mut None, &mut None);
            });
            paint.paint_changed(previous.as_ref(), &mut cached);
            let mut full = mercs_render::raster::Framebuffer::new(size.0, size.1);
            full.clear_transparent();
            paint.paint(&mut full);
            let differing = cached
                .colour
                .iter()
                .zip(&full.colour)
                .filter(|(a, b)| a != b)
                .count();
            assert_eq!(differing, 0, "frame {index}, size {size:?}");
            previous = Some(paint);
        }
    }

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn bay_tab_clicks_switch_details_and_keep_an_empty_owned_tab_selected() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(SaveStore::new(std::env::temp_dir().join("mercs-bay-tabs")));
        shell.new_career();
        shell.form.unit_name = "Tab test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_tab(mercs_shell::Tab::Hangar);
        shell.select_for_sale(1);
        shell.career.as_mut().unwrap().hangar.clear();
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let frame = |shell: &mut Shell, events| {
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920., 1080.),
                    )),
                    events,
                    ..Default::default()
                },
                |context| super::super::draw(context, shell, &archive, &mut None, &mut None),
            );
        };
        for _ in 0..3 {
            frame(&mut shell, vec![]);
        }
        for (label, expected) in [
            ("OWNED", BayList::Owned),
            ("FOR SALE", BayList::ForSale),
            ("OWNED", BayList::Owned),
        ] {
            let pos = context
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("bay-list-tab", label))))
                .unwrap()
                .center();
            frame(&mut shell, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    &mut shell,
                    vec![egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
            frame(&mut shell, vec![]);
            let View::Hangar(view) = shell.view(&archive) else {
                panic!("expected hangar");
            };
            assert_eq!(view.focus, expected);
            if expected == BayList::Owned {
                assert!(view.selected.is_none() && !view.can_buy && !view.can_sell);
            } else {
                assert_eq!(
                    view.selected.as_ref().map(|row| (row.list, row.index)),
                    Some((expected, 1))
                );
            }
        }
    }

    /// **RENAME on the desktop** (tester feedback item 41, ADR 0290): under
    /// the selected owned Mech's heading, its name field takes the words
    /// typed and RENAME gives them to the shell; the bay then calls the Mech
    /// by the name with its model beside it; the field emptied and Enter
    /// give the designation back.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_bay_renames_its_selected_owned_mech() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(SaveStore::new(
            std::env::temp_dir().join("mercs-bay-rename"),
        ));
        shell.new_career();
        shell.form.unit_name = "Rename test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_tab(mercs_shell::Tab::Hangar);
        shell.select_mech(0);
        let identity = shell.career.as_ref().unwrap().hangar[0].identity.unwrap();
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let frame = |shell: &mut Shell, events| {
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1920., 1080.),
                    )),
                    events,
                    ..Default::default()
                },
                |context| super::super::draw(context, shell, &archive, &mut None, &mut None),
            );
        };
        let click = |shell: &mut Shell, name: &str| {
            let pos = context
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(name)))
                .unwrap_or_else(|| panic!("no {name} drawn"))
                .center();
            frame(shell, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    shell,
                    vec![egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        for _ in 0..3 {
            frame(&mut shell, vec![]);
        }
        let model = match shell.view(&archive) {
            View::Hangar(view) => view.selected.unwrap().mech.model,
            _ => panic!("expected hangar"),
        };
        click(&mut shell, "bay-mech-name");
        frame(&mut shell, vec![egui::Event::Text("Lucky Strike".into())]);
        click(&mut shell, "bay-rename");
        frame(&mut shell, vec![]);
        assert_eq!(shell.mech_given_name(identity), Some("Lucky Strike"));
        let View::Hangar(view) = shell.view(&archive) else {
            panic!("expected hangar");
        };
        let selected = view.selected.unwrap().mech;
        assert_eq!(selected.display_name, "Lucky Strike");
        assert_eq!(selected.model_beside(), Some(model.as_str()));
        click(&mut shell, "bay-mech-name");
        frame(&mut shell, vec![key(egui::Key::Backspace); 12]);
        frame(&mut shell, vec![key(egui::Key::Enter)]);
        frame(&mut shell, vec![]);
        assert_eq!(shell.mech_given_name(identity), None);
    }

    #[test]
    #[ignore = "needs original MW2.PRJ"]
    fn native_preview_keeps_clock_pause_drag_and_selected_model() {
        let archive=Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell=Shell::new(SaveStore::new(std::env::temp_dir().join("mercs-native-preview-controls")));
        shell.new_career();shell.form.unit_name="Native preview".into();shell.form.player_name="Kell".into();shell.found_company(&archive);shell.finish_cinematic();shell.select_tab(mercs_shell::Tab::Hangar);
        let View::Hangar(view)=shell.view(&archive)else{panic!("bay")};let first=view.selected.as_ref().unwrap();let other=view.for_sale.iter().find(|r|r.mech.chassis_key!=first.mech.chassis_key).unwrap();
        let context=egui::Context::default();crate::ui::install_theme(&context);
        context.data_mut(|d|d.insert_temp(egui::Id::new("shell-world-active"),true));
        let now=std::cell::Cell::new(0.0);
        let frame=|entry:&HangarRow,events|{now.set(now.get()+0.071);let _=context.run(egui::RawInput{time:Some(now.get()),screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(640.,800.))),events,..Default::default()},|ctx|{egui::CentralPanel::default().show(ctx,|ui|preview(ui,&archive,Some(entry),egui::vec2(600.,740.)));});};
        let request=||context.data(|d|d.get_temp::<crate::shell_environment::Request>(egui::Id::new("shell-world-request"))).unwrap();
        for _ in 0..3{frame(first,vec![]);}let initial=request();frame(first,vec![]);assert!(request().turn!=initial.turn);
        let pause=context.data(|d|d.get_temp::<egui::Rect>(egui::Id::new("bay-pause-rect"))).unwrap().center();
        frame(first,vec![egui::Event::PointerMoved(pause)]);
        for pressed in [true,false]{frame(first,vec![egui::Event::PointerButton{pos:pause,pressed,button:egui::PointerButton::Primary,modifiers:egui::Modifiers::NONE}]);}
        frame(first,vec![]);let stopped=request().turn;for _ in 0..4{frame(first,vec![]);}assert_eq!(request().turn,stopped);
        let start=request().rect.center();frame(first,vec![egui::Event::PointerMoved(start)]);frame(first,vec![egui::Event::PointerButton{pos:start,pressed:true,button:egui::PointerButton::Primary,modifiers:egui::Modifiers::NONE}]);frame(first,vec![egui::Event::PointerMoved(start+egui::vec2(35.,0.))]);assert_ne!(request().turn,stopped);
        frame(first,vec![egui::Event::PointerButton{pos:start+egui::vec2(35.,0.),pressed:false,button:egui::PointerButton::Primary,modifiers:egui::Modifiers::NONE}]);
        frame(other,vec![]);assert!(!std::sync::Arc::ptr_eq(&initial.model,&request().model));
        assert!(context.data(|d|d.get_temp::<(String,egui::TextureHandle,egui::Rect)>(egui::Id::new("bay-preview-image"))).is_none(),"native preview must not rasterize the CPU model");
    }

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn preview_animates_pauses_and_follows_the_selected_chassis() {
        let archive =
            Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap();
        let mut shell = Shell::new(SaveStore::new(
            std::env::temp_dir().join("mercs-bay-preview"),
        ));
        shell.new_career();
        shell.form.unit_name = "Preview test".into();
        shell.form.player_name = "Kell".into();
        shell.found_company(&archive);
        shell.finish_cinematic();
        shell.select_tab(mercs_shell::Tab::Hangar);
        let View::Hangar(view) = shell.view(&archive) else {
            panic!("expected hangar");
        };
        let first = view.selected.as_ref().unwrap();
        let other = view
            .for_sale
            .iter()
            .find(|row| row.mech.chassis_key != first.mech.chassis_key)
            .unwrap();
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let frame = |entry: &HangarRow, events| {
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(640.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        preview(ui, &archive, Some(entry), egui::vec2(600.0, 740.0));
                    });
                },
            );
        };
        let rendered = || {
            context
                .data(|d| {
                    d.get_temp::<(String, egui::TextureHandle, egui::Rect)>(egui::Id::new(
                        "bay-preview-image",
                    ))
                })
                .unwrap()
        };
        for _ in 0..3 {
            frame(first, vec![]);
        }
        let initial = rendered();
        for _ in 0..12 {
            frame(first, vec![]);
        }
        assert_ne!(
            rendered().0,
            initial.0,
            "autoplay must produce a different rendered angle"
        );
        let pause = context
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("bay-pause-rect")))
            .unwrap()
            .center();
        frame(first, vec![egui::Event::PointerMoved(pause)]);
        for pressed in [true, false] {
            frame(
                first,
                vec![egui::Event::PointerButton {
                    pos: pause,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        assert!(
            context
                .data(|d| d.get_temp::<PreviewClock>(egui::Id::new("bay-preview-clock")))
                .unwrap()
                .paused
        );
        let stopped = rendered();
        for _ in 0..12 {
            frame(first, vec![]);
        }
        assert_eq!(rendered().0, stopped.0);
        assert_eq!(
            rendered().1.id(),
            stopped.1.id(),
            "paused preview reuses the rendered texture"
        );
        frame(other, vec![]);
        assert_ne!(
            rendered().0,
            stopped.0,
            "selection must replace the preview even while paused"
        );
        let clock = || {
            context
                .data(|d| d.get_temp::<PreviewClock>(egui::Id::new("bay-preview-clock")))
                .unwrap()
        };
        let start = context
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("bay-preview-rect")))
            .unwrap()
            .center();
        let end = start + egui::vec2(60.0, 0.0);
        let before_drag = clock().turn;
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::PointerMoved(start)],
            vec![pointer(start, true)],
            vec![egui::Event::PointerMoved(end)],
            vec![],
            vec![pointer(end, false)],
        ] {
            frame(other, events);
        }
        assert!(
            (clock().turn - before_drag + 0.36).abs() < 1e-6,
            "rightward drag uses the approved MechLab direction and sensitivity"
        );
        assert!(
            clock().paused,
            "manual dragging must preserve explicit pause"
        );
        let held_angle = clock().turn;
        frame(other, vec![egui::Event::PointerMoved(pause)]);
        frame(other, vec![pointer(pause, true)]);
        frame(other, vec![pointer(pause, false)]);
        assert!(!clock().paused);
        for _ in 0..30 {
            frame(other, vec![]);
        }
        assert_eq!(
            clock().turn,
            held_angle,
            "auto-rotation stays held briefly after dragging"
        );
        for _ in 0..60 {
            frame(other, vec![]);
        }
        assert!(
            clock().turn > held_angle,
            "automatic rotation resumes without another action"
        );
    }
}
